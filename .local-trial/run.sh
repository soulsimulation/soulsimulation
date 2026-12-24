set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|called|the part|left:|right:|^error|^warning|^ +-->|problem|refus|crates/|^[+-]" | tail -90 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "sky, loose" cargo test -p worldd --locked --test heard_sky --test loose
part "acts" cargo test -p worldd --locked --test acts
part "worldd lib" cargo test -p worldd --locked --lib
part "Clippy" cargo clippy -p worldd --all-targets --locked -- -D warnings
sed -i 's/t\.due\.min(now), w/t.due, w/' crates/worldd/src/answers.rs
part "without the mend (must fail)" cargo test -p worldd --locked --test heard_sky -- i10251
echo "rc $rc"; exit 0
