//! #10360: what a creator takes away and brings back by an undo can be used again at once, as what they place can. Until
//! then its places were filed at the next start only, and whoever asked for one was refused `place-unknown`.
use super::k18d::{place, room_batch, row};
use super::*;
use replica::selector::{Rule, Selector};

/// A served world with a chair of its own, and the library's entries.
struct Seats {
    w: Seeded,
    im: import_eden::Import,
    /// The chair's kind and fields, and the entry a sit by kind names.
    kind: Name,
    fields: BTreeMap<u64, Value>,
    by: Name,
    /// Where the Souls start, m.
    at: (i64, i64),
    socket: PathBuf,
    author: (Id, Actor),
    /// The creator's next intent.
    next: std::cell::Cell<u64>,
}

impl Seats {
    fn new(tag: &str) -> Seats {
        let (text, chair) = seat_world();
        let im = import_eden::load(&text).unwrap();
        let source = im.tree.handle(im.nodes[chair]).unwrap();
        let source = im.tree.node(source).unwrap();
        let (kind, fields) = (source.kind().clone(), source.fields().clone());
        let by = import_eden::entry_name(kind.as_str(), &fields);
        let by = Name::new(by.split('@').next().unwrap_or(by)).unwrap();
        let at = clear_row(&text);
        let d = scratch(tag);
        let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let w = seed_entries(&d, &text, 2, at, Some(&entries));
        let author = creator(0xda);
        static_creator(&w, author.0);
        Seats {
            socket: d.join("s"),
            w,
            im,
            kind,
            fields,
            by,
            at,
            author,
            next: std::cell::Cell::new(1),
        }
    }

    fn serve(&self) -> Served {
        let served = serve_with(&self.w, &self.socket, None);
        served.line("listening ", 120);
        served
    }

    fn seq(&self) -> u64 {
        self.next.replace(self.next.get() + 30)
    }

    fn edit(&self, ops: &[Op]) -> BTreeMap<u64, Id> {
        member_bay::edit_from(&self.w, &self.socket, self.author, self.seq(), ops, true)
    }

    fn asks(&self, asked: &Asked) -> Got {
        member_bay::asks_from(&self.w, &self.socket, self.author, self.seq(), asked)
    }

    /// An edit that is refused, and what for.
    fn refused(&self, ops: &[Op]) -> String {
        let (w, seq) = (&self.w, self.seq());
        let got = member_bay::try_edit_from(w, &self.socket, self.author, seq, ops, true);
        assert_eq!(got.kind, 2, "refused: {got:?}");
        got.reason
    }

    /// An undo or a redo that is done.
    fn does(&self, what: &str, asked: &Asked) {
        let got = self.asks(asked);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
    }

    /// A chair `x` m and `z` m from where the Souls start.
    fn chair(&self, [x, z]: [i64; 2]) -> Op {
        let Spot {
            position, support, ..
        } = self.spot([x, z]);
        let on = Ref::Node(self.w.ground);
        place(
            1,
            self.kind.clone(),
            on,
            position,
            support,
            self.fields.clone(),
        )
    }

    fn spot(&self, [x, z]: [i64; 2]) -> Spot {
        Spot {
            slot: None,
            position: v3((self.at.0 + x) * M, 0, (self.at.1 + z) * M),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: self.w.ground,
                height: 0,
            },
        }
    }

    /// The Soul `n`, and its body.
    fn soul(&self, n: usize) -> (Hand, Id) {
        let mut soul = Hand::new(&self.socket, &self.w, self.w.souls[n]);
        // The first thing asked gives a Soul its body.
        self.goes(&mut soul, [2 * n as i64, 1]);
        let body = body_of(&self.w, soul.soul);
        (soul, body)
    }

    fn goes(&self, soul: &mut Hand, [x, z]: [i64; 2]) {
        let to = self.spot([x, z]).position;
        soul.walk_to(self.w.ground, to);
        let got = socket_end(&mut soul.s);
        assert_eq!(got.kind, 1, "the walk to {to:?}: {got:?}");
    }

    /// `soul` sits on `chair`, asked for by its name, or by its kind in `room`; and gets up again unless it `stays`.
    fn sits(&self, (soul, body): (&mut Hand, Id), chair: Id, room: Option<Id>, stays: bool) {
        match room {
            None => soul.send("eden:sit", chair, BTreeMap::new()),
            Some(node) => {
                soul.sequence += 1;
                let kind = Selector::FreeSlot {
                    kind: self.by.clone(),
                    node,
                    rule: Rule::Nearest,
                };
                let i = Intent {
                    actor: Actor::Soul(soul.soul),
                    verb: Name::new("eden:sit").unwrap(),
                    target: Some(kind.target()),
                    parameters: BTreeMap::new(),
                    sequence: soul.sequence,
                    basis: basis(self.w.root.scope(), 0),
                    expiry: i64::MAX,
                    resources: Vec::new(),
                    fallbacks: Vec::new(),
                    replaces: None,
                    body: None,
                    reflex: false,
                };
                let bytes = encode(&i.to_value()).unwrap();
                let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
                soul.s.write_all(&length).unwrap();
                soul.s.write_all(&bytes).unwrap();
            }
        }
        let got = socket_end(&mut soul.s);
        assert_eq!(
            got.kind,
            1,
            "a sit on it, by kind {}: {got:?}",
            room.is_some()
        );
        assert_eq!(self.on(body), chair, "it sits on that one");
        if !stays {
            self.rises(soul);
        }
    }

    fn rises(&self, soul: &mut Hand) {
        soul.send_to("eden:rise", None, BTreeMap::new());
        let got = socket_end(&mut soul.s);
        assert_eq!(got.kind, 1, "it gets up: {got:?}");
        pass(&self.w, Duration::from_secs(2));
    }

    /// What `body` is in, as the log has it last.
    fn on(&self, body: Id) -> Id {
        let parts = logged_all(&self.w);
        let rows = parts
            .iter()
            .rev()
            .filter_map(|p| match p.rest.get(&answers::BODIES)? {
                Value::Array(rows) => {
                    let mut rows = rows.iter().filter_map(worldd::bodies::read_row);
                    rows.find(|(b, ..)| *b == body)
                }
                _ => None,
            });
        rows.map(|(_, p, _)| p.frame.node)
            .next()
            .expect("a row of it")
    }
}

