# Rust Rewrite Phase 3: Tauri shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A runnable Tauri v2 app that owns the buds connection (auto-connect watchdog, polling, notifications), exposes every feature as a command, emits one state snapshot to the UI, and has a tray, battery history, sleep timer, now-playing (Linux) and low-battery alerts. The UI in this phase is a thin debug panel; Phase 4 builds the real screens on the same typed API.

**Architecture:** Logic lives in `crates/cmf-app` (no Tauri dependency, so it tests fast and on Linux CI without WebKit); `src-tauri` (crate `cmf-control`) is thin glue. Pure, unit-tested modules (`history`, `alerts`, `sleep_timer`, `media::pick_active`, `device::Manager`) sit under thin Tauri glue (`commands`, `tray`, `lib::run`). `device::Manager` is tick-driven (`tick(now)` called once a second by a driver thread) and takes an injectable connector, so tests run it against a fake `Link` replaying payloads captured from real buds. All state goes to the UI as one serialisable `DeviceState` snapshot on event `device-state`.

**Tech Stack:** `tauri 2`, `tauri-build 2`, `tauri-plugin-notification 2`, `serde`/`serde_json`, `cmf-core` (new `serde` feature), `cmf-bt`; Linux MPRIS via `zbus 5` blocking; frontend Vite 6 + React 19 + TypeScript, `@tauri-apps/api 2`, `@tauri-apps/cli 2` (pnpm).

**Spec:** `docs/superpowers/specs/2026-11-28-rust-rewrite-design.md` · findings `spikes/macos-rfcomm/FINDINGS.md`

## Global Constraints

- Behaviour mirrors Python `cmf_control/ui/app.py` + `main_window.py`: battery poll 30 s, RSSI poll 10 s, reconnect watchdog 5 s, low-battery threshold 20 % notified once per drop, history JSON `{t,l,r,c}` max 288 points, ≤ 1 point/min, all-zero readings skipped, 24 h window.
- Bluetooth calls never run on the main thread (macOS `cmf-bt` dispatches to main itself; blocking there would deadlock the run loop). Commands are `async` and use `spawn_blocking`.
- macOS bundle Info.plist carries `NSBluetoothAlwaysUsageDescription` (TCC, see findings).
- Identifier `io.github.jscoder4005.cmf-control`, product name `CMF Control`, version `1.0.0-alpha.1`.
- Now-playing: Linux MPRIS only (parity with Python); macOS reports none. Sleep timer pause: Linux MPRIS `Pause` on every player; macOS AppleScript pause for Music and Spotify when running.
- Custom EQ get may return a short payload (seen on real buds) → state `custom_eq: null`, never an error to the UI.

## Review Focus

1. **Buds vanish mid-poll** (case closed): the poll's `send` fails → state flips to `disconnected`, session dropped, watchdog retries every 5 s; no panic, no stuck "connected". → Task 3 `link_close_marks_disconnected_and_reconnects`.
2. **Unsolicited battery/ANC notifications** (`0xE001`/`0xE003`, arriving as `0x6001`/`0x6003`) update state without a poll. → Task 3 `notifications_update_state`.
3. **Setter while disconnected** → command returns an error string, state unchanged. → Task 3 `setter_while_disconnected_errors`.
4. **History file missing/corrupt** → treated as empty and rewritten, never crashes. → Task 1 `corrupt_file_is_empty`.
5. **Sleep timer restarted or cancelled before expiry** → only the latest deadline fires, exactly once. → Task 1 `restart_replaces_deadline`, `fires_once`.

---

## File Structure

```
Cargo.toml                          # workspace members += "src-tauri"
crates/cmf-core/Cargo.toml          # optional serde feature
package.json, pnpm-lock.yaml, index.html, vite.config.ts, tsconfig.json
src/main.tsx, src/App.tsx           # debug panel (Phase 4 replaces App)
src/api.ts                          # typed invoke/listen wrappers + DeviceState type
src-tauri/Cargo.toml, build.rs, tauri.conf.json, Info.plist, capabilities/default.json, icons/
src-tauri/src/main.rs               # calls cmf_control_lib::run()
src-tauri/src/lib.rs                # builder, plugins, setup, window-close-hides
crates/cmf-app/src/state.rs              # DeviceState, Connection (serde)
crates/cmf-app/src/history.rs            # BatteryHistory
crates/cmf-app/src/alerts.rs             # LowBatteryAlert
crates/cmf-app/src/sleep_timer.rs        # SleepTimer (deadline logic)
crates/cmf-app/src/media/{mod.rs,linux.rs,macos.rs}  # NowPlaying, pick_active, controls, pause_all
crates/cmf-app/src/device.rs             # Manager: connect/poll/notify/setters, Sink trait
src-tauri/src/commands.rs           # #[tauri::command]s
src-tauri/src/tray.rs               # tray icon + menu
```

