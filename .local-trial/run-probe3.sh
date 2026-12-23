set -uo pipefail
set -e; R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
python3 $T/shift.py $F/mars-two.facts.json $F/probe 0,0 -900,0 -950,0 -1000,0 -1050,0 -1100,0 -1150,0 -1200,0 -1300,0
cat $T/probe.rs >> v2/crates/sim/tests/last_way.rs
cd v2; PROBE=$F/probe cargo test --release --locked -p sim --test last_way probe_kitchen -- --ignored --nocapture 2>&1 | grep -vE "^\s+(Compiling|Downloaded)" | cut -c1-400; exit ${PIPESTATUS[0]}
