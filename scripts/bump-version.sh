#!/bin/bash
# Sets the app version everywhere it lives, so the release workflow's version
# check passes. Usage: scripts/bump-version.sh 1.0.1
set -euo pipefail
v="${1:?usage: $0 <version, e.g. 1.0.1>}"
[[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "not semver: $v" >&2; exit 1; }
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
python3 - "$v" <<'PY'
import json, re, sys
v = sys.argv[1]
for path in ("package.json", "src-tauri/tauri.conf.json"):
    d = json.load(open(path))
    d["version"] = v
    with open(path, "w") as f:
        json.dump(d, f, indent=2)
        f.write("\n")
p = "src-tauri/Cargo.toml"
s = open(p).read()
s = re.sub(r'(?m)^version = "[^"]+"', f'version = "{v}"', s, count=1)
open(p, "w").write(s)
PY
cargo update -q -p cmf-control --offline 2>/dev/null || cargo update -q -p cmf-control
echo "version set to $v"
