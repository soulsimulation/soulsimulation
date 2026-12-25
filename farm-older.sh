# On the farm, in a checkout of the trial commit: worlds made by older builds, turned by this one with the real `deploy`.
# usage: farm-older.sh "<older commits>" "<tests>"
set -uo pipefail
olds=$1 tests=$2
new=$PWD; lane=$(cd .. && pwd -P); keep=$lane/older; out=$lane/w/$$; kept=$lane/kept/$$
mkdir -p "$keep" "$out/bin" "$kept"; echo "KEPT $kept OUT $out"
export CARGO_INCREMENTAL=0 BRAIN_MODE=fake
mine=$CARGO_TARGET_DIR
for o in $olds; do
  src=$keep/src-$o
  [ -d "$src/content/kinds" ] || { mkdir -p "$src" && git archive "$o" | tar -x -C "$src" || exit 1; }
  if [ ! -x "$keep/worldd-$o" ]; then
    (cd "$src/v2" && CARGO_TARGET_DIR=$keep/target-$o CARGO_BUILD_BUILD_DIR=$keep/target-$o cargo build --release --locked -p worldd --bin worldd 2>&1 | tail -3) || exit 1
    cp "$keep/target-$o/release/worldd" "$keep/worldd-$o" || exit 1
    rm -rf "$keep/target-$o"
  fi
done
cd "$new/v2"
for b in "worldd worldd" "supervisor supervisor" "ops deploy"; do set -- $b; cargo build --release --locked -p "$1" --bin "$2" 2>&1 | tail -3 || exit 1; cp "$mine/release/$2" "$out/bin/" || exit 1; done
echo "new $(git rev-parse HEAD)"; sha256sum "$keep"/worldd-* "$out/bin/"*
cargo test --release --locked -p worldd --test turned_there --no-run 2>&1 | tee "$kept/build.txt" | tail -30
exe=$(sed -n 's/.*Executable .*(\(.*turned_there-[0-9a-f]*\)).*/\1/p' "$kept/build.txt" | tail -1)
[ -x "$exe" ] || { echo "no test program"; exit 1; }
one() { # <older commit>: its tests one after the other
  local o=$1 bad=0 t
  export THERE_OLD=$keep/worldd-$o THERE_NEW=$out/bin/worldd THERE_BIN=$out/bin THERE_OUT=$out/${o:0:5} THERE_CUTTER=$keep/worldd-$o
  export THERE_OLD_KINDS=$keep/src-$o/content/kinds THERE_NEW_KINDS=$new/content/kinds
  mkdir -p "$THERE_OUT"; cd "$new/v2/crates/worldd"
  for t in $tests; do
    timeout "${WITHIN:-3000}" "$exe" --ignored --nocapture --exact "$t" > "$kept/${o:0:5}-$t.txt" 2>&1; echo "EXIT ${o:0:5} $t = $?"
    grep -q '^test result: ok. 1 passed' "$kept/${o:0:5}-$t.txt" || bad=1
  done
  return $bad
}
failed=0; pids=()
for o in $olds; do one "$o" & pids+=($!); done
for p in "${pids[@]}"; do wait "$p" || failed=1; done
for f in "$out"/*/*/unit/log; do d=$(dirname "$(dirname "$f")"); cp "$f" "$kept/$(basename "$(dirname "$d")")-$(basename "$d")-unit.log"; done
for f in "$kept"/*-a_*.txt; do echo "--- $(basename "$f")"; grep -E '^(ASK|SEEN|SCENE|NOT ASKED|test result|thread|failed)|panicked' "$f" | cut -c1-700; done
exit $failed
