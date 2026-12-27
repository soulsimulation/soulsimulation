//! `worldd`'s half of a world's turn to tiles in blocks, and back into one piece (#10197): what a start does with the ask
//! in its folder (`supervisor::tiles`, which says what each state means).
//!
//! At the start, before the log is opened: [`begin`] copies the world as it stands, if it is to be in blocks. When the
//! start has the world as its log leaves it: [`Found::settle`] tries the new form on a copy in memory, reads it back and
//! compares every node. Only then does the clock write the one entry, in its first tick (`answers::TilesTurn`), and take a
//! checkpoint in the new form at once; [`watch`] says when that is on the disk. Whatever goes wrong before the entry
//! leaves the world as it was, serving, with the reason in the step and in `health.json` (`tiles`). A start that finds the
//! entry written and not said takes that checkpoint too, and only then says it: a build from before starts from the newest
//! one, and cannot from one in blocks.
// At a start, off the clock: how long the copy and the comparison took is wall time (the wall-clock rule, K7).
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use replica::effects::Header;
use replica::encode::{Value, to_hex};
use replica::rules::json::{Value as Json, parse};
use replica::tree::{Tree, marked};
use supervisor::tiles::{self, Form, KEPT, Kept, State, Step};
use worldd::answers::{TilesTurn, Turned};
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
    /// Whether this start is the one that does it.
    ours: bool,
    /// The copy this start made, with the time that took.
    copy: Option<(Kept, Duration)>,
}

fn say(step: &Step) {
    println!("tiles: {}: {}", step.state.name(), step.said);
    tell(step);
}

fn tell(step: &Step) {
    let of = Json::object([
        ("into", Json::s(step.into.name())),
        ("state", Json::s(step.state.name())),
        ("said", Json::s(&step.said)),
    ]);
    measures::TILES.set_json(of.to_json());
}

/// This build's hash, as a pin names it: what its launcher checked, else the program's own bytes'.
pub fn this_build() -> Result<String, String> {
    if let Ok(own) = std::env::var("WORLDD_BUILD") {
        return Ok(own);
    }
    let own = std::env::current_exe().and_then(std::fs::read);
    own.map(|b| to_hex(&supervisor::build_hash(&b)))
        .map_err(|e| format!("this build's own bytes: {e}"))
}

/// When the copy was made.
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
        ours: false,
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
    if step.world != name || this_build().as_ref() != Ok(&step.build) {
        let why = match step.world == name {
            true => "it was asked of another build, the one named in it",
            false => "it was asked of another world",
        };
        eprintln!("worldd: tiles: not done by this start: {why}; the ask is left as it is");
        tell(&step);
        found.step = Some(step);
        return found;
    }
    // Before anything is begun, so that no start cut off here takes an earlier step's copy for one of this step's.
    if step.into == Form::Blocks
        && let Err(why) = tiles::no_copy(dir)
    {
        found.step = Some(found.refuse(step, &why));
        return found;
    }
    let step = step.now(State::Begun, "begun; nothing of the world is written yet");
    if let Err(e) = step.write(dir) {
        eprintln!("worldd: tiles: {e}; the world starts as it was");
        return found;
    }
    say(&step);
    if step.into == Form::OnePiece {
        // Nothing is lost by it, so nothing is kept.
        match point("begun") {
            Ok(()) => (found.step, found.ours) = (Some(step), true),
            Err(why) => found.step = Some(found.refuse(step, &why)),
        }
        return found;
    }
    let t0 = Instant::now();
    let of = dir.to_path_buf();
    let making = sim::threads::at_start("tiles-copy", move || {
        point("begun")?;
        tiles::keep(&of, unix(), &mut || point("copying"))
    });
    let making = match making {
        Ok(h) => h,
        Err(why) => {
            found.step = Some(found.refuse(step, &why));
            return found;
        }
    };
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
            (found.step, found.ours) = (Some(step), true);
        }
        Err(why) => found.step = Some(found.refuse(step, &why)),
    }
    found
}

