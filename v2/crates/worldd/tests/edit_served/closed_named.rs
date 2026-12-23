//! #9226, served: a Soul in an activity's one place hides in a wardrobe that closes. It stays a member, and the world's
//! node names it; no other Soul is told so. Another Soul's copy has the activity without it, the refusal of its place
//! says it is taken by something that cannot be seen, and what a third Soul's join writes (the members, the hidden one
//! among them) reaches that Soul, and the public stream, without it. Its own Soul's copy names it throughout,
//! and all is as before once it steps out.
use super::closed_links::{Client, has};
use super::closed_public::{entries, entry_of, stream_past, watch};
use super::*;
use replica::activity::F_MEMBERS;
use replica::effects::{Body, Change};

#[tokio::test(flavor = "multi_thread")]
async fn i9226_a_member_that_hides_is_named_in_no_other_souls_copy_refusal_or_event() {
    let d = scratch("i9226");
    let facts = testworld::generate(1, 0).unwrap().text;
    let shipped = entries(&d);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in ["storage/wardrobe.json", "applause/round_of_applause.json"] {
        let to = shipped.join(Path::new(file).file_name().unwrap());
        std::fs::copy(root.join(file), to).unwrap();
    }
    let w = seed_entries(&d, &facts, 3, (-40, 30), Some(&shipped));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    // The public stream's rule of #9226 is off for new generations in this release (`UNNAMES_NEW`): on here.
    let s = serve_env(
        &w,
        &socket,
        Some(&bucket),
        &[("SOULS_STREAM_UNNAMES", "1")],
    );
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let op = Op::Place {
        name: 1,
        kind: pinned("eden:wardrobe"),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: v3(-30 * M, 0, 27 * M),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let (got, _) = send(&mut ws, edit_intent(&w, god, 1, 0, op)).await;
    assert_eq!(got.kind, 1, "placed: {got:?}");
    let wardrobe = got.names[&1];

    let hand = |n: usize| Hand::new(&socket, &w, w.souls[n]);
    let (mut hider, mut by, mut third) = (hand(0), hand(1), hand(2));
    let spots = [(-30, 29), (-29, 30), (-31, 30)];
    for (hand, (x, z)) in [&mut hider, &mut by, &mut third].into_iter().zip(spots) {
        hand.walk_to(w.ground, v3(x * M, 0, z * M));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }
    let body = body_of(&w, w.souls[0]);
    let done = |got: Got, what: &str| assert_eq!(got.kind, 1, "{what}: {got:?}");
    done(
        hider.act("eden:open", wardrobe, BTreeMap::new()),
        "opens it",
    );
    let applause = pinned("eden:round_of_applause_activity");
    let kind = BTreeMap::from([(1, Value::Text(applause.clone()))]);
    done(hider.act("activity:propose", w.ground, kind), "proposes");
    let mut hiders = Client::new(&socket, Actor::Soul(w.souls[0]));
    let mut others = Client::new(&socket, Actor::Soul(w.souls[1]));
    others.sync();
    let of_kind = |b: &Vec<u8>| match decode(b).ok()?.value {
        Value::Map(m) if m.get(&2) == Some(&Value::Text(applause.clone())) => {
            replica::effects::read_id(m.get(&1)?).ok()
        }
        _ => None,
    };
    let records = others.records();
    let activity = records.values().flatten().find_map(of_kind).expect("it");
    let role = |r: &str| BTreeMap::from([(1, Value::Text(Name::new(r).unwrap()))]);
    done(
        hider.act("activity:join", activity, role("eden:one")),
        "joins",
    );

    // The members of the activity as `c`'s copy has them, once it is synced: how many, and whether the hider is one;
    // and whether any record of the copy names its body.
    let look = |c: &mut Client| {
        // The copy as the log has the world now, its newest entry read: the version is the next one.
        let parts = logged(&w);
        let newest = parts.iter().flat_map(|p| &p.effects).last().unwrap();
        let end = Instant::now() + Duration::from_secs(60);
        while c.sync() <= newest.envelope.sequence {
            assert!(Instant::now() < end, "the copy follows the log");
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut members = None;
        let mut named = false;
        for r in c.records().values().flatten() {
            named |= has(r, body);
            if of_kind(r) == Some(activity)
                && let Value::Map(m) = decode(r).unwrap().value
                && let Some(Value::Map(f)) = m.get(&6)
                && let Some(Value::Array(rows)) = f.get(&F_MEMBERS)
            {
                let is = |r: &Value| matches!(r, Value::Array(r) if r[1] == body.to_value());
                members = Some((rows.len(), rows.iter().any(is)));
            }
        }
        (members.expect("the copy has the activity"), named)
    };
    let short = replica::world_model::show(body);
    assert_eq!(look(&mut others), ((1, true), true), "in the open");
    let taken = by.act("activity:join", activity, role("eden:one"));
    assert_eq!(taken.reason, "role-taken", "{taken:?}");
    assert!(taken.detail.contains(&short), "in the open: {taken:?}");

    let seen = watch(&socket, w.souls[2], body_of(&w, w.souls[2]));
    done(
        hider.act("eden:hide_in", wardrobe, BTreeMap::new()),
        "hides",
    );
    assert_eq!(look(&mut others), ((0, false), false), "hidden");
    assert_eq!(look(&mut hiders), ((1, true), true), "its own Soul's copy");
    let taken = by.act("activity:join", activity, role("eden:one"));
    assert_eq!(taken.reason, "role-taken", "the refusal stands: {taken:?}");
    assert!(!taken.detail.contains(&short), "{taken:?}");
    assert!(
        taken
            .detail
            .starts_with("eden:one by something you cannot see"),
        "{taken:?}"
    );

    // Named by the asker itself, the hidden one is answered as an id that never was, each said back as given: other
    // words for it would tell that it is there.
    let never = Id::new(body.scope(), 9_999_999).unwrap();
    // So by a form's act, by an engine's act and by a set-down next to it: each is asked by a rule of its own.
    let by_it = |t: Id| {
        BTreeMap::from([
            (1, Value::Text(Name::new("place:next_to").unwrap())),
            (2, t.to_value()),
        ])
    };
    for verb in ["eden:open", "activity:join", "hands:set-down"] {
        let asked = [body, never].map(|t| {
            let (on, args) = match verb {
                "eden:open" => (t, BTreeMap::new()),
                "activity:join" => (t, role("eden:one")),
                _ => (wardrobe, by_it(t)),
            };
            let got = by.act(verb, on, args);
            let id = replica::world_model::show(t);
            assert_eq!(got.reason, "thing-missing", "{verb}: {got:?}");
            assert!(got.detail.contains(&id), "said back as given: {got:?}");
            (got.reason, got.detail.replace(&id, "it"))
        });
        assert_eq!(asked[0], asked[1], "{verb}: hidden, and never was");
    }
    // A guess sent along with a request tells nothing: who holds the place is not said to one who lists its body too.
    let mut guess = role("eden:one");
    guess.insert(99, Value::Array(vec![body.to_value(), never.to_value()]));
    let taken = by.act("activity:join", activity, guess);
    assert_eq!(taken.reason, "role-taken", "{taken:?}");
    assert!(!taken.detail.contains(&short), "a guess: {taken:?}");

    // A third Soul joins: its entry writes every member. It is told of it, as each member is, without the hidden one.
    let from = seen.lock().unwrap().len();
    done(
        third.act("activity:join", activity, role("eden:other")),
        "the third joins",
    );
    assert_eq!(look(&mut others), ((1, false), false), "the third alone");
    assert_eq!(look(&mut hiders), ((2, true), true));
    let joined = |b: &[u8]| {
        let e = entry_of(&decode(b).unwrap().value)?;
        let writes = |c: &replica::effects::ChangeRec| match &c.change {
            Change::Set {
                node, field, to, ..
            } => (*node == activity && *field == F_MEMBERS).then(|| to.clone()),
            _ => None,
        };
        match &e.body {
            Body::Changes(cs) => Some((e.envelope.at, cs.iter().find_map(writes)?)),
            _ => None,
        }
    };
    let end = Instant::now() + Duration::from_secs(30);
    let (at, rows) = loop {
        let got = seen.lock().unwrap()[from..]
            .iter()
            .find_map(|(_, b)| joined(b));
        match got {
            Some(got) => break got,
            None => assert!(Instant::now() < end, "the join is told to its members"),
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let Value::Array(rows) = rows else {
        panic!("the members are a list")
    };
    assert_eq!(rows.len(), 1, "the third alone: {rows:?}");
    let (dir, pointer, raw) = stream_past(&w, at);
    let Value::Map(fields) = decode(&raw).unwrap().value else {
        panic!("a pointer")
    };
    let Some(Value::Bytes(generation)) = fields.get(&8) else {
        panic!("a generation")
    };
    let parts = dir.join("g").join(replica::encode::to_hex(generation));
    let mut told = Vec::new();
    for n in 0..=pointer.newest.unwrap() {
        let bytes = std::fs::read(parts.join(n.to_string())).unwrap();
        let p = replica::stream::StreamPart::read(&bytes).unwrap();
        let effects = replica::effects::Part::read(&p.part).unwrap().effects;
        told.extend(effects.iter().map(|e| encode(&e.to_value()).unwrap()));
    }
    let written = |b: &Vec<u8>| joined(b).filter(|(when, _)| *when == at);
    let public = told.iter().find_map(written).expect("the public's join");
    assert_eq!(public.1, Value::Array(rows), "the public is told the same");
    let hid = |b: &&(i64, Vec<u8>)| has(&b.1, body);
    let naming = seen.lock().unwrap()[from..].iter().filter(hid).count();
    assert_eq!(naming, 0, "nothing told since it hid names it");

    done(
        hider.act("eden:step_out", wardrobe, BTreeMap::new()),
        "steps out",
    );
    assert_eq!(
        look(&mut others),
        ((2, true), true),
        "out again, a member still"
    );
    let taken = by.act("activity:join", activity, role("eden:one"));
    assert!(taken.detail.contains(&short), "out again: {taken:?}");
}
