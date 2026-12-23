//! #9940: what an act's effects would be refused for as they land, and the walk does not change, is told as the act is
//! asked, before anybody walks: a role already full, a workbench at its most, a two-handed thing with one hand free.
//! Before, the Soul walked there, did its work and heard it at the end. What changed on the way is still told there.
//!
//! `cargo test -p worldd --test acts ask_first -- --nocapture`.
use super::*;

/// A post one Soul at a time keeps, its `keep` asked from anywhere: it asks nothing of the link before the walk.
pub(super) const POST: &str = "eden:kept_post";
pub(super) const POST_ENTRY: &str = r#"{
  "format": "souls-entry/1",
  "kind": "eden:kept_post",
  "owner": "thing",
  "links": { "keeper": { "n": 1, "from": "body", "most": 1, "audience": { "rule": "everyone" } } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 800], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [200, 1000, 200] },
  "forms": {
    "keep": { "who": "anyone", "starts": "act", "needs": [],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "link", "link": "keeper", "from": "actor", "event": "kept" }] },
    "hand_over": { "who": "anyone", "starts": "act", "needs": [],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "unlink", "link": "keeper", "from": "all", "event": "given_up" },
                  { "change": "link", "link": "keeper", "from": "actor", "event": "kept" }] },
    "leave": { "who": { "link": "keeper" }, "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "unlink", "link": "keeper", "from": "actor", "event": "left" }] }
  }
}"#;

/// Where the thing stands: six metres from the first walker.
fn off() -> Vec3 {
    Vec3::new(at1().x, 0, at1().z - 6_000_000)
}

/// An act's answer: yes, or the refusal's name and what it says, and the ticks it took.
type Answer = (Result<(), (String, String)>, i64);

/// The most ticks an answer takes when nobody walks.
const AT_ONCE: i64 = 2;

impl Round {
    /// `who`'s act of number `sent` on `thing`, sent and run tick by tick until it is answered.
    fn asked(&mut self, who: Id, sent: u64, thing: Id, form: &str) -> Answer {
        let verb = format!("eden:{form}");
        let bytes = intent_bytes(who, sent, &verb, Some(thing), BTreeMap::new());
        let rx = self.send(bytes);
        let from = self.now;
        while self.now < from + 90 * SECOND {
            self.tick();
            if let Some(f) = rx.try_iter().find(|f| answers::progress_of(f).is_none()) {
                let said = answer_in(&f).1.map(|_| ()).map_err(|n| (n, detail(&f)));
                println!("  {form}: {said:?} after {} ticks", self.now - from);
                return (said, self.now - from);
            }
        }
        panic!("{form} was not answered");
    }

    fn send(&self, bytes: Vec<u8>) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let (reply, rx) = std::sync::mpsc::channel();
        let tick = self.now + 1;
        let at = answers::Event::ArrivalAt { tick, bytes, reply };
        self.world.events.send(at).unwrap();
        rx
    }

    fn tick(&mut self) {
        let (_, now, _) = run_to(&self.world, self.now + 1, None);
        self.now = now.max(self.now + 1);
    }

    fn keepers(&self) -> Vec<Id> {
        let r = replay(&self.initial, &self.store);
        let t = r.tree();
        t.links_at(it())
            .iter()
            .filter(|e| t.ty(e).as_str().ends_with(":keeper"))
            .map(|e| e.other)
            .collect()
    }
}

