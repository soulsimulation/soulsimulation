set -uo pipefail
F='^test |test result|FAILED|panicked|refused|the rebuild|^error|left:|right:|^warning: unused'
cd v2
echo "== changed tests"
cargo test -p sim --release --locked --no-fail-fast --test about_crossings 2>&1 | grep -E "$F" -A2 | cut -c1-900 | head -200
echo "== clippy"
cargo clippy -p sim --all-targets --locked -- -D warnings 2>&1 | grep -vE "^\\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 90
exit 0