impl Found {
    fn refuse(&self, step: Step, why: &str) -> Step {
        // A copy an earlier step left is not this one's to take away.
        if step.into == Form::Blocks
            && !why.starts_with("tiles.copy-there")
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

    fn now(&self, step: Step, state: State, said: &str) {
        let step = step.now(state, said);
        if let Err(e) = step.write(&self.dir) {
            eprintln!("worldd: tiles: {e}");
        }
        say(&step);
    }

    /// With the world as its log leaves it, `tree`: what the clock is to write in its first tick, if anything. The step is
    /// brought up to what the world itself says, whatever a start before left it at.
    pub fn settle(self, header: &Header, tree: &Tree) -> Option<(TilesTurn, Watch)> {
        let made = header.tiles_in_blocks();
        let root = tree.node(tree.root());
        let is = made || root.as_ref().is_some_and(|n| marked(n.fields()));
        // In one piece, by the entry that turned it back.
        let back =
            !is && root.is_some_and(|n| n.fields().contains_key(&replica::tree::F_IN_BLOCKS));
        let turned = |into| Step::asked(into, "", &this_build().unwrap_or_default());
        let own = "the world says so itself";
        let Some(step) = self.step.clone() else {
            // A world brought back from a store: its folder does not say it, and a rollback asks the folder.
            if is && !made {
                self.now(turned(Form::Blocks), State::Turned, own);
            }
            return match back {
                true => self.confirm(turned(Form::OnePiece)),
                false => None,
            };
        };
        if made {
            let said = "nothing to do: the world was made with its tiles in blocks";
            match step.into {
                Form::Blocks if step.state != State::Turned => {
                    let _ = tiles::let_go(&self.dir);
                    self.now(step, State::Turned, said);
                }
                Form::OnePiece if step.state != State::Refused => {
                    let said = "tiles.made-in-blocks: the world was made so, and no build from before ever read it";
                    self.now(step, State::Refused, said);
                }
                _ => tell(&step),
            }
            return None;
        }
        if is == (step.into == Form::Blocks) {
            // As it was asked.
            if step.state == State::Turned {
                tell(&step);
                return None;
            }
            if self.copy.is_some() {
                let _ = tiles::let_go(&self.dir);
            }
            return self.confirm(step);
        }
        if !self.ours {
            match step.state {
                // A start before this one ended while it was at it. It is not tried again by itself.
                State::Begun | State::Turning => {
                    let why = "tiles.cut-off: the start that was to do it ended before it was done; ask again";
                    self.refuse(step, why);
                }
                // The world is from another day than its folder's word: brought back from a store, or from the copy.
                State::Turned if is => self.now(turned(Form::Blocks), State::Turned, own),
                State::Turned if back => return self.confirm(turned(Form::OnePiece)),
                State::Turned => {
                    let said =
                        "the world is one from before it was turned: its tiles are in one piece";
                    self.now(step, State::Refused, said);
                }
                State::Asked | State::Refused => tell(&step),
            }
            return None;
        }
        let t0 = Instant::now();
        let blocks = step.into == Form::Blocks;
        let tried = point("copied")
            .and_then(|()| if blocks { Ok(()) } else { fits(tree) })
            .and_then(|()| tried(tree, blocks))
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
            copy: self.copy,
            tried: Some((nodes, t0.elapsed())),
        };
        Some((
            TilesTurn {
                blocks,
                written: false,
                told,
                point,
            },
            watch,
        ))
    }

    /// The world's log says it is as `step` asks, and no start has said so: it is said once a checkpoint of this start's
    /// is on the disk, which holds the world so. Until then the step is `turning`, by which no rollback is allowed.
    fn confirm(self, step: Step) -> Option<(TilesTurn, Watch)> {
        let blocks = step.into == Form::Blocks;
        let said =
            "the world's log says it is done; a checkpoint of it so is on its way to the disk";
        let step = step.now(State::Turning, said);
        if let Err(e) = step.write(&self.dir) {
            eprintln!("worldd: tiles: {e}");
        }
        say(&step);
        let (told, hears) = channel();
        let watch = Watch {
            dir: self.dir,
            step,
            hears,
            copy: None,
            tried: None,
        };
        let turn = TilesTurn {
            blocks,
            written: true,
            told,
            point,
        };
        Some((turn, watch))
    }
}

/// The most one field of tiles may hold to be one record: a land edit writes the whole field, its own rows beside it.
const ONE_MOST: usize = replica::edit::WRITTEN_MOST - (1 << 20);

/// Whether every ground of `tree` can be one record; else how much of it has to go first.
fn fits(tree: &Tree) -> Result<(), String> {
    use replica::stream::far;
    let mut todo = vec![tree.root()];
    while let Some(h) = todo.pop() {
        let Some(n) = tree.node(h) else { continue };
        todo.extend_from_slice(tree.children(h).unwrap_or_default());
        for (k, v) in n.fields() {
            let Value::Array(rows) = v else { continue };
            if !replica::tree::in_blocks(*k, v) {
                continue;
            }
            let (bytes, squares) = (
                replica::encode::encoded_len(v),
                far::large(n.shared_fields()),
            );
            if bytes <= ONE_MOST && !squares {
                continue;
            }
            let over = (bytes.saturating_sub(ONE_MOST) * rows.len()).div_ceil(bytes.max(1));
            return Err(format!(
                "tiles.too-large: the ground has {} tiles, {:.1} MB; in one piece it may hold {:.1} MB, on {} squares \
                 of {} by {} tiles. Land has to go first, the last laid by its undo, or by an edit that takes its tiles away: \
                 {over} tiles at least{}",
                rows.len(),
                bytes as f64 / 1e6,
                ONE_MOST as f64 / 1e6,
                far::SQUARES_MOST,
                far::SQUARE_TILES,
                far::SQUARE_TILES,
                match squares {
                    true => ", and as many as lie on squares past those",
                    false => "",
                }
            ));
        }
    }
    Ok(())
}

