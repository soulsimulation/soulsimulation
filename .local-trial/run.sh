set -uo pipefail
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
git fetch -q --deepen 10 origin; export V2_QUICK_BASE=0889760b2516b2f537202a30c3a51b12289181da; git merge-base HEAD $V2_QUICK_BASE
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 40 | cut -c1-400
echo "== arch"
node tools/arch/check.mjs 2>&1 | tail -n 15; node tools/ci/no-dead-paths.mjs 2>&1 | tail -n 10
echo "== clippy"
cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
echo "== build"
cargo test -p sim --release --locked --no-run 2>&1 | grep -E "^(error|warning)|^ *-->" -A6 | head -150
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor --test crossing_room --test crossing_readings --test access --test chiba_crossings --test lookout_stair 2>&1 | grep -E "$F" -A1 | cut -c1-900 | head -200
echo "== sim units"
cargo test -p sim --release --locked --lib 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -60
echo "== worldd unit"
cargo test -p worldd --release --locked --bins --lib -- kept_ways 2>&1 | grep -E "^test |test result|FAILED|panicked|^error" | cut -c1-400 | head -20
exit 0
