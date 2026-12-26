//! #9184: a build is joined from beside its site, wherever its opener has walked to; one too far from both is told where
//! to stand, and joins from there.
use super::member_bay::{field, number, pinned, place, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;

#[test]
fn i9184_a_rack_bay_is_joined_from_beside_it() {
    joined_from_the_site(
        "9184-bay",
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
    );
}

#[test]
fn i9184_a_timber_shade_is_joined_from_beside_it() {
    joined_from_the_site(
        "9184-shade",
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
    );
}

/// How far from the opener or the site a join of this build is taken, µm: twice the 4 m its roles state.
const MOST: i64 = 8_000_000;

pub(super) fn staged(
    tag: &str,
    file: &str,
    hash: &str,
    souls: u64,
) -> (Seeded, Served, Id, PathBuf) {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let kinds = root.join("content/kinds");
    let plan = pinned(&kinds.join(format!("{file}.json")), hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        souls,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    // The empty site and every part of the plan, loose beside it.
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (label, dx, dz, yaw) in staging(slots, &root, slots.len() == 13) {
        let admits = slot_kind(&slots[number(slots, &label) as usize - 1].1);
        let mut op = ground(admits, dx, dz);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
    }
    let site = place(&w, &socket, author, &ops)[&1];
    (w, server, site, socket)
}

fn joined_from_the_site(tag: &str, file: &str, hash: &str) {
    let (w, _server, site, socket) = staged(tag, file, hash, 4);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let (copy, _) = served_copy(&w);
    let t = copy.tree();
    let places =
        sim::ground::scene::slot_points(t, t.handle(site).unwrap(), t.handle(w.ground).unwrap())
            .unwrap();
    let from_site = |p: Vec3| places.iter().map(|(_, q)| flat(*q, p)).min().unwrap();

    // The opener joins beside the site, then walks off from it.
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    let got = hands[0].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let walk = |h: &mut Hand, to: Vec3| {
        h.walk_to(w.ground, to);
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "a walk to {to:?}: {got:?}");
        let at = body_at(&w, body_of(&w, h.soul));
        assert!(flat(at, to) <= 300_000, "walked to {at:?}, not {to:?}");
        at
    };
    let along = |dx: i64| v3((x + dx) * 1000, 0, (z - 5000) * 1000);
    let opener = walk(&mut hands[0], along(-15_000));
    let away = walk(&mut hands[2], along(-30_000));
    assert!(from_site(opener) > MOST && from_site(away) > MOST && flat(opener, away) > MOST);

    // 1: a Soul beside the site, farther than the distance from the opener, joins.
    let got = hands[1].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "a join from beside the site: {got:?}");
    let beside = body_at(&w, body_of(&w, hands[1].soul));
    assert!(from_site(beside) <= MOST, "{beside:?}");
    assert!(flat(beside, opener) > MOST, "{beside:?}, opener {opener:?}");

    // 2: one far from both is refused, with a point beside the site to stand at; from there it joins and is given work.
    let got = hands[2].act("activity:join", build, BTreeMap::new());
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "together.too-far"),
        "{got:?}"
    );
    let stand = got.stand.expect("the refusal names a place to stand");
    assert_eq!(
        (stand.on, stand.again, stand.carried),
        (w.ground, true, false)
    );
    let clause = stand.clause(true);
    assert!(got.detail.contains(&clause), "{clause}: {}", got.detail);
    let to = v3(stand.at[0], stand.at[1], stand.at[2]);
    assert!(from_site(to) <= MOST, "{to:?}");
    let at = walk(&mut hands[2], to);
    assert!(from_site(at) <= MOST, "{at:?}");
    let before = logged(&w).len();
    let got = hands[2].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "a join from the named place: {got:?}");
    // #6499: a frame is not begun by three, so one more joins.
    let got = hands[3].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let me = body_of(&w, hands[2].soul).to_value();
    let from = world_tick(&w);
    let given = || {
        logged(&w)[before..]
            .iter()
            .flat_map(|p| &p.effects)
            .flat_map(|e| e.events.iter().flatten())
            .any(|v| v.name.as_str() == "souls:member-step" && v.fields.get(&2) == Some(&me))
    };
    while !given() {
        assert!(
            world_since(&w, from) < Duration::from_secs(180),
            "the joined Soul is given no work"
        );
        pass(&w, Duration::from_secs(1));
    }
}

