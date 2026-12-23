//! S2 (0.133): one noisy agent does not slow the others. The real `gatewayd` program in front of a stand-in world that
//! takes intents as a world's tick does: it reads its link as fast as it comes, first come first served, and answers
//! at most [`PER_TICK`] intents each tick (200 a second at 50 ms a tick). One agent sends 200 intents a second and 99
//! send one every 4 s; the 99's receipt time, typical (the median) and worst 1 in 20, stays within 10 % of a run
//! without the flood, because the gateway keeps each agent's place in the world's line (`world_link.rs`, Turns).
//!
//! **Counted in the world's ticks, not the machine's milliseconds** (#8757). A receipt comes at a tick, so its time is
//! the ticks it waited; the rest is this machine's. On a clock, each run fell differently between its own ticks, and a
//! busy machine gave the flooded gateway less time than the calm one: beside a load, 1 run in 20 said 10.4 % with no
//! agent waiting a tick longer. So the test makes the ticks itself: at each, the flood stands in the world's line as
//! far as the gateway lets it before a quiet agent sends (its worst case), and then the world answers.
//!
//! The run also reports the sockets one gateway holds, its memory per socket (its resident memory with the 100 signed
//! in, less before, over 100): this machine's figures, asserted nowhere. The time from a quiet agent's send to the
//! world's line is reported too, and its typical value stays under one tick ([`TICK_MS`]) with and without the flood:
//! the ticks are made only once a send has come through, so a slow gateway would cost none of them.
//!
//! S2_REPORT=1 prints the figures.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use gatewayd::world_link::TURN;
use replica::effects::Actor;
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::ids::{Id, Scope, Version, sha256};
use replica::intents::{Answer, Hello, Intent, PROTOCOL};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::{TcpStream, UnixListener};
use tokio::sync::Notify;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const BUILD: &str = "1220abcd";
const LINEAGE: Scope = Scope([7; 16]);
/// The intents the stand-in world answers in each tick.
const PER_TICK: usize = 10;
/// A world's tick: an intent that takes longer through the gateway misses the tick it was sent for.
const TICK_MS: f64 = 50.0;
/// The ticks of a run: 20 s of a world that ticks every 50 ms.
const TICKS: u64 = 400;
/// The quiet agents, the ticks between two sends of one (4 s), and the flood's sends each tick (200 a second).
const QUIET: u64 = 99;
const EVERY: u64 = 80;
const FLOOD: u64 = 10;
/// Past this the gateway holds something it should have passed on: the run fails and says what. Not a figure.
const STUCK: Duration = Duration::from_secs(60);

fn version(sequence: u64) -> Version {
    Version {
        lineage: LINEAGE,
        zone: Id::new(LINEAGE, 0).unwrap(),
        epoch: 1,
        sequence,
    }
}

fn actor(n: u64) -> Actor {
    Actor::Soul(Id::new(Scope([1; 16]), n).unwrap())
}

/// The number [`actor`] was given.
fn number(a: &Actor) -> u64 {
    match a {
        Actor::Soul(id) => id.counter(),
        _ => unreachable!("every agent here is a Soul"),
    }
}

