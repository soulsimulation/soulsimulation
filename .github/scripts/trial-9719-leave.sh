#!/usr/bin/env bash
# TRIAL, never merged (#9719): one who leaves the world waits for no look between the rings. L2OLD=1 is the head before.
set -uo pipefail
mkdir -p out; export OUT=$PWD/out
bin() { grep "/$1-" "$OUT/bins" | head -1; }
export -f bin
if [ "$1" = build ]; then
  cargo test --locked --no-run -p worldd --lib --test edit_served --test landing_stranger 2>&1 | tee out/build.log | grep -E '^(error|warning)|^ +-->'
  sed -n 's#.*Executable.*(\(target/[^)]*\)).*#\1#p' out/build.log >out/bins; cat out/bins
  [ "$(wc -l <out/bins)" = 3 ] || { echo "not built"; exit 1; }
  exit 0
fi
one() { # side, binary, test, tag
  local f="$OUT/$1-$4.log" s=$SECONDS e=ok old=()
  [ "$1" = old ] && old=(L2OLD=1)
  (cd crates/worldd && env SERVED_ECHO=1 "${old[@]}" timeout 400 "../../$(bin "$2")" --exact "$3" --nocapture) >"$f" 2>&1 || e=FAILED
  grep -aq '^test result: .* 1 passed\|^test result: FAILED. 0 passed; 1 failed' "$f" || e=BROKEN
  echo "RESULT $1 $4: $e $((SECONDS - s))s; $(grep -a 'panicked at' -A3 "$f" | cut -c1-240 | tr '\n' ' ')"
}
export -f one
bad=0
if [ "$1" = first ]; then
  U=engine::lowering::tests::i9719_one_who_leaves_the_world_waits_for_no_look_between_the_rings
  I=teardown::i9357_last_retirement_during_unchecked_unseat
  { echo "new worldd $U unit-1"; echo "old worldd $U unit-1"
    for i in $(seq 10); do echo "new edit_served $I i9357-$i"; done
    for i in 1 2 3; do echo "old edit_served $I i9357-$i"; done; } >out/list
  xargs -P 3 -L 1 bash -c 'one "$@"' _ <out/list | tee out/results
  want() { local ok all; ok=$(grep -c "^RESULT $1 $2-[0-9]*: ok " out/results); all=$(grep -c "^RESULT $1 $2-" out/results)
    if [ "$ok/$all" = "$3" ]; then echo "WANT $1 $2: $ok of $all, as it must"; else echo "WANT $1 $2: $ok of $all, NOT $3"; bad=1; fi; }
  want new unit 1/1; want old unit 0/1; want new i9357 10/10; want old i9357 0/3
  if grep ': BROKEN ' out/results; then echo "a run that was no run"; bad=1; fi
  exit $bad
fi
set_of() { # binary, least passed, arguments
  local b=$1 least=$2 e=0 n; shift 2
  (cd crates/worldd && timeout 1200 "../../$(bin "$b")" "$@") >"out/set-$b-${1//:/}.log" 2>&1 || e=$?
  n=$(sed -n 's/^test result: .* \([0-9]*\) passed.*/\1/p' "out/set-$b-${1//:/}.log" | tail -1)
  if [ "$e" = 0 ] && [ "${n:-0}" -ge "$least" ]; then echo "SET $b $1: $n passed"; else echo "SET $b $1: NOT GOOD, exit $e, ${n:-0} passed, at least $least wanted"; bad=1; fi
  grep -aE '^test .*FAILED|panicked at' "out/set-$b-${1//:/}.log" | cut -c1-240 | head -20
}
set_of worldd 195 engine::
set_of edit_served 5 lowering_retirement --test-threads 3
set_of edit_served 5 teardown:: --test-threads 3
set_of landing_stranger 64 "" --test-threads 5 --skip l2_
exit $bad
