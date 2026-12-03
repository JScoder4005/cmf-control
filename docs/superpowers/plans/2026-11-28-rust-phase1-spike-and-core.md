# Rust Rewrite Phase 1: macOS RFCOMM spike + `cmf-core` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove Rust can talk RFCOMM to the buds on macOS, then port the whole wire protocol and every feature's request/parse logic into a pure, tested `cmf-core` crate.

**Architecture:** Cargo workspace at repo root on branch `rust-rewrite`. `spikes/macos-rfcomm` is a throwaway binary. `crates/cmf-core` is a pure library: it builds request `Message`s and parses response payloads; it does no I/O. Bluetooth transport (`cmf-bt`), the Tauri app and the UI are later plans.

**Tech Stack:** Rust 1.95 stable (edition 2021), `thiserror`; spike uses `objc2` + `objc2-foundation` + `objc2-io-bluetooth` (builder may fall back to raw `objc_msgSend` like dial-control `macos/ffi.rs`).

**Spec:** `docs/superpowers/specs/2026-11-28-rust-rewrite-design.md`

## Global Constraints

- Python code on `master` keeps shipping; all work on branch `rust-rewrite`. Do not delete or modify `cmf_control/`.
- Wire values copied exactly from `cmf_control/protocol/constants.py` and `features/*.py`; Python tests are the reference behaviour.
- `cmf-core` has no OS, async or Bluetooth dependencies.
- Code adapted from dial-control (MIT, © 2026 Yuvraj Gupta) gets a header comment crediting it.
- macOS 14+ Apple Silicon; Linux BlueZ.

## Review Focus

1. **Garbage or partial bytes in the receive stream** (stray bytes before 0x55, a frame split across two reads, two frames in one read): the reader must resync and return every complete frame, not stall. Python's `_recv_response` stalls until timeout on a bad leading byte. → Task 3 tests.
2. **Payload length field > 512 in a corrupted header**: must be rejected and skipped, not allocate or wait for 64 KB. → Task 3 test `skips_frame_with_oversized_length`.
3. **Response command differs from request** (0xC007 request → 0x4007 response; bit 15 cleared): matching must use `cmd & 0x7FFF`. → Task 2 test `response_matches_request`.
4. **Short/empty payloads from the buds** for every getter: return `CoreError::ShortPayload`, never panic on index. → each feature test has a short-payload case.
5. **Out-of-range user values** (custom EQ ±99 dB, bass level overflow, unknown EQ preset): clamp or reject exactly like Python. → Tasks 4 and 5 tests.

---

## File Structure

```
Cargo.toml                          # [workspace] members = ["crates/*", "spikes/*"]
.gitignore                          # + /target
spikes/macos-rfcomm/Cargo.toml
spikes/macos-rfcomm/src/main.rs     # throwaway: connect, send battery req, print reply
crates/cmf-core/Cargo.toml
crates/cmf-core/src/lib.rs          # mod decls + re-exports
crates/cmf-core/src/error.rs        # CoreError
crates/cmf-core/src/constants.rs    # all CMD_*, SOF, CTRL_*, UUID, MAC, timeouts
crates/cmf-core/src/codec.rs        # Message encode/decode, crc16
crates/cmf-core/src/reader.rs       # FrameReader: stream -> frames, resync
crates/cmf-core/src/features/mod.rs
crates/cmf-core/src/features/{toggles,bass,eq,custom_eq,anc,battery,gestures,firmware}.rs
```

Tests live in each module's `#[cfg(test)] mod tests`.

---

### Task 1: Workspace + macOS RFCOMM spike (throwaway, needs real buds)

**Files:**
- Create: `Cargo.toml`, `spikes/macos-rfcomm/Cargo.toml`, `spikes/macos-rfcomm/src/main.rs`
- Modify: `.gitignore` (add `/target`)

**Interfaces:**
- Produces: knowledge only — which IOBluetooth calls work from Rust, run-loop requirements. Record findings in `spikes/macos-rfcomm/FINDINGS.md`.

