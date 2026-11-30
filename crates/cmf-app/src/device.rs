//! Owns the buds connection: auto-connect watchdog, polling, notifications,
//! setters. Tick-driven (`tick(now)` once a second) so it is testable with
//! synthetic time. Mirrors the timers in `cmf_control/ui/app.py` + `main_window.py`.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cmf_bt::{BtError, Session};
use cmf_core::constants::{CMD_BATTERY_NOTIFY, CMD_NOISE_NOTIFY};
use cmf_core::features::anc::{self, AncMode};
use cmf_core::features::battery::{self, BatteryStatus};
use cmf_core::features::gestures::{self, GestureSlot};
use cmf_core::features::{bass, custom_eq, eq, firmware, toggles};
use cmf_core::Message;

use crate::alerts::LowBatteryAlert;
use crate::history::BatteryHistory;
use crate::media::NowPlaying;
use crate::sleep_timer::SleepTimer;
use crate::state::{Connection, DeviceState};

pub const RECONNECT_SECS: u64 = 5;
pub const BATTERY_POLL_SECS: u64 = 30;
pub const RSSI_POLL_SECS: u64 = 10;

pub trait Sink: Send + Sync {
    fn state(&self, s: &DeviceState);
    fn notify(&self, title: &str, body: &str);
}

pub type ConnectFn = Box<dyn Fn(&str) -> Result<Session, BtError> + Send + Sync>;
pub type RssiFn = Box<dyn Fn(&str) -> Option<i16> + Send + Sync>;
pub type PauseAllFn = Box<dyn Fn() -> usize + Send + Sync>;

/// OS hooks, injectable for tests.
pub struct Platform {
    pub connect: ConnectFn,
    pub rssi: RssiFn,
    pub pause_all: PauseAllFn,
}

impl Platform {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    pub fn native() -> Self {
        Platform {
            connect: Box::new(cmf_bt::connect),
            rssi: Box::new(cmf_bt::rssi),
            pause_all: Box::new(crate::media::pause_all),
        }
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

struct Inner {
    state: DeviceState,
    auto_connect: bool,
    next_connect: u64,
    next_battery: u64,
    next_rssi: u64,
    alert: LowBatteryAlert,
    sleep: SleepTimer,
    /// Set after the first connect attempt; later background retries stay
    /// quiet instead of flickering connecting/disconnected every 5 s.
    attempted: bool,
}

pub struct Manager {
    platform: Platform,
    sink: Arc<dyn Sink>,
    history: BatteryHistory,
    inner: Mutex<Inner>,
    session: Mutex<Option<Arc<Session>>>,
    notes: Mutex<Option<Receiver<Message>>>,
    /// Serialises connect attempts.
    connecting: Mutex<()>,
}

impl Manager {
    pub fn new(address: String, platform: Platform, sink: Arc<dyn Sink>, history: BatteryHistory) -> Arc<Manager> {
        Arc::new(Manager {
            platform,
            sink,
            history,
            inner: Mutex::new(Inner {
                state: DeviceState { address, ..Default::default() },
                auto_connect: true,
                next_connect: 0,
                next_battery: 0,
                next_rssi: 0,
                alert: LowBatteryAlert::default(),
                sleep: SleepTimer::default(),
                attempted: false,
            }),
            session: Mutex::new(None),
            notes: Mutex::new(None),
            connecting: Mutex::new(()),
        })
    }

    pub fn snapshot(&self) -> DeviceState {
        self.inner.lock().unwrap().state.clone()
    }

    /// Calls `tick(unix_now())` every second until the manager is dropped.
    pub fn spawn_driver(self: &Arc<Self>) {
        let weak: Weak<Manager> = Arc::downgrade(self);
        thread::Builder::new()
            .name("cmf-device-driver".into())
            .spawn(move || {
                while let Some(m) = weak.upgrade() {
                    m.tick(unix_now());
                    drop(m);
                    thread::sleep(Duration::from_secs(1));
                }
            })
            .expect("spawn driver");
    }

    pub fn tick(&self, now: u64) {
        if self.inner.lock().unwrap().sleep.take_expired(now) {
            (self.platform.pause_all)();
            self.update(|s| {
                s.sleep_timer_ends_at = None;
                s.sleep_timer_minutes = None;
            });
        }

        let Some(session) = self.session() else {
            let due = {
                let mut i = self.inner.lock().unwrap();
                let due = i.auto_connect && now >= i.next_connect;
                if due {
                    i.next_connect = now + RECONNECT_SECS;
                }
                due
            };
            if due {
                self.try_connect(now);
            }
            return;
        };

        self.drain_notifications(now);
        if !session.is_connected() {
            self.mark_disconnected();
            return;
        }
        let (battery_due, rssi_due) = {
            let mut i = self.inner.lock().unwrap();
            let b = now >= i.next_battery;
            let r = now >= i.next_rssi;
            if b {
                i.next_battery = now + BATTERY_POLL_SECS;
            }
            if r {
                i.next_rssi = now + RSSI_POLL_SECS;
            }
            (b, r)
        };
        if battery_due {
            match self.query(&session, battery::battery_request()) {
                Ok(m) => {
                    if let Ok(s) = battery::parse_battery(&m.payload) {
                        self.on_battery(s, now);
                    }
                }
                Err(BtError::Closed | BtError::NotConnected) => return self.mark_disconnected(),
                Err(_) => {}
            }
        }
        if rssi_due {
            let rssi = (self.platform.rssi)(&self.snapshot().address);
            self.update(|s| s.rssi = rssi);
        }
    }

