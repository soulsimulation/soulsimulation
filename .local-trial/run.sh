set -uo pipefail
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
echo "== fmt"; cargo fmt --check -p worldd -p gatewayd 2>&1 | head -300
echo "== clippy"
cargo clippy -p gatewayd -p worldd --all-targets --locked -- -D warnings 2>&1 | grep -vE "$q" | tail -150
echo "clippy exit ${PIPESTATUS[0]}"
echo "== gatewayd inbox"
cargo test -p gatewayd --locked --lib inbox 2>&1 | grep -vE "$q" | cut -c1-400 | tail -150
echo "gatewayd exit ${PIPESTATUS[0]}"
echo "== subscription"
cargo test -p worldd --locked --lib subscription 2>&1 | grep -vE "$q" | cut -c1-400 | tail -80
echo "subscription exit ${PIPESTATUS[0]}"
echo "== served"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "$q" | cut -c1-400 | tail -400
echo "served exit ${PIPESTATUS[0]}"
echo "== served again"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "$q" | cut -c1-400 | tail -400
echo "served again exit ${PIPESTATUS[0]}"
exit 0
