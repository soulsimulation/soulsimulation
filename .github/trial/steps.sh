say wasm-check cargo check -p replica --target wasm32-unknown-unknown --locked
say sim-driven cargo test -p sim --lib --locked --no-fail-fast -- courses::driven --nocapture
say clippy cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings
say replica cargo test -p replica --locked --no-fail-fast
say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses setdown slots links
say sim-courses cargo test -p sim --locked --no-fail-fast --test courses --test schedules --test balloon_trip --test punt_boarding
say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- course carrier steer
say worldd-balloon cargo test -p worldd --locked --no-fail-fast --test balloon_land --test stage_restart --test climb_restart
