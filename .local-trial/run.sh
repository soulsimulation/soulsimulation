set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
cp .local-trial/m9128.rs .local-trial/rack_crossings.rs v2/crates/sim/tests/
cd v2
echo "== build"
cargo test -p sim --release --locked --test m9128 --test rack_crossings --no-run 2>&1 | grep -E "^(error|warning)|^ *-->" -A6 | head -150
echo "== racks"
cargo test -p sim --release --locked --test rack_crossings -- --ignored --nocapture 2>&1 | grep -E "^RACK|panicked|test result|^error" -A2 | cut -c1-1500 | head -400
echo "== both ways"
cargo test -p sim --release --locked --test m9128 -- --ignored --nocapture 2>&1 | grep -E "^BOTH|panicked|test result|^error" | cut -c1-400
exit 0
