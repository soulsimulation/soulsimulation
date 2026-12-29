//! A creator changes something, a Soul uses that thing afterwards, and the creator takes back what they did, and what they
//! did before it to something else. What a Soul or the world did since to one thing never shuts the creator's older
//! edits of others.
use super::*;

/// What the creator was answered to the undo of the change, and to that of the edit before it.
type Said = [Got; 2];

/// What an undo left: the fact, its field, and why.
fn left(got: &Got) -> Vec<(&str, Option<u64>, &str)> {
    let left = got.left.iter();
    left.map(|(_, f, n, w, _)| (f.as_str(), *n, w.as_str()))
        .collect()
}

/// A served world with a few of the library's things, one Soul beside where they are placed.
pub(super) struct Yard {
    pub(super) w: Seeded,
    pub(super) socket: PathBuf,
    author: (Id, Actor),
    pub(super) served: Option<Served>,
    /// The creator's next intent.
    next: std::cell::Cell<u64>,
}

impl Yard {
    fn new(tag: &str) -> Yard {
        Yard::on(tag, &testworld::generate(1, 0).unwrap().text, (-40, 30))
    }

    /// The same in the world of these facts, its Soul at `at`, m.
    pub(super) fn on(tag: &str, text: &str, at: (i64, i64)) -> Yard {
        let d = scratch(tag);
        let entries = d.join("entries");
        std::fs::create_dir_all(&entries).unwrap();
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        for file in [
            "body/humanoid.json",
            "containers/cut_flower.json",
            "doors/door.json",
            "lights/candle.json",
            "plants/wildflowers.json",
            "seating/stool.json",
            "water/pitcher.json",
        ] {
            let name = file.rsplit('/').next().unwrap();
            std::fs::copy(kinds.join(file), entries.join(name)).unwrap();
        }
        let w = seed_entries(&d, text, 1, at, Some(&entries));
        let author = creator(0xc9);
        static_creator(&w, author.0);
        let socket = d.join("s");
        let served = serve_clocked(&w, &socket);
        served.line("listening ", 120);
        Yard {
            w,
            socket,
            author,
            served: Some(served),
            next: std::cell::Cell::new(1),
        }
    }

    fn seq(&self) -> u64 {
        self.next.replace(self.next.get() + 30)
    }

    fn kind(&self, plain: &str) -> Name {
        let (_, rules) = served_copy(&self.w);
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    }

    /// On the open ground at (x, z), mm.
    fn spot(&self, [x, z]: [i64; 2]) -> Spot {
        Spot {
            slot: None,
            position: v3(x * 1000, 0, z * 1000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: self.w.ground,
                height: 0,
            },
        }
    }

    fn edit(&self, op: Op) -> BTreeMap<u64, Id> {
        member_bay::edit_from(&self.w, &self.socket, self.author, self.seq(), &[op], true)
    }

