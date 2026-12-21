# Measuring only (#9186), never merged: one tick's time with a build's crew waiting and not, by function.
set -u
R=$PWD; mkdir -p .local/t; cd v2
v() { # a label, the test
  echo "== $1 $2, load $(cut -d' ' -f1-3 /proc/loadavg)"; s=$(date +%s)
  TICK_TRACE=$R/.local/t/$1 cargo test -p worldd --locked --release --test edit_served -- --include-ignored --nocapture --test-threads 1 $2 2>&1 | grep -a "^| \|LEAVES\|^test \|panicked\|^error\|^  *-->\| waits \"" | cut -c1-420 | tail -40
  echo "real $(($(date +%s)-s)) s"; python3 $R/tools/measure-9186/sum.py $R/.local/t/$1
}
case $1 in
  v5) v v5 variant_5_every_piece;;
  v1) v v1 variant_1_the_joins;;
  body) v body a_body_that_stays_in_the_way_is_waited_for; v body2 a_body_standing_where_the_part_goes_is_named;;
  passed) v passed a_build_stopped_for_good_sets_its_part_down; v others a_build_fills_every_other_place;;
esac
