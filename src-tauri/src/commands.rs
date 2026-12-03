//! Tauri commands. Bluetooth work runs on the blocking pool, never the main
//! thread: on macOS cmf-bt dispatches IOBluetooth calls *to* the main thread,
//! so blocking it would deadlock.

use std::sync::Arc;

use cmf_app::device::{unix_now, Manager};
use cmf_app::history::Point;
use cmf_app::media::{self, MediaAction};
use cmf_app::state::DeviceState;
use cmf_bt::BtDevice;
use cmf_core::features::anc::AncMode;
use cmf_core::features::gestures::GestureSlot;
use tauri::State;

type Mgr<'a> = State<'a, Arc<Manager>>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

/// Runs a manager call on the blocking pool.
async fn with<T: Send + 'static>(
    m: Mgr<'_>,
    f: impl FnOnce(&Manager) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let m = m.inner().clone();
    blocking(move || f(&m)).await?
}

#[tauri::command]
pub async fn get_state(m: Mgr<'_>) -> Result<DeviceState, String> {
    Ok(m.snapshot())
}

#[tauri::command]
pub async fn scan() -> Result<Vec<BtDevice>, String> {
    blocking(|| cmf_bt::scan().map_err(|e| e.to_string())).await?
}

#[tauri::command]
pub async fn connect(m: Mgr<'_>, address: String) -> Result<bool, String> {
    with(m, move |m| Ok(m.connect_to(address, unix_now()))).await
}

#[tauri::command]
pub async fn disconnect(m: Mgr<'_>) -> Result<(), String> {
    with(m, |m| {
        m.disconnect();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn refresh(m: Mgr<'_>) -> Result<(), String> {
    with(m, |m| m.refresh()).await
}

#[tauri::command]
pub async fn set_anc(m: Mgr<'_>, mode: u8) -> Result<(), String> {
    let mode = AncMode::from_byte(mode).ok_or_else(|| format!("unknown ANC mode {mode:#04x}"))?;
    with(m, move |m| m.set_anc(mode)).await
}

#[tauri::command]
pub async fn set_eq(m: Mgr<'_>, preset: u8) -> Result<(), String> {
    with(m, move |m| m.set_eq(preset)).await
}

#[tauri::command]
pub async fn set_custom_eq(m: Mgr<'_>, bass: f32, mid: f32, treble: f32) -> Result<(), String> {
    with(m, move |m| m.set_custom_eq(bass, mid, treble)).await
}

#[tauri::command]
pub async fn set_bass(m: Mgr<'_>, enabled: bool, level: u8) -> Result<(), String> {
    with(m, move |m| m.set_bass(enabled, level)).await
}

#[tauri::command]
pub async fn set_game_mode(m: Mgr<'_>, on: bool) -> Result<(), String> {
    with(m, move |m| m.set_game_mode(on)).await
}

#[tauri::command]
pub async fn set_in_ear(m: Mgr<'_>, on: bool) -> Result<(), String> {
    with(m, move |m| m.set_in_ear(on)).await
}

#[tauri::command]
pub async fn set_spatial(m: Mgr<'_>, on: bool) -> Result<(), String> {
    with(m, move |m| m.set_spatial(on)).await
}

#[tauri::command]
pub async fn set_gesture(m: Mgr<'_>, slot: GestureSlot) -> Result<(), String> {
    with(m, move |m| m.set_gesture(slot)).await
}

#[tauri::command]
pub async fn start_sleep_timer(m: Mgr<'_>, minutes: u32) -> Result<(), String> {
    m.start_sleep_timer(minutes, unix_now());
    Ok(())
}

#[tauri::command]
pub async fn cancel_sleep_timer(m: Mgr<'_>) -> Result<(), String> {
    m.cancel_sleep_timer();
    Ok(())
}

#[tauri::command]
pub async fn battery_history(m: Mgr<'_>) -> Result<Vec<Point>, String> {
    Ok(m.battery_history(unix_now()))
}

#[tauri::command]
pub async fn media_control(action: MediaAction) -> Result<(), String> {
    blocking(move || media::control(action)).await?
}
