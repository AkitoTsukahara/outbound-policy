#!/usr/bin/env bash
set -euo pipefail
# Build as the calling user. Only configure addresses inside a fresh namespace.
binary=$(cargo test --locked -p outbound-policy-guard --test isolated --no-run --message-format=json |
  jq -er 'select(.reason == "compiler-artifact" and .target.name == "isolated") | .executable')
sudo unshare --net -- bash -euc '
  ip link set lo up
  for address in 8.0.0.1 8.0.0.2 10.1.1.1 10.1.1.2; do
    ip addr add "$address/32" dev lo
  done
  test -z "$(ip route show default)"
  exec sudo -u "$1" env ISOLATED_GUARD_TEST=1 timeout 30s "$2" --ignored --nocapture
' bash "$(id -un)" "$binary"
