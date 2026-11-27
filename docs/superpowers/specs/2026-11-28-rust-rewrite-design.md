# CMF Control: Rust + Tauri rewrite — design

Date: 2026-11-28 · Status: draft, awaiting approval

## Intent

Rewrite CMF Control (≈4k lines Python/PyQt6) as a Rust + Tauri v2 app, the same
stack as [dial-control](https://github.com/Yuvraj675/dial-control). Why:

- One native binary: smaller install, lower idle RAM, no Python runtime/pyobjc.
- Same stack as dial-control, so features can move between the two later
  (case-dial slot setup, radial wheel, AVRCP dial logic).
- The buds protocol becomes a reusable Rust crate dial-control could depend on.

Raw speed is not the main win: cold start is already 0.3 s and command latency is
dominated by the Bluetooth round trip.

## Goals

- Feature parity with Python v0.2.0 on Linux and macOS (list below).
- `cmf-core` crate with no UI/OS dependencies, fully unit-tested.
- Ship as v1.0.0: `.deb` (Linux), `.dmg` (macOS, Apple Silicon, ad-hoc signed), SHA256SUMS.

## Non-goals (for v1.0.0)

- Windows support.
- New features (case-dial slots, radial wheel, Find My Buds) — after parity.
- Other Nothing/CMF models.

## Anti-goals

- Breaking the current Python release while the rewrite is in progress.
- A UI that loses the Nothing dot-matrix look.
- Shipping a macOS build whose RFCOMM link was never run against real buds.

## Feature parity checklist (from `cmf_control/`)

| Area | Python source | Notes |
|---|---|---|
| Packet codec (SOF 0x55, CRC-16/ARC, fsn) | `protocol/codec.py`, `constants.py` | Port tests from `tests/test_codec.py` |
| Battery (L/R/case) + 24h history graph | `features/battery.py`, `battery_history.py` | History file moves to app data dir |
| ANC modes (off/transparency/light/medium/max) | `features/anc.py` | |
| EQ presets + 3-band custom EQ | `features/eq.py`, `custom_eq.py` | |
| Bass enhance | `features/bass.py` | |
| Spatial audio, game mode, in-ear detection | `spatial.py`, `game_mode.py`, `in_ear.py` | |
| Gesture remapping | `features/gestures.py` | |
| Firmware version | `features/firmware.py` | |
| RSSI | `features/rssi.py` | Linux: BlueZ D-Bus instead of `bluetoothctl`; macOS: IOBluetooth `rawRSSI` |
| Sleep timer | `features/sleep_timer.py` | |
| Now playing | `features/mpris.py` | Linux MPRIS (zbus); macOS Now Playing |
| Notifications | `features/notify.py` | `tauri-plugin-notification` |
| Device scan + connect popup | `bt/scanner*.py`, `ui/widgets/connect_popup.py` | |
| Tray / main window | `ui/app.py`, `ui/main_window.py` | Tauri tray |

## Approaches considered

- **A. Tauri v2 + React/TypeScript UI — chosen.** Matches dial-control; Uday knows
  React; dot-matrix look is easy in CSS. Cost: webview RAM (~30–60 MB), still below
  Python+Qt.
- B. Rust + native UI (Slint/iced). Smallest footprint, but new toolkit, more work for
  custom widgets (EQ curve, battery graph), no UI sharing with dial-control.
- C. Rust core + keep Qt via cxx-qt. Awkward build, worst of both. Dropped.

## Architecture

Cargo workspace on branch `rust-rewrite`, in this repo. Python code stays on
`master` and keeps shipping v0.2.x until parity.

```
cmf-control/
  Cargo.toml                 # workspace
  crates/cmf-core/           # codec, constants, typed commands per feature. Pure, no I/O.
  crates/cmf-bt/             # Transport trait + backends
    src/linux.rs             #   BlueZ: RFCOMM socket (bluer crate), SDP via NOTHING_UUID
    src/macos.rs             #   IOBluetooth via objc FFI (pattern from dial-control ffi.rs)
  src-tauri/                 # app: state, Tauri commands/events, tray, now-playing, notify
  src/                       # React 19 + TS + Tailwind UI
```

- `cmf-core` exposes request builders and response parsers, e.g.
  `anc::set(mode) -> Message`, `battery::parse(&Message) -> Battery`. No async, no OS.
- `cmf-bt` exposes `trait Transport { fn send(&self, Message) -> Result<Message>; fn send_nowait(...); fn events() -> Receiver<Message> }`,
  matching the current `BTSession` API (send / send_nowait), with request/response
  matching by command id and timeout (same constants as `bt/session.py`).
- `src-tauri` owns one connection, a polling task (battery/RSSI), and emits events
  to the UI. UI calls Tauri commands (`set_anc`, `set_eq`, `set_gesture`, …).
- Reused from dial-control (MIT, credit in file headers): macOS objc FFI helpers,
  Now Playing session, `.dmg` release job and SHA256SUMS step.

## Order of work

1. **Spike (throwaway): macOS RFCOMM from Rust.** Open the channel to Uday's real
   buds, send a battery request, print the reply. If it fails, stop and rethink before
   building anything else. (Linux backend is low risk.)
2. `cmf-core`: codec + all feature commands, with Python tests ported.
3. `cmf-bt`: Linux + macOS backends behind the trait.
4. Tauri shell: tray, window, commands, events.
5. React UI, screen by screen, matching current look.
6. CI (test + build matrix, Qt-free), release workflow, v1.0.0.

## Constraints

- macOS 14+, Apple Silicon for release builds. Linux: BlueZ.
- The Python macOS RFCOMM path was never verified on hardware, so step 1 is new ground.
- Linux deb needs glibc compatible with Ubuntu 24.04+ (same as dial-control).

## Left to the builder

- Exact crate choices (e.g. `bluer` vs raw sockets on Linux, `objc2` vs raw `objc_msgSend`).
- Async runtime details inside `src-tauri` (tokio, Tauri's default).
- Component structure of the React UI.
