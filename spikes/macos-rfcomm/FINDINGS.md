# macOS RFCOMM spike — findings (2026-11-28)

**Result: PASS.** Rust opened the RFCOMM channel to CMF Buds Pro 2 (`2C:BE:EE:F0:00:3C`)
through IOBluetooth and got a battery reply.

```
device 2C:BE:EE:F0:00:3C connected=true
performSDPQuery rc=0x0
sdp complete status=0x0
rfcomm channel id=15
tx 55600107c00000006d1f
rx 15 bytes: 556001074005000002026403641cbc
PASS: reply frame received (15 bytes)
```

Reply decodes as cmd `0x4007` (battery response, bit 15 cleared), payload
`02 02 64 03 64` → left 100 %, right 100 %.

## Crates

- `objc2 0.6`, `objc2-foundation 0.3`, `objc2-io-bluetooth 0.3.2` (default features).
- Delegate via `define_class!` implementing `IOBluetoothRFCOMMChannelDelegate`; the
  SDP callback (`sdpQueryComplete:status:`) is an informal protocol, declared as a
  plain method in the class.
- `IOReturn` is `c_int`. RFCOMM channel id from SDP: **15**.

## Gotchas

1. **TCC kills the process (SIGABRT, exit 134, no output)** on first Bluetooth use
   unless the *responsible process* has `NSBluetoothAlwaysUsageDescription`.
   A CLI binary started from a terminal/agent inherits the parent as responsible
   process (crash report showed `responsibleProc: "stable"`), so embedding an
   Info.plist in the binary (`build.rs` `-sectcreate __TEXT __info_plist`) is not
   enough on its own. Fix: wrap in a minimal `.app` and launch via `open`
   (`run-as-app.sh`). The Tauri app gets this for free from its bundle Info.plist —
   set `NSBluetoothAlwaysUsageDescription` there.
2. `open --stdout/--stderr` fails with `-10810` here; the spike redirects its own
   output to `$CMF_SPIKE_LOG` instead (`open --env`).
3. Everything on the main thread, pumping `NSRunLoop::runUntilDate` in 50 ms
   slices (same constraint as the Python port).

## CRC

The buds' frame CRC (`0xbc1c`) matches **CRC-16/ARC (poly 0xA001, init 0xFFFF)
over the payload only**, not over header + payload (which gives `0x5833`).
Our requests use the whole-frame CRC and the buds accept them anyway.
One sample only — confirm on more frames in Phase 2 before enabling CRC validation
in `cmf-core` decode.

## Run

```
spikes/macos-rfcomm/run-as-app.sh            # default MAC
spikes/macos-rfcomm/run-as-app.sh AA:BB:...  # other buds
```
