#!/bin/bash
# Pin the exact DMG bytes, never "latest" or an unchecked download.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
version=${1:?Expected version}
dmg=${2:?Expected DMG path}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ &&
   "$dmg" == */OpenDeck-"$version"-arm64.dmg && -s "$dmg" ]] || exit 1
hash=$(shasum -a 256 "$dmg" | awk '{print $1}')
[[ "$hash" =~ ^[0-9a-f]{64}$ ]]
sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$hash/g" "$src/opendeck.rb.in"
