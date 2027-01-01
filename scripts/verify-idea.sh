#!/usr/bin/env bash
# Verify a local ZIP against an installed IDE, isolated from other plugin caches.
set -euo pipefail
: "${VERIFIER:?Set VERIFIER to the Plugin Verifier CLI all.jar}"
: "${IDE:?Set IDE to the IDE root (Contents on macOS)}"
archive=${1:?Specify the plugin ZIP}
build=$(python3 - "$IDE" <<'PYTHON'
import json, re, sys
from pathlib import Path

root = Path(sys.argv[1])
info = root / "product-info.json"
if not info.exists():
    info = root / "Resources/product-info.json"
product = json.loads(info.read_text())
build = product["buildNumber"]
if product["productCode"] != "IU" or not re.fullmatch(r"263[.][0-9]+[.][0-9]+", build):
    sys.exit("Expected IntelliJ IDEA IU-263.x.y")
print("IU-" + build)
PYTHON
)
reports=$(mktemp -d "${TMPDIR:-/tmp}/outbound-verifier.XXXXXXXX")
echo "Reports: $reports"
java -Duser.home="$reports/home" -Dplugin.verifier.home.dir="$reports/home" -Xmx2600m \
  -jar "$VERIFIER" check-plugin "$archive" "$IDE" -offline -verification-reports-dir "$reports/results"
verdict="$reports/results/$build/plugins/dev.outboundpolicy.idea/0.1.0/verification-verdict.txt"
[[ -f "$verdict" ]]
cat "$verdict"
grep -qx Compatible "$verdict"
