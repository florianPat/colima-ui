#!/bin/bash
# Usage: release-local.sh [op options, e.g. --account my.1password.eu --vault Private]
# The release workflow on this Mac, for when GitHub has no fast runner: builds main as pushed, signs and publishes it.
set -euo pipefail
cd "$(dirname "$0")/.."
export GITHUB_REPOSITORY=florianPat/colima-ui
export CARGO_TARGET_DIR=$PWD/src-tauri/target
# The binaries are public, the user name is not.
export RUSTFLAGS="--remap-path-prefix=$HOME=~"
[[ $(uname -m) == arm64 ]] || { echo "error: needs a Mac with Apple Silicon" >&2; exit 1; }

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
git clone -q --branch main "git@github.com:$GITHUB_REPOSITORY.git" "$dir/app"
cd "$dir/app"
npm ci --no-audit --no-fund
npm ci --prefix .github/release --ignore-scripts --no-audit --no-fund
release() {
  GH_TOKEN=$(gh auth token) node .github/release/node_modules/semantic-release/bin/semantic-release.js --no-ci "$@"
}
GITHUB_OUTPUT=$dir/version release --dry-run
[[ -s $dir/version ]] || { echo "Nothing to release since the last version."; exit; }
version=$(sed -n 's/^version=//p' "$dir/version")

npm test
cargo fetch --manifest-path src-tauri/Cargo.toml
scripts/set-version.sh "$version"
node scripts/check-release.mjs "v$version"
scripts/package-macos.sh
mv release-out out

# Only now, so that no build script sees the key.
echo "Waiting for 1Password to release the update key"
key=$(op document get "ColimaUI update key" "$@")
password=$(op item get "ColimaUI update key: password" --fields label=password --reveal "$@")
TAURI_SIGNING_PRIVATE_KEY=$key TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$password \
  node_modules/.bin/tauri signer sign out/*.app.tar.gz >/dev/null

GITHUB_STEP_SUMMARY=$dir/summary release
gh release view "v$version" -R "$GITHUB_REPOSITORY" --json url --jq .url
cat "$dir/summary"
