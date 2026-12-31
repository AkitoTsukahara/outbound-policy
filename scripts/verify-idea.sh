#!/usr/bin/env bash
# Verify a local ZIP against an installed IDE, isolated from other plugin caches.
set -euo pipefail
: "${VERIFIER:?Set VERIFIER to the Plugin Verifier CLI all.jar}"
: "${IDE:?Set IDE to the IDE root (Contents on macOS)}"
archive=${1:?Specify the plugin ZIP}
reports=$(mktemp -d "${TMPDIR:-/tmp}/outbound-verifier.XXXXXXXX")
echo "Reports: $reports"
java -Duser.home="$reports/home" -Dplugin.verifier.home.dir="$reports/home" -Xmx2600m \
  -jar "$VERIFIER" check-plugin "$archive" "$IDE" -offline -verification-reports-dir "$reports/results"
verdict=("$reports"/results/*/plugins/dev.outboundpolicy.idea/*/verification-verdict.txt)
[[ ${#verdict[@]} == 1 && -f "${verdict[0]}" ]]
cat "${verdict[0]}"
grep -qx Compatible "${verdict[0]}"
