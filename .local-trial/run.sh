set -uo pipefail
cd v2
echo "== fmt"; cargo fmt --check -p worldd 2>&1 | head -150
echo "== tests"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "^\s*(Compiling|Downloaded|Downloading|Fresh) " | cut -c1-400 | tail -400
echo "== again"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "^\s*(Compiling|Downloaded|Downloading|Fresh) " | cut -c1-400 | tail -400
echo "== clippy"
cargo clippy -p worldd --test words_over_restart --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -80
exit 0
