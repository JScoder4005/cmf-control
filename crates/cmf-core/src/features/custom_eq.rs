//! 3-band custom EQ (bass / mid / treble, ±6 dB). Takes effect only while the EQ
//! preset is `EQ_CUSTOM`. Gains are stored on the buds.
//!
//! Wire format from BudsLink nothingBudsSocket.js setCustomEq/_parseCustomEq:
//! 53-byte payload; [1..5] = -(peak |gain|) as f32 LE (pre-gain to avoid clipping);
//! band gains as f32 LE at offsets 6 / 19 / 32 in order MID, TREBLE, BASS.
//! Remaining bytes are fixed per-band filter params (frequency, Q).

use super::need;
use crate::codec::Message;
use crate::constants::*;
use crate::error::CoreError;

pub const GAIN_MIN: f32 = -6.0;
pub const GAIN_MAX: f32 = 6.0;

const TEMPLATE: [u8; 53] = [
    0x03, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x75, 0x44,
    0xc3, 0xf5, 0x28, 0x3f, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x5a, 0x45, 0x00,
    0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x43, 0xcd, 0xcc,
    0x4c, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];
const TOTAL_OFFSET: usize = 1;
const MID_OFFSET: usize = 6;
const TREBLE_OFFSET: usize = 19;
const BASS_OFFSET: usize = 32;
const MIN_RESPONSE_LEN: usize = 45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CustomEq {
    pub bass: i8,
    pub mid: i8,
    pub treble: i8,
}

fn clamp(v: f32) -> f32 {
    v.clamp(GAIN_MIN, GAIN_MAX)
}

fn put_f32(p: &mut [u8], off: usize, v: f32) {
    p[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn get_f32(p: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]])
}

pub fn build_custom_eq_payload(bass: f32, mid: f32, treble: f32) -> [u8; 53] {
    let (mid, treble, bass) = (clamp(mid), clamp(treble), clamp(bass));
    let peak = mid.abs().max(treble.abs()).max(bass.abs());
    let mut p = TEMPLATE;
    put_f32(&mut p, TOTAL_OFFSET, -peak); // -0.0 when flat, as the official app sends
    put_f32(&mut p, MID_OFFSET, mid);
    put_f32(&mut p, TREBLE_OFFSET, treble);
    put_f32(&mut p, BASS_OFFSET, bass);
    p
}

pub fn parse_custom_eq(p: &[u8]) -> Result<CustomEq, CoreError> {
    need(p, MIN_RESPONSE_LEN, "custom EQ")?;
    // round_ties_even matches Python's round() in the original port
    let band = |off: usize| clamp(get_f32(p, off)).round_ties_even() as i8;
    Ok(CustomEq { bass: band(BASS_OFFSET), mid: band(MID_OFFSET), treble: band(TREBLE_OFFSET) })
}

pub fn custom_eq_request() -> Message {
    Message::new(CMD_CUSTOM_EQ_GET, vec![])
}

pub fn set_custom_eq(bass: f32, mid: f32, treble: f32) -> Message {
    Message::new(CMD_CUSTOM_EQ_SET, build_custom_eq_payload(bass, mid, treble).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Captured from BudsLink setCustomEq() with all gains at 0.
    const FLAT_PAYLOAD: [u8; 53] = [
        0x03, 0x00, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x75, 0x44,
        0xc3, 0xf5, 0x28, 0x3f, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x5a, 0x45, 0x00,
        0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x43, 0xcd, 0xcc,
        0x4c, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    fn f(b: &[u8], off: usize) -> f32 {
        f32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    #[test]
    fn flat_payload_matches_budslink() {
        assert_eq!(build_custom_eq_payload(0.0, 0.0, 0.0), FLAT_PAYLOAD);
    }

    #[test]
    fn payload_band_order_is_mid_treble_bass() {
        let p = build_custom_eq_payload(4.0, -2.0, 1.0);
        assert_eq!(f(&p, 6), -2.0);
        assert_eq!(f(&p, 19), 1.0);
        assert_eq!(f(&p, 32), 4.0);
    }

    #[test]
    fn payload_total_is_negative_peak_gain() {
        assert_eq!(f(&build_custom_eq_payload(-5.0, 3.0, 0.0), 1), -5.0);
    }

    #[test]
    fn payload_clamps_out_of_range() {
        let p = build_custom_eq_payload(99.0, -99.0, 0.0);
        assert_eq!(f(&p, 32), GAIN_MAX);
        assert_eq!(f(&p, 6), GAIN_MIN);
    }

    #[test]
    fn parse_roundtrip() {
        let p = build_custom_eq_payload(6.0, -3.0, 2.0);
        assert_eq!(parse_custom_eq(&p), Ok(CustomEq { bass: 6, mid: -3, treble: 2 }));
    }

    #[test]
    fn parse_short_payload_errors() {
        assert!(matches!(parse_custom_eq(&[3; 10]), Err(CoreError::ShortPayload { .. })));
    }

    #[test]
    fn messages() {
        assert_eq!(custom_eq_request(), Message::new(CMD_CUSTOM_EQ_GET, vec![]));
        assert_eq!(
            set_custom_eq(2.0, 0.0, -1.0),
            Message::new(CMD_CUSTOM_EQ_SET, build_custom_eq_payload(2.0, 0.0, -1.0).to_vec())
        );
    }
}
