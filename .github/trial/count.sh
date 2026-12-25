#!/bin/bash
# TRIAL, never merged: how long people wait who carry things about, on main and with this branch, in turn on one machine.
# Run by the farm from the repository's root. CARRY: how many (100); BASE: main; ORDER: which in turn.
set -uo pipefail
O=/data/gene/n9; BASE=${BASE:-8c10f7fdfe}; export TRIAL_CARRY=${CARRY:-100}; ORDER=${ORDER:-main new new main}
W=$O/work/count-$$; mkdir -p "$O/work"; HERE=$PWD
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
  grep -a "TRIAL COPY" "$O/work/count.$$.log" | awk '{n++; c=$0; sub(/.*copy /,"",c); sub(/ us.*/,"",c); a=$0; sub(/.*acts /,"",a); sub(/ us.*/,"",a); C+=c; A+=a; if(c+0>cm)cm=c+0; if(a+0>am)am=a+0} END{if(n)print "TRIAL COPIES", n, "mean copy", C/n, "us, longest", cm, "us; with the acts mean", A/n, "us, longest", am, "us"}'; grep -a "TRIAL COPY" "$O/work/count.$$.log" | head -3; grep -a "#10384\|^test \|panicked\|ground-whole\|stalled" "$O/work/count.$$.log" | cut -c1-600; [ $r = 0 ] || a=1
  echo "TRIAL ended $arm result $r"
done
echo "TRIAL count result $a"; [ $a = 0 ]
