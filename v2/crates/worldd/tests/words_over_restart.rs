//! #9515: words said to an away Soul while its gateway or its world restarts. A real `worldd serve` and a gateway of the
//! same code `gatewayd` runs (its links, its kept inbox and that inbox's folder), restarted in the middle of a burst.
//! Two Souls speak to a third whose client is away: one by name, aloud, the other in whispers. They speak on the
//! world's own socket, so a stopped gateway does not silence them, and each line is said once: one whose answer a
//! restart took is sent again under its own number, as a client does.
//!
//! Every line the world answered must be in the inbox at the end, once, and the inbox says that it is complete. A world
//! that starts again answers with its log since its newest checkpoint (`--checkpoint-every`, 8 MiB as served): only when
//! a checkpoint falls between the last second the gateway heard and the world's end may lines be missing, and then the
//! inbox says so. One that is missing is told with its moment.

// A real process and a real gateway on the real clock: the waits are real time.
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use gatewayd::receipts::Receipts;
use gatewayd::token::{Grant, Token, Tokens};
use gatewayd::{Gateway, Log, inbox, views, world_link};
use replica::effects::{Actor, Body, Change, Part};
use replica::encode::{Name, Value, decode, encode, from_hex, to_hex};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Hello, Intent, PROTOCOL, Target};
use replica::rules::json::{self, Value as Json};
use tokio_tungstenite::tungstenite::Message;
use worldd::answers;

mod world_child;
use world_child::SpawnWorld;

/// How many lines are said, fewer than an inbox keeps (64), and how long each speaker waits between two.
const LINES: usize = 56;
const PAUSE: Duration = Duration::from_millis(200);
/// How many lines are said before the restart.
const BEFORE: usize = 14;
const NAME: &str = "Ada";

// --- The world ------------------------------------------------------------------------------------------------------

struct Served {
    child: Child,
}
impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The world's checkpoints on the disk, by name.
fn checkpoints(dir: &Path) -> BTreeSet<String> {
    let names = std::fs::read_dir(dir).unwrap().map(Result::unwrap);
    names
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("ckpt-"))
        .collect()
}

/// Stops the world as its unit does: by SIGTERM, and waits for its end. `every`: with no checkpoint due, it writes none.
fn stop(mut world: Served, dir: &Path, every: &str) {
    let before = checkpoints(dir);
    let pid = libc::pid_t::try_from(world.child.id()).unwrap();
    // SAFETY: a signal to this test's own child, which is not waited for yet, so its id is still its own.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
    let ended = world.child.wait().unwrap();
    assert_eq!(ended.signal(), Some(libc::SIGTERM), "it ends by the signal");
    if every == FAR {
        assert_eq!(checkpoints(dir), before, "a stop writes no checkpoint");
    }
}

/// `worldd serve`, a checkpoint each `every` bytes of its log, once it listens.
fn serve(dir: &Path, socket: &Path, every: &str) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .arg("--socket")
        .arg(socket)
        .args(["--checkpoint-every", every])
        .env_remove("WORLDD_STORE")
        .env_remove("DIRECTORY_STORE_URL")
        .env_remove("SOULS_BACKUP_URL")
        .env_remove("SOULS_BACKUP_KEY_FILE")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn_world()
        .expect("worldd serve starts");
    let (tx, lines) = channel();
    let out = child.stdout.take().expect("stdout");
    let err = child.stderr.take().expect("stderr");
    for pipe in [Box::new(out) as Box<dyn Read + Send>, Box::new(err)] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for l in BufReader::new(pipe).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        });
    }
    world_child::line(&lines, child.id(), "listening ", 180);
    Served { child }
}

/// N2's test world with three Souls: its folder, its lineage, its open ground and the Souls.
fn seed(d: &Path) -> (PathBuf, Scope, Id, Vec<Id>) {
    let facts = testworld::generate(1, 0).expect("the test world").text;
    std::fs::write(d.join("facts.json"), &facts).unwrap();
    let dir = d.join("w");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/doors");
    let out = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["seed", "--facts"])
        .arg(d.join("facts.json"))
        .arg("--dir")
        .arg(&dir)
        .arg("--entries")
        .arg(&entries)
        .args(["--souls", "3", "--at", "-40,30"])
        .output()
        .expect("seed runs");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "seed: {said}");
    let meta = json::parse(&std::fs::read_to_string(dir.join("world.json")).unwrap()).unwrap();
    let scope = from_hex(meta.get("souls_scope").and_then(Json::str).unwrap()).unwrap();
    let scope = Scope(scope.try_into().unwrap());
    let im = import_eden::load(&facts).expect("loads");
    let souls = (1..=3).map(|c| Id::new(scope, c).unwrap()).collect();
    (dir, im.nodes["world"].scope(), im.nodes["ground"], souls)
}