/// What a refusal says.
fn detail(frame: &[u8]) -> String {
    let Ok(Value::Map(m)) = decode(frame).map(|d| d.value) else {
        return String::new();
    };
    match m.get(&2) {
        Some(Value::Map(a)) => match a.get(&8) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// `answer` is a refusal named `name`, told at once.
fn at_once(answer: Answer, name: &str) -> String {
    let (said, ticks) = answer;
    let (got, why) = said.expect_err("refused");
    assert_eq!(got, name, "{why}");
    assert!(ticks <= AT_ONCE, "{name} after {ticks} ticks: {why}");
    assert!(why.contains("next: "), "names what to do: {why}");
    why
}

#[test]
fn i9940_a_full_workbench_is_told_before_the_walk_and_names_tidy() {
    let mut r = Round::new(vec![(it(), "eden:workbench", off(), count(28, 5), None)]);
    for (n, form) in (1..).zip(["work", "build", "repair"]) {
        let why = at_once(r.asked(w1(), n, it(), form), "out-of-range");
        assert!(why.contains("tidy"), "{why}");
    }
    assert_eq!(r.field(it(), 28), Some(Value::Uint(5)), "nothing changed");
    // Tidied, it is worked at again, at the end of its walk and its half minute.
    r.asked(w1(), 4, it(), "tidy").0.expect("tidied");
    let (worked, ticks) = r.asked(w1(), 5, it(), "work");
    worked.expect("worked at");
    assert!(ticks > 30 * SECOND, "{ticks} ticks");
    assert_eq!(r.field(it(), 28), Some(Value::Uint(1)));
    r.world.stop();
}

#[test]
fn i9940_a_role_already_held_is_told_before_the_walk() {
    let mut r = Round::new(vec![(it(), POST, off(), BTreeMap::new(), None)]);
    r.asked(w2(), 1, it(), "keep")
        .0
        .expect("the first keeps it");
    at_once(r.asked(w1(), 1, it(), "keep"), "link-full");
    assert_eq!(r.keepers(), [w2()]);
    // An effect before the link makes room for it: that act goes.
    let (over, ticks) = r.asked(w1(), 2, it(), "hand_over");
    over.expect("handed over");
    assert!(ticks > AT_ONCE, "walked there");
    assert_eq!(r.keepers(), [w1()]);
    // The holder asks again: it keeps what it has. It leaves, and the other keeps it.
    r.asked(w1(), 3, it(), "keep").0.expect("its own already");
    r.asked(w1(), 4, it(), "leave").0.expect("a leave is taken");
    r.asked(w2(), 2, it(), "keep").0.expect("free again");
    assert_eq!(r.keepers(), [w2()]);
    r.world.stop();
}

/// The post is free as both set out, and one of them has it when the other gets there: the start refuses neither.
#[test]
fn i9940_a_role_taken_during_the_walk_is_told_where_it_lands() {
    let near_the_other = Vec3::new(at2().x, 0, at2().z - 1_500_000);
    let mut r = Round::new(vec![(it(), POST, near_the_other, BTreeMap::new(), None)]);
    let keep = |who| intent_bytes(who, 1, "eden:keep", Some(it()), BTreeMap::new());
    let far = r.send(keep(w1()));
    let near = r.send(keep(w2()));
    let mut ends = [None, None];
    for _ in 0..60 * SECOND {
        r.tick();
        for (rx, end) in [&far, &near].into_iter().zip(&mut ends) {
            if let Some(f) = rx.try_iter().find(|f| answers::progress_of(f).is_none()) {
                *end = Some((answer_in(&f).1.map(|_| ()), detail(&f), r.now));
            }
        }
    }
    println!("  far {:?}; near {:?}", ends[0], ends[1]);
    let [Some((far, _, told)), Some((near, ..))] = ends else {
        panic!("both answered")
    };
    near.expect("the near one keeps it");
    far.expect_err("taken meanwhile");
    assert!(told > AT_ONCE, "the far one was let set out");
    assert_eq!(r.keepers(), [w2()]);
    r.world.stop();
}

#[test]
fn i9940_a_two_handed_thing_with_one_hand_free_is_refused_at_once() {
    let mut r = Round::new(vec![
        (it(), "eden:coffee_mug", it_at(), count(28, 0), None),
        (beside(), "eden:pot", beside_at(), count(28, 0), None),
    ]);
    r.asked(w1(), 1, it(), "take")
        .0
        .expect("the mug in one hand");
    let why = at_once(r.asked(w1(), 2, beside(), "take"), "hands-full");
    assert!(why.contains("put down what you hold"), "{why}");
    r.world.stop();
}
