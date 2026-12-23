//! Served: a place that states how much room it has, and names no kinds, takes only what stands in it, turned a quarter if
//! need be. A place that names its kinds takes them whatever their size. What stands in a place already, however large,
//! stays, and can be taken out; putting it back is asked as any put is.
use super::named_things::{At, room_of};
use super::*;

/// A made-up rack: `low` and `high` name no kinds (`low` is wider than deep), `kept` names the crate, which is larger.
const RACK: &str = r#"{ "format": "souls-entry/1", "kind": "test:rack", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "slots": {
    "low": { "admits": "thing", "most": 1, "at_mm": [-300, 700, 200], "fits_mm": [400, 300, 200], "stand": "front" },
    "high": { "admits": "thing", "most": 1, "at_mm": [300, 700, 200], "fits_mm": [600, 600, 600], "stand": "front" },
    "kept": { "admits": "thing", "kinds": ["test:crate"], "most": 1, "at_mm": [0, 700, 200],
      "fits_mm": [100, 100, 100], "stand": "front" } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [1000, 900, 600] },
  "forms": {
    "take_off": { "who": "anyone", "starts": "act",
      "takes": { "thing": { "type": "thing", "select": { "of": "things", "in": "this", "anchor": "me",
        "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "hand", "free": true }], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "actor_hand", "event": "taken" }] },
    "put_low": PUT_low, "put_high": PUT_high, "put_kept": PUT_kept } }"#;
const PUT: &str = r#"{ "who": "anyone", "starts": "act",
  "takes": { "thing": { "type": "thing", "select": { "of": "things", "in": "held", "anchor": "me",
    "order": "nearest", "rank": 1 } } },
  "needs": [{ "need": "held_by_actor", "thing": { "arg": "thing" } }],
  "steps": [{ "step": "walk_to", "point": "front" }],
  "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "PLACE", "event": "put" }] }"#;

/// A made-up thing of one hand, `size` mm.
fn thing(kind: &str, size: [i64; 3]) -> String {
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:{kind}", "owner": "thing",
  "motion": {{ "how": "one_hand" }}, "loose": {{ "ever": true }},
  "points": {{ "grip": {{ "role": "grip", "at_mm": [0, 50, 0] }} }}, "geometry": {{ "bounds_mm": {size:?} }},
  "forms": {{ "take": {{ "who": "anyone", "starts": "act", "needs": [{{ "need": "hand", "free": true }}], "steps": [],
    "effects": [{{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }}] }} }} }}"#
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_place_that_names_no_kinds_takes_what_stands_in_it() {
    let put = |place: &str| PUT.replace("PLACE", place);
    let rack = ["low", "high", "kept"]
        .iter()
        .fold(RACK.to_owned(), |r, p| {
            r.replace(&format!("PUT_{p}"), &put(p))
        });
    // `turned` stands in `low` a quarter turned; `crate` is too high for it; `lying` would go in only on its side.
    let (turned, crate_, lying) = (
        thing("turned", [180, 200, 390]),
        thing("crate", [350, 350, 350]),
        thing("lying", [190, 390, 190]),
    );
    let kinds = [
        ("rack", rack.as_str()),
        ("turned", turned.as_str()),
        ("crate", crate_.as_str()),
        ("lying", lying.as_str()),
    ];
    let mut r = room_of(
        "room-in-a-place",
        &kinds,
        &[
            ("rack", "test:rack", At::Ground(-30, 27)),
            ("shelf", "eden:swap_shelf", At::Ground(-32, 27)),
            ("big", "test:crate", At::In("rack", 0)),
            ("turned", "test:turned", At::Ground(-30, 31)),
            ("lying", "test:lying", At::Ground(-31, 31)),
            ("mug", "eden:coffee_mug", At::Ground(-29, 31)),
        ],
    )
    .await;
    // What stood in too small a place stayed there; it comes out, and does not go back.
    r.done(0, "test:take_off", "rack", &[("thing", "big")]);
    let no = "child-not-admitted";
    let low = "it is 350 wide, 350 high and 350 deep mm, and there is room for 400 wide, 300 high and 200 deep mm";
    r.refused("test:put_low", "rack", &[], no, low);
    r.refused("eden:leave", "shelf", &[], no, "there is room for 300 wide");
    r.holds(0, "big");
    // A larger place takes it, and one that names its kind, whatever the size.
    r.done(0, "test:put_high", "rack", &[]);
    r.done(0, "test:take_off", "rack", &[("thing", "big")]);
    r.done(0, "test:put_kept", "rack", &[]);
    r.done(0, "test:take", "lying", &[]);
    r.refused("test:put_low", "rack", &[], no, "390 high");
    r.done(0, "hands:set-down", "lying", &[]);
    r.done(0, "test:take", "turned", &[]);
    r.done(0, "test:put_low", "rack", &[]);
    r.done(0, "eden:take", "mug", &[]);
    r.done(0, "eden:leave", "shelf", &[]);
    let places = r.places();
    let at = |t: &str| (places[t].0, places[t].1);
    assert_eq!(at("turned"), (Some(r.made["rack"]), Some(1)));
    assert_eq!(at("big"), (Some(r.made["rack"]), Some(3)));
    assert_eq!(at("mug").0, Some(r.made["shelf"]));
}

/// What is too large for a place is refused where the Soul stands: it is not sent there to hear it (#10088). What has room
/// is walked there. On the made-up rack, whose refusal is told ahead (#9972), and on the display case as it ships, whose glass
/// is 270 mm above its shelf and whose refusal comes from the choice of a free place (#8745).
#[tokio::test(flavor = "multi_thread")]
async fn what_has_no_room_is_refused_before_the_walk() {
    let put = PUT.replace("PLACE", "low");
    let rack = ["low", "high", "kept"]
        .iter()
        .fold(RACK.to_owned(), |r, p| r.replace(&format!("PUT_{p}"), &put));
    let (over, under) = (
        thing("over", [150, 290, 150]),
        thing("under", [150, 260, 150]),
    );
    let crate_ = thing("crate", [350, 350, 350]);
    let kinds = [
        ("rack", rack.as_str()),
        ("over", over.as_str()),
        ("under", under.as_str()),
        ("crate", crate_.as_str()),
    ];
    // The things lie by the Soul, at (-30, 30); the rack and the case are 6 m away.
    let mut r = room_of(
        "refused-before-the-walk",
        &kinds,
        &[
            ("rack", "test:rack", At::Ground(-30, 24)),
            ("case", "eden:display_case", At::Ground(-33, 24)),
            ("crate", "test:crate", At::Ground(-30, 31)),
            ("over", "test:over", At::Ground(-29, 31)),
            ("under", "test:under", At::Ground(-31, 31)),
        ],
    )
    .await;
    let far = |a: Vec3, b: Vec3| (a.x - b.x).abs() + (a.z - b.z).abs();
    // (the rack's act names its place, the case's takes the nearest free one that has room)
    for (big, on, verb, says) in [
        ("crate", "rack", "test:put_low", "300 high"),
        ("over", "case", "eden:put_on", "no place of"),
    ] {
        r.done(0, "test:take", big, &[]);
        let stood = r.stands(0);
        r.refused(verb, on, &[], "child-not-admitted", says);
        r.holds(0, big);
        assert_eq!(r.stands(0), stood, "{big}: it stays where it stood");
        r.done(0, "hands:set-down", big, &[]);
        // The same act, with a thing that has room: now it does walk there.
        r.done(0, "test:take", "under", &[]);
        let from = r.stands(0);
        r.done(0, verb, on, &[]);
        assert_eq!(r.places()["under"].0, Some(r.made[on]));
        let went = far(r.stands(0).1, from.1);
        assert!(went > 3 * M, "{on}: it walked {went} µm");
        // (taken off again, and back to the others with it)
        let off = if on == "rack" {
            "test:take_off"
        } else {
            "eden:take_off"
        };
        r.done(0, off, on, &[]);
        r.walk(0, -30, 30);
        r.done(0, "hands:set-down", "under", &[]);
    }
}

/// A world whose display case still says 400 takes the 270 of a release (#10088): what is 290 high in it stays and comes
/// out, and is then refused as any other is; what has room goes in.
#[tokio::test(flavor = "multi_thread")]
async fn a_running_worlds_place_takes_a_smaller_size_and_keeps_what_stands_in_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let new = std::fs::read_to_string(root.join("furniture/display_case.json")).unwrap();
    let high = |h: u32| format!("200,\n        {h},\n        400");
    assert_eq!(new.matches(&high(270)).count(), 6, "the case as it ships");
    let old = new.replace(&high(270), &high(400));
    let over = thing("over", [150, 290, 150]);
    let under = thing("under", [150, 260, 150]);
    let mut r = room_of(
        "a-smaller-size",
        &[
            ("display_case", old.as_str()),
            ("over", over.as_str()),
            ("under", under.as_str()),
        ],
        &[
            ("case", "eden:display_case", At::Ground(-30, 27)),
            ("over", "test:over", At::Ground(-30, 31)),
            ("under", "test:under", At::Ground(-31, 31)),
        ],
    )
    .await;
    r.done(0, "test:take", "over", &[]);
    r.done(0, "eden:put_on", "case", &[]);
    let before = r.places();
    assert_eq!(before["over"].0, Some(r.made["case"]), "400 let it in");

    let said = r.upgraded("display_case.json", &new);
    assert!(said.contains("change eden:display_case "), "{said}");
    assert!(!said.contains("kept: entries."), "held: {said}");
    assert_eq!(r.places(), before, "all is where it was");

    r.done(0, "eden:take_off", "case", &[("thing", "over")]);
    r.holds(0, "over");
    r.refused(
        "eden:put_on",
        "case",
        &[],
        "child-not-admitted",
        "no place of",
    );
    r.walk(0, -30, 30);
    r.done(0, "hands:set-down", "over", &[]);
    r.done(0, "test:take", "under", &[]);
    r.done(0, "eden:put_on", "case", &[]);
    assert_eq!(r.places()["under"].0, Some(r.made["case"]));
}
