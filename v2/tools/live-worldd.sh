#!/usr/bin/env bash
# live-worldd.sh <folder>: the engine of the live release, as its world kit has it, downloaded into <folder>; prints the
# path of its worldd. The live release is this repository's latest one, `v<version>`, and its kit the one built from the
# same commit (kit.yml, by release-v2.yml). Linux x64. It asks as anybody may: no token, nor GitHub's API, which counts
# what comes from one address without one.
set -euo pipefail
repo=https://github.com/${GITHUB_REPOSITORY:-soulsimulation/soulsimulation}
get() { curl -fsS --connect-timeout 20 --retry 5 --retry-delay 5 "$@"; }
mkdir -p "$1"
cd "$1"
tag=$(get -o /dev/null -w '%{redirect_url}' "$repo/releases/latest"); tag=${tag##*/}
# A tag with a text of its own has two lines, the second (^{}) naming the commit.
tags=$(git ls-remote "$repo" "refs/tags/$tag" "refs/tags/$tag^{}" 'refs/tags/kit-*')
sha=$(awk -v t="refs/tags/$tag" '$2 == t || $2 == t "^{}" { s = $1 } END { print s }' <<< "$tags")
kit=$(awk -v s="$sha" 's != "" && $1 == s && sub(/^refs\/tags\/kit-/, "", $2) { sub(/\^\{\}$/, "", $2); print $2 }' <<< "$tags" | sort -V | tail -1)
[[ $kit ]] || { echo "live-worldd: no world kit was built from $tag; build it: gh workflow run kit.yml --ref main -f sha=$sha" >&2; exit 1; }
for f in "souls-kit-$kit.tar.gz" "souls-kit-$kit.sha256"; do get -L -o "$f" "$repo/releases/download/kit-$kit/$f"; done
sha256sum -c "souls-kit-$kit.sha256" >&2
tar xzf "souls-kit-$kit.tar.gz"
found=$(find "$PWD" -name worldd -type f)
[[ $(grep -c . <<< "$found") == 1 ]] || { echo "live-worldd: not one worldd in kit $kit: $found" >&2; exit 1; }
echo "live-worldd: $tag (${sha:0:12}), kit $kit" >&2
echo "$found"
