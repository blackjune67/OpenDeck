#!/bin/bash
# Run explicitly after the community release. First run creates the public tap.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
tag="v$version"
tap=blackjune67/homebrew-tap
repo=blackjune67/OpenDeck
staged="$PWD/target/releases/community/$tag"
name="OpenDeck-$version-arm64.dmg"
fail() { echo "$*" >&2; exit 1; }
[[ ${1:-} == "$tag" ]] || fail "Usage: $0 $tag"
[[ -z $(git status --porcelain) && -f "$staged/commit" && $(cat "$staged/commit") == "$(git rev-parse HEAD)" ]] ||
    fail "Check out the clean prepared commit."
[[ $(gh release view --repo "$repo" --json tagName --jq .tagName) == "$tag" ]] ||
    fail "Only the latest published OpenDeck release can be tapped."
work=$(mktemp -d "${TMPDIR:-/tmp}/opendeck-tap.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
# Check bytes from the exact public URL that Homebrew will use.
curl --proto '=https' -fsSL --retry 3 -o "$work/$name" "https://github.com/$repo/releases/download/$tag/$name"
cmp "$staged/$name" "$work/$name"
(cd "$staged" && shasum -a 256 -c SHA256SUMS)
packaging/homebrew/render.sh "$version" "$work/$name" > "$work/opendeck.rb"
cmp "$work/opendeck.rb" "$staged/Casks/opendeck.rb"
[[ $(gh api user --jq .login) == blackjune67 ]] || fail "Expected the tap owner account."
repos=$(gh api --paginate 'user/repos?affiliation=owner&per_page=100' --jq '.[].full_name')
if grep -Fxiq "$tap" <<<"$repos"; then
    [[ $(gh api "repos/$tap" --jq '.private') == false ]] || fail "Expected a public tap."
    gh repo clone "$tap" "$work/tap" -- --depth=1
    initial=false
else
    git init -q -b main "$work/tap"
    initial=true
fi
mkdir -p "$work/tap/Casks"
cp "$work/opendeck.rb" "$work/tap/Casks/opendeck.rb"
git -C "$work/tap" add Casks/opendeck.rb
if git -C "$work/tap" diff --cached --quiet; then
    echo "Tap already contains $tag."
    exit 0
fi
git -C "$work/tap" commit -m "opendeck $version"
if $initial; then
    gh repo create "$tap" --public --source "$work/tap" --remote origin --push
else
    git -C "$work/tap" push origin HEAD
fi
echo "brew install --cask blackjune67/tap/opendeck"
