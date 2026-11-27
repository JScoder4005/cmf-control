//! EQ preset (listening mode). Indices per BudsLink CMFBudsPro2.js.

use super::need;
use crate::codec::Message;
use crate::constants::*;
use crate::error::CoreError;

pub const EQ_CUSTOM: u8 = 0x06;

pub const EQ_PRESETS: [(u8, &str); 7] = [
    (0x00, "Balanced"),
    (0x01, "Rock"),
    (0x02, "Electronic"),
    (0x03, "Pop"),
    (0x04, "Enhance Vocals"),
    (0x05, "Classical"),
    (EQ_CUSTOM, "Custom"),
];

pub fn preset_name(preset: u8) -> Option<&'static str> {
    EQ_PRESETS.iter().find(|(id, _)| *id == preset).map(|(_, name)| *name)
}

pub fn eq_request() -> Message {
    Message::new(CMD_GET_EQ, vec![])
}

pub fn parse_eq(p: &[u8]) -> Result<u8, CoreError> {
    need(p, 1, "EQ")?;
    Ok(p[0])
}

pub fn set_eq(preset: u8) -> Result<Message, CoreError> {
    if preset_name(preset).is_none() {
        return Err(CoreError::UnknownPreset(preset));
    }
    Ok(Message::new(CMD_SET_EQ, vec![preset, 0x00]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_is_a_preset() {
        assert_eq!(EQ_CUSTOM, 0x06);
        assert_eq!(preset_name(EQ_CUSTOM), Some("Custom"));
        assert_eq!(preset_name(0x99), None);
    }

    #[test]
    fn get() {
        assert_eq!(eq_request().command, CMD_GET_EQ);
        assert_eq!(parse_eq(&[0x03]), Ok(0x03));
        assert!(matches!(parse_eq(&[]), Err(CoreError::ShortPayload { .. })));
    }

    #[test]
    fn set() {
        assert_eq!(set_eq(0x03), Ok(Message::new(CMD_SET_EQ, vec![0x03, 0x00])));
        assert_eq!(set_eq(0xFF), Err(CoreError::UnknownPreset(0xFF)));
    }
}
