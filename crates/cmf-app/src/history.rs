//! 24 h battery history for the graph. Same JSON format as the Python app
//! (`[{"t":unix,"l":..,"r":..,"c":..}]`) so an existing file keeps working.

use std::fs;
use std::path::PathBuf;

use cmf_core::features::battery::BatteryStatus;
use serde::{Deserialize, Serialize};

pub const MAX_POINTS: usize = 288; // 24 h at 5 min
const MIN_GAP_SECS: u64 = 60;
const WINDOW_SECS: u64 = 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub t: u64,
    pub l: u8,
    pub r: u8,
    pub c: u8,
}

pub struct BatteryHistory {
    path: PathBuf,
}

impl BatteryHistory {
    pub fn new(path: PathBuf) -> Self {
        BatteryHistory { path }
    }

    /// Missing or corrupt file reads as empty.
    fn load(&self) -> Vec<Point> {
        fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn save(&self, points: &[Point]) {
        if let Some(dir) = self.path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_vec(points) {
            let _ = fs::write(&self.path, json);
        }
    }

    /// Appends a reading. Skips all-zero readings and anything within a minute
    /// of the last point. Returns whether a point was written.
    pub fn record(&self, s: &BatteryStatus, now: u64) -> bool {
        if s.left == 0 && s.right == 0 && s.case == 0 {
            return false;
        }
        let mut points = self.load();
        if points.last().is_some_and(|p| now.saturating_sub(p.t) < MIN_GAP_SECS) {
            return false;
        }
        points.push(Point { t: now, l: s.left, r: s.right, c: s.case });
        if points.len() > MAX_POINTS {
            points.drain(..points.len() - MAX_POINTS);
        }
        self.save(&points);
        true
    }

    pub fn last_24h(&self, now: u64) -> Vec<Point> {
        let cutoff = now.saturating_sub(WINDOW_SECS);
        self.load().into_iter().filter(|p| p.t >= cutoff).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp_history() -> BatteryHistory {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cmf-history-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        BatteryHistory::new(dir.join("battery-history.json"))
    }

    fn status(l: u8, r: u8, c: u8) -> BatteryStatus {
        BatteryStatus { left: l, right: r, case: c, ..Default::default() }
    }

    #[test]
    fn records_point() {
        let h = temp_history();
        assert!(h.record(&status(80, 90, 100), 1000));
        assert_eq!(h.last_24h(1000), vec![Point { t: 1000, l: 80, r: 90, c: 100 }]);
    }

    #[test]
    fn dedupes_within_a_minute() {
        let h = temp_history();
        assert!(h.record(&status(80, 90, 100), 1000));
        assert!(!h.record(&status(79, 90, 100), 1059));
        assert!(h.record(&status(79, 90, 100), 1060));
        assert_eq!(h.last_24h(1060).len(), 2);
    }

    #[test]
    fn skips_all_zero() {
        let h = temp_history();
        assert!(!h.record(&status(0, 0, 0), 1000));
        assert!(h.last_24h(1000).is_empty());
    }

    #[test]
    fn trims_to_288() {
        let h = temp_history();
        for i in 0..300u64 {
            h.record(&status(50, 50, 50), 100_000 + i * 60);
        }
        let pts = h.last_24h(100_000 + 299 * 60);
        assert_eq!(pts.len(), MAX_POINTS);
        assert_eq!(pts[0].t, 100_000 + 12 * 60);
    }

    #[test]
    fn last_24h_filters_old() {
        let h = temp_history();
        h.record(&status(50, 50, 50), 1000);
        h.record(&status(40, 40, 40), 1000 + WINDOW_SECS + 60);
        assert_eq!(h.last_24h(1000 + WINDOW_SECS + 60).len(), 1);
    }

    #[test]
    fn corrupt_file_is_empty() {
        let h = temp_history();
        fs::create_dir_all(h.path.parent().unwrap()).unwrap();
        fs::write(&h.path, b"{not json").unwrap();
        assert!(h.last_24h(1000).is_empty());
        assert!(h.record(&status(10, 10, 10), 1000));
        assert_eq!(h.last_24h(1000).len(), 1);
    }

    #[test]
    fn python_format_compatible() {
        let h = temp_history();
        fs::create_dir_all(h.path.parent().unwrap()).unwrap();
        fs::write(&h.path, br#"[{"t": 1, "l": 2, "r": 3, "c": 4}]"#).unwrap();
        assert_eq!(h.last_24h(1), vec![Point { t: 1, l: 2, r: 3, c: 4 }]);
    }
}
