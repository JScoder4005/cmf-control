//! The byte pipe a backend provides. Incoming bytes arrive as `LinkEvent`s on a
//! channel handed to `Session::new`.

use crate::error::BtError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    Data(Vec<u8>),
    Closed,
}

pub trait Link: Send + Sync {
    fn write(&self, bytes: &[u8]) -> Result<(), BtError>;
    fn close(&self);
}
