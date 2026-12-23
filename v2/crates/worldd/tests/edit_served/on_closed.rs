//! #3915, served: what stands on a closed thing is seen, named and taken by everybody, whatever becomes of its lid, and
//! what is in it stays with those it is shown to. On a shipped chest (nothing is set on a numbered place there) and on
//! a made-up trunk with a place on its lid, which a Soul carries about with all it bears.
use super::closed_links::{Client, has};
use super::closed_public::{has as names, stream, stream_past, watch};
use super::named_things::{At, JUG, Room, STAND, room_of, room_with};
use super::*;

/// A closed kind no Soul is shown the inside of, with a place in it and one at its full height.
const TRUNK: &str = r#"{ "format": "souls-entry/1", "kind": "test:trunk", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true },
  "closed": { "audience": { "rule": "creator" }, "fields": [] },
  "slots": {
    "inside": { "admits": "thing", "most": 1, "at_mm": [0, 40, 0], "stand": "front" },
    "lid": { "admits": "thing", "most": 1, "at_mm": [-180, 300, 0], "stand": "front" } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 600], "yaw_mdeg": 180000 },
    "grip": { "role": "grip", "at_mm": [0, 300, 0] } },
  "geometry": { "bounds_mm": [600, 300, 400] },
  "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
    "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] } } }"#;

/// The kinds of these tests, beside the shipped ones.
const KINDS: [(&str, &str); 3] = [("stand", STAND), ("jug", JUG), ("trunk", TRUNK)];

/// Which of `r`'s things a Soul's copy has once it holds the log's newest entry, by the name the test gave each.
fn seen_by(r: &Room, copy: &mut Client) -> Vec<&'static str> {
    let parts = logged(&r.w);
    let newest = parts.iter().flat_map(|p| &p.effects).last().unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    while copy.sync() <= newest.envelope.sequence {
        assert!(Instant::now() < end, "the copy follows the log");
        std::thread::sleep(Duration::from_millis(50));
    }
    let records = copy.records();
    let node = |b: &Vec<u8>| match decode(b).ok()?.value {
        Value::Map(m) => replica::effects::read_id(m.get(&1)?).ok(),
        _ => None,
    };
    let nodes: Vec<Id> = records.values().flatten().filter_map(node).collect();
    let there = |(name, id): (&&'static str, &Id)| nodes.contains(id).then_some(*name);
    r.made.iter().filter_map(there).collect()
}

/// What Soul `who` is answered to `verb` at `thing`; out of reach, it walks to where the answer says to stand and asks
/// again.
fn near(r: &mut Room, who: usize, verb: &str, thing: &str, args: &BTreeMap<u64, Value>) -> Got {
    let id = r.made[thing];
    let got = r.hands[who].act(verb, id, args.clone());
    let Some(stand) = got.stand.filter(|_| got.reason == "out-of-reach") else {
        return got;
    };
    let [x, y, z] = stand.at;
    r.hands[who].walk_to(stand.on, v3(x, y, z));
    let walked = socket_end(&mut r.hands[who].s);
    assert_eq!(walked.kind, 1, "walks: {walked:?}");
    r.hands[who].act(verb, id, args.clone())
}

fn take(r: &mut Room, who: usize, verb: &str, thing: &str) {
    let got = near(r, who, verb, thing, &BTreeMap::new());
    assert_eq!(got.kind, 1, "{verb} {thing}: {got:?}");
    r.holds(who, thing);
}