- [ ] **Step 1:** `git checkout -b rust-rewrite`; create workspace `Cargo.toml` (`resolver = "2"`, members `crates/*`, `spikes/*`).
- [ ] **Step 2:** Write `main.rs` mirroring `cmf_control/bt/session_macos.py` `connect()`:
  `IOBluetoothDevice::deviceWithAddressString("2C:BE:EE:F0:00:3C")` (overridable via argv[1]) → require `isConnected` → `performSDPQuery` with delegate → `getServiceRecordForUUID(aeac4a03-dff5-498f-843a-34487cf133eb)` → `getRFCOMMChannelID` → `openRFCOMMChannelAsync` with a delegate class (objc2 `define_class!`) implementing `rfcommChannelOpenComplete:status:`, `rfcommChannelData:data:length:`, `rfcommChannelClosed:`, `sdpQueryComplete:status:`.
  Everything on the main thread; pump with `NSRunLoop::currentRunLoop().runUntilDate(now+0.05s)` in a loop with 5 s timeout per phase (main-thread requirement confirmed in the Python port).
  After open: write the hand-built battery request bytes for `CMD_BATTERY=0xC007`, fsn 0, empty payload (encode inline; cmf-core does not exist yet), print every received chunk as hex for 2 s, close channel.
- [ ] **Step 3:** `cargo run -p macos-rfcomm` with buds connected in System Settings.
  Expected: prints `channel open id=<n>` and at least one hex chunk starting `55`. Pass = a reply frame arrives.
- [ ] **Step 4:** Write `FINDINGS.md`: crate versions used, channel id, raw reply hex, any gotchas. If it fails, stop and report to Uday before Task 2.
- [ ] **Step 5:** Commit `chore: workspace + macOS RFCOMM spike`.

---

### Task 2: `cmf-core` codec + constants + error

**Files:** Create `crates/cmf-core/{Cargo.toml,src/lib.rs,src/error.rs,src/constants.rs,src/codec.rs}`

**Interfaces:**
- Produces:
  - `pub enum CoreError { TooShort(usize), BadSof(u8), PayloadTooLarge(usize), Truncated, CrcMissing, ShortPayload { what: &'static str, got: usize }, UnknownPreset(u8) }` (derive `Debug, PartialEq, thiserror::Error`).
  - `pub struct Message { pub command: u16, pub payload: Vec<u8>, pub device_type: u8, pub fsn: u8, pub crc: bool, pub rsp_code: u8 }`
  - `Message::new(command: u16, payload: impl Into<Vec<u8>>) -> Message` (device_type 1, fsn 0, crc true, rsp_code 0)
  - `Message::encode(&self) -> Result<Vec<u8>, CoreError>`, `Message::decode(&[u8]) -> Result<Message, CoreError>`, `Message::wire_size(&self) -> usize`, `Message::is_request(&self) -> bool`, `Message::matches_request(&self, request_cmd: u16) -> bool` (`(self.command & 0x7FFF) == (request_cmd & 0x7FFF)`)
  - `pub fn crc16(data: &[u8]) -> u16` (CRC-16/ARC, poly 0xA001, init 0xFFFF)
  - `constants.rs`: every `CMD_*` from Python (use the non-alias names actually used by features: `CMD_BATTERY 0xC007, CMD_GET_ANC 0xC01E, CMD_SET_ANC 0xF00F, CMD_GET_EQ 0xC01F, CMD_SET_EQ 0xF01D, CMD_CUSTOM_EQ_GET 0xC044, CMD_CUSTOM_EQ_SET 0xF041, CMD_GET_GESTURE 0xC018, CMD_SET_GESTURE 0xF003, CMD_IN_EAR_GET 0xC00E, CMD_IN_EAR_SET 0xF004, CMD_LATENCY_GET 0xC041, CMD_LATENCY_SET 0xF040, CMD_BASS_GET 0xC04E, CMD_BASS_SET 0xF051, CMD_SPATIAL_GET 0xC04F, CMD_SPATIAL_SET 0xF052, CMD_FIRMWARE_VERSION 0xC001, CMD_BATTERY_NOTIFY 0xE001, CMD_NOISE_NOTIFY 0xE003`), `SOF 0x55`, `MAX_PAYLOAD 512`, `CTRL_CRC 0x20`, `CTRL_MULTIFRAME 0x40`, `DEVICE_TYPE_CORSOLA 1`, `NOTHING_UUID`, `CLASSIC_MAC`, `RECV_TIMEOUT_MS 2000`, `CONNECT_TIMEOUT_MS 5000`.

