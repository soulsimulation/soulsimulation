#!/bin/bash
# TRIAL, never merged: only the walk of a crowd, on live and on main, in turn on this machine: the same scene in both.
set -eo pipefail
npm install -g pnpm@10.27.0 >/dev/null 2>&1
export O=$RUNNER_TEMP/n9 CARGO_TARGET_DIR=$RUNNER_TEMP/n9/target-main PHASES=rest,walk SOULS=$FILTER ORDER="live main main live"
nproc; df -h "$RUNNER_TEMP" | tail -1
bash .github/trial/versions.sh 2>&1 | tee "$RUNNER_TEMP/all.txt"
! grep -q "^RED" "$RUNNER_TEMP/all.txt"
