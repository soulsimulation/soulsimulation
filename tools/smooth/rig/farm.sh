#!/bin/bash
# #8085 on the build farm. Runs inside farm-exec, in the lane that holds the rig's commit (main + the rig).
#   build  : this checkout's page and engine
#   measure: one world and one browser at a time, order mixed: 0.197, main (plain, ?ask=pointer), main (?ask=pointer, plain), 0.197
set -uo pipefail
: "${SOULS_ENGINE_BUILDS:?names the shared engine builds}"; export HUSKY=0
HERE=$PWD
build() {
  pnpm install --frozen-lockfile --prefer-offline 2>&1 | tail -2 && node tools/assets/pull.mjs --quiet 2>&1 | tail -2 && pnpm build:viewer 2>&1 | tail -2 && pnpm --filter @souls/web build 2>&1 | tail -2 && test -f apps/web/dist/index.html || return 1
  node v2/tools/dev/engine-build.mjs --env > .local/engine.env || return 1; cat .local/engine.env
}
arm() { # arm <checkout> <name> <query>...
  local at=$1 name=$2; shift 2; local q=(); for x in "$@"; do q+=(--query "$x"); done
  # the pack or pointer already in use on this GPU is left alone; the job takes GPU 0 and cores 32-39, the browser 24-31
  ( cd "$at" && set -a && . .local/engine.env && set +a && CUDA_VISIBLE_DEVICES=0 node "$HERE/tools/smooth/rig/rig.mjs" --out "$OUT/$name" --name "$name" --seconds "${SECS:-300}" --trips live --browser-cpus 24-31 "${q[@]}" )
}
mkdir -p .local
case "$1" in
  build) build ;;
  measure) taskset -a -c -p 32-39 $$ > /dev/null; OUT=$HERE/.local/out-$(date +%m%d-%H%M); mkdir -p "$OUT"; O=$2; uptime
    arm "$O" 0197-a '' && arm "$HERE" main-a '' 'ask=pointer' && arm "$HERE" main-b 'ask=pointer' '' && arm "$O" 0197-b '' ; rc=$?
    uptime; node tools/smooth/rig/rig.mjs --report "$OUT"/*/*-[12].json | cut -c1-900; echo "out $OUT"; exit $rc ;;
esac
