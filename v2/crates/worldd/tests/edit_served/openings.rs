//! #11801: an opening of a wall that stands there is moved, added and taken away, each by one batch, with no building
//! round it and in a house's wall alike. A check says what the commit says, in the same words; nobody is shut in; and the
//! way back leaves the wall, its links and its rows as they were.
use super::undo_places::Seats;
use super::*;
use replica::world_model::End;

const F_DOORWAYS: u64 = 22;
/// Half the pen's side and its fence's half thickness, mm; an opening's width.
const HALF: i64 = 2_500;
const THIN: i64 = 100;
const WIDE: i64 = 1_200;

/// The boxes of a pen whose front has openings with their middles at `gaps`, in order.
fn fence(gaps: &[i64]) -> Value {
    let mut boxes = vec![
        [0, -HALF, HALF, THIN],
        [-HALF, 0, THIN, HALF],
        [HALF, 0, THIN, HALF],
    ];
    let mut from = -HALF;
    for to in gaps.iter().map(|g| g - WIDE / 2).chain([HALF]) {
        boxes.push([(from + to) / 2, HALF, (to - from) / 2, THIN]);
        from = to + WIDE;
    }
    let row = |[x, z, hx, hz]: [i64; 4]| [x, z, hx, hz, 0, 0, 2_500, 5, 0].map(int).to_vec();
    Value::Array(boxes.into_iter().map(|b| Value::Array(row(b))).collect())
}

/// An opening's row after its link, its middle at `x` of the front.
fn gap(x: i64) -> Vec<Value> {
    let kind = Value::Text(Name::new("eden:gate").unwrap());
    let rest = [x, HALF, 0, WIDE, 2_000].map(int);
    std::iter::once(kind).chain(rest).collect()
}

fn row(link: Id, x: i64) -> Value {
    Value::Array(std::iter::once(link.to_value()).chain(gap(x)).collect())
}

/// What a wall has: its boxes, its openings' rows, and the links it owns with their ends.
type Wall = (Option<Value>, Option<Value>, Vec<(Id, String, [Id; 2])>);

impl Seats {
    fn wall(&self, wall: Id) -> Wall {
        let (copy, _) = served_copy(&self.w);
        let tree = copy.tree();
        let h = tree.handle(wall).expect("the wall");
        let field = |f| tree.node(h).unwrap().fields().get(&f).cloned();
        let mut links: Vec<_> = tree.links_of(h).unwrap().iter().collect::<Vec<_>>();
        links.sort_by_key(|e| e.link);
        let links = links.iter().map(|e| {
            let (ty, ends, ..) = tree.link(e.link).unwrap();
            (e.link, ty.as_str().to_owned(), ends)
        });
        (
            field(import_eden::F_SOLIDS),
            field(F_DOORWAYS),
            links.collect(),
        )
    }

    /// `ops` taken by the check, which writes nothing, and then sent and done; the new things by their names.
    fn takes(&self, what: &str, ops: &[Op]) -> BTreeMap<u64, Id> {
        let got = socket_end(&mut self.sends_it(ops.to_vec(), true));
        assert_eq!(got.kind, 1, "{what}, checked: {got:?}");
        assert!(got.names.is_empty(), "a check writes nothing");
        self.edit(ops)
    }

    /// `ops` asked as a check and then sent: both refused, the same way; what for, and in which words.
    fn refuses(&self, what: &str, ops: &[Op]) -> (String, String) {
        let ask = |check: bool| {
            let mut s = self.sends_it(ops.to_vec(), check);
            socket_end(&mut s)
        };
        let (checked, sent) = (ask(true), ask(false));
        println!("#11801 {what}: {} {}", sent.reason, sent.detail);
        assert_eq!((checked.kind, sent.kind), (2, 2), "{what}: {sent:?}");
        assert_eq!(
            (&checked.reason, &checked.detail),
            (&sent.reason, &sent.detail)
        );
        (sent.reason, sent.detail)
    }
}

fn set(node: Id, field: u64, to: Value) -> Op {
    let node = Ref::Node(node);
    Op::Set { node, field, to }
}

fn rows(node: Id, row: Value) -> Op {
    Op::Rows {
        node: Ref::Node(node),
        field: F_DOORWAYS,
        rows: vec![row],
    }
}

fn out(link: Id) -> Op {
    let field = F_DOORWAYS;
    Op::LinkOut { link, field }
}

fn opening(name: u64, wall: Ref, ground: Id, x: i64, door: Option<Ref>) -> Op {
    Op::Link {
        name,
        ty: Name::new("eden:doorway").unwrap(),
        ends: [wall, Ref::Node(ground)],
        owner: End::First,
        field: F_DOORWAYS,
        row: gap(x),
        door,
        bare: false,
    }
}

