#!/usr/bin/env bash
set -euo pipefail
# Build as the calling user. Give each transport its own network namespace.
for target in isolated https_isolated; do
  binary=$(cargo test --locked --test "$target" --no-run --message-format=json |
    jq -er --arg test "$target" 'select(.reason == "compiler-artifact" and .target.name == $test) | .executable')
  # A filtered test run with zero matching tests would otherwise succeed.
  listing=$("$binary" --ignored --list)
  if [[ "$target" == isolated ]]; then
    grep -Fxq 'g01_to_g14_one_shot_https: test' <<< "$listing"
    grep -Fxq 'm01_to_m05_real_http_counts: test' <<< "$listing"
  else
    grep -Fxq 'public_adapter: test' <<< "$listing"
  fi
  sudo unshare --net -- bash -euc '
    ip link set lo up
    for address in 8.0.0.1 8.0.0.2 10.1.1.1 10.1.1.2; do
      ip addr add "$address/32" dev lo
    done
    ip -6 addr add 2400::1/128 dev lo nodad
    test -z "$(ip route show default)"
    test -z "$(ip -6 route show default)"
    exec sudo -u "$1" env ISOLATED_GUARD_TEST=1 timeout 45s "$2" --ignored --nocapture --test-threads=1
  ' bash "$(id -un)" "$binary"
done
