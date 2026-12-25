#!/usr/bin/env bash
# TRIAL, never merged (#4932): asks.mjs with and without the streets marked as roads, one after the other.
set -euo pipefail
T() { echo "== $1 $(date +%T)"; }; export PATH="$HOME/souls-farm/bin:$PATH" BRAIN_MODE=fake HUSKY=0
T install; pnpm install --frozen-lockfile --store-dir "$KEEP/pnpm-store" --reporter=append-only 2>&1 | tail -2
T engine; node v2/tools/dev/engine-build.mjs --env | tee "$KEEP/engine.env"; export $(cat "$KEEP/engine.env"); export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
for m in both none; do T "$m"; MARKS=$m OUT="$KEEP/asks-$m" node .github/trial/asks.mjs || true; done; T done
