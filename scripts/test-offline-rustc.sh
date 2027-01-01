#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/build-offline.sh"
tmp=$(mktemp -d)
trap 'rm -f "$tmp/compiler" "$tmp/moved"; rmdir "$tmp"' EXIT
compiler="$tmp/compiler"
expect() {
  local result code=0
  result=$(check_rustc "$compiler" 2>&1) || code=$?
  [[ $code == "$1" && "$result" == *"$2" && "$result" != *SECRET* ]]
}
expect 1 'status=not-run executable=no host=not-checked'
cat > "$compiler" <<'STUB'
#!/bin/bash
echo SECRET >&2
echo "host: $HOST_TEST"
if [[ $STATUS_TEST == 137 ]]; then mv "$0" "$(dirname "$0")/moved"; fi
exit "$STATUS_TEST"
STUB
chmod 700 "$compiler"
export HOST_TEST=x86_64-apple-darwin STATUS_TEST=0
expect 1 'status=0 present=yes host=mismatch'
export HOST_TEST=aarch64-apple-darwin
expect 0 'status=0 present=yes host=match'
export STATUS_TEST=7
expect 7 'status=7 present=yes host=not-checked'
export STATUS_TEST=137
expect 137 'status=137 present=no host=not-checked'
