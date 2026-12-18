#!/bin/bash
# Mount the finished image, copy it like Finder and run against a disposable HOME.
set -euo pipefail
cd "$(dirname "$0")/../.."
image=${1:?Pass the path to an OpenDeck DMG}
case ${2:-} in
    ""|--release|--community) ;;
    *) echo "Unknown verification mode" >&2; exit 1 ;;
esac
work=$(mktemp -d "${TMPDIR:-/tmp}/opendeck-test.XXXXXXXX")
mount="$work/disk"
mounted=no
cleanup() {
    if [[ "$mounted" == yes ]]; then
        hdiutil detach -quiet "$mount" || return 1
    fi
    rm -r -- "$work"
}
trap cleanup EXIT
hdiutil verify -quiet "$image"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$image"
mounted=yes
[[ $(readlink "$mount/Applications") == /Applications ]]
if [[ ${2:-} == --community ]]; then
    cmp packaging/macos/INSTALL.txt "$mount/INSTALL.txt"
fi
app="$work/Test Apps/OpenDeck.app"
mkdir -p "$work/Test Apps" "$work/home"
ditto "$mount/OpenDeck.app" "$app"
hdiutil detach -quiet "$mount"
mounted=no

codesign --verify --deep --strict "$app"
contents="$app/Contents"
plist="$contents/Info.plist"
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
[[ $(plutil -extract CFBundleShortVersionString raw "$plist") == "$version" ]]
[[ $(plutil -extract CFBundleVersion raw "$plist") == "$(packaging/macos/build-number.sh)" ]]
[[ -n $(plutil -extract NSHumanReadableCopyright raw "$plist") ]]
if [[ ${2:-} == --community ]]; then
    [[ $(plutil -extract OpenDeckCommunityBuild raw "$plist") == true ]]
    codesign -dv --verbose=4 "$app" 2>&1 | grep -F "Has Library Load Constraints"
    codesign -d --entitlements - --xml "$app" 2>/dev/null |
        plutil -extract 'com\.apple\.security\.cs\.disable-library-validation' raw - | grep -qx true
    for executable in "$app" "$contents/Helpers/opendeck"; do
        codesign -dv "$executable" 2>&1 | grep -F 'Signature=adhoc'
    done
elif [[ ${2:-} == --release ]]; then
    if plutil -extract OpenDeckLocalBuild raw "$plist" >/dev/null 2>&1 ||
       plutil -extract OpenDeckCommunityBuild raw "$plist" >/dev/null 2>&1; then
        echo "Non-notarized build rejected." >&2
        exit 1
    fi
fi
if [[ ${2:-} == --community || ${2:-} == --release ]]; then
    # Only the ad-hoc UI host is allowed to replace Team ID validation.
    for executable in "$app" "$contents/Helpers/opendeck"; do
        if [[ ${2:-} == --community && "$executable" == "$app" ]]; then continue; fi
        if codesign -d --entitlements - --xml "$executable" 2>/dev/null |
            grep -F 'com.apple.security.cs.disable-library-validation'; then
            echo "Unexpected library validation exception on $executable" >&2
            exit 1
        fi
    done
    [[ -s "$contents/Resources/Sparkle-LICENSE.txt" ]]
    for key in CFBundleIdentifier SUFeedURL SUPublicEDKey SURequireSignedFeed SURequireFeedBundleIdentifier SUVerifyUpdateBeforeExtraction; do
        [[ $(plutil -extract "$key" raw "$plist") == "$(plutil -extract "$key" raw packaging/macos/Info.plist)" ]]
    done
    [[ -s "$contents/Frameworks/Sparkle.framework/Sparkle" ]]
    otool -L "$contents/MacOS/OpenDeck" | grep -F '@rpath/Sparkle.framework/'
fi
if [[ ${2:-} == --release ]]; then
    spctl --assess --type execute -v "$app"
    team=$(codesign -dv --verbose=4 "$app" 2>&1 | sed -n 's/^TeamIdentifier=//p')
    [[ "$team" =~ ^[A-Z0-9]{10}$ ]]
    for component in "$contents/Helpers/opendeck" "$contents/Frameworks/Sparkle.framework"; do
        [[ $(codesign -dv --verbose=4 "$component" 2>&1 | sed -n 's/^TeamIdentifier=//p') == "$team" ]]
    done
fi
[[ $(plutil -extract LSMinimumSystemVersion raw "$contents/Info.plist") == 26.0 ]]
[[ -s "$contents/Resources/OpenDeck.icns" ]]
[[ -z $(find "$contents" -name config.json -print -quit) ]]
for exe in "$contents/MacOS/OpenDeck" "$contents/Helpers/opendeck"; do
    [[ $(lipo -archs "$exe") == arm64 ]]
    vtool -show-build "$exe" | grep -Eq 'minos 26\.0$'
done
xcrun swiftc -warnings-as-errors packaging/macos/{Service,Smoke}.swift -o "$work/check"
export HOME="$work/home" CLAUDE_CONFIG_DIR="$work/home/.claude" CODEX_HOME="$work/home/.codex"
cd "$HOME"
"$contents/Helpers/opendeck" --snapshot 0 > snapshot.json
"$work/check" "$contents/Helpers/opendeck"
echo "Disk image and packaged service verified."
