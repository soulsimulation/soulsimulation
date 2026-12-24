say check-sim cargo clippy -p replica -p sim --all-targets --locked -- -D warnings
say check-worldd cargo clippy -p worldd --all-targets --locked -- -D warnings
say replica-schedule cargo test -p replica --lib --locked --no-fail-fast -- schedule fields
say sim-lines cargo test -p sim --lib --locked --no-fail-fast -- courses --nocapture
say sim-slots cargo test -p sim --lib --locked --no-fail-fast -- slots forms
say sim-rides cargo test -p sim --locked --no-fail-fast --test balloon_trip --test ground_followers --test punt_boarding
say worldd-rides cargo test -p worldd --locked --no-fail-fast --test punts --test balloon_land --test stage_restart
say worldd-lines cargo test -p worldd --locked --no-fail-fast --test edit_served -- lines:: --nocapture
