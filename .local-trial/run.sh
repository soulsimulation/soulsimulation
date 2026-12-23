set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
git fetch -q --depth 1 origin d9d4d94fc12265d323aff771780d1fbc892b9941 && git branch -f base-main d9d4d94fc12265d323aff771780d1fbc892b9941
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 60
echo "== arch"
node tools/arch/check.mjs 2>&1 | tail -n 15; node tools/ci/no-dead-paths.mjs 2>&1 | tail -n 10
echo "== clippy sim worldd"
cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 80
echo "== sim units"
cargo test -p sim --release --locked --lib 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -60
echo "== worldd unit"
cargo test -p worldd --release --locked --bins --lib -- kept_ways 2>&1 | grep -E "^test |test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -40
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test crossing_room --test crossing_readings --test access --test chiba_crossings --test lookout_stair 2>&1 | grep -E "^test |test result|FAILED|panicked|^error|left:|right:|\(at " | cut -c1-600 | head -120
cargo test -p sim --release --locked --no-fail-fast --test last_way --test access --test chiba_crossings -- --ignored --skip at_length 2>&1 | grep -E "^test |test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -60
echo "== lookout"
cargo test -p sim --release --locked --test lookout_stair 2>&1 | grep -E "^test |test result|FAILED|panicked|^error" | head -20
exit 0
