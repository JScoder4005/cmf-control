//! Packet codec matching Nothing SmartCenter Message.java wire format.
//!
//! Wire layout (little-endian):
//!   [0]     SOF      = 0x55
//!   [1:3]   control  (bits 0-4 rsp_code, 5 crc, 6 multiframe, 8-11 device type)
//!   [3:5]   command
//!   [5:7]   length   (payload byte count)
//!   [7]     fsn      (frame sequence number)
//!   [8:8+n] payload
//!   [8+n:+2] crc     CRC-16/ARC (poly 0xA001, init 0xFFFF), if control bit 5 set

use crate::constants::*;
use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub command: u16,
    pub payload: Vec<u8>,
    pub device_type: u8,
    pub fsn: u8,
    pub crc: bool,
    /// 0 = request / success, non-zero = error.
    pub rsp_code: u8,
    /// CRC bytes as received (decode only). Not validated yet: the buds appear to
    /// compute it over the payload only (spikes/macos-rfcomm/FINDINGS.md).
    pub rx_crc: Option<u16>,
}

impl Message {
    pub fn new(command: u16, payload: impl Into<Vec<u8>>) -> Self {
        Message {
            command,
            payload: payload.into(),
            device_type: DEVICE_TYPE_CORSOLA,
            fsn: 0,
            crc: true,
            rsp_code: 0,
            rx_crc: None,
        }
    }

    pub fn is_request(&self) -> bool {
        self.rsp_code == 0
    }

    pub fn wire_size(&self) -> usize {
        HEADER_LEN + self.payload.len() + if self.crc { 2 } else { 0 }
    }

    /// Responses echo the request command with bit 15 cleared (0xC007 -> 0x4007).
    pub fn matches_request(&self, request_cmd: u16) -> bool {
        (self.command & 0x7FFF) == (request_cmd & 0x7FFF)
    }

    /// For a decoded frame: does the received CRC match CRC-16 over the payload?
    /// The buds compute it over the payload only (confirmed on 10/10 real frames).
    /// `None` when the frame carried no CRC.
    pub fn crc_valid(&self) -> Option<bool> {
        self.rx_crc.map(|c| c == crc16(&self.payload))
    }

    pub fn encode(&self) -> Result<Vec<u8>, CoreError> {
        if self.payload.len() > MAX_PAYLOAD {
            return Err(CoreError::PayloadTooLarge(self.payload.len()));
        }
        let mut ctrl = (self.rsp_code as u16) & 0x1F;
        if self.crc {
            ctrl |= CTRL_CRC;
        }
        ctrl |= CTRL_MULTIFRAME;
        ctrl |= ((self.device_type as u16) & 0xF) << 8;

        let mut out = Vec::with_capacity(self.wire_size());
        out.push(SOF);
        out.extend_from_slice(&ctrl.to_le_bytes());
        out.extend_from_slice(&self.command.to_le_bytes());
        out.extend_from_slice(&(self.payload.len() as u16).to_le_bytes());
        out.push(self.fsn);
        out.extend_from_slice(&self.payload);
        if self.crc {
            let crc = crc16(&out);
            out.extend_from_slice(&crc.to_le_bytes());
        }
        Ok(out)
    }

    /// Decodes one frame from the start of `data`. The CRC is required when the
    /// control bit says so but not validated: the device's variant isn't pinned yet.
    pub fn decode(data: &[u8]) -> Result<Message, CoreError> {
        if data.len() < HEADER_LEN {
            return Err(CoreError::TooShort(data.len()));
        }
        if data[0] != SOF {
            return Err(CoreError::BadSof(data[0]));
        }
        let ctrl = u16::from_le_bytes([data[1], data[2]]);
        let command = u16::from_le_bytes([data[3], data[4]]);
        let length = u16::from_le_bytes([data[5], data[6]]) as usize;
        let fsn = data[7];
        if length > MAX_PAYLOAD {
            return Err(CoreError::PayloadTooLarge(length));
        }
        let end = HEADER_LEN + length;
        if data.len() < end {
            return Err(CoreError::Truncated);
        }
        let crc = ctrl & CTRL_CRC != 0;
        if crc && data.len() < end + 2 {
            return Err(CoreError::CrcMissing);
        }
        Ok(Message {
            command,
            payload: data[HEADER_LEN..end].to_vec(),
            device_type: ((ctrl >> 8) & 0xF) as u8,
            fsn,
            crc,
            rsp_code: (ctrl & 0x1F) as u8,
            rx_crc: crc.then(|| u16::from_le_bytes([data[end], data[end + 1]])),
        })
    }
}

