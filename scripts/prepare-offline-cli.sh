#!/usr/bin/env bash
# Internal build inputs only. No executables, signing keys or user Cargo settings.
set -euo pipefail
cd "$(dirname "$0")/.."
commit=$(git rev-parse --verify "${1:-HEAD}^{commit}")
dest="${CARGO_TARGET_DIR:-target}/offline-cli"
mkdir -p "$dest"
dest=$(cd "$dest" && pwd)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
name="outbound-policy-src-$commit"
git archive --prefix="$name/" "$commit" Cargo.toml Cargo.lock crates LICENSE | tar -xf - -C "$stage"
(
  cd "$stage/$name"
  mkdir .cargo
  cargo vendor --locked --versioned-dirs vendor > config.toml
  mv config.toml .cargo/
)
tar -czf "$dest/$name.tar.gz" -C "$stage" "$name"
cd "$dest"
shasum -a 256 "$name.tar.gz"
