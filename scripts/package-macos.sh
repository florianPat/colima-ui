#!/bin/bash
# Usage: package-macos.sh [tauri build options]
# Builds the ad-hoc signed app with the pinned VM package inside: release-out/Packlama_<version>_aarch64.{app.tar.gz,dmg}
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)
target=${CARGO_TARGET_DIR:-$PWD/src-tauri/target}
out=release-out/Packlama_${version}_aarch64
scripts/fetch-vm-bundle.sh

cargo build --manifest-path src-tauri/Cargo.toml --release --bin cui --bin colimaui --features cli
mkdir -p src-tauri/resources/bin release-out
cp "$target/release/cui" src-tauri/resources/bin/cui
npx tauri build --bundles app --no-sign "$@"

app=$target/release/bundle/macos/Packlama.app
built=$("$app/Contents/MacOS/cui" --version)
[[ $built == "cui $version" ]] || { echo "error: built '$built', expected version $version" >&2; exit 1; }
main=$(defaults read "$app/Contents/Info.plist" CFBundleExecutable)
while IFS= read -r -d '' f; do
  [[ $f != "$app/Contents/MacOS/$main" ]] && file -b "$f" | grep -q Mach-O && codesign --force --sign - "$f"
done < <(find "$app/Contents" -type f -print0)
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"

# The updater would unpack AppleDouble files into the app and break its signature.
COPYFILE_DISABLE=1 tar --no-xattrs -C "$(dirname "$app")" -czf "$out.app.tar.gz" Packlama.app
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
ditto "$app" "$root/Packlama.app"
ln -s /Applications "$root/Applications"
hdiutil create -volname Packlama -srcfolder "$root" -fs HFS+ -format UDZO -ov "$out.dmg"
