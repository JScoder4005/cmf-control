<div align="center">

```
· · · · · · · · · · · · · · · · · · · · · · · · · · · · · · ·
·                                                           ·
·    █▀▀ █▀▄▀█ █▀▀   █▀▀ █▀█ █▄ █ ▀█▀ █▀█ █▀█ █           ·
·   █▄▄ █ ▀ █ █▀    █▄▄ █▄█ █ ▀█  █  █▀▄ █▄█ █▄▄         ·
·                                                           ·
·                   for CMF Buds Pro 2                      ·
·                  on Linux & macOS                         ·
·                                                           ·
· · · · · · · · · · · · · · · · · · · · · · · · · · · · · · ·
```

**Your CMF Buds Pro 2 deserve better than Windows.**

[![Rust](https://img.shields.io/badge/Rust-stable-white?style=flat-square&logo=rust&logoColor=black&labelColor=white)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20macOS-black?style=flat-square&logo=linux&logoColor=white)](https://kernel.org)
[![License](https://img.shields.io/badge/License-MIT-white?style=flat-square&labelColor=black)](LICENSE)
[![Tauri](https://img.shields.io/badge/App-Tauri%20v2-24C8DB?style=flat-square&labelColor=black)](https://v2.tauri.app)
[![React](https://img.shields.io/badge/UI-React%2019-61DAFB?style=flat-square&labelColor=black)](https://react.dev)
[![Bluetooth](https://img.shields.io/badge/Bluetooth-RFCOMM-0082FC?style=flat-square&labelColor=black)](https://bluez.org)

</div>

---

## Why?

CMF ships a companion app for Windows, Mac, and Android.  
**Linux? Nothing.** *(pun intended)*

ANC stuck on max. EQ locked to default. Gestures frozen since you last used Windows.  
Not anymore.

CMF Control is a fully reverse-engineered Linux (and macOS) companion app for the **CMF Buds Pro 2**. Built by cracking their Bluetooth protocol from scratch — no official API, no docs, no help from Nothing.

Since v1.0.0 it is one native app written in **Rust + Tauri**, with a React UI. No Python runtime to install.

---

## Features

```
· BATTERY ···················· Live L / R / Case levels, 30s auto-poll
· BATTERY HISTORY ············ 24h discharge graph for L / R / case
· FIRMWARE VERSION ·········· Read live from device, shown in header
· SIGNAL STRENGTH ············ RSSI bars + dBm, polled every 10s
· NOISE CONTROL ············· Off / Transparency / Light / Medium / Max ANC
· SOUND PROFILE ············· Balanced / Rock / Electronic / Pop / Enhance Vocals / Classical / Custom
· CUSTOM EQ ················· Bass / mid / treble, ±6 dB — stored on the buds, follows them to your phone
· GAME MODE ················· Low-latency toggle
· SPATIAL AUDIO ············· Toggle on/off
· IN-EAR DETECTION ·········· Auto-pause when removed
· BASS ENHANCE ·············· Enable + 5-level slider
· SLEEP TIMER ··············· 10/20/30/45/60m presets, pauses MPRIS players (Music / Spotify on macOS)
· NOW PLAYING ··············· Live MPRIS track + artwork + controls (Linux)
· NOTIFICATIONS ············· Native low-battery banner
· RECONNECT POPUP ··········· Battery toast slides down when the buds come back
· TOUCH CONTROLS ············ Remap double tap / triple tap / hold per earbud
· DIAL WHEEL (macOS) ········ Case dial opens a radial menu: apps, shortcuts, volume, brightness, scroll
· SYSTEM TRAY ··············· Lives in taskbar, always ready
· AUTO-CONNECT ·············· Detects buds when in range, no manual steps
· AUTO-RECONNECT ··········· Reconnects on its own when buds come back
· LAUNCH AT LOGIN ··········· Optional, starts hidden in the tray
```

---

## Screenshots

<div align="center">
<table>
<tr>
<td align="center"><img src="docs/screenshots/v1_connected.png" width="320" alt="CMF Control — connected"/><br/><sub><b>Connected</b> — live L / R / case battery, ANC, EQ, toggles, graph</sub></td>
<td align="center"><img src="docs/screenshots/v1_disconnected.png" width="320" alt="CMF Control — disconnected"/><br/><sub><b>Disconnected</b> — controls dim, auto-reconnects when buds are back</sub></td>
</tr>
<tr>
<td align="center" colspan="2"><img src="docs/screenshots/v1_popup.png" width="320" alt="Reconnect popup"/><br/><sub><b>Reconnect popup</b> — slides down from the top of the screen</sub></td>
</tr>
</table>

*Nothing-authentic UI — dot matrix background, red dot accent, product shot in the header*
</div>

---

## Dial Wheel (macOS)

Turns the case dial into a radial menu, ported from [dial-control](https://github.com/Yuvraj675/dial-control) (MIT).

1. **Touch Controls → CASE DIAL → SET UP DIAL WHEEL** writes the dial gestures the wheel needs to the buds.
2. **Double-press the dial** (or `⌘⇧D`) to open the wheel. Turn to move, click to run.
3. Slices launch apps, send shortcuts, change volume / brightness or start scroll mode. Profiles switch with the front app.
4. Shortcut slices and scroll mode need **System Settings → Privacy & Security → Accessibility → CMF Control**.

Edit slices and profiles from the tray: **Dial Wheel Settings…**. On Linux the wheel is not available yet.

---

## How We Cracked It

CMF Buds Pro 2 has two Bluetooth modes: **BLE GATT** and **classic RFCOMM**.

We tried BLE first. Every response: 16 bytes of random garbage. Fully encrypted, no key, no docs. Dead end.

Then we found **BudsLink** (a GNOME extension for Nothing earbuds) using classic Bluetooth RFCOMM via BlueZ's D-Bus ProfileManager1. Tried it. Got a real `0x55`-prefixed response. The protocol was alive.

**Wire format** (reverse engineered from BudsLink + APK decompilation):
```
0x55 | ctrl(2B LE) | cmd(2B LE) | len(2B LE) | fsn(1B) | payload(nB) | CRC(2B)
```

Key discoveries:
- GET and SET are **different command codes** — ANC GET=`0xC01E`, SET=`0xF00F`
- Response cmd = request cmd with **bit 15 cleared** (`0xC007` → `0x4007`)
- CRC in device responses is CRC-16/ARC over the **payload only**, not the whole frame (confirmed on real buds)
- Gestures report the case dial as device `4`
- EQ on CMF Buds Pro 2 uses `LISTENING_MODE_SET=0xF01D`, not `EQ_SET=0xF010`
- Custom EQ = listening mode `0x06`; band gains via `0xF041` (set) / `0xC044` (get) as float32 LE, order mid/treble/bass

UUID: `aeac4a03-dff5-498f-843a-34487cf133eb`

---

## Install

Grab the files from the [latest release](https://github.com/JScoder4005/cmf-control/releases/latest) and check them with `shasum -a 256 -c SHA256SUMS`.

### Linux (Debian / Ubuntu 22.04+)

```bash
sudo apt install ./cmf-control_*_amd64.deb   # pulls BlueZ + WebKitGTK
```

Pair the buds once (Settings → Bluetooth, or `bluetoothctl` → `pair` / `trust`), then launch **CMF Control** from Activities. It connects in the background when the buds are in range.

### macOS 14+ (Apple Silicon)

Open the `.dmg` and drag **CMF Control** to Applications. It isn't notarized, so the first launch needs **System Settings → Privacy & Security → Open Anyway** (or `xattr -dr com.apple.quarantine "/Applications/CMF Control.app"`). Connect the buds in System Settings → Bluetooth first, and click **Allow** when the app asks for Bluetooth.

Closing the window keeps the app in the tray / menu bar. **Launch at login** is in the Settings card.

---

## Build from source

Needs Rust (stable), Node 22 + pnpm 10, and on Linux: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev`.

```bash
git clone https://github.com/JScoder4005/cmf-control
cd cmf-control
pnpm install
pnpm tauri build            # .deb on Linux, .app + .dmg on macOS (target/release/bundle)
```

### Layout

| Path | What |
|---|---|
| `crates/cmf-core` | Wire protocol: packet codec, stream reader, every feature's request/parse. Pure, no I/O |
| `crates/cmf-bt` | RFCOMM transport: BlueZ (D-Bus Profile1) on Linux, IOBluetooth on macOS; scan, RSSI |
| `crates/cmf-app` | Device manager (auto-connect, polling, notifications), battery history, alerts, sleep timer, MPRIS |
| `src-tauri` | Tauri shell: commands, tray, reconnect popup, launch at login |
| `src-tauri/src/dial` | Dial wheel engine (event tap, volume, Now Playing, HUD), vendored from dial-control |
| `src` | React UI; `src/api.ts` is the typed bridge to Rust |
| `src/dial` | Dial wheel HUD + settings UI (`dial.html`), vendored from dial-control |

The v0.2 Python/PyQt6 app is still in `cmf_control/` for reference.

---

## Development

```bash
cargo test --workspace && pnpm test     # Rust + UI tests
pnpm dev                                # UI alone in a browser, against a demo backend
                                        # (?demo=disconnected, ?view=popup)
scripts/dev-app.sh                      # build + launch the real app (macOS)
```

On macOS the app must run from its `.app` bundle: a bare binary started from a terminal is killed by macOS on its first Bluetooth call. `CMF_DEBUG_LOG=/tmp/state.log scripts/dev-app.sh` logs every state change as JSON lines. Run `scripts/dev-signing-setup.sh` once to create a local signing identity so the Bluetooth permission survives rebuilds.

Probe real buds without the UI: `crates/cmf-bt/examples/run-probe.sh`.

**Releasing:** `scripts/bump-version.sh X.Y.Z`, add a `## vX.Y.Z` section to `CHANGELOG.md`, commit, push a `vX.Y.Z` tag. CI checks the versions match, builds the `.deb` and `.dmg`, smoke-tests both and publishes the release with `SHA256SUMS`.

---

## Known Limitations

- Buds must be paired in the OS before first use (no in-app pairing yet)
- Linux backend is built and tested in CI but has had little real-hardware use since the Rust rewrite
- Now-playing is Linux-only (macOS has no public API for other apps' playback)
- macOS builds are Apple Silicon only and not notarized
- Gesture remapping sends correctly; real-device verification is ongoing
- Dial wheel is macOS-only and still being verified on real buds
- Only tested on **CMF Buds Pro 2** — other CMF/Nothing devices untested

---

## Contributing

Built by one person reverse engineering in spare time. Help wanted:

- Verify gesture remapping on your device
- Test on other Nothing/CMF earbuds
- Add "Find My Buds" ring feature
- Test the macOS build on more hardware
- Run the v1 Linux build on real hardware and report back

PRs welcome. Open an issue if something's broken.

---

## Acknowledgements

- [BudsLink](https://github.com/maniacx/BudsLink) by maniacx — proved RFCOMM worked, provided protocol reference
- [Nothing Archive](https://nothingarchive.tech) — community hub for the Nothing/CMF ecosystem
- [dial-control](https://github.com/Yuvraj675/dial-control) by Yuvraj Gupta — case-dial radial menu for the same buds; the dial wheel is its code (MIT), and its macOS objc FFI approach informed the IOBluetooth backend

---

## License

MIT — do whatever you want with it.

---

<div align="center">

**If this saved your ANC settings, star the repo ⭐**

`· · · · · · · · · · · · · · · · · · · · · · · · ·`

</div>
