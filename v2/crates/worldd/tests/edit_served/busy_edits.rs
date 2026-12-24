//! #10384: a creator's large edit in a world where many are at work. An edit is looked at off the clock and written only
//! on the ground and beside the bodies it was looked at with, so what others do meanwhile may refuse it. How often, counted.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Who is at work: some carry a stool about (walkers go round it, so each pick-up and set-down makes the ground anew),
/// some open and shut a gate, some walk by.
const CARRY: usize = 30;
const GATES: usize = 10;
const WALK: usize = 10;

/// Where the stool of `k`, or the gate, stands, m: two rows on either side of where the chairs are put.
fn post(k: usize) -> [i64; 2] {
    let side = if k.is_multiple_of(2) { 1 } else { -1 };
    let row = (k / 2) as i64;
    [-15 + 3 * (row % 10), side * (8 + 5 * (row / 10))]
}

/// Flat ground of 128 m a side with a chair, the stools and the gates on it.
fn yard() -> String {
    let (heights, classes) = ("A".repeat(1_542) + "==", "A".repeat(342) + "==");
    let tiles: Vec<String> = (-4..4)
        .flat_map(|z| (-4..4).map(move |x| (x, z)))
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    let kinds: Vec<String> = ["chair", "stool", "field_gate"]
        .iter()
        .zip(["c1", "c2", "c3"])
        .map(|(k, hash)| {
            let hash = hash.repeat(32);
            format!(r#"{{"ref":"core-{k}@1","hash":"{hash}","name":"eden:{k}","form":"point"}}"#)
        })
        .collect();
    let thing = |id: String, k: &str, [x, z]: [i64; 2], solid: [i64; 3]| {
        let [w, d, h] = solid;
        format!(
            r#"{{"id":"{id}","def":"core-{k}@1","ref":"core-{k}@1","parent":null,
            "pose":[{x}000,0,{z}000,0],"world":[{x}000,0,{z}000,0],"scale_ppm":1000000,"name":"{id}",
            "entry":"eden:{k}","solids":[[0,0,{w},{d},0,0,{h}]]}}"#
        )
    };
    let mut things = vec![thing("chair".into(), "chair", [40, 40], [220, 209, 500])];
    for k in 0..CARRY {
        things.push(thing(
            format!("stool{k}"),
            "stool",
            post(k),
            [180, 180, 675],
        ));
    }
    for k in 0..GATES {
        let at = post(CARRY + k);
        things.push(thing(
            format!("gate{k}"),
            "field_gate",
            at,
            [790, 40, 1_320],
        ));
    }
    format!(
        r#"{{"format":"souls/import-eden/1","kinds":[{}],"things":[{}],"doors":[],"places":[],"bake":{{}},"byRef":{{}},
        "ground":{{"tileM":16,"tiles":[{}]}}}}"#,
        kinds.join(","),
        things.join(","),
        tiles.join(",")
    )
}

/// How often an edit is sent again before the creator gives it up.
const TRIES: usize = 5;

/// One thing somebody at work asked: when, what, what was answered, and after how long.
struct Deed {
    at: Instant,
    what: &'static str,
    said: String,
    took: Duration,
}

impl Deed {
    /// `what`, asked at `at` and answered `got` just now: `done`, or the name of what is in the way.
    fn new(what: &'static str, at: Instant, got: &Got) -> Deed {
        Deed {
            at,
            what,
            said: match got.kind {
                1 => "done".into(),
                _ => got.reason.clone(),
            },
            took: at.elapsed(),
        }
    }
}

/// Of the `deeds` from `from` on and before `to`: by what it was, how often each answer came, and how long those that
/// were done took.
fn told(deeds: &[Deed], (from, to): (Instant, Instant)) -> String {
    let mut by: BTreeMap<&str, (BTreeMap<&str, usize>, Vec<Duration>)> = BTreeMap::new();
    for a in deeds.iter().filter(|a| (from..to).contains(&a.at)) {
        let (said, took) = by.entry(a.what).or_default();
        *said.entry(&a.said).or_default() += 1;
        if a.said == "done" {
            took.push(a.took);
        }
    }
    let mut all = String::new();
    for (what, (said, mut took)) in by {
        took.sort();
        let after = match took.last() {
            Some(most) => format!("{:?} (median), {most:?} (longest)", took[took.len() / 2]),
            None => "never".into(),
        };
        all += &format!("\n#10384     {what}: {said:?}; done after {after}");
    }
    all
}

