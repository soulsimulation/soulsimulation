//! #9213, served: a link from a thing in the open to one in a closed container. A shipped mug in the open
//! is linked to a second mug and to a Soul's body, both in the open. That Soul hides the mug in a
//! stump that closes, then itself in a wardrobe. Each Soul's copy is synced over the world's own socket, by the code a
//! client syncs with (`replica::sync::Copy`): while either is hidden, another Soul's copy names it nowhere, by link or
//! by id, and the hider's still lists the link; once it is out, the link is back in both. A copy held from before the
//! hiding and one begun after it are the same at every step.
use super::*;
use replica::sync::{self, Copy, wire};

/// One Soul's copy of the served world, held from its first sync to its last.
pub(super) struct Client {
    s: UnixStream,
    actor: Value,
    pub(super) copy: Copy,
    asked: u64,
}

impl Client {
    pub(super) fn new(socket: &Path, actor: Actor) -> Client {
        let (n, id) = match actor {
            Actor::Soul(id) => (1, id),
            Actor::Creator(id) => (2, id),
            _ => panic!("a Soul or the creator"),
        };
        let key = Value::Map(BTreeMap::from([(1, Value::Uint(n)), (2, id.to_value())]));
        let s = connect_socket(socket);
        s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        Client {
            s,
            actor: Value::Bytes(encode(&key).unwrap()),
            copy: Copy::default(),
            asked: 0,
        }
    }

    fn ask(&mut self, mut m: BTreeMap<u64, Value>) -> BTreeMap<u64, Value> {
        self.asked += 1;
        m.insert(wire::ASK, Value::Uint(self.asked));
        m.insert(wire::ACTOR, self.actor.clone());
        let bytes = encode(&Value::Map(m)).unwrap();
        self.s
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        self.s.write_all(&bytes).unwrap();
        let mut len = [0u8; 4];
        self.s.read_exact(&mut len).unwrap();
        let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
        self.s.read_exact(&mut frame).unwrap();
        let Value::Map(a) = decode(&frame).unwrap().value else {
            panic!("a sync answer")
        };
        a
    }

    /// The copy synced from the top, and the last entry of the log the world answered it from.
    pub(super) fn sync(&mut self) -> u64 {
        let a = self.ask(BTreeMap::from([(wire::IDS, Value::Array(vec![]))]));
        let Some(Value::Array(version)) = a.get(&1) else {
            panic!("a version")
        };
        let Some(Value::Uint(at)) = version.get(3).cloned() else {
            panic!("its last entry")
        };
        let (ids, hashes) = sync::read_hashes(&a).expect("hashes");
        let mut d = self.copy.compare(&ids, hashes);
        loop {
            let asked = self.copy.ask(&mut d, wire::RECORDS_MOST);
            if asked.is_empty() {
                break;
            }
            let hs = asked.iter().cloned().map(Value::Bytes).collect();
            let a = self.ask(BTreeMap::from([(wire::RECORDS, Value::Array(hs))]));
            self.copy
                .take(&mut d, &asked, sync::read_records(&a).expect("records"))
                .expect("each record is the one its hash names");
        }
        self.copy.finish(d).expect("the sync finishes");
        at
    }

    /// Every record the copy holds, by its hash; none for one withheld.
    pub(super) fn records(&self) -> BTreeMap<Vec<u8>, Option<Vec<u8>>> {
        let held = self.copy.reach().expect("the copy's records");
        held.iter()
            .map(|h| (h.clone(), self.copy.record(h).map(<[u8]>::to_vec)))
            .collect()
    }
}

pub(super) fn has(bytes: &[u8], id: Id) -> bool {
    let id = encode(&id.to_value()).unwrap();
    bytes.windows(id.len()).any(|w| w == id)
}

