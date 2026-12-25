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
less() { python3 - "$1" "$2" <<'P'
import sys
p='tools/archive/src/lib.rs';s=open(p).read();a,b=sys.argv[1:3]
assert s.count(a)==1,(s.count(a),a)
open(p,'w').write(s.replace(a,b))
P
}
back() { git checkout -q -- $lib; }
case $1 in
lints)
  cargo fmt --all; echo "FMT-DIFF-BEGIN"; git diff; echo "FMT-DIFF-END"
  rc=0; cargo clippy -p archive -p worldd --all-targets --locked -- -D warnings || rc=$?; say clippy $rc ;;
archive)
  rc=0; cargo test --locked -p archive --no-fail-fast || rc=$?; say "archive tests" $rc
  made_out; rc=0; cargo test --locked -p archive --test large_ground --no-fail-fast too_large || rc=$?; red "leaving out, archive" $rc; back
  read_out; rc=0; cargo test --locked -p archive --test large_ground --no-fail-fast too_large || rc=$?; red "telling apart, archive" $rc; back ;;
memory)
  T='cargo test --locked -p archive --test open_memory --no-fail-fast -- --nocapture'
  rc=0; time $T || rc=$?; say "memory tests" $rc
  less 'gathered += encoded_len(&delta);' ''; rc=0; $T || rc=$?; red "the rows' bytes, fork" $rc; back
  less 'let gathers = self.left_out != Some(start);' 'let gathers = true;'; rc=0; $T || rc=$?; red "gathering no more, fork" $rc; back
  less '&& self.left_out != Some(*start)
                {' '&& self.left_out != Some(i64::MIN) && *start > i64::MIN
                {'; rc=0; $T || rc=$?; red "gathering no more, own" $rc; back
  less '(open.view, open.rows) = (nothing, Vec::new());' 'drop(nothing);'; rc=0; $T || rc=$?; red "letting go, fork" $rc; back
  less 'open.2 = nothing;' 'drop(nothing);'; rc=0; $T || rc=$?; red "letting go, own" $rc; back
  less 'self.weigh(bytes.len())?;' 'let _ = bytes.len();'; rc=0; $T || rc=$?; red "weighing, own" $rc; back ;;
worldd)
  rc=0; cargo test --locked -p worldd --bins --no-fail-fast || rc=$?; say "worldd units" $rc
  read_out; rc=0; cargo test --locked -p worldd --bins too_large || rc=$?; red "telling apart, worldd" $rc
  made_out; rc=0; cargo test --locked -p worldd --bins a_minute_too_large_ends_no_archiver || rc=$?; red "both, worldd" $rc; back
  say_out; rc=0; cargo test --locked -p worldd --bins a_minute_too_large_ends_no_archiver || rc=$?; red "saying it, worldd" $rc ;;
esac
exit $bad
