#!/bin/bash
# An ad-hoc app and framework have no Apple Team ID. Replace that check on
# the UI executable with a library constraint pinned to our arm64 Sparkle.
set -euo pipefail
app=${1:?OpenDeck app bundle}
framework="$app/Contents/Frameworks/Sparkle.framework"
codesign --verify --deep --strict "$framework"
hash=$(codesign -dv --arch arm64 -vvv "$framework" 2>&1 | sed -n 's/^CDHash=//p')
[[ "$hash" =~ ^[0-9a-f]{40}$ ]]
work=$(mktemp -d "${TMPDIR:-/tmp}/opendeck-sign.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
plutil -create xml1 "$work/libraries.plist"
plutil -insert cdhash -data "$(printf '%s' "$hash" | xxd -r -p | base64)" "$work/libraries.plist"
codesign --validate-constraint "$work/libraries.plist"
plutil -create xml1 "$work/host.plist"
plutil -insert 'com\.apple\.security\.cs\.disable-library-validation' -bool true "$work/host.plist"
codesign --force --sign - --options runtime --entitlements "$work/host.plist" \
    --library-constraint "$work/libraries.plist" --enforce-constraint-validity "$app"
codesign --verify --deep --strict "$app"
