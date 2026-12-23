set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
node $X --map content/worlds/eden/map.json | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $F/mars-two.facts.json | cut -c1-200
ls -la $F
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -E "^test .*FAILED|^test .*(sized|second_cup)|test result|panicked|left:|right:|^error|^warning|^ +-->|^ +\||^    [a-z_:]+$|^(setdown|a |once |cup|[a-z]+: )" | tail -80 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
[ $rc = 0 ] || exit 1
part "sim set-downs" cargo test --release -p sim --locked --lib -- setdown
part "sim set-downs on the templates" cargo test --release -p sim --locked --lib -- --ignored setdown
cat ../.local-trial/tops_list.rs >> crates/sim/src/setdown/tests/sized.rs
export WORLDS=$F/eden-2026.facts.json,$F/mars-two.facts.json
echo "== list"; cargo test --release -p sim --locked --lib -- --ignored --nocapture tops_list > $R/list.log 2>&1 || { rc=1; echo "== list FAILED"; }
grep -aE "^LIST|^TIME|^FULL|^ROW|panicked|^error|^ +-->|test result" $R/list.log | cut -c1-260 | head -9000
git -C $R checkout -q v2/crates/sim/src/setdown/tests/sized.rs
part "served" cargo test --release -p worldd --locked --test edit_served -- --test-threads=2 second_cup clear_place
part "worldd set-downs" cargo test --release -p worldd --locked --test setdown
date -u +%T
exit $rc