    pub(super) fn place(&self, plain: &str, at: [i64; 2]) -> Id {
        let op = Op::Place {
            name: 1,
            kind: self.kind(plain),
            parent: Ref::Node(self.w.ground),
            at: self.spot(at),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        self.edit(op)[&1]
    }

    fn undo(&self) -> Got {
        self.ask(&Asked::Undo)
    }

    pub(super) fn ask(&self, asked: &Asked) -> Got {
        member_bay::asks_from(&self.w, &self.socket, self.author, self.seq(), asked)
    }

    fn stands(&self, node: Id) -> bool {
        served_copy(&self.w).0.tree().handle(node).is_some()
    }
}

/// Where the thing stands that a Soul uses, where it is moved to, where the other thing is placed before that, and where
/// the Soul sets down what it carried off, mm.
const FIRST: [i64; 2] = [-36_000, 30_000];
const THERE: [i64; 2] = [-38_000, 30_000];
const OTHER: [i64; 2] = [-44_000, 34_000];
const AWAY: [i64; 2] = [-41_000, 27_000];

/// How the creator changed the thing before the Soul used it.
#[derive(Clone, Copy, Debug)]
enum Edit {
    Moved,
    Painted,
    Placed,
}

/// The creator places another thing, changes a thing of the kind `plain` as `edit` says, and a Soul does with it as
/// `does` says. Then the creator takes back twice: the older edit is taken back whole, whatever became of the newer.
fn used_since(tag: &str, plain: &str, edit: Edit, does: impl Fn(&Yard, &mut Hand, Id)) -> Said {
    let y = Yard::new(tag);
    let thing = match edit {
        Edit::Moved => Some(y.place(plain, FIRST)),
        Edit::Painted => Some(y.place(plain, THERE)),
        Edit::Placed => None,
    };
    let other = y.place("eden:candle", OTHER);
    let thing = match (edit, thing) {
        (Edit::Moved, Some(thing)) => {
            let (node, at) = (Ref::Node(thing), y.spot(THERE));
            y.edit(Op::Move { node, at });
            thing
        }
        (Edit::Painted, Some(thing)) => {
            let part = Value::Text(Name::new(replica::tint::WHOLE).unwrap());
            y.edit(Op::Set {
                node: Ref::Node(thing),
                field: replica::tint::F_TINT,
                to: Value::Array(vec![Value::Array(vec![part, Value::Uint(0xff_0000)])]),
            });
            thing
        }
        _ => y.place(plain, THERE),
    };
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    does(&y, &mut ada, thing);
    pass(&y.w, Duration::from_secs(2));
    let said = [y.undo(), y.undo()];
    let free = !y.stands(other);
    for got in &said {
        println!(
            "USED {edit:?} {plain} ({tag}): {} {} {}",
            got.kind, got.reason, got.detail
        );
        let of_it = got.left.iter().all(|(node, ..)| *node == thing);
        assert!(got.kind == 1 && of_it, "{got:?}");
    }
    assert!(free, "the older edit is taken back: {said:#?}");
    assert_eq!(left(&said[1]), [], "{said:#?}");
    drop(y.served);
    said
}

pub(super) fn walks(y: &Yard, soul: &mut Hand, [x, z]: [i64; 2]) {
    soul.walk_to(y.w.ground, v3(x * 1000, 0, z * 1000));
    let got = socket_end(&mut soul.s);
    assert_eq!(got.kind, 1, "the walk to ({x}, {z}): {got:?}");
}

pub(super) fn does(soul: &mut Hand, verb: &str, on: Id) {
    let got = soul.act(verb, on, BTreeMap::new());
    assert_eq!(got.kind, 1, "{verb}: {got:?}");
}

/// She walks to it and does nothing.
fn looks(y: &Yard, soul: &mut Hand, _: Id) {
    walks(y, soul, [THERE[0], THERE[1] - 700]);
}

fn lights(y: &Yard, soul: &mut Hand, candle: Id) {
    looks(y, soul, candle);
    does(soul, "eden:light", candle);
}

fn picks(_: &Yard, soul: &mut Hand, flowers: Id) {
    does(soul, "eden:pick", flowers);
}

fn carries_off(y: &Yard, soul: &mut Hand, pitcher: Id) {
    looks(y, soul, pitcher);
    does(soul, "eden:take", pitcher);
    walks(y, soul, AWAY);
    let here = Value::Text(Name::new("place:here").unwrap());
    let got = soul.act("hands:set-down", pitcher, BTreeMap::from([(1, here)]));
    assert_eq!(got.kind, 1, "it is set down: {got:?}");
}

/// She takes it, walks away and comes back, and sets it down where it stood.
fn carries_back(y: &Yard, soul: &mut Hand, pitcher: Id) {
    looks(y, soul, pitcher);
    does(soul, "eden:take", pitcher);
    walks(y, soul, AWAY);
    looks(y, soul, pitcher);
    let here = Value::Text(Name::new("place:here").unwrap());
    let got = soul.act("hands:set-down", pitcher, BTreeMap::from([(1, here)]));
    assert_eq!(got.kind, 1, "it is set down: {got:?}");
    println!("USED set down again at {:?}", where_is(&y.w, pitcher).2);
}

fn opens(y: &Yard, soul: &mut Hand, door: Id) {
    looks(y, soul, door);
    does(soul, "eden:open", door);
}

/// A stool that was spun stops by itself. Taken away while it turns and brought back, it stops too: when it would have,
/// or at once where that time went by while it was gone.
#[test]
fn i10401_removed_while_it_spins() {
    const SPINNING: u64 = 28;
    let y = Yard::new("i10401-spin");
    let stool = y.place("eden:stool", THERE);
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    looks(&y, &mut ada, stool);
    let spins = || {
        let (copy, _) = served_copy(&y.w);
        let tree = copy.tree();
        let n = tree.handle(stool).and_then(|h| tree.node(h));
        let state = n.expect("it stands").fields().get(&SPINNING).cloned();
        state == Some(Value::Uint(1))
    };
    let mut still = Vec::new();
    for gone in [0, 5] {
        does(&mut ada, "eden:spin", stool);
        assert!(spins());
        y.edit(Op::Remove {
            node: Ref::Node(stool),
        });
        pass(&y.w, Duration::from_secs(gone));
        let got = y.undo();
        assert!(got.kind == 1 && got.left.is_empty(), "{got:?}");
        pass(&y.w, Duration::from_secs(5));
        still.push(spins());
        println!("SPIN gone {gone} s: it spins {}", still[still.len() - 1]);
        if still[still.len() - 1] {
            break;
        }
    }
    assert_eq!(still, [false; 2], "it stops by itself");
    drop(y.served);
}

/// The middle of the room that a node of a building is: µm on its floor.
fn middle_of(room: &replica::tree::NodeRef<'_>) -> Vec3 {
    let Some(Value::Array(outline)) = room.fields().get(&import_eden::F_OUTLINE) else {
        panic!("a room has an outline");
    };
    let mid = |k: usize| {
        let of = |p: &Value| match p {
            Value::Array(xz) => replica::sky::as_int(&xz[k]).expect("mm"),
            _ => panic!("a point"),
        };
        outline.iter().map(of).sum::<i64>() / outline.len() as i64 * 1_000
    };
    // Its outline is in the room's own frame.
    let at = room.place().expect("it stands");
    let mid = at
        .orientation
        .rotate(v3(mid(0), 0, mid(1)))
        .expect("a turn");
    v3(at.position.x + mid.x, 0, at.position.z + mid.z)
}

/// Before `door` on the side of the room that a node of a building is, up to 2.5 m from it: µm on its floor.
fn before_door(room: &replica::tree::NodeRef<'_>, door: &replica::tree::NodeRef<'_>) -> Vec3 {
    let mid = middle_of(room);
    let at = door.place().expect("it stands");
    let across = at.orientation.rotate(v3(0, 0, M)).expect("a turn");
    let p = at.position;
    let off = |d: i64, of: i64| i128::from(d) * i128::from(of);
    let away = (off(mid.x - p.x, across.x) + off(mid.z - p.z, across.z)) / i128::from(M);
    let away = i64::try_from(away).unwrap().clamp(-2_500_000, 2_500_000);
    let to = |of: i64| (off(away, of) / i128::from(M)) as i64;
    v3(p.x + to(across.x), 0, p.z + to(across.z))
}

/// A door that stands in a doorway is taken away, and the passage with it. Undone, the door is back, and the two rooms are
/// joined as they were; the edit before it is undone too, and both are done again. In the end a Soul walks through the
/// door that is back, into the room that has no other.
#[test]
fn i10422_a_door_in_its_doorway_comes_back_with_the_passage() {
    use sim::ground::scene::{DOORWAY, F_DOORWAYS, F_OPEN_DOOR_LINK};
    let y = Yard::new("i10422-door");
    let other = y.place("eden:candle", OTHER);
    let (copy, _) = served_copy(&y.w);
    let tree = copy.tree();
    let mut all = vec![tree.root()];
    let mut leaf = None;
    while let Some(h) = all.pop() {
        all.extend(tree.children(h).unwrap_or(&[]));
        let n = tree.node(h).expect("a node");
        let link = n.fields().get(&F_OPEN_DOOR_LINK);
        let link = link.and_then(|v| replica::effects::read_id(v).ok());
        let joins = link.and_then(|link| Some((link, tree.link(link)?)));
        let ways = |id: Id| {
            let all = tree.links_of(tree.handle(id).expect("a room")).unwrap();
            all.iter()
                .filter(|e| tree.ty(e).as_str() == DOORWAY)
                .count()
        };
        if let Some((link, (ty, ends, ..))) = joins
            && ty.as_str() == DOORWAY
            && let Some(only) = ends.into_iter().find(|id| ways(*id) == 1)
        {
            leaf = leaf.max(Some((n.id(), link, ends, only)));
        }
    }
    let (door, link, ends, only) = leaf.expect("a room with one door");
    let of = |id: Id| tree.node(tree.handle(id).expect("it stands")).unwrap();
    let floor = of(only).parent().expect("on a floor");
    let inside = before_door(&of(only), &of(door));
    // The door opens on a corridor with doors all along, where nobody ends a walk: she starts from the middle of the
    // room next to it, whose own door is another.
    let far = |p: Vec3| sim::spots::flat(p, of(door).place().expect("it stands").position);
    let rooms = tree.children(tree.handle(floor).expect("the floor"));
    let outside = (rooms.unwrap_or(&[]).iter())
        .map(|&h| tree.node(h).expect("a node"))
        .filter(|n| replica::world_model::plain(n.kind().as_str()) == sim::ground::scene::ROOM)
        .filter(|n| !ends.contains(&n.id()))
        .map(|n| middle_of(&n))
        .min_by_key(|p| far(*p))
        .expect("another room");
    let leaf = of(door).place().expect("it stands").position;
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    // Whether a walk to there ends near it, on that side of the door.
    let mut walks = |to: Vec3| {
        ada.walk_to(floor, to);
        let got = socket_end(&mut ada.s);
        let (copy, _) = served_copy(&y.w);
        let n = copy.tree().handle(body_of(&y.w, y.w.souls[0]));
        let n = n.and_then(|h| copy.tree().node(h)).expect("a body");
        let p = n.place().expect("it stands").position;
        let from = |a: Vec3, b: Vec3| [(a.x - b.x) as f64 / 1e6, (a.z - b.z) as f64 / 1e6];
        let (off, side, its) = (from(p, to), from(p, leaf), from(to, leaf));
        let off = off[0].hypot(off[1]);
        let there = n.parent() == Some(floor) && off < 1.5;
        let there = there && side[0] * its[0] + side[1] * its[1] > 0.0;
        println!(
            "DOOR walk: {} {}, {off:.2} m from there",
            got.kind, got.reason
        );
        there
    };
    assert!(walks(outside), "she stands in another room");
    let now = || {
        let (copy, _) = served_copy(&y.w);
        let tree = copy.tree();
        let of = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let rows = ends.map(|id| of(id).expect("a room").fields().get(&F_DOORWAYS).cloned());
        let joined = tree.link(link).map(|(_, ends, ..)| ends);
        (of(door).map(|n| n.fields().clone()), joined, rows)
    };
    let was = now();
    y.edit(Op::Remove {
        node: Ref::Node(door),
    });
    let gone = now();
    assert_eq!((&gone.0, gone.1), (&None, None), "both are gone");
    let asks = |what: &str, asked: Asked| {
        let got = member_bay::asks_from(&y.w, &y.socket, y.author, y.seq(), &asked);
        println!("DOOR {what}: {} {} {}", got.kind, got.reason, got.detail);
        assert_eq!((got.kind, got.left.len()), (1, 0), "{what}: {got:?}");
    };
    asks("undone", Asked::Undo);
    assert_eq!(now(), was);
    asks("the one before, undone", Asked::Undo);
    assert!(!y.stands(other));
    asks("done again", Asked::Redo);
    asks("and the door taken away again", Asked::Redo);
    assert_eq!(now(), gone);
    asks("and undone", Asked::Undo);
    assert_eq!(now(), was);
    assert!(walks(inside), "through the door that is back");
    drop(y.served);
}

/// Three stools in a row are taken away, and in one tick a Soul sets a fourth down where they stood and the creator takes
/// the removal back. The undo waits in the line behind the set-down (#10418), and is looked at on the world as it is when
/// its turn comes: what stands in the fourth's place by then comes back beside it.
#[test]
fn i10418_what_came_while_an_undo_waited_in_the_line_is_stood_beside() {
    let y = Yard::new("i10418-undo-waits");
    let fourth = y.place("eden:stool", FIRST);
    let row = [-400, 0, 400].map(|x| y.place("eden:stool", [THERE[0] + x, THERE[1]]));
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    walks(&y, &mut ada, [FIRST[0], FIRST[1] - 700]);
    let thing = vec![Value::Bytes(b"thing".to_vec()), fourth.to_value()];
    let named = Value::Array(vec![Value::Array(thing)]);
    let me = body_of(&y.w, ada.soul);
    let got = ada.act("eden:pick_up", me, BTreeMap::from([(1, named)]));
    assert_eq!(got.kind, 1, "it is picked up: {got:?}");
    let gone = row.map(|id| Op::Remove {
        node: Ref::Node(id),
    });
    let gone = member_bay::try_edit_from(&y.w, &y.socket, y.author, y.seq(), &gone, true);
    assert_eq!(gone.kind, 1, "the row is taken away: {gone:?}");
    // Straight up to where they stood, so it goes down there.
    for off in [3_000, 700] {
        walks(&y, &mut ada, [THERE[0], THERE[1] - off]);
    }

    let mut creator = connect_socket(&y.socket);
    let within = Some(Duration::from_secs(60));
    creator.set_read_timeout(within).unwrap();
    let here = Value::Text(Name::new("place:here").unwrap());
    ada.send("hands:set-down", fourth, BTreeMap::from([(1, here)]));
    let sequence = y.seq();
    let asked = asked_intent(&y.w, y.author.1, sequence, gone.version, &Asked::Undo);
    let length = u32::try_from(asked.len()).unwrap().to_be_bytes();
    creator.write_all(&length).unwrap();
    creator.write_all(&asked).unwrap();
    let clock = clock_of(&y.w.dir);
    clock_sent(&creator, clock.as_ref(), y.author.0, sequence);
    let down = socket_end(&mut ada.s);
    let back = socket_end(&mut creator);
    let at = |id| where_is(&y.w, id).2;
    let (its, theirs) = (at(fourth), row.map(|id| y.stands(id).then(|| at(id))));
    println!("WAITED {down:?}, at {its:?}; {back:?}, at {theirs:?}");
    assert_eq!((down.kind, back.kind), (1, 1));
    assert!(!back.left.is_empty(), "it went down where they stood");
    for (id, fact, _, why, other) in &back.left {
        let said = (row.contains(id), fact.as_str(), why.as_str(), *other);
        assert_eq!(said, (true, "place", "beside", Some(fourth)));
    }
    for there in theirs {
        let there = there.expect("all three are back");
        let off = [there.x - its.x, there.z - its.z].map(|v| (v / 1_000).pow(2));
        let off = off.iter().sum::<i64>().isqrt();
        assert!(off >= 355, "clear of the fourth, 360 mm wide: {off} mm");
    }
    drop(y.served);
}

const PLACE: (&str, Option<u64>, &str) = ("place", None, "changed");

#[test]
fn i10401_nobody_used_it_since() {
    let said = used_since("i10401-none", "eden:candle", Edit::Moved, looks);
    assert_eq!((left(&said[0]), said[0].detail.as_str()), (vec![], ""));
}

#[test]
fn i10401_moved_and_lit_since() {
    let said = used_since("i10401-ml", "eden:candle", Edit::Moved, lights);
    assert_eq!(left(&said[0]), []);
}

#[test]
fn i10401_painted_and_lit_since() {
    let said = used_since("i10401-pl", "eden:candle", Edit::Painted, lights);
    assert_eq!(left(&said[0]), []);
}

#[test]
fn i10401_placed_and_lit_since() {
    let said = used_since("i10401-l", "eden:candle", Edit::Placed, lights);
    assert_eq!(left(&said[0]), []);
}

#[test]
fn i10401_painted_and_opened_since() {
    let said = used_since("i10401-d", "eden:door", Edit::Painted, opens);
    assert_eq!(left(&said[0]), []);
}

#[test]
fn i10401_moved_and_picked_from_since() {
    let said = used_since("i10401-f", "eden:wildflowers", Edit::Moved, picks);
    assert_eq!(left(&said[0]), []);
}

/// Carried off, it stays where it was set down; the answer says which thing, that its place stays, and by whom.
#[test]
fn i10401_moved_and_carried_off_since() {
    let said = used_since("i10401-mc", "eden:pitcher", Edit::Moved, carries_off);
    assert_eq!(left(&said[0]), [PLACE]);
    assert!(said[0].left[0].4.is_some(), "whose body: {said:#?}");
    for words in ["the pitcher ", "'s place (by ", "); next: "] {
        assert!(said[0].detail.contains(words), "{words}: {said:#?}");
    }
}

/// Set down again where it stood, but for a hand's breadth: it stays as she left it all the same.
#[test]
fn i10401_moved_and_carried_back_since() {
    let said = used_since("i10401-mb", "eden:pitcher", Edit::Moved, carries_back);
    assert_eq!(left(&said[0]), [PLACE]);
}

#[test]
fn i10401_painted_and_carried_off_since() {
    let said = used_since("i10401-pc", "eden:pitcher", Edit::Painted, carries_off);
    assert_eq!(left(&said[0]), []);
}

#[test]
fn i10401_placed_and_carried_off_since() {
    let said = used_since("i10401-c", "eden:pitcher", Edit::Placed, carries_off);
    assert_eq!(left(&said[0]), [PLACE]);
}
