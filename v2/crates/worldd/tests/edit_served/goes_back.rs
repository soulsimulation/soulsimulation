//! Whether the live release's engine starts on what this build writes. A release that goes wrong is taken back by
//! putting the engine before it back (`docs/release.md`, "Rollback"), and what the worlds hold by then stays: a world
//! that engine refuses stands still until a mended build is out. `worldd schemas` lets a rollback refuse a format the
//! older build does not know; a value it does not know, in a field it does, shows only in a start.
//!
//! So each world the served tests made ([`super::world_child`] keeps them, `KEEP_WORLDS`) is started by that engine as
//! its test left it. It has to start, run on for two seconds and take a walk from somebody, or let them get up. What it
//! refuses is tried on this build, and counts where this build does it: some tests leave a world that nobody can start. A
//! change that writes something new has a served test, and so it is asked here with nothing added.
//!
//! A test may end between a release's entries going in and the start that would take them. A rollback puts such a world's
//! own entries back whole before the older engine starts ([`its_own_back`]), so that engine gets them here too.
//! A world made from a template gets the entries it was made with where that engine would not start with the release's
//! ([`as_made_back`]), by the rollback's own command.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How long a start may take.
const START_S: u64 = 120;

/// What a world did under an engine: how it ended in its own last words, or how the walk went.
#[derive(Debug, PartialEq)]
enum Did {
    NoStart(String),
    Ended(String),
    /// It ran; nobody has a body in it.
    Ran,
    /// It ran; who has a body in it is not to be read from its files.
    Unread(String),
    NoWalk(String),
    Walked,
}

/// What a rollback does to the entries of the world in `dir` before the older engine starts on it: a world never started
/// on the set in its `entries/` gets the one it last served back whole, and the list of kinds held goes. That is
/// `supervisor::deploy`'s own rule, but for its record of which build served the set, which a test's swap doesn't write.
/// Whether it did, or why it could not: then the world starts on what it has, as after a rollback.
fn its_own_back(dir: &Path) -> std::io::Result<bool> {
    use supervisor::deploy::{
        ENTRIES_BEFORE, ENTRIES_SERVED, end_held, entries_digest, swap_entries,
    };
    let kept = entries_digest(&dir.join(ENTRIES_BEFORE));
    let served = std::fs::read_to_string(dir.join(ENTRIES_SERVED)).ok();
    if kept.is_none() || served.as_deref().map(str::trim) != kept.as_deref() {
        return Ok(false);
    }
    if entries_digest(&dir.join("entries")) == kept {
        return Ok(false);
    }
    swap_entries(dir, false)?;
    let _ = end_held(dir);
    Ok(true)
}

/// The rest of what a rollback does to them, where a release changed entries the world was made with (`entries.made`, a
/// world from a template): this build, the one being left, makes ready what `by` starts with (`worldd entries back`),
/// and that goes in. An engine from before #12025 starts with none whose roles are others than the world's header names.
/// Whether a set went in, or why the rollback would be refused.
fn as_made_back(by: &Path, dir: &Path, room: &Path) -> Result<bool, String> {
    use supervisor::deploy::{ENTRIES_BACK, ENTRIES_NOT_READY};
    if !dir.join("entries.made").is_dir() {
        return Ok(false);
    }
    let (code, said) = entries_back::done(entries_back::back(dir, by, room));
    if code == ENTRIES_NOT_READY {
        return Err(said);
    }
    let ready = dir.join(ENTRIES_BACK).is_dir();
    if ready {
        mended_fork::goes_back(dir);
    }
    Ok(ready)
}

