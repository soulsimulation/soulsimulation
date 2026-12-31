//! Served, #11555: the world's creator has acts tried by a stand-in in a throwaway copy, in a process of its own, and is
//! told what each did or why it was refused, and what began by itself afterwards; the world itself is as it was.
use super::named_things::room_of;
use super::*;
use replica::edit::wire::Asked;

/// A gate opened by two bells rung in order. A bell fades by itself, and the gate falls shut by itself.
const GATE: &str = r#"{ "format": "souls-entry/1", "kind": "yard:gate", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "state": {
    "step": { "n": 28, "type": "int", "unit": "count", "default": 0, "audience": { "rule": "everyone" } },
    "ringing": { "n": 29, "type": "bool", "default": false, "audience": { "rule": "everyone" } },
    "open": { "n": 30, "type": "bool", "default": false, "audience": { "rule": "everyone" } },
    "wound": { "n": 31, "type": "bool", "default": false, "audience": { "rule": "everyone" } },
    "drops": { "n": 32, "type": "int", "unit": "count", "default": 0, "audience": { "rule": "everyone" } } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [600, 900, 600] }, "text": { "name": "gate" },
  "forms": {
    "ring_low": { "who": "anyone", "starts": "act", "needs": [],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "set", "field": "step", "to": 1, "event": "low_rang" },
        { "change": "set", "field": "ringing", "to": true, "event": "low_rings" },
        { "change": "timer", "form": "fade", "after_us": 2000000, "event": "will_fade" }] },
    "fade": { "who": "world", "starts": "timer", "steps": [], "needs": [{ "need": "state", "field": "ringing", "is": true }],
      "effects": [{ "change": "set", "field": "ringing", "to": false, "event": "faded" }] },
    "ring_high": { "who": "anyone", "starts": "act",
      "needs": [{ "need": "state", "field": "step", "at_least": 1, "at_most": 1 }],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "set", "field": "step", "to": 2, "event": "high_rang" }] },
    "open": { "who": "anyone", "starts": "act", "needs": [{ "need": "state", "field": "step", "at_least": 2 }],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "set", "field": "open", "to": true, "event": "opened" },
        { "change": "timer", "form": "shut", "after_us": 5000000, "event": "will_shut" }] },
    "wind": { "who": "anyone", "starts": "act", "needs": [],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "set", "field": "wound", "to": true, "event": "wound" },
        { "change": "timer", "form": "run_down", "after_us": 540000000, "event": "will_run_down" }] },
    "run_down": { "who": "world", "starts": "timer", "steps": [], "needs": [{ "need": "state", "field": "wound", "is": true }],
      "effects": [{ "change": "set", "field": "wound", "to": false, "event": "ran_down" }] },
    "tap": { "who": "anyone", "starts": "act", "needs": [],
      "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "set", "field": "drops", "to": 1, "event": "tapped" },
        { "change": "timer", "form": "drip", "after_us": 90000000, "event": "will_drip" }] },
    "drip": { "who": "world", "starts": "timer", "steps": [], "needs": [{ "need": "state", "field": "drops", "at_least": 1, "at_most": 1 }],
      "effects": [{ "change": "set", "field": "drops", "to": 2, "event": "dripped" },
        { "change": "timer", "form": "drop", "after_us": 100000000, "event": "will_drop" }] },
    "drop": { "who": "world", "starts": "timer", "steps": [], "needs": [{ "need": "state", "field": "drops", "at_least": 2 }],
      "effects": [{ "change": "set", "field": "drops", "to": 3, "event": "dropped" }] },
    "shut": { "who": "world", "starts": "timer", "steps": [], "needs": [{ "need": "state", "field": "open", "is": true }],
      "effects": [{ "change": "set", "field": "open", "to": false, "event": "shut" }] } } }"#;

/// One row of what came of a try: which act, its answer, and what changed.
pub(super) struct Tried {
    act: Option<u64>,
    answer: Option<Got>,
    pub(super) changes: Vec<json::Value>,
    /// How long it is, in seconds of the copy's time.
    long: u64,
}

