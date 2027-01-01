//! #9876: the first state, stock and opening hours a creator sets on a thing are undone, and so is every edit before
//! them, back to the start, and all of it is done again. A placed thing holds none of its kind's states, so the first
//! set of one added a field; its undo was refused `undo.no-inverse`, and so was every undo after it.
use super::*;
use replica::kinds::defined;
use replica::schedule::{F_HOURS, Hours};

/// The candle's `lit` and the postbox's `locked` and `letters` (`content/kinds`), the creator's lamp's `hue`.
const LIT: u64 = 28;
const LOCKED: u64 = 28;
const LETTERS: u64 = 29;
const HUE: u64 = 28;

/// The creator's edits, undos and redos, each sent again on `edit.stale`.
struct Creator<'a> {
    w: &'a Seeded,
    s: UnixStream,
    actor: Actor,
    sequence: u64,
    planned: u64,
}

impl Creator<'_> {
    fn ask(&mut self, asked: &Asked) -> Got {
        loop {
            self.sequence += 1;
            let bytes = asked_intent(self.w, self.actor, self.sequence, self.planned, asked);
            self.s
                .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                .unwrap();
            self.s.write_all(&bytes).unwrap();
            let got = socket_answer(&mut self.s);
            self.planned = self.planned.max(got.version);
            if got.reason != "edit.stale" {
                return got;
            }
        }
    }

    fn edit(&mut self, what: &str, ops: Vec<Op>) -> Got {
        let got = self.ask(&Asked::Batch(ops, None));
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        got
    }

    fn set(&mut self, node: Id, field: u64, to: Value) {
        let node = Ref::Node(node);
        self.edit("a set", vec![Op::Set { node, field, to }]);
    }
}