/// Keeps `tree`'s ground in blocks, or not, on a copy in memory, reads that back as a start from a checkpoint does, and
/// compares everything there is in the two; how many nodes.
fn tried(tree: &Tree, blocks: bool) -> Result<usize, String> {
    use std::collections::BTreeMap;
    let bad =
        |r: replica::effects::Refusal| format!("tiles.not-the-same: {}: {}", r.name, r.detail);
    let mut to = tree.frozen();
    to.cut_fields(blocks);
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
        of.get(h)
            .map(|b| (*b).clone())
            .ok_or_else(|| replica::effects::Refusal {
                name: "checkpoint-missing",
                detail: "a record it names is not there".into(),
            })
    })
    .map_err(bad)?;
    let (was, is) = (tree.to_state(), back.to_state());
    if was != is {
        return Err("tiles.not-the-same: read back in its new form, the world is another".into());
    }
    Ok(was.nodes.len())
}

/// What waits for the clock's word on it.
pub struct Watch {
    dir: PathBuf,
    step: Step,
    hears: Receiver<Turned>,
    copy: Option<(Kept, Duration)>,
    /// How many things this start compared, and how long it took; none where a start before it did ([`Found::confirm`]).
    tried: Option<(usize, Duration)>,
}

/// Says on a thread of its own what the clock tells of the step: refused, or on the disk in the new form.
pub fn watch(w: Watch) {
    let run = move || {
        let Watch {
            dir,
            step,
            hears,
            copy,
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
                        ours: true,
                        copy: None,
                    };
                    of.refuse(step, &why);
                    return;
                }
                Turned::OnDisk => {
                    let _ = point("on-disk");
                    let Some((nodes, tried)) = tried else {
                        let said = "it is done: the start that did it ended before it said so, and a checkpoint of the \
                                    world so is on the disk";
                        let of = Found {
                            dir,
                            step: None,
                            ours: false,
                            copy: None,
                        };
                        of.now(step, State::Turned, said);
                        return;
                    };
                    let record =
                        at.map_or_else(String::new, |r| format!(" from record {r} of its log on"));
                    let copied = copy.map_or(Duration::ZERO, |(_, took)| took);
                    let same = format!(
                        "Its {nodes} things and every tile were compared, read back in the new form, and are the same. \
                         The start took {:.1} s longer for it ({:.1} s to copy the world, {:.1} s to compare)",
                        (copied + tried).as_secs_f64(),
                        copied.as_secs_f64(),
                        tried.as_secs_f64(),
                    );
                    let said = match copy {
                        Some((kept, _)) => format!(
                            "the world keeps its tiles in blocks{record}. {same}. A build from before cannot read the \
                             world any more: `deploy tiles <world> --into-one-piece` turns it back and loses nothing. \
                             For a world no build can serve, the copy in {KEPT}, {} bytes, is the world as it stood at \
                             record {}: what it wrote since is not in it",
                            kept.bytes, kept.record,
                        ),
                        None => format!(
                            "the world keeps its tiles in one piece{record}. {same}. A build from before reads it again, \
                             and nothing of it is lost"
                        ),
                    };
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

/// `worldd tiles --dir <world folder> [--into-blocks | --into-one-piece]`: how the world in the folder keeps its tiles, and
/// what was asked; with one of the two, asks this build to turn it at its next start. `deploy tiles` runs it with the build
/// a world is pinned to.
pub fn run(args: &[String]) -> i32 {
    let r = (|| -> Result<(), String> {
        let usage = "usage: worldd tiles --dir <world folder> [--into-blocks | --into-one-piece]";
        let at = args.iter().position(|a| a == "--dir");
        let dir = PathBuf::from(at.and_then(|k| args.get(k + 1)).ok_or(usage)?);
        let asked = |n: &str| args.iter().any(|a| a == n);
        let into = match (asked("--into-blocks"), asked("--into-one-piece")) {
            (true, false) => Form::Blocks,
            (false, true) => Form::OnePiece,
            (true, true) => return Err(usage.into()),
            (false, false) => {
                for line in tiles::tell(&dir)? {
                    println!("{line}");
                }
                return Ok(());
            }
        };
        if tiles::in_blocks(&dir)? == (into == Form::Blocks) {
            return Err(match into {
                Form::Blocks => "tiles.in-blocks: the world keeps its tiles in blocks already",
                Form::OnePiece => {
                    "tiles.in-one-piece: the world keeps its tiles in one piece already"
                }
            }
            .into());
        }
        if into == Form::Blocks {
            tiles::no_copy(&dir)?;
        }
        let meta = std::fs::read_to_string(dir.join("world.json"));
        let meta = parse(&meta.map_err(|e| format!("world.json: {e}"))?)?;
        let name = meta
            .get("name")
            .and_then(Json::str)
            .ok_or("world.json: no name")?;
        Step::asked(into, name, &this_build()?).write(&dir)?;
        println!("asked: this world's next start on this build turns it");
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
