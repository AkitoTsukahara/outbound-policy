#!/usr/bin/env bash
# Local rehearsal only. The ephemeral certificate carries no publisher identity.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SIGNER:?Set SIGNER to the absolute path of the Marketplace ZIP Signer CLI jar}"
version=$(python3 -c 'import json; print(json.load(open("packages/core/package.json"))["version"])')
base="outbound-policy-idea-$version"
unsigned="$PWD/integrations/intellij/build/distributions/$base.zip"
stage="${CARGO_TARGET_DIR:-target}/idea-test-signatures"
mkdir -p "$stage"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
umask 077
openssl req -x509 -newkey rsa:3072 -nodes -days 2 -subj '/CN=Outbound Policy local test only' \
  -keyout "$scratch/key.pem" -out "$scratch/test.crt" 2>/dev/null
signed="$base-test-signed.zip"
java -jar "$SIGNER" sign -in "$unsigned" -out "$scratch/$signed" \
  -key-file "$scratch/key.pem" -cert-file "$scratch/test.crt"
java -jar "$SIGNER" verify -in "$scratch/$signed" -cert "$scratch/test.crt"
python3 scripts/release.py ide-signed "$unsigned" "$scratch/$signed"
cp "$scratch/$signed" "$scratch/test.crt" "$stage/"
(cd "$stage" && shasum -a 256 "$signed" test.crt > SHA256SUMS && cat SHA256SUMS)
