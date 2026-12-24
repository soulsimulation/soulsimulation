//! #10182, served: a thing that goes from stop to stop by itself with its riders. On N2's test world with the shipped
//! entries of a bus and of a stop, a way drawn round open ground and four stops beside it, two Souls who do not know each
//! other get on at different stops and get off at different ones; it waits for the one who is getting on; the world is
//! stopped and served again twice while it is between two stops, from its log and from a checkpoint, and both ride on;
//! a creator takes the stop away it goes to, and moves the way from under it, with a rider in it. And a Soul stands on
//! the way, and something is put down on it: it comes to stand before them, says for whom, and touches nobody.

use super::*;
use replica::effects::{Body, Change};
use replica::schedule::F_COURSE;
use replica::schedule::calls::{Calls, F_CALLS};
use replica::schedule::course::{Course, Table};
use sim::courses::driven::{Make, Swept, pose_of};
use sim::ground::scene::Solid;

#[path = "line_hauled.rs"]
mod hauled;

/// The way's edges, least and most x and z, mm: a rectangle with round corners on the ground south of everything of the
/// test world.
const EDGES: [i64; 4] = [-50_000, 50_000, -130_000, -70_000];
const CORNER: i64 = 12_000;
/// How far a stop stands from the way's middle, mm.
const ASIDE: i64 = 4_000;
/// The stops in the order the line comes to them: each one's name, where it stands, mm, and its turn, mdeg.
const STOPS: [(&str, [i64; 2], i64); 4] = [
    ("stop_1", [EDGES[1] + ASIDE, -100_000], 0),
    ("stop_2", [0, EDGES[2] - ASIDE], 90_000),
    ("stop_3", [EDGES[0] - ASIDE, -100_000], 180_000),
    ("stop_4", [0, EDGES[3] + ASIDE], -90_000),
];
const ALL: [&str; 4] = ["stop_1", "stop_2", "stop_3", "stop_4"];

/// Half the thing's width and half its length, µm; and something that lies in the middle of its round until a creator puts
/// it on its way.
const HALF: [i64; 2] = [1_280_000, 5_065_000];
const BOX: [i64; 2] = [0, -100_000];

/// The way's points, once round from before the first stop, with every stop on the side its riders step off to.
fn way() -> String {
    let [x0, x1, z0, z1] = EDGES;
    let mut out = vec![[x1, -90_000]];
    // Each corner's middle, and the angle it begins at, from +x towards +z.
    for (x, z, from) in [
        (x1 - CORNER, z0 + CORNER, 360),
        (x0 + CORNER, z0 + CORNER, 270),
        (x0 + CORNER, z1 - CORNER, 180),
        (x1 - CORNER, z1 - CORNER, 90),
    ] {
        for k in 0..=6 {
            let a = f64::from(from - 15 * k).to_radians();
            let r = CORNER as f64;
            let by = [r * a.cos(), r * a.sin()].map(|v| v.round() as i64);
            out.push([x + by[0], z + by[1]]);
        }
    }
    out.push(out[0]);
    let points: Vec<String> = out.iter().map(|[x, z]| format!("[{x},{z}]")).collect();
    format!("[{}]", points.join(","))
}

struct Line {
    w: Seeded,
    socket: PathBuf,
    author: (Id, Actor),
    ids: BTreeMap<String, Id>,
    bus: Id,
}

/// The test world with the line, `stops` of its stops standing, and two Souls by the first stop.
fn seeded(tag: &str, stops: &[&str]) -> Line {
    let mut things = vec![
        format!(
            r#"{{"id":"way","def":"core-road@1","ref":"core-road@1","parent":null,"pose":[0,0,0,0],"scale_ppm":1000000,"name":"way","shape":{{"path":{},"width":7000}}}}"#,
            way()
        ),
        format!(
            r#"{{"id":"bus","def":"core-bus@1","ref":"core-bus@1","parent":null,"pose":[{},0,-84000,180000],"scale_ppm":1000000,"name":"bus","solids":[[0,0,1280,5065,0,0,3050,0,0]]}}"#,
            EDGES[1]
        ),
    ];
    things.push(format!(
        r#"{{"id":"box","def":"core-plinth@1","ref":"core-plinth@1","parent":null,"pose":[{},0,{},0],"scale_ppm":1000000,"name":"box","solids":[[0,0,600,600,0,0,1000,0,0]]}}"#,
        BOX[0], BOX[1]
    ));
    for (id, [x, z], yaw) in STOPS.iter().filter(|s| stops.contains(&s.0)) {
        things.push(format!(
            r#"{{"id":"{id}","def":"core-tram-stop@1","ref":"core-tram-stop@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[[880,0,20,1400,0,0,2500,0,0]]}}"#
        ));
    }
    let kinds = [
        ("road", "path"),
        ("bus", "point"),
        ("tram-stop", "point"),
        ("plinth", "point"),
    ];
    let ids = stops.iter().copied().chain(["way", "bus", "box"]);
    let ids: Vec<&str> = ids.collect();
    let entries = ["vehicles/bus.json", "vehicles/tram_stop.json"];
    made(tag, &entries, &kinds, &things, &ids, "bus", (56, -96))
}

