set -uo pipefail
R=$PWD; T=$R/.local-trial; F=$R/.local/import-eden; mkdir -p $F; rc=0
node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | cut -c1-200
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
gunzip -c $T/mars-before.json.gz > $F/mars-before.facts.json
cp $F/mars-two.facts.json $F/mars-new.facts.json
cd v2
cargo fmt --all -- --check | head -60; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== FMT FAILED"; }
both() {
  cargo test --release --locked -p sim --lib i8497_things -- --ignored --nocapture 2>&1 | grep -vE "^\s+(Compiling|Downloaded)" | tail -60 | cut -c1-500; a=${PIPESTATUS[0]}
  cargo test --release --locked -p worldd --test walk_to_moved_thing i8497 -- --ignored --nocapture --test-threads=1 2>&1 | grep -vE "^\s+(Compiling|Downloaded)" | tail -70 | cut -c1-400; b=${PIPESTATUS[0]}
}
echo "== on main's table (both must fail at 975 mm)"
cp $F/mars-before.facts.json $F/mars-two.facts.json; both; echo "== exit $a $b"; [ $a != 0 ] && [ $b != 0 ] || rc=1
echo "== on the new table"
cp $F/mars-new.facts.json $F/mars-two.facts.json; both; echo "== exit $a $b"; [ $a = 0 ] && [ $b = 0 ] || rc=1
echo "== crossings and access"
for t in chiba_crossings access; do cargo test --release --locked -p sim --test $t -- --ignored 2>&1 | grep -E "^test |test result|panicked|left:|right:" | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $t FAILED"; }; done
cd $R
echo "== quick"
bash v2/tools/ci.sh quick 2>&1 | grep -vE "^\s+(Compiling|Checking|Downloaded)" | tail -60 | cut -c1-300; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== QUICK FAILED"; }
exit $rc
