set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
cd v2
F='^test |test result|FAILED|panicked|^error|left:|right:|^warning: unused'
echo "== clippy"
cargo fmt --all -- --check | head -20
cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
echo "== racks"
cargo test -p sim --release --locked --test rack_crossings 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -120
echo "== new"
cp ../.local-trial/m8498.rs crates/sim/tests/
cargo test -p sim --release --locked --test m8498 newly -- --ignored --nocapture 2>&1 | grep -E "^(NEW|BYTES)|panicked|test result|^error" -A1 | cut -c1-300 | head -90
exit 0
