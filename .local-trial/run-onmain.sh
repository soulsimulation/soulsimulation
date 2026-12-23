set -uo pipefail
R=$PWD; rc=0
node v2/tools/import-eden/export/export.ts | cut -c1-200
node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json | cut -c1-200
cd v2
for t in access last_way chiba_crossings; do echo "== $t"; cargo test --release --locked -p sim --test $t -- --ignored --nocapture 2>&1 | grep -E "^test |test result|panicked|left:|right:|kept, |KEPT|REFUSED-ROW|not allowed|unlisted|^error" | cut -c1-260 | tail -230; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $t FAILED"; }; done
exit $rc
