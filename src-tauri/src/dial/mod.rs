//! Dial wheel: CMF Buds Pro 2 case-dial radial menu, ported from dial-control
//! (https://github.com/Yuvraj675/dial-control, MIT, Copyright (c) 2026 Yuvraj Gupta;
//! see LICENSE-dial-control). This file is their `lib.rs` minus app bootstrap, the
//! IPC socket and the Windows/GTK code paths; the glue at the end is CMF Control's.

pub mod platform;
mod actions;
mod scroll_indicator;

pub use platform::{Platform, PlatformProvider};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager,
};

static LAST_HUD_SHOWN_TIME: AtomicUsize = AtomicUsize::new(0);

pub struct AppState {
    pub platform: Arc<Platform>,
    pub is_hud_open: Arc<AtomicBool>,
    /// The user's listening volume captured when the HUD opened; restored on close.
    /// -1 = no lock (volume mode: changes are intentional and kept).
    pub locked_vol: Arc<AtomicI32>,
    pub is_recording_shortcut: Arc<AtomicBool>,
    pub is_scroll_mode: Arc<AtomicBool>,
}

/// Captures the user's volume as the restore point unless one is already held.
/// Must never overwrite an existing lock: by the time the frontend calls
/// `set_mode("menu")` the backend may already have re-centred the volume for headroom
/// (Windows) or BlueZ may have clamped it (Linux), and re-reading would lose the
/// user's real volume on close.
pub(crate) fn capture_volume_lock(state: &AppState) -> i32 {
    let locked = state.locked_vol.load(Ordering::SeqCst);
    if locked >= 0 {
        return locked;
    }
    let curr_vol = state.platform.audio().get_volume();
    state.locked_vol.store(curr_vol, Ordering::SeqCst);
    curr_vol
}

/// On macOS hiding a window does not hand focus back: our app stays active and
/// synthesized hotkeys land in Dial Control itself. Reactivate the app the user was in.
fn return_focus_to_previous_app(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let hud_focused = app
            .get_webview_window("hud")
            .and_then(|w| w.is_focused().ok())
            .unwrap_or(false);
        if hud_focused {
            let _ = app.run_on_main_thread(crate::dial::platform::macos::context::reactivate_previous_app);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

// Brightness commands are `async` so Tauri runs them off the main thread: on Windows a
// WMI read spawns PowerShell (hundreds of ms) and would otherwise freeze the HUD.
#[tauri::command(async)]
pub fn get_system_brightness(state: tauri::State<AppState>) -> i32 {
    state.platform.brightness().get_brightness()
}

#[tauri::command(async)]
pub fn step_brightness(state: tauri::State<AppState>, direction: i32) {
    state.platform.brightness().step_brightness(direction);
}

#[tauri::command]
pub fn get_system_volume(state: tauri::State<AppState>) -> i32 {
    state.platform.audio().get_volume()
}

#[tauri::command]
pub fn set_system_volume(state: tauri::State<AppState>, pct: i32) -> i32 {
    state.platform.audio().set_volume(pct)
}

/// Returns the volume the gauge should display (the user's real volume), or -1.
#[tauri::command]
pub fn set_mode(app: AppHandle, state: tauri::State<AppState>, mode: String) -> i32 {
    if mode == "volume" {
        state.is_scroll_mode.store(false, Ordering::SeqCst);
        // Release the lock first so dial listeners treat the restore below as a natural change.
        let user_vol = state.locked_vol.swap(-1, Ordering::SeqCst);
        if user_vol >= 0 && state.platform.audio().get_volume() != user_vol {
            // The backend may have re-centred the volume for rotation headroom; volume
            // mode must start from the user's real level, not the headroom position.
            state.platform.audio().set_volume(user_vol);
        }
        println!("[HUD] Switched to volume mode (lock released for natural hardware volume control)");
        user_vol
    } else if mode == "scroll" {
        let user_vol = capture_volume_lock(&state);
        state.is_scroll_mode.store(true, Ordering::SeqCst);
        state.is_hud_open.store(true, Ordering::SeqCst);
        println!("[HUD] Switched to SCROLL MODE (volume locked at {}%)", user_vol);
        let _ = app.emit("scroll_mode:active", true);
        user_vol
    } else {
        state.is_scroll_mode.store(false, Ordering::SeqCst);
        let user_vol = capture_volume_lock(&state);
        println!("[HUD] Switched to mode: {} (volume locked at {}% for navigation)", mode, user_vol);
        user_vol
    }
}

pub fn send_os_notification(title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("notify-send")
            .args([
                "-a", "CMF Control",
                "-h", "string:synchronous:dial",
                title,
                body,
            ])
            .spawn();
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let script = format!(
            r#"[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; $template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); $text = $template.GetElementsByTagName('text'); $text.Item(0).AppendChild($template.CreateTextNode('{title}')) > $null; $text.Item(1).AppendChild($template.CreateTextNode('{body}')) > $null; [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Dial Control').Show([Windows.UI.Notifications.ToastNotification]::new($template));"#,
            title = title.replace('\'', "''"),
            body = body.replace('\'', "''")
        );
        let mut cmd = std::process::Command::new("powershell");
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        let _ = cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script]).spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let script = format!(
            r#"display notification "{body}" with title "{title}""#,
            title = title.replace('"', "\\\""),
            body = body.replace('"', "\\\"")
        );
        let _ = std::process::Command::new("osascript")
            .args(["-e", &script])
            .spawn();
    }
}

