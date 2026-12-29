//! Engine v2 O20b (#3523): directoryd runs O20's shipper for its own stores. With a folder standing in for the offsite
//! bucket it ships the account store (its copy handed over by the program, which holds the file exclusively), pairing
//! and the gateway's tokens file, and the copies read back: a person signed in before the copy signs in again as the
//! same account from the restored file (A2). With no bucket set it starts as before and says so once (A3).
//!
//! A store whose shipping failed is tried again until it goes through, and holds no other store up (#9580): the program
//! with a bucket that cannot be read for one store, and the shipper alone over a store that refuses by key. A program that
//! may no longer write (a world whose claim another took) writes nothing, and never over the other's copy.
//!
//! How the directory's copies stand is in a file on its machine (#9853): off, behind, current, and a second directory on
//! the same bucket. A shipper that nobody else should share a bucket with tells each copy that is not its own.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use directoryd::accounts::start::TEST_ISSUER;
use directoryd::accounts::store::Store as Accounts;
use directoryd::backup::{
    Key, Pass, RETRY_MAX_S, SAID_AGAIN_S, Said, Shipper, Since, Standing, Supports, URL_ENV,
    unpack, world_stores,
};
use directoryd::backup_standing;
use directoryd::directory::folder::Folder;
use directoryd::directory::store::{Memory, Object, R, Store, When, refuse};

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("backup-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch dir");
    d
}

/// directoryd on loopback with the test sign-in, its stores in `dir/directory/`; `env` set for it. Its address.
fn start(dir: &Path, env: &[(&str, &Path)]) -> (Child, String) {
    let d = dir.join("directory");
    std::fs::create_dir_all(&d).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_directoryd"));
    c.args([
        "--listen",
        "127.0.0.1:0",
        "--public-url",
        "http://127.0.0.1:8080",
        "--test-sign-in",
    ])
    .arg("--store")
    .arg(d.join("accounts.sqlite"))
    .arg("--pairing")
    .arg(d.join("pairing.sqlite"))
    .arg("--gateway-tokens")
    .arg(d.join("gateway-tokens"))
    .env_remove(URL_ENV)
    .env_remove("SOULS_BACKUP_KEY_FILE")
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let mut child = c.spawn().expect("starts");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line
        .trim()
        .strip_prefix("listening on ")
        .expect("listening")
        .to_owned();
    (child, addr)
}

fn stop(mut child: Child) -> String {
    child.kill().unwrap();
    child.wait().unwrap();
    let mut log = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut log)
        .unwrap();
    log
}

