//! On/off settings: game mode (low latency), in-ear detection, spatial audio.

use super::need;
use crate::codec::Message;
use crate::constants::*;
use crate::error::CoreError;

pub fn game_mode_request() -> Message {
    Message::new(CMD_LATENCY_GET, vec![])
}

pub fn parse_game_mode(p: &[u8]) -> Result<bool, CoreError> {
    need(p, 1, "game mode")?;
    Ok(p[0] == 0x01)
}

pub fn set_game_mode(enable: bool) -> Message {
    Message::new(CMD_LATENCY_SET, vec![if enable { 0x01 } else { 0x02 }, 0x00])
}

pub fn in_ear_request() -> Message {
    Message::new(CMD_IN_EAR_GET, vec![])
}

pub fn parse_in_ear(p: &[u8]) -> Result<bool, CoreError> {
    need(p, 3, "in-ear")?;
    Ok(p[2] == 0x01)
}

pub fn set_in_ear(enable: bool) -> Message {
    Message::new(CMD_IN_EAR_SET, vec![0x01, 0x01, enable as u8])
}

pub fn spatial_request() -> Message {
    Message::new(CMD_SPATIAL_GET, vec![])
}

pub fn parse_spatial(p: &[u8]) -> Result<bool, CoreError> {
    need(p, 1, "spatial audio")?;
    Ok(p[0] == 0x01)
}

pub fn set_spatial(enable: bool) -> Message {
    Message::new(CMD_SPATIAL_SET, vec![enable as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_mode() {
        assert_eq!(game_mode_request().command, CMD_LATENCY_GET);
        assert_eq!(parse_game_mode(&[0x01]), Ok(true));
        assert_eq!(parse_game_mode(&[0x02]), Ok(false));
        assert!(matches!(parse_game_mode(&[]), Err(CoreError::ShortPayload { .. })));
        assert_eq!(set_game_mode(true), Message::new(CMD_LATENCY_SET, vec![0x01, 0x00]));
        assert_eq!(set_game_mode(false), Message::new(CMD_LATENCY_SET, vec![0x02, 0x00]));
    }

    #[test]
    fn in_ear() {
        assert_eq!(in_ear_request().command, CMD_IN_EAR_GET);
        assert_eq!(parse_in_ear(&[1, 1, 1]), Ok(true));
        assert_eq!(parse_in_ear(&[1, 1, 0]), Ok(false));
        assert!(matches!(parse_in_ear(&[1, 1]), Err(CoreError::ShortPayload { .. })));
        assert_eq!(set_in_ear(true), Message::new(CMD_IN_EAR_SET, vec![1, 1, 1]));
        assert_eq!(set_in_ear(false), Message::new(CMD_IN_EAR_SET, vec![1, 1, 0]));
    }

    #[test]
    fn spatial() {
        assert_eq!(spatial_request().command, CMD_SPATIAL_GET);
        assert_eq!(parse_spatial(&[1]), Ok(true));
        assert_eq!(parse_spatial(&[0]), Ok(false));
        assert!(matches!(parse_spatial(&[]), Err(CoreError::ShortPayload { .. })));
        assert_eq!(set_spatial(true), Message::new(CMD_SPATIAL_SET, vec![1]));
        assert_eq!(set_spatial(false), Message::new(CMD_SPATIAL_SET, vec![0]));
    }
}
