#!/bin/bash
# Generate a single full-update feed from an isolated directory. The caller
# must finish signing, notarizing and stapling before these bytes are signed.
set -euo pipefail
bin=${1:?Sparkle bin directory}
dir=${2:?Directory with a single DMG}
version=${3:?Expected version}
bundle=com.github.blackjune67.OpenDeck
prefix="https://github.com/blackjune67/OpenDeck/releases/download/v$version/"
key=(--account "$bundle")
build=$("$(dirname "$0")/build-number.sh")
if [[ $# == 4 ]]; then
    build=118
    # Smoke tests use an ephemeral key and a different bundle identifier.
    key=(--ed-key-file "$4")
    bundle="$bundle.Test"
    prefix=https://example.invalid/
fi
name="OpenDeck-$version-arm64.dmg"
feed="$dir/appcast.xml"
[[ -s "$dir/$name" && ! -e "$feed" ]]
"$bin/generate_appcast" "${key[@]}" --maximum-deltas 0 --download-url-prefix "$prefix" "$dir"
# Limit this release to 26.x and 27.x, in addition to the runtime guard.
sed -i '' '/<sparkle:minimumSystemVersion>/a\
            <sparkle:maximumSystemVersion>27.999.999</sparkle:maximumSystemVersion>
' "$feed"
"$bin/sign_update" "${key[@]}" "$feed"
"$bin/sign_update" "${key[@]}" --verify "$feed"
read_xml() { xmllint --nonet --xpath "$1" "$feed"; }
[[ $(read_xml 'count(/rss/channel/item)') == 1 ]]
[[ $(read_xml 'string(//*[local-name()="bundleIdentifier"])') == "$bundle" ]]
[[ $(read_xml 'string(//*[local-name()="version"])') == "$build" ]]
[[ $(read_xml 'string(//*[local-name()="shortVersionString"])') == "$version" ]]
[[ $(read_xml 'string(//*[local-name()="minimumSystemVersion"])') == 26.0 ]]
[[ $(read_xml 'string(//*[local-name()="maximumSystemVersion"])') == 27.999.999 ]]
[[ $(read_xml 'string(//enclosure/@url)') == "$prefix$name" ]]
[[ $(read_xml 'string(//enclosure/@length)') == "$(stat -f%z "$dir/$name")" ]]
signature=$(read_xml 'string(//enclosure/@*[local-name()="edSignature"])')
"$bin/sign_update" "${key[@]}" --verify "$dir/$name" "$signature"
echo "Verified signed appcast and DMG for $version."
