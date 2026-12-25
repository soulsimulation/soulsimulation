//! What the clock pays for an act in a world of a given size, with 1, 20 or 100 Souls at it (scaling.md). A world's
//! facts (`facts.mjs` beside this: a template with a stool for each Soul) are seeded and served by the real `worldd`,
//! and scripted Souls act over its socket as the gateway would carry them. No mind and no client: a Soul here is a
//! thread that asks, waits for the end and asks again.
//!
//! `cargo build --release -p worldd -p bench && act-cost <facts.json> <spots.json> <entries> <out folder>
//!    [--at x,z] [--souls 1,20,100] [--secs 20] [--stock <file>] [--phases rest,say,wave,carry,walk,mixed]`
//!
//! For each number of Souls and each phase it prints the clock's mean time a tick, by the tick's own phases
//! (`health.json`), what that is above rest for one act, and how long the Souls waited: the median, 95 of 100 and the
//! longest, with every refusal by name. A `mixed` crowd is uneven: a tenth of the Souls ask for half of what is asked.
//! With `WORLDD_PROF` set and a `worldd` built to be sampled, each phase's stacks are kept too.
// A bench times a run by the wall clock (the wall-clock rule, K7, is the engine's: v2/clippy.toml).
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Barrier, Mutex};
use std::time::{Duration, Instant};

use replica::effects::{Actor, Body, Change, Part};
use replica::encode::{Name, Value, decode, encode, from_hex};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::rules::json::{self, Value as Json};

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("act-cost: {msg}");
    std::process::exit(1)
}

fn opt(name: &str, or: &str) -> String {
    let a: Vec<String> = std::env::args().collect();
    let i = a.iter().position(|x| x == name);
    i.and_then(|i| a.get(i + 1)).cloned().unwrap_or(or.into())
}

fn name(s: &str) -> Name {
    Name::new(s).unwrap_or_else(|| fail(format!("{s}: not a name")))
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| fail(format!("{}: {e}", p.display())))
}

/// One Soul's end of the world's socket.
struct Soul {
    s: UnixStream,
    id: Id,
    lineage: Scope,
    sequence: u64,
}

/// How an act ended: `done`, or the refusal's name and words.
type End = Result<(), (String, String)>;

impl Soul {
    fn new(socket: &Path, id: Id, lineage: Scope, sequence: u64) -> Soul {
        let s = UnixStream::connect(socket).unwrap_or_else(|e| fail(format!("the socket: {e}")));
        s.set_read_timeout(Some(Duration::from_secs(300))).unwrap_or_else(|e| fail(e));
        Soul { s, id, lineage, sequence }
    }

    fn act(&mut self, verb: &str, target: Option<Id>, parameters: BTreeMap<u64, Value>) -> End {
        self.sequence += 1;
        let zone = Id::new(self.lineage, 0).unwrap_or_else(|| fail("a zone"));
        let i = Intent {
            actor: Actor::Soul(self.id),
            verb: name(verb),
            target: target.map(Target::Node),
            parameters,
            sequence: self.sequence,
            basis: Version { lineage: self.lineage, zone, epoch: 1, sequence: 0 }.to_value(),
            expiry: worldd::answers::now() + 280_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&i.to_value()).unwrap_or_else(|e| fail(format!("{verb}: {e}")));
        let mut frame = u32::try_from(bytes.len()).unwrap_or(0).to_be_bytes().to_vec();
        frame.extend(bytes);
        if let Err(e) = self.s.write_all(&frame) {
            fail(format!("the socket: {e}"));
        }
        loop {
            let (kind, reason, words) = self.answer();
            match kind {
                1 => return Ok(()),
                2 => return Err((reason, words)),
                _ => {}
            }
        }
    }

