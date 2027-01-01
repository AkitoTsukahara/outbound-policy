#!/usr/bin/env bash
# CI rehearsal without vendor credentials or uploads.
set -euo pipefail
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

sample=$(TMPDIR="$scratch" scripts/prepare-idea-sample.sh)
javac --release 21 -d "$scratch/classes" "$sample/src/Billing.java"
cmp examples/billing.json "$sample/src/outbound-policy.json"
reports="$sample/reports"
target/release/outbound-policy --json diff \
  "$reports/policy-1.json" "$reports/scope-1.json" "$reports/events-1.jsonl" \
  "$reports/policy-2.json" "$reports/scope-2.json" "$reports/events-2.jsonl" |
  python3 -c 'import json, sys
result = json.load(sys.stdin)
if result["violation_incomparable"] or not result["difference"]["changes"]:
    sys.exit("Expected comparable sample reports with changes")'

fetch_tool() {
  curl --fail --silent --show-error --retry 3 "https://repo.maven.apache.org/maven2/org/jetbrains/$1" -o "$2"
  printf '%s  %s\n' "$3" "$2" | shasum -a 256 -c -
}
export SIGNER="$scratch/signer.jar"
export VERIFIER="$scratch/verifier.jar"
fetch_tool marketplace-zip-signer/0.1.45/marketplace-zip-signer-0.1.45-cli.jar "$SIGNER" \
  fc48b8a4165907e8164fc2a1256ed0d0fe6f7b25acb33ac48660ab13e7f64bb8
fetch_tool intellij/plugins/verifier-cli/1.411/verifier-cli-1.411-all.jar "$VERIFIER" \
  d6cc1c1f17761bb5efff187f98b63fb792c7ef2a2fb9202bb5dbea05ebc02bfa

# On a fresh Linux runner use the IDE unpacked by the Gradle test/build step.
IDE=$(python3 - "${GRADLE_USER_HOME:-$HOME/.gradle}" <<'PY'
import json, sys
from pathlib import Path

matches = []
for path in (Path(sys.argv[1]) / 'caches').glob('*/transforms/*/transformed/**/product-info.json'):
    info = json.loads(path.read_text())
    if info.get('productCode') == 'IU' and info.get('buildNumber') == '263.9005.84':
        matches.append(path.parent.parent if path.parent.name == 'Resources' else path.parent)
if len(matches) != 1:
    sys.exit('Expected one IDEA 2026.3.2 installation in the Gradle cache')
print(matches[0])
PY
)
export IDE
scripts/check-idea-signature.sh
(cd target/idea-test-signatures && shasum -a 256 -c SHA256SUMS)
scripts/verify-idea.sh target/idea-test-signatures/outbound-policy-idea-0.1.0-test-signed.zip