/// Waits until the world has filed its history with `creator`'s act `sequence` in it (`worldd::kept_edits`).
pub(super) fn undo_filed(w: &Seeded, creator: Id, sequence: u64) {
    let end = Instant::now() + Duration::from_secs(30);
    let filed = || {
        let bytes = std::fs::read(w.dir.join("edits.kept")).ok()?;
        let filed = sim::edit::undo::Filed::read(&bytes)?;
        filed.taken.get(&creator).copied()
    };
    while filed().is_none_or(|last| last < sequence) {
        assert!(Instant::now() < end, "the history was not filed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The creator's lamp, whose `hue` is `default` until it is set: each default is a revision of its own.
fn lamp(default: u64) -> String {
    format!(
        r#"{{"format":"souls-entry/1","kind":"garden:lamp","owner":"thing","state":{{"hue":{{"n":{HUE},"type":"int","default":{default},"min":0,"max":9,"audience":{{"rule":"everyone"}}}}}},"geometry":{{"bounds_mm":[200,300,200]}},"text":{{"name":"lamp"}}}}"#
    )
}

fn define(w: &Seeded, record: &str) -> Op {
    Op::Place {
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
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
    }
}

/// A thing on the open ground, `x` mm along from the first.
fn stands(w: &Seeded, name: u64, kind: &str, x: i64) -> Op {
    Op::Place {
        name,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: v3((x - 38_000) * 1000, 0, 30_000_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

/// `field` of `node` on the served log's world; none when the thing is gone or has no such field.
fn field(w: &Seeded, node: Id, field: u64) -> Option<Value> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let n = t.node(t.handle(node)?)?;
    n.fields().get(&field).cloned()
}

fn stands_yet(w: &Seeded, node: Id) -> bool {
    served_copy(w).0.tree().handle(node).is_some()
}

#[test]
fn i9876_the_first_state_stock_and_hours_of_a_thing_are_undone_to_the_start_and_done_again() {
    let d = scratch("i9876");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in [
        "body/humanoid.json",
        "lights/candle.json",
        "signage/letter.json",
        "signage/postbox.json",
    ] {
        let name = file.rsplit('/').next().unwrap();
        std::fs::copy(kinds.join(file), entries.join(name)).unwrap();
    }
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, 1, (-40, 30), Some(&entries));
    let (id, actor) = creator(0xc9);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let pinned = |plain: &str| {
        let (_, rules) = served_copy(&w);
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        rules.kinds.keys().find(full).expect("pinned").clone()
    };
    let mut c = Creator {
        w: &w,
        s: connect_socket(&socket),
        actor,
        sequence: 0,
        planned: 0,
    };
    // Nine edits: a lamp's kind, four things placed, the lamp's kind again with another default, and the first
    // states, stock and hours of the things.
    c.edit("the lamp's kind", vec![define(&w, &lamp(3))]);
    let lamp_kind = defined::read(lamp(3).as_bytes(), &|_| false).unwrap().full;
    let placed = c.edit(
        "a candle, two postboxes and a lamp",
        vec![
            stands(&w, 1, &pinned("eden:candle"), 0),
            stands(&w, 2, &pinned("eden:postbox"), 1_500),
            stands(&w, 3, &lamp_kind, 3_000),
            stands(&w, 4, &pinned("eden:postbox"), 4_500),
        ],
    );
    let [candle, postbox, lamp_id, other] = [1, 2, 3, 4].map(|n| placed.names[&n]);
    c.edit("another lamp's kind", vec![define(&w, &lamp(7))]);
    let nine_to_five = Value::Array(vec![
        Hours::Weekly(31, 32_400_000_000, 61_200_000_000).to_value(),
    ]);
    // Each thing's field, what it is set to, and what it reads as with none: the default of its own kind's revision,
    // and no hours, which an empty list is not (that is a place always closed).
    let first = [
        ("lock of the other", other, LOCKED, Value::Uint(0), 1),
        ("lit", candle, LIT, Value::Uint(1), 0),
        ("locked", postbox, LOCKED, Value::Uint(0), 1),
        ("letters", postbox, LETTERS, Value::Uint(200), 0),
        ("hours", postbox, F_HOURS, nine_to_five, 0),
        ("hue", lamp_id, HUE, Value::Uint(9), 3),
    ];
    for (name, node, n, to, _) in &first {
        assert_eq!(
            field(&w, *node, *n),
            None,
            "{name} is not written at a place"
        );
        c.set(*node, *n, to.clone());
        assert_eq!(field(&w, *node, *n).as_ref(), Some(to), "{name} is set");
    }

    // A Soul's acts read the things as the world does: one asks for what the thing is not, and is refused for it.
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-38_000_000, 0, 29_300_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "the Soul walks to them: {got:?}");
    let refused = |hand: &mut Hand, verb: &str, node: Id| {
        let got = hand.act(verb, node, BTreeMap::new());
        println!("{verb}: {got:?}");
        assert_eq!((got.kind, got.reason.as_str()), (2, "field_differs"));
    };
    refused(&mut hand, "eden:light", candle);
    refused(&mut hand, "eden:unlock", postbox);

    // Undone to the start, the newest first.
    for (name, node, n, _, none) in first.iter().rev() {
        let got = c.ask(&Asked::Undo);
        println!("undo of the first {name}: {got:?}");
        assert_eq!(got.kind, 1, "the first {name} is undone: {got:?}");
        assert_eq!(field(&w, *node, *n), Some(Value::Uint(*none)), "{name}");
    }
    refused(&mut hand, "eden:put_out", candle);
    refused(&mut hand, "eden:lock", postbox);
    for what in ["the other lamp's kind", "the things", "the lamp's kind"] {
        let got = c.ask(&Asked::Undo);
        println!("undo of {what}: {got:?}");
        assert_eq!(got.kind, 1, "{what}: {got:?}");
    }
    for node in [candle, postbox, lamp_id, other] {
        assert!(!stands_yet(&w, node), "undone to the start");
    }
    let got = c.ask(&Asked::Undo);
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.nothing"));

    // And all of it done again.
    for k in 0..3 + first.len() {
        let got = c.ask(&Asked::Redo);
        assert_eq!(got.kind, 1, "redo {k}: {got:?}");
    }
    let got = c.ask(&Asked::Redo);
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.nothing-to-redo"));
    for (name, node, n, to, _) in &first {
        assert_eq!(field(&w, *node, *n).as_ref(), Some(to), "{name} is redone");
    }

    // A Soul locks the other postbox, as it was before its unlocking, the oldest of the settings: that is undone too,
    // with nothing left to write and nothing to name.
    let got = hand.act("eden:lock", other, BTreeMap::new());
    assert_eq!(got.kind, 1, "the Soul locks the other postbox: {got:?}");
    for (name, ..) in first.iter().skip(1).rev() {
        let got = c.ask(&Asked::Undo);
        assert_eq!(got.kind, 1, "the first {name} is undone again: {got:?}");
    }
    let got = c.ask(&Asked::Undo);
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");

    // The saved world opens again and reads the same.
    undo_filed(&w, id, c.sequence);
    drop(hand);
    drop(s);
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.sequence = 100;
    refused(&mut hand, "eden:put_out", candle);
    refused(&mut hand, "eden:lock", postbox);
    for (name, node, n, _, none) in &first {
        assert_eq!(field(&w, *node, *n), Some(Value::Uint(*none)), "{name}");
    }

    // The start goes on with the history: what was undone before it is redone, and undone again.
    let mut c = Creator {
        w: &w,
        s: connect_socket(&socket),
        actor,
        sequence: 1_000,
        planned: 0,
    };
    let refused_as = |c: &mut Creator, asked: Asked, name: &str| {
        let got = c.ask(&asked);
        println!("{got:?}");
        assert_eq!((got.kind, got.reason.as_str()), (2, name));
        got
    };
    assert_eq!(c.ask(&Asked::Redo).kind, 1);
    assert_eq!(c.ask(&Asked::Undo).kind, 1);
    c.set(lamp_id, HUE, Value::Uint(5));
    assert_eq!(c.ask(&Asked::Undo).kind, 1);
    assert_eq!(field(&w, lamp_id, HUE), Some(Value::Uint(3)));
    assert_eq!(c.ask(&Asked::Redo).kind, 1);
    assert_eq!(field(&w, lamp_id, HUE), Some(Value::Uint(5)));
    undo_filed(&w, id, c.sequence);

    // A thing is taken away, and the world starts again: the undo brings it back as it was, by the same id.
    let kept = w.dir.join("edits.kept");
    let older = std::fs::read(&kept).expect("the history's file");
    let node = Ref::Node(lamp_id);
    c.edit("a removal", vec![Op::Remove { node }]);
    undo_filed(&w, id, c.sequence);
    let sequence = c.sequence;
    drop((c, s));
    assert!(!stands_yet(&w, lamp_id));
    let again = |sequence: u64| {
        let s = serve_with(&w, &socket, None);
        s.line("listening ", 120);
        let c = Creator {
            w: &w,
            s: connect_socket(&socket),
            actor,
            sequence,
            planned: 0,
        };
        (s, c)
    };
    let (s, mut c) = again(sequence);
    let got = c.ask(&Asked::Undo);
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    assert!(stands_yet(&w, lamp_id));
    assert_eq!(field(&w, lamp_id, HUE), Some(Value::Uint(5)));
    undo_filed(&w, id, c.sequence);
    let sequence = c.sequence;
    drop((c, s));

    // #10099: where the file is gone, torn, or older than the newest edit (a build that doesn't know it ran since), the
    // start has no history and says so; what is edited from then on is undone.
    for (n, (what, file)) in [
        ("gone", None),
        ("torn", Some(&older[..40])),
        ("older", Some(&older[..])),
    ]
    .into_iter()
    .enumerate()
    {
        match file {
            Some(bytes) => std::fs::write(&kept, bytes).unwrap(),
            None => std::fs::remove_file(&kept).unwrap(),
        }
        let (s, mut c) = again(sequence + 10 * (n as u64 + 1));
        for asked in [Asked::Undo, Asked::Redo] {
            let got = refused_as(&mut c, asked, "undo.before-start");
            assert!(got.detail.contains("change it by hand"), "{what}: {got:?}");
        }
        drop((c, s));
    }
    std::fs::remove_file(&kept).unwrap();
    let (s, mut c) = again(sequence + 100);
    c.set(lamp_id, HUE, Value::Uint(6));
    assert_eq!(c.ask(&Asked::Undo).kind, 1);
    assert_eq!(field(&w, lamp_id, HUE), Some(Value::Uint(5)));
    refused_as(&mut c, Asked::Undo, "undo.before-start");
    drop((c, s));
}

/// #10099: a world in which nothing was edited says so after a start too, whoever acted in it and whatever was refused.
#[test]
fn i10099_a_world_never_edited_has_nothing_to_undo_after_a_start() {
    let d = scratch("i10099");
    let w = seed(&d, &testworld::generate(1, 0).unwrap().text, 1, (-40, 30));
    let (id, actor) = creator(0xca);
    static_creator(&w, id);
    for start in 0..2 {
        let socket = d.join(format!("s{start}"));
        let s = serve_with(&w, &socket, None);
        s.line("listening ", 120);
        let mut c = Creator {
            w: &w,
            s: connect_socket(&socket),
            actor,
            sequence: 100 * start,
            planned: 0,
        };
        for (asked, reason) in [
            (Asked::Undo, "undo.nothing"),
            (Asked::Redo, "undo.nothing-to-redo"),
        ] {
            let got = c.ask(&asked);
            assert_eq!(
                (got.kind, got.reason.as_str()),
                (2, reason),
                "start {start}"
            );
        }
        let mut hand = Hand::new(&socket, &w, w.souls[0]);
        hand.sequence = 100 * start;
        hand.walk_to(w.ground, v3(-38 * M, 0, (29 + start as i64) * M));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "a Soul walks: {got:?}");
        drop(s);
    }
}