Encode layout (from `codec.py`): `[SOF][ctrl u16 LE][cmd u16 LE][len u16 LE][fsn][payload][crc u16 LE if crc]`, ctrl = `rsp_code&0x1F | CTRL_CRC(if crc) | CTRL_MULTIFRAME | (device_type&0xF)<<8`, CRC over header+payload. Decode does **not** validate CRC (device variant unpinned).

- [ ] **Step 1: Write failing tests** in `codec.rs` porting `tests/test_codec.py` 1:1: `encode_roundtrip`, `encode_starts_with_sof`, `encode_with_payload_roundtrip` (payload `[1,1,0]`, cmd 0xC01E), `decode_bad_sof` (→ `BadSof(0)`), `decode_crc_not_validated`, `decode_too_short` (`[0x55,0x20,0x00]` → `TooShort(3)`), `empty_payload`, `decode_truncated_payload` (len 5, 2 bytes → `Truncated`), `encode_payload_too_large` (513 → `PayloadTooLarge(513)`), `crc16_empty_is_ffff`, `wire_size_matches_encoded_len` (crc true and false), plus `response_matches_request` (`Message::new(0x4007, [])`.matches_request(0xC007) is true; `matches_request(0xC01E)` false) and `encode_known_bytes`: `Message::new(0xC007, vec![]).encode()` starts `[0x55, 0x60, 0x01, 0x07, 0xC0, 0x00, 0x00, 0x00]`.
- [ ] **Step 2:** `cargo test -p cmf-core` → FAIL (not compiled).
- [ ] **Step 3:** Implement error, constants, codec.
- [ ] **Step 4:** `cargo test -p cmf-core` → all pass; `cargo clippy -p cmf-core -- -D warnings` clean.
- [ ] **Step 5:** Commit `feat(core): message codec and protocol constants`.

---

### Task 3: `FrameReader` — byte stream to frames with resync

**Files:** Create `crates/cmf-core/src/reader.rs`

**Interfaces:**
- Consumes: `Message::decode`, `SOF`, `MAX_PAYLOAD`, `CTRL_CRC`.
- Produces: `pub struct FrameReader`, `FrameReader::new()`, `FrameReader::push(&mut self, bytes: &[u8]) -> Vec<Message>` (returns every complete frame now available, in order; keeps partial tail buffered). Used by `cmf-bt` in Phase 2.

Algorithm: loop — drop bytes until buffer starts with `SOF`; if < 8 bytes, wait; read `len` from bytes 5..7; if `len > MAX_PAYLOAD`, drop the leading `0x55` and continue (resync); need `8 + len + (2 if ctrl & CTRL_CRC)` bytes, else wait; decode, drain that many, push.

- [ ] **Step 1: Write failing tests:** `single_frame_in_one_push`, `frame_split_across_pushes` (split at byte 3 and at last byte), `two_frames_in_one_push`, `skips_garbage_before_sof` (`[0x00,0xFF] + frame`), `skips_frame_with_oversized_length` (header with len 0xFFFF followed by a valid frame → returns only the valid frame), `partial_tail_kept` (push half a frame → empty vec; push rest → one frame).
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS, clippy clean.
- [ ] **Step 5:** Commit `feat(core): stream frame reader with resync`.

---

### Task 4: Simple features — toggles, bass, EQ, custom EQ

**Files:** Create `features/{mod,toggles,bass,eq,custom_eq}.rs`

