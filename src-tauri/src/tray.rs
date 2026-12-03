//! Tray icon: battery line, show window, ANC and EQ quick switches, quit.
//! Mirrors the Python tray menu (`cmf_control/ui/app.py`).

use std::sync::Arc;
use std::thread;

use cmf_app::device::Manager;
use cmf_app::state::{Connection, DeviceState};
use cmf_core::features::anc::AncMode;
use cmf_core::features::eq::EQ_PRESETS;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager as _, Wry};

const TRAY_ID: &str = "main";
const ANC_MENU: [AncMode; 5] = [AncMode::Off, AncMode::Transparency, AncMode::Light, AncMode::Medium, AncMode::Max];

/// Menu items whose text/check state follows the device state.
pub struct TrayItems {
    battery: MenuItem<Wry>,
    anc: Vec<(u8, CheckMenuItem<Wry>)>,
    eq: Vec<(u8, CheckMenuItem<Wry>)>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let battery = MenuItem::with_id(app, "battery", "◌  Connecting…", false, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "Show CMF Control", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let dial_toggle = MenuItem::with_id(app, "dial_toggle", "Toggle Dial Wheel", true, None::<&str>)?;
    let dial_exit_scroll = MenuItem::with_id(app, crate::dial::EXIT_SCROLL_MENU_ID, "Exit Scroll Mode", false, None::<&str>)?;
    let dial_settings = MenuItem::with_id(app, "dial_settings", "Dial Wheel Settings…", true, None::<&str>)?;

    let anc: Vec<(u8, CheckMenuItem<Wry>)> = ANC_MENU
        .iter()
        .map(|m| {
            let v = *m as u8;
            CheckMenuItem::with_id(app, format!("anc:{v}"), m.label(), true, false, None::<&str>).map(|i| (v, i))
        })
        .collect::<tauri::Result<_>>()?;
    let eq: Vec<(u8, CheckMenuItem<Wry>)> = EQ_PRESETS
        .iter()
        .map(|(v, label)| CheckMenuItem::with_id(app, format!("eq:{v}"), *label, true, false, None::<&str>).map(|i| (*v, i)))
        .collect::<tauri::Result<_>>()?;

    let anc_refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = anc.iter().map(|(_, i)| i as _).collect();
    let eq_refs: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = eq.iter().map(|(_, i)| i as _).collect();
    let anc_menu = Submenu::with_items(app, "Noise control", true, &anc_refs)?;
    let eq_menu = Submenu::with_items(app, "Equalizer", true, &eq_refs)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&battery, &sep, &show, &anc_menu, &eq_menu, &sep2, &dial_toggle, &dial_exit_scroll, &dial_settings, &sep3, &quit],
    )?;
    crate::dial::manage_exit_scroll_item(app, dial_exit_scroll);

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("CMF Control — connecting…")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    app.manage(TrayItems { battery, anc, eq });
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn on_menu(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref().to_string();
    match id.as_str() {
        "show" => show_main(app),
        "quit" => app.exit(0),
        "dial_toggle" => crate::dial::on_shortcut(app),
        "dial_settings" => crate::dial::show_settings(app.clone()),
        id if id == crate::dial::EXIT_SCROLL_MENU_ID => crate::dial::exit_scroll(app),
        _ => {
            let Some(m) = app.try_state::<Arc<Manager>>().map(|s| s.inner().clone()) else {
                return;
            };
            // Menu events arrive on the main thread; Bluetooth work must not run there.
            thread::spawn(move || {
                if let Some(v) = id.strip_prefix("anc:").and_then(|v| v.parse::<u8>().ok()) {
                    if let Some(mode) = AncMode::from_byte(v) {
                        let _ = m.set_anc(mode);
                    }
                } else if let Some(v) = id.strip_prefix("eq:").and_then(|v| v.parse::<u8>().ok()) {
                    let _ = m.set_eq(v);
                }
            });
        }
    }
}

/// Battery line + tooltip + check marks, from the latest state.
pub fn update(app: &AppHandle, s: &DeviceState) {
    let Some(items) = app.try_state::<TrayItems>() else {
        return;
    };
    let (line, tooltip) = match (s.connection, s.battery) {
        (Connection::Connected, Some(b)) => {
            let parts = format!("L {}%  R {}%  C {}%", b.left, b.right, b.case);
            (format!("●  {parts}"), format!("CMF Buds Pro 2  ·  {parts}"))
        }
        (Connection::Connected, None) => ("●  Connected".into(), "CMF Buds Pro 2".into()),
        (Connection::Connecting, _) => ("◌  Connecting…".into(), "CMF Control — connecting…".into()),
        (Connection::Disconnected, _) => ("●  Not connected".into(), "CMF Control — buds not in range".into()),
    };
    let _ = items.battery.set_text(line);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tooltip));
    }
    for (v, item) in &items.anc {
        let _ = item.set_checked(s.anc == Some(*v));
    }
    for (v, item) in &items.eq {
        let _ = item.set_checked(s.eq == Some(*v));
    }
}
