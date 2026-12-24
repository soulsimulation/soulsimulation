set -uo pipefail
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*(private|full_hand).*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:|^private-put|^\[ended\] place" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -60
  [ $c = 0 ] || echo "== $n FAILED"; }
echo "== format"; cargo fmt --all; git diff -- crates | cat; echo "== format end"
part "check" cargo check -p replica -p sim -p worldd --all-targets --locked
grep -q "^error" /tmp/part.txt && exit 1
part "set-downs" cargo test -p sim --locked --lib -- setdown
part "who may" cargo test -p replica --locked --lib -- who_may
part "same moment" cargo test -p worldd --locked --test acts -- same_moment --nocapture
part "served" cargo test -p worldd --locked --test edit_served -- second_cup clear_place named_things --nocapture
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
F=crates/worldd/tests/edit_served/ground_put.rs; cp $F /tmp/gp.rs
cat >> $F <<'P'

#[test]
fn crew_marks_probe() {
    let d = scratch("crew-marks");
    let (facts, slots) = deck_world(&d);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let at = ((x - 4_000) / 1000, (z - 5_000) / 1000);
    let w = seed_entries(&d, &facts, 6, at, Some(&d.join("entries")));
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let nodes = served_nodes(&d, &facts);
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut y = Yard { w, _s: server, hands, slots, nodes, x, z };
    let owner = y.w.souls[5];
    let mark = |y: &Yard, nodes: &[Id]| {
        use replica::who_may::{F_ACCESS, F_OWNER};
        let ops: Vec<Op> = nodes
            .iter()
            .flat_map(|n| {
                [(F_OWNER, owner.to_value()), (F_ACCESS, Value::Uint(2))]
                    .map(|(field, to)| Op::Set { node: Ref::Node(*n), field, to })
            })
            .collect();
        super::super::member_wait::edit_more(&y.w, &socket, author, &ops);
    };
    let (bay, one, two) = (y.id("deck-bay"), y.id("deck-frame-1"), y.id("deck-frame-2"));
    let place = |y: &Yard, p: Id| { let (on, k, _) = where_is(&y.w, p); (on == Some(y.w.ground), on == Some(bay), k) };
    y.walk(&[(1, (1_060, -1_448)), (2, (-1_060, -1_448)), (3, (1_060, 1_448)), (4, (-1_060, 1_448))], "beside");
    mark(&y, &[bay, two]);
    let crew = y.crew(1, &[2]);
    y.act(1, "part:take", crew, Yard::part(one), "PROBE 1");
    let p = y.slot_in("upright_a", &[]);
    y.act(1, "carry:goal", crew, p.clone(), "PROBE 2");
    y.act(1, "part:put", crew, p.clone(), "PROBE 3");
    println!("PROBE frame 1 (ground, bay, slot): {:?}", place(&y, one));
    y.act(1, "part:unseat", crew, Yard::part(one), "PROBE 4");
    y.act(1, "carry:set-down", crew, BTreeMap::new(), "PROBE 5");
    println!("PROBE frame 1 (ground, bay, slot): {:?}", place(&y, one));
    let other = y.crew(3, &[4]);
    y.act(3, "carry:lift", other, Yard::part(two), "PROBE 6");
    y.act(3, "part:take", other, Yard::part(two), "PROBE 7");
    println!("PROBE frame 2 (ground, bay, slot): {:?}", place(&y, two));
    y.act(3, "part:put", other, y.slot_in("upright_b", &[]), "PROBE 8");
    println!("PROBE frame 2 (ground, bay, slot): {:?}", place(&y, two));
}
P
echo "== crew probe"; cargo test -p worldd --locked --test edit_served -- crew_marks_probe --nocapture 2>&1 | grep -aE "PROBE|panicked|left:|right:|test result|^error|^ +-->|^ +\|" | cut -c1-600 | head -90
cp /tmp/gp.rs $F
brk() { local n=$1 f=$2 a=$3 b=$4; shift 4; cp $f /tmp/keep.rs; A="$a" B="$b" perl -0pi -e 's/\Q$ENV{A}\E/$ENV{B}/' $f; cmp -s $f /tmp/keep.rs && echo "NOT CHANGED"; part "break: $n (must fail)" "$@"; cp /tmp/keep.rs $f; touch $f; }
S=(cargo test -p worldd --locked --test edit_served -- a_set_down_on_a_private_thing)
M=(cargo test -p worldd --locked --test acts -- a_table_made_private)
brk "on a private thing" crates/sim/src/setdown/mod.rs "not_ones_to_use(w, a) {" "not_ones_to_use(w, a).filter(|_| false) {" cargo test -p sim --locked --lib -- on_a_thing_that_is_private
brk "asked again as it lands" crates/worldd/src/setdown.rs "!c.shut && replica" "false && !c.shut && replica" "${M[@]}"
brk "a full hand" crates/worldd/src/answers.rs "held.is_none_or(|n| n.parent() != Some(a.body))" "held.is_none_or(|_| true)" "${S[@]}"
brk "says whose" crates/replica/src/who_may.rs "    if marked == node {" "    if true || marked == node {" "${S[@]}"
exit 0