/// The test world with `things` of `kinds` and the shipped `entries`, two Souls near `souls` (m), and what has the names
/// `ids` in it; `first` is the line's.
fn made(
    tag: &str,
    shipped: &[&str],
    kinds: &[(&str, &str)],
    things: &[String],
    ids: &[&str],
    first: &str,
    souls: (i64, i64),
) -> Line {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for f in ["body/humanoid.json"].iter().chain(shipped) {
        let name = Path::new(f).file_name().unwrap();
        std::fs::copy(root.join(f), entries.join(name)).expect("a shipped entry");
    }
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let kinds = kinds.iter().zip(0x1018_2000_u64..).map(|((k, form), n)| {
        let row = format!(
            r#"{{"ref":"core-{k}@1","hash":"{n:064x}","name":"core:{}","form":"{form}"}}"#,
            k.replace('-', "_")
        );
        json::parse(&row).expect("a kind")
    });
    let kinds: Vec<json::Value> = kinds.collect();
    let things: Vec<json::Value> = things
        .iter()
        .map(|t| json::parse(t).expect("a thing"))
        .collect();
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", json::Value::Arr(a)) => a.extend(kinds.clone()),
            ("things", json::Value::Arr(a)) => a.extend(things.clone()),
            _ => {}
        }
    }
    let text = f.to_json();
    let nodes = import_eden::load(&text).expect("the facts load").nodes;
    let ids: BTreeMap<String, Id> = (ids.iter()).map(|&k| (k.to_owned(), nodes[k])).collect();
    let w = seed_entries(&d, &text, 2, souls, Some(&entries));
    let author = creator(0xc9);
    static_creator(&w, author.0);
    let bus = ids[first];
    Line {
        socket: d.join("s"),
        w,
        author,
        ids,
        bus,
    }
}

impl Line {
    /// Serves the world on the test clock, `args` more; what it said of its start.
    fn serve(&self, args: &[&str]) -> (Served, String) {
        // Each map the walkers get of it is held against the one a start builds from the world as it is then.
        let envs = [("WORLDD_TEST_CLOCK", "1"), ("WORLDD_TEST_MAP", "1")];
        let s = serve_args(&self.w, &self.socket, None, args, &envs);
        CLOCKED.lock().unwrap().insert(self.socket.clone());
        let clock = TestClock {
            path: self.socket.with_extension("clock"),
            s: None,
            tick: 0,
            sent: 0,
            answered: Default::default(),
        };
        let clock = Arc::new(std::sync::Mutex::new(clock));
        CLOCKS.lock().unwrap().insert(self.w.dir.clone(), clock);
        let start = s.line("restart: ", 120);
        s.line("listening ", 120);
        pass(&self.w, Duration::from_millis(50));
        (s, start)
    }

    fn now(&self) -> i64 {
        world_tick(&self.w) * TICK_US
    }

    fn field(&self, f: u64) -> Option<Value> {
        self.field_of(self.bus, f)
    }

