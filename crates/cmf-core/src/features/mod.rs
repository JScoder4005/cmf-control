//! Per-feature request builders and response parsers. Getters come as a
//! `*_request()` returning the `Message` to send plus a `parse_*` taking the
//! response payload; setters return the `Message` to send.

pub mod anc;
pub mod bass;
pub mod battery;
pub mod custom_eq;
pub mod eq;
pub mod firmware;
pub mod gestures;
pub mod toggles;

use crate::error::CoreError;

pub(crate) fn need(p: &[u8], min: usize, what: &'static str) -> Result<(), CoreError> {
    if p.len() < min {
        Err(CoreError::ShortPayload { what, got: p.len() })
    } else {
        Ok(())
    }
}
