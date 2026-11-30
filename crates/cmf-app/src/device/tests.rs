use super::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};

use cmf_bt::{Link, LinkEvent};
use cmf_core::constants::*;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// Payloads captured from real CMF Buds Pro 2 (firmware 1.0.1), FINDINGS.md.
fn real_payloads() -> HashMap<u16, Vec<u8>> {
    HashMap::from([
        (CMD_BATTERY, hex("0202640364")),
        (CMD_GET_ANC, hex("020400010500")),
        (CMD_GET_EQ, hex("00")),
        (CMD_CUSTOM_EQ_GET, hex("0000000000")),
        (CMD_BASS_GET, hex("0006")),
        (CMD_LATENCY_GET, hex("02")),
        (CMD_IN_EAR_GET, hex("0e010102000301070109010a000b000c010e010f011201150116011801")),
        (CMD_SPATIAL_GET, hex("01")),
        (CMD_GET_GESTURE, hex("0102010201")),
        (CMD_FIRMWARE_VERSION, hex("312e302e310a")),
    ])
}

/// Shared control over the fake buds: payload table, writes, and the event
/// channel of the live connection (to inject notifications or a close).
#[derive(Clone)]
struct Buds {
    payloads: Arc<Mutex<HashMap<u16, Vec<u8>>>>,
    writes: Arc<Mutex<Vec<Message>>>,
    events: Arc<Mutex<Option<Sender<LinkEvent>>>>,
    reachable: Arc<Mutex<bool>>,
    connects: Arc<AtomicUsize>,
}

impl Buds {
    fn new() -> Self {
        Buds {
            payloads: Arc::new(Mutex::new(real_payloads())),
            writes: Arc::default(),
            events: Arc::default(),
            reachable: Arc::new(Mutex::new(true)),
            connects: Arc::default(),
        }
    }

    fn push(&self, ev: LinkEvent) {
        if let Some(tx) = self.events.lock().unwrap().as_ref() {
            tx.send(ev).unwrap();
        }
    }

    fn connect(&self) -> Result<Session, BtError> {
        if !*self.reachable.lock().unwrap() {
            return Err(BtError::Os("not connected".into()));
        }
        self.connects.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        *self.events.lock().unwrap() = Some(tx);
        Ok(Session::new(Box::new(FakeLink(self.clone())), rx))
    }
}

struct FakeLink(Buds);

impl Link for FakeLink {
    fn write(&self, bytes: &[u8]) -> Result<(), BtError> {
        let req = Message::decode(bytes).unwrap();
        self.0.writes.lock().unwrap().push(req.clone());
        if let Some(p) = self.0.payloads.lock().unwrap().get(&req.command) {
            let resp = Message::new(req.command & 0x7FFF, p.clone()).encode().unwrap();
            self.0.push(LinkEvent::Data(resp));
        }
        Ok(())
    }

    fn close(&self) {
        self.0.push(LinkEvent::Closed);
    }
}

#[derive(Default)]
struct RecSink {
    states: Mutex<Vec<DeviceState>>,
    notes: Mutex<Vec<String>>,
}

impl Sink for RecSink {
    fn state(&self, s: &DeviceState) {
        self.states.lock().unwrap().push(s.clone());
    }
    fn notify(&self, _title: &str, body: &str) {
        self.notes.lock().unwrap().push(body.to_string());
    }
}

struct Rig {
    m: Arc<Manager>,
    buds: Buds,
    sink: Arc<RecSink>,
    paused: Arc<AtomicUsize>,
}

