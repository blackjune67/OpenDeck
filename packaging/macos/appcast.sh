#!/bin/bash
# Generate a single full-update feed from an isolated directory. The caller
# must finish all packaging (including notarization when used) before signing.
set -euo pipefail
bin=${1:?Sparkle bin directory}
dir=${2:?Directory with a single DMG}
version=${3:?Expected version}
bundle=com.github.blackjune67.OpenDeck
prefix="https://github.com/blackjune67/OpenDeck/releases/download/v$version/"
key=(--account "$bundle")
build=$("$(dirname "$0")/build-number.sh")
channel=${4:?Expected community, notarized or test}
[[ "$channel" == community || "$channel" == notarized || "$channel" == test ]]
if [[ "$channel" == test ]]; then
    build=118
    # Smoke tests use an ephemeral key and a different bundle identifier.
    key=(--ed-key-file "$5")
    [[ "$7" == "$bundle.Test."* ]]
    bundle=$7
    prefix=$6
    [[ "$prefix" =~ ^http://127\.0\.0\.1:[0-9]+/$ ]]
fi
name="OpenDeck-$version-arm64.dmg"
feed="$dir/appcast.xml"
[[ -s "$dir/$name" && ! -e "$feed" ]]
"$bin/generate_appcast" "${key[@]}" --maximum-deltas 0 --download-url-prefix "$prefix" "$dir"
# Limit this release to 26.x and 27.x, in addition to the runtime guard.
sed -i '' '/<sparkle:minimumSystemVersion>/a\
            <sparkle:maximumSystemVersion>27.999.999</sparkle:maximumSystemVersion>
' "$feed"
if [[ "$channel" != notarized ]]; then
    # Signed marker for the next release's downgrade guard.
    sed -i '' 's|<channel>|<channel><!-- OpenDeck community -->|' "$feed"
    grep -Fq '<!-- OpenDeck community -->' "$feed"
fi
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
