#!/usr/bin/env bash
# live-worldd.sh <folder>: the engine of the live release, as its world kit has it, downloaded into <folder>; prints the
# path of its worldd. The live release is this repository's latest one, `v<version>`, and its kit the one built from the
# same commit (kit.yml, by release-v2.yml). Linux x64; gh reads GH_TOKEN.
set -euo pipefail
repo=${GITHUB_REPOSITORY:-soulsimulation/soulsimulation}
mkdir -p "$1"
cd "$1"
tag=$(gh api "repos/$repo/releases/latest" --jq .tag_name)
sha=$(gh api "repos/$repo/commits/$tag" --jq .sha)
kit=$(gh api "repos/$repo/releases?per_page=50" --jq "[.[] | select((.tag_name | startswith(\"kit-\")) and .target_commitish == \"$sha\")][0].tag_name // empty")
[[ $kit == kit-* ]] || { echo "live-worldd: no world kit was built from $tag (${sha:0:12})" >&2; exit 1; }
gh release download "$kit" -R "$repo" -p "souls-$kit.tar.gz" -p "souls-$kit.sha256" --clobber >&2
sha256sum -c "souls-$kit.sha256" >&2
tar xzf "souls-$kit.tar.gz"
found=$(find "$PWD" -name worldd -type f)
[[ $(grep -c . <<< "$found") == 1 ]] || { echo "live-worldd: not one worldd in $kit: $found" >&2; exit 1; }
echo "live-worldd: $tag (${sha:0:12}), $kit" >&2
echo "$found"
