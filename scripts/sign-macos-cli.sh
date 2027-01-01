#!/usr/bin/env bash
# Stage a Developer ID signed CLI locally. Never submit or publish it here.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || {
  echo "Use a native Apple Silicon Mac" >&2
  exit 1
}
[[ ${APPLE_CLI_IDENTITY:-} == "Developer ID Application: "* && ${APPLE_TEAM_ID:-} =~ ^[A-Z0-9]{10}$ ]] || {
  echo "Set the Developer ID Application identity and expected team" >&2
  exit 1
}
target=${CARGO_TARGET_DIR:-target}
cargo build --locked --release --target aarch64-apple-darwin -p outbound-policy-cli
stage=$(mktemp -d "$target/signed-cli.XXXXXXXX")
cli="$stage/outbound-policy"
install -m 755 "$target/aarch64-apple-darwin/release/outbound-policy" "$cli"
codesign --force --sign "$APPLE_CLI_IDENTITY" --options runtime --timestamp "$cli"
codesign --verify --strict -R="anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$APPLE_TEAM_ID\"" "$cli"
"$cli" --json --version
ditto -c -k --keepParent "$cli" "$stage/for-notarization.zip"
shasum -a 256 "$cli" "$stage/for-notarization.zip"
echo "Local staging only. Notarization and distribution checks remain pending."
