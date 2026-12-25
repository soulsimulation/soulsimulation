#!/bin/bash
# TRIAL, never merged: a world on a disk that doesn't answer for some seconds. PART: disk-both, disk-log or disk-world
set -eo pipefail
npm install -g pnpm@10.27.0 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts --reporter=append-only 2>&1 | tail -1
python3 .github/trial/patch.py
T() { echo "== $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
R=$RUNNER_TEMP/w; mkdir -p "$R"
node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/littlemartians-two.json --map content/worlds/little-martians/map.json --stools 40 --out "$R/f.json" --spots "$R/s.json" | tail -3
T build
(cd v2 && cargo build --release -p worldd -p bench --bin worldd --bin act-cost 2>&1 | grep -v "Compiling\|Download" | tail -30)
B=$PWD/v2/target/release; echo "PROGRAM $(git log -1 --format=%h) worldd $(sha256sum "$B/worldd" | cut -c1-16)"
truncate -s 6G "$R/disk.img"; mkfs.ext4 -q "$R/disk.img"; mkdir -p "$R/slow" "$R/fast"; sudo mount -o loop "$R/disk.img" "$R/slow"; sudo chown "$(id -u):$(id -g)" "$R/slow"
for k in 1 2; do
  T "$PART run $k"
  case $PART in
    disk-both) out=$R/slow/$k; log=$R/slow/$k.log ;;
    disk-log) out=$R/fast/$k; log=$R/slow/$k.log ;;
    disk-world) out=$R/slow/$k; log=$R/fast/$k.log ;;
  esac
  mkdir -p "$R/said/$k"; sudo bash .github/trial/freeze.sh "$R/slow" "$log" "$B/worldd" "$R/said/$k" & f=$!
  ACT_LOG=$log "$B/act-cost" "$R/f.json" "$R/s.json" content/kinds "$out" --secs 45 --souls 5 --phases rest,say 2>&1 | cut -c1-700 || { echo "RED $k"; tail -20 "$log" | cut -c1-400; bad=1; }
  wait $f || true
  set +e; set +o pipefail
  cat "$R/said/$k/froze"
  echo "STALLS $(grep -ac 'watchdog: ticking again' "$log")"; grep -a "watchdog: \|dropped" "$log" | cut -c1-300 | head -12
  echo "LINES of the clock: $(grep -ac 'TRIAL$' "$log"), whole: $(grep -acE '^worldd: walk.body-sunk: 78:12 at \(7578199, 130588, -2542270\) µm, [0-9]+ µm below what it stands on, TRIAL$' "$log"), in order: $(grep -aoE '[0-9]+ µm below what it stands on, TRIAL$' "$log" | awk '{if ($1 != n) bad++; n = $1 + 1} END {print bad + 0 " out of place"}')"
  h=$(find "$out" -name health.json | head -1); node -e 'const h=JSON.parse(require("fs").readFileSync(process.argv[1]));console.log("HEALTH",JSON.stringify({ticks:h.ticks,over:h.over_budget,lag:h.tick_lag,stalled:h.stalled}))' "$h"
  set -eo pipefail
done
T done; exit ${bad:-0}