**Interfaces** (every getter is a `fn ..._request() -> Message` + `fn parse_...(payload: &[u8]) -> Result<T, CoreError>`; every setter returns a `Message`):
- `toggles.rs`:
  - `game_mode_request()` (0xC041), `parse_game_mode(p) -> bool` (`p[0]==1`, need ≥1), `set_game_mode(bool)` → 0xF040 `[1|2, 0]`
  - `in_ear_request()` (0xC00E), `parse_in_ear(p) -> bool` (`p[2]==1`, need ≥3), `set_in_ear(bool)` → 0xF004 `[1, 1, 1|0]`
  - `spatial_request()` (0xC04F), `parse_spatial(p) -> bool` (`p[0]==1`, need ≥1), `set_spatial(bool)` → 0xF052 `[1|0]`
- `bass.rs`: `pub struct Bass { pub enabled: bool, pub level: u8 }`; `bass_request()` (0xC04E), `parse_bass(p) -> Bass` (`enabled = p[0]==1`, `level = p[1]/2`, need ≥2), `set_bass(enabled: bool, level: u8)` → 0xF051 `[1|0, level.saturating_mul(2)]`
- `eq.rs`: `pub const EQ_PRESETS: [(u8, &str); 7]` = 0 Balanced, 1 Rock, 2 Electronic, 3 Pop, 4 Enhance Vocals, 5 Classical, 6 Custom; `EQ_CUSTOM = 6`; `eq_request()` (0xC01F), `parse_eq(p) -> u8` (need ≥1), `set_eq(preset: u8) -> Result<Message, CoreError>` → 0xF01D `[preset, 0]`, `UnknownPreset` if not in table.
- `custom_eq.rs`: `GAIN_MIN=-6.0`, `GAIN_MAX=6.0`; `pub struct CustomEq { pub bass: i8, pub mid: i8, pub treble: i8 }`; `build_custom_eq_payload(bass: f32, mid: f32, treble: f32) -> [u8; 53]`, `parse_custom_eq(p) -> Result<CustomEq, CoreError>` (need ≥45), `custom_eq_request()` (0xC044), `set_custom_eq(bass, mid, treble) -> Message` (0xF041). Template bytes, offsets (total @1, mid @6, treble @19, bass @32), clamp and `-peak` exactly as `features/custom_eq.py`.

- [ ] **Step 1: Write failing tests** porting `tests/test_eq.py`, `tests/test_custom_eq.py` (including `flat_payload_matches_budslink` with `FLAT_PAYLOAD` bytes copied verbatim — note byte 4 is `0x80`, i.e. `-0.0`), `payload_band_order_is_mid_treble_bass` (bass 4, mid -2, treble 1 → f32 at 6 = -2, 19 = 1, 32 = 4), `payload_total_is_negative_peak_gain` (-5), `payload_clamps_out_of_range` (99/-99 → 6/-6), `parse_roundtrip` (6,-3,2), short payload → `ShortPayload`; plus for each toggle and bass: parse true/false case, short-payload error, and exact set bytes as listed above; `set_bass(true, 200)` encodes level byte `0xFF` (saturating).
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run → PASS, clippy clean.
- [ ] **Step 5:** Commit `feat(core): toggles, bass, EQ and custom EQ`.

---

### Task 5: ANC, battery, gestures, firmware

**Files:** Create `features/{anc,battery,gestures,firmware}.rs`

