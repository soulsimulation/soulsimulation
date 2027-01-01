//! What a creator's edit changed, told before its part (`view_out/early.rs`).

use super::*;
use crate::view_out::early::{Early, MOST, NAME};
use replica::edit::reverses;
use sim::edit::undo::{Before, History, When};

const SCOPE: Scope = Scope([0xe4; 16]);
fn id(n: u64) -> Id {
    Id::new(SCOPE, n).unwrap()
}

/// An entry of `actor`'s own intent `n`.
fn of(actor: Actor, n: u64, mut e: Effect) -> Effect {
    e.envelope.cause = Cause::Intent(Id::new(Scope([0xe5; 16]), n).unwrap());
    e.envelope.actor = actor;
    e
}
fn creator(n: u64) -> Actor {
    Actor::Creator(Id::new(Scope([0xe6; 16]), n).unwrap())
}
fn changes(seq: u64, node: Id, change: Change) -> Effect {
    let rest = Rest::new();
    w3e_effect(
        seq,
        node,
        Audience::Everyone,
        Body::Changes(vec![ChangeRec { change, rest }]),
    )
}

type Store = directoryd::directory::store::Memory;
struct World {
    h: Header,
    out: PublicWriter<Store>,
    viewer: PublicPlayer,
    record: u64,
    seq: u64,
    /// The world itself, and the edits it can take back.
    live: Replica,
    history: History,
}

impl World {
    /// Things 1 (a closed crate) and 3 (in the open), and 2 inside the crate.
    fn new(name: &str) -> World {
        let h = header();
        let views = scratch(&format!("early-{name}")).join("views");
        let mut actual = Replica::start(h.stored()).unwrap();
        let built = w3e_packet(
            &h,
            vec![
                i3948_create(&h, 0, id(1), h.zone, 5),
                i3948_create(&h, 1, id(2), id(1), 3),
                i3948_create(&h, 2, id(3), h.zone, 3),
            ],
        );
        actual.apply_bytes(&built).unwrap();
        let start = PublicStart {
            root: &views,
            header: &h,
            key: key(&h),
            initial: actual.frozen(),
            record: 0,
            checkpoint: None,
            text: None,
            names: None,
            clock_seed: None,
            history: None,
        };
        let out = PublicWriter::open_hiding(start, Store::default(), i3948_closed(&h)).unwrap();
        let header_bytes = fs::read(views.join(stream::header_path(&h))).unwrap();
        let viewer = PublicPlayer::start(&header_bytes, &out.baseline).unwrap();
        World {
            h,
            out,
            viewer,
            record: 0,
            seq: 3,
            live: actual,
            history: History::default(),
        }
    }
    /// An edit by [`creator`] 1 that the world can take back.
    fn edit(&mut self, n: u64, node: Id, e: Effect) {
        let (at, actor) = (e.envelope.at, creator(1));
        let part = Part::read(&w3e_packet(&self.h, vec![of(actor, n, e)])).unwrap();
        let before = Before::of(self.live.tree(), [node]);
        self.live.apply(&part).unwrap();
        self.history
            .record(&before, &self.live, &part, None, When { at, actor });
        self.push(part.effects.clone());
    }
    /// The world's own undo of the newest edit, or with `redo` its redo.
    fn back(&mut self, redo: bool) {
        let world = replica::edit::World {
            creator: Id::new(Scope([0xe6; 16]), 1).unwrap(),
            kinds: BTreeMap::new(),
        };
        let (at, live, all) = (self.seq as i64 * 50_000, &mut self.live, &mut self.history);
        let r = match redo {
            true => all.redo(live, &world, creator(1), at, &mut |_, _| Ok(())),
            false => all.undo(live, &world, creator(1), at, &mut |_, _| Ok(())),
        };
        let effects = r.unwrap().part.effects.clone();
        assert!(
            !effects.is_empty() && effects.iter().all(|e| reverses(e).is_some()),
            "caused by the edit it takes back, not by an intent"
        );
        self.push(effects);
    }
    /// One record of the world, taken by the stream's writer.
    fn push(&mut self, effects: Vec<Effect>) {
        self.seq += effects.len() as u64;
        self.out
            .push(self.record, &w3e_packet(&self.h, effects))
            .unwrap();
        self.record += 1;
        self.out.early.settle();
    }
    fn path(&self) -> PathBuf {
        self.out.dir.join(NAME)
    }
    fn bytes(&self) -> Option<Vec<u8>> {
        fs::read(self.path()).ok()
    }
    /// What `now` holds: its generation, its part, its version, and its rows by id (none: gone).
    #[allow(clippy::type_complexity)]
    fn now(&self) -> Option<(Vec<u8>, u64, u64, BTreeMap<Id, Option<Value>>)> {
        let m = object_map(&self.bytes()?).unwrap();
        assert_eq!(m[&1], Value::Uint(1));
        let Value::Map(delta) = &m[&4] else {
            panic!("a delta is a map")
        };
        let rows = match delta.get(&2) {
            Some(Value::Array(rows)) => rows
                .iter()
                .map(|r| {
                    let Value::Array(r) = r else {
                        panic!("a row is an array")
                    };
                    (replica::effects::read_id(&r[0]).unwrap(), r.get(1).cloned())
                })
                .collect(),
            _ => BTreeMap::new(),
        };
        Some((
            obj_bytes(&m, 2).unwrap(),
            obj_uint(&m, 3).unwrap(),
            obj_uint(delta, 1).unwrap(),
            rows,
        ))
    }
    /// Cuts the part; what its viewer then holds of `id`, as the state's own row.
    fn cut(&mut self) {
        let n = self.viewer.next();
        self.out.flush().unwrap();
        let part = fs::read(self.out.generation_dir().join(n.to_string())).unwrap();
        self.viewer.play(&part).unwrap();
    }
    fn row(&self, id: Id) -> Option<Value> {
        let Value::Map(m) = self.viewer.state() else {
            panic!("a state is a map")
        };
        let Value::Array(rows) = &m[&2] else {
            panic!("its rows are an array")
        };
        rows.iter().find_map(|r| match r {
            Value::Array(p) if p[0] == id.to_value() => Some(p[1].clone()),
            _ => None,
        })
    }
    fn create(&self, n: u64) -> Effect {
        i3948_create(&self.h, self.seq, id(n), self.h.zone, 3)
    }
}

