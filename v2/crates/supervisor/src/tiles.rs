//! A world made before its tiles were kept in blocks, turned once (#10197).
//!
//! Such a world keeps each field of tiles in one record, and each land edit writes all of it. Its header, which its
//! whole log names, stays as it is; one entry on its root says that from there on its tiles are in blocks
//! (`replica::tree::F_IN_BLOCKS`). No world does that by itself: its operator asks for one world, on the build it is
//! pinned to (`deploy tiles <world> --into-blocks`), and its next start does it, or says why not and goes on as it was.
//!
//! The ask and what came of it are one small file in the world's folder, [`STEP`]. Each state is on the disk before what
//! it says is begun, so a start that finds one knows what the start before may have done:
//!
//! - `asked`: nothing done. A start of another build than the one asked leaves it.
//! - `begun`: the world as it was is being copied into [`KEPT`], and its ground tried in blocks on a copy in memory. The
//!   world itself is not written. A start that finds this was preceded by one that ended meanwhile: it is not tried
//!   again by itself, so no ask can keep a world from starting.
//! - `turning`: the entry may be in the log. The world itself says ([`replica::tree::marked`]).
//! - `turned`: it is, for good, and the newest checkpoint on the disk holds the world so.
//! - `refused`: it was not done, and why; the world is as it was.
//!
//! [`KEPT`] holds the world as it stood before: all that a start reads, its log and checkpoints with it, so the build
//! from before starts on it. It is the only way back to that build: what the world wrote since is not in it. It is made
//! under another name and has its own only when it is whole, with the folder's own rights. No backup, archive or view
//! reads it. Nobody takes it away but the operator (`deploy tiles <world> --remove-copy`).
//!
//! **The way back that loses nothing** is the same step the other way (`--into-one-piece`, [`Form::OnePiece`]): one more
//! entry, on the build that reads blocks, and the world is again one that the build from before reads, so a rollback to
//! it is allowed. It needs no copy. A ground that has grown past what one record may hold is refused, with how much of it
//! has to go first. [`KEPT`] is for a world that the new build cannot serve at all.
// Operations, not the engine: how long the world was away is wall-clock time (the wall-clock rule, K7).
#![allow(clippy::disallowed_methods)]

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use replica::encode::to_hex;
use replica::rules::json::{Value as Json, parse};

use crate::deploy::{
    After, Deploy, Probe, Rehearsal, Unit, copy_log, copy_support, rehearse_after, room_for,
    served_socket, state_path, watch_unit, write_whole,
};

/// The ask and what came of it, in the world's folder.
pub const STEP: &str = "tiles.step";
/// The world as it stood before it was turned, in its folder.
pub const KEPT: &str = "before-blocks";
/// [`KEPT`] while it is made.
const MAKING: &str = ".before-blocks.new";
/// What [`KEPT`] says of itself: the record it was taken at, its bytes and when.
const OF: &str = "copy.json";
const FORMAT: &str = "souls/tiles/1";
/// The line of a build's `worldd schemas` that says it can turn a world.
pub const SAYS: &str = "turns tiles-in-blocks";
/// The format of a world that was turned, as `worldd schemas` names it among what a build keeps and reads: a rollback
/// asks it (`deploy::as_kept`).
pub const TURNED_KEPT: &str = "turned 1";

/// How a world keeps its tiles, and so what a step turns it into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Blocks,
    OnePiece,
}

impl Form {
    pub fn name(self) -> &'static str {
        match self {
            Form::Blocks => "blocks",
            Form::OnePiece => "one-piece",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Asked,
    Begun,
    Turning,
    Turned,
    Refused,
}

impl State {
    const ALL: [(State, &str); 5] = [
        (State::Asked, "asked"),
        (State::Begun, "begun"),
        (State::Turning, "turning"),
        (State::Turned, "turned"),
        (State::Refused, "refused"),
    ];

    pub fn name(self) -> &'static str {
        let of = Self::ALL.iter().find(|(s, _)| *s == self);
        of.expect("each state has a name").1
    }
}

