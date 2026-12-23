#!/usr/bin/env bash
# TRIAL, never merged (#9252): where walkers stay behind on the stair, main's walk (0) beside form 5.
# $1: jams (every tick of a few seeds), seeds (400 new seeds of both), scenes (the bay and the crowd's scenes, form 5).
set -uo pipefail
mkdir -p "out-$1"; export OUT=$PWD/out-$1 V2=$PWD CARGO_TERM_COLOR=never
T=i9251_a_hundred_seeds_of_the_stair
sim() { B=$(ls "$V2"/target/release/deps/turns-* | grep -v '\.d$' | head -1); (cd crates/sim && "$B" --ignored --exact $T --nocapture 2>&1); }
case $1 in
jams)
  cargo test --release --locked --no-run -p sim --test turns 2>&1 | tee "$OUT/build.log" | grep -E '^error' && exit 1
  for s in 5 31 44 50 58 70; do for v in 0 5; do
    L2V=$v L2DUMP=1 L2FROM=$s L2TO=$s sim | gzip >"$OUT/jam-$s-$v.gz"; echo "seed $s form $v: $(zcat "$OUT/jam-$s-$v.gz" | grep -ao 'stair, a hundred seeds.*\|panicked.*')"
  done; done ;;
seeds)
  for v in $(cat out-place/new); do L2V=$v L2FROM=101 L2TO=500 sim >"$OUT/more-$v.txt"; grep -a 'a hundred seeds:\|panicked' "$OUT/more-$v.txt"; date +%T; done ;;
scenes)
  (cd .. && node v2/tools/import-eden/export/export.ts | tail -1; node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | tail -1)
  export EDEN=$PWD/../.local/import-eden/eden-2026.facts.json; ls -l "$EDEN"
  cargo test --release --locked --no-run -p worldd --test acts 2>&1 | tee "$OUT/build.log" | grep -E '^error' && exit 1
  cargo test --locked --no-run -p worldd --test edit_served 2>&1 | tee -a "$OUT/build.log" | grep -E '^error' && exit 1
  sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' "$OUT/build.log" >"$OUT/bins"; cat "$OUT/bins"
  bin() { echo "$V2/$(grep "/$1-" "$OUT/bins" | head -1)"; }
  bay() { (cd crates/worldd && L2V=5 SERVED_ECHO=1 timeout 1500 "$(bin edit_served)" --ignored --nocapture --test-threads=1 variant_1_the_joins) >"$OUT/bay-5.txt" 2>&1
    echo "BAY 5 $(grep -a '^test result' "$OUT/bay-5.txt") $(grep -a 'filled$' "$OUT/bay-5.txt" | tail -1)"; }
  crowd() { (cd crates/worldd && L2V=5 EDEN_FACTS=$EDEN CROWD_GATE_ONCE=1 CROWD_GATE_SCENES=$1 CROWD_GATE_SEED_FROM=$2 CROWD_GATE_SEEDS=1 CROWD_GATE_OUT=$OUT/c-5-$1-$2 \
      timeout 1200 "$(bin acts)" crowd_gate::crowd_gate --ignored --nocapture --exact) >"$OUT/c-5-$1-$2.log" 2>&1
    echo "CROWD 5 $1 $2 exit $? stuck $(grep -ac 'STUCK seed' "$OUT/c-5-$1-$2.log")"; }
  export -f bin bay crowd
  { echo bay; for c in event-60 gather-50 mingle-24; do for s in 0 1 2; do echo "crowd $c $s"; done; done; } | xargs -P 4 -L 1 bash -c '"$@"' _ ;;
esac
