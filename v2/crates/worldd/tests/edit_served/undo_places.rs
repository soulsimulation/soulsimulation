//! #10360: what a creator takes away and brings back by an undo can be used again at once, as what they place can. Until
//! then its places were filed at the next start only, and whoever asked for one was refused `place-unknown`.
use super::k18d::{place, room_batch, row};
use super::*;
use replica::selector::{Rule, Selector};

/// A served world with a chair of its own, and the library's entries.
pub(super) struct Seats {
    pub(super) w: Seeded,
    pub(super) im: import_eden::Import,
    /// The chair's kind and fields, and the entry a sit by kind names.
    kind: Name,
    fields: BTreeMap<u64, Value>,
    by: Name,
    /// Where the Souls start, m.
    at: (i64, i64),
    pub(super) socket: PathBuf,
    pub(super) author: (Id, Actor),
    /// The creator's next intent.
    next: std::cell::Cell<u64>,
}

impl Seats {
    fn new(tag: &str) -> Seats {
        let (text, chair) = seat_world();
        let at = clear_row(&text);
        Seats::of(tag, &text, chair, at)
    }

    /// The world of `text`, whose thing `named` is the one to place more of, its Souls starting at `at`, m.
    pub(super) fn of(tag: &str, text: &str, named: &str, at: (i64, i64)) -> Seats {
        let im = import_eden::load(text).unwrap();
        let source = im.tree.handle(im.nodes[named]).unwrap();
        let source = im.tree.node(source).unwrap();
        let (kind, fields) = (source.kind().clone(), source.fields().clone());
        let by = import_eden::entry_name(kind.as_str(), &fields);
        let by = Name::new(by.split('@').next().unwrap_or(by)).unwrap();
        let d = scratch(tag);
        let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let w = seed_entries(&d, text, 2, at, Some(&entries));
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

    pub(super) fn serve(&self) -> Served {
        let served = serve_with(&self.w, &self.socket, None);
        served.line("listening ", 120);
        served
    }

    pub(super) fn seq(&self) -> u64 {
        self.next.replace(self.next.get() + 30)
    }

    pub(super) fn edit(&self, ops: &[Op]) -> BTreeMap<u64, Id> {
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
    pub(super) fn chair(&self, [x, z]: [i64; 2]) -> Op {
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
    pub(super) fn soul(&self, n: usize) -> (Hand, Id) {
        let mut soul = Hand::new(&self.socket, &self.w, self.w.souls[n]);
        // The first thing asked gives a Soul its body.
        self.goes(&mut soul, [2 * n as i64, 1]);
        let body = body_of(&self.w, soul.soul);
        (soul, body)
    }

    pub(super) fn goes(&self, soul: &mut Hand, [x, z]: [i64; 2]) {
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

    /// `soul` boards `boat` from the shore, west of 8 m, and gets off onto it again.
    pub(super) fn boards(&self, what: &str, (soul, body): (&mut Hand, Id), boat: Id) {
        soul.send("eden:ride", boat, BTreeMap::new());
        let got = socket_end(&mut soul.s);
        println!("#10384 a boat {what}: {} {}", got.reason, got.detail);
        assert_eq!(got.kind, 1, "a boat {what} is boarded: {got:?}");
        assert_eq!(self.on(body), boat, "a boat {what}: it sits in that one");
        self.rises(soul);
        // Its step to the shore is three metres long.
        pass(&self.w, Duration::from_secs(4));
        let off = body_at(&self.w, body);
        let shore = 6 * M..=8 * M;
        assert!(shore.contains(&off.x), "a boat {what}: off it at {off:?}");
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
    // Refused by the history, before anything else is asked: she is in it now.
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.in-use"));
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

impl Seats {
    /// The chair moved to `to`, and `more` others put down close together from `on` on: an edit whose places take a while
    /// to find.
    fn moved_with(&self, chair: Id, to: [i64; 2], (more, on): (i64, [i64; 2])) -> Vec<Op> {
        let mut ops = vec![Op::Move {
            node: Ref::Node(chair),
            at: self.spot(to),
        }];
        ops.extend((0..more).map(|n| {
            let mut op = self.chair(on);
            if let Op::Place { name, at, .. } = &mut op {
                *name = n as u64 + 1;
                at.position.x += n % 15 * 600_000;
                at.position.z += n / 15 * 600_000;
            }
            op
        }));
        ops
    }

    /// `ops` sent, planned on the world as it is, and not waited for: its answer comes on what is returned.
    fn sends(&self, ops: Vec<Op>) -> UnixStream {
        self.sends_it(ops, false)
    }

    /// `ops` as an edit, or with `check` as one that is checked only.
    fn sends_it(&self, ops: Vec<Op>, check: bool) -> UnixStream {
        let planned = served_copy(&self.w).0.version();
        let bytes = edit_batch_intent(&self.w, self.author.1, self.seq(), planned, ops);
        let mut i = Intent::read(&bytes).unwrap();
        i.parameters = replica::edit::wire::with_check(i.parameters, check);
        let bytes = encode(&i.to_value()).unwrap();
        let mut link = connect_socket(&self.socket);
        link.set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
        link.write_all(&length).unwrap();
        link.write_all(&bytes).unwrap();
        link
    }

    /// How many chairs stand on the open ground.
    fn chairs(&self) -> usize {
        let copy = served_copy(&self.w).0;
        let t = copy.tree();
        let on = t.children(t.handle(self.w.ground).unwrap()).unwrap();
        on.iter()
            .filter(|h| t.node(**h).unwrap().kind() == &self.kind)
            .count()
    }
}

/// #10384: where an edit's places are taken from is found while it is checked, which may take a while. Until it is through
/// nothing of it is there: a second edit of the same thing waits, and is told that the world changed; whoever sits down
/// meanwhile sits on the thing where it stands, and keeps it; and a world stopped meanwhile starts with none of it.
#[test]
fn i10384_until_an_edit_is_through_nothing_of_it_is_there() {
    let s = Seats::new("i10384-between");
    let served = s.serve();
    let (mut ada, a) = s.soul(0);
    let chair = s.edit(&[s.chair([0, -3])])[&1];
    let at = || where_is(&s.w, chair).2;
    let (first, second) = (at(), s.spot([5, -3]).position);
    let others = s.chairs();
    // Two edits of it, the second sent before the first is through.
    let sent = Instant::now();
    let mut one = s.sends(s.moved_with(chair, [5, -3], (30, [10, 2])));
    let mut two = s.sends(s.moved_with(chair, [-5, -3], (0, [0, 0])));
    let (one, took) = (socket_end(&mut one), sent.elapsed());
    let two = socket_end(&mut two);
    println!("#10384 the first of two edits: {one:?} after {took:?}");
    println!("#10384 the second: {} {}", two.reason, two.detail);
    assert_eq!(one.kind, 1, "the first is done: {one:?}");
    assert_eq!((two.kind, two.reason.as_str()), (2, "edit.stale"));
    assert_eq!((at(), s.chairs()), (second, others + 30));
    // Somebody sits down on it while the next edit takes it away from there: they keep it, and nothing of the edit is done.
    s.sits((&mut ada, a), chair, None, false);
    let sent = Instant::now();
    let mut back = s.sends(s.moved_with(chair, [0, -3], (60, [10, 4])));
    s.sits((&mut ada, a), chair, None, true);
    let sat = sent.elapsed();
    let back = socket_end(&mut back);
    println!(
        "#10384 she sat down after {sat:?}; the edit after {:?}: {} {} {}",
        sent.elapsed(),
        back.kind,
        back.reason,
        back.detail
    );
    let there = (at(), s.chairs());
    if back.kind == 1 {
        // On a machine that slow it was through before she was at the chair: she sits where it is now.
        assert_eq!(there, (first, others + 90));
    } else {
        assert_eq!(there, (second, others + 30));
        let moves = s.moved_with(chair, [0, -3], (0, [0, 0]));
        let got = socket_end(&mut s.sends(moves));
        assert_eq!((got.kind, got.reason.as_str()), (2, replica::edit::IN_USE));
    }
    assert_eq!(s.on(a), chair, "she sits on it");
    s.rises(&mut ada);
    // The world is stopped while an edit is looked at: it starts with nothing of it, and the chair is sat on where it is.
    let before = (at(), s.chairs());
    let lost = s.sends(s.moved_with(chair, [-5, -3], (60, [24, 2])));
    std::thread::sleep(Duration::from_millis(300));
    drop((served, lost));
    let _served = s.serve();
    let after = (at(), s.chairs());
    println!("#10384 stopped meanwhile: {before:?}, then {after:?}");
    let whole = (s.spot([-5, -3]).position, before.1 + 60);
    assert!(
        after == before || after == whole,
        "all of it or none: {after:?}"
    );
    let sequence = ada.sequence;
    let mut ada = Hand::new(&s.socket, &s.w, s.w.souls[0]);
    ada.sequence = sequence;
    s.sits((&mut ada, a), chair, None, false);
}

/// Flat ground with a pond 1.5 m deep from 8 to 28 m east, and a canoe on it, its seats 3 m
/// from the shore and its own stand point 1.8 m, too far for a walk to that point to end on the shore.
pub(super) fn pond() -> String {
    // 17 x 17 heights of four bytes and 16 x 16 classes of one, all 0.
    let (heights, classes) = ("A".repeat(1_542) + "==", "A".repeat(342) + "==");
    let tiles: Vec<String> = (-2..2)
        .flat_map(|z| (-2..2).map(move |x| (x, z)))
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{{"ref":"core-canoe@1","hash":"{}","name":"eden:canoe",
        "form":"point"}}],"things":[{{"id":"moored","def":"core-canoe@1","ref":"core-canoe@1","parent":null,
        "pose":[11000,0,-14000,0],"world":[11000,0,-14000,0],"scale_ppm":1000000,"name":"moored",
        "entry":"eden:canoe","solids":[[0,0,408,2100,0,0,500]]}}],"doors":[],"places":[{{"id":"w0.water",
        "of":"water","kind":"pond","name":"w0","level":1500,"polygon":[[8000,-20000],[28000,-20000],
        [28000,20000],[8000,20000]]}}],"bake":{{}},"byRef":{{}},"ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        "ca".repeat(32),
        tiles.join(",")
    )
}

/// #10384: a boat on the water has no ground beside it, so it is boarded from the shore. That ground was looked for at a
/// start only: one a creator placed, moved or brought back by an undo, its stand point further from the shore than a
/// walk's reach, could not be boarded until the next.
#[test]
fn i10384_a_boat_is_boarded_where_an_edit_or_an_undo_leaves_it() {
    let s = Seats::of("i10384-boat", &pond(), "moored", (0, 0));
    let served = s.serve();
    let (mut ada, a) = s.soul(0);
    let moored = s.im.nodes["moored"];
    s.boards("there at the start", (&mut ada, a), moored);
    s.edit(&[Op::Move {
        node: Ref::Node(moored),
        at: s.spot([11, -8]),
    }]);
    s.boards("there at the start, and moved", (&mut ada, a), moored);
    s.does("its move undone", &Asked::Undo);
    s.boards("there at the start, its move undone", (&mut ada, a), moored);
    let boat = s.edit(&[s.chair([11, 0])])[&1];
    let node = Ref::Node(boat);
    s.boards("a creator placed", (&mut ada, a), boat);
    s.edit(&[Op::Move {
        node,
        at: s.spot([11, 10]),
    }]);
    s.boards("they moved", (&mut ada, a), boat);
    s.does("its move undone", &Asked::Undo);
    s.boards("whose move is undone", (&mut ada, a), boat);
    s.does("its move done again", &Asked::Redo);
    s.boards("whose move is done again", (&mut ada, a), boat);
    s.edit(&[Op::Remove { node }]);
    s.does("its removal undone", &Asked::Undo);
    s.boards("whose removal is undone", (&mut ada, a), boat);
    // Out of reach of any ground it is moved as asked, and the creator is told that nobody can board it there; whoever
    // asks to is refused at once, and brought back it is boarded again.
    let far = vec![Op::Move {
        node,
        at: s.spot([18, 0]),
    }];
    let told = |what: &str, got: &Got| {
        println!("#10384 {what}: {}", got.detail);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        let show = replica::world_model::show(boat);
        let says = got.detail.contains(&format!("the canoe {show} (2 places)"));
        assert!(says && got.detail.contains("; next: "), "{what}: {got:?}");
    };
    told("moved far out", &socket_end(&mut s.sends(far)));
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    println!("#10384 a boat far out: {} {}", got.reason, got.detail);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, sim::moves::NO_PLACE_TO_STAND)
    );
    let back = s.asks(&Asked::Undo);
    assert_eq!(back.kind, 1, "{back:?}");
    assert!(!back.detail.contains("nobody can board"), "{back:?}");
    told("moved far out again", &s.asks(&Asked::Redo));
    s.does("its move far out undone again", &Asked::Undo);
    s.boards("brought back from far out", (&mut ada, a), boat);
    drop(served);
    let _served = s.serve();
    let sequence = ada.sequence;
    let mut ada = Hand::new(&s.socket, &s.w, s.w.souls[0]);
    ada.sequence = sequence;
    s.boards("after a restart", (&mut ada, a), boat);
}

/// #11181: a boat put down farther from the shore than a body steps is boarded all the same, and the creator is told how
/// far off it lies and where it would lie right: when they place it, when they move it, when an undo brings it back, and
/// when they only have it checked. Moved there, nothing is said any more.
#[test]
fn i11181_a_boat_farther_off_than_a_step_says_where_it_would_lie_right() {
    let s = Seats::of("i11181-far", &pond(), "moored", (0, 0));
    let _served = s.serve();
    let (mut ada, a) = s.soul(0);
    // The gap, and the place beside the shore, as the words have them, µm.
    let told = |what: &str, got: &Got, named: &str| {
        println!("#11181 {what}: {} {}", got.reason, got.detail);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        let after = |from: &str, until: &str| {
            let at = got.detail.find(from).expect(from) + from.len();
            let word = got.detail[at..].split(until).next().unwrap();
            (word.parse::<f64>().expect(word) * 1e6).round() as i64
        };
        let gap = after(&format!("the canoe{named}, "), " m from the edge");
        (gap, after("right beside it: x ", ","), after(", z ", ")"))
    };
    let quiet = |what: &str, got: &Got| {
        println!("#11181 {what}: {} {:?}", got.reason, got.detail);
        assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{what}: {got:?}");
    };
    let placed = vec![s.chair([11, 0])];
    let checked = socket_end(&mut s.sends_it(placed.clone(), true));
    assert!(
        checked.names.is_empty(),
        "a check places nothing: {checked:?}"
    );
    let first = told("checked only", &checked, "");
    let got = socket_end(&mut s.sends(placed));
    let boat = got.names[&1];
    let name = format!(" {}", replica::world_model::show(boat));
    let (gap, x, z) = told("placed", &got, &name);
    assert_eq!((gap, x, z), first, "the check says what the edit says");
    // Its side lies 2.59 m from the water's edge. On a bare bank a body stands there with its middle, and the gap is
    // counted from its rim, 0.33 m on.
    assert!((2_200_000..2_300_000).contains(&gap), "{gap}");
    assert!((8_880_000..8_980_000).contains(&x), "{x}");
    assert!(z.abs() < 500_000, "{z}");
    s.boards("farther off than a step", (&mut ada, a), boat);
    let node = Ref::Node(boat);
    let mut beside = s.spot([0, 0]);
    beside.position = v3(x, 0, z);
    let near = vec![Op::Move { node, at: beside }];
    quiet(
        "moved beside the shore, checked only",
        &socket_end(&mut s.sends_it(near.clone(), true)),
    );
    quiet("moved beside the shore", &socket_end(&mut s.sends(near)));
    ada.send("eden:ride", boat, BTreeMap::new());
    let got = socket_end(&mut ada.s);
    assert_eq!((got.kind, s.on(a)), (1, boat), "beside the shore: {got:?}");
    s.rises(&mut ada);
    s.goes(&mut ada, [0, 0]);
    told("its move undone", &s.asks(&Asked::Undo), &name);
    quiet("its move done again", &s.asks(&Asked::Redo));
}

/// #11181: a boat that came with the world, no boxes in its facts, as every rowing boat out of a template: the world's start
/// gives it those of its entry, so its creator is told as well when they move it too far out.
#[test]
fn i11181_a_boat_out_of_a_template_says_it_too() {
    // The pond's canoe, and south of it a rowing boat without boxes.
    let pond = pond();
    let cut = |from: &str, until: &str| {
        let at = pond.find(from).unwrap() + from.len();
        pond[at..].split(until).next().unwrap().to_owned()
    };
    let named = |row: &str| row.replace("canoe", "rowing_boat").replace("moored", "old");
    let kind = cut(r#""kinds":["#, "]");
    let canoe = cut(r#""things":["#, r#","solids""#);
    let old = named(&canoe).replace("-14000", "14000") + "}";
    let text = pond
        .replace(&kind, &format!("{kind},{}", named(&kind)))
        .replace(r#"],"doors""#, &format!(r#",{old}],"doors""#));
    let s = Seats::of("i11181-template", &text, "old", (0, 0));
    let _served = s.serve();
    let boat = s.im.nodes["old"];
    let copy = served_copy(&s.w).0;
    let node = copy.tree().node(copy.tree().handle(boat).unwrap()).unwrap();
    let boxes = node.fields().get(&replica::kinds::solid::F_SOLIDS);
    println!("#11181 out of a template, its boxes from the start: {boxes:?}");
    assert!(boxes.is_some(), "the start gave it its entry's boxes");
    let show = replica::world_model::show(boat);
    let moves = |x: i64| {
        let mut at = s.spot([0, 8]);
        at.position.x = x;
        let to = (at.position.x, at.position.z);
        let node = Ref::Node(boat);
        let got = socket_end(&mut s.sends(vec![Op::Move { node, at }]));
        println!(
            "#11181 out of a template, at x {x}: {} {}",
            got.reason, got.detail
        );
        assert_eq!(got.kind, 1, "{got:?}");
        // The next edit is planned on the world as it is written.
        let until = Instant::now() + Duration::from_secs(30);
        while (where_is(&s.w, boat).2.x, where_is(&s.w, boat).2.z) != to {
            assert!(Instant::now() < until, "moved to {to:?}, and written");
            std::thread::sleep(Duration::from_millis(100));
        }
        got.detail
    };
    let far = moves(11_000_000);
    assert!(far.contains(&format!("the rowing boat {show}, ")), "{far}");
    let gap = far.split(" m from the edge").next().unwrap();
    let gap: f64 = gap.rsplit(' ').next().unwrap().parse().unwrap();
    // Its side is 0.65 m from its middle: 2.35 m from the water's edge, and the gap is counted from a body's rim.
    assert!((1.9..2.4).contains(&gap), "{gap}");
    assert_eq!(moves(9_000_000), "", "beside the shore");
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
