cd v2; set +e; rustup component add rustfmt clippy > /dev/null 2>&1; X=0; cargo fmt --all --check || { X=1; echo "RED fmt"; }
cargo clippy --locked -p sim -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
cargo test --locked -p worldd --lib -- passing gateways 2>&1 | tail -4; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED tests; }
echo "result $X"; exit $X
