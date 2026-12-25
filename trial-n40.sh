# The formatting as a patch, lints, and the tests of the turn and of the way back.
cd v2; bad=0
step() { local n=$1; shift; echo "=== $n"; "$@"; local c=$?; echo "=== $n: exit $c"; [ $c = 0 ] || bad=1; }
cargo fmt --all; git diff > "$RUNNER_TEMP/kept/fmt.patch"; wc -l "$RUNNER_TEMP/kept/fmt.patch"
step names bash -c 'source <(sed -n "/^ENGINE_OWN=/,/^no_kind_names/p" tools/ci.sh | grep -v "^no_kind_names"); kind_names'
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
step clippy cargo clippy -q -p replica -p sim -p supervisor -p worldd -p archive -p ops --all-targets --locked -- -D warnings
step blocks cargo test -q -p replica --test blocks
step replica-lib cargo test -q -p replica --lib
step checkpoint cargo test -q -p sim --lib checkpoint
step supervisor cargo test -q -p supervisor --lib
step large_ground cargo test -q -p archive --test large_ground
step far_ground cargo test -q -p worldd --lib far_ground
step turned cargo test -p worldd --test edit_served i10197 -- --nocapture --test-threads=3
exit $bad