impl Tried {
    /// `field` as it was set last in this row.
    fn set(&self, field: &str) -> Option<&json::Value> {
        let is = |c: &&json::Value| c.get("field").and_then(json::Value::str) == Some(field);
        self.changes.iter().rev().find(is).and_then(|c| c.get("to"))
    }
}

pub(super) fn rows(told: &Value) -> (Vec<Tried>, BTreeMap<u64, Value>) {
    let Value::Map(f) = told else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = f.get(&2) else {
        panic!("an answer: {told:?}")
    };
    assert_eq!(a.get(&3), Some(&Value::Uint(7)), "what came of it: {a:?}");
    let Some(Value::Map(t)) = a.get(&4) else {
        panic!("told: {a:?}")
    };
    let Some(Value::Array(list)) = t.get(&1) else {
        panic!("rows: {t:?}")
    };
    let row = |r: &Value| {
        let Value::Map(r) = r else { panic!("a row") };
        let Some(Value::Bytes(changes)) = r.get(&5) else {
            panic!("changes: {r:?}")
        };
        let changes = json::parse(std::str::from_utf8(changes).unwrap()).unwrap();
        println!("#11555: act {:?}: {}", r.get(&1), changes.to_json());
        Tried {
            act: match r.get(&1) {
                Some(Value::Uint(n)) => Some(*n),
                _ => None,
            },
            answer: match r.get(&2) {
                Some(Value::Bytes(b)) => Some(read_answer(&decode(b).unwrap().value)),
                _ => None,
            },
            changes: changes.get("changes").unwrap().arr().unwrap().to_vec(),
            long: match (r.get(&3), r.get(&4)) {
                (Some(Value::Uint(from)), Some(Value::Uint(to))) => (to - from) / 1_000_000,
                _ => panic!("from and to: {r:?}"),
            },
        }
    };
    (list.iter().map(row).collect(), t.clone())
}

