//! OS abstraction for the dial wheel (dial-control's `platform/mod.rs`). CMF Control
//! ships the macOS backend; other OSes get a no-op stub until the Linux backend is
//! ported (stage 4), so the app still builds and runs there without the wheel.

// Vendored from dial-control (https://github.com/Yuvraj675/dial-control, MIT,
// Copyright (c) 2026 Yuvraj Gupta; see src-tauri/src/dial/LICENSE-dial-control).

pub mod common;
pub mod cue;
pub mod diag;
pub mod dial_logic;
pub mod keymap;
pub mod traits;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "macos")]
pub use macos::Platform;

#[cfg(not(target_os = "macos"))]
mod stub;
#[cfg(not(target_os = "macos"))]
pub use stub::Platform;

pub use common::*;
pub use traits::*;
