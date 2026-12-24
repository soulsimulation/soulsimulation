#!/usr/bin/env bash
# TRIAL, never merged (#9252): the pull request's own tree with main 7e35a77800 in it. Every step runs; any red step ends
# the run red, and the last lines name it.
set -uo pipefail
mkdir -p out; bad=()
run() { # name, command...
  local n=$1 rc=0; shift; date +"== $n %T"; "$@" >"out/$n.txt" 2>&1 || rc=$?
  grep -aE '^test result|\.\.\. FAILED|panicked at|^error|^warning: unused|hundred seeds:|#9252 off|taken by .*fitted' "out/$n.txt" | cut -c1-220 | sort | uniq -c | sort -rn | head -25
  if [ $rc != 0 ]; then bad+=("$n"); tail -30 "out/$n.txt" | cut -c1-300; fi
}
export CARGO_TERM_COLOR=never
run format cargo fmt --all --check
run lints cargo clippy -p skills -p sim -p worldd --all-targets --locked -- -D warnings
run skills cargo test -p skills --locked --no-fail-fast
run sim cargo test -p sim --locked --no-fail-fast
run corner cargo test -p worldd --locked --test acts round_a_holder -- --nocapture
run acts cargo test -p worldd --locked --test acts --no-fail-fast
run landing cargo test -p worldd --locked --test landing_stranger --no-fail-fast
run engine cargo test -p worldd --locked --lib engine::
run bay env SERVED_ECHO=1 cargo test -p worldd --locked --test edit_served -- --ignored --nocapture --test-threads=1 variant_1_the_joins
grep -a 'join order: tick' out/bay.txt | tail -1
run stair cargo test -p sim --release --locked --test turns -- --ignored --exact i9251_a_hundred_seeds_of_the_stair --nocapture
date +"== end %T"
if [ ${#bad[@]} = 0 ]; then echo "VERDICT all green"; else echo "VERDICT red: ${bad[*]}"; exit 1; fi
