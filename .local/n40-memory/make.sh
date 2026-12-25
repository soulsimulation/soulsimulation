#!/usr/bin/env bash
# make.sh <facts> <bin with worldd, gatewayd, driver> <kinds> <base folder> <Souls> <seconds of play> [checkout with rung.sh]
# A world as the given build makes it, with its store, stopped: base/w and base/store. With play, 100 Souls act by
# rung.sh (100 uneven gene42), its log never cut, as it stands just before a cut; without, it is started once.
set -euo pipefail
F=$(realpath "$1") B=$(realpath "$2") K=$(realpath "$3") base=$(realpath -m "$4") souls=$5 secs=$6
export MALLOC_ARENA_MAX=2 BRAIN_MODE=fake WORLDD_STORE=folder:/m/store
mkdir -p "$base" /m/store
if [ "$secs" -gt 0 ]; then
  at=$(realpath "$7"); mkdir -p "$base/t/release"
  cp "$B/gatewayd" "$B/driver" "$base/t/release/"
  printf '#!/bin/bash\nif [ "$1" = serve ]; then exec %q "$@" --compact-after 8000000000; fi\nexec %q "$@"\n' "$B/worldd" "$B/worldd" > "$base/t/release/worldd"
  chmod +x "$base/t/release/worldd"
  CARGO_TARGET_DIR=$base/t EDEN_FACTS=$F KEEP_WORLD=1 DRIVER_CPUS=0-$(($(nproc) - 1)) bash "$at/v2/tools/bench/stage2a/rung.sh" "$souls" uneven gene42 all "$secs" "$base/run" 2>&1 | cut -c1-300 | tail -30
  mv "$base/run/w" "$base/w"
  tail -3 "$base/run/samples.jsonl" | cut -c1-200
else
  "$B/worldd" seed --facts "$F" --dir "$base/w" --entries "$K" --souls "$souls" > "$base/seed.log" 2>&1 || { tail -5 "$base/seed.log"; exit 1; }
  if [ "${ONCE:-1}" = 1 ]; then
    "$B/worldd" serve --dir "$base/w" --socket "$base/w.sock" > "$base/once.log" 2>&1 & P=$!
    for _ in $(seq 600); do grep -q '^start-up: listening' "$base/once.log" && break; sleep 0.5; done
    sleep 45; kill $P; wait $P || true
  fi
fi
mv /m/store "$base/store"; rm -f "$base/w/"*.sock; du -sm "$base/w" "$base/store"; ls -la "$base/w" "$base/w/checkpoints" | cut -c1-120
