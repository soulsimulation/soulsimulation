//! #11000: a Soul that sat, knelt, lay or leaned and walks off is recorded as standing from its first step, by the world,
//! once; a walk that is refused, a passenger's ride and an act done in that posture leave it as it is.
//!
//! `cargo test -p worldd --test join walked_off -- --nocapture`.
use super::*;

const POSTURE: u64 = 28;

fn plain(v: &Value) -> String {
    match v {
        Value::Text(n) => n.as_str().rsplit(':').next().unwrap_or_default().to_owned(),
        other => panic!("a posture: {other:?}"),
    }
}

/// Every posture `body` was given in the log, in order, each with who caused it: an act (`act`) or the world itself.
fn told(run: &Run, body: Id) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for e in run.log().into_iter().flat_map(|p| p.effects) {
        let by = match e.envelope.cause {
            Cause::World => "world",
            _ => "act",
        };
        if let Body::Changes(cs) = e.body {
            out.extend(cs.into_iter().filter_map(|c| match c.change {
                Change::Set {
                    node, field, to, ..
                } if node == body && field == POSTURE => Some((plain(&to), by)),
                _ => None,
            }));
        }
    }
    out
}

/// What the body is recorded as now.
fn posture(run: &Run, body: Id) -> String {
    let r = replay(run);
    let t = r.tree();
    let n = t.node(t.handle(body).unwrap()).unwrap();
    n.fields().get(&POSTURE).map_or("stand".into(), plain)
}

/// A walk's one parameter: the point on the ground.
fn to(x: i64, z: i64) -> BTreeMap<u64, Value> {
    let int =
        |v: i64| u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint);
    BTreeMap::from([(1, Value::Array(vec![int(x), int(0), int(z)]))])
}

fn walk_to(a: &mut Client, x: i64, z: i64) -> Result<Vec<u64>, String> {
    a.act("eden:walk", Some(ground()), to(x, z))
}

fn born(tag: &str) -> (Run, Client, Id) {
    let (run, mut a) = serve_base(tag);
    a.act(JOIN, None, BTreeMap::new()).expect("Ada joins");
    let body = body_of(&run, ada()).expect("born");
    (run, a, body)
}

#[test]
fn whoever_walks_off_stands_from_the_first_step() {
    let (run, mut a, body) = born("off");
    let s = first_spot();
    for (form, arg, is) in [
        ("sit_down", "spot", "sit"),
        ("kneel", "spot", "kneel"),
        ("lie_down", "spot", "lie"),
        ("lean_on", "support", "lean"),
    ] {
        // on a mat, no seat: the ground under it holds nobody
        let t = if form == "lean_on" { base() } else { mat() };
        a.act(&format!("eden:{form}"), Some(body), thing(arg, t))
            .expect(form);
        assert_eq!(posture(&run, body), is, "{form}");
        // a walk nobody can make leaves it as it was
        let no = walk_to(&mut a, s.x + 900_000_000, s.z);
        println!("{form}: a walk out of the world: {no:?}");
        no.expect_err("nowhere to go");
        assert_eq!(
            posture(&run, body),
            is,
            "{form}: a refused walk changes nothing"
        );
        let before = told(&run, body).len();
        walk_to(&mut a, s.x + 4_000_000, s.z - 1_000_000).expect("walks off");
        let after = told(&run, body);
        println!("{form}: {after:?}");
        assert_eq!(
            after[before..],
            [("stand".to_owned(), "world")],
            "{form}: once, by the world"
        );
        // an act that needs a standing body works right after
        a.act("eden:touch", Some(body), thing("target", base()))
            .expect("touches it");
    }
    run.stop();
}

/// In the very tick of the first step: where the record turns to standing, the body has not yet gone half a metre.
#[test]
fn it_stands_as_the_walk_begins_and_may_sit_down_again() {
    let (run, mut a, body) = born("begins");
    let s = first_spot();
    a.act("eden:lie_down", Some(body), thing("spot", mat()))
        .expect("lies");
    let from = last_at(&run, body);
    walk_to(&mut a, s.x + 4_000_000, s.z - 1_000_000).expect("walks");
    let (mut at, mut stood) = (from, None);
    for p in run.log() {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if b == body {
                    at = pose.position;
                }
            }
        }
        for e in &p.effects {
            if e.envelope.cause == Cause::World
                && let Body::Changes(cs) = &e.body
                && cs.iter().any(|c| matches!(&c.change, Change::Set { node, field: POSTURE, .. } if *node == body))
            {
                stood = Some(flat(at, from));
            }
        }
    }
    println!("recorded as standing {stood:?} µm from where it lay");
    assert!(stood.expect("recorded") < 500_000);
    // by its own act it stands without the world's word, and sits down again at once
    a.act("eden:sit_down", Some(body), thing("spot", mat()))
        .expect("sits");
    a.act("eden:stand", Some(body), BTreeMap::new())
        .expect("stands");
    a.act("eden:sit_down", Some(body), thing("spot", mat()))
        .expect("sits again");
    let all = told(&run, body);
    println!("{all:?}");
    assert_eq!(posture(&run, body), "sit");
    assert_eq!(
        all.iter().filter(|(_, by)| *by == "world").count(),
        1,
        "{all:?}"
    );
    run.stop();
}

