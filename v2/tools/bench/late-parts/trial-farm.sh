#!/usr/bin/env bash
# Trial only (#8092): two builds side by side on the same processors, a change of generation every ten seconds, twice.
#   trial-farm.sh build <before> <after>    trial-farm.sh run <tag>
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
D="$FARM_DATA/l5-gen"; mkdir -p "$D"
case "$1" in
build)
  here=$(git rev-parse HEAD)
  pnpm install --frozen-lockfile > "$D/install.log" 2>&1
  node v2/tools/import-eden/export/export.ts --out "$D/facts.json" | tail -2
  for side in "before $2" "after $3"; do
    set -- $side
    git checkout -q "$2" -- v2
    (cd v2 && cargo build --release --locked -q -p worldd -p gatewayd -p driver)
    mkdir -p "$D/bin-$1"; cp "${CARGO_TARGET_DIR:-v2/target}"/release/{worldd,gatewayd,driver} "$D/bin-$1/"
    echo "$1 $2 $(sha256sum "$D/bin-$1/worldd" | cut -c1-16)"
  done
  git checkout -q "$here" -- v2 ;;
run)
  export SOULS_STREAM_GENERATION_PARTS=20 BRAIN_MODE=fake
  all=$(taskset -pc $$ | sed 's/.*: //'); cpus=$(for p in ${all//,/ }; do if [[ $p == *-* ]]; then seq "${p%-*}" "${p#*-}"; else echo "$p"; fi; done | head -6 | paste -sd, -)
  echo "processors: $(echo "$cpus" | tr , '\n' | wc -l); one-minute load $(cut -d' ' -f1 /proc/loadavg)"
  for k in 1 2; do
    pids=()
    for side in before after; do
      [ "$k" = 2 ] && { [ "$side" = before ] && side=after || side=before; }
      r="$D/$2-$k-$side"
      node v2/tools/bench/late-parts/run.mjs --facts "$D/facts.json" --out "$r" --bin "$D/bin-$side" --seconds 205 --souls 10 --every 10 --cpus "$cpus" > "$r.txt" 2>&1 & pids+=($!)
    done
    for p in "${pids[@]}"; do wait "$p" || echo "a run failed"; done
    for side in before after; do node v2/tools/bench/late-parts/trial-changes.mjs "$D/$2-$k-$side" "run $k $side"; done
  done ;;
esac
