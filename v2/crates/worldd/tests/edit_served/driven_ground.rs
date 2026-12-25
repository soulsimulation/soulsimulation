//! #4932, served: what a creator puts down while something is driven. Nothing is put where it stands or is about to go;
//! where its ride began is free again, and so is where it waited once it has gone on. Who is kept from anybody is waited
//! for and not named, and who lies on a low thing is waited for as on the ground. A crew's load is not set down where
//! one that waits needs the ground, and others walk where a ride began while its rider is on the way.

use super::*;
use replica::effects::{Body, Change};
use replica::schedule::course::{Course, Table};
use replica::schedule::{F_COURSE, F_STEER};
use sim::courses::driven::{self as way, Make, Swept, pose_of};
use sim::ground::scene::Solid;

#[path = "undo_overlap.rs"]
mod overlap;
#[path = "driven_undo.rs"]
mod undone;

/// Where the bicycle stands, where it is steered to and where somebody stands beside its way, and where the box lies that
/// is moved about, mm.
const START: [i64; 2] = [20_000, 22_000];
const TO: [i64; 2] = [20_000, -60_000];
const BESIDE: [i64; 2] = [26_000, -20_000];
const ASIDE: [i64; 2] = [45_000, -90_000];
/// Where another bicycle stands, farther on along the same line.
const SECOND: [i64; 2] = [20_000, -78_000];
/// Where two things stand that nobody moves: a ground with no terrain ends where its things do, so with nothing left out
/// there it would end short of [`TO`], and of [`START`] once the bicycle is gone, when it is cut again.
const ENDS: [[i64; 2]; 2] = [[60_000, -95_000], [60_000, 45_000]];
/// Where two hold a load beside its way: clear of it as it goes by, and in the room its rider has to step off where it
/// waits for whoever steps in by [`BESIDE`].
const LOAD: [i64; 2] = [21_250, -18_250];
/// Where a box lies that one takes in both hands, and where they stand with it beside where it waits: what they set down
/// goes north of them first, into the room its rider has to step off.
const HELD: [i64; 2] = [28_000, -18_000];
const HOLDS: [i64; 2] = [21_000, -18_900];
/// Where a carpet lies on its straight way, which it may go over, and where a mat lies beside that way: clear of the mat
/// itself, and over the feet of whoever lies there.
const CARPET: [i64; 2] = [20_000, -8_000];
const MAT: [i64; 2] = [19_200, -42_000];
/// Where the mat lies beside the bicycle as it stands, along it: nearer than half the length of whoever lies there.
const NEAR: [i64; 2] = [START[0] + 1_000, START[1]];

struct Yard {
    w: Seeded,
    socket: PathBuf,
    author: (Id, Actor),
    bicycle: Id,
    second: Id,
    box_: Id,
    load: Option<Id>,
    /// What lies there to lie on: the carpet and the mat.
    low: Option<[Id; 2]>,
    /// What is in the slot, or stands through the box.
    other: Option<Id>,
}

/// What else is in the yard.
#[derive(Clone, Copy, PartialEq)]
enum With {
    Nothing,
    /// The load at [`LOAD`].
    Load,
    /// The box at [`HELD`].
    Held,
    /// The carpet and the mat at [`CARPET`] and [`MAT`].
    Low,
    /// The same with the mat at [`NEAR`].
    Near,
    /// A thing at [`TO`] in the slot of another beside it.
    Slot,
    /// A thing 0.3 m beside the box, through it.
    Through,
    /// The second bicycle so much farther back than [`SECOND`], mm.
    Back(i64),
}

impl With {
    fn low(self) -> bool {
        matches!(self, With::Low | With::Near)
    }

    /// Where the second bicycle stands, mm.
    fn second(self) -> [i64; 2] {
        let back = if let With::Back(by) = self { by } else { 0 };
        [SECOND[0], SECOND[1] - back]
    }
}

/// A flat load for two, one at each end of it.
pub(super) fn load_entry() -> json::Value {
    let text = r#"{"format": "souls-entry/1", "kind": "test:load", "owner": "thing",
      "points": {
        "left": {"role": "grip", "at_mm": [0, 150, -550]},
        "middle": {"role": "grip", "at_mm": [0, 150, 0]},
        "right": {"role": "grip", "at_mm": [0, 150, 550]}
      },
      "geometry": {"bounds_mm": [1000, 300, 1100], "solids_mm": [[0, 0, 500, 550, 0, 0, 300]]},
      "motion": {"how": "two_hands"}, "loose": {"ever": true}}"#;
    json::parse(text).expect("an entry")
}

/// A box that one takes in both hands.
fn box_entry() -> json::Value {
    let text = r#"{"format": "souls-entry/1", "kind": "test:load", "owner": "thing",
      "points": {"grip": {"role": "grip", "at_mm": [0, 250, 0]}},
      "forms": {"take": {"who": "anyone", "steps": [{"step": "take", "move": "press", "at": "grip"}]}},
      "geometry": {"bounds_mm": [500, 500, 500], "solids_mm": [[0, 0, 250, 250, 0, 0, 500]]},
      "motion": {"how": "two_hands"}, "loose": {"ever": true}}"#;
    json::parse(text).expect("an entry")
}

fn seeded(tag: &str) -> Yard {
    seeded_for(tag, 2, With::Nothing)
}

