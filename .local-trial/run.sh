set -uo pipefail
F='^test |test result|FAILED|panicked|^error|left:|right:|the build said|kept as'
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=1f6c4b0774f2d68ee741eaa011c00c85cf288f6e
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 40 | cut -c1-400
echo "== clippy"
cargo clippy -p sim -p supervisor -p ops -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 40 | cut -c1-400
echo "== sim"
cargo test -p sim --release --locked --no-fail-fast --lib -- log checkpoint 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-400 | head -20
echo "== supervisor"
cargo test -p supervisor --release --locked --no-fail-fast 2>&1 | grep -E "test result|FAILED|panicked|^error" -A5 | cut -c1-1500 | head -80
cargo test -p supervisor --release --locked --lib -- 9726 rollback rehearsal_alone 2>&1 | grep -E "^test " | cut -c1-300
echo "== ops"
cargo test -p ops --release --locked --no-fail-fast --test probe 2>&1 | grep -E "$F" -A3 | cut -c1-600 | head -40
echo "== the served worlds"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9726 made_from_a_template i3837 rh_a_rehearsal 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -90
cargo test -p worldd --release --locked --no-fail-fast --test edit_served -- entries_back 2>&1 | grep -E "$F" -A3 | cut -c1-600 | head -40
cargo test -p worldd --release --locked --no-fail-fast --bins --lib -- entries_upgrade 2>&1 | grep -E "test result|FAILED|panicked|^error" -A3 | cut -c1-400 | head -40
echo "== release.test.mjs"
node --test tools/ops/release/release.test.mjs 2>&1 | grep -E "^(✖|ℹ (pass|fail))|not ok" | head
echo "== the first checkpoint, as before"
python3 - <<'PY'
p='crates/supervisor/src/deploy.rs'; s=open(p).read(); a='kept.iter().find(|(n, _)| *n >= from)'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'kept.first()'))
PY
cargo test -p supervisor --release --locked --no-fail-fast --lib i9726_a_copy 2>&1 | grep -E "$F" -A5 | cut -c1-900 | head -20
exit 0
