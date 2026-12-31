#!/usr/bin/env bash
# Rehearse installation in two disposable slots. Never sign a release with this key.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release -p outbound-policy-cli
cli="$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd)/outbound-policy"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
umask 077
cd "$scratch"
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out test.pem 2>/dev/null
openssl pkey -in test.pem -pubout -out test.pub
cp "$cli" outbound-policy
shasum -a 256 outbound-policy > SHA256SUMS
openssl dgst -sha256 -sign test.pem -out SHA256SUMS.sig SHA256SUMS
openssl dgst -sha256 -verify test.pub -signature SHA256SUMS.sig SHA256SUMS
shasum -a 256 -c SHA256SUMS
for slot in previous current; do
  mkdir "$slot"
  install -m 755 outbound-policy "$slot/outbound-policy"
  (cd "$slot" && shasum -a 256 -c ../SHA256SUMS)
done
for slot in previous current previous; do
  "$PWD/$slot/outbound-policy" --json --version
  printf '%s\n' '{"op":"inspect","policy":"{\"schema_version\":1,\"policy_version\":\"test\",\"mode\":\"enforce\",\"rules\":[]}","observations":[]}' |
    "$PWD/$slot/outbound-policy" --json ide |
    python3 -c 'import json,sys; d=json.load(sys.stdin); assert d["core"] == d["version"] and d["decisions"] == []'
done
