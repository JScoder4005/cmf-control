//! Battery levels. Same payload for the `CMD_BATTERY` response and the
//! unsolicited `CMD_BATTERY_NOTIFY`: count byte, then `(key, value)` pairs where
//! key 2 = left, 3 = right, 4 = case; value bits 0-6 = level, bit 7 = charging.

use super::need;
use crate::codec::Message;
use crate::constants::*;
use crate::error::CoreError;

pub const LOW_BATTERY_THRESHOLD: u8 = 20;

const KEY_LEFT: u8 = 2;
const KEY_RIGHT: u8 = 3;
const KEY_CASE: u8 = 4;
const LEVEL_MASK: u8 = 0x7F;
const CHARGING_MASK: u8 = 0x80;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct BatteryStatus {
    pub left: u8,
    pub right: u8,
    pub case: u8,
    pub left_charging: bool,
    pub right_charging: bool,
    pub case_charging: bool,
}

pub fn battery_request() -> Message {
    Message::new(CMD_BATTERY, vec![])
}

pub fn parse_battery(p: &[u8]) -> Result<BatteryStatus, CoreError> {
    need(p, 2, "battery")?;
    let mut s = BatteryStatus::default();
    for pair in p[1..].as_chunks::<2>().0 {
        let (level, charging) = (pair[1] & LEVEL_MASK, pair[1] & CHARGING_MASK != 0);
        match pair[0] {
            KEY_LEFT => (s.left, s.left_charging) = (level, charging),
            KEY_RIGHT => (s.right, s.right_charging) = (level, charging),
            KEY_CASE => (s.case, s.case_charging) = (level, charging),
            _ => {}
        }
    }
    Ok(s)
}

/// A bud reporting 0 is out of the case or not worn, so it is ignored.
pub fn is_low_battery(s: &BatteryStatus) -> bool {
    [s.left, s.right]
        .into_iter()
        .filter(|&v| v > 0)
        .min()
        .is_some_and(|v| v <= LOW_BATTERY_THRESHOLD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_payload() {
        assert_eq!(battery_request().command, CMD_BATTERY);
        assert_eq!(
            parse_battery(&[3, 2, 87, 3, 91, 4, 100]),
            Ok(BatteryStatus { left: 87, right: 91, case: 100, ..Default::default() })
        );
    }

    #[test]
    fn charging_bit() {
        let s = parse_battery(&[1, 2, 0xD7]).unwrap();
        assert_eq!((s.left, s.left_charging), (87, true));
    }

    #[test]
    fn short_payload_errors() {
        assert!(matches!(parse_battery(&[87]), Err(CoreError::ShortPayload { .. })));
    }

    #[test]
    fn odd_trailing_byte_ignored() {
        assert_eq!(parse_battery(&[1, 2, 50, 3]).unwrap().left, 50);
    }

    #[test]
    fn low_battery() {
        let s = |left, right, case| BatteryStatus { left, right, case, ..Default::default() };
        assert!(is_low_battery(&s(15, 90, 50)));
        assert!(!is_low_battery(&s(80, 90, 5)));
        assert!(!is_low_battery(&s(0, 85, 50)));
        assert!(!is_low_battery(&s(0, 0, 50)));
        assert!(is_low_battery(&s(20, 90, 50)));
    }
}
