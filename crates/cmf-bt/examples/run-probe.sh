#!/bin/bash
# macOS: wrap the probe in a minimal .app with NSBluetoothAlwaysUsageDescription
# and launch it via LaunchServices so TCC lets it use Bluetooth
# (see spikes/macos-rfcomm/FINDINGS.md). Linux: just run it.
set -euo pipefail
root="$(cd "$(dirname "$0")/../../.." && pwd)"
cargo build -q -p cmf-bt --example probe --manifest-path "$root/Cargo.toml"
bin="$root/target/debug/examples/probe"
if [ "$(uname)" != "Darwin" ]; then exec "$bin" "$@"; fi
app="$root/target/debug/CmfProbe.app"
rm -rf "$app" && mkdir -p "$app/Contents/MacOS"
cp "$bin" "$app/Contents/MacOS/probe"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
	<key>CFBundleExecutable</key><string>probe</string>
	<key>CFBundleIdentifier</key><string>io.github.jscoder4005.cmf-control.probe</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>NSBluetoothAlwaysUsageDescription</key><string>Talks to CMF Buds Pro 2 over Bluetooth.</string>
</dict></plist>
PLIST
codesign --force --sign - "$app" >/dev/null 2>&1
log="$root/target/debug/probe.log"
: > "$log"
open -W --env CMF_PROBE_LOG="$log" "$app" --args "$@" || true
cat "$log"
