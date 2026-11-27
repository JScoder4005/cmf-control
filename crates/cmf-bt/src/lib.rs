//! Bluetooth RFCOMM transport for CMF Buds Pro 2.

pub mod device;
pub mod error;
pub mod link;
pub mod session;

pub use device::{is_cmf_device, rssi_to_bars, BtDevice};
pub use error::BtError;
pub use link::{Link, LinkEvent};
pub use session::Session;
