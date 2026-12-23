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
build() { (cd "$1" && cargo test -p worldd -p sim --locked --no-run 2>&1 | tee "$OUT/build-$2.log" | grep -E '^error|^ +-->'; sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' "$OUT/build-$2.log" >"$OUT/bins-$2"); }
echo "== builds $(date +%T)"
build "$NEW" new; build "$OLD" old
echo "== built $(date +%T)"; wc -l out/bins-*
bin() { grep "/$2-" "$OUT/bins-$1" | head -1; }
export -f bin
# side(new|old) binary test times name [VAR=..]
one() {
  local side=$1 b=$2 t=$3 tag=$4; shift 4
  local dir=$NEW; [ "$side" = old ] && dir=$OLD
  local f="$OUT/$side-$tag.log" s=$SECONDS
  if (cd "$dir/crates/worldd"; env SERVED_ECHO=1 L2WAIT=30 "$@" timeout 400 "$dir/$(bin "$side" "$b")" --exact "$t" --nocapture) >"$f" 2>&1; then e=ok; else e=FAILED; fi
  echo "RESULT $side $tag $*: $e $((SECONDS - s))s; $(grep -a 'L2 DOWN\|L2 HELD\|panicked at' "$f" | cut -c1-200 | head -2 | tr '\n' ' ')"
}
export -f one
D=deck::
{
  for i in 1 2 3; do
    echo "old edit_served ${D}i9719_a_part_cut_off_where_no_ring_has_room_comes_down_between_them between-$i L2X=1"
    echo "old edit_served ${D}i9719_a_part_cut_off_askew_comes_down_too askew-$i L2X=1"
    echo "old landing_stranger i9719_a_crew_a_restart_leaves_with_no_room_is_told_and_can_carry_its_load_on noroom-$i L2X=1"
  done
  for i in $(seq 10); do
    echo "new edit_served ${D}i9719_a_part_cut_off_where_no_ring_has_room_comes_down_between_them between-$i L2X=1"
    echo "new edit_served ${D}i9719_a_part_cut_off_askew_comes_down_too askew-$i L2X=1"
    echo "new landing_stranger i9719_a_crew_a_restart_leaves_with_no_room_is_told_and_can_carry_its_load_on noroom-$i L2X=1"
  done
  for i in 1 2 3; do
    echo "new edit_served ${D}a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone deck-$i L2X=1"
    echo "new edit_served ${D}i9306_a_holder_apart_does_not_leave_a_part_hanging_after_a_restart apart-$i L2X=1"
  done
  for side in old new; do
    for s in 1000 980 960 940 920 900 880 860 840 820 800 780 760 740 720 700 600; do echo "$side edit_served ${D}l2_cut_off stop-$s L2STOP=$s"; done
    for o in 2 4 6 8 10 12 14 16 18; do echo "$side edit_served ${D}l2_cut_off from-$o L2STOP=990 L2FROM=$o"; done
  done
} >out/list
echo "== served $(date +%T), $(wc -l <out/list) runs"
xargs -P 5 -L 1 bash -c 'one "$@"' _ <out/list
echo "== whole binaries on the mend $(date +%T)"
(cd crates/sim && "$NEW/$(grep -m1 '/sim-' out/bins-new)" carry 2>&1 | tail -30) | tee out/sim.log | grep -E 'test result|FAILED|failed'
(cd crates/worldd && "$NEW/$(grep -m1 '/worldd-' out/bins-new)" engine:: 2>&1 | tail -60) | tee out/engine.log | grep -E 'test result|FAILED|failed'
(cd crates/worldd && timeout 900 "$NEW/$(bin new landing_stranger)" --test-threads 5 2>&1 | tail -400) >out/landing_stranger.log; grep -aE 'test result|FAILED|failed' out/landing_stranger.log
(cd crates/worldd && timeout 900 "$NEW/$(bin new edit_served)" lowering --test-threads 5 2>&1 | tail -400) >out/lowering.log; grep -aE 'test result|FAILED|failed' out/lowering.log
echo "== cost of a look (debug build) $(date +%T)"
grep -ah 'L2 look' out/new-between-1.log out/new-noroom-1.log | cut -c1-160 | head -60
echo "== words"; grep -ah 'carry.no-clear-ground\|set-down-waiting' out/new-noroom-1.log | cut -c1-240 | head -5
