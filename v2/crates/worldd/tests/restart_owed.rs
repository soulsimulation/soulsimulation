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

/// On main: three set-downs of 6 s each end the world at every start.
#[test]
fn i9464_main_ends_at_every_start() {
    let mut h = Held::new("main");
    for n in 0..3 {
        h.start(&[("WORLDD_TEST_SET_DOWN_MS", "6000")]);
        let end = h.ends(60);
        println!("#9464 main: start {n}: {end:?}, {} loads still held", h.held());
        assert_eq!(end, End::Ended(Some(86)));
        h.stop();
    }
    h.start(&[]);
    h.up();
    h.all_down_and_free();
}
