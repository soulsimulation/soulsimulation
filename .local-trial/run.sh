set -uo pipefail
BASE=2cce9eacc6072fa96225a8126a04fa218213a480
export V2_QUICK_BASE=$BASE
HERE=$PWD/.local-trial; bad=""
mkdir -p .local/import-eden

part=$1
[ "$part" = scenes ] || cd v2
step() { # step <name> <lines> <pattern> <command...>
  local n=$1 k=$2 p=$3 t=$SECONDS; shift 3; echo "== $n"
  "$@" > out.txt 2>&1 || bad="$bad [$n]"
  grep -E "$p|^error|panicked" -A3 out.txt | cut -c1-900 | tail -n "$k"; echo "== $n took $((SECONDS - t)) s"
}
T="^test |test result|FAILED|left:|right:"

N="^(LIST|KEPT|OPEN|NEAR|DIFF|EDITS|TIME|COSTS?|FAILED|HEALTH|START|THINGS|REFUSED|SERVED) |test result"
case $part in
scenes)
git fetch -q --deepen 30 origin
echo "== the shipped scenes"
ex() { node v2/tools/import-eden/export/export.ts --template "worlds/templates/$1.json" --out ".local/import-eden/$1.facts.json" "${@:2}" > out.txt 2>&1 && echo "exported $1" || { echo "NOT EXPORTED $1"; tail -n 4 out.txt | cut -c1-300; rm -f ".local/import-eden/$1.facts.json"; }; }
ex eden-2026 --map content/worlds/eden/map.json
ex mars-two --map content/worlds/mars/map.json
for t in eden-district hello-hamlet littlemartians-garden littlemartians-two mars-camp conference-rehearsal party-rehearsal shared-camp-meal; do ex $t; done
cp worlds/templates/pond-village/facts.json .local/import-eden/pond-village.facts.json
ls -la .local/import-eden | awk '{print $5,$9}'

;;
asks)
step "E's asks: the guard and the last ways, the switch off" 60 "$T" cargo test -p sim --release --locked --no-fail-fast --test last_way --test rack_crossings --test edit_classes --test edit_edges --test crossing_room
step "sim's own tests of the guard and the map" 20 "test result|FAILED|left:|right:" cargo test -p sim --release --locked --lib -- safety links routes
echo "== the rule as it was: the new test must fail"
git show $BASE:v2/crates/sim/src/routes/mod.rs > crates/sim/src/routes/mod.rs
cargo test -p sim --release --locked --test last_way -- shut_only_where > out.txt 2>&1 && bad="$bad [the old rule passes]"
grep -E "^error|panicked|left:|right:|test result" -A1 out.txt | cut -c1-300 | head -12
git checkout -q -- crates

;;
compile)
echo "== the numbers' own changes (this trial alone)"
python3 - <<'PY'
import re
def sub(p, pairs):
    s = open(p).read()
    for a, b, n in pairs:
        assert s.count(a) == n, (p, a, s.count(a))
        s = s.replace(a, b)
    open(p, 'w').write(s)
sub('crates/sim/src/walk/town.rs', [
    ('pub(crate) fn class_maps', 'pub fn class_maps', 1), ('pub(crate) fn class(&self, size: Size)', 'pub fn class(&self, size: Size)', 1),
    ('threads, crate::links::WHOLE_BODY)', 'threads, crate::links::whole_body())', 1), ('let room = crate::links::WHOLE_BODY;', 'let room = crate::links::whole_body();', 1)])
sub('crates/sim/src/routes/mod.rs', [('let room = crate::links::WHOLE_BODY;', 'let room = crate::links::whole_body();', 1)])
sub('crates/sim/src/links/mod.rs', [
    ('open, radius, WHOLE_BODY)', 'open, radius, whole_body())', 1),
    ('pub const WHOLE_BODY: bool = false;', '''pub const WHOLE_BODY: bool = false;

/// The trial's switch.
pub fn whole_body() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("WHOLE_BODY").is_ok_and(|v| v == "1"))
}''', 1)])
PY
[ $? = 0 ] || bad="$bad [the trial's own changes]"
cp "$HERE/switch_numbers.rs" crates/sim/tests/; cp "$HERE/served_numbers.rs" crates/worldd/tests/edit_served/
printf '#[path = "edit_served/served_numbers.rs"]\nmod served_numbers;\n' >> crates/worldd/tests/edit_served.rs
cargo test -p sim --release --locked --test switch_numbers --no-run > out.txt 2>&1 || bad="$bad [the engine's measure does not compile]"
grep -E "^error" -A14 out.txt | head -120
cargo test -p worldd --release --locked --test edit_served --no-run > out.txt 2>&1 || bad="$bad [the served measure does not compile]"
grep -E "^error" -A14 out.txt | head -120
;;
engine)
echo "== numbers in the engine"; t=$SECONDS
cargo test -p sim --release --locked --test switch_numbers -- --ignored --nocapture > engine.txt 2>&1 || bad="$bad [numbers in the engine]"
grep -E "$N|^error|panicked" -A6 engine.txt | grep -vE "^(--|test |running)" | cut -c1-700 | head -900; echo "== took $((SECONDS - t)) s"
;;
served)
echo "== numbers served"; t=$SECONDS
cargo test -p worldd --release --locked --test edit_served -- served_numbers --ignored --nocapture > served.txt 2>&1 || bad="$bad [numbers served]"
grep -E "$N|^error|panicked" -A6 served.txt | grep -vE "^(--|test |running)" | cut -c1-2600 | head -300; echo "== took $((SECONDS - t)) s"
;;
on)
git checkout -q -- crates; rm -rf crates/sim/tests/switch_numbers.rs crates/worldd/tests/edit_served/served_numbers.rs target/release; git status --short | head; df -h . | tail -1

echo "== the check on (this trial alone)"
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
for h in 0 1; do
  echo "== the whole of edit_served with the check on, half $h"; t=$SECONDS
  bash tools/ci.sh worldd-edit-$h > half$h.txt 2>&1 || bad="$bad [the check on, half $h]"
  grep -E "test result|v2: worldd-edit|^error|^test .*FAILED|took" half$h.txt | cut -c1-300; echo "== took $((SECONDS - t)) s"
done
;;
again)
names=$(cat half0.txt half1.txt | sed -n 's/^test \([^ ]*\) \.\.\. FAILED.*/\1/p' | sort -u)
echo "FAILED WITH IT ON: $(echo $names)"
for n in $names; do echo "-- $n"; grep -hF "thread '$n'" -A14 half0.txt half1.txt | cut -c1-900 | head -16; done
again() { cargo test -p worldd --locked --no-fail-fast --test edit_served -- --exact "$@" > again.txt 2>&1; grep -E "^test |test result|^error|panicked" -A6 again.txt | cut -c1-900 | head -${LINES_:-200}; }
if [ -n "$names" ]; then echo "== those again, the check on"; again $names; fi
git checkout -q -- crates
echo "== those and #9127's own, the check off"
again $names last_way_shut::i9127_a_wall_across_the_one_flight_to_a_soul_is_refused_until_it_is_down last_way_shut::i9127_a_floor_with_a_free_chair_is_not_shut_off_until_the_chair_is_gone
grep -q "test result: ok" again.txt || bad="$bad [the check off]"
;;
quick)
git checkout -q -- crates
step quick 20 "$T" bash tools/ci.sh quick
;;
esac
echo "== $part wrong:${bad:- nothing}"
[ -z "$bad" ]