pub(crate) fn do_stop_scroll_mode(app: &AppHandle, state: &AppState) {
    let orig_vol = state.locked_vol.load(Ordering::SeqCst);
    state.is_scroll_mode.store(false, Ordering::SeqCst);
    state.locked_vol.store(-1, Ordering::SeqCst);
    state.is_hud_open.store(false, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window("hud") {
        let _ = window.hide();
    }

    if orig_vol >= 0 {
        state.platform.audio().set_volume(orig_vol);
    }

    let _ = app.emit("hud:visibility", false);
    let _ = app.emit("scroll_mode:exit", ());
    scroll_indicator::set(app, false);
    send_os_notification("Scroll Mode Exited", "Dial returned to standard mode");
    println!("[HUD] Stopped scroll mode");
}

#[tauri::command]
pub fn stop_scroll_mode(app: AppHandle, state: tauri::State<AppState>) {
    do_stop_scroll_mode(&app, &state);
}

#[tauri::command]
pub fn close_hud_for_scroll(app: AppHandle, state: tauri::State<AppState>) {
    platform::diag::log("scroll mode: HUD closed, scrolling active");
    state.is_hud_open.store(false, Ordering::SeqCst);
    state.is_scroll_mode.store(true, Ordering::SeqCst);

    return_focus_to_previous_app(&app);
    if let Some(window) = app.get_webview_window("hud") {
        let _ = window.hide();
    }
    let _ = app.emit("hud:visibility", false);
    scroll_indicator::set(&app, true);

    send_os_notification(
        "Scroll Mode Active",
        "Rotate dial to scroll • Click dial or shortcut to exit",
    );

    println!("[HUD] Closed HUD window for scroll mode. Underlying application has full focus.");
}

pub(crate) fn do_show_hud(app: &AppHandle, state: &AppState) {
    // A second show (dial click racing the shortcut) must keep the original restore point.
    let already_locked = state.locked_vol.load(Ordering::SeqCst) >= 0;
    let curr_vol = capture_volume_lock(state);

    state.is_hud_open.store(true, Ordering::SeqCst);

    if !already_locked {
        #[cfg(target_os = "macos")]
        crate::dial::platform::macos::dial::init_hud_rotation(curr_vol);
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as usize;
    LAST_HUD_SHOWN_TIME.store(now, Ordering::SeqCst);

    if let Some(window) = app.get_webview_window("hud") {
        // Guarantee HUD window is centered on screen every time it is shown
        let _ = window.center();

        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.set_always_on_top(true);

        #[cfg(target_os = "macos")]
        if let Ok(ns_window) = window.ns_window() {
            let ns_window = ns_window as usize;
            let _ = app.run_on_main_thread(move || {
                crate::dial::platform::macos::context::raise_over_fullscreen(ns_window as *mut std::ffi::c_void)
            });
        }
    }
    // Emitter::emit broadcasts to every webview regardless of the emitter it is called on,
    // so a second `window.emit` would deliver this event twice.
    let _ = app.emit("hud:visibility", true);
    crate::dial::platform::diag::log("HUD shown");
    let _ = app.emit(
        "sync:state",
        serde_json::json!({
            "volume": curr_vol,
        }),
    );
}

/// Installed applications for the Settings app picker (launch slices and macro steps).
#[tauri::command(async)]
pub fn list_installed_apps() -> Vec<actions::InstalledApp> {
    actions::list_installed_apps()
}

/// Lets the HUD webview append to the field diagnostic log (it has no file access).
#[tauri::command(async)]
pub fn diag_log(msg: String) {
    platform::diag::log(&format!("[ui] {msg}"));
}

pub(crate) fn do_hide_hud(app: &AppHandle, state: &AppState) {
    platform::diag::log("HUD hidden");
    let orig_vol = state.locked_vol.load(Ordering::SeqCst);
    state.is_hud_open.store(false, Ordering::SeqCst);
    state.is_scroll_mode.store(false, Ordering::SeqCst);
    scroll_indicator::set(app, false);
    state.locked_vol.store(-1, Ordering::SeqCst);
    return_focus_to_previous_app(app);
    if let Some(window) = app.get_webview_window("hud") {
        let _ = window.hide();
    }
    // The next click (opening the HUD again) must come to us, not the app now in front.
    #[cfg(target_os = "macos")]
    crate::dial::platform::macos::now_playing::reassert(app);

    if orig_vol >= 0 {
        state.platform.audio().set_volume(orig_vol);
    }

    let _ = app.emit("hud:visibility", false);
    let _ = app.emit("scroll_mode:exit", ());
}

#[tauri::command]
pub fn hide_hud(app: AppHandle, state: tauri::State<AppState>) {
    do_hide_hud(&app, &state);
}

pub fn toggle_hud(app: AppHandle, state: tauri::State<AppState>) {
    if state.is_scroll_mode.load(Ordering::SeqCst) {
        do_stop_scroll_mode(&app, &state);
        return;
    }
    let currently_open = state.is_hud_open.load(Ordering::SeqCst);
    if currently_open {
        do_hide_hud(&app, &state);
    } else {
        do_show_hud(&app, &state);
    }
}

pub fn show_settings(app: AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    } else {
        let builder = tauri::WebviewWindowBuilder::new(
            &app,
            "settings",
            tauri::WebviewUrl::App("dial.html?view=settings".into()),
        )
        .title("CMF Control — Dial Wheel")
        .inner_size(1180.0, 780.0)
        .min_inner_size(980.0, 620.0)
        .resizable(true)
        .decorations(true)
        .center();

        if let Ok(w) = builder.build() {
            if let Some(icon) = app.default_window_icon() {
                let _ = w.set_icon(icon.clone());
            }
        }
    }
}

#[tauri::command]
pub fn load_config(app: AppHandle) -> Option<serde_json::Value> {
    if let Ok(config_dir) = app.path().app_config_dir() {
        let config_path = config_dir.join("profiles.json");
        if config_path.exists() {
            if let Ok(content) = std::fs::read_to_string(&config_path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                    println!("[Config] Loaded profiles configuration from {:?}", config_path);
                    return Some(val);
                }
            }
        }
    }
    None
}

