case "$1" in
stops)
  say "stopped anywhere" cargo test --release -p sim --lib driven::tests::stopped_anywhere -- --ignored --nocapture
  ;;
esac