---

### Task 1: Pure modules — history, alerts, sleep timer, media picking, serde

**Interfaces (Produces):**
- cmf-core feature `serde`: derive `Serialize, Deserialize` on `BatteryStatus`, `CustomEq`, `Bass`, `GestureSlot`, `AncMode`.
- `history::Point { t: u64, l: u8, r: u8, c: u8 }` (serde); `BatteryHistory::new(path: PathBuf)`, `record(&self, s: &BatteryStatus, now: u64) -> bool` (false when skipped), `last_24h(&self, now: u64) -> Vec<Point>`.
- `alerts::LowBatteryAlert::default()`, `check(&mut self, s: &BatteryStatus) -> Option<String>` → `Some("Earbud battery low — 15%")` once per drop.
- `sleep_timer::SleepTimer::default()`, `start(&mut self, minutes: u32, now: u64)`, `cancel(&mut self)`, `ends_at(&self) -> Option<u64>`, `take_expired(&mut self, now: u64) -> bool` (true once, then clears).
- `media::NowPlaying { player, status, title, artist, album, art_url }` (serde), `media::pick_active(players: &[(String, String)]) -> Option<String>` (first with status "Playing", else first).
- [ ] Tests: history `records_point`, `dedupes_within_a_minute`, `skips_all_zero`, `trims_to_288`, `last_24h_filters_old`, `corrupt_file_is_empty`, `python_format_compatible` (reads `[{"t":1,"l":2,"r":3,"c":4}]`); alerts `notifies_once_until_recovered`, `ignores_zero_buds`; sleep `fires_once`, `cancel_prevents_fire`, `restart_replaces_deadline`; media `prefers_playing`, `falls_back_to_first`, `none_when_empty`.
- [ ] Run fail → implement → pass → clippy → commit `feat(app): history, alerts, sleep timer, media picking`.

### Task 2: Device manager

**Interfaces:**
- `state::Connection { Connecting, Connected, Disconnected }` (serde lowercase); `state::DeviceState { connection, address, battery: Option<BatteryStatus>, anc: Option<u8>, eq: Option<u8>, custom_eq: Option<CustomEq>, bass: Option<Bass>, game_mode, in_ear, spatial: Option<bool>, gestures: Vec<GestureSlot>, firmware: Option<String>, rssi: Option<i16>, now_playing: Option<NowPlaying>, sleep_timer_ends_at: Option<u64> }` (serde camelCase, `Default`).
- `device::Sink: Send + Sync { fn state(&self, s: &DeviceState); fn notify(&self, title: &str, body: &str); }`
- `device::Connector = Box<dyn Fn(&str) -> Result<Session, BtError> + Send + Sync>`; `device::Platform { connector, rssi: Box<dyn Fn(&str) -> Option<i16> + Send + Sync> }`
- `Manager::new(address: String, platform: Platform, sink: Arc<dyn Sink>, history: BatteryHistory) -> Arc<Manager>`; `tick(&self, now: u64)` (reconnect if due every 5 s; battery every 30 s; RSSI every 10 s; drain notifications; fire sleep timer); `snapshot() -> DeviceState`; setters `set_anc(AncMode)`, `set_eq(u8)`, `set_custom_eq(f32,f32,f32)`, `set_bass(bool,u8)`, `set_game_mode(bool)`, `set_in_ear(bool)`, `set_spatial(bool)`, `set_gesture(GestureSlot)` → `Result<(), String>`, each updating state optimistically and emitting; `refresh()`; `start_sleep_timer(u32, now)`, `cancel_sleep_timer()`; `set_now_playing(Option<NowPlaying>)`; `disconnect()`.
- `Manager::spawn_driver(self: &Arc<Self>)` → thread calling `tick(unix_now())` every 1 s.
- On connect: load all getters (failures → `None`), record history, emit; on any `BtError::Closed/NotConnected/Timeout` from a poll → drop session, `Disconnected`, emit. Sleep timer expiry calls `media::pause_all()` via an injectable `pause_all: Box<dyn Fn() + Send + Sync>` in `Platform`.
- [ ] Tests (fake link replaying real payloads from FINDINGS): `connects_and_loads_state`, `custom_eq_short_payload_is_none`, `battery_poll_records_history`, `notifications_update_state`, `low_battery_notifies_once`, `link_close_marks_disconnected_and_reconnects`, `setter_sends_and_updates_state`, `setter_while_disconnected_errors`, `sleep_timer_pauses_players_once`.
- [ ] Run fail → implement → pass → clippy → commit `feat(app): device manager`.

