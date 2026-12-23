set -uo pipefail
F='^test |test result|FAILED|panicked|refused|^error|left:|right:|^warning: unused|the build said|kept as|log: compacted|the last .* records|rehearsal|served-fork'
cd v2
echo "== the count"
cargo test -p supervisor --release --locked --lib compacted 2>&1 | grep -E "$F" -A3 | cut -c1-600 | head -60
echo "== the served worlds"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9726 made_from_a_template i3837 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -160
exit 0
