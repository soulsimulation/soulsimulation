//! #8641: a world's own paces, in lockstep. A world whose walk is twice as fast stands beside an ordinary one that
//! notices nothing; a crew with its load keeps the engine's own pace in it; a follower stays with who it follows; and a
//! walk of half the engine's pace, a world's slowest, arrives.
use super::*;
use sim::gaits::Paces;
use worldd::bodies::read_row;

mod rule_tests;

/// A tick, µs.
const TICK: i64 = 50_000;
/// How far each long walk goes, µm.
const FAR: i64 = 28_000_000;

fn paces(mm: [u64; 3]) -> Option<Paces> {
    Some(Paces::from_mm(mm).expect("a world's paces"))
}

fn fast() -> Option<Paces> {
    paces([2_800, 3_200, 4_000])
}

/// The yard, its beams fetched as well (a form that walks to the beam and takes it in a hand), with two chairs on open
/// ground, one with its own form to sit down and one whose entry has none (the engine's own sit), and with a wall 8 m long,
/// 2.5 m high and 0.2 m thick beside the way from the stand to the bay: its near face 0.75 m south of where a crew that has
/// carried frame A clear of the stand sets out east.
fn walled_yard() -> (String, Vec<(String, Json)>, BTreeMap<String, u64>) {
    let (facts, mut entries, slots) = yard();
    let fetch = r#"{"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}],
        "steps": [{"step": "walk_to", "point": "grip_l"}, {"step": "take"}],
        "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}"#;
    for (kind, e) in &mut entries {
        if kind.as_str() == "mars:rack_beam"
            && let Json::Obj(o) = e
            && let Some((_, Json::Obj(forms))) = o.iter_mut().find(|(k, _)| k == "forms")
        {
            forms.push(("fetch".into(), json::parse(fetch).unwrap()));
        }
    }
    let chair =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/seating/chair.json");
    let chair = json::parse(&std::fs::read_to_string(chair).unwrap()).unwrap();
    let (mut kinds, mut things) = (Vec::new(), Vec::new());
    for (name, x) in [("chair", 36_000), ("bare_chair", 8_000)] {
        let Json::Obj(mut entry) = chair.clone() else {
            panic!("an entry")
        };
        entry.retain(|(k, _)| k != "kind" && (k != "forms" || name == "chair"));
        entry.push(("kind".into(), Json::s(&format!("eden:{name}"))));
        entries.push((format!("eden:{name}"), Json::Obj(entry)));
        kinds.push(format!(
            r#"{{"ref": "testworld-{name}@1", "hash": "{}", "name": "eden:{name}", "form": "point"}}"#,
            to_hex(&sha256(format!("souls/testworld/testworld-{name}@1").as_bytes()))
        ));
        things.push(format!(
            r#"{{"id": "{name}", "def": "testworld-{name}@1", "ref": "testworld-{name}@1", "parent": null,
            "name": "{name}", "pose": [{x}, 0, -12000, 0], "scale_ppm": 1000000,
            "slots": [{{"n": 1, "id": "s1", "kind": "sit", "at": [0, 470, 20], "yaw": 0}}]}}"#
        ));
    }
    things.push(r#"{"id": "wall", "def": "testworld-box@1", "ref": "testworld-box@1", "parent": null, "name": "a wall",
        "pose": [47000, 0, -27000, 0], "scale_ppm": 1000000, "solids": [[0, 0, 4000, 100, 0, 0, 2500, 5, 0]]}"#.to_owned());
    let Json::Obj(mut top) = json::parse(&facts).unwrap() else {
        panic!("facts")
    };
    for (k, v) in &mut top {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.extend(kinds.iter().map(|k| json::parse(k).unwrap())),
            ("things", Json::Arr(a)) => a.extend(things.iter().map(|t| json::parse(t).unwrap())),
            _ => {}
        }
    }
    (Json::Obj(top).to_json(), entries, slots)
}

/// One of these worlds, its Souls joined.
struct Paced {
    w: Lock,
    souls: Vec<Id>,
    /// Its things by their names in the facts.
    nodes: BTreeMap<String, Id>,
}

impl Paced {
    fn start(world: (&str, &[(String, Json)]), paces: Option<Paces>, souls: u64) -> Paced {
        Paced::start_with(world, souls, |cfg| cfg.paces = paces)
    }

    fn start_with(
        (facts, entries): (&str, &[(String, Json)]),
        souls: u64,
        more: impl FnOnce(&mut Config),
    ) -> Paced {
        let creator = Id::new(Scope([0x5c; 16]), 1).unwrap();
        let mut w = Lock::start_with(facts, entries, creator, more);
        let souls: Vec<Id> = (1..=souls)
            .map(|k| Id::new(Scope([0x5d; 16]), k).unwrap())
            .collect();
        let joins = (souls.iter())
            .map(|s| w.soul(*s, answers::JOIN, None, BTreeMap::new()))
            .collect();
        for got in w.answers(joins) {
            assert_eq!(got.kind, 1, "joined: {got:?}");
        }
        let nodes = import_eden::load(facts).unwrap().nodes;
        Paced { w, souls, nodes }
    }

