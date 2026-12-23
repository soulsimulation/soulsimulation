set -uo pipefail
cd v2
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
echo "== clippy"
cargo fmt --all -- --check | head -20
cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings --test last_way --test deck_floor 2>&1 | grep -E "$F" -A1 | cut -c1-900 | head -200
exit 0
