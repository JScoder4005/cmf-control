//! The single snapshot the UI renders. Sent whole on every change.

use cmf_core::features::bass::Bass;
use cmf_core::features::battery::BatteryStatus;
use cmf_core::features::custom_eq::CustomEq;
use cmf_core::features::gestures::GestureSlot;
use serde::Serialize;

use crate::media::NowPlaying;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Connection {
    Connecting,
    Connected,
    #[default]
    Disconnected,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceState {
    pub connection: Connection,
    pub address: String,
    pub battery: Option<BatteryStatus>,
    /// Raw ANC byte (`cmf_core::features::anc::AncMode` values; unknown ones pass through).
    pub anc: Option<u8>,
    pub eq: Option<u8>,
    pub custom_eq: Option<CustomEq>,
    pub bass: Option<Bass>,
    pub game_mode: Option<bool>,
    pub in_ear: Option<bool>,
    pub spatial: Option<bool>,
    pub gestures: Vec<GestureSlot>,
    pub firmware: Option<String>,
    pub rssi: Option<i16>,
    pub now_playing: Option<NowPlaying>,
    /// Unix seconds when the sleep timer pauses playback.
    pub sleep_timer_ends_at: Option<u64>,
    /// Preset the running sleep timer was started with.
    pub sleep_timer_minutes: Option<u32>,
}
