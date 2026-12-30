//! #6995 and #6821, served: Souls standing in a raised place step down from it after the world restarts, as they do
//! before. A stage (the shipped entry `content/kinds/floors/stage.json`, its spots 0.94 m up, their stand points at its
//! steps) on N2's test world, `worldd seed` with that entry, `worldd serve`, and Souls on the world's socket (I1's
//! framing, as the gateway speaks to it; the client helpers are copied from `tests/eden.rs`). Three Souls step up, the
//! world is stopped and served again on the same folder, and each steps down and stands on the ground.
//!
//! What a restart did before: it added each of the three standing at its spot's stand point (the steps), handed it
//! back into its spot and left its mark among the near at the steps (#6995), so every rise from the stage found its
//! landing taken; and the stage's own boxes were read with the bodies held in its spots, which its rows give no point
//! for, so it had none and no step off its deck was a way out (#6821). The step down was refused `off-surface`.
//! A second test (#8827) sets a thing down from such a spot. Another (#10108) gives the world a release's entries, one of
//! which moves its seats no more.
//! Needs no Eden facts: `cargo test -p worldd --test stage_restart`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use replica::effects::{Actor, Body, Change, Part, TransferRec};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::pose::{Quat, Vec3};
use replica::rules::json::{self, Value as Json};
use sim::controller::Stance;
use worldd::answers::{self, JOIN};

mod world_child;
use world_child::SpawnWorld;

/// Where the stage stands on the test world's open ground, mm, and where Souls are born, m (`slot_exits`' own).
const AT: [i64; 2] = [0, -6_000];
const BORN: &str = "-4,14";
/// Where a piste lies, mm: bare ground with nothing in its middle, its places 4 m and more from there.
const PISTE: [i64; 2] = [-9_000, 14_000];
/// Where the piste's entry has its place `side_a_3`, mm, from the piste.
const SIDE: [i64; 2] = [-800, -4_200];
/// How far a spot `next_to` a bowl is from the bowl's middle, mm: half a bowl and the words' own gap.
const BESIDE: i64 = 680;
/// Where a second stage stands, mm, turned a quarter round.
const TURNED: [i64; 2] = [12_000, 8_000];
/// Where the balloon is moored, mm.
const BALLOON: [i64; 2] = [2_000, 19_000];
/// Where the carousel, the big wheel and the cable car stand, mm: the cable car's valley station 5 m west of its
/// origin and 59.8 m north, by the Souls' birth; its mountain station 5 m east and 59.5 m south.
const CAROUSEL: [i64; 2] = [14_000, 22_000];
const WHEEL: [i64; 2] = [8_000, -16_000];
const CABLE: [i64; 2] = [-22_000, -44_000];
/// The things of this world: each one's name, its kind, where it stands, mm, and its turn, mdeg. Two bowls mark a spot
/// each, the one where the piste's place is and the one at the piste's own origin, for a Soul north of it.
/// A last bowl lies south of the cable car's mountain station, so the open ground reaches the station (the ground is
/// cut over the box of what stands on it).
const THINGS: [(&str, &str, [i64; 2], i64); 13] = [
    ("stage", "stage", AT, 0),
    ("stage_turned", "stage", TURNED, 90_000),
    ("bowl", "bowl", [-2_500, 13_000], 0),
    ("bowl_2", "bowl", [-2_500, 12_000], 0),
    ("bowl_3", "bowl", [-2_500, 11_000], 0),
    ("piste", "petanque_piste", PISTE, 0),
    (
        "by_side",
        "bowl",
        [PISTE[0] + SIDE[0], PISTE[1] + SIDE[1] - BESIDE],
        0,
    ),
    ("by_middle", "bowl", [PISTE[0], PISTE[1] - BESIDE], 0),
    ("balloon", "balloon", BALLOON, 0),
    ("carousel", "carousel", CAROUSEL, 0),
    ("big_wheel", "big_wheel", WHEEL, 0),
    ("cable_car", "cable_car", CABLE, 0),
    (
        "bowl_far",
        "bowl",
        [CABLE[0] + 5_000, CABLE[1] - 59_500 - 6_000],
        0,
    ),
];
/// How many Souls step up.
const UP: u64 = 3;
/// The stage's deck as a box, mm: half its width and depth, and its height (Eden's festival stage's, as its facts
/// give it: 7.94 by 4.94 m, 0.94 m up). Its spots are on it; its steps' stand points are 0.83 m off its front.
const DECK_X: i64 = 3_970;
const DECK_Z: i64 = 2_470;
const DECK_Y: i64 = 940;

fn name(s: &str) -> Name {
    Name::new(s).unwrap()
}

/// The world's tick, µs (`answers::Config`'s default).
const TICK_US: i64 = 50_000;

/// #6999: the clock of a world served by [`serve_clocked`]: its ticks run only when the test asks, each after every
/// intent sent has reached it, so an act lands on the tick the test means however slow the machine is.
struct Clock {
    s: UnixStream,
    /// The tick the world stands at.
    tick: i64,
    /// The intents sent to the world, on any connection.
    sent: u64,
    /// The intents answered, receipt or refusal: (the Soul's id, encoded; its sequence).
    answered: BTreeSet<(Vec<u8>, u64)>,
}

impl Clock {
    /// The clock of the world in `dir`, and where it stands.
    fn connect(dir: &Path) -> Clock {
        let s = UnixStream::connect(dir.join("gateway.clock")).expect("the test clock's socket");
        // Only so that a run that never comes back fails by name.
        s.set_read_timeout(Some(Duration::from_secs(300))).unwrap();
        let mut c = Clock {
            s,
            tick: 0,
            sent: 0,
            answered: BTreeSet::new(),
        };
        c.ask(i64::MIN);
        c
    }

    /// The world's time at the tick it stands at, µs.
    fn at(&self) -> i64 {
        self.tick * TICK_US
    }

    /// One tick on.
    fn run(&mut self) {
        self.ask(self.tick + 1);
    }

    /// On to world time `at`, µs, half a minute of it at a time.
    fn run_to(&mut self, at: i64) {
        while self.at() < at {
            self.ask((at / TICK_US).min(self.tick + 30_000_000 / TICK_US));
        }
    }

    /// Runs the world to tick `to` (none when it stands there or past it) and notes the intents answered
    /// (`serve::test_clock_listen` gives the bytes).
    fn ask(&mut self, to: i64) {
        fn take<const N: usize>(s: &mut UnixStream) -> [u8; N] {
            let mut b = [0u8; N];
            s.read_exact(&mut b).expect("the test clock's answer");
            b
        }
        let mut ask = to.to_be_bytes().to_vec();
        ask.extend(self.sent.to_be_bytes());
        self.s.write_all(&ask).expect("the test clock asked");
        self.tick = i64::from_be_bytes(take(&mut self.s));
        let _state: [u8; 32] = take(&mut self.s);
        let reached = u64::from_be_bytes(take(&mut self.s));
        assert_eq!(reached, self.sent, "every intent sent reached the world");
        for _ in 0..u32::from_be_bytes(take(&mut self.s)) {
            let mut f = vec![0u8; u32::from_be_bytes(take(&mut self.s)) as usize];
            self.s.read_exact(&mut f).expect("an answer");
            let Value::Map(f) = decode(&f).unwrap().value else {
                continue;
            };
            let Some(Value::Map(a)) = f.get(&2) else {
                continue;
            };
            if let (Some(Value::Map(who)), Some(Value::Uint(seq)), Some(Value::Uint(1 | 2))) =
                (a.get(&1), a.get(&2), a.get(&3))
                && let Some(id) = who.get(&2)
            {
                self.answered.insert((encode(id).unwrap(), *seq));
            }
        }
    }

    /// Runs the world tick by tick until `soul`'s intent `seq`, just sent, is answered.
    fn answer(&mut self, soul: Id, seq: u64) {
        self.sent += 1;
        let (key, from) = ((encode(&soul.to_value()).unwrap(), seq), self.tick);
        while !self.answered.contains(&key) {
            assert!(
                self.at() - from * TICK_US < 90_000_000,
                "intent {seq} answered within 90 s of world time"
            );
            self.run();
        }
    }
}

/// The world's end of the gateway's socket, as one Soul; the last, the clock of a world served by [`serve_clocked`].
struct Client(UnixStream, Id, u64, Scope, i64, Option<Arc<Mutex<Clock>>>);

impl Client {
    fn act(
        &mut self,
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) -> Result<Vec<u64>, String> {
        self.act_said(verb, target, parameters).map_err(|(n, _)| n)
    }

    /// [`Client::act`], a refusal with its words.
    fn act_said(
        &mut self,
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
    ) -> Result<Vec<u64>, (String, String)> {
        self.2 += 1;
        let i = Intent {
            actor: Actor::Soul(self.1),
            verb: name(verb),
            target: target.map(Target::Node),
            parameters,
            sequence: self.2,
            basis: Version {
                lineage: self.3,
                zone: Id::new(self.3, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: match &self.5 {
                Some(c) => c.lock().unwrap().at(),
                None => answers::now() + self.4,
            } + 120_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&i.to_value()).unwrap();
        self.0
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        self.0.write_all(&bytes).unwrap();
        if let Some(c) = &self.5 {
            c.lock().unwrap().answer(self.1, self.2);
        }
        // A progress answer (C20) comes before the act's own answer: read past.
        let a = loop {
            let mut len = [0u8; 4];
            self.0.read_exact(&mut len).expect("an answer");
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            self.0.read_exact(&mut frame).unwrap();
            let Value::Map(mut m) = decode(&frame).unwrap().value else {
                panic!("a frame")
            };
            let Some(Value::Map(a)) = m.remove(&2) else {
                panic!("an answer")
            };
            match (a.get(&3), a.get(&answers::LEFT)) {
                (Some(Value::Uint(3)), Some(Value::Uint(_))) => {}
                _ => break a,
            }
        };
        match (a.get(&3), a.get(&5), a.get(&4)) {
            (Some(Value::Uint(1)), Some(Value::Array(e)), _) => Ok(e
                .iter()
                .map(|v| if let Value::Uint(n) = v { *n } else { 0 })
                .collect()),
            (Some(Value::Uint(2)), _, Some(Value::Text(t))) => {
                let said = match a.get(&8) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    _ => String::new(),
                };
                // #8833: its place to stand, the fact beside the words (field 9), when it carries one.
                let stand = a.get(&9).map(|v| {
                    replica::intents::Stand::from_value(v)
                        .unwrap_or_else(|| panic!("field 9 is a place to stand: {v:?}"))
                });
                STAND.with(|s| s.set(stand));
                Err((t.as_str().to_owned(), said))
            }
            other => panic!("an answer: {other:?}"),
        }
    }
}

thread_local! {
    /// #8833: the place to stand the last refusal carried, if it carried one.
    static STAND: std::cell::Cell<Option<replica::intents::Stand>> = const { std::cell::Cell::new(None) };
}

struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// How far the clock of the world in `dir` is stepped, µs: what the file `step` beside it says, else not at all.
fn step(dir: &Path) -> i64 {
    let said = std::fs::read_to_string(dir.with_file_name("step"));
    said.map_or(0, |s| s.parse().expect("a step"))
}

/// Soul `n` on the world's socket in `dir`, its last sequence `seq`.
fn connect(dir: &Path, n: u64, seq: u64, lineage: Scope) -> Client {
    let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(90))).unwrap();
    let soul = Id::new(Scope([0xc1; 16]), n).unwrap();
    Client(s, soul, seq, lineage, step(dir), None)
}