#[test]
fn an_edit_is_told_at_once_with_the_rows_its_part_then_holds() {
    let mut w = World::new("rows");
    assert!(w.bytes().is_none(), "nothing before an edit");
    let e = w.create(10);
    w.push(vec![of(creator(1), 1, e)]);
    let (generation, part, version, rows) = w.now().expect("told before its part");
    assert_eq!(
        (generation, part, version),
        (w.out.baseline_id().0.to_vec(), w.viewer.next(), w.seq)
    );
    assert_eq!(rows.keys().copied().collect::<Vec<_>>(), [id(10)]);
    // a second edit within the half second, by another creator: both are told, whoever asks
    let e = changes(w.seq, id(3), set(id(3), 41, Value::Uint(7)));
    w.push(vec![of(creator(2), 1, e)]);
    let (_, again, _, rows) = w.now().unwrap();
    assert_eq!(again, part, "the same part will hold it");
    assert_eq!(rows.keys().copied().collect::<Vec<_>>(), [id(3), id(10)]);
    w.cut();
    for (id, row) in &rows {
        assert!(row.is_some() && *row == w.row(*id), "as the part has it");
    }
    // and it goes away by itself
    w.out.early.let_go();
    w.out.early.settle();
    assert!(w.bytes().is_some(), "not before its time");
    w.out.early.age();
    w.out.early.let_go();
    w.out.early.settle();
    assert!(w.bytes().is_none());
}

/// The sky and the weather stand on the world's root, whose change makes the part whole.
#[test]
fn what_an_edit_changes_of_the_whole_world_is_told_too() {
    let mut w = World::new("root");
    let zone = w.h.zone;
    let e = changes(w.seq, zone, set(zone, 41, Value::Uint(7)));
    w.edit(1, zone, e);
    let (_, part, _, rows) = w.now().expect("told before its part");
    assert_eq!(rows.keys().copied().collect::<Vec<_>>(), [zone]);
    // with a thing placed in the same half second
    let e = w.create(10);
    w.edit(2, id(10), e);
    let (_, again, _, both) = w.now().unwrap();
    assert_eq!((again, both.len()), (part, 2));
    w.cut();
    for (id, row) in &both {
        assert!(row.is_some() && *row == w.row(*id), "as the part has it");
    }
    // what takes it back is told too: an effect of theirs that an earlier one caused
    let mut e = changes(w.seq, zone, set(zone, 41, Value::Uint(8)));
    (e.envelope.actor, e.envelope.cause) = (creator(1), Cause::Effect(3));
    w.push(vec![e]);
    let undone = w.now().unwrap().3;
    assert!(undone[&zone].is_some() && undone[&zone] != both[&zone]);
    w.cut();
    assert_eq!(undone[&zone], w.row(zone));
}

