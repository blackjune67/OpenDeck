#!/bin/bash
# Build a self-contained, drag-to-install disk image on an Apple Silicon Mac.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
src=$root/packaging/macos
out=$root/target/dmg
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Expected a numeric package version" >&2; exit 1; }

# The community artifact is deliberately separate from both test and notarized builds.
community=false
case ${1:-} in
    --community) community=true; out="$root/target/community/v$version" ;;
    "") ;;
    *) echo "Usage: $0 [--community]" >&2; exit 1 ;;
esac
identity=${DEVELOPER_ID_APPLICATION:--}
profile=${NOTARY_PROFILE:-}
if $community; then
    identity=-
    profile=
elif [[ "$identity" == - && -n "$profile" ]]; then
    echo "Set DEVELOPER_ID_APPLICATION before requesting notarization." >&2
    exit 1
fi

mkdir -p "$out"
work=$(mktemp -d "$out/.build.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
app="$work/volume/OpenDeck.app"
contents="$app/Contents"
name="OpenDeck-$version-arm64.dmg"
mkdir -p "$contents"/{MacOS,Helpers,Resources,Frameworks} "$work/OpenDeck.iconset"
swift=(-O -target arm64-apple-macosx26.0)
if $community || [[ "$identity" != - ]]; then
    "$src/sparkle.sh" "$work/vendor"
    framework="$contents/Frameworks/Sparkle.framework"
    ditto "$work/vendor/Sparkle.framework" "$framework"
    cp "$work/vendor/LICENSE" "$contents/Resources/Sparkle-LICENSE.txt"
    swift+=(-D SPARKLE -F "$work/vendor" -framework Sparkle -Xlinker -rpath -Xlinker @executable_path/../Frameworks)
fi

# Use the checked-in dashboard_dist, just like the normal release binary.
export MACOSX_DEPLOYMENT_TARGET=26.0
cargo build --locked --release --target aarch64-apple-darwin --target-dir "$root/target"
install -m 755 target/aarch64-apple-darwin/release/opendeck "$contents/Helpers/opendeck"
xcrun swiftc "${swift[@]}" "$src"/{App,Service,SettingsWindow,UploadPanel,Updates}.swift -o "$contents/MacOS/OpenDeck"
xcrun swift "$src/Icon.swift" "$work/OpenDeck.iconset"
iconutil -c icns "$work/OpenDeck.iconset" -o "$contents/Resources/OpenDeck.icns"
cp "$src/Info.plist" "$contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -replace CFBundleVersion -string "$("$src/build-number.sh")" "$contents/Info.plist"
if $community; then
    plutil -insert OpenDeckCommunityBuild -bool true "$contents/Info.plist"
    cp "$src/INSTALL.txt" "$work/volume/"
elif [[ -z "$profile" ]]; then
    plutil -insert OpenDeckLocalBuild -bool true "$contents/Info.plist"
fi
plutil -lint "$contents/Info.plist"
cp LICENSE NOTICE assets/fonts/Pretendard-LICENSE.txt "$contents/Resources/"

sign=(--force --sign "$identity")
if [[ "$identity" != - ]]; then
    sign+=(--timestamp)
    # Sign nested executables inside-out so library validation stays enabled.
    for tool in "$framework"/Versions/Current/{XPCServices/*.xpc,Autoupdate,Updater.app} "$framework"; do
        codesign "${sign[@]}" --options runtime "$tool"
    done
fi
codesign "${sign[@]}" --options runtime "$contents/Helpers/opendeck"
if $community; then
    "$src/sign-community.sh" "$app"
else
    codesign "${sign[@]}" --options runtime "$app"
fi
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
elif $community; then
    echo "Community DMG. Ad hoc signed with Sparkle. Not notarized by Apple." >&2
else
    echo "Local build only. This disk image has not been notarized." >&2
fi
hdiutil verify -quiet "$work/$name"
if $community; then
    "$src/verify.sh" "$work/$name" --community
    (cd "$work" && shasum -a 256 "$name" > SHA256SUMS)
    "$root/packaging/homebrew/render.sh" "$version" "$work/$name" > "$work/opendeck.rb"
    mkdir -p "$out/Casks"
    mv "$work/opendeck.rb" "$out/Casks/"
    mv "$work/SHA256SUMS" "$out/"
fi
mv "$work/$name" "$out/$name"
shasum -a 256 "$out/$name"
