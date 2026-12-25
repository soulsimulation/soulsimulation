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
    drop((one, other, hand, s));
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (url, tokens) = gateway(&socket, &[maker]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let of = asked_intent(&w, maker, 2_000, ends[0].version, &Asked::UndoOf(third));
    let (got, _) = send(&mut ws, of).await;
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.before-start"));
    assert_eq!(stand(), [false, false, true], "it stands whole");
}

/// Land laid on in two edits, and a wall that the creator builds on the second one's: the undo that names that edit takes no
/// ground from under it, and says that the ground stays and for what. The wall gone, land laid there next goes whole.
#[test]
fn an_undo_by_name_takes_no_land_from_under_what_was_built_on_it() {
    let d = scratch("undo-named-land");
    let w = seed(&d, &edge_walk::passage_world_and(&[]), 1, (15, 8));
    let (id, maker) = creator(0xc6);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut edits = connect_socket(&socket);
    let (mut sequence, mut version) = (0, 0);
    let mut ask = |asked: Asked| {
        loop {
            sequence += 1;
            let bytes = asked_intent(&w, maker, sequence, version, &asked);
            let long = u32::try_from(bytes.len()).unwrap();
            edits.write_all(&long.to_be_bytes()).unwrap();
            edits.write_all(&bytes).unwrap();
            let got = socket_answer(&mut edits);
            version = version.max(got.version);
            if got.reason != "edit.stale" {
                println!("[land] {got:?}");
                return got;
            }
        }
    };
    const TILES: u64 = sim::ground::scene::F_TILES;
    let ground = || {
        let world = served_copy(&w).0;
        let node = world.tree().node(world.tree().handle(w.ground).unwrap());
        match node.unwrap().fields().get(&TILES) {
            Some(Value::Array(rows)) => rows.clone(),
            _ => panic!("the ground's tiles"),
        }
    };
    let old = ground();
    let lay = |tx: i64| {
        let zeros = || [Value::Bytes(vec![0; 16]), Value::Bytes(vec![0])];
        let tile = |tz: i64| Value::Array([int(tx), int(tz)].into_iter().chain(zeros()).collect());
        let (node, rows) = (Ref::Node(w.ground), vec![tile(-1), tile(0)]);
        let field = TILES;
        Asked::Batch(vec![Op::Rows { node, field, rows }], None)
    };
    let mut done = |asked: Asked| {
        let got = ask(asked);
        assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
        got
    };
    let [_, outer] = [1, 2].map(|tx| done(lay(tx)).entries[0]);
    let built = done(Asked::Batch(vec![wall(&w, 80 * M, 16 * M)], None));
    let all = ground();
    assert_eq!(all.len(), old.len() + 4);

    // Left and never taken from under it: what stays is the ground, for the wall that stands on it.
    let got = ask(Asked::UndoOf(outer));
    assert!(ground() == all, "the outer land stands: {got:?}");
    let [(thing, fact, field, why, by)] = &got.left[..] else {
        panic!("one fact stays: {got:?}")
    };
    let said = (*thing, fact.as_str(), *field, why.as_str(), *by);
    let wall = Some(built.names[&1]);
    assert_eq!(said, (w.ground, "field", Some(TILES), "taken", wall));

    // With the wall gone nothing holds the next land laid there.
    let mut done = |asked: Asked| {
        let got = ask(asked);
        assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
        got
    };
    done(Asked::UndoOf(built.entries[0]));
    let more = done(lay(3)).entries[0];
    assert_eq!(ground().len(), all.len() + 2);
    done(Asked::UndoOf(more));
    assert!(ground() == all, "and it goes whole");
}
