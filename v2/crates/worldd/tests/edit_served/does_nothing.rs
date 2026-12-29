//! Served, #11112: an act of a creator's own kind does what it says or is refused as the kind is defined. One with `stages`
//! runs them with its arguments; one with a word the world does not know, or with nothing to do, is refused, told
//! which word it was and what to write. A kind the world starts with isn't asked, nor is one a creator defined before
//! this rule (that one is `act_words`' own test).
use super::named_things::{At, Room, room_of};
use super::*;

const DONE: u64 = 28;
const PRESSED: u64 = 29;
const POURED: u64 = 30;

/// A press whose one act is `act`.
fn press(kind: &str, act: &str) -> String {
    let set = |field: &str| format!(r#"[{{"change": "set", "field": "{field}", "to": true}}]"#);
    let act = act
        .replace("PRESSED", &set("pressed"))
        .replace("POURED", &set("poured"));
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "{kind}", "owner": "thing",
  "motion": {{ "how": "fixed" }}, "loose": {{ "ever": true }},
  "state": {{
    "done": {{ "n": 28, "type": "int", "unit": "count", "default": 0, "audience": {{ "rule": "everyone" }} }},
    "pressed": {{ "n": 29, "type": "bool", "default": false, "audience": {{ "rule": "everyone" }} }},
    "poured": {{ "n": 30, "type": "bool", "default": false, "audience": {{ "rule": "everyone" }} }} }},
  "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 }} }},
  "geometry": {{ "bounds_mm": [600, 900, 600] }}, "text": {{ "name": "press" }},
  "forms": {{ "work": {act} }} }}"#
    )
}

/// Pressed at the press, then poured at the thing named: the second stage's walk is to the argument.
const IN_STAGES: &str = r#"{ "who": "anyone", "starts": "act", "takes": { "at": { "type": "thing" } }, "needs": [],
  "stage": "done", "stages": [
    { "steps": [{ "step": "walk_to", "point": "front" }], "effects": PRESSED },
    { "steps": [{ "step": "walk_to", "point": { "arg": "at" } }], "effects": POURED }] }"#;
/// The same act as a slip has it.
const SLIPPED: &str =
    r#"{ "who": "anyone", "starts": "act", "stepps": [{ "step": "walk_to", "point": "front" }] }"#;

fn field(r: &Room, thing: &str, field: u64) -> Option<Value> {
    let copy = served_copy(&r.w).0;
    let tree = copy.tree();
    let n = tree.node(tree.handle(r.made[thing]).unwrap()).unwrap();
    n.fields().get(&field).cloned()
}

