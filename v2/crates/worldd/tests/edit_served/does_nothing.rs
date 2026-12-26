//! Served, #11112: an act of a creator's own kind does what it says or is refused as the kind is defined. One with `stages`
//! runs them with its arguments; one with a word the world does not know, or with nothing to do, is refused, told
//! which word it was and what to write. A kind a world holds from before stays as it is, and that world starts.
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
        matches!(
            field(&r, "press", DONE),
            None | Some(Value::Uint(0))
        ),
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

    // A world that holds a kind with a slip from before starts with it, and its other kinds act as ever.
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
            "work: ",
        ),
    ] {
        let got = r.define(&press("yard:press", act)).await;
        assert_eq!(got.reason, "kind.invalid", "{act}: {got:?}");
        assert!(got.detail.contains(says), "{act}: {got:?}");
    }
    let got = r.define(&press("yard:press", IN_STAGES)).await;
    assert_eq!(got.kind, 1, "{got:?}");
}