/// What [`STEP`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub into: Form,
    pub state: State,
    /// The world's name (its `world.json`'s) and the build asked, by the hash its pin has.
    pub world: String,
    pub build: String,
    /// One sentence for whoever asked: what was done, or why it was not.
    pub said: String,
}

impl Step {
    pub fn asked(into: Form, world: &str, build: &str) -> Step {
        Step {
            into,
            state: State::Asked,
            world: world.into(),
            build: build.into(),
            said: "asked; the world's next start does it".into(),
        }
    }

    /// The step in the world's folder `state`; none where nothing was ever asked. One that does not read is an error: a
    /// world must not be taken for one that was never turned.
    pub fn read(state: &Path) -> Result<Option<Step>, String> {
        let text = match std::fs::read_to_string(state.join(STEP)) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("tiles.step-unread: {e}")),
        };
        let bad = || "tiles.step-unread: it is not souls/tiles/1".to_owned();
        let v = parse(&text).map_err(|e| format!("tiles.step-unread: {e}"))?;
        let of = |k: &str| v.get(k).and_then(Json::str).ok_or_else(bad);
        if of("format")? != FORMAT {
            return Err(bad());
        }
        let name = of("state")?;
        let known = State::ALL.iter().find(|(_, n)| *n == name);
        let into = of("into")?;
        let forms = [Form::Blocks, Form::OnePiece];
        Ok(Some(Step {
            into: forms
                .into_iter()
                .find(|f| f.name() == into)
                .ok_or_else(bad)?,
            state: known.ok_or_else(bad)?.0,
            world: of("world")?.into(),
            build: of("build")?.into(),
            said: of("said")?.into(),
        }))
    }

    /// Puts it into the world's folder, whole, on the disk before this returns.
    pub fn write(&self, state: &Path) -> Result<(), String> {
        let text = Json::object([
            ("format", Json::s(FORMAT)),
            ("into", Json::s(self.into.name())),
            ("state", Json::s(self.state.name())),
            ("world", Json::s(&self.world)),
            ("build", Json::s(&self.build)),
            ("said", Json::s(&self.said)),
        ]);
        write_whole(state, STEP, &format!("{}\n", text.to_json()))
            .and_then(|()| std::fs::File::open(state)?.sync_all())
            .map_err(|e| format!("tiles.step-unwritten: {e}"))
    }

    pub fn now(self, state: State, said: impl Into<String>) -> Step {
        Step {
            state,
            said: said.into(),
            ..self
        }
    }
}

/// Whether the world in `state` was turned to blocks, as far as its folder says, and is not known to be back in one
/// piece: the word a rollback asks, which reads no world. A step that does not read counts as one: a build from before
/// must not be started on a world it may not read.
pub fn turned(state: &Path) -> bool {
    match Step::read(state) {
        Ok(step) => step.is_some_and(|s| match s.into {
            Form::Blocks => matches!(s.state, State::Turning | State::Turned),
            Form::OnePiece => s.state != State::Turned,
        }),
        Err(_) => true,
    }
}

/// The copy of the world as it stood before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    /// How many records the world's log had.
    pub record: u64,
    pub bytes: u64,
    /// When it was made, seconds since 1970.
    pub at: u64,
}

/// What the copy in `state` says of itself; none where there is none that is whole.
pub fn kept(state: &Path) -> Option<Kept> {
    let v = parse(&std::fs::read_to_string(state.join(KEPT).join(OF)).ok()?).ok()?;
    let n = |k: &str| match v.get(k) {
        Some(Json::Int(n)) => u64::try_from(*n).ok(),
        _ => None,
    };
    Some(Kept {
        record: n("record")?,
        bytes: n("bytes")?,
        at: n("at")?,
    })
}

fn io(at: &Path) -> impl Fn(std::io::Error) -> String {
    let at = at.file_name().unwrap_or_default().to_owned();
    move |e| format!("tiles.copy: {}: {e}", at.display())
}

