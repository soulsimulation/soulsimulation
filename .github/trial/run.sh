#!/bin/bash
# TRIAL, never merged: the clock of one world by part, on this machine alone. PART: bombay, or dome-<bugbots>
set -eo pipefail
npm install -g pnpm@10.27.0 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts --reporter=append-only 2>&1 | tail -1
python3 .github/trial/worlds-patch.py
T() { echo "== $1 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
R=$RUNNER_TEMP/w; mkdir -p "$R"
case $PART in
  bombay) t=mars-bombay-beach m=mars n=0 ;;
  dome-*) t=littlemartians-two m=little-martians n=${PART#*-} ;;
esac
most=$(( n > 20 ? n : 20 ))
T "facts $t, $n bugbots"
node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/$t.json --map content/worlds/$m/map.json --stools $((2 * most)) --room 1 --bots "$n" --out "$R/f.json" --spots "$R/s.json"
T build
(cd v2 && CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release -p worldd -p bench --bin worldd --bin act-cost 2>&1 | grep -v "Compiling\|Download" | tail -30)
B=$PWD/v2/target/release
for k in 1 2; do
  T "$PART run $k"; mkdir -p "$R/$k/prof"; export WORLDD_PROF=$R/$k/prof
  "$B/act-cost" "$R/f.json" "$R/s.json" content/kinds "$R/$k/out" --secs "${SECS:-40}" --souls 1,20 --phases rest,say,walk 2>&1 | cut -c1-900 || { echo "RED $k"; tail -20 "$R/$k/out/worldd.log" | cut -c1-400; bad=1; }
  set +e; set +o pipefail
  log=$(find "$R/$k/out" -name "worldd*.log" | head -1)
  grep -a "TRIAL LINES" "$log" | awk 'NR%12==1' | head -20; grep -a "TRIAL ROAM" "$log" | awk 'NR%3==1' | head -14; echo "stalls: $(grep -ac 'ticking again' "$log")"; grep -a "ticking again" "$log" | head -6
  h=$(find "$R/$k/out" -name health.json | head -1); node -e 'const h=JSON.parse(require("fs").readFileSync(process.argv[1]));console.log("HEALTH",JSON.stringify({ticks:h.ticks,over:h.over_budget,lag:h.tick_lag,bodies:h.phases?.bodies,publish:h.phases?.publish,stalled:h.stalled}))' "$h"
  python3 .github/trial/stacks.py "$R/$k"/prof/*.stacks | cut -c1-260
  set -eo pipefail
done
T done; exit ${bad:-0}
