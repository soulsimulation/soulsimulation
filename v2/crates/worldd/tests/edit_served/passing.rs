//! #11383: a gate in a hedge opens for whoever walks through it, and its leaf never turns through somebody who sits where
//! it sweeps: neither to open nor to shut. In a served world, where one who sits is held by the seat and is no more among
//! those that walk.
use super::*;
use replica::kinds::defined;
use sim::ground::scene::{F_LINE, F_LINE_WIDTH, F_OUTLINE};

const OPENS: u64 = 28;
const LOCKED: u64 = 29;
/// Where the gate stands, mm: its leaf turns out of the hedge's ring, toward +z.
const GATE: [i64; 2] = [40_000, -36_000];
/// Where a second one stands, in the ring's side opposite.
const BACK: [i64; 2] = [40_000, -44_000];
/// Beside the first, where its leaf goes.
const STOOL: [i64; 2] = [39_300, -35_100];

/// Flat ground of 128 m a side with a chair on it, far off.
fn flat() -> String {
    let (heights, classes) = ("A".repeat(1_542) + "==", "A".repeat(342) + "==");
    let tiles: Vec<String> = (-4..4)
        .flat_map(|z| (-4..4).map(move |x| (x, z)))
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    let hash = "c1".repeat(32);
    format!(
        r#"{{"format":"souls/import-eden/1",
        "kinds":[{{"ref":"core-chair@1","hash":"{hash}","name":"eden:chair","form":"point"}}],
        "things":[{{"id":"chair","def":"core-chair@1","ref":"core-chair@1","parent":null,
            "pose":[-40000,0,40000,0],"world":[-40000,0,40000,0],"scale_ppm":1000000,"name":"chair",
            "entry":"eden:chair","solids":[[0,0,220,209,0,0,500]]}}],
        "doors":[],"places":[],"bake":{{}},"byRef":{{}},"ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        tiles.join(",")
    )
}

/// Whose the lock of the gates is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lock {
    /// They have none.
    None,
    /// Whoever locked it unlocks it.
    Keeper,
    /// Its owner's to lock and to unlock.
    Owner,
    /// None: the world alone opens them.
    World,
}