    /// Connects now (used by the watchdog and the `connect` command).
    pub fn try_connect(&self, now: u64) -> bool {
        let _guard = self.connecting.lock().unwrap();
        if self.session().is_some() {
            return true;
        }
        let address = self.snapshot().address;
        let first = !std::mem::replace(&mut self.inner.lock().unwrap().attempted, true);
        if first {
            self.update(|s| s.connection = Connection::Connecting);
        }
        match (self.platform.connect)(&address) {
            Ok(session) => {
                let session = Arc::new(session);
                *self.notes.lock().unwrap() = Some(session.subscribe());
                *self.session.lock().unwrap() = Some(session.clone());
                self.load_all(&session, now);
                {
                    let mut i = self.inner.lock().unwrap();
                    i.next_battery = now + BATTERY_POLL_SECS;
                    i.next_rssi = now;
                }
                self.update(|s| s.connection = Connection::Connected);
                true
            }
            Err(_) => {
                self.update(|s| s.connection = Connection::Disconnected);
                false
            }
        }
    }

    /// Sets the device address before the first connect (no reconnect, no emit
    /// of a fresh state). Used once the startup scan has found the buds.
    pub fn set_initial_address(&self, address: String) {
        self.inner.lock().unwrap().state.address = address;
    }

    /// Switches to another device address and connects to it.
    pub fn connect_to(&self, address: String, now: u64) -> bool {
        self.disconnect();
        {
            let mut i = self.inner.lock().unwrap();
            i.auto_connect = true;
            i.attempted = false;
            i.state = DeviceState { address, ..Default::default() };
        }
        self.try_connect(now)
    }

    /// Manual disconnect: stops auto-reconnect until `connect_to`.
    pub fn disconnect(&self) {
        self.inner.lock().unwrap().auto_connect = false;
        if let Some(s) = self.session.lock().unwrap().take() {
            s.close();
        }
        self.notes.lock().unwrap().take();
        self.update(|s| s.connection = Connection::Disconnected);
    }

    pub fn refresh(&self) -> Result<(), String> {
        let session = self.session().ok_or("not connected")?;
        self.load_all(&session, unix_now());
        Ok(())
    }

    fn session(&self) -> Option<Arc<Session>> {
        self.session.lock().unwrap().clone()
    }

    fn mark_disconnected(&self) {
        if let Some(s) = self.session.lock().unwrap().take() {
            s.close();
        }
        self.notes.lock().unwrap().take();
        self.update(|s| {
            s.connection = Connection::Disconnected;
            s.rssi = None;
        });
    }

    fn query(&self, session: &Session, req: Message) -> Result<Message, BtError> {
        session.send(req)
    }

    fn load_all(&self, session: &Session, now: u64) {
        let get = |req: Message| self.query(session, req).ok().map(|m| m.payload);
        let battery = get(battery::battery_request()).and_then(|p| battery::parse_battery(&p).ok());
        let anc = get(anc::anc_request()).and_then(|p| anc::parse_anc(&p).ok());
        let eq = get(eq::eq_request()).and_then(|p| eq::parse_eq(&p).ok());
        // Short payload while a non-custom preset is active (seen on real buds) → None.
        let custom_eq = get(custom_eq::custom_eq_request()).and_then(|p| custom_eq::parse_custom_eq(&p).ok());
        let bass = get(bass::bass_request()).and_then(|p| bass::parse_bass(&p).ok());
        let game_mode = get(toggles::game_mode_request()).and_then(|p| toggles::parse_game_mode(&p).ok());
        let in_ear = get(toggles::in_ear_request()).and_then(|p| toggles::parse_in_ear(&p).ok());
        let spatial = get(toggles::spatial_request()).and_then(|p| toggles::parse_spatial(&p).ok());
        let gestures = get(gestures::gestures_request()).map(|p| gestures::parse_gestures(&p)).unwrap_or_default();
        let firmware = get(firmware::firmware_request()).map(|p| firmware::parse_firmware(&p));
        self.update(|s| {
            s.anc = anc;
            s.eq = eq;
            s.custom_eq = custom_eq;
            s.bass = bass;
            s.game_mode = game_mode;
            s.in_ear = in_ear;
            s.spatial = spatial;
            s.gestures = gestures;
            s.firmware = firmware;
        });
        if let Some(b) = battery {
            self.on_battery(b, now);
        }
    }