#[test]
fn i9373_two_leaves_queued_on_one_private_join_only_release_it_once() {
    let (w, _server, site, socket) = staged(
        "private-queue",
        "construction/deck_single",
        "596e1bda4d284630bdd601c8316e34f8e07d9bcae03a4181c71802b742229887",
        3,
    );
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    for h in &mut hands[1..] {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
    }
    super::member_wait::edit_more(
        &w,
        &socket,
        creator(0xe3),
        &[Op::Set {
            node: Ref::Node(site),
            field: replica::who_may::F_ACCESS,
            to: Value::Uint(2),
        }],
    );
    let proposer = hands[0].act("activity:leave", build, BTreeMap::new());
    assert_eq!(proposer.reason, "object.private");
    assert_eq!(tree_members(&w, build), Some(2));
    // Both see the same join at intake. The second finds it gone at dispatch.
    let h = &mut hands[1];
    let first = h.sequence + 1;
    let second = first + 1;
    let request = |sequence| Intent {
        actor: Actor::Soul(h.soul),
        sequence,
        verb: Name::new("activity:leave").unwrap(),
        target: Some(Target::Node(build)),
        parameters: BTreeMap::new(),
        basis: basis(h.lineage, 0),
        expiry: i64::MAX,
        resources: vec![],
        fallbacks: vec![],
        replaces: None,
        body: None,
        reflex: false,
    };
    let before = logged_all(&w).len();
    let mut original = None;
    for _ in 0..2 {
        for seq in [first, second] {
            let bytes = encode(&request(seq).to_value()).unwrap();
            h.s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                .unwrap();
            h.s.write_all(&bytes).unwrap();
            clock_sent(&h.s, h.clock.as_ref(), h.soul, seq);
        }
        pass(&w, Duration::from_millis(50));
        // A refusal can arrive before the earlier request's receipt.
        let mut replies = BTreeMap::new();
        for _ in 0..2 {
            let mut len = [0; 4];
            h.s.read_exact(&mut len).unwrap();
            let mut bytes = vec![0; u32::from_be_bytes(len) as usize];
            h.s.read_exact(&mut bytes).unwrap();
            let frame = decode(&bytes).unwrap().value;
            let Value::Map(envelope) = &frame else {
                panic!()
            };
            let Value::Map(answer) = &envelope[&2] else {
                panic!()
            };
            let Value::Uint(seq) = answer[&2] else {
                panic!()
            };
            replies.insert(seq, read_answer(&frame));
        }
        assert_eq!(replies[&first].kind, 1, "{replies:?}");
        assert_eq!(
            (replies[&second].kind, replies[&second].reason.as_str()),
            (2, "act.not-written"),
            "{replies:?}"
        );
        assert!(replies[&second].detail.is_empty());
        let got = &replies[&first].entries;
        assert_eq!(original.get_or_insert_with(|| got.clone()), got);
        assert_eq!(tree_members(&w, build), Some(1));
    }
    let log = logged_all(&w);
    let mut intents = BTreeMap::new();
    for p in &log[before..] {
        let Some(Value::Array(rows)) = p.rest.get(&answers::ANSWERED) else {
            continue;
        };
        for row in rows {
            let Value::Map(f) = row else { panic!() };
            let Value::Uint(seq) = f[&2] else { panic!() };
            let id = replica::effects::read_id(&f[&3]).unwrap();
            assert!(intents.insert(seq, id).is_none(), "one answer per request");
        }
    }
    let effects = |id| {
        log[before..]
            .iter()
            .flat_map(|p| &p.effects)
            .filter(move |e| e.envelope.cause == replica::effects::Cause::Intent(id))
    };
    assert!(
        effects(intents[&first]).any(|e| e.envelope.node == build
            && original.as_ref().unwrap().contains(&e.envelope.sequence))
    );
    assert_eq!(effects(intents[&second]).count(), 0);
    h.sequence = second;
    let denied = h.act("activity:leave", build, BTreeMap::new());
    assert_eq!(denied.reason, "object.private");
    let join = h.act("activity:join", build, BTreeMap::new());
    assert_eq!(join.reason, "object.private");
    assert_eq!(tree_members(&w, build), Some(1));
}
