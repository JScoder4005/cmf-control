//! CMF Buds Pro 2 wire protocol: packet codec, stream reader and per-feature
//! request builders / response parsers. Pure: no I/O, no OS dependencies.

pub mod codec;
pub mod constants;
pub mod error;
pub mod features;
pub mod reader;

pub use codec::{crc16, Message};
pub use error::CoreError;
pub use reader::FrameReader;
