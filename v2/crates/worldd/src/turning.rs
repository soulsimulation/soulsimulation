//! `worldd`'s half of a world's one turn to tiles in blocks (#10197): what a start does with the ask in its folder
//! (`supervisor::tiles`, which says what each state means).
//!
//! At the start, before the log is opened: [`begin`] copies the world as it stands. When the start has the world as its
//! log leaves it: [`Found::settle`] tries the ground in blocks on a copy in memory, reads it back and compares every
//! node. Only then does the clock write the one entry, in its first tick (`answers::Turn`), and take a checkpoint in the
//! new form at once; [`watch`] says when that is on the disk. Whatever goes wrong before the entry leaves the world as
//! it was, serving, with the reason in the step and in `health.json` (`tiles`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use replica::effects::Header;
use replica::encode::to_hex;
use replica::tree::{Tree, marked};
use supervisor::tiles::{self, KEPT, Kept, State, Step};
use worldd::answers::{Turn, Turned};
use worldd::measures;

/// The longest the copy may take before the start says no more to its service manager, which then ends it.
const COPY_WITHIN: Duration = Duration::from_secs(600);

/// A test's end of the process, or a failure, at one named point of the step: `$WORLDD_TEST_TURN=stop:<point>` or
/// `fail:<point>`. A release build has none.
pub fn point(at: &str) -> Result<(), String> {
    #[cfg(debug_assertions)]
    if let Ok(set) = std::env::var("WORLDD_TEST_TURN") {
        if set == format!("stop:{at}") {
            std::process::abort();
        }
        if set == format!("fail:{at}") {
            return Err(format!("tiles.test: at {at}"));
        }
    }
    let _ = at;
    Ok(())
}

/// What a start found asked of its world.
pub struct Found {
    dir: PathBuf,
    /// The step as it stands; none where nothing was ever asked.
    step: Option<Step>,
    /// The copy this start made, with the time that took.
    copy: Option<(Kept, Duration)>,
}

fn say(step: &Step) {
    println!("tiles: {}: {}", step.state.name(), step.said);
    tell(step);
}

fn tell(step: &Step) {
    use replica::rules::json::Value as Json;
    let of = Json::object([
        ("state", Json::s(step.state.name())),
        ("said", Json::s(&step.said)),
    ]);
    measures::TILES.set_json(of.to_json());
}

/// This process's build by its pin's hash: what its launcher checked, else the program's own bytes.
fn is_this(build: &str) -> bool {
    if let Ok(own) = std::env::var("WORLDD_BUILD") {
        return own == build;
    }
    let own = std::env::current_exe().and_then(std::fs::read);
    own.is_ok_and(|b| to_hex(&replica::ids::sha256(&b)) == build)
}

/// This build's hash, as a pin names it.
pub fn this_build() -> Result<String, String> {
    if let Ok(own) = std::env::var("WORLDD_BUILD") {
        return Ok(own);
    }
    let own = std::env::current_exe().and_then(std::fs::read);
    own.map(|b| to_hex(&replica::ids::sha256(&b)))
        .map_err(|e| format!("this build's own bytes: {e}"))
}