/// An act of the family's that gets down on its knees, goes along on them and gets up at its end: three stages. Test
/// only, beside the shipped forms.
pub(super) fn crawls(humanoid: &mut Json) {
    let crawl = r#"{ "who": "anyone", "starts": "act", "takes": { "place": { "type": "thing" } }, "needs": [],
      "stage": "crawling", "stages": [
        { "steps": [{ "step": "wait", "us": 100000 }],
          "effects": [{ "change": "set", "field": "posture", "to": "kneel" }] },
        { "steps": [{ "step": "walk_to", "point": { "arg": "place" } }], "effects": [] },
        { "steps": [{ "step": "wait", "us": 100000 }],
          "effects": [{ "change": "set", "field": "posture", "to": "stand" }] }] }"#;
    let stage = r#"{ "n": 990, "type": "int", "unit": "count", "default": 0, "audience": { "rule": "everyone" } }"#;
    let Json::Obj(entry) = humanoid else {
        panic!("an entry")
    };
    for (k, v) in entry.iter_mut() {
        let Json::Obj(part) = v else { continue };
        match k.as_str() {
            "forms" => part.push(("crawl".to_owned(), parse(crawl).unwrap())),
            "state" => part.push(("crawling".to_owned(), parse(stage).unwrap())),
            _ => {}
        }
    }
}

#[test]
fn an_act_done_on_the_knees_keeps_them_until_it_is_over() {
    let (run, mut a, body) = born("crawl");
    let from = last_at(&run, body);
    a.act("eden:crawl", Some(body), thing("place", base()))
        .expect("crawls");
    // A form with stages is answered before its last stage: up to 20 s for the rise that ends it.
    for _ in 0..200 {
        if told(&run, body).last().is_some_and(|(p, _)| p == "stand") {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let (gone, all) = (flat(from, last_at(&run, body)), told(&run, body));
    println!("crawled {gone} µm: {all:?}");
    assert!(gone > 2_000_000);
    let act = |p: &str| (p.to_owned(), "act");
    assert_eq!(all, [act("kneel"), act("stand")], "never by the world");
    run.stop();
}

/// Stored while its Soul sits: it sits after the restart, and its first walk ends that.
#[test]
fn the_first_walk_after_a_restart_ends_it_too() {
    let store = Mem::with(Vec::new());
    let (run, mut a) = serve_base_on("restart-1", store.clone());
    a.act(JOIN, None, BTreeMap::new()).expect("Ada joins");
    let body = body_of(&run, ada()).expect("born");
    a.act("eden:sit_down", Some(body), thing("spot", mat()))
        .expect("sits");
    run.stop();
    let (run, mut a) = serve_base_on("restart-2", store);
    a.2 = 100;
    assert_eq!(posture(&run, body), "sit", "as it was stored");
    let s = first_spot();
    walk_to(&mut a, s.x + 4_000_000, s.z - 1_000_000).expect("walks off");
    assert_eq!(
        told(&run, body).last(),
        Some(&("stand".to_owned(), "world"))
    );
    a.act("eden:touch", Some(body), thing("target", base()))
        .expect("touches it");
    run.stop();
}

/// A walk cut short by another act: it had begun, so the act that needs a standing body is done.
#[test]
fn a_walk_cut_short_has_ended_it() {
    let (run, mut a, body) = born("short");
    let s = first_spot();
    a.act("eden:sit_down", Some(body), thing("spot", mat()))
        .expect("sits");
    a.send("eden:walk", Some(ground()), to(s.x + 9_000_000, s.z));
    std::thread::sleep(Duration::from_millis(1_500));
    a.send("eden:touch", Some(body), thing("target", base()));
    let last = a.2;
    let touched = loop {
        let (sequence, r) = a.answer();
        println!("answer {sequence}: {r:?}");
        if sequence == last {
            break r;
        }
    };
    touched.expect("touches it");
    let by = |who| told(&run, body).iter().filter(|(_, by)| *by == who).count();
    assert_eq!((by("world"), posture(&run, body)), (1, "stand".to_owned()));
    run.stop();
}
