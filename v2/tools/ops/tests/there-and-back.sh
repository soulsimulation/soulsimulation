#!/usr/bin/env bash
# A world to this build, back to an earlier release's, and forward again, with the real builds and the real `deploy`
# (crates/worldd/tests/there_and_back.rs says what it asks). Builds both, so it wants a machine to itself.
#
#   there-and-back.sh <the earlier release's checkout> <a short empty folder for the worlds>
#
# Each test's output is kept as <folder>/<test>.txt; exit 1 at the end when a build or a test failed.
set -euo pipefail
[ $# -eq 2 ] || { echo "usage: there-and-back.sh <the earlier release's checkout> <a short empty folder>" >&2; exit 2; }
old=$(cd "$1" && pwd) out=$2 v2=$(cd "$(dirname "$0")/../../.." && pwd)
mkdir -p "$out"
if [ ! -x "$old/v2/target/release/worldd" ]; then (cd "$old/v2" && cargo build --release --locked -p worldd); fi
cd "$v2"
cargo build --release --locked -p worldd --bin worldd
cargo build --release --locked -p supervisor --bin supervisor
cargo build --release --locked -p ops --bin deploy
# kept apart: the tests' own build may write target/release again
mkdir -p "$out/bin" && cp target/release/worldd target/release/supervisor target/release/deploy "$out/bin/"
cargo test --release --locked -p worldd --test there_and_back --no-run
export THERE_OLD="$old/v2/target/release/worldd" THERE_NEW="$out/bin/worldd" THERE_BIN="$out/bin" THERE_OUT="$out"
export THERE_OLD_KINDS="$old/content/kinds" THERE_NEW_KINDS="$v2/../content/kinds"
failed=0
for t in a_world_goes_to_the_new_build_back_and_forward_again a_chest_keeps_its_entry_on_the_old_build; do
  timeout 1500 cargo test --release --locked -p worldd --test there_and_back -- --ignored --nocapture --exact "$t" 2>&1 | tee "$out/$t.txt" || { echo "failed: $t"; failed=1; }
done
grep -h '^ASK' "$out"/*.txt || true
exit "$failed"
