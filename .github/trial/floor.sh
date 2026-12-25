set -e
cd v2; cargo fmt --all --check && echo "fmt ok"
cargo clippy --locked -p replica --test history_timeline -- -D warnings 2>&1 | tail -2
cargo test --locked -p replica --test history_timeline 2>&1 | grep -E "^test |test result|error" 
sed -i 's/^const WHOLE_MOST: usize = 64 << 10;/const WHOLE_MOST: usize = 0;/' crates/replica/src/stream/public.rs; git diff --stat
cargo test --locked -p replica --test history_timeline 2>&1 | grep -E "FAILED|panicked|test result" || true
