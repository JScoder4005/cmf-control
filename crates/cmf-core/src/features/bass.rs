//! Bass enhance: on/off plus a level. The wire level is doubled.

use super::need;
use crate::codec::Message;
use crate::constants::*;
use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bass {
    pub enabled: bool,
    pub level: u8,
}

pub fn bass_request() -> Message {
    Message::new(CMD_BASS_GET, vec![])
}

pub fn parse_bass(p: &[u8]) -> Result<Bass, CoreError> {
    need(p, 2, "bass")?;
    Ok(Bass { enabled: p[0] == 0x01, level: p[1] / 2 })
}

pub fn set_bass(enabled: bool, level: u8) -> Message {
    Message::new(CMD_BASS_SET, vec![enabled as u8, level.saturating_mul(2)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse() {
        assert_eq!(bass_request().command, CMD_BASS_GET);
        assert_eq!(parse_bass(&[0x01, 6]), Ok(Bass { enabled: true, level: 3 }));
        assert_eq!(parse_bass(&[0x00, 0]), Ok(Bass { enabled: false, level: 0 }));
        assert!(matches!(parse_bass(&[0x01]), Err(CoreError::ShortPayload { .. })));
    }

    #[test]
    fn set() {
        assert_eq!(set_bass(true, 3), Message::new(CMD_BASS_SET, vec![0x01, 6]));
        assert_eq!(set_bass(false, 0), Message::new(CMD_BASS_SET, vec![0x00, 0]));
        assert_eq!(set_bass(true, 200), Message::new(CMD_BASS_SET, vec![0x01, 0xFF]));
    }
}
