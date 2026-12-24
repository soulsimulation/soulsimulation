set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^test .*FAILED|test result|panicked|called|the part|left:|right:|one in the other|^error|^warning|^ +-->|problem|runs back|crates/|^[+-]" | tail -120 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
A=crates/worldd/src/answers.rs; S=crates/worldd/src/setdown.rs
red() { part "$1 (must fail)" cargo test -p worldd --locked --test acts -- same_moment --nocapture --test-threads=1; git checkout -q -- crates; }
part "format" cargo fmt --all --check
part "same moment" cargo test -p worldd --locked --test acts -- same_moment --nocapture --test-threads=1
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
echo "green so far: rc $rc"
part "set-downs" cargo test -p sim --locked --lib -- setdown
sed -i 's/&& crate::setdown::came(/\&\& again < self.set_down_again \&\& crate::setdown::came(/' $A; git diff --stat -- crates
red "written past the last plan, as before"
sed -i 's/Some(slot) => slot_point(tree, h, slot)?,/Some(_) => return None,/' $S; git diff --stat -- crates
red "slots not counted, as before"
sed -i 's/ && e4::meets(rules, tree, id, c.parent, &c.outline)//' $S; git diff --stat -- crates
red "any thing within 5 m, as before"
part "acts" cargo test -p worldd --locked --test acts
part "worldd lib" cargo test -p worldd --locked --lib
exit 0