    /// Runs until `rx` has its answer, a receipt: how many ticks it took, to the ten [`Lock::answers`] runs at a time.
    fn done(&mut self, rx: Receiver<Vec<u8>>, what: &str) -> i64 {
        let from = self.w.tick;
        let got = self.w.one(rx);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        self.w.tick - from
    }

    fn walked(&mut self, who: usize, x: i64, z: i64) -> i64 {
        let rx = self.w.walk(self.souls[who], Vec3::new(x, 0, z));
        self.done(rx, "walked")
    }

    fn sat_down(&mut self, who: usize, on: &str) -> i64 {
        let on = Some(self.nodes[on]);
        let rx = (self.w).soul(self.souls[who], "eden:sit", on, BTreeMap::new());
        self.done(rx, "sat down")
    }

    /// Where `who`'s body was on the ground after each tick past `from` that moved it, as the log has it.
    fn way(&self, who: usize, from: i64) -> BTreeMap<i64, Vec3> {
        let body = self.w.body_of(self.souls[who]);
        let mut way = BTreeMap::new();
        for rec in self.w.records() {
            if recorder::is_input(&rec) {
                continue;
            }
            let part = Part::read(&rec).unwrap();
            let (Some(Value::Uint(tick)), Some(Value::Array(rows))) = (
                part.rest.get(&answers::TICK),
                part.rest.get(&answers::BODIES),
            ) else {
                continue;
            };
            let tick = i64::try_from(*tick).unwrap();
            for (_, pose, _) in rows.iter().filter_map(read_row).filter(|r| r.0 == body) {
                if tick > from {
                    way.insert(tick, pose.position);
                }
            }
        }
        way
    }

    /// The fastest `who` went between two ticks of [`Paced::way`], µm a second.
    fn fastest(&self, who: usize, from: i64) -> i64 {
        let way: Vec<(i64, Vec3)> = self.way(who, from).into_iter().collect();
        (way.windows(2))
            .map(|w| apart(w[0].1, w[1].1) * 1_000_000 / ((w[1].0 - w[0].0) * TICK))
            .max()
            .expect("it moved")
    }

    fn root_says(&self) -> Option<[u64; 3]> {
        let r = self.w.replay();
        let root = r.tree().node(r.tree().root()).unwrap();
        replica::paces::read(root.fields()).unwrap()
    }
}

