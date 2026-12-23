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

use worldd::stalled::Tried;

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

const CRATES: usize = 3;

/// Where crate `n` lies, m.
fn at(n: usize) -> [i64; 2] {
    let n = i64::try_from(n).unwrap();
    [-40 + 4 * (n % 5), 38 + 10 * (n / 5)]
}

fn facts(d: &Path, crates: usize) -> String {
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
            for n in 0..crates {
                let [x, z] = at(n).map(|m| m * 1000);
                rows.push(
                    json::parse(&format!(
                        r#"{{"id":"crate{n}","ref":"crate@1","def":"crate@1","parent":null,
                          "pose":[{x},0,{z},0],"scale_ppm":1000000,"name":"crate{n}",
                          "solids":[[0,0,300,1000,0,0,600,5,0]]}}"#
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
        Held::of(tag, CRATES)
    }

    fn of(tag: &str, crates: usize) -> Held {
        let d = scratch(tag);
        let text = facts(&d, crates);
        let nodes: BTreeMap<String, Id> = import_eden::load(&text)
            .unwrap()
            .nodes
            .into_iter()
            .collect();
        let w = seed_entries(
            &d,
            &text,
            2 * crates as u64 + 1,
            (-42, 35),
            Some(&d.join("entries")),
        );
        let socket = world_child::socket_dir(&d.file_name().unwrap().to_string_lossy()).join("s");
        let mut h = Held {
            sequences: vec![0; w.souls.len()],
            loads: (0..crates).map(|n| nodes[&format!("crate{n}")]).collect(),
            w,
            socket,
            process: None,
            crews: Vec::new(),
        };
        h.start(&[]);
        let [back, front] = sim::activity::carry::Load::of(&crate_entry())
            .unwrap()
            .places();
        // Many walk there together first, or the walks below take minutes.
        if crates > CRATES {
            let mut hands: Vec<Hand> = (0..2 * crates)
                .map(|i| {
                    let ([x, z], mut hand) = (at(i / 2), h.hand(i));
                    let z = z + if i % 2 == 0 { 3 } else { -3 };
                    hand.walk_to(h.w.ground, Vec3::new((x - 2) * M, 0, z * M));
                    hand
                })
                .collect();
            for (i, hand) in hands.iter_mut().enumerate() {
                socket_end(&mut hand.s);
                h.sequences[i] = hand.sequence;
            }
        }
        for n in 0..crates {
            let [x, mid] = at(n);
            for (i, z) in [(2 * n, front), (2 * n + 1, back)] {
                for dx in [-2, 0] {
                    h.walk(i, Vec3::new((x + dx) * M, 0, mid * M + z));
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
        assert_eq!(h.held(), crates, "each crew holds its crate");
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

    /// What `health.json` says of the loads left held: how many, and how many for good.
    fn health_left(&self) -> Option<[i128; 2]> {
        let text = std::fs::read_to_string(self.w.dir.join("health.json")).ok()?;
        let health = json::parse(&text).ok()?;
        let left = health.get("left_held")?;
        let int = |key: &str| match left.get(key)? {
            json::Value::Int(n) => Some(*n),
            _ => None,
        };
        Some([int("loads")?, int("for_good")?])
    }

    /// Why a leave of crew `n` waits, as the world said it on the crew.
    fn leave_waits(&self, n: usize) -> Vec<String> {
        logged(&self.w)
            .iter()
            .flat_map(|p| &p.effects)
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| {
                ev.name.as_str() == "souls:member-waiting"
                    && ev.fields.get(&1) == Some(&self.crews[n].to_value())
            })
            .filter_map(|ev| match ev.fields.get(&3) {
                Some(Value::Bytes(b)) => Some(String::from_utf8_lossy(b).into_owned()),
                _ => None,
            })
            .collect()
    }

    /// The note of a run of `build` that ended itself on crate `n`.
    fn note_of(&self, build: &str, n: usize, unix_ms: u64) -> String {
        let id = |id: Id| {
            let scope = replica::encode::to_hex(&id.scope().0);
            format!("{scope}-{}", id.counter())
        };
        format!(
            r#"{{"format":"souls/tick-stalled/1","build":"{build}","crew":"{}","load":"{}","at_unix_ms":{unix_ms}}}"#,
            id(self.crews[n]),
            id(self.loads[n])
        )
    }

    /// Two runs of build `one` have ended themselves on crate 1, the last as its crew asked, and it is up again with
    /// that crate too slow to set down.
    fn for_good(tag: &str) -> Held {
        let mut h = Held::new(tag);
        let slow = format!("60000@{}", replica::world_model::show(h.loads[1]));
        let env = [("WORLDD_TEST_SET_DOWN_MS", &*slow), ("WORLDD_BUILD", "one")];
        for unix_ms in [7, 8] {
            std::fs::write(h.note(), h.note_of("one", 1, unix_ms)).unwrap();
            h.start(&env);
            h.up();
            h.until("the note is gone", |h| !h.note().exists());
            if unix_ms == 7 {
                h.stop();
            }
        }
        h.until("the other two come down", |h| h.held() == 1);
        assert_eq!(h.left(1).map(|l| l.tried), Some(Tried::Asked));
        h.until("health.json counts it", |h| h.health_left() == Some([1, 1]));
        h
    }

    /// How far Soul `i`'s body had moved, µm on the plan, when each crate was let go for the last time, in the log's
    /// order.
    fn moved_when_let_go(&self, i: usize) -> Vec<i64> {
        use replica::effects::{Body, TransferRec};
        let body = body_of(&self.w, self.w.souls[i]);
        let (mut first, mut moved) = (None, 0);
        let mut at = BTreeMap::new();
        for (k, part) in logged(&self.w).iter().enumerate() {
            for e in &part.effects {
                if let Body::Transfer(TransferRec::Leave { node, .. }) = &e.body
                    && self.loads.contains(node)
                {
                    at.insert(*node, (k, moved));
                }
            }
            let Some(Value::Array(rows)) = part.rest.get(&worldd::answers::BODIES) else {
                continue;
            };
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if b == body {
                    let p = pose.position;
                    let from = *first.get_or_insert(p);
                    moved = (p.x - from.x).abs().max((p.z - from.z).abs());
                }
            }
        }
        assert_eq!(at.len(), self.loads.len(), "each crate was let go");
        let mut at: Vec<_> = at.into_values().collect();
        at.sort();
        at.into_iter().map(|(_, moved)| moved).collect()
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
            let [x, z] = at(i / 2);
            let z = if i % 2 == 0 { z + 4 } else { z - 4 };
            self.walk(i, Vec3::new((x - 1) * M, 0, z * M));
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
    // All asked at once, before any is answered: the free Soul's walk goes on through the set-downs, and a crew asked
    // only at its end can find every load down.
    let mut free = h.hand(6);
    let late = std::env::var_os("PLANT_LATE").is_some();
    if !late {
        free.walk_to(h.w.ground, Vec3::new(-42 * M, 0, 36 * M));
    }
    h.sequences[6] = free.sequence;
    // The gateway sends each crew's unfinished walk again after a restart: none takes a load that waits for its turn out
    // of the restart's hands, and each is answered why (#5665).
    let mut asked = Vec::new();
    for n in 0..CRATES {
        let [x, _] = at(n);
        let mut hand = h.hand(2 * n);
        hand.crew = Some(h.crews[n]);
        hand.walk_to(h.w.ground, Vec3::new((x - 1) * M, 0, 42 * M));
        h.sequences[2 * n] = hand.sequence;
        asked.push(hand);
    }
    let mut waiting = 0;
    for (n, mut hand) in asked.into_iter().enumerate() {
        let got = socket_end(&mut hand.s);
        println!("#9464: crew {n}'s walk: {got:?}");
        assert_eq!(got.kind, 2, "no crew walks on: {got:?}");
        waiting += usize::from(got.why.contains("is to be set down by the world"));
    }
    if late {
        h.until("PLANT_LATE", |h| h.held() == 0);
        free.walk_to(h.w.ground, Vec3::new(-42 * M, 0, 36 * M));
        h.sequences[6] = free.sequence;
    }
    let got = socket_end(&mut free.s);
    assert_eq!(got.kind, 1, "the free Soul's walk: {got:?}");
    assert!(waiting > 0, "a walk came while its load was held");
    h.all_down_and_free();
    // The free Soul was not kept waiting for the loads: it had walked before the last was let go.
    let moved = h.moved_when_let_go(6);
    println!("#9464: the free Soul had moved {moved:?} um as each crate was let go");
    assert!(
        moved.last() > Some(&100_000),
        "it walks while loads are held: {moved:?}"
    );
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
        (left.load, &*left.build, left.tried),
        (Some(h.loads[1]), "one", Tried::No)
    );
    h.until("health.json says so", |h| h.health_left() == Some([1, 0]));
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
        assert!(
            h.left(1).is_some_and(|l| l.tried == Tried::Asked),
            "{start}"
        );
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
    let env = [("WORLDD_BUILD", "one")];
    std::fs::write(h.note(), &h.note_of("one", 0, 7)[..40]).unwrap();
    h.start(&env);
    h.process
        .as_ref()
        .unwrap()
        .line("worldd: tick-stalled.json is damaged", 60);
    h.all_down_and_free();
    h.stop();
    for text in [h.note_of("one", 0, 7), h.note_of("zero", 1, 7)] {
        std::fs::write(h.note(), text).unwrap();
        h.start(&env);
        h.process.as_ref().unwrap().line("worldd: the note of ", 60);
        h.until("the note is gone", |h| !h.note().exists());
        h.stop();
        assert_eq!(h.held(), 0);
        assert!((0..3).all(|n| h.left(n).is_none()));
    }
}

/// The last holder of a load held for good is no captive: its leave has the set-down worked out beside the clock. Too
/// slow there, the world goes on, the load is held and the leave waits, across a restart too; once it is quick, the
/// same build sets the load down and the leave that waited is done.
#[test]
fn i9464_the_last_holder_of_a_load_held_for_good_is_let_go_once_it_can_be_set_down() {
    let mut h = Held::for_good("last-holder");
    let got = h.act(2, "carry:set-down", h.crews[1], BTreeMap::new());
    assert!(
        got.kind == 2 && got.why.contains("next: activity:leave"),
        "the refusal says what will end it: {got:?}"
    );
    let got = h.act(3, "activity:leave", h.crews[1], BTreeMap::new());
    assert_eq!(got.kind, 1, "one of two is let go at once: {got:?}");
    let _last = h.ask(2, "activity:leave", h.crews[1]);
    assert_eq!(h.ends(18), End::Up, "the trial holds up nobody");
    h.walk(6, Vec3::new(-42 * M, 0, 36 * M));
    assert!(h.is_held(1), "never set down unseen");
    let said = h.leave_waits(1);
    assert!(
        said.len() == 1
            && [
                "ended the world",
                "another build of the world starts",
                "life:leave"
            ]
            .iter()
            .all(|w| said[0].contains(w)),
        "why the leave waits and what ends it, once: {said:?}"
    );
    h.stop();

    // What made it slow is over: the build is the same, and nobody asks again.
    h.start(&[("WORLDD_BUILD", "one")]);
    h.up();
    let since = Instant::now();
    h.until("it is set down", |h| h.held() == 0);
    println!(
        "#9464: down {} ms after the start",
        since.elapsed().as_millis()
    );
    std::thread::sleep(Duration::from_secs(3));
    let (parent, _, at) = where_is(&h.w, h.loads[1]);
    assert_eq!(parent, Some(h.w.ground));
    assert!(at.y.abs() < 1000, "it rests on the ground: {at:?}");
    h.walk(2, Vec3::new(-37 * M, 0, 42 * M));
    let records = sim::log::recover(&std::fs::read(h.w.dir.join("log")).unwrap())
        .unwrap()
        .records;
    let fits = sim::recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .flat_map(|(_, i)| i)
        .any(|i| {
            matches!(&i, sim::recorder::Input::Edit { field, to, .. }
                if *field == sim::activity::carry::F_LEFT_HELD
                    && worldd::stalled::Left::read(to).is_some_and(|l| l.tried == Tried::Fits))
        });
    assert!(fits, "a replay sets it down at the same tick with no trial");
}

/// A body that leaves the world while it holds such a load is let go at once, first one of the two and then the last.
/// The load is left where they held it, out of the crew (#7270), and nothing works it out on the clock, then or at
/// the next start.
#[test]
fn i9464_a_body_that_leaves_the_world_with_a_load_held_for_good_is_let_go() {
    let mut h = Held::for_good("retired");
    let before = where_is(&h.w, h.loads[1]);
    for i in [3, 2] {
        let mut hand = h.hand(i);
        hand.send_to("life:leave", None, BTreeMap::new());
        h.sequences[i] = hand.sequence;
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "Soul {i} leaves the world: {got:?}");
        assert_eq!(h.is_held(1), i == 3, "the other still holds it");
    }
    assert_eq!(h.ends(18), End::Up, "and the world goes on");
    let after = where_is(&h.w, h.loads[1]);
    println!("#9464: held {before:?}, left {after:?}");
    assert_eq!(after.0, Some(h.w.ground));
    h.until("health.json counts none", |h| {
        h.health_left().is_none_or(|n| n == [0, 0])
    });
    h.stop();
    let slow = format!("60000@{}", replica::world_model::show(h.loads[1]));
    h.start(&[("WORLDD_TEST_SET_DOWN_MS", &*slow), ("WORLDD_BUILD", "one")]);
    h.up();
    h.walk(6, Vec3::new(-42 * M, 0, 36 * M));
    assert_eq!(h.ends(18), End::Up);
    assert_eq!(where_is(&h.w, h.loads[1]), after, "nothing moves it");
}

/// #9493: one whose client is lost holds on to such a load, as its body stays: nothing works it out on the clock, and it
/// is not left in the air with nobody.
#[test]
fn i9493_a_lost_client_holds_on_to_a_load_held_for_good() {
    let mut h = Held::for_good("lost");
    h.stop();
    let slow = format!("60000@{}", replica::world_model::show(h.loads[1]));
    h.start(&[
        ("WORLDD_TEST_SET_DOWN_MS", &*slow),
        ("WORLDD_BUILD", "one"),
        ("WORLDD_GONE_AFTER_MS", "1500"),
    ]);
    h.up();
    let before = where_is(&h.w, h.loads[1]);
    let mut socket = connect_socket(&h.socket);
    let rows: Vec<(String, bool)> = (h.w.souls.iter().enumerate())
        .map(|(i, s)| {
            let scope = replica::encode::to_hex(&s.scope().0);
            (
                format!("soul-{scope}-{}", s.counter()),
                ![2, 3].contains(&i),
            )
        })
        .collect();
    let frame = worldd::away::frame(&rows, true);
    let long = u32::try_from(frame.len()).unwrap();
    socket.write_all(&long.to_be_bytes()).unwrap();
    socket.write_all(&frame).unwrap();
    assert_eq!(h.ends(18), End::Up, "nothing is worked out on the clock");
    assert!(h.is_held(1), "somebody still holds it");
    assert_eq!(where_is(&h.w, h.loads[1]), before);
    assert_eq!(h.health_left(), Some([1, 1]));
}

/// How long the last of twenty crews waits, its walk refused, for its load to be set down after a restart.
#[test]
#[ignore = "a measurement"]
fn i9464_measure_twenty_crews_after_a_restart() {
    let mut h = Held::of("twenty", 20);
    h.start(&[]);
    h.up();
    let since = Instant::now();
    let mut down = vec![None; h.loads.len()];
    while down.iter().any(Option::is_none) && since.elapsed() < Duration::from_secs(200) {
        let copy = served_copy(&h.w).0;
        for (n, at) in down.iter_mut().enumerate() {
            let parent = copy.tree().handle(h.loads[n]);
            let parent = parent
                .and_then(|x| copy.tree().node(x))
                .and_then(|x| x.parent());
            if at.is_none() && parent != Some(h.crews[n]) {
                *at = Some(since.elapsed().as_millis());
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("#9464: ms from listening until each load lies: {down:?}");
    assert!(down.iter().all(Option::is_some));
}