/// A hedge, a gate that opens and shuts, with a `lock` or none, and a stool to sit on, as a creator defines them.
pub(super) fn records(lock: Lock) -> [String; 3] {
    let state = |name: &str, n: u64| {
        format!(
            r#""{name}":{{"n":{n},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}"#
        )
    };
    let (mut fields, mut links, mut forms, mut opens) =
        (state("open", OPENS), String::new(), String::new(), "");
    if matches!(lock, Lock::Keeper | Lock::Owner) {
        let owned = lock == Lock::Owner;
        let (who, link) = match owned {
            true => (r#"{"link":"owner"}"#, "owner"),
            false => (r#""anyone""#, "keeper"),
        };
        fields = format!("{fields},{}", state("locked", LOCKED));
        opens = r#",{"need":"state","field":"locked","is":false,"says":"is_locked"}"#;
        links = format!(
            r#""links":{{"{link}":{{"n":1,"from":"soul","most":1,"audience":{{"rule":"everyone"}}}}}},"text":{{"is_locked":"Knock, or go round."}},"#
        );
        let turned = |from: bool, needs: &str, change: &str| {
            let to = !from;
            let (needs, kept) = match owned {
                true => ("", String::new()),
                false => (
                    needs,
                    format!(
                        r#",{{"change":"{change}","link":"keeper","from":"actor","event":"kept"}}"#
                    ),
                ),
            };
            format!(
                r#"{{"who":{who},"starts":"act","needs":[{{"need":"state","field":"locked","is":{from}}}{needs}],"steps":[],"effects":[{{"change":"set","field":"locked","to":{to},"event":"lock_turned"}}{kept}]}}"#
            )
        };
        forms = format!(
            r#","lock":{},"unlock":{}"#,
            turned(false, "", "link"),
            turned(
                true,
                r#",{"need":"linked","link":"keeper","end":"actor"}"#,
                "unlink"
            )
        );
    }
    let form = |from: bool, needs: &str| {
        let to = !from;
        let who = match lock {
            Lock::World if to => r#""world","starts":"timer""#,
            _ => r#""anyone","starts":"act""#,
        };
        format!(
            r#"{{"who":{who},"needs":[{{"need":"state","field":"open","is":{from}}}{needs}],"steps":[],"effects":[{{"change":"set","field":"open","to":{to},"event":"turned"}}]}}"#
        )
    };
    let gate = format!(
        r#"{{"format":"souls-entry/1","kind":"mine:gate","owner":"thing","state":{{{fields}}},{links}"geometry":{{"bounds_mm":[1460,1320,160],"doorway":"open","parts":{{"door":{{"field":"open","axis":"y","pivot_mm":[-560,0,0],"edge_mm":[575,0,0],"turn_mdeg":{{"true":-90000,"false":0}}}}}}}},"forms":{{"open":{},"close":{}{forms}}},"looks":{{"model":"look:gate","table":[{{"part":"door","field":"open","do":"rotate","axis":"y","at":{{"true":-90000,"false":0}},"over_us":900000}}]}}}}"#,
        form(false, opens),
        form(true, "")
    );
    let hedge = r#"{"format":"souls-entry/1","kind":"mine:hedge","owner":"thing","geometry":{"bounds_mm":[10000,2400,3000],"border":{"thick_mm":800,"high_mm":1200}}}"#;
    let stool = r#"{"format":"souls-entry/1","kind":"mine:stool","owner":"thing","points":{"front":{"role":"stand","at_mm":[0,0,480],"yaw_mdeg":180000}},"slots":{"seat":{"admits":"body","posture":"sit","most":1,"at_mm":[0,450,0],"stand":"front"}},"geometry":{"bounds_mm":[300,450,300]},"forms":{"sit":{"who":"anyone","starts":"act","takes":{"seat":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},"needs":[{"need":"slot_free","slot":{"arg":"seat"}}],"steps":[{"step":"walk_to","point":{"arg":"seat"}},{"step":"sit","slot":{"arg":"seat"}}],"effects":[{"change":"reparent","what":"actor","into":{"arg":"seat"},"event":"sat_down"}]}}}"#;
    [hedge.to_owned(), gate, stool.to_owned()]
}

/// How often `gate`'s leaf has turned so far, by the world's own log, and whether it is open.
fn turns(w: &Seeded, gate: Id) -> (usize, bool) {
    let open = |copy: &replica::apply::Replica| {
        let t = copy.tree();
        let n = t.handle(gate).and_then(|h| t.node(h));
        n.is_some_and(|n| n.fields().get(&OPENS) == Some(&Value::Uint(1)))
    };
    let (mut was, mut turned) = (false, 0);
    let mut see = |now: bool| {
        turned += usize::from(now != was);
        was = now;
    };
    let (copy, _) = served_copy_by(w, &mut |copy, _| see(open(copy)));
    see(open(&copy));
    (turned, was)
}

/// Waits until `gate` is open, or shut, a quarter of a minute at most.
fn until(w: &Seeded, gate: Id, open: bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while turns(w, gate).1 != open {
        assert!(Instant::now() < end, "it is never open: {open}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Asks `verb` of `body` on its own socket and hears how it ends.
fn does(s: &mut UnixStream, w: &Seeded, body: Id, sequence: u64, verb: &str, on: Option<Id>) {
    let got = asks(s, w, body, sequence, verb, on);
    assert_eq!(got.kind, 1, "{verb}: {got:?}");
}

/// [`does`], whatever the answer.
fn asks(
    s: &mut UnixStream,
    w: &Seeded,
    body: Id,
    sequence: u64,
    verb: &str,
    on: Option<Id>,
) -> Got {
    let i = Intent {
        actor: Actor::Soul(body),
        verb: Name::new(verb).unwrap(),
        target: on.map(Target::Node),
        parameters: BTreeMap::new(),
        sequence,
        basis: basis(w.root.scope(), 0),
        expiry: answers::now() + 120_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let bytes = encode(&i.to_value()).unwrap();
    s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&bytes).unwrap();
    socket_end(s)
}

/// A served world with a ring of hedge 8 m a side, the gate in its side toward +z, and the stool beside the gate, where its
/// leaf goes.
struct Yard {
    w: Seeded,
    socket: PathBuf,
    gate: Id,
    /// The second gate, where the gates have locks.
    back: Option<Id>,
    stool: Id,
    /// The creator's own socket, and who they are there.
    ws: Ws,
    actor: Actor,
    served: Served,
}

impl Yard {
    /// The creator gives `on` to `soul`, by their edit `sequence`.
    async fn give(&mut self, sequence: u64, on: Id, soul: Id) {
        let owner = replica::who_may::F_OWNER;
        self.set(sequence, on, owner, soul.to_value()).await;
    }

    /// The creator sets `on`'s `field`, by their edit `sequence`.
    async fn set(&mut self, sequence: u64, on: Id, field: u64, to: Value) {
        let node = Ref::Node(on);
        let op = Op::Set { node, field, to };
        // Planned on the world as it is: a gate that was opened and shut since the last edit has changed.
        let seen = served_copy_by(&self.w, &mut |_, _| ()).0.version();
        let edit = edit_intent(&self.w, self.actor, sequence, seen, op);
        let (got, _) = send(&mut self.ws, edit).await;
        assert_eq!(got.kind, 1, "set: {got:?}");
    }
}

async fn yard(name: &str, lock: Lock) -> Yard {
    let d = scratch(name);
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, &flat(), 2, (40, -30), Some(&entries));
    let (c, actor) = creator(0xd7);
    static_creator(&w, c);
    let socket = d.join("s");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let (url, tokens) = gateway(&socket, &[actor]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let put =
        |name: u64, kind: &str, on: Id, [x, z]: [i64; 2], fields: BTreeMap<u64, Value>| Op::Place {
            name,
            kind: Name::new(kind).unwrap(),
            parent: Ref::Node(on),
            at: Spot {
                slot: None,
                position: Vec3::new(x * 1_000, 0, z * 1_000),
                orientation: Quat::IDENTITY,
                support: if on == w.ground {
                    Support::Surface {
                        surface: on,
                        height: 0,
                    }
                } else {
                    Support::None
                },
            },
            audience: Audience::Everyone,
            fields,
        };
    let (mut kinds, mut version) = (Vec::new(), 0);
    for (n, text) in (1..).zip(records(lock)) {
        let read = defined::read(text.as_bytes(), &|_| false).expect("a creator's record");
        let fields = BTreeMap::from([(defined::ENTRY, Value::Bytes(read.bytes))]);
        let define = put(1, &defined::kind().0, w.root, [0, 0], fields);
        let (got, _) = send(&mut ws, edit_intent(&w, actor, n, version, define)).await;
        assert_eq!(got.kind, 1, "a kind is defined: {got:?}");
        kinds.push(read.full);
        version = got.version;
    }
    let line = |points: &[[i64; 2]]| {
        let point = |p: &[i64; 2]| Value::Array(vec![int(p[0]), int(p[1])]);
        Value::Array(points.iter().map(point).collect())
    };
    let ring = [
        [36_000, -44_000],
        [44_000, -44_000],
        [44_000, -36_000],
        [36_000, -36_000],
        [36_000, -44_000],
    ];
    let side = |by: i64| ring.map(|[x, z]| [x, z + by]);
    let mut ribbon = side(1_500).to_vec();
    ribbon.extend(side(-1_500).into_iter().rev());
    let laid = BTreeMap::from([
        (F_LINE, line(&ring)),
        (F_LINE_WIDTH, int(3_000)),
        (F_OUTLINE, line(&ribbon)),
    ]);
    let mut ops = vec![
        put(1, &kinds[0], w.ground, [0, 0], laid),
        put(2, &kinds[1], w.ground, GATE, BTreeMap::new()),
        put(3, &kinds[2], w.ground, STOOL, BTreeMap::new()),
    ];
    if lock != Lock::None {
        ops.push(put(4, &kinds[1], w.ground, BACK, BTreeMap::new()));
    }
    let (got, _) = send(&mut ws, edit_batch_intent(&w, actor, 4, version, ops)).await;
    assert_eq!(got.kind, 1, "hedge, gate and stool stand: {got:?}");
    let (gate, stool) = (got.names[&2], got.names[&3]);
    let back = got.names.get(&4).copied();
    Yard {
        w,
        socket,
        gate,
        back,
        stool,
        ws,
        actor,
        served,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn i11383_a_gate_turns_through_nobody_who_sits_where_it_sweeps() {
    let y = yard("i11383-sits", Lock::None).await;
    let (w, socket, gate, stool) = (&y.w, &y.socket, y.gate, y.stool);
    let [mut goes, mut sits] = [0, 1].map(|_| {
        let s = connect_socket(socket);
        s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        s
    });
    let (one, other) = (w.souls[0], w.souls[1]);
    let mut to = |sequence: u64, z: i64| {
        walk(&mut goes, w, one, sequence, 40 * M, z * M);
        let got = socket_end(&mut goes);
        assert_eq!(got.kind, 1, "it comes through: {got:?}");
    };
    to(1, -30);
    walk(&mut sits, w, other, 1, 39 * M, -34_300_000);
    assert_eq!(socket_end(&mut sits).kind, 1);
    assert_eq!(turns(w, gate), (0, false), "nobody is on the way through");

    // One goes in, and the other sits down where the leaf stands open: it stays open for as long as that one sits.
    std::thread::scope(|threads| {
        threads.spawn(|| to(2, -40));
        until(w, gate, true);
        // Its turn is drawn for 0.9 s, and no walk ends in it.
        std::thread::sleep(Duration::from_secs(1));
        does(&mut sits, w, other, 2, "eden:sit", Some(stool));
    });
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(turns(w, gate), (1, true), "it turned through the seated");
    does(&mut sits, w, other, 3, "eden:rise", None);
    walk(&mut sits, w, other, 4, 39 * M, -31 * M);
    assert_eq!(socket_end(&mut sits).kind, 1);
    until(w, gate, false);

    // The other sits there before the one comes out: that one gets through, and the leaf doesn't turn.
    does(&mut sits, w, other, 5, "eden:sit", Some(stool));
    to(3, -30);
    assert_eq!(turns(w, gate), (2, false), "it turned through the seated");

    // One goes in, and the other opens the gate while it stands open for that one: it is done, and stays open.
    does(&mut sits, w, other, 6, "eden:rise", None);
    walk(&mut sits, w, other, 7, 39 * M, -31 * M);
    assert_eq!(socket_end(&mut sits).kind, 1);
    std::thread::scope(|threads| {
        threads.spawn(|| to(4, -40));
        until(w, gate, true);
        does(&mut sits, w, other, 8, "eden:open", Some(gate));
    });
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(turns(w, gate), (3, true), "it stays as somebody opened it");
    does(&mut sits, w, other, 9, "eden:close", Some(gate));
    assert_eq!(turns(w, gate), (4, false));
}

/// #11442: one who locked the gate goes through it and it stays locked; another is told by name, is let out, is turned back
/// when it is locked before them, and comes in once it is unlocked, by a second gate too when the first is locked before
/// them.
#[tokio::test(flavor = "multi_thread")]
async fn i11442_a_locked_gate_keeps_out_whoever_may_not_unlock_it() {
    let y = yard("i11442-locked", Lock::Keeper).await;
    let (w, gate, back) = (&y.w, y.gate, y.back.expect("a second gate"));
    let [mut keeps, mut comes] = [0, 1].map(|_| {
        let s = connect_socket(&y.socket);
        s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        s
    });
    let (one, other) = (w.souls[0], w.souls[1]);
    let (mut own, mut theirs) = (0, 0);
    let goes = |s: &mut UnixStream, n: &mut u64, who: Id, to: [i64; 2]| {
        *n += 1;
        walk(s, w, who, *n, to[0] * M, to[1] * M);
        socket_end(s)
    };
    let done = |got: Got| assert_eq!(got.kind, 1, "{got:?}");
    let locked = |got: Got| {
        let why = (got.kind, got.reason.as_str());
        assert_eq!(why, (2, "walk.door-locked"), "{got:?}");
        let named = got.detail.contains(&replica::world_model::show(gate));
        assert!(
            named && got.detail.contains("Knock, or go round."),
            "{got:?}"
        );
    };
    let (out, far, inside) = ([40, -32], [42, -26], [40, -40]);
    done(goes(&mut keeps, &mut own, one, out));
    done(goes(&mut comes, &mut theirs, other, far));
    for g in [gate, back] {
        own += 1;
        does(&mut keeps, w, one, own, "eden:lock", Some(g));
    }
    locked(goes(&mut comes, &mut theirs, other, inside));

    // Its keeper, in and out: it opened and shut for each.
    for to in [inside, out] {
        done(goes(&mut keeps, &mut own, one, to));
        until(w, gate, false);
    }
    assert_eq!(turns(w, gate), (4, false));
    locked(goes(&mut comes, &mut theirs, other, inside));

    // Unlocked: the other comes in, is locked in, and goes out.
    own += 1;
    does(&mut keeps, w, one, own, "eden:unlock", Some(gate));
    done(goes(&mut comes, &mut theirs, other, inside));
    until(w, gate, false);
    own += 1;
    does(&mut keeps, w, one, own, "eden:lock", Some(gate));
    done(goes(&mut comes, &mut theirs, other, far));
    until(w, gate, false);
    assert_eq!(turns(w, gate), (8, false));

    // Locked while the other is on the way in: told, and with the second gate unlocked in by that one.
    for round in [false, true] {
        let first = if round { vec![gate, back] } else { vec![gate] };
        for g in first {
            own += 1;
            does(&mut keeps, w, one, own, "eden:unlock", Some(g));
        }
        theirs += 1;
        walk(&mut comes, w, other, theirs, inside[0] * M, inside[1] * M);
        std::thread::sleep(Duration::from_secs(2));
        own += 1;
        does(&mut keeps, w, one, own, "eden:lock", Some(gate));
        let got = socket_end(&mut comes);
        if !round {
            locked(got);
            done(goes(&mut comes, &mut theirs, other, far));
            continue;
        }
        done(got);
        until(w, back, false);
        assert_eq!(turns(w, back), (2, false), "it went round");
    }
}

/// The Soul whose body `body` is; the body itself where the world was seeded with no Soul apart from it.
fn soul_of(w: &Seeded, body: Id) -> Id {
    let (copy, _) = served_copy_by(w, &mut |_, _| ());
    let t = copy.tree();
    let mut of = t.links_at(body).iter();
    let soul = of.find(|e| replica::world_model::plain(t.ty(e).as_str()) == "souls:body-of");
    soul.map_or(body, |e| e.other)
}

/// Two Souls at the gates of a [`Yard`], each on a socket of its own.
struct Two {
    s: [UnixStream; 2],
    who: [Id; 2],
    n: [u64; 2],
}

impl Two {
    fn at(y: &Yard, n: [u64; 2]) -> Two {
        let s = [0, 1].map(|_| {
            let s = connect_socket(&y.socket);
            s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
            s
        });
        let who = [y.w.souls[0], y.w.souls[1]];
        Two { s, who, n }
    }

    /// Soul `k` walks to `to`: empty, or the refusal.
    fn goes(&mut self, y: &Yard, k: usize, to: [i64; 2]) -> String {
        self.n[k] += 1;
        let (s, n) = (&mut self.s[k], self.n[k]);
        walk(s, &y.w, self.who[k], n, to[0] * M, to[1] * M);
        let got = socket_end(s);
        println!(
            "Soul {k} to {to:?}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        got.reason
    }

    /// Soul `k` does `verb` at `on`: empty, or the refusal.
    fn acts(&mut self, y: &Yard, k: usize, verb: &str, on: Id) -> String {
        self.n[k] += 1;
        let got = asks(&mut self.s[k], &y.w, self.who[k], self.n[k], verb, Some(on));
        println!(
            "Soul {k} {verb}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        got.reason
    }
}

/// #11537: whoever a creator gives a gate to locks it and goes in and out; given to another, the key is that one's at once,
/// and after the world starts anew too. Before it is given to anybody nobody locks it.
#[tokio::test(flavor = "multi_thread")]
async fn i11537_whoever_is_given_a_gate_has_its_key() {
    const NO: &str = "not-permitted";
    let mut y = yard("i11537-given", Lock::Owner).await;
    let (gate, back) = (y.gate, y.back.expect("a second gate"));
    let mut two = Two::at(&y, [0, 0]);
    let souls = two.who.map(|b| soul_of(&y.w, b));
    let (out, far, inside) = ([40, -32], [42, -26], [40, -40]);
    assert_eq!(two.goes(&y, 0, out), "");
    assert_eq!(two.goes(&y, 1, far), "");
    assert_eq!(two.acts(&y, 0, "eden:lock", gate), NO, "nobody's yet");

    // Both gates are given to the first, who locks them, and goes in and out alone.
    y.give(5, gate, souls[0]).await;
    y.give(6, back, souls[0]).await;
    assert_eq!(two.acts(&y, 1, "eden:lock", gate), NO);
    assert_eq!(two.acts(&y, 0, "eden:lock", gate), "");
    assert_eq!(two.acts(&y, 0, "eden:lock", back), "");
    assert_eq!(two.goes(&y, 1, inside), "walk.door-locked");
    for to in [inside, out] {
        assert_eq!(two.goes(&y, 0, to), "");
        until(&y.w, gate, false);
    }

    // One gate is given to the other: at once it is no longer the first's, who goes round by the one they still have.
    y.give(7, gate, souls[1]).await;
    assert_eq!(two.acts(&y, 0, "eden:unlock", gate), NO);
    let was = turns(&y.w, back).0;
    assert_eq!(two.goes(&y, 0, inside), "");
    until(&y.w, back, false);
    assert_eq!(turns(&y.w, back).0, was + 2, "round by the back");
    assert_eq!(two.goes(&y, 0, out), "");
    until(&y.w, gate, false);
    let was = turns(&y.w, gate).0;
    for to in [inside, far] {
        assert_eq!(two.goes(&y, 1, to), "");
        until(&y.w, gate, false);
    }
    assert_eq!(turns(&y.w, gate).0, was + 4, "the other, in and out");

    // And so it is after the world starts anew.
    let n = two.n;
    drop((two, y.served));
    y.served = serve_with(&y.w, &y.socket, None);
    y.served.line("listening ", 120);
    let mut two = Two::at(&y, n);
    assert_eq!(two.acts(&y, 0, "eden:unlock", gate), NO);
    assert_eq!(two.acts(&y, 1, "eden:unlock", gate), "");
}

/// #11541: a creator's gate that only the world opens keeps everybody out while it is shut, lets in whoever comes once it
/// stands open, and lets out who is inside when it is shut again.
#[tokio::test(flavor = "multi_thread")]
async fn i11541_a_gate_that_only_the_world_opens_keeps_all_out() {
    let mut y = yard("i11541-shut", Lock::World).await;
    let (gate, back) = (y.gate, y.back.expect("a second gate"));
    let mut two = Two::at(&y, [0, 0]);
    let (out, far, inside) = ([40, -32], [42, -26], [40, -40]);
    assert_eq!(two.goes(&y, 0, out), "");
    assert_eq!(two.goes(&y, 1, far), "");
    for k in [0, 1] {
        assert_eq!(two.goes(&y, k, inside), "walk.door-locked");
    }
    assert_eq!((turns(&y.w, gate).0, turns(&y.w, back).0), (0, 0));
    y.set(5, gate, OPENS, Value::Uint(1)).await;
    assert_eq!(two.goes(&y, 0, inside), "");
    y.set(6, gate, OPENS, Value::Uint(0)).await;
    assert_eq!(two.goes(&y, 1, inside), "walk.door-locked");
    assert_eq!(two.goes(&y, 0, out), "", "nobody is shut in");
    for on in [gate, back] {
        until(&y.w, on, false);
    }
    assert_eq!(two.goes(&y, 0, inside), "walk.door-locked");
}