    fn field_of(&self, thing: Id, f: u64) -> Option<Value> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        t.node(t.handle(thing)?)?.fields().get(&f).cloned()
    }

    /// What the line says of itself.
    fn says(&self) -> Calls {
        let said = self.field(F_CALLS);
        said.as_ref().and_then(Calls::read).unwrap_or_default()
    }

    fn course(&self) -> Option<Course> {
        self.field(F_COURSE).as_ref().and_then(Course::read)
    }

    fn table(&self) -> Table {
        self.course().expect("a course").load().expect("it loads")
    }

    /// The stop the line says it comes to next.
    fn next(&self, said: &Calls) -> Option<&str> {
        let stop = said.calls[said.next?].stop;
        let name = self.ids.iter().find(|(_, id)| **id == stop)?.0;
        Some(name.as_str())
    }

    /// Runs the world until what the line says of itself is `so`, looked at every half second.
    fn until(&self, what: &str, so: impl Fn(&Calls) -> bool) -> Calls {
        let from = self.now();
        loop {
            let said = self.says();
            if so(&said) {
                return said;
            }
            assert!(self.now() - from < 250 * M, "{what}: {said:?}");
            pass(&self.w, Duration::from_millis(500));
        }
    }

    /// Runs the world until the line stands at the stop `name`, just come there.
    fn at(&self, name: &str) -> Calls {
        let stop = self.ids[name];
        let here = |c: &Calls| c.at.is_some_and(|k| c.calls[k].stop == stop);
        // One it stands at already may be about to leave.
        if here(&self.says()) {
            self.until("it leaves", |c| !here(c));
        }
        self.until(name, here)
    }

    /// Runs the world until the line is between two stops, `ms` after it left.
    fn between(&self, ms: u64) -> Calls {
        self.until("it leaves", |c| c.at.is_none() && c.next.is_some());
        pass(&self.w, Duration::from_millis(ms.max(50)));
        self.says()
    }

    /// Every row the log has of `body`: what it is in, its slot there and its place in it.
    fn rows(&self, body: Id) -> Vec<(Id, Option<u64>, Vec3)> {
        let mut out = Vec::new();
        for p in logged_all(&self.w) {
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if b == body {
                        out.push((pose.frame.node, pose.frame.slot, pose.position));
                    }
                }
            }
        }
        out
    }

    /// What `body` is in and its place there, as the log's last row of it has it.
    fn seat(&self, body: Id) -> (Id, Option<u64>, Vec3) {
        *self.rows(body).last().expect("a body row")
    }

    /// How far `body` stands on the ground from the stop `name`, mm, once it has stepped down from its seat.
    fn off_stop(&self, body: Id, name: &str) -> i64 {
        // Its first row on the ground is where its step off begins, in the seat.
        pass(&self.w, Duration::from_secs(3));
        let (on, slot, p) = self.seat(body);
        assert_eq!((on, slot), (self.w.ground, None), "on the ground by {name}");
        let [x, z] = STOPS.iter().find(|s| s.0 == name).expect("a stop").1;
        let [dx, dz] = [p.x / 1000 - x, p.z / 1000 - z];
        (dx * dx + dz * dz).isqrt()
    }

    /// The entries since part `from` of the log that change something of the line's thing, each as its changes.
    fn entries(&self, from: usize) -> Vec<Vec<Change>> {
        let mut out = Vec::new();
        for p in &logged_all(&self.w)[from..] {
            for e in &p.effects {
                let Body::Changes(cs) = &e.body else { continue };
                let of = cs.iter().map(|c| c.change.clone()).filter(|c| match c {
                    Change::Set { node, .. } | Change::Reparent { node, .. } => *node == self.bus,
                    _ => false,
                });
                let of: Vec<Change> = of.collect();
                if !of.is_empty() {
                    out.push(of);
                }
            }
        }
        out
    }

    /// Everything the line has said of itself, in order.
    fn said(&self) -> Vec<Calls> {
        let changes = self.entries(0).into_iter().flatten();
        changes
            .filter_map(|c| match c {
                Change::Set { field, to, .. } if field == F_CALLS => Calls::read(&to),
                _ => None,
            })
            .collect()
    }

    /// How near the thing came to `body` while that was on the ground, µm, at every tick the log has of the two.
    fn nearest(&self, body: Id) -> i64 {
        self.near_of(self.bus, HALF, body)
    }

    /// The same of `thing`, that is on a course of its own and `half` its width and length, µm.
    fn near_of(&self, thing: Id, [x, z]: [i64; 2], body: Id) -> i64 {
        let size = Solid {
            ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
            y0: 0,
            y1: 0,
            loose: false,
            lying: false,
        };
        let make = Make::new(&[size], Vec::new(), None, 8 * M).expect("its size");
        let (mut table, mut on, mut last) = (None::<Table>, None::<[i64; 2]>, 0);
        let mut near = i64::MAX;
        for p in logged_all(&self.w) {
            let Some(Value::Uint(tick)) = p.rest.get(&answers::TICK) else {
                continue;
            };
            let t = *tick as i64 * TICK_US;
            // As both were until this tick, and as they are at it.
            let mut look = |table: &Option<Table>,
                            on: Option<[i64; 2]>,
                            times: std::ops::RangeInclusive<i64>| {
                let (Some(table), Some(q)) = (table, on) else {
                    return;
                };
                for t in times.step_by(TICK_US as usize) {
                    let Ok((phase, _)) = table.phase(t) else {
                        continue;
                    };
                    let here = Swept::standing(&make, pose_of(table, 0, phase));
                    near = near.min(here.nearer(q, near).unwrap_or(near));
                }
            };
            look(&table, on, last..=t - TICK_US);
            for e in &p.effects {
                let Body::Changes(cs) = &e.body else { continue };
                for c in cs {
                    if let Change::Set {
                        node, field, to, ..
                    } = &c.change
                        && (*node, *field) == (thing, F_COURSE)
                    {
                        table = Course::read(to).map(|c| c.load().expect("it loads"));
                    }
                }
            }
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if b == body {
                        let ground = pose.frame.node == self.w.ground && pose.frame.slot.is_none();
                        on = ground.then_some([pose.position.x, pose.position.z]);
                    }
                }
            }
            look(&table, on, t..=t);
            last = t;
        }
        near
    }

    /// The creator's edit `op`, its first number `seq`.
    fn edit(&self, seq: u64, op: Op) {
        member_bay::edit_from(&self.w, &self.socket, self.author, seq, &[op], true);
    }
}

