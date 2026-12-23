#!/usr/bin/env bash
# Trial only (#8092): two builds side by side on the same processors, a change of generation every ten seconds, twice.
#   trial-farm.sh build <before> <after>    trial-farm.sh run <tag> none|spin [seconds]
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
    # the same line in both builds: when each tick began and how late, for the ticks during a change
    sed -i 's|^        self.tick_lag.overruns.store(s.overruns, Ordering::Relaxed);|        eprintln!("trial-tick {} {}", crate::answers::now() / 1000, s.lag_us);\n&|' v2/crates/worldd/src/measures.rs
    grep -c 'trial-tick' v2/crates/worldd/src/measures.rs
    (cd v2 && cargo build --release --locked -q -p worldd -p gatewayd -p driver)
    mkdir -p "$D/bin-$1"; cp "${CARGO_TARGET_DIR:-v2/target}"/release/{worldd,gatewayd,driver} "$D/bin-$1/"
    echo "$1 $2 $(sha256sum "$D/bin-$1/worldd" | cut -c1-16)"
  done
  git checkout -q "$here" -- v2 ;;
run)
  export SOULS_STREAM_GENERATION_PARTS=20 BRAIN_MODE=fake
  all=$(taskset -pc $$ | sed 's/.*: //'); cpus=$(for p in ${all//,/ }; do if [[ $p == *-* ]]; then seq "${p%-*}" "${p#*-}"; else echo "$p"; fi; done | head -6 | paste -sd, -)
  echo "processors: $(echo "$cpus" | tr , '\n' | wc -l); one-minute load $(cut -d' ' -f1 /proc/loadavg)"
  # $3: none (a quiet machine) or spin (six programs a side that never rest on the same processors)
  pids=()
  for side in before after; do
    r="$D/$2-$3-$side"
    node v2/tools/bench/late-parts/run.mjs --facts "$D/facts.json" --out "$r" --bin "$D/bin-$side" --seconds "${4:-225}" --first 6 --souls 10 --every 1 --load "$3" --cpus "$cpus" > "$r.txt" 2>&1 & pids+=($!)
  done
  for p in "${pids[@]}"; do wait "$p" || echo "a run failed"; done
  for side in before after; do node v2/tools/bench/late-parts/trial-changes.mjs "$D/$2-$3-$side" "$3, $side" || tail -5 "$D/$2-$3-$side.txt"; done ;;
esac
