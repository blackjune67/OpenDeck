#!/bin/bash
# Owner-operated release automation. Only "publish" writes to GitHub.
set -euo pipefail
cd "$(dirname "$0")/../.."
src="$PWD/packaging/macos"
repo=blackjune67/OpenDeck
plist="$src/Info.plist"
bundle=$(plutil -extract CFBundleIdentifier raw "$plist")
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
tag="v$version"
name="OpenDeck-$version-arm64.dmg"
dest="$PWD/target/releases/$tag"
community=false
if [[ ${1:-} == --community ]]; then
    community=true
    dest="$PWD/target/releases/community/$tag"
    shift
else
    export NOTARY_PROFILE=${NOTARY_PROFILE:-OpenDeck-notary}
fi
fail() { echo "$*" >&2; exit 1; }
case ${1:-} in
    check|prepare|publish) mode=$1 ;;
    *) fail "Usage: $0 [--community] check | prepare | publish vX.Y.Z" ;;
esac
if [[ "$mode" == publish ]]; then
    [[ ${2:-} == "$tag" ]] || fail "Expected an explicit version: $0 publish $tag"
fi
[[ "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || fail "Invalid version."
work=$(mktemp -d "${TMPDIR:-/tmp}/opendeck-release.XXXXXXXX")
trap 'rm -r -- "$work"' EXIT
echo "Checking OpenDeck $tag"
missing=0
if $community; then
    echo "Community distribution without Developer ID, notarization or Sparkle"
    command -v brew >/dev/null || fail "Install Homebrew to check the cask."
else
    "$src/sparkle.sh" "$work/vendor"
    bin="$work/vendor/bin"
    feed="https://github.com/$repo/releases/latest/download/appcast.xml"
    [[ "$feed" == "$(plutil -extract SUFeedURL raw "$plist")" ]] || fail "Unexpected update feed."
    identities=$(security find-identity -v -p codesigning | awk -F '"' '/"Developer ID Application: / { print $2 }')
    if [[ -z ${DEVELOPER_ID_APPLICATION:-} && -n "$identities" && "$identities" != *$'\n'* ]]; then
        export DEVELOPER_ID_APPLICATION="$identities"
    fi
    if [[ -n ${DEVELOPER_ID_APPLICATION:-} ]] && grep -Fxq -- "$DEVELOPER_ID_APPLICATION" <<<"$identities"; then
        echo "OK Developer ID Application"
    else
        echo "Missing or ambiguous Developer ID Application. See RELEASE.md." >&2
        missing=1
    fi
    if xcrun notarytool history --keychain-profile "$NOTARY_PROFILE" --output-format json >/dev/null; then
        echo "OK Apple notarization credentials"
    else
        echo "Check Keychain profile $NOTARY_PROFILE." >&2
        missing=1
    fi
    if pub=$("$bin/generate_keys" --account "$bundle" -p) && [[ "$pub" == "$(plutil -extract SUPublicEDKey raw "$plist")" ]]; then
        echo "OK Sparkle signing key"
    else
        echo "Restore the original Sparkle private key. Do not replace the public key." >&2
        missing=1
    fi
fi
if [[ $(gh api "repos/$repo" --jq '.private == false and .permissions.push == true') == true ]]; then
    echo "OK GitHub public repository and write access"
else
    echo "Check gh auth status and repository access." >&2
    missing=1
fi
[[ $missing == 0 ]] || fail "Not ready. No files published."
[[ $mode != check ]] || exit 0

[[ -z $(git status --porcelain) ]] || fail "Commit changes before preparing or publishing."
commit=$(git rev-parse HEAD)
gh api --paginate "repos/$repo/releases?per_page=100" --jq '.[] | select(.draft==false and .prerelease==false) | .tag_name' > "$work/releases"
latest=$(grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' "$work/releases" | sort -V | tail -1 || true)
if [[ -n "$latest" ]]; then
    [[ "$tag" != "$latest" && "$(printf '%s\n' "$tag" "$latest" | sort -V | tail -1)" == "$tag" ]] ||
        fail "Increase the version beyond $latest."
fi
if $community && [[ -n "$latest" ]]; then
    files=$(gh release view --repo "$repo" --json assets --jq '.assets[].name')
    if grep -Fxq appcast.xml <<<"$files"; then
        fail "Latest already serves Sparkle. Do not replace the signed feed with a community build."
    fi
fi

verify_release() {
    local dir=$1
    if $community; then
        "$src/verify.sh" "$dir/$name" --community
        packaging/homebrew/render.sh "$version" "$dir/$name" | cmp - "$dir/Casks/opendeck.rb"
        return
    fi
    xcrun stapler validate "$dir/$name"
    spctl --assess --type open --context context:primary-signature -v "$dir/$name"
    "$src/verify.sh" "$dir/$name" --release
    "$bin/sign_update" --account "$bundle" --verify "$dir/appcast.xml"
    local sig
    sig=$(xmllint --nonet --xpath 'string(//enclosure/@*[local-name()="edSignature"])' "$dir/appcast.xml")
    "$bin/sign_update" --account "$bundle" --verify "$dir/$name" "$sig"
}

if [[ $mode == prepare ]]; then
    [[ ! -e "$dest" ]] || fail "Already staged at $dest. Inspect before replacing."
    cargo test --locked --all-targets
    (cd dashboard_ui && npm ci && npm test && npm run build)
    git diff --exit-code -- dashboard_dist || fail "Commit rebuilt dashboard assets first."
    mkdir "$work/assets"
    if $community; then
        "$src/build.sh" --community
        packaging/homebrew/test-cask.sh
        cp -R "target/community/$tag"/{"$name",SHA256SUMS,Casks} "$work/assets/"
    else
        "$src/test-updates.sh"
        "$src/build.sh"
        cp "target/dmg/$name" "$work/assets/"
        "$src/appcast.sh" "$bin" "$work/assets" "$version"
        (cd "$work/assets" && shasum -a 256 "$name" appcast.xml > SHA256SUMS)
    fi
    verify_release "$work/assets"
    echo "$commit" > "$work/assets/commit"
    mkdir -p "$(dirname "$dest")"
    mv "$work/assets" "$dest"
    echo "Ready for testing at $dest. Nothing published."
    exit 0
fi

[[ -f "$dest/commit" && $(cat "$dest/commit") == "$commit" ]] || fail "Prepare this commit first."
[[ $(gh api "repos/$repo/commits/$commit" --jq .sha) == "$commit" ]] || fail "Push the prepared commit first."
gh api --paginate "repos/$repo/tags?per_page=100" --jq '.[].name' > "$work/tags"
if grep -Fxq "$tag" "$work/tags"; then fail "Tag already exists. Refusing to replace it."; fi
(cd "$dest" && shasum -a 256 -c SHA256SUMS)
verify_release "$dest"
assets=("$name" SHA256SUMS)
notes=(--generate-notes)
if $community; then
    notes=(--notes-file "$src/INSTALL.txt")
else
    assets+=(appcast.xml)
fi
(cd "$dest" && gh release create "$tag" --repo "$repo" --draft --target "$commit" --title "OpenDeck $version" \
    "${notes[@]}" "${assets[@]}")
# Only make the release visible after comparing each uploaded file.
gh release download "$tag" --repo "$repo" --dir "$work/remote"
for asset in "${assets[@]}"; do
    cmp "$dest/$asset" "$work/remote/$asset"
done
gh release edit "$tag" --repo "$repo" --draft=false --latest
if $community; then
    echo "DMG published. Publish the cask with ./packaging/homebrew/publish.sh $tag"
else
    curl --proto '=https' -fsSL --retry 3 -o "$work/live.xml" "$feed"
    cmp "$dest/appcast.xml" "$work/live.xml" || fail "Release published. Verify the latest feed before retrying."
fi
echo "Published and verified $tag"
