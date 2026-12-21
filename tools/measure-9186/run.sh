# Measuring only (#9186), never merged: one tick's time with a build's crew waiting and not, by function.
set -u
R=$PWD; mkdir -p .local/t; cd v2
L='c17_a1_a_seeded_eden_registers_its_seats_and_the_gateway_sits_on_one a_soul_boards_the_motorboat_from_the_pier_and_gets_off_onto_it c22_a1_the_arcade_cabinets_play_ends_done a_take_lowers_its_containers_count_and_an_empty_one_refuses i7375_a_soul_hides_in_a_wardrobe_out_of_another_souls_copy_and_steps_out i9074_a_large_soul_wears_a_named_preset_and_walks_upstairs i3890_the_river_stone_bridge_is_crossed_from_each_bank production_eden_gets_the_rim_seats_by_its_entries_upgrade_and_one_creator_edit c25_doors_from_either_side every_picnic_table_parasol_table_and_bench_walk_sit_rise_walk w10_everyday_takes_on_eden_need_reach'
v() { # cargo's profile flag, a label, the test
  echo "== $2 $3, load $(cut -d' ' -f1-3 /proc/loadavg)"; s=$(date +%s)
  TICK_TRACE=$R/.local/t/$2-$3 cargo test -p worldd --locked $1 --test edit_served -- --ignored --nocapture --test-threads 1 $3 2>&1 | grep -a "^| \|LEAVES\|^test result\|panicked\|^error\| waits \"" | cut -c1-420 | tail -25
  echo "real $(($(date +%s)-s)) s, load $(cut -d' ' -f1-3 /proc/loadavg)"; python3 $R/tools/measure-9186/sum.py $R/.local/t/$2-$3
}
case $1 in
  rel) v --release rel variant_5_every_piece; v --release rel variant_1_the_joins;;
  dbg) v "" dbg variant_5_every_piece; v "" dbg variant_1_the_joins;;
  wear)
    (cd .. && node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json >/dev/null)
    export EDEN_FACTS=$R/.local/import-eden/eden-2026.facts.json FACTS=$R/.local/import-eden/eden-2026.facts.json
    for n in alone1 alone2 leg1 leg2; do
      t=i9074_a_large_soul_wears_a_named_preset_and_walks_upstairs; [[ $n == alone* ]] || t=$L
      echo "== wear $n"
      TICK_TRACE=$R/.local/t/$n cargo test --release -p worldd --locked --test eden -- --ignored --exact --nocapture $t 2>&1 | grep -a "BULKY\|^test .*i9074\|i9074.*\(ok\|FAILED\)\|^test result\|panicked\|^error"
      python3 $R/tools/measure-9186/sum.py $R/.local/t/$n | grep "FILE\|WEARCHECK" | grep -B1 WEARCHECK
    done;;
esac
