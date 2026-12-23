#!/bin/bash
# hour.mjs on a build machine: this checkout's page and engine, then the hour. hour.sh [hour.mjs arguments]
set -uo pipefail
: "${SOULS_ENGINE_BUILDS:?names the shared engine builds}"; export HUSKY=0; mkdir -p .local; date
pnpm install --frozen-lockfile --prefer-offline 2>&1 | tail -1 && node tools/assets/pull.mjs --quiet --set web,runtime 2>&1 | tail -1 && pnpm build:viewer 2>&1 | tail -1 \
  && pnpm --filter @souls/web build 2>&1 | tail -1 && test -f apps/web/dist/index.html && test -f mars/viewer/dist/client/modular/humanoid/kit.json || { echo "page not built"; exit 8; }
date; node v2/tools/dev/engine-build.mjs --env > .local/engine.env || { echo "engine not built"; exit 9; }
date; set -a; . .local/engine.env; set +a; export SOULS_REPLICA_PKG="$V2_REPLICA_PKG"; command -v caddy; uptime
CUDA_VISIBLE_DEVICES=0 node tools/first-day/hour.mjs "$@"; rc=$?; date; uptime; exit $rc
