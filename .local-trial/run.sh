set -uo pipefail
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=212a3e8b5fc046140678e5885c8a1f474cd58e87; git merge-base HEAD $V2_QUICK_BASE
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | tail -n 12 | cut -c1-400
node tools/arch/check.mjs 2>&1 | tail -n 1; node tools/ci/no-dead-paths.mjs 2>&1 | tail -n 1
echo "== clippy"
cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -200
exit 0