/// What was said of the walkers' maps cut since it was asked last: none of them other than a start's, once no other
/// thing is owed its own.
fn maps(server: &Served) -> usize {
    let said = server.lines.try_iter();
    let maps: Vec<String> = said.filter(|l| l.contains("test-map ")).collect();
    let same = |l: &String| l.contains("differ=0 ") || !l.ends_with(" others=0");
    assert!(maps.iter().all(same), "a start's map: {maps:#?}");
    let last = maps.last().is_none_or(|l| l.ends_with(" others=0"));
    assert!(last, "the last of them is whole: {maps:#?}");
    maps.len()
}

/// `soul`'s intent with no target.
fn alone(soul: &mut Hand, verb: &str) -> Got {
    soul.send_to(verb, None, BTreeMap::new());
    socket_end(&mut soul.s)
}

/// `soul` walks to (x, z), mm, and its body.
fn goes(l: &Line, soul: &mut Hand, [x, z]: [i64; 2]) -> Id {
    soul.walk_to(l.w.ground, v3(x * 1000, 0, z * 1000));
    let got = socket_end(&mut soul.s);
    let body = body_of(&l.w, soul.soul);
    let (at, says) = (l.seat(body), l.says());
    assert_eq!(
        got.kind, 1,
        "the walk to ({x}, {z}) ended at {at:?}, the line saying {says:?}: {got:?}"
    );
    body
}

/// `soul` gets on, and its seat.
fn boards(l: &Line, soul: &mut Hand, body: Id) -> u64 {
    boards_on(l, l.bus, soul, body)
}

fn boards_on(l: &Line, thing: Id, soul: &mut Hand, body: Id) -> u64 {
    let got = soul.act("eden:board", thing, BTreeMap::new());
    assert_eq!(got.kind, 1, "aboard: {got:?}");
    let (on, slot, _) = l.seat(body);
    assert_eq!(on, thing, "aboard");
    slot.expect("in a seat")
}

