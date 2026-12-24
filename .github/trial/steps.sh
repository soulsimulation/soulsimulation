case "$PART" in
checks)
  say check-sim cargo clippy -p replica -p sim --all-targets --locked -- -D warnings
  say check-worldd cargo clippy -p worldd --all-targets --locked -- -D warnings
  say worldd-lines cargo test -p worldd --locked --no-fail-fast --test edit_served -- lines:: --nocapture
  say worldd-rides cargo test -p worldd --locked --no-fail-fast --test punts --test balloon_land --test stage_restart --test driven
  ;;
puts)
  # The tests that serve a world twice, ten times over: whether what they wait for is there each time.
  for i in 1 2 3 4 5 6 7 8 9 10; do
    say "puts-$i" cargo test -p worldd --locked --no-fail-fast --test edit_served -- i10182_nothing_is_put i4932_nothing_is_put i4932_who_is_private --nocapture
  done
  ;;
eden)
  export EDEN_FACTS="$RUNNER_TEMP/eden.facts.json" TRIAL_OUT="$RUNNER_TEMP/copy.txt" TMPDIR=/dev/shm
  say eden cargo test --release -p worldd --locked --test edit_served -- --ignored --exact slow_edit::i5216_the_27_nov_edit_on_eden_by_stage --nocapture
  cat "$TRIAL_OUT"
  ;;
measure)
  say measure cargo test --release -p worldd --locked --no-fail-fast --test edit_served -- --ignored i10182_measures --nocapture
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
