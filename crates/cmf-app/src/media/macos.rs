use std::process::Command;

use super::{MediaAction, NowPlaying};

pub fn now_playing() -> Option<NowPlaying> {
    None
}

pub fn control(_action: MediaAction) -> Result<(), String> {
    Err("media controls are not available on macOS yet".into())
}

/// Pauses Music and Spotify if they are running. Returns how many were asked.
pub fn pause_all() -> usize {
    ["Music", "Spotify"]
        .iter()
        .filter(|app| {
            let script = format!(r#"if application "{app}" is running then tell application "{app}" to pause"#);
            Command::new("osascript").args(["-e", &script]).status().is_ok_and(|s| s.success())
        })
        .count()
}