#[tauri::command]
pub fn save_config(app: AppHandle, config: serde_json::Value) -> Result<bool, String> {
    if let Ok(config_dir) = app.path().app_config_dir() {
        let _ = std::fs::create_dir_all(&config_dir);
        let config_path = config_dir.join("profiles.json");
        if let Ok(content) = serde_json::to_string_pretty(&config) {
            if let Err(e) = std::fs::write(&config_path, content) {
                eprintln!("[!] Failed to write config to {:?}: {:?}", config_path, e);
                return Err(e.to_string());
            }
            println!("[Config] Successfully saved profiles configuration to {:?}", config_path);
        }
    }

    // Broadcast config update to all webview windows (HUD, Preferences, etc.)
    let _ = app.emit("config:update", &config);
    Ok(true)
}

#[tauri::command]
pub fn execute_action(
    app: AppHandle,
    state: tauri::State<AppState>,
    action: serde_json::Value,
) {
    let action_id = action.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let action_type = action.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let action_key = action.get("action").and_then(|v| v.as_str()).unwrap_or("");

    println!("[Action] Executing action: {} (type: {}, action: {})", action_id, action_type, action_key);
    platform::diag::log(&format!("execute_action {action_id} ({action_type})"));

    // Close / Dismiss HUD
    if action_id == "close_hud" || action_type == "close" {
        hide_hud(app, state);
        return;
    }

    if action_id == "mute_toggle" || action_type == "mute" || action_id == "video_mute" {
        state.platform.audio().toggle_mute();
        hide_hud(app, state);
        return;
    }

    if action_id == "media_playpause" || action_key == "playpause" {
        hide_hud(app, state.clone());
        let platform = state.platform.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            platform.media().play_pause();
        });
        return;
    }

    if action_id == "media_next" || action_key == "next" {
        hide_hud(app, state.clone());
        let platform = state.platform.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            platform.media().next_track();
        });
        return;
    }

    if action_id == "media_prev" || action_key == "prev" {
        hide_hud(app, state.clone());
        let platform = state.platform.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(80));
            platform.media().prev_track();
        });
        return;
    }

    // The built-in terminal slice picks whichever terminal emulator is installed.
    if action_type == "command" && (action_id == "file_terminal" || action_id.contains("terminal")) {
        hide_hud(app, state);
        println!("[Action] Spawning default terminal emulator...");
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let mut cmd = std::process::Command::new("cmd");
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            let _ = cmd
                .args(["/c", "where wt.exe >nul 2>&1 && start wt.exe || where powershell.exe >nul 2>&1 && start powershell.exe || start cmd.exe"])
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("sh")
                .arg("-c")
                .arg("open -a iTerm 2>/dev/null || open -a Terminal")
                .spawn();
        }
        #[cfg(target_os = "linux")]
        {
            let _ = std::process::Command::new("sh")
                .arg("-c")
                .arg("gtk-launch org.gnome.Ptyxis 2>/dev/null || gtk-launch org.gnome.Console 2>/dev/null || gtk-launch org.gnome.Terminal 2>/dev/null || x-terminal-emulator || ptyxis || gnome-terminal || kgx || konsole || alacritty || kitty || xfce4-terminal || foot || terminator || xterm")
                .spawn();
        }
        return;
    }

    // Hotkeys, app launches, commands, typed text and macros all run as a step list.
    if let Some(steps) = actions::steps_for(&action) {
        // Hide the HUD first so focus returns to the target window before anything is typed.
        hide_hud(app, state.clone());
        let platform = state.platform.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            actions::run(&platform, &steps);
        });
    }
}

