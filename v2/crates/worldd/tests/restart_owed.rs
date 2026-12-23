//! #9464, on a served world: the loads a restart finds held are set down one a tick, so a start comes up however long
//! they take together, and one ended part way leaves less for the next. A load that ends the world by itself is left
//! held at the next start, said and written on its crew; it ends the world at most twice.
//!
//! The slow set-down is a debug build's `WORLDD_TEST_SET_DOWN_MS`: each time the clock works out where a load can rest
//! it takes that long more. The watchdog's limit (15 s) is the real one. The loads are plain crates.
#![allow(clippy::disallowed_methods)]
#![cfg(debug_assertions)]
#![allow(dead_code)]

include!("landing_stranger/support.rs");

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::var_os("SOULS_TEST_SCRATCH").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/restart-owed"),
        PathBuf::from,
    );
    let d = root.join(format!("{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

/// A two-grip load with no assembly roles or joint rules.
fn crate_entry() -> json::Value {
    json::parse(
        r#"{
      "format":"souls-entry/1", "kind":"test:crate", "owner":"thing",
      "points": {
        "left":{"role":"grip","at_mm":[0,300,-1000]},
        "middle":{"role":"grip","at_mm":[0,300,0]},
        "right":{"role":"grip","at_mm":[0,300,1000]}
      },
      "geometry":{"bounds_mm":[600,600,2000],"solids_mm":[[0,0,300,1000,0,0,600]]},
      "motion":{"how":"two_hands"}, "loose":{"ever":true}
    }"#,
    )
    .unwrap()
}

const CRATES: i64 = 3;
const AT: [i64; CRATES as usize] = [-40, -36, -32];

fn facts(d: &Path) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for (from, to) in [
        ("construction/carry.json", "carry.json"),
        ("body/humanoid.json", "humanoid.json"),
    ] {
        std::fs::copy(root.join(from), entries.join(to)).unwrap();
    }
    std::fs::write(entries.join("crate.json"), crate_entry().to_json()).unwrap();
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let hash = replica::encode::to_hex(&replica::ids::sha256(b"crate@1"));
    for (key, value) in top.iter_mut() {
        let json::Value::Arr(rows) = value else {
            continue;
        };
        if key == "kinds" {
            rows.push(
                json::parse(&format!(
                    r#"{{"ref":"crate@1","hash":"{hash}","name":"test:crate","form":"point"}}"#
                ))
                .unwrap(),
            );
        }
        if key == "things" {
            for (n, x) in AT.iter().enumerate() {
                rows.push(
                    json::parse(&format!(
                        r#"{{"id":"crate{n}","ref":"crate@1","def":"crate@1","parent":null,
                          "pose":[{},0,38000,0],"scale_ppm":1000000,"name":"crate{n}",
                          "solids":[[0,0,300,1000,0,0,600,5,0]]}}"#,
                        x * 1000
                    ))
                    .unwrap(),
                );
            }
        }
    }
    f.to_json()
}

/// Three crews of two, each holding a crate, and a seventh Soul; the world is stopped.
struct Held {
    w: Seeded,
    socket: PathBuf,
    process: Option<Served>,
    /// Each Soul's last sequence.
    sequences: Vec<u64>,
    crews: Vec<Id>,
    loads: Vec<Id>,
}

/// How a start went on.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Up,
    /// The process ended itself with this code.
    Ended(Option<i32>),
}

