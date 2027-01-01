//! Engine v2 C1 (#3365): `worldd seed` makes a world folder from a loader's facts file (N2's test world, through N1's
//! loader), and `worldd serve` runs it. A Soul walks through the world's end of the gateway's socket (I1's framing);
//! the stream's files appear under `views/`; the process is killed with SIGKILL mid-run and started again: it resumes
//! from a checkpoint with the last logged tick's state hash, bodies included (A1, A2, A5).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use testkit::files::scratch;

use replica::audience::references;
use replica::effects::{Actor, Body, Change, Part};
use replica::encode::{Name, Value, decode, encode, from_hex, to_hex};
use replica::ids::{Id, Minter, Scope, Version};
use replica::intents::{Intent, Target};
use replica::rules::json;
use sim::log::{FileStore, Log};
use sim::text::{Grade, Store};
use worldd::answers::{self, STATE};

mod full_pipe;
use full_pipe::fill;
use testkit::world_child;
use world_child::{SpawnWorld, ended};

thread_local! {
    /// The acts that had their one progress answer (C20) on this test's thread.
    static PROGRESSED: std::cell::RefCell<std::collections::BTreeSet<(Vec<u8>, u64)>> =
        std::cell::RefCell::default();
}

/// Whether `frame` is an act's progress answer (C20, W11 #4087), which the answer helpers read past. An act has at
/// most one: a second fails the test.
fn progress_once(frame: &[u8]) -> bool {
    let Some(key) = answers::progress_of(frame) else {
        return false;
    };
    let first = PROGRESSED.with(|p| p.borrow_mut().insert(key));
    assert!(first, "a second progress answer for one act");
    true
}

fn worldd() -> Command {
    Command::new(env!("CARGO_BIN_EXE_worldd"))
}

