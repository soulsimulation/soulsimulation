//! A creator changes something, a Soul uses that thing afterwards, and the creator takes back what they did, and what they
//! did before it to something else. What a Soul or the world did since to one thing never shuts the creator's older
//! edits of others.
use super::*;

/// What was asked and what the creator was answered, in order.
type Said = Vec<String>;

/// A served world with a few of the library's things, one Soul beside where they are placed.
struct Yard {
    w: Seeded,
    socket: PathBuf,
    author: (Id, Actor),
    served: Option<Served>,
    /// The creator's next intent.
    next: std::cell::Cell<u64>,
}

impl Yard {
    fn new(tag: &str) -> Yard {
        let d = scratch(tag);
        let entries = d.join("entries");
        std::fs::create_dir_all(&entries).unwrap();
        let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        for file in [
            "body/humanoid.json",
            "containers/cut_flower.json",
            "lights/candle.json",
            "plants/wildflowers.json",
            "water/pitcher.json",
        ] {
            let name = file.rsplit('/').next().unwrap();
            std::fs::copy(kinds.join(file), entries.join(name)).unwrap();
        }
        let text = testworld::generate(1, 0).unwrap().text;
        let w = seed_entries(&d, &text, 1, (-40, 30), Some(&entries));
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

    fn place(&self, plain: &str, at: [i64; 2]) -> Id {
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
        member_bay::undo_from(&self.w, &self.socket, self.author, self.seq())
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
/// `does` says. Then the creator takes back twice: what was said to each, and whether the other thing is gone.
fn used_since(
    tag: &str,
    plain: &str,
    edit: Edit,
    does: impl Fn(&Yard, &mut Hand, Id),
) -> (Said, bool) {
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
    let mut said = Vec::new();
    for _ in 0..2 {
        let got = y.undo();
        said.push(format!("{} {} {}", got.kind, got.reason, got.detail));
    }
    let free = !y.stands(other);
    println!("USED {edit:?} {plain} ({tag}): the older edit is taken back: {free}; {said:#?}");
    drop(y.served);
    (said, free)
}

fn walks(y: &Yard, soul: &mut Hand, [x, z]: [i64; 2]) {
    soul.walk_to(y.w.ground, v3(x * 1000, 0, z * 1000));
    let got = socket_end(&mut soul.s);
    assert_eq!(got.kind, 1, "the walk to ({x}, {z}): {got:?}");
}

fn does(soul: &mut Hand, verb: &str, on: Id) {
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

#[test]
fn n26_nobody_used_it_since() {
    let (said, free) = used_since("n26-none", "eden:candle", Edit::Moved, looks);
    assert!(free, "{said:#?}");
}

#[test]
fn n26_moved_and_lit_since() {
    let (said, free) = used_since("n26-ml", "eden:candle", Edit::Moved, lights);
    assert!(free, "{said:#?}");
}

#[test]
fn n26_painted_and_lit_since() {
    let (said, free) = used_since("n26-pl", "eden:candle", Edit::Painted, lights);
    assert!(free, "{said:#?}");
}

#[test]
fn n26_placed_and_lit_since() {
    let (said, free) = used_since("n26-l", "eden:candle", Edit::Placed, lights);
    assert!(free, "{said:#?}");
}

#[test]
fn n26_moved_and_picked_from_since() {
    let (said, free) = used_since("n26-f", "eden:wildflowers", Edit::Moved, picks);
    assert!(free, "{said:#?}");
}

#[test]
fn n26_moved_and_carried_off_since() {
    let (said, free) = used_since("n26-mc", "eden:pitcher", Edit::Moved, carries_off);
    assert!(free, "{said:#?}");
}

#[test]
fn n26_painted_and_carried_off_since() {
    let (said, free) = used_since("n26-pc", "eden:pitcher", Edit::Painted, carries_off);
    assert!(free, "{said:#?}");
}