#[tauri::command(async)]
pub fn adjust_gauge(
    app: AppHandle,
    state: tauri::State<AppState>,
    mode: String,
    delta: i32,
) {
    if mode == "brightness" {
        let dir = if delta > 0 { 1 } else { -1 };
        state.platform.brightness().step_brightness(dir);
    } else if mode == "volume" {
        let curr = state.platform.audio().get_volume();
        let next_val = (curr + delta).clamp(0, 100);
        state.platform.audio().set_volume(next_val);
    } else if mode == "scroll" {
        state.platform.input().emit_scroll(if delta > 0 { -1 } else { 1 });
        let _ = app.emit("scroll:tick", serde_json::json!({ "direction": delta }));
    }
}

#[cfg(target_os = "linux")]
fn convert_to_gnome_binding(shortcut: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let tokens: Vec<&str> = shortcut.split('+').map(|s| s.trim()).collect();
    let mut key = String::new();
    for tok in tokens {
        let lower = tok.to_lowercase();
        match lower.as_str() {
            "super" | "meta" | "win" | "cmd" => parts.push("<Super>".to_string()),
            "ctrl" | "control" => parts.push("<Ctrl>".to_string()),
            "shift" => parts.push("<Shift>".to_string()),
            "alt" => parts.push("<Alt>".to_string()),
            other => key = other.to_string(),
        }
    }
    if key.is_empty() {
        return String::new();
    }
    let gnome_key = match key.to_lowercase().as_str() {
        "space" => "space".to_string(),
        "backslash" => "backslash".to_string(),
        "slash" => "slash".to_string(),
        "grave" | "`" => "grave".to_string(),
        "minus" | "-" => "minus".to_string(),
        "equal" | "=" => "equal".to_string(),
        "bracketleft" | "[" => "bracketleft".to_string(),
        "bracketright" | "]" => "bracketright".to_string(),
        "tab" => "Tab".to_string(),
        k => k.to_lowercase(),
    };
    format!("{}{}", parts.join(""), gnome_key)
}