#[test]
fn i11801_an_opening_of_a_fence_is_moved_added_and_taken_away() {
    let (text, chair) = seat_world();
    let s = Seats::of("i11801-fence", &text, chair, clear_row(&text));
    let _served = s.serve();
    let boxes = import_eden::F_SOLIDS;
    let at = s.spot([20, 3]).position;
    let mut pen = wall(&s.w, at.x, at.z);
    if let Op::Place { fields, .. } = &mut pen {
        fields.insert(boxes, fence(&[-1_200]));
    }
    let made = s.edit(&[pen, opening(2, Ref::New(1), s.w.ground, -1_200, None)]);
    let (pen, first) = (made[&1], made[&2]);
    let (mut ada, body) = s.soul(0);
    let inside = |b: Id| {
        let p = body_at(&s.w, b);
        (p.x - at.x).abs() < HALF * 1_000 && (p.z - at.z).abs() < HALF * 1_000
    };
    let (inner, outer) = ([20, 3], [20, 7]);
    s.goes(&mut ada, inner);
    assert!(inside(body), "in through the opening");

    // Moved, in a batch with its fence: the same link, and she comes out by the new place.
    let was = s.wall(pen);
    let ops = [
        set(pen, boxes, fence(&[1_200])),
        rows(pen, row(first, 1_200)),
    ];
    s.takes("moved", &ops);
    let now = s.wall(pen);
    assert_eq!(now.2, was.2, "its link stays");
    assert_eq!(now.1, Some(Value::Array(vec![row(first, 1_200)])));
    s.goes(&mut ada, outer);
    assert!(!inside(body), "out by the new place");

    // One more, and that one away again; the first stays.
    let ground = s.w.ground;
    let two = [
        set(pen, boxes, fence(&[-1_200, 1_200])),
        opening(1, Ref::Node(pen), ground, -1_200, None),
    ];
    let second = s.takes("added", &two)[&1];
    let with_two = s.wall(pen);
    assert_eq!(with_two.2.len(), 2);
    let one = [set(pen, boxes, fence(&[1_200])), out(second)];
    s.takes("the second away", &one);
    assert_eq!(s.wall(pen), now, "as before the second");
    s.does("the second is back", &Asked::Undo);
    assert_eq!(s.wall(pen), with_two, "the way back");
    s.does("away again", &Asked::Redo);

    // Nobody is shut in, nor in the opening itself: refused with the reason, and nothing is written.
    let closed = [set(pen, boxes, fence(&[])), out(first)];
    s.goes(&mut ada, inner);
    let (why, _) = s.refuses("closed with her in it", &closed);
    assert_eq!(why, "edit.would-cut-off");
    let mid = Vec3::new(at.x + 1_200_000, 0, at.z + HALF * 1_000);
    ada.walk_to(ground, mid);
    let got = socket_end(&mut ada.s);
    println!("#11801 to the opening: {} {}", got.kind, got.reason);
    let stands = body_at(&s.w, body);
    let near = (stands.x - mid.x).abs() < 300_000 && (stands.z - mid.z).abs() < 300_000;
    if near {
        let (why, _) = s.refuses("closed with her in the opening", &closed);
        assert_eq!(why, "edit.would-bury");
    }
    assert_eq!(s.wall(pen), now, "nothing was written");

    // With nobody there it closes, and nobody gets in.
    s.goes(&mut ada, outer);
    s.takes("closed", &closed);
    let shut = s.wall(pen);
    assert_eq!((shut.1, shut.2.len()), (Some(Value::Array(vec![])), 0));
    ada.walk_to(ground, s.spot(inner).position);
    let got = socket_end(&mut ada.s);
    println!("#11801 into the closed pen: {} {}", got.kind, got.reason);
    assert!(!inside(body), "no way in any more");
    s.does("open again", &Asked::Undo);
    assert_eq!(s.wall(pen), now, "the way back");
    s.goes(&mut ada, inner);
    assert!(inside(body), "in by the opening that is back");

    // What does not go together is refused by the check as by the world.
    let empty = Value::Array(Vec::new());
    let cases = [
        (
            "its rows alone",
            vec![set(pen, F_DOORWAYS, empty)],
            "edit.doorway-row",
        ),
        (
            "a row of no link",
            vec![rows(pen, row(second, 0))],
            "edit.doorway-row",
        ),
        (
            "a link that is not there",
            vec![out(second)],
            "edit.link-missing",
        ),
        ("twice", vec![out(first), out(first)], "edit.link-missing"),
    ];
    for (what, ops, name) in cases {
        assert_eq!(s.refuses(what, &ops).0, name, "{what}");
    }
}

