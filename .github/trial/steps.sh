say sim-lines cargo test -p sim --lib --locked --no-fail-fast -- courses::lines --nocapture
say sim-courses-lib cargo test -p sim --lib --locked --no-fail-fast -- courses
say clippy-sim cargo clippy -p sim --all-targets --locked -- -D warnings
