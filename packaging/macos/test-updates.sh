#!/bin/bash
# Test the production Swift integration with a disposable key, bundle and feed.
set -euo pipefail
cd "$(dirname "$0")/../.."
src="$PWD/packaging/macos"
work=$(mktemp -d "${TMPDIR:-/tmp}/opendeck-updates.XXXXXXXX")
cleanup() {
    if [[ -n ${server:-} ]]; then kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; fi
    rm -r -- "$work"
}
trap cleanup EXIT
"$src/sparkle.sh" "$work/vendor"
app="$work/stage/OpenDeck.app"
mkdir -p "$app/Contents/MacOS" "$work/feed" "$work/home"
cp "$src/Info.plist" "$app/Contents/"
plist="$app/Contents/Info.plist"
umask 077
python3 - "$work/feed" "$work/port" <<'PY' &
from http.server import HTTPServer, SimpleHTTPRequestHandler
from functools import partial
from pathlib import Path
import sys
with HTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=sys.argv[1])) as server:
    Path(sys.argv[2]).write_text(str(server.server_port))
    server.serve_forever()
PY
server=$!
for _ in {1..100}; do [[ -s "$work/port" ]] && break; sleep 0.05; done
base="http://127.0.0.1:$(cat "$work/port")"
plutil -replace SUFeedURL -string "$base/appcast.xml" "$plist"
plutil -insert OpenDeckCommunityBuild -bool true "$plist"
mkdir -p "$app/Contents/Frameworks"
ditto "$work/vendor/Sparkle.framework" "$app/Contents/Frameworks/Sparkle.framework"
pub=$(xcrun swift -e 'import Foundation
import CryptoKit
let k = Curve25519.Signing.PrivateKey()
try k.rawRepresentation.base64EncodedData().write(to:URL(fileURLWithPath:CommandLine.arguments[1]))
print(k.publicKey.rawRepresentation.base64EncodedString())' "$work/key")
plutil -replace SUPublicEDKey -string "$pub" "$plist"
# cfprefsd may retain updater preferences across runs even with a scratch HOME.
testID="com.github.blackjune67.OpenDeck.Test.$(uuidgen)"
plutil -replace CFBundleIdentifier -string "$testID" "$plist"
plutil -replace CFBundleVersion -string 118 "$plist"
plutil -replace CFBundleShortVersionString -string 0.2.1 "$plist"
echo 'print("Test")' >"$work/test.swift"
xcrun swiftc -target arm64-apple-macosx26.0 "$work/test.swift" -o "$app/Contents/MacOS/OpenDeck"
"$src/sign-community.sh" "$app"
hdiutil create -quiet -volname OpenDeckTest -fs HFS+ -format UDZO -srcfolder "$work/stage" "$work/feed/OpenDeck-0.2.1-arm64.dmg"
bin="$work/vendor/bin"
"$src/appcast.sh" "$bin" "$work/feed" 0.2.1 test "$work/key" "$base/" "$testID"
sed 's/0\.2\.1/0.2.9/g' "$work/feed/appcast.xml" > "$work/bad.xml"
if "$bin/sign_update" --ed-key-file "$work/key" --verify "$work/bad.xml" > /dev/null 2>&1; then
    echo "Tampered feed accepted!" >&2
    exit 1
fi
sig=$(xmllint --nonet --xpath 'string(//enclosure/@*[local-name()="edSignature"])' "$work/feed/appcast.xml")
cp "$work/feed/OpenDeck-0.2.1-arm64.dmg" "$work/bad.dmg"
printf x >> "$work/bad.dmg"
if "$bin/sign_update" --ed-key-file "$work/key" --verify "$work/bad.dmg" "$sig" >/dev/null 2>&1; then
    echo "Tampered archive accepted!" >&2
    exit 1
fi
echo "Tampered feed and archive rejected."
cat > "$work/feed/test.html" <<'HTML'
<script>
(async () => {
    const send = (action, value = null) => window.webkit.messageHandlers.openDeckUpdates.postMessage({action, value});
    const status = await send("status");
    if (!status.enabled || status.version !== "0.2.0" || status.checks) return;
    if (!(await send("checks", true)).checks) return;
    if (!(await send("downloads", true)).downloads) return;
    if ((await send("checks", false)).downloads) return;
    await send("draft", true);
})();
</script>
HTML
xcrun swiftc -typecheck -warnings-as-errors -target arm64-apple-macosx26.0 -D SPARKLE -F "$work/vendor" \
    "$src"/{App,Service,SettingsWindow,UploadPanel,Updates}.swift
xcrun swiftc -warnings-as-errors -target arm64-apple-macosx26.0 -D SPARKLE -F "$work/vendor" -framework Sparkle \
    -Xlinker -rpath -Xlinker @executable_path/../Frameworks \
    "$src"/{SettingsWindow,UploadPanel,Updates,UpdateSmoke}.swift -o "$app/Contents/MacOS/OpenDeck"
plutil -insert SUEnableAutomaticChecks -bool false "$plist"
plutil -replace CFBundleVersion -string 117 "$plist"
plutil -replace CFBundleShortVersionString -string 0.2.0 "$plist"
"$src/sign-community.sh" "$app"
xcrun swiftc -warnings-as-errors -target arm64-apple-macosx26.0 \
    "$src"/{UploadPanel,UploadPanelSmoke}.swift -o "$work/test-panel"
"$work/test-panel"
export HOME="$work/home" CFFIXED_USER_HOME="$work/home"
"$app/Contents/MacOS/OpenDeck"
"$app/Contents/MacOS/OpenDeck" --install
for _ in {1..150}; do
    if [[ $(plutil -extract CFBundleVersion raw "$plist" 2>/dev/null) == 118 ]]; then
        codesign --verify --deep --strict "$app"
        [[ $("$app/Contents/MacOS/OpenDeck") == Test ]]
        echo "Automatic download, install on quit and launch verified."
        exit 0
    fi
    sleep 0.1
done
echo "The test app was not updated on quit." >&2
exit 1
