//! #11183, #11169, served: a boat and a balloon that a creator puts down in a running world go as one does that was there
//! when the world was laid out. A Soul gets into the boat at the bank, rows it out and back and gets off; moved to
//! another water it is rowed there, taken back it is where it was before, on dry ground it goes nowhere and says why, and
//! all of it holds after a restart; one that an older build left without a course is given it by the next start. A
//! balloon stands for its boarding minute, flies its round with its rider and brings them back. Two who ride in one hand
//! the steering over (#12171).

use super::*;
use replica::schedule::course::Course;
use replica::schedule::{F_COURSE, F_STEER};

#[path = "far_numbers.rs"]
mod far_numbers;
#[path = "own_driven.rs"]
mod own;

/// The edges of two waters, least and most x and z, mm.
const POND: [i64; 4] = [8_000, 48_000, -125_000, -80_000];
const OTHER: [i64; 4] = [-60_000, -30_000, -125_000, -80_000];
/// Where the boat is put down, 3 m from the bank, and where it is rowed to; the same in the other water; and a place on
/// dry ground, mm.
const MOORED: [i64; 2] = [11_000, -100_000];
const OUT: [i64; 2] = [30_000, -100_000];
const THERE: [i64; 2] = [-33_000, -100_000];
const FAR: [i64; 2] = [-50_000, -100_000];
const DRY: [i64; 2] = [-12_000, -104_000];

struct Shore {
    w: Seeded,
    socket: PathBuf,
    author: (Id, Actor),
}

/// The test world with the two waters, and one Soul between them.
fn seeded(tag: &str) -> Shore {
    seeded_for(tag, 1)
}

/// [`seeded`], with `souls` Souls.
fn seeded_for(tag: &str, souls: u64) -> Shore {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for f in [
        "body/humanoid.json",
        "vehicles/rowing_boat.json",
        "rides/balloon.json",
        "places/pier.json",
    ] {
        let name = Path::new(f).file_name().unwrap();
        std::fs::copy(root.join(f), entries.join(name)).expect("a shipped entry");
    }
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let mut rows: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (id, [a, b, c, d]) in [("pond", POND), ("other", OTHER)] {
        rows.entry("places").or_default().push(format!(
            r#"{{"id":"{id}.water","of":"water","kind":"pond","name":"{id}","level":150,
                "polygon":[[{a},{c}],[{b},{c}],[{b},{d}],[{a},{d}]]}}"#
        ));
    }
    // A ground with no terrain ends where its things do.
    let hash = format!("{:064x}", 0x1116_9001);
    rows.entry("kinds").or_default().push(format!(
        r#"{{"ref":"core-post@1","hash":"{hash}","name":"core:post","form":"point"}}"#
    ));
    for (k, [x, z]) in [[-70_000, -135_000], [70_000, 45_000]].iter().enumerate() {
        rows.entry("things").or_default().push(format!(
            r#"{{"id":"end-{k}","def":"core-post@1","ref":"core-post@1","parent":null,"pose":[{x},0,{z},0],
                "scale_ppm":1000000,"name":"end-{k}","solids":[[0,0,300,300,0,0,1000,0,0]]}}"#
        ));
    }
    for (key, value) in top.iter_mut() {
        if let (Some(rows), json::Value::Arr(a)) = (rows.remove(key.as_str()), value) {
            a.extend(rows.iter().map(|r| json::parse(r).expect("a row")));
        }
    }
    assert!(rows.is_empty(), "the facts have no {:?}", rows.keys());
    let w = seed_entries(&d, &f.to_json(), souls, (0, -100), Some(&entries));
    let author = creator(0xc9);
    static_creator(&w, author.0);
    Shore {
        socket: d.join("s"),
        w,
        author,
    }
}

impl Shore {
    fn serve(&self) -> Served {
        let s = serve_clocked(&self.w, &self.socket);
        s.line("listening ", 120);
        pass(&self.w, Duration::from_millis(200));
        s
    }

    fn edit(&self, seq: u64, op: Op) {
        let got = member_bay::try_edit_from(&self.w, &self.socket, self.author, seq, &[op], true);
        assert_eq!(got.kind, 1, "{got:?}");
        pass(&self.w, Duration::from_millis(200));
    }

    fn spot(&self, [x, z]: [i64; 2]) -> Spot {
        Spot {
            slot: None,
            position: v3(x * 1_000, 0, z * 1_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: self.w.ground,
                height: 0,
            },
        }
    }

