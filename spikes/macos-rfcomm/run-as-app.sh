#!/bin/bash
# Wraps the spike in a minimal .app and launches it via LaunchServices so the
# spike is its own TCC "responsible process" (a binary started from a terminal
# or agent inherits the parent's Bluetooth permission and plist instead).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cargo build -q -p macos-rfcomm --manifest-path "$root/Cargo.toml"
app="$root/target/debug/MacosRfcomm.app"
rm -rf "$app" && mkdir -p "$app/Contents/MacOS"
cp "$root/target/debug/macos-rfcomm" "$app/Contents/MacOS/macos-rfcomm"
sed 's|<dict>|<dict>\n\t<key>CFBundleExecutable</key>\n\t<string>macos-rfcomm</string>\n\t<key>CFBundlePackageType</key>\n\t<string>APPL</string>|' \
  "$root/spikes/macos-rfcomm/Info.plist" > "$app/Contents/Info.plist"
codesign --force --sign - "$app" >/dev/null 2>&1
log="$root/target/debug/macos-rfcomm.log"
: > "$log"
open -W --env CMF_SPIKE_LOG="$log" "$app" --args "$@" || true
cat "$log"