/// The wheel among `entries` stands three minutes at each step, as a ride that says nothing of it does: a restart takes
/// longer than its own stop (#11813).
fn stands_long(entries: &Path) {
    let wheel = entries.join("big_wheel.json");
    let text = std::fs::read_to_string(&wheel).unwrap();
    let long = text.replace(r#""stands_ms": 10000,"#, "");
    assert_ne!(long, text, "the wheel's own stop");
    std::fs::write(&wheel, long).unwrap();
}

/// N2's test world with the stage at [`AT`], as facts, without the things named in `skip`; the stage's and the body's
/// entries copied, as shipped, to `entries`.
fn facts_without(entries: &Path, skip: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::create_dir_all(entries).unwrap();
    for (from, to) in [
        ("body/humanoid.json", "humanoid.json"),
        ("floors/stage.json", "stage.json"),
        ("kitchen/bowl.json", "bowl.json"),
        ("play/petanque_piste.json", "petanque_piste.json"),
        ("rides/balloon.json", "balloon.json"),
        ("rides/carousel.json", "carousel.json"),
        ("rides/big_wheel.json", "big_wheel.json"),
        ("rides/cable_car.json", "cable_car.json"),
    ] {
        std::fs::copy(root.join(from), entries.join(to)).expect("a shipped entry");
    }
    stands_long(entries);
    let mut f = json::parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    for (key, value) in top.iter_mut() {
        match (key.as_str(), value) {
            ("kinds", Json::Arr(a)) => {
                a.extend(["stage", "bowl", "petanque_piste", "balloon", "carousel", "big_wheel", "cable_car"].iter().zip(0..).map(|(k, n)| {
                    json::parse(&format!(
                        r#"{{"ref":"core-{k}@1","hash":"{:064x}","name":"core:{k}","form":"point","layer":"solid","door":false,"mesh":false,"slots":1}}"#,
                        0x6995_0000 + n
                    ))
                    .unwrap()
                }))
            }
            ("things", Json::Arr(a)) => {
                let deck = format!("[[0,0,{DECK_X},{DECK_Z},0,0,{DECK_Y},0,0]]");
                a.extend(THINGS.iter().filter(|t| !skip.contains(&t.0)).map(|(id, k, [x, z], yaw)| {
                    let solids = match *k {
                        "stage" => deck.as_str(),
                        "bowl" => "[[0,0,80,80,0,0,60,0,0]]",
                        _ => "[]",
                    };
                    json::parse(&format!(
                        r#"{{"id":"{id}","def":"core-{k}@1","ref":"core-{k}@1","parent":null,"pose":[{x},0,{z},{yaw}],"world":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":{solids}}}"#
                    ))
                    .unwrap()
                }));
            }
            _ => {}
        }
    }
    f.to_json()
}

/// `worldd serve` on `dir`, once it listens.
fn serve(dir: &Path) -> Served {
    serve_env(dir, &[])
}

/// [`serve`] on a clock the test moves ([`Clock`]), for a world never served before: it starts at tick 0.
fn serve_clocked(dir: &Path) -> (Served, Arc<Mutex<Clock>>) {
    let served = serve_env(dir, &[("WORLDD_TEST_CLOCK", "1")]);
    (served, Arc::new(Mutex::new(Clock::connect(dir))))
}

/// The runs of the seats of `ride`, by seat, once the world in `dir` on `clock` has written them.
fn seat_runs(dir: &Path, clock: &Mutex<Clock>, ride: Id) -> BTreeMap<u64, sim::courses::Table> {
    use replica::schedule::{F_SEAT_COURSES, course::Course};
    while clock.lock().unwrap().at() < 30_000_000 {
        if let Some(Value::Map(m)) = last_set(dir, ride, F_SEAT_COURSES) {
            let table = |v| Course::read(v).expect("a run").load().expect("it loads");
            return m.iter().map(|(k, v)| (*k, table(v))).collect();
        }
        clock.lock().unwrap().run();
    }
    panic!("the ride's runs written");
}

/// [`serve`] with `envs` too.
fn serve_env(dir: &Path, envs: &[(&str, &str)]) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .envs(envs.iter().copied())
        .args(["serve", "--dir"])
        .arg(dir)
        .env("WORLDD_TEST_CLOCK_STEP", dir.with_file_name("step"))
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    assert!(line.contains("listening "), "the world listens");
    // Its stdout stays read (#3825).
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    served
}

/// Each body's last logged frame (node and slot), height and stance in the world's log in `dir`.
fn last_rows(dir: &Path) -> BTreeMap<Id, (Id, Option<u64>, i64, Option<Stance>)> {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut out = BTreeMap::new();
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        if let Some(Value::Array(rows)) = Part::read(&r).unwrap().rest.get(&answers::BODIES) {
            for row in rows {
                if let Some((id, pose, stance)) = worldd::bodies::read_row(row) {
                    out.insert(
                        id,
                        (pose.frame.node, pose.frame.slot, pose.position.y, stance),
                    );
                }
            }
        }
    }
    out
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("stage-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The test world seeded in `d`: its folder, its lineage and its things by name.
fn seeded(d: &Path) -> (PathBuf, Scope, BTreeMap<String, Id>) {
    seeded_without(d, &[])
}

/// [`seeded`] without the things named in `skip`.
fn seeded_without(d: &Path, skip: &[&str]) -> (PathBuf, Scope, BTreeMap<String, Id>) {
    seeded_from(d, facts_without(&d.join("entries"), skip), skip)
}

/// The world of the facts `text`, without the things named in `skip`, and the entries in `d`, seeded there.
fn seeded_from(d: &Path, text: String, skip: &[&str]) -> (PathBuf, Scope, BTreeMap<String, Id>) {
    let path = d.join("facts.json");
    std::fs::write(&path, &text).unwrap();
    let im = import_eden::load(&text).expect("the facts load");
    let dir = d.join("w");
    let seeded = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["seed", "--facts"])
        .arg(&path)
        .arg("--dir")
        .arg(&dir)
        .arg("--entries")
        .arg(d.join("entries"))
        .args(["--souls", "0", "--at", BORN])
        .output()
        .unwrap();
    assert!(
        seeded.status.success(),
        "{}",
        String::from_utf8_lossy(&seeded.stderr)
    );
    let names = THINGS
        .iter()
        .map(|t| t.0)
        .filter(|t| !skip.contains(t))
        .chain(["ground"]);
    let things = names.map(|k| (k.to_owned(), im.nodes[k])).collect();
    (dir, im.nodes["world"].scope(), things)
}

/// Where the log in `dir` last put `node`: what it is in or on, and its place there.
fn last_put(dir: &Path, node: Id) -> Option<(Id, Vec3)> {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut out = None;
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        for e in Part::read(&r).unwrap().effects {
            match e.body {
                Body::Changes(cs) => {
                    for c in cs {
                        match c.change {
                            Change::Reparent { node: n, pose, .. } if n == node => {
                                out = Some((pose.frame.node, pose.position));
                            }
                            _ => {}
                        }
                    }
                }
                Body::Transfer(TransferRec::Leave { node: n, pose, .. }) if n == node => {
                    out = Some((pose.frame.node, pose.position));
                }
                _ => {}
            }
        }
    }
    out
}

/// `bowl` as the one thing a pick-up names.
fn item(bowl: Id) -> BTreeMap<u64, Value> {
    let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), bowl.to_value()]);
    BTreeMap::from([(1, Value::Array(vec![thing]))])
}

/// A set-down's `here`.
fn here() -> BTreeMap<u64, Value> {
    BTreeMap::from([(1, Value::Text(name("place:here")))])
}

/// Soul `n` born in the world in `dir`, with its body.
fn born(dir: &Path, n: u64, lineage: Scope) -> (Client, Id) {
    born_on(dir, n, lineage, None)
}

/// `soul` gets on `ride`. Told that its seats are away, it waits as long as it is told and asks again: a merry-go-round
/// stands for half a minute and then goes round for as long (#11280). Any other refusal fails.
fn gets_on(soul: &mut Client, ride: Id, clock: &Mutex<Clock>) {
    let from = clock.lock().unwrap().at();
    while let Err((r, said)) = soul.act_said("eden:board", Some(ride), BTreeMap::new()) {
        let now = clock.lock().unwrap().at();
        println!("#11280 not aboard yet at {now}: {r}: {said}");
        assert_eq!(r, "boarding-frame-away", "aboard {ride:?}: {said}");
        assert!(now - from < 180_000_000, "aboard {ride:?}: {said}");
        let s = away_for(&said).unwrap_or_else(|| panic!("no seconds in: {said}"));
        clock.lock().unwrap().run_to(now + s * 1_000_000);
    }
}

/// In how many seconds a ride that is away is back, from the refusal's words: "in 30 s".
fn away_for(said: &str) -> Option<i64> {
    let words: Vec<&str> = said.split_whitespace().collect();
    let at = |w: &[&str]| w[0] == "in" && w[2].trim_end_matches(';') == "s";
    words.windows(3).find(|w| at(w))?[1].parse().ok()
}

/// [`born`], in a world on `clock` when there is one.
fn born_on(dir: &Path, n: u64, lineage: Scope, clock: Option<&Arc<Mutex<Clock>>>) -> (Client, Id) {
    let had: Vec<Id> = last_rows(dir).into_keys().collect();
    let mut s = connect(dir, n, 0, lineage);
    s.5 = clock.cloned();
    s.act(JOIN, None, BTreeMap::new()).expect("born");
    let rows = last_rows(dir);
    let body = rows.keys().find(|b| !had.contains(b)).expect("its body");
    (s, *body)
}