### Task 3: Tauri glue, platform media, frontend debug panel

- [ ] `pnpm` scaffold (Vite + React + TS), `@tauri-apps/api`, `@tauri-apps/cli`, `@tauri-apps/plugin-notification`; `src/api.ts` with `DeviceState` TS type mirroring Rust (camelCase), `getState()`, `onState(cb)`, one wrapper per command; `src/App.tsx` debug panel: connection, battery, settings JSON, buttons for ANC modes, EQ presets, toggles, sleep 1 min / cancel, now-playing controls.
- [ ] `src-tauri`: `tauri.conf.json` (devUrl `http://localhost:1420`, frontendDist `../dist`, window 420×780 hidden-on-close, bundle targets `deb`, `app`, `dmg`, macOS minimumSystemVersion `14.0`), `Info.plist` with Bluetooth usage string, capability allowing core + notification, icons generated from `cmf_control/assets/icon.svg` via `pnpm tauri icon`.
- [ ] `media/linux.rs`: zbus `ListNames` → `org.mpris.MediaPlayer2.*`, `PlaybackStatus` + `Metadata` (`xesam:title`, `xesam:artist`, `xesam:album`, `mpris:artUrl`), `play_pause/next/previous(player)`, `pause_all()`. `media/macos.rs`: `now_playing() -> None`, controls no-op error, `pause_all()` via `osascript`. A media thread polls now-playing every 2 s and calls `Manager::set_now_playing` on change.
- [ ] `commands.rs`: `get_state`, `scan`, `connect(address)`, `disconnect`, `refresh`, `set_anc(mode: u8)`, `set_eq(preset)`, `set_custom_eq(bass, mid, treble)`, `set_bass(enabled, level)`, `set_game_mode`, `set_in_ear`, `set_spatial`, `set_gesture(slot)`, `start_sleep_timer(minutes)`, `cancel_sleep_timer`, `battery_history`, `media_control(action: "play_pause"|"next"|"previous")`; all `async` + `spawn_blocking`, errors as `String`.
- [ ] `tray.rs`: menu `battery line (disabled) / Show / ANC ▸ (5 modes) / EQ ▸ (7 presets) / Quit`; tooltip `CMF Buds Pro 2 · L 87% R 91% C 100%`; left-click shows window; battery line + tooltip update from the Sink.
- [ ] `lib.rs`: notification plugin; Sink impl emits `device-state` and plugin notifications and refreshes tray; history at `app_data_dir()/battery-history.json`; spawn driver + media thread; close button hides window.
- [ ] Verify: `cargo clippy --workspace --all-targets -D warnings` (macOS) and `cargo check -p cmf-control --target x86_64-unknown-linux-gnu` is not possible locally (webkit2gtk) → Linux build left to CI with `libwebkit2gtk-4.1-dev` etc.; `pnpm tauri build --bundles app --debug` succeeds; launch the `.app`, confirm with buds: state shows battery/firmware, tray menu ANC switch changes ANC.
- [ ] Commit `feat(app): Tauri shell, commands, tray, debug panel`.

### Task 4: CI

- [ ] `rust.yml`: add Linux apt deps (`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`), pnpm + `pnpm build` before `cargo test --workspace --exclude macos-rfcomm` and clippy. Push, both jobs green. Commit `ci: build Tauri app`.