#[cfg(target_os = "linux")]
fn sync_gnome_keybinding(shortcut: &str) {
    let path = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dial-control/";
    let schema = format!("org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{}", path);

    if shortcut.trim().is_empty() {
        let _ = std::process::Command::new("gsettings")
            .args(["set", &schema, "binding", ""])
            .status();
        return;
    }

    let gnome_binding = convert_to_gnome_binding(shortcut);
    if gnome_binding.is_empty() {
        return;
    }
    println!("[Shortcut] Synchronizing GNOME compositor keybinding: {}", gnome_binding);

    let _ = std::process::Command::new("gsettings")
        .args(["set", &schema, "name", "CMF Control Dial Wheel"])
        .status();

    let exe_path = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "dial-control".to_string());
    let exec_cmd = format!("{} --toggle", exe_path);
    let _ = std::process::Command::new("gsettings")
        .args(["set", &schema, "command", &exec_cmd])
        .status();

    let _ = std::process::Command::new("gsettings")
        .args(["set", &schema, "binding", &gnome_binding])
        .status();

    if let Ok(out) = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.settings-daemon.plugins.media-keys", "custom-keybindings"])
        .output()
    {
        let current_list = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !current_list.contains(path) {
            let list_val = if current_list.is_empty() || current_list == "@as []" || current_list == "[]" {
                format!("['{}']", path)
            } else if current_list.ends_with(']') {
                let trimmed = current_list.trim_end_matches(']').trim();
                if trimmed.ends_with('[') {
                    format!("['{}']", path)
                } else {
                    format!("{}, '{}']", trimmed, path)
                }
            } else {
                format!("['{}']", path)
            };
            let _ = std::process::Command::new("gsettings")
                .args(["set", "org.gnome.settings-daemon.plugins.media-keys", "custom-keybindings", &list_val])
                .status();
        }
    }
}

#[tauri::command]
pub fn register_activation_shortcut(app: AppHandle, shortcut_str: String) -> Result<String, String> {
    let clean = shortcut_str.trim().to_string();

    #[cfg(target_os = "linux")]
    {
        sync_gnome_keybinding(&clean);
    }

    use std::str::FromStr;
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

    let global_shortcut = app.global_shortcut();
    let _ = global_shortcut.unregister_all();

    if clean.is_empty() {
        return Ok("Disabled".to_string());
    }

    match Shortcut::from_str(&clean) {
        Ok(s) => match global_shortcut.register(s) {
            Ok(_) => {
                println!("[Shortcut] Successfully registered global activation shortcut: {}", clean);
                Ok(clean)
            }
            Err(e) => {
                println!("[Shortcut] Global shortcut plugin fallback: {:?}", e);
                Ok(clean)
            }
        },
        Err(e) => {
            println!("[Shortcut] Global shortcut parse fallback: {:?}", e);
            Ok(clean)
        }
    }
}

