#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Keep local paths out of panic locations embedded in the Wasm.
cargo_home=${CARGO_HOME:-"$HOME/.cargo"}
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$cargo_home=/cargo --remap-path-prefix=$PWD=/workspace" \
  cargo build --locked --release --target wasm32-unknown-unknown -p outbound-policy-wasm
wasm-bindgen --remove-name-section --target nodejs --no-typescript --out-dir packages/core/dist --out-name bindings \
  "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/outbound_policy_wasm.wasm"
cp LICENSE packages/core/dist/LICENSE
python3 scripts/release.py wasm