/// A chair on the open ground: placed, taken away and moved, each of it undone and done again, and used in between.
#[test]
fn i10360_a_chair_is_sat_on_after_an_undo_and_a_redo() {
    let s = Seats::new("i10360-chair");
    let served = s.serve();
    let (mut ada, a) = s.soul(0);
    let (mut bea, b) = s.soul(1);
    let chair = s.edit(&[s.chair([0, -3])])[&1];
    let node = Ref::Node(chair);
    // An undo never takes it from under somebody who sits on it.
    s.sits((&mut ada, a), chair, None, true);
    let got = s.asks(&Asked::Undo);
    println!(
        "#10360 an undo of the chair she sits on: {} {}",
        got.reason, got.detail
    );
    // Refused by the history, before anything else is asked: she was put in it since.
    assert_eq!((got.kind, got.reason.as_str()), (2, "undo.conflict"));
    assert_eq!(s.on(a), chair, "she sits as before");
    s.rises(&mut ada);
    s.goes(&mut ada, [0, 0]);
    // The placing undone and done again.
    s.does("the chair is gone", &Asked::Undo);
    let gone = ada.act("eden:sit", chair, BTreeMap::new());
    println!(
        "#10360 a sit on a chair that is gone: {} {}",
        gone.reason, gone.detail
    );
    assert_eq!(gone.kind, 2, "nobody sits on what is not there: {gone:?}");
    s.does("the chair is back", &Asked::Redo);
    s.sits((&mut ada, a), chair, None, false);
    s.goes(&mut ada, [0, 0]);
    // A removal undone, done again, and undone again.
    s.edit(&[Op::Remove { node }]);
    s.does("its removal undone", &Asked::Undo);
    s.sits((&mut ada, a), chair, None, false);
    s.goes(&mut ada, [0, 0]);
    s.does("its removal done again", &Asked::Redo);
    // Somebody stands where it was: it does not come back onto them.
    s.goes(&mut bea, [0, -3]);
    let got = s.asks(&Asked::Undo);
    println!(
        "#10360 an undo onto somebody: {} {}",
        got.reason, got.detail
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-bury"));
    s.goes(&mut bea, [2, 0]);
    s.does("its removal undone again", &Asked::Undo);
    s.sits((&mut bea, b), chair, None, false);
    s.goes(&mut bea, [2, 0]);
    // A move undone: its places are where it is.
    let from = where_is(&s.w, chair).2;
    let at = s.spot([5, -3]);
    s.edit(&[Op::Move { node, at }]);
    s.does("its move undone", &Asked::Undo);
    assert_eq!(where_is(&s.w, chair).2, from, "it stands where it stood");
    s.sits((&mut ada, a), chair, None, false);
    let up = body_at(&s.w, a);
    let off = [(up.x - from.x) / 1000, (up.z - from.z) / 1000];
    let off = (off[0] * off[0] + off[1] * off[1]).isqrt();
    assert!(off < 1_500, "she gets up beside it: {off} mm");
    drop(served);
    let _served = s.serve();
    let sequence = ada.sequence;
    let mut ada = Hand::new(&s.socket, &s.w, s.w.souls[0]);
    ada.sequence = sequence;
    s.sits((&mut ada, a), chair, None, false);
}

/// A building with a room and a chair in it, taken away whole and brought back: the chair is found by its kind in that room.
#[test]
fn i10360_a_chair_in_a_room_is_sat_on_after_an_undo() {
    let s = Seats::new("i10360-room");
    let _served = s.serve();
    let (mut ada, a) = s.soul(0);
    let node = |id: Id| s.im.tree.node(s.im.tree.handle(id).unwrap()).unwrap();
    let building = s.im.nodes.values().map(|&id| node(id)).find(|n| {
        let admits = &s.im.rules.kinds[n.kind().as_str()].children;
        admits.contains(import_eden::FLOOR) && n.fields().contains_key(&import_eden::F_SOLIDS)
    });
    let building = building
        .expect("a building of the test world")
        .kind()
        .clone();
    let made = s.edit(&room_batch(&s.w, &s.im, &building, s.at.0, s.at.1));
    let (host, room) = (made[&1], made[&3]);
    let on = Support::Surface {
        surface: room,
        height: 0,
    };
    let at = v3(0, 0, -509_000);
    let chair = place(1, s.kind.clone(), Ref::Node(room), at, on, s.fields.clone());
    let chair = s.edit(&[chair])[&1];
    s.sits((&mut ada, a), chair, Some(room), false);
    s.goes(&mut ada, [0, 0]);
    let node = Ref::Node(host);
    s.edit(&[Op::Remove { node }]);
    s.does("the building is back", &Asked::Undo);
    s.sits((&mut ada, a), chair, Some(room), false);
    s.goes(&mut ada, [0, 0]);
    s.does("its removal done again", &Asked::Redo);
    s.does("and undone again", &Asked::Undo);
    s.sits((&mut ada, a), chair, None, false);
}

/// #4932: a thing given another entry, or other slots of its own, offers the places of that one at once, and none of the
/// one before; and nobody's place is changed while they are in it, by an edit, an undo or a redo.
#[test]
fn i4932_a_thing_given_another_entry_offers_that_ones_places_at_once() {
    let s = Seats::new("i4932-entry");
    let _served = s.serve();
    let (mut ada, a) = s.soul(0);
    let (mut bea, b) = s.soul(1);
    let slot = |n: i64, x: i64| row(&[n, x, 465, 20, 0, 1]);
    let two = Value::Array(vec![slot(1, -400), slot(2, 400)]);
    let entry = |name: &str| Value::Text(Name::new(name).unwrap());
    let mut made = s.chair([0, -4]);
    let Op::Place { fields, .. } = &mut made else {
        panic!("a place")
    };
    fields.insert(import_eden::F_SLOTS, two.clone());
    fields.insert(import_eden::F_ENTRY, entry("eden:bench"));
    let it = s.edit(&[made])[&1];
    let set = |field, to| Op::Set {
        node: Ref::Node(it),
        field,
        to,
    };
    let one_place = [set(import_eden::F_ENTRY, entry("eden:chair"))];
    // Both sit on it, a place each: its entry stays, and so do its slots.
    let both = |ada: &mut Hand, bea: &mut Hand| {
        s.sits((ada, a), it, None, true);
        s.sits((bea, b), it, None, true);
    };
    let home = |ada: &mut Hand, bea: &mut Hand| {
        s.rises(ada);
        s.rises(bea);
        s.goes(ada, [0, 0]);
        s.goes(bea, [2, 0]);
    };
    both(&mut ada, &mut bea);
    assert_eq!(s.refused(&one_place), "edit.in-use");
    let less = Value::Array(vec![slot(1, -400)]);
    let less = [set(import_eden::F_SLOTS, less)];
    assert_eq!(s.refused(&less), "edit.in-use");
    home(&mut ada, &mut bea);
    // With nobody on it, it is a thing of one place from then on.
    let one = |ada: &mut Hand, bea: &mut Hand| {
        let got = ada.act("eden:sit", it, BTreeMap::new());
        assert_eq!((got.kind, s.on(a)), (1, it), "{got:?}");
        let got = bea.act("eden:sit", it, BTreeMap::new());
        println!("#4932 the second: {} {}", got.reason, got.detail);
        assert_eq!(got.kind, 2, "there is no second place: {got:?}");
        assert_ne!(s.on(b), it);
        s.rises(ada);
        s.goes(ada, [0, 0]);
        s.goes(bea, [2, 0]);
    };
    s.edit(&one_place);
    one(&mut ada, &mut bea);
    s.does("its entry given back", &Asked::Undo);
    both(&mut ada, &mut bea);
    let got = s.asks(&Asked::Redo);
    assert_eq!(got.kind, 2, "both are on it: {got:?}");
    println!(
        "#4932 a redo with both on it: {} {}",
        got.reason, got.detail
    );
    home(&mut ada, &mut bea);
    s.edit(&less);
    one(&mut ada, &mut bea);
}
