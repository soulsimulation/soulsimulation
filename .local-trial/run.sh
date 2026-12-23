set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
X=v2/tools/import-eden/export/export.ts
gunzip -c $T/main-mars.json.gz > $F/main-template.json; gunzip -c $T/main-map.json.gz > $F/main-map.json
node $X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $F/mars-two.facts.json | cut -c1-200
node $X --template $F/main-template.json --map $F/main-map.json --out $F/mars-main.facts.json | cut -c1-200
node $X --template worlds/templates/mars-camp.json --map content/worlds/mars/map.json --out $F/mars-camp.facts.json | cut -c1-200
ls -la $F
cd v2
part() { local n=$1; shift; echo "== $n"; "$@" 2>&1 | grep -vE "^\s+(Compiling|Checking|Downloaded|Running|Finished)" | grep -E "^test |test result|panicked|left:|right:|floor pieces|^error|walk" | tail -90 | cut -c1-260; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
export FACTS=$F/mars-two.facts.json; part "building_ways, the change" cargo test --release --locked -p sim --test building_ways -- --ignored --nocapture
export FACTS=$F/mars-main.facts.json; part "building_ways, main" cargo test --release --locked -p sim --test building_ways -- --ignored --nocapture
part "first_walk, the camp and the campus" cargo test --release --locked -p worldd --test first_walk mars -- --include-ignored --nocapture
part "worldd mars" cargo test --release --locked -p worldd --test mars -- --include-ignored
exit $rc