    fn answer(&mut self) -> (u64, String, String) {
        let mut len = [0u8; 4];
        let mut frame = Vec::new();
        let got = self.s.read_exact(&mut len).and_then(|()| {
            frame = vec![0u8; u32::from_be_bytes(len) as usize];
            self.s.read_exact(&mut frame)
        });
        if let Err(e) = got {
            return (2, "no-answer".into(), e.to_string());
        }
        let Ok(Value::Map(f)) = decode(&frame).map(|d| d.value) else { fail("a frame") };
        let Some(Value::Map(a)) = f.get(&2) else { fail("an answer") };
        let kind = match a.get(&3) {
            Some(Value::Uint(n)) => *n,
            _ => 0,
        };
        let reason = match a.get(&4) {
            Some(Value::Text(t)) => t.as_str().to_owned(),
            _ => String::new(),
        };
        let words = match a.get(&8) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        };
        (kind, reason, words)
    }

    /// Walks to `[x, z]` mm on the ground.
    fn walk(&mut self, ground: Id, [x, z]: [i64; 2]) -> End {
        let um = |mm: i64| {
            let v = mm * 1000;
            u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
        };
        let at = Value::Array(vec![um(x), um(0), um(z)]);
        self.act("eden:walk", Some(ground), BTreeMap::from([(1, at)]))
    }
}

/// The served world, ended when this goes.
struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `health.json`'s figures: ticks, their sum of µs, those over budget, and each tick phase's sum.
#[derive(Clone, Default)]
struct Health {
    ticks: f64,
    sum: f64,
    over: f64,
    phases: Vec<(String, f64)>,
}

fn health(dir: &Path) -> Health {
    let num = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => *n as f64,
        _ => 0.0,
    };
    // Written anew every half second or so: the next writing is waited for, so that both ends of a phase are as old.
    let p = dir.join("health.json");
    let was = std::fs::read_to_string(&p).unwrap_or_default();
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(20));
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        if text == was {
            continue;
        }
        let Ok(h) = json::parse(&text) else { continue };
        // The sum where it is said, else the mean by the count.
        let sum = |v: Option<&Json>| match v.and_then(|v| v.get("sum_us")) {
            Some(s) => num(Some(s)),
            None => num(v.and_then(|v| v.get("mean_us"))) * num(v.and_then(|v| v.get("count"))),
        };
        let ticks = h.get("ticks");
        let phases = (worldd::measures::PHASES.iter())
            .map(|p| ((*p).to_owned(), sum(h.get("phases").and_then(|x| x.get(p)))))
            .collect();
        return Health {
            ticks: num(ticks.and_then(|t| t.get("count"))),
            sum: sum(ticks),
            over: num(h.get("over_budget")),
            phases,
        };
    }
    fail("health.json is not written")
}

/// The body of each Soul in the log so far.
fn bodies(dir: &Path) -> BTreeMap<Id, Id> {
    let bytes = std::fs::read(dir.join("log")).unwrap_or_else(|e| fail(e));
    let mut out = BTreeMap::new();
    let records = sim::log::recover(&bytes).unwrap_or_else(|e| fail(e.name)).records;
    for r in records.iter().filter(|r| !sim::recorder::is_input(r)) {
        let Ok(part) = Part::read(r) else { continue };
        for e in part.effects {
            let Body::Changes(changes) = e.body else { continue };
            for c in changes {
                if let Change::Link { ty, ends, .. } = c.change
                    && ty.as_str().starts_with("souls:body-of")
                {
                    out.insert(ends[1], ends[0]);
                }
            }
        }
    }
    out
}

/// What a crowd asked in one phase: how long each act took, and each refusal's count with its first words.
#[derive(Default)]
struct Asked {
    took: Vec<f64>,
    no: BTreeMap<String, (usize, String)>,
}

