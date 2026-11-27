//! Now playing + playback control. Linux: MPRIS over D-Bus. macOS: reading other
//! apps' now-playing needs a private API, so only pause-all is supported there
//! (parity with the Python app).

use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{control, now_playing, pause_all};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{control, now_playing, pause_all};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub player: String,
    /// Playing | Paused | Stopped
    pub status: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaAction {
    PlayPause,
    Next,
    Previous,
}

/// `(player bus name, playback status)` → the player to show: the first one
/// playing, else the first one.
pub fn pick_active(players: &[(String, String)]) -> Option<String> {
    players
        .iter()
        .find(|(_, status)| status == "Playing")
        .or_else(|| players.first())
        .map(|(name, _)| name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn prefers_playing() {
        let players = p(&[("org.mpris.MediaPlayer2.vlc", "Paused"), ("org.mpris.MediaPlayer2.spotify", "Playing")]);
        assert_eq!(pick_active(&players).as_deref(), Some("org.mpris.MediaPlayer2.spotify"));
    }

    #[test]
    fn falls_back_to_first() {
        let players = p(&[("org.mpris.MediaPlayer2.vlc", "Paused"), ("org.mpris.MediaPlayer2.mpv", "Stopped")]);
        assert_eq!(pick_active(&players).as_deref(), Some("org.mpris.MediaPlayer2.vlc"));
    }

    #[test]
    fn none_when_empty() {
        assert_eq!(pick_active(&[]), None);
    }
}
