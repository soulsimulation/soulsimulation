set -uo pipefail
F='^test |test result|FAILED|panicked|refused|^error|left:|right:|^warning: unused|the build said|kept as|log: compacted|the last .* records|served-fork'
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=3ff2edba305a88bd23e91538a194045c24032f44
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 60 | cut -c1-400
node tools/arch/check.mjs 2>&1 | tail -n 3; node tools/ci/no-dead-paths.mjs 2>&1 | tail -n 1
echo "== sim log"
cargo test -p sim --release --locked --no-fail-fast --lib log -- 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-400 | head -20
cargo test -p sim --release --locked --no-fail-fast --test log --test log_compact 2>&1 | grep -E "$F" -A2 | cut -c1-600 | head -80
echo "== supervisor"
cargo test -p supervisor --release --locked --no-fail-fast 2>&1 | grep -E "test result|FAILED|panicked|^error" -A4 | cut -c1-600 | head -80
echo "== ops"
cargo test -p ops --release --locked --no-fail-fast --test probe 2>&1 | grep -E "$F" -A3 | cut -c1-600 | head -60
echo "== the served worlds"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9726 made_from_a_template i3837 rh_a_rehearsal 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -160
cargo test -p worldd --release --locked --no-fail-fast --test edit_served -- entries_back 2>&1 | grep -E "$F" -A3 | cut -c1-600 | head -60
cargo test -p worldd --release --locked --no-fail-fast --bins --lib -- entries_upgrade 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-400 | head -40
exit 0
