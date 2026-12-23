set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=332a23455f75a6c3a01db8db6f6aed5e74d59b70
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
F='^test |test result|FAILED|panicked|^error|left:|right:|link-through-own|link-no-room-kept|^warning: unused'
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 60 | cut -c1-400
echo "== tests"
cargo test -p sim --release --locked --no-fail-fast --test rack_crossings --test last_way --test deck_floor -- --nocapture 2>&1 | grep -E "$F" -A2 | cut -c1-700 | head -120
cargo test -p sim --release --locked --lib links 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -40
cargo test -p worldd --release --locked --lib kept_ways 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -40
echo "== both templates, five sizes"
[ -f ../.local-trial/own9127.rs ] && cp ../.local-trial/own9127.rs crates/sim/tests/ && cargo test -p sim --release --locked --test own9127 -- --ignored --nocapture 2>&1 | grep -E "^(OWN|COUNT)|panicked|test result|^error" -A1 | cut -c1-500 | head -200
exit 0
