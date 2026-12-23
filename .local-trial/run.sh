set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=315ce000dd4dec353e71f6d9ad6a2a1971298478
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 40 | cut -c1-400
echo "== clippy"
cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 40 | cut -c1-300
cp ../.local-trial/m9127.rs crates/sim/tests/
echo "== freed"
cargo test -p sim --release --locked --test m9127 -- --ignored --nocapture 2>&1 | grep -E "^(COUNT|FREED|CARRY)|panicked|test result|^error" -A1 | cut -c1-600 | grep -v "^--" | sort | uniq -c | head -420
echo "== tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor --test crossing_room --test crossing_readings --test rack_crossings --test chiba_crossings --test access --test walk 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -260
cargo test -p sim --release --locked --test crossing_readings a_crossing_with -- --nocapture 2>&1 | grep -E "refused;|test result"
echo "== exported worlds"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test access --test chiba_crossings -- --ignored --skip at_length --nocapture 2>&1 | grep -E "$F|KEPT|kept, |refused for room" | cut -c1-600 | head -160
echo "== sim units"
cargo test -p sim --release --locked --lib links 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -40
exit 0
