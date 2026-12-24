set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
node $X --map content/worlds/eden/map.json | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $F/mars-two.facts.json | cut -c1-200
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|^test .*(sized|second_cup)|test result|panicked|Got|left:|right:|^error|^warning|^ +-->|^named:|^[a-z ]*: \(|^setdown|^    [a-z_:]+$" | tail -80 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
cp crates/sim/src/setdown/tests/sized.rs /tmp/sized.rs
cat ../.local-trial/tops_short.rs >> crates/sim/src/setdown/tests/sized.rs
export WORLDS=$F/eden-2026.facts.json,$F/mars-two.facts.json
echo "== list"; date -u +%T; timeout 1200 cargo test --release -p sim --locked --lib -- --ignored --nocapture tops_list 2>&1 | grep -aE "^LIST|^TIME|^FULL|^ROW|panicked|^error|^ +-->|test result" | cut -c1-260 | head -9000; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== list FAILED"; }
cp /tmp/sized.rs crates/sim/src/setdown/tests/sized.rs
part "format" cargo fmt --all --check
part "sim set-downs" cargo test -p sim --locked --lib -- setdown
part "second_cup" cargo test -p worldd --locked --test edit_served -- --test-threads=2 second_cup clear_place
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
date -u +%T
exit $rc
