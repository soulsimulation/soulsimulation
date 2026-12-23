set -uo pipefail
F='^test |test result|FAILED|panicked|^error|left:|right:|the build said'
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=0cc4bb9c640fbc028ba97e3bd9a77458031a9157
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 4 | cut -c1-400
echo "== clippy"
cargo clippy -p sim -p supervisor -p ops -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 40 | cut -c1-400
echo "== supervisor, twelve times"
for n in $(seq 12); do cargo test -p supervisor --release --locked --no-fail-fast --lib 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-600 | head -20; done
for n in $(seq 12); do cargo test -p supervisor --release --locked --no-fail-fast --lib -- 9726 rollback 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-600 | head -20; done
echo "== the two folders as they were"
sed -i 's/"rf-{}"/"rb-{}"/' crates/supervisor/src/deploy.rs
for n in $(seq 6); do cargo test -p supervisor --release --locked --no-fail-fast --lib -- 9726 rollback 2>&1 | grep -E "test result|FAILED|panicked" | cut -c1-300 | head -4; done
git checkout -q -- crates
echo "== sim, ops, worldd"
cargo test -p sim --release --locked --no-fail-fast --lib -- log checkpoint 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-400 | head -20
cargo test -p ops --release --locked --no-fail-fast --test probe 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-600 | head -20
cargo test -p worldd --release --locked --no-fail-fast --test serve -- i9726 made_from_a_template 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -40
exit 0
