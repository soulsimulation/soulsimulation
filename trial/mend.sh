#!/bin/bash
# TRIAL, never merged. mend.sh <core|unit|unit-old|yaws|yaws-old|ride> (#4932)
set -u
arm=$1; bad=0
old() {
  git show 884d435364bbb52922b321c2c6ce374cd61e2aac:v2/crates/sim/src/courses/driven/seek.rs > v2/crates/sim/src/courses/driven/seek.rs || exit 1
  python3 - <<'PY'
p='v2/crates/sim/src/courses/driven/seek.rs'; s=open(p).read()
a='    fn none(&self, near: Option<Xz>) -> Found {\n'
assert s.count(a)==1
open(p,'w').write(s.replace(a,'    #[cfg(test)]\n    pub(super) fn asked(&self) -> usize {\n        self.asked\n    }\n\n'+a))
PY
}
case "$arm" in *-old) old;; esac
case "$arm" in
  unit*) cat trial/probe_unit.rs >> v2/crates/sim/src/courses/driven/tests.rs;;
  yaws*) cat trial/probe_served.rs >> v2/crates/worldd/tests/driven.rs;;
esac
cd v2 || exit 1
run() { echo "=== $*"; "$@" > /tmp/u.log 2>&1; local c=$?; [ $c = 0 ] || bad=1; echo "=== exit $c"; grep -aE "^error|^warning: unused|^test result|FAILED|failed|panicked at" -A12 /tmp/u.log | cut -c1-500 | tail -120; }
case "$arm" in
  core)
    cargo fmt --all --check > /tmp/f.log 2>&1 && echo "fmt ok" || { bad=1; head -40 /tmp/f.log; }
    eval "$(sed -n '/^ENGINE_OWN=/,/^}/p; /^kind_names() {/,/^}/p' tools/ci.sh)"
    kind_names && echo "names ok" || bad=1
    node tools/arch/check.mjs > /tmp/a.log 2>&1 && echo "arch ok" || { tail -20 /tmp/a.log; bad=1; }
    run cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings
    run cargo test -p sim --lib --locked --no-fail-fast
    run cargo test -p worldd --lib --locked --no-fail-fast -- driven carrier ;;
  unit*)
    cargo test --release -p sim --lib --locked --no-fail-fast -- driven::tests::it_drives_on driven::tests::n30_counts --nocapture > /tmp/u.log 2>&1; c=$?
    echo "=== $arm exit $c"; grep -aE "^error" -A12 /tmp/u.log | head -60
    grep -aE "N30P|^driven: |^test |panicked at" -A1 /tmp/u.log | grep -v "^--$" | cut -c1-420 | awk '!s[$0]++' | head -420
    [ "$arm" = unit ] && bad=$c ;;
  yaws*)
    cargo test -p worldd --test driven --locked -- --nocapture n30_yaws > /tmp/u.log 2>&1; c=$?
    echo "=== $arm exit $c"; grep -aE "^error" -A12 /tmp/u.log | head -60
    grep -aoE "N30Y .*" /tmp/u.log | sort -t' ' -k3 -n | cut -c1-330; bad=$c ;;
  ride)
    cargo test -p worldd --test driven --locked --no-fail-fast -- --nocapture --test-threads=5 > /tmp/u.log 2>&1; bad=$?
    echo "=== ride exit $bad"; grep -aE "^error|^test .*\.\.\.|^test result|panicked at" -A2 /tmp/u.log | grep -v "^--$" | cut -c1-400 | tail -90 ;;
esac
exit $bad
