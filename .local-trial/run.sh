set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|called|the part|left:|right:|^error|^warning|^ +-->|problem|refus|crates/|^[+-]" | tail -90 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }






cp crates/worldd/src/answers.rs /tmp/answers.rs
part "format" cargo fmt --all --check
part "acts" cargo test -p worldd --locked --test acts
part "seats" cargo test -p worldd --locked --test seat_tracks --test sit_by_kind --test ladder_holds --test seat_turns
part "worldd lib" cargo test -p worldd --locked --lib
part "Clippy" cargo clippy -p worldd --all-targets --locked -- -D warnings
sed -i '/^    fn try_own(/,/^    }/{/self.never_back/d}' crates/worldd/src/answers.rs
part "without the fix (must fail)" cargo test -p worldd --locked --test acts -- i10251
cp /tmp/answers.rs crates/worldd/src/answers.rs
echo "rc $rc"; exit 0
