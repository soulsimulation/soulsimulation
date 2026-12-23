set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
export V2_FULL=1
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-300
gunzip -c $T/mars-before.json.gz > $F/mars-before.facts.json
cd v2
cargo fmt --all -- --check | head -60; [ ${PIPESTATUS[0]} = 0 ] || rc=1
echo "== the cup on main's table (must fail at 975 mm)"
MARS_FACTS=$F/mars-before.facts.json cargo test --release --locked -p worldd --test walk_to_moved_thing i8497 -- --ignored --nocapture --test-threads=1 2>&1 | grep -vE "^\s+(Compiling|Downloaded)" | tail -60 | cut -c1-400
echo "== the cup on the new table"
cargo test --release --locked -p worldd --test walk_to_moved_thing i8497 -- --ignored --nocapture --test-threads=1 2>&1 | tail -120 | cut -c1-400; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== CUP FAILED"; }
echo "== the rest of that test file"
cargo test --release --locked -p worldd --test walk_to_moved_thing 2>&1 | grep -E "test result|FAILED|panicked"
echo "== sim on Mars's facts"
for t in chiba chiba_crossings mars_kitchen mars_decks; do cargo test --release --locked -p sim --test $t -- --ignored 2>&1 | grep -E "^test |test result|panicked|left:|right:" | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $t FAILED"; }; done
cargo test --release --locked -p sim --test last_way -- --ignored --exact the_campus_keeps_every_floor_of_every_size 2>&1 | grep -E "^test |left:|right:"
cd $R
echo "== walk gate"
node --test --test-reporter=tap --test-concurrency=1 v2/tools/walk-gate/walk-gate.test.mjs 2>&1 | grep -vE "duration_ms|^\s+(---|\.\.\.|type:)" | tail -120 | cut -c1-600; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== WALK GATE FAILED"; }
cd v2
echo "== worldd on Mars's facts"
export MARS_FACTS=$F/mars-two.facts.json
for t in 'mars --' 'first_walk -- --exact the_first_soul_born_on_the_mars_campus_walks'; do cargo test --release --locked -p worldd --test $t --ignored 2>&1 | grep -E "^test |test result|panicked" | cut -c1-300; done
exit $rc
