# The world back from an older copy, 15 times: how often a line said to it is lost.
set -uo pipefail
cd v2
cargo test -p gatewayd --locked --lib i9515 2>&1 | grep -E "^test |test result|^error|panicked" | cut -c1-200
for n in $(seq 15); do
  cargo test -p worldd --locked --test words_over_restart back_from -- --test-threads=1 --nocapture 2>&1 | grep -E "^\[back\]|LOST|^error|lines lost$|twice" | cut -c1-200
  echo "round $n exit ${PIPESTATUS[0]}"
done
exit 0
