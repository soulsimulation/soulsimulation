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

/// A hedge, a gate that opens and shuts, or with a `lock` one that whoever locked it unlocks, and a stool to sit on, as a
/// creator defines them.
fn records(lock: bool) -> [String; 3] {
    let state = |name: &str, n: u64| {
        format!(
            r#""{name}":{{"n":{n},"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}"#
        )
    };
    let (mut fields, mut links, mut forms, mut opens) =
        (state("open", OPENS), String::new(), String::new(), "");
    if lock {
        fields = format!("{fields},{}", state("locked", LOCKED));
        opens = r#",{"need":"state","field":"locked","is":false,"says":"is_locked"}"#;
        links = r#""links":{"keeper":{"n":1,"from":"soul","most":1,"audience":{"rule":"everyone"}}},"text":{"is_locked":"Knock, or go round."},"#.to_owned();
        let turned = |from: bool, needs: &str, change: &str| {
            let to = !from;
            format!(
                r#"{{"who":"anyone","starts":"act","needs":[{{"need":"state","field":"locked","is":{from}}}{needs}],"steps":[],"effects":[{{"change":"set","field":"locked","to":{to},"event":"lock_turned"}},{{"change":"{change}","link":"keeper","from":"actor","event":"kept"}}]}}"#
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
        format!(
            r#"{{"who":"anyone","starts":"act","needs":[{{"need":"state","field":"open","is":{from}}}{needs}],"steps":[],"effects":[{{"change":"set","field":"open","to":{to},"event":"turned"}}]}}"#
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
    let got = socket_end(s);
    assert_eq!(got.kind, 1, "{verb}: {got:?}");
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
    _served: Served,
}

async fn yard(name: &str, lock: bool) -> Yard {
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
    if lock {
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
        _served: served,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn i11383_a_gate_turns_through_nobody_who_sits_where_it_sweeps() {
    let y = yard("i11383-sits", false).await;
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
    let y = yard("i11442-locked", true).await;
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
