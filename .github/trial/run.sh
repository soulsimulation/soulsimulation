#!/bin/bash
# TRIAL, never merged: release 0.197 and the 0.198 prepared, in turn on ONE machine, by the mended count.
set -u
grep -m1 "model name" /proc/cpuinfo; nproc
R=9dacf0f4d6d1089f28a3353cbaa8642e0d33f4ac
git cat-file -e 'v0.197^{commit}' || git fetch -q origin tag v0.197 || exit 9
O=$(git rev-parse 'v0.197^{commit}'); echo "TRIAL 197 is $O, 198 is $R"
C=/tmp/busy_edits.rs; cp v2/crates/worldd/tests/edit_served/busy_edits.rs $C
python3 - <<'PZ' || exit 9
p='/tmp/busy_edits.rs'; s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r('for _ in 0..50 {','for _ in 0..20 {')
r('std::thread::sleep(Duration::from_secs(30));','std::thread::sleep(Duration::from_secs(60));')
# How many were done at the first asking.
r("    let mut words: BTreeMap<(&str, &str), &str> = BTreeMap::new();\n","    let mut words: BTreeMap<(&str, &str), &str> = BTreeMap::new();\n    let mut first: BTreeMap<&str, usize> = BTreeMap::new();\n")
r("        if a.said == \"done\" {\n            took.push(a.took);\n","        if a.said == \"done\" {\n            *first.entry(a.what).or_default() += usize::from(a.no.is_empty());\n            took.push(a.took);\n")
r('refused on the way {no:?}"\n        );','refused on the way {no:?}; at the first asking {}",\n            first.get(what).copied().unwrap_or(0)\n        );')
open(p,'w').write(s)
PZ
for w in "$O 197" "$R 198"; do set -- $w; git worktree add -q /tmp/$2 "$1" || exit 9; cp $C /tmp/$2/v2/crates/worldd/tests/edit_served/busy_edits.rs; done
python3 - <<'PZ' || exit 9
for n in ('197','198'):
    P=f'/tmp/{n}/v2/crates/worldd/tests/edit_served.rs'; s=open(P).read()
    A='#[path = "edit_served/carry_blocked.rs"]\nmod carry_blocked;'
    assert s.count(A)==1 and 'edit_served/busy_edits.rs' not in s
    open(P,'w').write(s.replace(A,'#[path = "edit_served/busy_edits.rs"]\nmod busy_edits;\n'+A))
PZ
T="cargo test -p worldd --release --test edit_served"
for n in 197 198; do (cd /tmp/$n/v2 && git diff --stat && $T --no-run) || exit 9; done
a=0
one() { # <release> <n>
  echo "TRIAL run $1.$2 $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg) engine $(git -C /tmp/$1 rev-parse HEAD) changed in src: $(git -C /tmp/$1 status --porcelain -- v2/crates/worldd/src v2/crates/sim v2/crates/replica content | wc -l)"
  (cd /tmp/$1/v2 && $T -- i10384_how_often --ignored --nocapture 2>&1) | grep -a "#10384\|^test \|panicked\|^error"; [ ${PIPESTATUS[0]} = 0 ] || a=1
  echo "TRIAL ended $1.$2 $(date -u +%T) result $a"
}
one 197 1
one 198 1
one 198 2
one 197 2
echo "TRIAL $PART result $a"; [ $a = 0 ]
