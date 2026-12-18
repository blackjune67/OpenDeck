#!/bin/bash
# Return a pinned framework + CLI tools. Only the verified archive is cached.
set -euo pipefail
version=2.11.0
sha=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
root=$(cd "$(dirname "$0")/../.." && pwd)
cache="$root/target/macos"
archive="$cache/Sparkle-$version.tar.xz"
mkdir -p "$cache"
work=$(mktemp -d "$cache/.sparkle.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
if [[ ! -f "$archive" ]]; then
    curl --proto '=https' -fsSL --retry 3 -o "$work/download" \
        "https://github.com/sparkle-project/Sparkle/releases/download/$version/Sparkle-$version.tar.xz"
    mv "$work/download" "$archive"
fi
echo "$sha  $archive" | shasum -a 256 -c - >&2
dest=${1:?Pass an empty extraction directory}
mkdir -p "$dest"
tar -xf "$archive" -C "$dest" Sparkle.framework bin LICENSE
