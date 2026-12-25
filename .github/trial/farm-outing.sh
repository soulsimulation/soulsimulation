#!/usr/bin/env bash
# TRIAL, never merged (#4932): the outing, from the repository's root on the farm. KEEP, OUT, CLIENT and ROUNDS from outside.
set -euo pipefail
T() { echo "== $1 $(date +%T)"; }; export PATH="$HOME/souls-farm/bin:$PATH" BRAIN_MODE=fake HUSKY=0
T install; pnpm install --frozen-lockfile --store-dir "$KEEP/pnpm-store" --reporter=append-only 2>&1 | tail -2
T engine; node v2/tools/dev/engine-build.mjs --env | tee "$KEEP/engine.env"; export $(cat "$KEEP/engine.env"); export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
# the world lives in the job's own temporary folder, on the system disk: on the data disk its log waited up to 3.6 s for a write
LIVE="${TMPDIR:?}/o"; mkdir -p "$LIVE" "$OUT"
T outing; c=0; OUT="$LIVE" node --max-old-space-size=4000 .github/trial/outing.mjs || c=$?
T keep; rsync -a --no-specials --no-devices "$LIVE/" "$OUT/" 2>&1 | grep -v non-regular || true; T done; exit $c
