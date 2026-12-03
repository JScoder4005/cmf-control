mod commands;
// Vendored third-party code (dial-control): keep it close to upstream rather than
// reshaping it for our lint set; its Windows/Linux-only items are unused here.
#[allow(dead_code, unused_imports, clippy::all)]
mod dial;
mod popup;
mod tray;

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use cmf_app::device::{Manager, Platform, Sink};
use cmf_app::history::BatteryHistory;
use cmf_app::media;
use cmf_app::state::DeviceState;
use cmf_core::constants::CLASSIC_MAC;
use tauri::{AppHandle, Emitter, Manager as _, WindowEvent};
use tauri_plugin_notification::NotificationExt;

pub const DEVICE_STATE_EVENT: &str = "device-state";
/// Passed by the login item so a start at login stays in the tray.
const HIDDEN_ARG: &str = "--hidden";
const MEDIA_POLL: Duration = Duration::from_secs(2);

/// Pushes manager state to the UI, the tray and OS notifications.
struct AppSink {
    app: AppHandle,
    /// `CMF_DEBUG_LOG=<file>`: append every state snapshot as a JSON line.
    debug_log: Option<std::path::PathBuf>,
    reconnect: popup::ReconnectWatch,
}

impl Sink for AppSink {
    fn state(&self, s: &DeviceState) {
        let _ = self.app.emit(DEVICE_STATE_EVENT, s);
        tray::update(&self.app, s);
        if self.reconnect.is_reconnect(s.connection) {
            popup::show(&self.app);
        }
        if let (Some(path), Ok(line)) = (&self.debug_log, serde_json::to_string(s)) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(f, "{line}");
            }
        }
    }

    fn notify(&self, title: &str, body: &str) {
        let _ = self.app.notification().builder().title(title).body(body).show();
    }
}

/// First paired CMF device, else the address the Python app shipped with.
fn default_address() -> String {
    cmf_bt::scan()
        .ok()
        .and_then(|d| d.into_iter().next())
        .map(|d| d.address)
        .unwrap_or_else(|| CLASSIC_MAC.to_string())
}

fn spawn_media_poll(m: Arc<Manager>) {
    thread::Builder::new()
        .name("cmf-media-poll".into())
        .spawn(move || loop {
            m.set_now_playing(media::now_playing());
            thread::sleep(MEDIA_POLL);
        })
        .expect("spawn media poll");
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        dial::on_shortcut(app);
                    }
                })
                .build(),
        )
        .manage(dial::state())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .setup(|app| {
            if std::env::args().any(|a| a == HIDDEN_ARG) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            let history = BatteryHistory::new(app.path().app_data_dir()?.join("battery-history.json"));
            let debug_log = std::env::var_os("CMF_DEBUG_LOG").map(Into::into);
            let sink = Arc::new(AppSink { app: app.handle().clone(), debug_log, reconnect: Default::default() });
            let manager = Manager::new(CLASSIC_MAC.to_string(), Platform::native(), sink, history);
            app.manage(manager.clone());
            tray::create(app.handle())?;
            dial::setup(app)?;
            spawn_media_poll(manager.clone());
            // No Bluetooth on the main thread during setup: IOBluetooth's first call
            // blocks until CoreBluetooth reports in (and, on a fresh build, until the
            // user answers the Bluetooth permission prompt), which froze the launch.
            thread::Builder::new()
                .name("cmf-startup".into())
                .spawn(move || {
                    manager.set_initial_address(default_address());
                    manager.spawn_driver();
                })
                .expect("spawn startup");
            Ok(())
        })
        .on_window_event(|window, event| {
            if dial::on_window_event(window, event) {
                return;
            }
            // Closing the window keeps the app in the tray, like the Python app.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() != "main" {
                    return;
                }
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::scan,
            commands::connect,
            commands::disconnect,
            commands::refresh,
            commands::set_anc,
            commands::set_eq,
            commands::set_custom_eq,
            commands::set_bass,
            commands::set_game_mode,
            commands::set_in_ear,
            commands::set_spatial,
            commands::set_gesture,
            commands::start_sleep_timer,
            commands::cancel_sleep_timer,
            commands::battery_history,
            commands::media_control,
            dial::hide_hud,
            dial::execute_action,
            dial::adjust_gauge,
            dial::get_system_brightness,
            dial::step_brightness,
            dial::get_system_volume,
            dial::set_system_volume,
            dial::set_mode,
            dial::stop_scroll_mode,
            dial::close_hud_for_scroll,
            dial::register_activation_shortcut,
            dial::set_recording_shortcut,
            dial::load_config,
            dial::save_config,
            dial::diag_log,
            dial::list_installed_apps,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CMF Control");
}
