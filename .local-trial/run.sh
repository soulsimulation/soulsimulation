set -uo pipefail
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=0889760b2516b2f537202a30c3a51b12289181da; git merge-base HEAD $V2_QUICK_BASE
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 12 | cut -c1-400
node tools/arch/check.mjs 2>&1 | tail -n 1; node tools/ci/no-dead-paths.mjs 2>&1 | tail -n 1
echo "== clippy"
cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -200
echo "== without the mend"
cp crates/sim/src/ground/scene.rs /tmp/scene.rs
sed -i 's/if h != ground \&\& fixed(tree, ground, h) {/if h != ground {/' crates/sim/src/ground/scene.rs; git diff --stat
cargo test -p sim --release --locked --test about_crossings carried 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -30
cp /tmp/scene.rs crates/sim/src/ground/scene.rs
echo "== sim units"
cargo test -p sim --release --locked --lib 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -60
echo "== worldd unit"
cargo test -p worldd --release --locked --bins --lib -- measures 2>&1 | grep -E "^test |test result|FAILED|panicked|^error" | cut -c1-400 | head -20
exit 0