    /// The creator puts down a thing of the library's `kind`: its id.
    fn place(&self, seq: u64, kind: &str, at: [i64; 2]) -> Id {
        self.place_with(seq, kind, at, BTreeMap::new())
    }

    fn place_with(&self, seq: u64, kind: &str, at: [i64; 2], fields: BTreeMap<u64, Value>) -> Id {
        let is = |k: &str| replica::world_model::plain(k) == kind;
        let (_, rules) = served_copy(&self.w);
        let full = rules.kinds.keys().find(|k| is(k)).expect("pinned").clone();
        self.edit(
            seq,
            Op::Place {
                name: 1,
                kind: Name::new(&full).unwrap(),
                parent: Ref::Node(self.w.ground),
                at: self.spot(at),
                audience: Audience::Everyone,
                fields,
            },
        );
        self.of(kind).expect("it was put down")
    }

    /// The water that covers `at`.
    fn water_at(&self, [x, z]: [i64; 2]) -> Id {
        let (copy, _) = served_copy(&self.w);
        let (waters, _) = sim::courses::punts::waters_of(copy.tree(), self.w.ground).unwrap();
        let at = [x * 1_000, z * 1_000];
        let over = |w: &&sim::ground::Water| sim::ground::scene::within(&w.ring, at, 0);
        waters.iter().find(over).expect("a water").place
    }

    /// The thing of `kind` on the ground.
    fn of(&self, kind: &str) -> Option<Id> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let on = t.children(t.handle(self.w.ground)?)?;
        on.iter()
            .filter_map(|&h| t.node(h))
            .find_map(|n| (replica::world_model::plain(n.kind().as_str()) == kind).then(|| n.id()))
    }

    fn field(&self, thing: Id, f: u64) -> Option<Value> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        t.node(t.handle(thing)?)?.fields().get(&f).cloned()
    }

    fn course(&self, thing: Id) -> Option<Course> {
        self.field(thing, F_COURSE).as_ref().and_then(Course::read)
    }

    /// Where its course has `thing` now, mm.
    fn at(&self, thing: Id) -> [i64; 3] {
        let table = self.course(thing).expect("on a course").load().unwrap();
        let (at, _) = table.at(world_tick(&self.w) * TICK_US).expect("a place");
        [at.x, at.y, at.z].map(|v| v / 1_000)
    }

    /// Runs the world until `thing` is within a metre of `to` (true) or farther from it than that (false), 4 min at most.
    fn until(&self, thing: Id, to: [i64; 2], there: bool) {
        let from = world_tick(&self.w);
        loop {
            let [x, _, z] = self.at(thing);
            if ((x - to[0]).abs().max((z - to[1]).abs()) < 1_000) == there {
                return;
            }
            let waited = world_since(&self.w, from);
            assert!(
                waited < Duration::from_secs(240),
                "{to:?}, {there}: at {x}, {z}"
            );
            pass(&self.w, Duration::from_millis(500));
        }
    }

    /// `soul` gets into the boat, rows it to `to`, comes back to `home` and gets off.
    fn rows(&self, soul: &mut Hand, boat: Id, home: [i64; 2], to: [i64; 2]) {
        let got = soul.act("eden:ride", boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "into it: {got:?}");
        let got = steer(soul, boat, to);
        assert_eq!(got.kind, 1, "off it goes: {got:?}");
        self.until(boat, to, true);
        soul.send_to("eden:rise", None, BTreeMap::new());
        let got = socket_end(&mut soul.s);
        assert_eq!(got.reason, "boarding-frame-away", "{got:?}");
        assert!(got.detail.contains("next: send carrier:land"), "{got:?}");
        let got = soul.act("carrier:land", boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "back: {got:?}");
        self.until(boat, home, true);
        pass(&self.w, Duration::from_secs(3));
        self.gets_off(soul, boat);
    }

    /// `soul`, aboard `thing`, rises, and is on it no longer.
    fn gets_off(&self, soul: &mut Hand, thing: Id) {
        soul.send_to("eden:rise", None, BTreeMap::new());
        let got = socket_end(&mut soul.s);
        assert_eq!(got.kind, 1, "off it: {got:?}");
        pass(&self.w, Duration::from_millis(200));
        let body = body_of(&self.w, soul.soul);
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let aboard = t.children(t.handle(thing).unwrap()).unwrap();
        let there = |&h: &_| t.node(h).is_some_and(|n| n.id() == body);
        assert!(!aboard.iter().any(there), "still aboard");
    }
}