impl Held {
    fn new(tag: &str) -> Held {
        let d = scratch(tag);
        let text = facts(&d);
        let nodes: BTreeMap<String, Id> = import_eden::load(&text)
            .unwrap()
            .nodes
            .into_iter()
            .collect();
        let w = seed_entries(
            &d,
            &text,
            2 * CRATES as u64 + 1,
            (-42, 35),
            Some(&d.join("entries")),
        );
        let socket = world_child::socket_dir(&d.file_name().unwrap().to_string_lossy()).join("s");
        let mut h = Held {
            sequences: vec![0; w.souls.len()],
            loads: (0..CRATES).map(|n| nodes[&format!("crate{n}")]).collect(),
            w,
            socket,
            process: None,
            crews: Vec::new(),
        };
        h.start(&[]);
        let [back, front] = sim::activity::carry::Load::of(&crate_entry())
            .unwrap()
            .places();
        for (n, x) in AT.iter().enumerate() {
            for (i, z) in [(2 * n, front), (2 * n + 1, back)] {
                for dx in [-2, 0] {
                    h.walk(i, Vec3::new((x + dx) * M, 0, 38 * M + z));
                }
            }
            let guest = body_of(&h.w, h.w.souls[2 * n + 1]).to_value();
            let offer = BTreeMap::from([
                (1, pinned_activity(&h.w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(vec![guest])),
            ]);
            let got = h.act(2 * n, "activity:offer", h.w.ground, offer);
            assert_eq!(got.kind, 1, "offer: {got:?}");
            let crew = created_by(&h.w, &got.entries, "mars:carry_activity@");
            let got = h.act(2 * n + 1, "activity:accept", crew, BTreeMap::new());
            assert_eq!(got.kind, 1, "accept: {got:?}");
            let load = BTreeMap::from([(1, h.loads[n].to_value())]);
            let got = h.act(2 * n, "carry:lift", crew, load);
            assert_eq!(got.kind, 1, "lift: {got:?}");
            h.crews.push(crew);
        }
        // The lifts' tracks end.
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(h.held(), 3, "each crew holds its crate");
        h.stop();
        h
    }

    fn start(&mut self, envs: &[(&str, &str)]) {
        self.process = Some(serve_env(&self.w, &self.socket, None, envs));
    }

    fn up(&self) {
        self.process.as_ref().unwrap().line("listening ", 60);
    }

    /// Ends the process at once, as a kill does.
    fn stop(&mut self) {
        self.process.take();
    }

    fn hand(&self, i: usize) -> Hand {
        Hand {
            sequence: self.sequences[i],
            ..Hand::new(&self.socket, &self.w, self.w.souls[i])
        }
    }

    fn act(&mut self, i: usize, verb: &str, target: Id, p: BTreeMap<u64, Value>) -> Got {
        let mut h = self.hand(i);
        let got = h.act(verb, target, p);
        self.sequences[i] = h.sequence;
        got
    }

    /// Asked, its answer not read.
    fn ask(&mut self, i: usize, verb: &str, target: Id) -> Hand {
        let mut h = self.hand(i);
        h.send(verb, target, BTreeMap::new());
        self.sequences[i] = h.sequence;
        h
    }

    fn walk(&mut self, i: usize, to: Vec3) {
        let mut h = self.hand(i);
        h.walk_to(self.w.ground, to);
        self.sequences[i] = h.sequence;
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "Soul {i}'s walk: {got:?}");
    }

    fn is_held(&self, n: usize) -> bool {
        where_is(&self.w, self.loads[n]).0 == Some(self.crews[n])
    }

    /// The crates still in their crews' hands.
    fn held(&self) -> usize {
        (0..self.loads.len()).filter(|n| self.is_held(*n)).count()
    }

