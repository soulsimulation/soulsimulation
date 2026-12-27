cd v2; set +e; rustup component add rustfmt clippy > /dev/null 2>&1; X=0; cargo fmt --all --check > /dev/null 2>&1 || { X=1; echo "RED fmt"; cargo fmt --all; echo FMT-PATCH; git diff -- crates; echo FMT-END; }
cargo clippy --locked -p replica -p sim -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -80; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
cargo test --locked -p replica --lib -- who_may 2>&1 | tail -3
cargo test --locked -p worldd --lib -- decks passing needs swing 2>&1 | grep -v "^test .* ok$" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED tests; }
cargo test --locked -p sim --lib -- forms 2>&1 | grep -v "^test .* ok$" | tail -20; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED sim; }
cargo test --locked -p worldd --test edit_served -- i11383 i11442 i11537 i11541 2>&1 | grep -v "^warning" | tail -70 | cut -c1-700; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED served; }
cargo test --locked -p worldd --test acts 2>&1 | grep -v "^test .* ok$" | tail -20; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED acts; }
echo "result $X"; exit $X