/// Two Souls get on at different stops and off at different ones, over two restarts, and it waits for who gets on.
#[test]
fn i10182_two_strangers_ride_and_get_off_at_different_stops() {
    let l = seeded("line-ride", &ALL);
    let (server, _) = l.serve(&[]);
    // It is laid from what stands there: its four stops in the order it comes to them, the first one next.
    let said = l.until("it is laid", |c| !c.calls.is_empty());
    let named: Vec<Id> = said.calls.iter().map(|c| c.stop).collect();
    assert_eq!(named, ALL.map(|s| l.ids[s]));
    assert_eq!((said.at, said.next, &said.fault), (None, Some(0), &None));
    println!("#10182 a lap takes {} s", l.table().period / M);

    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    // Bea's way leads over the ground it comes to stand on at the first stop: she goes round it.
    let b = goes(&l, &mut bea, [6_000, EDGES[2] - 6_000]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);

    // Ada gets on at the first stop. Between two stops nobody gets off.
    l.at("stop_1");
    let ada_in = boards(&l, &mut ada, a);
    l.between(3_000);
    let rose = alone(&mut ada, "eden:rise");
    println!(
        "#10182 a rise between two stops: {} {}",
        rose.reason, rose.detail
    );
    assert_eq!(
        (rose.kind, rose.reason.as_str()),
        (2, "boarding-frame-away")
    );

    // The walkers' ground had it while it stood there, and has the ground it left again.
    let cut = maps(&server);
    let health = std::fs::read_to_string(l.w.dir.join("health.json")).unwrap_or_default();
    let gauge = health.split_once("\"owed_maps\":").map_or("", |(_, o)| o);
    println!(
        "#10182 {cut} maps of where it began, stood and left, as the health file has it: {:?}",
        gauge.split('}').next()
    );
    assert!(cut >= 3, "{cut} maps");

    // Bea, some seconds' walk away, asks at the second stop with three seconds left, and is let in: it leaves later
    // than its time.
    l.at("stop_2");
    let left = || {
        let stopped = l.table().stopped(l.now()).ok().flatten();
        stopped.map_or(0, |s| s.left)
    };
    let leaves = l.now() + left();
    while left() > 3 * M {
        pass(&l.w, Duration::from_millis(100));
    }
    let bea_in = boards(&l, &mut bea, b);
    assert_ne!(ada_in, bea_in, "each in a seat of its own");
    let waited = l
        .said()
        .iter()
        .any(|c| c.waits.is_some_and(|(who, _)| who == Some(b)));
    assert!(waited, "it says that it waits for Bea");
    l.between(0);
    println!("#10182 it left {} ms late", (l.now() - leaves) / 1000);
    assert!(l.now() > leaves, "it left after its time");

    // Half way to the third stop the world is stopped and served again, from its log.
    pass(&l.w, Duration::from_secs(4));
    let every = ["--checkpoint-every", "4096"];
    let under_way = |server: Served, souls: [&Hand; 2]| {
        let (course, said) = (l.course(), l.says());
        assert!(said.at.is_none(), "between two stops");
        drop(server);
        let (server, start) = l.serve(&every);
        println!("#10182 served again: {start}");
        assert_eq!(
            (l.course(), l.says()),
            (course, said),
            "it goes on as it was"
        );
        let souls = souls.map(|s| {
            let mut again = Hand::new(&l.socket, &l.w, s.soul);
            again.sequence = s.sequence;
            again
        });
        (server, start, souls)
    };
    let (server, _, [mut ada, bea]) = under_way(server, [&ada, &bea]);
    for (body, slot) in [(a, ada_in), (b, bea_in)] {
        let (on, s, _) = l.seat(body);
        assert_eq!(
            (on, s),
            (l.bus, Some(slot)),
            "in its seat after the restart"
        );
    }
    // Ada gets off at the third; Bea stays.
    l.at("stop_3");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "Ada gets off: {rose:?}");
    let far = l.off_stop(a, "stop_3");
    println!("#10182 Ada stands {far} mm from the third stop");
    assert!(far < 4_000, "by the stop");
    // Between the third and the fourth, served again from a checkpoint.
    l.between(3_000);
    let (_server, start, [_ada, mut bea]) = under_way(server, [&ada, &bea]);
    assert!(start.contains("Some"), "from a checkpoint: {start}");
    l.at("stop_4");
    let rose = alone(&mut bea, "eden:rise");
    assert_eq!(rose.kind, 1, "Bea gets off: {rose:?}");
    let far = l.off_stop(b, "stop_4");
    println!("#10182 Bea stands {far} mm from the fourth stop");
    assert!(far < 4_000, "by the stop");

    // From getting on to getting off neither was ever out of its seat.
    for (body, slot, who) in [(a, ada_in, "Ada"), (b, bea_in, "Bea")] {
        let rows = l.rows(body);
        let aboard = |r: &(Id, Option<u64>, Vec3)| r.0 == l.bus;
        let first = rows.iter().position(aboard).expect("aboard");
        let last = rows.iter().rposition(aboard).expect("aboard");
        for r in &rows[first..=last] {
            assert_eq!((r.0, r.1), (l.bus, Some(slot)), "{who} in one seat");
        }
    }

    // A lap with nobody in it: one entry as it comes to each stop and one as it leaves.
    l.between(0);
    let from = logged_all(&l.w).len();
    l.at("stop_4");
    l.between(0);
    let wrote = l.entries(from);
    println!(
        "#10182 a lap with nobody in it: {} entries, {} bytes a course",
        wrote.len(),
        encode(&l.field(F_COURSE).expect("a course")).unwrap().len()
    );
    assert_eq!(wrote.len(), 8, "two for each of its four stops: {wrote:#?}");
    let faults: Vec<Calls> = l.said().into_iter().filter(|c| c.fault.is_some()).collect();
    assert_eq!(faults, Vec::<Calls>::new());
}