/// The yard for `souls`.
fn seeded_for(tag: &str, souls: u64, with: With) -> Yard {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let low = ["floors/round_carpet.json", "rest/sleeping_mat.json"];
    let low = low.into_iter().filter(|_| with.low());
    let some = ["body/humanoid.json", "vehicles/bicycle.json"];
    for f in some.into_iter().chain(low) {
        let name = Path::new(f).file_name().unwrap();
        std::fs::copy(root.join(f), entries.join(name)).expect("a shipped entry");
    }
    if with == With::Load {
        let carry = root.join("construction/carry.json");
        std::fs::copy(carry, entries.join("carry.json")).expect("a shipped entry");
        std::fs::write(entries.join("load.json"), load_entry().to_json()).unwrap();
    }
    if with == With::Held {
        std::fs::write(entries.join("load.json"), box_entry().to_json()).unwrap();
    }
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let more = |id: &str, kind: &str, [x, z]: [i64; 2], solid: &str, n: u64| {
        let of = if kind == "load" { "test" } else { "core" };
        // The bicycle stands with its front to where it goes, millidegrees.
        let yaw = if kind == "bicycle" { 180_000 } else { 0 };
        let row = format!(
            r#"{{"ref":"core-{kind}@1","hash":"{n:064x}","name":"{of}:{kind}","form":"point"}}"#
        );
        let thing = format!(
            r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[{solid}]}}"#
        );
        [row, thing].map(|t| json::parse(&t).expect("a row"))
    };
    let mut rows = vec![
        more(
            "bicycle",
            "bicycle",
            START,
            "[0,0,100,850,0,0,1000,0,0]",
            0x4932_0001,
        ),
        more(
            "box",
            "plinth",
            ASIDE,
            "[0,0,300,300,0,0,1000,0,0]",
            0x4932_0002,
        ),
        more(
            "second",
            "bicycle",
            with.second(),
            "[0,0,100,850,0,0,1000,0,0]",
            0x4932_0001,
        ),
    ];
    for (id, at) in ["one-end", "other-end"].into_iter().zip(ENDS) {
        rows.push(more(
            id,
            "plinth",
            at,
            "[0,0,300,300,0,0,1000,0,0]",
            0x4932_0002,
        ));
    }
    if with == With::Load {
        let solid = "[0,0,500,550,0,0,300,5,0]";
        rows.push(more("load", "load", LOAD, solid, 0x4932_0003));
    }
    if with == With::Held {
        let solid = "[0,0,250,250,0,0,500,5,0]";
        rows.push(more("load", "load", HELD, solid, 0x4932_0006));
    }
    if with == With::Through {
        let solid = "[0,0,300,300,0,0,1000,0,0]";
        let at = [ASIDE[0] + 300, ASIDE[1]];
        rows.push(more("through", "plinth", at, solid, 0x4932_0002));
    }
    if with == With::Slot {
        let solid = "[0,0,300,300,0,0,1000,0,0]";
        let beside = [TO[0] - 2_500, TO[1]];
        let [kind, holder] = more("holder", "plinth", beside, solid, 0x4932_0002);
        let [_, one] = more("in-slot", "plinth", [2_500, 0], solid, 0x4932_0002);
        let but = |row: json::Value, of: &str, to: &str| {
            let row = row.to_json().replace(of, to);
            json::parse(&row).expect("a row")
        };
        let slots = r#""slots":[{"n":1,"id":"by","kind":"surface","at":[2500,0,0],"yaw":0,"capacity":1}],"solids":"#;
        let holder = but(holder, r#""solids":"#, slots);
        let one = but(
            one,
            r#""parent":null"#,
            r#""parent":"holder","slot":{"n":1}"#,
        );
        rows.extend([[kind.clone(), holder], [kind, one]]);
    }
    if with.low() {
        let mat = if with == With::Near { NEAR } else { MAT };
        let solid = "[0,0,1584,1608,0,0,50,0,0]";
        rows.push(more("carpet", "round_carpet", CARPET, solid, 0x4932_0004));
        let solid = "[0,0,410,1000,0,0,150,0,0]";
        rows.push(more("mat", "sleeping_mat", mat, solid, 0x4932_0005));
    }
    for (key, value) in top.iter_mut() {
        let k = match key.as_str() {
            "kinds" => 0,
            "things" => 1,
            _ => continue,
        };
        if let json::Value::Arr(a) = value {
            // Two of one kind need it once.
            let mut kinds = std::collections::BTreeSet::new();
            let some = rows.iter().map(|r| r[k].clone());
            a.extend(some.filter(|r| k == 1 || kinds.insert(r.to_json())));
        }
    }
    let text = f.to_json();
    let nodes = import_eden::load(&text).expect("the facts load").nodes;
    let w = seed_entries(&d, &text, souls, (12, 22), Some(&entries));
    let author = creator(0xc8);
    static_creator(&w, author.0);
    Yard {
        socket: d.join("s"),
        w,
        author,
        bicycle: nodes["bicycle"],
        second: nodes["second"],
        box_: nodes["box"],
        load: nodes.get("load").copied(),
        low: (nodes.get("carpet").copied())
            .zip(nodes.get("mat").copied())
            .map(|(c, m)| [c, m]),
        other: (nodes.get("in-slot").or(nodes.get("through"))).copied(),
    }
}

impl Yard {
    /// Served on the test clock, each map its walkers get held against the one a start builds.
    fn serve(&self) -> Served {
        let s = serve_clocked_env(&self.w, &self.socket, &[("WORLDD_TEST_MAP", "1")]);
        s.line("listening ", 120);
        pass(&self.w, Duration::from_millis(50));
        s
    }