#[tokio::test(flavor = "multi_thread")]
async fn i11112_an_act_in_stages_does_them_with_its_argument() {
    let (press_, slip, jar) = (
        press("test:press", IN_STAGES),
        press("test:slip", SLIPPED),
        press("test:jar", r#"{ "who": "anyone", "effects": PRESSED }"#),
    );
    let mut r = room_of(
        "staged-arg",
        &[
            ("press", press_.as_str()),
            ("slip", slip.as_str()),
            ("jar", jar.as_str()),
        ],
        &[
            ("press", "test:press", At::Ground(-30, 27)),
            ("jar", "test:jar", At::Ground(-24, 27)),
            ("slip", "test:slip", At::Ground(-36, 27)),
        ],
    )
    .await;
    let began = r.feet(0);
    r.done(0, "test:work", "press", &[("at", "jar")]);
    let yes = Some(Value::Uint(1));
    assert_eq!(field(&r, "press", PRESSED), yes, "the first stage's effect");
    assert_eq!(field(&r, "press", POURED), yes, "the last stage's effect");
    assert!(
        matches!(field(&r, "press", DONE), None | Some(Value::Uint(0))),
        "all its stages are done: {:?}",
        field(&r, "press", DONE)
    );
    let (feet, jar) = (r.feet(0), r.at("jar"));
    let off = |a: Vec3| (a.x - jar.x).abs().max((a.z - jar.z).abs());
    assert!(
        off(feet) < 2 * M && off(began) > 4 * M,
        "it walked to the jar: {began:?} {feet:?} {jar:?}"
    );

    // Named wrongly or not at all it's refused, and nothing is done.
    let got = r.act(1, "test:work", "press", &[]);
    assert!(got.kind != 1 && got.reason == "arg-missing", "{got:?}");

    // One of the kinds this world starts with has a slip: it starts again with it, and its other kinds act as ever.
    r.again(|_| {});
    assert_eq!(field(&r, "press", POURED), yes, "kept across a restart");
    r.done(1, "test:work", "jar", &[]);
}

#[tokio::test(flavor = "multi_thread")]
async fn i11112_an_act_that_would_do_nothing_is_refused_as_its_kind_is_defined() {
    let mut r = room_of("no-act", &[], &[]).await;
    for (act, says) in [
        (
            SLIPPED,
            r#"forms.work.stepps: this world does not know the word "stepps"; did you mean "steps"?"#,
        ),
        (
            r#"{ "who": "anyone", "takes": { "at": { "type": "thing" } }, "efects": POURED }"#,
            r#"did you mean "effects"?"#,
        ),
        (
            r#"{ "who": "anyone", "steps": [], "effects": [] }"#,
            "forms.work: this act would do nothing",
        ),
        (
            r#"{ "who": "anyone", "stage": "done", "stages": [{ "steps": [{ "step": "walk_to", "point": "nowhere" }] }] }"#,
            "point-unknown: work: nowhere",
        ),
        (
            r#"{ "who": "anyone", "stage": "done", "stages": [{ "steps": [{ "step": "wlak_to", "point": "front" }] }] }"#,
            "steps.0.step.wlak_to: this world does not know this step; it knows walk_to",
        ),
    ] {
        let got = r.define(&press("yard:press", act)).await;
        assert_eq!(got.reason, "kind.invalid", "{act}: {got:?}");
        assert!(got.detail.contains(says), "{act}: {got:?}");
    }
    let got = r.define(&press("yard:press", IN_STAGES)).await;
    assert_eq!(got.kind, 1, "{got:?}");
}

/// A duel for two, a creator's own activity: its one act is the first side's.
fn duel(act: &str) -> String {
    let link = |n: u8| {
        format!(
            r#"{{ "n": {n}, "from": "body", "most": 1, "audience": {{ "rule": "everyone" }} }}"#
        )
    };
    let role = r#"{ "need": "required", "places": { "in": "here", "within_mm": 12000 } }"#;
    let more = format!(
        r#""links": {{ "first": {}, "second": {} }}, "roles": {{ "first": {role}, "second": {role} }}, "forms""#,
        link(1),
        link(2)
    );
    press(
        "yard:duel",
        &act.replace(r#""anyone""#, r#"{ "link": "first" }"#),
    )
    .replace("\"forms\"", &more)
}

/// The activity kind of `plain` as the world serves it once it is defined, as an intent names it.
fn own_activity(w: &Seeded, plain: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let text = std::fs::read_to_string(w.dir.join("activities.json")).unwrap_or_default();
        let served = json::parse(&text).ok().and_then(|all| {
            let mut rows = all.get("activities")?.arr()?.iter();
            let row = rows.find(|a| a.get("kind").and_then(json::Value::str) == Some(plain))?;
            row.get("name")?.str().map(str::to_owned)
        });
        if let Some(full) = served {
            let (plain, hex) = full.split_once('@').unwrap();
            return Value::Array(vec![
                Value::Text(Name::new(plain).unwrap()),
                Value::Bytes(from_hex(hex).unwrap()),
            ]);
        }
        assert!(Instant::now() < end, "{plain} is served");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// No thing to work at but an activity of a creator's own, defined as the world runs: its act is held to the same.
#[tokio::test(flavor = "multi_thread")]
async fn i11112_an_act_of_a_creators_own_activity_does_what_it_says_too() {
    let mut r = room_of("own-activity", &[], &[]).await;
    let got = r.define(&duel(SLIPPED)).await;
    assert_eq!(got.reason, "kind.invalid", "{got:?}");
    assert!(got.detail.contains(r#"did you mean "steps"?"#), "{got:?}");

    let (duel, jar) = (
        duel(IN_STAGES),
        press("yard:jar", r#"{ "who": "anyone", "effects": PRESSED }"#),
    );
    for record in [&duel, &jar] {
        let got = r.define(record).await;
        assert_eq!(got.kind, 1, "{got:?}");
    }
    r.place("duel", &duel, -29, 27).await;
    r.place("jar", &jar, -24, 27).await;
    let refused = r.act(0, "yard:work", "duel", &[("at", "jar")]);
    assert_eq!(refused.reason, "not-permitted", "no side yet: {refused:?}");

    let kind = own_activity(&r.w, "yard:duel");
    let other = body_of(&r.w, r.w.souls[1]);
    let at = r.made["duel"];
    let side = Value::Text(Name::new("yard:first").unwrap());
    let offer = BTreeMap::from([
        (1, kind),
        (2, side),
        (3, Value::Array(vec![other.to_value()])),
    ]);
    let got = r.hands[0].act("activity:offer", at, offer);
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let activity = created_by(&r.w, &got.entries, "yard:duel_activity@");
    let got = r.hands[1].act("activity:accept", activity, BTreeMap::new());
    assert_eq!(got.kind, 1, "accepted: {got:?}");

    r.done(0, "yard:work", "duel", &[("at", "jar")]);
    let yes = Some(Value::Uint(1));
    assert_eq!(field(&r, "duel", PRESSED), yes, "the first stage's effect");
    assert_eq!(field(&r, "duel", POURED), yes, "the last stage's effect");
}