/// A running `worldd serve`, its stdout and stderr lines on one channel.
struct Served {
    child: Child,
    lines: Receiver<String>,
    /// Lines taken off the channel while waiting for another: the two pipes race (a clock thread's stderr line can
    /// come in before the main thread's stdout line printed first), so a line is never dropped for coming early.
    early: RefCell<Vec<String>>,
    /// Every line it printed, on either stream (O3c's A3 reads them all).
    all: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn serve(dir: &Path, socket: &Path) -> Served {
    serve_with(dir, socket, &[])
}

/// `worldd serve` with `more` arguments and no backup settings.
fn serve_with(dir: &Path, socket: &Path, more: &[&std::ffi::OsStr]) -> Served {
    serve_env(dir, socket, more, &[])
}

/// `worldd serve` with `more` arguments and no backup settings but `env`'s.
fn serve_env(dir: &Path, socket: &Path, more: &[&std::ffi::OsStr], env: &[(&str, &str)]) -> Served {
    let mut c = worldd();
    c.args(["serve", "--dir"])
        .arg(dir)
        .arg("--socket")
        .arg(socket)
        .args(["--checkpoint-every", "2048"])
        .args(more)
        .env_remove("SOULS_BACKUP_URL")
        .env_remove("SOULS_BACKUP_KEY_FILE")
        // The restarts here are held against the state of the log's last tick (#11928).
        .env("WORLDD_STATE_EVERY_TICK", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let mut child = c.spawn_world().expect("worldd serve starts");
    let (tx, lines) = channel();
    let all = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let out = child.stdout.take().expect("stdout");
    let err = child.stderr.take().expect("stderr");
    for pipe in [Box::new(out) as Box<dyn Read + Send>, Box::new(err)] {
        let (tx, all) = (tx.clone(), all.clone());
        std::thread::spawn(move || {
            for l in BufReader::new(pipe).lines().map_while(Result::ok) {
                if let Ok(mut a) = all.lock() {
                    a.push(l.clone());
                }
                let _ = tx.send(l);
            }
        });
    }
    Served {
        child,
        lines,
        early: RefCell::default(),
        all,
    }
}

impl Served {
    /// The first line starting with `prefix`, within 60 s.
    fn line(&self, prefix: &str) -> String {
        first_line(&self.lines, &self.early, prefix, Duration::from_secs(60)).unwrap_or_else(|| {
            // Say why: a process that ended closes its pipes and the wait ends early; what it printed says how, and
            // its end (an exit code or a signal) says how when it printed nothing about it.
            let said = self.all.lock().map(|a| a.join("\n")).unwrap_or_default();
            let ended = ended(self.child.id());
            panic!("no line {prefix:?}; the process {ended}; it printed:\n{said}")
        })
    }

    fn kill(mut self) {
        // SIGKILL: no flush, no goodbye.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The first line starting with `prefix`: one that came early first, else the next on the channel within `wait`,
/// keeping those passed over for a later wait.
// A real process on the real clock: the wait for its line is real time.
#[allow(clippy::disallowed_methods)]
fn first_line(
    lines: &Receiver<String>,
    early: &RefCell<Vec<String>>,
    prefix: &str,
    wait: Duration,
) -> Option<String> {
    let mut early = early.borrow_mut();
    if let Some(i) = early.iter().position(|l| l.starts_with(prefix)) {
        return Some(early.remove(i));
    }
    let end = Instant::now() + wait;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match lines.recv_timeout(left) {
            Ok(l) if l.starts_with(prefix) => return Some(l),
            Ok(l) => early.push(l),
            Err(_) => break,
        }
    }
    None
}

/// A process that ends before its awaited line is said by its end, as [`Served::line`] says it: an exit code, a signal,
/// or still running.
#[test]
fn a_child_s_end_is_read_without_reaping_it() {
    for (script, said) in [
        ("exit 3", "exited with code 3"),
        ("kill -9 $$", "was ended by signal 9"),
        ("sleep 30", "is still running"),
    ] {
        let mut c = Command::new("sh").args(["-c", script]).spawn().expect("sh");
        assert_eq!(ended(c.id()), said, "{script}");
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// The world a test process serves, by its own descriptor (a pidfd), so a pid used again is never taken for it. Ended
/// on drop, whatever happens to its test.
#[cfg(target_os = "linux")]
struct ItsWorld(std::os::fd::OwnedFd);

#[cfg(target_os = "linux")]
impl Drop for ItsWorld {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(target_os = "linux")]
impl ItsWorld {
    /// The world `pid`, once it is seen to be the child of the running test process `test` and to serve `dir`.
    fn open(pid: u32, test: u32, dir: &Path) -> ItsWorld {
        use std::os::fd::{FromRawFd, OwnedFd};
        // SAFETY: pidfd_open gives a new descriptor, which the `OwnedFd` alone holds, or -1.
        let fd = unsafe {
            let fd = libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0);
            assert!(fd >= 0, "pidfd_open: {}", std::io::Error::last_os_error());
            OwnedFd::from_raw_fd(fd as libc::c_int)
        };
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).expect("its status");
        let args = std::fs::read(format!("/proc/{pid}/cmdline")).expect("its arguments");
        let args = String::from_utf8_lossy(&args).replace('\0', " ");
        assert!(
            status.contains(&format!("\nPPid:\t{test}\n"))
                && args.contains(&format!(" serve --dir {} ", dir.display())),
            "its own world: {status}{args}"
        );
        ItsWorld(fd)
    }

    /// Whether it has ended, within `wait`.
    fn ended(&self, wait: Duration) -> bool {
        use std::os::fd::AsRawFd;
        let mut p = libc::pollfd {
            fd: self.0.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one descriptor, open while `self` is.
        unsafe { libc::poll(&mut p, 1, wait.as_millis() as libc::c_int) == 1 }
    }

    fn kill(&self) {
        use std::os::fd::AsRawFd;
        let none = std::ptr::null::<libc::siginfo_t>();
        // SAFETY: a signal to the process this descriptor names.
        unsafe {
            libc::syscall(
                libc::SYS_pidfd_send_signal,
                self.0.as_raw_fd(),
                libc::SIGKILL,
                none,
                0,
            );
        }
    }
}

/// The test process a test started, ended on drop, whatever happens: its stdin closes, which ends it and its world; past
/// 10 s it is killed (this exact child).
#[cfg(target_os = "linux")]
struct TestProcess(Child);

#[cfg(target_os = "linux")]
impl Drop for TestProcess {
    // A real process on the real clock.
    #[allow(clippy::disallowed_methods)]
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let until = Instant::now() + Duration::from_secs(10);
        while matches!(self.0.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// #5631: a served test's process is killed partway (SIGKILL: no `Drop` runs), and the world it serves ends with it.
/// The world was started by a thread that had ended, as a test's own thread may: it serves on until its whole test
/// process ends.
// A real process on the real clock.
#[cfg(target_os = "linux")]
#[allow(clippy::disallowed_methods)]
#[test]
fn w5631_a_world_ends_when_its_test_process_is_killed() {
    const CHILD: &str = "SOULS_5631_TEST_PROCESS";
    // The test process: serves a world as every test here does, says its pid, and waits to be killed. Left alone (the
    // test that started it is gone, so its stdin ends), it ends its world itself.
    if let Some(d) = std::env::var_os(CHILD).map(PathBuf::from) {
        let (dir, ..) = seeded(&d);
        let socket = d.join("s");
        let w = {
            let socket = socket.clone();
            std::thread::spawn(move || serve(&dir, &socket))
                .join()
                .expect("served")
        };
        w.line("listening");
        UnixStream::connect(&socket).expect("it serves, the thread that started it gone");
        println!("\nserves {}", w.child.id());
        let _ = std::io::stdin().read(&mut [0]);
        return;
    }
    let d = scratch("5631-kill");
    let mut test = TestProcess(
        Command::new(std::env::current_exe().expect("this test"))
            .args([
                "--exact",
                "w5631_a_world_ends_when_its_test_process_is_killed",
                "--nocapture",
            ])
            .env(CHILD, &d)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the test process starts"),
    );
    let out = test.0.stdout.take().expect("its stdout");
    let (tx, served) = channel();
    std::thread::spawn(move || {
        let pid: Option<u32> = BufReader::new(out)
            .lines()
            .map_while(Result::ok)
            .find_map(|l| l.strip_prefix("serves ")?.parse().ok());
        let _ = tx.send(pid);
    });
    let pid = served
        .recv_timeout(Duration::from_secs(90))
        .expect("the test process says its world, or ends, within 90 s")
        .expect("the test process serves its world");
    let world = ItsWorld::open(pid, test.0.id(), &d.join("w"));
    assert!(!world.ended(Duration::ZERO), "the world runs");
    test.0.kill().expect("SIGKILL to the test process alone");
    test.0.wait().expect("it ends");
    let from = Instant::now();
    let ended = world.ended(Duration::from_secs(10));
    println!(
        "5631: the world ended: {ended}, {} ms after its test process",
        from.elapsed().as_millis()
    );
    if !ended {
        world.kill();
        let killed = world.ended(Duration::from_secs(10));
        panic!(
            "still running 10 s after its test process was killed; ended by this test: {killed}"
        );
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The clock thread's "started at tick" (stderr) can come in before the "restart:" the main thread printed first
/// (stdout): on two-core runners it did, and the wait for "restart:" dropped it, so the start looked hung (#3421).
#[test]
fn a_line_that_comes_before_the_one_awaited_is_kept_for_its_own_wait() {
    let (tx, rx) = channel();
    let early = RefCell::default();
    for l in [
        "worldd: started at tick 7 state 00",
        "restart: checkpoint None",
    ] {
        tx.send(l.to_owned()).unwrap();
    }
    let wait = Duration::from_millis(100);
    assert_eq!(
        first_line(&rx, &early, "restart: ", wait).as_deref(),
        Some("restart: checkpoint None")
    );
    assert_eq!(
        first_line(&rx, &early, "worldd: started at tick", wait).as_deref(),
        Some("worldd: started at tick 7 state 00")
    );
    assert_eq!(first_line(&rx, &early, "restart: ", wait), None);
}

// A real process on the real clock: the wait for its socket is real time.
#[allow(clippy::disallowed_methods)]
fn connect(socket: &Path) -> UnixStream {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        match UnixStream::connect(socket) {
            Ok(s) => return s,
            Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => panic!("the socket: {e}"),
        }
    }
}

fn walk(
    s: &mut UnixStream,
    body: Id,
    lineage: Scope,
    ground: Id,
    sequence: u64,
    x_m: i64,
    z_m: i64,
) {
    let i =
        |n: i64| u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint);
    let to = Value::Array(vec![i(x_m * 1_000_000), i(0), i(z_m * 1_000_000)]);
    send(
        s,
        body,
        lineage,
        ground,
        BTreeMap::from([(1, to)]),
        sequence,
    );
}

/// A walk in place carrying `words` (V1b: a value under T8's field 23 is kept in the world's text store and the
/// intent logged with its reference). A served world's Souls are not yet nodes a say can come from (C3's joins), so
/// the words ride on a walk, as V1b's toggle carries its sender's.
fn walk_with_words(
    s: &mut UnixStream,
    body: Id,
    lineage: Scope,
    ground: Id,
    sequence: u64,
    words: &str,
) {
    let i =
        |n: i64| u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint);
    let to = Value::Array(vec![i(-40_000_000), i(0), i(30_000_000)]);
    let w = Value::Map(BTreeMap::from([(
        worldd::words::WORDS,
        Value::Bytes(words.as_bytes().to_vec()),
    )]));
    send(
        s,
        body,
        lineage,
        ground,
        BTreeMap::from([(1, to), (2, w)]),
        sequence,
    );
}

fn send(
    s: &mut UnixStream,
    body: Id,
    lineage: Scope,
    ground: Id,
    parameters: BTreeMap<u64, Value>,
    sequence: u64,
) {
    let intent = Intent {
        actor: Actor::Soul(body),
        verb: Name::new("eden:walk").expect("a name"),
        target: Some(Target::Node(ground)),
        parameters,
        sequence,
        basis: Version {
            lineage,
            zone: Id::new(lineage, 0).expect("the zone"),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: answers::now() + 60_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let bytes = encode(&intent.to_value()).expect("bytes");
    s.write_all(&(bytes.len() as u32).to_be_bytes())
        .expect("sent");
    s.write_all(&bytes).expect("sent");
}

/// The next answer's kind: 1 a receipt, 2 a refusal (with its reason).
fn answer(s: &mut UnixStream) -> (u64, String) {
    let (kind, reason, _) = answer_at(s);
    (kind, reason)
}

/// [`answer`], and the world's version it was given at.
fn answer_at(s: &mut UnixStream) -> (u64, String, u64) {
    // A progress answer (C20, sent as a walk's route is planned) is read past.
    let frame = loop {
        let mut len = [0u8; 4];
        s.read_exact(&mut len).expect("an answer");
        let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
        s.read_exact(&mut frame).expect("an answer");
        if !progress_once(&frame) {
            break frame;
        }
    };
    let Value::Map(m) = decode(&frame).expect("a frame").value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    let at = match m.get(&1) {
        Some(Value::Array(v)) => match v.get(3) {
            Some(Value::Uint(sequence)) => *sequence,
            _ => 0,
        },
        _ => 0,
    };
    match (a.get(&3), a.get(&4)) {
        (Some(Value::Uint(k)), Some(Value::Text(t))) => (*k, t.as_str().to_owned(), at),
        (Some(Value::Uint(k)), _) => (*k, String::new(), at),
        other => panic!("an answer: {other:?}"),
    }
}

/// The newest world time of an effect in the log on the disk, µs: a time the world has reached. Read from a copy of
/// its bytes, so a live world's log is never opened.
fn log_reached(log: &Path) -> i64 {
    let bytes = std::fs::read(log).expect("the log");
    sim::log::recover(&bytes)
        .expect("the log")
        .records
        .iter()
        .filter(|r| !sim::recorder::is_input(r))
        .filter_map(|r| Part::read(r).ok())
        .flat_map(|p| p.effects.into_iter().map(|e| e.envelope.at))
        .max()
        .expect("a tick with an effect")
}

/// The state hash of the log's last tick, as the disk holds it.
fn last_state(log: &Path) -> String {
    let (l, found) = Log::open(FileStore::open(log).expect("the log"), 1).expect("opens");
    drop(l.close());
    found
        .records
        .iter()
        .rev()
        .find_map(|r| match Part::read(r).ok()?.rest.get(&STATE) {
            Some(Value::Bytes(h)) => Some(to_hex(h)),
            _ => None,
        })
        .expect("a tick with a state hash")
}

#[test]
fn a1_a2_a5_seeded_world_serves_walks_and_restarts_after_sigkill() {
    let d = scratch("c1");
    let (dir, body, root, ground) = seeded(&d);

    // A1: the first start replays the seeded log (the import's part), with the folder's entries.
    let socket = d.join("s");
    let w = serve(&dir, &socket);
    let world = w.line("world ");
    println!("{world}");
    assert!(world.ends_with("1 entries, 1 souls"), "{world}");
    println!("{}", w.line("restart: "));
    let first = w.line("worldd: started at tick");
    println!("A1: {first}");
    // No store named (O3b A1): this test is C1's, unchanged.
    serves_walks_and_restarts(w, &d, &dir, body, root, ground);
}

/// #11928: a served world writes its state once a second; one stopped in between, a Soul on its way, has it in the log's
/// last part, and starts again with it.
#[test]
// A real process on the real clock: the stop comes at a moment of its own.
#[allow(clippy::disallowed_methods)]
fn i11928_a_world_stopped_mid_walk_has_its_state_in_the_last_part() {
    let d = scratch("stated");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let once_a_second = [("WORLDD_STATE_EVERY_TICK", "0")];
    let mut w = serve_env(&dir, &socket, &[], &once_a_second);
    w.line("worldd: started at tick");
    let mut s = connect(&socket);
    walk(&mut s, body, root.scope(), ground, 1, -34, 30);
    std::thread::sleep(Duration::from_millis(2_300));
    let pid = w.child.id().to_string();
    let stop = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(stop.expect("kill runs").success());
    w.child.wait().expect("its end");

    let (l, found) = Log::open(FileStore::open(&dir.join("log")).unwrap(), 1).expect("opens");
    drop(l.close());
    let stated: Vec<bool> = (found.records.iter())
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| Part::read(r).unwrap().rest.contains_key(&STATE))
        .collect();
    // The walk's two seconds and more; what follows the stop's word has it in every part.
    let walked = &stated[..stated.len().min(40)];
    let with = walked.iter().filter(|s| **s).count();
    println!("{with} of the first {} parts with the state", walked.len());
    assert!(with < 5 && with < walked.len());
    assert_eq!(stated.last(), Some(&true));
    let before = last_state(&dir.join("log"));
    let w = serve_env(&dir, &socket, &[], &once_a_second);
    let started = w.line("worldd: started at tick");
    assert!(
        started.ends_with(&format!("state {before}")),
        "{started}, not {before}"
    );
}

/// K16 (0.133): a world seeded by an older build is served by today's, under the header its log names. The older
/// build is stood for by rewriting the seeded world's header and import part as one whose code differed: its ground's
/// kind at another revision (an import loader change; every body is born under the ground) and no give (an activity
/// it did not have). Today's build rebuilds another header, so before K16 every start was refused `header-mismatch`.
/// It starts, takes the ground's kind at the world's revision, a Soul is born and walks, and it restarts from its
/// checkpoint with the last logged state (C1's run).
#[test]
fn k16_a_world_seeded_by_an_older_build_is_served_under_its_own_header() {
    use replica::effects::Header;
    fn renamed(v: Value, from: &str, to: &str) -> Value {
        match v {
            Value::Text(t) if t.as_str() == from => Value::Text(Name::new(to).unwrap()),
            Value::Array(a) => Value::Array(a.into_iter().map(|v| renamed(v, from, to)).collect()),
            Value::Map(m) => Value::Map(
                m.into_iter()
                    .map(|(k, v)| (k, renamed(v, from, to)))
                    .collect(),
            ),
            v => v,
        }
    }
    let d = scratch("k16");
    let (dir, body, root, ground) = seeded(&d);
    let today =
        Header::read(&std::fs::read(dir.join("header")).expect("the seed keeps its header"))
            .unwrap();
    let records = logged(&dir.join("log"));
    assert_eq!(records.len(), 1, "a seed's log is its import part");
    let part = Part::read(&records[0]).unwrap();
    assert_eq!(
        part.header,
        today.hash().to_bytes(),
        "the part names the kept header"
    );

    // The older build's header: the ground's kind at another revision, and no give.
    let ground_kind = today
        .kinds
        .iter()
        .find(|k| k.as_str().split('@').next() == Some(import_eden::GROUND))
        .expect("the ground's kind")
        .as_str()
        .to_owned();
    let (plain, pin) = ground_kind.split_once('@').unwrap();
    // Another SHA-256 multihash: its code and length, then the digest reversed.
    let (code, digest) = pin.split_at(4);
    let older_ground = format!("{plain}@{code}{}", digest.chars().rev().collect::<String>());
    assert_ne!(older_ground, ground_kind);
    let Value::Map(mut h) = renamed(
        decode(today.stored()).unwrap().value,
        &ground_kind,
        &older_ground,
    ) else {
        panic!("a header is a map")
    };
    let Some(Value::Array(kinds)) = h.get_mut(&6) else {
        panic!("the header's kinds")
    };
    kinds.retain(|k| !matches!(k, Value::Text(t) if t.as_str().starts_with("souls:give@")));
    let older = Header::read(&encode(&Value::Map(h)).unwrap()).unwrap();
    assert_ne!(older.kinds, today.kinds);
    let Value::Map(mut p) = renamed(
        decode(&records[0]).unwrap().value,
        &ground_kind,
        &older_ground,
    ) else {
        panic!("a part is a map")
    };
    p.insert(1, Value::Bytes(older.hash().to_bytes()));
    std::fs::remove_file(dir.join("log")).unwrap();
    let (mut log, _) = Log::open(FileStore::open(&dir.join("log")).unwrap(), 1).unwrap();
    let n = log.append(encode(&Value::Map(p)).unwrap()).unwrap();
    log.wait_durable(n + 1).unwrap();
    drop(log.close());
    std::fs::write(dir.join("header"), older.stored()).unwrap();
    // The older build's owners: its ground's revision, owned as today's, and no give.
    let owners: String = std::fs::read_to_string(dir.join("header.kinds"))
        .expect("the seed keeps its kinds' owners")
        .lines()
        .filter(|l| !l.starts_with("souls:give@"))
        .map(|l| l.replace(&ground_kind, &older_ground) + "\n")
        .collect();
    std::fs::write(dir.join("header.kinds"), owners).unwrap();

    let socket = d.join("s");
    let w = serve(&dir, &socket);
    let said = w.line("header: ");
    println!("{said}");
    assert!(
        said.contains("not this build's")
            && said.contains(&format!(
                "1 kinds taken at the world's revision [{older_ground} as {ground_kind}]"
            ))
            && said.contains(
                "1 this build pins that the world cannot make until it is reseeded [souls:give@"
            ),
        "{said}"
    );
    w.line("worldd: started at tick");
    // `world.kinds` still loads as the creator's client loads it (`replica::wasm`'s `creator_kinds`): each boot
    // line's target is a place kind its own kind lines define.
    let kinds = std::fs::read_to_string(dir.join("world.kinds")).unwrap();
    let mut defined = BTreeMap::new();
    for line in kinds.lines() {
        defined.extend(replica::world_model::parse_kinds(line).expect("a kind line or a comment"));
    }
    let targets: Vec<&str> = kinds
        .lines()
        .filter_map(|l| {
            l.strip_prefix("# souls-boot-body ")
                .or_else(|| l.strip_prefix("# souls-boot-activity ")?.split(' ').next())
        })
        .collect();
    assert!(!targets.is_empty());
    for t in targets {
        assert_eq!(
            defined.get(t).map(|k| k.owner.as_str()),
            Some("place"),
            "{t}"
        );
    }
    serves_walks_and_restarts(w, &d, &dir, body, root, ground);
}

/// K16: a world seeded before K16 keeps no header file. Served by a build whose header is the one its log names, it
/// keeps that header and serves; a later start reads it.
#[test]
fn k16_a_world_with_no_header_file_keeps_the_one_its_log_names() {
    let d = scratch("k16b");
    let (dir, ..) = seeded(&d);
    let kept = std::fs::read(dir.join("header")).unwrap();
    let owners = std::fs::read(dir.join("header.kinds")).unwrap();
    std::fs::remove_file(dir.join("header")).unwrap();
    std::fs::remove_file(dir.join("header.kinds")).unwrap();
    let w = serve(&dir, &d.join("s"));
    assert_eq!(
        w.line("header: "),
        "header: kept this build's, the one the log names"
    );
    w.line("worldd: started at tick");
    w.kill();
    assert_eq!(std::fs::read(dir.join("header")).unwrap(), kept);
    assert_eq!(std::fs::read(dir.join("header.kinds")).unwrap(), owners);
    let _ = std::fs::remove_dir_all(&d);
}

/// #10197: a world's header says how many records its log began with, the import of a large ground being several. One
/// whose log holds fewer (cut short by hand, or restored from a store that was sent only the first of them) is refused
/// by name: it would run with some of its ground missing, and nothing else would say so.
#[test]
fn i10197_a_world_whose_log_lacks_some_of_its_import_is_refused_by_name() {
    use replica::effects::Header;
    let d = scratch("i10197-import");
    let (dir, ..) = seeded(&d);
    let header = Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    assert_eq!(header.begins_with(), Some(1));
    // Its import stands for the first of two: the same world, by a header that says two.
    let two = header.beginning(2).unwrap();
    let part = Part::read(&logged(&dir.join("log"))[0]).unwrap();
    let part = Part::of_effects(two.hash().to_bytes(), part.effects).unwrap();
    std::fs::write(dir.join("header"), two.stored()).unwrap();
    std::fs::remove_file(dir.join("log")).unwrap();
    let (mut log, _) = Log::open(FileStore::open(&dir.join("log")).unwrap(), 1).unwrap();
    let n = log.append(part.stored().to_vec()).unwrap();
    log.wait_durable(n + 1).unwrap();
    drop(log.close());
    let out = worldd()
        .args(["serve", "--dir"])
        .arg(&dir)
        .arg("--socket")
        .arg(d.join("s"))
        .output()
        .expect("serve runs");
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    println!("{said}");
    assert!(!out.status.success());
    assert!(said.contains("log-import-cut-short"), "{said}");
    assert!(
        said.contains("began with 2 records and its log holds 1"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// #4013 A1: while it loads, `serve` tells the service manager it made progress (`EXTEND_TIMEOUT_USEC`, as much as
/// the unit's 30 s `TimeoutStartSec`), then `READY=1`, and no more progress notices after it.
#[test]
fn x5_a1_serve_says_progress_while_it_loads_and_none_once_ready() {
    let d = scratch("x5");
    let (dir, ..) = seeded(&d);
    let notify = d.join("n");
    let manager = std::os::unix::net::UnixDatagram::bind(&notify).expect("a notify socket");
    manager
        .set_read_timeout(Some(Duration::from_secs(60)))
        .expect("a read timeout");
    let w = serve_env(
        &dir,
        &d.join("s"),
        &[],
        &[("NOTIFY_SOCKET", notify.to_str().expect("a path"))],
    );
    let mut said = Vec::new();
    let mut buf = [0u8; 512];
    while !said.iter().any(|s: &String| s.starts_with("READY=1")) {
        let n = manager.recv(&mut buf).expect("a notice before READY=1");
        said.push(String::from_utf8_lossy(&buf[..n]).into_owned());
    }
    let before = said
        .iter()
        .filter(|s| *s == "EXTEND_TIMEOUT_USEC=30000000")
        .count();
    println!("A1: {before} progress notices, then {:?}", said.last());
    assert!(before >= 1, "no progress before ready: {said:?}");
    // The watchdog's thread starts before READY=1, so its word may come first too.
    let other = said[..said.len() - 1]
        .iter()
        .filter(|s| *s != "EXTEND_TIMEOUT_USEC=30000000" && *s != "WATCHDOG=1")
        .count();
    assert_eq!(other, 0, "only progress and alive, then ready: {said:?}");
    // After READY=1, only the watchdog's word, twice a second: no progress notice in the next second.
    after_ready(&manager);
    drop(w);
}

// A real process on the real clock: the second read after READY=1 is real time.
#[allow(clippy::disallowed_methods)]
fn after_ready(manager: &std::os::unix::net::UnixDatagram) {
    let mut buf = [0u8; 512];
    manager
        .set_read_timeout(Some(Duration::from_millis(200)))
        .expect("a read timeout");
    let end = Instant::now() + Duration::from_secs(1);
    while Instant::now() < end {
        if let Ok(n) = manager.recv(&mut buf) {
            let s = String::from_utf8_lossy(&buf[..n]).into_owned();
            assert_eq!(s, "WATCHDOG=1", "after READY=1");
        }
    }
}

/// The seeded world: its folder, its Soul's body, its root and its ground.
fn seeded(d: &Path) -> (PathBuf, Id, Id, Id) {
    let facts = d.join("facts.json");
    std::fs::write(
        &facts,
        testworld::generate(1, 0).expect("the test world").text,
    )
    .expect("facts");
    let im = import_eden::load(&std::fs::read_to_string(&facts).unwrap()).expect("loads");
    let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
    let dir = d.join("w");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/doors");
    let out = worldd()
        .args(["seed", "--facts"])
        .arg(&facts)
        .arg("--dir")
        .arg(&dir)
        .arg("--entries")
        .arg(&entries)
        .args(["--souls", "1", "--at", "-40,30"])
        .output()
        .expect("seed runs");
    assert!(
        out.status.success(),
        "seed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta = json::parse(&std::fs::read_to_string(dir.join("world.json")).unwrap()).unwrap();
    let scope: [u8; 16] = from_hex(meta.get("souls_scope").and_then(json::Value::str).unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    let body = Id::new(Scope(scope), 1).unwrap();
    assert!(
        std::fs::read_to_string(dir.join("tokens"))
            .unwrap()
            .starts_with("soul-")
    );
    (dir, body, root, ground)
}

/// #8398: a start writes its files at the same time, and one it cannot write still stops it, named with its reason: with
/// several, always the first in the start's own order. A folder standing where a file's temporary copy goes refuses
/// that write alone (`history/live` says so as `history-live-export`). With nothing in the way the same world then
/// starts.
#[test]
fn i8398_a_file_a_start_cannot_write_stops_it_by_name() {
    let d = scratch("i8398");
    let (dir, ..) = seeded(&d);
    let socket = d.join("s");
    std::fs::create_dir_all(dir.join("history")).expect("its folder");
    let files = [
        "kind-bindings.json",
        "world.kinds",
        "activities.json",
        "no-reach.json",
        "slides.json",
        "place-classes.json",
        "history/live",
    ];
    // Each file alone, then each with every one after it.
    for (k, first) in files.iter().enumerate() {
        for blocked in [&files[k..=k], &files[k..]] {
            for f in blocked {
                std::fs::create_dir(dir.join(format!("{f}.tmp"))).expect("in the way");
            }
            let w = serve(&dir, &socket);
            let said = w.line("worldd serve: ");
            assert!(
                said.contains(&first.replace('/', "-")),
                "{blocked:?}: {said}"
            );
            assert!(
                first_line(&w.lines, &w.early, "listening", Duration::from_secs(60)).is_none(),
                "{blocked:?}: it listened"
            );
            for f in blocked {
                std::fs::remove_dir(dir.join(format!("{f}.tmp"))).expect("out of the way");
            }
        }
    }
    serve(&dir, &socket).line("listening");
    let _ = std::fs::remove_dir_all(&d);
}

/// #8398: a world that listens has replaced the `health.json` of the run before it, whose words (a public stream that
/// serves) may not be true of this one. The new file's write is held here: the world does not listen until it is let go.
// A real process on the real clock.
#[allow(clippy::disallowed_methods)]
#[test]
fn i8398_a_world_listens_only_once_health_json_is_its_own() {
    use std::os::unix::ffi::OsStrExt;
    let d = scratch("i8398-health");
    let (dir, ..) = seeded(&d);
    let socket = d.join("s");
    let health = dir.join("health.json");
    std::fs::write(&health, "the run before's").expect("health.json");
    // A pipe where the new file is written first: its writer waits there until someone reads.
    let tmp = dir.join("health.json.tmp");
    let name = std::ffi::CString::new(tmp.as_os_str().as_bytes()).expect("a path");
    // SAFETY: `name` is a path ending in NUL that lives through the call.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0, "a pipe");
    let w = serve(&dir, &socket);
    w.line("worldd: started at tick");
    // Less than the start waits for a write that never returns.
    assert!(
        first_line(&w.lines, &w.early, "listening", Duration::from_secs(2)).is_none(),
        "it listened with the run before's health.json"
    );
    let said = std::fs::read_to_string(&tmp).expect("this run's");
    assert!(said.contains("\"at_unix_ms\":"), "{said}");
    w.line("listening");
    assert_ne!(
        std::fs::symlink_metadata(&health)
            .expect("health.json")
            .len(),
        "the run before's".len() as u64
    );
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// #8398: a `health.json` whose write never returns, here a pipe nobody reads, keeps no world from listening: it says
/// the file is late, and listens.
// A real process on the real clock.
#[allow(clippy::disallowed_methods)]
#[test]
fn i8398_a_health_json_that_never_gets_written_does_not_stop_a_start() {
    use std::os::unix::ffi::OsStrExt;
    let d = scratch("i8398-stuck-health");
    let (dir, ..) = seeded(&d);
    let socket = d.join("s");
    let tmp = dir.join("health.json.tmp");
    let name = std::ffi::CString::new(tmp.as_os_str().as_bytes()).expect("a path");
    // SAFETY: `name` is a path ending in NUL that lives through the call.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0, "a pipe");
    let w = serve(&dir, &socket);
    w.line("worldd: health.json is late: ");
    w.line("listening");
    std::os::unix::net::UnixStream::connect(&socket).expect("it takes a connection");
    assert!(!dir.join("health.json").exists(), "still not written");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// Follow the actual public pointer and validate its immutable files with the supported native reader.
fn served_stream(dir: &Path) -> (u64, BTreeMap<PathBuf, Vec<u8>>) {
    use replica::effects::Header;
    use replica::stream::{Player, Pointer, public::PublicPlayer};

    let world =
        json::parse(&std::fs::read_to_string(dir.join("views/world.json")).unwrap()).unwrap();
    let stream = dir.join(world.get("stream").and_then(json::Value::str).unwrap());
    let pointer_bytes = std::fs::read(stream.join("pointer")).expect("the stream's pointer");
    let pointer = Pointer::read(&pointer_bytes).expect("a valid stream pointer");
    let Value::Map(fields) = decode(&pointer_bytes).expect("pointer CBOR").value else {
        panic!("the pointer is a map");
    };
    // stream::dir is lineage/zone/epoch/node/level/audience; headers share its epoch directory.
    let header_path = stream
        .ancestors()
        .nth(3)
        .unwrap()
        .join("headers")
        .join(to_hex(&pointer.header));
    let header_bytes = std::fs::read(&header_path).expect("the exact published header");
    let header = Header::read(&header_bytes).expect("a valid stream header");
    assert_eq!(
        pointer.header,
        header.hash().to_bytes(),
        "the pointer's header hash"
    );
    assert_eq!(
        header_path,
        dir.join("views")
            .join(replica::stream::header_path(&header))
    );
    enum Reader {
        Based(Box<PublicPlayer>),
        Legacy(Box<Player>),
    }
    let mut immutable = BTreeMap::from([(header_path, header_bytes.clone())]);
    let (parts, mut reader) = match fields.get(&8) {
        Some(Value::Bytes(generation)) => {
            assert_eq!(generation.len(), 32, "the baseline digest");
            let parts = stream.join("g").join(to_hex(generation));
            let path = parts.join("baseline");
            let baseline = std::fs::read(&path).expect("the published generation baseline");
            assert_eq!(
                replica::ids::sha256(&baseline).as_slice(),
                generation,
                "the exact baseline hash"
            );
            let player =
                PublicPlayer::start(&header_bytes, &baseline).expect("the normal based reader");
            immutable.insert(path, baseline);
            (parts, Reader::Based(Box::new(player)))
        }
        None => (
            stream,
            Reader::Legacy(Box::new(
                Player::start(&header_bytes).expect("the normal legacy reader"),
            )),
        ),
        _ => panic!("the generation is a digest"),
    };
    let newest = pointer.newest.expect("at least one genuine published part");
    let mut entries = 0;
    for number in 0..=newest {
        let path = parts.join(number.to_string());
        let bytes = std::fs::read(&path).expect("a genuine immutable numbered part");
        let played = match &mut reader {
            Reader::Based(player) => player.play(&bytes),
            Reader::Legacy(player) => player.play(&bytes),
        }
        .expect("the normal reader validates the published part");
        assert_eq!(played.number, number);
        if played.hash.is_some() {
            assert_eq!(played.hash, Some(true), "the part's hash");
        }
        entries += played.entries;
        immutable.insert(path, bytes);
    }
    assert!(entries > 0, "the first stream contains genuine effects");
    (newest + 1, immutable)
}

fn serves_walks_and_restarts(w: Served, d: &Path, dir: &Path, body: Id, root: Id, ground: Id) {
    let socket = d.join("s");
    let dir = dir.to_path_buf();
    // A Soul walks 6 m east, then a walk in flight when the process is killed.
    let mut s = connect(&socket);
    walk(&mut s, body, root.scope(), ground, 1, -34, 30);
    let (kind, why) = answer(&mut s);
    assert_eq!((kind, why.as_str()), (1, ""), "the walk ends in a receipt");
    walk(&mut s, body, root.scope(), ground, 2, -40, 36);
    std::thread::sleep(Duration::from_millis(1500));

    // A2: the stream of the zone's root is written under views/, and named by views/world.json.
    let (parts, immutable) = served_stream(&dir);
    println!("A2: {parts} genuine parts validated");

    // A5: SIGKILL mid-walk; the restart resumes from a checkpoint with the last logged tick's state.
    w.kill();
    let before = last_state(&dir.join("log"));
    let w = serve(&dir, &socket);
    let restart = w.line("restart: ");
    let started = w.line("worldd: started at tick");
    println!("A5: last logged state {before}; {restart}; {started}");
    assert!(
        restart.starts_with("restart: checkpoint Some("),
        "{restart}"
    );
    assert!(
        started.ends_with(&format!("state {before}")),
        "the state hash matches"
    );

    // The world goes on: the Soul walks again, and the repeat of an answered intent gets its kept answer.
    let mut s = connect(&socket);
    walk(&mut s, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut s).0, 1, "the kept answer of sequence 1");
    walk(&mut s, body, root.scope(), ground, 3, -38, 30);
    assert_eq!(
        answer(&mut s),
        (1, String::new()),
        "a walk after the restart"
    );
    let (restarted_parts, restarted_files) = served_stream(&dir);
    assert!(
        restarted_parts >= parts,
        "the stream continues after restart"
    );
    for (path, bytes) in immutable {
        assert_eq!(
            restarted_files.get(&path),
            Some(&bytes),
            "published bytes survive restart"
        );
    }
    w.kill();
    let _ = std::fs::remove_dir_all(d);
}

/// A served world's public part costs its stream one wait on the disk (#2803 follow-up: at 1,000 agents the stream fell
/// minutes behind the world, most of its time in four syncs a part one after another): the part's recovery objects,
/// the chain's head, the part and text files and the pointer are written, synced together, then named. Its thread's
/// count (`stream_io` in `health.json`): one wait a part, and at most one sync for each of those eight files. And
/// `stream_behind_ms` says how far the stream is behind the world, `stream_named` how late its parts were named and
/// `tick_lag` how late its ticks began (#8091).
#[test]
#[allow(clippy::disallowed_methods)]
fn a_served_public_part_is_synced_in_one_wait() {
    let d = scratch("part-syncs");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let w = serve(&dir, &socket);
    w.line("worldd: started at tick");
    let mut s = connect(&socket);
    walk(&mut s, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(
        answer(&mut s),
        (1, String::new()),
        "the walk ends in a receipt"
    );
    walk(&mut s, body, root.scope(), ground, 2, -40, 30);
    assert_eq!(answer(&mut s), (1, String::new()), "the walk back");
    let int = |h: &json::Value, k: &str| match h.get("stream_io").and_then(|io| io.get(k)) {
        Some(json::Value::Int(n)) => *n,
        other => panic!("stream_io.{k}: {other:?}"),
    };
    let end = Instant::now() + Duration::from_secs(20);
    let health = loop {
        let h = json::parse(&std::fs::read_to_string(dir.join("health.json")).unwrap_or_default())
            .unwrap_or(json::Value::Null);
        if h.get("stream_io").is_some() && int(&h, "parts") >= 3 {
            break h;
        }
        assert!(
            Instant::now() < end,
            "no 3 parts in health.json: {}",
            h.to_json()
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let (parts, syncs, waits) = (
        int(&health, "parts"),
        int(&health, "part_syncs"),
        int(&health, "part_waits"),
    );
    println!("{parts} parts, {syncs} files synced, {waits} waits");
    // Never more waits than parts. Fewer when the disk held some up: what waits for it is synced together and shares
    // one wait (#8092, `what_waits_for_a_slow_disk_is_written_in_one_wait`).
    assert!(
        (1..=parts).contains(&waits),
        "one wait a part, or one for parts that waited together: {waits} waits for {parts} parts"
    );
    assert!(
        syncs >= parts && syncs <= 8 * parts,
        "each of a part's files synced once: {syncs} for {parts} parts"
    );
    assert!(
        matches!(health.get("stream_behind_ms"), Some(json::Value::Int(n)) if *n >= 0),
        "how far the stream is behind: {}",
        health.to_json()
    );
    // #8091: its parts by how late they were named, and its ticks by how late they began.
    for (field, over) in [("stream_named", "over_250_ms"), ("tick_lag", "overruns")] {
        let n = |k: &str| match health.get(field).and_then(|f| f.get(k)) {
            Some(json::Value::Int(n)) => *n,
            other => panic!("{field}.{k}: {other:?}"),
        };
        assert!(
            n("count") >= 1 && n(over) <= n("count") && n("max_us") >= n("p50_us"),
            "{field}: {}",
            health.to_json()
        );
    }
    w.kill();
    let _ = std::fs::remove_dir_all(d);
}

/// The Soul `body` walks to and fro until the world, served with `--compact-after 1`, has compacted its log.
fn walk_until_compacted(w: &Served, s: &mut UnixStream, body: Id, root: Id, ground: Id) {
    for seq in 1..=60u64 {
        let x = if seq % 2 == 0 { -40 } else { -34 };
        walk(s, body, root.scope(), ground, seq, x, 30);
        assert_eq!(answer(s).0, 1, "walk {seq} ends in a receipt");
        let wait = Duration::from_millis(200);
        if let Some(l) = first_line(&w.lines, &w.early, "log: compacted", wait) {
            println!("{l}");
            return;
        }
    }
    panic!("the log was not compacted while the world ran");
}

/// #3837 A1, A2, A4: a served world whose log is compacted while it runs restarts from its newest checkpoint and the
/// log after the cut, with the last logged tick's state hash; and the same log uncompacted, replayed from record 0
/// with no checkpoint, gives the same state. The bytes before the cut are a hole on the disk.
#[test]
fn i3837_a_compacted_world_restarts_with_the_state_of_a_full_replay() {
    let d = scratch("i3837");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    // A second name for each file the log has been: a compaction renames a new file over `log`, and the one before
    // keeps the bytes before its cut (the same bytes at the same offsets in both).
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let keeper = {
        let (stop, log, d) = (stop.clone(), dir.join("log"), d.clone());
        std::thread::spawn(move || {
            use std::os::unix::fs::MetadataExt;
            let mut kept: Vec<(u64, PathBuf)> = Vec::new();
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                if let Ok(m) = std::fs::metadata(&log)
                    && kept.last().is_none_or(|(ino, _)| *ino != m.ino())
                {
                    let name = d.join(format!("log.keep{}", kept.len()));
                    if std::fs::hard_link(&log, &name).is_ok() {
                        kept.push((m.ino(), name));
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            kept
        })
    };
    let w = serve_with(&dir, &socket, &["--compact-after".as_ref(), "1".as_ref()]);
    w.line("worldd: started at tick");
    let mut s = connect(&socket);
    walk_until_compacted(&w, &mut s, body, root, ground);
    // The world goes on after the compaction, writing to the compacted file.
    walk(&mut s, body, root.scope(), ground, 100, -37, 33);
    assert_eq!(answer(&mut s).0, 1);
    std::thread::sleep(Duration::from_millis(500));
    let all = w.all.clone();
    w.kill();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let kept = keeper.join().unwrap();
    let mut cuts: Vec<u64> = all
        .lock()
        .unwrap()
        .iter()
        .filter_map(|l| l.strip_prefix("log: compacted, kept from record "))
        .filter_map(|l| l.split("(byte ").nth(1)?.trim_end_matches(')').parse().ok())
        .collect();
    let log = dir.join("log");
    let cut = sim::log::compact::read_cut(&log)
        .unwrap()
        .expect("a cut file");
    // The last compaction may have finished after the last look that printed one.
    if kept.len() == cuts.len() + 2 {
        cuts.push(cut.at.offset);
    }
    assert_eq!(
        kept.len(),
        cuts.len() + 1,
        "a file for each compaction: {cuts:?}"
    );

    assert!(cut.at.record > 0);
    let before = last_state(&log);
    let (l, found) = Log::open(FileStore::open(&log).unwrap(), 1).unwrap();
    drop(l.close());
    assert_eq!(
        found.first, cut.at.record,
        "a compacted log is read from its cut"
    );
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(&log).unwrap();
        println!(
            "A2: log {} bytes long, {} on the disk, cut at record {} byte {}",
            m.len(),
            m.blocks() * 512,
            cut.at.record,
            cut.at.offset
        );
    }

    // The same log uncompacted: each file the log has been, from its cut to the next.
    let full = d.join("full");
    copy_tree(&dir, &full);
    let mut bytes = Vec::new();
    for (i, (_, path)) in kept.iter().enumerate() {
        let b = std::fs::read(path).unwrap();
        let end = cuts.get(i).map_or(b.len(), |&c| c as usize);
        bytes.extend_from_slice(&b[bytes.len()..end]);
    }
    std::fs::write(full.join("log"), bytes).unwrap();
    std::fs::remove_file(full.join("log.cut")).unwrap();
    std::fs::remove_dir_all(full.join("checkpoints")).unwrap();
    let _ = std::fs::remove_file(full.join("gateway.sock"));
    let w = serve(&full, &d.join("f"));
    let replayed = started_or_dump(&w);
    println!("A2 full replay: {replayed}");
    w.kill();

    let w = serve(&dir, &socket);
    let started = started_or_dump(&w);
    let restart = w.line("restart: ");
    println!("A1: last logged state {before}; {restart}; {started}");
    assert!(
        restart.starts_with("restart: checkpoint Some("),
        "{restart}"
    );
    assert!(
        started.ends_with(&format!("state {before}")),
        "the last logged state"
    );
    assert!(
        replayed.ends_with(&format!("state {before}")),
        "a full replay's state"
    );
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// The start line, or every line the process printed when it never came.
fn started_or_dump(w: &Served) -> String {
    first_line(
        &w.lines,
        &w.early,
        "worldd: started at tick",
        Duration::from_secs(60),
    )
    .unwrap_or_else(|| panic!("no start: {:#?}", w.all.lock().unwrap()))
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, t) = (e.path(), to.join(e.file_name()));
        let kind = e.file_type().unwrap();
        if kind.is_dir() {
            copy_tree(&p, &t);
        } else if kind.is_file() {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

/// The log's records on the disk, from record 0.
fn logged(log: &Path) -> Vec<Vec<u8>> {
    let (l, found) = Log::open(FileStore::open(log).expect("the log"), 1).expect("opens");
    drop(l.close());
    assert_eq!(found.first, 0);
    found.records
}

/// The history in the store, read from record 0 as a full-history reader reads it: (record, bytes).
fn history(store: &impl directoryd::directory::store::Store, root: Id) -> Vec<(u64, Vec<u8>)> {
    use replica::directory::WorldRecord;
    let key = WorldRecord::key(&root.scope().0, root);
    let Some(o) = store.get(&key).expect("reads") else {
        return Vec::new();
    };
    let rec = WorldRecord::read(&o.bytes).expect("the world's record");
    let (mut at, mut out) = (0, Vec::new());
    while let Some((_, p, _)) = worldd::shipping::piece_at(store, &rec, at).expect("a piece") {
        for r in p.records {
            out.push((at, r));
            at += 1;
        }
    }
    out
}

/// Engine v2 O3b (#3458): with a store named, `worldd serve` claims its world and ships its log's records and
/// checkpoints (A1). Killed with SIGKILL mid-shipping three times, each start claims again and ships from the
/// directory's mark plus one: the history read from the store from record 0 then holds every record logged, once,
/// in order (A2). The history's header and bundles are archived under `h/<world>/<lineage>/` (A3).
// A real process on the real clock: the waits for shipping are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn o3b_a1_a2_a3_ships_history_exactly_once_across_three_kills() {
    let d = scratch("o3b");
    let spec = d.join("bucket").display().to_string();
    ships_history_across_three_kills(&d, &spec, &[]);
    // `O3B_KEEP=1` keeps the store for the page's end-to-end run.
    if std::env::var_os("O3B_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// O3c (#3529) A2 and A3: the same three kills with the store an S3 bucket (a local stand-in, never production's),
/// named in the offsite form with its keys in the environment. No line the world printed, and no file it wrote,
/// holds the secret or the key id.
#[test]
fn o3c_a2_a3_ships_history_to_an_s3_bucket_across_three_kills() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    const SECRET: &str = "stand-in-secret-0f3c";
    let d = scratch("o3c");
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/o3c", s.url("souls"));
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", SECRET),
    ];
    let lines = ships_history_across_three_kills(&d, &spec, &env);
    assert!(lines.iter().any(|l| l == "store: the offsite bucket"));
    for l in &lines {
        assert!(
            !l.contains(SECRET) && !l.contains(KEY_ID),
            "a credential in {l:?}"
        );
    }
    let mut files = 0;
    let mut stack = vec![d.clone()];
    while let Some(p) = stack.pop() {
        if p.is_dir() {
            stack.extend(
                std::fs::read_dir(&p)
                    .expect("a folder")
                    .flatten()
                    .map(|e| e.path()),
            );
        } else if let Ok(bytes) = std::fs::read(&p) {
            files += 1;
            for c in [SECRET, KEY_ID] {
                assert!(
                    !bytes.windows(c.len()).any(|w| w == c.as_bytes()),
                    "a credential in {}",
                    p.display()
                );
            }
        }
    }
    println!(
        "A3: {} lines and {files} files hold no credential",
        lines.len()
    );
    assert!(
        s.paths().iter().all(|p| p.starts_with("souls/o3c/")),
        "every object under the URL's prefix"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// 0.132.1: a fresh seed whose entries have a stand point C13 moves (Eden's chess table's, inside its own solids)
/// serves. The seed built its header before the move and `serve` after it, so since G3 put an activity's stands in
/// its kind every start of a fresh Eden was refused `header-mismatch`. C13 moves a stand point only for a kind the world
/// places, and the test world places none of them, so this needs Eden's exported facts (`v2/tools/import-eden/export`).
#[test]
#[ignore = "needs .local/import-eden/eden-2026.facts.json"]
fn a_seed_whose_stand_point_is_moved_serves() {
    let facts = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local/import-eden/eden-2026.facts.json");
    assert!(
        facts.is_file(),
        "run v2/tools/import-eden/export/export.ts first"
    );
    let d = scratch("rn-stand");
    let dir = d.join("w");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let out = worldd()
        .args(["seed", "--facts"])
        .arg(&facts)
        .arg("--dir")
        .arg(&dir)
        .arg("--entries")
        .arg(&entries)
        .args(["--souls", "0"])
        .output()
        .expect("seed runs");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "seed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("stand point: eden:chess_table"),
        "the chess table's stand point is moved"
    );
    let w = serve_env(&dir, &d.join("s"), &[], &[]);
    w.line("listening");
    w.kill();
}

/// 0.132.1 (production, 23 Nov): a fresh Eden's first start on an S3 store writes a stream-recovery object of 11.8 MB.
/// Production's rehearsal did that on a scratch copy, and the world then started from its own folder and had to read
/// the object back. Past ureq's 10 MiB cap its public stream stopped before its first flush and the world refused to
/// serve (`public-stream: stopped before its first flush`), again and again. With the world's read cap
/// (`S3::for_world`) it serves. Two seeds of the same facts stand for the scratch copy and the world's own folder.
/// Needs Eden's exported facts (`v2/tools/import-eden/export`): the test world tops out at 4.3 MB, under the cap.
#[test]
#[ignore = "needs Eden's facts file, exported to .local/import-eden"]
fn eden_restarts_on_an_s3_store_whose_stream_recovery_object_passes_10_mib() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let facts = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local/import-eden/eden-2026.facts.json");
    assert!(
        facts.is_file(),
        "run v2/tools/import-eden/export/export.ts first"
    );
    let d = scratch("rn-eden-s3");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let seed = |dir: &Path| {
        let out = worldd()
            .args(["seed", "--facts"])
            .arg(&facts)
            .arg("--dir")
            .arg(dir)
            .arg("--entries")
            .arg(&entries)
            .args(["--souls", "0"])
            .output()
            .expect("seed runs");
        assert!(
            out.status.success(),
            "seed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let (scratch_copy, own) = (d.join("rehearsal"), d.join("w"));
    seed(&scratch_copy);
    seed(&own);
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/rn", s.url("souls"));
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    // The first start, on the scratch copy: a stream with nothing to recover writes its recovery objects. Since R15
    // (#4469) they reach the store on the backup's own thread, after the world listens: wait for them (#7116).
    let w = serve_env(&scratch_copy, &d.join("s1"), &args, &env);
    w.line("listening");
    for _ in 0..600 {
        if s.paths().iter().any(|p| p.contains("/stream-recovery/")) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    w.kill();
    assert!(
        s.paths().iter().any(|p| p.contains("/stream-recovery/")),
        "the first start wrote its stream's recovery objects"
    );
    // The world's own folder starts and reads them back from the store, one of them past 10 MiB.
    let w = serve_env(&own, &d.join("s2"), &args, &env);
    w.line("listening");
    let said = w.all.lock().map(|a| a.join("\n")).unwrap_or_default();
    assert!(!said.contains("the public stream stopped"), "{said}");
    w.kill();
}

/// #1960: a restart whose first reads of an S3 bucket go unanswered past the client's timeout tries them again and
/// starts; with the bucket out of reach for good it listens all the same (R17), saying what waits for the store.
// A real process on the real clock: the stalls and the bound are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn i1960_a_world_starts_through_slow_store_reads_and_listens_on_an_unreachable_store() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("i1960");
    let (dir, ..) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/i1960", s.url("souls"));
    let more = |spec: &str| {
        [
            OsStr::new("--store").to_owned(),
            OsStr::new(spec).to_owned(),
            OsStr::new("--machine").to_owned(),
            OsStr::new("test-machine").to_owned(),
        ]
    };
    let args = more(&spec);
    let args: Vec<&OsStr> = args.iter().map(|a| a.as_os_str()).collect();
    // The first start claims the world and writes its history's first objects.
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    w.kill();

    // The restart: its first two reads of the history's header (the archiver's, as production's counts read was) each
    // go unanswered for 6 s, past the client's 5 s, both tries of each (`s3.rs` HEDGE).
    // Since R17 the archive opens on its own thread, after the world listens.
    s.stall_reads(4, Duration::from_secs(6), "/header");
    let begun = Instant::now();
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let retried = [w.line("store: out of reach"), w.line("store: out of reach")];
    let took = begun.elapsed();
    println!("restart through 2 stalled reads in {took:?}: {retried:?}");
    assert!(
        retried.iter().all(|l| l.contains("/header: timeout")),
        "{retried:?}"
    );
    w.kill();

    // The bucket gone: nothing listens at its address. R17: the world still listens, and says what waits for it.
    // The port stays taken by a socket that never listens, so no store of a test beside this one gets it (#9548).
    let gone = tokio::net::TcpSocket::new_v4().expect("a socket");
    gone.bind("127.0.0.1:0".parse().expect("an address"))
        .expect("a port");
    let port = gone.local_addr().expect("its address").port();
    let args = more(&format!("s3:http://127.0.0.1:{port}/souls/i1960"));
    let args: Vec<&OsStr> = args.iter().map(|a| a.as_os_str()).collect();
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let waits = w.line("worldd: shipping waits for the store: store-unreachable: ");
    println!("unreachable: {waits}");
    assert!(w.child.try_wait().expect("its state").is_none(), "still up");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// R17 (0.133): production's world exited `store-unreachable` when the store timed out on its archive's bundle read
/// at the start, just after `shipping: epoch N from record M of K`, and systemd restarted it into the same timeout.
/// On the S3 stand-in, a store that holds every read past the client's timeout for 45 s at the start: the world
/// never exits, listens long before the store answers, answers a walk meanwhile with `health.json` naming what waits
/// (`shipping`, `archive`), and once the store answers it claims, ships the records it wrote meanwhile and opens its
/// archive, with no restart.
// A real process on the real clock: the stall, the back-off and the health file's writes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn r17_a_world_whose_store_times_out_at_start_listens_serves_and_ships_once_it_answers() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("r17");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r17", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let health = dir.join("health.json");
    // Reads `health.json` until `field` says `state`; the deadline only stops a hung test.
    let until = |field: &str, state: &str, within: Duration| -> String {
        let want = format!("\"{field}\":{{\"state\":\"{state}\"");
        let end = Instant::now() + within;
        loop {
            let h = std::fs::read_to_string(&health).unwrap_or_default();
            if h.contains(&want) {
                return h;
            }
            assert!(
                Instant::now() < end,
                "no {field} {state} in health.json: {h}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let parts = || -> std::collections::BTreeSet<String> {
        s.paths()
            .into_iter()
            .filter(|p| p.contains("/part/"))
            .collect()
    };
    // The first start claims the world, ships its log and opens its archive.
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    until("shipping", "current", Duration::from_secs(30));
    until("archive", "current", Duration::from_secs(30));
    // `current` says that its archive is open, not that it wrote a bundle: the last start here reads one.
    let end = Instant::now() + Duration::from_secs(30);
    while !s.paths().iter().any(|p| p.contains("/bundles/")) {
        assert!(
            Instant::now() < end,
            "the first start writes bundles: {:?}",
            s.paths()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    w.kill();
    println!(
        "the store after the first start: {} objects",
        s.paths().len()
    );
    let _ = std::fs::remove_file(&health);

    // The restart: every read held 6 s, past the client's 5 s, for 45 s.
    s.stall_reads(usize::MAX, Duration::from_secs(6), "");
    let begun = Instant::now();
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let listened = begun.elapsed();
    println!("listening {listened:?} into the stall");
    assert!(
        listened < Duration::from_secs(30),
        "listens before the store answers: {listened:?}"
    );
    // It serves: a walk is answered while the store is out of reach.
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    let shipped = parts();
    let h = until("shipping", "degraded", Duration::from_secs(44));
    assert!(h.contains("\"fault\":\"store-unreachable: "), "{h}");
    assert!(!h.contains("\"archive\":{\"state\":\"current\""), "{h}");
    while begun.elapsed() < Duration::from_secs(45) {
        assert!(
            w.child.try_wait().expect("its state").is_none(),
            "never exits"
        );
        // Nothing is shipped without the claim.
        assert_eq!(parts(), shipped, "no part before the claim");
        std::thread::sleep(Duration::from_millis(200));
    }
    let held: Vec<String> = w
        .all
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|l| l.contains("out of reach") || l.contains("waits for the store"))
        .collect();
    println!(
        "held for 45 s: {} lines, e.g. {:?}",
        held.len(),
        held.first()
    );
    assert!(held.iter().all(|l| l.contains("timeout")), "{held:?}");
    // #9769: how many records wait and for how long, for the watcher, though the shipper has not opened yet.
    let log = |h: &str, field: &str| -> Option<u64> {
        let of = h.split("\"shipping\":{").nth(1)?.split('}').next()?;
        let n = of.split(&format!("\"{field}\":")).nth(1)?;
        n.split(',').next()?.parse().ok()
    };
    let h = std::fs::read_to_string(&health).unwrap_or_default();
    println!(
        "the log: {:?} waiting for {:?} s",
        log(&h, "waiting"),
        log(&h, "behind_s")
    );
    assert!(log(&h, "waiting") > Some(0), "{h}");
    // The oldest is from about when the world listened; the health file is 2 s old at most.
    let (all, since) = (
        begun.elapsed().as_secs(),
        (begun.elapsed() - listened).as_secs(),
    );
    let waited = log(&h, "behind_s").unwrap();
    assert!(
        waited + 10 >= since && waited <= all,
        "{waited} s of {since} to {all}: {h}"
    );

    // The store answers: shipping claims and catches up, the archive opens, and the world goes on, never restarted.
    s.stall_reads(0, Duration::ZERO, "");
    let epoch = w.line("shipping: epoch ");
    println!("{epoch} at {:?}", begun.elapsed());
    let n: u64 = epoch
        .strip_prefix("shipping: epoch ")
        .and_then(|r| r.split(' ').next())
        .and_then(|n| n.parse().ok())
        .expect("the epoch");
    until("shipping", "current", Duration::from_secs(90));
    until("archive", "current", Duration::from_secs(90));
    let end = Instant::now() + Duration::from_secs(30);
    while parts().len() <= shipped.len() {
        assert!(
            Instant::now() < end,
            "the records written meanwhile are shipped"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    // Every part shipped since is under the new claim's epoch.
    let under = format!("/{n:020}/");
    let new: Vec<String> = parts().difference(&shipped).cloned().collect();
    assert!(new.iter().all(|p| p.contains(&under)), "{under}: {new:?}");
    walk(&mut c, body, root.scope(), ground, 2, -33, 30);
    assert_eq!(answer(&mut c).0, 1, "a walk after it ends in a receipt");
    // A piece is at most 10 s old when it is sent; the health file is 2 s old at most.
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let h = std::fs::read_to_string(&health).unwrap_or_default();
        if log(&h, "behind_s").is_some_and(|s| s <= 20) {
            break;
        }
        assert!(Instant::now() < end, "it has caught up: {h}");
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(
        w.child.try_wait().expect("its state").is_none(),
        "never exits"
    );
    println!("caught up at {:?}", begun.elapsed());
    w.kill();

    // Production's exact read: only the archive's bundle reads held, 45 s, past the reads' own patience (about 34 s).
    let _ = std::fs::remove_file(&health);
    s.stall_reads(usize::MAX, Duration::from_secs(6), "/bundles/");
    let begun = Instant::now();
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    assert!(
        begun.elapsed() < Duration::from_secs(30),
        "{:?}",
        begun.elapsed()
    );
    let held = w.line("store: out of reach (");
    assert!(
        held.contains("/bundles/") && held.contains("timeout"),
        "{held}"
    );
    let h = until("archive", "degraded", Duration::from_secs(44));
    assert!(h.contains("\"shipping\":{\"state\":\"current\""), "{h}");
    while begun.elapsed() < Duration::from_secs(45) {
        assert!(
            w.child.try_wait().expect("its state").is_none(),
            "never exits"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    s.stall_reads(0, Duration::ZERO, "");
    until("archive", "current", Duration::from_secs(90));
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 3, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    assert!(
        w.child.try_wait().expect("its state").is_none(),
        "never exits"
    );
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// 0.136's Eden rehearsal: a world with a history and no public pointer (a rehearsal's scratch copy has no `views/`)
/// rebuilt its whole public stream before it listened, and Eden's took over the deploy's 600 s. Here the rebuild is
/// held by a store whose every read stalls past the client's timeout, with the stream's own folders gone: the world
/// listens within the stream's first-flush bound, answers a walk with its stream `recovering` and no pointer, and
/// once the store answers the stream serves and the pointer comes, with no restart.
// A real process on the real clock: the stall and the bound are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a_world_with_history_and_no_stream_listens_while_its_stream_recovers() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("nostream");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/nostream", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let (health, pointer) = (dir.join("health.json"), dir.join("views/world.json"));
    let until = |field: &str, state: &str, within: Duration| -> String {
        let want = format!("\"{field}\":{{\"state\":\"{state}\"");
        let end = Instant::now() + within;
        loop {
            let h = std::fs::read_to_string(&health).unwrap_or_default();
            if h.contains(&want) {
                return h;
            }
            assert!(
                Instant::now() < end,
                "no {field} {state} in health.json: {h}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // The first start: a history, its stream served and backed up.
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    until("stream", "serving", Duration::from_secs(30));
    w.kill();
    // The stream's folders gone, as in a rehearsal's scratch copy: its recovery must read the store, which stalls.
    std::fs::remove_dir_all(dir.join("views")).expect("views removed");
    let _ = std::fs::remove_dir_all(dir.join("stream-backup"));
    let _ = std::fs::remove_file(&health);
    s.stall_reads(usize::MAX, Duration::from_secs(6), "");
    let begun = Instant::now();
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let listened = begun.elapsed();
    println!("listening {listened:?} with the stream's recovery held");
    assert!(
        listened < Duration::from_secs(25),
        "listens before the stream recovers: {listened:?}"
    );
    let h = until("stream", "recovering", Duration::from_secs(5));
    assert!(!pointer.exists(), "no pointer while recovering: {h}");
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 2, -33, 30);
    assert_eq!(answer(&mut c).0, 1, "a walk is answered meanwhile");
    // The store answers: the stream serves and its pointer comes, the world never restarted.
    s.stall_reads(0, Duration::ZERO, "");
    until("stream", "serving", Duration::from_secs(90));
    assert!(pointer.is_file(), "the pointer once the stream serves");
    assert!(
        w.all
            .lock()
            .map(|a| !a.iter().any(|l| l.contains("public stream stopped")))
            .unwrap_or(false)
    );
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// R17 (0.133): only a store that does not answer is waited for. A start whose directory mark is past its own log
/// (`restart-gap`: its records would be numbered over ones already off the machine) still ends by name, as before,
/// and never listens on with no claim. It leaves the claim in force as it was (#10475).
// A real process on the real clock.
#[allow(clippy::disallowed_methods)]
#[test]
fn r17_a_start_behind_its_directory_mark_ends_restart_gap() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("r17gap");
    let (dir, body, root, ground) = seeded(&d);
    // The same world seeded again: its log is the seed's alone, behind what the first one ships.
    let behind = scratch("r17gap-behind");
    let (behind_dir, ..) = seeded(&behind);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r17gap", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let parts = || s.paths().iter().filter(|p| p.contains("/part/")).count();
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    w.line("shipping: epoch ");
    let mut c = connect(&socket);
    for k in 0..3 {
        walk(
            &mut c,
            body,
            root.scope(),
            ground,
            k + 1,
            -34 + k as i64,
            30,
        );
        assert_eq!(answer(&mut c).0, 1, "walk {k} ends in a receipt");
    }
    let before = parts();
    let end = Instant::now() + Duration::from_secs(30);
    while parts() <= before {
        assert!(Instant::now() < end, "the walks are shipped");
        std::thread::sleep(Duration::from_millis(200));
    }
    // The directory record's mark follows the pieces.
    std::thread::sleep(Duration::from_secs(3));
    w.kill();
    let mut w = serve_env(&behind_dir, &behind.join("s"), &args, &env);
    let ended = w.line("worldd serve: ");
    let status = w.child.wait().expect("it ends");
    println!("behind its mark: {ended}");
    assert!(!status.success());
    assert!(ended.starts_with("worldd serve: restart-gap: "), "{ended}");
    // #10475: the refused start took no claim, so the right folder's next one is the second.
    let w = serve_env(&dir, &socket, &args, &env);
    let epoch = w.line("shipping: epoch ");
    assert!(epoch.starts_with("shipping: epoch 2 "), "{epoch}");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&behind);
}

/// R18 (0.133): a rate-limited store (HTTP 429) at the start was `store-error`, which ended the world, so a deploy's
/// canary rolled back. On the S3 stand-in, whose 429s carry `Retry-After: 3`: reads are refused 429 until health.json
/// names it, the world listens, the refused reads are tried again after the store's 3 s (not the patient read's own
/// 2 s), the claim is held and the world never exits.
// A real process on the real clock: the store's wait is real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn r18_a_rate_limited_store_at_start_is_retried_and_the_world_listens() {
    use directoryd::directory::stand_in::{KEY_ID, RETRY_AFTER_S, StandIn};
    use std::ffi::OsStr;
    let d = scratch("r18-429");
    let (dir, ..) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r18", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    // Refused until health.json is seen to name it, so the gauge is read while the store refuses whatever the
    // machine's load, never in a window of wall time.
    s.refuse_reads(usize::MAX, 429, "");
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let retried = w.line("store: out of reach (");
    println!("429: {retried}");
    assert!(
        retried.contains(&format!("HTTP 429, retry after {RETRY_AFTER_S} s)"))
            && retried.ends_with(&format!("trying again in {RETRY_AFTER_S} s")),
        "{retried}"
    );
    // A gauge says `degraded` with the 429 from the patient read's first wait (written every 2 s). The deadline only
    // stops a hung test: the store refuses until this is seen.
    let health = dir.join("health.json");
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let h = std::fs::read_to_string(&health).unwrap_or_default();
        if h.contains("{\"state\":\"degraded\",\"fault\":\"") && h.contains("HTTP 429") {
            println!("health: {h}");
            break;
        }
        assert!(Instant::now() < end, "no degraded 429 in health.json: {h}");
        std::thread::sleep(Duration::from_millis(100));
    }
    // The store answers: the refused reads are tried again and the world ships.
    s.refuse_reads(0, 429, "");
    w.line("shipping: epoch ");
    assert!(w.child.try_wait().expect("its state").is_none(), "still up");
    let said = w.all.lock().map(|a| a.join("\n")).unwrap_or_default();
    assert!(!said.contains("store-error"), "{said}");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// R18 (0.133): a panic on the shipping thread, before its claim, left the world serving unclaimed with its archive
/// waiting for ever (`the world goes on`). A debug build's forced panic there (`WORLDD_TEST_PANIC_SHIPPING`) ends the
/// process by name, `worldd serve: shipping-panicked: …`, exit 1.
#[cfg(debug_assertions)]
#[test]
fn r18_a_panic_on_the_shipping_thread_ends_the_process() {
    panic_on_the_shipping_path_ends_the_process("r18-panic", "WORLDD_TEST_PANIC_SHIPPING", false);
}

/// R18 (0.133): a panic on the shipper's own thread, after the claim, printed `the world goes on`, and the world served
/// on with its marks frozen. A debug build's forced panic there (`WORLDD_TEST_PANIC_SHIPPER`) ends the process by
/// name, after `shipping: epoch …`.
#[cfg(debug_assertions)]
#[test]
fn r18_a_panic_on_the_shipper_thread_after_the_claim_ends_the_process() {
    panic_on_the_shipping_path_ends_the_process("r18-shipper", "WORLDD_TEST_PANIC_SHIPPER", true);
}

/// A world on a folder store started with the debug hook `hook` set ends `worldd serve: shipping-panicked: <hook>`,
/// exit 1; `claimed`: after its `shipping: epoch` line.
#[cfg(debug_assertions)]
fn panic_on_the_shipping_path_ends_the_process(tag: &str, hook: &str, claimed: bool) {
    use std::ffi::OsStr;
    let d = scratch(tag);
    let (dir, ..) = seeded(&d);
    let spec = d.join("bucket").display().to_string();
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let mut w = serve_env(&dir, &d.join("s"), &args, &[(hook, "1")]);
    if claimed {
        w.line("shipping: epoch ");
    }
    let ended = w.line("worldd serve: ");
    let status = w.child.wait().expect("it ends");
    println!("{ended}; {status}");
    assert_eq!(ended, format!("worldd serve: shipping-panicked: {hook}"));
    assert_eq!(status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&d);
}

/// A panic on the clock thread that nothing catches ends the process at once by a name of its own, `clock-panicked`,
/// exit 88, the panic's words its last line; before, the world answered nobody until the watchdog's 15 s for a slow
/// tick were over (`tick-stalled`, exit 86). The next start reads the same log and ticks on from it.
#[cfg(debug_assertions)]
#[allow(clippy::disallowed_methods)]
#[test]
fn a_panic_on_the_clock_ends_the_process_at_once_and_the_next_start_ticks_on() {
    let d = scratch("clock-panic");
    let (dir, ..) = seeded(&d);
    let once = d.join("once");
    let env = [("WORLDD_TEST_PANIC_CLOCK", once.to_str().expect("a path"))];
    let mut ticks = Vec::new();
    for start in ["first", "second"] {
        let mut w = serve_env(&dir, &d.join(start), &[], &env);
        w.line("listening");
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            w.child.try_wait().expect("its state").is_none(),
            "{start}: it serves"
        );
        let from = Instant::now();
        std::fs::write(&once, "").expect("the panic is asked for");
        let status = w.child.wait().expect("it ends");
        let took = from.elapsed();
        println!(
            "{start}: {status}, {} ms after the panic was asked for",
            took.as_millis()
        );
        let said = w.line("worldd: clock-panicked: after tick ");
        println!("{start}: {said}");
        assert_eq!(status.code(), Some(88), "{said}");
        assert!(
            took < Duration::from_secs(5),
            "{start}: {took:?}, no slow tick's 15 s"
        );
        assert!(said.contains(": WORLDD_TEST_PANIC_CLOCK at "), "{said}");
        while w.lines.recv().is_ok() {}
        let all = w.all.lock().expect("its lines").clone();
        // The two streams race: its last line on stderr.
        let last = all.iter().rfind(|l| !l.starts_with("watchdog: "));
        assert_eq!(last, Some(&said), "{all:?}");
        let tick = said
            .split(' ')
            .nth(4)
            .and_then(|n| n.trim_end_matches(':').parse().ok());
        ticks.push(tick.unwrap_or_else(|| panic!("a tick: {said}")));
    }
    let [first, second]: [i64; 2] = ticks.try_into().expect("two starts");
    assert!(second > first, "it ticked on: {first}, then {second}");
    let _ = std::fs::remove_dir_all(&d);
}

/// #9833: a world whose store answers its history's writes with 403, at its start and later as it runs, goes on, and so
/// does its archive once the store takes them, with no restart: `health.json` says `behind` with the fault meanwhile, then `current`, and
/// keeps the count of its faults and the last one.
// A real process on the real clock: the archiver's publishes, its waits and the health file's writes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn i9833_a_running_worlds_archive_outlives_a_store_that_refuses() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("i9833");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/i9833", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    // Reads `health.json` until its archive says `state`; the deadline only stops a hung test.
    let archive_until = |state: &str| -> String {
        let want = format!("\"archive\":{{\"state\":\"{state}\"");
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            let h = std::fs::read_to_string(dir.join("health.json")).unwrap_or_default();
            if let Some(at) = h.find(&want) {
                let rest = &h[at..];
                return rest[..rest.find('}').expect("its end")].to_owned();
            }
            assert!(Instant::now() < end, "no archive {state}: {h}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    // Its history's first write is refused at the start: it serves meanwhile, and says so.
    s.refuse_writes(usize::MAX, 403, "/header");
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let away = archive_until("behind");
    assert!(away.contains("/header"), "{away}");
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    s.refuse_writes(0, 403, "");
    archive_until("current");
    // Refused as it runs.
    s.refuse_writes(usize::MAX, 403, "/bundles/");
    walk(&mut c, body, root.scope(), ground, 2, -36, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    let behind = archive_until("behind");
    assert!(behind.contains("\"fault\":\"store-error: "), "{behind}");
    assert!(behind.contains("/bundles/"), "{behind}");
    walk(&mut c, body, root.scope(), ground, 3, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the world goes on meanwhile");
    s.refuse_writes(0, 403, "");
    let again = archive_until("current");
    assert!(again.contains("\"last_fault\":\"store-error: "), "{again}");
    assert!(w.child.try_wait().expect("its state").is_none(), "still up");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// R12 (0.133): a world whose public stream cannot recover from its store (as production's did on 23 Nov, a read past
/// the client's cap) never ends for it, which systemd would only repeat: it listens degraded, with no public pointer
/// (no viewers) and `health.json` naming the fault, and tries again with back-off. Once the store answers, the stream
/// serves, the pointer is back and it names a valid stream.
// A real process on the real clock: the back-off and the health file's writes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn r12_a_world_whose_stream_store_refuses_stays_up_degraded_and_recovers_when_it_answers() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("r12");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r12", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let health = dir.join("health.json");
    let pointer = dir.join("views/world.json");
    // Reads `health.json` until its stream says `state`; the deadline only stops a hung test.
    let stream_until = |state: &str| -> String {
        let want = format!("\"stream\":{{\"state\":\"{state}\"");
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let h = std::fs::read_to_string(&health).unwrap_or_default();
            if h.contains(&want) {
                return h;
            }
            assert!(
                Instant::now() < end,
                "no stream {state} in health.json: {h}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // The first start writes the stream's recovery objects to the store.
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    stream_until("serving");
    // Its backup puts the recovery chain's head last (R15).
    let end = Instant::now() + Duration::from_secs(30);
    while !s
        .paths()
        .iter()
        .any(|p| p.contains("/stream-recovery/") && p.ends_with("/head"))
    {
        assert!(Instant::now() < end, "the stream's backup wrote its head");
        std::thread::sleep(Duration::from_millis(100));
    }
    w.kill();
    // As on a new machine: no views and no spool, so the stream recovers from the store, and the store refuses those
    // reads.
    std::fs::remove_dir_all(dir.join("views")).expect("views");
    std::fs::remove_dir_all(dir.join("stream-backup")).expect("the stream's spool");
    let _ = std::fs::remove_file(&health);
    s.refuse_reads(usize::MAX, 403, "stream-recovery");
    let mut w = serve_env(&dir, &socket, &args, &env);
    let said = w.line("worldd: the public stream is degraded, no viewers: ");
    assert!(said.contains("store-error"), "{said}");
    w.line("listening");
    let _ = connect(&socket);
    let h = stream_until("degraded");
    assert!(h.contains("\"fault\":\"store-error: "), "{h}");
    assert!(!pointer.exists(), "no viewers while degraded");
    // Tried again with back-off: a second refused try, a second apart or more.
    let again = w.line("worldd: the public stream is degraded, no viewers: ");
    assert!(again.contains("try 2 refused"), "{again}");
    assert!(w.child.try_wait().expect("its state").is_none(), "still up");
    // The store answers: the next try serves.
    s.refuse_reads(0, 403, "");
    w.line("worldd: the public stream recovered after ");
    stream_until("serving");
    assert!(pointer.is_file(), "the pointer is back");
    // Recovered from the store alone, it starts a new generation (R15): a walk gives it a part to validate.
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    std::thread::sleep(Duration::from_millis(1_500));
    let (_, files) = served_stream(&dir);
    assert!(!files.is_empty(), "it names a valid stream");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// The folders under `at`, `at` too, made to refuse new files and names, or to take them again.
fn i12077_shut(at: &Path, shut: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if shut { 0o555 } else { 0o755 };
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode)).expect("its mode");
    for e in std::fs::read_dir(at).expect("a folder").flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            i12077_shut(&e.path(), shut);
        }
    }
}

/// #12077: a public stream whose write is refused after it served (a disk full for a minute; here folders that take no
/// file) is opened again by the same world once writing works, twice over, and no restart is needed. Meanwhile the
/// world answers, `health.json` says `degraded` with the fault, and what was published stays where viewers find it. What
/// happened in between is in the stream: its parts follow one another, each with the state the world had, and a restart
/// goes on after them. A stop during such a wait ends the world at once.
// A real process on the real clock: the waits between tries and the health file's writes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn i12077_a_stream_refused_a_write_comes_back_without_a_restart() {
    let d = scratch("i12077");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let folders = [dir.join("views"), dir.join("stream-backup")];
    let shut = |shut: bool| folders.iter().for_each(|f| i12077_shut(f, shut));
    let stream_says = |state: &str| {
        let want = format!("\"stream\":{{\"state\":\"{state}\"");
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let h = std::fs::read_to_string(dir.join("health.json")).unwrap_or_default();
            if h.contains(&want) {
                return h;
            }
            assert!(Instant::now() < end, "no stream {state}: {h}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let mut w = serve(&dir, &socket);
    w.line("listening");
    stream_says("serving");
    let mut c = connect(&socket);
    let mut n = 0;
    let mut walks = |c: &mut UnixStream, x: i64| {
        n += 1;
        walk(c, body, root.scope(), ground, n, x, 30);
        assert_eq!(answer(c), (1, String::new()), "walk {n} is answered");
    };
    walks(&mut c, -38);
    std::thread::sleep(Duration::from_millis(1_500));
    let (mut parts, mut files) = served_stream(&dir);
    for round in 1..=2 {
        shut(true);
        assert!(
            std::fs::write(dir.join("views/probe"), b"").is_err(),
            "not run: this user writes into a folder that takes no file (root)"
        );
        // The world goes on, and answers.
        walks(&mut c, -36);
        let said = w.line("worldd: the public stream stopped, the world goes on: ");
        assert!(said.contains("stream-write: "), "{said}");
        let h = stream_says("degraded");
        assert!(h.contains("\"fault\":\"stream-write: "), "{h}");
        w.line("worldd: the public stream is degraded, its viewers see the world stand still: ");
        walks(&mut c, -34);
        assert!(dir.join("views/world.json").is_file(), "its pointer stays");
        shut(false);
        let back = w.line("worldd: the public stream is back after ");
        println!("round {round}: {said}\nround {round}: {back}");
        stream_says("serving");
        walks(&mut c, -38);
        std::thread::sleep(Duration::from_millis(2_500));
        // Every part from the first on is read as a viewer reads it, against the state each one names.
        let (now, held) = served_stream(&dir);
        assert!(now > parts, "round {round}: {now} parts after {parts}");
        for (path, bytes) in &files {
            assert_eq!(held.get(path), Some(bytes), "published bytes stay");
        }
        (parts, files) = (now, held);
    }
    assert!(w.child.try_wait().expect("its state").is_none(), "one run");
    // Refused once more, and stopped while it waits.
    shut(true);
    walks(&mut c, -36);
    w.line("worldd: the public stream stopped, the world goes on: ");
    let asked = Instant::now();
    let pid = rustix::process::Pid::from_child(&w.child);
    rustix::process::kill_process(pid, rustix::process::Signal::TERM).expect("asked to stop");
    w.child.wait().expect("it ends");
    println!(
        "a stop while it waits took {} ms",
        asked.elapsed().as_millis()
    );
    assert!(
        asked.elapsed() < Duration::from_secs(10),
        "inside its unit's"
    );
    shut(false);
    // The next start finds a stream it goes on with: none of it was left half written.
    let w = serve(&dir, &socket);
    w.line("listening");
    stream_says("serving");
    let mut c = connect(&socket);
    walks(&mut c, -34);
    std::thread::sleep(Duration::from_millis(1_500));
    let (now, held) = served_stream(&dir);
    assert!(now > parts, "{now} parts after {parts}");
    for (path, bytes) in &files {
        assert_eq!(held.get(path), Some(bytes), "published bytes stay");
    }
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// #9486: the spool of the world in `dir`, given a recovery chain this build does not read: one manifest whose seed
/// is the chain's own first seed with its baseline in format 99, as a build with a later format would have left it.
fn i9486_unread(dir: &Path) {
    fn find(at: &Path) -> Option<PathBuf> {
        for e in std::fs::read_dir(at).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() && e.file_name() != "kept" {
                if let Some(found) = find(&p) {
                    return Some(found);
                }
            } else if e.file_name() == "head" {
                return Some(p);
            }
        }
        None
    }
    let spool = dir.join("stream-backup");
    let head = find(&spool).expect("the spool's head");
    let base = head.parent().unwrap().to_path_buf();
    let kept = spool.join("kept").join(base.strip_prefix(&spool).unwrap());
    let object = |hash: &[u8]| {
        let name = format!("objects/{}", to_hex(hash));
        std::fs::read(base.join(&name))
            .or_else(|_| std::fs::read(kept.join(&name)))
            .expect("an object of the chain")
    };
    let map = |bytes: &[u8]| match decode(bytes).expect("an object").value {
        Value::Map(m) => m,
        _ => panic!("a map"),
    };
    let hash_at = |m: &BTreeMap<u64, Value>, k: u64| match m.get(&k) {
        Some(Value::Bytes(b)) => b.clone(),
        _ => panic!("field {k}"),
    };
    let mut first = map(&object(&hash_at(&map(&std::fs::read(&head).unwrap()), 1)));
    loop {
        let before = hash_at(&first, 2);
        if before.is_empty() {
            break;
        }
        first = map(&object(&before));
    }
    let mut seed = map(&object(&hash_at(&first, 1)));
    let mut baseline = map(&hash_at(&seed, 4));
    baseline.insert(1, Value::Uint(99));
    seed.insert(4, Value::Bytes(encode(&Value::Map(baseline)).unwrap()));
    let put = |v: Value| {
        let bytes = encode(&v).unwrap();
        let hash = replica::ids::sha256(&bytes).to_vec();
        std::fs::write(base.join(format!("objects/{}", to_hex(&hash))), bytes).unwrap();
        hash
    };
    let from = seed.get(&3).cloned().expect("the seed's source record");
    let seed = put(Value::Map(seed));
    let empty = || Value::Bytes(Vec::new());
    let manifest = put(Value::Map(BTreeMap::from([
        (1, Value::Bytes(seed)),
        (2, empty()),
        (3, empty()),
        (4, Value::Uint(0)),
        (5, empty()),
        (6, empty()),
        (7, from),
    ])));
    let bytes = encode(&Value::Map(BTreeMap::from([(1, Value::Bytes(manifest))]))).unwrap();
    std::fs::write(&head, bytes).unwrap();
}

/// #9486: a world whose public stream the running build cannot continue is not left without viewers. Here the chain is
/// in a format the build does not read (a world switched back from a later build). Refused twice with the same
/// words, the stream is set aside whole, with its reason, and begun anew from the log: the world says so once and in
/// `health.json`, serves, and at its next record names a generation at an address the folder never held, while every
/// file of the old stream stays as it was. A later start recovers the new stream and sets nothing aside.
// A real process on the real clock: the back-off and the health file's writes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn i9486_a_stream_the_build_cannot_continue_is_set_aside_and_begun_anew() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("i9486");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/i9486", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let health = dir.join("health.json");
    let health_until = |want: &str| -> String {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let h = std::fs::read_to_string(&health).unwrap_or_default();
            if h.contains(want) {
                return h;
            }
            assert!(Instant::now() < end, "no {want} in health.json: {h}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let serving = "\"stream\":{\"state\":\"serving\"";
    let heads = || {
        let mut all: Vec<String> = s
            .paths()
            .into_iter()
            .filter(|p| p.ends_with("/head"))
            .collect();
        all.sort();
        all.dedup();
        all
    };
    let walks = |from: u64| {
        let mut c = connect(&socket);
        for n in from..from + 2 {
            let x = if n % 2 == 0 { -40 } else { -34 };
            walk(&mut c, body, root.scope(), ground, n, x, 30);
            assert_eq!(answer(&mut c).0, 1, "walk {n} ends in a receipt");
        }
        std::thread::sleep(Duration::from_millis(1_500));
    };

    // The world's first stream, with parts, and its chain's head in the store.
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    health_until(serving);
    walks(1);
    let (_, first) = served_stream(&dir);
    let end = Instant::now() + Duration::from_secs(30);
    while !heads().iter().any(|p| p.contains("/stream-recovery/")) {
        assert!(Instant::now() < end, "the stream's backup wrote its head");
        std::thread::sleep(Duration::from_millis(100));
    }
    w.kill();
    assert!(!dir.join("stream-anew").exists());

    // Its chain is now one this build does not read. The start refuses it twice, sets it aside and serves.
    i9486_unread(&dir);
    let _ = std::fs::remove_file(&health);
    let w = serve_env(&dir, &socket, &args, &env);
    let refused = w.line("worldd: the public stream is degraded, no viewers: ");
    assert!(refused.contains("public-stream-"), "{refused}");
    let aside = w.line("worldd: the public stream is set aside and begins anew (time 1): ");
    assert!(aside.contains("stream-backup.aside-1"), "{aside}");
    w.line("listening");
    let h = health_until(serving);
    assert!(h.contains("\"stream_anew\":{\"n\":1,\"state\":\""), "{h}");
    let kept = dir.join("stream-backup.aside-1");
    assert!(
        std::fs::read_to_string(kept.join("set-aside.txt"))
            .unwrap_or_default()
            .contains("public-stream-"),
        "the reason is kept with the chain"
    );
    assert!(
        kept.join("pointer").is_file(),
        "and the pointer as it stood"
    );
    // The world's next records: the first generation, at an address the folder never held; then parts.
    walks(3);
    w.line("worldd: the public stream begun anew has its first generation, ");
    walks(5);
    let h = health_until("\"stream_anew\":{\"n\":1,\"state\":\"begun\"");
    assert!(h.contains(serving), "{h}");
    let (_, second) = served_stream(&dir);
    let generation = |files: &BTreeMap<PathBuf, Vec<u8>>| -> std::collections::BTreeSet<PathBuf> {
        files
            .keys()
            .filter(|p| p.components().any(|c| c.as_os_str() == "g"))
            .map(|p| p.parent().unwrap().to_path_buf())
            .collect()
    };
    assert!(
        generation(&first).is_disjoint(&generation(&second)),
        "a new address: {:?}",
        generation(&second)
    );
    for (path, bytes) in &first {
        assert_eq!(
            std::fs::read(path).ok().as_ref(),
            Some(bytes),
            "{path:?} of the old stream is as it was"
        );
    }
    let said = w.all.lock().unwrap().join("\n");
    assert_eq!(
        said.matches("is set aside and begins anew").count(),
        1,
        "said once:\n{said}"
    );
    // The store keeps the old chain's head under its own name, and the new chain's goes over the old.
    let end = Instant::now() + Duration::from_secs(30);
    while !heads()
        .iter()
        .any(|p| p.contains("/stream-set-aside/") && p.ends_with("/1/head"))
    {
        assert!(
            Instant::now() < end,
            "the old head is kept in the store: {:?}",
            heads()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    w.kill();

    // A later start recovers the stream begun anew, as any stream, and sets nothing aside.
    let _ = std::fs::remove_file(&health);
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let h = health_until(serving);
    assert!(
        h.contains("\"stream_anew\":{\"n\":1,\"state\":\"recovered\""),
        "{h}"
    );
    walks(7);
    let (_, third) = served_stream(&dir);
    assert_eq!(
        generation(&third),
        generation(&second),
        "the same generation goes on"
    );
    let said = w.all.lock().unwrap().join("\n");
    assert!(!said.contains("the public stream is degraded"), "{said}");
    assert!(!dir.join("stream-backup.aside-2").exists());
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// 24 Nov (0.135.0): three production worlds served no viewers for ten minutes after a restart, their stream's
/// recovery reading each backed-up object from a store that held every read past the client's 5 s. A restart recovers
/// the public stream from this machine's disk (the spool and its copy of what the store holds): while the store never
/// answers, the stream serves at once and only the backup waits.
// A real process on the real clock: the stall and the health file's writes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a_restart_serves_the_stream_from_disk_while_the_store_never_answers() {
    use directoryd::directory::stand_in::{Fail, KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("disk-recovery");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/disk", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let health = dir.join("health.json");
    let pointer = dir.join("views/world.json");
    let stream_until = |state: &str, within: Duration| -> String {
        let want = format!("\"stream\":{{\"state\":\"{state}\"");
        let end = Instant::now() + within;
        loop {
            let h = std::fs::read_to_string(&health).unwrap_or_default();
            if h.contains(&want) {
                return h;
            }
            assert!(
                Instant::now() < end,
                "no stream {state} in health.json within {within:?}: {h}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // The spool's queue: the objects not yet in the store.
    let queued = || -> usize {
        let mut n = 0;
        let mut todo = vec![dir.join("stream-backup")];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.ends_with("kept") {
                    continue;
                }
                if p.is_dir() {
                    todo.push(p);
                } else if p.parent().is_some_and(|q| q.ends_with("objects")) {
                    n += 1;
                }
            }
        }
        n
    };
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    stream_until("serving", Duration::from_secs(30));
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "the walk ends in a receipt");
    drop(c);
    // The backup catches up: its head in the store, every object off the queue.
    let end = Instant::now() + Duration::from_secs(60);
    while !(s
        .paths()
        .iter()
        .any(|p| p.contains("/stream-recovery/") && p.ends_with("/head"))
        && queued() == 0)
    {
        assert!(Instant::now() < end, "the stream's backup caught up");
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_millis(1_500));
    w.kill();
    // The store never answers: every read held past the client's timeout, every write's answer lost.
    s.stall_reads(usize::MAX, Duration::from_secs(6), "");
    s.fail_writes(usize::MAX, Fail::Lost);
    let _ = std::fs::remove_file(&health);
    let started = Instant::now();
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    println!("listening {:?} after the restart", started.elapsed());
    // Served from disk: well inside one stalled read and its first retries (6 s + 2 s + 6 s ...), never degraded. (The
    // start's own 5 s is the creator's record, which the world starts without.)
    let h = stream_until("serving", Duration::from_secs(12));
    println!("serving {:?} after the restart", started.elapsed());
    assert!(!h.contains("\"stream\":{\"state\":\"degraded\""), "{h}");
    assert!(pointer.is_file(), "viewers have the stream");
    let (_, files) = served_stream(&dir);
    assert!(!files.is_empty(), "it names a valid stream");
    w.kill();
    s.stall_reads(0, Duration::ZERO, "");
    s.fail_writes(0, Fail::Lost);
    let _ = std::fs::remove_dir_all(&d);
}

/// R15 (0.133): viewers read the public stream from the machine's disk, and the store is its backup only. A 60 s store
/// stall mid-run (every write's answer lost, every read held past the client's timeout) never delays a viewer or the
/// world: while the store is stalled, new parts are published on disk, a Soul's walks are answered, and
/// `health.json` says the backup is degraded while the stream serves (the viewer's delay in wall time is printed,
/// never asserted: a loaded machine slows the stream's cadence with no stall at all). Once the store answers, the
/// backup catches up by itself, with no restart. A SIGKILL while the backup is behind restarts on the spool's exact bytes;
/// a new machine (no views, no spool) recovers the same stream from the store alone, with the log's state hash.
// A real process on the real clock: the stall, the back-off and the pointer's times are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn r15_a_store_stall_delays_only_the_backup_never_a_viewer_and_it_catches_up() {
    use directoryd::directory::stand_in::{Fail, KEY_ID, StandIn};
    use replica::stream::Pointer;
    use std::ffi::OsStr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
    const STALL: Duration = Duration::from_secs(60);
    let d = scratch("r15");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r15", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let health = dir.join("health.json");
    let health_says = |want: &str| -> String {
        let end = Instant::now() + Duration::from_secs(150);
        loop {
            let h = std::fs::read_to_string(&health).unwrap_or_default();
            if h.contains(want) {
                return h;
            }
            assert!(Instant::now() < end, "no {want} in health.json: {h}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let stall = |on: bool| {
        if on {
            s.fail_writes(usize::MAX, Fail::Lost);
            s.stall_reads(usize::MAX, Duration::from_secs(6), "");
        } else {
            s.fail_writes(0, Fail::Lost);
            s.stall_reads(0, Duration::ZERO, "");
        }
    };
    // The store holds the head the spool held when asked, or one after it: the backup is current up to then.
    let backed_up = || {
        // The spool's one head, `stream-recovery/<stream>/head`; its objects come and go as they are backed up.
        let spool = dir.join("stream-backup");
        let mut head = None;
        let mut todo = vec![spool.clone()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).expect("the spool").flatten() {
                let p = e.path();
                if p.file_name().is_some_and(|n| n == "head") {
                    head = Some(p);
                } else if p.is_dir() && !p.ends_with("objects") {
                    todo.push(p);
                }
            }
        }
        let head = head.expect("the spool's head");
        let key = head
            .strip_prefix(&spool)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let bucket = supervisor::bucket::Bucket::parse(&spec, |k| {
            env.iter()
                .find(|(n, _)| *n == k)
                .map_or(String::new(), |(_, v)| (*v).to_owned())
        })
        .expect("the store");
        use directoryd::directory::store::Store;
        // A head names its manifest (field 1), and each manifest the one before it (field 2). What the spool held when
        // asked is backed up once the store's head is that manifest or one after it: by order, never a race with
        // the parts a stream still behind the world goes on cutting meanwhile.
        let named = |bytes: &[u8], field: u64| match decode(bytes).ok()?.value {
            Value::Map(m) => match m.get(&field) {
                Some(Value::Bytes(h)) if !h.is_empty() => Some(h.clone()),
                _ => None,
            },
            _ => None,
        };
        let wanted =
            named(&std::fs::read(&head).expect("the spool's head"), 1).expect("a manifest");
        let objects = key.strip_suffix("head").expect("a head's key");
        let holds = || {
            let mut at = named(&bucket.get(&key).ok().flatten()?.bytes, 1);
            while let Some(h) = at {
                if h == wanted {
                    return Some(());
                }
                let o = bucket
                    .get(&format!("{objects}objects/{}", to_hex(&h)))
                    .ok()
                    .flatten()?;
                at = named(&o.bytes, 2);
            }
            None
        };
        let end = Instant::now() + Duration::from_secs(150);
        while holds().is_none() {
            assert!(Instant::now() < end, "the store holds the spool's head");
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    // A Soul walks back and forth until told to stop: each walk answered is the world going on.
    let seq = Arc::new(AtomicU64::new(0));
    let walker = |stop: Arc<AtomicBool>| {
        let (socket, seq) = (socket.clone(), Arc::clone(&seq));
        std::thread::spawn(move || {
            let mut c = connect(&socket);
            let mut answered = 0u64;
            while !stop.load(Ordering::Relaxed) {
                let n = seq.fetch_add(1, Ordering::Relaxed) + 1;
                let x = if n % 2 == 0 { -40 } else { -34 };
                walk(&mut c, body, root.scope(), ground, n, x, 30);
                assert_eq!(answer(&mut c).0, 1, "walk {n} ends in a receipt");
                answered += 1;
            }
            answered
        })
    };
    // What a viewer sees: how far the newest part or quiet mark on disk is behind the world's time, sampled every
    // 100 ms; the most, µs.
    let worst = Arc::new(AtomicI64::new(0));
    let looking = Arc::new(AtomicBool::new(true));
    let viewer = {
        let (dir, worst, looking) = (dir.clone(), Arc::clone(&worst), Arc::clone(&looking));
        std::thread::spawn(move || {
            let mut samples = 0u64;
            while looking.load(Ordering::Relaxed) {
                let world = json::parse(
                    &std::fs::read_to_string(dir.join("views/world.json")).unwrap_or_default(),
                );
                let stream = world.ok().and_then(|w| {
                    w.get("stream")
                        .and_then(json::Value::str)
                        .map(str::to_owned)
                });
                if let Some(p) = stream
                    .and_then(|s| std::fs::read(dir.join(s).join("pointer")).ok())
                    .and_then(|b| Pointer::read(&b).ok())
                {
                    let wall_ms = i64::try_from(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis(),
                    )
                    .unwrap();
                    let world_now = p.anchor_world + (wall_ms - p.anchor_wall_ms as i64) * 1000;
                    let shown = p.newest_to.max(p.quiet_until).unwrap_or(p.anchor_world);
                    worst.fetch_max(world_now - shown, Ordering::Relaxed);
                    samples += 1;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            samples
        })
    };

    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    health_says("\"stream\":{\"state\":\"serving\"}");
    health_says("\"stream_backup\":{\"state\":\"current\"}");
    let stop = Arc::new(AtomicBool::new(false));
    let walking = walker(Arc::clone(&stop));
    std::thread::sleep(Duration::from_secs(3));
    backed_up();
    let before = worst.swap(0, Ordering::Relaxed);
    println!(
        "viewer delay before the stall: at most {} ms",
        before / 1000
    );
    // What a viewer waits on, by order and not by the wall clock: called while the store is stalled, the stream on
    // disk publishes two more parts, so it never waits on the store. How far it is behind the log's world time is
    // printed: on a loaded machine (a debug build, other tests at once) the stream's cadence slows with no stall at
    // all, so that is no bar. The deadline only stops a hung test.
    let world_said = std::sync::Arc::clone(&w.all);
    let pointer = || {
        std::fs::read_to_string(dir.join("views/world.json"))
            .ok()
            .and_then(|t| json::parse(&t).ok())
            .and_then(|w| {
                w.get("stream")
                    .and_then(json::Value::str)
                    .map(str::to_owned)
            })
            .and_then(|s| std::fs::read(dir.join(s).join("pointer")).ok())
            .and_then(|b| Pointer::read(&b).ok())
    };
    let advances = |when: &str| {
        let from = pointer().and_then(|p| p.newest);
        let (asked, end) = (Instant::now(), Instant::now() + Duration::from_secs(150));
        loop {
            let p = pointer();
            let newest = p.as_ref().and_then(|p| p.newest);
            if newest.is_some_and(|n| from.is_none_or(|f| n >= f + 2)) {
                let shown = p.and_then(|p| p.newest_to.max(p.quiet_until)).unwrap_or(0);
                println!(
                    "{when}: two more parts on disk in {} ms, {} ms behind the log",
                    asked.elapsed().as_millis(),
                    (log_reached(&dir.join("log")) - shown).max(0) / 1000
                );
                return;
            }
            assert!(
                Instant::now() < end,
                "{when}: no new part on disk after part {from:?}: {newest:?}; the world said:\n{}",
                world_said.lock().map(|a| a.join("\n")).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };

    // The stall: the stream serves on, the backup falls behind and says so.
    stall(true);
    let began = Instant::now();
    let said = w.line("worldd: the public stream's backup is behind, viewers unaffected: ");
    assert!(said.contains("store-unreachable"), "{said}");
    let h = health_says("\"stream_backup\":{\"state\":\"degraded\"");
    assert!(h.contains("\"stream\":{\"state\":\"serving\"}"), "{h}");
    advances("as the stall begins");
    std::thread::sleep(STALL.saturating_sub(began.elapsed()));
    advances("at the stall's end");
    let h = health_says("\"stream_backup\":{\"state\":\"degraded\"");
    // #9769: how long it has been so, counted by the health file's writer.
    let stream_backup = h.split("\"stream_backup\":").nth(1).unwrap_or_default();
    let stream_backup = stream_backup.split('}').next().unwrap_or_default();
    assert!(stream_backup.contains("\"behind_s\":"), "{h}");
    let behind: u64 = h
        .split("\"behind\":")
        .nth(1)
        .and_then(|r| r.split([',', '}']).next()?.parse().ok())
        .unwrap_or(0);
    let during = worst.swap(0, Ordering::Relaxed);
    println!(
        "viewer delay during the {} s stall: at most {} ms; {behind} objects wait",
        STALL.as_secs(),
        during / 1000
    );
    assert!(behind > 0, "the backup waits on the store: {h}");
    assert!(w.child.try_wait().expect("its state").is_none(), "still up");

    // The store answers: the backup catches up by itself, and the stream goes on meanwhile. The walker stops first, so
    // the backup catches up to a spool that stops growing once the stream has cut what it was behind on.
    stall(false);
    let answered = Instant::now();
    advances("while the backup catches up");
    stop.store(true, Ordering::Relaxed);
    let walks = walking.join().expect("the walker");
    println!("{walks} walks answered across the stall");
    assert!(walks > 3, "the world went on: {walks}");
    w.line("worldd: the public stream's backup caught up after ");
    health_says("\"stream_backup\":{\"state\":\"current\"}");
    backed_up();
    println!(
        "the backup caught up {} ms after the store answered",
        answered.elapsed().as_millis()
    );
    let after = worst.swap(0, Ordering::Relaxed);
    println!(
        "viewer delay while it caught up: at most {} ms",
        after / 1000
    );

    // A SIGKILL while the backup is behind: the restart publishes on from the spool's exact bytes.
    stall(true);
    let stop = Arc::new(AtomicBool::new(false));
    let walking = walker(Arc::clone(&stop));
    w.line("worldd: the public stream's backup is behind, viewers unaffected: ");
    std::thread::sleep(Duration::from_secs(2));
    stop.store(true, Ordering::Relaxed);
    walking.join().expect("the walker");
    let (_, published) = served_stream(&dir);
    w.kill();
    stall(false);
    let w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let stop = Arc::new(AtomicBool::new(false));
    let walking = walker(Arc::clone(&stop));
    std::thread::sleep(Duration::from_secs(2));
    stop.store(true, Ordering::Relaxed);
    walking.join().expect("the walker");
    let (_, files) = served_stream(&dir);
    for (path, bytes) in &published {
        assert_eq!(
            files.get(path),
            Some(bytes),
            "published bytes survive the kill"
        );
    }
    backed_up();
    looking.store(false, Ordering::Relaxed);
    println!("{} viewer samples", viewer.join().expect("the viewer"));
    w.kill();

    // A new machine: no views, no spool. The stream recovers from the store alone, in a new generation, and the world's
    // state is its log's. Twice: once with the backup current, and once with the store's head behind what viewers
    // were shown (its head's writes refused, then SIGKILL): no address of that lost tail is cut again.
    for lagging in [false, true] {
        let w = serve_env(&dir, &socket, &args, &env);
        w.line("listening");
        if lagging {
            s.refuse_writes(usize::MAX, 503, "/head");
        }
        let stop = Arc::new(AtomicBool::new(false));
        let walking = walker(Arc::clone(&stop));
        std::thread::sleep(Duration::from_secs(3));
        stop.store(true, Ordering::Relaxed);
        walking.join().expect("the walker");
        std::thread::sleep(Duration::from_millis(1_500));
        if lagging {
            w.line("worldd: the public stream's backup is behind, viewers unaffected: ");
        } else {
            backed_up();
        }
        let shown = views_files(&dir);
        let generation = generation_of(&dir);
        w.kill();
        s.refuse_writes(0, 503, "");
        let state = last_state(&dir.join("log"));
        std::fs::remove_dir_all(dir.join("views")).expect("views");
        std::fs::remove_dir_all(dir.join("stream-backup")).expect("the spool");
        let w = serve_env(&dir, &socket, &args, &env);
        let started = w.line("worldd: started at tick");
        assert!(started.ends_with(&format!("state {state}")), "{started}");
        w.line("listening");
        health_says("\"stream\":{\"state\":\"serving\"}");
        let stop = Arc::new(AtomicBool::new(false));
        let walking = walker(Arc::clone(&stop));
        std::thread::sleep(Duration::from_secs(2));
        stop.store(true, Ordering::Relaxed);
        walking.join().expect("the walker");
        served_stream(&dir);
        assert_ne!(generation_of(&dir), generation, "a new generation");
        let again = views_files(&dir);
        let mut same = 0;
        for (path, bytes) in &again {
            if let Some(b) = shown.get(path) {
                assert_eq!(
                    b, bytes,
                    "no address viewers were shown is cut again: {path:?}"
                );
                same += 1;
            }
        }
        println!(
            "new machine (store {}): {same} files the same, none cut again",
            if lagging { "behind" } else { "current" }
        );
        w.kill();
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// 25 Nov 2026 (Eden on 0.135.0): a store that holds every call, reads, writes and deletes, 30 s each while the world
/// runs, never stops the public stream. Through 45 s of it, still and then walking, the pointer a page polls keeps
/// moving at its usual pace (a still world's quiet time, a walking one's parts), a walk is answered and its parts are
/// on the disk. The pointer names a part only once it is on the disk, so a slow disk slows the stream, rightly: the time
/// here is counted in looks, each with one sync of the test's own on the same disk (#12300), never on the wall.
// A real process on the real clock: the stall and the pointer's times are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a_store_that_holds_every_call_never_stops_the_public_stream() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use replica::stream::Pointer;
    use std::ffi::OsStr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    const STALL: Duration = Duration::from_secs(45);
    let d = scratch("store-holds");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/holds", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    let health = dir.join("health.json");
    let end = Instant::now() + Duration::from_secs(60);
    while !std::fs::read_to_string(&health)
        .unwrap_or_default()
        .contains("\"stream_backup\":{\"state\":\"current\"}")
    {
        assert!(
            Instant::now() < end,
            "the backup is current before the stall"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let pointer = {
        let dir = dir.clone();
        move || {
            let world = json::parse(&std::fs::read_to_string(dir.join("views/world.json")).ok()?);
            let stream = world.ok()?.get("stream")?.str()?.to_owned();
            Pointer::read(&std::fs::read(dir.join(stream).join("pointer")).ok()?).ok()
        }
    };
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    assert_eq!(answer(&mut c).0, 1, "a walk before the stall");
    // A viewer reads the pointer every 100 ms. Each read the pointer shows (its newest part's end or its quiet time,
    // world µs) is counted when it moved on. How far it moved in one step, and how far behind the wall a viewer was,
    // are printed only: they are the disk's and the runner's.
    #[derive(Default)]
    struct Seen {
        last: Option<i64>,
        moves: u32,
        most_step: i64,
        back: bool,
        worst_behind: i64,
    }
    impl Seen {
        fn take(&mut self) -> Seen {
            Seen {
                last: self.last,
                ..std::mem::take(self)
            }
        }
    }
    let (seen, looking) = (
        Arc::new(std::sync::Mutex::new(Seen::default())),
        Arc::new(AtomicBool::new(true)),
    );
    let viewer = {
        let (seen, looking, pointer) = (Arc::clone(&seen), Arc::clone(&looking), pointer.clone());
        std::thread::spawn(move || {
            while looking.load(Ordering::Relaxed) {
                if let Some(p) = pointer() {
                    let wall_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis() as i64;
                    let world_now = p.anchor_world + (wall_ms - p.anchor_wall_ms as i64) * 1000;
                    let shown = p.newest_to.max(p.quiet_until).unwrap_or(p.anchor_world);
                    let mut s = seen.lock().unwrap();
                    s.worst_behind = s.worst_behind.max(world_now - shown);
                    match s.last {
                        Some(last) if shown > last => {
                            s.moves += 1;
                            s.most_step = s.most_step.max(shown - last);
                        }
                        Some(last) if shown < last => s.back = true,
                        _ => {}
                    }
                    s.last = Some(s.last.map_or(shown, |l| l.max(shown)));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        })
    };
    // One look: a tenth of a second and one sync on the world's disk. What the stream needs for a part is a sync or two
    // there, so on a slow disk a look takes as much longer as a part does.
    let own = d.join("looks");
    let look = || {
        std::thread::sleep(Duration::from_millis(100));
        let mut f = std::fs::File::create(&own).expect("a file beside the world");
        f.write_all(b"look").expect("written");
        f.sync_all().expect("synced");
    };
    // Looks for half the stall, and on until the pointer moved on 10 times, 225 looks at most (half the stall, on a
    // disk that costs nothing): the moves seen, the looks, and the most looks in a row without one.
    let watch = || {
        let began = Instant::now();
        let (mut looks, mut last, mut still, mut most) = (0_u32, 0_u32, 0_u32, 0_u32);
        while looks < 225 && (began.elapsed() < STALL / 2 || last < 10) {
            look();
            looks += 1;
            let moves = seen.lock().unwrap().moves;
            still = if moves > last { 0 } else { still + 1 };
            (last, most) = (moves, most.max(still));
        }
        (seen.lock().unwrap().take(), looks, most)
    };
    std::thread::sleep(Duration::from_secs(3));
    let before = seen.lock().unwrap().take();
    s.stall_calls(usize::MAX, Duration::from_secs(30), "");
    // Still for half the stall, then a walk: answered, and its parts on the disk while the store holds every call.
    let (still, still_looks, still_most) = watch();
    let newest = pointer().and_then(|p| p.newest);
    walk(&mut c, body, root.scope(), ground, 2, -40, 30);
    assert_eq!(answer(&mut c).0, 1, "a walk during the stall is answered");
    let (walking, walking_looks, walking_most) = watch();
    assert!(
        pointer()
            .and_then(|p| p.newest)
            .is_some_and(|n| newest.is_none_or(|f| n > f)),
        "the walk's parts are on the disk during the stall"
    );
    looking.store(false, Ordering::Relaxed);
    viewer.join().expect("the viewer");
    println!(
        "a viewer behind the world: at most {} ms before the stall, {} ms still in it, {} ms walking in it; the \
         pointer moved on {} times still and {} walking, at most {} ms of world time in one step",
        before.worst_behind / 1000,
        still.worst_behind / 1000,
        walking.worst_behind / 1000,
        still.moves,
        walking.moves,
        still.most_step.max(walking.most_step) / 1000
    );
    println!(
        "looks: {still_looks} still, {still_most} in a row without a move; {walking_looks} walking, {walking_most}"
    );
    assert!(
        !before.back && !still.back && !walking.back,
        "the pointer never goes back"
    );
    // A part is cut each 0.5 s and a still world's quiet time moves on as often. A stream waiting on 30 s calls moves on
    // once in half the stall, or not at all.
    assert!(
        still.moves >= 10 && walking.moves >= 10,
        "the pointer moved on {} times in {still_looks} looks still and {} in {walking_looks} walking while the store \
         held every call",
        still.moves,
        walking.moves
    );
    // The page says the stream is not available after 15 s with nothing new: as many looks, on a disk that costs nothing.
    assert!(
        still_most.max(walking_most) < 150,
        "the pointer stood still for {} looks while the store held every call",
        still_most.max(walking_most)
    );
    assert!(w.child.try_wait().expect("its state").is_none(), "still up");
    let h = std::fs::read_to_string(&health).unwrap_or_default();
    assert!(h.contains("\"stream\":{\"state\":\"serving\"}"), "{h}");
    s.stall_calls(0, Duration::ZERO, "");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// R15 (0.133): one writer per chain. An old instance of a world (stopped, not dead) and a new one copied from it
/// share the store's chain; the new one backs up its head; the old one, woken, finds the store's head neither its own
/// nor the one it wrote against, and is fenced for good: it never overwrites the new one's head, says so in
/// `health.json` and the journal, and its stream goes on serving from its disk.
// A real process on the real clock: the backup's passes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn r15_an_old_writer_is_fenced_and_never_overwrites_a_new_one_s_head() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use directoryd::directory::store::Store;
    use std::ffi::OsStr;
    let d = scratch("r15f");
    let (dir, body, root, ground) = seeded(&d);
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r15f", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let bucket = supervisor::bucket::Bucket::parse(&spec, |k| {
        env.iter()
            .find(|(n, _)| *n == k)
            .map_or(String::new(), |(_, v)| (*v).to_owned())
    })
    .expect("the store");
    let head_key = || {
        s.paths()
            .into_iter()
            .find(|p| p.contains("/stream-recovery/") && p.ends_with("/head"))
            .map(|p| p.trim_start_matches("souls/r15f/").to_owned())
    };
    let store_head = |key: &str| bucket.get(key).ok().flatten().map(|o| o.bytes);
    let until = |what: &str, ok: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(60);
        while !ok() {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let walks = |socket: &Path, from: u64| {
        let mut c = connect(socket);
        for n in from..from + 2 {
            let x = if n % 2 == 0 { -40 } else { -34 };
            walk(&mut c, body, root.scope(), ground, n, x, 30);
            assert_eq!(answer(&mut c).0, 1, "walk {n} ends in a receipt");
        }
    };
    // The old instance serves and backs up its head.
    let old_socket = d.join("s-old");
    let old = serve_env(&dir, &old_socket, &args, &env);
    old.line("listening");
    walks(&old_socket, 1);
    until("the old writer's head is in the store", &|| {
        head_key().is_some()
    });
    let key = head_key().unwrap();
    let spooled = dir.join("stream-backup").join(&key);
    until("the store holds the old writer's head", &|| {
        store_head(&key) == std::fs::read(&spooled).ok()
    });
    // It stops (as a hung or partitioned process does), and a new instance starts from a copy of its folder.
    let pid = old.child.id().to_string();
    let stopped = Command::new("kill").args(["-STOP", &pid]).status();
    assert!(stopped.expect("kill").success(), "the old writer stopped");
    let new_dir = d.join("new");
    copy_tree(&dir, &new_dir);
    let _ = std::fs::remove_file(new_dir.join("gateway.sock"));
    let new_socket = d.join("s-new");
    let new = serve_env(&new_dir, &new_socket, &args, &env);
    new.line("listening");
    walks(&new_socket, 100);
    let new_spooled = new_dir.join("stream-backup").join(&key);
    until("the store holds the new writer's head", &|| {
        let h = store_head(&key);
        h.is_some() && h == std::fs::read(&new_spooled).ok() && h != std::fs::read(&spooled).ok()
    });
    let theirs = store_head(&key);
    // The old one wakes and writes on: its backup is fenced, the new one's head stays.
    let woke = Command::new("kill").args(["-CONT", &pid]).status();
    assert!(woke.expect("kill").success(), "the old writer woke");
    walks(&old_socket, 200);
    let said = old.line("worldd: the public stream's backup is fenced, viewers unaffected: ");
    assert!(said.contains("stream-backup-fenced"), "{said}");
    let health = dir.join("health.json");
    until("the old writer's health says fenced", &|| {
        std::fs::read_to_string(&health)
            .unwrap_or_default()
            .contains("\"stream_backup\":{\"state\":\"fenced\"")
    });
    walks(&old_socket, 300);
    std::thread::sleep(Duration::from_secs(3));
    let after = store_head(&key);
    assert!(
        after == theirs || after == std::fs::read(&new_spooled).ok(),
        "the old writer never put over the new one's head"
    );
    assert_ne!(
        after,
        std::fs::read(&spooled).ok(),
        "the store's head is not the old writer's"
    );
    assert!(
        std::fs::read_to_string(&health)
            .unwrap_or_default()
            .contains("\"stream\":{\"state\":\"serving\"}"),
        "the old writer's stream still serves from its disk"
    );
    old.kill();
    new.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// #5634: a still world goes to sleep (exit 75) whether its stdout, where it says so, is read (the control), has no
/// reader, or is a full pipe nothing reads; its stderr is read throughout. Before, the watch said `asleep` first: with
/// no reader that panicked its thread, and a full pipe never returned, so the world never slept. The three run side by
/// side, each with its own world, against one stand-in alarm daemon that acknowledges every alarm.
#[test]
fn w5634_a_still_world_sleeps_whatever_its_stdout_is() {
    use std::os::unix::net::UnixListener;
    let d = scratch("5634s");
    let alarms = d.join("alarms");
    let daemon = UnixListener::bind(&alarms).expect("the alarm socket");
    std::thread::spawn(move || {
        for mut c in daemon.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(c.try_clone().unwrap()).read_line(&mut line);
            let _ = c.write_all(b"ok\n");
        }
    });
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = ["open", "closed", "full"]
            .into_iter()
            .map(|case| {
                let (d, alarms) = (&d, &alarms);
                scope.spawn(move || sleeps(d, alarms, case))
            })
            .collect();
        runs.into_iter()
            .filter_map(|r| r.join().expect("a case runs").err())
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&d);
}

/// One case of [`w5634_a_still_world_sleeps_whatever_its_stdout_is`]: none, or what went wrong.
// A real process on the real clock: the quiet minute before a sleep is real time.
#[allow(clippy::disallowed_methods)]
fn sleeps(d: &Path, alarms: &Path, case: &str) -> Result<(), String> {
    let d = d.join(case);
    std::fs::create_dir_all(&d).expect("a folder");
    let (dir, ..) = seeded(&d);
    let (out, pipe) = std::io::pipe().expect("a pipe");
    let mut c = worldd();
    c.args(["serve", "--dir"])
        .arg(&dir)
        .arg("--socket")
        .arg(d.join("s"))
        .arg("--sleep")
        .arg(alarms)
        .args(["--world-name", case])
        .env_remove("SOULS_BACKUP_URL")
        .env_remove("SOULS_BACKUP_KEY_FILE")
        .stdout(pipe.try_clone().expect("its stdout"))
        .stderr(Stdio::piped());
    let mut child = c.spawn_world().expect("worldd serve starts");
    // It holds a copy of the pipe's write end: kept, the world's stdout would never end.
    drop(c);
    let err = child.stderr.take().expect("its stderr");
    let errs = std::thread::spawn(move || {
        let mut all = String::new();
        let _ = BufReader::new(err).read_to_string(&mut all);
        all
    });
    // Its stdout is read until it is ready (the `build:` line its main thread says just after `listening`, a start-up
    // print and none of the exits here); then, by the case, read on, left with no reader, or full and unread.
    let (tx, listening) = channel();
    std::thread::spawn(move || {
        let mut r = BufReader::new(out);
        let mut l = String::new();
        while r.read_line(&mut l).is_ok_and(|n| n > 0) {
            if l.starts_with("build: ") {
                let _ = tx.send(Some(r.into_inner()));
                return;
            }
            l.clear();
        }
        let _ = tx.send(None);
    });
    let Ok(Some(out)) = listening.recv_timeout(Duration::from_secs(60)) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("{case}: it does not listen within 60 s"));
    };
    let mut held = None;
    let rest = match case {
        "open" => {
            drop(pipe);
            Some(std::thread::spawn(move || {
                let mut all = String::new();
                let _ = BufReader::new(out).read_to_string(&mut all);
                all
            }))
        }
        "closed" => {
            drop(pipe);
            drop(out);
            None
        }
        _ => {
            fill(pipe);
            // Kept open and unread until it has ended.
            held = Some(out);
            None
        }
    };
    let end = Instant::now() + Duration::from_secs(150);
    let status = loop {
        if let Some(s) = child.try_wait().expect("its state") {
            break Some(s);
        }
        if Instant::now() > end {
            break None;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(held);
    let errs = errs.join().unwrap_or_default();
    let from = errs.char_indices().rev().nth(1500).map_or(0, |(i, _)| i);
    let tail = &errs[from..];
    println!("5634 {case}: {status:?}");
    match status {
        Some(s) if s.code() == Some(75) => {}
        Some(s) => return Err(format!("{case}: ended {s}, not asleep: {tail}")),
        None => return Err(format!("{case}: never slept within 150 s: {tail}")),
    }
    if let Some(rest) = rest {
        let said = rest.join().unwrap_or_default();
        if !said.contains("asleep: next due") {
            return Err(format!("{case}: `asleep` is not said"));
        }
    }
    let _ = std::fs::remove_dir_all(&d);
    Ok(())
}

/// The machine's alarm daemon, standing in at `at`: every alarm acknowledged, and `awake` answered `awake_says`
/// (`alarm <due>`: the daemon's alarm made this start, for that due change; `asked`: anything else, #5487).
fn alarm_daemon(at: &Path, awake_says: &'static str) {
    use std::os::unix::net::UnixListener;
    let daemon = UnixListener::bind(at).expect("the alarm socket");
    std::thread::spawn(move || {
        for mut c in daemon.incoming().flatten() {
            let mut line = String::new();
            let _ = BufReader::new(c.try_clone().unwrap()).read_line(&mut line);
            let said = if line.starts_with("awake ") {
                awake_says
            } else {
                "ok"
            };
            let _ = c.write_all(format!("{said}\n").as_bytes());
        }
    });
}

/// Waits up to `within` for `w` to end: its status, or none.
#[allow(clippy::disallowed_methods)] // a real process on the real clock
fn ended_within(w: &mut Served, within: Duration) -> Option<std::process::ExitStatus> {
    let end = Instant::now() + within;
    loop {
        if let Some(status) = w.child.try_wait().expect("its state") {
            return Some(status);
        }
        if Instant::now() > end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// #5487 A1 (and R15, 0.133): a world with an act not off the machine (every write to the store refused after it
/// served) does not sleep: at its quiet spell it waits for shipping, then stays up and says `staying awake: unshipped`
/// once. The store answering again, the act ships and the world sleeps at its next quiet spell, properly: the watch
/// heard the stream, which wrote its sleeping pointer. Before #5487 it slept with the act on one disk.
// A real process on the real clock: the quiet minutes before a sleep are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a1_5487_a_world_with_an_unshipped_act_stays_awake_until_it_ships() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use std::ffi::OsStr;
    let d = scratch("5487a1");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let env = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/5487a1", s.url("souls"));
    let alarms = d.join("alarms");
    alarm_daemon(&alarms, "asked");
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
        OsStr::new("--sleep"),
        alarms.as_os_str(),
        OsStr::new("--world-name"),
        OsStr::new("5487a1"),
    ];
    let mut w = serve_env(&dir, &socket, &args, &env);
    w.line("listening");
    // The store refuses every write from here: the act below stays on this machine.
    s.refuse_writes(usize::MAX, 503, "");
    let mut c = connect(&socket);
    walk(&mut c, body, root.scope(), ground, 1, -34, 30);
    let (kind, why) = answer(&mut c);
    assert_eq!((kind, why.as_str()), (1, ""), "the walk ends in a receipt");
    // A quiet spell after the walk, then up to 30 s waiting for shipping.
    let said = first_line(
        &w.lines,
        &w.early,
        "worldd: staying awake: unshipped: ",
        Duration::from_secs(150),
    )
    .unwrap_or_else(|| {
        let all = w.all.lock().map(|a| a.join("\n")).unwrap_or_default();
        panic!("it never said it stays awake:\n{all}")
    });
    println!("A1: {said}");
    assert!(said.contains("acts not off the machine"), "{said}");
    assert!(
        w.child.try_wait().expect("its state").is_none(),
        "it stays up"
    );
    // The store answers again: the act ships, and the world sleeps at its next quiet spell.
    s.refuse_writes(0, 503, "");
    let status = ended_within(&mut w, Duration::from_secs(150));
    let said = w.all.lock().unwrap().join("\n");
    let status = status.unwrap_or_else(|| panic!("it never slept once shipped:\n{said}"));
    assert_eq!(status.code(), Some(75), "it exits asleep:\n{said}");
    assert_eq!(
        said.matches("staying awake: unshipped").count(),
        1,
        "said once:\n{said}"
    );
    assert!(
        !said.contains("the public stream did not answer"),
        "the watch heard the stream:\n{said}"
    );
    assert!(
        !said.contains("the public stream stopped"),
        "the stream never stopped:\n{said}"
    );
    assert!(said.contains("asleep: next due"), "{said}");
    let world =
        json::parse(&std::fs::read_to_string(dir.join("views/world.json")).unwrap()).unwrap();
    let stream = dir.join(world.get("stream").and_then(json::Value::str).unwrap());
    let Value::Map(p) = decode(&std::fs::read(stream.join("pointer")).unwrap())
        .unwrap()
        .value
    else {
        panic!("the pointer is a map")
    };
    assert!(p.contains_key(&11), "the pointer says asleep");
    let _ = std::fs::remove_dir_all(&d);
}

/// A2 needs an idle world. The sky can change light on a local half hour,
/// weather every two hours and date at midnight. Both zones have fixed offsets
/// today. Choose the one with at least 15 minutes to the next half hour.
fn idle_zone(utc_seconds: i64) -> &'static str {
    if utc_seconds.rem_euclid(1800) < 900 {
        "Etc/UTC"
    } else {
        "Asia/Kathmandu"
    }
}

#[test]
fn i9338_an_idle_start_has_room_before_the_next_sky_change() {
    for utc in 0..3600 {
        let offset = match idle_zone(utc) {
            "Etc/UTC" => 0,
            "Asia/Kathmandu" => (5 * 60 + 45) * 60,
            _ => unreachable!(),
        };
        let until = 1800 - (utc + offset) % 1800;
        assert!(
            until > 900,
            "UTC second {utc}, {until} s to the next change"
        );
    }
}

/// #5487 A2: a world its alarm started (the daemon answers its `awake` with `alarm`), with no intent, sleeps again
/// within seconds, not after the full minute's quiet spell.
// A real process on the real clock.
#[allow(clippy::disallowed_methods)]
#[test]
fn a2_5487_a_world_its_alarm_started_sleeps_again_at_once() {
    use std::ffi::OsStr;
    let d = scratch("5487a2");
    let (dir, ..) = seeded(&d);
    // #9338: within a minute of a sky change, staying awake is correct.
    let file = dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(fields) = &mut meta else {
        panic!("world metadata")
    };
    let zone = idle_zone(answers::now() / 1_000_000);
    fields.retain(|(key, _)| key != "time_zone");
    fields.push(("time_zone".into(), json::Value::s(zone)));
    std::fs::write(file, meta.to_json()).unwrap();
    let socket = d.join("s");
    let alarms = d.join("alarms");
    // Woken for a due change already behind it (world time 0): it is up for nothing still to come.
    alarm_daemon(&alarms, "alarm 0");
    let args = [
        OsStr::new("--sleep"),
        alarms.as_os_str(),
        OsStr::new("--world-name"),
        OsStr::new("5487a2"),
    ];
    let mut w = serve_env(&dir, &socket, &args, &[]);
    w.line("listening");
    let up = Instant::now();
    let status = ended_within(&mut w, Duration::from_secs(40));
    let said = w.all.lock().unwrap().join("\n");
    assert!(
        !said.contains("New York's time stands in"),
        "could not load {zone}"
    );
    let status = status.unwrap_or_else(|| panic!("not asleep within 40 s:\n{said}"));
    assert_eq!(status.code(), Some(75), "it exits asleep:\n{said}");
    println!("A2: asleep {:?} after it listened", up.elapsed());
    assert!(
        up.elapsed() < Duration::from_secs(30),
        "well inside the minute's spell: {:?}",
        up.elapsed()
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// R15 (0.133): a store-only recovery (a new machine) whose store head is a generation with no parts serves at once:
/// its fresh generation waits for the world to move past the recovered cursor, so it never rebuilds the baseline the
/// store names, and it is never refused or degraded for it.
// A real process on the real clock: the backup's passes are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn r15_a_new_machine_on_a_generation_with_no_parts_serves() {
    use directoryd::directory::stand_in::{KEY_ID, StandIn};
    use directoryd::directory::store::Store;
    use std::ffi::OsStr;
    let d = scratch("r15g");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let keys = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret"),
    ];
    // Every part closes its generation: the store's head is a generation with no parts once the backup is current.
    let every_part = [keys[0], keys[1], ("SOULS_STREAM_GENERATION_PARTS", "1")];
    let s = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/r15g", s.url("souls"));
    let args = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let bucket = supervisor::bucket::Bucket::parse(&spec, |k| {
        keys.iter()
            .find(|(n, _)| *n == k)
            .map_or(String::new(), |(_, v)| (*v).to_owned())
    })
    .expect("the store");
    let w = serve_env(&dir, &socket, &args, &every_part);
    w.line("listening");
    let mut c = connect(&socket);
    for n in 1..=2u64 {
        walk(
            &mut c,
            body,
            root.scope(),
            ground,
            n,
            if n % 2 == 0 { -40 } else { -34 },
            30,
        );
        assert_eq!(answer(&mut c).0, 1, "walk {n} ends in a receipt");
    }
    std::thread::sleep(Duration::from_millis(1_500));
    // The store's head, once it is the spool's: a rollover's manifest (no previous manifest, no chunk).
    let key = s
        .paths()
        .into_iter()
        .find(|p| p.contains("/stream-recovery/") && p.ends_with("/head"))
        .map(|p| p.trim_start_matches("souls/r15g/").to_owned())
        .expect("a head in the store");
    let spooled = dir.join("stream-backup").join(&key);
    let prefix = key.trim_end_matches("head").to_owned();
    // Whether `head` names a generation's first manifest (no previous one) with no part (no chunk).
    let no_parts = |head: &[u8]| -> bool {
        let Ok(Value::Map(h)) = decode(head).map(|d| d.value) else {
            return false;
        };
        let Some(Value::Bytes(manifest)) = h.get(&1) else {
            return false;
        };
        let Ok(Some(m)) = bucket.get(&format!("{prefix}objects/{}", to_hex(manifest))) else {
            return false;
        };
        let Ok(Value::Map(m)) = decode(&m.bytes).map(|d| d.value) else {
            return false;
        };
        m.get(&2) == Some(&Value::Bytes(Vec::new())) && m.get(&3) == Some(&Value::Bytes(Vec::new()))
    };
    // The world is still now; its last cut rolled over, and its backup puts that head last.
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(there) = bucket.get(&key).ok().flatten().map(|o| o.bytes)
            && Some(&there) == std::fs::read(&spooled).ok().as_ref()
            && no_parts(&there)
        {
            break;
        }
        assert!(
            Instant::now() < end,
            "the store holds the spool's head, a generation with no parts"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let generation = generation_of(&dir);
    w.kill();
    // A new machine: no views, no spool.
    std::fs::remove_dir_all(dir.join("views")).expect("views");
    std::fs::remove_dir_all(dir.join("stream-backup")).expect("the spool");
    let w = serve_env(&dir, &socket, &args, &keys);
    w.line("listening");
    let health = dir.join("health.json");
    let end = Instant::now() + Duration::from_secs(5);
    while !std::fs::read_to_string(&health)
        .unwrap_or_default()
        .contains("\"stream\":{\"state\":\"serving\"}")
    {
        assert!(Instant::now() < end, "it serves within one back-off");
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut c = connect(&socket);
    for n in 3..=6u64 {
        walk(
            &mut c,
            body,
            root.scope(),
            ground,
            n,
            if n % 2 == 0 { -40 } else { -34 },
            30,
        );
        assert_eq!(answer(&mut c).0, 1, "walk {n} ends in a receipt");
    }
    std::thread::sleep(Duration::from_millis(1_500));
    let said = w.all.lock().unwrap().join("\n");
    assert!(
        !said.contains("the public stream is degraded"),
        "never degraded:\n{said}"
    );
    served_stream(&dir);
    assert_ne!(generation_of(&dir), generation, "a new generation");
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// Every file under `dir/views`, but those mid-write (`.tmp`) or gone as they are read.
fn views_files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut todo = vec![dir.join("views")];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if p.extension().is_none_or(|x| x != "tmp")
                && !p.ends_with("pointer")
                && !p.ends_with("world.json")
                && let Ok(b) = std::fs::read(&p)
            {
                all.insert(p, b);
            }
        }
    }
    all
}

/// The generation (field 8, its baseline's digest) the served stream's pointer names.
fn generation_of(dir: &Path) -> Vec<u8> {
    let world =
        json::parse(&std::fs::read_to_string(dir.join("views/world.json")).unwrap()).unwrap();
    let stream = dir.join(world.get("stream").and_then(json::Value::str).unwrap());
    let Value::Map(fields) = decode(&std::fs::read(stream.join("pointer")).unwrap())
        .unwrap()
        .value
    else {
        panic!("the pointer is a map")
    };
    match fields.get(&8) {
        Some(Value::Bytes(g)) => g.clone(),
        other => panic!("the pointer names its generation: {other:?}"),
    }
}

/// O3b's kill test over the store `spec` names, with `env` set for the world: every line the world printed.
// A real process on the real clock: the waits for shipping are real time.
#[allow(clippy::disallowed_methods)]
fn ships_history_across_three_kills(d: &Path, spec: &str, env: &[(&str, &str)]) -> Vec<String> {
    use directoryd::directory::store::Store;
    use std::ffi::OsStr;
    let (dir, body, root, ground) = seeded(d);
    let socket = d.join("s");
    let bucket = supervisor::bucket::Bucket::parse(spec, |k| {
        env.iter()
            .find(|(n, _)| *n == k)
            .map_or(String::new(), |(_, v)| (*v).to_owned())
    })
    .expect("the store");
    let more = [
        OsStr::new("--store"),
        OsStr::new(spec),
        OsStr::new("--machine"),
        OsStr::new("test-machine"),
    ];
    let mut printed = Vec::new();
    // Each run walks, then is killed with SIGKILL while records wait to be shipped (the seal age is about 9 s). The
    // second walks again 11 s in, after a piece and the checkpoint pointer landed and moved the mark, so the third
    // start resumes in the middle of the log.
    let mut seq = 0;
    let mut froms = Vec::new();
    for (run, again) in [false, true, false].into_iter().enumerate() {
        let w = serve_env(&dir, &socket, &more, env);
        let shipping = w.line("shipping: ");
        println!("run {run}: {shipping}");
        let from: u64 = shipping
            .strip_prefix(&format!("shipping: epoch {} from record ", run + 1))
            .and_then(|r| r.split(' ').next()?.parse().ok())
            .unwrap_or_else(|| panic!("{shipping}"));
        froms.push(from);
        // The records the start hands the shipper wait from here; the kill comes before they seal.
        let handed = Instant::now();
        w.line("listening");
        let mut s = connect(&socket);
        for k in 0..1 + usize::from(again) {
            if k > 0 {
                std::thread::sleep(Duration::from_millis(11_000));
            }
            seq += 1;
            let x = if seq % 2 == 0 { -38 } else { -34 };
            walk(&mut s, body, root.scope(), ground, seq, x, 30);
            assert_eq!(answer(&mut s).0, 1, "the walk ends in a receipt");
        }
        // 1.5 s for the walk's records to reach the disk, but never past 8 s after the start handed its records over
        // (a piece seals at about 9 s): a start that replays a longer public stream (#3799) is still killed mid-shipping.
        let last = if again { Instant::now() } else { handed };
        let seal = last + Duration::from_millis(8_000);
        std::thread::sleep(
            Duration::from_millis(1_500).min(seal.saturating_duration_since(Instant::now())),
        );
        let landed = history(&bucket, root).len();
        printed.push(w.all.clone());
        w.kill();
        let on_disk = logged(&dir.join("log")).len();
        println!("run {run}: SIGKILL, {landed} of {on_disk} records off the machine");
        assert!(landed < on_disk, "killed mid-shipping");
    }
    assert!(
        froms[2] > 0,
        "the third start resumes past the mark: {froms:?}"
    );
    // A last start ships what the kills left: every record logged before it, once, in order.
    let before = logged(&dir.join("log")).len();
    let w = serve_env(&dir, &socket, &more, env);
    println!("last run: {}", w.line("shipping: "));
    w.line("listening");
    // A3: walks either side of a minute of world time (the machine's clock) close a bundle, and the archiver writes
    // its day's index.
    let name = format!("{0}-{0}-{1}", to_hex(&root.scope().0), root.counter());
    let hist = format!("h/{name}/{}/", to_hex(&root.scope().0));
    let mut s = connect(&socket);
    let mut moment = 0;
    for k in 0..2 {
        if k > 0 {
            let now = answers::now();
            let next = (now / 60_000_000 + 1) * 60_000_000;
            std::thread::sleep(Duration::from_micros((next - now) as u64 + 1_500_000));
        }
        seq += 1;
        let x = if seq % 2 == 0 { -38 } else { -34 };
        walk(&mut s, body, root.scope(), ground, seq, x, 30);
        assert_eq!(answer(&mut s).0, 1, "the walk ends in a receipt");
        if k == 0 {
            moment = answers::now();
        }
    }
    let indexed = || {
        bucket
            .list(&format!("{hist}bundles/"))
            .expect("lists")
            .iter()
            .any(|k| k.ends_with("/index"))
    };
    let end = Instant::now() + Duration::from_secs(30);
    while (history(&bucket, root).len() < before || !indexed()) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(500));
    }
    printed.push(w.all.clone());
    w.kill();
    let h = history(&bucket, root);
    let log = logged(&dir.join("log"));
    println!(
        "A2: {} records read from record 0, {} logged before the last start, {} on the disk",
        h.len(),
        before,
        log.len()
    );
    assert!(
        h.len() >= before,
        "every record logged before the last start"
    );
    for (n, (at, bytes)) in h.iter().enumerate() {
        assert_eq!(*at, n as u64, "in order, each once");
        assert_eq!(bytes, &log[n], "record {n} as logged");
    }
    // A3: the history's header and a day's bundle index, as the page reads them.
    assert!(
        bucket
            .get(&format!("{hist}header"))
            .expect("reads")
            .is_some(),
        "the history's header"
    );
    assert!(indexed(), "a bundle and its day's index");
    println!(
        "A3: history {spec}/{hist} world {name} lineage {} at {moment}",
        to_hex(&root.scope().0)
    );
    printed
        .iter()
        .flat_map(|a| a.lock().map(|l| l.clone()).unwrap_or_default())
        .collect()
}

/// Every text-store reference the log at `log` holds (its parts' intents carry them in place of words).
fn references_in(log: &Path) -> Vec<Id> {
    let (l, found) = Log::open(FileStore::open(log).expect("the log"), 1).expect("opens");
    drop(l.close());
    let mut out = std::collections::BTreeSet::new();
    for r in found.records.iter().filter(|r| !sim::recorder::is_input(r)) {
        out.extend(references(&Value::Map(
            Part::read(r).expect("a part").rest.clone(),
        )));
    }
    out.into_iter().collect()
}

/// The body born for `soul` (C3, #3367): a Soul's first intent births its body, and its words are kept for that body,
/// so they read by it. From the log: the `souls:body-of` link from the body to `soul`.
fn born_body(log: &Path, soul: Id) -> Id {
    let (l, found) = Log::open(FileStore::open(log).expect("the log"), 1).expect("opens");
    drop(l.close());
    found
        .records
        .iter()
        .filter(|r| !sim::recorder::is_input(r))
        .flat_map(|r| Part::read(r).expect("a part").effects)
        .filter_map(|e| match e.body {
            Body::Changes(c) => Some(c),
            _ => None,
        })
        .flatten()
        .find_map(|c| match c.change {
            Change::Link {
                ty, ends: [b, s], ..
            } if ty.as_str() == "souls:body-of" && s == soul => Some(b),
            _ => None,
        })
        .expect("a body born for the Soul")
}

/// O20b (#3523) A1: `worldd serve` keeps a world's words in `<dir>/log.text`. Sentences said before a SIGKILL read
/// after the world is started again, and one erased while it is down stays refused `removed` across the next start.
#[test]
fn o20b_a1_served_words_outlive_sigkill_and_erased_stay_refused() {
    let d = scratch("o20b");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let lines = ["the bread is still warm", "a sentence someone erased"];
    let w = serve(&dir, &socket);
    w.line("worldd: started at tick");
    let mut s = connect(&socket);
    for (n, l) in lines.iter().enumerate() {
        walk_with_words(&mut s, body, root.scope(), ground, n as u64 + 1, l);
        assert_eq!(answer(&mut s), (1, String::new()), "{l:?}: a receipt");
    }
    // SIGKILL, then a start that opens the store again, then SIGKILL again.
    w.kill();
    let w = serve(&dir, &socket);
    println!("A1: {}", w.line("worldd: started at tick"));
    w.kill();
    let refs = references_in(&dir.join("log"));
    assert_eq!(refs.len(), 2, "two sentences, each logged by its reference");
    let body = born_body(&dir.join("log"), body);
    let store = || {
        Store::open_dir(
            &dir.join("log.text"),
            Minter::new(worldd::words::scope(root.scope())),
        )
        .expect("the world's text store on the disk")
    };
    let t = store();
    let read = |t: &Store, r: Id| String::from_utf8(t.read(r, &[body]).expect("reads")).unwrap();
    let mut refs: Vec<(String, Id)> = refs.into_iter().map(|r| (read(&t, r), r)).collect();
    refs.sort_by_key(|(l, _)| lines.iter().position(|x| x == l));
    let got: Vec<&str> = refs.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(got, lines, "both sentences read after the restart");
    let refs: Vec<Id> = refs.into_iter().map(|(_, r)| r).collect();
    t.remove(refs[1], body, 0, Grade::Erased).expect("erased");
    t.close();
    let w = serve(&dir, &socket);
    w.line("worldd: started at tick");
    w.kill();
    let t = store();
    assert_eq!(
        t.read(refs[0], &[body]).expect("reads"),
        lines[0].as_bytes()
    );
    assert_eq!(
        t.read(refs[1], &[body]).unwrap_err().name,
        "removed",
        "erased words stay erased"
    );
    t.close();
    println!(
        "A1: {:?} reads after two restarts; the erased sentence is refused `removed`",
        lines[0]
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// O20b (#3523) A2, A3: `worldd serve` runs O20's shipper for the world's own stores. With no bucket set it serves as
/// before and says so once (A3). With a folder standing in for the offsite bucket it ships its words under the world's
/// lineage, and O12's restore step (`backup::restore`, the world's lines) brings a sentence said while it ran back into
/// a fresh folder, where it reads (A2); also when its record was damaged on the disk since, with one said after that.
// A real process on the real clock: the wait for its copy is real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn o20b_a2_a3_served_world_ships_its_words_and_they_restore() {
    let d = scratch("o20s");
    let (dir, body, root, ground) = seeded(&d);
    // The same world as it was made, for the end.
    let anew = d.join("anew");
    copy_tree(&dir, &anew);
    let socket = d.join("s");
    let w = serve(&dir, &socket);
    let said = w.line("worldd: backup: ");
    println!("A3: {said}");
    assert!(said.contains("no bucket"), "{said}");
    w.line("worldd: started at tick");
    w.kill();

    let bucket = d.join("bucket");
    let pass = d.join("recovery.key");
    std::fs::write(&pass, "a recovery passphrase for the test\n").unwrap();
    let url = format!("folder:{}", bucket.display());
    let w = serve_env(
        &dir,
        &socket,
        &[],
        &[
            ("SOULS_BACKUP_URL", &url),
            ("SOULS_BACKUP_KEY_FILE", pass.to_str().unwrap()),
            ("SOULS_BACKUP_SHIP_S", "1"),
            ("DIRECTORY_STORE_ENDPOINT", "http://127.0.0.1:9"),
        ],
    );
    println!("A2: {}", w.line("worldd: backup: shipping"));
    // #9580: it has no store, so no claim: it ships as ever, and says so loudly.
    println!("{}", w.line(worldd::backup_claim::UNCLAIMED));
    println!("{}", w.line(worldd::backup_claim::ENDPOINT));
    w.line("worldd: started at tick");
    let lineage = to_hex(&root.scope().0);
    let folder = directoryd::directory::folder::Folder::new(bucket.clone());
    let text_key = format!("store/worlds/{lineage}/text");
    let etag = |k: &str| {
        use directoryd::directory::store::Store as _;
        folder.get(k).unwrap().map(|o| o.etag)
    };
    let wait = |what: &str, ok: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(30);
        while !ok() {
            assert!(Instant::now() < end, "{what} within 30 s");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    wait("the first copy", &|| etag(&text_key).is_some());
    let first = etag(&text_key);
    let line = "the well is deeper than it looks";
    let mut s = connect(&socket);
    walk_with_words(&mut s, body, root.scope(), ground, 1, line);
    assert_eq!(answer(&mut s), (1, String::new()), "a receipt");
    wait("the copy with the sentence", &|| etag(&text_key) != first);
    // The first record's length, damaged under the running world; what is saved from now on is mended from that copy.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.join("log.text/text"))
        .unwrap();
    let mut byte = [0];
    std::os::unix::fs::FileExt::read_exact_at(&file, &mut byte, 2).unwrap();
    std::os::unix::fs::FileExt::write_all_at(&file, &[byte[0] ^ 1], 2).unwrap();
    let after = "and the rope is short";
    walk_with_words(&mut s, body, root.scope(), ground, 2, after);
    assert_eq!(answer(&mut s), (1, String::new()), "a receipt");
    println!("{}", w.line("worldd: backup: text: 1 damaged place"));
    let key = backup::Key::from_passphrase(b"a recovery passphrase for the test").unwrap();
    wait("the copy with the sentence after it", &|| {
        use directoryd::directory::store::Store as _;
        let copy = folder.get(&text_key).unwrap().expect("a copy");
        let plain = key.open(&text_key, &copy.bytes).unwrap();
        plain.windows(after.len()).any(|w| w == after.as_bytes())
    });
    w.kill();
    // #9986: a word of the first sentence damaged, and that record's number lost with it: the world starts, says it,
    // and has the sentence back from the bucket. The file is what it was.
    let path = dir.join("log.text/text");
    let whole = std::fs::read(&path).unwrap();
    let mut bad = whole.clone();
    let words = bad.windows(line.len()).position(|w| w == line.as_bytes());
    let words = words.expect("the running world's file was mended");
    bad[words..words + 3].fill(0xee);
    std::fs::write(&path, &bad).unwrap();
    let w = serve_env(
        &dir,
        &socket,
        &[],
        &[
            ("SOULS_BACKUP_URL", &url),
            ("SOULS_BACKUP_KEY_FILE", pass.to_str().unwrap()),
            ("SOULS_BACKUP_SHIP_S", "1"),
        ],
    );
    println!("{}", w.line("worldd: kept words: 1 lost"));
    println!("{}", w.line("worldd: kept words: 0 lost"));
    let health = || std::fs::read_to_string(dir.join("health.json")).unwrap_or_default();
    let told = "\"kept_words\":{\"lost\":0,\"held_back\":0,\"damaged\":0}";
    wait("its health", &|| health().contains(told));
    let now = std::fs::read(&path).unwrap();
    assert!(now[..whole.len()] == whole, "the sentence is in its place");
    w.kill();

    // Machine-b: a fresh folder, the bucket and the passphrase alone.
    let refs = references_in(&dir.join("log"));
    let body = born_body(&dir.join("log"), body);
    let b = d.join("b");
    let prefix = format!("worlds/{lineage}/");
    let stores: Vec<_> = backup::owned_by("worldd", &[&lineage])
        .unwrap()
        .into_iter()
        .filter(|e| e.path.starts_with(&prefix))
        .collect();
    let restored = backup::restore(&folder, Some(&key), &stores, &b, &prefix).expect("restores");
    println!(
        "A2: restored {:?}; keys {:?}",
        restored
            .iter()
            .map(|r| (&r.name, r.files, r.bytes))
            .collect::<Vec<_>>(),
        directoryd::directory::folder::Folder::keys(&folder, "store/")
    );
    let t = Store::open_dir(
        &b.join("log.text"),
        Minter::new(worldd::words::scope(root.scope())),
    )
    .expect("the restored text store");
    let back: Vec<Vec<u8>> = refs
        .iter()
        .filter_map(|r| t.read(*r, &[body]).ok())
        .collect();
    t.close();
    assert_eq!(
        back,
        vec![line.as_bytes().to_vec(), after.as_bytes().to_vec()],
        "both sentences read on machine-b"
    );

    // #9986: made anew under its name, the world finds the copy of the one before it, and takes no words from it.
    let before = etag(&text_key);
    let w = serve_env(
        &anew,
        &socket,
        &[],
        &[
            ("SOULS_BACKUP_URL", &url),
            ("SOULS_BACKUP_KEY_FILE", pass.to_str().unwrap()),
            ("SOULS_BACKUP_SHIP_S", "1"),
        ],
    );
    wait("the new world's own copy", &|| etag(&text_key) != before);
    w.kill();
    let words = std::fs::read(anew.join("log.text/text")).unwrap();
    for said in [line, after] {
        let there = words.windows(said.len()).any(|w| w == said.as_bytes());
        assert!(!there, "{said}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// #9580: a world with a store writes its backup only while the claim in force there is its own. A second folder of the
/// same world takes the claim: from then on the first, which still runs, changes nothing in the bucket, whatever its
/// files do. While the store does not answer nothing is written either, and it goes on after. A restart claims anew and
/// ships. Each state reads differently in the log and in `health.json`.
// Real processes on the real clock: the waits for a copy, and for none, are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn i9580_only_the_folder_that_holds_the_claim_writes_the_backup() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("i9580");
    let (dir, _, root, _) = seeded(&d);
    let lineage = to_hex(&root.scope().0);
    let (store, bucket, pass) = (d.join("store"), d.join("bucket"), d.join("recovery.key"));
    std::fs::write(&pass, "a recovery passphrase for the test\n").unwrap();
    let spec = format!("folder:{}", store.display());
    let url = format!("folder:{}", bucket.display());
    let start = |dir: &Path, socket: &str, machine: &str| {
        let more = ["--store", &spec, "--machine", machine].map(std::ffi::OsStr::new);
        let env = [
            ("SOULS_BACKUP_URL", url.as_str()),
            ("SOULS_BACKUP_KEY_FILE", pass.to_str().unwrap()),
            ("SOULS_BACKUP_SHIP_S", "1"),
        ];
        serve_env(dir, &d.join(socket), &more, &env)
    };
    let folder = directoryd::directory::folder::Folder::new(bucket.clone());
    let facts = || {
        use directoryd::directory::store::Store as _;
        let o = folder.get(&format!("store/worlds/{lineage}/facts"));
        o.unwrap().map(|o| o.etag)
    };
    let wait = |what: &str, ok: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(60);
        while !ok() {
            assert!(Instant::now() < end, "{what} within 60 s");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let said = |w: &Served, a: &str, b: &str| {
        let all = w.all.lock().unwrap();
        all.iter().any(|l| l.contains(a) && l.contains(b))
    };
    let state = |dir: &Path, state: &str| {
        let text = std::fs::read_to_string(dir.join("health.json")).unwrap_or_default();
        text.contains(&format!("\"backup\":{{\"state\":\"{state}\""))
    };
    // The files are read at a world's start alone, so a change on the disk is only the shipper's to see.
    let change = |dir: &Path, n: usize| {
        let at = dir.join("facts.json");
        let text = std::fs::read_to_string(&at).unwrap();
        std::fs::write(&at, text + &" ".repeat(n)).unwrap();
    };

    // A practice copy is made of the world's folder, and the world starts.
    let copy = d.join("copy");
    copy_tree(&dir, &copy);
    let a = start(&dir, "a", "machine-a");
    println!("{}", a.line("shipping: epoch 1 "));
    wait("the first copy", &|| facts().is_some());
    wait("its state", &|| state(&dir, "current"));
    let first = facts();
    change(&dir, 1);
    wait("the change in the bucket", &|| facts() != first);

    // The copy, started with the store and the bucket, takes the claim and ships its own.
    let kept = worldd::backup_claim::kept(&dir).expect("the claim is kept");
    let before = facts();
    let b = start(&copy, "b", "machine-b");
    println!("{}", b.line("shipping: epoch 2 "));
    wait("the copy's own", &|| facts() != before);
    assert_ne!(worldd::backup_claim::kept(&copy), Some(kept));
    let theirs = facts();
    change(&dir, 2);
    wait("the refusal is said", &|| {
        said(&a, "backup: not shipped", ": claim-taken: another holds")
    });
    wait("its state", &|| state(&dir, "claim-taken"));
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(facts(), theirs, "the first world wrote nothing");
    assert!(state(&copy, "current"));
    a.kill();

    // The store does not answer: held back, named so, and shipped once it does.
    let mode = |m| std::fs::set_permissions(&store, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0);
    assert!(std::fs::read_dir(&store).is_err(), "planted (not as root)");
    change(&copy, 3);
    wait("the refusal is said", &|| {
        said(
            &b,
            "backup: not shipped",
            ": claim-unread: the world's store: ",
        )
    });
    wait("its state", &|| state(&copy, "claim-unread"));
    assert_eq!(facts(), theirs, "nothing was written meanwhile");
    mode(0o755);
    wait("the change in the bucket", &|| facts() != theirs);
    wait("it is said", &|| {
        said(&b, "backup: shipping again: facts", "")
    });
    wait("its state", &|| state(&copy, "current"));
    b.kill();

    // A restart claims anew, and ships.
    let last = facts();
    change(&copy, 4);
    // What is said in it from now on is of this start: `current` only once its own first pass has ended.
    std::fs::remove_file(copy.join("health.json")).unwrap();
    let b = start(&copy, "b", "machine-b");
    println!("{}", b.line("shipping: epoch 3 "));
    wait("the change in the bucket", &|| facts() != last);
    wait("its state", &|| state(&copy, "current"));
    assert!(
        !said(&b, "backup: not shipped", ""),
        "a start is no failure"
    );

    // #9769: its thread hangs in a read (a pipe nobody writes to). The state stays its last word, and the age of its last
    // pass goes on, until a pass ends again.
    let last_pass = || {
        let text = std::fs::read_to_string(copy.join("health.json")).unwrap_or_default();
        let after = text.split("\"last_pass_s\":").nth(1)?;
        after.split([',', '}']).next()?.parse::<u64>().ok()
    };
    wait("a pass each second", &|| {
        last_pass().is_some_and(|s| s <= 2)
    });
    let (at, pipe) = (copy.join("facts.json"), d.join("pipe"));
    let text = std::fs::read_to_string(&at).unwrap();
    std::fs::remove_file(&at).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&at)
            .status()
            .is_ok_and(|s| s.success())
    );
    wait("no pass for 8 s", &|| last_pass().is_some_and(|s| s >= 8));
    assert!(state(&copy, "current"), "the thread's last word");
    std::fs::rename(&at, &pipe).unwrap();
    std::fs::write(&at, &text).unwrap();
    std::fs::write(&pipe, &text).unwrap();
    wait("a pass again", &|| last_pass().is_some_and(|s| s <= 2));
    assert!(state(&copy, "current"));
    b.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// Actual serve startup must connect the gateway subscription socket, including after checkpoint replay.
#[test]
fn c30_served_subscription_socket_replays_ownership_and_private_words() {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.local/c30-subscriptions");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let d = d.canonicalize().unwrap(); // Keep the Unix socket path below the platform's byte limit.
    let (dir, a, root, _) = seeded(&d);
    let b = Id::new(a.scope(), 2).unwrap();
    // #7515: its sockets in a short folder, never under the checkout (`world_child::socket_dir`).
    let socket = world_child::socket_dir(&format!("c30-{}", std::process::id())).join("s");
    let act = |s: &mut UnixStream, who, seq, verb: &str, target: Option<Id>, parameters| {
        let intent = Intent {
            actor: Actor::Soul(who),
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters,
            sequence: seq,
            basis: Version {
                lineage: root.scope(),
                zone: root,
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes = encode(&intent.to_value()).unwrap();
        s.write_all(&(bytes.len() as u32).to_be_bytes()).unwrap();
        s.write_all(&bytes).unwrap();
        assert_eq!(answer(s), (1, String::new()));
    };
    let read_item = |s: &mut UnixStream| {
        let mut len = [0; 4];
        s.read_exact(&mut len).unwrap();
        let mut bytes = vec![0; u32::from_be_bytes(len) as usize];
        s.read_exact(&mut bytes).unwrap();
        let Value::Map(m) = decode(&bytes).unwrap().value else {
            panic!("frame")
        };
        let Some(Value::Bytes(bytes)) = m.get(&2) else {
            panic!("item")
        };
        bytes.clone()
    };
    let mut w = serve(&dir, &socket);
    w.line("listening ");
    let mut intents = connect(&socket);
    act(&mut intents, a, 1, "life:join", None, BTreeMap::new());
    act(&mut intents, b, 1, "life:join", None, BTreeMap::new());
    w.kill(); // Read the durable birth only after releasing the log's writer lock.
    let body = born_body(&dir.join("log"), b);
    w = serve(&dir, &socket);
    w.line("listening ");
    intents = connect(&socket);
    for round in 0..2 {
        if round == 1 {
            w.kill();
            w = serve(&dir, &socket);
            assert!(w.line("restart: ").contains("checkpoint Some("));
            w.line("listening ");
            intents = connect(&socket);
        }
        // A hostile follower of the same body never gets its private audience.
        let views = |principal: Id| {
            let mut s = connect(&socket.with_extension("views"));
            s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let req = Value::Map(BTreeMap::from([
                (1, Value::Uint(1)),
                (
                    2,
                    Value::Map(BTreeMap::from([
                        (
                            1,
                            Value::Array(vec![Value::Map(BTreeMap::from([(2, body.to_value())]))]),
                        ),
                        (2, Value::Uint(2)),
                        (3, Value::Uint(8000)),
                    ])),
                ),
                (3, Value::Array(vec![principal.to_value()])),
            ]));
            let bytes = encode(&req).unwrap();
            s.write_all(&(bytes.len() as u32).to_be_bytes()).unwrap();
            s.write_all(&bytes).unwrap();
            let Value::Map(grant) = decode(&read_item(&mut s)).unwrap().value else {
                panic!("grant")
            };
            assert_eq!(grant.get(&1), Some(&Value::Uint(5)));
            s
        };
        let mut own = views(b);
        let mut outsider = views(Id::new(a.scope(), 99).unwrap());
        let words = format!("private round {round}");
        act(
            &mut intents,
            a,
            round + 2,
            "eden:whisper",
            Some(body),
            BTreeMap::from([(
                1,
                Value::Map(BTreeMap::from([(
                    23,
                    Value::Bytes(words.as_bytes().to_vec()),
                )])),
            )]),
        );
        let mut heard = None;
        for _ in 0..20 {
            if let Some(h) = replica::speech::heard(&read_item(&mut own)).unwrap() {
                heard = Some(h);
                break;
            }
        }
        assert_eq!(heard.unwrap().words.as_deref(), Some(words.as_bytes()));
        outsider
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        // Drain all public/count/grant traffic, refusing any addressed private words.
        for _ in 0..20 {
            let mut len = [0; 4];
            if outsider.read_exact(&mut len).is_err() {
                break;
            }
            let mut bytes = vec![0; u32::from_be_bytes(len) as usize];
            outsider.read_exact(&mut bytes).unwrap();
            assert!(!bytes.windows(words.len()).any(|w| w == words.as_bytes()));
        }
    }
    w.kill();
    let _ = std::fs::remove_dir_all(&d);
}

/// Every file under `dir`, by its path there, with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).expect("reads the folder").flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                let rel = p.strip_prefix(dir).expect("under the folder").to_path_buf();
                all.insert(rel, std::fs::read(&p).expect("reads the file"));
            }
        }
    }
    all
}

/// 0.132.1 RH: a deploy's rehearsal serves its scratch copy of the world and never the shared store, even when the
/// deploy runs with the live store's settings in its environment: the store stays byte for byte as the live world left
/// it (its claim, its epoch, its history), and the restart of the real deploy after it takes the world over at the
/// next epoch, as it would with no rehearsal.
#[test]
fn rh_a_rehearsal_leaves_the_live_store_and_the_deploy_after_it_takes_over() {
    use std::ffi::OsStr;
    const CHILD: &str = "SOULS_RH_REHEARSAL_CHILD";
    // The rehearsal as the deploy runs it, in a process whose environment names the live store and machine.
    if let Some(d) = std::env::var_os(CHILD).map(PathBuf::from) {
        let canary = supervisor::deploy::Canary {
            window: Duration::from_millis(100),
            start_within: Duration::from_secs(60),
            answer_within: Duration::from_secs(5),
            every: Duration::from_millis(50),
        };
        let r = supervisor::deploy::rehearse(
            Path::new(env!("CARGO_BIN_EXE_worldd")),
            &d.join("w"),
            &d.join("r"),
            0,
            &canary,
            &mut supervisor::deploy::Probe::Ask(0),
        )
        .expect("the rehearsal passes");
        assert!(r.served_kept && r.copied > 0, "{r:?}");
        return;
    }
    let d = scratch("rh");
    let (dir, ..) = seeded(&d);
    let spec = format!("folder:{}", d.join("store").display());
    let more = [
        OsStr::new("--store"),
        OsStr::new(&spec),
        OsStr::new("--machine"),
        OsStr::new("live"),
    ];
    let socket = d.join("s");
    // The live world claims its history at epoch 1 and ships; then it is stopped, its claim left in the store.
    let live = serve_with(&dir, &socket, &more);
    let shipping = live.line("shipping: ");
    assert!(shipping.starts_with("shipping: epoch 1 "), "{shipping}");
    live.line("listening");
    live.kill();
    let before = files(&d.join("store"));
    assert!(!before.is_empty(), "the live claim is in the store");
    // The live backup bucket, set as production sets it, shipping every second.
    let (backup, pass) = (d.join("backup"), d.join("backup.key"));
    std::fs::create_dir_all(&backup).expect("the backup folder");
    std::fs::write(&pass, "a recovery passphrase for the test\n").expect("the key");
    let backup_url = format!("folder:{}", backup.display());
    // The store named either way worldd reads it: `$WORLDD_STORE`, and the directory's `$DIRECTORY_STORE_URL`
    // (production's).
    for store_env in ["WORLDD_STORE", "DIRECTORY_STORE_URL"] {
        let out = Command::new(std::env::current_exe().expect("this test"))
            .args([
                "--exact",
                "rh_a_rehearsal_leaves_the_live_store_and_the_deploy_after_it_takes_over",
                "--nocapture",
            ])
            .env(CHILD, &d)
            .env_remove("WORLDD_STORE")
            .env_remove("DIRECTORY_STORE_URL")
            .env(store_env, &spec)
            .env("WORLDD_MACHINE", "rehearsal")
            .env("SOULS_BACKUP_URL", &backup_url)
            .env("SOULS_BACKUP_KEY_FILE", &pass)
            .env("SOULS_BACKUP_SHIP_S", "1")
            .output()
            .expect("the rehearsal runs");
        let said = || std::fs::read_to_string(d.join("r/worldd.err")).unwrap_or_default();
        assert!(
            out.status.success(),
            "the rehearsal with {store_env}: {}{}\nthe build said: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
            said()
        );
        assert!(
            files(&d.join("store")) == before,
            "the rehearsal with {store_env} changed the live store; the build said: {}",
            said()
        );
        assert!(
            files(&backup).is_empty(),
            "the rehearsal with {store_env} wrote the live backup; the build said: {}",
            said()
        );
    }
    // The real deploy's restart after it takes the world over, at the next epoch.
    let deployed = serve_with(&dir, &socket, &more);
    let shipping = deployed.line("shipping: ");
    assert!(shipping.starts_with("shipping: epoch 2 "), "{shipping}");
    deployed.line("listening");
    drop(deployed);
    let _ = std::fs::remove_dir_all(&d);
}

/// The world's folder `dir` rehearsed by this build as a release's deploy rehearses it, its last `window` records fed.
fn rehearsed(dir: &Path, scratch: &Path, window: usize) -> supervisor::deploy::Rehearsal {
    let canary = supervisor::deploy::Canary {
        window: Duration::from_millis(100),
        start_within: Duration::from_secs(60),
        answer_within: Duration::from_secs(5),
        every: Duration::from_millis(50),
    };
    // The root-sync probe: a release's operator probe is born at the world's entry, and a template's one ground tile
    // has no surface there (`birth-off-surface`).
    let mut probe = supervisor::deploy::Probe::Ask(0);
    let build = Path::new(env!("CARGO_BIN_EXE_worldd"));
    supervisor::deploy::rehearse(build, dir, scratch, window, &canary, &mut probe).unwrap_or_else(
        |e| {
            let said = std::fs::read_to_string(scratch.join("worldd.err")).unwrap_or_default();
            panic!("the rehearsal of the last {window} records: {e}\nthe build said: {said}")
        },
    )
}

/// A rack bay and an upright on one tile of ground: the facts of v2/tools/templates/publish.test.mjs's world.
const YARD: &str = r#"{"format":"souls/import-eden/1","kinds":[{"ref":"t-bay@1","hash":"aa","name":"mars:rack_bay","form":"point"},
{"ref":"t-upright@1","hash":"bb","name":"mars:rack_upright","form":"point"},
{"ref":"t-beam@1","hash":"cc","name":"mars:rack_beam","form":"point"}],"things":[{"id":"e_bay","def":"t-bay@1",
"ref":"t-bay@1","parent":null,"pose":[0,0,0,0],"world":[0,0,0,0],"scale_ppm":1000000},{"id":"e_upright","def":"t-upright@1",
"ref":"t-upright@1","parent":null,"pose":[3000,0,0,0],"world":[3000,0,0,0],"scale_ppm":1000000}],"doors":[],"places":[],
"ground":{"tileM":2,"tiles":[{"tx":0,"tz":0,"heights":"AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA","classes":"AAECAw=="}]},
"bake":{"things":2},"byRef":{"t-bay@1":1,"t-upright@1":1}}"#;

/// A world made from a published template in `d`, as New world makes one (seed, publish-template, `worldd fork
/// --template`); not yet served. Its folder.
fn made_from_template(d: &Path) -> PathBuf {
    made_from(d, YARD)
}

/// [`made_from_template`], of the template with the facts `text`. Its creator is `ab…:1`, its lineage `cd…`.
fn made_from(d: &Path, text: &str) -> PathBuf {
    let facts = d.join("facts.json");
    std::fs::write(&facts, text).expect("facts");
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).expect("entries");
    for e in std::fs::read_dir(kinds.join("construction"))
        .expect("construction kinds")
        .flatten()
    {
        std::fs::copy(e.path(), entries.join(e.file_name())).expect("an entry");
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .expect("humanoid");
    let run = |args: &[&std::ffi::OsStr]| {
        let out = worldd().args(args).output().expect("worldd runs");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    let (support, out, dir) = (d.join("support"), d.join("out"), d.join("w"));
    run(&[
        "seed".as_ref(),
        "--facts".as_ref(),
        facts.as_ref(),
        "--entries".as_ref(),
        entries.as_ref(),
        "--souls".as_ref(),
        "0".as_ref(),
        "--at".as_ref(),
        "0,0".as_ref(),
        "--dir".as_ref(),
        support.as_ref(),
    ]);
    templates::publish_facts(
        &std::fs::read_to_string(&facts).expect("facts"),
        &out,
        "yard",
        Some(&support),
        Scope([0x5a; 16]),
        vec![7; 32],
        1_795_000_000_000_000,
    )
    .expect("the template is published");
    let template = out.join("yard");
    let through = format!("{}:1", "ab".repeat(16));
    let scope = "cd".repeat(16);
    run(&[
        "fork".as_ref(),
        "--from".as_ref(),
        template.join("ckpt").as_ref(),
        "--template".as_ref(),
        template.as_ref(),
        "--to".as_ref(),
        dir.as_ref(),
        "--through".as_ref(),
        through.as_ref(),
        "--scope".as_ref(),
        scope.as_ref(),
    ]);
    dir
}

/// 0.143.0's move (26 Nov): a world created through New world is a fork of a published template (seed, publish-template,
/// `worldd fork --template`), and a fork is served from its `boot` and its checkpoint, never from an import's part. The
/// deploy's scratch copy carried neither, so the new build exited at start (`<scratch>: No such file or directory`),
/// the rehearsal refused `rehearsal.no-start` and the release stopped there. Here such a world, served once, is
/// rehearsed as a release's deploy rehearses it (its last 200 records) and served again, as the deploy's restart
/// serves it.
#[test]
fn a_world_made_from_a_template_is_rehearsed_and_served_again_as_a_deploy_moves_it() {
    let d = scratch("fk");
    let dir = made_from_template(&d);
    let socket = d.join("s");
    // The created world as it is served: placed, started and stopped.
    let live = serve(&dir, &socket);
    live.line("listening");
    live.kill();
    let r = rehearsed(&dir, &d.join("r"), 200);
    assert!(r.served_kept && r.copied > 0, "{r:?}");
    // The deploy's restart after it: the live folder, untouched by the rehearsal, serves again.
    let deployed = serve(&dir, &socket);
    deployed.line("listening");
    drop(deployed);
    let _ = std::fs::remove_dir_all(&d);
}

/// #9726: `worldd schemas` names the format of each thing a world's folder keeps beside its records, for a rollback's
/// check, and each older one it still reads. 0.197 names none and reads the first of each. A build that raises one of
/// them fails here: from then on no world it wrote goes back to a build before it. Checkpoint 2 holds the ground's
/// terrain in blocks, which a build before it does not read; a world that holds none, as one made before it, still goes
/// back (`supervisor::deploy::as_kept`).
#[test]
fn i9726_a_build_names_the_formats_it_keeps_a_world_in() {
    use supervisor::deploy::{FIRST_KEPT, rollback_check, schemas_said};
    let said = worldd().arg("schemas").output().expect("worldd").stdout;
    let said = String::from_utf8(said).unwrap();
    let kept = |l: &&str| l.starts_with("kept-");
    assert_eq!(said.lines().filter(kept).count(), 2 * FIRST_KEPT.len() + 3);
    let this = schemas_said(&said);
    assert!(this.kept_writes.is_subset(&this.kept_reads), "{this:?}");
    assert!(
        FIRST_KEPT.iter().all(|f| this.kept_reads.contains(*f)),
        "{this:?}"
    );
    let writes: Vec<&str> = this.kept_writes.iter().map(String::as_str).collect();
    assert_eq!(
        writes,
        ["carry 1", "checkpoint 2", "cut 1", "log 1", "turned 1"]
    );
    // 0.197's answer: this build's without the lines it did not have.
    let before: Vec<&str> = said.lines().filter(|l| !kept(l)).collect();
    let old = schemas_said(&before.join("\n"));
    assert_eq!(rollback_check(&old, &this, false), Ok(()));
    let why = rollback_check(&old, &this, true).unwrap_err();
    assert!(
        why.starts_with("rollback.kept-unread") && why.contains("checkpoint 2"),
        "{why}"
    );
    assert_eq!(
        rollback_check(&this, &old, true),
        Ok(()),
        "and forward again"
    );
}

/// #9726: a world whose log was compacted is rehearsed as any other: its log is read from its cut, as its start reads
/// it. It was refused (`rehearsal.log-unread: log-corrupt`), which left the world on its old build. The rehearsal
/// changes nothing in the served folder, and the deploy's restart after it serves the world.
#[test]
fn i9726_a_world_whose_log_was_compacted_is_rehearsed_and_served_again() {
    let d = scratch("i9726");
    let (dir, body, root, ground) = seeded(&d);
    let socket = d.join("s");
    let w = serve_with(&dir, &socket, &["--compact-after".as_ref(), "1".as_ref()]);
    w.line("worldd: started at tick");
    let mut s = connect(&socket);
    walk_until_compacted(&w, &mut s, body, root, ground);
    for (seq, x) in [(100, -37), (101, -36)] {
        walk(&mut s, body, root.scope(), ground, seq, x, 33);
        assert_eq!(answer(&mut s).0, 1);
    }
    std::thread::sleep(Duration::from_millis(500));
    w.kill();
    let cut = sim::log::compact::read_cut(&dir.join("log")).unwrap();
    assert!(cut.expect("a cut file").at.record > 0);
    let before = files(&dir);
    // Its last 200 records, a few, and none: with none the copy is the whole world as it stands.
    for window in [200, 3, 0] {
        let r = rehearsed(&dir, &d.join("r"), window);
        println!("the last {window} records: {r:?}");
        assert!(r.served_kept && r.ended == r.fed, "{r:?}");
        assert!(files(&dir) == before, "the rehearsal changed the folder");
    }
    // A record cut short by a kill is no fault: the copy ends at the last whole one, and the world's log keeps it.
    let mut log = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("log"))
        .unwrap();
    log.write_all(b"half a record").unwrap();
    let before = files(&dir);
    let r = rehearsed(&dir, &d.join("r"), 0);
    assert!(r.served_kept && files(&dir) == before, "{r:?}");
    let deployed = serve(&dir, &socket);
    deployed.line("listening");
    drop(deployed);
    let _ = std::fs::remove_dir_all(&d);
}

/// The kinds of the things in the world at `dir` that its creator defined, sorted: from its newest checkpoint and every
/// record after it; and how many definitions that checkpoint itself holds.
fn of_its_creator(dir: &Path) -> (Vec<String>, usize) {
    let header = std::fs::read(dir.join("header")).expect("the header");
    let header = replica::effects::Header::read(&header).expect("reads");
    let r = sim::checkpoint::restore(&dir.join("checkpoints"))
        .expect("the checkpoints read")
        .expect("a checkpoint");
    let kinds = |t: &replica::tree::Tree| -> Vec<String> {
        let nodes = t.to_state().nodes;
        nodes.values().map(|n| n.kind.as_str().to_owned()).collect()
    };
    let definition = &replica::kinds::defined::kind().0;
    let kept = kinds(&r.tree).iter().filter(|k| *k == definition).count();
    let record = r.root.record;
    let mut now = replica::apply::Replica::restored(header, r.tree, r.root.version.sequence);
    for bytes in sim::log::look(&dir.join("log"))
        .expect("the log")
        .after(record)
    {
        if !sim::recorder::is_input(bytes) {
            now.apply(&Part::read(bytes).expect("a part"))
                .expect("the log applies");
        }
    }
    let mut own = kinds(now.tree());
    own.retain(|k| k.starts_with("maker:"));
    own.sort();
    (own, kept)
}

/// A creator's own kinds and a release: a world made from a template, whose creator defined two kinds and placed a thing
/// of one, is rehearsed as a deploy rehearses it, and asked on its copy as a rollback asks (the build it goes back to
/// says what it leaves out; one from before `worldd entries unread` is started on the copy). Both copy the folder, so
/// the start's check of a fork's support (`served-fork-support-mismatch`) finds in the copy what it finds in the world:
/// a definition is in the log and the checkpoint, never in the header or `boot`. The world then starts again with its
/// thing, and takes one of the second kind.
// A real process on the real clock: the wait for its checkpoint is real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a_fork_with_kinds_its_creator_defined_is_rehearsed_and_goes_back() {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref, Spot};
    use replica::kinds::defined;
    use replica::pose::{Quat, Support, Vec3};
    use std::os::unix::fs::PermissionsExt as _;
    let d = scratch("ownkinds");
    // The yard on a tile of 40 m, all level and of one class, so that there is room beside the rack.
    let text = [
        ("\"tileM\":2", "\"tileM\":40".to_owned()),
        (
            "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA",
            "A".repeat(48),
        ),
        ("AAECAw==", "AAAAAA==".to_owned()),
    ]
    .iter()
    .fold(YARD.to_owned(), |t, (was, is)| {
        assert!(t.contains(was), "{was}");
        t.replace(was, is)
    });
    let ground = import_eden::load(&text).expect("loads").nodes["ground"];
    let dir = made_from(&d, &text);
    let made = sim::checkpoint::restore(&dir.join("checkpoints"))
        .expect("the fork's checkpoint reads")
        .expect("a checkpoint")
        .tree;
    let root = made.node(made.root()).expect("the root").id();
    let record = |name: &str| {
        format!(
            r#"{{"format":"souls-entry/1","kind":"maker:{name}","owner":"thing","geometry":{{"bounds_mm":[600,450,600]}},"text":{{"name":"{name}"}}}}"#
        )
    };
    let [lantern, stool] = ["lantern", "stool"].map(record);
    let full = |r: &str| {
        defined::read(r.as_bytes(), &|_| false)
            .expect("a record")
            .full
    };
    let define = |name: u64, record: &str| Op::Place {
        name,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: replica::world_model::Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
    };
    let place = |record: &str, x: i64| Op::Place {
        name: 1,
        kind: Name::new(&full(record)).unwrap(),
        parent: Ref::Node(ground),
        at: Spot {
            slot: None,
            position: Vec3::new(x * 1_000_000, 0, 10_000_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        },
        audience: replica::world_model::Audience::Everyone,
        fields: BTreeMap::new(),
    };
    // The creator's edit, planned against the newest version an answer gave.
    let (mut sequence, mut planned) = (0u64, 0u64);
    let mut edit = |s: &mut UnixStream, ops: &[Op]| {
        loop {
            sequence += 1;
            let lineage = Scope([0xcd; 16]);
            let intent = Intent {
                actor: Actor::Creator(Id::new(Scope([0xab; 16]), 1).unwrap()),
                verb: Name::new(VERB).unwrap(),
                target: None,
                parameters: parameters(ops),
                sequence,
                basis: Version {
                    lineage,
                    zone: Id::new(lineage, 0).unwrap(),
                    epoch: 1,
                    sequence: planned,
                }
                .to_value(),
                expiry: i64::MAX,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            };
            let bytes = encode(&intent.to_value()).unwrap();
            s.write_all(&(bytes.len() as u32).to_be_bytes()).unwrap();
            s.write_all(&bytes).unwrap();
            let (kind, reason, at) = answer_at(s);
            planned = planned.max(at);
            if reason != "edit.stale" {
                assert_eq!((kind, reason.as_str()), (1, ""), "the creator's edit");
                return;
            }
        }
    };
    let socket = d.join("s");
    let live = serve(&dir, &socket);
    live.line("listening");
    let mut s = connect(&socket);
    edit(&mut s, &[define(1, &lantern), define(2, &stool)]);
    edit(&mut s, &[place(&lantern, 10)]);
    let one = vec![full(&lantern)];
    // A world writes a checkpoint every so many bytes of log: the next one holds both definitions, as in a world that
    // has run for a while.
    let end = Instant::now() + Duration::from_secs(30);
    while of_its_creator(&dir).1 < 2 {
        assert!(Instant::now() < end, "a checkpoint with both definitions");
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(s);
    live.kill();
    assert_eq!(of_its_creator(&dir), (one.clone(), 2));
    let before = files(&dir);
    // Both of its edits are fed, or none.
    for (window, edits) in [(200, 2), (0, 0)] {
        let copy = d.join("r");
        let r = rehearsed(&dir, &copy, window);
        println!("the last {window} records: {r:?}");
        assert!(r.served_kept && r.ended == r.fed, "{r:?}");
        assert!(r.fed >= edits, "{r:?}");
        assert_eq!(of_its_creator(&copy).0, one, "the copy's");
    }
    // The way back, by this build and by one that has no `entries unread` and is started on the copy.
    let build = Path::new(env!("CARGO_BIN_EXE_worldd"));
    let old = d.join("old");
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = entries ] && exit 2\nexec '{}' \"$@\"\n",
        build.display()
    );
    std::fs::write(&old, script).unwrap();
    std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o755)).unwrap();
    for to in [build, &old] {
        let within = Duration::from_secs(60);
        let left = supervisor::deploy::left_out(to, &dir, &d.join("b"), None, within);
        assert_eq!(left, Ok(BTreeMap::new()), "{}", to.display());
    }
    assert!(files(&dir) == before, "the world's folder is only read");
    // The control: the same folder with one of the creator's kinds pinned in its header is no support of its world, and
    // a start says so by name.
    let bad = d.join("bad");
    let copied = Command::new("cp").arg("-R").arg(&dir).arg(&bad).status();
    assert!(copied.expect("cp runs").success());
    let was = std::fs::read(bad.join("header")).unwrap();
    let mut header = replica::effects::Header::read(&was).expect("the header");
    header.kinds.push(Name::new(&full(&lantern)).unwrap());
    header.kinds.sort();
    // Encoded anew: `stored` is the bytes it was read from.
    let now = encode(&header.to_value()).unwrap();
    assert_ne!(now, was, "the header pins one kind more");
    std::fs::write(bad.join("header"), now).unwrap();
    let refused = "worldd serve: served-fork-support-mismatch: ";
    println!("{}", serve(&bad, &d.join("bs")).line(refused));
    let again = serve(&dir, &socket);
    again.line("listening");
    edit(&mut connect(&socket), &[place(&stool, 14)]);
    again.kill();
    assert_eq!(of_its_creator(&dir).0, [full(&lantern), full(&stool)]);
    let _ = std::fs::remove_dir_all(&d);
}

/// #9758: a fork made by a build that read one of its kinds otherwise keeps that kind's line in its `world.kinds`
/// (#7715), and starts only with it. A deploy's rehearsal copies the file: left out, the copy was refused
/// (`served-fork-support-mismatch`) though the world itself starts, and the world kept its old build.
#[test]
fn i9758_a_fork_that_keeps_an_older_reading_of_a_kind_is_rehearsed_with_it() {
    let d = scratch("k9758");
    let dir = made_from_template(&d);
    // The kind no thing in the world has, as another build read it: the fork's line, its header's pin, its `boot`, and
    // its log, whose records name the header.
    let text = std::fs::read_to_string(dir.join("world.kinds")).expect("the fork's kinds");
    let one = |l: &str| {
        let kinds = replica::world_model::parse_kinds(l).ok()?;
        kinds.into_iter().next()
    };
    let line = text
        .lines()
        .find(|l| l.contains("rack_beam") && l.contains("19: \"cc\""))
        .unwrap_or_else(|| panic!("no line of the beam: {text}"));
    let pin = one(line).expect("the line reads").0;
    let old = line.replace("19: \"cc\"", "19: \"older\"");
    let old_pin = one(&old).expect("the older line reads").0;
    assert_ne!(old_pin, pin);
    println!("{pin} kept as {old_pin}");
    std::fs::write(dir.join("world.kinds"), text.replace(line, &old)).unwrap();
    let stored_before = std::fs::read(dir.join("header")).expect("the header");
    let Value::Map(mut header) = decode(&stored_before).expect("reads").value else {
        panic!("a header is a map")
    };
    let Some(Value::Array(pins)) = header.get_mut(&6) else {
        panic!("a header pins its kinds")
    };
    let was = Value::Text(Name::new(&pin).unwrap());
    let at = pins.iter().position(|p| *p == was).expect("a pinned kind");
    pins[at] = Value::Text(Name::new(&old_pin).unwrap());
    let stored = encode(&Value::Map(header)).unwrap();
    let was = replica::effects::Header::read(&stored_before).expect("the header");
    let header = replica::effects::Header::read(&stored).expect("a header");
    std::fs::write(dir.join("header"), header.stored()).unwrap();
    let log = dir.join("log");
    let found = sim::log::look(&log).expect("the fork's log");
    std::fs::remove_file(&log).unwrap();
    let store = sim::log::FileStore::open(&log).unwrap();
    let (mut again, _) = sim::log::Log::open(store, found.header.expect("a header").epoch).unwrap();
    let hash = |h: &replica::effects::Header| Value::Bytes(h.hash().to_bytes());
    for r in &found.records {
        let Value::Map(mut part) = decode(r).expect("a record").value else {
            panic!("a record is a map")
        };
        assert_eq!(part.insert(1, hash(&header)), Some(hash(&was)), "a part");
        again.append(encode(&Value::Map(part)).unwrap()).unwrap();
    }
    again.wait_durable(found.records.len() as u64).unwrap();
    drop(again.close());
    let boot = std::fs::read(dir.join("boot")).expect("the fork's boot");
    let named = worldd::boot::boot_files(&boot).expect("boot reads");
    let boot = worldd::boot::boot_of(&dir, &header.kinds, &named).expect("boot of the folder");
    std::fs::write(dir.join("boot"), boot).unwrap();
    // The world itself starts on this build.
    let socket = d.join("s");
    let live = serve(&dir, &socket);
    live.line("kinds: 1 pinned revisions the fork keeps");
    live.line("listening");
    live.kill();
    let r = rehearsed(&dir, &d.join("r"), 200);
    assert!(r.served_kept, "{r:?}");
    // #10234: a release's new kind is offered to it too: what it keeps for that pin defines it, as at its start.
    let release = d.join("release");
    std::fs::create_dir_all(&release).unwrap();
    let new = r#"{"format": "souls-entry/1", "kind": "eden:trial_box", "owner": "thing",
        "geometry": {"bounds_mm": [300, 300, 300]}}"#;
    std::fs::write(release.join("trial_box.json"), new).unwrap();
    let mut plan = worldd();
    plan.args(["entries", "plan", "--dir"]).arg(&dir);
    let out = plan.arg("--kinds").arg(&release).output();
    let out = out.expect("the plan");
    let said = String::from_utf8_lossy(&out.stdout);
    println!("{said}");
    assert!(out.status.success(), "{said}");
    assert!(
        said.contains(": add eden:trial_box ") && !said.contains("refused: "),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// #5983: a served world reads whether a load can be carried from its folder's entries, at its first start and after a
/// restart from a checkpoint (`serve`'s start sets the entries' map beside the tree, `answers::start` keeps it across
/// the checkpoint's restore). A low, wide load (1.2 m by 2.4 m, 100 mm high, with a grip) is never a top: a Soul sent
/// onto its middle stands at the ground there. The control: the same world with no entry for the load, where the
/// Soul stands on its top, 100 mm up.
#[test]
#[allow(clippy::disallowed_methods)]
fn i5983_a_carried_load_is_no_top_at_start_or_after_a_checkpoint_restart() {
    const LOAD: &str = r#"{"format": "souls-entry/1", "kind": "eden:load", "owner": "thing",
        "points": {"grip": {"role": "grip", "at_mm": [0, 100, 0]}}}"#;
    for (with_entry, y_mm) in [(true, 0), (false, 100)] {
        // Each arm is a new world whose Soul has the same id and sequences: its acts' progress answers are its own.
        PROGRESSED.with(|p| p.borrow_mut().clear());
        let d = scratch(&format!("c5983-{}", u8::from(with_entry)));
        let mut facts = json::parse(&testworld::generate(1, 0).expect("the test world").text)
            .expect("the test world's facts");
        let json::Value::Obj(top) = &mut facts else {
            panic!("facts")
        };
        let load = json::parse(
            r#"{"id": "e_load5983", "def": "core-load@1", "ref": "core-load@1", "parent": null,
                "pose": [-37000, 0, 30000, 0], "world": [-37000, 0, 30000, 0], "scale_ppm": 1000000,
                "name": "test-load", "solids": [[0, 0, 600, 1200, 0, 0, 100, 1, 0]]}"#,
        )
        .unwrap();
        let kind = json::parse(
            r#"{"ref": "core-load@1", "hash": "cd", "name": "core:load", "form": "point"}"#,
        )
        .unwrap();
        for (k, v) in top.iter_mut() {
            match (k.as_str(), v) {
                ("things", json::Value::Arr(a)) => a.push(load.clone()),
                ("kinds", json::Value::Arr(a)) => a.push(kind.clone()),
                ("byRef", json::Value::Obj(o)) => {
                    o.push(("core-load@1".into(), json::Value::Int(1)))
                }
                _ => {}
            }
        }
        // One flat 64 m tile of terrain under the Soul and the load: a low box is a top only on terrain
        // (`sim::ground::scene::box_tops`), and the test world has none.
        let flat = json::parse(&format!(
            r#"{{"tileM": 64, "tiles": [{{"tx": -1, "tz": 0, "heights": "{}", "classes": "AAAAAA=="}}]}}"#,
            "A".repeat(48)
        ))
        .unwrap();
        top.retain(|(k, _)| k != "ground");
        top.push(("ground".into(), flat));
        let path = d.join("facts.json");
        std::fs::write(&path, facts.to_json()).expect("facts");
        let im = import_eden::load(&std::fs::read_to_string(&path).unwrap()).expect("loads");
        let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
        let entries = d.join("entries");
        std::fs::create_dir_all(&entries).unwrap();
        let doors =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/doors/door.json");
        std::fs::copy(doors, entries.join("door.json")).expect("the door's entry");
        if with_entry {
            std::fs::write(entries.join("load.json"), LOAD).unwrap();
        }
        let dir = d.join("w");
        let out = worldd()
            .args(["seed", "--facts"])
            .arg(&path)
            .arg("--dir")
            .arg(&dir)
            .arg("--entries")
            .arg(&entries)
            .args(["--souls", "1", "--at", "-40,30"])
            .output()
            .expect("seed runs");
        assert!(
            out.status.success(),
            "seed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let meta = json::parse(&std::fs::read_to_string(dir.join("world.json")).unwrap()).unwrap();
        let scope: [u8; 16] = from_hex(meta.get("souls_scope").and_then(json::Value::str).unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let soul = Id::new(Scope(scope), 1).unwrap();
        let socket = d.join("s");
        // Where the Soul stands once its walk onto the load's middle has ended, mm up.
        let onto = |s: &mut UnixStream, sequence: u64| {
            walk(s, soul, root.scope(), ground, sequence, -37, 30);
            let (kind, why) = answer(s);
            assert_eq!(
                (kind, why.as_str()),
                (1, ""),
                "the walk onto the load ends in a receipt"
            );
            // The sync's records name the Soul's body node, born by its first intent, not the Soul.
            let body = body_in_log(&dir, soul);
            // Where the running world holds it once it stands still on the load, by a whole sync over its socket.
            let end = Instant::now() + Duration::from_secs(30);
            loop {
                let at = live(&socket, &[body]).get(&body).copied();
                if let Some((p, false)) = at
                    && (p.x + 37_000_000).abs() < 300_000
                {
                    break p.y / 1000;
                }
                assert!(Instant::now() < end, "not at rest on the load: {at:?}");
                std::thread::sleep(Duration::from_millis(200));
            }
        };
        let w = serve(&dir, &socket);
        w.line("worldd: started at tick");
        let mut s = connect(&socket);
        let first = onto(&mut s, 1);
        walk(&mut s, soul, root.scope(), ground, 2, -40, 30);
        assert_eq!(answer(&mut s).0, 1, "the walk off it");
        std::thread::sleep(Duration::from_millis(1500));
        w.kill();
        let w = serve(&dir, &socket);
        let restart = w.line("restart: ");
        w.line("worldd: started at tick");
        let mut s = connect(&socket);
        let again = onto(&mut s, 3);
        println!(
            "entry given {with_entry}: on the load's middle at {first} mm, after the restart ({restart}) at {again} mm"
        );
        assert!(
            restart.starts_with("restart: checkpoint Some("),
            "{restart}"
        );
        assert!(
            (first - y_mm).abs() <= 10,
            "at the first start: {first} mm, not {y_mm}"
        );
        assert!(
            (again - y_mm).abs() <= 10,
            "after the restart: {again} mm, not {y_mm}"
        );
        w.kill();
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The body born for `soul`, as `born_body` reads it but from the log's file while the world runs (no writer lock),
/// within 20 s.
#[allow(clippy::disallowed_methods)] // a test's wall-clock deadline
fn body_in_log(dir: &Path, soul: Id) -> Id {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let found = sim::log::recover(&std::fs::read(dir.join("log")).expect("the log"))
            .expect("recovers")
            .records
            .iter()
            .filter(|r| !sim::recorder::is_input(r))
            .flat_map(|r| Part::read(r).expect("a part").effects)
            .filter_map(|e| match e.body {
                Body::Changes(c) => Some(c),
                _ => None,
            })
            .flatten()
            .find_map(|c| match c.change {
                Change::Link {
                    ty, ends: [b, s], ..
                } if ty.as_str() == "souls:body-of" && s == soul => Some(b),
                _ => None,
            });
        if let Some(b) = found {
            return b;
        }
        assert!(Instant::now() < end, "no body born for the Soul in the log");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Each of `bodies` as the running world holds it, by a whole sync over its socket (#5612's reader): where it is, and
/// whether it moves.
fn live(socket: &Path, bodies: &[Id]) -> BTreeMap<Id, (replica::pose::Vec3, bool)> {
    use replica::sync::{self, Copy, wire};
    let mut s = UnixStream::connect(socket).expect("the world's socket");
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let mut ask = |m: BTreeMap<u64, Value>| -> BTreeMap<u64, Value> {
        let bytes = encode(&Value::Map(m)).unwrap();
        s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        s.write_all(&bytes).unwrap();
        loop {
            let mut len = [0u8; 4];
            s.read_exact(&mut len).unwrap();
            let mut out = vec![0u8; u32::from_be_bytes(len) as usize];
            s.read_exact(&mut out).unwrap();
            if let Value::Map(m) = decode(&out).unwrap().value
                && m.contains_key(&wire::ASK)
            {
                return m;
            }
        }
    };
    let a = ask(BTreeMap::from([
        (wire::ASK, Value::Uint(1)),
        (wire::IDS, Value::Array(vec![])),
    ]));
    let (ids, hashes) = sync::read_hashes(&a).expect("hashes");
    let mut copy = Copy::default();
    let mut d = copy.compare(&ids, hashes);
    loop {
        let asked = copy.ask(&mut d, wire::RECORDS_MOST);
        if asked.is_empty() {
            copy.finish(d).expect("the sync finishes");
            break;
        }
        let hs = asked.iter().cloned().map(Value::Bytes).collect();
        let a = ask(BTreeMap::from([
            (wire::ASK, Value::Uint(2)),
            (wire::RECORDS, Value::Array(hs)),
        ]));
        copy.take(&mut d, &asked, sync::read_records(&a).expect("records"))
            .expect("taken");
    }
    let mut out = BTreeMap::new();
    for h in copy.reach().expect("reached") {
        let Some(Value::Map(m)) = copy
            .record(&h)
            .and_then(|b| decode(b).ok())
            .map(|d| d.value)
        else {
            continue;
        };
        let Some(id) = m
            .get(&1)
            .and_then(|v| replica::effects::read_id(v).ok())
            .filter(|i| bodies.contains(i))
        else {
            continue;
        };
        if let Some(p) = m
            .get(&7)
            .and_then(|v| replica::pose::Pose::from_value(v).ok())
        {
            out.insert(id, (p.position, false));
        }
        if let Some(h) = m
            .get(&8)
            .and_then(|v| replica::pose::HandOff::from_value(v).ok())
        {
            out.insert(id, (h.pose.position, h.linear != replica::pose::Vec3::ZERO));
        }
    }
    out
}
