# The served tests of the turn, and the formatting.
cd v2; bad=0
step() { local n=$1; shift; echo "=== $n"; "$@"; local c=$?; echo "=== $n: exit $c"; [ $c = 0 ] || bad=1; }
step fmt cargo fmt --all --check
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
export RUST_BACKTRACE=1
step served cargo test -p worldd --test edit_served i10197 -- --nocapture --test-threads=3
exit $bad