fn sign_in(addr: &str, name: &str) -> serde_json::Value {
    let body = format!(r#"{{"name":"{name}"}}"#);
    let mut s = TcpStream::connect(addr).expect("connects");
    write!(
        s,
        "POST /v1/account/test-sign-in HTTP/1.1\r\nhost: {addr}\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    assert_eq!(&out[9..12], "200", "{out}");
    serde_json::from_str(out.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

/// How the copies of the directory in `dir` stand by its own file, once `is` holds for them, within 30 s.
// A real process on the real clock.
#[allow(clippy::disallowed_methods)]
fn stand(dir: &Path, is: impl Fn(&serde_json::Value) -> bool) -> serde_json::Value {
    let file = dir.join("directory").join(backup_standing::FILE);
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut said: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let backup = said["backup"].take();
        if is(&backup) {
            println!("it stands: {text}");
            return backup;
        }
        assert!(Instant::now() < end, "it stands: {text}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn a3_no_bucket_starts_as_before_and_says_so_once() {
    let dir = scratch("a3");
    let (child, addr) = start(&dir, &[]);
    let a = sign_in(&addr, "Ada");
    assert_eq!(
        stand(&dir, |b| !b.is_null()),
        serde_json::json!({"state": "off"})
    );
    let log = stop(child);
    println!("A3: directoryd's log:\n{log}");
    assert!(
        a["account"].as_str().unwrap().starts_with("acct_"),
        "it signs in as before"
    );
    assert_eq!(log.matches("backup: no bucket").count(), 1, "{log}");
    assert!(!log.contains("backup: not shipped"), "{log}");
}

// A real process on the real clock: the wait for its copy is real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a2_directoryd_ships_its_stores_and_the_copies_read_back() {
    let dir = scratch("a2");
    let bucket = dir.join("bucket");
    let pass = dir.join("recovery.key");
    std::fs::write(&pass, "a recovery passphrase for the test\n").unwrap();
    let url = PathBuf::from(format!("folder:{}", bucket.display()));
    let (child, addr) = start(
        &dir,
        &[
            (URL_ENV, &url),
            ("SOULS_BACKUP_KEY_FILE", &pass),
            ("SOULS_BACKUP_SHIP_S", Path::new("1")),
        ],
    );
    let ada = sign_in(&addr, "Ada");
    let account = ada["account"].as_str().unwrap().to_owned();
    // The copy taken after Ada's sign-in: the newest copy of the account store names her.
    // Wait for pairing too before stopping the shipper: accounts can finish before that next store.
    let folder = Folder::new(bucket.clone());
    let key = Key::from_passphrase(b"a recovery passphrase for the test").unwrap();
    let restored = dir.join("restored.sqlite");
    let end = Instant::now() + Duration::from_secs(30);
    let found = loop {
        if let Some(o) = folder.get("store/accounts").unwrap() {
            let files = unpack(&key.open("store/accounts", &o.bytes).unwrap()).unwrap();
            let _ = std::fs::remove_file(&restored);
            std::fs::write(&restored, &files[0].1).unwrap();
            let s = Accounts::open(&restored).expect("the copy opens");
            let a = s.sign_in(TEST_ISSUER, "Ada", 0).expect("signs in");
            if a.account == account && folder.get("store/pairing").unwrap().is_some() {
                break true;
            }
        }
        if Instant::now() > end {
            break false;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let log = stop(child);
    println!(
        "A2: directoryd's log:\n{log}\nA2: keys {:?}",
        folder.keys("store/")
    );
    assert!(found, "Ada signs in as {account} from the restored copy");
    assert_eq!(log.matches("backup: shipping").count(), 1, "{log}");
    assert!(!log.contains("backup: not shipped"), "{log}");
    // The gateway's tokens file is written at the first pairing, so it has nothing to ship yet.
    for k in ["store/accounts", "store/pairing"] {
        assert!(folder.keys(k).contains(&k.to_owned()), "{k} shipped");
    }
}

// A real process on the real clock: the waits for its copies are real time.
#[allow(clippy::disallowed_methods)]
#[test]
fn a_store_that_could_not_ship_ships_once_the_bucket_answers() {
    let dir = scratch("again");
    let bucket = dir.join("bucket");
    std::fs::create_dir_all(bucket.join("store")).unwrap();
    // Every read of the account store's copy fails (a link to itself) until the link goes; nothing else does.
    let copy = bucket.join("store/accounts");
    std::os::unix::fs::symlink("accounts", &copy).unwrap();
    let pass = dir.join("recovery.key");
    std::fs::write(&pass, "a recovery passphrase for the test\n").unwrap();
    let url = PathBuf::from(format!("folder:{}", bucket.display()));
    let (child, _) = start(
        &dir,
        &[
            (URL_ENV, &url),
            ("SOULS_BACKUP_KEY_FILE", &pass),
            ("SOULS_BACKUP_SHIP_S", Path::new("1")),
        ],
    );
    let folder = Folder::new(bucket.clone());
    let there = |key: &str, s: u64| {
        let end = Instant::now() + Duration::from_secs(s);
        while !matches!(folder.get(key), Ok(Some(_))) {
            if Instant::now() > end {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        true
    };
    let other = there("store/pairing", 20);
    let refused = folder.get("store/accounts").is_err();
    let behind = stand(&dir, |b| b["state"] == "behind");
    assert_eq!(behind["stores_behind"], 1, "{behind}");
    // Its own copy of the account store was never found in its place, so whose copies lie there is not known.
    assert_eq!(behind["other_writer"], serde_json::Value::Null, "{behind}");
    std::fs::remove_file(&copy).unwrap();
    let current = stand(&dir, |b| b["state"] == "current");
    assert_eq!(current["behind_s"], serde_json::Value::Null, "{current}");
    // Nobody signs in: the account store stays as it was when it failed.
    let shipped = there("store/accounts", 20);
    std::thread::sleep(Duration::from_millis(1_500));
    let log = stop(child);
    println!("the program's log:\n{log}");
    assert!(other, "the store after it ships");
    assert!(refused, "the account store's copy could not be read");
    assert!(
        shipped,
        "the account store ships once the bucket answers, unchanged as it is"
    );
    assert_eq!(log.matches("backup: not shipped").count(), 1, "{log}");
    assert_eq!(log.matches("backup: shipping again").count(), 1, "{log}");
}

// #9853: a second directory, an old copy started somewhere, writes to the same bucket.
#[test]
fn a_second_directory_on_the_same_bucket_is_told_by_both() {
    let dir = scratch("two");
    let bucket = dir.join("bucket");
    let pass = dir.join("recovery.key");
    std::fs::write(&pass, "a recovery passphrase for the test\n").unwrap();
    let url = PathBuf::from(format!("folder:{}", bucket.display()));
    let env: [(&str, &Path); 3] = [
        (URL_ENV, &url),
        ("SOULS_BACKUP_KEY_FILE", &pass),
        ("SOULS_BACKUP_SHIP_S", Path::new("1")),
    ];
    let (first, second) = (dir.join("first"), dir.join("second"));
    let (one, addr) = start(&first, &env);
    sign_in(&addr, "Ada");
    // Alone, its copies are its own, whatever it writes after them.
    let ships = |b: &serde_json::Value| b["state"] == "current";
    stand(&first, |b| b["other_writer"] == false);
    sign_in(&addr, "Bea");
    std::thread::sleep(2 * backup_standing::EVERY);
    assert_eq!(stand(&first, ships)["other_writer"], false);
    let (two, addr) = start(&second, &env);
    let told = stand(&first, |b| b["other_writer"] == true);
    assert_eq!(told["state"], "current", "it still ships: {told}");
    // The first writes again when somebody signs in there, and then the second sees it too.
    sign_in(&addr, "Cy");
    let _ = stand(&second, ships);
    let (three, addr) = {
        let log = stop(one);
        assert!(log.contains("the copy in the bucket is not the one put here last"));
        start(&first, &env)
    };
    sign_in(&addr, "Dee");
    stand(&second, |b| b["other_writer"] == true);
    stop(two);
    let text = std::fs::read_to_string(first.join("directory/backup.json")).unwrap();
    for word in ["accounts", "pairing", "store", "Ada", "acct_"] {
        let named = text.replace("stores_behind", "").contains(word);
        assert!(!named, "{word} is not for the watcher: {text}");
    }
    stop(three);
}

/// What another program does to the bucket in between.
type Once = Box<dyn FnOnce(&Memory)>;

/// A store that refuses every write of `key` while `left` is not 0, counting it down. Such a write may have arrived all
/// the same (`lands`), and take its time (`takes`, added to the test's clock). `puts` names every write asked, in order.
struct Refuses {
    inner: Memory,
    key: String,
    left: Mutex<(u64, u64)>,
    lands: bool,
    takes: u64,
    clock: Rc<Cell<u64>>,
    puts: RefCell<Vec<String>>,
    /// Done once, as the shipper asks for a write of `key` and before it is judged, or (`at_read`) as it asks to read it.
    meanwhile: RefCell<Option<Once>>,
    at_read: bool,
}

impl Refuses {
    fn new(key: &str, times: u64) -> Refuses {
        Refuses {
            inner: Memory::default(),
            key: key.to_owned(),
            left: Mutex::new((times, 0)),
            lands: false,
            takes: 0,
            clock: Rc::default(),
            puts: RefCell::default(),
            meanwhile: RefCell::default(),
            at_read: false,
        }
    }

    /// How many writes of the key were asked.
    fn asked(&self) -> u64 {
        self.left.lock().unwrap().1
    }
}

impl Store for Refuses {
    fn get(&self, key: &str) -> R<Option<Object>> {
        if key == self.key
            && self.at_read
            && let Some(f) = self.meanwhile.take()
        {
            f(&self.inner);
        }
        self.inner.get(key)
    }

    fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
        let name = key.rsplit('/').next().unwrap_or_default();
        self.puts.borrow_mut().push(name.to_owned());
        if key == self.key {
            if let Some(f) = self.meanwhile.take() {
                f(&self.inner);
            }
            let mut left = self.left.lock().unwrap();
            left.1 += 1;
            if left.0 > 0 {
                left.0 -= 1;
                self.clock.set(self.clock.get() + self.takes);
                if self.lands {
                    self.inner.put(key, bytes, when)?;
                }
                return refuse("store-unreachable", "a planted refusal");
            }
        }
        self.inner.put(key, bytes, when)
    }

    fn list(&self, prefix: &str) -> R<Vec<String>> {
        self.inner.list(prefix)
    }

    fn delete(&self, key: &str) -> R<()> {
        self.inner.delete(key)
    }
}

const PASSPHRASE: &[u8] = b"a recovery passphrase for the test";

/// The shipper of a placed world whose files never change, over a store that refuses `name` the first `times` times.
fn world_shipper(dir: &Path, name: &str, times: u64) -> Shipper<Refuses> {
    let world = dir.join("w1");
    std::fs::create_dir_all(world.join("entries")).unwrap();
    for (f, text) in [
        ("facts.json", r#"{"world":"placed"}"#),
        ("world.json", r#"{"name":"w1"}"#),
        ("tokens", "a token's hash\n"),
        ("boot", "a boot"),
        ("entries/bench.json", r#"{"kind":"eden:bench"}"#),
    ] {
        std::fs::write(world.join(f), text).unwrap();
    }
    let mut shipper = Shipper::new(
        Refuses::new(&format!("store/worlds/w1/{name}"), times),
        Key::from_passphrase(PASSPHRASE).unwrap(),
        world,
        world_stores("w1").unwrap(),
        dir.join("staging"),
    );
    shipper.strip = "worlds/w1/".into();
    shipper
}

/// What the bucket holds under `name`, opened.
fn held(shipper: &Shipper<Refuses>, name: &str) -> Option<Vec<(String, Vec<u8>)>> {
    let key = format!("store/worlds/w1/{name}");
    let o = shipper.bucket.get(&key).unwrap()?;
    let k = Key::from_passphrase(PASSPHRASE).unwrap();
    Some(unpack(&k.open(&key, &o.bytes).unwrap()).unwrap())
}

fn shipped(pass: &Pass) -> Vec<&str> {
    pass.shipped.iter().map(|s| s.name.as_str()).collect()
}

/// A second in microseconds.
const S: u64 = 1_000_000;

#[test]
fn a_file_that_never_changes_ships_after_one_refusal() {
    let dir = scratch("once");
    let mut shipper = world_shipper(&dir, "facts", 1);
    let mut said = Said::default();
    let first = shipper.due(&|| S);
    assert_eq!(
        first
            .failed
            .iter()
            .map(|f| f.0.as_str())
            .collect::<Vec<_>>(),
        ["facts"]
    );
    assert_eq!(held(&shipper, "facts"), None, "the bucket does not have it");
    let lines = said.lines(&first);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("backup: not shipped, ")
            && lines[0].contains(": facts (0 s behind): store-"),
        "{lines:?}"
    );
    // Before its next try nothing is shipped, and nothing says so.
    let between = shipper.due(&|| S + S / 2);
    assert!(between.failed.is_empty() && shipped(&between).is_empty());
    assert_eq!(said.lines(&between), Vec::<String>::new());
    let again = shipper.due(&|| 2 * S);
    assert_eq!(shipped(&again), ["facts"]);
    assert_eq!(
        said.lines(&again),
        ["backup: shipping again: facts (1 s behind)"]
    );
    assert_eq!(
        held(&shipper, "facts").unwrap()[0].1,
        br#"{"world":"placed"}"#,
        "the bucket has the file"
    );
    // Shipped, it is written once: the file has not changed.
    for s in 3..1_000 {
        assert!(!shipped(&shipper.due(&|| s * S)).contains(&"facts"));
    }
    assert_eq!(shipper.bucket.asked(), 2, "one refused, one taken");
}

#[test]
fn a_store_that_always_fails_holds_no_other_up_and_is_asked_less_and_less() {
    let dir = scratch("always");
    let mut shipper = world_shipper(&dir, "world-tokens", u64::MAX);
    let mut said = Said::default();
    let first = shipper.due(&|| S);
    let names = shipped(&first);
    for n in ["facts", "world-json", "support"] {
        assert!(names.contains(&n), "{n} ships in the same pass: {names:?}");
    }
    assert_eq!(
        held(&shipper, "support").unwrap().len(),
        2,
        "boot, an entry"
    );
    assert_eq!(said.lines(&first).len(), 1);
    // An hour of passes, one a second: when the failing store was tried, and when that was said.
    let (mut tried, mut told) = (vec![1], Vec::new());
    for s in 2..3_600 {
        let pass = shipper.due(&|| s * S);
        for line in said.lines(&pass) {
            let behind = format!(": world-tokens ({} s behind): ", s - 1);
            assert!(line.contains(&behind), "{line}");
            told.push(s);
        }
        if !pass.failed.is_empty() {
            tried.push(s);
        }
    }
    assert_eq!(tried[..8], [1, 2, 4, 8, 16, 32, 64, 124]);
    let gaps: Vec<u64> = tried.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps[6..].iter().all(|g| *g == RETRY_MAX_S), "{gaps:?}");
    assert_eq!(shipper.bucket.asked(), tried.len() as u64);
    assert_eq!(
        told.len(),
        5,
        "said again about every {SAID_AGAIN_S} s: {told:?}"
    );
    // The bucket answers again: the store arrives within the longest wait, and that is said.
    shipper.bucket.left.lock().unwrap().0 = 0;
    let back = (3_600..3_600 + RETRY_MAX_S).find_map(|s| {
        let pass = shipper.due(&|| s * S);
        (shipped(&pass) == ["world-tokens"]).then(|| said.lines(&pass))
    });
    let back = back.expect("it ships within the longest wait");
    assert_eq!(back.len(), 1, "{back:?}");
    assert!(
        back[0].starts_with("backup: shipping again: world-tokens (3"),
        "{back:?}"
    );
    assert_eq!(
        held(&shipper, "world-tokens").unwrap()[0].1,
        b"a token's hash\n"
    );
}

#[test]
fn a_write_that_failed_here_and_arrived_is_written_over_when_the_file_goes_back() {
    let dir = scratch("arrived");
    let mut shipper = world_shipper(&dir, "facts", 0);
    shipper.bucket.lands = true;
    assert!(shipped(&shipper.due(&|| S)).contains(&"facts"));
    let file = dir.join("w1/facts.json");
    let first = std::fs::read(&file).unwrap();
    // The file changes; the bucket takes the new copy and its answer is lost.
    std::fs::write(&file, "another").unwrap();
    shipper.bucket.left.lock().unwrap().0 = 1;
    let mut said = Said::default();
    let lost = shipper.due(&|| 300 * S);
    assert_eq!(lost.failed.len(), 1);
    said.lines(&lost);
    assert_eq!(held(&shipper, "facts").unwrap()[0].1, b"another");
    // It goes back to what was shipped before: the bucket gets that again, and it is said.
    std::fs::write(&file, &first).unwrap();
    let back = shipper.due(&|| 301 * S);
    assert_eq!(held(&shipper, "facts").unwrap()[0].1, first);
    assert_eq!(
        said.lines(&back),
        ["backup: shipping again: facts (1 s behind)"]
    );
}

#[test]
fn a_large_store_that_fails_slowly_pauses_and_lets_the_others_go_first() {
    let dir = scratch("slow");
    let mut shipper = world_shipper(&dir, "uploads", u64::MAX);
    let world = dir.join("w1");
    std::fs::create_dir_all(world.join("uploads")).unwrap();
    std::fs::create_dir_all(world.join("log.text")).unwrap();
    std::fs::write(world.join("uploads/a-model"), vec![7; 100_000]).unwrap();
    std::fs::write(world.join("log.text/removed"), "").unwrap();
    // Each try of it takes two minutes and fails, as on a slow link.
    let clock = Rc::clone(&shipper.bucket.clock);
    shipper.bucket.takes = 120 * S;
    clock.set(S);
    let mut erased = 0;
    let mut waits = Vec::new();
    while clock.get() < 3_600 * S {
        let (at, tries) = (clock.get(), shipper.bucket.asked());
        shipper.bucket.puts.borrow_mut().clear();
        // Each pass finds a word erased and the facts changed.
        erased += 1;
        std::fs::write(world.join("log.text/removed"), "x".repeat(erased)).unwrap();
        std::fs::write(world.join("facts.json"), format!("facts {erased}")).unwrap();
        let clocked = Rc::clone(&clock);
        shipper.due(&move || clocked.get());
        let puts = shipper.bucket.puts.borrow().clone();
        assert_eq!(puts[0], "removals", "at {} s: {puts:?}", at / S);
        assert_eq!(
            held(&shipper, "removals").unwrap()[0].1.len(),
            erased,
            "an erasure is in the bucket after every pass"
        );
        if shipper.bucket.asked() > tries {
            let last = puts.last().map(String::as_str);
            assert!(tries == 0 || last == Some("uploads"), "last: {puts:?}");
            waits.push(at / S);
        }
        clock.set(clock.get() + S);
    }
    // The tries begin 120 s and the wait apart: the wait counts from a try's end.
    let gaps: Vec<u64> = waits.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(gaps[..7], [121, 122, 124, 128, 136, 152, 180], "{gaps:?}");
    assert!(gaps[6..].iter().all(|g| *g == 180), "{gaps:?}");
}

/// Puts `copy` over what lies under the world's `facts`, as the process that took its claim does.
fn another_ships(bucket: &Memory, copy: &[u8]) {
    let key = "store/worlds/w1/facts";
    let old = bucket.get(key).unwrap().map(|o| o.etag);
    let when = old.as_deref().map_or(When::Absent, When::Is);
    bucket.put(key, copy, when).unwrap();
}

#[test]
fn a_shipper_alone_on_its_bucket_tells_each_copy_that_is_not_its_own() {
    let dir = scratch("lone");
    let mut said = Said::default();
    // One pass a second up to `to`: when another's copy was found, by the lines said of it.
    let mut now = 0;
    let mut until = |shipper: &mut Shipper<Refuses>, to: u64| {
        let mut found = Vec::new();
        while now < to {
            now += 1;
            let pass = shipper.due(&|| now * S);
            let lines = said.lines(&pass);
            let told = lines
                .iter()
                .filter(|l| l.contains("is not the one put here"));
            assert_eq!(told.count(), pass.other.len(), "{lines:?}");
            found.extend(pass.other.iter().map(|n| (n.clone(), now)));
        }
        let Standing(behind, other) = said.standing(now * S);
        assert_eq!(behind, []);
        (found, other)
    };
    let facts = |at: u64| vec![("facts".to_owned(), at)];
    let (none, alone) = ((vec![], None), (vec![], Some(false)));
    // A world's, where a claim says who writes, looks for nothing.
    let mut shipper = world_shipper(&dir.join("world"), "facts", 0);
    assert_eq!(until(&mut shipper, 10), none);
    another_ships(&shipper.bucket.inner, b"theirs");
    assert_eq!(until(&mut shipper, 600), none);

    // Alone: a copy from before it began is nobody else's, and its own are its own, one that arrived though it was
    // answered as failed too.
    let mut shipper = world_shipper(&dir, "facts", 1);
    shipper.lone = true;
    shipper.bucket.lands = true;
    another_ships(&shipper.bucket.inner, b"from before");
    let file = dir.join("w1/facts.json");
    assert_eq!(
        until(&mut shipper, 800),
        none,
        "put, and not looked at since"
    );
    assert_eq!(until(&mut shipper, 1_200), alone);
    assert_eq!(
        shipper.bucket.asked(),
        2,
        "one answered as failed, one taken"
    );
    shipper.bucket.left.lock().unwrap().0 = 1;
    std::fs::write(&file, "two").unwrap();
    assert_eq!(until(&mut shipper, 1_800), alone);
    assert_eq!(held(&shipper, "facts").unwrap()[0].1, b"two");

    // Another's copy over its own: found at the next look, told once, and left as it lies while nothing changes here.
    another_ships(&shipper.bucket.inner, b"theirs");
    let (found, stands) = until(&mut shipper, 2_400);
    let at = found[0].1;
    assert!((1_801..=1_800 + 270).contains(&at), "{found:?}");
    assert_eq!(found, facts(at));
    assert_eq!(stands, Some(true));
    let lies = |s: &Shipper<Refuses>| s.bucket.inner.get("store/worlds/w1/facts").unwrap();
    assert_eq!(lies(&shipper).unwrap().bytes, b"theirs");
    // It writes over that when its file changes, as ever; the other's next copy is found again.
    std::fs::write(&file, "three").unwrap();
    assert!(until(&mut shipper, 3_000).0.is_empty());
    assert_eq!(held(&shipper, "facts").unwrap()[0].1, b"three");
    another_ships(&shipper.bucket.inner, b"theirs again");
    std::fs::write(&file, "four").unwrap();
    assert_eq!(until(&mut shipper, 3_600).0.len(), 1, "before a write too");
    assert_eq!(held(&shipper, "facts").unwrap()[0].1, b"four");
    // One that somebody took away is not there either.
    shipper
        .bucket
        .inner
        .delete("store/worlds/w1/facts")
        .unwrap();
    let (found, stands) = until(&mut shipper, 4_200);
    assert_eq!(found.len(), 1);
    assert_eq!(stands, Some(true));
}

#[test]
fn a_shipper_alone_says_so_only_when_each_store_was_found_in_its_place() {
    let dir = scratch("lone-known");
    let mut shipper = world_shipper(&dir, "facts", u64::MAX);
    shipper.lone = true;
    let mut said = Said::default();
    let mut other = |shipper: &mut Shipper<Refuses>, now: u64| {
        said.lines(&shipper.due(&|| now * S));
        said.standing(now * S).1
    };
    // The others are in their place; what lies under the one that never went through is not known.
    for now in 1..600 {
        assert_eq!(other(&mut shipper, now), None, "at {now} s");
    }
    shipper.bucket.left.lock().unwrap().0 = 0;
    let known = (600..1_200).find(|now| other(&mut shipper, *now) == Some(false));
    let known = known.expect("its copy was put, and then found");
    assert!((870..=930).contains(&known), "at {known} s");
}

#[test]
fn a_copy_that_another_ships_while_ours_is_on_its_way_is_never_replaced() {
    // Our first copy of all; one over our own; one over our own that arrives though it is answered as failed; and one
    // that would lie over theirs, for they shipped after the claim was first asked and before the tag was read.
    for (tag, shipped_before, lands, at_read) in [
        ("first", false, false, false),
        ("over", true, false, false),
        ("arrived", true, true, false),
        ("between", true, false, true),
    ] {
        let dir = scratch(&format!("claim-{tag}"));
        let mut shipper = world_shipper(&dir, "facts", 0);
        let holds = Arc::new(AtomicBool::new(true));
        let ours = Arc::clone(&holds);
        shipper.may = Some(Box::new(move || match ours.load(Ordering::SeqCst) {
            true => Ok(()),
            false => refuse("claim-taken", "another holds it"),
        }));
        let lies = |s: &Shipper<Refuses>| s.bucket.inner.get("store/worlds/w1/facts").unwrap();
        if shipped_before {
            assert!(shipped(&shipper.due(&|| S)).contains(&"facts"));
            std::fs::write(dir.join("w1/facts.json"), "ours, changed").unwrap();
        }
        // The claim was ours when it was asked, and is another's before our write is judged.
        let taken = Arc::clone(&holds);
        if lands {
            shipper.bucket.lands = true;
            shipper.bucket.left.lock().unwrap().0 = 1;
        } else {
            shipper.bucket.at_read = at_read;
            let hook = move |b: &Memory| {
                taken.store(false, Ordering::SeqCst);
                another_ships(b, b"theirs");
            };
            shipper.bucket.meanwhile = RefCell::new(Some(Box::new(hook)));
        }
        let mut said = Said::default();
        let pass = shipper.due(&|| 300 * S);
        let failed: Vec<_> = pass.failed.iter().map(|(n, e)| (&n[..], e.name)).collect();
        said.lines(&pass);
        if lands {
            assert_eq!(failed, [("facts", "store-unreachable")], "{tag}");
            holds.store(false, Ordering::SeqCst);
            another_ships(&shipper.bucket.inner, b"theirs");
        } else {
            let why = if at_read {
                "claim-taken"
            } else {
                "precondition-failed"
            };
            assert_eq!(failed[0], ("facts", why), "{tag}");
        }
        assert_eq!(lies(&shipper).unwrap().bytes, b"theirs", "{tag}");

        // From here on nothing is asked of the bucket, and the reason is said once and stands in the figures.
        shipper.bucket.puts.borrow_mut().clear();
        let mut told = Vec::new();
        for s in 301..900 {
            let pass = shipper.due(&|| s * S);
            assert!(pass.shipped.is_empty(), "{tag}");
            told.extend(
                said.lines(&pass)
                    .into_iter()
                    .filter(|l| l.contains(": facts (")),
            );
            let Standing(behind, _) = said.standing(pass.at_us);
            assert!(
                s < 302 || behind.contains(&("claim-taken", s - 300)),
                "{tag}: {behind:?}"
            );
        }
        // Said at the first refusal, which in the last case came before this loop.
        assert_eq!(told.len(), usize::from(!at_read), "{told:?}");
        assert!(
            told.iter()
                .all(|l| l.contains("claim-taken: another holds it")),
            "{told:?}"
        );
        assert_eq!(*shipper.bucket.puts.borrow(), Vec::<String>::new());
        assert_eq!(lies(&shipper).unwrap().bytes, b"theirs", "{tag}");
    }
}

/// #9580: each support a world has had is kept under where in its log it came into force, written once and never over
/// another. The same one is not written again, not by a new start either; the newest is told by its claim and its record.
#[test]
fn every_support_a_world_has_had_is_kept_once() {
    let dir = scratch("supports");
    let mut shipper = world_shipper(&dir, "nothing", 0);
    // With no log to place it in, only the newest is there.
    shipper.due(&|| S);
    let there = |s: &Shipper<Refuses>, g| Supports::of("w1", g).list(&s.bucket).unwrap();
    assert!(there(&shipper, None).is_empty() && held(&shipper, "support").is_some());

    let bench = dir.join("w1/entries/bench.json");
    let since = Arc::new(Mutex::new(Since::default()));
    let asked = Arc::clone(&since);
    shipper.since = Some(Box::new(move || Ok(asked.lock().unwrap().clone())));
    let mut now = S;
    // A look with `entry` as the world's, in force from `record` of the claim `epoch`: where those kept came into force.
    let mut run = |shipper: &mut Shipper<Refuses>, epoch, record, entry: &str| {
        std::fs::write(&bench, entry).unwrap();
        *since.lock().unwrap() = Since {
            generation: None,
            epoch,
            record,
        };
        now += 1_000 * S;
        let pass = shipper.due(&|| now);
        assert!(pass.failed.is_empty());
        let kept = there(shipper, None);
        kept.iter().map(|k| (k.epoch, k.record)).collect::<Vec<_>>()
    };
    let (one, two) = (r#"{"kind":"eden:bench"}"#, r#"{"kind":"eden:bench","v":2}"#);
    assert_eq!(run(&mut shipper, 1, 40, one), [(1, 40)]);
    let first = shipper
        .bucket
        .inner
        .list("store/worlds/w1/supports/")
        .unwrap();
    let bytes = shipper.bucket.inner.get(&first[0]).unwrap().unwrap().bytes;
    assert_eq!(run(&mut shipper, 1, 90, one), [(1, 40)], "the same one");
    // A shipper that knows nothing yet, as each start of the world has.
    let mut again = world_shipper(&dir, "nothing", 0);
    std::mem::swap(&mut again.bucket, &mut shipper.bucket);
    std::mem::swap(&mut again.since, &mut shipper.since);
    let mut shipper = again;
    assert_eq!(
        run(&mut shipper, 2, 95, one),
        [(1, 40)],
        "and by a new start"
    );
    assert_eq!(run(&mut shipper, 3, 120, two), [(3, 120), (1, 40)]);
    // Restored from record 100, as if the hours after it were lost: the support of then is the newest again.
    assert_eq!(
        run(&mut shipper, 4, 100, one),
        [(4, 100), (3, 120), (1, 40)]
    );
    // The one that was lost with those hours, in force again from later on.
    assert_eq!(
        run(&mut shipper, 5, 110, two),
        [(5, 110), (4, 100), (3, 120), (1, 40)]
    );
    assert_eq!(
        shipper.bucket.inner.get(&first[0]).unwrap().unwrap().bytes,
        bytes,
        "the first one is as it was written"
    );
    // Each opens under its own name, and holds what its name says.
    let key = Key::from_passphrase(PASSPHRASE).unwrap();
    for k in there(&shipper, None) {
        let o = shipper.bucket.get(&k.key).unwrap().unwrap();
        let plain = key.open(&k.key, &o.bytes).unwrap();
        assert_eq!(replica::ids::sha256(&plain), k.hash);
        assert_eq!(unpack(&plain).unwrap().len(), 2, "boot, an entry");
    }
    // A world begun again in a store generation of its own counts from the start: its supports lie apart.
    assert!(there(&shipper, Some("two")).is_empty());
    let kept = Supports::of("w1", Some("two"));
    let place = Since {
        generation: Some("two".into()),
        epoch: 1,
        record: 0,
    };
    let wrote = kept
        .keep(&shipper.bucket, &key, &place, b"a support")
        .unwrap();
    assert!(
        wrote
            .unwrap()
            .key
            .starts_with("store/worlds/w1/supports/g/two/")
    );
    assert_eq!(there(&shipper, Some("two")).len(), 1);
    assert_eq!(there(&shipper, None).len(), 4, "and not among the others");
}

/// A store whose owner can tell a damaged file: what is written is mended from the copy the bucket holds, and what
/// cannot be mended is not written, and is behind.
#[test]
fn a_damaged_file_is_written_mended_or_not_at_all() {
    let dir = scratch("mend");
    let mut shipper = world_shipper(&dir, "none", 0);
    let facts = dir.join("w1").join("facts.json");
    shipper.mend = Some(Box::new(|store, files, last| {
        match (store.name.as_str(), files[0].1.as_slice()) {
            ("facts", b"damaged") => last(),
            ("facts", b"damaged for good") => refuse("text-corrupt", "not mended"),
            _ => Ok(None),
        }
    }));
    assert!(shipped(&shipper.due(&|| S)).contains(&"facts"));
    let whole = held(&shipper, "facts");
    assert!(whole.is_some());
    std::fs::write(&facts, "damaged").unwrap();
    assert!(shipped(&shipper.due(&|| 1_000 * S)).contains(&"facts"));
    assert_eq!(held(&shipper, "facts"), whole, "mended");
    std::fs::write(&facts, "damaged for good").unwrap();
    let pass = shipper.due(&|| 2_000 * S);
    assert!(!shipped(&pass).contains(&"facts"));
    let mut said = Said::default();
    assert!(said.lines(&pass)[0].ends_with(": facts (0 s behind): text-corrupt: not mended"));
    assert_eq!(said.standing(2_000 * S).0, [("text-corrupt", 0)]);
    assert_eq!(
        held(&shipper, "facts"),
        whole,
        "the bucket keeps what it has"
    );
    // Whole again, it is written as it is.
    std::fs::write(&facts, "other facts").unwrap();
    assert!(shipped(&shipper.due(&|| 3_000 * S)).contains(&"facts"));
    assert_eq!(held(&shipper, "facts").unwrap()[0].1, b"other facts");
    let _ = std::fs::remove_dir_all(&dir);
}
