#!/usr/bin/env bash
# TRIAL, never merged (#9719): the new tests on main's engine and on the mend, side by side; every stop once on both;
# the tests of the same area on the mend; what a look costs.
set -uo pipefail
mkdir -p out
export OUT=$PWD/out
root=$(git rev-parse --show-toplevel)
cp -r "$root" "$root/../main-9719"
export NEW=$PWD OLD=$(cd "$root/../main-9719/v2" && pwd)
(cd "$OLD/.." && git apply -R .github/scripts/mend.patch) || exit 1
if grep -q 9719 "$OLD/crates/worldd/src/engine.rs"; then echo "the old side is not main's"; exit 1; fi
build() { (cd "$1" && cargo test --locked --no-run "${@:3}" 2>&1 | tee "$OUT/build-$2.log" | grep -E '^error|^ +-->'; sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' "$OUT/build-$2.log" >"$OUT/bins-$2"); }
echo "== builds $(date +%T)"
build "$OLD" old -p worldd --test landing_stranger
build "$NEW" new -p worldd -p sim --lib --test landing_stranger --test restart_owed --test carry_whole --test edit_served
echo "== built $(date +%T)"; cat out/bins-old out/bins-new
bin() { grep "/$2-" "$OUT/bins-$1" | head -1; }
export -f bin
one() {
  local side=$1 b=$2 t=$3 tag=$4; shift 4
  local dir=$NEW; [ "$side" = old ] && dir=$OLD
  local f="$OUT/$side-$tag.log" s=$SECONDS
  if (cd "$dir/crates/worldd"; env SERVED_ECHO=1 L2WAIT=30 "$@" timeout 400 "$dir/$(bin "$side" "$b")" --exact "$t" --nocapture) >"$f" 2>&1; then e=ok; else e=FAILED; grep -aq 'panicked at crates/worldd/tests/' "$f" || e=BROKEN; fi
  echo "RESULT $side $tag $*: $e $((SECONDS - s))s; $(grep -a 'L2 DOWN\|L2 HELD\|panicked at' -A2 "$f" | cut -c1-330 | head -3 | tr '\n' ' ')"
}
export -f one
A=i9719_a_crew_a_restart_leaves_with_no_room_is_told_and_can_carry_its_load_on
B=i9719_a_load_carried_on_after_a_restart_comes_down_when_one_leaves_on_the_way
C=i9719_one_left_with_no_room_after_a_restart_is_told_to_leave_and_is_free
D=i9719_the_last_ones_leave_waits_with_its_reason_while_places_are_looked_at
{
  for i in $(seq 10); do
    for x in "noroom $A" "leaves $B" "alone $C" "waits $D"; do
      set -- $x
      [ "$i" -le 3 ] && echo "old landing_stranger $2 $1-$i L2X=1"
      echo "new landing_stranger $2 $1-$i L2X=1"
    done
  done
  for i in 1 2 3; do
    echo "new edit_served deck::i9719_a_part_cut_off_where_no_ring_has_room_comes_down_between_them between-$i L2X=1"
    echo "new edit_served deck::i9719_a_part_cut_off_askew_comes_down_too askew-$i L2X=1"
  done
} >out/list
echo "== served $(date +%T), $(wc -l <out/list) runs"
xargs -P 5 -L 1 bash -c 'one "$@"' _ <out/list | tee out/results
bad=0
want() { # side tag passes runs
  local ok all
  ok=$(grep -c "^RESULT $1 $2-[0-9]* .*: ok " out/results); all=$(grep -c "^RESULT $1 $2-[0-9]* " out/results)
  if [ "$ok/$all" = "$3/$4" ]; then echo "WANT $1 $2: $ok of $all, as it must"; else echo "WANT $1 $2: $ok of $all, NOT $3 of $4"; bad=1; fi
}
for t in noroom leaves alone; do want old $t 0 3; want new $t 10 10; done
want old waits 3 3; want new waits 10 10
want new between 3 3; want new askew 3 3
if grep ': BROKEN ' out/results; then echo "a run failed by none of its test's own checks"; bad=1; fi
echo "== why main fails"; grep -ah 'panicked at' -A1 out/old-*.log | grep -v '^--' | cut -c1-300 | sort | uniq -c
echo "== sets on the mend $(date +%T)"
run() { # crate, binary, least passed, arguments
  local dir=$1 b=$2 least=$3 e=0 n; shift 3
  (cd "$NEW/crates/$dir" && timeout 1200 "$NEW/$(bin new "$b")" "$@") >"$OUT/set-$b.log" 2>&1 || e=$?
  n=$(sed -n 's/^test result: .* \([0-9]*\) passed.*/\1/p' "$OUT/set-$b.log" | tail -1)
  if [ "$e" = 0 ] && [ "${n:-0}" -ge "$least" ]; then echo "SET $b $*: ${n} passed"; else echo "SET $b $*: NOT GOOD, exit $e, ${n:-0} passed, at least $least wanted"; bad=1; fi
  grep -aE '^test .*FAILED|panicked at' "$OUT/set-$b.log" | cut -c1-240 | head -20
}
run sim sim 145 carry
run sim carry_whole 10
run worldd worldd 194 engine::
run worldd restart_owed 7
run worldd landing_stranger 64 --test-threads 5 --skip l2_
echo "== done $(date +%T), bad=$bad"
exit $bad
