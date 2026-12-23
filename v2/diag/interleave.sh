#!/bin/bash
# Trial only, never merged: one served test on this branch and on main's worldd, run by run, under a made load.
# interleave.sh <out dir> <rounds> <busy loops>; run in v2/. Keeps every run's whole output; removes nothing.
set -u
out=$1 rounds=$2 busy=$3 here=$PWD
mkdir -p "$out"
main=$out/main-src; mkdir -p "$main"
git -C "$here/.." archive HEAD | tar -x -C "$main" || exit 1
(cd "$main" && patch -s -p1 < v2/diag/to-main.patch) || exit 1
bin() { (cd "$1" && CARGO_BUILD_BUILD_DIR=$2 CARGO_TARGET_DIR=$2 cargo test -p worldd --test landing_stranger --no-run 2>&1 | sed -n 's/.*Executable .*(\(.*\))/\1/p' | tail -1); }
F=$(bin "$here" "$here/target"); M=$(bin "$main/v2" "$out/target-main")
case $F in /*) ;; *) F=$here/$F ;; esac
[ -x "$F" ] && [ -x "$M" ] && [ "$F" != "$M" ] || { echo "no two binaries: $F | $M"; exit 1; }
sha256sum "$here/target/debug/worldd" "$out/target-main/debug/worldd"
pids=(); for _ in $(seq "$busy"); do (while :; do :; done) & pids+=($!); done
trap 'kill "${pids[@]}" 2>/dev/null' EXIT
one() { # side, dir, binary, round, test, OLD_READ
  local log=$out/$1-$5${6:+-old}-$4.log t=$SECONDS r=ok
  (cd "$2/crates/worldd" && OLD_READ=${6:-} SERVED_ECHO=1 timeout 120 "$3" "$5" --nocapture --test-threads 1) > "$log" 2>&1 || r=FAIL
  echo "$4 $1 ${5:0:14}${6:+ old} $r $((SECONDS - t)) s load $(cut -d' ' -f1 /proc/loadavg) $(grep -m1 'panicked at' "$log" | cut -c1-140) $(grep -m1 'DIAG source' "$log" | cut -c1-260)"
}
A=i9359_an_interrupted B=i9369_a_load_taken_up_again
for i in $(seq "$rounds"); do
  if ((i % 2)); then one fix "$here" "$F" "$i" $A; one main "$main/v2" "$M" "$i" $A
  else one main "$main/v2" "$M" "$i" $A; one fix "$here" "$F" "$i" $A; fi
done
for i in $(seq "$rounds"); do
  # main's own reading of this one (at once), then this branch's (waits), on main's code; and this branch.
  one main "$main/v2" "$M" "$i" $B 1; one main "$main/v2" "$M" "$i" $B; one fix "$here" "$F" "$i" $B
done
