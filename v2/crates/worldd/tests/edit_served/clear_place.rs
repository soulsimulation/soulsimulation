//! Served: a thing goes into a place only where nothing loose lies in its way. A mug set down on a desk's top bars the
//! place it stands in, for a put, a thing made there and a place the world picks alike, until it is taken away; the
//! desk's other places stay open. What the entry itself puts in one another's room (a leaf held over the page it covers)
//! goes in as before.
use super::named_things::{At, room_of};
use super::*;

/// A made-up desk, its writing top at 1000 mm under a frame of 1070 mm: `page` in the middle of the top, `side` beside
/// it, `leaf` over the page and in it, as a lid is in the mouth of its pot.
const DESK: &str = r#"{ "format": "souls-entry/1", "kind": "test:desk", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "slots": {
    "page": { "admits": "thing", "kinds": ["test:book"], "most": 1, "at_mm": [120, 1000, 0], "stand": "writer" },
    "side": { "admits": "thing", "kinds": ["test:book"], "most": 1, "at_mm": [-350, 1000, 0], "stand": "writer" },
    "leaf": { "admits": "thing", "kinds": ["test:leaf"], "most": 1, "at_mm": [120, 1020, 0], "stand": "writer" } },
  "points": { "writer": { "role": "stand", "at_mm": [120, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [1000, 1070, 650], "solids_mm": [[0, 0, 500, 325, 0, 0, 1000]] },
  "forms": {
    "take_off": { "who": "anyone", "starts": "act",
      "takes": { "thing": { "type": "thing", "select": { "of": "things", "in": "this", "anchor": "me",
        "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "hand", "free": true }], "steps": [{ "step": "walk_to", "point": "writer" }],
      "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "actor_hand", "event": "taken" }] },
    "lay": { "who": "anyone", "starts": "act",
      "takes": { "thing": { "type": "thing", "select": { "of": "things", "kind": "test:book", "in": "held",
          "anchor": "me", "order": "nearest", "rank": 1 } },
        "place": { "type": "slot", "select": { "of": "free_slots", "in": "this", "anchor": "me",
          "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "held_by_actor", "thing": { "arg": "thing" } }],
      "steps": [{ "step": "walk_to", "point": "writer" }],
      "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": { "arg": "place" }, "event": "laid" }] },
    "open": PUT_page, "cover": PUT_leaf,
    "print": { "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "walk_to", "point": "writer" }],
      "effects": [{ "change": "create", "kind": "test:book", "into": "page", "event": "printed" }] } } }"#;
const PUT: &str = r#"{ "who": "anyone", "starts": "act",
  "takes": { "thing": { "type": "thing", "select": { "of": "things", "kind": "KIND", "in": "held", "anchor": "me",
    "order": "nearest", "rank": 1 } } },
  "needs": [{ "need": "held_by_actor", "thing": { "arg": "thing" } }],
  "steps": [{ "step": "walk_to", "point": "writer" }],
  "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "PLACE", "event": "put" }] }"#;

/// A made-up thing of one hand, `size` mm.
fn thing(kind: &str, size: [i64; 3]) -> String {
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:{kind}", "owner": "thing",
  "motion": {{ "how": "one_hand" }}, "loose": {{ "ever": true }},
  "points": {{ "grip": {{ "role": "grip", "at_mm": [0, 20, 0] }} }}, "geometry": {{ "bounds_mm": {size:?} }},
  "forms": {{ "take": {{ "who": "anyone", "starts": "act", "needs": [{{ "need": "hand", "free": true }}], "steps": [],
    "effects": [{{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }}] }} }} }}"#
    )
}

/// The shipped entry in `file`.
fn shipped(file: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::read_to_string(root.join(file)).unwrap()
}

const NO: &str = "place-blocked";
const TAKE_AWAY: &str = "next: take it away, then ask again";

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_goes_into_a_place_only_where_nothing_loose_is_in_the_way() {
    let put = |place: &str, kind: &str| PUT.replace("PLACE", place).replace("KIND", kind);
    let desk = DESK
        .replace("PUT_page", &put("page", "test:book"))
        .replace("PUT_leaf", &put("leaf", "test:leaf"));
    let (book, leaf) = (thing("book", [260, 60, 320]), thing("leaf", [260, 60, 320]));
    let kinds = [
        ("desk", desk.as_str()),
        ("book", book.as_str()),
        ("leaf", leaf.as_str()),
    ];
    let things = [
        ("desk", "test:desk", At::Ground(-30, 27)),
        ("one", "test:book", At::Ground(-30, 31)),
        ("two", "test:book", At::Ground(-31, 31)),
        ("three", "test:book", At::Ground(-31, 32)),
        ("leaf", "test:leaf", At::Ground(-32, 31)),
        ("mug", "eden:coffee_mug", At::Ground(-29, 31)),
    ];
    let mut r = room_of("clear-place", &kinds, &things).await;
    // The mug stands in the middle of the top: in the page's place, clear of the one beside it.
    r.done(0, "eden:take", "mug", &[]);
    r.done(0, "eden:walk", "desk", &[]);
    r.set_on(0, "mug", "desk");
    assert_eq!(r.at("mug").y, 1_000_000, "on the desk's top");
    let mug = r.said("mug");
    r.done(0, "test:take", "one", &[]);
    r.refused("test:open", "desk", &[], NO, &mug);
    r.refused("test:open", "desk", &[], NO, TAKE_AWAY);
    r.refused("test:print", "desk", &[], NO, &mug);
    r.holds(0, "one");
    // The world picks the place beside it; with that one taken, it says what is in the way of the other.
    r.done(0, "test:lay", "desk", &[]);
    assert_eq!(r.places()["one"].1, Some(2), "in the place beside");
    r.done(0, "test:take", "two", &[]);
    r.refused("test:lay", "desk", &[], NO, &mug);
    // With a book in the page's place too (the mug was private then, and barred nothing), both are full: the mug, which
    // still reaches into one, is not told to be taken away, as that would open nothing.
    r.set("mug", replica::who_may::F_ACCESS, Value::Uint(2))
        .await;
    r.done(0, "test:open", "desk", &[]);
    r.set("mug", replica::who_may::F_ACCESS, Value::Uint(0))
        .await;
    r.done(0, "test:take", "three", &[]);
    let full = "wait until one is free";
    r.refused("test:lay", "desk", &[], "place.none-free", full);
    // The mug taken away by another Soul, the leaf goes over what lies there.
    r.done(1, "eden:pick_up", "me", &[("thing", "mug")]);
    r.done(0, "test:take", "leaf", &[]);
    r.done(0, "test:cover", "desk", &[]);
    let places = r.places();
    let on = |t: &str| (places[t].0, places[t].1);
    let desk = Some(r.made["desk"]);
    assert_eq!(on("two"), (desk, Some(1)));
    assert_eq!(on("leaf"), (desk, Some(3)));
}

/// The shipped carving bench: its blank taken off, a mug set on its top, then the blank put back.
#[tokio::test(flavor = "multi_thread")]
async fn a_blank_goes_on_the_carving_bench_once_the_mug_is_off_it() {
    let bench = shipped("wood_carving/wood_carving_bench.json");
    let blank = shipped("wood_carving/wooden_blank.json");
    let kinds = [("bench", bench.as_str()), ("blank", blank.as_str())];
    let things = [
        ("bench", "eden:wood_carving_bench", At::Ground(-30, 27)),
        ("blank", "eden:wooden_blank", At::In("bench", 0)),
        ("mug", "eden:coffee_mug", At::Ground(-29, 31)),
    ];
    let mut r = room_of("clear-bench", &kinds, &things).await;
    r.done(0, "eden:take", "mug", &[]);
    r.done(0, "eden:walk", "bench", &[]);
    r.done(0, "eden:take_blank", "bench", &[]);
    r.set_on(0, "mug", "bench");
    let mug = r.said("mug");
    r.refused("eden:set_blank", "bench", &[], NO, &mug);
    r.holds(0, "blank");
    r.done(0, "eden:take", "mug", &[]);
    r.done(0, "eden:set_blank", "bench", &[]);
    assert_eq!(r.places()["blank"].0, Some(r.made["bench"]));
}

/// A blank set down loose on the carving bench bars its place until it is picked up, though its own entry has no form
/// for that: the body's does. What the one who asks could not take away bars nothing, so no place stays shut for good: here a
/// mug that is private.
#[tokio::test(flavor = "multi_thread")]
async fn what_the_asker_cannot_take_away_bars_no_place() {
    let bench = shipped("wood_carving/wood_carving_bench.json");
    let blank = shipped("wood_carving/wooden_blank.json");
    let kinds = [("bench", bench.as_str()), ("blank", blank.as_str())];
    let things = [
        ("bench", "eden:wood_carving_bench", At::Ground(-30, 27)),
        ("spare", "eden:wood_carving_bench", At::Ground(-26, 27)),
        ("blank", "eden:wooden_blank", At::In("bench", 0)),
        ("next", "eden:wooden_blank", At::In("spare", 0)),
        ("mug", "eden:coffee_mug", At::Ground(-29, 31)),
    ];
    let mut r = room_of("cannot-take", &kinds, &things).await;
    r.done(0, "eden:take_blank", "bench", &[]);
    r.set_on(0, "blank", "bench");
    r.done(0, "eden:take_blank", "spare", &[]);
    r.holds(0, "next");
    let loose = r.said("blank");
    r.refused("eden:set_blank", "bench", &[], NO, &loose);
    r.done(1, "eden:pick_up", "me", &[("thing", "blank")]);
    r.holds(1, "blank");
    r.done(0, "eden:set_blank", "bench", &[]);
    assert_eq!(r.places()["next"].0, Some(r.made["bench"]));
    // The same mug bars the place while anyone may take it, and does not once it is kept from the Soul.
    r.done(0, "eden:take", "mug", &[]);
    r.done(0, "eden:walk", "spare", &[]);
    r.set_on(0, "mug", "spare");
    r.done(0, "eden:take_blank", "bench", &[]);
    let mug = r.said("mug");
    r.refused("eden:set_blank", "spare", &[], NO, &mug);
    r.set("mug", replica::who_may::F_ACCESS, Value::Uint(2))
        .await;
    let take = r.act(0, "eden:take", "mug", &[]);
    assert_ne!(take.kind, 1, "a private mug is not taken: {take:?}");
    r.done(0, "eden:set_blank", "spare", &[]);
    assert_eq!(r.places()["next"].0, Some(r.made["spare"]));
}

/// The shipped sawhorse has three places on its top. With a mug set down loose in the middle, two more put on it go to
/// its two ends, and the body stands where it reaches the place its mug goes to. So it is too while the loose one is
/// private, so that nobody else may take it away. The next has the middle alone left, and is told what lies there.
/// Before, the second was refused, or went into the private one.
#[tokio::test(flavor = "multi_thread")]
async fn a_thing_goes_to_the_next_place_where_something_loose_lies_in_the_first() {
    let sawhorse = shipped("furniture/sawhorse.json");
    let things = [
        ("sawhorse", "eden:sawhorse", At::Ground(-30, 27)),
        ("loose", "eden:coffee_mug", At::Ground(-29, 31)),
        ("one", "eden:coffee_mug", At::Ground(-31, 31)),
        ("two", "eden:coffee_mug", At::Ground(-31, 30)),
        ("three", "eden:coffee_mug", At::Ground(-29, 30)),
    ];
    let kinds = [("sawhorse", sawhorse.as_str())];
    let mut r = room_of("next-place", &kinds, &things).await;
    r.done(0, "eden:take", "loose", &[]);
    r.done(0, "eden:walk", "sawhorse", &[]);
    r.set_on(0, "loose", "sawhorse");
    let middle = r.at("loose");
    for (mug, x) in [("one", -625_000), ("two", 625_000)] {
        r.walk(0, -30, 30);
        r.done(0, "eden:take", mug, &[]);
        r.done(0, "eden:put_on", "sawhorse", &[]);
        assert_eq!(r.places()[mug].0, Some(r.made["sawhorse"]), "{mug}");
        assert_eq!(r.at(mug).x, x, "{mug}: from the middle of the top");
    }
    // The walk of the form goes to the stand before the middle, out of an arm of that end: it was led to the end's own.
    let feet = r.feet(0);
    let [here, before] = [625_000, 0].map(|x| feet.apart(v3(x - 30 * M, 0, 27_750_000)));
    assert!(here < 400_000 && before > 400_000, "{feet:?}");
    // The same again with the loose one private.
    r.done(0, "eden:take_off", "sawhorse", &[("thing", "two")]);
    r.holds(0, "two");
    r.set("loose", replica::who_may::F_ACCESS, Value::Uint(2))
        .await;
    r.done(0, "eden:put_on", "sawhorse", &[]);
    assert_eq!(r.places()["two"].0, Some(r.made["sawhorse"]));
    assert_eq!(r.at("two").x, 625_000, "clear of the private one");
    r.set("loose", replica::who_may::F_ACCESS, Value::Uint(0))
        .await;
    r.walk(0, -30, 30);
    r.done(0, "eden:take", "three", &[]);
    let loose = r.said("loose");
    r.refused("eden:put_on", "sawhorse", &[], NO, &loose);
    r.holds(0, "three");
    assert_eq!(r.at("loose"), middle, "never moved");
}
