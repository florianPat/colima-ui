#!/bin/bash
# Usage: package-macos.sh [tauri build options]
# Builds the ad-hoc signed app with the pinned VM package inside: release-out/ColimaUI_<version>_aarch64.{app.tar.gz,dmg}
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)
triple=aarch64-apple-darwin
target=${CARGO_TARGET_DIR:-$PWD/src-tauri/target}/$triple
out=release-out/ColimaUI_${version}_aarch64
scripts/fetch-vm-bundle.sh

mkdir -p release-out
npx tauri build --target $triple --bundles app --no-sign "$@"

app=$target/release/bundle/macos/ColimaUI.app
built=$(defaults read "$app/Contents/Info.plist" CFBundleShortVersionString)
[[ $built == "$version" ]] || { echo "error: built '$built', expected version $version" >&2; exit 1; }
main=$(defaults read "$app/Contents/Info.plist" CFBundleExecutable)
strip -x "$app/Contents/MacOS/$main"
# The app's binary is also the CLI when it is called by one of these names (src-tauri/src/main.rs).
ln -sf "$main" "$app/Contents/MacOS/cui"
ln -sf "$main" "$app/Contents/MacOS/colimaui"
# Links that users installed point here (cli_install.rs).
mkdir -p "$app/Contents/Resources/resources/bin"
ln -sf "../../../MacOS/$main" "$app/Contents/Resources/resources/bin/cui"
while IFS= read -r -d '' f; do
  [[ $f != "$app/Contents/MacOS/$main" ]] && file -b "$f" | grep -q Mach-O && codesign --force --sign - "$f"
done < <(find "$app/Contents" -type f -print0)
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
# An Intel Mac can build the app but not start it.
if [[ $(uname -m) == arm64 ]]; then
  for cli in MacOS/cui MacOS/colimaui Resources/resources/bin/cui; do
    built=$("$app/Contents/$cli" --version)
    [[ $built == "$(basename "$cli") $version" ]] || { echo "error: $cli is '$built', expected version $version" >&2; exit 1; }
  done
fi

# The updater would unpack AppleDouble files into the app and break its signature.
COPYFILE_DISABLE=1 tar --no-xattrs -C "$(dirname "$app")" -czf "$out.app.tar.gz" ColimaUI.app
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
ditto "$app" "$root/ColimaUI.app"
ln -s /Applications "$root/Applications"
hdiutil create -volname ColimaUI -srcfolder "$root" -fs HFS+ -format UDZO -ov "$out.dmg"
