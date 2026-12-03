//! No-op platform for OSes without a dial backend yet (CMF Control addition).
//! The wheel never opens because no listener runs; commands return neutral values.

use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::Arc;
use tauri::AppHandle;

use super::traits::*;

pub struct Platform;

impl Platform {
    pub fn new() -> Self {
        Platform
    }
}

impl Default for Platform {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemAudio for Platform {
    fn get_volume(&self) -> i32 {
        -1
    }
    fn set_volume(&self, _pct: i32) -> i32 {
        -1
    }
    fn toggle_mute(&self) {}
}

impl SystemBrightness for Platform {
    fn get_brightness(&self) -> i32 {
        -1
    }
    fn set_brightness(&self, _pct: i32) -> i32 {
        -1
    }
    fn step_brightness(&self, _direction: i32) {}
}

impl MediaControl for Platform {
    fn play_pause(&self) {}
    fn next_track(&self) {}
    fn prev_track(&self) {}
}

impl VirtualInput for Platform {
    fn emit_hotkey(&self, _keys: &[String]) {}
    fn emit_scroll(&self, _delta: i32) {}
    fn type_text(&self, _text: &str) {}
}

impl DialBackend for Platform {
    fn start_listeners(
        &self,
        _app: AppHandle,
        _is_hud_open: Arc<AtomicBool>,
        _locked_vol: Arc<AtomicI32>,
        _is_scroll_mode: Arc<AtomicBool>,
    ) {
    }
}

impl ContextDetector for Platform {
    fn start(&self, _app: AppHandle) {}
}

impl PlatformProvider for Platform {
    fn audio(&self) -> &dyn SystemAudio {
        self
    }
    fn brightness(&self) -> &dyn SystemBrightness {
        self
    }
    fn media(&self) -> &dyn MediaControl {
        self
    }
    fn input(&self) -> &dyn VirtualInput {
        self
    }
    fn dial(&self) -> &dyn DialBackend {
        self
    }
    fn context(&self) -> &dyn ContextDetector {
        self
    }
}
