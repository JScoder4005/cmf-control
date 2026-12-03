//! Low-battery notification, once per drop below the threshold.

use cmf_core::features::battery::{is_low_battery, BatteryStatus};

#[derive(Debug, Default)]
pub struct LowBatteryAlert {
    notified: bool,
}

impl LowBatteryAlert {
    /// Returns the message to show, only on the first low reading after a
    /// normal one.
    pub fn check(&mut self, s: &BatteryStatus) -> Option<String> {
        if !is_low_battery(s) {
            self.notified = false;
            return None;
        }
        if self.notified {
            return None;
        }
        self.notified = true;
        let lowest = [s.left, s.right].into_iter().filter(|&v| v > 0).min()?;
        Some(format!("Earbud battery low \u{2014} {lowest}%"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(l: u8, r: u8) -> BatteryStatus {
        BatteryStatus { left: l, right: r, case: 50, ..Default::default() }
    }

    #[test]
    fn notifies_once_until_recovered() {
        let mut a = LowBatteryAlert::default();
        assert_eq!(a.check(&status(15, 90)).as_deref(), Some("Earbud battery low — 15%"));
        assert_eq!(a.check(&status(14, 90)), None);
        assert_eq!(a.check(&status(60, 90)), None);
        assert!(a.check(&status(18, 90)).is_some());
    }

    #[test]
    fn ignores_zero_buds() {
        let mut a = LowBatteryAlert::default();
        assert_eq!(a.check(&status(0, 85)), None);
        assert_eq!(a.check(&status(0, 0)), None);
    }
}
