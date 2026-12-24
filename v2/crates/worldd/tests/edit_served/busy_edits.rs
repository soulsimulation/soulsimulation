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

/// What the creator is told, and how long each took.
#[derive(Default)]
struct Told {
    first: BTreeMap<String, usize>,
    tries: Vec<usize>,
    took: Vec<Duration>,
}

impl Told {
    /// `ask`ed with the version to plan on until it is done.
    fn until_done(&mut self, version: &mut u64, mut ask: impl FnMut(u64) -> Got) {
        for n in 1.. {
            let sent = Instant::now();
            let got = ask(*version);
            *version = (*version).max(got.version);
            if n == 1 {
                let name = if got.kind == 1 { "done" } else { &got.reason };
                *self.first.entry(name.to_owned()).or_default() += 1;
                self.took.push(sent.elapsed());
            }
            if got.kind == 1 {
                self.tries.push(n);
                return;
            }
            assert!(n < 40, "never done: {got:?}");
        }
    }

    fn print(&mut self, what: &str) {
        self.took.sort();
        println!(
            "#10384 {what}: first try {:?}; tries until done {:?}; an answer after {:?} (median), {:?} (longest)",
            self.first,
            self.tries,
            self.took[self.took.len() / 2],
            self.took[self.took.len() - 1]
        );
    }
}

/// How long what `acts` says took, of those begun from `from` on and before `to`: the middle one and the longest.
fn waits(acts: &[(Instant, Duration)], (from, to): (Instant, Instant)) -> String {
    let within = acts.iter().filter(|(at, _)| (from..to).contains(at));
    let mut took: Vec<Duration> = within.map(|(_, took)| *took).collect();
    took.sort();
    match took.last() {
        Some(most) => format!(
            "{} of them, {:?} (median), {most:?} (longest)",
            took.len(),
            took[took.len() / 2]
        ),
        None => "none".into(),
    }
}

/// Twenty times: 200 chairs put down close together in one edit, and taken away by its undo, while fifty Souls are at
/// work round them. And how long somebody who sets down what walkers go round waits meanwhile: the checker has one thread.
#[test]
#[ignore = "a count, in a release build"]
fn i10384_how_often_a_large_edit_is_refused_in_a_busy_world() {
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
    let (stop, ready) = (AtomicBool::new(false), AtomicUsize::new(0));
    let done = [0; 3].map(AtomicUsize::new);
    // Each set-down of a stool: when it was asked, and how long until it was answered.
    let downs = std::sync::Mutex::new(Vec::new());
    let (w, nodes, socket, stop) = (&w, &im.nodes, &socket, &stop);
    let (ready, done, downs) = (&ready, &done, &downs);
    std::thread::scope(|s| {
        for k in 0..souls {
            s.spawn(move || {
                let mut soul = Hand::new(socket, w, w.souls[k]);
                let goes = |soul: &mut Hand, [x, z]: [i64; 2]| {
                    soul.walk_to(w.ground, v3(x * M, 0, z * M));
                    socket_end(&mut soul.s).kind == 1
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
                let mut there = false;
                while !stop.load(Relaxed) {
                    there = !there;
                    let (what, ok) = if k < CARRY {
                        let stool = nodes[format!("stool{k}").as_str()];
                        let named = Value::Array(vec![
                            Value::Bytes(b"thing".to_vec()),
                            stool.to_value(),
                        ]);
                        let named = BTreeMap::from([(1, Value::Array(vec![named]))]);
                        soul.act("eden:pick_up", me, named);
                        goes(&mut soul, [x + if there { 1 } else { 0 }, z + 2 * out]);
                        let here = Value::Text(Name::new("place:here").unwrap());
                        let here = BTreeMap::from([(1, here)]);
                        let asked = Instant::now();
                        let got = soul.act("hands:set-down", stool, here);
                        if got.kind == 1 {
                            downs.lock().unwrap().push((asked, asked.elapsed()));
                        }
                        (0, got.kind == 1)
                    } else if k < CARRY + GATES {
                        let gate = nodes[format!("gate{}", k - CARRY).as_str()];
                        let verb = if there { "eden:open" } else { "eden:close" };
                        (1, soul.act(verb, gate, BTreeMap::new()).kind == 1)
                    } else {
                        (2, goes(&mut soul, [if there { 16 } else { -16 }, z]))
                    };
                    if ok {
                        done[what].fetch_add(1, Relaxed);
                    } else {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            });
        }
        while ready.load(Relaxed) < souls {
            std::thread::sleep(Duration::from_millis(100));
        }
        let quiet = Instant::now();
        std::thread::sleep(Duration::from_secs(30));
        let (from, before) = (Instant::now(), done.each_ref().map(|n| n.load(Relaxed)));
        let mut link = connect_socket(socket);
        link.set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let (mut version, mut sequence) = (0, 0);
        let (mut placed, mut undone) = (Told::default(), Told::default());
        let mut asks = |bytes: &dyn Fn(u64) -> Vec<u8>| {
            sequence += 1;
            let bytes = bytes(sequence);
            let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            link.write_all(&length).unwrap();
            link.write_all(&bytes).unwrap();
            socket_end(&mut link)
        };
        for _ in 0..20 {
            placed.until_done(&mut version, |on| {
                asks(&|n| edit_batch_intent(w, author.1, n, on, chairs.clone()))
            });
            undone.until_done(&mut version, |on| {
                asks(&|n| asked_intent(w, author.1, n, on, &Asked::Undo))
            });
        }
        let after = done.each_ref().map(|n| n.load(Relaxed));
        let (took, end) = (from.elapsed(), Instant::now());
        stop.store(true, Relaxed);
        placed.print("200 chairs put down");
        undone.print("their undo");
        println!(
            "#10384 meanwhile, in {took:?}: {} stools set down, {} gates opened or shut, {} walks past the chairs",
            after[0] - before[0],
            after[1] - before[1],
            after[2] - before[2]
        );
        let downs = downs.lock().unwrap();
        println!(
            "#10384 a stool set down, no edit asked: {}",
            waits(&downs, (quiet, from))
        );
        println!(
            "#10384 a stool set down, meanwhile: {}",
            waits(&downs, (from, end))
        );
    });
}
