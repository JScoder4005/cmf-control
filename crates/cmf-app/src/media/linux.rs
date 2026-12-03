//! MPRIS over the session bus (mirrors `cmf_control/features/mpris.py`, polled
//! instead of signal-driven).

use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

use super::{pick_active, MediaAction, NowPlaying};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";

fn players(conn: &Connection) -> Vec<String> {
    let Ok(proxy) = zbus::blocking::fdo::DBusProxy::new(conn) else {
        return Vec::new();
    };
    proxy
        .list_names()
        .unwrap_or_default()
        .into_iter()
        .map(|n| n.to_string())
        .filter(|n| n.starts_with(PREFIX))
        .collect()
}

fn get(conn: &Connection, player: &str, prop: &str) -> Option<OwnedValue> {
    let reply = conn
        .call_method(Some(player), PATH, Some("org.freedesktop.DBus.Properties"), "Get", &(PLAYER_IFACE, prop))
        .ok()?;
    let v: OwnedValue = reply.body().deserialize().ok()?;
    Some(v)
}

fn status(conn: &Connection, player: &str) -> String {
    match get(conn, player, "PlaybackStatus").as_deref() {
        Some(Value::Str(s)) => s.to_string(),
        _ => "Stopped".into(),
    }
}

fn text(v: Option<&Value>) -> String {
    match v {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| match x {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        Some(Value::Value(inner)) => text(Some(inner)),
        _ => String::new(),
    }
}

pub fn now_playing() -> Option<NowPlaying> {
    let conn = Connection::session().ok()?;
    let list: Vec<(String, String)> = players(&conn).into_iter().map(|p| {
        let s = status(&conn, &p);
        (p, s)
    }).collect();
    let player = pick_active(&list)?;
    let status = list.iter().find(|(p, _)| *p == player).map(|(_, s)| s.clone()).unwrap_or_default();
    let meta: HashMap<String, OwnedValue> = get(&conn, &player, "Metadata")
        .and_then(|v| HashMap::<String, OwnedValue>::try_from(v).ok())
        .unwrap_or_default();
    let field = |k: &str| text(meta.get(k).map(|v| &**v));
    Some(NowPlaying {
        player: player.trim_start_matches(PREFIX).to_string(),
        status,
        title: field("xesam:title"),
        artist: field("xesam:artist"),
        album: field("xesam:album"),
        art_url: field("mpris:artUrl"),
    })
}

fn call(conn: &Connection, player: &str, method: &str) -> Result<(), String> {
    conn.call_method(Some(player), PATH, Some(PLAYER_IFACE), method, &())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn control(action: MediaAction) -> Result<(), String> {
    let conn = Connection::session().map_err(|e| e.to_string())?;
    let list: Vec<(String, String)> = players(&conn).into_iter().map(|p| {
        let s = status(&conn, &p);
        (p, s)
    }).collect();
    let player = pick_active(&list).ok_or("no media player running")?;
    let method = match action {
        MediaAction::PlayPause => "PlayPause",
        MediaAction::Next => "Next",
        MediaAction::Previous => "Previous",
    };
    call(&conn, &player, method)
}

/// Sends Pause to every MPRIS player. Returns how many accepted it.
pub fn pause_all() -> usize {
    let Ok(conn) = Connection::session() else {
        return 0;
    };
    players(&conn).iter().filter(|p| call(&conn, p, "Pause").is_ok()).count()
}
