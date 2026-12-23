//! #9563: two leaves of one crew wait at once while who is in the way of its part changes: each says who, and is told
//! that its wait is over by its own step alone.
use super::*;
use replica::world_model::show;
use std::collections::BTreeSet;

/// One `souls:member-waiting` on a crew: why, the body in the way, and whose leaves wait.
#[derive(PartialEq)]
struct Word(String, Option<Id>, BTreeSet<Id>);

impl std::fmt::Debug for Word {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let leaving: Vec<String> = self.2.iter().map(|id| show(*id)).collect();
        write!(f, "{:?} by {:?} for {leaving:?}", self.0, self.1.map(show))
    }
}

fn word(why: &str, body: Option<Id>, leaving: &[Id]) -> Word {
    Word(why.to_owned(), body, leaving.iter().copied().collect())
}

/// Each `souls:member-waiting` the log holds on crew `crew`, in order.
fn words(w: &Seeded, crew: Id) -> Vec<Word> {
    let read = |v: &Value| replica::effects::read_id(v).ok();
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:member-waiting")
        .filter(|ev| ev.fields[&1] == crew.to_value())
        .map(|ev| {
            let why = match &ev.fields[&2] {
                Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
                other => panic!("a reason: {other:?}"),
            };
            let leaving = match ev.fields.get(&9) {
                Some(Value::Array(who)) => who.iter().filter_map(read).collect(),
                _ => BTreeSet::new(),
            };
            Word(why, ev.fields.get(&5).and_then(read), leaving)
        })
        .collect()
}

/// The words on `crew` once `done` says so of them, at most 20 s of world time on.
fn once(w: &Seeded, crew: Id, what: &str, done: impl Fn(&[Word]) -> bool) -> Vec<Word> {
    let from = world_tick(w);
    loop {
        let said = words(w, crew);
        if done(&said) {
            println!("K9563 {what}, {} ticks on: {said:?}", world_tick(w) - from);
            return said;
        }
        let waited = world_since(w, from);
        assert!(waited < Duration::from_secs(20), "{what}: {said:?}");
        pass(w, Duration::from_millis(100));
    }
}

