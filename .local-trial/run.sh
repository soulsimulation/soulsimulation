set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|left:|right:|^error|^warning|^ +-->|crates/|^[+-]" | tail -90 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "replica" cargo test -p replica --locked --lib --test history_timeline
part "Clippy" cargo clippy -p replica --all-targets --locked -- -D warnings
part "archive" cargo test -p archive --locked
rustup target add wasm32-unknown-unknown >/dev/null 2>&1
part "wasm builds" cargo check -p replica --locked --target wasm32-unknown-unknown
echo "rc $rc"; exit $rc