/// Every file and folder under `dir`, on the disk; the files' bytes together.
fn synced(dir: &Path) -> Result<u64, String> {
    let mut bytes = 0;
    for e in std::fs::read_dir(dir).map_err(io(dir))? {
        let path = e.map_err(io(dir))?.path();
        let of = std::fs::metadata(&path).map_err(io(&path))?;
        if of.is_dir() {
            bytes += synced(&path)?;
        } else {
            let f = std::fs::File::open(&path).map_err(io(&path))?;
            f.sync_all().map_err(io(&path))?;
            bytes += of.len();
        }
    }
    let folder = std::fs::File::open(dir).map_err(io(dir))?;
    folder.sync_all().map_err(io(dir))?;
    Ok(bytes)
}

/// Refused where an earlier step's copy lies in `state`: whoever left it has not looked at it yet, and it is not another
/// step's to write over or to take away.
pub fn no_copy(state: &Path) -> Result<(), String> {
    match state.join(KEPT).exists() {
        false => Ok(()),
        true => Err(format!(
            "tiles.copy-there: {KEPT} holds a copy from an earlier step; look at it, then take it away (deploy tiles \
             <world> --remove-copy) and ask again"
        )),
    }
}

/// Copies the world in `state`, which nobody serves, into its [`KEPT`]: all that a start reads. Whole and on the disk, or
/// not at all; `at` is now, seconds since 1970. Refused with nothing copied where there is no room, and where a copy is
/// there already: whoever left it has not looked at it yet. `half` is called when its last file is written and it has no
/// name yet (a test ends the process there).
pub fn keep(
    state: &Path,
    at: u64,
    half: &mut dyn FnMut() -> Result<(), String>,
) -> Result<Kept, String> {
    let (to, making) = (state.join(KEPT), state.join(MAKING));
    no_copy(state)?;
    let _ = std::fs::remove_dir_all(&making);
    let r = (|| {
        std::fs::create_dir(&making).map_err(io(&making))?;
        let own = std::fs::metadata(state).map_err(io(state))?;
        std::fs::set_permissions(&making, own.permissions()).map_err(io(&making))?;
        let entries = state.join("entries");
        room_for(state, &making, &entries)?;
        copy_support(state, &making, &entries)?;
        let log = copy_log(state, &making, 0)?;
        let bytes = synced(&making)?;
        let kept = Kept {
            record: log.to,
            bytes,
            at,
        };
        let n = |n: u64| Json::Int(n.into());
        let of = Json::object([
            ("format", Json::s(FORMAT)),
            ("record", n(kept.record)),
            ("bytes", n(bytes)),
            ("at", n(at)),
        ]);
        write_whole(&making, OF, &format!("{}\n", of.to_json())).map_err(io(&making))?;
        half()?;
        std::fs::rename(&making, &to).map_err(io(&to))?;
        let folder = std::fs::File::open(state).map_err(io(state))?;
        folder.sync_all().map_err(io(state))?;
        Ok(kept)
    })();
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&making);
    }
    r
}

/// Takes the copy away, whole or half made: of a world that was not turned, which still is what it holds, or when its
/// operator says so.
pub fn let_go(state: &Path) -> Result<(), String> {
    let (whole, half) = (state.join(KEPT), state.join(MAKING));
    let gone = |r: std::io::Result<()>, at: &Path| match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(at)(e)),
        _ => Ok(()),
    };
    gone(std::fs::remove_dir_all(&half), &half)?;
    // It loses its name first, so that what has the name is always whole.
    gone(std::fs::rename(&whole, &half), &whole)?;
    gone(std::fs::remove_dir_all(&half), &half)
}

/// How the world in `state` keeps its tiles: as its header says, or since its operator had it turned. The folder's word,
/// which a start brings up to the world's own.
pub fn in_blocks(state: &Path) -> Result<bool, String> {
    let header = std::fs::read(state.join("header")).map_err(|e| format!("its header: {e}"))?;
    let header =
        replica::effects::Header::read(&header).map_err(|r| format!("its header: {}", r.name))?;
    Ok(header.tiles_in_blocks() || turned(state))
}

