#!/bin/bash
# TRIAL, never merged: a crowd that walks about in Eden, often to where there is no ground, before and after #10714, in turn on this machine.
set -eo pipefail
npm install -g pnpm@10.27.0 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts --reporter=append-only 2>&1 | tail -1
export O=$RUNNER_TEMP/n9 CARGO_TARGET_DIR=$RUNNER_TEMP/n9/target-after PHASES=rest,walk SOULS=${PART#walkers-}
bash .github/trial/versions.sh 2>&1 | tee "$RUNNER_TEMP/all.txt"
! grep -q "^RED" "$RUNNER_TEMP/all.txt"