fn intent(n: u64, sequence: u64) -> Vec<u8> {
    let i = Intent {
        actor: actor(n),
        verb: Name::new("eden:wave").unwrap(),
        target: None,
        parameters: BTreeMap::new(),
        sequence,
        basis: version(0).to_value(),
        expiry: 60_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    encode(&i.to_value()).unwrap()
}

/// The stand-in world: its line, which its link fills as fast as it comes, and the other half of the link, by which a
/// tick answers.
#[derive(Default)]
struct World {
    line: Mutex<Line>,
    came: Notify,
    answers: tokio::sync::Mutex<Option<OwnedWriteHalf>>,
}

#[derive(Default)]
struct Line {
    waiting: VecDeque<Intent>,
    /// How many of each agent's intents ever came.
    came: BTreeMap<u64, u64>,
    answered: u64,
}

impl World {
    /// Reads the gateway's link into the line, for as long as it lives.
    async fn read(self: Arc<World>, listener: UnixListener) {
        while let Ok((s, _)) = listener.accept().await {
            let (mut read, write) = s.into_split();
            *self.answers.lock().await = Some(write);
            loop {
                let mut len = [0u8; 4];
                if read.read_exact(&mut len).await.is_err() {
                    break;
                }
                let mut bytes = vec![0u8; u32::from_be_bytes(len) as usize];
                if read.read_exact(&mut bytes).await.is_err() {
                    break;
                }
                if let Ok(i) = Intent::read(&bytes) {
                    let mut l = self.line.lock().unwrap();
                    *l.came.entry(number(&i.actor)).or_default() += 1;
                    l.waiting.push_back(i);
                    drop(l);
                    self.came.notify_one();
                }
            }
        }
    }

    /// Waits until `n` of agent `a`'s intents have come to the line.
    async fn until_came(&self, a: u64, n: u64) {
        let come = || {
            let l = self.line.lock().unwrap();
            l.came.get(&a).copied().unwrap_or(0)
        };
        let all = async {
            while come() < n {
                self.came.notified().await;
            }
        };
        if tokio::time::timeout(STUCK, all).await.is_err() {
            panic!(
                "the gateway passed on {} of agent {a}'s {n} intents",
                come()
            );
        }
    }

    /// One tick: answers the first [`PER_TICK`] of the line, and gives each one's agent and sequence.
    async fn tick(&self) -> Vec<(u64, u64)> {
        let (taken, first) = {
            let mut l = self.line.lock().unwrap();
            let n = l.waiting.len().min(PER_TICK);
            let taken: Vec<Intent> = l.waiting.drain(..n).collect();
            let first = l.answered + 1;
            l.answered += n as u64;
            (taken, first)
        };
        let mut link = self.answers.lock().await;
        let write = link.as_mut().expect("the gateway's link");
        let mut answered = Vec::new();
        for (at, i) in (first..).zip(taken) {
            let agent = number(&i.actor);
            let answer = Answer::Receipt {
                actor: i.actor,
                sequence: i.sequence,
                intent: Id::new(LINEAGE, at).unwrap(),
                entries: vec![at],
                names: BTreeMap::new(),
            };
            let frame = encode(&Value::Map(
                [(1, version(at).to_value()), (2, answer.to_value())].into(),
            ))
            .unwrap();
            let len = u32::try_from(frame.len()).unwrap().to_be_bytes();
            write.write_all(&len).await.unwrap();
            write.write_all(&frame).await.unwrap();
            answered.push((agent, i.sequence));
        }
        answered
    }
}

/// The gateway program and the address it listens on.
struct Gatewayd(Child, String);

impl Drop for Gatewayd {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn gatewayd(world: &std::path::Path, tokens: &std::path::Path) -> Gatewayd {
    let mut child = Command::new(env!("CARGO_BIN_EXE_gatewayd"))
        .args(["--listen", "127.0.0.1:0", "--world"])
        .arg(world)
        .arg("--tokens")
        .arg(tokens)
        .args(["--build", BUILD])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("gatewayd starts");
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let addr = loop {
        let l = lines
            .next()
            .expect("gatewayd says where it listens")
            .unwrap();
        if let Some(a) = l.strip_prefix("listening ") {
            break a.to_owned();
        }
    };
    Gatewayd(child, addr)
}

/// Resident memory of process `pid`, kB.
fn rss_kb(pid: u32) -> u64 {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or(0)
}

async fn next(ws: &mut Ws) -> Option<Value> {
    loop {
        match ws.next().await? {
            Ok(Message::Binary(b)) => return Some(decode(&b).unwrap().value),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// Connects, exchanges first frames and signs in.
async fn connect(addr: &str, token: &str) -> Ws {
    let url = format!("ws://{addr}{}", gatewayd::socket::PATH);
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL,
        build: replica::encode::from_hex(BUILD).unwrap(),
        refused: None,
        other: None,
    };
    ws.send(Message::Binary(hello.to_bytes().unwrap().into()))
        .await
        .unwrap();
    next(&mut ws).await.unwrap();
    let sign_in = encode(&Value::Map(
        [(1, Value::Text(Name::new(token).unwrap()))].into(),
    ))
    .unwrap();
    ws.send(Message::Binary(sign_in.into())).await.unwrap();
    next(&mut ws).await.unwrap();
    ws
}

fn sequence_of(v: &Value) -> Option<u64> {
    let Value::Map(m) = v else { return None };
    let Some(Value::Map(a)) = m.get(&2) else {
        return None;
    };
    match a.get(&2) {
        Some(Value::Uint(s)) => Some(*s),
        _ => None,
    }
}

/// One run's figures.
struct Arm {
    /// The quiet agents' receipt times, in ticks, sorted: 1 is the tick after the send.
    ticks: Vec<f64>,
    /// The time from each quiet send to the world's line, ms, sorted.
    through: Vec<f64>,
    sockets: usize,
    /// The gateway's memory per socket, kB.
    per_socket: f64,
}

/// One arm: 99 quiet agents (and, with `flood`, the noisy one) on a fresh gateway and world, over [`TICKS`].
// The time through the gateway is reported, not judged: it is the real clock's.
#[allow(clippy::disallowed_methods)]
async fn arm(name: &str, flood: bool) -> Arm {
    // #7515: the run's folder, which holds its sockets, in the system's temporary folder, never the build folder.
    let dir = std::env::temp_dir().join(format!("gw-s2-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let world_path = dir.join("w.sock");
    let world = Arc::new(World::default());
    let link = tokio::spawn(world.clone().read(UnixListener::bind(&world_path).unwrap()));
    // Tokens: agent 0 floods, 1..=99 are quiet.
    let mut lines = String::new();
    let mut tokens = Vec::new();
    for n in 0..=QUIET {
        let grant = format!("soul-{}-{n}", to_hex(&[1; 16]));
        let mut secret = [0u8; 32];
        secret[..8].copy_from_slice(&(n + 1).to_be_bytes());
        let token = format!("{grant}.{}", to_hex(&sha256(&secret)));
        lines.push_str(&format!("{grant} {}\n", to_hex(&sha256(token.as_bytes()))));
        tokens.push(token);
    }
    let tokens_path = dir.join("tokens.txt");
    std::fs::write(&tokens_path, lines).unwrap();
    let gw = gatewayd(&world_path, &tokens_path);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = rss_kb(gw.0.id());
    let mut quiet = Vec::new();
    for n in 1..=QUIET {
        quiet.push(connect(&gw.1, &tokens[n as usize]).await);
    }
    let noisy = connect(&gw.1, &tokens[0]).await;
    let sockets = quiet.len() + 1;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let per_socket = rss_kb(gw.0.id()).saturating_sub(before) as f64 / sockets as f64;

    // The noisy agent's receipts are read as they come, so its socket never fills.
    let (mut noisy, mut heard) = noisy.split();
    let hearing = tokio::spawn(async move { while heard.next().await.is_some() {} });
    let (mut flooded, mut flood_answered) = (0, 0);
    // Each quiet intent not yet answered: its agent's place in `quiet`, and the tick it was sent before.
    let mut open = BTreeMap::new();
    let (mut ticks, mut through) = (Vec::new(), Vec::new());
    // Past the last send the world ticks on until every quiet intent is answered.
    for tick in 0.. {
        if tick >= TICKS && open.is_empty() {
            break;
        }
        if flood && tick < TICKS {
            for _ in 0..FLOOD {
                flooded += 1;
                let bytes = intent(0, flooded).into();
                noisy.send(Message::Binary(bytes)).await.unwrap();
            }
            // The flood stands in the line as far as the gateway lets it, before anyone else sends.
            let line = flooded.min(flood_answered + TURN as u64);
            world.until_came(0, line).await;
        }
        for (k, ws) in quiet.iter_mut().enumerate() {
            // Spread over the period, so the quiet agents do not all send before one tick.
            if tick >= TICKS || tick % EVERY != k as u64 * EVERY / QUIET {
                continue;
            }
            let (n, s) = (k as u64 + 1, tick / EVERY + 1);
            let sent = Instant::now();
            let bytes = intent(n, s).into();
            ws.send(Message::Binary(bytes)).await.unwrap();
            world.until_came(n, s).await;
            through.push(sent.elapsed().as_secs_f64() * 1000.0);
            open.insert((n, s), (k, tick));
        }
        for (who, s) in world.tick().await {
            if who == 0 {
                flood_answered += 1;
                continue;
            }
            let (k, sent) = open.remove(&(who, s)).expect("answered once");
            let receipt = async {
                while sequence_of(&next(&mut quiet[k]).await.expect("an answer")) != Some(s) {}
            };
            tokio::time::timeout(STUCK, receipt)
                .await
                .expect("the receipt reaches its agent");
            ticks.push((tick - sent + 1) as f64);
        }
    }
    hearing.abort();
    link.abort();
    ticks.sort_by(f64::total_cmp);
    through.sort_by(f64::total_cmp);
    Arm {
        ticks,
        through,
        sockets,
        per_socket,
    }
}

fn at(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn s2_a_flooding_agent_leaves_the_others_receipt_times_within_ten_percent() {
    let (calm, noisy) = tokio::join!(arm("calm", false), arm("noisy", true));
    let figures = [("typical", 0.5), ("worst 1 in 20", 0.95), ("worst", 1.0)]
        .map(|(what, q)| (what, at(&calm.ticks, q), at(&noisy.ticks, q)));
    if std::env::var_os("S2_REPORT").is_some() {
        println!(
            "s2: {} and {} receipts; sockets {}, memory per socket {:.1} kB",
            calm.ticks.len(),
            noisy.ticks.len(),
            calm.sockets,
            calm.per_socket
        );
        for (what, c, n) in &figures {
            println!("s2: {what}: {c} ticks without the flood, {n} with it");
        }
        for (what, q) in [("typical", 0.5), ("worst 1 in 20", 0.95)] {
            println!(
                "s2: to the world's line, {what}: {:.2} ms without the flood, {:.2} ms with it",
                at(&calm.through, q),
                at(&noisy.through, q)
            );
        }
    }
    assert!(
        calm.ticks.len() > 400 && noisy.ticks.len() > 400,
        "enough receipts: {} and {}",
        calm.ticks.len(),
        noisy.ticks.len()
    );
    for (which, a) in [("without", &calm), ("with", &noisy)] {
        let ms = at(&a.through, 0.5);
        assert!(
            ms < TICK_MS,
            "to the world's line, typical: {ms:.1} ms {which} the flood, a tick is {TICK_MS} ms"
        );
    }
    for (what, c, n) in figures {
        assert!(
            n <= c * 1.10,
            "{what}: {n} ticks with the flood, {c} without"
        );
    }
}

/// Trial: how long after a client's first answer its second comes, when the world gives both in one tick.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[allow(clippy::disallowed_methods)]
async fn trial_two_answers() {
    let dir = std::env::temp_dir().join(format!("gw-two-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let world_path = dir.join("w.sock");
    let world = Arc::new(World::default());
    let _link = tokio::spawn(world.clone().read(UnixListener::bind(&world_path).unwrap()));
    let grant = format!("soul-{}-1", to_hex(&[1; 16]));
    let token = format!("{grant}.{}", to_hex(&sha256(&[9; 32])));
    let tokens = dir.join("tokens.txt");
    std::fs::write(&tokens, format!("{grant} {}\n", to_hex(&sha256(token.as_bytes())))).unwrap();
    let gw = gatewayd(&world_path, &tokens);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut ws = connect(&gw.1, &token).await;
    if let MaybeTlsStream::Plain(s) = ws.get_ref() {
        s.set_nodelay(true).unwrap();
    }
    let (mut gaps, mut firsts) = (Vec::new(), Vec::new());
    for k in 0..40u64 {
        for s in [2 * k + 1, 2 * k + 2] {
            ws.send(Message::Binary(intent(1, s).into())).await.unwrap();
        }
        world.until_came(1, 2 * k + 2).await;
        // The client is quiet a while, as one that only listens is.
        tokio::time::sleep(Duration::from_millis(400)).await;
        let told = Instant::now();
        world.tick().await;
        while sequence_of(&next(&mut ws).await.unwrap()) != Some(2 * k + 1) {}
        let first = Instant::now();
        while sequence_of(&next(&mut ws).await.unwrap()) != Some(2 * k + 2) {}
        gaps.push(first.elapsed().as_secs_f64() * 1000.0);
        firsts.push((first - told).as_secs_f64() * 1000.0);
    }
    gaps.sort_by(f64::total_cmp);
    firsts.sort_by(f64::total_cmp);
    println!(
        "GAP first answer after {:.1} ms (median); the second after it: median {:.1}, least {:.1}, most {:.1} ms, of 40",
        at(&firsts, 0.5), at(&gaps, 0.5), gaps[0], gaps[39]
    );
}