    fn drain_notifications(&self, now: u64) {
        let msgs: Vec<Message> = match self.notes.lock().unwrap().as_ref() {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        for m in msgs {
            if m.matches_request(CMD_BATTERY_NOTIFY) {
                if let Ok(s) = battery::parse_battery(&m.payload) {
                    self.on_battery(s, now);
                }
            } else if m.matches_request(CMD_NOISE_NOTIFY) {
                if let Ok(v) = anc::parse_anc(&m.payload) {
                    self.update(|s| s.anc = Some(v));
                }
            }
        }
    }

    fn on_battery(&self, b: BatteryStatus, now: u64) {
        self.history.record(&b, now);
        let alert = self.inner.lock().unwrap().alert.check(&b);
        self.update(|s| s.battery = Some(b));
        if let Some(msg) = alert {
            self.sink.notify("CMF Control", &msg);
        }
    }

    /// Mutates state and emits the snapshot if it changed.
    fn update(&self, f: impl FnOnce(&mut DeviceState)) {
        let snap = {
            let mut i = self.inner.lock().unwrap();
            let before = i.state.clone();
            f(&mut i.state);
            (i.state != before).then(|| i.state.clone())
        };
        if let Some(s) = snap {
            self.sink.state(&s);
        }
    }

    fn set(&self, req: Message, apply: impl FnOnce(&mut DeviceState)) -> Result<(), String> {
        let session = self.session().ok_or("not connected")?;
        session.send_nowait(req).map_err(|e| e.to_string())?;
        self.update(apply);
        Ok(())
    }

    pub fn set_anc(&self, mode: AncMode) -> Result<(), String> {
        self.set(anc::set_anc(mode), |s| s.anc = Some(mode as u8))
    }

    pub fn set_eq(&self, preset: u8) -> Result<(), String> {
        let req = eq::set_eq(preset).map_err(|e| e.to_string())?;
        self.set(req, |s| s.eq = Some(preset))
    }

    pub fn set_custom_eq(&self, bass: f32, mid: f32, treble: f32) -> Result<(), String> {
        let round = |v: f32| v.clamp(custom_eq::GAIN_MIN, custom_eq::GAIN_MAX).round() as i8;
        let value = custom_eq::CustomEq { bass: round(bass), mid: round(mid), treble: round(treble) };
        self.set(custom_eq::set_custom_eq(bass, mid, treble), |s| s.custom_eq = Some(value))
    }

    pub fn set_bass(&self, enabled: bool, level: u8) -> Result<(), String> {
        self.set(bass::set_bass(enabled, level), |s| s.bass = Some(bass::Bass { enabled, level }))
    }

    pub fn set_game_mode(&self, on: bool) -> Result<(), String> {
        self.set(toggles::set_game_mode(on), |s| s.game_mode = Some(on))
    }

    pub fn set_in_ear(&self, on: bool) -> Result<(), String> {
        self.set(toggles::set_in_ear(on), |s| s.in_ear = Some(on))
    }

    pub fn set_spatial(&self, on: bool) -> Result<(), String> {
        self.set(toggles::set_spatial(on), |s| s.spatial = Some(on))
    }

    pub fn set_gesture(&self, slot: GestureSlot) -> Result<(), String> {
        let req = gestures::set_gesture(slot.device, slot.button_id, slot.gesture_type, slot.action);
        self.set(req, |s| {
            let same = |g: &GestureSlot| {
                (g.device, g.button_id, g.gesture_type) == (slot.device, slot.button_id, slot.gesture_type)
            };
            match s.gestures.iter_mut().find(|g| same(g)) {
                Some(g) => g.action = slot.action,
                None => s.gestures.push(slot),
            }
        })
    }

    pub fn start_sleep_timer(&self, minutes: u32, now: u64) {
        let ends = {
            let mut i = self.inner.lock().unwrap();
            i.sleep.start(minutes, now);
            i.sleep.ends_at()
        };
        self.update(|s| {
            s.sleep_timer_ends_at = ends;
            s.sleep_timer_minutes = Some(minutes);
        });
    }

    pub fn cancel_sleep_timer(&self) {
        self.inner.lock().unwrap().sleep.cancel();
        self.update(|s| {
            s.sleep_timer_ends_at = None;
            s.sleep_timer_minutes = None;
        });
    }

    pub fn set_now_playing(&self, np: Option<NowPlaying>) {
        self.update(|s| s.now_playing = np);
    }

    pub fn battery_history(&self, now: u64) -> Vec<crate::history::Point> {
        self.history.last_24h(now)
    }
}

#[cfg(test)]
mod tests;
