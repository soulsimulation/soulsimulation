//! #10541: an undo that names its edit takes back that one, wherever it is among those kept, and no other: not one from
//! the creator's other window that is newer, nor, when it is sent twice, the one before.
use super::*;
use replica::edit::kept::{Edit as Kept, State};

/// The creator's kept edits in an answer frame, newest first.
fn kept_in(v: &Value) -> Vec<Kept> {
    let Value::Map(f) = v else { panic!("a frame") };
    let Some(Value::Map(a)) = f.get(&2) else {
        panic!("an answer")
    };
    let Some(Value::Array(edits)) = a.get(&4) else {
        panic!("the kept edits, not {a:?}")
    };
    let edits = edits.iter().map(|e| Kept::read(e).expect("an edit"));
    edits.collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_undo_that_names_its_edit_takes_that_one_back_and_no_other() {
    let d = scratch("undo-named");
    let w = seed(&d, &testworld::generate(1, 0).unwrap().text, 1, (-40, 30));
    let (id, creator) = creator(0xc4);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 60);
    // The creator's two windows, each signed in for itself.
    let (url, tokens) = gateway(&socket, &[creator, creator]).await;
    let mut windows = [
        sign_in(&url, &tokens[0]).await,
        sign_in(&url, &tokens[1]).await,
    ];
    let (mut sequence, mut version) = (0, 0);
    let mut ask = async |window: usize, asked: Asked| {
        loop {
            sequence += 1;
            let ws = &mut windows[window];
            put(ws, asked_intent(&w, creator, sequence, version, &asked)).await;
            let v = next(ws).await;
            let got = read_answer(&v);
            version = version.max(got.version);
            if got.reason != "edit.stale" {
                return (got, v);
            }
        }
    };
    let step = |s: &str| Some(("town".to_owned(), s.to_owned()));
    let done = |got: &Got| (got.kind, got.reason.clone()) == (1, String::new());
    let refused = |got: &Got, reason: &str| (got.kind, got.reason.as_str()) == (2, reason);

    // Two steps of a build from one window, then an edit from the other.
    for (window, x, step) in [(0, -30, step("a")), (0, -27, step("b")), (1, -25, None)] {
        let ops = vec![wall(&w, x * M, 30 * M)];
        let (got, _) = ask(window, Asked::Batch(ops, step)).await;
        assert!(done(&got), "a wall: {got:?}");
    }
    let list = kept_in(&ask(0, Asked::Kept(None)).await.1);
    let steps: Vec<_> = list.iter().map(|e| e.step.clone()).collect();
    assert_eq!(steps, [None, step("b"), step("a")]);
    let [other, b, a] = [0, 1, 2].map(|k| list[k].first);

    // The build's window takes its first step back: the other window's edit is newer, and so is its second; both stand.
    let (got, _) = ask(0, Asked::UndoOf(a)).await;
    assert!(done(&got), "{got:?}");
    let now = kept_in(&ask(0, Asked::Kept(None)).await.1);
    let states: Vec<_> = now.iter().map(|e| e.state).collect();
    assert_eq!(states, [State::Undone, State::Made, State::Made]);
    assert_eq!([now[1].first, now[2].first], [other, b]);
    let (got, _) = ask(0, Asked::RedoOf(now[0].first)).await;
    assert!(done(&got), "{got:?}");
    let a = kept_in(&ask(0, Asked::Kept(None)).await.1)[0].first;

    // Sent twice, as after an answer that never came: one is taken back, the second refused.
    let (got, _) = ask(1, Asked::UndoOf(other)).await;
    assert!(done(&got), "{got:?}");
    let (got, _) = ask(1, Asked::UndoOf(other)).await;
    assert!(refused(&got, "undo.not-kept"), "{got:?}");
    let now = kept_in(&ask(0, Asked::Kept(None)).await.1);
    let states: Vec<_> = now.iter().map(|e| e.state).collect();
    assert_eq!(states, [State::Undone, State::Redone, State::Made]);
    assert_eq!([now[1].first, now[2].first], [a, b], "the build stands");

    // A redo names the undone one the same way.
    let (got, _) = ask(1, Asked::RedoOf(b)).await;
    assert!(refused(&got, "undo.not-kept"), "{got:?}");
    let (got, _) = ask(1, Asked::RedoOf(now[0].first)).await;
    assert!(done(&got), "{got:?}");

    // And all of it goes, each by its name, to the last.
    for left in (0..3).rev() {
        let list = kept_in(&ask(0, Asked::Kept(None)).await.1);
        let next = list.iter().find(|e| e.state != State::Undone).unwrap();
        let (got, _) = ask(0, Asked::UndoOf(next.first)).await;
        assert!(done(&got), "{left} left: {got:?}");
    }
    let (got, _) = ask(0, Asked::UndoOf(a)).await;
    assert!(refused(&got, "undo.nothing"), "{got:?}");
}

