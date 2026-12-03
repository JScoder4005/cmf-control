//! Bluetooth RFCOMM transport for CMF Buds Pro 2.

pub mod device;
pub mod error;
pub mod link;
pub mod session;

pub use device::{is_cmf_device, rssi_to_bars, BtDevice};
pub use error::BtError;
pub use link::{Link, LinkEvent};
pub use session::Session;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{connect, paired_devices, pump, rssi, scan};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{connect, paired_devices, pump, rssi, scan};
