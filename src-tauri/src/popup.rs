//! Reconnect toast (Python `ConnectPopup`): shown top-centre when the buds come
//! back after the first connection, hidden again after a few seconds.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use cmf_app::state::Connection;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

const LABEL: &str = "popup";
const SHOW_EVENT: &str = "popup-show";
/// Slide-in + 3.5 s hold + slide-out (see src/Popup.tsx).
const VISIBLE_FOR: Duration = Duration::from_millis(4300);
const TOP_MARGIN: f64 = 8.0;

/// Decides when a state change is a reconnect worth announcing.
#[derive(Default)]
pub struct ReconnectWatch {
    inner: Mutex<(Connection, bool)>, // (last connection, ever connected)
}

impl ReconnectWatch {
    /// True on a transition into Connected that isn't the first one.
    pub fn is_reconnect(&self, now: Connection) -> bool {
        let mut g = self.inner.lock().unwrap();
        let (last, ever) = *g;
        let became = now == Connection::Connected && last != Connection::Connected;
        *g = (now, ever || now == Connection::Connected);
        became && ever
    }
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn show(app: &AppHandle) {
    let Some(w) = app.get_webview_window(LABEL) else {
        return;
    };
    if let (Ok(Some(mon)), Ok(size)) = (w.primary_monitor(), w.outer_size()) {
        let area = mon.work_area();
        let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
        let y = area.position.y + (TOP_MARGIN * mon.scale_factor()) as i32;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
    let _ = app.emit_to(LABEL, SHOW_EVENT, ());
    // Only the latest show hides the window.
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(VISIBLE_FOR);
        if GENERATION.load(Ordering::SeqCst) == gen {
            if let Some(w) = app.get_webview_window(LABEL) {
                let _ = w.hide();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reconnects_count() {
        let w = ReconnectWatch::default();
        assert!(!w.is_reconnect(Connection::Connecting));
        assert!(!w.is_reconnect(Connection::Connected)); // first connect at launch
        assert!(!w.is_reconnect(Connection::Connected)); // no transition
        assert!(!w.is_reconnect(Connection::Disconnected));
        assert!(!w.is_reconnect(Connection::Connecting));
        assert!(w.is_reconnect(Connection::Connected)); // case opened again
    }
}