    fn field(&self, f: u64) -> Option<Value> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        t.node(t.handle(self.bicycle)?)?.fields().get(&f).cloned()
    }

    /// The bicycle's course while it is under way.
    fn table(&self) -> Table {
        let course = self.field(F_COURSE).as_ref().and_then(Course::read);
        course.expect("under way").load().expect("it loads")
    }

    /// Where the bicycle is on its course now, mm.
    fn now(&self) -> [i64; 2] {
        let (at, _) = (self.table().at(world_tick(&self.w) * TICK_US)).expect("a place");
        [at.x / 1_000, at.z / 1_000]
    }

    /// How far the outline of the bicycle is now from the line of somebody who lies along z with their middle at
    /// (x, z), mm: that line ends a body's radius short of their head and of their feet.
    fn off_line(&self, [x, z]: [i64; 2]) -> i64 {
        let [a, b] = [275_000, 900_000];
        let size = Solid {
            ring: [[-a, -b], [a, -b], [a, b], [-a, b]],
            y0: 0,
            y1: 0,
            loose: false,
            lying: false,
        };
        let make = Make::new(&[size], Vec::new(), None, 5 * M).expect("its size");
        let table = self.table();
        let (phase, _) = table.phase(world_tick(&self.w) * TICK_US).expect("a time");
        let here = Swept::standing(&make, pose_of(&table, 0, phase));
        let line = (-600..=600)
            .step_by(50)
            .map(|k| [x * 1_000, (z + k) * 1_000]);
        let off = line.filter_map(|q| here.nearer(q, i64::MAX / 4)).min();
        off.expect("somewhere") / 1_000
    }

    /// What the bicycle's note says it does: 0 it goes, 1 it waits; none: it stands at its way's end.
    fn does(&self) -> Option<u64> {
        match self.field(F_STEER) {
            Some(Value::Map(m)) => match m.get(&6) {
                Some(Value::Uint(n)) => Some(*n),
                _ => None,
            },
            _ => None,
        }
    }

    /// Runs the world until the bicycle's note says `does`.
    fn until(&self, served: &Served, does: Option<u64>) {
        let from = world_tick(&self.w);
        loop {
            let said = self.does();
            if said == does {
                return;
            }
            if world_since(&self.w, from) >= Duration::from_secs(90) {
                let of = |l: &String| l.contains("worldd: ");
                let lines: Vec<String> = served.lines.try_iter().filter(of).collect();
                panic!("{does:?}: {said:?}; {lines:#?}");
            }
            pass(&self.w, Duration::from_millis(200));
        }
    }

    /// The creator puts the box at `at`; its first number `seq`.
    fn put(&self, seq: u64, what: &str, [x, z]: [i64; 2]) -> Got {
        let at = Spot {
            slot: None,
            position: v3(x * 1_000, 0, z * 1_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: self.w.ground,
                height: 0,
            },
        };
        let node = Ref::Node(self.box_);
        let op = Op::Move { node, at };
        let got = member_bay::try_edit_from(&self.w, &self.socket, self.author, seq, &[op], true);
        println!("#4932 {what}: {} {} {}", got.kind, got.reason, got.detail);
        got
    }

    /// Whom each of its notes named, in order: none for one that said it waits and for nobody by name.
    fn waited_for(&self) -> Vec<Option<Id>> {
        let mut out = Vec::new();
        for p in logged_all(&self.w) {
            for e in &p.effects {
                let Body::Changes(cs) = &e.body else { continue };
                for c in cs {
                    if let Change::Set {
                        node, field, to, ..
                    } = &c.change
                        && (*node, *field) == (self.bicycle, F_STEER)
                        && let Value::Map(m) = to
                    {
                        println!("#4932 note at {} s: {m:?}", e.envelope.at / 1_000_000);
                        if m.get(&6) != Some(&Value::Uint(1)) {
                            continue;
                        }
                        out.push(m.get(&9).map(|v| replica::effects::read_id(v).unwrap()));
                    }
                }
            }
        }
        out
    }
}

/// `soul` walks to (x, z), mm.
fn goes(y: &Yard, soul: &mut Hand, [x, z]: [i64; 2]) {
    soul.walk_to(y.w.ground, v3(x * 1000, 0, z * 1000));
    let got = socket_end(&mut soul.s);
    assert_eq!(got.kind, 1, "the walk to ({x}, {z}): {got:?}");
}

/// `soul` gets on and steers to [`TO`].
fn rides(y: &Yard, soul: &mut Hand) {
    rides_to(y, soul, TO);
}

/// `soul` gets on and steers to `to`, mm.
fn rides_to(y: &Yard, soul: &mut Hand, to: [i64; 2]) {
    let got = soul.act("eden:ride", y.bicycle, BTreeMap::new());
    assert_eq!(got.kind, 1, "on it: {got:?}");
    let to = Value::Array(to.map(|v| int(v * 1_000)).to_vec());
    let got = soul.act("carrier:steer", y.bicycle, BTreeMap::from([(1, to)]));
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
}

/// `soul`, who stands beside its way, walks onto it.
fn steps_in(y: &Yard, soul: &mut Hand) {
    let course = y.field(F_COURSE).as_ref().and_then(Course::read);
    let course = course.expect("under way");
    let table = course.load().expect("it loads");
    let places = (0..=course.within / 50_000).map(|k| way::pose_of(&table, 0, k * 50_000).at);
    let at = places.min_by_key(|p| (p[1] / 1_000 - BESIDE[1]).abs());
    goes(y, soul, at.expect("a place").map(|v| v / 1_000));
}

#[test]
fn i4932_nothing_is_put_where_a_driven_thing_stands_or_is_about_to_go() {
    let y = seeded("driven-put");
    let server = y.serve();
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut bea, BESIDE);
    rides(&y, &mut ada);
    steps_in(&y, &mut bea);
    // Under way: where it began is free, and before it and on it is not.
    let got = y.put(1, "where the ride began", START);
    assert_eq!(got.kind, 1, "nobody is there any more: {got:?}");
    let [x, z] = y.now();
    let got = y.put(30, "4 m before it", [x, z - 4_000]);
    assert_eq!((got.kind, got.reason.as_str()), (2, "ground-in-use"));
    let refused = ["ground-in-use", "edit.would-bury", "edit.would-cut-off"];
    let got = y.put(60, "on it", y.now());
    assert!(refused.contains(&got.reason.as_str()), "{got:?}");
    // Waiting for Bea: where it stands, and beside it where its rider steps off.
    y.until(&server, Some(1));
    pass(&y.w, Duration::from_secs(2));
    let stood = y.now();
    for (seq, what, off) in [
        (90, "on it as it waits", 0),
        (120, "beside it", 700),
        (150, "on its other side", -700),
    ] {
        let got = y.put(seq, what, [stood[0] + off, stood[1]]);
        assert!(refused.contains(&got.reason.as_str()), "{got:?}");
    }
    y.until(&server, Some(0));
    y.until(&server, None);
    let got = y.put(180, "where it waited, once it has gone on", stood);
    assert_eq!(got.kind, 1, "{got:?}");
    let bea = body_of(&y.w, y.w.souls[1]);
    let named = y.waited_for();
    assert!(
        named.contains(&Some(bea)),
        "it names whom it waits for: {named:?}"
    );
    let got = ada.act("eden:stand", body_of(&y.w, ada.soul), BTreeMap::new());
    assert_eq!(got.kind, 1, "off it: {got:?}");
    // The walkers' map is cut again about where it stands, as a start builds it. Where the ride began it was cut with the
    // box the creator put there.
    pass(&y.w, Duration::from_secs(2));
    let maps: Vec<String> = (server.lines.try_iter())
        .filter(|l| l.contains("test-map "))
        .collect();
    println!("#4932 maps: {maps:#?}");
    assert!(maps.iter().all(|l| l.contains("differ=0 ")), "{maps:#?}");
    assert!(!maps.is_empty(), "it is on no map where it stands");
}

