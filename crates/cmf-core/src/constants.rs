//! Protocol constants. Values verified in the Python port (`cmf_control/protocol/constants.py`)
//! from APK decompilation and BudsLink.

// Framing: SOF, control(2), command(2), length(2), fsn(1), payload(n), crc(2 if crc bit set)
pub const SOF: u8 = 0x55;
pub const MAX_PAYLOAD: usize = 512;
pub const HEADER_LEN: usize = 8;

pub const CTRL_CRC: u16 = 0x20; // bit 5
pub const CTRL_MULTIFRAME: u16 = 0x40; // bit 6, BudsLink always sets it
pub const DEVICE_TYPE_CORSOLA: u8 = 1; // CMF Buds Pro 2

// Requests have bit 15 set; responses echo the command with bit 15 cleared.
pub const CMD_FIRMWARE_VERSION: u16 = 0xC001;
pub const CMD_DEVICE_CONFIG: u16 = 0xC006;
pub const CMD_BATTERY: u16 = 0xC007;
pub const CMD_IN_EAR_GET: u16 = 0xC00E;
pub const CMD_IN_EAR_SET: u16 = 0xF004;
pub const CMD_GET_GESTURE: u16 = 0xC018;
pub const CMD_SET_GESTURE: u16 = 0xF003;
pub const CMD_GET_ANC: u16 = 0xC01E;
pub const CMD_SET_ANC: u16 = 0xF00F;
pub const CMD_GET_EQ: u16 = 0xC01F;
pub const CMD_SET_EQ: u16 = 0xF01D; // LISTENING_MODE_SET
pub const CMD_LATENCY_GET: u16 = 0xC041;
pub const CMD_LATENCY_SET: u16 = 0xF040;
pub const CMD_CUSTOM_EQ_GET: u16 = 0xC044;
pub const CMD_CUSTOM_EQ_SET: u16 = 0xF041;
pub const CMD_BASS_GET: u16 = 0xC04E;
pub const CMD_BASS_SET: u16 = 0xF051;
pub const CMD_SPATIAL_GET: u16 = 0xC04F;
pub const CMD_SPATIAL_SET: u16 = 0xF052;
pub const CMD_BATTERY_NOTIFY: u16 = 0xE001;
pub const CMD_NOISE_NOTIFY: u16 = 0xE003;

/// RFCOMM service UUID advertised over SDP.
pub const NOTHING_UUID: &str = "aeac4a03-dff5-498f-843a-34487cf133eb";
pub const CLASSIC_MAC: &str = "2C:BE:EE:F0:00:3C";
pub const RECV_TIMEOUT_MS: u64 = 2000;
pub const CONNECT_TIMEOUT_MS: u64 = 5000;
