//! Noise control. Values per BudsLink CMFBudsPro2.js noiseControl.

use super::need;
use crate::codec::Message;
use crate::constants::*;
use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum AncMode {
    Max = 0x01,
    Medium = 0x02,
    Light = 0x03,
    Adaptive = 0x04,
    Off = 0x05,
    Transparency = 0x07,
}

impl AncMode {
    pub fn from_byte(b: u8) -> Option<AncMode> {
        Some(match b {
            0x01 => AncMode::Max,
            0x02 => AncMode::Medium,
            0x03 => AncMode::Light,
            0x04 => AncMode::Adaptive,
            0x05 => AncMode::Off,
            0x07 => AncMode::Transparency,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            AncMode::Off => "Off",
            AncMode::Transparency => "Transparency",
            AncMode::Light => "Light ANC",
            AncMode::Medium => "Medium ANC",
            AncMode::Max => "Max ANC",
            AncMode::Adaptive => "Adaptive",
        }
    }
}

pub fn anc_request() -> Message {
    Message::new(CMD_GET_ANC, vec![])
}

/// Payload is repeated 3-byte tuples `(type, value, pad)`; type 1 is the mode.
/// Returns the raw byte so values we don't know yet still come through.
pub fn parse_anc(p: &[u8]) -> Result<u8, CoreError> {
    need(p, 1, "ANC")?;
    let mode = p.as_chunks::<3>().0.iter().find(|t| t[0] == 1).map(|t| t[1]);
    Ok(mode.unwrap_or(p[0]))
}

pub fn set_anc(mode: AncMode) -> Message {
    Message::new(CMD_SET_ANC, vec![1, mode as u8, 0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tuple_payload() {
        assert_eq!(anc_request().command, CMD_GET_ANC);
        assert_eq!(parse_anc(&[1, 0x07, 0]), Ok(0x07));
        assert_eq!(parse_anc(&[2, 0x09, 0, 1, 0x03, 0]), Ok(0x03));
    }

    #[test]
    fn falls_back_to_first_byte() {
        assert_eq!(parse_anc(&[0x05]), Ok(0x05));
    }

    #[test]
    fn unknown_value_passes_through() {
        assert_eq!(parse_anc(&[1, 0x99, 0]), Ok(0x99));
        assert_eq!(AncMode::from_byte(0x99), None);
    }

    #[test]
    fn empty_payload_errors() {
        assert!(matches!(parse_anc(&[]), Err(CoreError::ShortPayload { .. })));
    }

    #[test]
    fn set_sends_tuple() {
        assert_eq!(set_anc(AncMode::Max), Message::new(CMD_SET_ANC, vec![1, 0x01, 0]));
        assert_eq!(set_anc(AncMode::Transparency), Message::new(CMD_SET_ANC, vec![1, 0x07, 0]));
    }

    #[test]
    fn labels() {
        assert_eq!(AncMode::from_byte(0x03).map(AncMode::label), Some("Light ANC"));
        assert_eq!(AncMode::Off.label(), "Off");
    }
}
