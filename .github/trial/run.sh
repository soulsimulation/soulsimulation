#!/usr/bin/env bash
# TRIAL, never merged (#4932). Every step's exit code is kept; one failure ends the run red.
set -uo pipefail
cd "$(dirname "$0")/../../v2"
bad=0
say() { local name=$1; shift; echo "::group::$name"; "$@"; local c=$?; echo "::endgroup::"; echo "TRIAL $name exit $c"; [ $c = 0 ] || bad=1; return $c; }
if [ "$1" = compile ]; then
cargo fmt --all
if git diff --quiet; then echo "TRIAL fmt clean"; else bad=1; echo "TRIAL fmt exit 1"; echo "FMT-PATCH-BEGIN"; git diff | gzip -9 | base64 -w 150; echo "FMT-PATCH-END"; fi
fi
source ../.github/trial/steps.sh "$1"
exit $bad