fn put(r: &mut Room, who: usize, thing: &str, word: &str, on: Option<&str>) {
    let mut to = BTreeMap::from([(1, Value::Text(Name::new(word).unwrap()))]);
    if let Some(on) = on {
        to.insert(2, r.made[on].to_value());
    }
    let got = near(r, who, "hands:set-down", thing, &to);
    assert_eq!(got.kind, 1, "{thing} set down {word} {on:?}: {got:?}");
    if let Some(on) = on {
        let place = r.places()[thing].clone();
        assert_eq!((place.0, place.1), (Some(r.made[on]), None), "{thing}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn i3915_what_stands_on_a_shut_thing_is_seen_and_taken_and_what_is_in_it_is_not() {
    let (mug, jug) = ("eden:coffee_mug", "test:jug");
    let mut r = room_of(
        "on-closed",
        &KINDS,
        &[
            ("chest", "eden:chest", At::Ground(-30, 27)),
            ("trunk", "test:trunk", At::Ground(-33, 28)),
            ("stand", "test:stand", At::Ground(-28, 27)),
            ("kept", mug, At::In("chest", 0)),
            ("coin", mug, At::In("trunk", 0)),
            ("pin", mug, At::In("trunk", 1)),
            ("jug", jug, At::Ground(-30, 31)),
        ],
    )
    .await;
    let copy = |r: &Room, n: usize| Client::new(&r.socket, Actor::Soul(r.w.souls[n]));
    let mut copies = [copy(&r, 0), copy(&r, 1)];
    let told = watch(&r.socket, r.w.souls[1], body_of(&r.w, r.w.souls[1]));
    let mut both = |r: &Room, when: &str, kept: [bool; 2]| {
        for (n, copy) in copies.iter_mut().enumerate() {
            let mut want = vec!["chest", "jug", "pin", "stand", "trunk"];
            if kept[n] {
                want.insert(2, "kept");
            }
            assert_eq!(seen_by(r, copy), want, "{when}: Soul {n}'s copy");
        }
    };
    // As the creator placed them: one in each, and one on the trunk's lid, in a numbered place of it.
    both(&r, "as placed", [false; 2]);
    take(&mut r, 0, "test:take", "jug");
    put(&mut r, 0, "jug", "place:on", Some("chest"));
    both(&r, "set on the shut chest", [false; 2]);
    take(&mut r, 0, "test:take", "jug");
    put(&mut r, 0, "jug", "place:on", Some("chest"));
    // Opened and shut in between: what is in it is shown to who looks, and what is on it to both all along.
    r.done(1, "eden:open", "chest", &[]);
    both(&r, "the second looks in", [false, true]);
    r.done(1, "eden:close", "chest", &[]);
    both(&r, "shut again", [false; 2]);
    // Named to an act that takes a jug near by, and then taken, by the one who did not set it there. What is in the
    // chest is answered as one that never was.
    r.done(1, "test:draw", "stand", &[("jug", "jug")]);
    let missing = |r: &mut Room, thing: &str| {
        let never = Id::new(r.w.ground.scope(), 9_999_999).unwrap();
        let id = r.made[thing];
        [id, never].map(|id| {
            let got = r.hands[1].act("eden:take", id, BTreeMap::new());
            let words = got.detail.replace(&replica::world_model::show(id), "it");
            (got.kind, got.reason, words)
        })
    };
    let [kept, never] = missing(&mut r, "kept");
    assert_eq!((kept.0, kept.1.as_str()), (2, "thing-missing"));
    assert_eq!(kept, never);
    take(&mut r, 1, "test:take", "jug");

    // The trunk carried off with what it bears, set down and handed its jug again: what is on it is seen, and what is
    // in it is not, in a hand as on the ground.
    put(&mut r, 1, "jug", "place:on", Some("trunk"));
    both(&r, "set on the trunk", [false; 2]);
    take(&mut r, 0, "test:take", "trunk");
    both(&r, "the trunk in a hand", [false; 2]);
    put(&mut r, 0, "trunk", "place:here", None);
    both(&r, "the trunk set down", [false; 2]);
    let on = |r: &Room, thing: &str| r.places()[thing].0;
    let trunk = Some(r.made["trunk"]);
    assert_eq!(["jug", "coin", "pin"].map(|t| on(&r, t)), [trunk; 3]);
    take(&mut r, 1, "eden:take", "pin");

    // What was told as it was done to a Soul who stood by: the jug set on the chest, and never the coin.
    let (jug, chest, coin) = (r.made["jug"], r.made["chest"], r.made["coin"]);
    let end = Instant::now() + Duration::from_secs(30);
    let went_on = |told: &[(i64, Vec<u8>)]| told.iter().any(|(_, b)| has(b, jug) && has(b, chest));
    while !went_on(&told.lock().unwrap()) {
        assert!(Instant::now() < end, "told that the jug went on the chest");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!told.lock().unwrap().iter().any(|(_, b)| has(b, coin)));
    // The public's stream follows it all.
    let parts = logged(&r.w);
    let newest = parts.iter().flat_map(|p| &p.effects).last().unwrap();
    stream_past(&r.w, newest.envelope.at);
}

/// What stands on a shut chest is in the public's stream once its generations begin by the rule that says so
/// (`TOPS_NEW` in `view_out`), and not by the one they begin by as shipped; what is in the chest is in neither.
#[tokio::test(flavor = "multi_thread")]
async fn i3915_visitors_are_shown_what_stands_on_a_shut_thing_by_the_later_rule_alone() {
    for (tag, tops) in [("tops-off", false), ("tops-on", true)] {
        let mut r = room_with(
            tag,
            &KINDS,
            &[
                ("chest", "eden:chest", At::Ground(-30, 27)),
                ("kept", "eden:coffee_mug", At::In("chest", 0)),
                ("jug", "test:jug", At::Ground(-30, 31)),
            ],
            if tops {
                &[("SOULS_STREAM_TOPS", "1")]
            } else {
                &[]
            },
        )
        .await;
        take(&mut r, 0, "test:take", "jug");
        put(&mut r, 0, "jug", "place:on", Some("chest"));
        let newest = |r: &Room| {
            let parts = logged(&r.w);
            let last = parts.iter().flat_map(|p| &p.effects).last().unwrap();
            last.envelope.at
        };
        let (jug, kept) = (r.made["jug"], r.made["kept"]);
        let held = |id: Id, t: i64| stream(&r.w, t, id, &[]).2.last().unwrap().2;
        let set = newest(&r);
        assert_eq!(held(jug, set), tops, "{tag}: on the chest");
        assert!(!held(kept, set), "{tag}: in it");
        let (told, ..) = stream(&r.w, set, jug, &[]);
        assert!(!told.entries.iter().any(|(_, b)| names(b, kept)), "{tag}");
        take(&mut r, 1, "test:take", "jug");
        let taken = newest(&r);
        let shown = stream(&r.w, taken, jug, &[]).2.last().unwrap().2;
        assert!(shown, "{tag}: in a hand");
    }
}
