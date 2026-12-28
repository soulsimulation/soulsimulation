set -euo pipefail
cd v2; df -h . | tail -1
cargo test --workspace --locked --no-run > $RUNNER_TEMP/build.log 2>&1 || { grep -E "^(error|warning: unused)" -A8 $RUNNER_TEMP/build.log | head -80; tail -5 $RUNNER_TEMP/build.log; echo "RED build"; exit 1; }
echo "every test of the workspace compiles"
cargo test --locked -p import-eden --test entries > $RUNNER_TEMP/t.log 2>&1 || { tail -40 $RUNNER_TEMP/t.log; echo "RED entries"; exit 1; }
grep "^test " $RUNNER_TEMP/t.log
cargo fmt --all --check
