set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
cp .local-trial/fp9126.rs .local-trial/m8498.rs v2/crates/sim/tests/
cd v2
echo "== build"
cargo test -p sim --release --locked --test m8498 --test fp9126 --test last_way --no-run 2>&1 | grep -E "^(error|warning)|^ *-->" -A6 | head -150
echo "== exported worlds"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test access --test chiba_crossings -- --ignored --skip at_length --nocapture 2>&1 | grep -E "$F|KEPT Eden, S|KEPT the Mars|kept, " | cut -c1-700 | head -120
cargo test -p sim --release --locked --test crossing_readings costs -- --ignored --nocapture 2>&1 | tail -n 25 | cut -c1-500
echo "== fingerprints, off"
cargo test -p sim --release --locked --test fp9126 print_off -- --ignored --nocapture 2>&1 | grep -E "FINGERPRINT|WHOLE_BODY|panicked"
echo "== measures"
cargo test -p sim --release --locked --test m8498 -- --ignored --nocapture --test-threads 1 2>&1 | grep -E "^(COUNT|START|RUNS|NEAR|EDIT|BYTES|SLOW|WHY|LINKS)|panicked|test result|^error" | cut -c1-1200
exit 0