/// Three chairs. The undo that names the oldest is refused while somebody sits in it, who sits on, and the newer ones
/// stand; got up from, it goes alone. Then two undos that name the same edit at the same time: one takes it back, the
/// other nothing. And one named before the world starts again and sent after: refused, and the edit stands whole.
#[tokio::test(flavor = "multi_thread")]
async fn an_undo_by_name_takes_no_seat_from_under_anybody_nor_twice_nor_half() {
    let (text, chair) = seat_world();
    let im = import_eden::load(&text).unwrap();
    let source = im.tree.handle(im.nodes[chair]).unwrap();
    let source = im.tree.node(source).unwrap();
    let (kind, fields) = (source.kind().clone(), source.fields().clone());
    let (x, z) = clear_row(&text);
    let d = scratch("undo-named-seat");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, &text, 1, (x, z), Some(&entries));
    let (id, maker) = creator(0xc5);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let soul = Actor::Soul(w.souls[0]);
    let (url, tokens) = gateway(&socket, &[maker, maker, soul]).await;
    let mut one = sign_in(&url, &tokens[0]).await;
    let mut other = sign_in(&url, &tokens[1]).await;
    let mut hand = sign_in(&url, &tokens[2]).await;
    let (mut sequence, mut version) = (0, 0);
    let mut ask = async |ws: &mut Ws, asked: Asked| {
        loop {
            sequence += 1;
            put(ws, asked_intent(&w, maker, sequence, version, &asked)).await;
            let v = next(ws).await;
            let got = read_answer(&v);
            version = version.max(got.version);
            if !["edit.stale", "edit.body-stale"].contains(&&*got.reason) {
                return (got, v);
            }
        }
    };
    let mut chairs = Vec::new();
    for dx in [1, 4, 7] {
        let op = Op::Place {
            name: 1,
            kind: kind.clone(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: Vec3::new((x + dx) * M, 0, z * M - 509_000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: fields.clone(),
        };
        let (got, _) = ask(&mut one, Asked::Batch(vec![op], None)).await;
        assert_eq!(got.kind, 1, "a chair: {got:?}");
        chairs.push(got.names[&1]);
    }
    let (told, v) = ask(&mut one, Asked::Kept(None)).await;
    let list = kept_in(&v);
    let [third, second, first] = [0, 1, 2].map(|k| list[k].first);
    let stand = || {
        let live = served_copy(&w).0;
        [0, 1, 2].map(|k| live.tree().handle(chairs[k]).is_some())
    };
    let act = |sequence, verb: &str, target: Option<Id>, version| {
        let asked = Intent {
            actor: soul,
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters: BTreeMap::new(),
            sequence,
            basis: basis(w.root.scope(), version),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        encode(&asked.to_value()).unwrap()
    };

    let sit = act(1, "eden:sit", Some(chairs[0]), told.version);
    let sat = send_ended(&mut hand, sit).await;
    assert_eq!(sat.kind, 1, "the Soul sits: {sat:?}");
    let (got, _) = ask(&mut one, Asked::UndoOf(first)).await;
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.in-use"));
    assert_eq!(stand(), [true; 3], "nothing went");
    let rose = send_ended(&mut hand, act(2, "eden:rise", None, sat.version)).await;
    assert_eq!(rose.kind, 1, "the Soul rises: {rose:?}");
    // The end of a walk says that the risen body stands on the floor again.
    let walk = act(3, "eden:walk", Some(chairs[2]), rose.version);
    let walked = send_ended(&mut hand, walk).await;
    assert_eq!(walked.kind, 1, "and walks off: {walked:?}");
    let (got, _) = ask(&mut one, Asked::UndoOf(first)).await;
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    assert_eq!(stand(), [false, true, true], "that one alone");

    // Both windows name the second at once, against the same version.
    let of = Asked::UndoOf(second);
    put(&mut one, asked_intent(&w, maker, 1_000, got.version, &of)).await;
    put(&mut other, asked_intent(&w, maker, 1_001, got.version, &of)).await;
    let mut ends = [
        read_answer(&next(&mut one).await),
        read_answer(&next(&mut other).await),
    ];
    println!("the two at once: {ends:?}");
    ends.sort_by_key(|got| got.kind);
    assert_eq!((ends[0].kind, ends[1].kind), (1, 2), "{ends:?}");
    let why = ends[1].reason.as_str();
    assert!(["undo.not-kept", "edit.stale"].contains(&why), "{ends:?}");
    assert_eq!(stand(), [false, false, true]);

    // The third is named, and the world starts again before its undo is sent.
    super::undo_first::undo_filed(&w, id, 1_000);
    drop((one, other, hand, s));
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (url, tokens) = gateway(&socket, &[maker]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let of = asked_intent(&w, maker, 2_000, ends[0].version, &Asked::UndoOf(third));
    let (got, _) = send(&mut ws, of).await;
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    assert_eq!(stand(), [false; 3], "that one, and no other");
}

/// The creator's edits on the world's socket, each asked again while the world has moved on since it was planned.
struct Asks<'a> {
    w: &'a Seeded,
    maker: Actor,
    socket: UnixStream,
    sequence: u64,
    version: u64,
}

const TILES: u64 = sim::ground::scene::F_TILES;

impl Asks<'_> {
    fn ask(&mut self, asked: Asked) -> Got {
        loop {
            self.sequence += 1;
            let bytes = asked_intent(self.w, self.maker, self.sequence, self.version, &asked);
            let long = u32::try_from(bytes.len()).unwrap();
            self.socket.write_all(&long.to_be_bytes()).unwrap();
            self.socket.write_all(&bytes).unwrap();
            let got = socket_answer(&mut self.socket);
            self.version = self.version.max(got.version);
            if !["edit.stale", "edit.body-stale"].contains(&&*got.reason) {
                println!("[land] {got:?}");
                return got;
            }
        }
    }

    /// One that is done whole.
    fn done(&mut self, asked: Asked) -> Got {
        let got = self.ask(asked);
        assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
        got
    }

    /// One flat tile more of the ground, by its edit's number.
    fn lay(&mut self, tx: i64, tz: i64) -> u64 {
        let flat = [Value::Bytes(vec![0; 16]), Value::Bytes(vec![0])];
        let tile = Value::Array([int(tx), int(tz)].into_iter().chain(flat).collect());
        let (node, field, rows) = (Ref::Node(self.w.ground), TILES, vec![tile]);
        let op = Op::Rows { node, field, rows };
        self.done(Asked::Batch(vec![op], None)).entries[0]
    }

    /// The tiles of the open ground.
    fn ground(&self) -> Vec<Value> {
        let world = served_copy(self.w).0;
        let node = world
            .tree()
            .node(world.tree().handle(self.w.ground).unwrap());
        match node.unwrap().fields().get(&TILES) {
            Some(Value::Array(rows)) => rows.clone(),
            _ => panic!("the ground's tiles"),
        }
    }

    /// The undo of the edit `land` takes no ground from under `on`, and says so.
    fn stays_under(&mut self, land: u64, on: Id) {
        let was = self.ground();
        let got = self.ask(Asked::UndoOf(land));
        assert!(self.ground() == was, "the land stands: {got:?}");
        let [(thing, fact, field, why, by)] = &got.left[..] else {
            panic!("one fact stays: {got:?}")
        };
        let said = (*thing, fact.as_str(), *field, why.as_str(), *by);
        let ground = self.w.ground;
        assert_eq!(said, (ground, "field", Some(TILES), "taken", Some(on)));
    }
}

/// Land laid on in an edit, and a wall that the creator builds on it: the undo that names that edit takes no ground from
/// under it. The wall gone, the same undo is refused while a Soul stands there, who stands on; and with nobody there it
/// brings the old ground back to the bit. Once more it says that it can't.
#[test]
fn an_undo_by_name_takes_no_land_from_under_a_wall_or_a_soul() {
    let d = scratch("undo-named-land");
    let w = seed(&d, &edge_walk::passage_world_and(&[]), 1, (24, 8));
    let (id, maker) = creator(0xc6);
    static_creator(&w, id);
    let at = d.join("s");
    let s = serve_with(&w, &at, None);
    s.line("listening ", 120);
    let (sequence, version) = (0, 0);
    let mut asks = Asks {
        w: &w,
        maker,
        socket: connect_socket(&at),
        sequence,
        version,
    };
    let old = asks.ground();
    let land = asks.lay(1, 0);
    let ops = vec![wall(&w, 48 * M, 16 * M)];
    let built = asks.done(Asked::Batch(ops, None));
    asks.stays_under(land, built.names[&1]);
    asks.done(Asked::UndoOf(built.entries[0]));

    let mut soul = connect_socket(&at);
    let long = Duration::from_secs(60);
    soul.set_read_timeout(Some(long)).unwrap();
    walk(&mut soul, &w, w.souls[0], 1, 40 * M, 8 * M);
    let got = socket_end(&mut soul);
    assert_eq!(got.kind, 1, "it walks onto the new land: {got:?}");
    let all = asks.ground();
    let got = asks.ask(Asked::UndoOf(land));
    let refused = (2, replica::edit::BURIES);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        refused,
        "a Soul stands there"
    );
    let who = replica::world_model::show(body_of(&w, w.souls[0]));
    let words = format!("would bury Soul {who} where it stands");
    assert!(got.detail.contains(&words), "it says who: {}", got.detail);
    assert!(asks.ground() == all, "it stands on");
    walk(&mut soul, &w, w.souls[0], 2, 24 * M, 8 * M);
    let got = socket_end(&mut soul);
    assert_eq!(got.kind, 1, "and walks back: {got:?}");
    asks.done(Asked::UndoOf(land));
    assert!(asks.ground() == old, "the old ground, to the bit");
    let got = asks.ask(Asked::UndoOf(land));
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.nothing"));
}

