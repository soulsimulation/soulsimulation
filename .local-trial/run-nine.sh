set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
gunzip -c $T/before.json.gz > $F/before-template.json; gunzip -c $T/before-map.json.gz > $F/before-map.json
node $X --map content/worlds/eden/map.json | cut -c1-200
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $F/mars-two.facts.json | cut -c1-200
node $X --template $F/before-template.json --map $F/before-map.json --out $F/mars-before.facts.json | cut -c1-200
cp $T/nine.rs v2/crates/worldd/tests/walk_to_moved_thing/nine.rs
sed -i 's/^mod projector_table;/mod projector_table;\n#[path = "walk_to_moved_thing\/nine.rs"]\nmod nine;/' v2/crates/worldd/tests/walk_to_moved_thing.rs
grep -n -B2 "^mod" v2/crates/worldd/tests/walk_to_moved_thing.rs
cd v2
export NINE_FACTS=$F/mars-before.facts.json,$F/mars-two.facts.json
cargo test --release --locked -p worldd --test walk_to_moved_thing tops_nine -- --ignored --nocapture 2>&1 | grep -E "^error|^ +-->|^==|NINE|panicked|test result|^test |assert|walk: Err|take: Err" | cut -c1-400; [ ${PIPESTATUS[0]} = 0 ] || rc=1
git -C $R checkout -q v2/crates/worldd/tests/walk_to_moved_thing.rs; rm v2/crates/worldd/tests/walk_to_moved_thing/nine.rs 2>/dev/null || rm $R/v2/crates/worldd/tests/walk_to_moved_thing/nine.rs
part() { local n=$1; shift; echo "== $n"; "$@" 2>&1 | grep -E "^test |test result|panicked|left:|right:|^error|floor pieces" | tail -90 | cut -c1-260; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "served 8503" cargo test --release --locked -p worldd --test walk_to_moved_thing i8497 -- --ignored --nocapture --test-threads=1
part "full table" cargo test --release --locked -p sim --lib i8497_things -- --ignored --nocapture
part "last ways" cargo test --release --locked -p sim --test last_way -- --ignored --test-threads=1
for t in chiba chiba_crossings mars_kitchen mars_decks access; do part "$t" cargo test --release --locked -p sim --test $t -- --ignored; done
FACTS=$F/mars-two.facts.json part "building_ways" cargo test --release --locked -p sim --test building_ways -- --ignored --nocapture
part "first_walk campus" cargo test --release --locked -p worldd --test first_walk mars_campus -- --include-ignored --nocapture
part "worldd mars" cargo test --release --locked -p worldd --test mars -- --include-ignored
cd $R
echo "== walk gate"
node --test --test-reporter=tap --test-concurrency=1 v2/tools/walk-gate/walk-gate.test.mjs 2>&1 | grep -E "^(not )?ok|mars-two:|^# (pass|fail)" | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== WALK GATE FAILED"; }
exit $rc
