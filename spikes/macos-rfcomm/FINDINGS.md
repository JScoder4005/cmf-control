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

## Phase 2 probe on real buds (2026-11-28, `crates/cmf-bt/examples/run-probe.sh`)

Full `cmf-bt` stack on macOS: connect 0.75–1.15 s from a worker thread, every
feature request answered. Firmware `1.0.1`.

- **CRC confirmed: 10/10 response frames carry CRC-16/ARC over the payload only.**
- `rawRSSI` returns `0` for the connected buds → treated as unavailable.
- Custom EQ get (`0xC044`) returned 5 zero bytes (`0000000000`) while the preset was
  Balanced; `parse_custom_eq` needs ≥ 45 → `ShortPayload`. Python has the same gap.
  Decide in Phase 3 (treat short as flat, or only query while preset = Custom).
- In-ear get returned a 29-byte table: count `0x0e` then 14 `(key, value)` pairs
  (`01 01, 02 00, 03 01, 07 01, 09 01, 0a 00, 0b 00, 0c 01, 0e 01, 0f 01, 12 01, 15 01, 16 01, 18 01`).
  `parse_in_ear` reads `p[2]` = value of key 1, same as Python. Likely a general settings table.
- Gestures get returned **15 slots, including device `4` = case dial**:

  | device | button | gesture | action |
  |---|---|---|---|
  | 4 | 1 | 1 (single) | 0x02 play/pause |
  | 4 | 1 | 2 (double) | 0x09 next track |
  | 4 | 9 | 2 | 0x19 (unknown) |
  | 4 | 1 | 3 (triple) | 0x01 |
  | 4 | 9 | 3 | 0x1a (unknown) |
  | 4 | 1 | 7 (hold) | 0x01 |
  | 4 | 1 | 10 | 0x17 (unknown) |

  Buds also report gesture type `9` (action 1) on both buds. These are the dial
  slots needed to configure the dial for dial-control without Nothing X.
