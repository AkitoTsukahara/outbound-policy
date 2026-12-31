#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
target="${CARGO_TARGET_DIR:-target}"
if [[ $# -gt 1 ]]; then
  echo "Usage: scripts/test-node.sh [ARCHIVE]" >&2
  exit 2
fi
if [[ $# == 0 ]]; then
  scripts/build-node.sh
  mkdir -p "$target/npm"
  destination="$(cd "$target/npm" && pwd)"
  name=$(cd packages/core && npm pack --offline --ignore-scripts --silent --pack-destination "$destination")
  archive="$destination/$name"
else
  archive="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
fi
python3 scripts/release.py npm "$archive"
cargo build --locked -p outbound-policy-cli -p outbound-policy-webhook
cli="$(cd "$target/debug" && pwd)/outbound-policy"
binary="$(dirname "$cli")/outbound-policy-webhook"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp packages/core/test.mjs "$stage/"
for ext in mts cts; do cp scripts/npm-consumer.ts "$stage/consumer.$ext"; done
cd "$stage"
node --version
npm --version
npm install --offline --ignore-scripts --no-audit --no-fund --no-save "$archive"
"${TSC:-tsc}" --version
"${TSC:-tsc}" --strict --target ES2022 --module NodeNext --moduleResolution NodeNext consumer.mts consumer.cts
node consumer.mjs
node consumer.cjs
node test.mjs "$cli" "$root" "$binary"
php "$root/integrations/php/test.php" "$binary"
