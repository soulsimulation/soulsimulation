set -uo pipefail
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*.*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE "^(carry:|part:)" /tmp/part.txt | cut -c1-420 | head -40
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -60
  [ $c = 0 ] || echo "== $n FAILED"; }
echo "== format"; cargo fmt --all; git diff -- crates | cat; echo "== format end"
N() { cargo test -p worldd --locked --test edit_served -- "$@"; }
A() { cargo test -p worldd --locked --test acts -- "$@"; }
part "Clippy" cargo clippy -p replica -p worldd -p sim --all-targets --locked -- -D warnings
part "forms" cargo test -p sim --locked --lib -- forms::
part "who may" cargo test -p replica --locked --lib -- who_may
part "served" N named_things crew_marks a_frame_is_raised_into_its_bays_upright_slot
part "acts" cargo test -p worldd --locked --test acts
brk() { local n=$1 f=$2 a=$3 b=$4; shift 4; cp $f /tmp/keep.rs; A="$a" B="$b" perl -0pi -e 's/\Q$ENV{A}\E/$ENV{B}/' $f; cmp -s $f /tmp/keep.rs && echo "NOT CHANGED"; part "break: $n (must fail)" "$@"; cp /tmp/keep.rs $f; touch $f; }
brk "a part whose owner has left" crates/worldd/src/answers.rs "names.extend(load.filter(|_| a.verb == Verb::Put));" "" N a_part_whose_owner
cat >> crates/worldd/tests/edit_served/crew_marks.rs <<'PROBE'

/// PROBE, trial only: a frame nobody marked, taken out of its site: where is it, half a second at a time.
#[test]
fn probe_a_frame_taken_out_is_still_held() {
    for wait in [0, 2] {
        let d = scratch(&format!("probe-out-{wait}"));
        let (facts, slots) = deck_world(&d);
        let mut m = Marked::serve(&d, &facts, 4, slots);
        let frame = m.y.id("deck-frame-1");
        m.y.walk(&[(1, (1_060, -1_448)), (2, (-1_060, -1_448))], "beside the frame");
        let crew = m.y.crew(1, &[2]);
        m.y.ok(1, "part:take", crew, Yard::part(frame), "taken");
        let into = m.y.slot_in("upright_a", &[]);
        m.y.ok(1, "part:put", crew, into.clone(), "in the site");
        pass(&m.y.w, Duration::from_secs(wait));
        m.y.ok(1, "part:unseat", crew, Yard::part(frame), "taken out");
        for n in 0..10 {
            let (on, slot, at) = where_is(&m.y.w, frame);
            println!("probe: waited {wait} s before, {} ms after: held {} slot {slot:?} at {at:?}", n * 500, on == Some(crew));
            for k in [1, 2] {
                println!("probe:   Soul {k} at {:?}", body_at(&m.y.w, body_of(&m.y.w, m.y.w.souls[k])));
            }
            pass(&m.y.w, Duration::from_millis(500));
        }
        let got = m.y.act(1, "part:put", crew, into, "put again");
        println!("probe: put again: {got:?}");
    }
}
PROBE
cargo test -p worldd --locked --test edit_served -- probe_a_frame --nocapture 2>&1 | grep -aE "^probe|test result|^error|panicked" -A2 | cut -c1-500
exit 0