/// What a person reads before a world is turned, and after: which builds read it, and the way back.
pub const WAY_BACK: &str = "\
Until it is turned, a build from before tiles were kept in blocks still reads it, and a rollback to one is allowed. From \
the turn on only builds that know a turned world do (their `worldd schemas` says `kept-reads turned 1`), and a rollback to \
another is refused.\n\
The way back to such a build is `--into-one-piece`, on a build that reads blocks: it loses nothing, as long as the \
ground is no larger than one record may hold.\n\
For a world that no such build can serve there is a copy: `before-blocks` in the world's folder, the world as it stood \
at the start that turned it. By going back to it everything since is lost: what Souls did, said and made, every edit, \
who joined, and the public history. It can be served only where the world's log was never cut (its folder then has no \
`log.cut`).";

/// What a person reads before a world is turned back.
pub const BACK: &str = "\
Nothing of the world is lost by this. Once it is in one piece, a build from before tiles were kept in blocks reads it, \
and a rollback to one is allowed. Each land edit then writes the whole ground again. A build from \
before cannot read the land edits made between the two turns: while it serves, the world's archive and public history \
stand still (`archive`: `stopped`), and a build that reads blocks brings them up to date once it serves again.";

/// How long the world's own word on the step is waited for once it serves: its first checkpoint in the new form.
const SAID_WITHIN: Duration = Duration::from_secs(60);

/// What stays free beside a rehearsal, for the worlds that go on beside it, and the least one is begun with.
const FREE_LEFT: u64 = 1 << 30;
const LEAST: u64 = 256 << 20;

/// The memory free for a new process, bytes; none where the system does not say.
fn free_memory() -> Option<u64> {
    let said = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = said.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    Some(kb.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()? << 10)
}

/// A unit's `MemoryMax`, bytes: its world's limits drop-in's, else what `worldd@.service` gives every world.
pub fn memory_max(limits: Option<&str>) -> u64 {
    let of = |v: &str| {
        let v = v.trim();
        let (n, unit) = v.split_at(v.find(|c: char| !c.is_ascii_digit()).unwrap_or(v.len()));
        let by = match unit {
            "" => 1,
            "K" => 1 << 10,
            "M" => 1 << 20,
            "G" => 1 << 30,
            _ => return None,
        };
        n.parse::<u64>().ok()?.checked_mul(by)
    };
    limits
        .into_iter()
        .flat_map(str::lines)
        .filter_map(|l| l.trim().strip_prefix("MemoryMax="))
        .find_map(of)
        .unwrap_or(2 << 30)
}