/// Nobody takes it away while somebody rides it. Taken away once it stands, and that taken back, it is where it stood.
#[test]
fn i4932_it_is_taken_away_only_when_it_stands_and_comes_back_there() {
    let y = seeded("driven-undo");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    rides(&y, &mut ada);
    pass(&y.w, Duration::from_secs(4));
    let away = |seq: u64| {
        let node = Ref::Node(y.bicycle);
        let ops = [Op::Remove { node }];
        member_bay::try_edit_from(&y.w, &y.socket, y.author, seq, &ops, true)
    };
    let got = away(1);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.in-use"));
    let got = ada.act("carrier:stop", y.bicycle, BTreeMap::new());
    assert_eq!(got.kind, 1, "it stops: {got:?}");
    // Stopped short of where it was steered it says so, and it is put down there: no course is left on it.
    y.until(&server, Some(3));
    let none = Some(Value::Map(BTreeMap::new()));
    assert_eq!(y.field(F_COURSE), none);
    let got = ada.act("eden:stand", body_of(&y.w, ada.soul), BTreeMap::new());
    assert_eq!(got.kind, 1, "off it: {got:?}");
    pass(&y.w, Duration::from_secs(2));
    let stood = where_is(&y.w, y.bicycle);
    let got = away(30);
    assert_eq!(got.kind, 1, "taken away: {got:?}");
    pass(&y.w, Duration::from_secs(5));
    let got = member_bay::undo_from(&y.w, &y.socket, y.author, 60);
    assert_eq!(got.kind, 1, "taken back: {got:?}");
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(where_is(&y.w, y.bicycle), stood, "where it stood");
    // #10360: and is used again at once.
    rides(&y, &mut ada);
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(y.does(), Some(0), "it goes on");
}

/// #10360: its driver leaves the world, and it is taken away while it still brakes. Brought back it stands where it was
/// put down last, and somebody else rides it at once.
#[test]
fn i10360_taken_away_while_it_brakes_it_is_ridden_after_an_undo() {
    let y = seeded("driven-brakes");
    let _server = y.serve();
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    rides(&y, &mut ada);
    pass(&y.w, Duration::from_secs(4));
    ada.send_to("life:leave", None, BTreeMap::new());
    assert_eq!(socket_end(&mut ada.s).kind, 1, "gone");
    let node = Ref::Node(y.bicycle);
    let ops = [Op::Remove { node }];
    let got = member_bay::try_edit_from(&y.w, &y.socket, y.author, 1, &ops, true);
    assert_eq!(got.kind, 1, "taken away: {got:?}");
    // It was still on its way: it wrote no end of it.
    let put_down = logged_all(&y.w).iter().any(|p| {
        p.effects.iter().any(|e| match &e.body {
            Body::Changes(cs) => cs.iter().any(|c| {
                matches!(&c.change, Change::Set { node, field: F_COURSE, to: Value::Map(m), .. }
                    if *node == y.bicycle && m.is_empty())
            }),
            _ => false,
        })
    });
    assert!(!put_down, "it had come to a stand");
    pass(&y.w, Duration::from_secs(5));
    let got = member_bay::undo_from(&y.w, &y.socket, y.author, 60);
    assert_eq!(got.kind, 1, "taken back: {got:?}");
    pass(&y.w, Duration::from_secs(2));
    goes(&y, &mut bea, [START[0] - 1_500, START[1]]);
    rides(&y, &mut bea);
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(y.does(), Some(0), "it goes on");
}

/// Somebody whose body is marked private stands in its way: it waits for them as for anybody, and its note, which
/// everybody reads, says that it waits and not for whom.
#[test]
fn i4932_who_is_private_is_waited_for_and_not_named() {
    let y = seeded("driven-private");
    // Served once, for the first thing asked gives a Soul its body.
    let soul = y.w.souls[1];
    let mut first = y.serve();
    goes(&y, &mut Hand::new(&y.socket, &y.w, soul), BESIDE);
    let bea = body_of(&y.w, soul);
    first.child.kill().unwrap();
    first.child.wait().unwrap();
    plant(&y.w, &[bea], replica::who_may::F_OWNER, soul.to_value());
    plant(&y.w, &[bea], replica::who_may::F_ACCESS, Value::Uint(2));
    let server = y.serve();
    let [mut ada, mut other] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    // Its first number is taken.
    other.sequence = 1;
    rides(&y, &mut ada);
    steps_in(&y, &mut other);
    y.until(&server, Some(1));
    y.until(&server, None);
    let named = y.waited_for();
    assert!(
        !named.is_empty() && named.iter().all(Option::is_none),
        "{named:?}"
    );
}

/// What the log says of `thing` after tick time `after`, record by record.
fn told(w: &Seeded, thing: Id, after: i64) -> Vec<String> {
    let of = |e: &replica::effects::Effect| match &e.body {
        Body::Changes(cs) => format!("{cs:?}"),
        Body::Transfer(replica::effects::TransferRec::Leave { pose, .. }) => format!("{pose:?}"),
        _ => String::new(),
    };
    let parts = logged_all(w);
    let effects = parts.iter().flat_map(|p| &p.effects);
    effects
        .filter(|e| e.envelope.node == thing && e.envelope.at > after)
        .map(|e| format!("{} {}", e.envelope.at, of(e)))
        .collect()
}

