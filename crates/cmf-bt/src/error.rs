use cmf_core::CoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BtError {
    #[error("not connected")]
    NotConnected,
    #[error("connection closed by device")]
    Closed,
    #[error("timed out waiting for {0}")]
    Timeout(&'static str),
    #[error("device not found: {0}")]
    DeviceNotFound(String),
    #[error("{0}")]
    Os(String),
    #[error(transparent)]
    Protocol(#[from] CoreError),
    #[error("Bluetooth is not supported on this platform")]
    Unsupported,
}