/// The kept world `kept` under the engine `by`, on a copy at `at`; `rolled_back`, with its entries as a rollback to
/// that engine leaves them.
fn tried(by: &Path, kept: &Path, at: &Path, rolled_back: bool) -> Did {
    let dir = at.join("w");
    let copied = Command::new("cp").arg("-R").arg(kept).arg(&dir).status();
    assert!(copied.expect("cp").success());
    if rolled_back {
        let name = kept.file_name().unwrap().to_string_lossy();
        match its_own_back(&dir) {
            Ok(false) => match as_made_back(by, &dir, &at.join("r")) {
                Ok(false) => {}
                Ok(true) => {
                    println!("{name}: the entries it was made with put back, as a rollback does")
                }
                Err(why) => return Did::NoStart(format!("the rollback is refused: {why}")),
            },
            Ok(true) => println!("{name}: its own entries put back, as a rollback does"),
            Err(e) => println!("{name}: its own entries NOT put back: {e}"),
        }
    }
    // Everybody with a body in it, and where that last stood by itself.
    let (bodies, unread) = match everybody(&dir) {
        Ok(b) => (b, None),
        Err(why) => (Vec::new(), Some(why)),
    };
    let none = Id::new(Scope([0; 16]), 0).unwrap();
    let w = Seeded {
        dir,
        souls: Vec::new(),
        root: bodies.first().map_or(none, |b| b.root),
        zone: none,
        ground: none,
        wall: Name::new("t:wall").unwrap(),
    };
    let socket = at.join("s");
    let s = serve_by(by, &w, &socket, None, &[], &[("WORLDD_TEST_CLOCK", "1")]);
    on_test_clock(&w, &socket);
    let mut said = Vec::new();
    let end = Instant::now() + Duration::from_secs(START_S);
    loop {
        match s
            .lines
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            Ok(l) if l.starts_with("listening ") => break,
            Ok(l) => said.push(l),
            Err(_) => return Did::NoStart(last(&said)),
        }
    }
    // The clock's own waits end the thread with a panic when the world goes under them.
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pass(&w, Duration::from_secs(2));
        let mut did = unread.map_or(Did::Ran, Did::Unread);
        for b in bodies.iter().take(4) {
            did = match walks(&w, &socket, b) {
                None => return Did::Walked,
                Some(why) => Did::NoWalk(why),
            };
        }
        did
    }));
    ran.unwrap_or_else(|_| {
        said.extend(s.lines.try_iter());
        Did::Ended(last(&said))
    })
}

/// The last two lines a world said of itself.
fn last(said: &[String]) -> String {
    let own = said.iter().filter(|l| !l.starts_with("start-up")).rev();
    let mut two: Vec<&str> = own.take(2).map(String::as_str).collect();
    two.reverse();
    two.join(" / ").chars().take(500).collect()
}

struct Somebody {
    /// It sits, lies or rides: in a place of something.
    placed: bool,
    root: Id,
    soul: Id,
    on: Id,
    at: Vec3,
}

/// The world in `dir` as its files have it, by this build: each Soul with a body in it, those who stand on something
/// first.
fn everybody(dir: &Path) -> Result<Vec<Somebody>, String> {
    let log = std::fs::read(dir.join("log")).map_err(|e| e.to_string())?;
    let log = sim::log::recover(&log).map_err(|e| format!("{e:?}"))?;
    let parts = (log.records.iter())
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(r).map_err(|e| format!("{e:?}")))
        .collect::<Result<Vec<_>, _>>()?;
    let header = std::fs::read(dir.join("header")).map_err(|e| format!("its header: {e}"))?;
    let header = replica::effects::Header::read(&header).map_err(|e| format!("{e:?}"))?;
    let mut copy = replica::apply::Replica::start(header.stored()).map_err(|e| format!("{e:?}"))?;
    let mut last = BTreeMap::new();
    for part in &parts {
        if !part.effects.is_empty() {
            copy.apply(part).map_err(|e| format!("{e:?}"))?;
        }
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                last.insert(body, pose);
            }
        }
    }
    let t = copy.tree();
    let mut all: Vec<Somebody> = (last.into_iter())
        .filter_map(|(body, pose)| {
            let soul = (t.links_at(body).iter())
                .filter(|e| t.ty(e).as_str() == "souls:body-of")
                .find_map(|e| Some(t.link(e.link)?.1[1]))?;
            Some(Somebody {
                placed: pose.frame.slot.is_some(),
                root: t.node(t.root())?.id(),
                soul,
                on: pose.frame.node,
                at: pose.position,
            })
        })
        .collect();
    all.sort_by_key(|b| b.placed);
    Ok(all)
}