/// `from` and all that is in it, copied to `to`.
fn copied(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (of, to) = (e.file_type()?, to.join(e.file_name()));
        if of.is_dir() {
            copied(&e.path(), &to)?;
        } else if of.is_file() {
            std::fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// A world started again from its own files while the bicycle brakes, waits or looks for a way round writes from there
/// on what the one that went on writes.
#[test]
fn i4932_started_again_in_a_brake_a_wait_or_a_search_it_goes_on_as_it_would_have() {
    let y = seeded("driven-again");
    let server = y.serve();
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut bea, BESIDE);
    rides(&y, &mut ada);
    steps_in(&y, &mut bea);
    let mut copies = Vec::new();
    let mut copy = |what: &'static str| {
        let dir = scratch(&format!("driven-again-{what}")).join("world");
        // The world writes its files meanwhile: when one is gone before it is copied, all of them are copied again.
        let done = (0..20).any(|_| {
            let _ = std::fs::remove_dir_all(&dir);
            copied(&y.w.dir, &dir).is_ok()
        });
        assert!(done, "{what}: its files are copied");
        copies.push((what, dir, world_tick(&y.w)));
    };
    let note = || match y.field(F_STEER) {
        Some(Value::Map(m)) => m,
        n => panic!("{n:?}"),
    };
    y.until(&server, Some(1));
    let course = y.field(F_COURSE).as_ref().and_then(Course::read);
    let clock = course.expect("under way").going.clock.expect("it brakes");
    assert!(
        world_tick(&y.w) * TICK_US < clock.since + clock.over,
        "{clock:?}"
    );
    copy("brake");
    pass(&y.w, Duration::from_micros(clock.over as u64 + 2_000_000));
    copy("wait");
    for _ in 0..80 {
        if note().contains_key(&11) {
            break;
        }
        pass(&y.w, Duration::from_micros(TICK_US as u64));
    }
    assert_eq!(
        (note().get(&6), note().get(&10)),
        (Some(&Value::Uint(1)), Some(&Value::Uint(1)))
    );
    copy("search");
    y.until(&server, None);
    let end = world_tick(&y.w);
    for (what, dir, tick) in copies {
        let socket = dir.parent().unwrap().join("s");
        let w = Seeded {
            dir,
            souls: y.w.souls.clone(),
            wall: y.w.wall.clone(),
            ..y.w
        };
        let s = serve_clocked_env(&w, &socket, &[]);
        s.line("listening ", 120);
        while world_tick(&w) < end {
            pass(&w, Duration::from_micros(TICK_US as u64));
        }
        let after = tick * TICK_US;
        let (is, was) = (told(&w, y.bicycle, after), told(&y.w, y.bicycle, after));
        println!(
            "#4932 {what}: {} records after tick {tick}, to tick {end}",
            was.len()
        );
        assert!(was.len() >= 3, "{was:#?}");
        assert_eq!(is, was, "{what}");
    }
}

/// Where `thing` was at each step of the world, by its records: its place, and its course while it is on one.
fn track(w: &Seeded, thing: Id, start: [i64; 2], to: i64) -> Vec<way::Pose> {
    let mut on: Vec<(i64, Option<Table>)> = Vec::new();
    for e in logged_all(w).iter().flat_map(|p| &p.effects) {
        let Body::Changes(cs) = &e.body else { continue };
        for c in cs {
            if let Change::Set {
                node, field, to, ..
            } = &c.change
                && (*node, *field) == (thing, F_COURSE)
            {
                let table = Course::read(to).map(|c| c.load().expect("it loads"));
                on.push((e.envelope.at, table));
            }
        }
    }
    let mut is = way::Pose {
        at: start.map(|v| v * 1_000),
        yaw: 0,
    };
    let mut out = Vec::new();
    for t in (0..=to).map(|k| k * TICK_US) {
        if let Some((_, Some(table))) = on.iter().rev().find(|(at, _)| *at <= t) {
            is = way::pose_of(table, is.yaw, table.phase(t).expect("a time").0);
        }
        out.push(is);
    }
    out
}

/// Two that come toward each other on one line: neither ever touches the other, and both come to where they were steered,
/// wherever they meet: here at three places, at each of which the one looks for its way round at another moment of the
/// other's.
#[test]
fn i4932_two_that_come_toward_each_other_never_touch() {
    for back in [std::env::var("N8_SHIFT").unwrap().parse::<i64>().unwrap()] {
        two_meet(back);
    }
}

