# Rust Rewrite Phase 2: `cmf-bt` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A `cmf-bt` crate that connects to the buds on Linux (BlueZ) and macOS (IOBluetooth), runs request/response over RFCOMM, lists paired CMF devices and reads RSSI.

**Architecture:** A portable `Session` (pure Rust, threads + channels) does framing, fsn, request/response matching and routes unsolicited frames to subscribers. It sits on a tiny `Link` trait (write bytes, close) fed by `LinkEvent`s. Each OS backend only opens a link: Linux via BlueZ `Profile1` over D-Bus (zbus, blocking API) handing us the RFCOMM fd; macOS via IOBluetooth (objc2) with all IOBluetooth calls on the main thread through GCD.

**Tech Stack:** `cmf-core`, `thiserror`; Linux `zbus 5` (blocking), `socket2`; macOS `objc2 0.6`, `objc2-foundation 0.3`, `objc2-io-bluetooth 0.3`, `dispatch2`.

**Spec:** `docs/superpowers/specs/2026-11-28-rust-rewrite-design.md` · Phase 1 findings: `spikes/macos-rfcomm/FINDINGS.md`

## Global Constraints

- Mirror Python behaviour (`cmf_control/bt/session.py`, `session_macos.py`, `scanner*.py`, `features/rssi.py`); timeouts `RECV_TIMEOUT_MS 2000`, `CONNECT_TIMEOUT_MS 5000` from `cmf_core::constants`.
- One request in flight at a time (Python holds its lock across the round trip).
- macOS: IOBluetooth objects never leave the main thread. Callers on other threads block on channels; callers on the main thread pump the run loop. The host process must run the main run loop (Tauri does) and carry `NSBluetoothAlwaysUsageDescription`.
- Linux code must compile on CI (ubuntu-latest); it cannot be run on the dev Mac.
- No buds available during this phase: hardware checks are deferred to an `examples/probe.rs` run later.

## Review Focus

1. **Unsolicited frame (battery/ANC notify) arrives while a request waits** → must reach notification subscribers and not be taken as the response. → Task 1 `notification_during_request_is_routed`.
2. **Link closes mid-request** (buds put in case) → `send` returns `BtError::Closed` promptly, not after the timeout; later sends return `NotConnected`. → Task 1 `close_mid_request_errors_fast`.
3. **Response split across reads / garbage before it** → still matched (FrameReader). → Task 1 `split_response_matched`.
4. **Paired buds with a custom name** ("Maya") → scanner still finds them by Nothing OUI `2C:BE:EE`. → Task 1 `matches_by_oui`.
5. **Connect when buds are paired but not connected / not paired** → clear `BtError` within the connect timeout, no hang. → Task 2 probe step + Task 3 code path.

---

## File Structure

```
crates/cmf-bt/Cargo.toml
crates/cmf-bt/src/lib.rs        # re-exports; connect()/scan()/rssi() dispatch to backend
crates/cmf-bt/src/error.rs      # BtError
crates/cmf-bt/src/link.rs       # Link trait, LinkEvent
crates/cmf-bt/src/session.rs    # Session (portable) + FakeLink tests
crates/cmf-bt/src/device.rs     # BtDevice, is_cmf_device, rssi_to_bars
crates/cmf-bt/src/macos/{mod.rs,delegate.rs,main_thread.rs}
crates/cmf-bt/src/linux/{mod.rs,profile.rs}
crates/cmf-bt/examples/probe.rs # hardware check: scan, connect, battery, rssi
```

---

### Task 1: Portable core — error, link, session, device

**Interfaces (Produces):**
- `pub enum BtError { NotConnected, Closed, Timeout(&'static str), DeviceNotFound(String), Os(String), Protocol(cmf_core::CoreError), Unsupported }`
- `pub enum LinkEvent { Data(Vec<u8>), Closed }`
- `pub trait Link: Send + Sync { fn write(&self, bytes: &[u8]) -> Result<(), BtError>; fn close(&self); }`
- `Session::new(link: Box<dyn Link>, events: mpsc::Receiver<LinkEvent>) -> Session` (spawns reader thread)
- `Session::send(&self, req: Message) -> Result<Message, BtError>` (2 s), `send_timeout(&self, req, Duration)`, `send_nowait(&self, req) -> Result<(), BtError>`, `subscribe(&self) -> mpsc::Receiver<Message>`, `is_connected(&self) -> bool`, `close(&self)`. `Session` is `Send + Sync`; fsn assigned by the session, wrapping at 255.
- `pub struct BtDevice { pub address: String, pub name: String }`, `is_cmf_device(name: &str, address: &str) -> bool` (name contains "cmf"/"nothing" case-insensitive, or address starts with `2C:BE:EE`), `rssi_to_bars(Option<i16>) -> &'static str` (Python thresholds -50/-60/-70/-80).

