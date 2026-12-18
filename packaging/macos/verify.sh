#!/bin/bash
# Mount the finished image, copy it like Finder and run against a disposable HOME.
set -euo pipefail
cd "$(dirname "$0")/../.."
image=${1:?Pass the path to an OpenDeck DMG}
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
app="$work/Test Apps/OpenDeck.app"
mkdir -p "$work/Test Apps" "$work/home"
ditto "$mount/OpenDeck.app" "$app"
hdiutil detach -quiet "$mount"
mounted=no

codesign --verify --deep --strict "$app"
contents="$app/Contents"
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