#[tauri::command]
pub fn set_recording_shortcut(state: tauri::State<AppState>, recording: bool) {
    state.is_recording_shortcut.store(recording, Ordering::SeqCst);
    println!("[Shortcut] Recording shortcut active state: {}", recording);
}


// ── CMF Control glue ────────────────────────────────────────────────────────

/// Builds the shared dial state (managed by Tauri) before the app runs.
pub fn state() -> AppState {
    AppState {
        platform: Arc::new(Platform::new()),
        is_hud_open: Arc::new(AtomicBool::new(false)),
        locked_vol: Arc::new(AtomicI32::new(-1)),
        is_recording_shortcut: Arc::new(AtomicBool::new(false)),
        is_scroll_mode: Arc::new(AtomicBool::new(false)),
    }
}

/// dial-control's default activation shortcut, for use without the dial.
pub const DEFAULT_SHORTCUT: &str = "Super+Shift+D";

/// Starts the dial listeners and registers the activation shortcut. Call from
/// Tauri `setup` after `state()` is managed.
pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    platform::diag::init();
    use std::str::FromStr;
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
    if let Ok(s) = Shortcut::from_str(DEFAULT_SHORTCUT) {
        let _ = app.global_shortcut().register(s);
    }
    if let Some(hud) = app.get_webview_window("hud") {
        let _ = hud.set_shadow(false);
    }
    let state: tauri::State<AppState> = app.state();
    state.platform.dial().start_listeners(
        app.handle().clone(),
        state.is_hud_open.clone(),
        state.locked_vol.clone(),
        state.is_scroll_mode.clone(),
    );
    state.platform.context().start(app.handle().clone());
    Ok(())
}

/// Global-shortcut handler: toggles the wheel.
pub fn on_shortcut(app: &AppHandle) {
    let state: tauri::State<AppState> = app.state();
    toggle_hud(app.clone(), state);
}

/// Window events for the dial windows (from dial-control's `run`). Returns true
/// when the event belonged to a dial window.
pub fn on_window_event(window: &tauri::Window, event: &tauri::WindowEvent) -> bool {
    if window.label() != "hud" && window.label() != "settings" {
        return false;
    }
    match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            let state: tauri::State<AppState> = window.state();
            if state.is_recording_shortcut.load(Ordering::SeqCst) {
                let _ = window.emit("recording:system_close_pressed", ());
            }
            let _ = window.hide();
            api.prevent_close();
        }
        tauri::WindowEvent::Focused(false) if window.label() == "hud" => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as usize;
            let shown_time = LAST_HUD_SHOWN_TIME.load(Ordering::SeqCst);
            // 400ms grace so the opening focus transition does not auto-dismiss.
            if now.saturating_sub(shown_time) > 400 {
                let app = window.app_handle().clone();
                let state: tauri::State<AppState> = app.state();
                if !state.is_scroll_mode.load(Ordering::SeqCst) && state.is_hud_open.load(Ordering::SeqCst) {
                    hide_hud(app.clone(), state);
                }
            }
        }
        _ => {}
    }
    true
}

/// Tray menu id for "Exit Scroll Mode" (enabled only while scrolling).
pub const EXIT_SCROLL_MENU_ID: &str = scroll_indicator::EXIT_MENU_ID;

/// Lets the scroll indicator enable/disable our tray's "Exit Scroll Mode" item.
pub fn manage_exit_scroll_item(app: &AppHandle, item: tauri::menu::MenuItem<tauri::Wry>) {
    app.manage(scroll_indicator::ExitScrollItem(item));
}

pub fn exit_scroll(app: &AppHandle) {
    let state: tauri::State<AppState> = app.state();
    do_stop_scroll_mode(app, &state);
}