/// Two crews of two hold the deck bay's frames in their slots, a beam between the frames. A frame needs both (this
/// world's entry says two). Both holders of the first ask to leave: each leave's own step is to take the frame out,
/// which the beam hangs by. The beam goes, the one's step goes through, and it alone is told that its wait is over. Then the other crew lowers its frame toward Souls 1 and 6,
/// who stand one behind the other where it comes down, and both holders ask to leave as it turns: it stops at Soul 1,
/// then, once that one is gone, at Soul 6, who stays until it is stopped held.
#[test]
fn i9563_two_leaves_of_a_crew_wait_at_once_and_each_is_told_who_is_in_the_way_until_its_own_goes_on()
 {
    let mut y = Yard::serve_edited("i9563", 6, |d, facts| {
        let path = d.join("entries/rack_upright_12ft.json");
        let mut frame = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut at = &mut frame;
        for key in ["state", "hold_crew", "default"] {
            let json::Value::Obj(fields) = at else {
                panic!("an entry")
            };
            at = &mut fields.iter_mut().find(|(k, _)| k == key).unwrap().1;
        }
        *at = json::Value::Int(2);
        std::fs::write(&path, frame.to_json()).unwrap();
        facts
    });
    let [first, crew] = y.frames_held();
    let beams = y.low_beam_taken();
    let p = y.slot_in("beam_low_l", &[]);
    y.ok(0, "part:put", beams, p, "beam_low_l");
    let [near, a, b, c, d, far] = [0, 1, 2, 3, 4, 5].map(|k| body_of(&y.w, y.w.souls[k]));
    let both = |said: &[Word], who: [Id; 2]| {
        let last = said.last();
        last.is_some_and(|s| s.2 == BTreeSet::from(who))
    };

    let all = [near, a, b, c, d, far];
    println!("K9563 Souls 1 to 6: {:?}", all.map(show));

    // 3: both wait for the beam; the one's own step goes through and the other's leave is still kept.
    for k in [1, 2] {
        y.hands[k].send("activity:leave", first, BTreeMap::new());
    }
    let waits = once(&y.w, first, "both wait for the beam", |s| both(s, [a, b]));
    let beam = Yard::part(y.id("deck-beam-low-l"));
    y.ok(0, "part:unseat", beams, beam, "the beam unseated");
    let aside = [(0, (-3_072, -1_547)), (5, (-3_072, 1_547))];
    y.walk(&aside, "the beam carried 2 m west");
    y.ok(0, "carry:set-down", beams, BTreeMap::new(), "the beam down");
    for k in [1, 2] {
        let got = socket_end(&mut y.hands[k].s);
        println!("K9563 Soul {} left frame 1: {got:?}", k + 1);
        assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
    }
    let ended = words(&y.w, first).split_off(waits.len());
    println!("K9563 the beam is gone: {ended:?}");
    assert!(
        waits.iter().all(|s| (&*s.0, s.1) == ("support.none", None)),
        "a beam in the way is no body: {waits:?}"
    );
    let over: Vec<&Word> = ended.iter().filter(|s| s.0.is_empty()).collect();
    assert!(!over.is_empty(), "the one's wait is over: {ended:?}");
    assert!(
        over.iter().all(|s| s.2.len() == 1),
        "over for the one whose step it was: {ended:?}"
    );

    // 2: another body in the way under the same reason.
    for k in [0, 5] {
        let got = y.hands[k].act("activity:leave", beams, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {} leaves the beam: {got:?}", k + 1);
    }
    y.walk(
        &[(0, (0, 2_948)), (5, (0, 4_048))],
        "one behind the other where frame 2 comes down",
    );
    let toward = y.at(0, 1_448 + 4_000);
    let toward = Value::Array(vec![int(toward.x), int(0), int(toward.z)]);
    let p = BTreeMap::from([(3, toward)]);
    y.ok(3, "part:lower", crew, p, "frame 2 lowered toward them");
    for k in [3, 4] {
        y.hands[k].send("activity:leave", crew, BTreeMap::new());
    }
    let arc = "raise.arc-blocked";
    let of = |who: Id| move |s: &[Word]| s.iter().any(|s| s.1 == Some(who));
    once(&y.w, crew, "stopped at Soul 1", of(near));
    y.walk(&[(0, (-2_500, 2_948))], "Soul 1 walks clear");
    once(&y.w, crew, "stopped at Soul 6", of(far));

    // 1: the body is stated by the check that refuses the lowering of a part stopped held.
    let lower = "raise.lower-blocked";
    let held = |s: &[Word]| s.last().is_some_and(|s| s.0 == lower) && both(s, [c, d]);
    once(&y.w, crew, "stopped held over Soul 6", held);
    pass(&y.w, Duration::from_secs(12));
    y.walk(&[(5, (-2_500, 4_048))], "Soul 6 walks clear");
    for k in [3, 4] {
        let got = socket_end(&mut y.hands[k].s);
        println!("K9563 Soul {} left frame 2: {got:?}", k + 1);
        assert_eq!(got.kind, 1, "Soul {} left: {got:?}", k + 1);
    }
    let said = words(&y.w, crew);
    println!("K9563 all that was said of frame 2: {said:?}");
    for (who, why) in [(near, arc), (far, arc)] {
        let n = said.iter().filter(|s| **s == word(why, Some(who), &[c, d]));
        assert_eq!(n.count(), 1, "who is in the way now, once: {said:?}");
    }
    let held: Vec<&Word> = said.iter().filter(|s| s.0 == lower).collect();
    assert!(
        held.iter().all(|s| s.1 == Some(far)),
        "each word has the one in the way: {said:?}"
    );
    assert!(held.len() <= 2, "no stream of words: {said:?}");
    for (crew, frame) in [(first, "deck-frame-1"), (crew, "deck-frame-2")] {
        let frame = y.id(frame);
        assert_eq!(where_is(&y.w, frame).0, Some(y.w.ground), "it lies");
        assert_eq!(tree_members(&y.w, crew), None, "nobody is left in it");
    }
}
