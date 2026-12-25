#!/usr/bin/env bash
# TRIAL, never merged (#4932): the served drive, from the repository's root on the farm. OUT and MARK from outside.
set -euo pipefail
T() { echo "== $1 $(date +%T)"; }; export PATH="$HOME/souls-farm/bin:$PATH" BRAIN_MODE=fake HUSKY=0
T install; pnpm install --frozen-lockfile --store-dir "$KEEP/pnpm-store" --reporter=append-only 2>&1 | tail -2
T engine; node v2/tools/dev/engine-build.mjs --env | tee "$KEEP/engine.env"; export $(cat "$KEEP/engine.env"); export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
T drive; c=0; timeout 2700 node --max-old-space-size=4000 .github/trial/roads.mjs || c=$?; T done; exit $c