// Operations, off the clock: when the copy was made is wall time (the wall-clock rule, K7).
#[allow(clippy::disallowed_methods)]
fn unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Reads the ask in the folder `dir` of the world `name` and, where it is this world's and this build's, copies the world
/// as it stands. Nothing the start does is refused for it.
pub fn begin(dir: &Path, name: &str) -> Found {
    let mut found = Found {
        dir: dir.to_path_buf(),
        step: None,
        copy: None,
    };
    let step = match Step::read(dir) {
        Ok(Some(step)) => step,
        Ok(None) => return found,
        Err(e) => {
            eprintln!("worldd: {e}; the world's own word stands");
            return found;
        }
    };
    if step.state != State::Asked {
        found.step = Some(step);
        return found;
    }
    if step.world != name || !is_this(&step.build) {
        let why = match step.world == name {
            true => "it was asked of another build, the one named in it",
            false => "it was asked of another world",
        };
        eprintln!("worldd: tiles: not done by this start: {why}; the ask is left as it is");
        tell(&step);
        found.step = Some(step);
        return found;
    }
    let step = step.now(State::Begun, "the world is being copied; nothing of it is written yet");
    if let Err(e) = step.write(dir) {
        eprintln!("worldd: tiles: {e}; the world starts as it was");
        return found;
    }
    say(&step);
    let t0 = Instant::now();
    let of = dir.to_path_buf();
    let making = std::thread::spawn(move || {
        point("begun")?;
        tiles::keep(&of, unix(), &mut || point("copying"))
    });
    while !making.is_finished() {
        if t0.elapsed() < COPY_WITHIN {
            crate::progress();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let made = making.join();
    match made.unwrap_or_else(|_| Err("tiles.copy: it panicked".into())) {
        Ok(kept) => {
            found.copy = Some((kept, t0.elapsed()));
            found.step = Some(step);
        }
        Err(why) => found.step = Some(found.refuse(step, &why)),
    }
    found
}

impl Found {
    fn refuse(&self, step: Step, why: &str) -> Step {
        // A copy an earlier step left is not this one's to take away.
        if !why.starts_with("tiles.copy-there")
            && let Err(e) = tiles::let_go(&self.dir)
        {
            eprintln!("worldd: tiles: the copy stays: {e}");
        }
        let step = step.now(State::Refused, format!("{why}; the world is as it was"));
        if let Err(e) = step.write(&self.dir) {
            eprintln!("worldd: tiles: {e}");
        }
        say(&step);
        step
    }

    /// With the world as its log leaves it, `tree`: what the clock is to write in its first tick, if anything. The step is
    /// brought up to what the world itself says, whatever a start before left it at.
    pub fn settle(self, header: &Header, tree: &Tree) -> Option<(Turn, Watch)> {
        let is = tree.node(tree.root()).is_some_and(|n| marked(n.fields()));
        let Some(step) = self.step.clone() else {
            // A world brought back from a store: its folder does not say it, and a rollback asks the folder.
            if is {
                let build = this_build().unwrap_or_default();
                let step = Step::asked("", &build).now(State::Turned, "the world says so itself");
                if let Err(e) = step.write(&self.dir) {
                    eprintln!("worldd: tiles: {e}");
                }
                say(&step);
            }
            return None;
        };
        if is || header.tiles_in_blocks() {
            if step.state != State::Turned {
                let said = match is {
                    true => "the world keeps its tiles in blocks; the start before ended before it said so",
                    false => "nothing to do: the world was made with its tiles in blocks",
                };
                if self.copy.is_some() || !is {
                    let _ = tiles::let_go(&self.dir);
                }
                let step = step.now(State::Turned, said);
                if let Err(e) = step.write(&self.dir) {
                    eprintln!("worldd: tiles: {e}");
                }
                say(&step);
            } else {
                tell(&step);
            }
            return None;
        }
        let Some((kept, copied)) = self.copy else {
            match step.state {
                // A start before this one ended while it was at it. It is not tried again by itself.
                State::Begun | State::Turning => {
                    let why = "tiles.cut-off: the start that was to do it ended before the world was turned; ask again";
                    self.refuse(step, why);
                }
                State::Turned => {
                    // The world from the copy, put back by hand.
                    let step = step.now(
                        State::Refused,
                        "the world is one from before it was turned: its tiles are in one piece",
                    );
                    if let Err(e) = step.write(&self.dir) {
                        eprintln!("worldd: tiles: {e}");
                    }
                    say(&step);
                }
                State::Asked | State::Refused => tell(&step),
            }
            return None;
        };
        let t0 = Instant::now();
        let tried = point("copied")
            .and_then(|()| tried(tree))
            .and_then(|n| point("tried").map(|()| n));
        let nodes = match tried {
            Ok(n) => n,
            Err(why) => {
                self.refuse(step, &why);
                return None;
            }
        };
        let step = step.now(State::Turning, "the world's first tick writes it");
        if let Err(e) = step.write(&self.dir) {
            self.refuse(step, &e);
            return None;
        }
        say(&step);
        let (told, hears) = channel();
        let watch = Watch {
            dir: self.dir,
            step,
            hears,
            kept,
            nodes,
            copied,
            tried: t0.elapsed(),
        };
        Some((Turn { told, point }, watch))
    }
}

/// Keeps `tree`'s ground in blocks on a copy in memory, reads that back as a start from a checkpoint does, and compares
/// everything there is in the two; how many nodes.
fn tried(tree: &Tree) -> Result<usize, String> {
    use std::collections::BTreeMap;
    let bad = |r: replica::effects::Refusal| format!("tiles.not-the-same: {}: {}", r.name, r.detail);
    let mut to = tree.frozen();
    to.cut_fields(true);
    crate::progress();
    let sealed = to.seal_whole().map_err(bad)?;
    crate::progress();
    let of: BTreeMap<Vec<u8>, &Vec<u8>> = sealed
        .nodes
        .iter()
        .map(|(h, b)| (h.to_bytes(), b))
        .chain(sealed.audiences.iter().map(|(_, h, b)| (h.to_bytes(), b)))
        .collect();
    let tops: Vec<_> = sealed
        .audiences
        .iter()
        .map(|(a, h, _)| (*a, h.to_bytes()))
        .collect();
    let back = Tree::unseal(&tops, &mut |h| {
        crate::progress();
        of.get(h).map(|b| (*b).clone()).ok_or_else(|| replica::effects::Refusal {
            name: "checkpoint-missing",
            detail: "a record it names is not there".into(),
        })
    })
    .map_err(bad)?;
    let (was, is) = (tree.to_state(), back.to_state());
    if was != is {
        return Err("tiles.not-the-same: read back from blocks, the world is another".into());
    }
    Ok(was.nodes.len())
}

/// What waits for the clock's word on it.
pub struct Watch {
    dir: PathBuf,
    step: Step,
    hears: Receiver<Turned>,
    kept: Kept,
    nodes: usize,
    copied: Duration,
    tried: Duration,
}

/// Says on a thread of its own what the clock tells of the step: refused, or on the disk in the new form.
pub fn watch(w: Watch) {
    let run = move || {
        let Watch {
            dir,
            step,
            hears,
            kept,
            nodes,
            copied,
            tried,
        } = w;
        let mut at = None;
        for told in hears {
            match told {
                Turned::Written(record) => at = Some(record),
                Turned::Refused(why) => {
                    let of = Found {
                        dir,
                        step: None,
                        copy: None,
                    };
                    of.refuse(step, &why);
                    return;
                }
                Turned::OnDisk => {
                    let _ = point("on-disk");
                    let record = at.map_or_else(String::new, |r| format!(" from record {r} of its log on"));
                    let said = format!(
                        "the world keeps its tiles in blocks{record}. Its {nodes} things and every tile were compared, \
                         read back from blocks, and are the same. The start took {:.1} s longer for it ({:.1} s to \
                         copy the world, {:.1} s to compare). A build from before cannot read the world any more: \
                         the way back is the copy in {KEPT}, {} bytes, taken at record {}; what the world wrote \
                         since is not in it",
                        (copied + tried).as_secs_f64(),
                        copied.as_secs_f64(),
                        tried.as_secs_f64(),
                        kept.bytes,
                        kept.record,
                    );
                    let step = step.now(State::Turned, said);
                    if let Err(e) = step.write(&dir) {
                        eprintln!("worldd: tiles: {e}");
                    }
                    say(&step);
                    return;
                }
            }
        }
    };
    let made = std::thread::Builder::new().name("tiles".into()).spawn(run);
    if let Err(e) = made {
        eprintln!("worldd: tiles: what comes of it is said at the next start: {e}");
    }
}

/// `worldd tiles --dir <world folder> [--into-blocks]`: how the world in the folder keeps its tiles, and what was asked;
/// with `--into-blocks`, asks this build to turn it at its next start. `deploy tiles` runs it with the build a world is
/// pinned to.
pub fn run(args: &[String]) -> i32 {
    let r = (|| -> Result<(), String> {
        let usage = "usage: worldd tiles --dir <world folder> [--into-blocks]";
        let at = args.iter().position(|a| a == "--dir");
        let dir = PathBuf::from(at.and_then(|k| args.get(k + 1)).ok_or(usage)?);
        let header = std::fs::read(dir.join("header")).map_err(|e| format!("its header: {e}"))?;
        let header = Header::read(&header).map_err(|r| format!("its header: {r}"))?;
        let step = Step::read(&dir)?;
        let made = header.tiles_in_blocks();
        if args.iter().any(|a| a == "--into-blocks") {
            use replica::rules::json::{Value as Json, parse};
            if made || tiles::turned(&dir) {
                return Err("tiles.in-blocks: the world keeps its tiles in blocks already".into());
            }
            let meta = std::fs::read_to_string(dir.join("world.json"));
            let meta = parse(&meta.map_err(|e| format!("world.json: {e}"))?)?;
            let name = meta.get("name").and_then(Json::str).ok_or("world.json: no name")?;
            Step::asked(name, &this_build()?).write(&dir)?;
            println!("asked: this world's next start on this build turns it");
            return Ok(());
        }
        println!(
            "tiles in {}",
            match made || tiles::turned(&dir) {
                true => "blocks",
                false => "one piece",
            }
        );
        if let Some(s) = step {
            println!("{}: {}", s.state.name(), s.said);
        }
        if let Some(k) = tiles::kept(&dir) {
            println!("{KEPT}: {} bytes, taken at record {}", k.bytes, k.record);
        }
        Ok(())
    })();
    match r {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("worldd tiles: {e}");
            1
        }
    }
}