/// What the creator is told, and how long the first try of each took.
#[derive(Default)]
struct Told {
    first: BTreeMap<String, usize>,
    again: BTreeMap<String, usize>,
    tries: Vec<usize>,
    given_up: usize,
    took: Vec<Duration>,
}

impl Told {
    /// `ask`ed with the version to plan on until it is done, [`TRIES`] times at most: whether it is.
    fn until_done(&mut self, version: &mut u64, mut ask: impl FnMut(u64) -> Got) -> bool {
        for n in 1..=TRIES {
            let sent = Instant::now();
            let got = ask(*version);
            *version = (*version).max(got.version);
            let why = got.detail.split(';').next().unwrap_or_default();
            let name = match got.kind {
                1 => "done".to_owned(),
                _ => format!("{} ({why})", got.reason),
            };
            let said = match n {
                1 => {
                    self.took.push(sent.elapsed());
                    &mut self.first
                }
                _ => &mut self.again,
            };
            *said.entry(name).or_default() += 1;
            if got.kind == 1 {
                self.tries.push(n);
                return true;
            }
        }
        self.given_up += 1;
        false
    }
}

impl std::fmt::Display for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut took = self.took.clone();
        took.sort();
        write!(
            f,
            "first try {:?}; again {:?}; tries until done {:?}, given up {}; the first answer after {:?} (median), {:?} \
             (longest)",
            self.first,
            self.again,
            self.tries,
            self.given_up,
            took.get(took.len() / 2),
            took.last()
        )
    }
}

/// Those at work stop when this goes, however the test ends.
struct Stops<'a>(&'a AtomicBool);

impl Drop for Stops<'_> {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