/// CRC-16/ARC variant used by Message.java: poly 0xA001 (reflected), init 0xFFFF.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= byte as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_roundtrip() {
        let msg = Message::new(CMD_BATTERY, vec![]);
        let decoded = Message::decode(&msg.encode().unwrap()).unwrap();
        assert_eq!(decoded.command, msg.command);
        assert_eq!(decoded.payload, msg.payload);
        assert!(decoded.is_request());
    }

    #[test]
    fn encode_starts_with_sof() {
        assert_eq!(Message::new(CMD_BATTERY, vec![]).encode().unwrap()[0], SOF);
    }

    #[test]
    fn encode_known_bytes() {
        let b = Message::new(CMD_BATTERY, vec![]).encode().unwrap();
        assert_eq!(&b[..8], &[0x55, 0x60, 0x01, 0x07, 0xC0, 0x00, 0x00, 0x00]);
        assert_eq!(b.len(), 10);
    }

    #[test]
    fn encode_with_payload_roundtrip() {
        let msg = Message::new(CMD_GET_ANC, vec![0x01, 0x01, 0x00]);
        let decoded = Message::decode(&msg.encode().unwrap()).unwrap();
        assert_eq!(decoded.command, CMD_GET_ANC);
        assert_eq!(decoded.payload, vec![0x01, 0x01, 0x00]);
    }

    #[test]
    fn decode_bad_sof() {
        let mut data = Message::new(CMD_BATTERY, vec![]).encode().unwrap();
        data[0] = 0x00;
        assert_eq!(Message::decode(&data), Err(CoreError::BadSof(0)));
    }

    #[test]
    fn decode_crc_not_validated() {
        // Device uses a CRC variant we haven't pinned: decode accepts without validating.
        let mut data = Message::new(CMD_BATTERY, vec![0x01]).encode().unwrap();
        *data.last_mut().unwrap() ^= 0xFF;
        assert_eq!(Message::decode(&data).unwrap().command, CMD_BATTERY);
    }

    #[test]
    fn decode_too_short() {
        assert_eq!(Message::decode(&[SOF, 0x20, 0x00]), Err(CoreError::TooShort(3)));
    }

    #[test]
    fn empty_payload() {
        let msg = Message::new(CMD_BATTERY, vec![]);
        assert!(Message::decode(&msg.encode().unwrap()).unwrap().payload.is_empty());
    }

    #[test]
    fn decode_truncated_payload() {
        // claims 5 bytes of payload but provides only 2
        let mut data = vec![SOF, CTRL_CRC as u8, 0x00, 0x07, 0xC0, 0x05, 0x00, 0x00];
        data.extend_from_slice(&[0x01, 0x02]);
        assert_eq!(Message::decode(&data), Err(CoreError::Truncated));
    }

    #[test]
    fn decode_crc_missing() {
        let data = Message::new(CMD_BATTERY, vec![]).encode().unwrap();
        assert_eq!(Message::decode(&data[..9]), Err(CoreError::CrcMissing));
    }

    #[test]
    fn encode_payload_too_large() {
        let msg = Message::new(CMD_BATTERY, vec![0; MAX_PAYLOAD + 1]);
        assert_eq!(msg.encode(), Err(CoreError::PayloadTooLarge(MAX_PAYLOAD + 1)));
    }

    #[test]
    fn crc_valid_on_real_battery_frame() {
        // captured from CMF Buds Pro 2 firmware 1.0.1, 2026-11-28
        let frame = [0x55, 0x60, 0x01, 0x07, 0x40, 0x05, 0x00, 0x00, 0x02, 0x02, 0x64, 0x03, 0x64, 0x1c, 0xbc];
        let mut m = Message::decode(&frame).unwrap();
        assert_eq!(m.crc_valid(), Some(true));
        m.rx_crc = Some(0x0000);
        assert_eq!(m.crc_valid(), Some(false));
        assert_eq!(Message::new(CMD_BATTERY, vec![]).crc_valid(), None);
    }

    #[test]
    fn crc16_empty_is_ffff() {
        assert_eq!(crc16(&[]), 0xFFFF);
    }

    #[test]
    fn crc16_matches_arc_check_value() {
        // CRC-16 poly 0xA001 init 0xFFFF (CRC-16/MODBUS) check value for "123456789"
        assert_eq!(crc16(b"123456789"), 0x4B37);
    }

    #[test]
    fn wire_size_matches_encoded_len() {
        let with = Message::new(CMD_BATTERY, vec![1, 2]);
        assert_eq!(with.encode().unwrap().len(), with.wire_size());
        let without = Message { crc: false, ..Message::new(CMD_BATTERY, vec![1, 2]) };
        assert_eq!(without.encode().unwrap().len(), without.wire_size());
    }

    #[test]
    fn response_matches_request() {
        let resp = Message::new(0x4007, vec![]);
        assert!(resp.matches_request(CMD_BATTERY));
        assert!(!resp.matches_request(CMD_GET_ANC));
    }

    #[test]
    fn decode_reads_rsp_code_and_device_type() {
        let msg = Message { rsp_code: 3, fsn: 9, ..Message::new(CMD_BATTERY, vec![]) };
        let d = Message::decode(&msg.encode().unwrap()).unwrap();
        assert_eq!((d.rsp_code, d.device_type, d.fsn), (3, DEVICE_TYPE_CORSOLA, 9));
        assert!(!d.is_request());
    }
}
