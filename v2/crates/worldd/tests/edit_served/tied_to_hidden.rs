//! #9211, served: a sign with a level of its own is tied by an act to a thing in a closed container, by the Soul who
//! sees into it. The level goes back to its default with the tie, so everyone else, another Soul's own copy and the
//! public page alike, finds a sign at its default and no tie, and is told nothing that names the thing.
use super::closed_links::Client;
use super::closed_public::{entries, entry_of, has, stream_past, watch};
use super::*;
use replica::stream::{StreamPart, public::PublicPlayer};

/// The sign's one field, its level.
const LEVEL: u64 = 28;

/// A kind of this test's own: a sign that follows a thing, or has a level.
const SIGN: &str = r#"{ "format": "souls-entry/1", "kind": "eden:a_sign", "owner": "thing",
  "state": { "level": { "n": 28, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9,
    "audience": { "rule": "everyone" } } },
  "links": { "follows": { "n": 1, "from": "thing", "most": 1, "clears": ["level"], "audience": { "rule": "everyone" } } },
  "geometry": { "bounds_mm": [600, 1200, 60] },
  "forms": {
    "raise": { "who": "anyone", "starts": "act", "steps": [], "needs": [],
      "effects": [{ "change": "set", "field": "level", "to": 3, "event": "raised" }] },
    "follow": { "who": "anyone", "starts": "act", "steps": [], "takes": { "source": { "type": "thing" } }, "needs": [],
      "effects": [{ "change": "link", "link": "follows", "from": { "arg": "source" }, "event": "followed" }] } },
  "text": { "card": "A sign." }, "card": { "text": "card" } }"#;

fn newest(w: &Seeded) -> (u64, i64) {
    let parts = logged(w);
    let last = parts.iter().flat_map(|p| &p.effects).last().unwrap();
    (last.envelope.sequence, last.envelope.at)
}

/// What `actor`'s own copy, synced past the log's newest entry, has of the sign: its level, and how many records
/// name `thing`, the sign's among them.
fn copy_of(w: &Seeded, socket: &Path, actor: Actor, sign: Id, thing: Id) -> (Option<Value>, usize) {
    let mut c = Client::new(socket, actor);
    let end = Instant::now() + Duration::from_secs(60);
    let to = newest(w).0;
    while c.sync() <= to {
        assert!(Instant::now() < end, "the copy follows the log");
        std::thread::sleep(Duration::from_millis(50));
    }
    let records = c.records();
    let level = records.values().flatten().find_map(|r| {
        let Value::Map(m) = decode(r).ok()?.value else {
            return None;
        };
        if replica::effects::read_id(m.get(&1)?).ok()? != sign {
            return None;
        }
        match m.get(&6)? {
            Value::Map(fields) => fields.get(&LEVEL).cloned(),
            _ => None,
        }
    });
    let naming = records.values().flatten().filter(|r| has(r, thing));
    (level, naming.count())
}

