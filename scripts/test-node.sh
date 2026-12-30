#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build-node.sh
cargo build --locked -p outbound-policy-cli -p outbound-policy-webhook
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
archive=$(cd packages/core && npm pack --offline --ignore-scripts --silent --pack-destination "$stage")
cp packages/core/test.mjs "$stage/"
root="$PWD"
cli="$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)/outbound-policy"
cd "$stage"
npm install --offline --ignore-scripts --no-audit --no-fund --no-save "./$archive"
binary="$(dirname "$cli")/outbound-policy-webhook"
node test.mjs "$cli" "$root" "$binary"
php "$root/integrations/php/test.php" "$binary"
