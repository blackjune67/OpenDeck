#!/bin/bash
# Exercise a generated Cask in a disposable Homebrew prefix and Applications folder.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
assets="$PWD/target/community/v$version"
name="OpenDeck-$version-arm64.dmg"
(cd "$assets" && shasum -a 256 -c SHA256SUMS)
packaging/homebrew/render.sh "$version" "$assets/$name" | cmp - "$assets/Casks/opendeck.rb"
source_repo=$(brew --repository)
work=$(mktemp -d "$PWD/target/.brew-test.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
prefix="$work/brew"
git clone -q --local "$source_repo" "$prefix"
ditto "$source_repo/Library/Homebrew/vendor" "$prefix/Library/Homebrew/vendor"
export HOME="$work/home" HOMEBREW_CACHE="$work/cache" XDG_CONFIG_HOME="$work/config"
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1
export PATH="$prefix/bin:$PATH"
mkdir -p "$HOME" "$work/Applications" "$work/tap/Casks"
[[ $(brew --prefix) == "$prefix" && $(brew --caskroom) == "$prefix/Caskroom" ]]
# Only change the test URL. Verify the same version, checksum and app artifact.
sed "s|^  url .*|  url \"file://$assets/$name\"|" "$assets/Casks/opendeck.rb" > "$work/tap/Casks/opendeck.rb"
git -C "$work/tap" init -q
git -C "$work/tap" add Casks/opendeck.rb
git -C "$work/tap" -c user.name=Test -c user.email=test@example.invalid -c commit.gpgsign=false commit -qm fixture
brew tap blackjune67/tap "file://$work/tap"
brew trust --cask blackjune67/tap/opendeck
brew install --cask --appdir="$work/Applications" opendeck
app="$work/Applications/OpenDeck.app"
codesign --verify --deep --strict "$app"
[[ $(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist") == "$version" ]]
[[ $(plutil -extract OpenDeckCommunityBuild raw "$app/Contents/Info.plist") == true ]]
[[ -s "$app/Contents/Frameworks/Sparkle.framework/Sparkle" ]]
[[ $(brew info --cask --json=v2 opendeck | plutil -extract casks.0.auto_updates raw -) == true ]]
brew upgrade --cask --appdir="$work/Applications" opendeck
echo "Homebrew installed OpenDeck $version from the verified DMG."