/// In a house's wall: an opening that a door hangs in stays with its door, and one without a door goes like a fence's.
#[test]
fn i11801_an_opening_of_a_house_goes_with_its_door() {
    let (text, chair) = seat_world();
    let s = Seats::of("i11801-house", &text, chair, clear_row(&text));
    let _served = s.serve();
    let tree = &s.im.tree;
    let house = sim::links::Building::read(tree, s.im.nodes["building"]).unwrap();
    let doorways = || {
        let all = house.links.iter();
        all.filter(|l| l.kind == sim::links::Kind::Doorway)
    };
    let hung = doorways().find(|l| l.door.is_some()).expect("a door");
    let (_, [owner, _], ..) = tree.link(hung.id).unwrap();
    let was = s.wall(owner);
    let Some(Value::Array(all)) = &was.1 else {
        panic!("rows")
    };
    let of = |r: &&Value| matches!(r, Value::Array(r) if r[0] == hung.id.to_value());
    let Some(Value::Array(mut moved)) = all.iter().find(of).cloned() else {
        panic!("its row")
    };
    moved[2] = int(12_345);
    for (what, ops) in [
        ("away without its door", vec![out(hung.id)]),
        (
            "moved without its door",
            vec![rows(owner, Value::Array(moved))],
        ),
    ] {
        let (why, words) = s.refuses(what, &ops);
        assert_eq!(why, "edit.door-in-it", "{what}");
        assert!(words.contains("a door hangs in this opening"), "{words}");
    }
    assert_eq!(s.wall(owner), was, "nothing was written");
    // Made wider with its door as much larger, as a house made larger whole does; the door alone is not.
    let wide = |rows_of: &[Value]| {
        let mut row = rows_of.to_vec();
        let Value::Uint(width) = row[5] else {
            panic!("a width")
        };
        row[5] = Value::Uint(width * 5 / 4);
        Value::Array(row)
    };
    let Some(Value::Array(stood)) = all.iter().find(of).cloned() else {
        panic!("its row")
    };
    let size = |to: i64| set(hung.door.unwrap(), replica::tree::F_SCALE, int(to));
    let (why, _) = s.refuses("wider alone", &[rows(owner, wide(&stood))]);
    assert_eq!(why, "edit.door-in-it");
    let larger = [rows(owner, wide(&stood)), size(1_250_000)];
    s.takes("wider with its door", &larger);
    assert_ne!(s.wall(owner), was);
    s.does("as wide as it was", &Asked::Undo);
    assert_eq!(s.wall(owner), was, "the way back");
    // Its door taken out of it first and then away: the opening stays, and may move or go in the same batch.
    let door = hung.door.unwrap();
    let unhung = [
        set(door, 7, int(0)),
        Op::Remove {
            node: Ref::Node(door),
        },
    ];
    let alone = [&unhung[..], &[out(hung.id)]].concat();
    s.takes("the door away, then its opening", &alone);
    assert_eq!(s.wall(owner).2.len() + 1, was.2.len());
    s.does("door and opening are back", &Asked::Undo);
    assert_eq!(s.wall(owner), was, "the way back");
    // One with no door, if the house has one: the row and the link go, and come back.
    if let Some(free) = doorways().find(|l| l.door.is_none()) {
        let (_, [owner, _], ..) = tree.link(free.id).unwrap();
        let was = s.wall(owner);
        s.takes("a passage away", &[out(free.id)]);
        let now = s.wall(owner);
        assert_eq!(now.2.len() + 1, was.2.len());
        s.does("the passage is back", &Asked::Undo);
        assert_eq!(s.wall(owner), was, "the way back");
    } else {
        println!("#11801: every doorway of this house has a door");
    }
}