/// The second of the two so much farther `back`, mm.
fn two_meet(back: i64) {
    let with = With::Back(back);
    let second = with.second();
    let y = seeded_for(&format!("driven-two-{back}"), 2, with);
    let _server = y.serve();
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut bea, [second[0] - 2_000, second[1]]);
    let got = bea.act("eden:ride", y.second, BTreeMap::new());
    assert_eq!(got.kind, 1, "on it: {got:?}");
    let to = [START[0], START[1] - 6_000];
    let at = Value::Array(to.map(|v| int(v * 1_000)).to_vec());
    bea.send("carrier:steer", y.second, BTreeMap::from([(1, at)]));
    rides(&y, &mut ada);
    assert_eq!(socket_end(&mut bea.s).kind, 1, "off it goes");
    let from = world_tick(&y.w);
    let stands = |thing: Id| {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let n = t.node(t.handle(thing).unwrap()).unwrap();
        !sim::ground::scene::under_way(n.fields())
    };
    while !(stands(y.bicycle) && stands(y.second)) {
        assert!(world_since(&y.w, from) < Duration::from_secs(120));
        pass(&y.w, Duration::from_secs(1));
    }
    let end = world_tick(&y.w);
    let [a, b] = [(y.bicycle, START), (y.second, second)].map(|(t, s)| track(&y.w, t, s, end));
    // Its outline every 50 mm, as points; how far a point is from the other's outline, mm.
    let half = [275.0, 900.0];
    let turned = |p: &way::Pose| (p.yaw as f64 / 180_000.0 * std::f64::consts::PI).sin_cos();
    let outline = |p: &way::Pose| {
        let (s, c) = turned(p);
        let side = |k: i32| [(k * 50) as f64 - half[1], half[1]];
        let round = (0..=36).flat_map(move |k| {
            let [z, _] = side(k);
            let x = (z / half[1]) * half[0];
            [[half[0], z], [-half[0], z], [x, half[1]], [x, -half[1]]]
        });
        let at = p.at.map(|v| v as f64 / 1e3);
        round
            .map(move |[x, z]| [at[0] + c * x + s * z, at[1] - s * x + c * z])
            .collect::<Vec<_>>()
    };
    let off = |p: &way::Pose, q: [f64; 2]| {
        let (s, c) = turned(p);
        let d = [0, 1].map(|k| q[k] - p.at[k] as f64 / 1e3);
        let own = [c * d[0] - s * d[1], s * d[0] + c * d[1]];
        let far = [0, 1].map(|k| (own[k].abs() - half[k]).max(0.0));
        far[0].hypot(far[1])
    };
    let near = a.iter().zip(&b).map(|(a, b)| {
        let of = outline(a).into_iter().map(|q| off(b, q));
        of.fold(f64::MAX, f64::min)
    });
    let near = near.fold(f64::MAX, f64::min);
    println!(
        "#4932 two, {back} mm back: {near:.0} mm at the nearest, both stand after {:?}",
        world_since(&y.w, from)
    );
    let is = |p: &way::Pose| [p.at[0] / 1_000, p.at[1] / 1_000, p.yaw / 1_000];
    for (what, thing) in [("a", y.bicycle), ("b", y.second)] {
        for e in logged_all(&y.w).iter().flat_map(|p| &p.effects) {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                let Change::Set { node, field, to, .. } = &c.change else { continue };
                if *node != thing { continue }
                if *field == F_COURSE {
                    let of = Course::read(to).map(|c| {
                        let at = c.stations.iter().zip(&c.going.ways);
                        let at: Vec<_> = at.map(|(s, w)| (s.at.x / 1_000, s.at.z / 1_000, w.pace / 1_000)).collect();
                        (c.within, c.going.clock.map(|k| (k.phase, k.to)), at)
                    });
                    println!("N8 {what} course at {}: {of:?}", (e.envelope.at - from as i64 * TICK_US) / 1_000);
                } else if *field == F_STEER {
                    println!("N8 {what} says at {}: {to:?}", (e.envelope.at - from as i64 * TICK_US) / 1_000);
                }
            }
        }
    }
    for (k, (p, q)) in a.iter().zip(&b).enumerate().skip(from as usize).step_by(5) {
        let far = ((p.at[0] - q.at[0]) as f64).hypot((p.at[1] - q.at[1]) as f64) / 1e6;
        if far < 9.0 {
            println!("N8 t={} a={:?} b={:?} far={far:.2}", (k as i64 - from as i64) * 50, is(p), is(q));
        }
    }
    let end_of = |t: &[way::Pose]| is(t.last().unwrap());
    println!("N8-SUM shift={:?} tight={} near={near:.0} a={:?} b={:?} after={:?}", std::env::var("N8_SHIFT").ok(), std::env::var_os("N8_TIGHT").is_some(), end_of(&a), end_of(&b), world_since(&y.w, from));
    assert!(near > 0.0, "one goes into the other");
    assert!(near < 5_000.0, "they never met: {near}");
    for (track, to) in [(&a, TO), (&b, to)] {
        let is = track.last().unwrap().at.map(|v| v / 1_000);
        let far = ((is[0] - to[0]) as f64).hypot((is[1] - to[1]) as f64);
        assert!(far < 300.0, "{is:?} for {to:?}");
    }
}

/// Its driver leaves the world in mid-ride: it brakes and is put down there, and somebody else can ride it on.
#[test]
fn i4932_one_whose_driver_leaves_the_world_stands_and_is_free() {
    let y = seeded("driven-left");
    let server = y.serve();
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    rides(&y, &mut ada);
    pass(&y.w, Duration::from_secs(4));
    let there = y.now();
    ada.send_to("life:leave", None, BTreeMap::new());
    assert_eq!(socket_end(&mut ada.s).kind, 1, "gone");
    let from = world_tick(&y.w);
    while y.field(F_COURSE).as_ref().and_then(Course::read).is_some() {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(10),
            "it goes on"
        );
        pass(&y.w, Duration::from_millis(200));
    }
    let stands = track(&y.w, y.bicycle, START, world_tick(&y.w))
        .pop()
        .unwrap();
    let far = there[1] - stands.at[1] / 1_000;
    println!("#4932 left: it stands {far} mm on");
    // From its full pace, 5 m/s, it brakes at 1.5 m/s² within 8.33 m; and two steps of the world for the word of it.
    assert!((0..=8_334 + 500).contains(&far), "{there:?}, {stands:?}");
    goes(
        &y,
        &mut bea,
        [stands.at[0] / 1_000 - 1_500, stands.at[1] / 1_000],
    );
    rides(&y, &mut bea);
    y.until(&server, None);
}

/// A box put down farther on in mid-ride: it comes to a stand before it and goes round. One taken away again before it
/// is there costs it nothing.
#[test]
fn i4932_what_a_creator_puts_down_farther_on_is_gone_round() {
    let y = seeded("driven-edit");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    rides(&y, &mut ada);
    pass(&y.w, Duration::from_secs(2));
    let ahead = |by: i64| [y.now()[0], y.now()[1] - by];
    assert_eq!(y.put(1, "26 m before it", ahead(26_000)).kind, 1);
    assert_eq!(y.put(30, "and away again", ASIDE).kind, 1);
    pass(&y.w, Duration::from_secs(1));
    assert!(
        y.waited_for().is_empty(),
        "it waits for nothing that is there"
    );
    let at = ahead(24_000);
    assert_eq!(y.put(60, "24 m before it", at).kind, 1);
    y.until(&server, Some(1));
    y.until(&server, None);
    let track = track(&y.w, y.bicycle, START, world_tick(&y.w));
    let far = |p: &way::Pose| {
        let d = [0, 1].map(|k| (p.at[k] / 1_000 - at[k]).abs() - 300);
        (d[0].max(0) as f64).hypot(d[1].max(0) as f64)
    };
    let near = track.iter().map(far).fold(f64::MAX, f64::min);
    println!("#4932 round the box: its middle {near:.0} mm off at the nearest");
    assert!(near >= 275.0, "through it");
    let is = track.last().unwrap().at.map(|v| v / 1_000);
    assert!(
        ((is[0] - TO[0]) as f64).hypot((is[1] - TO[1]) as f64) < 300.0,
        "{is:?}"
    );
}

