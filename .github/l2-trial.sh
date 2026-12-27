export CARGO_TARGET_DIR=$PWD/v2/target; cd v2; H=$(git rev-parse HEAD~1)
X=0; t() { cargo test --locked "$@" 2>&1 | grep -v "Compiling\|Download\|^$\|\.\.\. ok\|\.\.\. ignored\|^running 0\|0 passed; 0 failed\|^worldd:" | tail -70 || true; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo "RED $*"; }; }
set +e; rustup component add rustfmt clippy > /dev/null 2>&1; cargo fmt; git diff > /tmp/fmt.patch; echo "FMT-PATCH"; cat /tmp/fmt.patch | head -300; echo "FMT-END"
t -p worldd --lib -- passing gateways --test-threads 3
echo "first $X"
cargo clippy --locked -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
t -p worldd --test acts -- door_swing held_after_restart other_side garden_gate --test-threads 3
t -p worldd --test edit_served -- i11383 --test-threads 3
t -p sim --lib -- links town forms --test-threads 3
t -p worldd --lib -- decks swing --test-threads 3
echo "result $X"; exit $X
