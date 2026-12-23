set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F
X="node v2/tools/import-eden/export/export.ts"
$X | cut -c1-200
$X --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
for v in t0 station05 station1; do gunzip -c $T/$v.json.gz > .local/$v.json; $X --template .local/$v.json --out .local/import-eden/$v.facts.json | cut -c1-200; done
python3 $T/variants.py $F/t0.facts.json $F/bankcut.facts.json -307,-308
cp v2/crates/sim/tests/access.rs $T/access_head.rs
cd v2
cargo fmt --all --check && echo "fmt ok"
echo "== the deciding test at the head"
cargo test -p sim --release --locked --test access -- --include-ignored --skip l22 --nocapture 2>&1 | grep -vE "^\s*(Compiling|Downloaded|Downloading) " | cut -c1-500 | tail -n 160
cp $T/access_trial.rs crates/sim/tests/access.rs
echo "== variants"
L22_FACTS=main=$F/t0.facts.json,bankcut=$F/bankcut.facts.json,station05=$F/station05.facts.json,station1=$F/station1.facts.json,turned=$F/eden-2026.facts.json L22_SWEEP=main,bankcut,station05,station1 \
  cargo test -p sim --release --locked --test access -- --ignored --exact l22_variants --nocapture 2>&1 | grep -E "^####|^WAY|^WRONG|^DOOR|nobody|no place|test result|panicked|^error|-->" | cut -c1-500
