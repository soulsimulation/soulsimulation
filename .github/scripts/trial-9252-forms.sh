#!/usr/bin/env bash
# TRIAL, never merged (#9252): one form of the walk (NEW) beside main's (0) and the first form (7), the same build.
set -uo pipefail
[ -e out-place/new ] || { echo "no form passes the full place"; exit 1; }
mkdir -p out; tar xzf ../.github/scripts/main-9252.tgz -C out # main's own figures, of run 51409920907: the same tree, form 0
export CARGO_TERM_COLOR=never NEW=$(cat out-place/new) OUT=$PWD/out V2=$PWD
(cd .. && node v2/tools/import-eden/export/export.ts | tail -1; node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | tail -1)
export EDEN=$PWD/../.local/import-eden/eden-2026.facts.json; ls -l "$EDEN"
cargo test --release --locked --no-run -p worldd -p sim --lib --test acts --test walk_host --test stair_meeting --test spiral_landing --test turns 2>&1 | tee out/build.log | grep -E '^error|^ +-->'
sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' out/build.log >out/bins
# These need a debug build's world.
cargo test --locked --no-run -p worldd --test edit_served 2>&1 | tee out/build-debug.log | grep -E '^error|^ +-->'
sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' out/build-debug.log >>out/bins; cat out/bins; [ "$(wc -l <out/bins)" = 8 ] || { echo "not all built"; exit 1; }
bin() { echo "$V2/$(grep "/$1-" "$OUT/bins" | head -1)"; }
export -f bin
sim() { (cd crates/sim && L2V=$1 "$(bin "$2")" "${@:3}" 2>&1); }
echo "== built $(date +%T)"
for v in "$NEW"; do sim "$v" walk_host --exact l2_table_past_bodies_side_by_side --nocapture >"out/t-$v.txt"; done
for v in "$NEW"; do for s in 0 1 2 3; do for p in 0 1; do for l in 0 1; do
  if [ $l = 1 ]; then export L2LAD=1; else unset L2LAD; fi
  L2SEED=$s L2PLACE=$p sim "$v" walk_host --exact trial_walks_among_still_bodies --nocapture >"out/w-$v-$s-$p-$l.txt"
done; done; done; done; unset L2LAD
for v in "$NEW"; do
  sim "$v" stair_meeting --ignored --nocapture --test-threads 1 >"out/meet-$v.txt"; sim "$v" spiral_landing --ignored --nocapture --test-threads 1 >"out/land-$v.txt"
  sim "$v" turns --ignored --exact i9251_a_hundred_seeds_of_the_stair --nocapture >"out/hundred-$v.txt"
done
for s in 5 31 44 50 58 70; do L2DUMP=1 L2FROM=$s L2TO=$s sim "$NEW" turns --ignored --exact i9251_a_hundred_seeds_of_the_stair --nocapture | gzip >"out/jam-$s-$NEW.gz"; done
sim "$NEW" walk_host i9252 --nocapture --test-threads 1 >out/own.txt
(cd crates/worldd && "$(bin worldd)" engine:: 2>&1) >out/engine.txt; grep -a "^test result\|FAILED" out/engine.txt
echo "== still bodies done $(date +%T)"
R=$("$(bin acts)" --list 2>/dev/null | sed -n 's/^\(.*i9252_a_walker_is_past_a_body_that_closes_the_way_at_a_corner_within_4_s\): test$/\1/p')
served() { # name form binary test
  (cd crates/worldd && L2V=$2 timeout 400 "$(bin "$3")" --exact "$4" --nocapture) >"$OUT/s-$1.log" 2>&1; echo "SERVED $1 $2 $(grep -aq '^test result: ok. 1 passed' "$OUT/s-$1.log" && echo ok || echo FAILED)"
}
unit() { # form seed
  (cd crates/worldd && L2V=$1 EDEN_FACTS=$EDEN CROWD_GATE_ONCE=1 CROWD_GATE_SCENES=indoors-12 CROWD_GATE_SEED_FROM=$2 CROWD_GATE_SEEDS=1 CROWD_GATE_OUT=$OUT/i-$1-$2 \
    "$(bin acts)" crowd_gate::crowd_gate --ignored --nocapture --exact) >"$OUT/i-$1-$2.log" 2>&1
  echo "PASSAGE $1 $2 exit $? $(date +%T)"
}
side() { # name, main's rule or not
  (cd crates/worldd && if [ "$2" = old ]; then export L2OLD=1; fi; timeout 400 "$(bin landing_stranger)" --exact i9719_a_side_and_an_end_left_with_no_room_are_told_to_leave_and_are_free --nocapture) >"$OUT/s-$1.log" 2>&1
  echo "SERVED $1 $2 $(grep -aq '^test result: ok. 1 passed' "$OUT/s-$1.log" && echo ok || echo FAILED) $(grep -a 'panicked at' -A1 "$OUT/s-$1.log" | cut -c1-400 | tr '\n' ' ')"
}
bay() { # form
  (cd crates/worldd && L2V=$1 SERVED_ECHO=1 timeout 1500 "$(bin edit_served)" --ignored --nocapture --test-threads=1 variant_1_the_joins) >"$OUT/bay-$1.txt" 2>&1
  echo "BAY $1 $(grep -aq '^test result: ok. 1 passed' "$OUT/bay-$1.txt" && echo ok || echo FAILED) $(grep -a '^test result' "$OUT/bay-$1.txt" | grep -o 'finished in.*')"
}
crowd() { # form scene seed
  (cd crates/worldd && L2V=$1 EDEN_FACTS=$EDEN CROWD_GATE_ONCE=1 CROWD_GATE_SCENES=$2 CROWD_GATE_SEED_FROM=$3 CROWD_GATE_SEEDS=1 CROWD_GATE_OUT=$OUT/c-$1-$2-$3 \
    timeout 1200 "$(bin acts)" crowd_gate::crowd_gate --ignored --nocapture --exact) >"$OUT/c-$1-$2-$3.log" 2>&1
  echo "CROWD $1 $2 $3 exit $? stuck $(grep -ac 'STUCK seed' "$OUT/c-$1-$2-$3.log") $(date +%T)"
}
export -f served unit side bay crowd
D=deck::a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone
{
  for i in 1 2 3; do echo "served corner-new-$i $NEW acts $R"; done
  echo "bay $NEW"
  for i in $(seq 12); do echo "served deck-$i $NEW edit_served $D"; done
  for s in 8 9 15 17 19 33 18 $(seq 20 32) 34 35 36 37; do echo "unit $NEW $s"; done
  for c in event-60 gather-50 mingle-24; do for s in 0 1 2; do echo "crowd $NEW $c $s"; done; done; } | xargs -P 4 -L 1 bash -c '"$@"' _ | tee out/served
cat ../.github/scripts/served-0 >>out/served
echo "== judged $(date +%T)"
python3 ../.github/scripts/trial-9252-forms.py "$NEW"