/// #8827: a Soul standing in a spot of a stage puts down what it holds right in front of where it stands. The stage
/// lists no point for its spots, so the Soul's place is its entry's: the spot is 3.6 m from the stage's own origin,
/// further than a body reaches. So on a stage turned a quarter round. Before, every set-down there was refused
/// `setdown.frame`.
#[test]
fn i8827_a_soul_in_a_place_its_thing_lists_no_point_for_sets_a_thing_down() {
    let d = scratch("i8827");
    let (dir, lineage, things) = seeded(&d);
    let served = serve(&dir);
    let entry = std::fs::read_to_string(d.join("entries/stage.json")).unwrap();
    let entry = json::parse(&entry).unwrap();
    for (n, stage, at, yaw, bowl) in [
        (1, "stage", AT, 0, "bowl"),
        (2, "stage_turned", TURNED, 90_000, "bowl_2"),
    ] {
        let (stage, bowl) = (things[stage], things[bowl]);
        let (mut soul, body) = born(&dir, n, lineage);
        soul.act("eden:pick_up", Some(body), item(bowl))
            .expect("the bowl in hand");
        soul.act("eden:step_up", Some(stage), BTreeMap::new())
            .expect("up on the stage");
        let (node, slot, ..) = last_rows(&dir)[&body];
        assert_eq!(node, stage);
        let slot = usize::try_from(slot.expect("in a spot")).unwrap();
        let down = soul.act("hands:set-down", Some(bowl), here());
        println!("#8827 turned {yaw}, in spot {slot}: {down:?}");
        down.expect("put down from the spot");
        let (on, p) = last_put(&dir, bowl).expect("it was put somewhere");
        assert_eq!(on, things["ground"], "on the ground in front");
        // How far the bowl is from each spot, mm, nearest first.
        let turn = Quat::from_yaw_mdeg(yaw).unwrap();
        let mut off: Vec<(i64, usize)> = (1..)
            .zip(entry.get("slots").and_then(Json::obj).expect("its spots"))
            .map(|(k, (_, spot))| {
                let Some([Json::Int(x), _, Json::Int(z)]) = spot.get("at_mm").and_then(Json::arr)
                else {
                    panic!("the spot's point")
                };
                let spot = Vec3::new(*x as i64 * 1000, 0, *z as i64 * 1000);
                let s = turn.rotate(spot).unwrap();
                let [dx, dz] = [
                    p.x / 1000 - at[0] - s.x / 1000,
                    p.z / 1000 - at[1] - s.z / 1000,
                ];
                ((dx * dx + dz * dz).isqrt(), k)
            })
            .collect();
        off.sort_unstable();
        println!("#8827 at {p:?}, from the spots {:?}", &off[..3]);
        assert_eq!(off[0].1, slot, "in front of the Soul and of nobody else");
        assert!(off[0].0 < 1_200, "{} mm from the Soul", off[0].0);
        assert!(off[1].0 > 1_300, "a next spot would be told apart: {off:?}");
    }
    // What one holds as it leaves is put at the same point, on the stage (#8813).
    let (stage, bowl) = (things["stage_turned"], things["bowl_3"]);
    let (mut soul, body) = born(&dir, 3, lineage);
    soul.act("eden:pick_up", Some(body), item(bowl))
        .expect("the bowl in hand");
    soul.act("eden:step_up", Some(stage), BTreeMap::new())
        .expect("up on the stage");
    let slot = last_rows(&dir)[&body].1.expect("in a spot");
    soul.act(answers::LEAVE, None, BTreeMap::new())
        .expect("it leaves");
    let spots = entry.get("slots").and_then(Json::obj).expect("its spots");
    let spot = spots[usize::try_from(slot).unwrap() - 1].1.get("at_mm");
    let Some([Json::Int(x), _, Json::Int(z)]) = spot.and_then(Json::arr) else {
        panic!("the spot's point")
    };
    let (on, p) = last_put(&dir, bowl).expect("it was put somewhere");
    println!("#8827 left from spot {slot} at ({x}, {z}) mm: {p:?}");
    assert_eq!(on, stage);
    let off = [p.x / 1000 - *x as i64, p.z / 1000 - *z as i64];
    assert!(off.iter().all(|o| o.abs() < 50), "in its spot: {off:?}");
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
}

/// What the log in `dir` last set field `f` of `node` to.
fn last_set(dir: &Path, node: Id, f: u64) -> Option<Value> {
    sets(dir, node, f).pop().flatten()
}

/// What the log in `dir` said of field `f` of `node`, each time it did, first to last.
fn sets(dir: &Path, node: Id, f: u64) -> Vec<Option<Value>> {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut out = Vec::new();
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        for e in Part::read(&r).unwrap().effects {
            let Body::Changes(cs) = e.body else { continue };
            for c in cs {
                match c.change {
                    Change::Set {
                        node: n, field, to, ..
                    } if (n, field) == (node, f) => out.push(Some(to)),
                    Change::Create {
                        node: n, fields, ..
                    } if n == node => out.push(fields.get(&f).cloned()),
                    _ => {}
                }
            }
        }
    }
    out
}

/// The world in `dir`, stopped, opens next with the entries of `d` as `change` leaves a copy of them, as at a release:
/// what the staging said.
fn released(d: &Path, dir: &Path, change: impl Fn(&Path)) -> String {
    let release = d.join("release");
    std::fs::create_dir_all(&release).unwrap();
    for f in std::fs::read_dir(d.join("entries")).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), release.join(f.file_name())).unwrap();
    }
    change(&release);
    let staged = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["entries", "stage", "--dir"])
        .arg(dir)
        .arg("--kinds")
        .arg(&release)
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&staged.stdout).into_owned();
    assert!(staged.status.success(), "{log}");
    supervisor::deploy::swap_entries(dir, true).unwrap();
    log
}

/// #10108: a release's entry that moves a ride's seats no more takes their courses off the ride at the next start: the
/// cable car's go, the carousel's stay as they are, and a start after that writes neither again.
///
/// Main before this: the cable car keeps the courses its old entry gave it, so whoever reads the world finds its seats
/// and their riders on their way while the world has them stand.
#[test]
fn i10108_seats_a_new_entry_no_longer_moves_lose_their_courses() {
    use replica::schedule::F_SEAT_COURSES;
    let d = scratch("i10108");
    let (dir, lineage, things) = seeded(&d);
    let (car, carousel) = (things["cable_car"], things["carousel"]);
    let said = |ride| sets(&dir, ride, F_SEAT_COURSES);
    let empty = Value::Map(BTreeMap::new());
    let runs = |ride| {
        let last = said(ride).pop().flatten();
        last.is_some_and(|v| v != empty)
    };
    let until = |what: &str, is: &dyn Fn() -> bool| {
        for _ in 0..300 {
            if is() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        panic!("{what}: not within a minute");
    };
    let served = serve(&dir);
    until("both rides' seats run", &|| runs(car) && runs(carousel));
    drop(served);
    let carousel_said = said(carousel);

    // The release: the same entries, but the cable car's has no ride.
    let log = released(&d, &dir, |release| {
        let at = release.join("cable_car.json");
        let mut entry = json::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
        let Json::Obj(sections) = &mut entry else {
            panic!("an entry")
        };
        sections.retain(|(k, _)| k != "ride");
        std::fs::write(&at, entry.to_json()).unwrap();
    });
    println!("#10108 {log}");
    assert!(log.contains("change eden:cable_car "), "{log}");

    let served = serve(&dir);
    until("the cable car's courses gone", &|| !runs(car));
    drop(served);
    let car_said = said(car);
    assert_eq!(car_said.last(), Some(&Some(empty.clone())));
    assert_eq!(said(carousel), carousel_said, "the carousel's as they were");

    let served = serve(&dir);
    let _ = born(&dir, 1, lineage);
    drop(served);
    assert_eq!(said(car), car_said, "nothing again");
    assert_eq!(said(carousel), carousel_said, "nothing again");
    let _ = std::fs::remove_dir_all(&d);
}

/// #8827: a Soul is never taken to be where what it rides was placed. Aloft in a balloon, and while a carousel turns,
/// a set-down is refused and the thing stays in the hand. While the balloon waits at its stop, where it was placed, and
/// when the carousel stands again, a thing is put down by the rider.
///
/// It does not cover a world that runs behind its clock: the test moves the clock, so the tick an act is judged at is
/// never late (#9548).
#[test]
fn i8827_a_rider_under_way_sets_nothing_down_where_the_ride_was_placed() {
    use replica::schedule::F_COURSE;
    use replica::schedule::course::Course;
    use sim::courses::Table;
    const S: i64 = 1_000_000;
    let d = scratch("i8827-rides");
    let (dir, lineage, things) = seeded(&d);
    let (balloon, carousel) = (things["balloon"], things["carousel"]);
    // The test moves the world's clock (#6999): asked as soon as the carousel stands by its course, a world on the
    // machine's clock could judge the set-down as of a tick from before the stop, and refuse it (#9548).
    let (served, clock) = serve_clocked(&dir);
    let now = || clock.lock().unwrap().at();
    let seats = seat_runs(&dir, &clock, carousel);
    let flight = last_set(&dir, balloon, F_COURSE).expect("the balloon's course");
    let flight = Course::read(&flight).expect("a course");
    let flight = flight.load().expect("it loads");
    let left = |t: &Table, at: i64| {
        let stop = t.stopped(at).ok().flatten();
        stop.map_or(0, |s| s.left / S)
    };
    // Just after the balloon has come to its stop, so that both board; and four minutes on from here, for each to take
    // its bowl first and for one to get on the carousel.
    const FIRST: i64 = 240 * S;
    let from = now() + FIRST;
    let at = (0..400_000)
        .map(|s| from + s * S)
        .find(|at| (53..59).contains(&left(&flight, *at)))
        .expect("a moment when the balloon waits");
    let tell = |what: &str| {
        let (b, c) = (left(&flight, now()), left(&seats[&1], now()));
        println!("#8827 {what}: the balloon stays {b} s, the carousel {c} s");
    };
    clock.lock().unwrap().run_to(at - FIRST);
    let [mut aloft, mut moored, mut turning] = [
        (1, balloon, "bowl"),
        (2, balloon, "bowl_3"),
        (3, carousel, "bowl_2"),
    ]
    .map(|(n, ride, bowl)| {
        let (mut soul, body) = born_on(&dir, n, lineage, Some(&clock));
        soul.act("eden:pick_up", Some(body), item(things[bowl]))
            .expect("a bowl in hand");
        (soul, body, ride, things[bowl])
    });
    tell("bowls in hand");
    gets_on(&mut turning.0, turning.2, &clock);
    assert!(now() <= at, "all that before the balloon comes");
    clock.lock().unwrap().run_to(at);
    for (soul, _, ride, _) in [&mut aloft, &mut moored] {
        soul.act("eden:board", Some(*ride), BTreeMap::new())
            .unwrap_or_else(|r| panic!("aboard {ride:?}: {r}"));
    }
    tell("boarding done");
    let put = |(soul, body, ride, bowl): &mut (Client, Id, Id, Id)| {
        assert_eq!(last_rows(&dir)[body].0, *ride, "aboard");
        let held = last_put(&dir, *bowl);
        let down = soul.act("hands:set-down", Some(*bowl), here());
        let now = last_put(&dir, *bowl);
        assert_eq!(down.is_err(), now == held, "in the hand only when refused");
        down.map(|_| now.expect("it was put somewhere").1)
    };
    let off = |p: Vec3, [x, z]: [i64; 2]| {
        let [dx, dz] = [p.x / 1000 - x, p.z / 1000 - z];
        (dx * dx + dz * dz).isqrt()
    };
    let p = put(&mut moored).expect("put down beside the balloon at its stop");
    println!("#8827 at the stop: {} mm from the balloon", off(p, BALLOON));
    assert!(off(p, BALLOON) < 2_200, "by the rider: {p:?}");

    // Runs the world tick by tick until `when` holds of its time.
    let until = |when: &dyn Fn(i64) -> bool| {
        let from = now();
        while !when(now()) {
            assert!(now() - from < 120 * S, "it comes");
            clock.lock().unwrap().run();
        }
    };
    let seat = last_rows(&dir)[&turning.1].1.expect("in a seat");
    let turn = &seats[&seat];
    let speed = |t: &Table, at: i64| t.at(at).expect("on its course").1;
    until(&|at| speed(turn, at) != Vec3::ZERO);
    let down = put(&mut turning);
    println!("#8827 as the carousel turns: {down:?}");
    assert_eq!(down, Err("setdown.frame".to_owned()));
    assert_ne!(speed(turn, now()), Vec3::ZERO, "answered while it turned");
    until(&|at| speed(turn, at) == Vec3::ZERO);
    let down = put(&mut turning).expect("put down when it stands");
    let at = turn.at(now()).expect("at its stop").0;
    let by = [0, 1].map(|k| things_at("carousel")[k] + [at.x, at.z][k] / 1000);
    println!("#8827 when it stands: {} mm from the rider", off(down, by));
    assert!(off(down, by) < 1_600, "by the rider: {down:?}, {by:?}");

    until(&|at| flight.at(at).expect("on its course").0.y > 10_000_000);
    let down = put(&mut aloft);
    println!("#8827 aloft: {down:?}");
    assert_eq!(down, Err("setdown.frame".to_owned()));
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
}

/// Where the thing of that name stands, mm.
fn things_at(name: &str) -> [i64; 2] {
    let t = THINGS.iter().find(|t| t.0 == name);
    t.expect("a thing of this world").2
}

/// The stand point of slot `slot` (from 1) of the shipped entry `kind`, mm in the thing's own axes.
fn stand_of(kind: &str, slot: u64) -> [i64; 3] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/rides");
    let text = std::fs::read_to_string(root.join(format!("{kind}.json"))).expect("shipped");
    let e = json::parse(&text).unwrap();
    let slots = e.get("slots").and_then(Json::obj).expect("its slots");
    let (_, s) = &slots[usize::try_from(slot).unwrap() - 1];
    let name = s.get("stand").and_then(Json::str).expect("its stand point");
    let at = e
        .get("points")
        .and_then(|p| p.get(name))
        .and_then(|p| p.get("at_mm"));
    let Some([Json::Int(x), Json::Int(y), Json::Int(z)]) = at.and_then(Json::arr) else {
        panic!("{kind}'s {name}")
    };
    [*x as i64, *y as i64, *z as i64]
}