/// The body the log ties to `soul`.
fn body_of(dir: &Path, soul: Id) -> Id {
    let log = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
    let parts = log
        .records
        .iter()
        .filter(|r| !sim::recorder::is_input(r))
        .filter_map(|r| Part::read(r).ok());
    parts
        .flat_map(|p| p.effects)
        .filter_map(|e| match e.body {
            Body::Changes(cs) => Some(cs),
            _ => None,
        })
        .flatten()
        .find_map(|c| match c.change {
            Change::Link { ty, ends, .. }
                if ty.as_str().starts_with("souls:body-of") && ends.contains(&soul) =>
            {
                ends.into_iter().find(|e| *e != soul)
            }
            _ => None,
        })
        .expect("the Soul's body is in the log")
}

// --- The speakers ---------------------------------------------------------------------------------------------------

/// A Soul that acts on the world's own socket.
struct Speaker {
    soul: Id,
    lineage: Scope,
    socket: PathBuf,
    link: Option<UnixStream>,
    sequence: u64,
}
impl Speaker {
    /// One act, sent until the world answers it: over a restart, again under the same number.
    fn act(&mut self, verb: &str, target: Option<Id>, parameters: BTreeMap<u64, Value>) {
        self.sequence += 1;
        let intent = Intent {
            actor: Actor::Soul(self.soul),
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters,
            sequence: self.sequence,
            basis: Version {
                lineage: self.lineage,
                zone: Id::new(self.lineage, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: answers::now() + 120_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&intent.to_value()).unwrap();
        let until = Instant::now() + Duration::from_secs(120);
        loop {
            assert!(Instant::now() < until, "{verb} is not answered");
            if let Some(answer) = self.ask(&bytes) {
                assert_eq!(answer.0, 1, "{verb}: a receipt, not {}", answer.1);
                return;
            }
            self.link = None;
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    /// The final answer to `bytes`: its kind and its reason; none when the connection ended first.
    fn ask(&mut self, bytes: &[u8]) -> Option<(u64, String)> {
        if self.link.is_none() {
            self.link = Some(UnixStream::connect(&self.socket).ok()?);
        }
        let s = self.link.as_mut()?;
        s.set_read_timeout(Some(Duration::from_secs(30))).ok()?;
        s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .ok()?;
        s.write_all(bytes).ok()?;
        loop {
            let mut len = [0u8; 4];
            s.read_exact(&mut len).ok()?;
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            s.read_exact(&mut frame).ok()?;
            let Value::Map(m) = decode(&frame).unwrap().value else {
                continue;
            };
            let Some(Value::Map(a)) = m.get(&2) else {
                continue;
            };
            match (a.get(&2), a.get(&3)) {
                (Some(Value::Uint(n)), Some(Value::Uint(kind)))
                    if *n == self.sequence && *kind != 3 =>
                {
                    return Some((*kind, format!("{a:?}")));
                }
                _ => {}
            }
        }
    }
    fn walk(&mut self, ground: Id, x_mm: i64, z_mm: i64) {
        let int = |v: i64| {
            u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
        };
        let to = Value::Array(vec![int(x_mm * 1000), int(0), int(z_mm * 1000)]);
        self.act("eden:walk", Some(ground), BTreeMap::from([(1, to)]));
    }
    /// `line`, whispered to `to`, or aloud.
    fn say(&mut self, to: Option<Id>, line: &str) {
        let words = Value::Bytes(line.as_bytes().to_vec());
        let words = Value::Map(BTreeMap::from([(worldd::words::WORDS, words)]));
        let verb = to.map_or("eden:say", |_| "eden:whisper");
        self.act(verb, to, BTreeMap::from([(1, words)]));
    }
}

// --- The gateway ----------------------------------------------------------------------------------------------------

/// A gateway on threads of its own, as `gatewayd` starts one with `--inbox-dir`.
struct Gate {
    threads: tokio::runtime::Runtime,
    gw: Arc<Gateway>,
    inbox: Arc<inbox::Runtime>,
}
impl Gate {
    fn start(d: &Path, socket: &Path, grant: Grant, token: &Token) -> Gate {
        let threads = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let mut tokens = Tokens::default();
        tokens.add(grant, token.hash());
        let log: Log = Arc::new(|l| println!("  gateway: {l}"));
        let gw = Gateway::with_receipts(tokens, vec![0x12, 0x20], log, Receipts::off());
        let folder = (d.join("inbox"), d.join("profiles"));
        let inbox = threads
            .block_on(inbox::Runtime::open_when_free(folder.0, folder.1, &*gw.log))
            .expect("the kept inbox opens");
        assert!(gw.inbox.set(inbox.clone()).is_ok());
        {
            let _on = threads.enter();
            inbox.restore(&gw);
        }
        threads.spawn(views::run(gw.clone(), socket.with_extension("views")));
        threads.spawn(world_link::run(gw.clone(), socket.to_owned()));
        Gate { threads, gw, inbox }
    }
    /// Ends it: asked to (`gatewayd` at a SIGTERM), or at once.
    fn end(self, asked: bool) {
        if asked {
            self.gw.closing.send_replace(true);
            let until = Instant::now() + Duration::from_secs(5);
            while (self.gw.closing.receiver_count() > 0 || self.inbox.waiting() > 0)
                && Instant::now() < until
            {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.threads.shutdown_timeout(Duration::from_secs(5));
    }
    /// The inbox as the Soul's client reads it: each line kept (its id and its words), the words lost by count, and
    /// whether it says that it is complete.
    fn read(&self, grant: Grant) -> Option<Kept> {
        kept(&self.inbox.frame(&self.gw, grant)?)
    }
    fn ack(&self, grant: Grant, ids: &[String]) {
        let ids: Vec<_> = ids.iter().map(|i| format!("\"{i}\"")).collect();
        let raw = format!(r#"{{"inboxAck":{{"ids":[{}]}}}}"#, ids.join(","));
        assert!(self.inbox.ack(&self.gw, grant, &raw));
    }
}
struct Kept {
    items: Vec<(String, String)>,
    lost: i128,
    complete: bool,
}
/// The inbox a text frame of the gateway holds, if it holds one.
fn kept(frame: &str) -> Option<Kept> {
    let frame = json::parse(frame).ok()?;
    let inbox = frame.get("inbox")?;
    let items = inbox.get("items").and_then(Json::arr).unwrap();
    let text = |i: &Json, k: &str| i.get(k).and_then(Json::str).unwrap_or("").to_owned();
    let lost = |k: &str| match inbox.get("losses").and_then(|l| l.get(k)) {
        Some(Json::Int(n)) => *n,
        _ => -1,
    };
    Some(Kept {
        items: items
            .iter()
            .map(|i| (text(i, "id"), text(i, "words")))
            .collect(),
        lost: lost("overflow") + lost("expired"),
        complete: inbox.get("coverage").and_then(|c| c.get("complete")) == Some(&Json::Bool(true)),
    })
}

// --- The burst ------------------------------------------------------------------------------------------------------

/// What restarts in the middle of the burst.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Restart {
    /// The gateway, asked to stop as an upgrade does, back after a second.
    Gateway,
    /// The gateway, ended at once.
    GatewayKilled,
    /// The world, ended at once; the gateway stays.
    World,
    /// A release: the world is stopped and started, then the gateway (`release.sh move`).
    Both,
    /// The other order: the gateway is stopped, the world stopped and started, and only then a gateway starts.
    WorldBehind,
    /// The world, ended at once and started from an older copy of itself: what was said since is no part of it.
    WorldBack,
    /// The same while no gateway runs: one starts only when the world is past every second the last one had heard.
    WorldBackBehind,
    /// The gateway, asked to stop; the Soul has another name when it is back.
    Renamed,
}
impl Restart {
    fn back(self) -> bool {
        matches!(self, Restart::WorldBack | Restart::WorldBackBehind)
    }
}

/// A copy of the folder `from` at `to`.
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for f in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let to = to.join(f.file_name());
        if f.file_type().unwrap().is_dir() {
            copy(&f.path(), &to);
        } else {
            std::fs::copy(f.path(), to).unwrap();
        }
    }
}

/// Says [`LINES`] lines to an away Soul, restarts `what` after the first [`BEFORE`], and holds the inbox against what was
/// said. `every`: the bytes of log between two checkpoints of the world. `whole`: the world can answer for all of it;
/// otherwise a line may be missing, never in silence.
fn burst(tag: &str, what: Restart, every: &str, whole: bool) {
    let d = std::env::temp_dir().join(format!("souls-9515-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let sockets = world_child::socket_dir(&format!("{tag}-{}", std::process::id()));
    let socket = sockets.join("s");
    let (dir, lineage, ground, souls) = seed(&d);
    let mut world = Some(serve(&dir, &socket, every));
    let speaker = |n: usize| Speaker {
        soul: souls[n],
        lineage,
        socket: socket.clone(),
        link: None,
        sequence: 0,
    };
    // The away Soul has a body in the world and no client; the two who speak to it stand a step away.
    speaker(0).walk(ground, -40_000, 30_000);
    let ada = body_of(&dir, souls[0]);
    let mut speakers = [speaker(1), speaker(2)];
    speakers[0].walk(ground, -40_000, 31_500);
    speakers[1].walk(ground, -38_500, 30_000);

    let older = d.join("older");
    if what.back() {
        drop(world.take());
        copy(&dir, &older);
        world = Some(serve(&dir, &socket, every));
    }

    let grant = Grant::Actor(Actor::Soul(souls[0]));
    let token = Token::issue(grant).unwrap();
    let named = |name: &str| {
        let profile = format!("words {} {} -\n", grant.to_text(), to_hex(name.as_bytes()));
        std::fs::write(d.join("profiles"), profile).unwrap();
    };
    named(NAME);
    let mut gate = Some(Gate::start(&d, &socket, grant, &token));
    {
        let g = gate.as_ref().unwrap();
        let _on = g.threads.enter();
        g.inbox.register(&g.gw, grant, token.hash()).unwrap();
    }
    // Until the inbox hears all: it says that it is complete.
    let hears = Instant::now();
    while !gate.as_ref().unwrap().read(grant).unwrap().complete {
        assert!(
            hears.elapsed() < Duration::from_secs(60),
            "the inbox never says that it is complete"
        );
        speakers[0].say(None, "a line to nobody, so that the world goes on");
        std::thread::sleep(Duration::from_millis(200));
    }

    let from = Instant::now();
    let ms = move |t: Instant| t.duration_since(from).as_millis();
    // Each line: when it was sent, and when the world had answered it.
    let said = Arc::new(Mutex::new(BTreeMap::<String, (u128, u128)>::new()));
    let talk: Vec<_> = speakers
        .into_iter()
        .enumerate()
        .map(|(k, mut s)| {
            let said = said.clone();
            std::thread::spawn(move || {
                for n in (k..LINES).step_by(2) {
                    let line = format!("{NAME}, line {n}");
                    let sent = Instant::now();
                    s.say((k == 1).then_some(ada), &line);
                    let took = (ms(sent), ms(Instant::now()));
                    said.lock().unwrap().insert(line, took);
                    std::thread::sleep(PAUSE);
                }
                s
            })
        })
        .collect();
    while said.lock().unwrap().len() < BEFORE {
        std::thread::sleep(Duration::from_millis(2));
    }
    // The first lines were read by the Soul's own client: they must not come again.
    let mut acked: BTreeSet<String> = BTreeSet::new();
    let mut events = Vec::new();
    let mut tell = |what: &str| events.push((ms(Instant::now()), what.to_owned()));
    let read = gate.as_ref().unwrap().read(grant).unwrap();
    let ids: Vec<String> = read
        .items
        .iter()
        .take(5)
        .map(|(id, _)| id.clone())
        .collect();
    gate.as_ref().unwrap().ack(grant, &ids);
    acked.extend(read.items.into_iter().take(5).map(|(_, words)| words));

    let end_gate =
        |gate: &mut Option<Gate>| gate.take().unwrap().end(what != Restart::GatewayKilled);
    let world_again = |world: &mut Option<Served>| {
        drop(world.take());
        *world = Some(serve(&dir, &socket, every));
    };
    let world_older = |world: &mut Option<Served>| {
        drop(world.take());
        std::fs::remove_dir_all(&dir).unwrap();
        copy(&older, &dir);
        *world = Some(serve(&dir, &socket, every));
    };
    let second = Duration::from_secs(1);
    match what {
        Restart::Gateway | Restart::GatewayKilled | Restart::Renamed => {
            tell("the gateway stops");
            end_gate(&mut gate);
            tell("the gateway is gone");
            if what == Restart::Renamed {
                named("somebody else");
            }
            std::thread::sleep(second);
            gate = Some(Gate::start(&d, &socket, grant, &token));
            tell("a gateway starts");
        }
        Restart::World => {
            tell("the world is killed");
            world_again(&mut world);
            tell("the world listens");
        }
        Restart::WorldBack => {
            // The last lines have come to the gateway and wait for their proof, which the world's next seal gives: they
            // are proven by the world that comes back, after lines that have their numbers were said to it.
            std::thread::sleep(Duration::from_millis(50));
            tell("the world is killed");
            world_older(&mut world);
            tell("the world listens");
        }
        Restart::WorldBackBehind => {
            tell("the gateway stops");
            end_gate(&mut gate);
            tell("the world is killed");
            world_older(&mut world);
            tell("the world listens");
            // Past every second the gateway had heard: it cannot be told by the second alone that the world went back.
            std::thread::sleep(2 * second);
            gate = Some(Gate::start(&d, &socket, grant, &token));
            tell("a gateway starts");
        }
        Restart::Both => {
            tell("the world is stopped");
            stop(world.take().unwrap(), &dir, every);
            world = Some(serve(&dir, &socket, every));
            tell("the world listens");
            std::thread::sleep(second);
            tell("the gateway stops");
            end_gate(&mut gate);
            gate = Some(Gate::start(&d, &socket, grant, &token));
            tell("a gateway starts");
        }
        Restart::WorldBehind => {
            tell("the gateway stops");
            end_gate(&mut gate);
            tell("the gateway is gone");
            std::thread::sleep(second);
            tell("the world is stopped");
            stop(world.take().unwrap(), &dir, every);
            world = Some(serve(&dir, &socket, every));
            tell("the world listens");
            gate = Some(Gate::start(&d, &socket, grant, &token));
            tell("a gateway starts");
        }
    }
    let gate = gate.unwrap();
    let hears = Instant::now();
    while gate.gw.views.held() == 0 && hears.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(5));
    }
    tell("the inbox listens again");
    let mut speakers: Vec<Speaker> = talk
        .into_iter()
        .map(|t| t.join().expect("a speaker"))
        .collect();
    tell("the last line is said");
    let said = said.lock().unwrap().clone();
    assert_eq!(said.len(), LINES);

    // Until every line is there, at most 15 s.
    let mut got = gate.read(grant).unwrap();
    let missing = |got: &Kept| -> Vec<String> {
        let here = |l: &String| acked.contains(l) || got.items.iter().any(|(_, w)| w == l);
        said.keys().filter(|l| !here(l)).cloned().collect()
    };
    let waits = Instant::now();
    while !missing(&got).is_empty() && waits.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
        got = gate.read(grant).unwrap();
    }
    let mut lost: Vec<(u128, u128, String)> = missing(&got)
        .into_iter()
        .map(|l| (said[&l].0, said[&l].1, l))
        .collect();
    lost.sort();
    // Whether the inbox says that it is complete, at any moment of the next seconds, while the world goes on: in a quiet
    // one no inbox says so for long, which would tell nothing of a line that is missing.
    let wanted = whole && !what.back();
    let asks = Instant::now();
    let mut complete = false;
    while !complete && asks.elapsed() < Duration::from_secs(if wanted { 15 } else { 6 }) {
        speakers[0].say(None, "a line to nobody, so that the world goes on");
        std::thread::sleep(Duration::from_millis(100));
        complete = gate.read(grant).unwrap().complete;
    }
    println!(
        "[{tag}] {what:?}, a checkpoint each {every} bytes: {} lines said, {} kept, {} lost; losses told {}; complete {}",
        said.len(),
        said.len() - lost.len(),
        lost.len(),
        got.lost,
        complete
    );
    for (at, what) in &events {
        println!("  {at:>6} ms  {what}");
    }
    for (sent, answered, line) in &lost {
        println!("  LOST {line:?}: sent {sent} ms, answered {answered} ms");
    }
    let words: Vec<&String> = got.items.iter().map(|(_, w)| w).collect();
    let once: BTreeSet<&&String> = words.iter().collect();
    assert_eq!(once.len(), words.len(), "a line came twice: {words:?}");
    let again: Vec<_> = words.iter().filter(|w| acked.contains(**w)).collect();
    assert!(again.is_empty(), "read already, and here again: {again:?}");
    if what.back() {
        // What was said just before its end no world has any more; the inbox says that words may be missing. What was
        // said to the world that came back is there.
        let back = events
            .iter()
            .find(|(_, e)| e == "the world listens")
            .unwrap()
            .0;
        lost.retain(|(_, answered, _)| *answered >= back);
        assert!(!complete, "it cannot know that");
    }
    if whole {
        assert!(lost.is_empty(), "{} of {LINES} lines lost", lost.len());
    } else if !lost.is_empty() {
        assert!(!complete, "{} lines lost in silence", lost.len());
    }
    // All of it is there, so it says so, once it has caught up.
    assert!(
        !wanted || complete,
        "every line is here, and the inbox says that it is not complete"
    );
    gate.end(true);
    drop(world);
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&sockets);
}

/// A checkpoint each 8 MiB of log, as a world is served (`serve::EVERY`): none falls in a run this short.
const FAR: &str = "8388608";
/// A checkpoint every few entries: the last one stands just before the world's end.
const CLOSE: &str = "2048";

#[test]
fn i9515_words_said_while_the_gateway_restarts_are_kept() {
    burst("gw", Restart::Gateway, FAR, true);
}
#[test]
fn i9515_words_said_after_a_gateway_was_killed_are_kept() {
    burst("gk", Restart::GatewayKilled, FAR, true);
}
#[test]
fn i9515_words_said_while_the_world_restarts_are_kept() {
    burst("w", Restart::World, FAR, true);
}
#[test]
fn i9515_words_said_just_before_a_worlds_checkpoint_and_its_restart_are_kept_or_told() {
    burst("wc", Restart::World, CLOSE, false);
}
#[test]
fn i9515_words_said_to_a_world_back_from_an_older_state_are_kept_and_it_is_told() {
    burst("back", Restart::WorldBack, FAR, true);
}
#[test]
fn i9515_a_gateway_after_a_world_back_from_an_older_state_is_told() {
    burst("late", Restart::WorldBackBehind, FAR, true);
}
#[test]
fn i9515_words_said_to_a_name_the_soul_no_longer_has_are_told() {
    burst("name", Restart::Renamed, FAR, false);
}
#[test]
fn i9515_words_said_over_a_release_are_kept() {
    burst("both", Restart::Both, FAR, true);
}
#[test]
fn i9515_words_said_with_no_gateway_before_the_world_restarts_are_kept() {
    burst("wf", Restart::WorldBehind, FAR, true);
}
#[test]
fn i9515_words_said_with_no_gateway_before_a_worlds_checkpoint_are_kept_or_told() {
    burst("wb", Restart::WorldBehind, CLOSE, false);
}

// --- A switch back --------------------------------------------------------------------------------------------------

/// `gatewayd` as a program, of any build, with its inbox in the world's folder, as a placed world's.
struct Program {
    child: Child,
    url: String,
    /// Read until the program ends: a full pipe would stop it.
    _lines: std::sync::mpsc::Receiver<String>,
}
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Program {
    fn start(build: &Path, dir: &Path, socket: &Path) -> Program {
        let mut child = Command::new(build)
            .arg("--listen")
            .arg(format!("{}:0", std::net::Ipv4Addr::LOCALHOST))
            .arg("--world")
            .arg(socket)
            .arg("--tokens")
            .arg(dir.join("tokens"))
            .arg("--inbox-dir")
            .arg(dir.join("inbox"))
            .args(["--build", &format!("1220{}", "ab".repeat(32))])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap_or_else(|e| panic!("{}: {e}", build.display()));
        let (tx, lines) = channel();
        let out = child.stdout.take().expect("stdout");
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        });
        let listens = world_child::line(&lines, child.id(), "listening ", 60);
        let at = listens.trim_start_matches("listening ").trim();
        let url = format!("ws://{at}{}", gatewayd::socket::PATH);
        Program {
            child,
            url,
            _lines: lines,
        }
    }
    /// Stops it as its unit does: by SIGTERM, and waits for its end.
    fn stop(mut self) {
        let pid = libc::pid_t::try_from(self.child.id()).unwrap();
        // SAFETY: a signal to this test's own child, which is not waited for yet, so its id is still its own.
        assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
        self.child.wait().unwrap();
    }
    /// The Soul's client signs in, is given its inbox, says that it has read the `read` oldest, and goes again: what it
    /// was given, the read ones first. Those are gone at its next visit.
    fn visit(&self, token: &str, read: usize) -> Kept {
        let threads = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (given, ids) = threads.block_on(async {
            let (mut ws, _) = tokio_tungstenite::connect_async(&self.url).await.unwrap();
            let hello = Hello {
                protocol: PROTOCOL,
                build: Vec::new(),
                refused: None,
                other: None,
            };
            let sign_in = BTreeMap::from([(1, Value::Text(Name::new(token).unwrap()))]);
            for m in [
                hello.to_bytes().unwrap(),
                encode(&Value::Map(sign_in)).unwrap(),
            ] {
                ws.send(Message::Binary(m.into())).await.unwrap();
            }
            let given = next_inbox(&mut ws).await;
            let ids: Vec<String> = given.items.iter().take(read).map(|i| i.0.clone()).collect();
            if !ids.is_empty() {
                let quoted: Vec<_> = ids.iter().map(|i| format!("\"{i}\"")).collect();
                let ack = format!(r#"{{"inboxAck":{{"ids":[{}]}}}}"#, quoted.join(","));
                ws.send(Message::Text(ack.into())).await.unwrap();
            }
            let _ = ws.close(None).await;
            (given, ids)
        });
        // The gateway does not answer what is read; a client sees it as it comes again.
        let from = Instant::now();
        while !ids.is_empty()
            && self
                .visit(token, 0)
                .items
                .iter()
                .any(|i| ids.contains(&i.0))
        {
            assert!(from.elapsed() < 10 * second(), "what was read is kept");
        }
        given
    }
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// The inbox the gateway sends next.
async fn next_inbox(ws: &mut Ws) -> Kept {
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let m = tokio::time::timeout_at(until, ws.next()).await;
        let m = m.expect("an inbox comes").expect("it stays").unwrap();
        assert!(!matches!(m, Message::Close(_)), "it is let in: {m:?}");
        if let Message::Text(t) = &m
            && let Some(k) = kept(t.as_str())
        {
            return k;
        }
    }
}

/// A release that is taken back: this build's gateway, then the last release's (`OLD_GATEWAYD`), then this one again
/// (`NEW_GATEWAYD`), each the whole program, on one inbox folder before one world that goes on. The last release's reads
/// what this one kept; and this one has every line at the end, those said while no gateway or the other one ran too,
/// each once and none that was read. Run by `v2/tools/ops/release/inbox-switch-back.sh`, which builds the two.
#[test]
#[ignore = "needs two builds of gatewayd: v2/tools/ops/release/inbox-switch-back.sh"]
fn i9515_the_last_releases_gateway_and_this_one_share_an_inbox() {
    let build = |k: &str| PathBuf::from(std::env::var(k).expect("inbox-switch-back.sh names it"));
    let (old, new) = (build("OLD_GATEWAYD"), build("NEW_GATEWAYD"));
    let d = std::env::temp_dir().join(format!("souls-9515-back-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let sockets = world_child::socket_dir(&format!("sb-{}", std::process::id()));
    let socket = sockets.join("s");
    let (dir, lineage, ground, souls) = seed(&d);
    let world = serve(&dir, &socket, FAR);
    let speaker = |n: usize| Speaker {
        soul: souls[n],
        lineage,
        socket: socket.clone(),
        link: None,
        sequence: 0,
    };
    speaker(0).walk(ground, -40_000, 30_000);
    let ada = body_of(&dir, souls[0]);
    let mut speakers = [speaker(1), speaker(2)];
    speakers[0].walk(ground, -40_000, 31_500);
    speakers[1].walk(ground, -38_500, 30_000);
    let grant = Grant::Actor(Actor::Soul(souls[0])).to_text();
    let tokens = std::fs::read_to_string(dir.join("souls.tokens")).unwrap();
    let token = tokens.lines().find(|t| t.starts_with(&format!("{grant}.")));
    let token = token.expect("the Soul's token").trim();
    let named = format!("words {grant} {} -\n", to_hex(NAME.as_bytes()));
    std::fs::write(dir.join("tokens.souls"), named).unwrap();

    let mut said: Vec<String> = Vec::new();
    let mut say = |lines: usize| -> String {
        for _ in 0..lines {
            let n = said.len();
            said.push(format!("{NAME}, line {n}"));
            speakers[n % 2].say((n % 2 == 1).then_some(ada), &said[n]);
            std::thread::sleep(PAUSE);
        }
        said.last().unwrap().clone()
    };
    let has = |k: &Kept, line: &str| k.items.iter().any(|(_, w)| w == line);
    // Until a gateway that has just started has what is said now.
    let hears = |gate: &Program, say: &mut dyn FnMut(usize) -> String| {
        let from = Instant::now();
        loop {
            let line = say(1);
            std::thread::sleep(second());
            if has(&gate.visit(token, 0), &line) {
                return;
            }
            assert!(from.elapsed() < Duration::from_secs(40), "it hears nothing");
        }
    };
    let mut read: BTreeSet<String> = BTreeSet::new();
    let mut steps: Vec<(&str, usize, Vec<String>)> = Vec::new();

    let gate = Program::start(&new, &dir, &socket);
    gate.visit(token, 0);
    hears(&gate, &mut say);
    say(8);
    // Its folder says how far it has heard, as it does each few seconds.
    std::thread::sleep(6 * second());
    let first = gate.visit(token, 3);
    read.extend(first.items.iter().take(3).map(|(_, w)| w.clone()));
    let words = |k: &Kept| k.items.iter().map(|(_, w)| w.clone()).collect::<Vec<_>>();
    steps.push(("this build", 3, words(&first)));
    gate.stop();
    assert!(dir.join("inbox/heard").is_file(), "how far it has heard");

    say(4);
    let gate = Program::start(&old, &dir, &socket);
    let back = gate.visit(token, 0);
    let unread: Vec<String> = words(&first).into_iter().skip(3).collect();
    assert!(words(&back).starts_with(&unread), "it reads what was kept");
    hears(&gate, &mut say);
    let heard = say(1);
    say(7);
    std::thread::sleep(second());
    let second_visit = gate.visit(token, 3);
    assert!(has(&second_visit, &heard), "and keeps more beside it");
    read.extend(second_visit.items.iter().take(3).map(|(_, w)| w.clone()));
    steps.push(("the last release", 3, words(&second_visit)));
    gate.stop();

    say(4);
    let gate = Program::start(&new, &dir, &socket);
    hears(&gate, &mut say);
    say(8);
    let from = Instant::now();
    let (last, missing) = loop {
        let k = gate.visit(token, 0);
        let missing: Vec<String> = said
            .iter()
            .filter(|l| !read.contains(*l) && !has(&k, l))
            .cloned()
            .collect();
        if missing.is_empty() || from.elapsed() > Duration::from_secs(15) {
            break (k, missing);
        }
        std::thread::sleep(second());
    };
    steps.push(("this build again", 0, words(&last)));
    for (who, read, words) in &steps {
        println!("{who}: {} kept, {read} read then", words.len());
    }
    println!(
        "{} lines said, {} read, {} missing; losses told {}; complete {}",
        said.len(),
        read.len(),
        missing.len(),
        last.lost,
        last.complete
    );
    let words = words(&last);
    let once: BTreeSet<&String> = words.iter().collect();
    assert_eq!(once.len(), words.len(), "a line came twice: {words:?}");
    let again: Vec<_> = words.iter().filter(|w| read.contains(*w)).collect();
    assert!(again.is_empty(), "read already, and here again: {again:?}");
    assert!(missing.is_empty(), "lines lost: {missing:?}");
    gate.stop();
    drop(world);
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&sockets);
}

/// A second.
fn second() -> Duration {
    Duration::from_secs(1)
}
