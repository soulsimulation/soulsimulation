set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE -A2 "^test .*FAILED|test result|panicked|called|left:|right:|stopped|does not start|no kind here|numbers;|were laid|attempt to|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|= help|crates/|^[+-]" | tail -200 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "lines" cargo test -p sim --locked --lib -- courses
part "limits, with the limits" cargo test -p worldd --locked --test acts -- entry_limits --nocapture
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
part "replica" cargo test -p replica --locked
part "sim" cargo test -p sim --locked --lib -- edit forms timed
part "set down and carry" cargo test -p sim --locked --lib -- setdown carry slots
part "acts" cargo test -p worldd --locked --lib -- acts::
part "links" cargo test -p worldd --locked --lib -- membership
part "served definitions" cargo test -p worldd --locked --test edit_served -- defin creator kind
( cd .. && (corepack enable; pnpm install --frozen-lockfile) >/dev/null 2>&1; echo "== entry check"; node --test --test-reporter=tap tools/entry/*.test.mjs > /tmp/entry.tap 2>&1; echo "entry rc $?"; grep -E "^# (tests|pass|fail)|^ *not ok|error:" /tmp/entry.tap | head -40 )
echo "green so far: rc $rc"
sed -i 's/^pub const LENGTH_MOST_MM: i128 = .*/pub const LENGTH_MOST_MM: i128 = NUMBER_MOST;/; s/^pub const OWN_LENGTH_MOST_MM: i128 = .*/pub const OWN_LENGTH_MOST_MM: i128 = NUMBER_MOST;/; s/^pub const SPEED_MOST_MM_S: i128 = .*/pub const SPEED_MOST_MM_S: i128 = NUMBER_MOST;/; s/^pub const TIME_MOST_US: i128 = .*/pub const TIME_MOST_US: i128 = NUMBER_MOST;/; s/^const DAY_S: i128 = .*/const DAY_S: i128 = NUMBER_MOST;/; s/DAY_S \* 1_000_000/DAY_S/; s/DAY_S \* 1_000,/DAY_S,/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "lines without the limits (must fail)" cargo test -p sim --locked --lib -- every_number_of_a_line
part "kinds without the limits (must fail)" cargo test -p worldd --locked --test acts -- entry_limits --nocapture
git checkout -q -- crates
sed -i 's/^    within_most(&mut entry);$/    let _ = \&mut entry;/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "an old one read as it is (must fail)" cargo test -p replica --locked --lib -- a_records_kind a_new_definitions a_things_own
git checkout -q -- crates
sed -i 's/^const NUMBERED: \[&str; 2\] = .*/const NUMBERED: [\&str; 2] = ["", ""];/' crates/replica/src/kinds/defined.rs; git diff --stat -- crates
part "numbers read as amounts (must fail)" cargo test -p replica --locked --lib -- a_stored_records_fields
git checkout -q -- crates
echo "end rc $rc"
exit 0
