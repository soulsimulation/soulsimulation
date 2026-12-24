set -uo pipefail
cd v2
cargo test --release -p worldd --locked --test edit_served --no-run 2>&1 | grep -E "^error|^warning: unused|-->|Finished" | tail -20
nproc; free -g | head -2
for m in 320 2048 8192 16384 32768 65536 640000; do
echo "== $m m"; date -u +%T
( ulimit -v 40000000; FAR_M=$m timeout 1100 cargo test --release -p worldd --locked --test edit_served -- --ignored --nocapture one_far_tile 2>&1 | grep -aE "FAR|panicked|no line|ended|memory|test result" | cut -c1-900 )
done
exit 0