fn steer(soul: &mut Hand, boat: Id, to: [i64; 2]) -> Got {
    let to = Value::Array(to.map(|v| int(v * 1_000)).to_vec());
    soul.act("carrier:steer", boat, BTreeMap::from([(1, to)]))
}

#[test]
fn a_boat_put_down_in_a_running_world_is_rowed() {
    let y = seeded("placed-boat");
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.place(1, "eden:rowing_boat", MOORED);
    let [x, up, z] = y.at(boat);
    assert_eq!(
        [x, up, z],
        [MOORED[0], 150, MOORED[1]],
        "moored where it lies, on the water"
    );
    y.rows(&mut ada, boat, MOORED, OUT);

    // Moved to the other water, it is rowed there; the move taken back, here again.
    let node = Ref::Node(boat);
    let moved = |to| Op::Move {
        node,
        at: y.spot(to),
    };
    y.edit(30, moved(THERE));
    y.rows(&mut ada, boat, THERE, FAR);
    y.edit(60, moved(MOORED));
    y.rows(&mut ada, boat, MOORED, OUT);

    // On dry ground it goes nowhere, and says why.
    y.edit(90, moved(DRY));
    assert!(y.course(boat).is_none(), "on no course");
    assert!(
        y.field(boat, F_STEER)
            .as_ref()
            .and_then(sim::courses::punts::Steer::read)
            .is_none()
    );
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "one may sit in it all the same: {got:?}");
    let got = steer(&mut ada, boat, OUT);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "not-a-carrier"),
        "{got:?}"
    );
    assert!(got.detail.contains("does not float"), "{got:?}");
    y.gets_off(&mut ada, boat);

    // The creator takes that move back; the world is stopped and served again; and it is taken away and brought back.
    let got = member_bay::undo_from(&y.w, &y.socket, y.author, 120);
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&y.w, Duration::from_millis(200));
    drop((ada, server));
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 1_000;
    y.rows(&mut ada, boat, MOORED, OUT);
    y.edit(150, Op::Remove { node });
    assert!(y.of("eden:rowing_boat").is_none());
    let got = member_bay::undo_from(&y.w, &y.socket, y.author, 180);
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&y.w, Duration::from_millis(200));
    y.rows(&mut ada, boat, MOORED, OUT);

    // One that a build before this left on none, there and stopped, is given its own by the next start.
    drop((ada, server));
    plant(&y.w, &[boat], F_COURSE, Value::Map(BTreeMap::new()));
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    ada.sequence = 2_000;
    y.rows(&mut ada, boat, MOORED, OUT);
}

