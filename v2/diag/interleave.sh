#!/bin/bash
# Trial only, never merged: one served test on this branch and on main's worldd, run by run, under a made load.
# interleave.sh <out dir> <rounds> <busy loops>; run in v2/. Keeps every run's whole output; removes nothing.
set -u
out=$1 rounds=$2 busy=$3 here=$PWD
mkdir -p "$out"
main=$out/main-src; mkdir -p "$main"
git -C "$here/.." archive HEAD | tar -x -C "$main" || exit 1
(cd "$main" && patch -s -p1 < v2/diag/to-main.patch) || exit 1
bin() { (cd "$1" && CARGO_TARGET_DIR=$2 cargo test -p worldd --test landing_stranger --no-run 2>&1 | sed -n 's/.*Executable .*(\(.*\))/\1/p' | tail -1); }
F=$(bin "$here" "$here/target"); M=$(bin "$main/v2" "$out/target-main")
case $F in /*) ;; *) F=$here/$F ;; esac
[ -x "$F" ] && [ -x "$M" ] && [ "$F" != "$M" ] || { echo "no two binaries: $F | $M"; exit 1; }
sha256sum "$here/target/debug/worldd" "$out/target-main/debug/worldd"
pids=(); for _ in $(seq "$busy"); do (while :; do :; done) & pids+=($!); done
trap 'kill "${pids[@]}" 2>/dev/null' EXIT
one() { # side, dir, binary, round
  local log=$out/$1-$4.log t=$SECONDS r=ok
  (cd "$2/crates/worldd" && SERVED_ECHO=1 timeout 120 "$3" i9359_an_interrupted --nocapture --test-threads 1) > "$log" 2>&1 || r=FAIL
  echo "$4 $1 $r $((SECONDS - t)) s load $(cut -d' ' -f1 /proc/loadavg) $(grep -m1 'panicked at' "$log" | cut -c1-140) $(grep -m1 'DIAG source' "$log" | cut -c1-260)"
}
for i in $(seq "$rounds"); do
  if ((i % 2)); then one fix "$here" "$F" "$i"; one main "$main/v2" "$M" "$i"
  else one main "$main/v2" "$M" "$i"; one fix "$here" "$F" "$i"; fi
done
