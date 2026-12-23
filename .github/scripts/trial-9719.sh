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
  if (cd "$dir/crates/worldd"; env SERVED_ECHO=1 L2WAIT=30 "$@" timeout 400 "$dir/$(bin "$side" "$b")" --exact "$t" --nocapture) >"$f" 2>&1; then e=ok; else e=FAILED; fi
  echo "RESULT $side $tag $*: $e $((SECONDS - s))s; $(grep -a 'L2 DOWN\|L2 HELD\|panicked at' -A2 "$f" | cut -c1-330 | head -3 | tr '\n' ' ')"
}
export -f one
{
  for i in 1 2 3; do
    echo "old landing_stranger i9719_a_crew_a_restart_leaves_with_no_room_is_told_and_can_carry_its_load_on noroom-$i L2X=1"
    echo "old landing_stranger i9719_a_load_carried_on_after_a_restart_comes_down_when_one_leaves_on_the_way leaves-$i L2X=1"
  done
  for i in $(seq 10); do
    echo "new landing_stranger i9719_a_crew_a_restart_leaves_with_no_room_is_told_and_can_carry_its_load_on noroom-$i L2X=1"
    echo "new landing_stranger i9719_a_load_carried_on_after_a_restart_comes_down_when_one_leaves_on_the_way leaves-$i L2X=1"
  done
  echo "new landing_stranger l2_one_leaves_over_the_rail rail-1 L2X=1"
  echo "new edit_served deck::i9719_a_part_cut_off_where_no_ring_has_room_comes_down_between_them between-1 L2X=1"
  echo "new edit_served deck::i9719_a_part_cut_off_askew_comes_down_too askew-1 L2X=1"
} >out/list
echo "== served $(date +%T), $(wc -l <out/list) runs"
xargs -P 5 -L 1 bash -c 'one "$@"' _ <out/list
grep -a '^L2 ' out/new-rail-1.log | cut -c1-600
echo "== sets on the mend $(date +%T)"
run() { local dir=$1 b=$2; shift 2; (cd "$NEW/crates/$dir" && timeout 1200 "$NEW/$(bin new "$b")" "$@") >"$OUT/set-$b.log" 2>&1; echo "SET $b $*: $(grep -a 'test result' "$OUT/set-$b.log")"; grep -aE '^test .*FAILED|panicked at' "$OUT/set-$b.log" | cut -c1-240 | head -20; }
run sim sim carry
run sim carry_whole
run worldd worldd engine::
run worldd restart_owed
run worldd landing_stranger --test-threads 5 --skip l2_
echo "== done $(date +%T)"