/// New land stays under each sort of thing that came on it later, wherever that thing's own origin is: a crate, a road
/// that is only its line, and one that is only the floor it holds. Each of them taken away by hand, by an edit of the
/// creator's own, the same undo named once more takes the land.
#[test]
fn an_undo_by_name_takes_no_land_from_under_a_crate_a_road_or_a_floor() {
    use import_eden::{F_LINE, F_LINE_WIDTH};
    use replica::kinds::defined;
    const WAY: &[u8] = br#"{"format":"souls-entry/1","kind":"yard:way","owner":"thing","state":{},"children":{"thing":{"kind":"thing","most":256},"floor":{"kind":"eden:floor","most":256}}}"#;
    let text = edge_walk::passage_world_and(&[]);
    let im = import_eden::load(&text).unwrap();
    let mut kinds = im.rules.kinds.keys();
    let floor = kinds.find(|k| k.starts_with("eden:floor@")).unwrap();
    let floor = Name::new(floor).unwrap();
    let thing = Name::new(&defined::read(WAY, &|_| false).unwrap().full).unwrap();
    let d = scratch("undo-named-road");
    let w = seed(&d, &text, 1, (24, 8));
    let (id, maker) = creator(0xc7);
    static_creator(&w, id);
    let at = d.join("s");
    let s = serve_with(&w, &at, None);
    s.line("listening ", 120);
    let (sequence, version) = (0, 0);
    let mut asks = Asks {
        w: &w,
        maker,
        socket: connect_socket(&at),
        sequence,
        version,
    };
    // Definitions that a ground without any gets, as the first of an addition's edits brings them, go again whole.
    let row = ["souls:hut@1", "{}"].map(|s| Value::Bytes(s.as_bytes().to_vec()));
    let to = Value::Array(vec![Value::Array(row.to_vec())]);
    let (node, field) = (Ref::Node(w.ground), import_eden::F_DEF_BODIES);
    let op = Op::Set { node, field, to };
    let drawn = asks.done(Asked::Batch(vec![op], None)).entries[0];
    asks.done(Asked::UndoOf(drawn));

    let define = Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(WAY.to_vec()))]),
    };
    asks.done(Asked::Batch(vec![define], None));

    let old = asks.ground();
    let land = asks.lay(1, 0);
    // The middle of the new tile, mm; the road comes from the old land.
    let (from, x, z) = (18_000, 48_000, 16_000);
    let list = |v: &[i64]| Value::Array(v.iter().map(|n| int(*n)).collect());
    let put = |name: u64, kind: &Name, parent: Ref, x: i64, fields: Vec<(u64, Value)>| Op::Place {
        name,
        kind: kind.clone(),
        parent,
        at: Spot {
            slot: None,
            position: Vec3::new(x * 1000, 0, z * 1000 * i64::from(x != 0)),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: fields.into_iter().collect(),
    };
    let on = Ref::Node(w.ground);
    let line = Value::Array(vec![list(&[from, z]), list(&[x, z])]);
    let ring = [
        [-1_000, -1_000],
        [30_000, -1_000],
        [30_000, 1_000],
        [-1_000, 1_000],
    ];
    let ring = ring.iter().map(|p| list(p)).collect();
    let top = Value::Array(vec![Value::Array(vec![int(0), Value::Array(ring)])]);
    let mut deck = put(
        2,
        &floor,
        Ref::New(1),
        0,
        vec![(replica::select::F_SURFACES, top)],
    );
    if let Op::Place { at, .. } = &mut deck {
        at.support = Support::None;
    }
    for ops in [
        vec![put(1, &w.wall, on, x, vec![])],
        vec![put(
            1,
            &thing,
            on,
            0,
            vec![(F_LINE, line), (F_LINE_WIDTH, int(2_000))],
        )],
        vec![put(1, &thing, on, from, vec![]), deck],
    ] {
        let laid = asks.done(Asked::Batch(ops, None)).names[&1];
        asks.stays_under(land, laid);
        let node = Ref::Node(laid);
        asks.done(Asked::Batch(vec![Op::Remove { node }], None));
    }
    asks.done(Asked::UndoOf(land));
    assert!(asks.ground() == old, "the old ground, to the bit");
}