- [ ] Tests (FakeLink with auto-responder): `send_returns_matching_response`, `fsn_increments_per_send`, `send_times_out`, `notification_during_request_is_routed`, `unmatched_frame_goes_to_subscribers`, `split_response_matched`, `close_mid_request_errors_fast` (< 500 ms), `send_after_close_is_not_connected`, `send_nowait_writes_encoded_frame`; device: `matches_by_name`, `matches_by_oui`, `rejects_other`, `rssi_bars_thresholds`.
- [ ] Run → fail; implement; run → pass; clippy clean; commit `feat(bt): portable session over Link trait`.

### Task 2: macOS backend

**Interfaces:** `cmf_bt::connect(address: &str) -> Result<Session, BtError>`, `cmf_bt::paired_devices() -> Result<Vec<BtDevice>, BtError>` (all paired, then filtered by `is_cmf_device` in `scan()`), `cmf_bt::scan() -> Result<Vec<BtDevice>, BtError>`, `cmf_bt::rssi(address: &str) -> Option<i16>` (IOBluetooth `rawRSSI`, 127 = unavailable → None).

- `main_thread.rs`: `run_on_main<R: Send>(f: impl FnOnce() -> R + Send) -> R` (direct if already main, else `DispatchQueue::main().exec_sync`) and `wait<T>(rx, timeout, what) -> Result<T, BtError>` (main thread: pump `NSRunLoop` 50 ms slices; else `recv_timeout`).
- `delegate.rs`: class with ivars holding `Sender<Setup>` (SDP done, open status) and `Sender<LinkEvent>`; methods from the spike.
- `mod.rs`: connect flow from the spike (device lookup → require connected → SDP → channel id → open async), each wait bounded by `CONNECT_TIMEOUT_MS`; channel + delegate kept in a main-thread `thread_local` registry keyed by link id; `MacLink::write` runs `writeSync` on main; `close` runs `closeChannel` and removes the registry entry.
- [ ] `cargo build -p cmf-bt`; clippy clean.
- [ ] `examples/probe.rs`: runs `scan()`, prints devices; spawns a worker that `connect()`s, sends battery, prints parsed status + RSSI, while the main thread pumps the run loop. Wrap via `run-as-app.sh` pattern (`crates/cmf-bt/examples/run-probe.sh`).
- [ ] Probe with buds disconnected: expect `scan` lists "Maya" and `connect` fails fast with a not-connected error. (Full hardware pass deferred until buds are back.)
- [ ] Commit `feat(bt): macOS IOBluetooth backend`.

### Task 3: Linux backend

- `profile.rs`: `#[zbus::interface(name = "org.bluez.Profile1")]` object with `NewConnection(device: ObjectPath, fd: zvariant::OwnedFd, props: HashMap<String, OwnedValue>)` → sends fd on a channel; `RequestDisconnection`, `Release` no-ops.
- `mod.rs`: `connect()` = system bus → serve profile at `/org/cmfcontrol/profile_<pid>` → `ProfileManager1.RegisterProfile(path, NOTHING_UUID, {Name: "CMF Control", Role: "client", AutoConnect: false})` (unregister first; retry ×3 on AlreadyExists/NotPermitted with 3 s wait, as Python) → find device path via `ObjectManager.GetManagedObjects` → `Device1.ConnectProfile(uuid)` on a detached thread → wait fd ≤ 5 s → `socket2::Socket` reader thread emits `LinkEvent`s; `LinuxLink` writes with `write_all`, `close` = `shutdown(Both)` + `UnregisterProfile`.
  `paired_devices()` = Device1 objects with `Paired == true` (Address, Name/Alias). `rssi()` = `Device1.RSSI` property (absent → None).
- [ ] `cargo check -p cmf-bt --target x86_64-unknown-linux-gnu` locally; clippy clean on that target.
- [ ] Commit `feat(bt): Linux BlueZ backend`.

### Task 4: CI

- [ ] `rust.yml`: test + clippy `cmf-core` and `cmf-bt` on ubuntu-latest and macos-latest (Linux job installs `libdbus-1-dev` only if zbus needs it — it does not; pure Rust).
- [ ] Push, watch run, both green. Commit `ci: build and test cmf-bt`.