/// What an actor's copy says now: whether the record of `at` lists link `link`, and how many records name `end`.
fn told(
    w: &Seeded,
    socket: &Path,
    long: &mut Client,
    actor: Actor,
    (at, link, end): (Id, Id, Id),
) -> (bool, usize) {
    let newest = logged(w)
        .iter()
        .flat_map(|p| &p.effects)
        .last()
        .unwrap()
        .envelope
        .sequence;
    let stop = Instant::now() + Duration::from_secs(60);
    let fresh = loop {
        assert!(
            Instant::now() < stop,
            "the world answers from entry {newest}"
        );
        // The world goes on between two syncs (a body breathes, a clock turns): both are of one version, or again.
        let mut fresh = Client::new(socket, actor);
        let (a, b) = (long.sync(), fresh.sync());
        if a == b && a >= newest {
            break fresh;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(long.copy.roots(), fresh.copy.roots(), "one state's hash");
    let records = long.records();
    assert!(
        records == fresh.records(),
        "a copy from before and one begun now"
    );
    let mut listed = None;
    for r in records.values().flatten() {
        let Value::Map(m) = decode(r).unwrap().value else {
            panic!("a record")
        };
        if m.get(&1).and_then(|v| replica::effects::read_id(v).ok()) == Some(at) {
            let links = encode(m.get(&9).expect("its links")).unwrap();
            listed = Some(has(&links, link));
        }
    }
    let naming = records.values().flatten().filter(|r| has(r, end)).count();
    (listed.expect("the thing in the open is held"), naming)
}

#[tokio::test(flavor = "multi_thread")]
async fn i9213_a_link_to_a_thing_or_a_body_in_a_closed_container_is_left_out_of_other_copies() {
    let d = scratch("i9213");
    let facts = testworld::generate(1, 0).unwrap().text;
    let shipped = closed_public::entries(&d);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::copy(
        root.join("storage/wardrobe.json"),
        shipped.join("wardrobe.json"),
    )
    .unwrap();
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&shipped));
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
        ("eden:wardrobe", -30 * M, 27 * M),
        ("eden:coffee_mug", -36 * M, 30 * M),
        ("eden:coffee_mug", -39 * M, 33 * M),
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
    let [stump, wardrobe, mug, open] = placed[..] else {
        panic!("four things")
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
    let body = body_of(&w, w.souls[0]);
    // The hider is the stump's keeper, who sees into it; the thing in the open is tied to the mug and to the hider.
    let mut ties = Vec::new();
    for (from, ty, to) in [
        (stump, "eden:keeper", body),
        (open, "eden:tag", mug),
        (open, "eden:tag", body),
    ] {
        let op = Op::Link {
            name: 1,
            ty: Name::new(ty).unwrap(),
            ends: [Ref::Node(from), Ref::Node(to)],
            owner: replica::world_model::End::First,
            field: 0,
            row: Vec::new(),
            door: None,
            bare: true,
        };
        // A body's own moves make an edit at it stale: each is planned on the world as it is now, and asked again then.
        let got = loop {
            sequence += 1;
            let planned = served_copy(&w).0.version().max(version);
            let intent = edit_intent(&w, god, sequence, planned, op.clone());
            let (got, _) = send(&mut ws, intent).await;
            version = version.max(got.version);
            if got.reason != "edit.stale" || sequence > 20 {
                break got;
            }
        };
        assert_eq!(got.kind, 1, "{ty} made: {got:?}");
        ties.push(got.names[&1]);
    }
    let (to_mug, to_body) = ((open, ties[1], mug), (open, ties[2], body));

    let its = Actor::Soul(w.souls[0]);
    let anothers = Actor::Soul(w.souls[1]);
    let mut copies = [its, anothers, god].map(|a| (a, Client::new(&socket, a)));
    let mut wrong = Vec::new();
    let mut check = |when: &str, tie: (Id, Id, Id), another: bool| {
        for ((actor, long), (who, sees)) in copies.iter_mut().zip([
            ("the hider", true),
            ("another", another),
            ("the creator", true),
        ]) {
            let (listed, naming) = told(&w, &socket, long, *actor, tie);
            println!(
                "{when}: {who}'s copy lists the link: {listed}; records naming its end: {naming}"
            );
            if listed != sees || (naming > 0) != sees {
                wrong.push(format!(
                    "{when}, {who}'s copy lists the link: {listed}, {naming} records name its end"
                ));
            }
        }
    };
    let thing = |t: Id| {
        BTreeMap::from([(
            1,
            Value::Array(vec![Value::Array(vec![
                Value::Bytes(b"thing".to_vec()),
                t.to_value(),
            ])]),
        )])
    };
    check("the mug in the open", to_mug, true);
    for (verb, at, parameters, when, sees) in [
        (
            "eden:take",
            mug,
            BTreeMap::new(),
            "the mug in the hand",
            true,
        ),
        (
            "eden:hide",
            stump,
            thing(mug),
            "the mug in the stump",
            false,
        ),
        ("eden:search", stump, thing(mug), "the mug found", true),
        (
            "hands:set-down",
            mug,
            BTreeMap::new(),
            "the mug set down",
            true,
        ),
    ] {
        let got = hider.act(verb, at, parameters);
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
        check(when, to_mug, sees);
    }
    check("the body in the open", to_body, true);
    for (verb, when, sees) in [
        ("eden:open", "the doors open", true),
        ("eden:hide_in", "the body in the wardrobe", false),
        ("eden:step_out", "the body out again", true),
    ] {
        let got = hider.act(verb, wardrobe, BTreeMap::new());
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
        check(when, to_body, sees);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
