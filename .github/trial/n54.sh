#!/usr/bin/env bash
# One part of the trial. A green arm ends 0; an arm with a piece of the mend taken out has to fail.
set -uo pipefail
cd v2; bad=0
channel=$(sed -n 's/^channel *= *"\(.*\)"$/\1/p' rust-toolchain.toml)
rustup toolchain install "$channel" --profile minimal --component rustfmt --component clippy --no-self-update
say() { echo "RESULT $1: $2"; [ "$2" = 0 ] || bad=1; }
red() { echo "RESULT without $1: $2 (must not be 0)"; [ "$2" != 0 ] || bad=1; }
lib=tools/archive/src/lib.rs
made_out() { sed -i 's/if self.weight <= BUNDLE_MOST {/if self.weight < usize::MAX {/' $lib; git diff --stat -- $lib; }
say_out() { sed -i 's/for start in a.left_out() {/for start in a.left_out().into_iter().skip(9) {/' crates/worldd/src/serve.rs; git diff --stat; }
read_out() { sed -i 's/if fault == TINFLStatus::HasMoreOutput \&\& /if fault == TINFLStatus::BadParam \&\& /' $lib; git diff --stat -- $lib; }
back() { git checkout -q -- $lib; }
case $1 in
lints)
  cargo fmt --all; echo "FMT-DIFF-BEGIN"; git diff; echo "FMT-DIFF-END"
  rc=0; cargo clippy -p archive -p worldd --all-targets --locked -- -D warnings || rc=$?; say clippy $rc ;;
archive)
  rc=0; cargo test --locked -p archive --no-fail-fast || rc=$?; say "archive tests" $rc
  made_out; rc=0; cargo test --locked -p archive --test large_ground --no-fail-fast too_large || rc=$?; red "leaving out, archive" $rc; back
  read_out; rc=0; cargo test --locked -p archive --test large_ground --no-fail-fast too_large || rc=$?; red "telling apart, archive" $rc; back ;;
worldd)
  rc=0; cargo test --locked -p worldd --bins --no-fail-fast || rc=$?; say "worldd units" $rc
  read_out; rc=0; cargo test --locked -p worldd --bins too_large || rc=$?; red "telling apart, worldd" $rc
  made_out; rc=0; cargo test --locked -p worldd --bins a_minute_too_large_ends_no_archiver || rc=$?; red "both, worldd" $rc; back
  say_out; rc=0; cargo test --locked -p worldd --bins a_minute_too_large_ends_no_archiver || rc=$?; red "saying it, worldd" $rc ;;
esac
exit $bad
