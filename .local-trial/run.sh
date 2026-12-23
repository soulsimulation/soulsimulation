set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
cp .local-trial/m9128.rs v2/crates/sim/tests/
cd v2
cargo test -p sim --release --locked --test m9128 -- --ignored --nocapture 2>&1 | grep -E "^BOTH-COUNT|panicked|test result|^error" -A6 | cut -c1-400 | head -80
exit 0