/// A creator takes the stop away the line goes to, with a rider in it: it goes on to the next one that stands. Then
/// another goes, and one is left: it comes to stand, says why, and she gets off there.
#[test]
fn i10182_a_stop_taken_away_under_a_line_locks_nobody_in() {
    let l = seeded("line-stop", &["stop_1", "stop_2", "stop_3"]);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let remove = |seq: u64, name: &str| {
        let node = Ref::Node(l.ids[name]);
        l.edit(seq, Op::Remove { node });
    };
    l.at("stop_1");
    let seat = boards(&l, &mut ada, a);
    let said = l.between(4_000);
    assert_eq!(l.next(&said), Some("stop_2"));
    remove(1, "stop_2");
    let said = l.until("it is laid again", |c| c.calls.len() == 2);
    assert_eq!(l.next(&said), Some("stop_3"), "the next one that stands");
    assert_eq!(l.seat(a).0, l.bus, "she rides on");
    l.at("stop_3");
    assert_eq!((l.seat(a).0, l.seat(a).1), (l.bus, Some(seat)));
    let said = l.between(4_000);
    assert_eq!(l.next(&said), Some("stop_1"));
    remove(30, "stop_1");
    let said = l.until("it says why it stands", |c| c.fault.is_some());
    println!("#10182 one stop left: {:?}", said.fault);
    assert_eq!(said.fault.unwrap().0.as_str(), "line-few-stops");
    assert_eq!(l.seat(a).0, l.bus, "still in her seat");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
    assert_eq!(l.seat(a).0, l.w.ground);
}

