#!/bin/bash
# #8085 on the build farm. Runs inside farm-exec, in the lane that holds the rig's commit (main + the rig).
#   page            : this checkout's page only, and the engine that the shared store must already hold (never built here)
#   build           : this checkout's page and engine
#   measure <0.197> : one world and one browser at a time, order mixed: 0.197, main, main, 0.197
set -uo pipefail
: "${SOULS_ENGINE_BUILDS:?names the shared engine builds}"; export HUSKY=0
HERE=$PWD; mkdir -p .local
page() { pnpm install --frozen-lockfile --prefer-offline 2>&1 | tail -2 && node tools/assets/pull.mjs --quiet 2>&1 | tail -2 && pnpm build:viewer 2>&1 | tail -2 && pnpm --filter @souls/web build 2>&1 | tail -2 && test -f apps/web/dist/index.html; }
engine() { node v2/tools/dev/engine-build.mjs --env > .local/engine.env && cat .local/engine.env; }
arm() { # arm <checkout> <name>; the job keeps to GPU 0 and cores 32-39, the browser to 24-31
  ( cd "$1" && set -a && . .local/engine.env && set +a && CUDA_VISIBLE_DEVICES=0 node "$HERE/tools/smooth/rig/rig.mjs" --out "$OUT/$2" --name "$2" --seconds "${SECS:-370}" --trips live --browser-cpus 24-31 )
}
case "$1" in
  page) K=$(node v2/tools/dev/engine-build.mjs --key); [ -f "$SOULS_ENGINE_BUILDS/$K/key.json" ] || { echo "the store has no engine $K yet; nothing built"; exit 9; }; page && engine ;;
  build) page && engine ;;
  measure) taskset -a -c -p 32-39 $$ > /dev/null; OUT=$HERE/.local/out-$(date +%m%d-%H%M); mkdir -p "$OUT"; uptime
    arm "$2" 0197-a && arm "$HERE" main-a && arm "$HERE" main-b && arm "$2" 0197-b; rc=$?
    uptime; node tools/smooth/rig/rig.mjs --report "$OUT"/*/*-1.json | cut -c1-900; echo "out $OUT, exit $rc"; exit $rc ;;
  still) taskset -a -c -p 32-39 $$ > /dev/null; OUT=$HERE/.local/out-$(date +%m%d-%H%M); mkdir -p "$OUT"; uptime
    still() { ( cd "$1" && set -a && . .local/engine.env && set +a && CUDA_VISIBLE_DEVICES=0 node "$HERE/tools/smooth/rig/rig.mjs" --out "$OUT/$2" --name "$2" --seconds "${SECS:-270}" --trips live --browser-cpus 24-31 --souls 1 --pause 1000,2000,3000,5000 ); }
    still "$2" lock && still "$HERE" page; rc=$?; uptime; echo "out $OUT, exit $rc"; exit $rc ;;
  film) taskset -a -c -p 32-39 $$ > /dev/null; OUT=$HERE/.local/out-$(date +%m%d-%H%M); mkdir -p "$OUT"; uptime
    film() { ( cd "$1" && set -a && . .local/engine.env && set +a && CUDA_VISIBLE_DEVICES=0 node "$HERE/tools/smooth/rig/rig.mjs" --out "$OUT/$2" --name "$2" --film --souls 1 --trips live --browser-cpus 24-31 ); }
    film "$2" lock && film "$HERE" page; rc=$?; uptime; echo "out $OUT, exit $rc"; exit $rc ;;
  held) taskset -a -c -p 32-39 $$ > /dev/null; OUT=$HERE/.local/out-$(date +%m%d-%H%M); mkdir -p "$OUT"; uptime   # each waking part 0.9 s late (#9792)
    held() { ( cd "$1" && set -a && . .local/engine.env && set +a && CUDA_VISIBLE_DEVICES=0 node "$HERE/tools/smooth/rig/rig.mjs" --out "$OUT/$2" --name "$2" --seconds "${SECS:-200}" --trips live --browser-cpus 24-31 --souls 1 --pause 1000,2000,3000,5000 --control waking ); }
    held "$2" before && held "$HERE" after; rc=$?; uptime; echo "out $OUT, exit $rc"; exit $rc ;;
  *) echo "page | build | measure <checkout of 0.197>"; exit 2 ;;
esac
