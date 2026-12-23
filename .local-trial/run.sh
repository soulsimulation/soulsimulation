set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
node $X | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
cd v2
part() { local n=$1; shift; echo "== $n"; "$@" 2>&1 | grep -E "^test |test result|panicked|left:|right:|kept, |KEPT|^in: |^out: |^error|no-kind|format|Clippy|warning" | tail -90 | cut -c1-260; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "quick" bash $R/v2/tools/ci.sh quick
part "clippy" cargo clippy -p sim --all-targets --locked -- -D warnings
part "last ways" cargo test --release --locked -p sim --test last_way campus -- --ignored --nocapture
for t in chiba chiba_crossings mars_kitchen mars_decks building_ways access; do part "$t" cargo test --release --locked -p sim --test $t -- --ignored --nocapture; done
for t in mars first_walk; do part "worldd $t" cargo test --release --locked -p worldd --test $t -- --include-ignored; done
cd $R
echo "== walk gate"
node --test --test-reporter=tap --test-concurrency=1 v2/tools/walk-gate/walk-gate.test.mjs 2>&1 | grep -E "^(not )?ok|mars-two:|^# (pass|fail)" | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== WALK GATE FAILED"; }
exit $rc
