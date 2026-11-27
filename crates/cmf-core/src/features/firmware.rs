//! Firmware version string.

use crate::codec::Message;
use crate::constants::*;

pub fn firmware_request() -> Message {
    Message::new(CMD_FIRMWARE_VERSION, vec![])
}

/// ASCII version string; non-ASCII bytes dropped, NULs and whitespace trimmed.
/// Falls back to hex when nothing printable is left, and "—" when empty.
pub fn parse_firmware(p: &[u8]) -> String {
    if p.is_empty() {
        return "\u{2014}".to_string();
    }
    let ascii: String = p.iter().filter(|b| b.is_ascii()).map(|&b| b as char).collect();
    let s = ascii.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    if s.is_empty() {
        p.iter().map(|b| format!("{b:02x}")).collect()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(firmware_request().command, CMD_FIRMWARE_VERSION);
        assert_eq!(parse_firmware(b"1.0.2.3\0"), "1.0.2.3");
        assert_eq!(parse_firmware(b""), "\u{2014}");
        assert_eq!(parse_firmware(&[0xFF, 0xFE]), "fffe");
    }
}
