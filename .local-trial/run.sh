set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
gunzip -c $T/mars-before.json.gz > $F/mars-before.facts.json
cp $F/mars-two.facts.json $F/mars-new.facts.json
cd v2
one() { cargo test --release --locked -p sim --lib i8497_things -- --ignored --nocapture 2>&1 | grep -vE "^\s+(Compiling|Downloaded)" | tail -50 | cut -c1-500; a=${PIPESTATUS[0]}; }
echo "== on main's table (must fail at 975 mm)"
cp $F/mars-before.facts.json $F/mars-two.facts.json; one; echo "== exit $a"; [ $a != 0 ] || rc=1
echo "== on the new table"
cp $F/mars-new.facts.json $F/mars-two.facts.json; one; echo "== exit $a"; [ $a = 0 ] || rc=1
echo "== the other set-down tests"
cargo test --release --locked -p sim --lib setdown 2>&1 | grep -E "FAILED|panicked|test result"; [ ${PIPESTATUS[0]} = 0 ] || rc=1
cd $R
echo "== quick"
bash v2/tools/ci.sh quick 2>&1 | tail -20 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== QUICK FAILED"; }
echo "== clippy on the two crates"
cd v2; cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s+(Compiling|Checking|Downloaded)" | tail -60 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== CLIPPY FAILED"; }
exit $rc
