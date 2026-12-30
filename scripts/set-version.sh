#!/bin/bash
# Usage: set-version.sh X.Y.Z
# The release workflow builds with the version that semantic-release chose. It is not committed.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ ${1:-} =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Usage: $0 X.Y.Z" >&2; exit 1; }
perl -pi -e 'if (!$done && s/^version = ".*"/version = "'"$1"'"/) { $done = 1 }' src-tauri/Cargo.toml
cargo update --manifest-path src-tauri/Cargo.toml --workspace --offline