/// #11936: a steer that names no place is told the landings the boat can go to, nearest first, and the first is reached by
/// the act as it is told. Nothing over land is named, nor what another water has. With one landing that is the one; with
/// none it is said.
#[test]
fn i11936_a_steer_that_names_no_place_is_told_where_the_boat_can_go() {
    let y = seeded("steer-where");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.place(1, "eden:rowing_boat", MOORED);
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "into it: {got:?}");
    let asked = |ada: &mut Hand| {
        let got = ada.act("eden:steer", boat, BTreeMap::new());
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "steer-needs-a-point"),
            "{got:?}"
        );
        println!("steer with no place: {}", got.detail);
        got.detail
    };
    let shown = replica::world_model::show;
    let why = asked(&mut ada);
    assert!(
        why.contains("no landing and no shore but where it lies is open to it"),
        "{why}"
    );

    // Its middle by the far bank; one in the other water; one behind the near bank.
    let far = y.place(30, "eden:pier", [46_000, -90_000]);
    let piers = |y: &Shore, before: &[Id]| {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let on = t.children(t.handle(y.w.ground).unwrap()).unwrap();
        let pier = |n: &replica::tree::NodeRef<'_>| {
            replica::world_model::plain(n.kind().as_str()) == "eden:pier"
                && !before.contains(&n.id())
        };
        (on.iter().filter_map(|&h| t.node(h)).find(pier))
            .map(|n| n.id())
            .expect("the new pier")
    };
    let why = asked(&mut ada);
    let next = |to: Id| format!("; next: steer on {} with toward {}", shown(boat), shown(to));
    assert!(why.ends_with(&next(far)), "the one landing: {why}");
    assert_eq!(why.matches(" m away").count(), 1, "{why}");
    y.place(60, "eden:pier", [-45_000, -100_000]);
    let other = piers(&y, &[far]);
    y.place(90, "eden:pier", [30_000, -84_000]);
    let near = piers(&y, &[far, other]);
    let why = asked(&mut ada);
    assert!(
        why.ends_with(&next(near)),
        "the nearer landing first: {why}"
    );
    let place_in = |why: &str, id: Id| why.find(&shown(id));
    let place = |id: Id| place_in(&why, id);
    assert!(place(near) < place(far) && place(far).is_some(), "{why}");
    assert!(place(other).is_none(), "nothing in the other water: {why}");

    // As it is told: it goes, and comes to lie beside the pier.
    let arg = Value::Array(vec![Value::Bytes(b"toward".to_vec()), near.to_value()]);
    let toward = BTreeMap::from([(1, Value::Array(vec![arg]))]);
    let got = ada.act("eden:steer", boat, toward);
    assert_eq!(got.kind, 1, "the act as it is told: {got:?}");
    let from = world_tick(&y.w);
    let beside =
        |[x, _, z]: [i64; 3]| (x - 30_000).pow(2) + (z + 84_000).pow(2) <= 13_000_i64.pow(2);
    while !beside(y.at(boat)) {
        let at = y.at(boat);
        assert!(
            world_since(&y.w, from) < Duration::from_secs(120),
            "still at {at:?}"
        );
        pass(&y.w, Duration::from_millis(500));
    }
    pass(&y.w, Duration::from_secs(5));
    println!("the boat lies at {:?} mm", y.at(boat));
    // It lies at that pier now: a steer there would not move it, so the other is the one it is told.
    let why = asked(&mut ada);
    assert!(why.ends_with(&next(far)), "the other landing: {why}");
    assert!(place_in(&why, near).is_none(), "not where it lies: {why}");

    // A second landing, drawn round the far one's planks, leads to where that one does: one of the two is told.
    let corner = |[x, z]: [i64; 2]| Value::Array([x, z].map(int).to_vec());
    let round = [
        [36_000, -92_000],
        [56_000, -92_000],
        [56_000, -88_000],
        [36_000, -88_000],
    ];
    let drawn = Value::Array(round.map(corner).to_vec());
    let drawn = BTreeMap::from([(import_eden::F_OUTLINE, drawn)]);
    y.place_with(120, "eden:pier", [0, 0], drawn);
    let twin = piers(&y, &[far, other, near]);
    let why = asked(&mut ada);
    assert_eq!(why.matches(" m away").count(), 1, "one spot, once: {why}");
    let told = [far, twin].map(|id| place_in(&why, id).is_some());
    assert!(told[0] != told[1], "one of the two: {why}");
}

/// The pond is taken away while Ada is out on it: the boat goes nowhere at once, brings her back the way it came, and is on
/// no course when she has got off. The pond brought back, it is rowed again.
#[test]
fn a_boat_whose_water_goes_brings_its_rider_back_first() {
    let y = seeded("boat-water");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let boat = y.place(1, "eden:rowing_boat", MOORED);
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "into it: {got:?}");
    let got = steer(&mut ada, boat, OUT);
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
    y.until(boat, OUT, true);

    let node = Ref::Node(y.water_at(OUT));
    y.edit(30, Op::Remove { node });
    pass(&y.w, Duration::from_secs(2));
    let [x, _, z] = y.at(boat);
    let off = (x - OUT[0]).abs().max((z - OUT[1]).abs());
    assert!(off < 1_000, "still out there: at {x}, {z}");
    // Its hold over, it comes back by itself, a boat's length at a time.
    let (mut last, from) = (y.at(boat), world_tick(&y.w));
    while (last[0] - MOORED[0]).abs().max((last[2] - MOORED[1]).abs()) > 100 {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(300),
            "at {last:?}"
        );
        pass(&y.w, Duration::from_millis(500));
        let at = y.at(boat);
        let step = (at[0] - last[0]).abs().max((at[2] - last[2]).abs());
        assert!(step < 5_000, "from {last:?} to {at:?}");
        last = at;
    }
    pass(&y.w, Duration::from_secs(3));
    assert!(y.course(boat).is_some(), "while she sits in it");
    y.gets_off(&mut ada, boat);
    pass(&y.w, Duration::from_secs(1));
    assert!(y.course(boat).is_none(), "on no course");

    // She stands where the pond was; no edit puts water on somebody, so she goes ashore first.
    ada.walk_to(y.w.ground, y.spot(DRY).position);
    let got = socket_end(&mut ada.s);
    assert_eq!(got.kind, 1, "ashore: {got:?}");
    let got = member_bay::undo_from(&y.w, &y.socket, y.author, 60);
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&y.w, Duration::from_millis(200));
    y.rows(&mut ada, boat, MOORED, OUT);
}