#[tokio::test(flavor = "multi_thread")]
async fn i11555_acts_are_tried_in_a_copy_and_the_world_is_as_it_was() {
    let mut r = room_of("tryout", &[], &[]).await;
    let got = r.define(GATE).await;
    assert_eq!(got.kind, 1, "{got:?}");
    r.place("gate", GATE, -30, 26).await;
    let gate = r.made["gate"];
    let fields = |r: &super::named_things::Room| {
        let copy = served_copy(&r.w).0;
        let n = copy.tree().node(copy.tree().handle(gate).unwrap()).unwrap();
        n.fields().clone()
    };
    let before = fields(&r);
    let act = |r: &super::named_things::Room, form: &str| {
        let i = Intent {
            actor: Actor::Soul(r.w.souls[0]),
            verb: Name::new(&format!("yard:{form}")).unwrap(),
            target: Some(Target::Node(gate)),
            parameters: BTreeMap::new(),
            sequence: 1,
            basis: basis(r.w.root.scope(), 0),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        encode(&i.to_value()).unwrap()
    };
    let acts = ["ring_high", "ring_low", "ring_high", "open"].map(|f| act(&r, f));
    let began = Instant::now();
    let told = r.ask(&Asked::Try(acts.to_vec(), 1)).await;
    println!("#11555: answered in {:?}", began.elapsed());
    let (rows, told) = self::rows(&told);
    assert_eq!(rows.len(), 5, "four acts, and what began by itself");
    let answer = |k: usize| rows[k].answer.as_ref().expect("an answer");
    assert_eq!(rows[0].act, Some(0));
    assert_eq!(answer(0).kind, 2, "out of its turn: {:?}", answer(0));
    assert!(rows[0].set("step").is_none(), "and nothing was done");
    for k in 1..4 {
        assert_eq!(answer(k).kind, 1, "act {k}: {:?}", answer(k));
    }
    assert_eq!(rows[1].set("step"), Some(&json::Value::Int(1)));
    assert_eq!(rows[2].set("step"), Some(&json::Value::Int(2)));
    let yes = |v: Option<&json::Value>| v.map(json::Value::to_json);
    let (on, off) = (["true", "1"], ["false", "0"]);
    let is =
        |v: Option<&json::Value>, one: [&str; 2]| yes(v).is_some_and(|v| one.contains(&v.as_str()));
    assert!(is(rows[3].set("open"), on), "opened");
    assert!(rows[4].act.is_none() && rows[4].answer.is_none());
    assert!(is(rows[4].set("open"), off), "it fell shut by itself");
    assert_eq!(
        told.get(&4),
        Some(&Value::Uint(0)),
        "all was seen, however far this machine got: {:?} µs",
        told.get(&2)
    );
    assert_eq!(fields(&r), before, "the world's own gate is as it was");

    // What begins nine minutes later is seen, and then it is still; a slow machine says that its time was up before it.
    let told = r.ask(&Asked::Try(vec![act(&r, "wind")], 1)).await;
    let (rows, told) = self::rows(&told);
    let seen = is(rows[1].set("wound"), off);
    println!("#11555: ran down {seen}, {:?} µs", told.get(&2));
    assert_eq!(told.get(&4), Some(&Value::Uint(u64::from(!seen))));
    let (whole, still, time) = (Value::Uint(0), Value::Uint(1), Value::Uint(2));
    match told.get(&6) {
        // (a minute after it, the ten minutes are nearly over: either way it was seen)
        Some(why) if *why == whole || *why == still => assert!(seen, "{} s", rows[1].long),
        why => assert_eq!(why, Some(&time), "it never stops before it"),
    }

    // Drops with more than a still minute between them: each is waited for, and a minute after the last it ends.
    let told = r.ask(&Asked::Try(vec![act(&r, "tap")], 1)).await;
    let (rows, told) = self::rows(&told);
    println!("#11555: drops, {} s, {:?}", rows[1].long, told.get(&6));
    if told.get(&6) == Some(&time) {
        assert!(rows[1].long < 260, "slow, or it would have ended");
    } else {
        assert_eq!(told.get(&6), Some(&still));
        assert_eq!(rows[1].set("drops"), Some(&json::Value::Int(3)));
        assert!((248..=265).contains(&rows[1].long), "{} s", rows[1].long);
        assert_eq!(told.get(&4), Some(&Value::Uint(0)));
    }

    // A bell fades and nothing more is to come: it says that it looked for about a minute, not ten.
    let told = r.ask(&Asked::Try(vec![act(&r, "ring_low")], 1)).await;
    let (rows, told) = self::rows(&told);
    println!("#11555: a bell, {} s, {:?}", rows[1].long, told.get(&6));
    if told.get(&6) != Some(&time) {
        assert_eq!(told.get(&6), Some(&still));
        assert!((60..=75).contains(&rows[1].long), "{} s", rows[1].long);
        assert!(is(rows[1].set("ringing"), off), "it faded by itself");
    }

    // Two times over, and an act of a thing that isn't there.
    let told = r.ask(&Asked::Try(vec![act(&r, "ring_low")], 2)).await;
    assert_eq!(self::rows(&told).0.len(), 3);
    let mut gone = Intent::read(&act(&r, "open")).unwrap();
    gone.target = Some(Target::Node(Id::new(gate.scope(), 9_999_999).unwrap()));
    let gone = encode(&gone.to_value()).unwrap();
    let got = read_answer(&r.ask(&Asked::Try(vec![gone], 1)).await);
    assert_eq!((got.kind, got.reason.as_str()), (2, "try.no-thing"));
    // One at a time: the second of two is told to ask again, and the first is answered all the same.
    let ring = Asked::Try(vec![act(&r, "ring_low")], 1);
    let [busy, told] = r.ask_twice(&ring).await;
    let busy = read_answer(&busy);
    assert_eq!((busy.kind, busy.reason.as_str()), (2, "try.busy"));
    assert_eq!(self::rows(&told).0.len(), 2);
    // Nobody but the world's creator has anything tried.
    let words = replica::edit::wire::parameters_of(&ring);
    r.hands[0].send_to(replica::edit::wire::VERB, None, words);
    let got = super::socket_end(&mut r.hands[0].s);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.not-the-creator"));
    // A Soul stands where it stood, and its own act does what the copy said.
    r.done(0, "yard:ring_low", "gate", &[]);
    assert_ne!(fields(&r), before);
}
