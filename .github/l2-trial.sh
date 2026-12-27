R=$PWD; export CARGO_TARGET_DIR=$PWD/v2/target; mkdir -p .local/import-eden; node v2/tools/import-eden/export/export.ts --out $R/.local/import-eden/eden-2026.facts.json --map content/worlds/eden/map.json 2>&1 | tail -2; export EDEN_FACTS=$R/.local/import-eden/eden-2026.facts.json
cd v2; set +e; rustup component add rustfmt clippy > /dev/null 2>&1; cargo fmt --all; git diff > /tmp/fmt.patch; echo "FMT-PATCH"; cat /tmp/fmt.patch; echo "FMT-END"
cargo check --locked -p sim -p worldd --all-targets 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -150; r=${PIPESTATUS[0]}; echo "check $r"; [ $r = 0 ] || exit 1
X=0; t() { cargo test --locked "$@" 2>&1 | grep -v "Compiling\|Download\|^$\|\.\.\. ok\|\.\.\. ignored\|^running 0\|0 passed; 0 failed\|^worldd:" | tail -90 || true; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo "RED $*"; }; }
t -p worldd --lib -- passing gateways needs swing --test-threads 3
t -p worldd --test edit_served -- i11383 --test-threads 2
t -p worldd --test eden -- --ignored c25_ --test-threads 2 --nocapture | grep -v "stand point\|in progress"
t -p worldd --test acts -- door_swing held_after_restart other_side garden_gate chest act_while --test-threads 3
echo "first $X"
cargo clippy --locked -p sim -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
t -p sim --lib -- forms --test-threads 3
echo "result $X"; exit $X