#[test]
fn an_undo_right_after_the_edit_is_told_too() {
    let mut w = World::new("undo");
    let e = w.create(10);
    w.edit(1, id(10), e);
    let placed = w.now().unwrap();
    w.back(false);
    let undone = w.now().unwrap();
    assert!(
        undone.2 > placed.2 && undone.3.is_empty(),
        "as the last part left it"
    );
    w.back(true);
    let again = w.now().unwrap();
    assert!(again.2 > undone.2, "a redo too");
    assert_eq!(again.3.keys().copied().collect::<Vec<_>>(), [id(10)]);
    // a thing the parts have shown: its removal says that it is gone, the undo of that that it is there
    let e = changes(w.seq, id(3), Change::Remove { node: id(3) });
    w.edit(2, id(3), e);
    let gone = w.now().unwrap();
    assert_eq!(gone.3.get(&id(3)), Some(&None));
    w.back(false);
    let there = w.now().unwrap();
    assert!(there.2 > gone.2 && there.3.get(&id(3)) != Some(&None));
    w.cut();
    assert!(w.row(id(10)).is_some() && w.row(id(3)).is_some());
    // the undo of what a part has shown by now says that it is gone
    w.back(false);
    assert_eq!(w.now().unwrap().3, [(id(10), None)].into());
    w.cut();
    assert!(w.row(id(10)).is_none());
}

#[test]
fn it_never_names_what_the_public_stream_does_not_show() {
    let mut w = World::new("hidden");
    // changed, made and taken out inside the closed crate, and made for one viewer's eyes
    let e = changes(w.seq, id(2), set(id(2), 41, Value::Uint(7)));
    w.push(vec![of(creator(1), 1, e)]);
    let e = i3948_create(&w.h, w.seq, id(11), id(1), 3);
    w.push(vec![of(creator(1), 2, e)]);
    let e = changes(w.seq, id(2), Change::Remove { node: id(2) });
    w.push(vec![of(creator(1), 3, e)]);
    let e = w3e_create(&w.h, w.seq, id(12), w.h.zone, Audience::Of(id(3)));
    w.push(vec![of(creator(1), 4, e)]);
    assert!(w.bytes().is_none(), "nobody else sees any of it");
    // beside a thing in the open, whose field names one inside: without it, as in the part
    let names = Value::Array(vec![id(11).to_value(), id(3).to_value()]);
    let e = changes(w.seq, id(3), set(id(3), 41, names));
    w.push(vec![of(creator(1), 5, e)]);
    let bytes = w.bytes().unwrap();
    for hidden in [2, 11, 12] {
        assert!(!i3948_names(&bytes, id(hidden)), "names {hidden}");
    }
    let told = w.now().unwrap().3;
    w.cut();
    assert_eq!(told, [(id(3), w.row(id(3)))].into());
}

#[test]
fn only_a_creators_own_edit_is_told_and_no_large_one() {
    let mut w = World::new("only");
    let soul = Actor::Soul(Id::new(Scope([0xe7; 16]), 1).unwrap());
    let e = w.create(10);
    w.push(vec![of(soul, 1, e)]);
    let e = w.create(11);
    w.push(vec![e]);
    assert!(w.bytes().is_none(), "a Soul's act, or the world's own");
    let long = Value::Bytes(vec![7; MOST]);
    let e = changes(w.seq, id(3), set(id(3), 41, long));
    w.push(vec![of(creator(1), 1, e)]);
    assert!(w.bytes().is_none(), "a large one waits for its part");
    w.cut();
    assert!(w.row(id(10)).is_some() && w.row(id(3)).is_some());
}

#[test]
fn one_that_cannot_be_written_holds_up_nothing() {
    let mut w = World::new("unwritable");
    fs::create_dir_all(w.path().with_extension("tmp")).unwrap();
    let e = w.create(10);
    w.push(vec![of(creator(1), 1, e)]);
    assert!(w.bytes().is_none());
    w.cut();
    assert!(w.row(id(10)).is_some());
}

/// One a killed world left is not there once the next writer opens, and a writer that ends takes its own along.
#[test]
fn none_outlives_its_writer() {
    let d = scratch("early-outlives");
    fs::write(d.join(NAME), b"left").unwrap();
    let mut e = Early::new(&d);
    assert!(!d.join(NAME).exists());
    e.write(vec![1]);
    e.settle();
    assert!(d.join(NAME).exists());
    drop(e);
    assert!(!d.join(NAME).exists());
}
