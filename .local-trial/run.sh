set -uo pipefail
K='^test |test result|panicked|^error|^warning: unused|assertion|left:|right:|-->|^ *[0-9]+ [|]|KEPT|kept|FINGERPRINT|CUT-OFF|WHOLE_BODY|cut off|the old table|crossings offered'
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
ls -la .local/import-eden
BASE=d9d4d94fc12265d323aff771780d1fbc892b9941
git fetch -q --depth 1 origin $BASE && git worktree add -q ../base $BASE
mkdir -p ../base/.local && cp -r .local/import-eden ../base/.local/
cp .local-trial/fp9126.rs v2/crates/sim/tests/fp9126.rs; cp .local-trial/fp9126.rs ../base/v2/crates/sim/tests/fp9126.rs
export CARGO_TARGET_DIR=$PWD/v2/target
cd v2
echo "== branch: build"
cargo test -p sim --release --locked --no-run 2>&1 | grep -vE "^\s*(Compiling|Downloaded|Downloading) " | tail -n 150
echo "== branch: units"
cargo test -p sim --release --locked --lib -- links:: 2>&1 | grep -E "$K|FAILED" | grep -v "\.\.\. ok" | cut -c1-900 | head -80
echo "== branch: made things"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test crossing_room --test crossing_readings --test access --test chiba_crossings -- --nocapture 2>&1 | grep -E "$K|FAILED" | cut -c1-900 | head -300
echo "== branch: the two worlds"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test access --test chiba_crossings --test cottage_stairs --test mars_decks -- --ignored --nocapture --skip at_length 2>&1 | grep -E "$K|FAILED" | cut -c1-900 | head -700
echo "== branch: before and after"
cargo test -p sim --release --locked --no-fail-fast --test fp9126 -- --include-ignored --nocapture --test-threads 1 2>&1 | grep -E "$K|FAILED" | cut -c1-400
echo "== main: before and after"
cd ../../base/v2 && cargo test -p sim --release --locked --no-fail-fast --test fp9126 -- --include-ignored --nocapture --test-threads 1 2>&1 | grep -E "$K|FAILED" | cut -c1-400
exit 0
