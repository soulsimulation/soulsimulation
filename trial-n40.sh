# The formatting as a patch, the supervisor's tests, the tool built, and the served tests of the turn.
cd v2; bad=0
step() { local n=$1; shift; echo "=== $n"; "$@"; local c=$?; echo "=== $n: exit $c"; [ $c = 0 ] || bad=1; }
cargo fmt --all; git diff > "$RUNNER_TEMP/kept/fmt.patch"; wc -l "$RUNNER_TEMP/kept/fmt.patch"; git checkout -q -- .
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
step blocks cargo test -p replica --test blocks
step supervisor cargo test -p supervisor --lib
step ops cargo build -p ops --bins
step served cargo test -p worldd --test edit_served i10197 -- --nocapture --test-threads=2
exit $bad
