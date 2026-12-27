export CARGO_TARGET_DIR=$PWD/v2/target; cd v2
set +e; rustup component add rustfmt clippy > /dev/null 2>&1; cargo fmt --all; git diff > /tmp/fmt.patch; echo "FMT-PATCH"; cat /tmp/fmt.patch; echo "FMT-END"
X=0; t() { cargo test --locked "$@" 2>&1 | grep -v "Compiling\|Download\|^$\|\.\.\. ok\|\.\.\. ignored\|^running 0\|0 passed; 0 failed\|^worldd:" | tail -90 || true; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo "RED $*"; }; }
t -p worldd --lib -- decks swing bodies needs --test-threads 3
t -p worldd --test edit_served -- i11383 i11442 --test-threads 2
echo "first $X"
cargo clippy --locked -p sim -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
t -p worldd --test acts -- door_swing held_after_restart other_side garden_gate chest act_while --test-threads 3
t -p sim -- --test-threads 3
echo "result $X"; exit $X