/// Twenty times each: one chair, and 200 close together, put down in one edit and taken away by its undo, while fifty
/// Souls are at work round them; first with about five seconds of rest between two things each does, then with none. And
/// what the Souls are told, and how long one that sets down what walkers go round waits: the checker has one thread.
#[test]
#[ignore = "a count, in a release build"]
fn i10384_how_often_an_edit_is_refused_in_a_busy_world() {
    let text = yard();
    let d = scratch("i10384-busy");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let souls = CARRY + GATES + WALK;
    let w = seed_entries(&d, &text, souls as u64, (-50, -50), Some(&entries));
    let im = import_eden::load(&text).unwrap();
    let author = creator(0xda);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let source = im.tree.node(im.tree.handle(im.nodes["chair"]).unwrap());
    let (kind, fields) = source
        .map(|n| (n.kind().clone(), n.fields().clone()))
        .unwrap();
    let chairs: Vec<Op> = (0..200)
        .map(|n| Op::Place {
            name: n as u64 + 1,
            kind: kind.clone(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3((n % 20 - 10) * 600_000, 0, (n / 20 - 5) * 600_000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: fields.clone(),
        })
        .collect();
    let (stop, still) = (AtomicBool::new(false), AtomicBool::new(false));
    let (ready, rest) = (AtomicUsize::new(0), AtomicUsize::new(5_000));
    let deeds = std::sync::Mutex::new(Vec::new());
    let (w, nodes, socket) = (&w, &im.nodes, &socket);
    let (stop, still, ready, rest, deeds) = (&stop, &still, &ready, &rest, &deeds);
    std::thread::scope(|s| {
        let _stops = Stops(stop);
        for k in 0..souls {
            s.spawn(move || {
                let mut soul = Hand::new(socket, w, w.souls[k]);
                let goes = |soul: &mut Hand, [x, z]: [i64; 2]| {
                    soul.walk_to(w.ground, v3(x * M, 0, z * M));
                    socket_end(&mut soul.s)
                };
                let says = |what, at, got: &Got| {
                    deeds.lock().unwrap().push(Deed::new(what, at, got));
                };
                let [x, z] = if k < CARRY + GATES {
                    post(k)
                } else {
                    // Past the chairs, a metre and more beside them.
                    let n = (k - CARRY - GATES) as i64;
                    [-16, if n % 2 == 0 { 5 } else { -5 }]
                };
                let out = z.signum();
                goes(&mut soul, [x, z + out]);
                ready.fetch_add(1, Relaxed);
                let me = body_of(w, soul.soul);
                for n in 0.. {
                    // About as long as `rest` says, no two alike, so they do not fall into step.
                    let rests = rest.load(Relaxed) * (50 + (k * 37 + n * 13) % 100) / 100;
                    let until = Instant::now() + Duration::from_millis(rests as u64);
                    while !stop.load(Relaxed) && (still.load(Relaxed) || Instant::now() < until) {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    if stop.load(Relaxed) {
                        return;
                    }
                    let there = n % 2 == 0;
                    let at = Instant::now();
                    if k < CARRY {
                        let stool = nodes[format!("stool{k}").as_str()];
                        let named =
                            Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
                        let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
                        let got = soul.act("eden:pick_up", me, named);
                        says("a stool picked up", at, &got);
                        goes(&mut soul, [x + if there { 1 } else { 0 }, z + 2 * out]);
                        let here = Value::Text(Name::new("place:here").unwrap());
                        let here = BTreeMap::from([(1, here)]);
                        let at = Instant::now();
                        let got = soul.act("hands:set-down", stool, here);
                        says("a stool set down", at, &got);
                    } else if k < CARRY + GATES {
                        let gate = nodes[format!("gate{}", k - CARRY).as_str()];
                        let verb = if there { "eden:open" } else { "eden:close" };
                        let got = soul.act(verb, gate, BTreeMap::new());
                        says("a gate opened or shut", at, &got);
                    } else {
                        let got = goes(&mut soul, [if there { 16 } else { -16 }, z]);
                        says("a walk past", at, &got);
                    }
                }
            });
        }
        let began = Instant::now();
        while ready.load(Relaxed) < souls {
            let within = began.elapsed() < Duration::from_secs(120);
            assert!(within, "SETUP: they never stood where they work");
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut link = connect_socket(socket);
        link.set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let (mut version, mut sequence) = (0, 0);
        let mut asks = |bytes: &dyn Fn(u64) -> Vec<u8>| {
            sequence += 1;
            let bytes = bytes(sequence);
            let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            link.write_all(&length).unwrap();
            link.write_all(&bytes).unwrap();
            socket_end(&mut link)
        };
        let undo = |n, on| asked_intent(w, author.1, n, on, &Asked::Undo);
        for (ms, pace) in [(5_000, "about 5 s of rest"), (0, "no rest")] {
            rest.store(ms, Relaxed);
            std::thread::sleep(Duration::from_secs(10));
            let quiet = Instant::now();
            std::thread::sleep(Duration::from_secs(30));
            let said = told(&deeds.lock().unwrap(), (quiet, Instant::now()));
            println!("#10384 {pace}, no edit asked, in 30 s:{said}");
            for many in [1, chairs.len()] {
                let some = &chairs[..many];
                let (mut placed, mut undone) = (Told::default(), Told::default());
                let from = Instant::now();
                for _ in 0..20 {
                    if !placed.until_done(&mut version, |on| {
                        asks(&|n| edit_batch_intent(w, author.1, n, on, some.to_vec()))
                    }) || undone.until_done(&mut version, |on| asks(&|n| undo(n, on)))
                    {
                        continue;
                    }
                    // Taken away while everybody stands still, for the next one to have its place; in no count.
                    still.store(true, Relaxed);
                    let began = Instant::now();
                    loop {
                        let got = asks(&|n| undo(n, version));
                        version = version.max(got.version);
                        if got.kind == 1 {
                            break;
                        }
                        let within = began.elapsed() < Duration::from_secs(60);
                        assert!(within, "SETUP: not taken away: {got:?}");
                        std::thread::sleep(Duration::from_millis(500));
                    }
                    still.store(false, Relaxed);
                }
                let to = Instant::now();
                println!("#10384 {pace}, {many} put down: {placed}");
                println!("#10384 {pace}, {many} taken away: {undone}");
                let said = told(&deeds.lock().unwrap(), (from, to));
                println!("#10384 {pace}, meanwhile, in {:?}:{said}", to - from);
            }
        }
    });
}
