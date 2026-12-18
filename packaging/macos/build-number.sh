#!/bin/bash
# A release build ID is shared by the About panel, the DMG verifier and Sparkle.
set -euo pipefail
manifest="$(dirname "$0")/../../Cargo.toml"
number=$(awk '/^\[/ { mac = ($0 == "[package.metadata.macos]") }
              mac && /^build-number = / {print $3}' "$manifest")
[[ "$number" =~ ^[1-9][0-9]*$ ]] || { echo "Invalid macOS build-number in Cargo.toml" >&2; exit 1; }
echo "$number"
