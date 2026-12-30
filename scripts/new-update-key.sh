#!/bin/bash
# Usage: scripts/new-update-key.sh [op options, e.g. --account my.1password.eu --vault Private]
# Creates the key that signs app updates, stores it with a generated password in 1Password, sets both as secrets of
# the GitHub repository and writes the public key into tauri.conf.json. Leaves no copy on the disk.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=florianPat/colima-ui
conf=src-tauri/tauri.conf.json
title="Packlama update key"
command -v op >/dev/null || { echo "error: the 1Password CLI is missing: brew install --cask 1password-cli" >&2; exit 1; }
grep -q '"pubkey": ""' "$conf" || { echo "error: $conf has a public key already, see \"Replace the key\" in docs/releasing.md" >&2; exit 1; }
gh secret list -R "$repo" >/dev/null

umask 077
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
item=$(op item create --category password --title "$title: password" --generate-password=40,letters,digits --format json "$@" | jq -er .id)
password=$(op item get "$item" --fields label=password --reveal "$@")
[[ ${#password} == 40 ]] || { echo "error: could not read the password back from 1Password" >&2; exit 1; }
# Not through npx: it can print the command line with the password.
node_modules/.bin/tauri signer generate --ci -p "$password" -w "$dir/colima-ui-update.key" >/dev/null
document=$(op document create "$dir/colima-ui-update.key" --title "$title" --format json "$@" | jq -er ".uuid // .id")
op document get "$document" --out-file "$dir/stored" "$@" >/dev/null
cmp "$dir/colima-ui-update.key" "$dir/stored"

gh secret set TAURI_SIGNING_PRIVATE_KEY -R "$repo" <"$dir/colima-ui-update.key"
printf %s "$password" | gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R "$repo"
sed -i '' "s|\"pubkey\": \"\"|\"pubkey\": \"$(cat "$dir/colima-ui-update.key.pub")\"|" "$conf"
echo "Stored in 1Password as \"$title\" and \"$title: password\", and in the secrets of $repo."
echo "Commit $conf now, it holds the public key."