/// A tile of the ground, `height` mm all over.
fn tile([tx, tz]: [i64; 2], height: i32) -> Value {
    let heights = Value::Bytes(height.to_le_bytes().repeat(4));
    Value::Array(vec![int(tx), int(tz), heights, Value::Bytes(vec![0])])
}

/// Land goes out again by what was laid of it, also when the world has started again since and keeps no history of it
/// (#10541). A tile that somebody has shaped since stays, one that a wall stands on, and one that a Soul stands on; each
/// refusal names what is in the way, and changes nothing. What goes comes back with an undo; and all of it gone leaves
/// the old ground, to the bit.
#[test]
fn land_is_taken_out_after_a_start_but_for_what_is_another_by_now_or_stood_on() {
    let d = scratch("rows-out-land");
    let w = seed(&d, &edge_walk::passage_world_and(&[]), 1, (24, 8));
    let (id, maker) = creator(0xc8);
    static_creator(&w, id);
    let at = d.join("s");
    let s = serve_with(&w, &at, None);
    s.line("listening ", 120);
    let mut asks = Asks {
        w: &w,
        maker,
        socket: connect_socket(&at),
        sequence: 0,
        version: 0,
    };
    let old = asks.ground();
    let first = asks.lay(1, 0);
    asks.lay(2, 0);
    asks.lay(3, 0);
    let ops = vec![wall(&w, 80 * M, 16 * M)];
    let built = asks.done(Asked::Batch(ops, None)).names[&1];
    let (sequence, version) = (asks.sequence, asks.version);
    drop((asks, s));
    let _ = std::fs::remove_file(w.dir.join("edits.kept"));

    let s = serve_with(&w, &at, None);
    s.line("listening ", 120);
    let mut asks = Asks {
        w: &w,
        maker,
        socket: connect_socket(&at),
        sequence,
        version,
    };
    let got = asks.ask(Asked::UndoOf(first));
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.before-start"));
    let node = Ref::Node(w.ground);
    let out = |xs: &[i64]| {
        let named = xs.iter().map(|x| {
            let hash = replica::edit::row_hash(&tile([*x, 0], 0)).expect("a row");
            Value::Array(vec![int(*x), int(0), Value::Bytes(hash.to_vec())])
        });
        let (field, rows) = (TILES, named.collect());
        Asked::Batch(vec![Op::RowsOut { node, field, rows }], None)
    };
    let shaped = |height: i32| {
        let (field, rows) = (TILES, vec![tile([3, 0], height)]);
        Asked::Batch(vec![Op::Rows { node, field, rows }], None)
    };
    asks.done(shaped(500));
    let all = asks.ground();
    let refused = |asks: &mut Asks<'_>, xs: &[i64], name: &str, words: &[&str]| {
        let got = asks.ask(out(xs));
        assert_eq!((got.kind, got.reason.as_str()), (2, name), "{got:?}");
        for said in words {
            assert!(got.detail.contains(said), "{said}: {got:?}");
        }
        assert!(asks.ground() == all, "nothing went: {got:?}");
    };
    refused(&mut asks, &[1, 3], "edit.rows-changed", &["(3, 0)"]);
    let thing = replica::world_model::show(built);
    let on = sim::edit::terrain::STANDS_ON;
    refused(&mut asks, &[1, 2], on, &["(2, 0)", &thing]);

    let mut soul = connect_socket(&at);
    soul.set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    walk(&mut soul, &w, w.souls[0], 1, 40 * M, 8 * M);
    let got = socket_end(&mut soul);
    assert_eq!(got.kind, 1, "it walks onto the new land: {got:?}");
    let under = sim::edit::terrain::UNDER_SOUL;
    refused(&mut asks, &[1], under, &[]);
    walk(&mut soul, &w, w.souls[0], 2, 24 * M, 8 * M);
    let got = socket_end(&mut soul);
    assert_eq!(got.kind, 1, "and walks back: {got:?}");

    // From among the others, and back into its place.
    let went = asks.done(out(&[1])).entries[0];
    let mut without = all.clone();
    without.remove(old.len());
    assert!(asks.ground() == without, "the one, and the rest as it was");
    asks.done(Asked::UndoOf(went));
    assert!(asks.ground() == all, "back in its place");
    asks.done(out(&[1]));
    refused_again(&mut asks, out(&[1]));

    let node = Ref::Node(built);
    asks.done(Asked::Batch(vec![Op::Remove { node }], None));
    asks.done(shaped(0));
    asks.done(out(&[2, 3]));
    assert!(asks.ground() == old, "the old ground, to the bit");
}

/// What has gone already is not there to go once more.
fn refused_again(asks: &mut Asks<'_>, asked: Asked) {
    let got = asks.ask(asked);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.rows-changed"));
}