    fn until(&mut self, what: &str, done: impl Fn(&Held) -> bool) {
        let end = Instant::now() + Duration::from_secs(90);
        while !done(self) {
            let code = self.process.as_mut().unwrap().child.try_wait().unwrap();
            assert_eq!(code, None, "the world ended itself: {what}");
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Whether the process ends itself within `secs`.
    fn ends(&mut self, secs: u64) -> End {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            if let Some(s) = self.process.as_mut().unwrap().child.try_wait().unwrap() {
                return End::Ended(s.code());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        End::Up
    }

    fn note(&self) -> PathBuf {
        self.w.dir.join(worldd::stalled::FILE)
    }

    /// What crew `n`'s node says of a load left held.
    fn left(&self, n: usize) -> Option<worldd::stalled::Left> {
        worldd::stalled::Left::of(served_copy(&self.w).0.tree(), self.crews[n])
    }

    fn health_left(&self) -> Option<i128> {
        let text = std::fs::read_to_string(self.w.dir.join("health.json")).ok()?;
        match json::parse(&text).ok()?.get("left_held")?.get("loads")? {
            json::Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// Every crate lies on the ground, and each of its carriers walks off.
    fn all_down_and_free(&mut self) {
        self.until("every crate comes down", |h| h.held() == 0);
        // Each track's end.
        std::thread::sleep(Duration::from_secs(3));
        for n in 0..self.loads.len() {
            let (parent, _, at) = where_is(&self.w, self.loads[n]);
            assert_eq!(parent, Some(self.w.ground));
            assert!(at.y.abs() < 1000, "crate {n} rests on the ground: {at:?}");
        }
        for i in 0..2 * self.loads.len() {
            let z = if i % 2 == 0 { 42 } else { 34 };
            self.walk(i, Vec3::new((AT[i / 2] - 1) * M, 0, z * M));
        }
    }
}

/// Three set-downs of 6 s each are longer than the watchdog's 15 s together: at one tick they end the world at every
/// start. The start comes up with every load held, a Soul outside the crews walks, and the loads come down at
/// following ticks.
#[test]
fn i9464_a_start_that_owes_more_than_the_watchdog_allows_comes_up() {
    let mut h = Held::new("owes");
    h.start(&[("WORLDD_TEST_SET_DOWN_MS", "6000")]);
    h.up();
    assert!(h.held() >= 2, "up before the loads are down");
    h.walk(6, Vec3::new(-42 * M, 0, 36 * M));
    // The gateway sends each crew's unfinished walk again after a restart: none breaks a load off that waits for its
    // turn, which would have every such load's landing worked out at one tick.
    let mut waiting = 0;
    for (n, x) in AT.iter().enumerate() {
        let mut hand = h.hand(2 * n);
        hand.crew = Some(h.crews[n]);
        hand.walk_to(h.w.ground, Vec3::new((x - 1) * M, 0, 42 * M));
        h.sequences[2 * n] = hand.sequence;
        let got = socket_end(&mut hand.s);
        println!("#9464: crew {n}'s walk: {got:?}");
        assert_eq!(got.kind, 2, "no crew walks on: {got:?}");
        waiting += usize::from(got.why.contains("the world sets it down in its turn"));
    }
    assert!(waiting > 0, "a walk came before its load's turn");
    h.all_down_and_free();
    assert!(!h.note().exists());
}

/// The same start killed part way twice: each finds less left to do, and the third finishes.
#[test]
fn i9464_a_start_ended_part_way_leaves_less_for_the_next() {
    let mut h = Held::new("part-way");
    let mut left = h.held();
    for _ in 0..2 {
        h.start(&[("WORLDD_TEST_SET_DOWN_MS", "6000")]);
        h.up();
        h.until("one more comes down", |h| h.held() < left);
        h.stop();
        let now = h.held();
        println!("#9464: {left} loads held before this start, {now} after it");
        assert!(now < left);
        left = now;
    }
    assert!(left <= 1);
    h.start(&[("WORLDD_TEST_SET_DOWN_MS", "6000")]);
    h.up();
    h.all_down_and_free();
}

/// One load never fits in the watchdog's time. The first start ends on it and says so; the next leaves it held, sets
/// the others down, and says why. Its crew asks: the world ends once more, and from then on this build refuses the ask
/// by name, across a restart with no note, and is never ended by it again. Another build tries it again.
#[test]
fn i9464_a_load_that_never_fits_ends_the_world_at_most_twice() {
    let mut h = Held::new("never");
    let slow = format!("60000@{}", replica::world_model::show(h.loads[1]));
    let env = [("WORLDD_TEST_SET_DOWN_MS", &*slow), ("WORLDD_BUILD", "one")];
    let ended = End::Ended(Some(86));
    h.start(&env);
    assert_eq!(
        h.ends(60),
        ended,
        "the watchdog still ends a tick that hangs"
    );
    assert!(h.note().exists(), "and it says on which load");

    // A start killed as soon as it has read the note leaves it for the next.
    h.start(&env);
    let read = "worldd: the run before ended itself";
    h.process.as_ref().unwrap().line(read, 60);
    h.stop();
    assert!(h.note().exists(), "the note is still there");

    h.start(&env);
    h.up();
    h.until("the other two come down", |h| h.held() == 1);
    assert!(h.is_held(1));
    h.until("the note is on the log, and gone", |h| !h.note().exists());
    let left = h
        .left(1)
        .expect("the crew's node says its load is left held");
    assert_eq!(
        (left.load, &*left.build, left.asked),
        (Some(h.loads[1]), "one", false)
    );
    h.until("health.json says so", |h| h.health_left() == Some(1));
    // A replay reads it from the inputs, not from the note.
    let records = sim::log::recover(&std::fs::read(h.w.dir.join("log")).unwrap())
        .unwrap()
        .records;
    let input = sim::recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .flat_map(|(_, i)| i)
        .filter_map(|i| match i {
            sim::recorder::Input::Edit {
                node, field, to, ..
            } if field == sim::activity::carry::F_LEFT_HELD => {
                Some((node, worldd::stalled::Left::read(&to)))
            }
            _ => None,
        })
        .next_back();
    assert_eq!(input, Some((h.crews[1], Some(left))));
    let _asked = h.ask(2, "carry:set-down", h.crews[1]);
    assert_eq!(h.ends(60), ended, "the retry its crew asks for hangs too");

    for start in ["with the note", "with the log alone"] {
        h.start(&env);
        h.up();
        h.until("the note is gone", |h| !h.note().exists());
        assert!(h.left(1).is_some_and(|l| l.asked), "{start}");
        let got = h.act(2, "carry:set-down", h.crews[1], BTreeMap::new());
        assert!(
            got.kind == 2 && got.why.starts_with(worldd::stalled::TOO_LONG),
            "refused by name, {start}: {got:?}"
        );
        assert_eq!(h.ends(18), End::Up, "never ended by it again, {start}");
        assert!(h.is_held(1));
        h.stop();
    }
    h.start(&env);
    h.up();
    let got = h.act(3, "activity:leave", h.crews[1], BTreeMap::new());
    assert_eq!(got.kind, 1, "a carrier's leave is taken: {got:?}");
    let _last = h.ask(2, "activity:leave", h.crews[1]);
    assert_eq!(h.ends(18), End::Up, "nor by its crew leaving");
    assert!(h.is_held(1), "somebody still holds it");
    h.stop();

    h.start(&[("WORLDD_BUILD", "two")]);
    h.up();
    h.until("another build sets it down", |h| h.held() == 0);
}

/// A note that does not read, one of another build, and one of a load nobody holds are said once and removed; the
/// world comes up and does what it owes.
#[test]
fn i9464_a_damaged_or_stale_note_stops_nothing() {
    let mut h = Held::new("notes");
    let id = |id: Id| {
        format!(
            "{}-{}",
            replica::encode::to_hex(&id.scope().0),
            id.counter()
        )
    };
    let note = |build: &str, crew: Id, load: Id| {
        format!(
            r#"{{"format":"souls/tick-stalled/1","build":"{build}","crew":"{}","load":"{}","at_unix_ms":7}}"#,
            id(crew),
            id(load)
        )
    };
    let env = [("WORLDD_BUILD", "one")];
    std::fs::write(h.note(), &note("one", h.crews[0], h.loads[0])[..40]).unwrap();
    h.start(&env);
    h.process
        .as_ref()
        .unwrap()
        .line("worldd: tick-stalled.json is damaged", 60);
    h.all_down_and_free();
    h.stop();
    for text in [
        note("one", h.crews[0], h.loads[0]),
        note("zero", h.crews[1], h.loads[1]),
    ] {
        std::fs::write(h.note(), text).unwrap();
        h.start(&env);
        h.process.as_ref().unwrap().line("worldd: the note of ", 60);
        h.until("the note is gone", |h| !h.note().exists());
        h.stop();
        assert_eq!(h.held(), 0);
        assert!((0..3).all(|n| h.left(n).is_none()));
    }
}