fn rig() -> Rig {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("cmf-device-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    let buds = Buds::new();
    let sink = Arc::new(RecSink::default());
    let paused = Arc::new(AtomicUsize::new(0));
    let (b, p) = (buds.clone(), paused.clone());
    let platform = Platform {
        connect: Box::new(move |_| b.connect()),
        rssi: Box::new(|_| Some(-55)),
        pause_all: Box::new(move || {
            p.fetch_add(1, Ordering::SeqCst);
            1
        }),
    };
    let m = Manager::new(CLASSIC_MAC.into(), platform, sink.clone(), BatteryHistory::new(dir.join("h.json")));
    Rig { m, buds, sink, paused }
}

/// Lets the session's reader thread route frames the fake pushed.
fn settle() {
    thread::sleep(Duration::from_millis(30));
}

#[test]
fn connects_and_loads_state() {
    let r = rig();
    r.m.tick(1000);
    let s = r.m.snapshot();
    assert_eq!(s.connection, Connection::Connected);
    assert_eq!(s.battery.map(|b| (b.left, b.right)), Some((100, 100)));
    assert_eq!(s.anc, Some(0x05));
    assert_eq!(s.eq, Some(0));
    assert_eq!(s.bass, Some(bass::Bass { enabled: false, level: 3 }));
    assert_eq!((s.game_mode, s.in_ear, s.spatial), (Some(false), Some(true), Some(true)));
    assert_eq!(s.gestures.len(), 1);
    assert_eq!(s.firmware.as_deref(), Some("1.0.1"));
    assert_eq!(s.rssi, None);
    r.m.tick(1000);
    assert_eq!(r.m.snapshot().rssi, Some(-55));
}

#[test]
fn custom_eq_short_payload_is_none() {
    let r = rig();
    r.m.tick(1000);
    assert_eq!(r.m.snapshot().custom_eq, None);
}

#[test]
fn battery_poll_records_history() {
    let r = rig();
    r.m.tick(1000);
    r.buds.payloads.lock().unwrap().insert(CMD_BATTERY, hex("0202500350"));
    r.m.tick(1000 + BATTERY_POLL_SECS);
    assert_eq!(r.m.snapshot().battery.map(|b| b.left), Some(80));
    // history keeps at most one point a minute
    assert_eq!(r.m.battery_history(1000 + BATTERY_POLL_SECS).len(), 1);
    r.m.tick(1000 + 2 * BATTERY_POLL_SECS);
    assert_eq!(r.m.battery_history(1000 + 2 * BATTERY_POLL_SECS).len(), 2);
}

#[test]
fn notifications_update_state() {
    let r = rig();
    r.m.tick(1000);
    r.buds.push(LinkEvent::Data(Message::new(CMD_BATTERY_NOTIFY & 0x7FFF, hex("02023c033c")).encode().unwrap()));
    r.buds.push(LinkEvent::Data(Message::new(CMD_NOISE_NOTIFY & 0x7FFF, hex("010700")).encode().unwrap()));
    settle();
    r.m.tick(1001);
    let s = r.m.snapshot();
    assert_eq!(s.battery.map(|b| b.left), Some(60));
    assert_eq!(s.anc, Some(0x07));
}

#[test]
fn low_battery_notifies_once() {
    let r = rig();
    r.buds.payloads.lock().unwrap().insert(CMD_BATTERY, hex("02020f0350"));
    r.m.tick(1000);
    r.m.tick(1000 + BATTERY_POLL_SECS);
    assert_eq!(*r.sink.notes.lock().unwrap(), vec!["Earbud battery low — 15%".to_string()]);
}

#[test]
fn link_close_marks_disconnected_and_reconnects() {
    let r = rig();
    r.m.tick(1000);
    r.buds.push(LinkEvent::Closed);
    *r.buds.reachable.lock().unwrap() = false;
    settle();
    r.m.tick(1001);
    assert_eq!(r.m.snapshot().connection, Connection::Disconnected);
    r.m.tick(1002); // reconnect attempt fails: buds unreachable
    assert_eq!(r.m.snapshot().connection, Connection::Disconnected);
    *r.buds.reachable.lock().unwrap() = true;
    r.m.tick(1003); // inside the 5 s back-off
    assert_eq!(r.buds.connects.load(Ordering::SeqCst), 1);
    r.m.tick(1002 + RECONNECT_SECS);
    assert_eq!(r.m.snapshot().connection, Connection::Connected);
    assert_eq!(r.buds.connects.load(Ordering::SeqCst), 2);
}

#[test]
fn setter_sends_and_updates_state() {
    let r = rig();
    r.m.tick(1000);
    r.m.set_anc(AncMode::Max).unwrap();
    r.m.set_eq(3).unwrap();
    r.m.set_gesture(GestureSlot { device: 2, button_id: 1, gesture_type: 2, action: 9 }).unwrap();
    let w = r.buds.writes.lock().unwrap();
    let sent = |cmd: u16, payload: &[u8]| w.iter().any(|m| m.command == cmd && m.payload == payload);
    assert!(sent(CMD_SET_ANC, &[1, 0x01, 0]));
    assert!(sent(CMD_SET_EQ, &[3, 0]));
    assert!(sent(CMD_SET_GESTURE, &[1, 2, 1, 2, 9]));
    drop(w);
    let s = r.m.snapshot();
    assert_eq!((s.anc, s.eq), (Some(0x01), Some(3)));
    assert_eq!(s.gestures[0].action, 9);
    assert!(r.m.set_eq(0x99).is_err());
}

#[test]
fn setter_while_disconnected_errors() {
    let r = rig();
    *r.buds.reachable.lock().unwrap() = false;
    r.m.tick(1000);
    let before = r.m.snapshot();
    assert_eq!(r.m.set_anc(AncMode::Max), Err("not connected".into()));
    assert_eq!(r.m.snapshot(), before);
}

#[test]
fn sleep_timer_pauses_players_once() {
    let r = rig();
    r.m.start_sleep_timer(1, 1000);
    assert_eq!(r.m.snapshot().sleep_timer_ends_at, Some(1060));
    assert_eq!(r.m.snapshot().sleep_timer_minutes, Some(1));
    r.m.tick(1059);
    r.m.tick(1060);
    r.m.tick(1061);
    assert_eq!(r.paused.load(Ordering::SeqCst), 1);
    assert_eq!(r.m.snapshot().sleep_timer_ends_at, None);
    assert_eq!(r.m.snapshot().sleep_timer_minutes, None);
}

#[test]
fn manual_disconnect_stops_reconnect() {
    let r = rig();
    r.m.tick(1000);
    r.m.disconnect();
    r.m.tick(1000 + RECONNECT_SECS * 3);
    assert_eq!(r.m.snapshot().connection, Connection::Disconnected);
    assert!(r.m.connect_to(CLASSIC_MAC.into(), 2000));
    assert_eq!(r.m.snapshot().connection, Connection::Connected);
}

#[test]
fn emits_only_on_change() {
    let r = rig();
    r.m.tick(1000);
    r.m.tick(1001); // first RSSI reading is a real change
    let n = r.sink.states.lock().unwrap().len();
    r.m.tick(1002);
    r.m.tick(1003);
    assert_eq!(r.sink.states.lock().unwrap().len(), n);
}

#[test]
fn background_retries_do_not_flicker() {
    let r = rig();
    *r.buds.reachable.lock().unwrap() = false;
    r.m.tick(1000);
    let first: Vec<Connection> = r.sink.states.lock().unwrap().iter().map(|s| s.connection).collect();
    assert_eq!(first, vec![Connection::Connecting, Connection::Disconnected]);
    r.m.tick(1000 + RECONNECT_SECS);
    r.m.tick(1000 + 2 * RECONNECT_SECS);
    assert_eq!(r.sink.states.lock().unwrap().len(), 2, "retries emitted states");
    *r.buds.reachable.lock().unwrap() = true;
    r.m.tick(1000 + 3 * RECONNECT_SECS);
    assert_eq!(r.m.snapshot().connection, Connection::Connected);
}