/// What the rehearsal of a turn runs the build under: the least share of the processor, and no more than `memory`, where
/// the machine has a service manager to hold it to that (whether it has).
fn under(memory: u64) -> (Vec<String>, bool) {
    let scope = [
        "systemd-run",
        "--scope",
        "--quiet",
        "--collect",
        "-p",
        &format!("MemoryMax={memory}"),
        "-p",
        "MemorySwapMax=0",
        "-p",
        "CPUWeight=1",
    ]
    .map(String::from);
    let holds = Command::new("systemctl")
        .args(["is-system-running", "--quiet"])
        .status()
        .is_ok()
        && Command::new(&scope[0])
            .args(&scope[1..])
            .arg("true")
            .status()
            .is_ok_and(|s| s.success());
    let nice = ["nice", "-n", "19"].map(String::from);
    match holds {
        true => (scope.into_iter().chain(nice).collect(), true),
        false => (nice.into(), false),
    }
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

/// `deploy tiles <world>`, of the world in `state`: how it keeps its tiles, what was asked and what lies there. It only
/// reads.
pub fn tell(state: &Path) -> Result<Vec<String>, String> {
    let mut said = vec![match in_blocks(state)? {
        true => "the world keeps its tiles in blocks".to_owned(),
        false => {
            "the world keeps its tiles in one piece, as one made before there were blocks".into()
        }
    }];
    if let Some(step) = Step::read(state)? {
        said.push(format!("{}: {}", step.state.name(), step.said));
    }
    if let Some(k) = kept(state) {
        said.push(format!(
            "{KEPT}: the world as it stood at record {} of its log, {} s since 1970, {}",
            k.record,
            k.at,
            mb(k.bytes)
        ));
    }
    Ok(said)
}

/// `deploy tiles <world> --remove-copy`: takes the copy from before the turn away; what went.
pub fn remove_copy(state: &Path) -> Result<String, String> {
    let Some(k) = kept(state) else {
        return Err("tiles.no-copy: there is none".into());
    };
    let_go(state)?;
    Ok(format!(
        "gone: the world as it stood at record {} of its log, {}. No build from before blocks can be gone back to any \
         more",
        k.record,
        mb(k.bytes)
    ))
}

impl Deploy<'_> {
    /// `deploy tiles <world> --into-blocks`, or `--into-one-piece`: the build the world is pinned to, `build`, turns it on
    /// a scratch copy first; then the world is asked and restarted once, and watched as a deploy's. The last sentence
    /// says what was done; an error, why it was not, and how the world stands. `memory` is the world's own limit
    /// ([`memory_max`]).
    pub fn turn(
        &self,
        into: Form,
        build: &[u8],
        memory: u64,
        unit: &mut dyn Unit,
        probe: &mut Probe,
        note: &mut dyn FnMut(String),
    ) -> Result<String, String> {
        let state = state_path(self.root, &self.world);
        let of = crate::build_path(self.root, build);
        match (in_blocks(&state)?, into) {
            (true, Form::Blocks) => {
                return Err("tiles.in-blocks: the world keeps its tiles in blocks already".into());
            }
            (false, Form::OnePiece) => {
                return Err(
                    "tiles.in-one-piece: the world keeps its tiles in one piece already".into(),
                );
            }
            _ => {}
        }
        let said = Command::new(&of).arg("schemas").output();
        let said = said.map_err(|e| format!("tiles.build-unknown: {e}"))?;
        if !String::from_utf8_lossy(&said.stdout)
            .lines()
            .any(|l| l == SAYS)
        {
            return Err(
                "tiles.build-cannot: the build the world is pinned to cannot turn a world; one that can goes in first"
                    .into(),
            );
        }
        if into == Form::Blocks {
            no_copy(&state)?;
        }
        if unit.asleep() {
            return Err("tiles.asleep: the world sleeps; wake it first, then ask again".into());
        }
        let meta = std::fs::read_to_string(state.join("world.json"));
        let meta = parse(&meta.map_err(|e| format!("world.json: {e}"))?)?;
        let name = meta
            .get("name")
            .and_then(Json::str)
            .ok_or("world.json: no name")?;
        let words = match into {
            Form::Blocks => WAY_BACK,
            Form::OnePiece => BACK,
        };
        for line in words.lines() {
            note(line.to_owned());
        }
        let free = free_memory().map_or(u64::MAX, |f| f.saturating_sub(FREE_LEFT));
        let memory = memory.min(free);
        if memory < LEAST {
            return Err(format!(
                "tiles.no-memory: {} stay free beside a rehearsal, and that leaves it {}: nothing was done",
                mb(FREE_LEFT),
                mb(memory)
            ));
        }
        let (under, held) = under(memory);
        note(match held {
            true => format!(
                "the rehearsal may hold {} of memory; past that it is ended and the world is not asked",
                mb(memory)
            ),
            false => "no service manager here holds the rehearsal to a limit of memory".into(),
        });
        let had = Step::read(&state)?;
        let ask = Step::asked(into, name, &to_hex(build));
        let r = self.rehearse_turn(&of, build, &ask, under, probe)?;
        note(format!(
            "rehearsed on a scratch copy, its log's records replayed: {} intents fed, {} named ends{}{}",
            r.fed,
            r.ended,
            r.still_going(),
            r.peak
                .map_or_else(String::new, |p| format!(", {} of memory at most", mb(p)))
        ));
        ask.write(&state)?;
        let t0 = Instant::now();
        if let Err(why) = unit.restart() {
            match had {
                Some(step) => step.write(&state)?,
                None => {
                    std::fs::remove_file(state.join(STEP)).map_err(|e| format!("{why}; {e}"))?
                }
            }
            return Err(format!("{why}; the world was not asked and is as it was"));
        }
        note("asked and restarted".into());
        let socket = served_socket(self.root, &self.world);
        // Not before its start has the ask: until then it is the process that leaves that answers.
        let first = taken_up(&state, self.canary.start_within, &mut || unit.exited())
            .and_then(|()| watch_unit(&socket, &self.canary, probe, true, &mut || unit.exited()));
        let away = t0.elapsed();
        let watched = first.and_then(|()| {
            note(format!(
                "serving again after {:.1} s: the watch begins",
                away.as_secs_f64()
            ));
            watch_unit(&socket, &self.canary, probe, false, &mut || unit.exited())
        });
        let step = ended(&state, watched.is_ok());
        match (watched, step) {
            (Ok(()), Ok(Some(s))) if s.state == State::Turned => Ok(format!(
                "Turned. The world was away for {:.1} s, and healthy for {} s since. {}",
                away.as_secs_f64(),
                self.canary.window.as_secs(),
                s.said
            )),
            (Ok(()), Ok(Some(s))) if s.state == State::Turning => Err(format!(
                "tiles.not-on-disk: the world serves, and {} s on no checkpoint of it turned is on the disk: look at the \
                 disk and the world's checkpoints; no build from before can be gone back to until `deploy tiles` says \
                 turned",
                SAID_WITHIN.as_secs()
            )),
            (Ok(()), Ok(Some(s))) => Err(format!("not turned: {}", s.said)),
            (Ok(()), Ok(None)) => Err("tiles.unsaid: the world's folder holds no step".into()),
            (Ok(()), Err(why)) => Err(why),
            (Err(fault), _) => Err(self.gave_up(&state, ask, &fault, unit, probe)),
        }
    }

    /// The world did not serve, or not well, after `ask`, by `fault`: what is done about it, and how it stands. Where it
    /// may be turned it is left to its start; else it starts once more without the ask.
    fn gave_up(
        &self,
        state: &Path,
        ask: Step,
        fault: &str,
        unit: &mut dyn Unit,
        probe: &mut Probe,
    ) -> String {
        let into = ask.into;
        let may_be = || {
            Step::read(state).is_ok_and(|s| {
                s.is_some_and(|s| {
                    s.into == into && matches!(s.state, State::Turning | State::Turned)
                })
            })
        };
        let said = |fault: &str| match into {
            Form::Blocks => format!(
                "{fault}. The world may be turned, so no build from before can be gone back to as it is: \
                 --into-one-piece turns it back and loses nothing; if this build cannot serve it at all, mend it \
                 forward, or go back to the copy in {KEPT} (the runbook says how, and what is lost)"
            ),
            Form::OnePiece => format!(
                "{fault}. The world may be in one piece by now: `deploy tiles` says so once it has started"
            ),
        };
        if may_be() {
            return said(fault);
        }
        // Its start is ended first: one that is only slow could write the entry after the refusal, and a rollback asks the
        // step. One that cannot be ended keeps the step as it stands: no start tries it again by itself.
        if let Err(e) = unit.stop() {
            return format!(
                "{fault}; and its start could not be ended ({e}): `deploy tiles` says how the world stands"
            );
        }
        // It may have come that far as it ended.
        let late = may_be();
        let again = (|| {
            if !late {
                ask.now(State::Refused, format!("{fault}; the world is as it was"))
                    .write(state)?;
            }
            unit.restart()?;
            let socket = served_socket(self.root, &self.world);
            watch_unit(&socket, &self.canary, probe, true, &mut || unit.exited())
        })();
        match (again, late) {
            (Err(e), true) => said(&format!("{fault}; and started again: {e}")),
            (Err(e), false) => format!("{fault}; not turned; and without the ask: {e}"),
            // Its start has read the log by now, and says what is so.
            (Ok(()), _) => match ended(state, true) {
                Ok(Some(s)) if s.into == into && s.state == State::Turned => {
                    format!("{fault}; yet the world is turned, and serves")
                }
                Ok(Some(s)) if s.state == State::Refused => {
                    format!("{fault}; not turned: the world serves again as it was")
                }
                _ => said(fault),
            },
        }
    }

    /// The build on a scratch copy of the world, asked as the world will be: it turned it, and answers.
    fn rehearse_turn(
        &self,
        of: &Path,
        build: &[u8],
        ask: &Step,
        under: Vec<String>,
        probe: &mut Probe,
    ) -> Result<Rehearsal, String> {
        let state = state_path(self.root, &self.world);
        // As a deploy's own ([`Deploy::rehearse`]), under a name of its own.
        let short = &to_hex(build)[..15];
        let scratch = self.root.join("rehearsals").join(format!("{short}t"));
        let copied = |scratch: &Path| ask.write(scratch);
        let served = |scratch: &Path| match ended(scratch, true)? {
            Some(s) if s.state == State::Turned => Ok(()),
            Some(s) => Err(format!("not-turned: {}: {}", s.state.name(), s.said)),
            None => Err("not-turned: the copy says nothing of it".into()),
        };
        let after = After {
            copied: Some(&copied),
            served: Some(&served),
            under,
        };
        // Whether the ground fits in one piece is asked of the world as it is now: some records ago it may have held land
        // that its creator has taken back since.
        let window = match ask.into {
            Form::Blocks => self.window,
            Form::OnePiece => 0,
        };
        let r = rehearse_after(of, &state, &scratch, window, &self.canary, probe, &after);
        if r.is_ok() {
            let _ = std::fs::remove_dir_all(&scratch);
        }
        r.map_err(|why| format!("{why}; the world was not asked and is as it was"))
    }
}

