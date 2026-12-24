#!/usr/bin/env bash
# TRIAL, never merged (#10182). Every step's exit code is kept; one failure ends the run red.
set -uo pipefail
cd "$(dirname "$0")/../../v2"
bad=0
say() { local name=$1; shift; echo "::group::$name"; "$@"; local c=$?; echo "::endgroup::"; echo "TRIAL $name exit $c"; [ $c = 0 ] || bad=1; return $c; }
if [ "$PART" != checks ]; then source ../.github/trial/steps.sh; exit $bad; fi
cargo fmt --all
if git diff --quiet; then echo "TRIAL fmt clean"; else echo "FMT-PATCH-BEGIN"; git diff | gzip -9 | base64 -w 150; echo "FMT-PATCH-END"; git checkout -q -- .; fi
source ../.github/trial/steps.sh
exit $bad
