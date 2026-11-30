#!/bin/bash
# macOS dev only. Creates a self-signed code-signing identity "CMF Control Dev"
# in the login keychain. Ad-hoc signed builds get a new identity on every
# rebuild, so macOS re-asks for Bluetooth each time; signing with a fixed
# certificate makes the grant stick (TCC then pins identifier + certificate).
# Remove later with: security delete-identity -c "CMF Control Dev"
set -euo pipefail
NAME="CMF Control Dev"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "\"$NAME\" already exists."
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$tmp/key.pem" -out "$tmp/cert.pem" -subj "/CN=$NAME" \
  -addext "basicConstraints=critical,CA:false" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "extendedKeyUsage=critical,codeSigning" 2>/dev/null
# macOS `security` only reads PKCS#12 written with the legacy algorithms.
pass="cmf-dev-$$"
openssl pkcs12 -export -legacy -inkey "$tmp/key.pem" -in "$tmp/cert.pem" -name "$NAME" \
  -out "$tmp/id.p12" -passout "pass:$pass" 2>/dev/null \
  || openssl pkcs12 -export -inkey "$tmp/key.pem" -in "$tmp/cert.pem" -name "$NAME" \
    -out "$tmp/id.p12" -passout "pass:$pass"
security import "$tmp/id.p12" -k "$KEYCHAIN" -P "$pass" -T /usr/bin/codesign
echo "Created \"$NAME\". Build with scripts/dev-app.sh."