#[test]
fn a_balloon_put_down_in_a_running_world_flies_with_its_rider() {
    let y = seeded("placed-balloon");
    let _server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let home = [0, -112_000];
    let balloon = y.place(1, "eden:balloon", home);
    assert_eq!(
        y.at(balloon),
        [home[0], 0, home[1]],
        "it waits for its riders"
    );
    let got = ada.act("eden:ride", balloon, BTreeMap::new());
    assert_eq!(got.kind, 1, "into its basket: {got:?}");
    y.until(balloon, home, false);
    pass(&y.w, Duration::from_secs(20));
    let [_, up, _] = y.at(balloon);
    assert!(up > 5_000, "aloft: {up} mm");
    y.until(balloon, home, true);
    // It comes down straight above its stop: 60 m at 6 m/s.
    let from = world_tick(&y.w);
    while y.at(balloon)[1] > 0 {
        assert!(world_since(&y.w, from) < Duration::from_secs(30));
        pass(&y.w, Duration::from_millis(500));
    }
    pass(&y.w, Duration::from_secs(1));
    y.gets_off(&mut ada, balloon);
}

/// The seconds a refusal says the order under way still takes.
fn seconds(detail: &str) -> u64 {
    let (_, rest) = detail.split_once("for another ").expect("for how long");
    let (n, _) = rest.split_once(" s;").expect("in seconds");
    n.parse().expect("a number")
}

impl Shore {
    /// `soul`'s steer, landing and stop of `thing` are refused while `rower`'s order is under way: who that is, what helps,
    /// and for how many seconds more.
    fn refused_while_under_way(&self, soul: &mut Hand, thing: Id, rower: Id) -> u64 {
        let point = Value::Array(OUT.map(|v| int(v * 1_000)).to_vec());
        let mut last = 0;
        for (verb, args) in [
            ("carrier:steer", BTreeMap::from([(1, point)])),
            ("carrier:stop", BTreeMap::new()),
            ("carrier:land", BTreeMap::new()),
        ] {
            let got = soul.act(verb, thing, args);
            assert_eq!(
                (got.kind, got.reason.as_str()),
                (2, "steered"),
                "{verb}: {got:?}"
            );
            let shown = replica::world_model::show;
            let who = format!("{} is steering {}", shown(rower), shown(thing));
            let helps = format!("next: ask them to send carrier:stop on {}", shown(thing));
            assert!(
                got.detail.starts_with(&who) && got.detail.contains(&helps),
                "{verb}: {got:?}"
            );
            last = seconds(&got.detail);
        }
        last
    }
}