fn apart(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

/// The errands of the first test, each by one Soul: how many ticks it took. A walk of [`FAR`] over open ground, and a
/// beam fetched and a chair sat on from as far, whose forms do the walking; and a chair without a form.
const ERRANDS: [fn(&mut Paced) -> i64; 5] = [
    |p| p.walked(0, 36_000_000 - FAR, -20_000_000),
    |p| p.walked(1, 43_000_000, -24_000_000 + FAR),
    |p| {
        let beam = Some(p.nodes["yard-beam-4"]);
        let rx = p.w.soul(p.souls[1], "mars:fetch", beam, BTreeMap::new());
        p.done(rx, "fetched")
    },
    |p| p.sat_down(0, "chair"),
    |p| p.sat_down(2, "bare_chair"),
];

#[test]
fn a_world_walks_twice_as_fast_and_the_one_beside_it_notices_nothing() {
    let (facts, entries, _) = walled_yard();
    let world = (facts.as_str(), entries.as_slice());
    let mut alone = Paced::start(world, None, 3);
    let took = ERRANDS.map(|e| e(&mut alone));
    assert_eq!(alone.root_says(), None, "a world given no paces says none");
    let alone = alone.w.bytes();

    // The same errands in an ordinary world and in a fast one, both served now, turn by turn.
    let mut beside = Paced::start(world, None, 3);
    let mut quick = Paced::start(world, fast(), 3);
    let both = ERRANDS.map(|e| (e(&mut beside), e(&mut quick)));
    println!("errands alone {took:?} ticks; beside a fast world, and in it: {both:?}");
    assert_eq!(both.map(|b| b.0), took);
    for (slow, fast) in both {
        // Sitting down takes as long in both.
        let half = slow / 2;
        assert!((half - 25..=half + 40).contains(&fast), "{fast} of {slow}");
    }
    assert_eq!(quick.root_says(), Some([2_800, 3_200, 4_000]));
    assert!(
        beside.w.bytes() == alone,
        "the ordinary world's log is the one it writes alone, byte for byte"
    );
    quick.w.world.stop();
}

/// Two Souls take frame A off the stand, carry it clear and east past the wall to the bay, and seat it. Each is sent to
/// its end first, at the world's pace; loaded, the front walks at the engine's own.
#[test]
fn a_crew_carries_its_load_past_a_wall_in_a_fast_world_at_the_engines_own_pace() {
    let (facts, entries, slots) = walled_yard();
    past_a_wall(Paced::start((&facts, &entries), fast(), 2), &slots);
}

/// The crew of the test above in the world of `p`, whose walk is twice the engine's.
fn past_a_wall(mut p: Paced, slots: &BTreeMap<String, u64>) {
    let (bay, frame) = (p.nodes["site-bay"], p.nodes["yard-frame-1"]);
    let g = p.w.built.ground;
    // Their places at the frame, 0.98 m either side of its middle along x ([`run`]).
    let at = p.w.at(frame);
    let end = |at: Vec3, side: i64| Vec3::new(at.x + side * 980_000, 0, at.z);
    let from = p.w.tick;
    for (who, side) in [(0, 1), (1, -1)] {
        let e = end(at, side);
        p.walked(who, e.x, e.z);
    }
    let own = p.fastest(0, from);
    assert!(own > 2_500_000, "unloaded, at the world's pace: {own}");

    let second = p.w.body_of(p.souls[1]);
    let offer = BTreeMap::from([
        (1, built_activity(&p.w.built, "mars:carry_activity")),
        (2, Value::Text(Name::new("mars:front").unwrap())),
        (3, Value::Array(vec![second.to_value()])),
    ]);
    let rx = p.w.soul(p.souls[0], "activity:offer", Some(g), offer);
    let got = p.w.one(rx);
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let crew = p.w.created(&got.entries, "mars:carry_activity@");
    let rx =
        p.w.soul(p.souls[1], "activity:accept", Some(crew), BTreeMap::new());
    p.done(rx, "accepted");
    let which = BTreeMap::from([(1, frame.to_value())]);
    let rx = p.w.soul(p.souls[0], "part:take", Some(crew), which);
    p.done(rx, "taken");

    let slot = {
        let r = p.w.replay();
        let t = r.tree();
        let (bay, g) = (t.handle(bay).unwrap(), t.handle(g).unwrap());
        let points = sim::ground::scene::slot_points(t, bay, g).unwrap();
        points
            .into_iter()
            .find(|s| s.0 == slots["upright_a"])
            .unwrap()
            .1
    };
    let loaded = p.w.tick;
    let clear = Vec3::new(at.x, 0, at.z - 2_000_000);
    for to in [clear, slot] {
        let rx = p.w.crew_walk(p.souls[0], end(to, 1), crew);
        p.done(rx, "carried");
    }
    // To the micrometre a tick's step is rounded to.
    let most = sim::gaits::WALK.speed;
    let front = p.fastest(0, loaded);
    println!("the front at {own} µm/s with free hands, {front} with the load");
    assert!((most * 9 / 10..=most + 100).contains(&front), "{front}");
    // The other carrier goes by its place at the front, and closes up on it no faster than in any world.
    let back = p.fastest(1, loaded);
    println!("the other carrier at most {back} µm/s");
    assert!(back <= skills::close::FAST + 100, "{back}");
    let past = p.way(0, loaded).values().any(|p| p.x > 51_000_000);
    assert!(past, "they went by the wall");

    let place = BTreeMap::from([(1, bay.to_value()), (2, Value::Uint(slots["upright_a"]))]);
    let rx = p.w.soul(p.souls[0], "part:put", Some(crew), place);
    p.done(rx, "seated");
    // Their load down, they walk at the world's pace again: the front back to where it took the frame.
    let rx =
        p.w.soul(p.souls[0], "activity:leave", Some(crew), BTreeMap::new());
    println!("left: {:?}", p.w.one(rx));
    let from = p.w.tick;
    p.walked(0, end(at, 1).x, end(at, 1).z);
    let own = p.fastest(0, from);
    assert!(own > 2_500_000, "unloaded again: {own}");
    p.w.world.stop();
}

/// A follower 8 m behind closes up on a leader who walks at 2.8 m/s and stays: the engine's own closing pace, 2.4 m/s,
/// would leave it as far behind as it began.
#[test]
fn a_follower_catches_a_walker_up_in_a_fast_world() {
    let (facts, entries, _) = walled_yard();
    let mut p = Paced::start((&facts, &entries), fast(), 2);
    p.walked(1, 36_000_000, -20_000_000);
    p.walked(0, 28_000_000, -20_000_000);
    let leader = p.w.body_of(p.souls[0]);
    let order =
        p.w.soul(p.souls[1], "souls:follow", Some(leader), BTreeMap::new());
    let from = p.w.tick;
    p.walked(0, 28_000_000 - FAR, -20_000_000);
    let (led, followed) = (p.way(0, from), p.way(1, from));
    p.done(order, "follows");
    let gaps: Vec<i64> = (led.iter())
        .filter_map(|(tick, l)| Some(apart(*l, *followed.get(tick)?)))
        .collect();
    let (first, last) = (gaps[0], &gaps[gaps.len() * 9 / 10..]);
    println!("{first} µm behind at first, {last:?} at last");
    assert!(first > 7_000_000, "{first}");
    assert!(last.iter().all(|g| *g < 3_000_000), "{last:?}");
    p.w.world.stop();
}

/// 28 m at the slowest walk a world may have take 40 s: the walk ends by arriving, never given up as stuck.
#[test]
fn the_slowest_walk_a_world_may_have_arrives() {
    let (facts, entries, _) = walled_yard();
    let mut p = Paced::start((&facts, &entries), paces([700, 1_100, 1_100]), 1);
    let took = p.walked(0, 36_000_000 - FAR, -20_000_000);
    assert!((780..=900).contains(&took), "{took} ticks");
    p.w.world.stop();
}
