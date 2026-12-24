case "$PART" in
checks)
  say check-sim cargo clippy -p replica -p sim --all-targets --locked -- -D warnings
  say check-worldd cargo clippy -p worldd --all-targets --locked -- -D warnings
  say worldd-lines cargo test -p worldd --locked --no-fail-fast --test edit_served -- lines:: --nocapture
  say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- lines:: owed_map
  say worldd-owed cargo test -p worldd --locked --no-fail-fast --test landing_stranger -- i9369
  say worldd-rides cargo test -p worldd --locked --no-fail-fast --test punts --test balloon_land --test stage_restart --test driven
  ;;
sim)
  say replica cargo test -p replica --locked --no-fail-fast
  say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses slots forms setdown ground
  say sim-rides cargo test -p sim --locked --no-fail-fast --test balloon_trip --test ground_followers --test punt_boarding --test courses --test schedules
  ;;
*)
  say "$PART" bash tools/ci.sh "$PART"
  ;;
esac