/// #8849: a Soul on a seat that runs about its thing is where its run has it, and is told the stop it gets off at next.
/// Two Souls ride, a bowl in hand each: the carousel and the cable car. While the carousel turns, a set-down is refused
/// with the stop the seat comes to next. The same while the cable car runs to its mountain station: its next stop is
/// there, 119 m from where its rider got on.
///
/// #8926: the Soul that leaves then has its bowl left on its seat, riding on with it, and put down by the world once
/// the seat stands at that stop: on the floor beside the stop's stand point, clear of it, so a third Soul boards the
/// carousel past it and a fourth picks it up. On main the bowl was written at once at the stop's stand point itself,
/// for the cable car 119 m ahead of its cabin and half a minute before it came. The stand points are the shipped entries' numbers. (The big wheel's gondola aloft, and a
/// rider after a restart in the middle of a run: #8906.)
///
/// It does not cover a world that runs behind its clock: the test moves the clock, so the tick an act is judged at is
/// never late (#9548). `i8906_a_rider_is_where_its_ride_has_it_after_a_restart_mid_ride` below runs on the machine's.
#[test]
fn i8849_a_rider_under_way_is_told_its_next_stop_and_leaves_what_it_holds_there() {
    use sim::courses::Table;
    const S: i64 = 1_000_000;
    const RIDES: [&str; 2] = ["carousel", "cable_car"];
    let d = scratch("i8849");
    let (dir, lineage, things) = seeded(&d);
    // The test moves the world's clock (#6999): the carousel turns for half a minute, and a world on the machine's clock can
    // judge an act as of a tick from before the turn, or answer it after (#9548).
    let (served, clock) = serve_clocked(&dir);
    let now = || clock.lock().unwrap().at();
    let runs = RIDES.map(|r| (r, seat_runs(&dir, &clock, things[r])));
    let runs: BTreeMap<&str, BTreeMap<u64, Table>> = runs.into_iter().collect();
    let first = |r: &str| &runs[r][&1];
    let left = |t: &Table, at: i64| {
        t.stopped(at)
            .ok()
            .flatten()
            .map(|s| (s.station, s.left / S))
    };
    let speed = |t: &Table, at: i64| t.at(at).expect("on its run").1;
    // A moment when the cable car has two to three minutes left at its valley station, so that its rider boards, and the
    // carousel's, and the carousel turns before the cable car runs.
    let from = now();
    let at = (0..400_000)
        .map(|s| from + s * S)
        .find(|at| {
            left(first("cable_car"), *at).is_some_and(|(k, w)| k == 0 && (165..175).contains(&w))
        })
        .expect("a moment when the cable car stands");
    println!("#8849 the cable car stands {} s from the start", at / S);
    clock.lock().unwrap().run_to(at);
    let [mut cable, mut carousel] =
        [(2, "cable_car", "bowl_2"), (1, "carousel", "bowl")].map(|(n, name, held)| {
            let (mut soul, body) = born_on(&dir, n, lineage, Some(&clock));
            let (ride, bowl) = (things[name], things[held]);
            soul.act("eden:pick_up", Some(body), item(bowl))
                .expect("a bowl in hand");
            gets_on(&mut soul, ride, &clock);
            (soul, body, name, ride, bowl)
        });
    let (mut third, waits) = born_on(&dir, 3, lineage, Some(&clock));
    // Runs the world tick by tick until `when` holds of its time.
    let until = |what: &str, when: &dyn Fn(i64) -> bool| {
        let from = now();
        while !when(now()) {
            assert!(now() - from < 200 * S, "{what} comes");
            clock.lock().unwrap().run();
        }
    };
    // Its seat, the run of it, and where its rider gets off next in the world, mm, from the shipped entry.
    let seat = |(_, body, name, ride, _): &(Client, Id, &str, Id, Id)| {
        let (on, slot, ..) = last_rows(&dir)[body];
        assert_eq!(on, *ride, "aboard the {name}");
        slot.expect("in a seat")
    };
    // A set-down is refused with the stop it gets off at next; a leave puts the bowl at that stop's stand point. What is
    // not so is listed, ride by ride, and the test fails at its end on the whole list.
    let check = |rider: &mut (Client, Id, &str, Id, Id), stand: [i64; 3], at: [i64; 2]| {
        let (soul, _, name, ride, bowl) = rider;
        let mut faults = Vec::new();
        let held = last_put(&dir, *bowl);
        let down = soul.act_said("hands:set-down", Some(*bowl), here());
        println!("#8849 {name} at {}: {down:?}", now());
        let words = format!(
            "get off at its next stop, by ({}, {}) mm",
            at[0] + stand[0],
            at[1] + stand[2]
        );
        match down {
            Err((refusal, said)) if refusal == "setdown.frame" && said.contains(&words) => {}
            other => faults.push(format!(
                "{name}: set down {other:?}, not refused with {words}"
            )),
        }
        // #8833: and as a fact, in a frame that moves: the ride itself and the stop's stand point in the ride's own
        // axes, to ask again from, and marked as no walk target: its seat carries it there.
        let fact = STAND.with(std::cell::Cell::get);
        println!("#8833 {name}: field 9 {fact:?}");
        let there = [stand[0] * 1000, stand[1] * 1000, stand[2] * 1000];
        match fact {
            Some(s) if s.on == *ride && s.at == there && s.again && s.carried => {}
            other => faults.push(format!(
                "{name}: field 9 {other:?}, not {there:?} on its ride, carried there"
            )),
        }
        if last_put(&dir, *bowl) != held {
            faults.push(format!("{name}: the bowl left the hand"));
        }
        soul.act(answers::LEAVE, None, BTreeMap::new())
            .expect("a leave is never refused");
        // #8926: the bowl stays on the seat, in the ride, where the seat's run has it: not yet at the stop.
        let put = last_put(&dir, *bowl);
        println!("#8926 {name}: left, its bowl at {put:?}");
        let want = Vec3::new(stand[0] * 1000, stand[1] * 1000, stand[2] * 1000);
        match put {
            Some((on, p)) if on == *ride && p != want => {}
            other => faults.push(format!(
                "{name}: bowl at {other:?}, not on its seat in its ride"
            )),
        }
        faults
    };
    // #8926: the bowl left on a seat gets off with it: written again only once the seat stands at the stop its riders
    // get off at (`station`), and then on the floor beside that stop's stand point, not on it (0.25 m to 2 m away), so
    // a rider stood there is not on it.
    let landed = |name: &str, ride: Id, bowl: Id, run: &Table, station: usize, stand: [i64; 2]| {
        let mut faults = Vec::new();
        let rode = last_put(&dir, bowl);
        let from = now();
        let (put, at) = loop {
            let put = last_put(&dir, bowl);
            // Off the ride at the first look too: a set-down that was not refused put it down already.
            if put != rode || put.is_some_and(|(on, _)| on != ride) {
                break (put, now());
            }
            if now() - from > 150 * S {
                return vec![format!(
                    "{name}: the bowl left on its seat was never put down"
                )];
            }
            clock.lock().unwrap().run();
        };
        let stood = run.stopped(at).ok().flatten().map(|s| s.station);
        println!("#8926 {name}: its bowl put down at {put:?}, its seat stopped at {stood:?}");
        if stood != Some(station) {
            faults.push(format!(
                "{name}: put down while its seat was at {stood:?}, not standing at stop {station}"
            ));
        }
        match put {
            Some((on, p)) if on != ride => {
                let (dx, dz) = (p.x / 1000 - stand[0], p.z / 1000 - stand[1]);
                let far = ((dx * dx + dz * dz) as f64).sqrt() as i64;
                if !(250..=2_000).contains(&far) {
                    faults.push(format!(
                        "{name}: bowl {far} mm from the stand point, not beside it"
                    ));
                }
            }
            other => faults.push(format!("{name}: bowl at {other:?}, not on the floor")),
        }
        faults
    };
    let mut faults = Vec::new();

    // The carousel, as it turns: its rider gets off next at its seat's own gate.
    let slot = seat(&carousel);
    let turns = &runs["carousel"][&slot];
    // Asked at the first tick of its turn; that it was still turning when all were answered is checked.
    until("the carousel's turn", &|at| speed(turns, at) != Vec3::ZERO);
    let gate = stand_of("carousel", slot);
    // #11280: nobody gets on while it turns: refused with when it stands again, and the asker is where it was.
    let had = last_rows(&dir)[&waits];
    let no = third.act_said("eden:board", Some(things["carousel"]), BTreeMap::new());
    println!("#11280 asked while it turns: {no:?}");
    let away = |no: &Result<Vec<u64>, (String, String)>| match no {
        Err((r, said)) if r == "boarding-frame-away" => away_for(said),
        _ => None,
    };
    if away(&no).is_none() {
        faults.push(format!(
            "boarding while it turns: {no:?}, not when it stands"
        ));
    }
    if last_rows(&dir)[&waits] != had {
        faults.push("the asker was moved by a ring that turns".to_owned());
    }
    faults.extend(check(&mut carousel, gate, CAROUSEL));
    assert_ne!(
        speed(turns, now()),
        Vec3::ZERO,
        "all answered while it turned"
    );
    let stop = turns.next(now(), None, 1)[0].station;
    faults.extend(landed(
        "carousel",
        things["carousel"],
        things["bowl"],
        turns,
        stop,
        [CAROUSEL[0] + gate[0], CAROUSEL[1] + gate[2]],
    ));

    // The cable car, on its way to the mountain station: its rider gets off next there, not where it got on. (After a
    // restart in the middle of the run a set-down is taken from where the rider got on, on main too: #8906.)
    let slot = seat(&cable);
    let run = &runs["cable_car"][&slot];
    let up = |at: i64| speed(run, at) != Vec3::ZERO && run.next(at, None, 1)[0].station == 1;
    until("the cable car's run up", &up);
    let [x, y, z] = stand_of("cable_car", slot);
    let mountain = [5_000, 0, -59_500];
    assert_eq!(
        [x, y, z],
        [-5_000, 0, 59_800],
        "it got on at the valley station"
    );
    faults.extend(check(&mut cable, mountain, CABLE));
    assert!(up(now()), "both answered on its way up");
    faults.extend(landed(
        "cable_car",
        things["cable_car"],
        things["bowl_2"],
        run,
        1,
        [CABLE[0] + mountain[0], CABLE[1] + mountain[2]],
    ));

    // A third Soul asks for the carousel as it turns, waits for as long as it is told, and boards it then (#11280), past
    // what was left at its gate; a fourth picks that bowl up there (a Soul in a seat is held by it and takes nothing).
    until("the carousel's turn", &|at| speed(turns, at) != Vec3::ZERO);
    let no = third.act_said("eden:board", Some(things["carousel"]), BTreeMap::new());
    let s = away(&no).unwrap_or_else(|| panic!("not told when it stands: {no:?}"));
    let then = now() + s * S;
    clock.lock().unwrap().run_to(then);
    let aboard = third.act("eden:board", Some(things["carousel"]), BTreeMap::new());
    println!("#8849 a third Soul boards past the bowl: {aboard:?}");
    if let Err(r) = aboard {
        faults.push(format!("a third Soul cannot board the carousel: {r}"));
    }
    let (mut fourth, body) = born_on(&dir, 4, lineage, Some(&clock));
    let took = fourth.act("eden:pick_up", Some(body), item(things["bowl"]));
    println!("#8849 and picks it up: {took:?}");
    match (took, last_put(&dir, things["bowl"])) {
        (Ok(_), Some((on, _))) if on == body => {}
        (took, put) => faults.push(format!(
            "the bowl at the gate not picked up: {took:?}, {put:?}"
        )),
    }
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// #8926: two things left on one seat are put down apart. A Soul rides the carousel with a bowl in each hand and
/// leaves as it turns: both bowls ride on, and once the seat stands at its gate both are put down beside the gate's
/// stand point, their footprints (their nodes' own boxes) clear of each other. Before, every put of one pass was chosen
/// from the same unchanged world and written together at the end, so both were put on the one spot.
#[test]
fn i8926_two_things_left_on_one_seat_are_put_down_apart() {
    const S: i64 = 1_000_000;
    let d = scratch("i8926-two");
    let (dir, lineage, things) = seeded(&d);
    // The test moves the world's clock, as in the test above: the rider leaves while it turns (#9548).
    let (served, clock) = serve_clocked(&dir);
    let now = || clock.lock().unwrap().at();
    let runs = seat_runs(&dir, &clock, things["carousel"]);
    let (mut soul, body) = born_on(&dir, 1, lineage, Some(&clock));
    let ride = things["carousel"];
    let bowls = [things["bowl"], things["bowl_2"]];
    for b in bowls {
        soul.act("eden:pick_up", Some(body), item(b))
            .expect("a bowl in hand");
    }
    gets_on(&mut soul, ride, &clock);
    let (on, slot, ..) = last_rows(&dir)[&body];
    assert_eq!(on, ride, "aboard the carousel");
    let turns = &runs[&slot.expect("in a seat")];
    let until = |what: &str, when: &dyn Fn(i64) -> bool| {
        let from = now();
        while !when(now()) {
            assert!(now() - from < 200 * S, "{what} comes");
            clock.lock().unwrap().run();
        }
    };
    until("the carousel's turn", &|at| {
        turns.at(at).expect("on its run").1 != Vec3::ZERO
    });
    soul.act(answers::LEAVE, None, BTreeMap::new())
        .expect("a leave is never refused");
    let rode = bowls.map(|b| last_put(&dir, b));
    println!("#8926 two bowls left on one seat: {rode:?}");
    for r in rode {
        assert!(r.is_some_and(|(on, _)| on == ride), "{r:?}: on its seat");
    }
    // Both put down off the ride.
    until("both bowls put down", &|_| {
        bowls
            .iter()
            .all(|b| last_put(&dir, *b).is_some_and(|(on, _)| on != ride))
    });
    let [a, b] = bowls.map(|b| last_put(&dir, b).expect("put down"));
    println!("#8926 two bowls put down at {a:?} and {b:?}");
    // Each bowl's footprint as the set-down reads it: its node's own boxes (field 12), across x and across z, µm.
    let across = |bowl: Id| {
        let boxes = match last_set(&dir, bowl, replica::kinds::solid::F_SOLIDS) {
            Some(v) => BTreeMap::from([(replica::kinds::solid::F_SOLIDS, v)]),
            None => BTreeMap::new(),
        };
        let rings =
            replica::kinds::solid::now(&boxes, Vec3::ZERO, Quat::IDENTITY).expect("its boxes");
        let span = |k: usize| {
            let v = rings.iter().flat_map(|r| r.ring.iter().map(move |p| p[k]));
            v.clone().max().unwrap_or(0) - v.min().unwrap_or(0)
        };
        [span(0), span(1)]
    };
    let [wa, wb] = bowls.map(across);
    let (dx, dz) = ((a.1.x - b.1.x).abs(), (a.1.z - b.1.z).abs());
    println!("#8926 apart by ({dx}, {dz}) µm; the bowls' footprints {wa:?} and {wb:?} µm across");
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(a.0, b.0, "on one floor");
    assert!(wa[0] > 0 && wa[1] > 0, "a bowl has a footprint: {wa:?}");
    assert!(
        dx >= (wa[0] + wb[0]) / 2 || dz >= (wa[1] + wb[1]) / 2,
        "the two bowls' footprints meet: ({dx}, {dz}) µm apart, {wa:?} and {wb:?} across"
    );
}

/// #8906: a rider is where its ride has it after the world restarts in the middle of the ride, as before it. Two Souls
/// ride, a bowl in hand each: the cable car and the big wheel. The world is stopped and served again on the same folder
/// while the cable car runs up to its mountain station: its rider's set-down is refused with that stop, as with no
/// restart (#8849). It is stopped and served again while the wheel stands with the rider's gondola aloft, where nobody
/// gets off: the set-down is refused with the stop the gondola comes down to. On main a set-down taken while the
/// restarted world ran the ticks it owed was judged at that owed tick's start, where the ride was at the last record:
/// the cable car's rider was taken to be at the valley station it had left, and the wheel's set-down was accepted, the
/// bowl on the ground under the wheel.
#[test]
fn i8906_a_rider_is_where_its_ride_has_it_after_a_restart_mid_ride() {
    use replica::schedule::F_SEAT_COURSES;
    use replica::schedule::course::Course;
    use sim::courses::Table;
    const S: i64 = 1_000_000;
    const RIDES: [&str; 2] = ["big_wheel", "cable_car"];
    let d = scratch("i8906");
    let (dir, _, things) = seeded(&d);
    // The rides' runs as a world writes them; then a new world of the same facts, its clock stepped.
    let served = serve(&dir);
    let from = answers::now();
    let runs: BTreeMap<&str, BTreeMap<u64, (Course, Table)>> = loop {
        let got: BTreeMap<&str, BTreeMap<u64, (Course, Table)>> = RIDES
            .iter()
            .filter_map(|r| match last_set(&dir, things[*r], F_SEAT_COURSES) {
                Some(Value::Map(m)) => Some((
                    *r,
                    m.iter()
                        .map(|(k, v)| {
                            let c = Course::read(v).expect("a run");
                            let t = c.load().expect("it loads");
                            (*k, (c, t))
                        })
                        .collect(),
                )),
                _ => None,
            })
            .collect();
        if got.len() == RIDES.len() {
            break got;
        }
        assert!(answers::now() - from < 30 * S, "every ride's runs written");
        std::thread::sleep(Duration::from_millis(100));
    };
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    let left = |t: &Table, at: i64| {
        t.stopped(at)
            .ok()
            .flatten()
            .map(|s| (s.station, s.left / S))
    };
    let speed = |t: &Table, at: i64| t.at(at).expect("on its run").1;
    // A moment when the cable car stands at its valley station for half a minute more and the wheel stands a little
    // longer (it then turns a step, stands three minutes, and so on: the rider's gondola is aloft a step or two on).
    let step = (0..400_000)
        .map(|s| s * S)
        .find(|s| {
            let at = answers::now() + s;
            left(&runs["cable_car"][&1].1, at).is_some_and(|(k, w)| k == 0 && (30..60).contains(&w))
                && left(&runs["big_wheel"][&1].1, at).is_some_and(|(_, w)| (80..110).contains(&w))
        })
        .expect("a moment when both stand");
    let d = scratch("i8906-stepped");
    let (dir, lineage, things) = seeded(&d);
    std::fs::write(dir.with_file_name("step"), step.to_string()).unwrap();
    let now = || answers::now() + step;
    let served = serve(&dir);
    let riders = [(1, "big_wheel", "bowl"), (2, "cable_car", "bowl_2")]
        .map(|(n, ride, bowl)| (born(&dir, n, lineage), ride, things[ride], things[bowl]));
    let aboard = riders.map(|((mut soul, body), name, ride, bowl)| {
        std::thread::spawn(move || {
            soul.act("eden:pick_up", Some(body), item(bowl))
                .expect("a bowl in hand");
            soul.act("eden:board", Some(ride), BTreeMap::new())
                .unwrap_or_else(|r| panic!("aboard the {name}: {r}"));
            (soul, body, name, ride, bowl)
        })
    });
    let [wheel, cable] = aboard.map(|t| t.join().expect("aboard"));
    let until = |what: &str, when: &dyn Fn(i64) -> bool| {
        let from = answers::now();
        while !when(now()) {
            assert!(answers::now() - from < 420 * S, "{what} comes");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    // Where the log last has a rider: the thing and the slot it is in.
    let seat = |body: Id| {
        let (on, slot, ..) = last_rows(&dir)[&body];
        (on, slot)
    };
    // A set-down after a restart, as #8849's check has it with none: refused with the stop the rider gets off at next
    // (`stand`, mm in the axes of its ride, which stands at `at`), told as a fact too (#8833), the bowl still in the
    // hand.
    let check =
        |soul: &mut Client, name: &str, ride: Id, bowl: Id, stand: [i64; 3], at: [i64; 2]| {
            let by = [at[0] + stand[0], at[1] + stand[2]];
            let mut faults = Vec::new();
            let held = last_put(&dir, bowl);
            let down = soul.act_said("hands:set-down", Some(bowl), here());
            println!("#8906 {name} after the restart, at {}: {down:?}", now());
            let words = format!("get off at its next stop, by ({}, {}) mm", by[0], by[1]);
            match down {
                Err((refusal, said)) if refusal == "setdown.frame" && said.contains(&words) => {}
                other => faults.push(format!(
                    "{name}: set down {other:?}, not refused with {words}"
                )),
            }
            let fact = STAND.with(std::cell::Cell::get);
            println!("#8906 {name}: field 9 {fact:?}");
            let there = [stand[0] * 1000, stand[1] * 1000, stand[2] * 1000];
            match fact {
                Some(s) if s.on == ride && s.at == there && s.again && s.carried => {}
                other => faults.push(format!(
                    "{name}: field 9 {other:?}, not {there:?} on its ride, carried there"
                )),
            }
            let put = last_put(&dir, bowl);
            if put != held {
                faults.push(format!("{name}: the bowl left the hand, to {put:?}"));
            }
            faults
        };
    let mut faults = Vec::new();

    // The cable car, on its way up: stopped and served again, its rider gets off next at the mountain station.
    let (cable_soul, cable_body, _, cable_car, bowl_2) = cable;
    let (wheel_soul, wheel_body, _, big_wheel, bowl) = wheel;
    let (on, slot) = seat(cable_body);
    assert_eq!(on, cable_car, "aboard the cable car");
    let run = &runs["cable_car"][&slot.expect("in a cabin")].1;
    let up = |at: i64| speed(run, at) != Vec3::ZERO && run.next(at, None, 1)[0].station == 1;
    until("the cable car's run up", &up);
    let wheel_seat = seat(wheel_body);
    assert_eq!(wheel_seat.0, big_wheel, "aboard the wheel");
    drop(served);
    let served = serve(&dir);
    let mut cable_soul = connect(&dir, 2, cable_soul.2, lineage);
    let wheel_soul = connect(&dir, 1, wheel_soul.2, lineage);
    println!(
        "#8906 after the first restart: the cable car's rider in {:?}, the wheel's in {:?}",
        seat(cable_body),
        seat(wheel_body)
    );
    let mountain = [5_000, 0, -59_500];
    faults.extend(check(
        &mut cable_soul,
        "cable_car",
        cable_car,
        bowl_2,
        mountain,
        CABLE,
    ));
    assert!(up(now()), "answered while it still ran up");
    if seat(wheel_body) != wheel_seat {
        faults.push(format!(
            "big_wheel: its rider in {:?} after the restart, not in {wheel_seat:?}",
            seat(wheel_body)
        ));
    }

    // The wheel, standing with the rider's gondola aloft: stopped and served again, its rider gets off next where the
    // gondola comes down, by its own stand point.
    let slot = wheel_seat.1.expect("in a gondola");
    let (course, turns) = &runs["big_wheel"][&slot];
    let aloft = |at: i64, room: i64| {
        turns
            .stopped(at)
            .ok()
            .flatten()
            .is_some_and(|s| s.left >= room * S && course.stations[s.station].at.y > 3_000_000)
    };
    until("the wheel's stop with the gondola aloft", &|at| {
        aloft(at, 60)
    });
    drop(served);
    let served = serve(&dir);
    let mut wheel_soul = connect(&dir, 1, wheel_soul.2, lineage);
    println!(
        "#8906 after the second restart: the wheel's rider in {:?}",
        seat(wheel_body)
    );
    if seat(wheel_body) != wheel_seat {
        faults.push(format!(
            "big_wheel: its rider in {:?} after the second restart, not in {wheel_seat:?}",
            seat(wheel_body)
        ));
    }
    faults.extend(check(
        &mut wheel_soul,
        "big_wheel",
        big_wheel,
        bowl,
        stand_of("big_wheel", slot),
        WHEEL,
    ));
    assert!(aloft(now(), 0), "answered while it stood aloft");
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// #11118: a world saved while its big wheel turns on straight ways, a station at each of its 16 stops, opens with the
/// wheel on its circle, which has points between its stops too: the numbers of all its stops but the first are others.
/// The ways and which stations are by the platform are made together at every start, from the entry, and no station's
/// number is saved. So whoever rides it is in their gondola, and puts a bowl down where the new ways have it stand by
/// the platform, at a station that by the old numbers was up the wheel.
#[test]
fn i11118_a_world_saved_mid_turn_opens_on_the_rings_new_ways() {
    use replica::schedule::F_SEAT_COURSES;
    use replica::schedule::course::Course;
    const S: i64 = 1_000_000;
    // The wheel as a world of the release before has it: one gondola 10 mm out is a ring on no circle.
    let old = |d: &Path| {
        let text = facts_without(&d.join("entries"), &[]);
        let at = d.join("entries/big_wheel.json");
        let entry = std::fs::read_to_string(&at).unwrap();
        let out = entry.replace("[280,27190,-200]", "[280,27200,-200]");
        assert_ne!(out, entry, "the top gondola's point");
        std::fs::write(&at, out).unwrap();
        seeded_from(d, text, &[])
    };
    // The wheel's courses, once the world in `dir` has written `stations` for each.
    let courses = |dir: &Path, wheel: Id, stations: usize| -> BTreeMap<u64, Course> {
        let from = answers::now();
        loop {
            if let Some(Value::Map(m)) = last_set(dir, wheel, F_SEAT_COURSES) {
                let read = |v| Course::read(v).expect("a run");
                let all: BTreeMap<u64, Course> = m.iter().map(|(k, v)| (*k, read(v))).collect();
                if all.values().all(|c| c.stations.len() == stations) {
                    return all;
                }
            }
            assert!(answers::now() - from < 60 * S, "{stations} stations a seat");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let d = scratch("i11118-new");
    let (dir, _, things) = seeded(&d);
    let served = serve(&dir);
    let new = courses(&dir, things["big_wheel"], 32);
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    let d = scratch("i11118-old");
    let (dir, _, things) = old(&d);
    let served = serve(&dir);
    let was = courses(&dir, things["big_wheel"], 16);
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    let stands = |of: &BTreeMap<u64, Course>, slot: u64, at: i64| {
        let t = of[&slot].load().expect("it loads");
        t.stopped(at).unwrap().map(|s| (s.station, s.left))
    };
    let low = |of: &BTreeMap<u64, Course>, slot: u64, station: usize| {
        sim::courses::rides::in_reach(of[&slot].stations[station].at.y)
    };
    // A moment when the old wheel stands a minute more, so that a Soul boards the first of the two gondolas by the
    // platform, and, once it has turned on and the world has been opened again, the new one has that gondola by the
    // platform, at a station that by the old numbers is up the wheel.
    let (step, slot) = (0..2_000_000)
        .map(|s| s * S)
        .find_map(|step| {
            let at = answers::now() + step;
            let (_, left) = stands(&was, 1, at).filter(|(_, l)| (60 * S..80 * S).contains(l))?;
            let by = |k: &u64| stands(&was, *k, at).is_some_and(|(n, _)| low(&was, *k, n));
            let slot = (1..=16).find(by)?;
            let (n, left) = stands(&new, slot, at + left + 5 * S)?;
            let other = n >= 16 || !low(&was, slot, n);
            (low(&new, slot, n) && other && left > 120 * S).then_some((step, slot))
        })
        .expect("such a moment");

    let d = scratch("i11118");
    let (dir, lineage, things) = old(&d);
    let (wheel, bowl) = (things["big_wheel"], things["bowl"]);
    std::fs::write(dir.with_file_name("step"), step.to_string()).unwrap();
    let now = || answers::now() + step;
    let served = serve(&dir);
    let (mut soul, body) = born(&dir, 1, lineage);
    soul.act("eden:pick_up", Some(body), item(bowl))
        .expect("a bowl in hand");
    soul.act("eden:board", Some(wheel), BTreeMap::new())
        .expect("aboard");
    let seat = || {
        let (on, slot, ..) = last_rows(&dir)[&body];
        (on, slot)
    };
    assert_eq!(seat(), (wheel, Some(slot)), "in the first gondola there");
    // It turns: the world is stopped there, and opens with the shipped wheel.
    while stands(&was, slot, now()).is_some() {
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(served);
    let shipped =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/rides/big_wheel.json");
    let log = released(&d, &dir, |release| {
        std::fs::copy(&shipped, release.join("big_wheel.json")).unwrap();
        stands_long(release);
    });
    assert!(log.contains("change eden:big_wheel "), "{log}");
    let served = serve(&dir);
    assert_eq!(courses(&dir, wheel, 32), new, "the saved ways are replaced");
    let mut soul = connect(&dir, 1, soul.2, lineage);
    assert_eq!(seat(), (wheel, Some(slot)), "in its gondola still");
    let (station, left) = stands(&new, slot, now()).expect("it stands");
    assert!(
        low(&new, slot, station) && left > 20 * S,
        "{station}, {left}"
    );
    let down = soul.act_said("hands:set-down", Some(bowl), here());
    println!("#11118 gondola {slot} by the platform at station {station}: {down:?}");
    assert!(down.is_ok(), "by the platform: {down:?}");
    drop(served);
    // #11813: the same saved world opens next with the wheel as it ships: every stop is as short as its entry says.
    let log = released(&d, &dir, |release| {
        std::fs::copy(&shipped, release.join("big_wheel.json")).unwrap();
    });
    assert!(log.contains("change eden:big_wheel "), "{log}");
    let served = serve(&dir);
    let from = answers::now();
    let stops = || -> BTreeSet<i64> {
        let all = courses(&dir, wheel, 32).into_values();
        all.flat_map(|c| c.stations).map(|s| s.dwell).collect()
    };
    while stops() != BTreeSet::from([0, 10 * S]) {
        assert!(answers::now() - from < 60 * S, "{:?}", stops());
        std::thread::sleep(Duration::from_millis(100));
    }
    println!(
        "#11813 the saved wheel stands at each stop for {:?} µs",
        stops()
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
}

/// #9010: a bowl left on the cable car on its way up, in a world seeded without the things in `skip`: its folders, the
/// world serving it, the seat's run, the cable car, the bowl and the clock's step.
struct LeftUp {
    d: PathBuf,
    dir: PathBuf,
    served: Option<Served>,
    run: sim::courses::Table,
    ride: Id,
    bowl: Id,
    step: i64,
}

/// Whether the seat with this run is on its way to the station up the mountain at `at`.
fn runs_up(run: &sim::courses::Table, at: i64) -> bool {
    run.at(at).expect("on its run").1 != Vec3::ZERO && run.next(at, None, 1)[0].station == 1
}

/// A Soul boards the cable car at its valley station with a bowl in hand, a minute and more before it leaves there.
fn aboard_with_a_bowl(tag: &str, skip: &[&str]) -> (LeftUp, Client) {
    use replica::schedule::F_SEAT_COURSES;
    use replica::schedule::course::Course;
    const S: i64 = 1_000_000;
    // The cable car's seats' runs as a world writes them; then a new world of the same facts, its clock stepped.
    let d = scratch(tag);
    let (dir, _, things) = seeded_without(&d, skip);
    let served = serve(&dir);
    let from = answers::now();
    let mut runs: BTreeMap<u64, sim::courses::Table> = loop {
        if let Some(Value::Map(m)) = last_set(&dir, things["cable_car"], F_SEAT_COURSES) {
            break m
                .iter()
                .map(|(k, v)| {
                    (
                        *k,
                        Course::read(v).expect("a run").load().expect("it loads"),
                    )
                })
                .collect();
        }
        assert!(
            answers::now() - from < 30 * S,
            "the cable car's runs written"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    // A moment when the cable car stands at its valley station for a minute and more, so that its rider boards.
    let step = (0..400_000)
        .map(|s| s * S)
        .find(|s| {
            runs[&1]
                .stopped(answers::now() + s)
                .ok()
                .flatten()
                .is_some_and(|st| st.station == 0 && (60..120).contains(&(st.left / S)))
        })
        .expect("a moment when it stands at its valley station");
    let d = scratch(&format!("{tag}-stepped"));
    let (dir, lineage, things) = seeded_without(&d, skip);
    std::fs::write(dir.with_file_name("step"), step.to_string()).unwrap();
    let served = serve(&dir);
    let (ride, bowl) = (things["cable_car"], things["bowl_2"]);
    let (mut soul, body) = born(&dir, 1, lineage);
    soul.act("eden:pick_up", Some(body), item(bowl))
        .expect("a bowl in hand");
    soul.act("eden:board", Some(ride), BTreeMap::new())
        .expect("aboard the cable car");
    let (on, slot, ..) = last_rows(&dir)[&body];
    assert_eq!(on, ride, "aboard the cable car");
    let slot = slot.expect("in a seat");
    let run = runs.remove(&slot).expect("its seat's run");
    let up = LeftUp {
        d,
        dir,
        served: Some(served),
        run,
        ride,
        bowl,
        step,
    };
    (up, soul)
}

/// A Soul boards the cable car at its valley station with a bowl in hand and leaves it on the way up to the mountain
/// station: the bowl stays on its seat, in the cable car (#8926).
fn left_on_the_way_up(tag: &str, skip: &[&str]) -> LeftUp {
    const S: i64 = 1_000_000;
    let (up, mut soul) = aboard_with_a_bowl(tag, skip);
    let from = answers::now();
    while !runs_up(&up.run, answers::now() + up.step) {
        assert!(
            answers::now() - from < 200 * S,
            "the cable car's run up comes"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    soul.act(answers::LEAVE, None, BTreeMap::new())
        .expect("a leave is never refused");
    let put = last_put(&up.dir, up.bowl);
    println!("#9010 {tag}: left on the way up, its bowl at {put:?}");
    assert!(
        put.is_some_and(|(on, _)| on == up.ride),
        "{put:?}: on its seat"
    );
    up
}

/// The bowl left on the cable car written off it, within `within` s: the stop its seat stood at then (by `run`), what
/// the bowl is on, and how far it lies from the stand point `stand`, mm in the world.
fn put_off(
    up: &LeftUp,
    run: &sim::courses::Table,
    within: i64,
    stand: [i64; 2],
) -> (Option<usize>, Id, i64) {
    const S: i64 = 1_000_000;
    let from = answers::now();
    let (put, at) = loop {
        let put = last_put(&up.dir, up.bowl);
        // Off the ride, not "elsewhere than at the first look": it may have been put down before that look.
        if put.is_some_and(|(on, _)| on != up.ride) {
            break (put, answers::now() + up.step);
        }
        assert!(
            answers::now() - from < within * S,
            "the bowl left on the cable car is put down"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    let stood = run.stopped(at).ok().flatten().map(|s| s.station);
    let (on, p) = put.expect("put");
    let (dx, dz) = (p.x / 1000 - stand[0], p.z / 1000 - stand[1]);
    let far = ((dx * dx + dz * dz) as f64).sqrt() as i64;
    println!(
        "#9010 put down at {put:?}, {far} mm from the stand point, its seat stopped at {stood:?}"
    );
    (stood, on, far)
}

/// #9010 (#8926): a thing still riding when the world restarts is found again from the tree and put down where its
/// seat's riders get off. A bowl is left on the cable car on its way up; the world stops while it rides and starts
/// again from its folder; the bowl is put down beside the mountain station's stand point once the seat stands there.
#[test]
fn i9010_a_thing_riding_when_the_world_restarts_is_put_down_at_the_stop_after() {
    let mut up = left_on_the_way_up("i9010-restart", &[]);
    // The world stops while the bowl rides, and starts again.
    up.served = None;
    up.served = Some(serve(&up.dir));
    let mountain = [CABLE[0] + 5_000, CABLE[1] - 59_500];
    let (stood, on, far) = put_off(&up, &up.run, 300, mountain);
    let LeftUp {
        d, served, ride, ..
    } = up;
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert_ne!(on, ride, "off the ride");
    assert_eq!(
        stood,
        Some(1),
        "put down while its seat stood at the mountain station"
    );
    assert!(
        (250..=2_000).contains(&far),
        "beside the stand point, not on it: {far} mm"
    );
}

/// #9166, #9207: a thing left on a ride while a restarted world still runs the ticks it owes is put down by the clock, not by
/// one of those ticks. The world stops while the cable car stands at its valley station with a rider and starts again
/// when it is on its way up; the rider leaves at once, in a tick that starts back at the valley. The bowl stays on its
/// seat (#9016) through every owed tick, and is put down beside the mountain station's stand point once the seat stands
/// there. Before, the next owed tick put it down at the valley station, which the cable car had left.
#[test]
fn i9207_a_thing_left_in_a_catch_up_is_not_put_down_at_the_stop_the_ride_has_left() {
    const S: i64 = 1_000_000;
    let (mut up, mut soul) = aboard_with_a_bowl("i9207", &[]);
    up.served = None;
    let at = answers::now() + up.step;
    let stands = up.run.stopped(at).unwrap().expect("at a station");
    assert_eq!(stands.station, 0, "it stopped at the valley station");
    // Started again 3 s into the run up: the world owes every tick from the valley on.
    up.step += stands.left + 3 * S;
    std::fs::write(up.dir.with_file_name("step"), up.step.to_string()).unwrap();
    up.served = Some(serve(&up.dir));
    soul = connect(&up.dir, 1, soul.2, soul.3);
    soul.act(answers::LEAVE, None, BTreeMap::new())
        .expect("a leave is never refused");
    let now = answers::now() + up.step;
    assert!(runs_up(&up.run, now), "answered while it runs up");
    println!("#9207 left with {} s owed", stands.left / S + 3);
    // The first the bowl is written after the leave is by the station up the mountain, however many ticks are owed.
    let left = std::iter::once(last_put(&up.dir, up.bowl))
        .chain(std::iter::from_fn(|| {
            std::thread::sleep(Duration::from_millis(20));
            runs_up(&up.run, answers::now() + up.step).then(|| last_put(&up.dir, up.bowl))
        }))
        .find(|put| put.is_none_or(|(on, _)| on != up.ride));
    let far = left
        .is_none()
        .then(|| put_off(&up, &up.run, 300, [CABLE[0] + 5_000, CABLE[1] - 59_500]));
    let LeftUp { d, served, .. } = up;
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(left, None, "put down while the cable car ran up");
    let (stood, _, far) = far.expect("put down");
    assert_eq!(stood, Some(1), "at the mountain station");
    assert!(
        (250..=2_000).contains(&far),
        "{far} mm from the stand point"
    );
}

/// #9010 (#8926): a thing left on a ride whose next stop has no room for it rides on, and is put down at the stop
/// after: never at the stop with no room, never off its seat between stops. Without the bowl that marks it, the open
/// ground does not reach the cable car's mountain station (it is cut over the box of what stands on it), so nothing can
/// be put down there. A bowl left on the way up rides up and back down, and is put down beside the valley station's
/// stand point.
#[test]
fn i9010_a_thing_whose_next_stop_has_no_room_rides_on_to_the_stop_after() {
    let up = left_on_the_way_up("i9010-no-room", &["bowl_far"]);
    let valley = [CABLE[0] - 5_000, CABLE[1] + 59_800];
    let (stood, on, far) = put_off(&up, &up.run, 600, valley);
    let LeftUp {
        d, served, ride, ..
    } = up;
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert_ne!(on, ride, "off the ride");
    assert_eq!(
        stood,
        Some(0),
        "put down while its seat stood at the valley station, not at the mountain station"
    );
    assert!(
        (250..=2_000).contains(&far),
        "beside the stand point, not on it: {far} mm"
    );
}

/// #8827: a thing put down is kept clear of where a Soul in a place is, and of nowhere else, whether or not its thing
/// lists a point for the place. Ada stands in a place of the piste, 4.3 m from the piste's origin. Bo asks to put a bowl
/// right where she stands: it is put beside her. He asks to put one on the bare ground at the piste's origin, where
/// nobody is: it is put right there. Before, she was taken to be at that origin, so each went the other way.
#[test]
fn i8827_a_thing_is_kept_clear_of_a_soul_in_a_place_not_of_its_things_origin() {
    let d = scratch("i8827-clear");
    let (dir, lineage, things) = seeded(&d);
    let served = serve(&dir);
    let mut ada = connect(&dir, 1, 0, lineage);
    ada.act(JOIN, None, BTreeMap::new()).expect("Ada is born");
    let first = *last_rows(&dir).keys().next().expect("Ada's body");
    ada.act("eden:join_side_a", Some(things["piste"]), BTreeMap::new())
        .expect("Ada takes a place");
    let (node, slot, ..) = last_rows(&dir)[&first];
    assert_eq!((node, slot), (things["piste"], Some(3)), "side_a_3's");
    let mut bo = connect(&dir, 2, 0, lineage);
    bo.act(JOIN, None, BTreeMap::new()).expect("Bo is born");
    let body = *last_rows(&dir).keys().find(|b| **b != first).expect("Bo's");
    // Bo puts `bowl` `next_to` `mark`, from 800 mm north of the spot `at` (mm): how far from it the bowl lies, mm.
    let mut put = |bowl: &str, mark: &str, at: [i64; 2]| -> f64 {
        let int = |v: i64| {
            u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
        };
        let thing = Value::Array(vec![
            Value::Bytes(b"thing".to_vec()),
            things[bowl].to_value(),
        ]);
        let item = BTreeMap::from([(1, Value::Array(vec![thing]))]);
        bo.act("eden:pick_up", Some(body), item)
            .expect("a bowl in hand");
        let to = Value::Array(vec![int(at[0] * 1000), int(0), int((at[1] + 800) * 1000)]);
        let ground = things["ground"];
        bo.act("eden:walk", Some(ground), BTreeMap::from([(1, to)]))
            .expect("Bo walks there");
        let word = BTreeMap::from([
            (1, Value::Text(name("place:next_to"))),
            (2, things[mark].to_value()),
        ]);
        let down = bo.act("hands:set-down", Some(things[bowl]), word);
        println!("#8827 {bowl} next_to {mark}: {down:?}");
        down.expect("put down");
        let (on, p) = last_put(&dir, things[bowl]).expect("it was put somewhere");
        assert_ne!(on, body, "out of the hand");
        let [dx, dz] = [p.x / 1000 - at[0], p.z / 1000 - at[1]];
        let off = ((dx * dx + dz * dz) as f64).sqrt();
        println!("#8827 {bowl} is {off:.0} mm from {at:?}, on {on:?}");
        off
    };
    let from_ada = put("bowl", "by_side", [PISTE[0] + SIDE[0], PISTE[1] + SIDE[1]]);
    let from_origin = put("bowl_2", "by_middle", PISTE);
    // A standing body's radius and half a bowl, mm: nothing is put nearer to somebody than this.
    let clear = 280.0 + 80.0;
    assert!(from_ada >= clear, "beside Ada, not at her feet: {from_ada}");
    assert!(from_origin < clear, "where nobody is: {from_origin}");
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn souls_on_a_stage_step_down_after_a_restart() {
    let d = scratch("restart");
    let (dir, lineage, things) = seeded(&d);
    let stage = things["stage"];
    let served = serve(&dir);
    let mut souls: Vec<Client> = (1..=UP).map(|n| connect(&dir, n, 0, lineage)).collect();
    for s in &mut souls {
        s.act(JOIN, None, BTreeMap::new()).expect("born");
    }
    for (i, s) in souls.iter_mut().enumerate() {
        let up = s.act("eden:step_up", Some(stage), BTreeMap::new());
        println!("Soul {}: step up {up:?}", i + 1);
        up.expect("stepped up onto a free spot");
    }
    let on = |dir: &Path| -> Vec<(Id, Option<u64>, Option<Stance>)> {
        last_rows(dir)
            .into_iter()
            .filter(|(_, r)| r.0 == stage)
            .map(|(b, r)| (b, r.1, r.3))
            .collect()
    };
    let before = on(&dir);
    assert_eq!(before.len(), UP as usize, "all on the stage: {before:?}");
    assert!(
        before
            .iter()
            .all(|r| r.1.is_some() && r.2 == Some(Stance::Stand)),
        "each standing in a spot: {before:?}"
    );

    // Stopped and served again on the same folder (K18c): the three come back standing in their spots.
    drop(served);
    let served = serve(&dir);
    let mut souls: Vec<Client> = souls
        .iter()
        .enumerate()
        .map(|(i, s)| connect(&dir, i as u64 + 1, s.2, lineage))
        .collect();
    let after = on(&dir);
    assert_eq!(after, before, "the same spots after the restart");
    // Each steps down, in turn, onto the ground (the floor under the stage), standing.
    for (i, s) in souls.iter_mut().enumerate() {
        let down = s.act("eden:step_down", Some(stage), BTreeMap::new());
        println!("after the restart, Soul {}: step down {down:?}", i + 1);
        down.expect("stepped down");
    }
    let rows = last_rows(&dir);
    let off: Vec<_> = before
        .iter()
        .map(|(b, ..)| rows[b])
        .filter(|r| r.0 != stage && r.1.is_none())
        .collect();
    assert_eq!(off.len(), UP as usize, "all off the stage: {rows:?}");
    // On the ground in front of the steps, not on or in the deck.
    assert!(
        off.iter().all(|r| r.2.abs() < 50_000),
        "standing on the ground: {off:?}"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
}

/// #9016: a rise, a board and a leave asked after a restart in the middle of a ride are judged where the clock has the
/// ride, as a set-down is (#8906). The world is stopped and served again while the cable car runs up to its mountain
/// station: a Soul on the ground asks to board it and is told its cabins are away; its rider leaves the world, and the
/// bowl it held stays on its seat in the cable car, as a thing left on the way up does (#8926). The world is stopped
/// and served again while the wheel stands with its rider's gondola aloft: the rider asks to rise and is told it stands
/// aloft, still in its seat. Before, each was judged at the start of a tick the restarted world still owed, where the
/// ride was at its last record: by the valley station (the bowl put down beside it) and the wheel's platform.
#[test]
fn i9016_a_rise_a_board_and_a_leave_are_judged_where_the_clock_has_the_ride_after_a_restart() {
    use replica::schedule::F_SEAT_COURSES;
    use replica::schedule::course::Course;
    use sim::courses::Table;
    const S: i64 = 1_000_000;
    const RIDES: [&str; 2] = ["big_wheel", "cable_car"];
    let d = scratch("i9016");
    let (dir, _, things) = seeded(&d);
    // The rides' runs as a world writes them; then a new world of the same facts, its clock stepped.
    let served = serve(&dir);
    let from = answers::now();
    let runs: BTreeMap<&str, BTreeMap<u64, (Course, Table)>> = loop {
        let got: BTreeMap<&str, BTreeMap<u64, (Course, Table)>> = RIDES
            .iter()
            .filter_map(|r| match last_set(&dir, things[*r], F_SEAT_COURSES) {
                Some(Value::Map(m)) => Some((
                    *r,
                    m.iter()
                        .map(|(k, v)| {
                            let c = Course::read(v).expect("a run");
                            let t = c.load().expect("it loads");
                            (*k, (c, t))
                        })
                        .collect(),
                )),
                _ => None,
            })
            .collect();
        if got.len() == RIDES.len() {
            break got;
        }
        assert!(answers::now() - from < 30 * S, "every ride's runs written");
        std::thread::sleep(Duration::from_millis(100));
    };
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    let left = |t: &Table, at: i64| {
        t.stopped(at)
            .ok()
            .flatten()
            .map(|s| (s.station, s.left / S))
    };
    let speed = |t: &Table, at: i64| t.at(at).expect("on its run").1;
    // A moment when the cable car stands at its valley station for half a minute more and the wheel stands a little
    // longer, as #8906's test has it.
    let step = (0..400_000)
        .map(|s| s * S)
        .find(|s| {
            let at = answers::now() + s;
            left(&runs["cable_car"][&1].1, at).is_some_and(|(k, w)| k == 0 && (30..60).contains(&w))
                && left(&runs["big_wheel"][&1].1, at).is_some_and(|(_, w)| (80..110).contains(&w))
        })
        .expect("a moment when both stand");
    let d = scratch("i9016-stepped");
    let (dir, lineage, things) = seeded(&d);
    std::fs::write(dir.with_file_name("step"), step.to_string()).unwrap();
    let now = || answers::now() + step;
    let served = serve(&dir);
    let riders = [(1, "big_wheel", "bowl"), (2, "cable_car", "bowl_2")]
        .map(|(n, ride, bowl)| (born(&dir, n, lineage), ride, things[ride], things[bowl]));
    let aboard = riders.map(|((mut soul, body), name, ride, bowl)| {
        std::thread::spawn(move || {
            soul.act("eden:pick_up", Some(body), item(bowl))
                .expect("a bowl in hand");
            soul.act("eden:board", Some(ride), BTreeMap::new())
                .unwrap_or_else(|r| panic!("aboard the {name}: {r}"));
            (soul, body, name, ride, bowl)
        })
    });
    let [wheel, cable] = aboard.map(|t| t.join().expect("aboard"));
    // A third Soul, on the ground, who asks to board the cable car after the first restart.
    let (third, _) = born(&dir, 3, lineage);
    let until = |what: &str, when: &dyn Fn(i64) -> bool| {
        let from = answers::now();
        while !when(now()) {
            assert!(answers::now() - from < 420 * S, "{what} comes");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let seat = |body: Id| {
        let (on, slot, ..) = last_rows(&dir)[&body];
        (on, slot)
    };
    let mut faults = Vec::new();

    // The cable car, on its way up: stopped and served again.
    let (cable_soul, cable_body, _, cable_car, bowl_2) = cable;
    let (wheel_soul, wheel_body, _, big_wheel, _) = wheel;
    let (on, slot) = seat(cable_body);
    assert_eq!(on, cable_car, "aboard the cable car");
    let run = &runs["cable_car"][&slot.expect("in a cabin")].1;
    let up = |at: i64| speed(run, at) != Vec3::ZERO && run.next(at, None, 1)[0].station == 1;
    until("the cable car's run up", &up);
    let wheel_seat = seat(wheel_body);
    assert_eq!(wheel_seat.0, big_wheel, "aboard the wheel");
    drop(served);
    let served = serve(&dir);
    let mut third = connect(&dir, 3, third.2, lineage);
    let mut cable_soul = connect(&dir, 2, cable_soul.2, lineage);
    let wheel_soul = connect(&dir, 1, wheel_soul.2, lineage);
    let board = third.act("eden:board", Some(cable_car), BTreeMap::new());
    println!(
        "#9016 a board of the cable car after the restart, at {}: {board:?}",
        now()
    );
    match &board {
        Err(r) if r == "boarding-frame-away" => {}
        other => faults.push(format!("cable_car: a board {other:?}, not refused as away")),
    }
    let held = last_put(&dir, bowl_2);
    cable_soul
        .act(answers::LEAVE, None, BTreeMap::new())
        .expect("a leave is never refused");
    let put = last_put(&dir, bowl_2);
    println!(
        "#9016 cable_car: left at {}, its bowl from {held:?} to {put:?}",
        now()
    );
    if put.is_none_or(|(on, _)| on != cable_car) {
        faults.push(format!(
            "cable_car: the bowl at {put:?}, not on its seat in the cable car"
        ));
    }
    assert!(up(now()), "answered while it still ran up");

    // The wheel, standing with the rider's gondola aloft: stopped and served again, its rider asks to rise.
    let slot = wheel_seat.1.expect("in a gondola");
    let (course, turns) = &runs["big_wheel"][&slot];
    let aloft = |at: i64, room: i64| {
        turns
            .stopped(at)
            .ok()
            .flatten()
            .is_some_and(|s| s.left >= room * S && course.stations[s.station].at.y > 3_000_000)
    };
    until("the wheel's stop with the gondola aloft", &|at| {
        aloft(at, 60)
    });
    drop(served);
    let served = serve(&dir);
    let mut wheel_soul = connect(&dir, 1, wheel_soul.2, lineage);
    let rise = wheel_soul.act("eden:rise", None, BTreeMap::new());
    println!(
        "#9016 big_wheel: a rise after the restart, at {}: {rise:?}",
        now()
    );
    match &rise {
        Err(r) if r == "boarding-frame-away" => {}
        other => faults.push(format!("big_wheel: a rise {other:?}, not refused as aloft")),
    }
    if seat(wheel_body) != wheel_seat {
        faults.push(format!(
            "big_wheel: its rider in {:?} after the rise, not in {wheel_seat:?}",
            seat(wheel_body)
        ));
    }
    assert!(aloft(now(), 0), "answered while it stood aloft");
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