/// Somebody is asleep on a mat, and somebody lies down before it on a carpet it may go over: it goes round the one, and
/// stops before the other, says for whom, and goes round them too.
#[test]
fn i4932_who_lies_on_a_low_thing_is_not_driven_over() {
    let y = seeded_for("driven-low", 3, With::Low);
    let [carpet, mat] = y.low.expect("both");
    let server = y.serve();
    let [mut ada, mut bea, mut cal] = [0, 1, 2].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut cal, [MAT[0] + 2_000, MAT[1]]);
    let got = cal.act("eden:sleep", mat, BTreeMap::new());
    assert_eq!(got.kind, 1, "asleep on the mat: {got:?}");
    goes(&y, &mut bea, [CARPET[0] + 3_000, CARPET[1]]);
    rides(&y, &mut ada);
    bea.send("eden:lie_down", carpet, BTreeMap::new());
    let lies = [1, 2].map(|k| body_of(&y.w, y.w.souls[k]));
    // How near it comes to either while they lie there, mm.
    let mut nearest = [i64::MAX; 2];
    let from = world_tick(&y.w);
    while y.does().is_some() {
        let since = world_since(&y.w, from);
        assert!(since < Duration::from_secs(120), "never there");
        for (k, (body, thing, at)) in [
            (lies[0], carpet, [CARPET[0], CARPET[1] + 300]),
            (lies[1], mat, MAT),
        ]
        .into_iter()
        .enumerate()
        {
            if where_is(&y.w, body).0 == Some(thing) {
                nearest[k] = nearest[k].min(y.off_line(at));
            }
        }
        pass(&y.w, Duration::from_millis(100));
    }
    println!("#4932 it came as near as {nearest:?} mm to who lies on the carpet and on the mat");
    let got = socket_end(&mut bea.s);
    assert_eq!(got.kind, 1, "SETUP: on the carpet: {got:?}");
    let on = lies.map(|b| where_is(&y.w, b).0);
    assert_eq!(on, [Some(carpet), Some(mat)], "SETUP: both lie there");
    // A body's radius from the line of each, from head to feet.
    assert!(nearest.iter().all(|d| *d >= 280), "{nearest:?} mm");
    let named = y.waited_for();
    assert!(named.contains(&Some(lies[0])), "{named:?}");
    let (_, _, at) = where_is(&y.w, y.bicycle);
    let off = [at.x / 1_000 - TO[0], at.z / 1_000 - TO[1]];
    assert!(off.iter().all(|v| v.abs() < 500), "{off:?} mm from there");
    drop(server);
}

/// Two set their load down beside it while it waits for somebody, where its rider steps off: they keep holding it, are
/// told why, and it lies there once that has gone on.
#[test]
fn i4932_a_crews_load_is_not_set_down_where_one_that_waits_needs_the_ground() {
    let y = seeded_for("driven-landing", 4, With::Load);
    let load = y.load.expect("a load");
    let server = y.serve();
    let mut hands: Vec<Hand> = (y.w.souls.iter())
        .map(|s| Hand::new(&y.socket, &y.w, *s))
        .collect();
    let ends = sim::activity::carry::Load::of(&load_entry()).unwrap();
    let [back, front] = ends.places().map(|z| z / 1_000);
    for (k, z) in [(0, front), (1, back)] {
        goes(&y, &mut hands[k], [LOAD[0] + 2_500, LOAD[1] + z]);
        goes(&y, &mut hands[k], [LOAD[0], LOAD[1] + z]);
    }
    let other = body_of(&y.w, y.w.souls[1]).to_value();
    let offer = BTreeMap::from([
        (1, pinned_activity(&y.w, "mars:carry_activity")),
        (2, Value::Text(Name::new("mars:front").unwrap())),
        (3, Value::Array(vec![other])),
    ]);
    let got = hands[0].act("activity:offer", y.w.ground, offer);
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let crew = created_by(&y.w, &got.entries, "mars:carry_activity@");
    let got = hands[1].act("activity:accept", crew, BTreeMap::new());
    assert_eq!(got.kind, 1, "accepted: {got:?}");
    let what = BTreeMap::from([(1, load.to_value())]);
    let got = hands[0].act("carry:lift", crew, what);
    assert_eq!(got.kind, 1, "lifted: {got:?}");
    pass(&y.w, Duration::from_secs(3));
    let held = |w: &Seeded| where_is(w, load).0 == Some(crew);
    assert!(held(&y.w), "SETUP: the two hold it");

    let across = [2 * TO[0] - BESIDE[0], BESIDE[1]];
    goes(&y, &mut hands[3], across);
    rides(&y, &mut hands[2]);
    steps_in(&y, &mut hands[3]);
    y.until(&server, Some(1));
    let from = world_tick(&y.w);
    hands[0].send("carry:set-down", crew, BTreeMap::new());
    let mut stood = None;
    while held(&y.w) {
        let since = world_since(&y.w, from);
        assert!(since < Duration::from_secs(60), "never set down");
        if y.does() == Some(1) {
            stood = Some(y.now());
        }
        pass(&y.w, Duration::from_millis(50));
    }
    let (after, does) = (world_since(&y.w, from), y.does());
    println!("#4932 it lies there {after:?} after it was asked for, as the bicycle does {does:?}");
    println!("#4932 it waited at {stood:?}, the load was held at {LOAD:?}");
    assert_ne!(does, Some(1), "set down beside it as it waits");
    let beside = stood.is_some_and(|s| (s[1] - LOAD[1]).abs() < 500);
    assert!(beside, "SETUP: it waited beside the load");
    let why = Value::Bytes(b"ground-in-use".to_vec());
    let told = logged(&y.w)
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
        .filter(|e| e.name.as_str() == "souls:set-down-waiting")
        .filter(|e| e.fields.get(&1) == Some(&crew.to_value()) && e.fields.get(&3) == Some(&why))
        .count();
    assert_eq!(told, 1, "why it is still held, once");
    let got = socket_end(&mut hands[0].s);
    assert_eq!(got.kind, 1, "{got:?}");
    let (on, slot, at) = where_is(&y.w, load);
    assert_eq!((on, slot), (Some(y.w.ground), None));
    let off = [at.x / 1_000 - LOAD[0], at.z / 1_000 - LOAD[1]];
    assert!(off.iter().all(|v| v.abs() < 100), "{off:?} mm from it");
    y.until(&server, None);
}

