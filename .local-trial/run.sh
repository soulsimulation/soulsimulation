set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
cd v2
echo "== clippy"
cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 60 | cut -c1-300
cp ../.local-trial/m9127.rs crates/sim/tests/
echo "== build"
cargo test -p sim --release --locked --no-run 2>&1 | grep -E "^(error|warning)|^ *-->" -A6 | head -100
echo "== freed"
cargo test -p sim --release --locked --test m9127 -- --ignored --nocapture 2>&1 | grep -E "^(COUNT|FREED|CARRY)|panicked|test result|^error" -A1 | cut -c1-600 | grep -v "^--" | sort | uniq -c | head -420
echo "== tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor --test crossing_room --test crossing_readings --test rack_crossings --test chiba_crossings --test lookout_stair --test cottage_stairs --test mars_decks 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -260
cargo test -p sim --release --locked --test crossing_readings a_crossing_with -- --nocapture 2>&1 | grep -E "refused;|test result"
echo "== exported worlds"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test access --test chiba_crossings --test cottage_stairs -- --ignored --skip at_length --nocapture 2>&1 | grep -E "$F|REFUSED-ROW|KEPT|kept, |refused for room" | cut -c1-900 | head -260
echo "== sim units"
cargo test -p sim --release --locked --lib 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -40
echo "== worldd unit"
cargo test -p worldd --release --locked --bins --lib -- kept_ways 2>&1 | grep -E "^test |test result|FAILED|panicked|^error" | cut -c1-400 | head -20
exit 0
