#!/bin/bash
# Usage: scripts/release.sh X.Y.Z
# Sets the version, commits it and creates the tag. The tag message becomes the release notes that users see
# in the update popup. Pushes nothing.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:-}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Usage: $0 X.Y.Z" >&2; exit 1; }
[[ -z $(git status --porcelain) ]] || { echo "error: commit or stash your changes first" >&2; exit 1; }
! git rev-parse -q --verify "refs/tags/v$version" >/dev/null || { echo "error: v$version exists already" >&2; exit 1; }

if ! grep -q "^version = \"$version\"" src-tauri/Cargo.toml; then
  sed -i '' "s/^version = \".*\"/version = \"$version\"/" src-tauri/Cargo.toml
  cargo update --manifest-path src-tauri/Cargo.toml --workspace --offline
  git commit -m "chore(release): v$version" src-tauri/Cargo.toml src-tauri/Cargo.lock
fi
node scripts/check-release.mjs "v$version"

previous=$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null || true)
git log --no-merges --invert-grep --grep='^chore(release)' --format='- %s' ${previous:+"$previous.."}HEAD -- . ':!.github' |
  git tag -a -e --cleanup=whitespace -F - "v$version"
echo "Tagged v$version. Publish it with: git push origin main v$version"
