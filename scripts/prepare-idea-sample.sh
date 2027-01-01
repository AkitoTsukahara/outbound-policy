#!/usr/bin/env bash
# Copy only synthetic inputs. Never include the CLI, real reports or IDE state.
set -euo pipefail
cd "$(dirname "$0")/.."
sample=$(mktemp -d "${TMPDIR:-/tmp}/outbound-policy-sample.XXXXXXXX")
mkdir "$sample/src" "$sample/reports"
cp examples/Billing.java "$sample/src/"
cp examples/billing.json "$sample/src/outbound-policy.json"
for n in 1 2; do
  cp "fixtures/inventory/policy-$n.json" "fixtures/inventory/scope-$n.json" \
     "fixtures/inventory/events-$n.jsonl" "$sample/reports/"
done
printf '%s\n' "$sample"
