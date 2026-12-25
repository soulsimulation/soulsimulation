#!/bin/bash
# TRIAL, never merged: how long people wait who carry things about, on main and with this branch, in turn on one machine.
# Run by the farm from the repository's root. CARRY: how many (100); BASE: main; ORDER: which in turn.
set -uo pipefail
O=/data/gene/n9; BASE=${BASE:-8c10f7fdfe}; export TRIAL_CARRY=${CARRY:-100}; ORDER=${ORDER:-main new new main}
export N9_COPIES=$O/work/copies.$$; W=$O/work/count-$$; mkdir -p "$O/work"; HERE=$PWD
git worktree add -q --detach "$W" "$BASE" || exit 9
trap 'git worktree remove --force "$W"' EXIT
T=v2/crates/worldd/tests/edit_served/busy_edits.rs
git show "$BASE:$T" > "$W/$T"; (cd "$W/v2" && python3 "$HERE/.github/trial/many.py") || exit 9
cp "$W/$T" "$HERE/$T"
bin() { # <folder> <target>: builds the test there, prints its path
  (cd "$1/v2" && CARGO_TARGET_DIR=$2 CARGO_BUILD_BUILD_DIR=$2 cargo test -p worldd --release --test edit_served --no-run 2>&1 | tee /dev/stderr | sed -n 's/.*Executable.*(\(.*\)).*/\1/p' | tail -1)
}
new=$(bin "$HERE" "$CARGO_TARGET_DIR"); main=$(bin "$W" "$O/target-main")
[ -x "$new" ] && [ -x "$main" ] || { echo "RED no program: $new $main"; exit 9; }
for x in "$new" "$main"; do echo "TRIAL program $(sha256sum "$x" | cut -c1-16) worldd $(sha256sum "$(dirname "$x")/../worldd" | cut -c1-16) $x"; done
[ "$(sha256sum < "$(dirname "$new")/../worldd")" != "$(sha256sum < "$(dirname "$main")/../worldd")" ] || { echo "RED one program twice"; exit 9; }
a=0
for arm in $ORDER; do
  case $arm in main) x=$main d=$W/v2/crates/worldd ;; *) x=$new d=$HERE/v2/crates/worldd ;; esac
  echo "TRIAL run $arm carry $TRIAL_CARRY $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"
  (cd "$d" && "$x" i10384_how_often --ignored --nocapture 2>&1) > "$O/work/count.$$.log"; r=$?
  grep -a "#10384\|^test \|panicked\|ground-whole\|stalled" "$O/work/count.$$.log" | cut -c1-600; [ $r = 0 ] || a=1
  echo "TRIAL ended $arm result $r"
done
echo "TRIAL count result $a"; [ $a = 0 ]
echo "TRIAL COPIES (acts, copy us, with the acts us, dropped us)"; sort -k2n "$N9_COPIES" | awk '{a[NR]=$2; n+=$1; if($3>m)m=$3; t+=$3; d+=$4} END{print NR, "copies for", n, "acts: copy median", a[int((NR+1)/2)], "us, 99 of 100", a[int(NR*0.99)], "us, longest", a[NR], "us; copy and acts mean", t/NR, "us, longest", m, "us; to the end of the drop mean", d/NR}'
