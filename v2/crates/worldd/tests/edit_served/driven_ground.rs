//! #4932, served: what a creator puts down while something is driven. Nothing is put where it stands or is about to go;
//! where its ride began is free again, and so is where it waited once it has gone on. Who is kept from anybody is waited
//! for and not named, and who lies on a low thing is waited for as on the ground. A crew's load is not set down where
//! one that waits needs the ground, and others walk where a ride began while its rider is on the way.

use super::*;
use replica::effects::{Body, Change};
use replica::schedule::course::{Course, Table};
use replica::schedule::{F_COURSE, F_STEER};
use sim::courses::driven::{Make, Swept, pose_of};
use sim::ground::scene::Solid;

/// Where the bicycle stands, where it is steered to and where somebody stands beside its way, and where the box lies that
/// is moved about, mm.
const START: [i64; 2] = [20_000, 22_000];
const TO: [i64; 2] = [20_000, -60_000];
const BESIDE: [i64; 2] = [26_000, -20_000];
const ASIDE: [i64; 2] = [45_000, -90_000];
/// Where two things stand that nobody moves: a ground with no terrain ends where its things do, so with nothing left out
/// there it would end short of [`TO`], and of [`START`] once the bicycle is gone, when it is cut again.
const ENDS: [[i64; 2]; 2] = [[60_000, -95_000], [60_000, 45_000]];
/// Where two hold a load beside its way: clear of it as it goes by, and in the room its rider has to step off where it
/// waits for whoever steps in by [`BESIDE`].
const LOAD: [i64; 2] = [21_250, -18_250];
/// Where a carpet lies on its straight way, which it may go over, and where a mat lies beside that way: clear of the mat
/// itself, and over the feet of whoever lies there.
const CARPET: [i64; 2] = [20_000, -20_000];
const MAT: [i64; 2] = [19_200, -42_000];
/// Where the mat lies beside the bicycle as it stands, along it: nearer than half the length of whoever lies there.
const NEAR: [i64; 2] = [START[0] + 1_000, START[1]];

struct Yard {
    w: Seeded,
    socket: PathBuf,
    author: (Id, Actor),
    bicycle: Id,
    box_: Id,
    load: Option<Id>,
    /// What lies there to lie on: the carpet and the mat.
    low: Option<[Id; 2]>,
}

/// What else is in the yard.
#[derive(Clone, Copy, PartialEq)]
enum With {
    Nothing,
    /// The load at [`LOAD`].
    Load,
    /// The carpet and the mat at [`CARPET`] and [`MAT`].
    Low,
    /// The same with the mat at [`NEAR`].
    Near,
}

impl With {
    fn low(self) -> bool {
        matches!(self, With::Low | With::Near)
    }
}

/// A flat load for two, one at each end of it.
fn load_entry() -> json::Value {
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
            // The boxes are of one kind.
            let some = rows.iter().enumerate();
            let some = some.filter(|(n, _)| k == 1 || ![2, 3].contains(n));
            a.extend(some.map(|(_, r)| r[k].clone()));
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
        box_: nodes["box"],
        load: nodes.get("load").copied(),
        low: (nodes.get("carpet").copied())
            .zip(nodes.get("mat").copied())
            .map(|(c, m)| [c, m]),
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
    let places = (0..=course.within / 50_000).map(|k| pose_of(&table, 0, k * 50_000).at);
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

/// Nobody takes it away while somebody rides it. Taken away once it stands, and that taken back, it is where it stood, and
/// is driven on from there.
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
    rides(&y, &mut ada);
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
    goes(&y, &mut bea, [CARPET[0] + 4_000, CARPET[1]]);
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
