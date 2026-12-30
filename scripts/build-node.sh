#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --target wasm32-unknown-unknown -p outbound-policy-wasm
wasm-bindgen --target nodejs --no-typescript --out-dir packages/core/dist --out-name bindings \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/outbound_policy_wasm.wasm"
cp LICENSE packages/core/dist/LICENSE
python3 scripts/release.py wasm
