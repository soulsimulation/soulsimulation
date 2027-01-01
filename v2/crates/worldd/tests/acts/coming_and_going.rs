//! #8136: one rule for coming, leaving and ending, at a toast and at a talk: a few steps off one is still in it, beyond
//! its reach one is out and told so, alone; who leads can always stop. (The dance floor's row: `attend`.)
//!
//! `cargo test -p worldd --test acts coming_and_going -- --nocapture`.
use super::*;

/// A talk whose listeners stand within 2 m of it. Its speaker's only way out also says that it no longer runs.
const TALK: One = One {
    entry: r#"{ "format": "souls-entry/1", "kind": "eden:talk", "owner": "thing",
      "state": { "running": { "n": 28, "type": "bool", "default": false, "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [600, 900, 600] },
      "links": { "speaker": { "n": 1, "from": "body", "most": 1, "audience": { "rule": "everyone" } },
                 "listener": { "n": 2, "from": "body", "most": 9, "audience": { "rule": "everyone" } } },
      "roles": { "speaker": { "need": "required", "places": { "in": "here", "within_mm": 3000 } },
                 "listener": { "need": "optional", "places": { "in": "here", "within_mm": 2000 } } },
      "forms": {
        "begin": { "who": "anyone", "starts": "act", "needs": [{ "need": "state", "field": "running", "is": false }], "steps": [],
          "effects": [{ "change": "link", "link": "speaker", "from": "actor", "event": "began" },
                      { "change": "set", "field": "running", "to": true, "event": "began" }] },
        "finish": { "who": { "link": "speaker" }, "starts": "act", "needs": [], "steps": [],
          "effects": [{ "change": "set", "field": "running", "to": false, "event": "ended" },
                      { "change": "unlink", "link": "speaker", "from": "actor", "event": "ended" }] },
        "listen": { "who": "anyone", "starts": "act", "needs": [{ "need": "state", "field": "running", "is": true }], "steps": [],
          "effects": [{ "change": "link", "link": "listener", "from": "actor", "event": "listens" }] },
        "go": { "who": { "link": "listener" }, "starts": "act", "needs": [], "steps": [],
          "effects": [{ "change": "unlink", "link": "listener", "from": "actor", "event": "went" }] } } }"#,
    kind: "eden:talk",
    swaps: &[],
    places: &[],
};

/// The same talk with room for two listeners.
const TALK_FOR_TWO: One = One {
    swaps: &[("\"most\": 9", "\"most\": 2")],
    ..TALK
};

/// Each end the log holds about the thing: to whom, and why.
fn told(g: &Game) -> Vec<(Audience, Option<Value>)> {
    recover(&g.store.0.lock().unwrap().bytes)
        .unwrap()
        .records
        .into_iter()
        .filter(|rec| !sim::recorder::is_input(rec))
        .flat_map(|rec| Part::read(&rec).unwrap().effects)
        .flat_map(|e| {
            let to = e.envelope.audience;
            (e.events.into_iter().flatten()).map(move |ev| (to, ev))
        })
        .filter(|(_, ev)| ev.name.as_str() == "souls:activity-ended")
        .filter(|(_, ev)| ev.fields.get(&1) == Some(&band().to_value()))
        .map(|(to, ev)| (to, ev.fields.get(&2).cloned()))
        .collect()
}

/// Member 0 joins `one` by `join` (held by `link`), goes `near` mm off and is in it still, goes 9 m off and is out and
/// told why, alone, and is in again by the same act. Member 1 stays in it all the while.
fn goes_off_and_comes_back(one: One, first: Option<&str>, join: &str, link: &str, near: i64) {
    let mut g = Game::with_one(one, vec![before(3, 1), before(4, 1), before(5, 1)]);
    if let Some(verb) = first {
        let (a, _) = at_once(&mut g, 2..3, verb);
        assert!(a[0].is_ok(), "{a:?}");
    }
    let (a, r) = at_once(&mut g, 0..2, join);
    assert!(a.iter().all(|x| x.is_ok()), "{a:?}");
    let is_in = |r: &Replica, k: usize| link_of(r, band(), link, member(k)).is_some();
    assert!(is_in(&r, 0) && is_in(&r, 1), "both in");
    let b = band_at();
    let to = |z: i64| point(Vec3::new(b.x, 0, b.z + z * 1_000));
    let a = g.all_said(vec![(0, "eden:walk", Some(ground()), to(near))], 300);
    let r = g.now();
    println!("#8136 {link} {near} mm off: {a:?}, in it {}", is_in(&r, 0));
    assert!(is_in(&r, 0) && told(&g).is_empty(), "a little way off");
    let a = g.all_said(vec![(0, "eden:walk", Some(ground()), to(9_000))], 600);
    let (r, why) = (g.now(), told(&g));
    println!(
        "#8136 {link} 9 m off: {a:?}, in it {}, told {why:?}",
        is_in(&r, 0)
    );
    assert!(!is_in(&r, 0), "beyond its reach: out");
    assert!(is_in(&r, 1), "the other stays");
    let out = Some(Value::Text(name("souls:out-of-reach")));
    assert_eq!(
        why,
        vec![(Audience::Of(member(0)), out.clone())],
        "told, alone"
    );
    // What each one's Soul is sent: who went off, who stays, and who only passes by.
    let born = [0, 1, 2].map(|k| (member(k), g.starts[k]));
    let sent = table_leave::ends_sent(&g.store, &born, band());
    println!("#8136 {link}: sent to who went, who stays, who passes by: {sent:?}");
    assert_eq!(sent, [vec![out.unwrap()], vec![], vec![]], "sent, once");
    let (a, r) = at_once(&mut g, 0..1, join);
    assert!(a[0].is_ok() && is_in(&r, 0), "in again: {a:?}");
    g.world.stop();
}

#[test]
fn i8136_a_toasts_guest_goes_off_and_comes_back() {
    goes_off_and_comes_back(TOAST, None, "test:join_guest", ":guest", 1_500);
}

#[test]
fn i8136_a_talks_listener_goes_off_and_comes_back() {
    goes_off_and_comes_back(TALK, Some("test:begin"), "test:listen", ":listener", 1_500);
}

/// Who comes late to a talk with room for two is told that it is full. One of the two goes off without a word: it is not
/// held, the other stays, and whoever came late has the free place now.
#[test]
fn i8136_a_latecomer_is_told_it_is_full_and_gets_the_place_of_who_went_off() {
    let starts = vec![before(3, 1), before(4, 1), before(5, 1), before(2, 1)];
    let mut g = Game::with_one(TALK_FOR_TWO, starts);
    let (a, _) = at_once(&mut g, 3..4, "test:begin");
    assert!(a[0].is_ok(), "{a:?}");
    let (a, _) = at_once(&mut g, 0..2, "test:listen");
    assert!(a.iter().all(|x| x.is_ok()), "{a:?}");
    let (a, r) = at_once(&mut g, 2..3, "test:listen");
    println!("#8136 a third at a talk for two: {a:?}");
    assert!(a[0].is_err(), "an honest no: {a:?}");
    assert!(link_of(&r, band(), ":listener", member(2)).is_none());
    let b = band_at();
    let off = point(Vec3::new(b.x, 0, b.z + 9_000_000));
    let a = g.all_said(vec![(0, "eden:walk", Some(ground()), off)], 600);
    assert!(a[0].is_ok(), "it walks where it likes: {a:?}");
    let (a, r) = at_once(&mut g, 2..3, "test:listen");
    println!("#8136 once one went off: {a:?}");
    assert!(a[0].is_ok(), "the free place: {a:?}");
    let listens = [0, 1, 2].map(|k| link_of(&r, band(), ":listener", member(k)).is_some());
    assert_eq!(listens, [false, true, true], "who went, stayed, came late");
    g.world.stop();
}

/// #12238: the speaker steps down while a listener is on its way: at once, and the listener is told that it is over.
#[test]
fn i12238_who_leads_stops_while_another_is_on_its_way() {
    let mut g = Game::with_one(TALK, vec![before(3, 1), before(4, 9)]);
    let (a, _) = at_once(&mut g, 0..1, "test:begin");
    assert!(a[0].is_ok(), "{a:?}");
    let walker = g.sent_to(1, "test:listen", Some(band()), BTreeMap::new(), 20);
    let sent = vec![(0, "test:finish", Some(band()), BTreeMap::new())];
    let (said, r) = (g.all_said(sent, 10), g.now());
    println!("#12238 finish while another walks up: {said:?}");
    assert!(said.len() == 1 && said[0].is_ok(), "at once: {said:?}");
    assert!(link_of(&r, band(), ":speaker", member(0)).is_none());
    assert_eq!(count(&r, 28), Some(Value::Uint(0)), "it runs no more");
    g.all_said(Vec::new(), 500);
    let (said, r) = (walker(), g.now());
    println!("#12238 the walker: {said:?}");
    assert!(said.len() == 1 && said[0].is_err(), "told: {said:?}");
    assert!(link_of(&r, band(), ":listener", member(1)).is_none());
    g.world.stop();
}

/// #8136: who stands up from a table by itself did not go too far from it: its link ends, and no such reason is given.
#[test]
fn i8136_who_stands_up_from_a_table_is_not_told_it_went_too_far() {
    let mut g = Game::new(false);
    let links = |r: &Replica| r.tree().links_at(member(0)).len();
    let held = links(&g.now());
    g.rise(&[0]);
    let (left, told) = (links(&g.now()), g.events("souls:activity-ended"));
    println!("#8136 up from the table: {held} links, then {left}, told {told:?}");
    assert!(left < held, "no longer a player");
    assert!(told.is_empty(), "it left by itself: {told:?}");
    g.world.stop();
}
