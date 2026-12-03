# Changelog

## v1.0.0 — unreleased

Rewritten in Rust + Tauri v2 with a React UI. Same features as v0.2.0, one
native binary, no Python runtime.

### Added
- Rust crates: `cmf-core` (wire protocol), `cmf-bt` (BlueZ + IOBluetooth
  transport), `cmf-app` (device manager, history, alerts, sleep timer)
- Reconnect popup slides down from the top of the screen when the buds come back
- Scanner also finds buds that were renamed (matches Nothing's `2C:BE:EE` MAC prefix)
- Sleep timer pauses Music and Spotify on macOS
- Launch at login (starts hidden in the tray). v0.2's README listed autostart but nothing installed it
- Dial wheel (macOS): the case dial opens a radial menu, ported from
  [dial-control](https://github.com/Yuvraj675/dial-control); one-click dial setup in Touch Controls
- Release ships a macOS `.dmg` (Apple Silicon) and `SHA256SUMS` next to the `.deb`

### Changed
- Notifications from the buds (battery, ANC) arriving during a request are
  applied instead of dropped
- Incoming byte stream resyncs on garbage instead of stalling until timeout
- Custom EQ shows as unset (not an error) when the buds return a short reply
- No sudoers rule needed on Linux: profile registration retries on its own

### Found on real hardware
- The buds' frame CRC is CRC-16/ARC over the payload only (10/10 frames);
  received CRCs are now kept and checkable
- Gestures report the case dial as device 4

## v0.2.0 — 2026-10-29

### Added
- macOS support via IOBluetooth transport backend
- Menu bar battery display and ANC quick-toggle
- Rich tray menu with battery, ANC and EQ controls
- Firmware version, RSSI signal strength and 24h battery history graph
- Sleep timer that pauses all MPRIS players
- MPRIS now-playing widget with artwork
- 3-band custom EQ (bass / mid / treble, ±6 dB) with dot-matrix faders
- Device badge, ANC icons and battery color coding
- Product photo header badge and system tray icon
- `.deb` packaging and tag-triggered GitHub release workflow

### Changed
- Linux cold-start cut from ~25s to ~0.3s; RFCOMM lifecycle stabilized
- README rewritten with screenshots, macOS docs and dev workflow

### Fixed
- Permanent UI freeze on macOS from nested NSRunLoop spins inside Qt's loop
- Connect now fails fast instead of hanging
- UI resets correctly on disconnect
- CI: install libEGL for pytest-qt on ubuntu-latest

## v0.1.0 — 2026-10-16

- Initial release: battery, ANC, sound profiles, game mode, spatial audio, in-ear detection, bass enhance, touch controls, tray, auto-connect/reconnect, autostart
