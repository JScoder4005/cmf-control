use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("packet too short: {0} bytes")]
    TooShort(usize),
    #[error("bad SOF: {0:#04x}")]
    BadSof(u8),
    #[error("payload too large: {0}")]
    PayloadTooLarge(usize),
    #[error("packet truncated")]
    Truncated,
    #[error("CRC bytes missing")]
    CrcMissing,
    #[error("{what} response too short: {got} bytes")]
    ShortPayload { what: &'static str, got: usize },
    #[error("unknown EQ preset: {0:#04x}")]
    UnknownPreset(u8),
}