#[tokio::test(flavor = "multi_thread")]
async fn i9211_a_sign_tied_to_a_hidden_thing_reads_its_default_to_everyone_else() {
    let d = scratch("i9211-hidden");
    let facts = testworld::generate(1, 0).unwrap().text;
    let kinds = entries(&d);
    std::fs::write(kinds.join("a_sign.json"), SIGN).unwrap();
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&kinds));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let (mut placed, mut version, mut sequence) = (Vec::new(), 0, 0);
    for (kind, x, z) in [
        ("eden:hollow_stump", -34 * M, 30 * M),
        ("eden:coffee_mug", -36 * M, 30 * M),
        ("eden:a_sign", -39 * M, 33 * M),
    ] {
        let op = Op::Place {
            name: 1,
            kind: pinned(kind),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(x, 0, z),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        sequence += 1;
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, version, op)).await;
        assert_eq!(got.kind, 1, "{kind} placed: {got:?}");
        version = got.version;
        placed.push(got.names[&1]);
    }
    let [stump, mug, sign] = placed[..] else {
        panic!("three things")
    };
    let (mut hider, mut by) = (
        Hand::new(&socket, &w, w.souls[0]),
        Hand::new(&socket, &w, w.souls[1]),
    );
    for (hand, x, z) in [(&mut hider, -37 * M, 30 * M), (&mut by, -36 * M, 33 * M)] {
        hand.walk_to(w.ground, v3(x, 0, z));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "the Soul is born and walks: {got:?}");
    }
    // The hider is the stump's keeper, who sees into it.
    let op = Op::Link {
        name: 1,
        ty: Name::new("eden:keeper").unwrap(),
        ends: [Ref::Node(stump), Ref::Node(body_of(&w, w.souls[0]))],
        owner: replica::world_model::End::First,
        field: 0,
        row: Vec::new(),
        door: None,
        bare: true,
    };
    let got = loop {
        sequence += 1;
        let planned = served_copy(&w).0.version().max(version);
        let (got, _) = send(&mut ws, edit_intent(&w, god, sequence, planned, op.clone())).await;
        version = version.max(got.version);
        if got.reason != "edit.stale" || sequence > 20 {
            break got;
        }
    };
    assert_eq!(got.kind, 1, "the stump's keeper: {got:?}");

    let anothers = watch(&socket, w.souls[1], body_of(&w, w.souls[1]));
    let named = |arg: &str, of: Id| {
        let pair = vec![Value::Bytes(arg.as_bytes().to_vec()), of.to_value()];
        BTreeMap::from([(1, Value::Array(vec![Value::Array(pair)]))])
    };
    for (verb, at, args) in [
        ("eden:raise", sign, BTreeMap::new()),
        ("eden:take", mug, BTreeMap::new()),
        ("eden:hide", stump, named("thing", mug)),
    ] {
        let got = hider.act(verb, at, args);
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
    }
    let hid = newest(&w).1;
    let its = Actor::Soul(w.souls[0]);
    let others = Actor::Soul(w.souls[1]);
    let before = copy_of(&w, &socket, others, sign, mug);
    assert_eq!(before, (Some(Value::Uint(3)), 0), "a level, no mug");
    let got = by.act("eden:follow", sign, named("source", mug));
    assert_eq!(got.reason, "thing-missing", "kept from the other: {got:?}");
    let got = hider.act("eden:follow", sign, named("source", mug));
    assert_eq!(got.kind, 1, "who sees into the stump ties it: {got:?}");
    let (r, _) = served_copy(&w);
    let tie = r
        .tree()
        .links_at(sign)
        .iter()
        .any(|e| e.other == mug && r.tree().ty(e).as_str() == "eden:follows");
    assert!(tie, "the sign follows the mug");
    let tied = newest(&w).1;

    let (level, naming) = copy_of(&w, &socket, its, sign, mug);
    assert!(naming > 1, "the hider's copy has the mug and the tie");
    assert_eq!(level, Some(Value::Uint(0)));
    let after = copy_of(&w, &socket, others, sign, mug);
    assert_eq!(after, (Some(Value::Uint(0)), 0), "the default, no tie");

    // The public page: the stream as its reader plays it.
    let (dir, pointer, raw) = stream_past(&w, tied);
    let Value::Map(fields) = decode(&raw).unwrap().value else {
        panic!("a pointer")
    };
    let Some(Value::Bytes(generation)) = fields.get(&8) else {
        panic!("a generation")
    };
    let headers = dir.ancestors().nth(3).unwrap().join("headers");
    let header = std::fs::read(headers.join(replica::encode::to_hex(&pointer.header))).unwrap();
    let parts = dir.join("g").join(replica::encode::to_hex(generation));
    let baseline = std::fs::read(parts.join("baseline")).unwrap();
    let mut player = PublicPlayer::start(&header, &baseline).unwrap();
    let (mut tells, mut levels) = (Vec::new(), Vec::new());
    for n in 0..=pointer.newest.unwrap() {
        let bytes = std::fs::read(parts.join(n.to_string())).unwrap();
        let p = StreamPart::read(&bytes).unwrap();
        player.play(&bytes).expect("the public reader plays it");
        let part = replica::effects::Part::read(&p.part).unwrap();
        for e in &part.effects {
            if e.envelope.at > hid && has(&encode(&e.to_value()).unwrap(), mug) {
                tells.push(format!("the stream's entry at {}", e.envelope.at));
            }
        }
        let Value::Map(state) = player.state() else {
            panic!("a public state")
        };
        if p.to > hid && [2, 3].iter().any(|k| has(&encode(&state[k]).unwrap(), mug)) {
            tells.push(format!("the public's state at {}", p.to));
        }
        let Value::Array(rows) = &state[&2] else {
            panic!("its nodes")
        };
        // A row is a node's id and its state, whose key 5 is its fields.
        let level = rows.iter().find_map(|row| match row {
            Value::Array(r) if replica::effects::read_id(&r[0]).ok() == Some(sign) => {
                let Value::Map(node) = &r[1] else { return None };
                let Some(Value::Map(fields)) = node.get(&5) else {
                    return None;
                };
                fields.get(&LEVEL).cloned()
            }
            _ => None,
        });
        levels.push((p.to, level));
    }
    println!("#9211 hidden: hid at {hid}, tied at {tied}; the sign's level in public: {levels:?}");
    let (to, level) = levels.last().expect("a part");
    assert!(*to >= tied, "the public's state is past the tie");
    assert_eq!(level, &Some(Value::Uint(0)), "the default in public");
    assert!(
        levels.iter().any(|(_, l)| *l == Some(Value::Uint(3))),
        "its level was public before: {levels:?}"
    );
    for (at, b) in anothers.lock().unwrap().iter() {
        if *at > hid && has(b, mug) {
            let e = entry_of(&decode(b).unwrap().value);
            tells.push(format!("another's view at {at}: {:?}", e.map(|e| e.events)));
        }
    }
    assert!(tells.is_empty(), "told of the mug:\n{}", tells.join("\n"));
}
