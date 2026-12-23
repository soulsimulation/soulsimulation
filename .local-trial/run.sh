set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
cp .local-trial/fp9126.rs .local-trial/m8498.rs v2/crates/sim/tests/
cd v2
F='^test |test result|FAILED|panicked|^error|left:|right:|^warning: unused'
echo "== clippy sim"
mkdir -p ../.local/aside; mv crates/sim/tests/fp9126.rs crates/sim/tests/m8498.rs ../.local/aside/
cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
mv ../.local/aside/*.rs crates/sim/tests/
echo "== build"
cargo test -p sim --release --locked --no-run 2>&1 | grep -E "^(error|warning)|^ *-->" -A6 | head -150
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor --test crossing_room --test crossing_readings --test access --test chiba_crossings --test lookout_stair 2>&1 | grep -E "$F" | cut -c1-700 | head -200
echo "== sim units"
cargo test -p sim --release --locked --lib 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -60
echo "== exported worlds"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test access --test chiba_crossings -- --ignored --skip at_length --nocapture 2>&1 | grep -E "$F" | cut -c1-700 | head -80
cargo test -p sim --release --locked --test crossing_readings costs -- --ignored --nocapture 2>&1 | tail -n 25 | cut -c1-500
echo "== fingerprints, off"
cargo test -p sim --release --locked --test fp9126 print_off -- --ignored --nocapture 2>&1 | grep -E "FINGERPRINT|WHOLE_BODY|panicked"
echo "== measures"
cargo test -p sim --release --locked --test m8498 -- --ignored --nocapture --test-threads 1 2>&1 | grep -E "^(ROOM|COUNT|START|RUNS|NEAR|EDIT|BYTES)|panicked|test result|^error" | cut -c1-400
exit 0