/// #11801: a window put where its wall is shut opens nothing, and the answer says so, in a check's words too: the edit is
/// taken all the same. With the wall opened in the same edit, or before it, there is nothing to say; moved from there to
/// the shut wall, it is said again.
#[test]
fn i11801_a_window_at_a_shut_wall_opens_nothing_and_the_answer_says_so() {
    const UP: i64 = 900;
    const TOP: i64 = 2_100;
    let (text, chair) = seat_world();
    let s = Seats::of("i11801-window", &text, chair, clear_row(&text));
    let _served = s.serve();
    let tree = &s.im.tree;
    let house = s.im.nodes["building"];
    let h = tree.handle(house).unwrap();
    let n = tree.node(h).unwrap();
    let Some(Value::Array(boxes)) = n.fields().get(&import_eden::F_SOLIDS).cloned() else {
        panic!("its walls")
    };
    let mm = |v: &Value| match v {
        Value::Uint(v) => i64::try_from(*v).unwrap(),
        Value::Nint(v) => -1 - i64::try_from(*v).unwrap(),
        v => panic!("{v:?}"),
    };
    let numbers = |r: &Value| match r {
        Value::Array(r) => r.iter().map(mm).collect::<Vec<_>>(),
        r => panic!("{r:?}"),
    };
    // A wall of the ground floor along x, long enough for two windows side by side.
    let (nth, wall) = (boxes.iter().map(numbers).enumerate())
        .find(|(_, r)| r[2] >= 1_300 && r[4] == 0 && r[5] == 0)
        .expect("a long wall");
    let [cx, cz, hx, hz, _, foot, top, ..] = wall[..] else {
        panic!("a row")
    };
    let room = |r: replica::tree::Handle| {
        let n = tree.node(r).unwrap();
        let is = replica::world_model::plain(n.kind().as_str()) == import_eden::ROOM;
        let up = sim::ground::scene::xform_to(tree, r, h).unwrap().pos.y;
        (is && up < 1_000_000).then(|| n.id())
    };
    let floors = tree.children(h).unwrap().iter();
    let room = floors
        .flat_map(|f| tree.children(*f).unwrap())
        .find_map(|r| room(*r))
        .expect("a room");
    let mut kinds = s.im.rules.kinds.keys();
    let window = |k: &&String| replica::world_model::plain(k) == import_eden::WINDOW;
    let kind = Name::new(kinds.find(window).expect("a pinned window")).unwrap();
    let x = sim::ground::scene::xform_to(tree, tree.handle(room).unwrap(), h).unwrap();
    let (left, right) = (cx - hx + 650, cx + hx - 650);
    let at = |along: i64| Spot {
        slot: None,
        position: x
            .back(Vec3::new(along * 1_000, x.pos.y, cz * 1_000))
            .unwrap(),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: room,
            height: 0,
        },
    };
    let window = |along: i64| Op::Place {
        name: 1,
        kind: kind.clone(),
        parent: Ref::Node(room),
        at: at(along),
        audience: Audience::Everyone,
        fields: BTreeMap::from([
            (import_eden::F_WIDTH, int(1_000)),
            (import_eden::F_HEIGHT, int(TOP - UP)),
            (import_eden::F_SILL, int(UP)),
        ]),
    };
    let tells = |said: &str| said.contains("opens nothing: the wall there is shut");
    let (said, _) = s.says("a window at a shut wall", &[window(left)]);
    assert!(tells(&said), "{said}");
    // Where it stands on the open ground, not in its room: that is where its creator looks for it.
    let on = tree.handle(s.w.ground).unwrap();
    let there = sim::ground::scene::xform_to(tree, h, on).unwrap();
    let there = there
        .point(Vec3::new(left * 1_000, x.pos.y, cz * 1_000))
        .unwrap();
    let numbers = said.split(" at (").nth(1).expect("a place");
    let numbers = numbers.split(") m").next().unwrap().split(", ");
    let numbers: Vec<f64> = numbers.map(|n| n.parse().unwrap()).collect();
    for (told, is) in numbers.iter().zip([there.x, there.z]) {
        assert!((told - is as f64 / 1e6).abs() < 0.011, "{said}: {there:?}");
    }
    assert_eq!(numbers.len(), 2, "{said}");
    s.does("away with it", &Asked::Undo);
    // The wall in four boxes: to either side of the opening, under its sill and over its top.
    let y = x.pos.y / 1_000;
    let (a, b) = (left - 500, left + 500);
    let mut open = boxes.clone();
    let of = |c: i64, h: i64, y0: i64, y1: i64| {
        Value::Array([c, cz, h, hz, 0, y0, y1, 1, 0].map(int).to_vec())
    };
    open.splice(
        nth..=nth,
        [
            of((cx - hx + a) / 2, (a - cx + hx) / 2, foot, top),
            of((b + cx + hx) / 2, (cx + hx - b) / 2, foot, top),
            of(left, 500, foot, y + UP),
            of(left, 500, y + TOP, top),
        ],
    );
    let opened = set(house, import_eden::F_SOLIDS, Value::Array(open));
    let (said, names) = s.says("a window, and its wall opened", &[opened, window(left)]);
    assert!(!tells(&said), "{said}");
    let moved = Op::Move {
        node: Ref::Node(names[&1]),
        at: at(right),
    };
    let (said, _) = s.says("moved to where the wall is shut", &[moved]);
    assert!(tells(&said), "{said}");
}
