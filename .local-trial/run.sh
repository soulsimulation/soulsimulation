set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=f054003b5897935d950b84ed2320e6589ddc2634
cd v2
show() { grep -vE "^\s*(Compiling|Downloaded|Downloading) |^start-up" | grep -E "^test |test result|panicked|^error|no line|kept as|refused|mismatch|served-|the last|left:|right:|the build said|rehearsal|template-|the creator's edit" -A3 | cut -c1-900 | head -90; }
echo "== quick"
tools/ci.sh quick 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 15 | cut -c1-300
echo "== clippy"
cargo clippy -p worldd --test serve --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 40 | cut -c1-300
echo "== the case, and its neighbours"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture a_fork_with_kinds_its_creator_defined i9758 made_from_a_template i9726 2>&1 | show
echo "== the case, five times"
for i in 1 2 3 4 5; do cargo test -p worldd --release --locked --test serve -- a_fork_with_kinds_its_creator_defined 2>&1 | grep "test result: .* [1-9][0-9]* \(passed\|failed\)\|panicked" -A2; done
echo "== the whole file"
cargo test -p worldd --release --locked --no-fail-fast --test serve 2>&1 | grep -E "FAILED|failed|test result|panicked" | cut -c1-300 | tail -n 20
echo "== without world.kinds in the copy"
python3 - <<'PY'
p='crates/supervisor/src/deploy.rs'; s=open(p).read(); a='for name in FOLDER.into_iter().chain(SUPPORT) {'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'for name in FOLDER.into_iter().chain(SUPPORT).filter(|n| *n != "world.kinds") {'))
PY
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture a_fork_with_kinds_its_creator_defined 2>&1 | show
exit 0