/// #12171: two in one boat hand the oars over. While one's steer is under way the other's orders are refused, naming the
/// rower, what helps and a time that is true; once the boat only waits, and at once after a stop, the other steers or
/// lands and is the one who steers. It is so in a world started again while the boat waits, and a boat nobody lands comes
/// home by itself along the way both rowed it.
#[test]
fn i12171_the_oars_are_handed_over_once_nobody_rows() {
    const ON: [i64; 2] = [30_000, -112_000];
    let y = seeded_for("hand-over", 2);
    let server = y.serve();
    let hand = |k: usize, sequence: u64| {
        let mut h = Hand::new(&y.socket, &y.w, y.w.souls[k]);
        h.sequence = sequence;
        h
    };
    let (mut ada, mut bo) = (hand(0, 0), hand(1, 0));
    let boat = y.place(1, "eden:rowing_boat", MOORED);
    for (soul, form) in [(&mut ada, "eden:ride"), (&mut bo, "eden:board")] {
        let got = soul.act(form, boat, BTreeMap::new());
        assert_eq!(got.kind, 1, "{form}: {got:?}");
    }
    // (a Soul has its body from its first act on)
    let [a, b] = [0, 1].map(|k| body_of(&y.w, y.w.souls[k]));

    // Ada rows out: Bo waits as long as he is told, then the boat stands there and he rows on.
    let got = steer(&mut ada, boat, OUT);
    assert_eq!(got.kind, 1, "off it goes: {got:?}");
    let left = y.refused_while_under_way(&mut bo, boat, a);
    assert!(left > 10, "it has 19 m to go: {left} s");
    pass(&y.w, Duration::from_secs(left - 3));
    y.refused_while_under_way(&mut bo, boat, a);
    pass(&y.w, Duration::from_secs(4));
    let got = steer(&mut bo, boat, ON);
    assert_eq!(got.kind, 1, "Ada's steer has ended: {got:?}");

    // Now Bo is the one who steers, until he stops: from then on Ada may at once.
    pass(&y.w, Duration::from_secs(5));
    y.refused_while_under_way(&mut ada, boat, b);
    let got = bo.act("carrier:stop", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "Bo stops: {got:?}");
    let got = steer(&mut ada, boat, ON);
    assert_eq!(got.kind, 1, "Ada steers after his stop: {got:?}");
    y.until(boat, ON, true);
    pass(&y.w, Duration::from_secs(5));

    // Started again while the boat waits out there: Bo lands it, and Ada's orders wait for that. (On the test clock a
    // world goes on at the last tick it logged, and it logs nothing while the boat only glides: it may come there anew.)
    let before = world_tick(&y.w);
    drop((ada, bo, server));
    let _server = y.serve();
    println!("stopped at tick {before}, goes on at {}", world_tick(&y.w));
    y.until(boat, ON, true);
    pass(&y.w, Duration::from_secs(5));
    let (mut ada, mut bo) = (hand(0, 1_000), hand(1, 1_000));
    let got = bo.act("carrier:land", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "Bo lands it after the start: {got:?}");
    y.refused_while_under_way(&mut ada, boat, b);
    y.until(boat, MOORED, true);
    pass(&y.w, Duration::from_secs(5));

    // Out once more, a stop each, and nobody lands: home by itself, by where Ada stopped.
    let got = steer(&mut ada, boat, OUT);
    assert_eq!(got.kind, 1, "at its bank it only waits too: {got:?}");
    y.until(boat, OUT, true);
    pass(&y.w, Duration::from_secs(5));
    let got = steer(&mut bo, boat, ON);
    assert_eq!(got.kind, 1, "{got:?}");
    pass(&y.w, Duration::from_secs(10));
    let got = bo.act("carrier:stop", boat, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    y.until(boat, OUT, true);
    y.until(boat, MOORED, true);
    pass(&y.w, Duration::from_secs(5));
    y.gets_off(&mut ada, boat);
    y.gets_off(&mut bo, boat);
}

/// #12171, on a thing that flies: Ada holds the balloon aloft, Bo brings it down.
#[test]
fn i12171_a_balloon_one_stopped_is_landed_by_the_other() {
    let y = seeded_for("hand-over-aloft", 2);
    let _server = y.serve();
    let [mut ada, mut bo] = [0, 1].map(|k| Hand::new(&y.socket, &y.w, y.w.souls[k]));
    let home = [0, -112_000];
    let balloon = y.place(1, "eden:balloon", home);
    for (soul, form) in [(&mut bo, "eden:board"), (&mut ada, "eden:ride")] {
        let got = soul.act(form, balloon, BTreeMap::new());
        assert_eq!(got.kind, 1, "{form}: {got:?}");
    }
    let b = body_of(&y.w, y.w.souls[1]);
    y.until(balloon, home, false);
    pass(&y.w, Duration::from_secs(20));
    let got = ada.act("carrier:stop", balloon, BTreeMap::new());
    assert_eq!(got.kind, 1, "Ada holds it: {got:?}");
    pass(&y.w, Duration::from_secs(5));
    let got = bo.act("carrier:land", balloon, BTreeMap::new());
    assert_eq!(got.kind, 1, "Bo lands it: {got:?}");
    y.refused_while_under_way(&mut ada, balloon, b);
    let from = world_tick(&y.w);
    while y.at(balloon) != [home[0], 0, home[1]] {
        assert!(world_since(&y.w, from) < Duration::from_secs(240));
        pass(&y.w, Duration::from_millis(500));
    }
    pass(&y.w, Duration::from_secs(1));
    y.gets_off(&mut ada, balloon);
    y.gets_off(&mut bo, balloon);
}
