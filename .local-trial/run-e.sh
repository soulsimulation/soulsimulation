set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
node $X --map content/worlds/eden/map.json | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $F/mars-two.facts.json | cut -c1-200
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|^test .*(sized|second_cup)|test result|panicked|Got|left:|right:|^error|^warning|^ +-->|^named:|^[a-z ]*: \(|^setdown|^    [a-z_:]+$" | tail -80 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "sim set-downs" cargo test --release -p sim --locked --lib -- setdown
part "sim set-downs on the templates" cargo test --release -p sim --locked --lib -- --ignored setdown
part "second_cup" cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=1 second_cup
cat ../.local-trial/tops_list.rs >> crates/sim/src/setdown/tests/sized.rs
export WORLDS=$F/eden-2026.facts.json,$F/mars-two.facts.json
echo "== list"; date -u +%T; timeout 3000 cargo test --release -p sim --locked --lib -- --ignored --nocapture tops_list 2>&1 | grep -aE "^LIST|^TIME|^FULL|^ROW|panicked|^error|^ +-->|test result" | cut -c1-260 | head -9000; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== list FAILED"; }
date -u +%T
exit $rc
