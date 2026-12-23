set -uo pipefail
rc=0
node tools/entry/check.mjs | tail -1 | tee /tmp/entry.log; grep -q '"ok":true' /tmp/entry.log || rc=1
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -E "^test .*FAILED|^test .*(lockers|chest)|test result|panicked|left:|right:|^error|^warning|^ +-->|^named:.*eden:(put_in|take_out|look_in|unlock)|^    [a-z_0-9:]+$" | tail -80 | cut -c1-400; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p worldd --all-targets --locked -- -D warnings
part "in and out" cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=2 named_things
part "the keepers" cargo test -p worldd --locked --test acts -- chest_keeper
part "form rules in Rust" cargo test -p replica --locked --test rules
date -u +%T
exit $rc
