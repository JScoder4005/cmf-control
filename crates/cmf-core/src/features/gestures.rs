//! Tap/hold gesture remapping per bud.

use crate::codec::Message;
use crate::constants::*;

pub const ACTIONS: [(u8, &str); 8] = [
    (0x01, "None"),
    (0x02, "Play/Pause"),
    (0x08, "Prev Track"),
    (0x09, "Next Track"),
    (0x0B, "Voice Assistant"),
    (0x12, "Volume Up"),
    (0x13, "Volume Down"),
    (0x0A, "Noise Control"),
];

pub const GESTURE_TYPES: [(u8, &str); 3] = [(0x02, "Double Tap"), (0x03, "Triple Tap"), (0x07, "Hold")];

/// (label, device, button_id, gesture_type)
pub const SLOTS: [(&str, u8, u8, u8); 6] = [
    ("Left Double", 0x02, 0x01, 0x02),
    ("Left Triple", 0x02, 0x01, 0x03),
    ("Left Hold", 0x02, 0x01, 0x07),
    ("Right Double", 0x03, 0x01, 0x02),
    ("Right Triple", 0x03, 0x01, 0x03),
    ("Right Hold", 0x03, 0x01, 0x07),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GestureSlot {
    pub device: u8,
    pub button_id: u8,
    pub gesture_type: u8,
    pub action: u8,
}

pub fn gestures_request() -> Message {
    Message::new(CMD_GET_GESTURE, vec![])
}

/// Count byte, then 4-byte slots. A truncated trailing slot is dropped.
pub fn parse_gestures(p: &[u8]) -> Vec<GestureSlot> {
    let Some((&count, rest)) = p.split_first() else {
        return Vec::new();
    };
    rest.as_chunks::<4>().0.iter()
        .take(count as usize)
        .map(|c| GestureSlot { device: c[0], button_id: c[1], gesture_type: c[2], action: c[3] })
        .collect()
}

pub fn set_gesture(device: u8, button_id: u8, gesture_type: u8, action: u8) -> Message {
    Message::new(CMD_SET_GESTURE, vec![0x01, device, button_id, gesture_type, action])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(t: (u8, u8, u8, u8)) -> GestureSlot {
        GestureSlot { device: t.0, button_id: t.1, gesture_type: t.2, action: t.3 }
    }

    #[test]
    fn parses_all_slots() {
        assert_eq!(gestures_request().command, CMD_GET_GESTURE);
        let p = [2, 0x02, 0x01, 0x02, 0x02, 0x03, 0x01, 0x07, 0x0A];
        assert_eq!(
            parse_gestures(&p),
            vec![slot((0x02, 0x01, 0x02, 0x02)), slot((0x03, 0x01, 0x07, 0x0A))]
        );
    }

    #[test]
    fn empty_payload_is_empty() {
        assert!(parse_gestures(&[]).is_empty());
    }

    #[test]
    fn truncated_slot_ignored() {
        let p = [2, 0x02, 0x01, 0x02, 0x02, 0x03, 0x01];
        assert_eq!(parse_gestures(&p), vec![slot((0x02, 0x01, 0x02, 0x02))]);
    }

    #[test]
    fn set_sends_correct_bytes() {
        assert_eq!(
            set_gesture(0x03, 0x01, 0x02, 0x09),
            Message::new(CMD_SET_GESTURE, vec![0x01, 0x03, 0x01, 0x02, 0x09])
        );
    }
}