/// A creator moves the way from under the line with a rider in it: it comes to stand on the way it had, is never moved
/// with her to the new one, says why; when she has got off it is drawn onto its way and goes.
#[test]
fn i10182_a_way_moved_from_under_a_line_moves_no_rider() {
    let l = seeded("line-way", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let moved = |seq: u64, dx: i64| {
        let at = Spot {
            slot: None,
            position: v3(dx, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: l.w.ground,
                height: 0,
            },
        };
        let node = Ref::Node(l.ids["way"]);
        l.edit(seq, Op::Move { node, at });
    };
    let stands = |why: &str| {
        let said = l.until("it says why it stands", |c| c.fault.is_some());
        println!("#10182 the way moved: {:?}", said.fault);
        assert_eq!(said.fault.unwrap().0.as_str(), why);
    };
    l.at("stop_1");
    boards(&l, &mut ada, a);
    l.between(3_000);
    moved(1, -M);
    stands("line-off-its-way");
    let stood = where_is(&l.w, l.bus);
    pass(&l.w, Duration::from_secs(5));
    assert_eq!(where_is(&l.w, l.bus), stood, "it stands with her in it");
    assert_eq!(l.seat(a).0, l.bus);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
    l.until("it goes on its new way", |c| c.next.is_some());
    // And from under it, too far for it to be on any way.
    l.between(3_000);
    moved(30, -30 * M);
    stands("line-no-way");
    moved(60, -M);
    l.until("it goes again", |c| c.next.is_some());
}

/// A Soul stands on the way with somebody in the thing that comes: it brakes, stands before her, says for whom and until
/// when, is put down there so its rider gets off, and is served again so; when she has gone it goes on, later by what it
/// waited. The same for something a creator puts on the way. Nobody is touched or moved.
#[test]
fn i10182_what_is_on_the_way_is_never_run_over_and_locks_nobody_in() {
    let l = seeded("line-held", &ALL);
    let (server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    // Across the way the line goes, and onto its middle between the first stop and the second.
    let b = goes(&l, &mut bea, [20_000, EDGES[2]]);
    let stood = l.seat(b);
    let holds = |who: Id, down: bool| {
        move |c: &Calls| {
            c.waits
                .is_some_and(|(w, until)| w == Some(who) && c.at.is_none() && until.is_none() == down)
        }
    };
    l.until("it waits for her", holds(b, false));
    let clock = l.course().and_then(|c| c.going.clock).expect("it brakes");
    assert_eq!(clock.to, 0);
    let stands = clock.since + clock.over;
    println!("#10182 it brakes for {} ms", clock.over / 1_000);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(
        rose.reason, "boarding-frame-away",
        "not before it is put down: {rose:?}"
    );
    let said = l.until("it is put down there", holds(b, true));
    println!(
        "#10182 put down {} ms after it stood",
        (l.now() - stands) / 1_000
    );
    assert!(l.now() - stands < 22 * M, "as long as a stop lasts");
    // Nobody gets on there, and somebody gets off; after a restart too.
    let got = bea.act("eden:board", l.bus, BTreeMap::new());
    assert_eq!(
        got.reason, "boarding-frame-away",
        "nobody gets on there: {got:?}"
    );
    println!("#10182 {}", got.detail);
    drop(server);
    let (server, _) = l.serve(&[]);
    assert_eq!(l.says(), said, "it goes on as it was");
    // One that not everybody may be told of is not named to them, nor after one more start.
    drop(server);
    let private = replica::who_may::F_ACCESS;
    plant(&l.w, &[b], private, Value::Uint(2));
    let (server, _) = l.serve(&[]);
    let untold = |c: &Calls| c.waits == Some((None, None));
    l.until("it waits for somebody", untold);
    drop(server);
    let (_server, _) = l.serve(&[]);
    assert!(untold(&l.says()), "it goes on as it was");
    let itself = |c: &Calls| c.waits.is_some_and(|(who, _)| who == Some(l.bus));
    assert!(!l.said().iter().any(itself), "it waits for another");
    let [mut ada, mut bea] = [&ada, &bea].map(|s| {
        let mut again = Hand::new(&l.socket, &l.w, s.soul);
        again.sequence = s.sequence;
        again
    });
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off there: {rose:?}");
    assert_eq!(l.seat(a).0, l.w.ground);
    assert_eq!(l.seat(b), stood, "nobody moved her");
    let near = l.nearest(b);
    println!("#10182 it stands {near} um from her");
    assert!(
        (280_000..3 * M).contains(&near),
        "before her, not against her"
    );

    // She goes; it goes on.
    goes(&l, &mut bea, [20_000, EDGES[2] - 8_000]);
    l.until("it goes on", |c| c.waits.is_none());
    l.at("stop_2");
    // Something is put down between the second stop and the third.
    let put = |seq: u64, [x, z]: [i64; 2]| {
        let at = Spot {
            slot: None,
            position: v3(x * 1_000, 0, z * 1_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: l.w.ground,
                height: 0,
            },
        };
        let node = Ref::Node(l.ids["box"]);
        l.edit(seq, Op::Move { node, at });
    };
    put(1, [-30_000, EDGES[2]]);
    let what = l.ids["box"];
    l.until("it waits for that", holds(what, false));
    l.until("it is put down there", holds(what, true));
    let (at, _) = l.table().at(l.now()).expect("where it stands");
    let gap = (at.x + 30 * M).abs() - HALF[1] - 600_000;
    println!("#10182 it stands {gap} um from what was put down");
    assert!((0..3 * M).contains(&gap), "before it, not in it");
    put(30, BOX);
    l.until("it goes on", |c| c.waits.is_none());
    l.at("stop_3");
    for (who, body) in [("Ada", a), ("Bea", b)] {
        let near = l.nearest(body);
        println!("#10182 nearest to {who}: {near} um");
    }
    assert!(l.nearest(b) >= 280_000, "it touched her");
}
