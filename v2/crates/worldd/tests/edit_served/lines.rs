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
use std::collections::BTreeSet;

#[path = "line_hauled.rs"]
mod hauled;
#[path = "many_away.rs"]
mod many_away;
#[path = "line_turned.rs"]
mod turned_round;
#[path = "line_turned_riders.rs"]
mod turned_with_riders;
#[path = "line_undo.rs"]
mod undone;
#[path = "line_driven.rs"]
mod wheel;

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

/// The points of the way with the edges `edges`, once round from before its first stop, with every stop on the side its
/// riders step off to.
fn way(edges: [i64; 4]) -> String {
    let [x0, x1, z0, z1] = edges;
    let mut out = vec![[x1, z1 - 20_000]];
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

/// A drawn way of these points, a thing that goes along one and a stop beside one, as the test world's facts have them.
fn road(id: &str, points: &str) -> String {
    format!(
        r#"{{"id":"{id}","def":"core-road@1","ref":"core-road@1","parent":null,"pose":[0,0,0,0],"scale_ppm":1000000,"name":"{id}","shape":{{"path":{points},"width":7000}}}}"#
    )
}

fn thing(id: &str, [x, z]: [i64; 2], yaw: i64) -> String {
    format!(
        r#"{{"id":"{id}","def":"core-open-bus@1","ref":"core-open-bus@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[[0,0,1280,5065,0,0,3050,0,0]]}}"#
    )
}

fn stop(id: &str, [x, z]: [i64; 2], yaw: i64) -> String {
    format!(
        r#"{{"id":"{id}","def":"core-tram-stop@1","ref":"core-tram-stop@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[[880,0,20,1400,0,0,2500,0,0]]}}"#
    )
}

/// The test world with the line, `stops` of its stops standing, and two Souls by the first stop.
fn seeded(tag: &str, stops: &[&str]) -> Line {
    seeded_with(tag, stops, &[])
}

/// [`seeded`], with `more` things, each with its id.
fn seeded_with(tag: &str, stops: &[&str], more: &[(&str, String)]) -> Line {
    seeded_among(tag, stops, more, 0)
}

/// [`seeded_with`], among `small` small things in the town.
fn seeded_among(tag: &str, stops: &[&str], more: &[(&str, String)], small: usize) -> Line {
    seeded_as(tag, stops, more, (small, &by_itself(), 2))
}

/// The entry of the bus as release 0.200 had it: nobody drives it, it goes by itself.
fn by_itself() -> String {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/edit_served/bus_by_itself.json");
    own.to_str().expect("a path").to_owned()
}

/// The shipped entry of the bus.
const BUS: &str = "vehicles/open_bus.json";

/// [`seeded_among`] with this entry of the bus and so many Souls.
fn seeded_as(
    tag: &str,
    stops: &[&str],
    more: &[(&str, String)],
    (small, bus, souls): (usize, &str, u64),
) -> Line {
    let mut things = vec![
        road("way", &way(EDGES)),
        thing("bus", [EDGES[1], -84_000], 180_000),
    ];
    things.push(format!(
        r#"{{"id":"box","def":"core-plinth@1","ref":"core-plinth@1","parent":null,"pose":[{},0,{},0],"scale_ppm":1000000,"name":"box","solids":[[0,0,600,600,0,0,1000,0,0]]}}"#,
        BOX[0], BOX[1]
    ));
    for (id, at, yaw) in STOPS.iter().filter(|s| stops.contains(&s.0)) {
        things.push(stop(id, *at, *yaw));
    }
    things.extend(more.iter().map(|(_, facts)| facts.clone()));
    let kinds = [
        ("road", "path"),
        ("open-bus", "point"),
        ("tram-stop", "point"),
        ("plinth", "point"),
        ("sleeping-mat", "point"),
        ("round-carpet", "point"),
        ("bicycle", "point"),
    ];
    let ids = stops.iter().copied().chain(["way", "bus", "box"]);
    let ids: Vec<&str> = ids.chain(more.iter().map(|(k, _)| *k)).collect();
    let entries = [
        bus,
        "vehicles/tram_stop.json",
        "rest/sleeping_mat.json",
        "floors/round_carpet.json",
        "vehicles/bicycle.json",
    ];
    made(
        tag,
        &entries,
        &kinds,
        &things,
        &ids,
        "bus",
        ((56, -96), souls, small),
    )
}

/// The test world with `small` small things, `things` of `kinds` and the shipped `entries`, `souls` Souls near `near` (m),
/// and what has the names `ids` in it; `first` is the line's.
fn made(
    tag: &str,
    shipped: &[&str],
    kinds: &[(&str, &str)],
    things: &[String],
    ids: &[&str],
    first: &str,
    (near, souls, small): ((i64, i64), u64, usize),
) -> Line {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for f in ["body/humanoid.json"].iter().chain(shipped) {
        let name = Path::new(f).file_name().unwrap();
        std::fs::copy(root.join(f), entries.join(name)).expect("a shipped entry");
    }
    let town = testworld::generate(1, small).expect("the test world");
    let mut f = json::parse(&town.text).unwrap();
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
    let w = seed_entries(&d, &text, souls, near, Some(&entries));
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
        self.serve_in(
            args,
            &[("WORLDD_TEST_CLOCK", "1"), ("WORLDD_TEST_MAP", "1")],
        )
    }

    /// [`Line::serve`] in the environment `envs`, the test clock's among it.
    fn serve_in(&self, args: &[&str], envs: &[(&str, &str)]) -> (Served, String) {
        let s = serve_args(&self.w, &self.socket, None, args, envs);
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
        self.entries_of(self.bus, from)
    }

    fn entries_of(&self, thing: Id, from: usize) -> Vec<Vec<Change>> {
        let mut out = Vec::new();
        for p in &logged_all(&self.w)[from..] {
            for e in &p.effects {
                let Body::Changes(cs) = &e.body else { continue };
                let of = cs.iter().map(|c| c.change.clone()).filter(|c| match c {
                    Change::Set { node, .. } | Change::Reparent { node, .. } => *node == thing,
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
        self.said_of(self.bus)
    }

    fn said_of(&self, thing: Id) -> Vec<Calls> {
        self.said_from(thing, 0)
    }

    fn said_from(&self, thing: Id, from: usize) -> Vec<Calls> {
        let changes = self.entries_of(thing, from).into_iter().flatten();
        changes
            .filter_map(|c| match c {
                Change::Set { field, to, .. } if field == F_CALLS => Calls::read(&to),
                _ => None,
            })
            .collect()
    }

    /// How near `a` and `b`, of the sizes `makes`, came to each other, µm, at every tick since the log has both on a course.
    fn apart(&self, [a, b]: [Id; 2], makes: [&Make; 2]) -> i64 {
        let mut courses = [a, b].map(|_| Vec::<(i64, Table)>::new());
        for p in logged_all(&self.w) {
            let Some(Value::Uint(tick)) = p.rest.get(&answers::TICK) else {
                continue;
            };
            for e in &p.effects {
                let Body::Changes(cs) = &e.body else { continue };
                for c in cs {
                    let Change::Set {
                        node, field, to, ..
                    } = &c.change
                    else {
                        continue;
                    };
                    let k = [a, b].iter().position(|id| id == node);
                    if let (Some(k), true, Some(c)) = (k, *field == F_COURSE, Course::read(to)) {
                        let table = c.load().expect("it loads");
                        courses[k].push((*tick as i64 * TICK_US, table));
                    }
                }
            }
        }
        let from = courses.iter().map(|c| c[0].0).max().expect("two");
        const FAR: i64 = 20 * M;
        let mut near = FAR;
        for t in (from..self.now()).step_by(TICK_US as usize) {
            let [one, two] = [0, 1].map(|k| {
                let on = courses[k].iter().rfind(|(from, _)| *from <= t);
                let table = &on.expect("on its course").1;
                let (phase, _) = table.phase(t).expect("its time");
                Swept::standing(makes[k], pose_of(table, 0, phase))
            });
            let (points, r) = one.points();
            let gaps = points.into_iter().filter_map(|q| two.nearer(q, near + r));
            near = near.min(gaps.min().map_or(near, |gap| gap - r));
        }
        near
    }

    /// The size of a thing `half` so wide and long, µm, as the ground it goes over has it.
    fn make(&self, [x, z]: [i64; 2]) -> Make {
        let size = Solid {
            ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
            y0: 0,
            y1: 0,
            loose: false,
            lying: false,
        };
        Make::new(&[size], Vec::new(), None, 8 * M).expect("its size")
    }

    /// How near the thing came to `body` while that was on the ground, µm, at every tick the log has of the two.
    fn nearest(&self, body: Id) -> i64 {
        self.near_of(self.bus, HALF, body)
    }

    /// The same of `thing`, that is on a course of its own and `half` its width and length, µm.
    fn near_of(&self, thing: Id, half: [i64; 2], body: Id) -> i64 {
        let make = self.make(half);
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

/// Runs the world until its walkers have a map with nothing shut about where a thing was put down last, as a start would
/// build it.
fn opens(l: &Line, server: &Served) {
    let from = l.now();
    let open = |l: String| l.contains("test-map differ=0 shut=0 ");
    while !server.lines.try_iter().any(open) {
        assert!(l.now() - from < 5 * M, "where it stood stays shut");
        pass(&l.w, Duration::from_millis(250));
    }
    println!("#10182 open after {} ms more", (l.now() - from) / 1_000);
}

/// What some Souls are told aloud, as the gateway is sent it for each: the body, and the words.
struct Ears(Arc<std::sync::Mutex<Vec<(Id, String)>>>);

impl Ears {
    /// Of these Souls, each with its body, on one connection.
    fn of(l: &Line, souls: &[(Id, Id)]) -> Ears {
        let mut s = connect_socket(&l.socket.with_extension("views"));
        for (n, (soul, body)) in (0..).zip(souls) {
            let follow = Value::Map([(2, body.to_value())].into());
            let request = BTreeMap::from([
                (1, Value::Array(vec![follow])),
                (2, Value::Uint(replica::views::Level::Full.number())),
                (3, Value::Uint(1_000_000)),
            ]);
            let f = encode(&Value::Map(BTreeMap::from([
                (1, Value::Uint(n)),
                (2, Value::Map(request)),
                (3, Value::Array(vec![soul.to_value(), body.to_value()])),
            ])))
            .unwrap();
            s.write_all(&u32::try_from(f.len()).unwrap().to_be_bytes())
                .unwrap();
            s.write_all(&f).unwrap();
        }
        let bodies: Vec<Id> = souls.iter().map(|(_, body)| *body).collect();
        let ears = Ears(Default::default());
        let (out, (held, granted)) = (Arc::clone(&ears.0), channel());
        std::thread::spawn(move || {
            let mut len = [0u8; 4];
            while s.read_exact(&mut len).is_ok() {
                let mut f = vec![0u8; u32::from_be_bytes(len) as usize];
                if s.read_exact(&mut f).is_err() {
                    return;
                }
                let Value::Map(m) = decode(&f).unwrap().value else {
                    panic!("a view frame")
                };
                let Some(Value::Uint(n)) = m.get(&1) else {
                    panic!("whose: {m:?}")
                };
                let _ = held.send(*n);
                let Some(Value::Bytes(item)) = m.get(&2) else {
                    continue;
                };
                if let Some(h) = replica::speech::heard(item).unwrap() {
                    let words = String::from_utf8(h.words.expect("its words")).unwrap();
                    out.lock().unwrap().push((bodies[*n as usize], words));
                }
            }
        });
        let mut waits: BTreeSet<u64> = (0..souls.len() as u64).collect();
        while !waits.is_empty() {
            let n = granted.recv_timeout(Duration::from_secs(60));
            waits.remove(&n.expect("each is followed"));
        }
        ears
    }

    /// Who hears it when `soul`, whose body is `body`, says `words` to nobody by name.
    fn hear(&self, soul: &mut Hand, body: Id, words: &str) -> BTreeSet<Id> {
        let from = self.0.lock().unwrap().len();
        let after = format!("after: {words}");
        for words in [words, &after] {
            let said = Value::Bytes(words.as_bytes().to_vec());
            let said = Value::Map([(worldd::words::WORDS, said)].into());
            soul.send_to("eden:say", None, BTreeMap::from([(1, said)]));
            let got = socket_end(&mut soul.s);
            assert_eq!(got.kind, 1, "{words}: {got:?}");
        }
        // What is said is told in its order, and each hears itself: with the second all of the first has come.
        let until = std::time::Instant::now() + Duration::from_secs(60);
        loop {
            let heard = self.0.lock().unwrap()[from..].to_vec();
            if heard.iter().any(|h| *h == (body, after.clone())) {
                let it = heard.into_iter().filter(|(_, w)| w == words);
                return it.map(|(who, _)| who).collect();
            }
            assert!(std::time::Instant::now() < until, "{words}: {heard:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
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

/// The same Soul with a new connection, after a restart.
fn again(l: &Line, soul: &Hand) -> Hand {
    let mut again = Hand::new(&l.socket, &l.w, soul.soul);
    again.sequence = soul.sequence;
    again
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

/// A creator takes `gone` away, by which the line of `thing` ends. In every tick from then on each of `riders` asks to get
/// off, and `other`, who stands where they got on, to get on `thing`: until all riders are off. Each rider then stands
/// beside `thing`, `half` its width and length, µm, where it has come to a stand, and `other` was not put on it from afar.
fn asks_all_the_while(
    l: &Line,
    gone: Id,
    (thing, half): (Id, [i64; 2]),
    mut riders: Vec<(&mut Hand, Id)>,
    (other, waits): (&mut Hand, Id),
) {
    let bodies: Vec<Id> = riders.iter().map(|r| r.1).collect();
    let (from, stood) = (l.now(), l.seat(waits).2);
    let clock = clock_of(&l.w.dir).expect("on the test clock");
    let answered = |who: Id, seq: u64| {
        let key = (encode(&who.to_value()).unwrap(), seq);
        clock.lock().unwrap().answered.contains(&key)
    };
    // The last answer to each of `sent` that has one, which is taken out.
    let answers = |s: &mut UnixStream, who: Id, sent: &mut Vec<u64>| -> Vec<Got> {
        let had = sent.len();
        sent.retain(|&seq| !answered(who, seq));
        let mut last = || loop {
            let got = socket_read(s);
            if got.kind != 3 {
                break got;
            }
        };
        (sent.len()..had).map(|_| last()).collect()
    };
    let (mut maker, author) = (connect_socket(&l.socket), l.author);
    let (mut seq, mut basis, mut edits, mut edit) = (0, 0, true, Vec::new());
    // Each who asks, what is not answered yet, and whether they still ask: until they are told anything else than that it
    // has not come to a stand.
    let mut asks: Vec<_> = (riders.iter_mut())
        .map(|(soul, body)| (&mut **soul, "eden:stand", *body))
        .chain([(other, "eden:board", thing)])
        .map(|(soul, verb, on)| (soul, verb, on, Vec::new(), true))
        .collect();
    let mut rises = 0;
    while bodies.iter().any(|&b| l.seat(b).0 != l.w.ground) {
        assert!(l.now() - from < 90 * M, "each of them gets off");
        if edits && edit.is_empty() {
            seq += 1;
            let node = Ref::Node(gone);
            let bytes = edit_batch_intent(&l.w, author.1, seq, basis, vec![Op::Remove { node }]);
            let len = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            maker.write_all(&len).unwrap();
            maker.write_all(&bytes).unwrap();
            clock_sent(&maker, Some(&clock), author.0, seq);
            edit.push(seq);
        }
        for (soul, verb, on, sent, _) in asks.iter_mut().filter(|a| a.4) {
            soul.send(verb, *on, BTreeMap::new());
            sent.push(soul.sequence);
            rises += i64::from(*on != thing);
        }
        pass(&l.w, Duration::from_millis(50));
        for (soul, verb, _, sent, still) in &mut asks {
            for got in answers(&mut soul.s, soul.soul, sent) {
                if got.reason != "boarding-frame-away" && std::mem::take(still) {
                    println!("{verb}: {got:?}");
                }
            }
        }
        // Made while the world goes on, it is made again when that was in its way.
        for got in answers(&mut maker, author.0, &mut edit) {
            let stale = ["edit.stale", "edit.body-stale"].contains(&got.reason.as_str());
            assert!(got.kind == 1 || stale, "{got:?}");
            (edits, basis) = (got.kind != 1, got.version);
        }
    }
    let ticks = (l.now() - from) / TICK_US;
    println!("they asked to get off {rises} times in {ticks} ticks");
    pass(&l.w, Duration::from_secs(3));
    let at = where_is(&l.w, thing).2;
    let far = |p: Vec3| {
        let [dx, dz] = [p.x - at.x, p.z - at.z].map(|d| d / 1000);
        (dx * dx + dz * dz).isqrt()
    };
    // From its middle to its farthest corner, and a step.
    let [a, b] = half.map(|h| h / 1000);
    let beside = (a * a + b * b).isqrt() + 1_500;
    assert!(
        far(stood) > 2 * beside,
        "SETUP: it stands {} mm from where they got on",
        far(stood)
    );
    for body in bodies {
        let rows = l.rows(body);
        let last = rows.iter().rposition(|r| r.0 == thing).expect("aboard");
        let off = rows[last + 1..].iter().find(|r| r.0 == l.w.ground);
        let off = far(off.expect("on the ground").2);
        println!("one stepped off {off} mm from its middle");
        assert!(off <= beside, "{off} mm from it, not beside it");
    }
    let mut from = far(stood);
    for r in l.rows(waits) {
        if r.0 == l.w.ground {
            from = far(r.2);
        } else {
            assert!(from <= beside, "put on it from {from} mm away");
        }
    }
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
    // Who asks for a place in it now hears of the stop nearest to them, and in how many seconds it stands there.
    let (asks, at) = (l.now(), l.seat(b).2);
    let near = |s: &&(&str, [i64; 2], i64)| {
        let [x, z] = s.1.map(|mm| mm * 1_000);
        (at.x - x).pow(2) + (at.z - z).pow(2)
    };
    let near = STOPS.iter().min_by_key(near).expect("a stop").0;
    let away = bea.act("eden:board", l.bus, BTreeMap::new());
    println!("#10182 one asks for it as it is away: {}", away.detail);
    assert_eq!(
        (away.kind, away.reason.as_str()),
        (2, "boarding-frame-away")
    );
    let stop = replica::world_model::show(l.ids[near]);
    assert!(away.detail.contains(&stop), "{near} is {stop}: {away:?}");
    for said in [&rose.detail, &away.detail] {
        assert!(!said.contains(" us"), "seconds, for a Soul: {said}");
    }
    let said = away
        .detail
        .split_once("stands there in ")
        .expect("a time")
        .1;
    let s: i64 = said.split(' ').next().unwrap().parse().expect("seconds");
    let comes = l.table().next(asks, None, 8);
    let k = l.says().calls.iter().position(|c| c.stop == l.ids[near]);
    let station = l.says().calls[k.expect("its stop")].station;
    let there = comes.iter().find(|c| c.station == station).expect("comes");
    assert!(
        (asks + s * M - there.arrives).abs() <= M,
        "in {s} s: {there:?}"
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

/// The last stops but one are taken away under a line, and it ends where it comes to a stand. Its rider asks to get off all
/// the while, and somebody at the stop she got on at asks to get on: neither is anywhere but where they are.
#[test]
fn i4932_whoever_asks_all_the_while_as_a_line_ends_gets_off_where_it_stands() {
    let l = seeded("line-asks", &["stop_1", "stop_2"]);
    let (_server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let b = goes(&l, &mut bea, [EDGES[1] + 6_000, -101_000]);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    l.between(6_000);
    let riders = vec![(&mut ada, a)];
    asks_all_the_while(&l, l.ids["stop_2"], (l.bus, HALF), riders, (&mut bea, b));
    let fault = l.says().fault.expect("it says why it stands");
    assert_eq!(fault.0.as_str(), "line-few-stops");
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
            c.waits.is_some_and(|(w, until)| {
                w == Some(who) && c.at.is_none() && until.is_none() == down
            })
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

/// A thing of `kind` lying on the ground, a box of these half sides and this height, mm.
fn lying(id: &str, kind: &str, at: [i64; 2], size: [i64; 3]) -> String {
    turned(id, kind, at, 0, size)
}

/// [`lying`], turned by `yaw` millidegrees.
fn turned(id: &str, kind: &str, [x, z]: [i64; 2], yaw: i64, [a, b, high]: [i64; 3]) -> String {
    format!(
        r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[[0,0,{a},{b},0,0,{high},0,0]]}}"#
    )
}

/// How far the front of the thing, going along -x, is from `off` before the point `x`, mm.
fn before(l: &Line, x: i64, off: i64) -> i64 {
    let (at, _) = l.table().at(l.now()).expect("where it stands");
    at.x / 1_000 - x - off - HALF[1] / 1_000
}

/// Somebody lies on a mat on its way, lower than what a walker cannot step on: it stands before them, and before the mat
/// too once they have got up; when that is gone it goes on.
#[test]
fn i10182_somebody_asleep_on_a_mat_is_never_run_over() {
    const AT: [i64; 2] = [22_000, EDGES[2]];
    let mat = lying("mat", "sleeping-mat", AT, [410, 1_000, 150]);
    let l = seeded_with("line-mat", &ALL, &[("mat", mat)]);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [AT[0] + 2_000, AT[1] - 3_000]);
    let got = ada.act("eden:lie", l.ids["mat"], BTreeMap::new());
    assert_eq!(got.kind, 1, "she lies down: {got:?}");
    let lies = l.seat(a);
    assert_eq!(lies.0, l.ids["mat"]);
    let held = |c: &Calls| c.at.is_none() && c.waits.is_some();
    let said = l.until("it waits", held);
    pass(&l.w, Duration::from_secs(8));
    let gap = before(&l, AT[0], 410);
    println!("#10182 it stands {gap} mm before the mat: {:?}", said.waits);
    assert!((200..8_000).contains(&gap), "before her, not over her");
    assert_eq!(l.seat(a), lies, "nobody moved her");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets up: {rose:?}");
    goes(&l, &mut ada, [AT[0], AT[1] - 8_000]);
    pass(&l.w, Duration::from_secs(5));
    let said = l.says();
    assert!(held(&said), "the mat still lies there: {said:?}");
    let at = Spot {
        slot: None,
        position: v3(15 * M, 0, -100 * M),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(l.ids["mat"]);
    l.edit(1, Op::Move { node, at });
    l.until("it goes on", |c| c.waits.is_none());
    l.at("stop_2");
}

/// Somebody sits on a carpet on its way, so low that it goes over it with nobody there: it stands before them until they
/// have gone, and then goes on over it.
#[test]
fn i10182_somebody_on_a_carpet_is_never_run_over() {
    const AT: [i64; 2] = [22_000, EDGES[2]];
    let carpet = lying("carpet", "round-carpet", AT, [1_580, 1_600, 50]);
    let l = seeded_with("line-carpet", &ALL, &[("carpet", carpet)]);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [AT[0] + 2_500, AT[1] - 3_000]);
    let got = ada.act("eden:sit", l.ids["carpet"], BTreeMap::new());
    assert_eq!(got.kind, 1, "she sits down: {got:?}");
    let sits = l.seat(a);
    assert_eq!(sits.0, l.ids["carpet"]);
    let hers = |c: &Calls| c.at.is_none() && c.waits.is_some_and(|(w, _)| w == Some(a));
    l.until("it waits for her", hers);
    pass(&l.w, Duration::from_secs(8));
    let gap = before(&l, AT[0], 800);
    println!("#10182 it stands {gap} mm before the place she sits in");
    assert!((200..8_000).contains(&gap), "before her, not over her");
    assert_eq!(l.seat(a), sits, "nobody moved her");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets up: {rose:?}");
    goes(&l, &mut ada, [AT[0], AT[1] - 8_000]);
    l.until("it goes on", |c| c.waits.is_none());
    l.at("stop_2");
}

/// Somebody is asleep along its way behind a wall that stands beside it, nearer to it than half a body's length: they are
/// out of its way, so it goes by and waits for nobody.
#[test]
fn i10182_somebody_asleep_beside_its_way_does_not_stop_it() {
    // From the way's middle: the wall's, and the mat's, turned so that its sleeper gets on from the far side.
    const AT: [i64; 2] = [22_000, EDGES[2] + 2_150];
    let by = [AT[0], EDGES[2] + 1_600];
    let wall = lying("wall", "plinth", by, [1_500, 80, 2_500]);
    let mat = turned("mat", "sleeping-mat", AT, -90_000, [410, 1_000, 150]);
    let l = seeded_with("line-wall", &ALL, &[("wall", wall), ("mat", mat)]);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [AT[0], AT[1] + 3_000]);
    let got = ada.act("eden:lie", l.ids["mat"], BTreeMap::new());
    assert_eq!(got.kind, 1, "she lies down: {got:?}");
    let lies = l.seat(a);
    assert_eq!(lies.0, l.ids["mat"]);
    let from = l.said().len();
    // It comes by between these two.
    l.at("stop_1");
    l.at("stop_2");
    let waits = l.said()[from..].iter().filter_map(|c| c.waits).count();
    assert_eq!(waits, 0, "it waits for nobody");
    assert_eq!(l.seat(a), lies, "she sleeps on");
}

/// Somebody lies beside its way with their head on it, their middle well off it, on a carpet it goes over with nobody
/// there: it stands before them, and goes on once they have gone.
#[test]
fn i10182_somebody_whose_head_lies_on_its_way_stops_it() {
    // The place to lie in is 300 mm off the carpet's middle, and half a body is 895 long: her head is 1,005 mm from the
    // way's middle, her middle 1,900.
    const AT: [i64; 2] = [22_000, EDGES[2] + 1_600];
    let carpet = lying("carpet", "round-carpet", AT, [1_580, 1_600, 50]);
    let l = seeded_with("line-head", &ALL, &[("carpet", carpet)]);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [AT[0], AT[1] + 3_000]);
    let got = ada.act("eden:lie_down", l.ids["carpet"], BTreeMap::new());
    assert_eq!(got.kind, 1, "she lies down: {got:?}");
    let lies = l.seat(a);
    assert_eq!(lies.0, l.ids["carpet"]);
    let hers = |c: &Calls| c.at.is_none() && c.waits.is_some_and(|(w, _)| w == Some(a));
    l.until("it waits for her", hers);
    pass(&l.w, Duration::from_secs(8));
    let gap = before(&l, AT[0], 280);
    println!("#10182 it stands {gap} mm before her");
    assert!((0..8_000).contains(&gap), "before her, not over her");
    assert_eq!(l.seat(a), lies, "nobody moved her");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets up: {rose:?}");
    goes(&l, &mut ada, [AT[0], AT[1] + 6_000]);
    l.until("it goes on", |c| c.waits.is_none());
    l.at("stop_2");
}

/// Somebody stands three metres before it at its stop: it stays there, inside its stop, for as long as they do, says for
/// whom, and its rider gets off and on again; so it is after a restart, with nothing written for it; when they have gone
/// it goes on. And a restart while a rider gets off at a stop loses nobody and lets it go on.
#[test]
fn i10182_somebody_before_it_at_its_stop_keeps_it_there_and_no_restart_changes_that() {
    let l = seeded("line-nose", &ALL);
    let (server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let said = l.until("it is laid", |c| !c.calls.is_empty());
    let stop = l.course().expect("a course").stations[said.calls[0].station].at;
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let nose = (stop.z - HALF[1]) / 1_000;
    let b = goes(&l, &mut bea, [stop.x / 1_000, nose - 3_000]);
    l.until("it stands at its first stop", |c| c.at == Some(0));
    boards(&l, &mut ada, a);
    let held = |c: &Calls| c.at == Some(0) && c.waits == Some((Some(b), None));
    let said = l.until("it says for whom it stays", held);
    let stays = |when: &str| {
        let (at, v) = l.table().at(l.now()).expect("where it is");
        assert_eq!((at, v), (stop, Vec3::ZERO), "it stands at its stop {when}");
        assert_eq!(where_is(&l.w, l.bus).2, stop, "put down there {when}");
        assert_eq!(l.says(), said, "{when}");
    };
    pass(&l.w, Duration::from_secs(30));
    stays("half a minute later");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off there: {rose:?}");
    boards(&l, &mut ada, a);
    drop(server);
    let (server, _) = l.serve(&[]);
    let from = logged_all(&l.w).len();
    let [mut ada, mut bea] = [&ada, &bea].map(|s| again(&l, s));
    pass(&l.w, Duration::from_secs(5));
    stays("after a restart");
    assert_eq!(l.entries(from), Vec::<Vec<Change>>::new());
    goes(&l, &mut bea, [EDGES[1] + 9_000, nose - 3_000]);
    let from = l.now();
    l.until("it goes on", |c| c.at.is_none() && c.waits.is_none());
    println!(
        "#10182 it left {} ms after she had gone",
        (l.now() - from) / 1_000
    );
    let near = l.nearest(b);
    println!("#10182 it came {near} um near her");
    assert!(near >= 280_000, "it touched her");

    // Ada begins to get off in the last second of a stop, and the world is stopped half way through that: once before
    // she has left her seat, where she still is then, and once on her way down.
    let mut server = Some(server);
    for (k, name, down) in [(1, "stop_2", false), (2, "stop_3", true)] {
        l.at(name);
        let left = || {
            let stopped = l.table().stopped(l.now()).ok().flatten();
            stopped.map_or(0, |s| s.left)
        };
        while left() > M {
            pass(&l.w, Duration::from_millis(100));
        }
        let seat = l.seat(a);
        ada.send_to("eden:rise", None, BTreeMap::new());
        pass(&l.w, Duration::from_millis(150));
        for _ in 0..20 {
            if !down || l.seat(a).0 != l.bus {
                break;
            }
            pass(&l.w, Duration::from_millis(50));
        }
        let said = l.says();
        // Until she is clear of it, not only until she has left her seat.
        assert_eq!((said.at, said.waits), (Some(k), Some((Some(a), None))));
        assert_eq!(l.seat(a) != seat, down, "how far she is at {name}");
        drop(server.take());
        server = Some(l.serve(&[]).0);
        let from = l.now();
        l.until("it goes on", |c| c.at.is_none() && c.waits.is_none());
        println!(
            "#10182 after a restart at {name} it left within {} ms",
            (l.now() - from) / 1_000
        );
        assert!(l.now() - from < 22 * M, "it waits for nobody");
        ada = again(&l, &ada);
        if down {
            // A start lets whoever was between a seat and the ground go on to where they were getting off: at the stop,
            // never out through the thing's other side.
            let far = l.off_stop(a, name);
            println!("#10182 Ada stands {far} mm from {name}");
            assert!(far < 4_000, "on the side of its stop");
            goes(&l, &mut ada, [EDGES[0] - 9_000, -100_000]);
        } else {
            assert_eq!(l.seat(a), seat, "in her seat");
        }
    }
}

/// The way is moved towards the side its rider gets off on: she stands where the thing would be drawn to. It stays where
/// it is, says who is in between, and is drawn onto its way once she has gone.
#[test]
fn i10182_it_is_never_drawn_onto_its_way_over_whoever_got_off() {
    let l = seeded("line-draw", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    l.between(3_000);
    let at = Spot {
        slot: None,
        position: v3(M, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(l.ids["way"]);
    l.edit(1, Op::Move { node, at });
    let says = |words: &'static str| {
        move |c: &Calls| c.fault.as_ref().is_some_and(|(_, why)| why.contains(words))
    };
    l.until("it stands with her in it", says("with somebody in it"));
    let stood = where_is(&l.w, l.bus);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
    let said = l.until("it says who is in between", says("in between"));
    let (_, why) = said.fault.expect("why it stands");
    println!("#10182 {why}");
    assert!(why.contains(&replica::world_model::show(a)), "{why}");
    // Once she has stepped down.
    pass(&l.w, Duration::from_secs(3));
    let row = l.seat(a);
    assert_eq!(row.0, l.w.ground);
    pass(&l.w, Duration::from_secs(10));
    assert_eq!(where_is(&l.w, l.bus), stood, "it was drawn over her");
    assert_eq!(l.seat(a), row, "nobody moved her");
    goes(&l, &mut ada, [EDGES[1] + 9_000, stood.2.z / 1_000]);
    l.until("it goes on its new way", |c| c.next.is_some());
}

/// Two whose ways cross twice, begun so that both come to one crossing at once: one waits there for the other, neither
/// comes near the other, and both keep going round.
#[test]
fn i10182_two_lines_whose_ways_cross_wait_for_each_other() {
    let edges = [-30_000, 30_000, -150_000, -90_000];
    let more = [
        ("other_way", road("other_way", &way(edges))),
        ("other", thing("other", [9_000, edges[3]], 90_000)),
        ("other_1", stop("other_1", [edges[1] + ASIDE, -115_000], 0)),
        (
            "other_2",
            stop("other_2", [edges[0] - ASIDE, -115_000], 180_000),
        ),
    ];
    let l = seeded_with("line-cross", &ALL, &more);
    let (_server, _) = l.serve(&[]);
    for _ in 0..40 {
        pass(&l.w, Duration::from_secs(10));
    }
    let both = [l.bus, l.ids["other"]];
    let mut waited = 0;
    for (thing, of) in [(both[0], both[1]), (both[1], both[0])] {
        let said = l.said_of(thing);
        assert!(said.iter().all(|c| c.fault.is_none()), "{said:#?}");
        let stops = said.last().expect("a line").calls.len();
        let came: Vec<usize> = said.iter().filter_map(|c| c.at).collect();
        let for_it = |c: &&Calls| c.waits.is_some_and(|(who, _)| who == Some(of));
        let waits = said.iter().filter(for_it).count();
        println!(
            "#10182 one of two: {} times at its {stops} stops, {waits} waits for the other",
            came.len()
        );
        for k in 0..stops {
            assert!(
                came.iter().filter(|c| **c == k).count() >= 2,
                "stop {k}: {came:?}"
            );
        }
        waited += waits;
    }
    assert!(waited > 0, "they never came to a crossing at once");
    let make = l.make(HALF);
    let near = l.apart(both, [&make, &make]);
    println!("#10182 the two came {near} um near each other");
    assert!(near > 0, "they met");
}

/// The entry of `kind` says no line any more, as a release brings it to a world that runs.
fn loses_its_line(l: &Line, kind: &str) {
    let entry = l.w.dir.join(format!("entries/eden.{kind}.json"));
    let mut with = json::parse(&std::fs::read_to_string(&entry).expect("its entry")).unwrap();
    let json::Value::Obj(all) = &mut with else {
        panic!("an entry")
    };
    all.retain(|(k, _)| k != "ride");
    takes(l, kind, &with.to_json());
}

/// The stopped world takes `entry` for the kind `kind`, as it does at a release.
fn takes(l: &Line, kind: &str, entry: &str) {
    let release = l.w.dir.parent().unwrap().join("release");
    std::fs::create_dir_all(&release).unwrap();
    std::fs::write(release.join(format!("{kind}.json")), entry).expect("written");
    let (status, out) = entries_cmd("stage", &l.w.dir, &release);
    assert!(status == 0 && out.contains("1 changed"), "{out}");
    supervisor::deploy::swap_entries(&l.w.dir, true).unwrap();
}

/// Somebody rides a bicycle over its way and back while it comes, each time begun a little later, so that now the one and
/// now the other is there first: whichever comes second waits, neither comes near the other, the line goes on round, and
/// each ride ends where it was steered to.
#[test]
fn i4932_a_line_and_one_that_is_driven_wait_for_each_other() {
    let ends = [8_000, -8_000].map(|z| [20_000, EDGES[2] + z]);
    let cycle = format!(
        r#"{{"id":"bicycle","def":"core-bicycle@1","ref":"core-bicycle@1","parent":null,"pose":[{},0,{},180000],"scale_ppm":1000000,"name":"bicycle","solids":[[0,0,100,850,0,0,1000,0,0]]}}"#,
        ends[0][0], ends[0][1]
    );
    let l = seeded_with("line-driven", &ALL, &[("bicycle", cycle)]);
    let (_server, _) = l.serve(&[]);
    let bicycle = l.ids["bicycle"];
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    goes(&l, &mut ada, [ends[0][0] + 1_500, ends[0][1]]);
    let got = ada.act("eden:ride", bicycle, BTreeMap::new());
    assert_eq!(got.kind, 1, "on it: {got:?}");
    // What the bicycle's notes said, in order: whom it waited for.
    let notes = || -> Vec<BTreeMap<u64, Value>> {
        let changes = l.entries_of(bicycle, 0).into_iter().flatten();
        let steer = changes.filter_map(|c| match c {
            Change::Set { field, to, .. } if field == replica::schedule::F_STEER => Some(to),
            _ => None,
        });
        let map = |v| match v {
            Value::Map(m) => m,
            _ => BTreeMap::new(),
        };
        steer.map(map).collect()
    };
    let does = || notes().last().and_then(|m| m.get(&6).cloned());
    for (k, ms) in [2_500, 4_000, 5_000, 6_000].into_iter().enumerate() {
        l.at("stop_1");
        l.between(ms);
        let to = ends[(k + 1) % 2];
        let there = Value::Array(to.map(|v| int(v * 1_000)).to_vec());
        let got = ada.act("carrier:steer", bicycle, BTreeMap::from([(1, there)]));
        assert_eq!(got.kind, 1, "ride {k}: {got:?}");
        let from = l.now();
        while matches!(does(), Some(Value::Uint(0..=2))) {
            assert!(
                l.now() - from < 90 * M,
                "ride {k} never ends: {:?}",
                notes()
            );
            pass(&l.w, Duration::from_millis(500));
        }
        let (_, _, at) = where_is(&l.w, bicycle);
        let off = [at.x / 1_000 - to[0], at.z / 1_000 - to[1]];
        println!(
            "#4932 ride {k}: {off:?} mm off after {} ms",
            (l.now() - from) / 1_000
        );
        assert!(off.iter().all(|v| v.abs() < 500), "ride {k}: {off:?} mm");
    }
    l.at("stop_2");
    let said = l.said();
    assert!(said.iter().all(|c| c.fault.is_none()), "{said:#?}");
    let line = |c: &&Calls| c.waits.is_some_and(|(who, _)| who == Some(bicycle));
    let line = said.iter().filter(line).count();
    let bus = l.bus.to_value();
    let driven = notes().iter().filter(|m| m.get(&9) == Some(&bus)).count();
    println!("#4932 the line waited for the bicycle {line} times, the bicycle for it {driven}");
    assert!(line + driven > 0, "SETUP: they never came there at once");
    let makes = [HALF, [275_000, 900_000]].map(|half| l.make(half));
    let near = l.apart([l.bus, bicycle], [&makes[0], &makes[1]]);
    println!("#4932 the two came {near} um near each other");
    assert!(near > 0, "they met");
}

/// The entry of a thing on its way says no line any more when the world is served again: it comes to a stand, is put down
/// there as an ordinary thing, and its rider gets off.
#[test]
fn i10182_one_whose_entry_lost_its_line_comes_to_a_stand() {
    let l = seeded("line-no-entry", &ALL);
    let (server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    l.between(3_000);
    drop(server);
    loses_its_line(&l, "open_bus");
    let (_server, _) = l.serve(&[]);
    l.until("it runs no line", |c| *c == Calls::default());
    assert!(l.course().is_none(), "on no course");
    let stood = where_is(&l.w, l.bus);
    let mut ada = again(&l, &ada);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
    pass(&l.w, Duration::from_secs(5));
    assert_eq!(where_is(&l.w, l.bus), stood, "it stands");
}

/// While it is between two stops, and nobody is on foot near it, nothing is put where it is or is about to go, nor where
/// it stands at a stop; where it was is free. A stop that not everybody may be told of is none of its stops.
#[test]
fn i10182_nothing_is_put_where_it_is_or_is_about_to_go() {
    let l = seeded("line-put", &ALL);
    // Served once, until what it wrote can be read: its log's first part.
    let (first, _) = l.serve(&[]);
    l.until("it is laid", |c| !c.calls.is_empty());
    drop(first);
    let (stop, soul) = (l.ids["stop_3"], l.w.souls[1].to_value());
    plant(&l.w, &[stop], replica::who_may::F_ACCESS, Value::Uint(2));
    plant(&l.w, &[stop], replica::who_may::F_OWNER, soul);
    let (_server, _) = l.serve(&[]);
    let said = l.until("it is laid", |c| !c.calls.is_empty());
    let named: Vec<Id> = said.calls.iter().map(|c| c.stop).collect();
    let public = ["stop_1", "stop_2", "stop_4"];
    assert_eq!(named, public.map(|s| l.ids[s]), "{said:?}");
    let put = |seq: u64, what: &str, [x, z]: [i64; 2]| {
        let at = Spot {
            slot: None,
            position: v3(x, 0, z),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: l.w.ground,
                height: 0,
            },
        };
        let op = Op::Move {
            node: Ref::Node(l.ids["box"]),
            at,
        };
        let got = member_bay::try_edit_from(&l.w, &l.socket, l.author, seq, &[op], true);
        println!("#10182 {what}: {} {} {}", got.kind, got.reason, got.detail);
        got
    };
    let refused = |got: Got, why: &str| assert_eq!((got.kind, got.reason.as_str()), (2, why));
    l.until("it stands", |c| c.at == Some(0));
    let (stood, _) = l.table().at(l.now()).expect("where it is");
    // At a stop it is a thing that stands there, between two stops ground that is spoken for.
    let got = put(1, "on it at a stop", [stood.x, stood.z]);
    refused(got, "edit.overlaps-thing");
    l.between(4_000);
    let (at, v) = l.table().at(l.now()).expect("where it is");
    assert!(v.z < -2 * M, "it goes along its first side: {v:?}");
    let got = put(30, "on it as it goes", [at.x, at.z]);
    refused(got, "ground-in-use");
    let (at, _) = l.table().at(l.now()).expect("where it is");
    let got = put(60, "3 m before it", [at.x, at.z - HALF[1] - 3 * M]);
    refused(got, "ground-in-use");
    let got = put(90, "where it stood", [stood.x, stood.z]);
    assert_eq!(got.kind, 1, "{got:?}");
    l.at("stop_2");
}

/// It goes on from a stop with somebody aboard: the ground it stood on is open at once, as it would be after a start, and
/// whoever crosses there goes straight over it. No creator's edit cuts a map here.
#[test]
fn i10182_the_ground_it_has_left_is_open_with_somebody_aboard() {
    const Z: i64 = -101_500;
    let l = seeded("line-left-ground", &ALL);
    let (server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    // Over against the stop: as it stands there it lies between her and where she goes then.
    let b = goes(&l, &mut bea, [EDGES[1] - 3_500, Z]);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    // What was said before it had her aboard tells nothing of her ride.
    maps(&server);
    l.between(0);
    opens(&l, &server);
    let had = l.rows(b).len();
    goes(&l, &mut bea, [EDGES[1] + 2_500, Z]);
    let aside = |r: &(Id, Option<u64>, Vec3)| (r.2.z / 1_000 - Z).abs();
    let aside = l.rows(b)[had..].iter().map(aside).max().expect("she went");
    println!("#10182 she went {aside} mm aside at most");
    assert!(aside < 500, "straight over where it stood");
    assert_eq!(l.seat(a).0, l.bus, "with Ada still aboard");
    // At a stop where only its own riders are none is cut.
    maps(&server);
    l.at("stop_2");
    pass(&l.w, Duration::from_secs(3));
    assert_eq!(maps(&server), 0, "nobody is about but Ada");
}

/// All that `body` said of what it lets by: when it said so, for what, since when, and until when at most.
type LetBy = (i64, Option<Value>, Option<i64>, Option<i64>);

fn let_by(l: &Line, b: Id) -> Vec<LetBy> {
    use replica::host::F_LETS_BY;
    let mut said = Vec::new();
    for p in logged_all(&l.w) {
        for e in &p.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                if let Change::Set {
                    node, field, to, ..
                } = &c.change
                    && (*node, *field) == (b, F_LETS_BY)
                    && let Value::Map(m) = to
                {
                    let us = |k| m.get(&k).and_then(replica::sky::as_int);
                    said.push((e.envelope.at, m.get(&1).cloned(), us(2), us(3)));
                }
            }
        }
    }
    println!("#4932 she said: {said:?}");
    said
}

/// What `body` said while it let the line by: for what, since when, and until when at most, which it kept to. When it first
/// said so, until when at most then, and when it had gone.
fn lets_by(l: &Line, b: Id) -> [i64; 3] {
    let said = let_by(l, b);
    let [
        (at, by, Some(since), Some(until)),
        ..,
        (gone, None, None, None),
    ] = &said[..]
    else {
        panic!("that she lets it by, and that she no longer does: {said:?}")
    };
    assert_eq!(by, &Some(l.bus.to_value()));
    assert!(since <= at && at < until, "{said:?}");
    assert!(gone <= until, "no longer than she said: {said:?}");
    let parts = logged_all(&l.w);
    let from = (parts.iter()).position(|p| p.effects.iter().any(|e| e.envelope.at >= *at));
    let line = l.said_from(l.bus, from.expect("what she said"));
    assert!(line.iter().all(|c| c.waits.is_none()), "it waited");
    [*at, *until, *gone]
}

/// Somebody crosses its way as it comes: she stands before the ground it is about to take, says for which thing, since when
/// and until when at most, and goes on once it has gone by. It waits for nobody.
#[test]
fn i4932_whoever_lets_it_by_says_for_what_and_until_when() {
    let l = seeded("line-lets-by", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let b = goes(&l, &mut bea, [20_000, EDGES[2] + 2_600]);
    l.at("stop_1");
    l.between(0);
    let from = l.now();
    while l.table().at(l.now()).expect("where it is").0.x > 34 * M
        || l.table().at(l.now()).expect("where it is").0.z > -129 * M
    {
        assert!(l.now() - from < 60 * M, "it comes");
        pass(&l.w, Duration::from_millis(100));
    }
    goes(&l, &mut bea, [20_000, EDGES[2] - 4_000]);
    lets_by(&l, b);
    let near = l.nearest(b);
    println!("#4932 it went by {near} um from her");
    assert!(near >= 280_000, "it touched her");
}

/// `soul`, whose `body` stands on the line's way, waits until it stands before them, and walks to `to` on its far side: they
/// come there, and it has gone on (#12047).
fn steps_back(l: &Line, soul: &mut Hand, body: Id, to: [i64; 2]) {
    let stands = |c: &Calls| c.at.is_none() && c.waits.is_some_and(|(w, _)| w == Some(body));
    l.until("it waits for them", stands);
    pass(&l.w, Duration::from_secs(5));
    let from = l.now();
    goes(l, soul, to);
    let took = l.now() - from;
    println!(
        "#12047 it stood before them, and they are there after {} ms",
        took / 1_000
    );
    assert!(took < 60 * M, "each waited for the other");
    l.until("it has gone on", |c| c.waits.is_none());
}

/// #12047: the same as on rails of one that goes on a road, with nothing behind it.
#[test]
fn i12047_whoever_walks_into_one_on_a_road_steps_back_and_goes_on() {
    let l = seeded("line-head-on-road", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let b = goes(&l, &mut bea, [12_000, EDGES[2]]);
    steps_back(&l, &mut bea, b, [34_000, EDGES[2]]);
    let near = l.nearest(b);
    println!("#12047 it went by {near} um from her");
    assert!(near >= 280_000, "it touched her");
}

/// How far beside the line's thing two low walls stand along its way, with a gap a body does not get through between
/// them, and a bicycle in that gap whose place to step off is on the side of the way, mm: between the walls and the thing
/// a body has room, as the walkers' map has it, and does not have it beside ground that is booked.
const GAP: i64 = 730;
const IN_IT: i64 = 28_500;

/// The world with [`GAP`], in which it has just come to stand before Bea, who does not go. Ada wants to go in between and
/// does (`then`) what is to end by itself: what she said meanwhile is that she waits and until when at most, that no end
/// of it is known, and that she waits no more.
fn beside_one_held(tag: &str, from: i64, then: impl FnOnce(&Line, &mut Hand, [i64; 2]) -> Got) {
    let side = EDGES[2] + HALF[0] / 1_000;
    let wall = |id, x| turned(id, "plinth", [x, side + GAP + 200], 0, [2_600, 200, 1_000]);
    let by = [IN_IT, side + GAP / 2];
    let more = [
        ("wall_1", wall("wall_1", IN_IT - 3_900)),
        ("wall_2", wall("wall_2", IN_IT + 3_900)),
        (
            "bicycle",
            turned(
                "bicycle",
                "bicycle",
                [by[0], by[1] + 600],
                270_000,
                [100, 850, 1_000],
            ),
        ),
    ];
    let l = seeded_with(tag, &ALL, &more);
    let (_server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [IN_IT, side + from]);
    goes(&l, &mut bea, [20_000, EDGES[2]]);
    let stands = l.until("it waits for her", |c| {
        c.at.is_none() && c.waits.is_some_and(|(_, until)| until.is_some())
    });
    let until = stands.waits.and_then(|(_, until)| until);
    let until = until.expect("until when");
    let got = then(&l, &mut ada, by);
    let ended = l.now();
    pass(&l.w, Duration::from_secs(1));
    let said = let_by(&l, a);
    println!(
        "#4932 it stood so for {} ms more; {} ms after that she had {got:?}, at {:?}",
        (until - said[0].0) / 1_000,
        (ended - until) / 1_000,
        l.seat(a)
    );
    // Until when it stands so, that no end of it is known where that has passed, and that she waits no more.
    let (first, last) = (&said[0], said.last().expect("what she said"));
    assert_eq!(first.1, Some(l.bus.to_value()));
    assert!(first.3.is_some_and(|t| (until..until + M).contains(&t)));
    assert_eq!((&last.1, last.2, last.3), (&None, None, None));
    assert!(said.len() <= 3, "no more than that: {said:?}");
    assert!((ended - until) < 25 * M, "by its own watch");
    let near = l.nearest(a);
    assert!(near >= 280_000, "it touched her: {near}");
}

/// Somebody goes to get on a bicycle close beside the line's thing, that stands for somebody else and is not let go on.
/// They wait for as long as an end of that is known, and no longer.
#[test]
fn i4932_an_act_that_waits_for_one_held_for_long_ends_by_name() {
    beside_one_held("line-held-act", 4_000, |l, ada, _| {
        let got = ada.act("eden:ride", l.ids["bicycle"], BTreeMap::new());
        assert_eq!((got.kind, got.reason.as_str()), (2, "walk.blocked"));
        got
    });
}

/// The same of a walk by itself.
#[test]
fn i4932_a_walk_that_waits_for_one_held_for_long_ends_by_name() {
    // From so far off that its act's time, longer for a longer way, does not end before the walk's own watch has.
    beside_one_held("line-held-walk", 18_000, |l, ada, [x, z]| {
        ada.walk_to(l.w.ground, v3(x * 1_000, 0, z * 1_000));
        let got = socket_end(&mut ada.s);
        assert_eq!((got.kind, got.reason.as_str()), (2, "goal-unreachable"));
        got
    });
}

/// Riders hear each other on the way, wherever each got on, and after a restart too.
#[test]
#[allow(clippy::disallowed_methods)]
fn i10182_riders_hear_each_other_on_the_way() {
    let l = seeded("line-heard", &ALL);
    let (server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let b = goes(&l, &mut bea, [EDGES[1] + 2_400, -98_750]);
    let both = [(ada.soul, a), (bea.soul, b)];
    let ears = Ears::of(&l, &both);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    let all = BTreeSet::from([a, b]);
    assert_eq!(ears.hear(&mut ada, a, "at the stop"), all, "Bea is near");
    l.between(3_000);
    let only = |who: Id| BTreeSet::from([who]);
    let hear = ears.hear(&mut ada, a, "on the way");
    assert_eq!(hear, only(a), "nobody else is near");
    let hear = ears.hear(&mut bea, b, "from the stop");
    assert_eq!(hear, only(b), "nobody else is near");
    assert!(l.says().at.is_none(), "all of it between two stops");
    // She gets on at the last stop of the lap.
    goes(&l, &mut bea, [-6_000, EDGES[3] + 6_000]);
    l.at("stop_4");
    boards(&l, &mut bea, b);
    l.between(3_000);
    assert_eq!(ears.hear(&mut ada, a, "side by side"), all);
    assert_eq!(ears.hear(&mut bea, b, "and back"), all);
    drop(server);
    let (_server, _) = l.serve(&[]);
    assert!(l.says().at.is_none(), "between two stops");
    let mut ada = again(&l, &ada);
    let ears = Ears::of(&l, &both);
    assert_eq!(ears.hear(&mut ada, a, "served again"), all);
}

/// What the walkers' maps at its stops cost in a town of ten thousand things: a measurement.
#[test]
#[ignore = "a measurement, by hand and in a release build: cargo test --release … -- --ignored i10182_measures"]
#[allow(clippy::disallowed_methods)]
fn i10182_measures_the_maps_at_its_stops_in_a_large_town() {
    for small in [0, 10_000] {
        let l = seeded_among(&format!("line-large-{small}"), &ALL, &[], small);
        let (server, _) = l.serve_in(&[], &[("WORLDD_TEST_CLOCK", "1")]);
        let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
        let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
        l.at("stop_1");
        boards(&l, &mut ada, a);
        for name in ["stop_2", "stop_3", "stop_4", "stop_1"] {
            l.at(name);
        }
        pass(&l.w, Duration::from_secs(2));
        // The health file is written by the computer's clock, a lap on the test's clock is over sooner: the first one
        // written wholly after the last stop.
        let path = l.w.dir.join("health.json");
        let written = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        for _ in 0..2 {
            let (was, from) = (written(), std::time::Instant::now());
            while written() == was {
                assert!(from.elapsed() < Duration::from_secs(120), "written again");
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        let health = std::fs::read_to_string(&path).unwrap_or_default();
        let maps = health.split_once("\"owed_maps\":").map_or("", |(_, o)| o);
        println!(
            "#10182 among {small} small things: {:?}",
            maps.split_once('}').map(|(m, _)| m)
        );
        drop(server);
    }
}

/// A creator takes the thing away between two stops, and takes that back while somebody stands on the road where it would
/// have come to by then: it is where it was put down last, not on them, and goes on from there. While somebody stands where
/// it was put down last the undo is refused, as putting any thing there is.
#[test]
fn i10182_an_undo_brings_it_back_where_it_was_put_down() {
    let l = seeded("line-undo", &ALL);
    let (_server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    goes(&l, &mut ada, [6_000, EDGES[2] - 8_000]);
    goes(&l, &mut bea, [EDGES[1] + 6_000, -96_000]);
    l.at("stop_1");
    l.between(2_000);
    let (on, stood) = (l.table(), where_is(&l.w, l.bus).2);
    let node = Ref::Node(l.bus);
    l.edit(1, Op::Remove { node });
    let far = |a: Vec3, b: Vec3| {
        let [dx, dz] = [(a.x - b.x) / 1000, (a.z - b.z) / 1000];
        (dx * dx + dz * dz).isqrt()
    };
    // It would come to its second stop by then and stand there for a while, where Ada stands now; and Bea stands where it
    // stood at the first one.
    let would = |t: i64| on.at(t).expect("where it would be").0;
    let begins = l.now();
    let stands = |t: &i64| would(*t) == would(t + 15 * M);
    let then = (0..600).map(|k| begins + k * M / 10).find(stands);
    let then = then.expect("a stand at its next stop");
    let p = would(then);
    let a = goes(&l, &mut ada, [p.x / 1000, p.z / 1000]);
    goes(&l, &mut bea, [stood.x / 1000, stood.z / 1000]);
    while l.now() < then {
        pass(&l.w, Duration::from_millis(250));
    }
    let undo = |first: u64| member_bay::undo_from(&l.w, &l.socket, l.author, first);
    let got = undo(30);
    println!("#10182 an undo onto Bea: {} {}", got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.would-bury"));
    goes(&l, &mut bea, [EDGES[1] + 6_000, -96_000]);
    let got = undo(60);
    assert_eq!(got.kind, 1, "taken back: {got:?}");
    let back = l.now();
    assert!(far(would(back), p) < 1_000, "SETUP: it would be on Ada");
    for _ in 0..8 {
        let now = l.now();
        let is = match l.course() {
            Some(c) => c.load().expect("it loads").at(now).expect("a time").0,
            None => where_is(&l.w, l.bus).2,
        };
        let gone = far(is, stood);
        assert!(
            gone <= 8 * (now - back) / 1000 + 100,
            "{gone} mm from there"
        );
        pass(&l.w, Duration::from_millis(250));
    }
    let q = l.seat(a).2;
    assert!(far(q, p) < 300, "nobody moved her: {q:?}");
    goes(&l, &mut ada, [6_000, EDGES[2] - 8_000]);
    l.at("stop_2");
}

/// A creator takes `thing` away, and takes that back 3 s later (#10360).
fn away_and_back(l: &Line, thing: Id, first: u64) {
    let node = Ref::Node(thing);
    l.edit(first, Op::Remove { node });
    pass(&l.w, Duration::from_secs(3));
    let got = member_bay::undo_from(&l.w, &l.socket, l.author, first + 30);
    assert_eq!(got.kind, 1, "taken back: {got:?}");
}

/// #10360: a mat a creator takes away and brings back is lain on again at once, and after a restart.
#[test]
fn i10360_a_mat_is_lain_on_after_an_undo() {
    const AT: [i64; 2] = [4_000, -90_000];
    let mat = lying("mat", "sleeping-mat", AT, [410, 1_000, 150]);
    let l = seeded_with("mat-undo", &ALL, &[("mat", mat)]);
    let (server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [AT[0] + 2_000, AT[1] - 2_000]);
    let lies = |ada: &mut Hand| {
        let got = ada.act("eden:lie", l.ids["mat"], BTreeMap::new());
        assert_eq!(got.kind, 1, "she lies down: {got:?}");
        assert_eq!(l.seat(a).0, l.ids["mat"]);
        let rose = alone(ada, "eden:rise");
        assert_eq!(rose.kind, 1, "she gets up: {rose:?}");
        pass(&l.w, Duration::from_secs(2));
    };
    lies(&mut ada);
    away_and_back(&l, l.ids["mat"], 1);
    lies(&mut ada);
    drop(server);
    let (_server, _) = l.serve(&[]);
    lies(&mut again(&l, &ada));
}

/// #10360: a bus a creator takes away on its way and brings back is boarded at a stop, and left at the next one over a
/// restart.
#[test]
fn i10360_a_bus_is_boarded_after_an_undo() {
    let l = seeded("line-undo-used", &ALL);
    let (server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let b = goes(&l, &mut bea, [6_000, EDGES[2] - 6_000]);
    l.at("stop_1");
    l.between(2_000);
    away_and_back(&l, l.bus, 1);
    l.at("stop_2");
    l.at("stop_1");
    boards(&l, &mut bea, b);
    drop(server);
    let (_server, _) = l.serve(&[]);
    let mut bea = again(&l, &bea);
    l.at("stop_2");
    let rose = alone(&mut bea, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off: {rose:?}");
}
