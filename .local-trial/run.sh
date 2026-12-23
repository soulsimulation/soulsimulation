set -uo pipefail
BASE=8b002d115fabcb0741f61d594b63c28aa7a17875
export V2_QUICK_BASE=$BASE
HERE=$PWD/.local-trial; bad=""
part=$1
[ "$part" != sim ] || git fetch -q --deepen 30 origin
cd v2
T="^test |test result|FAILED|left:|right:"
step() { # step <name> <lines> <pattern> <command...>
  local n=$1 k=$2 p=$3 t=$SECONDS; shift 3; echo "== $n"
  "$@" > out.txt 2>&1 || bad="$bad [$n]"
  grep -E "$p|^error|panicked" -A6 out.txt | cut -c1-900 | tail -n "$k"; echo "== $n took $((SECONDS - t)) s"
}
arm() { # arm <name> <command...>: the rule taken out, so its test must fail, and compile
  local n=$1; shift; echo "== $n: must fail"
  git diff --stat -- crates | tail -1
  if "$@" > out.txt 2>&1; then bad="$bad [$n passes]"; fi
  grep -q "test result: FAILED" out.txt || bad="$bad [$n did not run]"
  grep -E "^error|panicked|left:|right:|test result" -A1 out.txt | cut -c1-300 | head -14
  git checkout -q -- crates
}
case $part in
sim)
step "the last ways and the guard" 60 "$T" cargo test -p sim --release --locked --no-fail-fast --test last_way --test edit_classes --test edit_edges
step "sim's own tests of edits, the map and set-downs" 20 "test result|FAILED|left:|right:" cargo test -p sim --release --locked --lib -- edit safety links routes setdown
step "replica's own" 20 "test result|FAILED|left:|right:" cargo test -p replica --release --locked --lib -- edit
grep -c "sides.in_way = put_in_way" crates/sim/src/edit/safety/mod.rs
sed -i 's/^        sides.in_way = put_in_way(\(.*\));$/        sides.in_way.extend(put_in_way(\1).into_iter().take(0));/' crates/sim/src/edit/safety/mod.rs
arm "nothing named" cargo test -p sim --release --locked --test last_way
grep -c "Some(\"link-no-room\") && was_open(id)" crates/sim/src/edit/safety/mod.rs
sed -i 's/Some("link-no-room") \&\& was_open(id)/Some("link-no-room") \&\& !was_open(id)/' crates/sim/src/edit/safety/mod.rs
arm "named by the ways that were shut before" cargo test -p sim --release --locked --test last_way
;;
units)
step "worldd's findings" 40 "$T" cargo test -p worldd --locked --no-fail-fast --test part_refusal
step "worldd's own that make one" 40 "test result|FAILED|left:|right:" cargo test -p worldd --locked --no-fail-fast --lib -- buildsafe required_leave fit_return set_down
;;
on)
echo "== the check on (this trial alone)"
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
step "served, the check on" 30 "$T" cargo test -p worldd --locked --test edit_served -- last_way_shut
git checkout -q -- crates
;;
off)
git checkout -q -- crates
for h in 0 1; do
  echo "== the whole of edit_served as it is, half $h"; t=$SECONDS
  bash tools/ci.sh worldd-edit-$h > half$h.txt 2>&1 || bad="$bad [edit_served, half $h]"
  grep -E "test result|v2: worldd-edit|^error|^test .*FAILED|panicked" -A3 half$h.txt | cut -c1-400 | head -80; echo "== took $((SECONDS - t)) s"
done
;;
quick)
git checkout -q -- crates
step quick 20 "$T" bash tools/ci.sh quick
;;
esac
echo "== $part wrong:${bad:- nothing}"
[ -z "$bad" ]
