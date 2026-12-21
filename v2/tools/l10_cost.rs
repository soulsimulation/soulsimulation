//! TRIAL BRANCH ONLY, never merged (#9226): what the sync thread, the public stream and the view hub do with a thing
//! hidden in Eden 2026, 50 nodes writing a field that holds ids each round.
use super::*;
use crate::closed::Withhold;
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest, TransferRec};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::sync::{Records, Served, Source};
use replica::world_model::Audience;
use std::time::Instant;

fn entries_in(dir: &std::path::Path, out: &mut Vec<(String, String, replica::rules::json::Value)>) {
    let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            entries_in(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&p).unwrap();
            let Ok(v) = replica::rules::json::parse(&text) else { continue };
            if v.get("format").and_then(|f| f.str()) == Some("souls-entry/1")
                && let Some(k) = v.get("kind").and_then(|k| k.str())
            {
                out.push((k.to_owned(), text, v.clone()));
            }
        }
    }
}

fn said_words(us: Vec<f64>) { said("answers: one refusal's words", us); }

fn said(what: &str, mut us: Vec<f64>) {
    us.sort_by(f64::total_cmp);
    let at = |p: usize| us[(us.len() * p / 100).min(us.len() - 1)];
    println!("COST {what}: n {} p50 {:.0} p99 {:.0} max {:.0} us", us.len(), at(50), at(99), us[us.len() - 1]);
}

#[test]
#[ignore = "a trial"]
fn l10_cost() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let mut found: Vec<(String, String, replica::rules::json::Value)> = Vec::new();
    entries_in(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds")), &mut found);
    let kinds: Vec<_> = found.iter().map(|(k, _, v)| (k.clone(), v.clone())).collect();
    let texts: Vec<_> = found.iter().map(|(k, t, _)| (k.clone(), t.clone())).collect();
    let prepared = crate::courses::facts(&text, &kinds, |_| {}).unwrap();
    let im = import_eden::load_with(&prepared, &texts).unwrap();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let mut tree = im.tree;
    tree.chunk_children(true);
    let closed = Closed::of(&kinds);
    let ground = im.nodes["ground"];
    let kids: Vec<Id> = tree.children(tree.handle(ground).unwrap()).unwrap().iter().map(|h| tree.node(*h).unwrap().id()).collect();
    let is_closed = |t: &replica::tree::Tree, id: &Id| closed.holds(t, *id);
    let chest = *kids.iter().find(|k| is_closed(&tree, k)).expect("a closed thing on the ground");
    let open: Vec<Id> = kids.iter().filter(|k| !is_closed(&tree, k)).copied().collect();
    let hid = open[60];
    println!("COST world: {} on the ground, {} closed there, {} hidden at the start", kids.len(), kids.len() - open.len(), closed.hidden(&tree).len());
    let entry = |node: Id, change: Change| Effect {
        envelope: Envelope { sequence: 0, at: 0, cause: Cause::World, actor: Actor::World, audience: Audience::Everyone, node },
        body: Body::Changes(vec![ChangeRec { change, rest: Rest::new() }]),
        events: None,
        rest: Rest::new(),
    };
    let transfer = Id::new(replica::ids::Scope([0x92; 16]), 1).unwrap();
    let moved = |node: Id, rec| Effect { body: Body::Transfer(rec), ..entry(node, Change::Remove { node }) };
    let part = |first: u64, mut es: Vec<Effect>| {
        for (n, e) in (first..).zip(&mut es) { e.envelope.sequence = n; }
        let es = es.iter().map(Effect::to_value).collect();
        Part::read(&encode(&Value::Map(BTreeMap::from([(1, Value::Bytes(header.hash().to_bytes())), (2, Value::Array(es))]))).unwrap()).unwrap()
    };
    let us = |t: Instant| t.elapsed().as_secs_f64() * 1e6;
    let mut kept = Records::default();
    kept.keep(&tree.seal().unwrap());
    let mut w = Withhold::new(closed.clone());
    let into = Pose { frame: Frame { node: chest, slot: None }, position: Vec3::ZERO, orientation: Quat::IDENTITY, support: Support::Surface { surface: chest, height: 0 } };
    let p = part(tree.next(), vec![
        entry(open[0], Change::Set { node: open[0], field: 201, to: Value::Array(vec![Value::Array(vec![hid.to_value(), Value::Uint(1)])]), by: None }),
        moved(hid, TransferRec::Leave { transfer, node: hid, lineage: header.lineage, zone: header.zone, pose: into }),
        moved(chest, TransferRec::Arrive { transfer, carried: Vec::new() }),
    ]);
    tree.apply(&header, &p).unwrap();
    kept.keep(&tree.seal().unwrap());
    println!("COST hidden now: {}", closed.hidden(&tree).len());
    let asker = Some(Actor::Soul(open[1]));
    let (mut apply, mut follow, mut copy, mut all, mut hub, mut first) = (vec![], vec![], vec![], vec![], vec![], 0.0);
    let mut inside = crate::closed::Inside::new(&closed);
    inside.seed(&tree);
    for k in 0..600usize {
        let es = (0..50).map(|i| {
            let node = open[(i * 7) % open.len()];
            let names = open[(i * 13 + k) % open.len()];
            entry(node, Change::Set { node, field: 202, to: Value::Array(vec![Value::Array(vec![names.to_value(), Value::Uint(k as u64)])]), by: None })
        }).collect();
        let p = part(tree.next(), es);
        let t0 = Instant::now();
        tree.apply(&header, &p).unwrap();
        kept.keep(&tree.seal().unwrap());
        let a = us(t0);
        let t = Instant::now();
        w.applied(&tree, &p);
        let f = us(t);
        let t = Instant::now();
        let mut read = |h: &[u8]| Served { tree: &tree, records: &kept }.records(&[h.to_vec()]).ok().and_then(|mut v| v.pop());
        w.prepare(&tree, tree.next(), asker, &mut read);
        let c = us(t);
        if k == 0 { first = a + f + c; println!("COST first copy: {c:.0} us"); continue; }
        apply.push(a); follow.push(f); copy.push(c); all.push(a + f + c);
        let t = Instant::now();
        for e in &p.effects { let about = inside.apply_about(e).unwrap_or_default(); let _ = NAMED; }
        hub.push(us(t));
    }
    println!("COST first round: {first:.0} us");
    said("sync: apply and seal", apply);
    said("sync: follow the part", follow);
    said("sync: one Soul's copy", copy);
    said("sync: the whole round", all);
    said("view hub: 50 entries", hub);
    // A refusal's words that say an id: only the branch reads them.
    let kept = CONTAINERS;
    let _ = &kept;
    let mut words = vec![];
    for i in 0..600usize {
        let id = open[(i * 31) % open.len()];
        let said = format!("{} is taken by {}", replica::world_model::show(id), replica::world_model::show(hid));
        let t = Instant::now();
        let out: Option<String> = UNSAID;
        words.push(us(t));
        assert!(out.is_none_or(|o| o.contains("something you cannot see")));
    }
    said_words(words);
    let mut whole = vec![];
    for _ in 0..40 { let t = Instant::now(); let s = shown(&header, SHOWN, &tree).unwrap(); whole.push(us(t)); drop(s); }
    said("public: the whole state", whole);
}
