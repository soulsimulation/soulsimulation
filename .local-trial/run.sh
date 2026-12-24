set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|does not start|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "replica" cargo test -p replica --locked
part "own, sim" cargo test -p sim --locked --lib -- i10471 ground edit carry
part "worldd's test files" cargo test -p worldd --locked --no-fail-fast $(ls crates/worldd/tests/*.rs | xargs -n1 basename | sed 's/\.rs$//' | grep -vx "edit_served\|acts" | sed 's/^/--test /')
( cd .. && (corepack enable; pnpm install --frozen-lockfile) >/dev/null 2>&1; echo "== entry check"; node --test --test-reporter=tap tools/entry/*.test.mjs > /tmp/entry.tap 2>&1; echo "entry rc $?"; grep -E "^# (tests|pass|fail)|^ *not ok|error:" /tmp/entry.tap | head -40 )
echo "green so far: rc $rc"
sed -i 's/DRAWN_LENGTHS.contains(&k) =>/k.is_empty() =>/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "a drawn shape of any size (must fail)" cargo test -p replica --locked --lib -- i10471_a_drawn
git checkout -q -- crates
echo "end rc $rc"
exit 0
