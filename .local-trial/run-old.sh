set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
X="node v2/tools/import-eden/export/export.ts --map content/worlds/mars/map.json"
$X --template worlds/templates/mars-two.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
python3 - <<'P'
import json
d=json.load(open('worlds/templates/mars-two.json')); n=0
for b in d['batches']:
    for o in b['ops']:
        if o.get('op')=='move' and o.get('id')=='projector-table': o['p']=[-13.445,0.373,-18.459]; o['r']=-1.431; n+=1
assert n==1
json.dump(d,open('.local/mars-old.json','w'))
P
$X --template .local/mars-old.json --out .local/import-eden/mars-old.facts.json | cut -c1-200
cd v2
cargo fmt --all -- --check | head -40
echo "== today"
cargo test --release --locked -p worldd --test walk_to_moved_thing i8497_a_cup_stands_on_chibas -- --ignored --nocapture --test-threads=1 2>&1 | grep -v "^warning\|^ *|\|Compiling" | tail -70 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || rc=1
echo "== the ground round the old place"
MARS_FACTS=$F/mars-old.facts.json cargo test --release --locked -p worldd --lib i8812 -- --ignored --nocapture 2>&1 | grep -E "middle|clear at|on the grid|nearest|test result|panicked" | cut -c1-1500
exit $rc
