#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release -p outbound-policy-cli
scripts/build-node.sh
rustc -Vv
node -v
cargo run --locked --release -p outbound-policy-core --example benchmark
node scripts/benchmark.mjs "${CARGO_TARGET_DIR:-target}/release/outbound-policy"