/// Whoever holds a box cannot set it down where one that waits needs the ground: they are told so by name and keep it,
/// and set it down there once that has gone on.
#[test]
fn i4932_nobody_sets_down_by_hand_where_one_that_waits_needs_the_ground() {
    let y = seeded_for("driven-by-hand", 3, With::Held);
    let held = y.load.expect("a box");
    let server = y.serve();
    let [mut ada, mut bea, mut cal] = [0, 1, 2].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut cal, [2 * TO[0] - BESIDE[0], BESIDE[1]]);
    goes(&y, &mut bea, [HELD[0], HELD[1] + 900]);
    let got = bea.act("test:take", held, BTreeMap::new());
    assert_eq!(got.kind, 1, "in both hands: {got:?}");
    goes(&y, &mut bea, [HOLDS[0] + 2_000, HOLDS[1]]);
    goes(&y, &mut bea, HOLDS);
    rides(&y, &mut ada);
    steps_in(&y, &mut cal);
    y.until(&server, Some(1));
    // It says so as it begins to brake.
    let mut stood = y.now();
    loop {
        pass(&y.w, Duration::from_millis(100));
        if std::mem::replace(&mut stood, y.now()) == stood {
            break;
        }
    }
    let here = || BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]);
    let got = bea.act("hands:set-down", held, here());
    println!("#4932 by hand: {} {} {}", got.kind, got.reason, got.detail);
    println!("#4932 the box: {:?}", where_is(&y.w, held));
    println!("#4932 it waits at {stood:?}, the box is held at {HOLDS:?}");
    assert_eq!(y.does(), Some(1), "SETUP: it still waits");
    let beside = (stood[1] - HOLDS[1]).abs() < 1_000;
    assert!(beside, "SETUP: it waits beside whoever holds the box");
    assert_eq!((got.kind, got.reason.as_str()), (2, "ground-in-use"));
    let body = body_of(&y.w, bea.soul);
    assert_eq!(where_is(&y.w, held).0, Some(body), "she keeps it");
    y.until(&server, Some(0));
    y.until(&server, None);
    let got = bea.act("hands:set-down", held, here());
    assert_eq!(got.kind, 1, "once it has gone on: {got:?}");
    let (on, slot, at) = where_is(&y.w, held);
    assert_eq!((on, slot), (Some(y.w.ground), None));
    println!("#4932 it lies at ({}, {}) mm", at.x / 1_000, at.z / 1_000);
    assert!(
        (at.z / 1_000 - stood[1]).abs() < 1_000,
        "SETUP: beside where it waited"
    );
}

/// Where a ride began others walk while its rider is still on the way, with nobody's edit there.
#[test]
fn i4932_where_a_ride_began_others_walk_while_it_goes_on() {
    let y = seeded("driven-began");
    let server = y.serve();
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut bea, [START[0] + 5_000, START[1]]);
    rides(&y, &mut ada);
    pass(&y.w, Duration::from_secs(3));
    let said: Vec<String> = (server.lines.try_iter())
        .filter(|l| l.contains("worldd: test-"))
        .collect();
    println!("#4932 maps: {said:#?}");
    goes(&y, &mut bea, START);
    assert_eq!(y.does(), Some(0), "SETUP: it is still on its way");
    let bea = body_of(&y.w, y.w.souls[1]);
    let (at, _) = last_row_in(&logged_all(&y.w), bea).expect("a row");
    let off = [at.x / 1_000 - START[0], at.z / 1_000 - START[1]];
    assert!(off.iter().all(|v| v.abs() < 20), "{off:?} mm from it");
    let maps: Vec<&String> = said.iter().filter(|l| l.contains("test-map ")).collect();
    assert!(!maps.is_empty(), "the ground was never cut again");
    assert!(maps.iter().all(|l| l.contains("differ=0 ")), "{maps:#?}");
}

/// Somebody is asleep on a mat close beside the bicycle, along it: that is out of its way, so it sets off, never waits
/// for them, and as it turns past their head it keeps a body's radius from the whole length of them.
#[test]
fn i4932_it_sets_off_beside_somebody_asleep() {
    let y = seeded_for("driven-near", 2, With::Near);
    let [_, mat] = y.low.expect("both");
    let _server = y.serve();
    let [mut ada, mut cal] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    goes(&y, &mut cal, [NEAR[0] + 2_000, NEAR[1]]);
    let got = cal.act("eden:sleep", mat, BTreeMap::new());
    assert_eq!(got.kind, 1, "asleep on the mat: {got:?}");
    rides_to(&y, &mut ada, [NEAR[0] + 4_000, NEAR[1] - 9_000]);
    let (from, mut nearest) = (world_tick(&y.w), i64::MAX);
    while y.does().is_some() {
        let since = world_since(&y.w, from);
        assert!(since < Duration::from_secs(60), "never there");
        nearest = nearest.min(y.off_line(NEAR));
        pass(&y.w, Duration::from_millis(50));
    }
    println!("#4932 it came as near as {nearest} mm to the line of who is asleep");
    let asleep = body_of(&y.w, y.w.souls[1]);
    assert_eq!(where_is(&y.w, asleep).0, Some(mat));
    let half = 895;
    assert!((280..half).contains(&nearest), "beside them, not over them");
    // It may wait a moment for its way to be found again, as the ground is cut anew without it.
    let named = y.waited_for();
    assert!(!named.contains(&Some(asleep)), "{named:?}");
}