const PHASES: [&str; 6] = ["rest", "say", "wave", "carry", "walk", "mixed"];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, facts, spots, entries, out, ..] = a.as_slice() else {
        fail("usage: act-cost <facts.json> <spots.json> <entries> <out folder> [--at x,z] [--souls 1,20,100] [--secs 20]")
    };
    let out = PathBuf::from(out);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap_or_else(|e| fail(e));
    let out = std::fs::canonicalize(out).unwrap_or_else(|e| fail(e));
    let crowds: Vec<usize> = opt("--souls", "1,20,100").split(',').filter_map(|n| n.parse().ok()).collect();
    let secs: u64 = opt("--secs", "20").parse().unwrap_or(20);
    let phases = opt("--phases", "rest,say,wave,carry,walk,mixed");
    let most = crowds.iter().copied().max().unwrap_or(1);
    let bin = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.join("worldd")));
    let bin = PathBuf::from(opt("--worldd", &bin.unwrap_or_default().display().to_string()));

    // The spots, mm: where each Soul's stool stands.
    let spots: Vec<[i64; 2]> = match json::parse(&read(Path::new(spots))) {
        Ok(Json::Arr(all)) => (all.iter())
            .filter_map(|p| match p.arr()? {
                [Json::Int(x), Json::Int(z)] => Some([i64::try_from(*x).ok()?, i64::try_from(*z).ok()?]),
                _ => None,
            })
            .collect(),
        _ => fail("the spots"),
    };
    if spots.len() < most {
        fail(format!("{} spots for {most} Souls", spots.len()));
    }
    let im = import_eden::load(&read(Path::new(facts))).unwrap_or_else(|e| fail(e));
    let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
    let stools: Vec<Id> = (0..most).map(|k| im.nodes[format!("act-stool-{k}").as_str()]).collect();
    println!("nodes {}", im.nodes.len());

    let dir = out.join("w");
    let began = Instant::now();
    let mut seed = Command::new(&bin);
    seed.args(["seed", "--facts", facts, "--entries", entries, "--souls", &most.to_string()]);
    seed.args(["--at", &opt("--at", "0,0"), "--dir"]).arg(&dir);
    if opt("--stock", "") != "" {
        seed.args(["--stock", &opt("--stock", "")]);
    }
    let seeded = seed.output().unwrap_or_else(|e| fail(e));
    if !seeded.status.success() {
        fail(String::from_utf8_lossy(&seeded.stderr));
    }
    println!("seeded in {:.1} s", began.elapsed().as_secs_f64());
    let meta = json::parse(&read(&dir.join("world.json"))).unwrap_or_else(|_| fail("world.json"));
    let scope = meta.get("souls_scope").and_then(Json::str).and_then(|s| from_hex(s).ok());
    let scope: [u8; 16] = scope.and_then(|s| s.try_into().ok()).unwrap_or_else(|| fail("the Souls' scope"));

    // A socket's path is short, wherever the worlds are kept.
    let socket = std::env::temp_dir().join(format!("ac{}", std::process::id()));
    let _ = std::fs::remove_file(&socket);
    let (began, log) = (Instant::now(), std::fs::File::create(out.join("worldd.log")).unwrap_or_else(|e| fail(e)));
    let mut child = Command::new(&bin)
        .args(["serve", "--machine", "bench", "--compact-after", "1000000000000", "--dir"])
        .arg(&dir)
        .arg("--socket")
        .arg(&socket)
        .env_remove("WORLDD_STORE")
        .stdout(Stdio::piped())
        .stderr(log)
        .spawn()
        .unwrap_or_else(|e| fail(e));
    let said = BufReader::new(child.stdout.take().unwrap_or_else(|| fail("stdout")));
    let served = Served(child);
    let mut lines = said.lines().map_while(Result::ok);
    while let Some(l) = lines.next() {
        if l.starts_with("start-up: ") {
            println!("{l}");
        }
        if l.starts_with("listening ") {
            break;
        }
    }
    println!("listening after {:.1} s", began.elapsed().as_secs_f64());
    std::thread::spawn(move || lines.for_each(drop));

    // Everybody arrives and goes to their stool.
    let lineage = root.scope();
    let mut souls: Vec<Soul> = Vec::new();
    for k in 0..most {
        let id = Id::new(Scope(scope), k as u64 + 1).unwrap_or_else(|| fail("a Soul"));
        let mut soul = Soul::new(&socket, id, lineage, 0);
        if let Err((why, words)) = soul.act("life:join", None, BTreeMap::new()) {
            fail(format!("Soul {k} could not join: {why}: {words}"));
        }
        souls.push(soul);
    }
    let bodies = bodies(&dir);
    let arrive = Instant::now();
    std::thread::scope(|s| {
        for (k, soul) in souls.iter_mut().enumerate() {
            let [x, z] = spots[k];
            s.spawn(move || {
                for _ in 0..4 {
                    match soul.walk(ground, [x + 900, z]) {
                        Ok(()) => return,
                        Err((why, words)) => println!("SETUP Soul {k} to its stool: {why}: {words}"),
                    }
                }
            });
        }
    });
    println!("everybody at their stool after {:.0} s", arrive.elapsed().as_secs_f64());

    let prof = std::env::var_os("WORLDD_PROF").map(PathBuf::from);
    let sample = |what: &str| {
        if let Some(p) = &prof {
            let _ = std::fs::write(p.join("ask"), what);
        }
    };
    let mut at_rest: BTreeMap<usize, Health> = BTreeMap::new();
    for n in crowds {
        for (i, phase) in PHASES.iter().enumerate().filter(|(_, p)| phases.split(',').any(|x| x == **p)) {
            // Whose turn is over: 0 while it goes on.
            let over = AtomicUsize::new(0);
            let asked = Mutex::new(BTreeMap::<&str, Asked>::new());
            let ready = Barrier::new(n + 1);
            let mut seen = (Health::default(), Health::default());
            std::thread::scope(|s| {
                for (k, soul) in souls.iter_mut().take(n).enumerate() {
                    let (over, asked, ready, bodies) = (&over, &asked, &ready, &bodies);
                    let (stool, [x, z]) = (stools[k], spots[k]);
                    s.spawn(move || {
                        let body = bodies.get(&soul.id).copied().unwrap_or_else(|| fail("no body"));
                        ready.wait();
                        if i == 0 {
                            return;
                        }
                        // Not all at once: each begins somewhere in its own pause.
                        let busy = i == 5 && k % 10 == 0;
                        let pause = match n {
                            _ if busy => 100,
                            1 => 400,
                            20 => 900,
                            _ => 1900,
                        };
                        std::thread::sleep(Duration::from_millis(k as u64 * 977 % pause));
                        let mut turn = k;
                        while over.load(SeqCst) == 0 {
                            let what = match i {
                                5 => 1 + turn % 4,
                                _ => i,
                            };
                            turn += 1;
                            let mut acts: Vec<(&str, f64, End)> = Vec::new();
                            let mut one = |what, act: &mut dyn FnMut() -> End| {
                                let t = Instant::now();
                                let end = act();
                                acts.push((what, t.elapsed().as_secs_f64(), end));
                            };
                            let thing = Value::Array(vec![Value::Bytes(b"thing".to_vec()), stool.to_value()]);
                            let words = Value::Map(BTreeMap::from([(
                                worldd::words::WORDS,
                                Value::Bytes(format!("line {turn} of {k}").into_bytes()),
                            )]));
                            match what {
                                1 => one("say", &mut || {
                                    soul.act("eden:say", None, BTreeMap::from([(1, words.clone())]))
                                }),
                                2 => one("wave", &mut || soul.act("eden:wave", Some(body), BTreeMap::new())),
                                3 => {
                                    let named = BTreeMap::from([(1, Value::Array(vec![thing]))]);
                                    one("pick up", &mut || soul.act("eden:pick_up", Some(body), named.clone()));
                                    // Down again until it lies: it is somebody's hands that end the phase empty.
                                    for _ in 0..5 {
                                        let here = Value::Text(name("place:here"));
                                        let mut lies = false;
                                        one("set down", &mut || {
                                            let end = soul.act(
                                                "hands:set-down",
                                                Some(stool),
                                                BTreeMap::from([(1, here.clone())]),
                                            );
                                            lies = !matches!(&end, Err((why, _)) if why != "not-held");
                                            end
                                        });
                                        if lies {
                                            break;
                                        }
                                    }
                                }
                                _ => {
                                    let to = if turn.is_multiple_of(2) { 900 } else { -900 };
                                    one("walk", &mut || soul.walk(ground, [x + to, z + 700]));
                                }
                            }
                            let mut all = asked.lock().unwrap_or_else(|e| e.into_inner());
                            for (what, took, end) in acts {
                                let of = all.entry(what).or_default();
                                match end {
                                    Ok(()) => of.took.push(took),
                                    Err((why, words)) => of.no.entry(why).or_insert((0, words)).0 += 1,
                                }
                            }
                            drop(all);
                            std::thread::sleep(Duration::from_millis(pause));
                        }
                    });
                }
                ready.wait();
                std::thread::sleep(Duration::from_secs(3));
                sample("-");
                *asked.lock().unwrap_or_else(|e| e.into_inner()) = BTreeMap::new();
                seen.0 = health(&dir);
                std::thread::sleep(Duration::from_secs(secs));
                seen.1 = health(&dir);
                sample(&format!("{n}-{phase}"));
                over.store(1, SeqCst);
            });
            let asked = asked.into_inner().unwrap_or_else(|e| e.into_inner());
            report(n, phase, &seen, &asked, &mut at_rest);
        }
    }
    drop(served);
    let _ = std::fs::remove_file(&socket);
}

