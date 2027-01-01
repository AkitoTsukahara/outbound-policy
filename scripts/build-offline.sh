#!/bin/bash
# Run from an extracted Apple Silicon kit. Do not retry a rejected binary.
set -euo pipefail

check_rustc() {
  local compiler=$1 output status present host
  if [[ ! -f "$compiler" || ! -x "$compiler" ]]; then
    echo 'rustc status=not-run executable=no host=not-checked' >&2
    return 1
  fi
  echo "rustc start=$(date -u +%FT%TZ)"
  if output=$("$compiler" -vV 2>/dev/null); then status=0; else status=$?; fi
  if [[ -f "$compiler" ]]; then present=yes; else present=no; fi
  host=not-checked
  if [[ $status == 0 ]]; then
    if grep -Fxq 'host: aarch64-apple-darwin' <<< "$output"; then host=match; else host=mismatch; fi
  fi
  echo "rustc status=$status present=$present host=$host"
  if [[ $status != 0 ]]; then return "$status"; fi
  [[ $present == yes && $host == match ]]
}

main() {
  umask 077
  export PATH=/usr/bin:/bin:/usr/sbin:/sbin
  local root work tools component name src cli ver reply
  root=$(pwd -P)
  if [[ $# == 1 && $1 == --bundled ]]; then
    tools=''
  elif [[ $# == 2 && $1 == --toolchain && $2 == /* ]]; then
    tools=$2
  else
    echo 'Usage: bash build-offline.sh --toolchain /absolute/rust/bin | --bundled' >&2
    return 2
  fi
  [[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || { echo 'Apple Silicon macOS required' >&2; return 1; }
  shasum -a 256 -c SHA256SUMS
  xcode-select -p >/dev/null 2>&1 && xcrun --sdk macosx --show-sdk-path >/dev/null 2>&1 && xcrun --find clang >/dev/null 2>&1 || {
    echo 'Xcode Command Line Tools and macOS SDK required' >&2; return 1;
  }
  work=$(mktemp -d "$root/work.XXXXXXXX")
  export CARGO_HOME="$work/cargo-home" CARGO_TARGET_DIR="$work/target" CARGO_NET_OFFLINE=true
  unset RUSTFLAGS RUSTC_WRAPPER RUSTC_WORKSPACE_WRAPPER CARGO_ENCODED_RUSTFLAGS RUSTUP_TOOLCHAIN
  mkdir "$CARGO_HOME"
  cd "$work"
  if [[ -z "$tools" ]]; then
    mkdir rust
    for component in rustc rust-std cargo; do
      name="$component-1.101.0-aarch64-apple-darwin"
      tar -xf "$root/toolchain/$name.tar.xz"
      /bin/bash "$name/install.sh" --prefix="$work/rust" --disable-ldconfig
    done
    tools="$work/rust/bin"
  fi
  export PATH="$tools:$PATH" RUSTC="$tools/rustc"
  check_rustc "$RUSTC"
  "$tools/cargo" -V
  src=outbound-policy-src-a4d3765a45b4ff24193c66627b6161ebf1cb41fb
  tar -xzf "$root/source/$src.tar.gz"
  cd "$src"
  "$tools/cargo" build --frozen --release -p outbound-policy-cli
  cli="$work/target/release/outbound-policy"
  ver=$("$cli" --json --version)
  [[ $ver == '{"core":"0.1.0","version":"0.1.0"}' ]] || { echo 'CLI version mismatch'; return 1; }
  reply=$(printf '%s\n' '{"op":"inspect","policy":"{\"schema_version\":1,\"policy_version\":\"test\",\"mode\":\"enforce\",\"rules\":[]}","observations":[]}' | "$cli" --json ide)
  [[ "$reply" == *'"decisions":[]'* && "$reply" == *'"core":"0.1.0"'* ]] || { echo 'Invalid IDE response'; return 1; }
  printf '%s\n' "$ver" 'IDE response OK. CLI path:' "$cli"
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then main "$@"; fi