**Interfaces:**
- `anc.rs`: `pub enum AncMode { Off=0x05, Transparency=0x07, Light=0x03, Medium=0x02, Max=0x01, Adaptive=0x04 }` with `from_byte(u8) -> Option<AncMode>` and `label()` ("Off", "Transparency", "Light ANC", "Medium ANC", "Max ANC", "Adaptive"); `anc_request()` (0xC01E); `parse_anc(p) -> Result<u8, CoreError>` — scan 3-byte tuples `(type, value, pad)`, return value where type==1; else `p[0]` if non-empty; else `ShortPayload`. Return raw `u8` (unknown values must not error). `set_anc(mode: AncMode)` → 0xF00F `[1, mode as u8, 0]`.
- `battery.rs`: `pub struct BatteryStatus { left, right, case: u8, left_charging, right_charging, case_charging: bool }` (derive Default); `LOW_BATTERY_THRESHOLD = 20`; `battery_request()` (0xC007); `parse_battery(p) -> Result<BatteryStatus, CoreError>` (need ≥2; skip count byte p[0]; pairs `(key, val)` from index 1; level `val & 0x7F`, charging `val & 0x80`; keys 2 left, 3 right, 4 case); `is_low_battery(&BatteryStatus) -> bool` (min of non-zero buds ≤ 20; no non-zero buds → false). Also handles `CMD_BATTERY_NOTIFY` payloads (same format).
- `gestures.rs`: `pub struct GestureSlot { device, button_id, gesture_type, action: u8 }`; `ACTIONS` table (0x01 None, 0x02 Play/Pause, 0x08 Prev Track, 0x09 Next Track, 0x0B Voice Assistant, 0x12 Volume Up, 0x13 Volume Down, 0x0A Noise Control); `GESTURE_TYPES` (0x02 Double Tap, 0x03 Triple Tap, 0x07 Hold); `SLOTS: [(&str, u8, u8, u8); 6]` as in `gestures.py`; `gestures_request()` (0xC018); `parse_gestures(p) -> Vec<GestureSlot>` (empty payload → empty vec; count p[0]; stop at incomplete slot); `set_gesture(device, button_id, gesture_type, action) -> Message` → 0xF003 `[1, device, button_id, gesture_type, action]`.
- `firmware.rs`: `firmware_request()` (0xC001); `parse_firmware(p) -> String` (empty → "—"; ASCII lossless chars, trim `\0` and whitespace; empty after trim → hex).

- [ ] **Step 1: Write failing tests** porting `tests/test_anc.py`, `tests/test_battery.py`, `tests/test_gestures.py`: anc tuple parse (`[1,7,0]` → 7), anc empty → error, anc unknown value `[1,0x99,0]` → `0x99`, set_anc bytes; battery `[3,2,87,3,91,4,100]` → 87/91/100, charging bit `[1,2,0xD7]` → left 87 charging, short → error, four `is_low_battery` cases from Python; gestures two-slot parse, empty → empty, truncated slot ignored, set bytes `[1,3,1,2,9]`; firmware `b"1.0.2.3\0"` → `"1.0.2.3"`, empty → `"—"`, `[0xFF,0xFE]` → `"fffe"`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Implement; `lib.rs` re-exports `codec::Message`, `reader::FrameReader`, `error::CoreError`, `features::*`.
- [ ] **Step 4:** `cargo test --workspace` → PASS; clippy clean.
- [ ] **Step 5:** Commit `feat(core): ANC, battery, gestures, firmware`.

---

### Task 6: CI for the Rust workspace

**Files:** Create `.github/workflows/rust.yml`

- [ ] **Step 1:** Workflow on push/PR to `rust-rewrite`: matrix `ubuntu-latest`, `macos-14`, `fail-fast: false`; `dtolnay/rust-toolchain@stable` with clippy; `cargo test -p cmf-core`; `cargo clippy -p cmf-core -- -D warnings`. (Spike excluded from CI.)
- [ ] **Step 2:** Push branch; check run with `gh run watch`. Expected: both jobs green.
- [ ] **Step 3:** Commit `ci: test cmf-core on Linux and macOS`.

---

## Later plans (not this one)

- Phase 2: `cmf-bt` — `Transport` trait, Linux (BlueZ) + macOS (IOBluetooth, from spike findings), scanner, RSSI.
- Phase 3: Tauri shell — state, commands, events, tray, battery history, sleep timer, now playing, notifications.
- Phase 4: React UI, screen by screen.
- Phase 5: release workflow (`.deb`, `.dmg`, SHA256SUMS), v1.0.0.
