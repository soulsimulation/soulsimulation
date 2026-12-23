#!/usr/bin/env bash
# A world to a new build, back to the release before it, and forward again, with the real builds and the real `deploy`
# (crates/worldd/tests/there_and_back.rs says what it asks). Builds both, so it wants a machine to itself.
#
#   there-and-back.sh <the new build's checkout> <the earlier release's checkout> <a short empty folder for the worlds>
#
# With THERE_AIR=1 also the scene of loads left in the air: back on the earlier release, and each build started again.
# Each test's output is kept as <folder>/<test>.txt. The last line says `there-and-back: well` or `there-and-back: NOT
# well`, with both commits; exit 1 when a build failed, a test failed or a test did not run.
set -euo pipefail
[ $# -eq 3 ] || { echo "usage: there-and-back.sh <new checkout> <earlier checkout> <a short empty folder>" >&2; exit 2; }
new=$(cd "$1" && pwd) old=$(cd "$2" && pwd) out=$3
said="new $(git -C "$new" rev-parse HEAD), earlier $(git -C "$old" rev-parse HEAD)"
trap 's=$?; [ "$s" -eq 0 ] || echo "there-and-back: NOT well: $said"' EXIT
mkdir -p "$out"
# Each build in its own checkout's own target folder: two versions in one can mix their parts.
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_BUILD_DIR
[ "$new" != "$old" ] || { echo "the two builds need a checkout each" >&2; exit 2; }
if [ ! -x "$old/v2/target/release/worldd" ]; then (cd "$old/v2" && cargo build --release --locked -p worldd); fi
cd "$new/v2"
cargo build --release --locked -p worldd --bin worldd
cargo build --release --locked -p supervisor --bin supervisor
cargo build --release --locked -p ops --bin deploy
# kept apart: the tests' own build may write target/release again
mkdir -p "$out/bin" && cp target/release/worldd target/release/supervisor target/release/deploy "$out/bin/"
shasum -a 256 "$old/v2/target/release/worldd" "$out/bin/worldd"
cargo test --release --locked -p worldd --test there_and_back --no-run
export THERE_OLD="$old/v2/target/release/worldd" THERE_NEW="$out/bin/worldd" THERE_BIN="$out/bin" THERE_OUT="$out"
export THERE_OLD_KINDS="$old/content/kinds" THERE_NEW_KINDS="$new/content/kinds"
failed=0
tests=(a_world_goes_to_the_new_build_back_and_forward_again a_chest_keeps_its_entry_on_the_old_build)
[ -z "${THERE_AIR:-}" ] || tests+=(loads_in_the_air_on_the_old_build loads_in_the_air_on_the_new_build_started_again
  loads_in_the_air_on_the_old_build_started_again)
for t in "${tests[@]}"; do
  timeout 1800 cargo test --release --locked -p worldd --test there_and_back -- --ignored --nocapture --exact "$t" 2>&1 | tee "$out/$t.txt" || failed=1
  grep -q '^test result: ok. 1 passed' "$out/$t.txt" || { echo "failed: $t"; failed=1; }
done
echo "--- every question"
grep -hE '^(ASK|SEEN|SCENE|NOT ASKED)' "$out"/*.txt | cut -c1-200 || true
[ "$failed" -eq 0 ] || exit 1
echo "there-and-back: well: $said; $(cat "$out"/*.txt | grep -c '^ASK yes') yes, $(cat "$out"/*.txt | grep -c '^NOT ASKED' || true) not asked"
