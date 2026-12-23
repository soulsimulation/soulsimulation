set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
node $X --map content/worlds/eden/map.json | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
cp $F/mars-two.facts.json $F/mars-new.facts.json
cd v2
part() { local n=$1; shift; echo "== $n"; "$@" 2>&1 | grep -vE "^\s+(Compiling|Checking|Downloaded|Running|Finished)" | grep -E "^test |test result|panicked|left:|right:|old place|cup|brought|reopen|^error|no-kind|format|Clippy" | tail -90 | cut -c1-260; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "quick" bash $R/v2/tools/ci.sh quick
part "clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "full table" cargo test --release --locked -p sim --lib i8497_things -- --ignored --nocapture
part "served" cargo test --release --locked -p worldd --test walk_to_moved_thing i8497 -- --ignored --nocapture --test-threads=1
part "the rest of that file" cargo test --release --locked -p worldd --test walk_to_moved_thing
part "last ways" cargo test --release --locked -p sim --test last_way -- --ignored --test-threads=1
for t in chiba chiba_crossings mars_kitchen mars_decks access building_ways; do part "$t" cargo test --release --locked -p sim --test $t -- --ignored; done
cd $R
(cd v2; part "worldd mars" cargo test --release --locked -p worldd --test mars --test first_walk -- --include-ignored; exit $rc) || rc=1
echo "== walk gate"
node --test --test-reporter=tap --test-concurrency=1 v2/tools/walk-gate/walk-gate.test.mjs 2>&1 | grep -E "^(not )?ok|mars-two:|^# (pass|fail)" | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== WALK GATE FAILED"; }
exit $rc
