#!/bin/bash
# Build a self-contained, drag-to-install disk image on an Apple Silicon Mac.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
src=$root/packaging/macos
out=$root/target/dmg
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Expected a numeric package version" >&2; exit 1; }

# No credentials are required for a local build. Never upload an ad hoc image.
identity=${DEVELOPER_ID_APPLICATION:--}
profile=${NOTARY_PROFILE:-}
if [[ "$identity" == - && -n "$profile" ]]; then
    echo "Set DEVELOPER_ID_APPLICATION before requesting notarization." >&2
    exit 1
fi

mkdir -p "$out"
work=$(mktemp -d "$out/.build.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
app="$work/volume/OpenDeck.app"
contents="$app/Contents"
name="OpenDeck-$version-arm64.dmg"
mkdir -p "$contents"/{MacOS,Helpers,Resources} "$work/OpenDeck.iconset"

# Use the checked-in dashboard_dist, just like the normal release binary.
export MACOSX_DEPLOYMENT_TARGET=26.0
cargo build --locked --release --target aarch64-apple-darwin --target-dir "$root/target"
install -m 755 target/aarch64-apple-darwin/release/opendeck "$contents/Helpers/opendeck"
xcrun swiftc -O -target arm64-apple-macosx26.0 "$src/App.swift" "$src/Service.swift" "$src/SettingsWindow.swift" -o "$contents/MacOS/OpenDeck"
xcrun swift "$src/Icon.swift" "$work/OpenDeck.iconset"
iconutil -c icns "$work/OpenDeck.iconset" -o "$contents/Resources/OpenDeck.icns"
cp "$src/Info.plist" "$contents/Info.plist"
for key in CFBundleShortVersionString CFBundleVersion; do
    plutil -replace "$key" -string "$version" "$contents/Info.plist"
done
plutil -lint "$contents/Info.plist"
cp LICENSE NOTICE assets/fonts/Pretendard-LICENSE.txt "$contents/Resources/"

sign=(--force --sign "$identity")
if [[ "$identity" != - ]]; then
    sign+=(--timestamp)
fi
codesign "${sign[@]}" --options runtime "$contents/Helpers/opendeck"
codesign "${sign[@]}" --options runtime "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ln -s /Applications "$work/volume/Applications"
hdiutil create -quiet -volname OpenDeck -fs HFS+ -format UDZO -srcfolder "$work/volume" "$work/$name"
if [[ "$identity" != - ]]; then
    codesign "${sign[@]}" "$work/$name"
fi
if [[ -n "$profile" ]]; then
    xcrun notarytool submit "$work/$name" --keychain-profile "$profile" --wait
    xcrun stapler staple "$work/$name"
    xcrun stapler validate "$work/$name"
else
    echo "Local build only. This disk image has not been notarized." >&2
fi
hdiutil verify -quiet "$work/$name"
mv "$work/$name" "$out/$name"
shasum -a 256 "$out/$name"
