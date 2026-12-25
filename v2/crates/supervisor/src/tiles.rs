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
//! - `turned`: it is, for good.
//! - `refused`: it was not done, and why; the world is as it was.
//!
//! [`KEPT`] holds the world as it stood before: all that a start reads, its log and checkpoints with it, so the build
//! from before starts on it. It is the only way back to that build: what the world wrote since is not in it. It is made
//! under another name and has its own only when it is whole, with the folder's own rights. No backup, archive or view
//! reads it. Nobody takes it away but the operator (`deploy tiles <world> --remove-copy`).

use std::path::Path;

use replica::rules::json::{Value as Json, parse};

use crate::deploy::{copy_log, copy_support, room_for, write_whole};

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
    pub state: State,
    /// The world's name (its `world.json`'s) and the build asked, by the hash its pin has.
    pub world: String,
    pub build: String,
    /// One sentence for whoever asked: what was done, or why it was not.
    pub said: String,
}

impl Step {
    pub fn asked(world: &str, build: &str) -> Step {
        Step {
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
        Ok(Some(Step {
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

/// Whether the world in `state` was turned, as far as its folder says: the word a rollback asks, which reads no world.
/// A step that does not read counts as one: a build from before must not be started on a world it may not read.
pub fn turned(state: &Path) -> bool {
    match Step::read(state) {
        Ok(step) => step.is_some_and(|s| matches!(s.state, State::Turning | State::Turned)),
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

/// Copies the world in `state`, which nobody serves, into its [`KEPT`]: all that a start reads. Whole and on the disk, or
/// not at all; `at` is now, seconds since 1970. Refused with nothing copied where there is no room, and where a copy is
/// there already: whoever left it has not looked at it yet. `half` is called when its last file is written and it has no
/// name yet (a test ends the process there).
pub fn keep(state: &Path, at: u64, half: &mut dyn FnMut() -> Result<(), String>) -> Result<Kept, String> {
    let (to, making) = (state.join(KEPT), state.join(MAKING));
    if to.exists() {
        return Err(format!(
            "tiles.copy-there: {KEPT} holds a copy from an earlier step; look at it, then take it away (deploy tiles \
             <world> --remove-copy) and ask again"
        ));
    }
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
    fn a_step_reads_back_as_it_was_written_and_one_that_does_not_read_counts_as_turned() {
        let d = dir("step");
        assert_eq!(Step::read(&d), Ok(None));
        assert!(!turned(&d), "nothing was ever asked here");
        for (state, name) in State::ALL {
            let step = Step::asked("a world", "ab12").now(state, "said \"so\"\n");
            step.write(&d).unwrap();
            assert_eq!(Step::read(&d), Ok(Some(step)));
            let holds = matches!(state, State::Turning | State::Turned);
            assert_eq!(turned(&d), holds, "{name}");
        }
        for bad in ["", "{}", "{\"format\":\"souls/tiles/2\",\"state\":\"asked\"}"] {
            std::fs::write(d.join(STEP), bad).unwrap();
            assert!(Step::read(&d).is_err(), "{bad}");
            assert!(turned(&d));
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