/// One phase's rows.
fn report(
    n: usize,
    phase: &str,
    (a, b): &(Health, Health),
    asked: &BTreeMap<&str, Asked>,
    at_rest: &mut BTreeMap<usize, Health>,
) {
    let ticks = (b.ticks - a.ticks).max(1.0);
    let mut now = Health { ticks, sum: b.sum - a.sum, over: b.over - a.over, phases: Vec::new() };
    now.phases = (a.phases.iter().zip(&b.phases)).map(|((p, x), (_, y))| (p.clone(), y - x)).collect();
    let acts: usize = asked.values().map(|w| w.took.len() + w.no.values().map(|n| n.0).sum::<usize>()).sum();
    let rest = at_rest.entry(n).or_insert_with(|| now.clone()).clone();
    let each = |of: f64, was: f64| (of / ticks - was / rest.ticks.max(1.0)) * ticks / (acts.max(1) as f64);
    let by = now.phases.iter().zip(&rest.phases);
    let by: Vec<String> = by
        .map(|((p, s), (_, r))| format!("{p} {:.0}{}", s / ticks, if acts > 0 { format!(" ({:+.0})", each(*s, *r)) } else { String::new() }))
        .collect();
    println!(
        "CLOCK {n:3} {phase:6} {:4.0} ticks, mean {:5.0} us, over budget {:.0}; {acts} acts, {:.0} us each above rest; a tick's (an act's) us: {}",
        ticks, now.sum / ticks, now.over, if acts > 0 { each(now.sum, rest.sum) } else { 0.0 }, by.join(", ")
    );
    for (what, of) in asked {
        let mut t = of.took.clone();
        t.sort_by(f64::total_cmp);
        let at = |p: usize| t.get((t.len() * p / 100).min(t.len().saturating_sub(1))).copied().unwrap_or(-1.0) * 1000.0;
        let no: Vec<String> = of.no.iter().map(|(why, (n, words))| format!("{why} x{n} ({words})")).collect();
        println!("WAIT  {n:3} {phase:6} {what}: {} done, {:.0} ms median, {:.0} ms 95 of 100, {:.0} ms longest; refused: {}", t.len(), at(50), at(95), at(100), no.join("; "));
    }
}
