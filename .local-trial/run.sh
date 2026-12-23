set -uo pipefail
cat .local-trial/m9128.rs >> v2/crates/sim/tests/rack_crossings.rs
cd v2
cargo test -p sim --release --locked --test rack_crossings diag -- --ignored --nocapture 2>&1 | grep -E "^DIAG|panicked|^error|test result" -A4 | cut -c1-700 | head -200
exit 0