/// Waits until a start has taken up what `state` asks: a service manager restarts a world while its old process still
/// serves, and that one leaves the ask as it is.
fn taken_up(
    state: &Path,
    within: Duration,
    exited: &mut dyn FnMut() -> Option<String>,
) -> Result<(), String> {
    let until = Instant::now() + within;
    loop {
        if Step::read(state)?.is_some_and(|s| s.state != State::Asked) {
            return Ok(());
        }
        if let Some(why) = exited() {
            return Err(why);
        }
        if Instant::now() >= until {
            return Err(format!(
                "tiles.not-taken-up: no start read the ask in {} s",
                within.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The step in `state` once it has come to an end; as it stands where it has not within [`SAID_WITHIN`], or at once
/// where nobody serves it any more (`serves`).
fn ended(state: &Path, serves: bool) -> Result<Option<Step>, String> {
    let until = Instant::now() + SAID_WITHIN;
    loop {
        let step = Step::read(state)?;
        let over = |s: &Step| matches!(s.state, State::Turned | State::Refused);
        if !serves || step.as_ref().is_none_or(over) || Instant::now() >= until {
            return Ok(step);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("tiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_worlds_memory_is_its_own_limit_else_every_worlds() {
        assert_eq!(memory_max(None), 2 << 30);
        assert_eq!(memory_max(Some("[Service]\nMemoryMax=8G\n")), 8 << 30);
        assert_eq!(memory_max(Some("MemoryMax=3072M")), 3 << 30);
        for bad in ["infinity", "", "8Q", "99999999999G"] {
            assert_eq!(memory_max(Some(&format!("MemoryMax={bad}"))), 2 << 30);
        }
    }

    #[test]
    fn a_step_reads_back_as_it_was_written_and_one_that_does_not_read_counts_as_turned() {
        let d = dir("step");
        assert_eq!(Step::read(&d), Ok(None));
        assert!(!turned(&d), "nothing was ever asked here");
        let all = |into| State::ALL.map(|(state, name)| (into, state, name));
        let forms = [Form::Blocks, Form::OnePiece];
        for (into, state, name) in forms.into_iter().flat_map(all) {
            let step = Step::asked(into, "a world", "ab12").now(state, "said \"so\"\n");
            step.write(&d).unwrap();
            assert_eq!(Step::read(&d), Ok(Some(step)));
            let holds = match into {
                Form::Blocks => matches!(state, State::Turning | State::Turned),
                Form::OnePiece => state != State::Turned,
            };
            assert_eq!(turned(&d), holds, "{} {name}", into.name());
        }
        for bad in [
            "",
            "{}",
            "{\"format\":\"souls/tiles/2\",\"state\":\"asked\"}",
        ] {
            std::fs::write(d.join(STEP), bad).unwrap();
            assert!(Step::read(&d).is_err(), "{bad}");
            assert!(turned(&d));
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Nothing is judged by what the process that leaves answers: only a start takes up the ask.
    #[test]
    fn the_world_is_watched_once_its_start_has_the_ask() {
        let d = dir("taken-up");
        let ask = Step::asked(Form::Blocks, "a world", "ab12");
        ask.write(&d).unwrap();
        let (soon, long) = (Duration::from_millis(200), Duration::from_secs(60));
        let late = taken_up(&d, soon, &mut || None).unwrap_err();
        assert!(late.starts_with("tiles.not-taken-up"), "{late}");
        let ended = taken_up(&d, long, &mut || Some("it ended".into()));
        assert_eq!(ended, Err("it ended".into()));
        let mut asked = 0;
        let taken = taken_up(&d, long, &mut || {
            asked += 1;
            if asked == 3 {
                ask.clone().now(State::Begun, "").write(&d).unwrap();
            }
            None
        });
        assert_eq!((taken, asked), (Ok(()), 3));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A start that is given up is ended before the refusal is written, so that it cannot write the entry after it; what it
    /// wrote as it ended stands, and one that cannot be ended keeps its step.
    #[test]
    fn a_start_given_up_is_ended_before_the_refusal_is_written() {
        use directoryd::directory::store::Memory;
        use replica::ids::{Id, Scope};

        /// What a stop finds and does; a restart says what it finds, and fails, so nothing is watched here.
        struct Stand {
            state: std::path::PathBuf,
            ends: Result<Option<State>, String>,
            saw: Vec<(&'static str, State)>,
        }
        impl Stand {
            fn see(&mut self, what: &'static str) -> Step {
                let step = Step::read(&self.state).unwrap().unwrap();
                self.saw.push((what, step.state));
                step
            }
        }
        impl Unit for Stand {
            fn restart(&mut self) -> Result<(), String> {
                self.see("restart");
                Err("stand-in: restarted".into())
            }
            fn stop(&mut self) -> Result<(), String> {
                let step = self.see("stop");
                if let Some(as_it_ends) = self.ends.clone()? {
                    step.now(as_it_ends, "as it ended").write(&self.state)?;
                }
                Ok(())
            }
        }
        let root = dir("given-up");
        let world = crate::World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        std::fs::create_dir_all(&state).unwrap();
        let store = Memory::default();
        let second = Duration::from_secs(1);
        let deploy = Deploy {
            store: &store,
            root: &root,
            world,
            canary: crate::deploy::Canary {
                window: second,
                start_within: second,
                answer_within: second,
                every: second,
            },
            window: 0,
            leave_asleep: false,
        };
        use State::{Begun, Refused, Turned, Turning};
        for into in [Form::Blocks, Form::OnePiece] {
            let given_up = |left: State, ends: Result<Option<State>, String>| {
                let ask = Step::asked(into, "a world", "ab12");
                ask.clone().now(left, "").write(&state).unwrap();
                let mut unit = Stand {
                    state: state.clone(),
                    ends,
                    saw: Vec::new(),
                };
                let said = deploy.gave_up(&state, ask, "slow", &mut unit, &mut Probe::Ask(0));
                println!("{}: {left:?}: {said}", into.name());
                (unit.saw, Step::read(&state).unwrap().unwrap().state, said)
            };
            let (saw, is, said) = given_up(Begun, Ok(None));
            assert_eq!(saw, [("stop", Begun), ("restart", Refused)]);
            assert!(is == Refused && said.contains("not turned"), "{said}");
            for late in [Turning, Turned] {
                let (saw, is, said) = given_up(Begun, Ok(Some(late)));
                assert_eq!(saw, [("stop", Begun), ("restart", late)]);
                assert!(is == late && said.contains(". The world may be"), "{said}");
            }
            let (saw, is, said) = given_up(Begun, Err("it hangs".into()));
            assert_eq!(saw, [("stop", Begun)]);
            assert!(is == Begun && said.contains("it hangs"), "{said}");
            for done in [Turning, Turned] {
                let (saw, is, said) = given_up(done, Ok(None));
                assert!(saw.is_empty() && is == done, "{said}");
                assert!(said.contains(". The world may be"), "{said}");
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
