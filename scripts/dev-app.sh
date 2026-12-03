#!/bin/bash
# Build the debug .app and launch it. On macOS it is signed with
# "CMF Control Dev" when that identity exists (scripts/dev-signing-setup.sh),
# so the Bluetooth permission survives rebuilds; otherwise it stays ad-hoc.
# Set CMF_DEBUG_LOG=<file> to log every state snapshot as JSON lines.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
if [[ "$(uname)" != "Darwin" ]]; then
  exec pnpm tauri dev
fi
pnpm tauri build --debug --bundles app
app="$root/target/debug/bundle/macos/CMF Control.app"
if security find-certificate -c "CMF Control Dev" >/dev/null 2>&1; then
  codesign --force --deep --sign "CMF Control Dev" "$app"
  echo "signed with CMF Control Dev"
else
  echo "ad-hoc signed (run scripts/dev-signing-setup.sh for a stable identity)"
fi
# `open` on a running app only focuses it (and ignores --env), so restart it.
pkill -f "CMF Control.app/Contents/MacOS/cmf-control" 2>/dev/null || true
sleep 1
if [[ -n "${CMF_DEBUG_LOG:-}" ]]; then
  open --env CMF_DEBUG_LOG="$CMF_DEBUG_LOG" "$app"
else
  open "$app"
fi