/// `b` walks 0.4 m, or else 2 m, one way or the other, or gets up from the place it has: none when it does, else what
/// it was told last.
fn walks(w: &Seeded, socket: &Path, b: &Somebody) -> Option<String> {
    let mut hand = Hand::new(socket, w, b.soul);
    // Past every number its test used.
    hand.sequence = 1 << 32;
    if b.placed {
        hand.send_to("eden:rise", None, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        return (got.kind != 1).then_some(got.reason);
    }
    let mut told = String::new();
    // Near first; farther where something stands beside it (#11675: an older engine refuses such a point).
    let four = |far: i64| [(far, 0), (-far, 0), (0, far), (0, -far)];
    for (x, z) in [400_000, 2_000_000].into_iter().flat_map(four) {
        hand.walk_to(b.on, v3(b.at.x + x, 0, b.at.z + z));
        let got = socket_end(&mut hand.s);
        if got.kind == 1 {
            return None;
        }
        told = got.reason;
    }
    Some(told)
}

/// `LIVE_WORLDD=$(v2/tools/live-worldd.sh <folder>) KEPT_WORLDS=<folder> cargo test -p worldd --test edit_served
/// the_live_release_starts -- --ignored --nocapture`, after a test run with `KEEP_WORLDS=<folder>` (`v2/tools/ci.sh`).
#[test]
#[ignore = "needs LIVE_WORLDD, the live release's engine, and KEPT_WORLDS, the worlds a run of the tests left"]
fn the_live_release_starts_on_every_world_the_tests_left() {
    let told = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
    let (live, kept) = (told("LIVE_WORLDD"), told("KEPT_WORLDS"));
    let mut worlds: Vec<PathBuf> = (std::fs::read_dir(&kept).unwrap().flatten())
        .map(|e| e.path())
        .filter(|p| p.join("log").is_file() && p.join("world.json").is_file())
        .collect();
    worlds.sort();
    assert!(!worlds.is_empty(), "no world in {}", kept.display());
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let (next, rows) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..hands {
            s.spawn(|| {
                while let Some(world) = worlds.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let n = next.fetch_add(0, Ordering::Relaxed);
                    let name = world.file_name().unwrap().to_string_lossy().into_owned();
                    let d = scratch(&format!("b{n}-{}", name.rsplit('.').next().unwrap_or("")));
                    let on = |by: &Path, sub: &str, rolled_back: bool| {
                        let at = d.join(sub);
                        std::fs::create_dir(&at).unwrap();
                        tried(by, world, &at, rolled_back)
                    };
                    let there = on(&live, "a", true);
                    let ran = matches!(there, Did::Walked | Did::Ran | Did::Unread(_));
                    let here = (!ran).then(|| on(this_build(), "b", false));
                    let _ = std::fs::remove_dir_all(&d);
                    rows.lock().unwrap().push((name, there, here));
                }
            });
        }
    });
    std::panic::set_hook(quiet);
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let mut count = BTreeMap::new();
    let mut lost = Vec::new();
    for (name, there, here) in &rows {
        let is = match (there, here) {
            (Did::Walked, _) => "starts, and somebody walks",
            (Did::Ran, _) => "starts, and nobody has a body",
            (Did::Unread(_), _) => "starts, and who has a body is not to be read here",
            (_, Some(Did::Walked)) => "NOT THERE, HERE IT DOES",
            (Did::NoStart(_) | Did::Ended(_), Some(Did::Ran | Did::NoWalk(_) | Did::Unread(_))) => {
                "NOT THERE, HERE IT DOES"
            }
            (Did::NoWalk(_), _) => "starts, and nobody may walk on either",
            _ => "does not start on either",
        };
        *count.entry(is).or_insert(0) += 1;
        if is.starts_with("NOT") {
            lost.push(format!("{name}: there {there:?}, here {here:?}"));
        } else if here.is_some() || matches!(there, Did::Unread(_)) {
            println!("{name}: {is}: {there:?}");
        }
    }
    println!("{} worlds: {count:?}", rows.len());
    assert!(
        lost.is_empty(),
        "{} worlds of this build the live release's engine cannot go on with:\n{}",
        lost.len(),
        lost.join("\n")
    );
    let walked = rows.iter().any(|(_, there, _)| *there == Did::Walked);
    assert!(walked, "in none of them somebody walked");
}
