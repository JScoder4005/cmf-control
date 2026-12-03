//! Turns a raw RFCOMM byte stream into frames. Reads can split a frame or carry
//! several; stray bytes or a corrupt header are skipped so the stream resyncs on
//! the next SOF instead of stalling.

use crate::codec::Message;
use crate::constants::*;

#[derive(Debug, Default)]
pub struct FrameReader {
    buf: Vec<u8>,
}

impl FrameReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `bytes` and returns every complete frame now available, in order.
    /// A partial frame at the end stays buffered for the next push.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Message> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            match self.buf.iter().position(|&b| b == SOF) {
                Some(i) => {
                    self.buf.drain(..i);
                }
                None => {
                    self.buf.clear();
                    break;
                }
            }
            if self.buf.len() < HEADER_LEN {
                break;
            }
            let ctrl = u16::from_le_bytes([self.buf[1], self.buf[2]]);
            let length = u16::from_le_bytes([self.buf[5], self.buf[6]]) as usize;
            if length > MAX_PAYLOAD {
                // Corrupt header: drop this SOF and resync on the next one.
                self.buf.drain(..1);
                continue;
            }
            let size = HEADER_LEN + length + if ctrl & CTRL_CRC != 0 { 2 } else { 0 };
            if self.buf.len() < size {
                break;
            }
            if let Ok(msg) = Message::decode(&self.buf[..size]) {
                out.push(msg);
            }
            self.buf.drain(..size);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(cmd: u16, payload: &[u8]) -> Vec<u8> {
        Message::new(cmd, payload.to_vec()).encode().unwrap()
    }

    fn cmds(msgs: &[Message]) -> Vec<u16> {
        msgs.iter().map(|m| m.command).collect()
    }

    #[test]
    fn single_frame_in_one_push() {
        let mut r = FrameReader::new();
        let out = r.push(&frame(0x4007, &[3, 2, 87]));
        assert_eq!(cmds(&out), vec![0x4007]);
        assert_eq!(out[0].payload, vec![3, 2, 87]);
    }

    #[test]
    fn frame_split_across_pushes() {
        let f = frame(0x4007, &[1, 2, 3]);
        for split in [3, f.len() - 1] {
            let mut r = FrameReader::new();
            assert!(r.push(&f[..split]).is_empty());
            assert_eq!(cmds(&r.push(&f[split..])), vec![0x4007]);
        }
    }

    #[test]
    fn two_frames_in_one_push() {
        let mut bytes = frame(0x4007, &[1]);
        bytes.extend(frame(0x401E, &[1, 5, 0]));
        let mut r = FrameReader::new();
        assert_eq!(cmds(&r.push(&bytes)), vec![0x4007, 0x401E]);
    }

    #[test]
    fn skips_garbage_before_sof() {
        let mut bytes = vec![0x00, 0xFF];
        bytes.extend(frame(0x4007, &[]));
        let mut r = FrameReader::new();
        assert_eq!(cmds(&r.push(&bytes)), vec![0x4007]);
    }

    #[test]
    fn skips_frame_with_oversized_length() {
        // header claiming a 0xFFFF-byte payload, then a valid frame
        let mut bytes = vec![SOF, 0x60, 0x01, 0x07, 0xC0, 0xFF, 0xFF, 0x00];
        bytes.extend(frame(0x401F, &[2]));
        let mut r = FrameReader::new();
        assert_eq!(cmds(&r.push(&bytes)), vec![0x401F]);
    }

    #[test]
    fn partial_tail_kept() {
        let f = frame(0x4007, &[9, 9, 9, 9]);
        let half = f.len() / 2;
        let mut r = FrameReader::new();
        assert!(r.push(&f[..half]).is_empty());
        let out = r.push(&f[half..]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].payload, vec![9, 9, 9, 9]);
    }

    #[test]
    fn frame_without_crc() {
        let f = Message { crc: false, ..Message::new(0x4007, vec![7]) }.encode().unwrap();
        let mut r = FrameReader::new();
        let out = r.push(&f);
        assert_eq!(out.len(), 1);
        assert!(!out[0].crc);
    }
}
