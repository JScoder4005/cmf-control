#!/bin/bash
# Fails unless package.json, tauri.conf.json and src-tauri/Cargo.toml agree
# (and match $1 when given, e.g. the tag without its leading v).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
pkg=$(python3 -c 'import json;print(json.load(open("package.json"))["version"])')
conf=$(python3 -c 'import json;print(json.load(open("src-tauri/tauri.conf.json"))["version"])')
cargo=$(grep -m1 '^version = ' src-tauri/Cargo.toml | cut -d'"' -f2)
echo "package.json=$pkg tauri.conf.json=$conf Cargo.toml=$cargo${1:+ expected=$1}"
[[ "$pkg" == "$conf" && "$conf" == "$cargo" ]] || { echo "versions disagree" >&2; exit 1; }
[[ -z "${1:-}" || "$1" == "$pkg" ]] || { echo "version $pkg does not match $1" >&2; exit 1; }
