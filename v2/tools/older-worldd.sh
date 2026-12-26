#!/usr/bin/env bash
# older-worldd.sh <folder>: downloads world kit 2.48 from this repository's releases into <folder> and prints the path of
# its worldd, the last released engine from before checkpoint format 2, and one that knows no operators of a site.
# edit_served's i10197 and its operators' test run a world on it, on this build, and on it again (OLDER_WORLDD), so that
# the way back is shown with the real older engine. Linux x64; gh reads GH_TOKEN.
set -euo pipefail
kit=2.48
mkdir -p "$1"
cd "$1"
gh release download "kit-$kit" -R "${GITHUB_REPOSITORY:-soulsimulation/soulsimulation}" -p "souls-kit-$kit.*" --clobber >&2
sha256sum -c "souls-kit-$kit.sha256" >&2
tar xzf "souls-kit-$kit.tar.gz"
found=$(find "$PWD" -name worldd -type f)
[[ $(grep -c . <<< "$found") == 1 ]] || { echo "older-worldd: not one worldd in kit $kit: $found" >&2; exit 1; }
echo "$found"
