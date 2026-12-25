#!/usr/bin/env bash
# One part of the trial. A green arm ends 0; an arm with a piece of the change taken out has to fail.
set -uo pipefail
cd v2; bad=0
rustup toolchain install "$(sed -n 's/^channel *= *"\(.*\)"$/\1/p' rust-toolchain.toml)" --profile minimal --component rustfmt --component clippy --no-self-update
say() { echo "RESULT $1: $2"; [ "$2" = 0 ] || bad=1; }
red() { echo "RESULT without $1: $2 (must not be 0)"; [ "$2" != 0 ] || bad=1; }
T="cargo test --locked -p archive --test large_ground dug"; L="cargo test --locked -p replica --test history_timeline a_large_ground"
case $1 in
lints)
  cargo fmt --all; echo "FMT-DIFF-BEGIN"; git diff; echo "FMT-DIFF-END"
  rc=0; cargo clippy -p replica -p archive -p worldd --all-targets --locked -- -D warnings || rc=$?; say clippy $rc ;;
tests)
  rc=0; cargo test --locked -p replica --no-fail-fast || rc=$?; say "replica tests" $rc
  rc=0; time cargo test --locked -p archive --no-fail-fast || rc=$?; say "archive tests" $rc ;;
red)
  p=crates/replica/src/stream/public.rs; t=crates/replica/src/history/timeline.rs
  sed -i 's/was.filter(|w| k == 2 \&\& now/was.filter(|w| k == 99 \&\& now/' $p; git diff --stat; rc=0; $T || rc=$?; red "the writer's half, archive" $rc; rc=0; $L || rc=$?; red "the writer's half, timeline" $rc; git checkout -q -- $p
  sed -i 's/delta.get(&FIELD_ROWS)/delta.get(\&(FIELD_ROWS + 89))/' $t; git diff --stat; rc=0; $L || rc=$?; red "the timeline's half" $rc; git checkout -q -- $t ;;
esac
exit $bad
