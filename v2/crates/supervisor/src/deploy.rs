//! Deploy and roll back one world (Engine v2 O7, #2804): a new build reaches one world at a time, and a bad one is
//! taken back by the machine. Runbook: `v2/docs/runbook/deploy-and-roll-back.md`.
//!
//! 1. **Rehearse** ([`rehearse`]): on a scratch copy of the world's folder, never the served one, the new build starts
//!    as `worldd serve` from the log as it stood `window` records ago and is fed the intents those records took (the recorded inputs,
//!    I4's [`ANSWERED`] rows), a tick's at a time, each once the last tick's own intents have ended or its wait has
//!    passed. It passes when it starts, gives every fed intent a named end and answers the probe ([`Probe`]); an act the
//!    copy accepted and says lasts past the rehearsal's longest wait has none to give and is named as still going; any
//!    other left with no end is named (`rehearsal.unanswered: ...: <soul> <verb> <target> (sequence n)` with the copy's
//!    last answer and the world's). Invariants, not hashes: two builds fed the same inputs need not write the same
//!    bytes.
//! 2. **Canary** ([`watch`]): the world's pin is set to the new build (one conditional write, W8) and the world is
//!    restarted. It must serve within `start_within` and answer the probe within `answer_within`, every
//!    `every`, for `window`. The first miss is a fault, by name: `canary.not-serving`, `canary.unanswered`,
//!    `canary.refused` (with the world's reason).
//! 3. **Roll back** ([`roll_back`]): code rolls back, data never. If the new build wrote any record, or it cannot be
//!    told, the old build must read every schema the new one writes (T6; asked of the two builds, not of the log)
//!    and every format it keeps a world in, or the rollback is refused (`rollback.schema-unread`,
//!    `rollback.kept-unread`) and the world keeps running what it runs. Otherwise the pin goes
//!    back and the world is restarted.
//!
//! A release's library entries for the world, when it staged them (`<state>/entries.next`, `worldd entries stage`),
//! go with the build: the rehearsal runs on them, the restart after the pin takes them (the world's own kept as
//! `entries.before`), and a rollback puts the world's own back whole only when the new build wrote nothing; otherwise
//! it puts back the kinds the old build cannot read ([`Deploy::roll_back_with`], #9512).
//!
//! A build's folder is `builds/<hash>/`; it is started as the launcher starts it, `worldd serve --dir <state>` (C1,
//! #3365), and `worldd schemas` prints `reads <hash>` and `writes <hash>` lines and the formats beside them ([`Schemas`]). The served log is `<state>/log`; the
//! world's socket is the placed world's `<root>/../run/<world>.sock` (`place-world.sh`), else `<state>/gateway.sock`.
//! A rehearsal runs with `WORLDD_REHEARSAL=1` in its environment and serves `<scratch>/gateway.sock` (O18b, #3498).
//! Its environment is otherwise cleared to a few process basics ([`REHEARSAL_ENV`]), so whatever build it runs never
//! sees the shared store or the backup bucket, claims nothing and ships nothing: the live world's claim, epoch and
//! archive stay as they were.
// Deploying is operations, not the engine: its windows and timelines are wall-clock time (the wall-clock rule, K7).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use directoryd::backup::SUPPORT;
use directoryd::directory::store::Store;
use replica::effects::{Actor, read_id};
use replica::encode::Name;
use replica::encode::{Value, decode, encode, to_hex};
use replica::ids::{Id, Scope, sha256};
use replica::intents::Intent;
use replica::sync::wire;
use sim::log::compact::{cut_path, read_cut};
use sim::log::{FileStore, Header, Log, Recovered, look};

use crate::{World, build_path, pin, set_pin};

/// The field of a world's tick record that lists the intents it answered (`worldd::answers::ANSWERED`): rows
/// `{1: actor, 2: sequence, 3: intent id, 4: answer frame, 5: intent}`.
pub const ANSWERED: u64 = 3;

/// The served log of a world's state folder.
pub fn log_path(state: &Path) -> PathBuf {
    state.join("log")
}

/// The gateway socket `worldd serve` binds in a folder when none is named.
pub fn socket_path(state: &Path) -> PathBuf {
    state.join("gateway.sock")
}

/// The socket a world on this machine serves: a placed world's (`place-world.sh` names it in `WORLDD_SOCKET`, under
/// `<root>/../run/`, since a world folder's path is too long for one), else its folder's own.
pub fn served_socket(root: &Path, world: &World) -> PathBuf {
    let run = root.join("../run");
    if run.is_dir() {
        run.join(format!("{}.sock", world.name()))
    } else {
        socket_path(&state_path(root, world))
    }
}

/// The only settings of the deploy's environment a rehearsal's build is given (with `WORLDD_REHEARSAL=1`): the
/// process basics `worldd serve` needs on any machine. Everything else is cleared, so the build never sees the shared
/// store a served world claims and ships its history to (`$WORLDD_STORE`, the directory's `$DIRECTORY_STORE_URL` and
/// their keys), the backup bucket, the live socket, the live pin (`$WORLDD_BUILD`) or the service manager
/// (`$NOTIFY_SOCKET`). With the store, a build serving the scratch copy would take the live world's claim at a new
/// epoch (`worldd::shipping::take_over`) and write the live archive. Cleared by the deploy, not left to the build, so a
/// build that predates this rule (a rollback's) and a setting added later are kept out too.
pub const REHEARSAL_ENV: [&str; 8] = [
    "PATH",
    "HOME",
    "TMPDIR",
    "LANG",
    "LC_ALL",
    "TZ",
    "RUST_LOG",
    "RUST_BACKTRACE",
];

/// What `worldd serve` reads from a world's folder besides its log and checkpoints, beside the files its backup keeps
/// together ([`SUPPORT`]): all of it is copied into a rehearsal's scratch folder. A fork's `boot` pins its support (its
/// facts, the entries it was made with, kinds, `moves.json`, `entry.json` and `bodies.json`) and `serve` refuses a fork
/// without it or with any of them changed; an entry `boot` does not name is taken only as a kind the release added since
/// (`served-fork-support-mismatch` otherwise, #6802), and a pin this build makes otherwise only from `world.kinds`
/// (#7715). Every world reads its entry, its body catalogue and the code hatches its entries name.
const FOLDER: [&str; 3] = ["world.json", "facts.json", "header"];

/// Whether a world's folder is a fork's: one made from a template or another world (`worldd fork --template`, which
/// writes `"fork": true` in its `world.json`). A fork starts from its checkpoint, not from an import's part.
fn is_fork(state: &Path) -> bool {
    std::fs::read_to_string(state.join("world.json")).is_ok_and(|t| {
        t.split_whitespace()
            .collect::<String>()
            .contains("\"fork\":true")
    })
}

/// A world's checkpoints (`checkpoints/ckpt-<record, 20 digits>`), by the log record each was taken at, oldest first.
fn checkpoints(state: &Path) -> Vec<(u64, PathBuf)> {
    let mut out: Vec<(u64, PathBuf)> = std::fs::read_dir(state.join("checkpoints"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let n = name.strip_prefix("ckpt-").filter(|n| n.len() == 20)?;
            Some((n.parse().ok()?, e.path()))
        })
        .collect();
    out.sort();
    out
}

/// A release's library entries for a world (`worldd entries stage`): `<state>/entries.next`, the world's whole
/// `entries/` with the release's changes. When it is there, the rehearsal runs on it instead of the world's own, and
/// the restart after the pin takes it ([`swap_entries`]); otherwise the world keeps the entries it has.
pub const ENTRIES_NEXT: &str = "entries.next";
/// Where a deploy that took [`ENTRIES_NEXT`] keeps the entries it replaced: `<state>/entries.before`.
pub const ENTRIES_BEFORE: &str = "entries.before";

/// Two folders of one file system change places in one step (Linux and macOS): at every moment each name holds one of
/// them, whole. A file system that cannot is [`no_exchange`].
pub fn exchange(a: &Path, b: &Path) -> std::io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    Ok(renameat_with(CWD, a, CWD, b, RenameFlags::EXCHANGE)?)
}

/// Whether an [`exchange`] failed because the file system or the kernel has none.
pub fn no_exchange(e: &std::io::Error) -> bool {
    use rustix::io::Errno;
    [Errno::INVAL, Errno::NOSYS, Errno::NOTSUP, Errno::OPNOTSUPP]
        .iter()
        .any(|n| e.raw_os_error() == Some(n.raw_os_error()))
}

/// The digest of the entries the world last served, in its folder (`worldd`'s start writes it).
pub const ENTRIES_SERVED: &str = "entries.served";
/// While a swap runs: the digest of the set it takes out of `entries/` and the name that set goes to. Left there, the
/// swap was killed ([`settle_entries`]).
const ENTRIES_SWAPPING: &str = "entries.swapping";
/// What [`ENTRIES_SWAPPING`] says of a set of no files.
const NO_FILES: &str = "none";

/// The digest of the set under `at`, each file's path in it and its bytes: none for no folder, no file, or one that
/// does not read.
pub fn entries_digest(at: &Path) -> Option<String> {
    fn walk(at: &Path, under: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
        for e in std::fs::read_dir(at)? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, under, out)?;
            } else {
                let name = p.strip_prefix(under).unwrap_or(&p).display().to_string();
                out.push(format!("{} {name}\n", to_hex(&sha256(&std::fs::read(&p)?))));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(at, at, &mut files).ok()?;
    files.sort();
    (!files.is_empty()).then(|| to_hex(&sha256(files.concat().as_bytes())))
}

/// `<state>/<name>` with `text`, on the disk before it has its name: a kill leaves what was there or this, whole.
pub fn write_whole(state: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let building = state.join(format!(".{name}.new"));
    std::fs::write(&building, text)?;
    std::fs::File::open(&building)?.sync_all()?;
    std::fs::rename(&building, state.join(name))
}

/// Swaps `<state>/entries` for [`ENTRIES_NEXT`] (`forward`), the replaced ones kept as [`ENTRIES_BEFORE`], or back.
/// The world is restarted right after either, so it reads one whole set. The two folders change places in one step
/// ([`exchange`]) and the one taken out is then renamed, so a deploy killed at any moment leaves `entries/` whole, the
/// old set or the new (#9483: between two renames there was none, and a world without starts with no kinds). On a file
/// system without that step it is two renames. When the second step fails, the first is undone. A swap the same way that
/// was killed is finished first, and is all there is to do when nothing else is staged.
pub fn swap_entries(state: &Path, forward: bool) -> std::io::Result<()> {
    swap_by(state, forward, &exchange, &mut |_| {})
}

/// A swap that was killed and is finished ([`settle_entries`]).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settled {
    /// The release's set came in, and the world's own is [`ENTRIES_BEFORE`]; else the way back.
    pub forward: bool,
    /// The release's came in, and the set taken out is still the one the world last served ([`ENTRIES_SERVED`]): it was
    /// not started on the release's, which may still go back. The note stays while it is so.
    pub unserved: bool,
}

/// Finishes a swap that was killed (#9483), by the note it leaves ([`ENTRIES_SWAPPING`]): the set it took out gets the
/// name it was on its way to, so [`ENTRIES_NEXT`] never holds the world's old entries, which a stage would remove and a
/// deploy would take for the release's. Where the folders are not as a killed swap leaves them, an error by name, and
/// nothing is moved.
pub fn settle_entries(state: &Path) -> Result<Option<Settled>, String> {
    let note = state.join(ENTRIES_SWAPPING);
    let said = match std::fs::read_to_string(&note) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("entries.swap-unsettled: {ENTRIES_SWAPPING}: {e}")),
    };
    let holds = |name: &str| {
        let at = state.join(name);
        at.is_dir()
            .then(|| entries_digest(&at).unwrap_or(NO_FILES.into()))
    };
    let unsettled = || {
        format!(
            "entries.swap-unsettled: a swap of entries/ was killed, and neither it nor {ENTRIES_NEXT} nor \
             {ENTRIES_BEFORE} is as it left them ({ENTRIES_SWAPPING}: {}): nothing is moved",
            said.trim()
        )
    };
    let io = |e: std::io::Error| format!("entries.swap-unsettled: {e}");
    let (was, to) = said.trim().split_once(' ').ok_or_else(unsettled)?;
    let from = match to {
        ENTRIES_BEFORE => ENTRIES_NEXT,
        ENTRIES_NEXT => ENTRIES_BEFORE,
        _ => return Err(unsettled()),
    };
    let (live, was) = (state.join("entries"), Some(was.to_owned()));
    if holds("entries") == was {
        // Killed before the exchange, or undone.
        std::fs::remove_file(&note).map_err(io)?;
        return Ok(None);
    }
    if live.is_dir() && !state.join(to).exists() && holds(from) == was {
        std::fs::rename(state.join(from), state.join(to)).map_err(io)?;
    } else if !live.exists() && holds(to) == was && state.join(from).is_dir() {
        // Between the two renames of a file system without the exchange.
        std::fs::rename(state.join(from), &live).map_err(io)?;
    } else if !live.is_dir() || holds(to) != was {
        return Err(unsettled());
    }
    let served = std::fs::read_to_string(state.join(ENTRIES_SERVED)).ok();
    let forward = to == ENTRIES_BEFORE;
    // On the way back nothing is left to undo, and a later stage takes the set the note names away.
    let unserved = forward && served.map(|d| d.trim().to_owned()) == was;
    if !unserved {
        std::fs::remove_file(&note).map_err(io)?;
    }
    Ok(Some(Settled { forward, unserved }))
}

/// [`swap_entries`] by `exchange`; `at` is told each step done (the tests look at what a kill there would leave).
fn swap_by(
    state: &Path,
    forward: bool,
    exchange: &dyn Fn(&Path, &Path) -> std::io::Result<()>,
    at: &mut dyn FnMut(&str),
) -> std::io::Result<()> {
    let (live, next, before) = (
        state.join("entries"),
        state.join(ENTRIES_NEXT),
        state.join(ENTRIES_BEFORE),
    );
    // (where the live set goes, its name, what comes in)
    let (out, name, cur) = match forward {
        true => (&before, ENTRIES_BEFORE, &next),
        false => (&next, ENTRIES_NEXT, &before),
    };
    let note = state.join(ENTRIES_SWAPPING);
    let settled = settle_entries(state).map_err(std::io::Error::other)?;
    if let Some(s) = settled.filter(|s| s.forward == forward) {
        if !cur.is_dir() {
            let _ = std::fs::remove_file(&note);
            return Ok(());
        }
        // Another set to swap in, and the world was never started on the one there: that one goes, so the set the
        // world last served is the one kept, not deleted for one it never had.
        if s.unserved {
            exchange(&live, out)?;
            settle_entries(state).map_err(std::io::Error::other)?;
        }
    }
    if !live.is_dir() {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    if forward {
        let _ = std::fs::remove_dir_all(&before);
        at("cleared");
    }
    let was = entries_digest(&live).unwrap_or(NO_FILES.into());
    write_whole(state, ENTRIES_SWAPPING, &format!("{was} {name}\n"))?;
    at("noted");
    let swapped = match exchange(&live, cur) {
        Ok(()) => {
            at("exchanged");
            std::fs::rename(cur, out).inspect_err(|_| {
                let _ = exchange(&live, cur);
            })
        }
        Err(e) if no_exchange(&e) => std::fs::rename(&live, out).and_then(|()| {
            at("out");
            std::fs::rename(cur, &live).inspect_err(|_| {
                let _ = std::fs::rename(out, &live);
            })
        }),
        Err(e) => Err(e),
    };
    if swapped.is_err() {
        // Undone: the note goes too.
        let _ = settle_entries(state);
        return swapped;
    }
    at("named");
    std::fs::remove_file(&note)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// A world's state folder on this machine.
pub fn state_path(root: &Path, world: &World) -> PathBuf {
    root.join("worlds").join(world.name())
}

/// Real time in microseconds since 1970, the clock intents' expiries are on.
pub fn now_us() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as i64)
}

/// What the canary sends a world, again and again: a healthy world answers it within `answer_within`.
///
/// Releases use [`Probe::Operator`]: a separate unpaired identity enters through C3/K10, commits an ordinary
/// `eden:describe` on its own body, and retires through the same lifecycle. A durable, locked recovery receipt
/// precedes every send, so interrupted watches recover the same pending actor before creating another body.
/// [`Probe::Ask`] remains the non-mutating root-sync diagnostic; [`Probe::Act`] is for a caller-owned test body.
pub enum Probe {
    /// The sync ask's number, counted up.
    Ask(u64),
    Act(Box<Intent>),
    /// O18d: a fresh, unpaired operator identity, with crash recovery owned by its deployment receipt.
    Operator(OperatorProbe),
}

impl Probe {
    pub fn operator(receipt: &Path) -> Result<Self, String> {
        OperatorProbe::open(receipt).map(Self::Operator)
    }

    /// The bytes to send, and the number its answer carries.
    fn next(&mut self) -> Option<(Vec<u8>, u64)> {
        match self {
            Probe::Ask(n) => {
                *n += 1;
                let ask = [
                    (wire::ASK, Value::Uint(*n)),
                    (wire::IDS, Value::Array(Vec::new())),
                ];
                Some((encode(&Value::Map(ask.into())).unwrap_or_default(), *n))
            }
            Probe::Act(intent) => {
                let t = now_us();
                intent.sequence = intent.sequence.max(t as u64 - 1) + 1;
                intent.expiry = t + 5_000_000;
                Some((
                    encode(&intent.to_value()).unwrap_or_default(),
                    intent.sequence,
                ))
            }
            Probe::Operator(_) => None,
        }
    }

    /// The end `frame` names when it answers the probe sent as `n`; `None` for any other frame.
    fn answered(&self, frame: &[u8], n: u64) -> Option<End> {
        match self {
            Probe::Ask(_) => {
                let Value::Map(m) = decode(frame).ok()?.value else {
                    return None;
                };
                if m.get(&wire::ASK) != Some(&Value::Uint(n)) {
                    return None;
                }
                // The world's version, and its root's hash as sealed now.
                let root = match m.get(&wire::IDS) {
                    Some(Value::Array(h)) => {
                        matches!(h.as_slice(), [Value::Bytes(b)] if !b.is_empty())
                    }
                    _ => false,
                };
                Some(match m.get(&wire::REFUSED) {
                    Some(Value::Text(r)) => End::Refused(r.as_str().to_owned()),
                    _ if root && m.contains_key(&1) => End::Receipt,
                    _ => End::Unnamed,
                })
            }
            Probe::Act(_) => read_answer(frame).and_then(|(q, e)| (q == n).then_some(e)),
            Probe::Operator(_) => None,
        }
    }
}

/// A narrow recovery receipt, not a user profile or pairing. The stable sibling lock is held even while the
/// receipt is atomically replaced; two watches can never share the identity or its sequence.
pub struct OperatorProbe {
    receipt: PathBuf,
    _lock: File,
    actor: Id,
    sequence: u64,
    pending: bool,
    joined: bool,
    basis: Option<Value>,
}

impl OperatorProbe {
    fn open(receipt: &Path) -> Result<Self, String> {
        let parent = receipt.parent().ok_or("canary.probe-receipt: no parent")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("canary.probe-receipt: {e}"))?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(receipt.with_extension("probe.lock"))
            .map_err(|e| format!("canary.probe-receipt: {e}"))?;
        lock.try_lock()
            .map_err(|_| "canary.probe-busy: another watch owns the probe".to_owned())?;
        let saved = match std::fs::read(receipt) {
            Ok(b) => {
                let Value::Map(m) = decode(&b)
                    .map_err(|_| "canary.probe-receipt: invalid record")?
                    .value
                else {
                    return Err("canary.probe-receipt: invalid record".into());
                };
                let actor = m
                    .get(&1)
                    .and_then(|v| read_id(v).ok())
                    .ok_or("canary.probe-receipt: no actor")?;
                let (Some(Value::Uint(sequence)), Some(Value::Uint(1..=3))) =
                    (m.get(&2), m.get(&3))
                else {
                    return Err("canary.probe-receipt: invalid pending phase".into());
                };
                Some((actor, *sequence))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("canary.probe-receipt: {e}")),
        };
        let (actor, sequence, pending) = match saved {
            Some((actor, sequence)) => (actor, sequence, true),
            None => {
                let mut scope = [0; 16];
                File::open("/dev/urandom")
                    .and_then(|mut f| f.read_exact(&mut scope))
                    .map_err(|e| format!("canary.probe-identity: {e}"))?;
                (
                    Id::new(Scope(scope), 1).ok_or("canary.probe-identity: invalid identity")?,
                    0,
                    false,
                )
            }
        };
        Ok(Self {
            receipt: receipt.to_path_buf(),
            _lock: lock,
            actor,
            sequence,
            pending,
            joined: false,
            basis: None,
        })
    }

    fn save(&mut self, phase: u64) -> Result<(), String> {
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, self.actor.to_value()),
            (2, Value::Uint(self.sequence)),
            (3, Value::Uint(phase)),
        ])))
        .map_err(|e| format!("canary.probe-receipt: {e}"))?;
        let temporary = self.receipt.with_extension("probe.tmp");
        let mut f = File::create(&temporary).map_err(|e| format!("canary.probe-receipt: {e}"))?;
        f.write_all(&bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("canary.probe-receipt: {e}"))?;
        std::fs::rename(&temporary, &self.receipt)
            .map_err(|e| format!("canary.probe-receipt: {e}"))?;
        self.sync_parent()?;
        self.pending = true;
        Ok(())
    }

    fn sync_parent(&self) -> Result<(), String> {
        File::open(
            self.receipt
                .parent()
                .ok_or("canary.probe-receipt: no parent")?,
        )
        .and_then(|f| f.sync_all())
        .map_err(|e| format!("canary.probe-receipt: {e}"))
    }

    fn version(&mut self, s: &mut UnixStream, within: Duration) -> Result<(), String> {
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or("canary.probe-sequence-exhausted")?;
        let n = self.sequence;
        let bytes = encode(&Value::Map(BTreeMap::from([
            (wire::ASK, Value::Uint(n)),
            (wire::IDS, Value::Array(Vec::new())),
        ])))
        .map_err(|e| format!("canary.probe-encoding: {e}"))?;
        if !send(s, &bytes) {
            return Err("canary.not-serving: the socket closed".into());
        }
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("canary.unanswered: operator probe".into());
            }
            let frame = read_or_closed(s, left).map_err(|timeout| {
                if timeout {
                    "canary.unanswered: probe version"
                } else {
                    "canary.not-serving: the socket closed"
                }
            })?;
            let Ok(Value::Map(m)) = decode(&frame).map(|d| d.value) else {
                continue;
            };
            if m.get(&wire::ASK) != Some(&Value::Uint(n)) {
                continue;
            }
            let Some(Value::Array(v)) = m.get(&1) else {
                return Err("canary.refused: no world version".into());
            };
            if v.len() != 4 {
                return Err("canary.refused: invalid world version".into());
            }
            self.basis = Some(Value::Array(v.clone()));
            return Ok(());
        }
    }

    fn act(
        &mut self,
        s: &mut UnixStream,
        verb: &str,
        phase: u64,
        words: &[(u64, &str)],
        within: Duration,
    ) -> Result<(), String> {
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or("canary.probe-sequence-exhausted")?;
        // The receipt precedes IO: even a lost join acknowledgement is recoverable under this same actor.
        self.save(phase)?;
        let intent = Intent {
            actor: Actor::Soul(self.actor),
            verb: Name::new(verb).ok_or("canary.probe-verb")?,
            target: None,
            parameters: words
                .iter()
                .map(|(k, text)| {
                    (
                        *k,
                        Value::Map(BTreeMap::from([(
                            23,
                            Value::Bytes(text.as_bytes().to_vec()),
                        )])),
                    )
                })
                .collect(),
            sequence: self.sequence,
            basis: self.basis.clone().ok_or("canary.probe-version")?,
            expiry: now_us() + 5_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let bytes =
            encode(&intent.to_value()).map_err(|e| format!("canary.probe-encoding: {e}"))?;
        if !send(s, &bytes) {
            return Err("canary.not-serving: the socket closed".into());
        }
        let until = Instant::now() + within;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("canary.unanswered: operator probe".into());
            }
            let frame = read_or_closed(s, left).map_err(|timeout| {
                if timeout {
                    "canary.unanswered: operator act"
                } else {
                    "canary.not-serving: the socket closed"
                }
            })?;
            let Ok(Value::Map(m)) = decode(&frame).map(|d| d.value) else {
                continue;
            };
            let Some(Value::Map(a)) = m.get(&2) else {
                continue;
            };
            if a.get(&2) != Some(&Value::Uint(self.sequence)) {
                continue;
            }
            let actor = Value::Map(BTreeMap::from([
                (1, Value::Uint(1)),
                (2, self.actor.to_value()),
            ]));
            if a.get(&1) != Some(&actor) {
                return Err("canary.refused: wrong probe actor".into());
            }
            match a.get(&3) {
                Some(Value::Uint(1)) => {
                    let entries = match a.get(&5) {
                        Some(Value::Array(v)) => v,
                        _ => return Err("canary.refused: no committed entries".into()),
                    };
                    // An idempotent join is a lifecycle acknowledgement, not the canary's legal-act proof.
                    // Describe and retirement must still name their committed effects.
                    if (verb != "life:join" && entries.is_empty())
                        || entries.iter().any(|v| !matches!(v, Value::Uint(_)))
                        || a.get(&4).and_then(|v| read_id(v).ok()).is_none()
                    {
                        return Err("canary.refused: no committed probe receipt".into());
                    }
                    return Ok(());
                }
                Some(Value::Uint(2)) => {
                    let reason = match a.get(&4) {
                        Some(Value::Text(n)) => n.as_str(),
                        _ => "unnamed",
                    };
                    return Err(format!("canary.refused: {reason}"));
                }
                Some(Value::Uint(3)) => continue,
                _ => return Err("canary.refused: an unnamed probe answer".into()),
            }
        }
    }

    fn join(&mut self, s: &mut UnixStream, within: Duration) -> Result<(), String> {
        self.act(
            s,
            "life:join",
            1,
            &[
                (1, "Operator release probe"),
                (2, "Temporary operator-owned canary body"),
            ],
            within,
        )?;
        self.joined = true;
        Ok(())
    }

    fn sample(&mut self, s: &mut UnixStream, within: Duration) -> Result<(), String> {
        self.version(s, within)?;
        if !self.joined {
            self.join(s, within)?;
        }
        self.act(
            s,
            "eden:describe",
            2,
            &[(2, "Operator release canary: committed legal action")],
            within,
        )
    }

    fn retire(&mut self, s: &mut UnixStream, within: Duration) -> Result<(), String> {
        if !self.pending {
            return Ok(());
        }
        self.version(s, within)?;
        // An uncertain birth must first reach its ordinary join barrier. An early not-embodied leave could race
        // the queued birth and would NOT prove cleanup. Repeated join is C3's own idempotent naming operation.
        if !self.joined {
            self.join(s, within)?;
        }
        self.act(s, "life:leave", 3, &[], within)?;
        std::fs::remove_file(&self.receipt).map_err(|e| format!("canary.probe-receipt: {e}"))?;
        self.sync_parent()?;
        self.pending = false;
        self.joined = false;
        Ok(())
    }
}

/// How a world answered: a receipt, a refusal by name, or a frame that is neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Receipt,
    Refused(String),
    Unnamed,
}

/// The (sequence, end) of an answer frame `{1: version, 2: answer}`.
pub fn read_answer(frame: &[u8]) -> Option<(u64, End)> {
    let Value::Map(m) = decode(frame).ok()?.value else {
        return None;
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        return None;
    };
    let Some(Value::Uint(s)) = a.get(&2) else {
        return None;
    };
    let end = match (a.get(&3), a.get(&4)) {
        (Some(Value::Uint(1)), _) => End::Receipt,
        (_, Some(Value::Text(t))) => End::Refused(t.as_str().to_owned()),
        _ => End::Unnamed,
    };
    Some((*s, end))
}

fn send(s: &mut UnixStream, bytes: &[u8]) -> bool {
    let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_be_bytes();
    s.write_all(&len).is_ok() && s.write_all(bytes).is_ok()
}

/// One frame, or `None` when the socket closes or `wait` passes.
fn read_frame(s: &mut UnixStream, wait: Duration) -> Option<Vec<u8>> {
    read_or_closed(s, wait).ok()
}

/// One frame; `Err(true)` when `wait` passed, `Err(false)` when the socket closed.
fn read_or_closed(s: &mut UnixStream, wait: Duration) -> Result<Vec<u8>, bool> {
    let timed_out = |e: std::io::Error| {
        matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        )
    };
    s.set_read_timeout(Some(wait.max(Duration::from_millis(1))))
        .map_err(|_| false)?;
    let mut len = [0u8; 4];
    s.read_exact(&mut len).map_err(timed_out)?;
    let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
    s.read_exact(&mut frame).map_err(timed_out)?;
    Ok(frame)
}

fn connect(socket: &Path, within: Duration) -> Option<UnixStream> {
    let until = Instant::now() + within;
    loop {
        if let Ok(s) = UnixStream::connect(socket) {
            return Some(s);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// [`connect`], ending early with `exited`'s fault (the world's process ended), asked at most each half second.
fn connect_or_exit(
    socket: &Path,
    within: Duration,
    exited: &mut dyn FnMut() -> Option<String>,
) -> Result<UnixStream, String> {
    let until = Instant::now() + within;
    loop {
        if let Some(s) = connect(socket, Duration::from_millis(500).min(within)) {
            return Ok(s);
        }
        if let Some(fault) = exited() {
            return Err(fault);
        }
        if Instant::now() >= until {
            return Err(format!(
                "canary.not-serving: no socket within {} ms",
                within.as_millis()
            ));
        }
    }
}

/// How long a world has to serve when its limits name no bound (R17, 0.133): a start whose store is slow (one write in
/// twenty stalls 30 to 60 s on production's) waits for it with back-off and must not be judged on 30 s. A real fault
/// still fails at once: the process ending ([`Unit::exited`], `canary.exited`) or a refused probe.
pub const START_WITHIN: Duration = Duration::from_secs(120);

/// The longest a world keeps an act other than a move open before it ends it `act.timed-out`: worldd's
/// `answers::Config::deadline`. A rehearsal waits this long for the last fed tick's answers.
pub const ACT_WITHIN: Duration = Duration::from_secs(10);

/// The start bound in a world's limits drop-in (`worldd@<world>.service.d/limits.conf`, written from
/// `world-limits.json` by `v2/tools/ops/world-limits.mjs`): its `Environment=WORLD_START_WITHIN_S=<s>` line, else
/// [`START_WITHIN`]. A world that loads longer (Eden) is given its own bound; one that hangs still fails.
pub fn start_within(limits: Option<&str>) -> Duration {
    limits
        .into_iter()
        .flat_map(str::lines)
        .filter_map(|l| l.trim().strip_prefix("Environment=WORLD_START_WITHIN_S="))
        .filter_map(|s| s.trim().parse::<u64>().ok())
        .find(|s| (1..=3600).contains(s))
        .map_or(START_WITHIN, Duration::from_secs)
}

/// The canary's declared health.
#[derive(Clone, Copy, Debug)]
pub struct Canary {
    /// How long the world must stay healthy.
    pub window: Duration,
    /// How long a restarted world has to serve.
    pub start_within: Duration,
    /// How long each probe has for its receipt.
    pub answer_within: Duration,
    /// How often the probe is sent.
    pub every: Duration,
}

/// Sends the probe and waits for its answer; the fault by name when it is not a receipt in time.
fn probe_once(s: &mut UnixStream, probe: &mut Probe, within: Duration) -> Result<(), String> {
    if let Probe::Operator(p) = probe {
        return p.sample(s, within);
    }
    let (bytes, seq) = probe.next().ok_or("canary.probe: no request")?;
    if !send(s, &bytes) {
        return Err("canary.not-serving: the socket closed".into());
    }
    let until = Instant::now() + within;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(format!(
                "canary.unanswered: no answer within {} ms",
                within.as_millis()
            ));
        }
        let frame = match read_or_closed(s, left) {
            Ok(f) => f,
            Err(false) => return Err("canary.not-serving: the socket closed".into()),
            Err(true) => {
                return Err(format!(
                    "canary.unanswered: no answer within {} ms",
                    within.as_millis()
                ));
            }
        };
        match probe.answered(&frame, seq) {
            Some(End::Receipt) => return Ok(()),
            Some(End::Refused(r)) => return Err(format!("canary.refused: {r}")),
            Some(End::Unnamed) => return Err("canary.refused: an unnamed answer".into()),
            None => {}
        }
    }
}

/// The first probe of a world that has just started (or of a rehearsal's copy fed nothing): a world listens once its
/// clock's first tick is done and then catches up, tick by tick, the time since its log's last record (world time never
/// stops). A quiet world's catch-up is that whole quiet stretch: 1dad on 0.136.0's move, 144k ticks after two quiet
/// hours, longer than a tick's 2 s (`canary.unanswered: operator act`); Eden's rehearsal copy over 400k. So the probe has
/// the start bound, and one whose intent (5 s, real time) expired in the catch-up (`intent.expired`) is sent again, a new
/// intent, until the world answers one or the bound ends. Any other refusal, or no answer, fails as before, and only a
/// receipt passes.
fn probe_after_start(s: &mut UnixStream, probe: &mut Probe, c: &Canary) -> Result<(), String> {
    let until = Instant::now() + c.start_within;
    loop {
        let left = until.saturating_duration_since(Instant::now());
        match probe_once(s, probe, left.max(c.answer_within)) {
            Err(e) if e == "canary.refused: intent.expired" && !left.is_zero() => {}
            r => return r,
        }
    }
}

/// Watches the world behind `socket` for the canary's window; `Ok` when it stayed healthy, else the first fault.
/// With `until_healthy`, ends `Ok` at the first receipt instead (a rolled-back world serving again).
pub fn watch(
    socket: &Path,
    c: &Canary,
    probe: &mut Probe,
    until_healthy: bool,
) -> Result<(), String> {
    watch_unit(socket, c, probe, until_healthy, &mut || None)
}

/// [`watch`], failing at once with `exited`'s fault while it waits for the socket: a world whose process ended is a
/// real fault, never a slow start (R17).
pub fn watch_unit(
    socket: &Path,
    c: &Canary,
    probe: &mut Probe,
    until_healthy: bool,
    exited: &mut dyn FnMut() -> Option<String>,
) -> Result<(), String> {
    // A new watch resolves its interrupted predecessor before it can birth anything else. Failure preserves the
    // exact owned identity for the rollback's watch; neither an unknown body nor a lost ACK discards the receipt.
    cleanup_operator(socket, c, probe, exited)?;
    let result = watch_inner(socket, c, probe, until_healthy, exited);
    let cleanup = cleanup_operator(socket, c, probe, exited);
    match (result, cleanup) {
        (Ok(()), r) => r,
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup)) => Err(format!("{e}; {cleanup}")),
    }
}

fn cleanup_operator(
    socket: &Path,
    c: &Canary,
    probe: &mut Probe,
    exited: &mut dyn FnMut() -> Option<String>,
) -> Result<(), String> {
    let Probe::Operator(p) = probe else {
        return Ok(());
    };
    if !p.pending {
        return Ok(());
    }
    let mut s = connect_or_exit(socket, c.start_within, exited).map_err(|e| {
        format!("canary.probe-pending: retirement awaits the world serving again ({e})")
    })?;
    p.retire(&mut s, c.answer_within)
        .map_err(|e| format!("canary.probe-pending: {e}"))
}

fn watch_inner(
    socket: &Path,
    c: &Canary,
    probe: &mut Probe,
    until_healthy: bool,
    exited: &mut dyn FnMut() -> Option<String>,
) -> Result<(), String> {
    let end = Instant::now() + c.window;
    let mut link: Option<UnixStream> = None;
    // The first probe after each connect meets the start's catch-up ([`probe_after_start`]); later ones a tick's bound.
    let mut started = false;
    loop {
        let s = match link.as_mut() {
            Some(s) => s,
            None => {
                started = false;
                link.insert(connect_or_exit(socket, c.start_within, exited)?)
            }
        };
        let probed = if started {
            probe_once(s, probe, c.answer_within)
        } else {
            probe_after_start(s, probe, c)
        };
        match probed {
            Ok(()) if until_healthy => return Ok(()),
            Ok(()) => started = true,
            // A world that died after it served is reached again, within the start limit, or is not serving.
            Err(e) if e.starts_with("canary.not-serving") && Instant::now() < end => {
                link = None;
                continue;
            }
            Err(e) => return Err(e),
        }
        if Instant::now() >= end {
            return Ok(());
        }
        std::thread::sleep(c.every);
    }
}

/// What a rehearsal did, for the deploy's record.
#[derive(Clone, Debug)]
pub struct Rehearsal {
    /// The most memory the build held at once, bytes; none where the system does not say.
    pub peak: Option<u64>,
    pub scratch: PathBuf,
    /// Records copied onto the scratch log, and the recorded intents fed after them.
    pub copied: usize,
    pub fed: usize,
    /// Fed intents that reached a named end, and how many were receipts.
    pub ended: usize,
    pub receipts: usize,
    /// The others: accepted, and by the copy's own word they last past the rehearsal's longest wait (#11995), each with
    /// how long it had left.
    pub going: Vec<String>,
    /// The refusals among them, by name.
    pub refused: std::collections::BTreeMap<String, usize>,
    /// The served log: its length when the rehearsal began, and whether it still held every record of it after.
    pub served_len: u64,
    pub served_kept: bool,
    /// An earlier rehearsal of this build left its scratch probe receipt and its copy is no longer served: the receipt
    /// was dropped with the copy (`rehearsal.probe-dropped`).
    pub dropped_probe: bool,
    /// The kinds with words the build doesn't know, as its start on the copy named them ([`newer_words_said`]); none:
    /// it knows every word.
    pub newer_words: Option<String>,
}

impl Rehearsal {
    /// What the timeline adds after the named ends: the acts still going, or nothing.
    pub fn still_going(&self) -> String {
        if self.going.is_empty() {
            return String::new();
        }
        format!(
            ", {} still going: {}",
            self.going.len(),
            self.going.join("; ")
        )
    }
}

/// One recorded intent a rehearsal feeds: its bytes, who asked it and its sequence (how its answers are matched to it),
/// what it is in a line (its Soul, verb and target by kind and id, never world text) and how the served world ended it.
#[derive(Clone, Debug)]
struct Fed {
    bytes: Vec<u8>,
    actor: Option<Value>,
    sequence: Option<u64>,
    what: String,
    recorded: String,
}

impl Fed {
    /// From an [`ANSWERED`] row `{..., 4: answer frame, 5: intent}`.
    fn of(row: &BTreeMap<u64, Value>) -> Option<Fed> {
        let intent = row.get(&5)?;
        let bytes = encode(intent).ok()?;
        let m = match intent {
            Value::Map(m) => Some(m),
            _ => None,
        };
        let field = |k: u64| m.and_then(|m| m.get(&k));
        // An intent `{1: actor, 2: verb, 3: target, 5: sequence, ...}` (`replica::intents::Intent`).
        let sequence = match field(5) {
            Some(Value::Uint(n)) => Some(*n),
            _ => None,
        };
        let verb = match field(2) {
            Some(Value::Text(t)) => t.as_str().to_owned(),
            _ => "?".to_owned(),
        };
        let who = field(1).map_or("?".to_owned(), show_actor);
        let target = field(3).map_or("-".to_owned(), show_target);
        let recorded = match row.get(&4) {
            Some(Value::Bytes(b)) => read_reply(b).map_or("unread".to_owned(), |r| r.phase),
            _ => "none".to_owned(),
        };
        let what = format!(
            "{who} {verb} {target} (sequence {})",
            sequence.map_or("?".to_owned(), |n| n.to_string())
        );
        Some(Fed {
            bytes,
            actor: field(1).cloned(),
            sequence,
            what,
            recorded,
        })
    }
}

/// An id `[scope, counter]` as the world's faults show it, `<scope's first byte>:<counter>`.
fn show_id(v: &Value) -> Option<String> {
    let Value::Array(a) = v else { return None };
    match a.as_slice() {
        [Value::Bytes(scope), Value::Uint(n)] => {
            Some(format!("{:02x}:{n}", scope.first().copied().unwrap_or(0)))
        }
        _ => None,
    }
}

/// An actor `{1: 1 Soul | 2 creator | 3 world, 2: id}`.
fn show_actor(v: &Value) -> String {
    let Value::Map(m) = v else {
        return "?".to_owned();
    };
    let id = m.get(&2).and_then(show_id).unwrap_or_default();
    match m.get(&1) {
        Some(Value::Uint(1)) => format!("soul {id}"),
        Some(Value::Uint(2)) => format!("creator {id}"),
        Some(Value::Uint(3)) => "world".to_owned(),
        _ => "?".to_owned(),
    }
}

/// A target: a node by its id, or a selector.
fn show_target(v: &Value) -> String {
    show_id(v).map_or_else(|| "on a selector".to_owned(), |id| format!("on {id}"))
}

/// The field of an accepted answer that says how long its act has left at most, µs (`worldd::answers::LEFT`).
const LEFT: u64 = 5;

/// One answer as a rehearsal reads it: who asked, the sequence, its end, its phase in a word (`receipt`,
/// `refused <name>`, `accepted`, `resolved <outcome>`, `answered`), and how long an accepted act has left ([`LEFT`]).
struct Reply {
    actor: Option<Value>,
    sequence: u64,
    end: End,
    phase: String,
    left: Option<Duration>,
}

fn read_reply(frame: &[u8]) -> Option<Reply> {
    let (sequence, end) = read_answer(frame)?;
    let Value::Map(m) = decode(frame).ok()?.value else {
        return None;
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        return None;
    };
    let phase = match (a.get(&3), &end) {
        (Some(Value::Uint(1)), _) => "receipt".to_owned(),
        (Some(Value::Uint(3)), _) => "accepted".to_owned(),
        (Some(Value::Uint(4)), End::Refused(o)) => format!("resolved {o}"),
        (_, End::Refused(r)) => format!("refused {r}"),
        _ => "answered".to_owned(),
    };
    let left = match (a.get(&3), a.get(&LEFT)) {
        (Some(Value::Uint(3)), Some(Value::Uint(us))) => Some(Duration::from_micros(*us)),
        _ => None,
    };
    Some(Reply {
        actor: a.get(&1).cloned(),
        sequence,
        end,
        phase,
        left,
    })
}

/// One fed intent as a rehearsal has heard it: who asked and its sequence, its last answer's phase (`None` until one
/// comes), whether that was an end, and by when it ends at the latest as the copy said when it accepted it.
struct Hearing {
    actor: Option<Value>,
    sequence: Option<u64>,
    last: Option<String>,
    ended: bool,
    by: Option<Instant>,
}

impl Hearing {
    /// Whether it is an act the copy accepted that lasts, by the copy's own word, past `most`, the rehearsal's longest
    /// wait: a Soul's ten minutes of song (`for: 600`) end in no rehearsal of two (#11995).
    fn going(&self, most: Instant) -> bool {
        !self.ended && self.by.is_some_and(|by| by > most)
    }
}

/// How many unanswered intents a rehearsal's refusal names before it counts the rest.
const UNANSWERED_SHOWN: usize = 10;

/// What a rehearsal has heard of the intents it fed, in feeding order.
#[derive(Default)]
struct Heard {
    fed: Vec<Hearing>,
}

impl Heard {
    fn sent(&mut self, f: &Fed) {
        self.fed.push(Hearing {
            actor: f.actor.clone(),
            sequence: f.sequence,
            last: None,
            ended: false,
            by: None,
        });
    }

    /// Takes one frame: the open intent it answers (by actor and sequence; an answer that names no actor, the oldest
    /// open one of that sequence), its phase, and its end when it is one. An answer naming an actor matches only that
    /// actor's intents (#7898): a second end of one that ended, or an end of one never fed, ends nothing else.
    fn answer(&mut self, frame: &[u8]) -> Option<End> {
        let r = read_reply(frame)?;
        let open = |h: &Hearing| !h.ended && h.sequence == Some(r.sequence);
        let i = self
            .fed
            .iter()
            .position(|h| open(h) && h.actor == r.actor)
            .or_else(|| {
                r.actor
                    .is_none()
                    .then(|| self.fed.iter().position(open))
                    .flatten()
            })?;
        let h = &mut self.fed[i];
        h.last = Some(r.phase);
        h.by = r.left.and_then(|left| Instant::now().checked_add(left));
        h.ended = matches!(r.end, End::Receipt | End::Refused(_));
        h.ended.then_some(r.end)
    }

    /// Whether the last `n` intents sent have each ended.
    fn tick_ended(&self, n: usize) -> bool {
        self.fed.iter().rev().take(n).all(|h| h.ended)
    }

    fn all_ended(&self) -> bool {
        self.fed.iter().all(|h| h.ended)
    }

    /// The acts still going, each with how long it had left (#11995).
    fn still_going(&self, fed: &[Vec<Fed>], most: Instant) -> Vec<String> {
        let now = Instant::now();
        let all = fed.iter().flatten().zip(&self.fed);
        all.filter(|(_, h)| h.going(most))
            .map(|(f, h)| {
                let left =
                    h.by.map_or(0, |by| by.saturating_duration_since(now).as_secs());
                format!("{} with {left} s left", f.what)
            })
            .collect()
    }

    /// How long the last wait goes on: to `wait`, and while every open intent is one the copy accepted, for as long as
    /// the copy said it has and `more` on top, `most` at the latest. The first of them to be late ends it.
    fn last_wait(&self, wait: Instant, more: Duration, most: Instant) -> Instant {
        let open = self.fed.iter().filter(|h| !h.ended);
        open.map(|h| {
            let by = h.by.and_then(|by| by.checked_add(more));
            by.map_or(wait, |by| by.min(most).max(wait))
        })
        .min()
        .unwrap_or(wait)
    }

    fn ended(&self) -> usize {
        self.fed.iter().filter(|h| h.ended).count()
    }

    /// The first [`UNANSWERED_SHOWN`] fed intents with no end, in a line: what each is, the copy's last answer and the
    /// served world's; then how many more (#7898: a build that answers nothing names a few, not the whole window).
    fn unanswered(&self, fed: &[Vec<Fed>], most: Instant) -> String {
        let open: Vec<_> = fed
            .iter()
            .flatten()
            .zip(&self.fed)
            .filter(|(_, h)| !h.ended && !h.going(most))
            .collect();
        let mut line = open
            .iter()
            .take(UNANSWERED_SHOWN)
            .map(|(f, h)| {
                format!(
                    "{}: the copy's last answer {}, the world's {}",
                    f.what,
                    h.last.as_deref().unwrap_or("none"),
                    f.recorded
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        if open.len() > UNANSWERED_SHOWN {
            line.push_str(&format!("; and {} more", open.len() - UNANSWERED_SHOWN));
        }
        line
    }
}

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What a start reads from the world's folder `state` but its log and checkpoints, by name, with the entries under
/// `entries` in place of the world's own.
fn support(state: &Path, entries: &Path) -> Vec<(&'static str, PathBuf)> {
    let from = |name| match name {
        "entries" => entries.to_path_buf(),
        _ => state.join(name),
    };
    let all = FOLDER.into_iter().chain(SUPPORT).map(|n| (n, from(n)));
    all.filter(|(_, from)| from.exists()).collect()
}

/// Copies [`support`] into `scratch`.
pub(crate) fn copy_support(state: &Path, scratch: &Path, entries: &Path) -> Result<(), String> {
    for (name, from) in support(state, entries) {
        copy_tree(&from, &scratch.join(name)).map_err(|e| format!("scratch: {name}: {e}"))?;
    }
    Ok(())
}

/// The room a rehearsal leaves beside its copy on the world's own disk: the mark under which a world says `disk.low`
/// (`worldd`'s `DISK_LOW_BYTES`), since the worlds served there, and the build on the copy, write there meanwhile.
pub const ROOM_LEFT: u64 = 1 << 30;

/// Refuses `no-room`, before anything is copied, when the disk under `scratch` does not hold a copy of the world's
/// folder `state` and, where that is the world's own disk, [`ROOM_LEFT`]: a copy that filled it would leave no world
/// there room to write. On another disk (`worldd entries take`'s temporary folder, which may be a small one in memory)
/// the copy alone has to fit. The log counts by what it holds on the disk (nothing in a compacted one's hole), which
/// its copy never passes. A disk whose room cannot be read refuses nothing.
pub(crate) fn room_for(state: &Path, scratch: &Path, entries: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt as _;
    fn bytes(p: &Path) -> u64 {
        match std::fs::metadata(p) {
            Ok(m) if m.is_dir() => {
                let inside = std::fs::read_dir(p).into_iter().flatten().flatten();
                inside.map(|e| bytes(&e.path())).sum()
            }
            Ok(m) => m.len(),
            Err(_) => 0,
        }
    }
    let log = std::fs::metadata(log_path(state)).map_or(0, |m| m.len().min(m.blocks() * 512));
    let support = support(state, entries).into_iter().map(|(_, p)| p);
    let kept = checkpoints(state).into_iter().map(|(_, p)| p);
    let copy: u64 = log + support.chain(kept).map(|p| bytes(&p)).sum::<u64>();
    let Ok(s) = rustix::fs::statvfs(scratch) else {
        return Ok(());
    };
    let free = s.f_bavail.saturating_mul(s.f_frsize);
    let disk = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
    let left = match disk(state) == disk(scratch) {
        true => ROOM_LEFT,
        false => 0,
    };
    if free >= copy.saturating_add(left) {
        return Ok(());
    }
    Err(format!(
        "no-room: {copy} bytes to copy to {} and {left} to leave free there, {free} free: nothing was copied",
        scratch.display()
    ))
}

/// A world's log as it was found, and the records of it that a scratch copy holds: from the first the log still has up
/// to `to`.
pub(crate) struct Copied {
    found: Recovered,
    from: u64,
    pub(crate) to: u64,
}

/// Copies the log in the world's folder `state` into `scratch` as it stood `window` records before its end, with the
/// checkpoints that log reaches, so the copy starts as the world itself would: from its newest checkpoint and the log
/// after it. The log is read as a start reads it ([`look`]), only its whole records are copied, and a compacted one
/// begins at its cut, each record at the offset it had, where a checkpoint names it (#9726). `state` is only read.
pub(crate) fn copy_log(state: &Path, scratch: &Path, window: usize) -> Result<Copied, String> {
    let bad = |what: &dyn std::fmt::Display| format!("scratch: {what}");
    let (served, copy) = (log_path(state), log_path(scratch));
    // The checkpoints before the log, so the log reaches every one copied; the cut after it, since a compaction under
    // way moves it only forward.
    let dir = scratch.join("checkpoints");
    let mut kept = Vec::new();
    for (n, from) in checkpoints(state) {
        let at = dir.join(from.file_name().unwrap_or_default());
        match std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&from, &at)) {
            Ok(_) => kept.push((n, at)),
            // The world took a newer one since they were listed, and keeps two.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(bad(&format!("{}: {e}", from.display()))),
        }
    }
    let found = look(&served).map_err(|e| match e.name {
        "log-io" => format!("no-log: {e}"),
        _ => format!("log-unread: {e}"),
    })?;
    match std::fs::copy(cut_path(&served), cut_path(&copy)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(bad(&e)),
        _ => {}
    }
    let cut = read_cut(&copy).map_err(|e| bad(&e))?.map(|c| c.at);
    let from = cut.map_or(found.first, |at| at.record);
    let end = from.max(found.first + found.records.len() as u64);
    // A served world's first record is its import's part, the world from empty (C1), and a large ground's tiles are in
    // the few after it (`worldd`'s `seed_parts`): always copied, or the copied world would lack some of its ground.
    let import = own_header(state).and_then(|h| h.begins_with()).unwrap_or(1);
    let mut to = end
        .saturating_sub(window as u64)
        .max(end.min(from + import));
    // A fork's first record follows its checkpoint (K6), and `serve` starts a fork from its checkpoint or refuses it
    // (`served-fork-checkpoint-missing`); a compacted log follows one too (`log-compacted-past-checkpoint`). Only the
    // last two are kept, so a copy whose window begins before the oldest reaches that one: the oldest the log still
    // reaches from its cut, since one from before the cut starts nothing.
    if let Some(&(oldest, _)) = kept.iter().find(|(n, _)| *n >= from)
        && (is_fork(state) || from > 0)
    {
        to = to.max(oldest.min(end));
    }
    for (_, at) in kept.iter().filter(|(n, _)| *n > to) {
        std::fs::remove_file(at).map_err(|e| bad(&e))?;
    }
    let header = found.header.unwrap_or(Header::new(1));
    if let Some(at) = cut {
        // As a compaction leaves a log: its header, then a hole up to the cut.
        std::fs::write(&copy, header.to_bytes())
            .and_then(|()| std::fs::OpenOptions::new().write(true).open(&copy))
            .and_then(|f| f.set_len(at.offset))
            .map_err(|e| bad(&e))?;
    }
    let store = FileStore::open(&copy).map_err(|e| bad(&e))?;
    let (mut log, _) = Log::open(store, header.epoch).map_err(|e| bad(&e))?;
    for r in found.after(from).iter().take((to - from) as usize) {
        log.append(r.clone()).map_err(|e| bad(&e))?;
    }
    log.wait_durable(to).map_err(|e| bad(&e))?;
    drop(log.close());
    Ok(Copied { found, from, to })
}

/// The header the world in `state` keeps as its own (`worldd serve`'s `<state>/header`); none where it keeps none that
/// reads.
fn own_header(state: &Path) -> Option<replica::effects::Header> {
    replica::effects::Header::read(&std::fs::read(state.join("header")).ok()?).ok()
}

/// The most memory the process `pid` has held at once, bytes.
pub(crate) fn peak(pid: u32) -> Option<u64> {
    let said = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let kb = said.lines().find_map(|l| l.strip_prefix("VmHWM:"))?;
    Some(kb.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()? << 10)
}

/// Whether the log at `served`, once `found` in it over `len` bytes, still holds every record of it. A compaction that
/// ran since gave back only records before its cut.
fn still_holds(served: &Path, found: &Recovered, len: u64) -> bool {
    let long = std::fs::metadata(served).is_ok_and(|m| m.len() >= len);
    long && look(served).is_ok_and(|now| {
        let from = found.first.max(now.first);
        now.after(from).starts_with(found.after(from))
    })
}

/// Runs `build` as `worldd serve` on a scratch copy of the world's folder `state` (into `scratch`, which it empties):
/// its log as it stood `window` records before its end ([`copy_log`]), then the intents those last records took, in
/// order, then the probe.
pub fn rehearse(
    build: &Path,
    state: &Path,
    scratch: &Path,
    window: usize,
    c: &Canary,
    probe: &mut Probe,
) -> Result<Rehearsal, String> {
    rehearse_after(build, state, scratch, window, c, probe, &After::default())
}

/// Something done to a rehearsal's scratch copy.
type ToCopy<'a> = &'a dyn Fn(&Path) -> Result<(), String>;

/// What a rehearsal does beside what a deploy's does.
#[derive(Default)]
pub(crate) struct After<'a> {
    /// The scratch copy, before the build starts on it.
    pub(crate) copied: Option<ToCopy<'a>>,
    /// The same once it answered everything, before the build is ended.
    pub(crate) served: Option<ToCopy<'a>>,
    /// The program that runs the build and its arguments, before the build's own: one that holds it to less of the
    /// machine than the worlds beside it have.
    pub(crate) under: Vec<String>,
}

pub(crate) fn rehearse_after(
    build: &Path,
    state: &Path,
    scratch: &Path,
    window: usize,
    c: &Canary,
    probe: &mut Probe,
    after: &After<'_>,
) -> Result<Rehearsal, String> {
    let receipt = scratch.join("operator.probe");
    let mut dropped_probe = false;
    if matches!(probe, Probe::Operator(_)) && receipt.exists() {
        // Its lock first: a rehearsal of this build still running owns it (`canary.probe-busy`).
        let mut previous = Probe::operator(&receipt)?;
        // A scratch probe's body lives only in the scratch copy, emptied below. A copy still served (an interrupted
        // deploy's build, left running) retires it as any watch does; one no longer served never can, and waiting on
        // its socket refused every later rehearsal of this build (`canary.probe-pending`). Its receipt goes with the
        // copy, by name in the deploy's record.
        if UnixStream::connect(socket_path(scratch)).is_ok() {
            cleanup_operator(&socket_path(scratch), c, &mut previous, &mut || None)?;
        } else {
            dropped_probe = true;
        }
    }
    let _ = std::fs::remove_dir_all(scratch);
    std::fs::create_dir_all(scratch).map_err(|e| format!("rehearsal.scratch: {e}"))?;
    // The release's entries, when it staged some: the new build is rehearsed with what its restart will read.
    let staged = Some(state.join(ENTRIES_NEXT)).filter(|next| next.is_dir());
    let entries = staged.unwrap_or_else(|| state.join("entries"));
    let named = |e: String| format!("rehearsal.{e}");
    room_for(state, scratch, &entries).map_err(named)?;
    copy_support(state, scratch, &entries).map_err(named)?;
    let served = &log_path(state);
    let copied = copy_log(state, scratch, window).map_err(named)?;
    let served_len = (copied.found.end + copied.found.torn.map_or(0, |t| t.dropped)) as u64;
    // The recorded intents, one group per tick that answered them, fed a tick at a time in that order.
    let mut fed: Vec<Vec<Fed>> = Vec::new();
    for r in copied.found.after(copied.to) {
        let Ok(Value::Map(part)) = decode(r).map(|d| d.value) else {
            continue;
        };
        let Some(Value::Array(rows)) = part.get(&ANSWERED) else {
            continue;
        };
        let tick: Vec<Fed> = rows
            .iter()
            .filter_map(|row| match row {
                Value::Map(m) => Fed::of(m),
                _ => None,
            })
            .collect();
        if !tick.is_empty() {
            fed.push(tick);
        }
    }
    let total: usize = fed.iter().map(Vec::len).sum();
    if let Some(copied) = after.copied {
        copied(scratch).map_err(named)?;
    }
    let err = std::fs::File::create(scratch.join("worldd.err"))
        .map_err(|e| format!("rehearsal.scratch: {e}"))?;
    let mut serve = match after.under.split_first() {
        Some((program, args)) => {
            let mut c = Command::new(program);
            c.args(args).arg(build);
            c
        }
        None => Command::new(build),
    };
    // Only the settings in [`REHEARSAL_ENV`]: never the live store, backup, socket, pin or service manager.
    serve.env_clear();
    for k in REHEARSAL_ENV {
        if let Some(v) = std::env::var_os(k) {
            serve.env(k, v);
        }
    }
    let child = serve
        .arg("serve")
        .arg("--dir")
        .arg(scratch)
        .arg("--socket")
        .arg(socket_path(scratch))
        .env("WORLDD_REHEARSAL", "1")
        .stdout(Stdio::null())
        // What the build says goes beside its scratch copy, out of the deploy's timeline.
        .stderr(err)
        .spawn()
        .map_err(|e| format!("rehearsal.no-start: {e}"))?;
    let child = Killed(child);
    let mut s = connect(&socket_path(scratch), c.start_within)
        .ok_or("rehearsal.no-start: the build did not serve the scratch copy")?;
    let (mut receipts, mut refused) = (0, std::collections::BTreeMap::new());
    // Each fed intent's state, in feeding order: sent, its last answer (`None` until one comes), ended.
    let mut heard = Heard::default();
    // The longest the last tick may wait; set as it begins.
    let mut most = Instant::now() + c.start_within;
    for (n, tick) in fed.iter().enumerate() {
        for f in tick {
            if !send(&mut s, &f.bytes) {
                return Err("rehearsal.no-start: the socket closed".into());
            }
            heard.sent(f);
        }
        // The copy answers nothing until its clock has caught up, back to back, from the tick its copied log ends at
        // to now: on a quiet world the window's records can span hours, so the first answers have the world's start
        // bound, not a tick's. Answers that come late count with a later tick's; the last tick waits for them all,
        // for as long as the world keeps an act open ([`ACT_WITHIN`]) on top of a tick's wait, within the start bound:
        // 0.147.0's Eden window ended on a god's edit that live had taken 7 s to check, and it was refused unanswered
        // after a tick's 8 s. There an act the copy accepted has as long as the copy says ([`Heard::last_wait`]): a sit
        // in a copy of Eden had not ended after those 18 s.
        let wait = if n == 0 {
            c.start_within
        } else if n + 1 == fed.len() {
            (c.answer_within * 4 + ACT_WITHIN)
                .min(c.start_within)
                .max(c.answer_within * 4)
        } else {
            c.answer_within * 4
        };
        // A tick's group is fed on once its own intents have ended: a late end of an earlier tick's intent counts, but
        // never for this one (0.177's Eden: a dance's late `left` let the next two ticks be fed at once, so a light was
        // cut short by a push-up, the put-out after it was refused on the unlit fire, and the push-up never ended).
        let last = n + 1 == fed.len();
        let begun = Instant::now();
        let until = begun + wait;
        most = begun + c.start_within;
        while !(if last {
            heard.all_ended()
        } else {
            heard.tick_ended(tick.len())
        }) {
            let until = if last {
                heard.last_wait(until, c.answer_within * 4, most)
            } else {
                until
            };
            let Some(frame) = read_frame(&mut s, until.saturating_duration_since(Instant::now()))
            else {
                break;
            };
            match heard.answer(&frame) {
                Some(End::Receipt) => receipts += 1,
                Some(End::Refused(r)) => *refused.entry(r).or_default() += 1,
                _ => {}
            }
        }
    }
    let ended = heard.ended();
    let going = heard.still_going(&fed, most);
    let answered = ended + going.len();
    if answered < total {
        return Err(format!(
            "rehearsal.unanswered: {} of {total} recorded intents reached no named end: {}",
            total - answered,
            heard.unanswered(&fed, most)
        ));
    }
    // Rehearsal owns a different identity from the live window, and uses the same recoverable lifecycle contract.
    let mut own = if matches!(probe, Probe::Operator(_)) {
        Some(Probe::operator(&receipt)?)
    } else {
        None
    };
    let checking = own.as_mut().unwrap_or(probe);
    // With no recorded intent fed (a quiet window, as Eden's on 0.136), the probe is the copy's first ask and meets
    // its catch-up ([`probe_after_start`]). After a fed intent's answer it has a tick's.
    let checked = if fed.is_empty() {
        probe_after_start(&mut s, checking, c)
    } else {
        probe_once(&mut s, checking, c.answer_within)
    };
    let cleaned = cleanup_operator(&socket_path(scratch), c, checking, &mut || None);
    match (checked, cleaned) {
        (Ok(()), r) => r,
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(cleanup)) => Err(format!("{e}; {cleanup}")),
    }
    .map_err(|e| format!("rehearsal.{e}"))?;
    if let Some(served) = after.served {
        served(scratch).map_err(|e| format!("rehearsal.{e}"))?;
    }
    Ok(Rehearsal {
        peak: peak(child.0.id()),
        scratch: scratch.to_path_buf(),
        copied: (copied.to - copied.from) as usize,
        fed: total,
        ended,
        receipts,
        going,
        refused,
        served_len,
        served_kept: still_holds(served, &copied.found, served_len),
        dropped_probe,
        newer_words: newer_words_said(
            &std::fs::read_to_string(scratch.join("worldd.err")).unwrap_or_default(),
        ),
    })
}

/// The schemas a build reads and writes, as `worldd schemas` prints them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schemas {
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    /// #9486: the public stream's baseline formats the build reads and the one it writes (`stream-reads 1 2 3`,
    /// `stream-writes 3`); empty for a build from before it said.
    pub stream_reads: BTreeSet<u64>,
    pub stream_writes: BTreeSet<u64>,
    /// #9726: the formats of what a world's folder keeps beside its records' schema, `<part> <format>` each
    /// (`kept-reads checkpoint 1`, `kept-writes checkpoint 1`); [`FIRST_KEPT`] for a build from before it said.
    pub kept_reads: BTreeSet<String>,
    pub kept_writes: BTreeSet<String>,
}

/// What a build that names no format of what it keeps (0.197 and before) reads and writes: the first of each.
/// `carry` is a checkpoint's seed, `cut` the file beside a compacted log.
pub const FIRST_KEPT: [&str; 4] = ["carry 1", "checkpoint 1", "cut 1", "log 1"];

pub fn schemas(build: &Path) -> Result<Schemas, String> {
    let out = Command::new(build)
        .arg("schemas")
        .output()
        .map_err(|e| format!("rollback.schemas-unknown: {e}"))?;
    let s = schemas_said(&String::from_utf8_lossy(&out.stdout));
    if !out.status.success() || s.reads.is_empty() {
        return Err(format!(
            "rollback.schemas-unknown: {} did not name the schemas it reads",
            build.display()
        ));
    }
    Ok(s)
}

/// What a build says in `text`, its answer to `worldd schemas`.
pub fn schemas_said(text: &str) -> Schemas {
    let mut s = Schemas::default();
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("reads", h)) => s.reads.insert(h.trim().to_owned()),
            Some(("writes", h)) => s.writes.insert(h.trim().to_owned()),
            Some(("stream-reads", f)) => {
                s.stream_reads
                    .extend(f.split_whitespace().filter_map(|n| n.parse::<u64>().ok()));
                true
            }
            Some(("stream-writes", f)) => {
                s.stream_writes
                    .extend(f.split_whitespace().filter_map(|n| n.parse::<u64>().ok()));
                true
            }
            Some(("kept-reads", f)) => s.kept_reads.insert(f.trim().to_owned()),
            Some(("kept-writes", f)) => s.kept_writes.insert(f.trim().to_owned()),
            _ => false,
        };
    }
    for kept in [&mut s.kept_reads, &mut s.kept_writes] {
        if kept.is_empty() {
            kept.extend(FIRST_KEPT.map(String::from));
        }
    }
    s
}

/// What a build that cuts a field of tiles into blocks says it may keep a world in, and what one from before it reads.
const IN_BLOCKS: &str = "checkpoint 2";
const IN_ONE: &str = "checkpoint 1";
/// What a build says that knows a world by its root's word too, not by its header alone: one made before blocks and turned
/// to them since. The first builds with blocks ask the header, and would go on with such a world as one in one piece.
const TURNED: &str = crate::tiles::TURNED_KEPT;
/// The public stream's format for a large ground, which only a world kept in blocks has.
const FAR_STREAM: u64 = replica::stream::public::FAR_FORMAT;

/// `new` as it keeps this world, in `state` (#10197). A build's word ([`Schemas::kept_writes`]) is what it may write; the
/// world's own header says what it writes here ([`replica::effects::Header::tiles_in_blocks`]): a world made before
/// blocks holds none however long it ran on a build that has them, and goes back as it always did, unless its operator
/// had it turned ([`crate::tiles::turned`]). One turned goes back only to a build that knows one ([`TURNED`]), which the
/// first builds with blocks do not. The folder is read only when `old` does not read one of the two; where it keeps no
/// header, the build's word stands.
pub fn as_kept(mut new: Schemas, old: &Schemas, state: &Path) -> Schemas {
    let unread = |f: &str| new.kept_writes.contains(f) && !old.kept_reads.contains(f);
    let (blocks, turns) = (unread(IN_BLOCKS), unread(TURNED));
    if !blocks && !turns {
        return new;
    }
    let Some(made_so) = own_header(state).map(|h| h.tiles_in_blocks()) else {
        return new;
    };
    let turned = !made_so && crate::tiles::turned(state);
    if !turned {
        new.kept_writes.remove(TURNED);
    }
    if blocks && !made_so && !turned {
        new.kept_writes.remove(IN_BLOCKS);
        new.kept_writes.insert(IN_ONE.to_owned());
        // Such a world's ground is given to viewers whole, never in files of its own.
        new.stream_writes.remove(&FAR_STREAM);
    }
    new
}

/// Whether the world may go back to `old` after `new` ran: always when `new` wrote nothing, else only when `old`
/// reads every schema `new` writes and every format it keeps a world in (a checkpoint the old build refuses leaves the
/// world with none, its pin already back).
pub fn rollback_check(old: &Schemas, new: &Schemas, new_wrote: bool) -> Result<(), String> {
    let unread: Vec<&String> = new.writes.difference(&old.reads).collect();
    if new_wrote && !unread.is_empty() {
        return Err(format!(
            "rollback.schema-unread: the new build wrote records in schema {unread:?}, which the old build does not read"
        ));
    }
    let unread: Vec<&String> = new.kept_writes.difference(&old.kept_reads).collect();
    if new_wrote && !unread.is_empty() {
        return Err(format!(
            "rollback.kept-unread: the new build keeps the world in {unread:?} (what, and its format), which the old \
             build does not read"
        ));
    }
    Ok(())
}

/// The mix a rollback's check built for the old build (`worldd entries back`, #9512): `<state>/entries.back`, the
/// world's whole `entries/` with the kinds put back. It takes [`ENTRIES_BEFORE`]'s name just before the swap back.
pub const ENTRIES_BACK: &str = "entries.back";
/// The longest a rollback waits for its entries (#9512): past it the code goes back as before and the entries stay.
pub const ENTRIES_BACK_WITHIN: Duration = Duration::from_secs(300);
/// What a build's start says of each entry it leaves out, after the entry's name (`worldd`'s `Acts::pinned`).
const LEFT_OUT: &str = " is left out of the kinds acts read their fields from: ";
/// The last line of `worldd entries unread`, before the number of kinds it named.
pub const UNREAD_END: &str = "entries-unread ";
/// What `worldd entries unread` says of a world made from a template that this build would start with the entries it has
/// (#10234). A build that knows no entry of such a world but those it was made with has no such word.
pub const ENTRIES_FIT: &str = "entries-fit";
/// What it says besides where the build also starts such a world with entries whose roles a release changed (#12025):
/// its header names the old activity by a hash those no longer give. A build from before does not start with them.
pub const ROLES_FIT: &str = "entries-fit-roles";

/// What a rollback does about the world's entries (#9512).
#[derive(Clone, Copy, Debug)]
pub struct Back<'a> {
    /// The library of the release that brought the old build, for a kind the world keeps no earlier entry of.
    pub kinds: Option<&'a Path>,
    /// The limit ([`ENTRIES_BACK_WITHIN`]).
    pub within: Duration,
}

impl Default for Back<'_> {
    fn default() -> Self {
        Back {
            kinds: None,
            within: ENTRIES_BACK_WITHIN,
        }
    }
}

/// The last three lines the build started on the copy in `scratch` wrote (`worldd.err`), as one; empty for none.
fn last_said(scratch: &Path) -> String {
    let said = std::fs::read(scratch.join("worldd.err")).unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    let last: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    last[last.len().saturating_sub(3)..].join(" / ")
}

/// A rehearsal's refusal `why`, with the last the build said on its copy in `scratch`: the copy goes with the next
/// rehearsal there, in a release the next world's. One not named `rehearsal.` came before the copy, or is the probe's
/// own.
pub fn with_last_said(why: String, scratch: &Path) -> String {
    match last_said(scratch) {
        said if why.starts_with("rehearsal.") && !said.is_empty() => {
            format!("{why} (the copy said: {said})")
        }
        _ => why,
    }
}

/// The kinds a build's start named as left out, each with its reason, from what it wrote (`worldd.err`).
pub fn left_out_said(said: &str) -> BTreeMap<String, String> {
    said.lines()
        .filter_map(|l| {
            let (name, why) = l.strip_prefix("worldd: entry ")?.split_once(LEFT_OUT)?;
            let name = replica::world_model::plain(name.trim());
            Some((name.to_owned(), why.trim().to_owned()))
        })
        .collect()
}

/// The kinds a build's start named for words it doesn't know (#11180), from what it wrote (`worldd.err`); none: it named
/// none.
pub fn newer_words_said(said: &str) -> Option<String> {
    said.lines()
        .find_map(|l| l.strip_prefix("kinds with words this version doesn't know: "))
        .map(|kinds| kinds.trim().to_owned())
}

/// `c` with only a rehearsal's environment ([`REHEARSAL_ENV`]).
fn cleared(build: &Path) -> Command {
    let mut c = Command::new(build);
    c.env_clear();
    for k in REHEARSAL_ENV {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    c.env("WORLDD_REHEARSAL", "1");
    c
}

/// Runs `c` to its end, its output in the files `out` and `err`, and gives its exit code (-1 when a signal ended it).
/// At `within` it is killed with every process it started (it leads its own group), and the error is `late`.
pub fn run_within(
    c: &mut Command,
    out: &Path,
    err: &Path,
    within: Duration,
) -> Result<i32, String> {
    use std::os::unix::process::CommandExt as _;
    let file = |p: &Path| File::create(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut child = c
        .stdin(Stdio::null())
        .stdout(file(out)?)
        .stderr(file(err)?)
        .process_group(0)
        .spawn()
        .map_err(|e| format!("no-start: {e}"))?;
    let until = Instant::now() + within;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return Ok(s.code().unwrap_or(-1)),
            Ok(None) => {}
            Err(e) => return Err(format!("no-start: {e}")),
        }
        if Instant::now() >= until {
            let group = rustix::process::Pid::from_child(&child);
            let _ = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
            let _ = child.kill();
            let _ = child.wait();
            return Err("late".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What a build says of a world's entries ([`asked`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// The kinds it leaves out, each with its reason.
    pub left_out: BTreeMap<String, String>,
    /// It said of a world made from a template that it would start with these entries ([`ENTRIES_FIT`]).
    pub fits: bool,
    /// It said it would also where the roles of one are others than its header names ([`ROLES_FIT`]).
    pub roles: bool,
}

/// [`asked`], the kinds alone.
pub fn left_out(
    build: &Path,
    state: &Path,
    scratch: &Path,
    entries: Option<&Path>,
    within: Duration,
) -> Result<BTreeMap<String, String>, String> {
    asked(build, state, scratch, entries, within).map(|a| a.left_out)
}

/// The kinds `build` leaves out of a world's entries, each with its reason (#9512): asked on a scratch copy of the
/// world's folder `state` (into `scratch`, which it empties), with the entries under `entries` in place of the
/// world's when given. A build that has `worldd entries unread` answers by it. One from before has no command: it is
/// started on the copy, as a rehearsal starts it, and its start names each (`left_out_said`); it is stopped once it
/// serves, and one that ends before that is not waited for. The served folder is only read. Errors:
/// `entries.unasked: <why>`.
pub fn asked(
    build: &Path,
    state: &Path,
    scratch: &Path,
    entries: Option<&Path>,
    within: Duration,
) -> Result<Asked, String> {
    let until = Instant::now() + within;
    let unasked = |why: String| format!("entries.unasked: {why}");
    let _ = std::fs::remove_dir_all(scratch);
    std::fs::create_dir_all(scratch).map_err(|e| unasked(format!("scratch: {e}")))?;
    let own = state.join("entries");
    copy_support(state, scratch, entries.unwrap_or(&own)).map_err(unasked)?;
    let (out, err) = (scratch.join("unread.out"), scratch.join("worldd.err"));
    let mut ask = cleared(build);
    ask.args(["entries", "unread", "--dir"]).arg(scratch);
    let left = until.saturating_duration_since(Instant::now());
    match run_within(&mut ask, &out, &scratch.join("unread.err"), left) {
        Ok(0) => {
            let said = std::fs::read_to_string(&out).unwrap_or_default();
            // Only a build that has the command ends its answer so.
            if said.lines().any(|l| l.starts_with(UNREAD_END)) {
                let each = said.lines();
                let left = each.filter_map(|l| l.strip_prefix("unread ")?.split_once(": "));
                return Ok(Asked {
                    left_out: left
                        .map(|(k, why)| (k.to_owned(), why.to_owned()))
                        .collect(),
                    fits: said.lines().any(|l| l == ENTRIES_FIT),
                    roles: said.lines().any(|l| l == ROLES_FIT),
                });
            }
        }
        Err(why) if why == "late" => {
            return Err(unasked(format!("no answer within {} s", within.as_secs())));
        }
        _ => {}
    }
    copy_log(state, scratch, 0).map_err(unasked)?;
    let io = |e: std::io::Error| unasked(format!("scratch: {e}"));
    let said = File::create(&err).map_err(io)?;
    let child = cleared(build)
        .arg("serve")
        .arg("--dir")
        .arg(scratch)
        .arg("--socket")
        .arg(socket_path(scratch))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(said)
        .spawn()
        .map_err(|e| unasked(format!("no start: {e}")))?;
    let mut child = Killed(child);
    let mut ended = None;
    let served = connect_or_exit(
        &socket_path(scratch),
        until.saturating_duration_since(Instant::now()),
        &mut || {
            ended = child.0.try_wait().ok().flatten();
            ended.map(|status| status.to_string())
        },
    );
    drop(child);
    let said = std::fs::read_to_string(&err).unwrap_or_default();
    if served.is_err() {
        let how = match ended {
            Some(status) => format!("it ended, {status}"),
            None => format!("not within {} s", within.as_secs()),
        };
        return Err(unasked(format!(
            "the build did not serve the scratch copy: {how} (it said: {})",
            last_said(scratch)
        )));
    }
    Ok(Asked {
        left_out: left_out_said(&said),
        fits: false,
        roles: false,
    })
}

/// Beside the set a deploy kept ([`ENTRIES_BEFORE`]), which build served it and which replaced it (#9512):
/// `<state>/entries.before.served`, `<served> <replaced by> <the set's digest>`, written with the deploy's swap. A
/// rollback takes an entry from that set only when this names the build it goes back to: the set is whatever the last
/// swap replaced, older than that build after a release that brought the world no entries.
pub const ENTRIES_BEFORE_SERVED: &str = "entries.before.served";

/// Writes [`ENTRIES_BEFORE_SERVED`] for the set now kept.
pub fn note_kept(state: &Path, served: &[u8], by: &[u8]) -> std::io::Result<()> {
    let set = entries_digest(&state.join(ENTRIES_BEFORE)).unwrap_or(NO_FILES.into());
    let said = format!("{} {} {set}\n", to_hex(served), to_hex(by));
    write_whole(state, ENTRIES_BEFORE_SERVED, &said)
}

/// Whether [`ENTRIES_BEFORE`] is known to be the set the build `build` (its hash in hex) served: its record names
/// that build and this very set. A set with no record, or changed since, is not.
pub fn kept_served(state: &Path, build: &str) -> bool {
    let Ok(said) = std::fs::read_to_string(state.join(ENTRIES_BEFORE_SERVED)) else {
        return false;
    };
    let mut words = said.split_whitespace();
    let (served, _by, set) = (words.next(), words.next(), words.next());
    let kept = entries_digest(&state.join(ENTRIES_BEFORE));
    served == Some(build) && kept.is_some() && set == kept.as_deref()
}

/// While a rollback is between its pin and its restart (#9512): `<state>/entries.rollback`, `<from> <to> <what>
/// <digest>`, the builds in hex, what it does about the entries (`mix`, `whole` or `none`) and the digest of the set
/// it has ready, so that only that set is ever swapped in by it. Left there, the rollback was killed
/// after the pin, and the same rollback run again finishes it ([`Deploy::finish_roll_back`]).
pub const ROLLBACK_PENDING: &str = "entries.rollback";

/// How `worldd entries back` ends for a world made from a template whose entries a release changed (#10234) when it could
/// have ready none of the set the world was made with, and the old build does not say it starts with the release's
/// ([`ENTRIES_FIT`]): that build would not start, so the rollback is refused before its pin.
pub const ENTRIES_NOT_READY: i32 = 4;

/// Whether an entry that the world at `state` was made with has another text now: `entries.made` keeps each such as it
/// was, under its name (`worldd`'s, #10234).
fn mended(state: &Path) -> bool {
    let kept = std::fs::read_dir(state.join(directoryd::backup::ENTRIES_MADE));
    let files = kept.into_iter().flatten().flatten().map(|e| e.path());
    let mut entries = files.filter(|p| p.extension().is_some_and(|x| x == "json"));
    entries.any(|was| {
        let now = state
            .join("entries")
            .join(was.file_name().unwrap_or_default());
        std::fs::read(was).ok() != std::fs::read(now).ok()
    })
}

/// The list a stage or a take keeps in the world's folder of the kinds still on the world's own entry and why
/// (`worldd`'s, #7412): its next start shows it in `health.json`.
pub const ENTRIES_HELD: &str = "entries.held";

/// After a rollback put the world's entries back: the list of the release it left ([`ENTRIES_HELD`]) is removed, so
/// no start shows kinds held from a release whose entries the world is no longer on. The next stage writes the list
/// anew. What to say of it: nothing when there was no list.
pub fn end_held(state: &Path) -> Option<String> {
    match std::fs::remove_file(state.join(ENTRIES_HELD)) {
        Ok(()) => Some(format!(
            "entries: {ENTRIES_HELD} removed: it listed the kinds held from the release the world has left"
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!(
            "entries: {ENTRIES_HELD} not removed ({e}): a start still lists the kinds held from the release the world has left"
        )),
    }
}

/// Gives the mix ([`ENTRIES_BACK`]) the name [`ENTRIES_BEFORE`]. A kill leaves the mix under one of the two names,
/// whole, and this again finishes; `entries/` is not touched.
fn place_back(state: &Path) -> std::io::Result<()> {
    let (back, before) = (state.join(ENTRIES_BACK), state.join(ENTRIES_BEFORE));
    if before.exists() {
        std::fs::remove_dir_all(&before)?;
    }
    std::fs::rename(&back, &before)
}

/// #9486: what a rollback from `new` to `old` does to the world's public view, said and never refused: the public
/// stream is derived from the log, so a switch back that viewers pay for is still the switch back. `None` when `old`
/// reads every format `new` writes. A world whose public stream began on `new` in a format `old` does not read has no
/// viewers while it runs `old` (`health.json`, `stream.state` `degraded`): nothing there mends it but a build that reads it.
pub fn public_view_after_rollback(old: &Schemas, new: &Schemas) -> Option<String> {
    if new.stream_writes.is_empty() {
        return None;
    }
    if old.stream_reads.is_empty() {
        return Some(format!(
            "public view: the old build does not say which public stream formats it reads (the new one writes {:?}); if it cannot read a world's stream, that world has no viewers until it runs a build that does: look at `stream.state` in its `health.json`",
            new.stream_writes
        ));
    }
    let unread: Vec<&u64> = new.stream_writes.difference(&old.stream_reads).collect();
    (!unread.is_empty()).then(|| {
        format!(
            "public view: down for a world whose stream the new build began (format {unread:?}; the old build reads {:?}), until that world runs a build that reads it; its Souls and its log are not touched",
            old.stream_reads
        )
    })
}

/// How a world's process is restarted.
pub trait Unit {
    fn restart(&mut self) -> Result<(), String>;

    /// Ends the world's process, for good until [`Unit::restart`]: it has ended when this returns. Asked only by a step
    /// that must know its start writes nothing more (`crate::tiles`).
    fn stop(&mut self) -> Result<(), String> {
        Err("stop: this unit cannot be stopped".into())
    }

    /// `canary.exited` with what it saw once the world's process has ended since [`Unit::restart`], so the canary
    /// waiting for a slow start fails at once on an exit (R17); `None` while it runs, or where it cannot tell.
    fn exited(&mut self) -> Option<String> {
        None
    }

    /// Whether the world is asleep (O2, #6586): its process exited 75 and nothing started it since. `false` where it
    /// cannot tell, so a deploy restarts it as any awake world.
    fn asleep(&mut self) -> bool {
        false
    }
}

/// `worldd@<world>.service` under systemd (O1). `--no-block`: a build that never says READY must not hold the deploy.
/// The second field is the lowest `NRestarts` seen since the restart ([`Unit::exited`]).
pub struct Systemd(pub String, pub Option<u64>);

impl Systemd {
    pub fn new(world: String) -> Systemd {
        Systemd(world, None)
    }

    fn unit(&self) -> String {
        format!("worldd@{}.service", self.0)
    }

    /// systemd's count of the unit's automatic restarts (`Restart=always`): one more each time its process ends.
    fn restarts(&self) -> Option<u64> {
        let out = Command::new("systemctl")
            .args(["show", "--property=NRestarts", "--value", &self.unit()])
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    }
}

impl Unit for Systemd {
    fn restart(&mut self) -> Result<(), String> {
        let unit = self.unit();
        let st = Command::new("systemctl")
            .args(["restart", "--no-block", &unit])
            .status()
            .map_err(|e| format!("restart: {e}"))?;
        self.1 = self.restarts();
        st.success()
            .then_some(())
            .ok_or_else(|| format!("restart: systemctl restart {unit}: {st}"))
    }

    fn stop(&mut self) -> Result<(), String> {
        let unit = self.unit();
        let st = Command::new("systemctl")
            .args(["stop", &unit])
            .status()
            .map_err(|e| format!("stop: {e}"))?;
        st.success()
            .then_some(())
            .ok_or_else(|| format!("stop: systemctl stop {unit}: {st}"))
    }

    fn exited(&mut self) -> Option<String> {
        let now = self.restarts()?;
        let unit = self.unit();
        exits_since(&mut self.1, now, &unit)
    }

    /// `ActiveState=inactive` and `ExecMainStatus=75`, as `sleep-rollout.sh`'s `state` reads them.
    fn asleep(&mut self) -> bool {
        Command::new("systemctl")
            .args([
                "show",
                "--property=ActiveState",
                "--property=ExecMainStatus",
                &self.unit(),
            ])
            .output()
            .is_ok_and(|out| asleep_shown(&String::from_utf8_lossy(&out.stdout)))
    }
}

/// [`Systemd::asleep`]'s reading of `systemctl show`: inactive, and its last process exited 75 (a sleep).
fn asleep_shown(shown: &str) -> bool {
    let has = |line: &str| shown.lines().any(|l| l.trim() == line);
    has("ActiveState=inactive") && has("ExecMainStatus=75")
}

/// [`Systemd::exited`]'s rule on a reading `now` of `NRestarts`: the lowest count seen (`low`) is the start's, since a
/// manual restart may reset the count after it was first read; a count above it means the process ended.
fn exits_since(low: &mut Option<u64>, now: u64, unit: &str) -> Option<String> {
    let least = *low.get_or_insert(now);
    if now > least {
        return Some(format!(
            "canary.exited: {unit} ended while starting ({} automatic restarts since the deploy's)",
            now - least
        ));
    }
    *low = Some(least.min(now));
    None
}

/// A deploy's timeline: milliseconds from its start, and what happened.
#[derive(Clone, Debug, Default)]
pub struct Timeline(pub Vec<(u128, String)>);

/// How a deploy ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The new build passed the canary and stays pinned.
    Kept,
    /// The world was asleep (`--leave-asleep`, #6586): the new build is pinned and the release's entries are in, and
    /// nothing was started; its next wake runs them.
    MovedAsleep,
    /// The canary found `fault` and the world runs the old build again, healthy.
    RolledBack { fault: String },
    /// The rehearsal failed: the pin never moved.
    NotDeployed { why: String },
    /// A rollback was needed or asked and refused; the world runs what it ran.
    Refused { why: String },
}

/// The records the world has written to its served log, those a compaction gave back among them; why, when they cannot
/// be counted (never 0 then: that would read as a build that wrote nothing).
pub fn records(state: &Path) -> Result<u64, String> {
    let found = look(&log_path(state)).map_err(|e| e.to_string())?;
    Ok(found.first + found.records.len() as u64)
}

/// One world, one deploy.
pub struct Deploy<'a> {
    pub store: &'a dyn Store,
    pub root: &'a Path,
    pub world: World,
    pub canary: Canary,
    /// Records of the served log the rehearsal replays.
    pub window: usize,
    /// A world asleep is moved asleep (#6586): pinned (and its entries swapped) but neither restarted nor watched. A
    /// release sets it for every world but its canary.
    pub leave_asleep: bool,
}

impl Deploy<'_> {
    fn path(&self, build: &[u8]) -> PathBuf {
        build_path(self.root, build)
    }

    /// The rehearsal alone (`deploy --rehearse-only`): `new` on a scratch copy of the world, as [`Deploy::run`]
    /// begins. It reads neither the store nor the pin, restarts nothing and writes only under `rehearsals/`. The copy
    /// of a build that passed is removed, and one that was never whole; a refused build's stays for whoever looks into
    /// it, until that build is rehearsed again, in a release on the next world: so the refusal ends with the last the
    /// build said there ([`with_last_said`]). A world turned to blocks is copied only for a build that knows one.
    pub fn rehearse(&self, new: &[u8], probe: &mut Probe) -> Result<Rehearsal, String> {
        self.knows_turned(new)?;
        // Short, so its socket's path fits (104 bytes on macOS): one rehearsal of a build at a time on a machine.
        let scratch = self.root.join("rehearsals").join(&to_hex(new)[..16]);
        let r = rehearse(
            &self.path(new),
            &state_path(self.root, &self.world),
            &scratch,
            self.window,
            &self.canary,
            probe,
        )
        .map_err(|why| with_last_said(why, &scratch));
        if r.as_ref()
            .err()
            .is_none_or(|why| why.starts_with("rehearsal.scratch"))
        {
            let _ = std::fs::remove_dir_all(&scratch);
        }
        r
    }

    /// Whether `new` may be given this world as it keeps its tiles (#10197): one its operator had turned to blocks goes only
    /// to a build that knows such a world ([`TURNED`]), by a deploy as by a rollback ([`as_kept`]). The first builds with
    /// blocks would serve it for one in one piece, and pass every rehearsal, and refuse its land edits from then on.
    fn knows_turned(&self, new: &[u8]) -> Result<(), String> {
        let state = state_path(self.root, &self.world);
        let made_so = own_header(&state).is_some_and(|h| h.tiles_in_blocks());
        if made_so || !crate::tiles::turned(&state) {
            return Ok(());
        }
        if schemas(&self.path(new))?.kept_reads.contains(TURNED) {
            return Ok(());
        }
        Err(format!(
            "deploy.kept-unread: the world was turned to blocks, and this build does not know such a world (its `worldd \
             schemas` does not say `kept-reads {TURNED}`): there its land edits would be refused; `deploy tiles <world> \
             --into-one-piece` first, then this deploy"
        ))
    }

    /// Rehearses `new`, pins it, restarts the world and watches it; rolls back to the build it replaced on a fault. A
    /// world asleep with [`Deploy::leave_asleep`] is pinned and left asleep.
    pub fn run(
        &self,
        new: &[u8],
        unit: &mut dyn Unit,
        probe: &mut Probe,
    ) -> (Ended, Timeline, Option<Rehearsal>) {
        let t0 = Instant::now();
        let mut tl = Timeline::default();
        let mut note = |s: String| tl.0.push((t0.elapsed().as_millis(), s));
        let state = state_path(self.root, &self.world);
        let old = match pin(self.store, self.root, &self.world) {
            Ok((b, _)) => b,
            Err(e) => return (Ended::NotDeployed { why: e }, tl, None),
        };
        // A deploy killed as it swapped the entries: finished first, for the rehearsal to read the set the world has.
        let settled = match settle_entries(&state) {
            Ok(s) => s.filter(|s| s.forward),
            Err(why) => return (Ended::NotDeployed { why }, tl, None),
        };
        if settled.is_some() {
            note(format!(
                "entries: an earlier deploy was killed as it swapped them: the release's are in; the world's own kept \
                 in {ENTRIES_BEFORE}"
            ));
        }
        let r = match self.rehearse(new, probe) {
            Ok(r) => r,
            Err(why) => {
                note(format!("rehearsal failed: {why}"));
                return (Ended::NotDeployed { why }, tl, None);
            }
        };
        if r.dropped_probe {
            note(
                "rehearsal.probe-dropped: a probe receipt of an earlier rehearsal no longer served"
                    .into(),
            );
        }
        note(format!(
            "rehearsed on a scratch copy: {} records copied, {} recorded intents fed, {} named ends{}",
            r.copied,
            r.fed,
            r.ended,
            r.still_going()
        ));
        let before = match records(&state) {
            Ok(n) => n,
            Err(e) => {
                let why = format!("deploy.records-uncounted: {e}");
                note(format!("not deployed: {why}"));
                return (Ended::NotDeployed { why }, tl, Some(r));
            }
        };
        if let Err(why) = set_pin(self.store, &self.world, new) {
            return (Ended::NotDeployed { why }, tl, Some(r));
        }
        note(format!("pinned {}", &to_hex(new)[..16]));
        // The release's entries go in between the pin and the restart, so only the new build reads them. A swap that
        // fails leaves the world its own entries, as a deploy without them.
        let unserved = settled.is_some_and(|s| s.unserved);
        let swapped = (unserved || state.join(ENTRIES_NEXT).is_dir())
            && match swap_entries(&state, true) {
                Ok(()) => {
                    // Which build served the set kept, for a rollback to know it by (#9512).
                    let _ = note_kept(&state, &old, new);
                    note(format!(
                        "entries: the release's; the world's own kept in {ENTRIES_BEFORE}"
                    ));
                    true
                }
                Err(e) => {
                    note(format!(
                        "entries: not swapped ({e}): the world keeps its own"
                    ));
                    false
                }
            };
        // Asked after the pin and the swap: a world an alarm started meanwhile is awake now, and is restarted and
        // watched as any other; one still asleep reads both at its next wake.
        if self.leave_asleep && unit.asleep() {
            note("moved asleep: not restarted; its next wake runs the new build".into());
            return (Ended::MovedAsleep, tl, Some(r));
        }
        if let Err(why) = unit.restart() {
            // Not restarted onto them: the world's own go back, as a deploy that never took them.
            if swapped && swap_entries(&state, false).is_ok() {
                note("entries: the world's own put back".into());
                if let Some(said) = end_held(&state) {
                    note(said);
                }
            }
            return (Ended::NotDeployed { why }, tl, Some(r));
        }
        note("restarted: the canary watch begins".into());
        let socket = served_socket(self.root, &self.world);
        let fault = match watch_unit(&socket, &self.canary, probe, false, &mut || unit.exited()) {
            Ok(()) => {
                note(format!(
                    "healthy for {} ms: kept",
                    self.canary.window.as_millis()
                ));
                return (Ended::Kept, tl, Some(r));
            }
            Err(f) => f,
        };
        note(format!("fault: {fault}"));
        // It wrote nothing only where the log holds exactly what it held. One that cannot be counted, or holds fewer,
        // is taken as written, as the rollback by hand takes every one: the schemas are compared then.
        let now = records(&state);
        let wrote = now != Ok(before);
        note(match now {
            // The old build's last ones among them: it wrote until it was stopped.
            Ok(n) if n >= before => format!(
                "the log gained {} records since the deploy counted it",
                n - before
            ),
            Ok(n) => format!("the log holds {n} records, {before} before: taken as written to"),
            Err(e) => format!("the log's records cannot be counted, taken as written to: {e}"),
        });
        // Code rolls back, data never: the world's own entries go back only when the new build wrote nothing under
        // the release's (a body may already hold a slot only they declare).
        // Under records the release's set stays, but for the kinds the old build cannot read (#9512, in the rollback).
        let mut stays = swapped && wrote;
        if swapped && !wrote {
            match swap_entries(&state, false) {
                Ok(()) => {
                    note("entries: the world's own put back".into());
                    if let Some(said) = end_held(&state) {
                        note(said);
                    }
                }
                Err(e) => {
                    note(format!("entries: the release's kept, not put back: {e}"));
                    stays = true;
                }
            }
        }
        // Entries this deploy did not bring are those the old build ran on.
        let back = stays.then(Back::default);
        match self.roll_back_with(&old, new, wrote, back, unit, probe, &mut note) {
            Ok(()) => (Ended::RolledBack { fault }, tl, Some(r)),
            Err(why) => (Ended::Refused { why }, tl, Some(r)),
        }
    }

    /// Takes the world from `new` back to `old`: the schema check, the pin, the restart, and a watch until it serves.
    /// When the new build wrote records, the entries the old build cannot read are put back on the way
    /// ([`Deploy::roll_back_with`]), within [`ENTRIES_BACK_WITHIN`].
    pub fn roll_back(
        &self,
        old: &[u8],
        new: &[u8],
        new_wrote: bool,
        unit: &mut dyn Unit,
        probe: &mut Probe,
        note: &mut dyn FnMut(String),
    ) -> Result<(), String> {
        // A build that wrote nothing was never started on the release's entries: those are its caller's to put back.
        let back = new_wrote.then(Back::default);
        self.roll_back_with(old, new, new_wrote, back, unit, probe, note)
    }

    /// Before the pin moves, what a rollback to `old` does about the world's entries (#9512): whether a set stands
    /// ready to be swapped in once the pin is back. A world never started on the release's set (a deploy killed as it
    /// swapped them, or one moved asleep and not woken since, the set kept recorded as what `old` served) gets its own set back whole. Otherwise the build being left, which reads both sets, is asked
    /// for the mix (`worldd entries back`: the old build asked on a scratch copy, the kinds it cannot read taken from
    /// [`ENTRIES_BEFORE`] or `back.kinds` where the world's state fits them, the mix tried once), as
    /// [`ENTRIES_BACK`]. Every line it says is noted. Whatever fails, or is not done within `back.within`, leaves the
    /// entries as they are and says so: the rollback goes on. For a world made from a template it has the entries that
    /// world was made with ready there before it asks the old build anything (#10234): a set that is ready goes in
    /// however the check ends. Where a release changed those and none is ready, an old build that did not say it starts
    /// with the release's would not start: `Err`, and the rollback is refused ([`ENTRIES_NOT_READY`]).
    fn entries_back(
        &self,
        old: &[u8],
        new: &[u8],
        back: &Back<'_>,
        note: &mut dyn FnMut(String),
    ) -> Result<Option<bool>, String> {
        let state = state_path(self.root, &self.world);
        if !state.join("entries").is_dir() {
            return Ok(None);
        }
        let refused = |why: &str| {
            format!(
                "entries.made-not-ready: {why}; a release changed entries this world was made with, and the old build is \
                 not known to start with those: nothing was changed; mend that, then roll back again"
            )
        };
        match settle_entries(&state) {
            Ok(Some(s)) if s.forward && s.unserved => return Ok(Some(true)),
            Ok(_) => {}
            Err(why) if mended(&state) => return Err(refused(&why)),
            Err(why) => {
                note(format!("entries: not put back: {why}"));
                return Ok(None);
            }
        }
        // A world moved asleep, never woken since: the set kept is the one it last served. It goes back whole only
        // where its record names `old`: asleep through an earlier release too, it is older than `old`'s own, and
        // the check below decides by kind.
        let served = std::fs::read_to_string(state.join(ENTRIES_SERVED)).ok();
        let kept = entries_digest(&state.join(ENTRIES_BEFORE));
        if kept.is_some()
            && served.as_deref().map(str::trim) == kept.as_deref()
            && kept_served(&state, &to_hex(old))
        {
            return Ok(Some(true));
        }
        let room = self.root.join("rehearsals");
        // Short, as a rehearsal's: its socket's path must fit.
        let scratch = room.join(format!("{}b", &to_hex(old)[..15]));
        let said = room.join(format!("{}b.out", &to_hex(old)[..15]));
        let _ = std::fs::create_dir_all(&room);
        // One an earlier rollback left is not this one's.
        let staged = state.join(ENTRIES_BACK);
        let _ = std::fs::remove_dir_all(&staged);
        let mut ask = cleared(&self.path(new));
        ask.args(["entries", "back", "--dir"])
            .arg(&state)
            .arg("--old")
            .arg(self.path(old))
            .arg("--old-hash")
            .arg(to_hex(old))
            .arg("--scratch")
            .arg(&scratch)
            .arg("--within-s")
            .arg(back.within.as_secs().max(1).to_string());
        if let Some(kinds) = back.kinds {
            ask.arg("--kinds").arg(kinds);
        }
        let ended = run_within(&mut ask, &said, &room.join("back.err"), back.within);
        for line in std::fs::read_to_string(&said).unwrap_or_default().lines() {
            if !line.trim().is_empty() {
                note(line.trim_end().to_owned());
            }
        }
        let _ = std::fs::remove_dir_all(&scratch);
        // Whether the old build is not known to start with what the world has, by its word or, without one, by the folder.
        let stuck = match &ended {
            Ok(0 | 3) => false,
            Ok(ENTRIES_NOT_READY) => true,
            _ => mended(&state),
        };
        let why = match ended {
            Ok(0) => None,
            Ok(2) => Some(
                "the build being left has no `entries back` (one from before #9512)".to_owned(),
            ),
            Ok(ENTRIES_NOT_READY) => Some("the set it was made with could not be had ready".into()),
            Ok(n) => Some(format!("the check ended {n}")),
            Err(why) if why == "late" => Some(format!(
                "the check did not end within {} s",
                back.within.as_secs()
            )),
            Err(why) => Some(why),
        };
        // It has its name only once it is whole.
        let ready = staged.is_dir();
        match why {
            Some(why) if ready => note(format!(
                "entries: {why}: the set it had ready by then goes in"
            )),
            Some(why) if stuck => return Err(refused(&why)),
            Some(why) => note(format!(
                "entries: not put back: {why}; the code goes back as it is"
            )),
            None => {}
        }
        Ok(ready.then_some(false))
    }

    /// [`Deploy::roll_back`], with what it does about the entries: `back`, or nothing for none.
    #[allow(clippy::too_many_arguments)]
    pub fn roll_back_with(
        &self,
        old: &[u8],
        new: &[u8],
        new_wrote: bool,
        back: Option<Back<'_>>,
        unit: &mut dyn Unit,
        probe: &mut Probe,
        note: &mut dyn FnMut(String),
    ) -> Result<(), String> {
        let check = schemas(&self.path(old))
            .and_then(|o| Ok((o, schemas(&self.path(new))?)))
            .and_then(|(o, n)| {
                let n = as_kept(n, &o, &state_path(self.root, &self.world));
                rollback_check(&o, &n, new_wrote).map(|()| (o, n))
            });
        match check {
            Err(why) => {
                note(format!("rollback refused: {why}"));
                return Err(why);
            }
            // #9486: said, never refused.
            Ok((o, n)) => {
                if let Some(say) = public_view_after_rollback(&o, &n) {
                    note(say);
                }
            }
        }
        // Asked before the pin moves: a set to swap in once it has, or none.
        let asked = back.map_or(Ok(None), |b| self.entries_back(old, new, &b, note));
        let what = match asked {
            Ok(Some(true)) => "whole",
            Ok(Some(false)) => "mix",
            Ok(None) => "none",
            Err(why) => {
                note(format!("rollback refused: {why}"));
                return Err(why);
            }
        };
        // Said before the pin: a rollback killed after it is finished by the same rollback run again.
        let state = state_path(self.root, &self.world);
        let pending = state.join(ROLLBACK_PENDING);
        let ready = match what {
            "mix" => entries_digest(&state.join(ENTRIES_BACK)),
            "whole" => entries_digest(&state.join(ENTRIES_BEFORE)),
            _ => None,
        }
        .unwrap_or(NO_FILES.into());
        if state.is_dir() {
            let said = format!("{} {} {what} {ready}\n", to_hex(new), to_hex(old));
            let _ = write_whole(&state, ROLLBACK_PENDING, &said);
        }
        set_pin(self.store, &self.world, old).inspect_err(|_| {
            let _ = std::fs::remove_file(&pending);
        })?;
        note(format!("pinned back {}", &to_hex(old)[..16]));
        self.entries_in(&state, what, &ready, note);
        self.serve_back(&state, unit, probe, note)
    }

    /// Between the pin and the restart, as a deploy's swap, so that only the old build starts on them: the set a
    /// rollback has ready goes in (`what`: the `mix`, or the world's own `whole`). Every step finds what a kill left
    /// and goes on from there.
    fn entries_in(&self, state: &Path, what: &str, ready: &str, note: &mut dyn FnMut(String)) {
        if what != "mix" && what != "whole" {
            return;
        }
        // Only the set that was ready: by its digest, under whichever name a kill left it.
        let holds = |name: &str| entries_digest(&state.join(name)).as_deref() == Some(ready);
        let swapped = (|| {
            if what == "mix" && holds(ENTRIES_BACK) {
                place_back(state)?;
            }
            settle_entries(state).map_err(std::io::Error::other)?;
            if holds(ENTRIES_BEFORE) {
                swap_entries(state, false)?;
            }
            Ok::<bool, std::io::Error>(holds("entries"))
        })();
        let put_back = matches!(swapped, Ok(true));
        match swapped {
            Ok(true) if what == "whole" => note(
                "entries: the world's own put back: it was never started on the release's".into(),
            ),
            Ok(true) => note(format!(
                "entries: swapped in: the kinds above are put back; the release's set kept in {ENTRIES_NEXT}"
            )),
            Ok(false) => note(
                "entries: not put back: the set that was ready is no longer in the world's folder"
                    .into(),
            ),
            Err(e) => {
                let _ = std::fs::remove_dir_all(state.join(ENTRIES_BACK));
                note(format!("entries: not put back: the swap failed: {e}"));
            }
        }
        if put_back && let Some(said) = end_held(state) {
            note(said);
        }
    }

    /// The end of a rollback, after the pin and the entries: the restart, and a watch until the world serves. A
    /// sleeper is left asleep. From the restart on, nothing is left for a second run to finish.
    fn serve_back(
        &self,
        state: &Path,
        unit: &mut dyn Unit,
        probe: &mut Probe,
        note: &mut dyn FnMut(String),
    ) -> Result<(), String> {
        let pending = state.join(ROLLBACK_PENDING);
        if self.leave_asleep && unit.asleep() {
            let _ = std::fs::remove_file(&pending);
            note("asleep: not restarted; its next wake runs the build pinned back".into());
            return Ok(());
        }
        unit.restart()?;
        let _ = std::fs::remove_file(&pending);
        note("restarted".into());
        let back = Canary {
            window: Duration::from_secs(60),
            ..self.canary
        };
        watch(&served_socket(self.root, &self.world), &back, probe, true)?;
        note("serving again: the probe is answered".into());
        Ok(())
    }

    /// Finishes a rollback from `new` to `old` that was killed between its pin and its restart (#9512), for a world
    /// already pinned to `old`: the entries it had ready are swapped in and the world is restarted, as it would have
    /// done. `None`, with nothing touched, when no rollback between these two builds was left unfinished
    /// ([`ROLLBACK_PENDING`]): the caller refuses as for any world not pinned to `new`.
    pub fn finish_roll_back(
        &self,
        old: &[u8],
        new: &[u8],
        unit: &mut dyn Unit,
        probe: &mut Probe,
        note: &mut dyn FnMut(String),
    ) -> Option<Result<(), String>> {
        let state = state_path(self.root, &self.world);
        let said = std::fs::read_to_string(state.join(ROLLBACK_PENDING)).ok()?;
        let mut words = said.split_whitespace();
        if words.next()? != to_hex(new) || words.next()? != to_hex(old) {
            return None;
        }
        let (what, ready) = (words.next()?, words.next()?);
        note("an earlier rollback to this build was killed after its pin: finishing it".into());
        self.entries_in(&state, what, ready, note);
        Some(self.serve_back(&state, unit, probe, note))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(reads: &[&str], writes: &[&str]) -> Schemas {
        Schemas {
            reads: reads.iter().map(|x| x.to_string()).collect(),
            writes: writes.iter().map(|x| x.to_string()).collect(),
            ..Schemas::default()
        }
    }

    /// Writes the log in `state` on to `n` records and compacts it to begin at record `cut`, as a compactor does.
    fn compacted_log(state: &Path, cut: u64, n: u64) {
        use sim::log::compact::{Cut, prepare};
        std::fs::create_dir_all(state).unwrap();
        let path = log_path(state);
        let (mut log, found) = Log::open(FileStore::open(&path).unwrap(), 1).unwrap();
        let empty = encode(&Value::Map(BTreeMap::new())).unwrap();
        for _ in found.first + found.records.len() as u64..cut {
            log.append(empty.clone()).unwrap();
        }
        log.wait_durable(cut).unwrap();
        let at = log.durable_at();
        let durable = log.durable_mark();
        durable.compact(prepare(&path, Cut { at, note: 0 }, at).unwrap().unwrap());
        for _ in cut..n {
            log.append(empty.clone()).unwrap();
        }
        log.wait_durable(n).unwrap();
        // The writer finishes the copy just after the sync that `wait_durable` saw.
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            match durable.compacted() {
                Some(done) => return assert_eq!(done.expect("compacted").at, at),
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        panic!("the log was not compacted");
    }

    /// #9726: the records of a world whose log was compacted count on from its cut (they counted 0), and a log that
    /// cannot be read has no count.
    #[test]
    fn a_compacted_logs_records_are_counted_from_the_worlds_first() {
        let dir = std::env::temp_dir().join(format!("counted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        compacted_log(&dir, 12, 20);
        assert_eq!(records(&dir), Ok(20));
        let (mut log, _) = Log::open(FileStore::open(&log_path(&dir)).unwrap(), 1).unwrap();
        log.append(vec![1]).unwrap();
        log.wait_durable(21).unwrap();
        drop(log.close());
        assert_eq!(records(&dir), Ok(21), "one record more is seen");
        std::fs::remove_file(log_path(&dir)).unwrap();
        assert!(records(&dir).unwrap_err().starts_with("log-io"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A large ground's import is several records (`worldd`'s `seed_parts`), as many as the world's header says: a copy
    /// holds them all, however far back its window begins, or the copied world would start with a part of its ground.
    #[test]
    fn a_copy_holds_every_record_of_the_import() {
        let dir = std::env::temp_dir().join(format!("import-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (state, scratch) = (dir.join("state"), dir.join("copy"));
        std::fs::create_dir_all(&state).unwrap();
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        for k in 0..13 {
            log.append(vec![k]).unwrap();
        }
        log.wait_durable(13).unwrap();
        drop(log.close());
        let mut copied = |window: usize| {
            let _ = std::fs::remove_dir_all(&scratch);
            std::fs::create_dir_all(&scratch).unwrap();
            let c = copy_log(&state, &scratch, window).expect("copied");
            assert_eq!(c.from, 0, "the last {window}");
            c.to
        };
        let ends = |copied: &mut dyn FnMut(usize) -> u64| [100, 11, 10, 9, 0].map(copied);
        // A world from before a header said: its import was one record.
        assert_eq!(ends(&mut copied), [1, 2, 3, 4, 13]);
        let h = fixture_header();
        std::fs::write(state.join("header"), h.stored()).unwrap();
        assert_eq!(ends(&mut copied), [1, 2, 3, 4, 13]);
        std::fs::write(state.join("header"), h.beginning(3).unwrap().stored()).unwrap();
        assert_eq!(ends(&mut copied), [3, 3, 3, 4, 13]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn fixture_header() -> replica::effects::Header {
        use replica::effects::{FIXTURE_HEADER, Header, fixture_bytes};
        Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
    }

    /// #9726: a copy of a compacted log reaches the oldest checkpoint its log still reaches from the cut, not one from
    /// before it: with a window that begins before the later one the copy held only the older, and a good world was
    /// refused (`log-compacted-past-checkpoint`). A checkpoint removed since they were listed is passed over.
    #[test]
    fn i9726_a_copy_reaches_a_checkpoint_after_its_logs_cut() {
        let dir = std::env::temp_dir().join(format!("cut-ckpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (state, scratch) = (dir.join("state"), dir.join("copy"));
        compacted_log(&state, 12, 30);
        let named = |n: u64| format!("checkpoints/ckpt-{n:020}");
        std::fs::create_dir_all(state.join("checkpoints")).unwrap();
        for n in [5, 16] {
            std::fs::write(state.join(named(n)), n.to_string()).unwrap();
        }
        // One listed and gone: a name that leads nowhere.
        std::os::unix::fs::symlink(dir.join("gone"), state.join(named(20))).unwrap();
        for (window, to) in [(20, 16), (14, 16), (13, 17), (0, 30)] {
            let _ = std::fs::remove_dir_all(&scratch);
            std::fs::create_dir_all(&scratch).unwrap();
            let c = copy_log(&state, &scratch, window).expect("copied");
            assert_eq!((c.from, c.to), (12, to), "the last {window}");
            assert!(scratch.join(named(16)).exists(), "the last {window}");
            assert_eq!(records(&scratch), Ok(to), "the last {window}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #9726: after a fault the new build is taken to have written nothing only where the log holds exactly what it held
    /// before the pin. A log it had compacted in the watch counted 0 records, so the world went back to a build that
    /// does not read what was written, unasked. The check compares what the two builds say they read and write, never
    /// the log, so it is made for a log that cannot be read too.
    #[test]
    fn i9726_a_fault_after_the_new_build_compacted_the_log_asks_whether_the_old_one_reads_it() {
        use directoryd::directory::store::Memory;
        use std::os::unix::fs::PermissionsExt;
        /// The unit: its first start is the new build's, which does `wrote` to the log and ends; the next is the old
        /// build's, which serves and answers the probe.
        struct Stand {
            wrote: fn(&Path),
            state: PathBuf,
            socket: PathBuf,
            starts: usize,
        }
        impl Unit for Stand {
            fn restart(&mut self) -> Result<(), String> {
                self.starts += 1;
                if self.starts == 1 {
                    (self.wrote)(&self.state);
                    return Ok(());
                }
                let listener = std::os::unix::net::UnixListener::bind(&self.socket)
                    .map_err(|e| format!("stand-in: {e}"))?;
                std::thread::spawn(move || {
                    let (mut s, _) = listener.accept().unwrap();
                    while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(10)) {
                        let Value::Map(m) = decode(&frame).unwrap().value else {
                            panic!("a map")
                        };
                        let answer = Value::Map(BTreeMap::from([
                            (1, Value::Uint(1)),
                            (wire::ASK, m[&wire::ASK].clone()),
                            (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                        ]));
                        if !send(&mut s, &encode(&answer).unwrap()) {
                            return;
                        }
                    }
                });
                Ok(())
            }
            fn exited(&mut self) -> Option<String> {
                Some("canary.exited: stand-in".into())
            }
        }
        let root = std::env::temp_dir().join(format!("rf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let world = World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        let socket = served_socket(&root, &world);
        // A Unix socket's path is at most 104 bytes on macOS, whose temporary folder is a long one: the old build's
        // start fails there, once the world is pinned back.
        let fits = socket.as_os_str().len() < 104;
        // The new build is the catch-up test's fake world; it writes two schemas, and one of the old builds reads both.
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        let serves = format!(
            "export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\nexec {quoted} --exact {NAME} --nocapture"
        );
        let build = |name: &str, schemas: &str, body: &str| {
            let hash = crate::build_hash(name.as_bytes());
            let path = build_path(&root, &hash);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let schemas = format!("[ \"$1\" != schemas ] || {{ printf '{schemas}'; exit 0; }}");
            std::fs::write(&path, format!("#!/bin/sh\n{schemas}\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            hash
        };
        let reads_both = build("reads both", r"reads s\nreads t\nwrites s\n", "");
        let reads_one = build("reads one", r"reads s\nwrites s\n", "");
        let new = build("new", r"reads s\nreads t\nwrites s\nwrites t\n", &serves);
        // What the log is at the deploy, and what the new build does to it before it ends.
        let whole: fn(&Path) = |state| {
            let (mut log, _) = Log::open(FileStore::open(&log_path(state)).unwrap(), 1).unwrap();
            for _ in 0..3 {
                log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
                    .unwrap();
            }
            log.wait_durable(3).unwrap();
            drop(log.close());
        };
        let compacted: fn(&Path) = |state| compacted_log(state, 5, 8);
        let more: fn(&Path) = |state| compacted_log(state, 9, 12);
        let nothing: fn(&Path) = |_| {};
        let damaged: fn(&Path) = |state| {
            let mut bytes = std::fs::read(log_path(state)).unwrap();
            bytes[sim::log::HEADER_LEN + sim::log::HEAD_LEN] ^= 1;
            std::fs::write(log_path(state), bytes).unwrap();
        };
        let fewer: fn(&Path) = |state| {
            std::fs::remove_file(log_path(state)).unwrap();
            drop(Log::open(FileStore::open(&log_path(state)).unwrap(), 1).unwrap());
        };
        let deployed = |held: fn(&Path), wrote: fn(&Path), old: &[u8], new: &[u8]| {
            let _ = std::fs::remove_dir_all(&state);
            std::fs::create_dir_all(&state).unwrap();
            held(&state);
            let store = Memory::default();
            set_pin(&store, &world, old).unwrap();
            let d = Deploy {
                store: &store,
                root: &root,
                world,
                canary: Canary {
                    window: Duration::from_secs(1),
                    start_within: Duration::from_secs(5),
                    answer_within: Duration::from_millis(200),
                    every: Duration::from_millis(100),
                },
                window: 2,
                leave_asleep: false,
            };
            let mut unit = Stand {
                wrote,
                state: state.clone(),
                socket: socket.clone(),
                starts: 0,
            };
            let (ended, tl, _) = d.run(new, &mut unit, &mut Probe::Ask(0));
            let pinned = pin(&store, &root, &world).unwrap().0;
            (ended, tl, pinned, unit.starts)
        };
        for (held, wrote, old, back, said) in [
            (whole, compacted, &reads_one, false, "gained 5 records"),
            (whole, compacted, &reads_both, true, "gained 5 records"),
            (compacted, more, &reads_one, false, "gained 4 records"),
            (compacted, more, &reads_both, true, "gained 4 records"),
            (compacted, nothing, &reads_one, true, "gained 0 records"),
            (whole, damaged, &reads_one, false, "cannot be counted"),
            (whole, damaged, &reads_both, true, "cannot be counted"),
            (whole, fewer, &reads_one, false, "holds 0 records, 3 before"),
        ] {
            let (ended, tl, pinned, starts) = deployed(held, wrote, old, &new);
            if back {
                assert_eq!((&pinned, starts), (old, 2), "{ended:?} {tl:?}");
                let rolled_back = matches!(ended, Ended::RolledBack { .. });
                assert!(rolled_back || !fits, "{ended:?} {tl:?}");
            } else {
                assert_eq!((&pinned, starts), (&new, 1), "{ended:?} {tl:?}");
                assert!(
                    matches!(&ended, Ended::Refused { why } if why.starts_with("rollback.schema-unread")),
                    "{ended:?} {tl:?}"
                );
            }
            assert!(tl.0.iter().any(|(_, s)| s.contains(said)), "{said}: {tl:?}");
        }
        // The same fault with a release's entries in (#10234): the deploy's own way back asks the new build for the set
        // the old one needs, and the one it had ready goes in, though the asking failed.
        let asked = "if [ \"$1\" = entries ]; then rm -rf \"$4/entries.next\"; cp -R \"$4/entries.before\" \"$4/entries.back\"; exit 1; fi";
        let brings = build(
            "brings entries",
            r"reads s\nreads t\nwrites s\nwrites t\n",
            &format!("{asked}\n{serves}"),
        );
        let with: fn(&Path) = |state| {
            compacted_log(state, 5, 8);
            for (set, text) in [("entries", "a"), (ENTRIES_NEXT, "a newer")] {
                std::fs::create_dir_all(state.join(set)).unwrap();
                std::fs::write(state.join(set).join("a.json"), text).unwrap();
            }
        };
        let (ended, tl, pinned, starts) = deployed(with, more, &reads_both, &brings);
        assert_eq!((&pinned, starts), (&reads_both, 2), "{ended:?} {tl:?}");
        let said = "the check ended 1: the set it had ready by then goes in";
        assert!(tl.0.iter().any(|(_, s)| s.contains(said)), "{tl:?}");
        let read = |set: &str| std::fs::read_to_string(state.join(set).join("a.json")).ok();
        assert_eq!(read("entries").as_deref(), Some("a"), "{tl:?}");
        assert_eq!(read(ENTRIES_NEXT).as_deref(), Some("a newer"), "{tl:?}");
        // The new build ended with nothing written, and the world's own entries cannot be put back: in a world made from
        // a template the old build would not start on the release's, so it is not pinned.
        let made: fn(&Path) = |state| {
            compacted_log(state, 5, 8);
            for (set, text) in [
                ("entries", "a"),
                ("entries.made", "a"),
                (ENTRIES_NEXT, "a newer"),
            ] {
                std::fs::create_dir_all(state.join(set)).unwrap();
                std::fs::write(state.join(set).join("a.json"), text).unwrap();
            }
        };
        let unsettled: fn(&Path) =
            |state| std::fs::write(state.join(ENTRIES_SWAPPING), "of nothing").unwrap();
        let (ended, tl, pinned, starts) = deployed(made, unsettled, &reads_both, &brings);
        assert_eq!((&pinned, starts), (&brings, 1), "{ended:?} {tl:?}");
        assert!(
            matches!(&ended, Ended::Refused { why } if why.starts_with("entries.made-not-ready: ")),
            "{ended:?} {tl:?}"
        );
        assert_eq!(read("entries").as_deref(), Some("a newer"), "{tl:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #9486: a switch back to a build that does not read the public stream format the new one writes is said, and
    /// the check itself still passes.
    #[test]
    fn a_rollback_that_leaves_the_public_view_down_says_so_and_is_not_refused() {
        let build = |reads: &[u64], writes: &[u64]| Schemas {
            reads: BTreeSet::from(["h".to_owned()]),
            writes: BTreeSet::from(["h".to_owned()]),
            stream_reads: reads.iter().copied().collect(),
            stream_writes: writes.iter().copied().collect(),
            ..Schemas::default()
        };
        let (old, new) = (build(&[1, 2, 3], &[3]), build(&[1, 2, 3, 4], &[4]));
        assert_eq!(rollback_check(&old, &new, true), Ok(()));
        let say = public_view_after_rollback(&old, &new).expect("said");
        assert!(
            say.contains("down")
                && say.contains("[4]")
                && say.contains("until that world runs a build that reads it"),
            "{say}"
        );
        assert_eq!(public_view_after_rollback(&new, &old), None);
        assert_eq!(public_view_after_rollback(&old, &old), None);
        // A build from before it named them: said as unknown, and nothing when neither names any.
        let silent = build(&[], &[]);
        let say = public_view_after_rollback(&silent, &new).expect("said");
        assert!(say.contains("does not say"), "{say}");
        assert_eq!(public_view_after_rollback(&silent, &silent), None);
    }

    #[test]
    fn a4_a_rollback_to_a_build_that_cannot_read_the_new_schema_is_refused_by_name() {
        let (old, new) = (s(&["a"], &["a"]), s(&["a", "b"], &["b"]));
        let e = rollback_check(&old, &new, true).unwrap_err();
        assert!(e.starts_with("rollback.schema-unread"), "{e}");
        // Nothing written by the new build: nothing the old one must read.
        assert_eq!(rollback_check(&old, &new, false), Ok(()));
        assert_eq!(rollback_check(&new, &old, true), Ok(()));
    }

    /// #9726: a world goes back only to a build that reads the formats the new one keeps it in: its checkpoint's, its
    /// seed's, its log's and its cut's. A build that names none reads the first of each.
    #[test]
    fn a_rollback_to_a_build_that_cannot_read_what_the_new_one_keeps_is_refused_by_name() {
        let says = |kept: &str| schemas_said(&format!("reads s\nwrites s\n{kept}"));
        let line = |k: &str| format!("kept-reads {k}\nkept-writes {k}\n");
        let every = FIRST_KEPT.map(line).concat();
        let (silent, first) = (says(""), says(&every));
        assert_eq!(silent, first);
        let second = says(&(every + &line("checkpoint 2")));
        let e = rollback_check(&first, &second, true).unwrap_err();
        assert!(e.starts_with("rollback.kept-unread"), "{e}");
        assert!(e.contains("[\"checkpoint 2\"]"), "{e}");
        assert_eq!(rollback_check(&first, &second, false), Ok(()));
        assert_eq!(rollback_check(&second, &first, true), Ok(()));
    }

    /// #10197: a build that may keep a world in blocks is left for one from before them where this world was made before
    /// them, as its own header says, whatever it wrote since. One made since is refused by name, and so is one whose
    /// folder does not say.
    #[test]
    fn a_world_from_before_blocks_goes_back_and_one_made_since_is_refused_by_name() {
        let says = |kept: &str| schemas_said(&format!("reads s\nwrites s\n{kept}"));
        let line = |k: &str| format!("kept-reads {k}\nkept-writes {k}\n");
        let old = says(&FIRST_KEPT.map(line).concat());
        let new = says(
            "kept-writes carry 1\nkept-writes checkpoint 2\nkept-writes cut 1\nkept-writes log 1\nkept-writes turned 1\n\
             stream-writes 3 4\n",
        );
        let root = std::env::temp_dir().join(format!("in-blocks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let h = fixture_header();
        for (name, header) in [
            ("before", h.stored()),
            ("since", h.beginning(1).unwrap().stored()),
            ("unread", b"not a header"),
        ] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("header"), header).unwrap();
        }
        let back = |name: &str| {
            let state = root.join(name);
            rollback_check(&old, &as_kept(new.clone(), &old, &state), true)
        };
        assert_eq!(back("before"), Ok(()));
        // Nor does it give viewers a large ground in files of its own, a format the old build does not read.
        let streams = |name: &str| as_kept(new.clone(), &old, &root.join(name)).stream_writes;
        assert_eq!(streams("before"), BTreeSet::from([3]));
        assert_eq!(streams("since"), BTreeSet::from([3, 4]));
        for name in ["since", "unread", "gone"] {
            let e = back(name).unwrap_err();
            assert!(e.starts_with("rollback.kept-unread"), "{name}: {e}");
            assert!(e.contains("[\"checkpoint 2\""), "{name}: {e}");
        }
        // One from before, once its operator had it turned; and one whose word of that does not read.
        use crate::tiles::{Form, STEP, State, Step};
        let before = root.join("before");
        let (into, back_again) = (Form::Blocks, Form::OnePiece);
        for (into, state, may) in [
            (into, State::Asked, true),
            (into, State::Begun, true),
            (into, State::Refused, true),
            (into, State::Turning, false),
            (into, State::Turned, false),
            // Turned back: in blocks until its folder says that it is done.
            (back_again, State::Asked, false),
            (back_again, State::Begun, false),
            (back_again, State::Turning, false),
            (back_again, State::Refused, false),
            (back_again, State::Turned, true),
        ] {
            Step::asked(into, "w", "b")
                .now(state, "")
                .write(&before)
                .unwrap();
            assert_eq!(back("before").is_ok(), may, "{}", state.name());
            let far = streams("before").contains(&4);
            assert_eq!(far, !may, "{}", state.name());
        }
        std::fs::write(before.join(STEP), "torn").unwrap();
        assert!(back("before").is_err());
        std::fs::remove_file(before.join(STEP)).unwrap();
        assert_eq!(back("before"), Ok(()));
        // The first builds with blocks take every world but one that was turned; one that knows a turned one takes it too.
        let first = "kept-reads checkpoint 1\nkept-reads checkpoint 2\nkept-reads carry 1\nkept-reads cut 1\nkept-reads log 1\n";
        let (first, next) = (says(first), says(&format!("{first}kept-reads turned 1\n")));
        let to = |old: &Schemas, name: &str| {
            rollback_check(old, &as_kept(new.clone(), old, &root.join(name)), true)
        };
        for name in ["before", "since"] {
            assert_eq!(to(&first, name), Ok(()), "{name}");
            assert_eq!(to(&next, name), Ok(()), "{name}");
        }
        let step = |into, state| {
            let step = Step::asked(into, "w", "b").now(state, "");
            step.write(&before).unwrap();
        };
        step(into, State::Turned);
        let e = to(&first, "before").unwrap_err();
        assert!(e.starts_with("rollback.kept-unread"), "{e}");
        assert!(e.contains("[\"turned 1\"]"), "{e}");
        assert_eq!(to(&next, "before"), Ok(()));
        step(back_again, State::Turned);
        assert_eq!(to(&first, "before"), Ok(()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a2_the_start_bound_is_the_worlds_own_else_120_s() {
        // What world-limits.mjs writes for Eden (world-limits.test.mjs checks the same text).
        let eden = "# Written by world-limits.mjs from world-limits.json (world eden); edit that file, not this one.\n\
                    [Service]\nMemoryMax=8G\nEnvironment=WORLD_START_WITHIN_S=600\n";
        assert_eq!(start_within(Some(eden)), Duration::from_secs(600));
        assert_eq!(start_within(None), START_WITHIN);
        // R17: a slow store's start, not the unit's 30 s.
        assert_eq!(START_WITHIN, Duration::from_secs(120));
        assert_eq!(
            start_within(Some("[Service]\nMemoryMax=8G\n")),
            START_WITHIN
        );
        // Out of range or not a number: the unit's bound, never an unbounded wait.
        for bad in ["0", "3601", "ten", ""] {
            let t = format!("[Service]\nEnvironment=WORLD_START_WITHIN_S={bad}\n");
            assert_eq!(start_within(Some(&t)), START_WITHIN, "{bad}");
        }
    }

    /// R17: `NRestarts` read after the deploy's restart is the start's count; one more is an exit. A count that drops
    /// (systemd reset it at the manual restart, after it was first read) becomes the start's, and an exit after it still
    /// shows. No reading at all is no answer.
    #[test]
    fn r17_an_exit_is_a_restart_count_above_the_lowest_seen() {
        let u = "worldd@w.service";
        let mut low = Some(5);
        assert_eq!(exits_since(&mut low, 5, u), None);
        let e = exits_since(&mut low, 6, u).expect("an exit");
        assert!(
            e.starts_with("canary.exited: worldd@w.service ended"),
            "{e}"
        );
        assert!(e.contains("(1 automatic restarts"), "{e}");
        // Reset after the first reading: 0 is the start's, 0 again is no exit, 1 is one.
        let mut low = Some(5);
        assert_eq!(exits_since(&mut low, 0, u), None);
        assert_eq!(low, Some(0));
        assert_eq!(exits_since(&mut low, 0, u), None);
        assert!(exits_since(&mut low, 1, u).is_some());
        // No reading at the restart: the first one is the start's.
        let mut low = None;
        assert_eq!(exits_since(&mut low, 3, u), None);
        assert!(exits_since(&mut low, 4, u).is_some());
    }

    /// R17: the canary's wait for a slow start ends at once when the world's process ends, with that fault, and
    /// otherwise reaches a world that serves late or fails at its bound.
    #[test]
    fn r17_the_start_wait_fails_at_once_on_an_exit_and_waits_out_a_slow_start() {
        let dir = std::env::temp_dir().join(format!("r17-wait-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("w.sock");
        let _ = std::fs::remove_file(&sock);
        // An exit 1 s in: the fault within about half a second of it, far under the 120 s bound.
        let t0 = Instant::now();
        let mut exited = || {
            (t0.elapsed() >= Duration::from_secs(1))
                .then(|| "canary.exited: worldd@w ended".to_owned())
        };
        let e = connect_or_exit(&sock, START_WITHIN, &mut exited).unwrap_err();
        assert!(e.starts_with("canary.exited"), "{e}");
        assert!(t0.elapsed() < Duration::from_secs(3), "{:?}", t0.elapsed());
        // No exit, a socket 1.5 s in: reached.
        let late = sock.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            std::os::unix::net::UnixListener::bind(&late).unwrap()
        });
        assert!(connect_or_exit(&sock, Duration::from_secs(5), &mut || None).is_ok());
        drop(t.join().unwrap());
        std::fs::remove_file(&sock).unwrap();
        // No exit, no socket: not serving at the bound.
        let e = connect_or_exit(&sock, Duration::from_millis(800), &mut || None).unwrap_err();
        assert!(
            e.starts_with("canary.not-serving: no socket within 800 ms"),
            "{e}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The fake build of the catch-up test: this test binary, run as that test's child.
    const CHILD: &str = "SOULS_REHEARSAL_CATCH_UP_CHILD";
    const NAME: &str = "deploy::tests::a_copy_that_answers_only_after_catching_up_passes_and_a_silent_one_is_refused";

    /// 0.134.0: a quiet world's copy caught its clock up for longer than a tick's wait before it answered the first
    /// fed intent; every later answer then counted for the tick after it and the last was never waited for, so a
    /// build that ended all 192 was refused `rehearsal.unanswered: 1 of 192`. The first answers have the start bound,
    /// the last tick waits for every answer, and a build that answers nothing is still refused.
    #[test]
    fn a_copy_that_answers_only_after_catching_up_passes_and_a_silent_one_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        if let Some(sock) = std::env::var_os(CHILD) {
            // The fake build: serves the socket, answers nothing for `delay` (catching up), then ends each intent.
            let delay = std::env::var("SOULS_REHEARSAL_DELAY_MS").unwrap();
            // `<ms>x`: the first ask came while the copy caught up, so it expired before it was taken (0.136's Eden).
            let (delay, mut expire) = match delay.strip_suffix('x') {
                Some(d) => (d.to_owned(), true),
                None => (delay, false),
            };
            // `<ms>s<slow ms>`: the last fed intent (sequence 3) takes `slow` to check (0.147.0's Eden: a god's edit).
            let (delay, slow) = match delay.split_once('s') {
                Some((d, slow)) => (d.to_owned(), slow.parse::<u64>().unwrap()),
                None => (delay, 0),
            };
            let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
            let (mut s, _) = listener.accept().unwrap();
            let Ok(ms) = delay.parse::<u64>() else {
                loop {
                    std::thread::park();
                }
            };
            std::thread::sleep(Duration::from_millis(ms));
            while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(30)) {
                let Value::Map(m) = decode(&frame).unwrap().value else {
                    panic!("a map")
                };
                let answer = match m.get(&wire::ASK) {
                    Some(n) if std::mem::take(&mut expire) => Value::Map(BTreeMap::from([
                        (wire::ASK, n.clone()),
                        (
                            wire::REFUSED,
                            Value::Text(Name::new("intent.expired").unwrap()),
                        ),
                    ])),
                    Some(n) => Value::Map(BTreeMap::from([
                        (1, Value::Uint(1)),
                        (wire::ASK, n.clone()),
                        (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                    ])),
                    None => {
                        if m[&5] == Value::Uint(3) {
                            std::thread::sleep(Duration::from_millis(slow));
                        }
                        Value::Map(BTreeMap::from([(
                            2,
                            Value::Map(BTreeMap::from([
                                (2, m[&5].clone()),
                                (3, Value::Uint(2)),
                                (4, Value::Text(Name::new("intent.expired").unwrap())),
                            ])),
                        )]))
                    }
                };
                assert!(send(&mut s, &encode(&answer).unwrap()));
            }
            std::process::exit(0);
        }
        let dir = std::env::temp_dir().join(format!("catch-up-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = dir.join("w");
        std::fs::create_dir_all(&state).unwrap();
        // The import's part, then three ticks that each answered one intent (its sequence is all the fake reads).
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        for seq in 1..=3 {
            let intent = Value::Map(BTreeMap::from([(5, Value::Uint(seq))]));
            let row = Value::Map(BTreeMap::from([(5, intent)]));
            let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
            log.append(encode(&part).unwrap()).unwrap();
        }
        log.wait_durable(4).unwrap();
        drop(log.close());
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        // A tick's wait is 4 × 200 ms; the copy answers 1.5 s in, well within its 5 s start bound.
        let c = Canary {
            window: Duration::from_secs(1),
            start_within: Duration::from_secs(5),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        };
        let rehearse_with = |state: &Path, delay: &str| {
            // The rehearsal clears the build's environment, so the script names what the fake reads.
            let build = dir.join(format!("build-{delay}"));
            std::fs::write(
                &build,
                format!(
                    "#!/bin/sh\nexport {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS={delay}\n\
                     exec {quoted} --exact {NAME} --nocapture\n"
                ),
            )
            .unwrap();
            std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
            let mut probe = Probe::Ask(0);
            rehearse(&build, state, &dir.join("r"), 3, &c, &mut probe)
        };
        let r = rehearse_with(&state, "1500").expect("every fed intent ended, late or not");
        assert_eq!((r.copied, r.fed, r.ended), (1, 3, 3));
        assert_eq!(r.refused.get("intent.expired"), Some(&3));
        let e = rehearse_with(&state, "never").unwrap_err();
        assert!(
            e.starts_with("rehearsal.unanswered: 3 of 3 recorded intents reached no named end: "),
            "a copy that never answers is still refused: {e}"
        );
        // 0.147.0's Eden: the window's last intent, a god's edit, took longer to check than a tick's wait (here 2 s
        // against 800 ms; live had taken 7 s against 8 s) and was refused `rehearsal.unanswered: 1 of 117`. The last
        // tick waits as long as the world keeps an act open, within the start bound.
        let r = rehearse_with(&state, "0s2000")
            .expect("the last fed intent ends within its act's time");
        assert_eq!((r.copied, r.fed, r.ended), (1, 3, 3));
        // One that never ends is still refused, at the start bound.
        let e = rehearse_with(&state, "0s60000").unwrap_err();
        assert!(
            e.starts_with("rehearsal.unanswered: 1 of 3 recorded intents reached no named end: "),
            "an intent that never ends is still refused: {e}"
        );
        assert!(
            e.contains("(sequence 3): the copy's last answer none"),
            "{e}"
        );
        // 0.136's Eden: a window of quiet records feeds no intent, so the probe was the copy's first ask and met its
        // catch-up with a tick's wait (`rehearsal.canary.unanswered`). The probe then has the start bound.
        let quiet = dir.join("q");
        std::fs::create_dir_all(&quiet).unwrap();
        let (mut log, _) = Log::open(FileStore::open(&log_path(&quiet)).unwrap(), 1).unwrap();
        for _ in 0..4 {
            log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
                .unwrap();
        }
        log.wait_durable(4).unwrap();
        drop(log.close());
        let r = rehearse_with(&quiet, "1500").expect("the probe is answered after the catch-up");
        assert_eq!((r.copied, r.fed, r.ended), (1, 0, 0));
        assert!(
            rehearse_with(&quiet, "never").is_err(),
            "a quiet copy that never answers is still refused"
        );
        // 0.136 on 02d99b61: the probe sent during the catch-up expired before the copy took it
        // (`rehearsal.canary.refused: intent.expired`). It is sent again, and the copy caught up answers it.
        let r =
            rehearse_with(&quiet, "1500x").expect("a probe expired in the catch-up is sent again");
        assert_eq!((r.copied, r.fed, r.ended), (1, 0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Soul actor `{1: 1, 2: [scope, n]}`, an intent of it fed with sequence `seq`, and an answer frame naming
    /// `actor` (or none) for `seq`: a receipt, or refused `r`.
    fn soul_actor(n: u64) -> Value {
        Value::Map(BTreeMap::from([
            (1, Value::Uint(1)),
            (
                2,
                Value::Array(vec![Value::Bytes(vec![0x05; 16]), Value::Uint(n)]),
            ),
        ]))
    }

    fn fed_of(actor: Option<Value>, seq: u64) -> Fed {
        Fed {
            bytes: Vec::new(),
            actor,
            sequence: Some(seq),
            what: format!("intent {seq}"),
            recorded: "receipt".to_owned(),
        }
    }

    fn answer_frame(actor: Option<Value>, seq: u64, refused: Option<&str>) -> Vec<u8> {
        let mut a = BTreeMap::from([(2, Value::Uint(seq))]);
        if let Some(actor) = actor {
            a.insert(1, actor);
        }
        match refused {
            None => a.insert(3, Value::Uint(1)),
            Some(r) => {
                a.insert(3, Value::Uint(2));
                a.insert(4, Value::Text(Name::new(r).unwrap()))
            }
        };
        encode(&Value::Map(BTreeMap::from([(2, Value::Map(a))]))).unwrap()
    }

    /// #7898: an answer that names its actor ends only that actor's open intent. A second end of Soul A's intent, or
    /// an end for a Soul never fed, leaves Soul B's open intent of the same sequence open; an answer naming no actor
    /// (the test fakes') still ends the oldest open one of its sequence.
    #[test]
    fn a_duplicate_end_from_one_soul_does_not_end_anothers_intent() {
        let (a, b, c) = (soul_actor(1), soul_actor(2), soul_actor(3));
        let mut heard = Heard::default();
        heard.sent(&fed_of(Some(a.clone()), 7));
        heard.sent(&fed_of(Some(b.clone()), 7));
        assert_eq!(
            heard.answer(&answer_frame(Some(a.clone()), 7, None)),
            Some(End::Receipt)
        );
        assert_eq!(heard.answer(&answer_frame(Some(a), 7, Some("left"))), None);
        assert_eq!(heard.answer(&answer_frame(Some(c), 7, None)), None);
        assert_eq!(heard.ended(), 1, "Soul B's intent is still open");
        assert!(!heard.all_ended());
        assert_eq!(
            heard.answer(&answer_frame(Some(b), 7, Some("left"))),
            Some(End::Refused("left".to_owned()))
        );
        assert!(heard.all_ended());
        // The fakes' answers name no actor: the oldest open intent of the sequence.
        let mut heard = Heard::default();
        heard.sent(&fed_of(Some(soul_actor(1)), 3));
        assert_eq!(
            heard.answer(&answer_frame(None, 3, None)),
            Some(End::Receipt)
        );
        assert!(heard.all_ended());
    }

    /// #7898: a build that answers nothing names the first ten intents it never ended, then how many more.
    #[test]
    fn the_unanswered_list_names_ten_then_counts_the_rest() {
        let fed: Vec<Vec<Fed>> = (1..=13).map(|n| vec![fed_of(None, n)]).collect();
        let mut heard = Heard::default();
        fed.iter().flatten().for_each(|f| heard.sent(f));
        let line = heard.unanswered(&fed, Instant::now());
        assert_eq!(
            line.matches("the copy's last answer none").count(),
            10,
            "{line}"
        );
        assert!(line.starts_with("intent 1: "), "{line}");
        assert!(
            line.contains("intent 10: ") && !line.contains("intent 11"),
            "{line}"
        );
        assert!(line.ends_with("; and 3 more"), "{line}");
        // Ten or fewer: every one, and no count.
        let few = &fed[..10];
        let mut heard = Heard::default();
        few.iter().flatten().for_each(|f| heard.sent(f));
        assert!(!heard.unanswered(few, Instant::now()).contains("more"));
    }

    /// The fake build of the two rows below: this test binary, run as their child.
    const SITS: &str = "SOULS_REHEARSAL_SITS_CHILD";

    /// The fake build, when this is it: a wave ends at once; a sit is accepted at once with `left` to go and gets its
    /// receipt after `walk`, or no end when there is none.
    fn sits(walk: Option<Duration>, left: Duration) {
        let Some(sock) = std::env::var_os(SITS) else {
            return;
        };
        let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
        let (mut s, _) = listener.accept().unwrap();
        let mut sitting = None::<(u64, Instant)>;
        let answer = |s: &mut UnixStream, seq: u64, more: &[(u64, Value)]| {
            let mut a = BTreeMap::from([(1, soul_actor(4)), (2, Value::Uint(seq))]);
            a.extend(more.iter().cloned());
            let f = Value::Map(BTreeMap::from([(2, Value::Map(a))]));
            assert!(send(s, &encode(&f).unwrap()));
        };
        let receipt = [(3, Value::Uint(1))];
        loop {
            let frame = match read_or_closed(&mut s, Duration::from_millis(20)) {
                Ok(f) => Some(f),
                Err(true) => None,
                Err(false) => std::process::exit(0),
            };
            if let Some((seq, at)) = sitting
                && Instant::now() >= at
            {
                sitting = None;
                answer(&mut s, seq, &receipt);
            }
            let Some(frame) = frame else { continue };
            let Value::Map(m) = decode(&frame).unwrap().value else {
                panic!("a map")
            };
            if let Some(n) = m.get(&wire::ASK) {
                let a = Value::Map(BTreeMap::from([
                    (1, Value::Uint(1)),
                    (wire::ASK, n.clone()),
                    (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                ]));
                assert!(send(&mut s, &encode(&a).unwrap()));
                continue;
            }
            let (Some(Value::Text(verb)), Some(Value::Uint(seq))) = (m.get(&2), m.get(&5)) else {
                panic!("an intent")
            };
            if verb.as_str() != "sit" {
                answer(&mut s, *seq, &receipt);
                continue;
            }
            let id = Value::Array(vec![Value::Bytes(vec![0x9e; 16]), Value::Uint(9)]);
            let left = Value::Uint(u64::try_from(left.as_micros()).unwrap());
            answer(&mut s, *seq, &[(3, Value::Uint(3)), (4, id), (LEFT, left)]);
            sitting = walk.map(|walk| (*seq, Instant::now() + walk));
        }
    }

    /// A world that recorded `verbs`, each answered in a tick of its own, rehearsed with test `name` as its build, and
    /// how long that took. A tick's wait is 0.8 s, the last one's 10.8 s, the start bound 20 s.
    fn rehearse_a_sit(name: &str, verbs: &[&str]) -> (Result<Rehearsal, String>, Duration) {
        use std::os::unix::fs::PermissionsExt;
        let dir = format!("sits-{}-{}", verbs.concat(), std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = std::fs::remove_dir_all(&dir);
        let state = dir.join("w");
        std::fs::create_dir_all(&state).unwrap();
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        for (seq, verb) in (1..).zip(verbs) {
            let intent = Value::Map(BTreeMap::from([
                (1, soul_actor(4)),
                (2, Value::Text(Name::new(verb).unwrap())),
                (5, Value::Uint(seq)),
            ]));
            let frame = answer_frame(Some(soul_actor(4)), seq, None);
            let row = Value::Map(BTreeMap::from([(4, Value::Bytes(frame)), (5, intent)]));
            let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
            log.append(encode(&part).unwrap()).unwrap();
        }
        log.wait_durable(verbs.len() as u64 + 1).unwrap();
        drop(log.close());
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        let build = dir.join("build");
        let run = format!("exec {quoted} --exact deploy::tests::{name} --nocapture");
        let script = format!("#!/bin/sh\nexport {SITS}=\"$5\"\n{run}\n");
        std::fs::write(&build, script).unwrap();
        std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
        let c = Canary {
            window: Duration::from_secs(1),
            start_within: Duration::from_secs(20),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        };
        let from = Instant::now();
        let scratch = dir.join("r");
        let probe = &mut Probe::Ask(0);
        let r = rehearse(&build, &state, &scratch, verbs.len(), &c, probe);
        let took = from.elapsed();
        let _ = std::fs::remove_dir_all(&dir);
        (r, took)
    }

    /// A copy of Eden: a sit was accepted and had not ended when the last wait was over, and the build was refused
    /// `rehearsal.unanswered: 1 of 6`. An accepted act has as long as the copy said, the last one fed or not.
    #[test]
    fn a_sit_after_a_long_walk_ends_in_the_time_the_copy_gave_it() {
        const NAME: &str = "a_sit_after_a_long_walk_ends_in_the_time_the_copy_gave_it";
        sits(Some(Duration::from_secs(13)), Duration::from_secs(14));
        std::thread::scope(|s| {
            for verbs in [&["wave", "sit"][..], &["wave", "sit", "wave"]] {
                s.spawn(move || {
                    let (r, took) = rehearse_a_sit(NAME, verbs);
                    let r = r.expect("the walk was waited for");
                    let all = verbs.len();
                    assert_eq!((r.fed, r.ended, r.receipts), (all, all, all), "{r:?}");
                    assert!(took >= Duration::from_secs(13), "{verbs:?}: {took:?}");
                });
            }
        });
    }

    /// One accepted with 13 s to go that never ends is refused as before, once its time and a tick's wait are over,
    /// before the start bound.
    #[test]
    fn an_accepted_act_without_an_end_is_refused_once_its_time_is_over() {
        const NAME: &str = "an_accepted_act_without_an_end_is_refused_once_its_time_is_over";
        sits(None, Duration::from_secs(13));
        let (r, took) = rehearse_a_sit(NAME, &["wave", "sit", "wave", "wave"]);
        let e = r.unwrap_err();
        assert_eq!(
            e,
            "rehearsal.unanswered: 1 of 4 recorded intents reached no named end: soul 05:4 sit - (sequence 2): the \
             copy's last answer accepted, the world's receipt"
        );
        assert!(took >= Duration::from_secs(13), "{took:?}");
        assert!(took < Duration::from_secs(20), "{took:?}");
    }

    /// #11995: a Soul's last act in the window was asked for ten minutes, longer than any rehearsal waits, and every build
    /// was refused for it. Accepted, with its time past the longest wait, it is named as still going and the build
    /// passes. The wait is as long as it was, so one that ends sooner than it said still counts as ended.
    #[test]
    fn an_act_that_lasts_longer_than_a_rehearsal_is_still_going() {
        const NAME: &str = "an_act_that_lasts_longer_than_a_rehearsal_is_still_going";
        sits(None, Duration::from_secs(600));
        let (r, took) = rehearse_a_sit(NAME, &["wave", "sit", "wave", "sit"]);
        let r = r.expect("both sits are still going");
        assert_eq!((r.fed, r.ended, r.receipts), (4, 2, 2), "{r:?}");
        assert_eq!(r.going.len(), 2, "{r:?}");
        let said = r.still_going();
        assert!(
            said.starts_with(", 2 still going: soul 05:4 sit - (sequence 2) with 5"),
            "{said}"
        );
        assert!(took < Duration::from_secs(30), "{took:?}");
    }

    /// The last wait goes on for an accepted act that says how long it has, and never past the start bound, however
    /// often it is accepted again. One never answered, or accepted with no time said, ends it where it always did.
    #[test]
    fn an_act_never_accepted_gets_no_more_time() {
        let s = Duration::from_secs;
        let accepted = |seq: u64, left: Option<u64>| {
            let mut a = BTreeMap::from([
                (1, soul_actor(1)),
                (2, Value::Uint(seq)),
                (3, Value::Uint(3)),
            ]);
            a.extend(left.map(|left| (LEFT, Value::Uint(left * 1_000_000))));
            encode(&Value::Map(BTreeMap::from([(2, Value::Map(a))]))).unwrap()
        };
        let mut heard = Heard::default();
        let now = Instant::now();
        let waits = |heard: &Heard| heard.last_wait(now + s(18), s(8), now + s(120)) - now;
        heard.sent(&fed_of(Some(soul_actor(1)), 1));
        assert_eq!(waits(&heard), s(18), "never answered");
        assert_eq!(heard.answer(&accepted(1, None)), None);
        assert_eq!(waits(&heard), s(18), "no time said");
        assert_eq!(heard.answer(&accepted(1, Some(60))), None);
        let long = waits(&heard);
        assert!((s(68)..s(100)).contains(&long), "its own 60 s: {long:?}");
        for _ in 0..3 {
            assert_eq!(heard.answer(&accepted(1, Some(500))), None);
            assert_eq!(waits(&heard), s(120), "the start bound");
        }
        assert!(!heard.all_ended(), "accepted is no end");
        let one = [vec![fed_of(Some(soul_actor(1)), 1)]];
        let going = |most: u64| heard.still_going(&one, now + s(most)).len();
        assert_eq!(going(120), 1, "it lasts past the longest wait");
        assert_eq!(going(600), 0, "it had the time to end");
        heard.sent(&fed_of(Some(soul_actor(1)), 2));
        assert_eq!(waits(&heard), s(18), "one beside it was never answered");
        let two = vec![vec![
            fed_of(Some(soul_actor(1)), 1),
            fed_of(Some(soul_actor(1)), 2),
        ]];
        let line = heard.unanswered(&two, now + s(120));
        assert_eq!(line.matches("the copy's last answer none").count(), 1);
        assert!(
            !line.contains("accepted"),
            "the long one is no fault: {line}"
        );
        assert_eq!(heard.answer(&accepted(2, Some(1))), None);
        assert_eq!(waits(&heard), s(18), "a short one has the wait it had");
    }

    /// The fake build of the pacing test: this test binary, run as that test's child.
    const PACED: &str = "SOULS_REHEARSAL_PACED_CHILD";
    const PACED_NAME: &str =
        "deploy::tests::a_tick_is_fed_once_its_own_intents_ended_and_an_unanswered_one_is_named";

    /// #7893, 0.177's Eden: one Soul's window was a long act, a light, a second long act and a put-out, each answered
    /// in its own tick. The first long act ended `left` only when the light came, late for its own tick's wait, and
    /// that late end let the next tick be fed before the light had ended: the second long act cut the light short, the
    /// put-out was refused on the unlit fire without touching the long act, and the long act never ended
    /// (`rehearsal.unanswered: 1 of 5`, naming nothing). A tick is fed on once its own intents have ended or its wait
    /// has passed; and an intent that still reaches no end is named, with the copy's last answer and the world's.
    #[test]
    fn a_tick_is_fed_once_its_own_intents_ended_and_an_unanswered_one_is_named() {
        use std::os::unix::fs::PermissionsExt;
        let soul = || {
            Value::Map(BTreeMap::from([
                (1, Value::Uint(1)),
                (
                    2,
                    Value::Array(vec![Value::Bytes(vec![0x05; 16]), Value::Uint(4)]),
                ),
            ]))
        };
        let thing = || Value::Array(vec![Value::Bytes(vec![0x9e; 16]), Value::Uint(1571)]);
        if let Some(sock) = std::env::var_os(PACED) {
            // The fake build, as a world's forms run one body's acts: a walk ends at once, a new act ends the one
            // running `left`, a light lights its fire 300 ms in, and a put-out of an unlit fire is refused before
            // anything else changes.
            let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
            let (mut s, _) = listener.accept().unwrap();
            let (mut running, mut lighting, mut lit) = (None::<u64>, None::<(u64, Instant)>, false);
            let answer = |s: &mut UnixStream, seq: u64, end: Result<(), &str>| {
                let mut a = BTreeMap::from([(1, soul()), (2, Value::Uint(seq))]);
                match end {
                    Ok(()) => a.insert(3, Value::Uint(1)),
                    Err(r) => {
                        a.insert(3, Value::Uint(2));
                        a.insert(4, Value::Text(Name::new(r).unwrap()))
                    }
                };
                let f = Value::Map(BTreeMap::from([(2, Value::Map(a))]));
                assert!(send(s, &encode(&f).unwrap()));
            };
            loop {
                let frame = match read_or_closed(&mut s, Duration::from_millis(20)) {
                    Ok(f) => Some(f),
                    Err(true) => None,
                    Err(false) => std::process::exit(0),
                };
                if let Some((seq, at)) = lighting
                    && Instant::now() >= at
                {
                    lit = true;
                    lighting = None;
                    answer(&mut s, seq, Ok(()));
                }
                let Some(frame) = frame else { continue };
                let Value::Map(m) = decode(&frame).unwrap().value else {
                    panic!("a map")
                };
                if let Some(n) = m.get(&wire::ASK) {
                    let a = Value::Map(BTreeMap::from([
                        (1, Value::Uint(1)),
                        (wire::ASK, n.clone()),
                        (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                    ]));
                    assert!(send(&mut s, &encode(&a).unwrap()));
                    continue;
                }
                let (Some(Value::Text(verb)), Some(Value::Uint(seq))) = (m.get(&2), m.get(&5))
                else {
                    panic!("an intent")
                };
                if verb.as_str() == "put_out" && !lit {
                    answer(&mut s, *seq, Err("field_differs"));
                    continue;
                }
                for left in [running.take(), lighting.take().map(|l| l.0)]
                    .into_iter()
                    .flatten()
                {
                    answer(&mut s, left, Err("left"));
                }
                match verb.as_str() {
                    "walk" => answer(&mut s, *seq, Ok(())),
                    "light" => lighting = Some((*seq, Instant::now() + Duration::from_millis(300))),
                    "put_out" => answer(&mut s, *seq, Ok(())),
                    _ => running = Some(*seq),
                }
            }
        }
        let dir = std::env::temp_dir().join(format!("paced-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = dir.join("w");
        std::fs::create_dir_all(&state).unwrap();
        // The import's part, then the window: each intent answered in a tick of its own, as the world ended them.
        let window = |state: &Path, verbs: &[(&str, &str)]| {
            let (mut log, _) = Log::open(FileStore::open(&log_path(state)).unwrap(), 1).unwrap();
            log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
                .unwrap();
            for (seq, (verb, ended)) in (1..).zip(verbs) {
                let intent = Value::Map(BTreeMap::from([
                    (1, soul()),
                    (2, Value::Text(Name::new(verb).unwrap())),
                    (3, thing()),
                    (5, Value::Uint(seq)),
                ]));
                let mut a = BTreeMap::from([(1, soul()), (2, Value::Uint(seq))]);
                match *ended {
                    "receipt" => a.insert(3, Value::Uint(1)),
                    r => {
                        a.insert(3, Value::Uint(2));
                        a.insert(4, Value::Text(Name::new(r).unwrap()))
                    }
                };
                let frame = encode(&Value::Map(BTreeMap::from([(2, Value::Map(a))]))).unwrap();
                let row = Value::Map(BTreeMap::from([(4, Value::Bytes(frame)), (5, intent)]));
                let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
                log.append(encode(&part).unwrap()).unwrap();
            }
            log.wait_durable(verbs.len() as u64 + 1).unwrap();
            drop(log.close());
        };
        window(
            &state,
            &[
                ("walk", "receipt"),
                ("dance", "left"),
                ("light", "receipt"),
                ("push_ups", "left"),
                ("put_out", "receipt"),
            ],
        );
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        let build = dir.join("build");
        std::fs::write(
            &build,
            format!(
                "#!/bin/sh\nexport {PACED}=\"$5\"\nexec {quoted} --exact {PACED_NAME} --nocapture\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
        // A tick's wait is 4 × 200 ms: longer than the light's 300 ms, shorter than a long act, which only a later
        // intent ends.
        let c = Canary {
            window: Duration::from_secs(1),
            start_within: Duration::from_secs(5),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        };
        let r = rehearse(&build, &state, &dir.join("r"), 5, &c, &mut Probe::Ask(0))
            .expect("fed in the world's order, every intent ends as it did");
        assert_eq!(
            (r.copied, r.fed, r.ended, r.receipts),
            (1, 5, 5, 3),
            "{r:?}"
        );
        assert_eq!(r.refused.get("left"), Some(&2), "{r:?}");
        // A put-out with no light before it: the long act it would have ended never ends, and is named.
        let state = dir.join("w2");
        std::fs::create_dir_all(&state).unwrap();
        window(&state, &[("push_ups", "left"), ("put_out", "receipt")]);
        let e = rehearse(&build, &state, &dir.join("r2"), 2, &c, &mut Probe::Ask(0)).unwrap_err();
        assert_eq!(
            e,
            "rehearsal.unanswered: 1 of 2 recorded intents reached no named end: soul 05:4 push_ups on 9e:1571 \
             (sequence 1): the copy's last answer none, the world's refused left"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `deploy --rehearse-only`: the rehearsal alone passes or fails as a deploy's would, and moves no pin, restarts
    /// nothing and writes nothing outside `rehearsals/`: the world's folder, its build and the store stay as they were.
    #[test]
    fn a_rehearsal_alone_moves_no_pin_and_writes_only_its_scratch() {
        use directoryd::directory::store::Memory;
        use std::os::unix::fs::PermissionsExt;
        fn files(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.is_file() {
                    // Not the scratch copy's socket.
                    out.insert(p.clone(), std::fs::read(&p).unwrap());
                }
            }
        }
        // Short: the scratch socket, `<root>/rehearsals/<16 hex>/gateway.sock`, must fit 104 bytes on macOS.
        let root = std::env::temp_dir().join(format!("ro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let world = World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        std::fs::create_dir_all(&state).unwrap();
        // The import's part, then two ticks that each answered one intent.
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        for seq in 1..=2 {
            let intent = Value::Map(BTreeMap::from([(5, Value::Uint(seq))]));
            let row = Value::Map(BTreeMap::from([(5, intent)]));
            let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
            log.append(encode(&part).unwrap()).unwrap();
        }
        log.wait_durable(3).unwrap();
        drop(log.close());
        let (old, new) = (crate::build_hash(b"old"), crate::build_hash(b"new"));
        let store = Memory::default();
        set_pin(&store, &world, &old).unwrap();
        // The new build staged by hash: the catch-up test's fake, answering at once.
        let build = build_path(&root, &new);
        std::fs::create_dir_all(build.parent().unwrap()).unwrap();
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        std::fs::write(
            &build,
            format!(
                "#!/bin/sh\ncat \"$3/entries/a.json\" > '{}'\n\
                 export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\n\
                 exec {quoted} --exact {NAME} --nocapture\n",
                root.join("rehearsals/read").display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
        // The world's entries and the release's staged ones: the rehearsal runs on the release's.
        for (d, text) in [("entries", "old"), (ENTRIES_NEXT, "new")] {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join("a.json"), text).unwrap();
        }
        let mut before = BTreeMap::new();
        files(&root, &mut before);
        let d = Deploy {
            store: &store,
            root: &root,
            world,
            canary: Canary {
                window: Duration::from_secs(1),
                start_within: Duration::from_secs(5),
                answer_within: Duration::from_millis(200),
                every: Duration::from_millis(100),
            },
            window: 2,
            leave_asleep: false,
        };
        let r = d
            .rehearse(&new, &mut Probe::Ask(0))
            .expect("the rehearsal passes");
        assert_eq!((r.copied, r.fed, r.ended), (1, 2, 2));
        assert!(r.served_kept, "{r:?}");
        assert!(r.scratch.starts_with(root.join("rehearsals")), "{r:?}");
        assert_eq!(
            std::fs::read_to_string(root.join("rehearsals/read")).unwrap(),
            "new",
            "rehearsed on the release's entries"
        );
        assert!(!r.scratch.exists(), "a passed rehearsal's copy is removed");
        let mut after = BTreeMap::new();
        files(&root, &mut after);
        after.retain(|p, _| !p.starts_with(root.join("rehearsals")));
        assert_eq!(after, before, "nothing outside rehearsals/ was written");
        assert_eq!(
            pin(&store, &root, &world).unwrap().0,
            old,
            "the pin never moved"
        );
        // A world its disk has no room to copy (8 TiB, a hole here) is refused by name, before anything is copied.
        let big = std::fs::File::create(state.join("library")).unwrap();
        big.set_len(8 << 40).unwrap();
        let why = d.rehearse(&new, &mut Probe::Ask(0)).unwrap_err();
        assert!(why.starts_with("rehearsal.no-room: "), "{why}");
        assert_eq!(std::fs::read_dir(&r.scratch).unwrap().count(), 0, "{why}");
        std::fs::remove_file(state.join("library")).unwrap();
        // A refused build's copy stays.
        std::fs::write(
            &build,
            "#!/bin/sh\nprintf 'a\\nb\\n\\nc\\nd\\n' >&2\nexit 1\n",
        )
        .unwrap();
        let why = d.rehearse(&new, &mut Probe::Ask(0)).unwrap_err();
        assert!(why.starts_with("rehearsal.no-start"), "{why}");
        assert!(why.ends_with(" (the copy said: b / c / d)"), "{why}");
        assert!(r.scratch.join("entries/a.json").exists(), "{why}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #10197: a world turned to blocks is not deployed onto a build that does not know one, as no rollback takes it there:
    /// nothing is copied, pinned or restarted. Any other world, and any build that knows a turned one, goes on to the
    /// rehearsal (which ends at once here: these worlds have no log).
    #[test]
    fn i10197_a_turned_world_is_not_deployed_onto_a_build_that_does_not_know_one() {
        use crate::tiles::{Form, STEP, State, Step};
        use directoryd::directory::store::Memory;
        struct Never;
        impl Unit for Never {
            fn restart(&mut self) -> Result<(), String> {
                panic!("nothing is restarted here")
            }
        }
        let root = std::env::temp_dir().join(format!("kt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let world = World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        std::fs::create_dir_all(&state).unwrap();
        let says = |name: &[u8], kept: &str| {
            let text = format!("printf 'reads s\\nwrites s\\n{kept}'");
            scripted(&root, name, &text)
        };
        let blocks = "kept-reads checkpoint 1\\nkept-reads checkpoint 2\\n";
        let before = says(b"before", "");
        let first = says(b"first", blocks);
        let knows = says(b"knows", &format!("{blocks}kept-reads turned 1\\n"));
        let store = Memory::default();
        let own = crate::build_hash(b"own");
        set_pin(&store, &world, &own).unwrap();
        let short = Duration::from_millis(100);
        let deploy = Deploy {
            store: &store,
            root: &root,
            world,
            canary: Canary {
                window: short,
                start_within: short,
                answer_within: short,
                every: short,
            },
            window: 2,
            leave_asleep: false,
        };
        let refused = |new: &[u8]| {
            let alone = deploy.rehearse(new, &mut Probe::Ask(0)).unwrap_err();
            let (ended, tl, _) = deploy.run(new, &mut Never, &mut Probe::Ask(0));
            let Ended::NotDeployed { why } = ended else {
                panic!("{ended:?}: {tl:?}")
            };
            assert_eq!(pin(&store, &root, &world).unwrap().0, own, "{why}");
            let named = |why: &str| why.starts_with("deploy.kept-unread: ");
            assert_eq!(named(&alone), named(&why), "{alone}; {why}");
            assert!(named(&why) || why.starts_with("rehearsal."), "{why}");
            named(&why)
        };
        let h = fixture_header();
        let header = |bytes: Vec<u8>| std::fs::write(state.join("header"), bytes).unwrap();
        let step = |into, now| {
            let step = Step::asked(into, "w", "b").now(now, "");
            step.write(&state).unwrap();
        };
        header(h.stored().to_vec());
        for build in [&before, &first, &knows] {
            assert!(!refused(build), "never turned");
        }
        for (into, now, turned) in [
            (Form::Blocks, State::Refused, false),
            (Form::Blocks, State::Turning, true),
            (Form::Blocks, State::Turned, true),
            (Form::OnePiece, State::Refused, true),
            (Form::OnePiece, State::Turned, false),
        ] {
            step(into, now);
            assert_eq!(refused(&before), turned, "{} {}", into.name(), now.name());
            assert_eq!(refused(&first), turned, "{} {}", into.name(), now.name());
            assert!(!refused(&knows), "{} {}", into.name(), now.name());
        }
        std::fs::write(state.join(STEP), "torn").unwrap();
        assert!(refused(&first) && !refused(&knows));
        // One made in blocks is known by its header.
        step(Form::Blocks, State::Turned);
        header(h.beginning(1).unwrap().stored().to_vec());
        assert!(!refused(&first));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #10197: `deploy tiles` judges the world by its own start: a service manager restarts it while the process that
    /// leaves still answers, and that one's answers count for nothing, nor does the time until the new one has the ask.
    #[test]
    fn i10197_deploy_tiles_waits_for_the_start_that_has_the_ask() {
        use crate::tiles::{Form, State, Step};
        use directoryd::directory::store::Memory;
        /// Answers every ask on every connection, from before the restart on.
        fn leaving(sock: &Path) {
            let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
            std::thread::spawn(move || {
                for mut s in listener.incoming().flatten() {
                    std::thread::spawn(move || {
                        while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(30)) {
                            let Value::Map(m) = decode(&frame).unwrap().value else {
                                panic!("a map")
                            };
                            let answer = Value::Map(BTreeMap::from([
                                (1, Value::Uint(1)),
                                (wire::ASK, m[&wire::ASK].clone()),
                                (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                            ]));
                            if !send(&mut s, &encode(&answer).unwrap()) {
                                break;
                            }
                        }
                    });
                }
            });
        }
        /// Says that it restarted at once; the start takes up the ask a second later, and has done it a while after.
        struct Later(PathBuf);
        impl Unit for Later {
            fn restart(&mut self) -> Result<(), String> {
                let state = self.0.clone();
                std::thread::spawn(move || {
                    for (after, now) in [(1000, State::Begun), (300, State::Turned)] {
                        std::thread::sleep(Duration::from_millis(after));
                        let step = Step::read(&state).unwrap().unwrap();
                        step.now(now, "by the start").write(&state).unwrap();
                    }
                });
                Ok(())
            }
        }
        // Short: the world's socket has the world's whole name, and must fit 104 bytes on macOS.
        let dir = Path::new("/tmp").join(format!("tu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("w");
        std::fs::create_dir_all(dir.join("run")).unwrap();
        let world = World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        std::fs::create_dir_all(state.join("entries")).unwrap();
        std::fs::write(state.join("header"), fixture_header().stored()).unwrap();
        std::fs::write(state.join("world.json"), "{\"name\":\"a world\"}").unwrap();
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        log.wait_durable(1).unwrap();
        drop(log.close());
        // The build: on the scratch copy it says that it turned it, and answers as the catch-up test's fake.
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        let build = scripted(
            &root,
            b"turns",
            &format!(
                "[ \"$1\" != schemas ] || {{ echo '{}'; exit 0; }}\n\
                 sed 's/\"asked\"/\"turned\"/' \"$3/tiles.step\" > \"$3/said\" && mv \"$3/said\" \"$3/tiles.step\"\n\
                 export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\n\
                 exec {quoted} --exact {NAME} --nocapture",
                crate::tiles::SAYS
            ),
        );
        leaving(&served_socket(&root, &world));
        let store = Memory::default();
        let deploy = Deploy {
            store: &store,
            root: &root,
            world,
            canary: Canary {
                window: Duration::from_millis(300),
                start_within: Duration::from_secs(20),
                answer_within: Duration::from_secs(1),
                every: Duration::from_millis(100),
            },
            window: 2,
            leave_asleep: false,
        };
        let mut served = None;
        let done = deploy.turn(
            Form::Blocks,
            &build,
            1 << 30,
            &mut Later(state.clone()),
            &mut Probe::Ask(0),
            &mut |line| {
                println!("{line}");
                if line.starts_with("serving again after ") {
                    served = Some(Step::read(&state).unwrap().unwrap().state);
                }
            },
        );
        println!("{done:?}");
        let served = served.expect("it says when the world serves again");
        assert_ne!(served, State::Asked, "by the process that leaves");
        assert!(done.unwrap().starts_with("Turned. "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #9726: a copy on the world's own disk leaves [`ROOM_LEFT`] free there. On another one, as `worldd entries take`'s
    /// temporary folder may be, the copy alone has to fit: on a small disk in memory that room is never there.
    #[test]
    fn i9726_a_copy_on_another_disk_than_the_worlds_only_has_to_fit() {
        use std::os::unix::fs::MetadataExt as _;
        let own = format!("room-{}", std::process::id());
        let root = std::env::temp_dir().join(&own);
        let _ = std::fs::remove_dir_all(&root);
        let (state, here) = (root.join("w"), root.join("copy"));
        std::fs::create_dir_all(&state).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        // A world (one hole) for which the disk under `scratch` has room, with half of `ROOM_LEFT` beside it at most.
        let room = |scratch: &Path| {
            let s = rustix::fs::statvfs(scratch).unwrap();
            let free = s.f_bavail * s.f_frsize;
            let hole = std::fs::File::create(state.join("library")).unwrap();
            hole.set_len(free - (free / 2).min(ROOM_LEFT / 2)).unwrap();
            room_for(&state, scratch, &state.join("entries"))
        };
        let why = room(&here).unwrap_err();
        let at = format!("to {} and {ROOM_LEFT} to leave free", here.display());
        assert!(why.starts_with("no-room: ") && why.contains(&at), "{why}");
        // Linux's disk in memory, where there is one.
        let disk = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        let memory = Path::new("/dev/shm");
        if disk(memory).is_some_and(|d| Some(d) != disk(&state)) {
            let there = memory.join(&own);
            std::fs::create_dir_all(&there).unwrap();
            let fits = room(&there);
            let _ = std::fs::remove_dir_all(&there);
            assert_eq!(fits, Ok(()));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #6586 A1: with `leave_asleep`, a sleeper gets the new pin and the release's entries and is not restarted
    /// (`MovedAsleep`), and a rollback of it pins it back and starts nothing. Without the flag a sleeper is restarted,
    /// and with it an awake world (one an alarm started after the swap too) is restarted as before.
    #[test]
    fn a_sleeper_is_moved_asleep_and_an_awake_world_restarted() {
        use directoryd::directory::store::Memory;
        use std::os::unix::fs::PermissionsExt;
        /// A unit that counts its restarts; each fails, so the deploy stops there (the watch is not this test's).
        struct Stand {
            asleep: bool,
            restarts: usize,
        }
        impl Unit for Stand {
            fn restart(&mut self) -> Result<(), String> {
                self.restarts += 1;
                Err("stand-in: restarted".into())
            }
            fn asleep(&mut self) -> bool {
                self.asleep
            }
        }
        let root = std::env::temp_dir().join(format!("sl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let world = World {
            lineage: [7; 16],
            zone: Id::new(Scope([8; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        std::fs::create_dir_all(&state).unwrap();
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        log.wait_durable(1).unwrap();
        drop(log.close());
        let (old, new) = (crate::build_hash(b"old"), crate::build_hash(b"new"));
        // The new build: the catch-up test's fake world (no intents to answer here); both name their schemas.
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        let schemas = "[ \"$1\" != schemas ] || { printf 'reads s\\nwrites s\\n'; exit 0; }";
        for (b, body) in [
            (&old, String::new()),
            (
                &new,
                format!(
                    "export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\nexec {quoted} --exact {NAME} --nocapture"
                ),
            ),
        ] {
            let path = build_path(&root, b);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, format!("#!/bin/sh\n{schemas}\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let store = Memory::default();
        let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).ok();
        // The world on the old build and its own entries, the release's staged.
        let reset = || {
            set_pin(&store, &world, &old).unwrap();
            for d in ["entries", ENTRIES_NEXT, ENTRIES_BEFORE] {
                let _ = std::fs::remove_dir_all(state.join(d));
            }
            for (d, text) in [("entries", "old"), (ENTRIES_NEXT, "new")] {
                std::fs::create_dir_all(state.join(d)).unwrap();
                std::fs::write(state.join(d).join("a.json"), text).unwrap();
            }
        };
        let deploy = |leave_asleep| Deploy {
            store: &store,
            root: &root,
            world,
            canary: Canary {
                window: Duration::from_secs(1),
                start_within: Duration::from_secs(5),
                answer_within: Duration::from_millis(200),
                every: Duration::from_millis(100),
            },
            window: 2,
            leave_asleep,
        };
        let pinned = || pin(&store, &root, &world).unwrap().0;

        // Asleep, with the flag: pinned, the entries swapped, nothing started.
        reset();
        let mut unit = Stand {
            asleep: true,
            restarts: 0,
        };
        let (ended, tl, r) = deploy(true).run(&new, &mut unit, &mut Probe::Ask(0));
        assert_eq!(ended, Ended::MovedAsleep, "{tl:?}");
        assert!(r.is_some(), "rehearsed as any world");
        assert_eq!(unit.restarts, 0);
        assert_eq!(pinned(), new);
        assert_eq!(
            (read("entries"), read(ENTRIES_BEFORE)),
            (Some("new".into()), Some("old".into()))
        );
        assert!(
            kept_served(&state, &to_hex(&old)) && !kept_served(&state, &to_hex(&new)),
            "the set kept is recorded as the one the old build served (#9512)"
        );
        assert!(
            tl.0.iter().any(|(_, s)| s.starts_with("moved asleep")),
            "{tl:?}"
        );
        // Its rollback: pinned back, still nothing started.
        let mut notes = Vec::new();
        deploy(true)
            .roll_back(&old, &new, false, &mut unit, &mut Probe::Ask(0), &mut |s| {
                notes.push(s)
            })
            .unwrap();
        assert_eq!((pinned(), unit.restarts), (old.clone(), 0), "{notes:?}");

        // Asleep, without the flag (the release's canary): restarted as today.
        reset();
        // What the release's stage listed as held (#7412) goes with the release's entries (#9512).
        std::fs::write(state.join(ENTRIES_HELD), "{\"held\":[],\"pinned\":1}\n").unwrap();
        let (ended, tl, _) = deploy(false).run(&new, &mut unit, &mut Probe::Ask(0));
        assert!(
            matches!(ended, Ended::NotDeployed { .. }),
            "{ended:?} {tl:?}"
        );
        assert_eq!(unit.restarts, 1);
        assert_eq!(
            read("entries"),
            Some("old".into()),
            "not restarted onto them"
        );
        assert!(!state.join(ENTRIES_HELD).exists(), "{tl:?}");
        assert!(
            tl.0.iter()
                .any(|(_, s)| s.starts_with("entries: entries.held removed")),
            "{tl:?}"
        );

        // Awake with the flag, or started by an alarm before the deploy asked: restarted as today.
        reset();
        unit.asleep = false;
        let (ended, tl, _) = deploy(true).run(&new, &mut unit, &mut Probe::Ask(0));
        assert!(
            matches!(ended, Ended::NotDeployed { .. }),
            "{ended:?} {tl:?}"
        );
        assert_eq!(unit.restarts, 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `systemctl show`'s two properties, as `sleep-rollout.sh`'s `state` reads them.
    #[test]
    fn asleep_is_inactive_with_last_exit_75() {
        assert!(asleep_shown("ActiveState=inactive\nExecMainStatus=75\n"));
        assert!(asleep_shown("ExecMainStatus=75\nActiveState=inactive\n"));
        assert!(!asleep_shown("ActiveState=active\nExecMainStatus=75\n"));
        assert!(!asleep_shown("ActiveState=activating\nExecMainStatus=75\n"));
        assert!(!asleep_shown("ActiveState=inactive\nExecMainStatus=0\n"));
        assert!(!asleep_shown("ActiveState=failed\nExecMainStatus=1\n"));
        assert!(!asleep_shown(""));
    }

    /// The restart's swap: the release's entries in, the world's own kept beside them, and back.
    #[test]
    fn the_release_s_entries_swap_in_and_back_whole() {
        let state = std::env::temp_dir().join(format!("swap-entries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).unwrap();
        for (d, text) in [
            ("entries", "old"),
            (ENTRIES_BEFORE, "older"),
            (ENTRIES_NEXT, "new"),
        ] {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join("a.json"), text).unwrap();
        }
        swap_entries(&state, true).unwrap();
        assert_eq!(
            (read("entries"), read(ENTRIES_BEFORE)),
            ("new".into(), "old".into())
        );
        assert!(!state.join(ENTRIES_NEXT).exists());
        swap_entries(&state, false).unwrap();
        assert_eq!(
            (read("entries"), read(ENTRIES_NEXT)),
            ("old".into(), "new".into())
        );
        assert!(!state.join(ENTRIES_BEFORE).exists());
        // Nothing to swap in: the second rename fails, and the first is undone.
        std::fs::remove_dir_all(state.join(ENTRIES_NEXT)).unwrap();
        assert!(swap_entries(&state, true).is_err());
        assert_eq!(read("entries"), "old", "never left without entries");
        let _ = std::fs::remove_dir_all(&state);
    }

    /// #9483: at every step of a swap, forward or back, what a deploy killed there leaves is a whole `entries/`: the set
    /// it had until the exchange, the other from then on. A second step that fails is undone, and a file system with no
    /// exchange ends each way as one with it.
    #[test]
    fn i9483_a_deploy_killed_as_it_swaps_leaves_whole_entries() {
        type By<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;
        let state = std::env::temp_dir().join(format!("swap-killed-{}", std::process::id()));
        let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).ok();
        let write = |d: &str, text: &str| {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join("a.json"), text).unwrap();
        };
        let none = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::Error::from(rustix::io::Errno::INVAL))
        };
        for (how, by) in [("exchange", &exchange as By), ("renames", &none as By)] {
            let _ = std::fs::remove_dir_all(&state);
            write("entries", "old");
            write(ENTRIES_BEFORE, "older");
            write(ENTRIES_NEXT, "new");
            for (forward, was, is) in [(true, "old", "new"), (false, "new", "old")] {
                let mut steps = Vec::new();
                swap_by(&state, forward, by, &mut |step| {
                    let want = match step {
                        "cleared" | "noted" => Some(was),
                        "out" => None,
                        _ => Some(is),
                    };
                    assert_eq!(read("entries").as_deref(), want, "{how}: {step}");
                    steps.push(step.to_owned());
                })
                .unwrap();
                assert_eq!(steps.last().map(String::as_str), Some("named"));
                assert_eq!(steps.contains(&"exchanged".to_owned()), how == "exchange");
                let (kept, gone) = match forward {
                    true => (ENTRIES_BEFORE, ENTRIES_NEXT),
                    false => (ENTRIES_NEXT, ENTRIES_BEFORE),
                };
                assert_eq!((read(kept).as_deref(), read(gone)), (Some(was), None));
            }
            // Back with the released set's name taken: the swap fails, and the world has what it had.
            write(ENTRIES_BEFORE, "older");
            assert!(swap_by(&state, false, by, &mut |_| {}).is_err(), "{how}");
            assert_eq!(read("entries").as_deref(), Some("old"), "{how}");
            assert_eq!(read(ENTRIES_BEFORE).as_deref(), Some("older"), "{how}");
            assert!(!state.join(ENTRIES_SWAPPING).exists(), "{how}: undone");
        }
        let _ = std::fs::remove_dir_all(&state);
    }

    /// #9483: a deploy killed at each step of its swap, then the swap again, forward and then back: the release's set
    /// goes in and the world's own comes back, whether the world's build keeps the digest of what it served or not. The
    /// set another release stages after the kill goes in with the world's own still the one kept, when the world was
    /// never started on the first. Folders no killed swap leaves are refused by name, and nothing is moved.
    #[test]
    fn i9483_a_swap_killed_at_any_step_is_finished_by_the_next() {
        type By<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;
        let state = std::env::temp_dir().join(format!("swap-again-{}", std::process::id()));
        let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).ok();
        let write = |d: &str, text: &str| {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join("a.json"), text).unwrap();
        };
        let sets = || (read("entries"), read(ENTRIES_BEFORE), read(ENTRIES_NEXT));
        let are = |live: &str, before: Option<&str>, next: Option<&str>| {
            let own = |s: Option<&str>| s.map(str::to_owned);
            (own(Some(live)), own(before), own(next))
        };
        let none = |_: &Path, _: &Path| -> std::io::Result<()> {
            Err(std::io::Error::from(rustix::io::Errno::INVAL))
        };
        let killed = |by: By, served: bool, step: &str| {
            let _ = std::fs::remove_dir_all(&state);
            write("entries", "old");
            write(ENTRIES_BEFORE, "older");
            write(ENTRIES_NEXT, "new");
            if served {
                let d = entries_digest(&state.join("entries")).unwrap();
                write_whole(&state, ENTRIES_SERVED, &d).unwrap();
            }
            let mut stop = |at: &str| {
                if at == step {
                    std::panic::resume_unwind(Box::new(()));
                }
            };
            let run = std::panic::AssertUnwindSafe(|| swap_by(&state, true, by, &mut stop));
            assert!(std::panic::catch_unwind(run).is_err(), "killed at {step}");
        };
        let (one, two) = (&exchange as By, &none as By);
        for (by, step) in [
            (one, "cleared"),
            (one, "noted"),
            (one, "exchanged"),
            (one, "named"),
            (two, "noted"),
            (two, "out"),
            (two, "named"),
        ] {
            for served in [false, true] {
                let case = format!("killed at {step}, digest kept: {served}");
                killed(by, served, step);
                swap_by(&state, true, by, &mut |_| {}).unwrap();
                assert_eq!(
                    sets(),
                    are("new", Some("old"), None),
                    "{case}, then forward"
                );
                assert!(!state.join(ENTRIES_SWAPPING).exists(), "{case}");
                swap_by(&state, false, by, &mut |_| {}).unwrap();
                assert_eq!(sets(), are("old", None, Some("new")), "{case}, then back");
            }
        }
        // Another release stages its set after the kill, as a stage does: what the kill left is settled first.
        killed(one, true, "exchanged");
        let forward = |unserved| {
            Some(Settled {
                forward: true,
                unserved,
            })
        };
        assert_eq!(settle_entries(&state), Ok(forward(true)));
        assert_eq!(sets(), are("new", Some("old"), None));
        write(ENTRIES_NEXT, "newer");
        swap_entries(&state, true).unwrap();
        assert_eq!(sets(), are("newer", Some("old"), None));
        // Started on the first set since: that one is the world's own now.
        killed(one, true, "exchanged");
        let d = entries_digest(&state.join("entries")).unwrap();
        write_whole(&state, ENTRIES_SERVED, &d).unwrap();
        assert_eq!(settle_entries(&state), Ok(forward(false)));
        write(ENTRIES_NEXT, "newer");
        swap_entries(&state, true).unwrap();
        assert_eq!(sets(), are("newer", Some("new"), None));
        // Killed on the way back, from a build that kept its digest to one that keeps none: the stage that settles it
        // removes the set it finds and stages another, which goes in.
        killed(one, false, "named");
        let d = entries_digest(&state.join("entries")).unwrap();
        write_whole(&state, ENTRIES_SERVED, &d).unwrap();
        let mut stop = |at: &str| {
            if at == "exchanged" {
                std::panic::resume_unwind(Box::new(()));
            }
        };
        let back = std::panic::AssertUnwindSafe(|| swap_by(&state, false, one, &mut stop));
        assert!(std::panic::catch_unwind(back).is_err());
        let settled = settle_entries(&state).unwrap().unwrap();
        assert_eq!((settled.forward, settled.unserved), (false, false));
        assert_eq!(sets(), are("old", None, Some("new")));
        std::fs::remove_dir_all(state.join(ENTRIES_NEXT)).unwrap();
        write(ENTRIES_NEXT, "newer");
        swap_entries(&state, true).unwrap();
        assert_eq!(sets(), are("newer", Some("old"), None));
        // Neither set is the one the note names.
        killed(one, true, "exchanged");
        write(ENTRIES_NEXT, "changed");
        let why = settle_entries(&state).unwrap_err();
        assert!(why.starts_with("entries.swap-unsettled: "), "{why}");
        let why = swap_entries(&state, true).unwrap_err().to_string();
        assert!(why.starts_with("entries.swap-unsettled: "), "{why}");
        assert_eq!(sets(), are("new", None, Some("changed")));
        let _ = std::fs::remove_dir_all(&state);
    }

    /// 0.136.0's move: 1dad restarted on the new build catching up two quiet hours, and the live watch's first operator
    /// act had a tick's 2 s (`canary.unanswered: operator act`); the old build, restarted from the new one's records,
    /// had nothing to catch up. A world that answers its first ask only after catching up, and that ask expired, is
    /// watched healthy; one that never answers still fails.
    #[test]
    fn a_watch_waits_out_a_restarted_worlds_catch_up_and_fails_a_silent_one() {
        let dir = std::env::temp_dir().join(format!("catch-up-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let c = Canary {
            window: Duration::from_millis(600),
            start_within: Duration::from_secs(5),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        };
        // A world that catches up for `delay` ms, then answers asks; its first ask expired in the catch-up.
        let world = |sock: PathBuf, delay: Option<u64>| {
            let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
            std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                let Some(ms) = delay else {
                    std::thread::sleep(Duration::from_secs(8));
                    return;
                };
                std::thread::sleep(Duration::from_millis(ms));
                let mut expire = true;
                while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(10)) {
                    let Value::Map(m) = decode(&frame).unwrap().value else {
                        panic!("a map")
                    };
                    let n = m[&wire::ASK].clone();
                    let answer = if std::mem::take(&mut expire) {
                        Value::Map(BTreeMap::from([
                            (wire::ASK, n),
                            (
                                wire::REFUSED,
                                Value::Text(Name::new("intent.expired").unwrap()),
                            ),
                        ]))
                    } else {
                        Value::Map(BTreeMap::from([
                            (1, Value::Uint(1)),
                            (wire::ASK, n),
                            (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                        ]))
                    };
                    if !send(&mut s, &encode(&answer).unwrap()) {
                        return;
                    }
                }
            })
        };
        let sock = dir.join("late.sock");
        let t = world(sock.clone(), Some(1500));
        watch(&sock, &c, &mut Probe::Ask(0), false).expect("healthy once caught up");
        drop(t);
        let sock = dir.join("silent.sock");
        let _t = world(sock.clone(), None);
        assert!(
            watch(&sock, &c, &mut Probe::Ask(0), false).is_err(),
            "a world that never answers still fails"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a2_the_wait_serves_a_late_world_within_its_bound_and_fails_a_hung_one_at_it() {
        let dir = std::env::temp_dir().join(format!("4013-wait-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("w.sock");
        let _ = std::fs::remove_file(&sock);
        // A world that serves after 1.5 s: reached under a 3 s bound, where a 1 s bound would have failed it.
        let late = sock.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            std::os::unix::net::UnixListener::bind(&late).unwrap()
        });
        assert!(connect(&sock, Duration::from_secs(1)).is_none());
        assert!(connect(&sock, Duration::from_secs(3)).is_some());
        let listener = t.join().unwrap();
        // A world that never serves fails at its bound, not before and not much after.
        drop(listener);
        std::fs::remove_file(&sock).unwrap();
        let t0 = Instant::now();
        assert!(connect(&sock, Duration::from_millis(800)).is_none());
        let took = t0.elapsed();
        assert!(
            took >= Duration::from_millis(800) && took < Duration::from_millis(1500),
            "{took:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A build at `<root>/builds/<its hash>/worldd`: the shell script `text` after a `schemas` that reads and writes
    /// one schema.
    fn planted(root: &Path, name: &[u8], text: &str) -> Vec<u8> {
        let schemas = "if [ \"$1\" = schemas ]; then echo 'reads s1'; echo 'writes s1'; exit 0; fi";
        scripted(root, name, &format!("{schemas}\n{text}"))
    }

    /// A build named `name` that is the script `text`, which answers `schemas` itself.
    fn scripted(root: &Path, name: &[u8], text: &str) -> Vec<u8> {
        use std::os::unix::fs::PermissionsExt;
        let hash = crate::build_hash(name);
        let build = build_path(root, &hash);
        std::fs::create_dir_all(build.parent().unwrap()).unwrap();
        std::fs::write(&build, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
        hash
    }

    /// The script of an old build: it has no `entries` command for the question, and its start says of every entry
    /// with a `newer` section what a build that does not read a section says, then serves (the catch-up test's fake).
    fn old_script() -> String {
        let exe = std::env::current_exe().unwrap();
        let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
        format!(
            "if [ \"$1\" = entries ]; then echo usage >&2; exit 2; fi\n\
             for f in \"$3\"/entries/*.json; do\n\
               if grep -q newer \"$f\"; then\n\
                 echo \"worldd: entry test:$(basename \"$f\" .json)@1220ab is left out of the kinds acts read their \
             fields from: entry-section-not-read: newer\" >&2\n\
               fi\n\
             done\n\
             export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\n\
             exec {quoted} --exact {NAME} --nocapture"
        )
    }

    /// #9512: the old build is asked which entries it leaves out by starting it on a scratch copy, with the world's
    /// entries or a set in their place; the world's folder is only read. A build with the command answers by it, with
    /// no start. One that never serves is given up at the limit, by name.
    #[test]
    fn i9512_a_build_is_asked_which_entries_it_leaves_out() {
        let root = std::env::temp_dir().join(format!("lo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let state = root.join("w");
        let write = |d: &str, name: &str, text: &str| {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join(name), text).unwrap();
        };
        write("entries", "a.json", "a newer");
        write("entries", "b.json", "b");
        write("mix", "a.json", "a");
        write("mix", "b.json", "b");
        let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        log.wait_durable(1).unwrap();
        drop(log.close());
        let served = std::fs::read(log_path(&state)).unwrap();
        let old = build_path(&root, &planted(&root, b"old", &old_script()));
        let (scratch, within) = (root.join("s"), Duration::from_secs(20));
        let left = left_out(&old, &state, &scratch, None, within).expect("asked by its start");
        let why = "entry-section-not-read: newer".to_owned();
        assert_eq!(left, BTreeMap::from([("test:a".to_owned(), why)]));
        let mix = state.join("mix");
        let left = left_out(&old, &state, &scratch, Some(&mix), within).expect("asked again");
        assert!(left.is_empty(), "with the mix: {left:?}");
        assert_eq!(std::fs::read(log_path(&state)).unwrap(), served);
        assert_eq!(
            std::fs::read_to_string(state.join("entries/a.json")).unwrap(),
            "a newer"
        );
        // A world whose log was compacted is asked as any other (#9726).
        std::fs::remove_file(log_path(&state)).unwrap();
        compacted_log(&state, 5, 9);
        let left = left_out(&old, &state, &scratch, None, within).expect("asked, compacted");
        assert_eq!(left.len(), 1, "{left:?}");
        // A build that has the command: no start (this one has none to give).
        let new = planted(
            &root,
            b"new",
            "if [ \"$2\" = unread ]; then echo 'unread test:c: entry-value: x'; echo 'entries-unread 1'; exit 0; fi\n\
             exit 9",
        );
        let left = left_out(&build_path(&root, &new), &state, &scratch, None, within).unwrap();
        let why = "entry-value: x".to_owned();
        assert_eq!(left, BTreeMap::from([("test:c".to_owned(), why)]));
        assert!(
            !asked(&build_path(&root, &new), &state, &scratch, None, within)
                .unwrap()
                .fits
        );
        // One that says it starts a world made from a template with the entries it has (#10234).
        let knows = planted(
            &root,
            b"knows",
            "echo 'unread test:c: x'; echo 'entries-fit'; echo 'entries-unread 1'",
        );
        let said = asked(&build_path(&root, &knows), &state, &scratch, None, within).unwrap();
        assert!(said.fits && said.left_out.len() == 1, "{said:?}");
        // One that ends before it serves is not waited for, and what it said is told (#10234).
        let ends = planted(
            &root,
            b"ends",
            "if [ \"$1\" = entries ]; then exit 2; fi\necho 'worldd: stand-in: refused' >&2; exit 3",
        );
        let t0 = Instant::now();
        let why = asked(&build_path(&root, &ends), &state, &scratch, None, within).unwrap_err();
        assert!(
            why.starts_with("entries.unasked: ") && why.contains("it ended, exit status: 3"),
            "{why}"
        );
        assert!(why.contains("stand-in: refused"), "{why}");
        assert!(t0.elapsed() < Duration::from_secs(10), "{:?}", t0.elapsed());
        // One whose start never serves: given up at the limit.
        let hung = planted(
            &root,
            b"hung",
            "if [ \"$1\" = entries ]; then exit 2; fi\nexec sleep 30",
        );
        let t0 = Instant::now();
        let why = left_out(
            &build_path(&root, &hung),
            &state,
            &scratch,
            None,
            Duration::from_secs(1),
        )
        .unwrap_err();
        assert!(why.starts_with("entries.unasked: "), "{why}");
        assert!(t0.elapsed() < Duration::from_secs(10), "{:?}", t0.elapsed());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #9512: a rollback puts back the entries the old build cannot read. The build being left stages the mix
    /// (`worldd entries back`; a stand-in here: the real one is `worldd`'s test) and the rollback swaps it in between the
    /// pin and the restart, the release's set kept; a sleeper gets both and is not started. A build from before the
    /// command, a check that does not come back within its limit, and a world never started on the release's set: the
    /// rollback is done each time, and says what became of the entries. A kill at each step of placing and swapping the
    /// mix leaves `entries/` one whole set.
    #[test]
    fn i9512_a_rollback_swaps_in_the_entries_put_back_for_the_old_build() {
        use directoryd::directory::store::Memory;
        struct Asleep(usize);
        impl Unit for Asleep {
            fn restart(&mut self) -> Result<(), String> {
                self.0 += 1;
                Err("stand-in: restarted".into())
            }
            fn asleep(&mut self) -> bool {
                true
            }
        }
        let root = std::env::temp_dir().join(format!("rb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let world = World {
            lineage: [9; 16],
            zone: Id::new(Scope([9; 16]), 1).unwrap(),
        };
        let state = state_path(&root, &world);
        let read = |d: &str, f: &str| std::fs::read_to_string(state.join(d).join(f)).ok();
        let write = |d: &str, f: &str, text: &str| {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join(f), text).unwrap();
        };
        // The release's set in, the world's own kept: `a` has a section the old build does not read, `c` it reads.
        let released = || {
            let _ = std::fs::remove_dir_all(&state);
            write("entries", "a.json", "a newer");
            write("entries", "c.json", "c changed");
            write(ENTRIES_BEFORE, "a.json", "a");
            write(ENTRIES_BEFORE, "c.json", "c");
            // What the release's stage listed as held (#7412).
            write("", ENTRIES_HELD, "{\"held\":[],\"pinned\":1}\n");
        };
        let held = || state.join(ENTRIES_HELD).exists();
        let old = planted(&root, b"old", &old_script());
        // The build being left: asked for the mix, it takes `a` from the set before (slowly, or not at all, by a file
        // in the world's folder).
        let new = planted(
            &root,
            b"new",
            "[ \"$2\" = back ] || exit 2\n\
             d=\"$4\"\n\
             if [ -f \"$d/slow\" ]; then sleep 30; fi\n\
             if [ -f \"$d/fails\" ]; then echo 'entries: w: not put back: stand-in'; exit 3; fi\n\
             if [ -f \"$d/stuck\" ]; then echo 'refused: entries.made-not-ready: w: stand-in'; exit 4; fi\n\
             rm -rf \"$d/entries.back\" \"$d/entries.next\"\n\
             cp -R \"$d/entries\" \"$d/entries.back\"\n\
             cp \"$d/entries.before/a.json\" \"$d/entries.back/a.json\"\n\
             if [ -f \"$d/hangs\" ]; then sleep 30; fi\n\
             echo 'entries: w: put back test:a 1..2 (from entries.before)'",
        );
        let before = planted(&root, b"before-9512", "exit 2");
        let store = Memory::default();
        let d = Deploy {
            store: &store,
            root: &root,
            world,
            canary: Canary {
                window: Duration::from_secs(1),
                start_within: Duration::from_secs(5),
                answer_within: Duration::from_millis(200),
                every: Duration::from_millis(100),
            },
            window: 2,
            leave_asleep: true,
        };
        let tried = |from: &[u8], within: u64| {
            set_pin(&store, &world, from).unwrap();
            let (mut unit, mut said) = (Asleep(0), Vec::new());
            let how = Back {
                kinds: None,
                within: Duration::from_secs(within),
            };
            let t0 = Instant::now();
            let went = d.roll_back_with(
                &old,
                from,
                true,
                Some(how),
                &mut unit,
                &mut Probe::Ask(0),
                &mut |s| said.push(s),
            );
            assert_eq!(unit.0, 0, "a sleeper is not started");
            println!("{said:#?}");
            let pinned = pin(&store, &root, &world).unwrap().0;
            (went, pinned, said.join("\n"), t0.elapsed())
        };
        let back = |from: &[u8], within: u64| {
            let (went, pinned, said, took) = tried(from, within);
            went.expect("this world's entries refuse no rollback");
            assert_eq!(pinned, old, "pinned back");
            (said, took)
        };
        let sets = || {
            (
                read("entries", "a.json"),
                read("entries", "c.json"),
                read(ENTRIES_NEXT, "a.json"),
                read(ENTRIES_BEFORE, "a.json"),
            )
        };
        let are = |a: &str, c: &str, next: Option<&str>, before: Option<&str>| {
            let own = |s: &str| Some(s.to_owned());
            (own(a), own(c), next.and_then(own), before.and_then(own))
        };
        // A build from before the command, as every rollback until now: the old build is left what it cannot read.
        released();
        let (said, _) = back(&before, 20);
        assert!(
            said.contains("entries: not put back: the build being left has no"),
            "{said}"
        );
        assert_eq!(sets(), are("a newer", "c changed", None, Some("a")));
        assert!(held(), "nothing put back: the list stands");
        // The put-back: `a` is the earlier entry again, `c` stays the release's, and the release's set is kept. The
        // release's list of kinds held goes with it.
        released();
        let (said, _) = back(&new, 20);
        assert!(said.contains("put back test:a"), "{said}");
        assert!(said.contains("entries: swapped in"), "{said}");
        assert!(said.contains("entries: entries.held removed"), "{said}");
        assert!(!held(), "the list of the release the world left");
        assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
        assert!(!state.join(ENTRIES_BACK).exists() && !state.join(ENTRIES_SWAPPING).exists());
        assert!(!state.join(ROLLBACK_PENDING).exists());
        // The check fails, or does not come back within its limit: the code goes back, the entries stay, and it says so.
        released();
        write("", "fails", "");
        let (said, _) = back(&new, 20);
        assert!(said.contains("not put back: stand-in"), "{said}");
        assert!(
            said.contains("entries: not put back: the check ended 3"),
            "{said}"
        );
        assert!(held() && !said.contains("entries.held removed"), "{said}");
        assert_eq!(sets(), are("a newer", "c changed", None, Some("a")));
        released();
        write("", "slow", "");
        let (said, took) = back(&new, 1);
        assert!(said.contains("did not end within 1 s"), "{said}");
        assert!(took < Duration::from_secs(10), "{took:?}");
        assert_eq!(sets(), are("a newer", "c changed", None, Some("a")));
        // A check that had its set ready and then does not come back, as one that waits for the old build: that set goes
        // in (#10234).
        released();
        write("", "hangs", "");
        let (said, took) = back(&new, 1);
        assert!(
            said.contains("did not end within 1 s: the set it had ready by then goes in"),
            "{said}"
        );
        assert!(took < Duration::from_secs(10), "{took:?}");
        assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
        // A world made from a template, one of whose entries the release changed, with no set ready: an old build that did
        // not say it starts with the release's would not. The rollback is refused before its pin, by the word of the
        // build being left or, where it has none, by the world's folder, and nothing is said to have gone back.
        for (how, from, within) in [
            ("stuck", &new, 20),
            ("slow", &new, 1),
            ("no such command", &before, 20),
        ] {
            released();
            write("", how, "");
            write("entries.made", "a.json", "a");
            let (went, pinned, said, _) = tried(from, within);
            let why = went.expect_err(how);
            assert!(why.starts_with("entries.made-not-ready: "), "{how}: {why}");
            assert!(
                said.contains(&format!("rollback refused: {why}")) && !said.contains("asleep"),
                "{how}: {said}"
            );
            assert_eq!(&pinned, from, "{how}: still pinned");
            assert!(held() && !state.join(ROLLBACK_PENDING).exists(), "{how}");
            assert_eq!(
                sets(),
                are("a newer", "c changed", None, Some("a")),
                "{how}"
            );
        }
        // Not by the word that the old build starts with what the world has, nor where the entry it was made with is in.
        for (how, was) in [("fails", "a"), ("slow", "a newer")] {
            released();
            write("", how, "");
            write("entries.made", "a.json", was);
            let (said, _) = back(&new, if how == "slow" { 1 } else { 20 });
            assert!(said.contains("the code goes back as it is"), "{said}");
        }
        // A deploy killed as it swapped the release's set in, the world never started on it: its own set goes back whole.
        let _ = std::fs::remove_dir_all(&state);
        write("entries", "a.json", "a");
        write("entries", "c.json", "c");
        write(ENTRIES_NEXT, "a.json", "a newer");
        write(ENTRIES_NEXT, "c.json", "c changed");
        let served = entries_digest(&state.join("entries")).unwrap();
        write_whole(&state, ENTRIES_SERVED, &served).unwrap();
        write("", ENTRIES_HELD, "{\"held\":[],\"pinned\":1}\n");
        let killed = |forward: bool, step: &str| {
            let mut stop = |at: &str| {
                if at == step {
                    std::panic::resume_unwind(Box::new(()));
                }
            };
            let run =
                std::panic::AssertUnwindSafe(|| swap_by(&state, forward, &exchange, &mut stop));
            assert!(std::panic::catch_unwind(run).is_err(), "killed at {step}");
        };
        killed(true, "exchanged");
        let (said, _) = back(&new, 20);
        assert!(
            said.contains("it was never started on the release's"),
            "{said}"
        );
        assert!(!held(), "the world's own put back whole: {said}");
        assert_eq!(sets(), are("a", "c", Some("a newer"), None));
        // A world moved asleep and never woken on the release's set: its own goes back whole, with no check.
        released();
        let kept = entries_digest(&state.join(ENTRIES_BEFORE)).unwrap();
        write_whole(&state, ENTRIES_SERVED, &kept).unwrap();
        note_kept(&state, &old, &new).unwrap();
        let (said, _) = back(&new, 20);
        assert!(
            said.contains("it was never started on the release's"),
            "{said}"
        );
        assert!(!said.contains("put back test:a"), "{said}");
        assert_eq!(sets(), are("a", "c", Some("a newer"), None));
        // Asleep through the old build's own release as well, and the one after it brought this world no entries: the
        // set kept is from before the old build, as its record says (or there is none). It does not go back whole;
        // the check decides by kind.
        for recorded in [true, false] {
            released();
            write_whole(&state, ENTRIES_SERVED, &kept).unwrap();
            if recorded {
                note_kept(&state, &before, &old).unwrap();
            }
            let (said, _) = back(&new, 20);
            assert!(
                !said.contains("it was never started on the release's"),
                "{said}"
            );
            assert!(said.contains("put back test:a"), "{said}");
            assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
        }
        // Killed right after the pin, the mix staged and not yet swapped in: the same rollback again finishes it, and
        // one from another build finds nothing to finish.
        released();
        set_pin(&store, &world, &new).unwrap();
        let mut stop = |s: String| {
            if s.starts_with("pinned back") {
                std::panic::resume_unwind(Box::new(()));
            }
        };
        let (mut unit, mut probe) = (Asleep(0), Probe::Ask(0));
        let how = Some(Back::default());
        let run = std::panic::AssertUnwindSafe(|| {
            d.roll_back_with(&old, &new, true, how, &mut unit, &mut probe, &mut stop)
        });
        assert!(
            std::panic::catch_unwind(run).is_err(),
            "killed after the pin"
        );
        assert_eq!(pin(&store, &root, &world).unwrap().0, old, "pinned back");
        assert_eq!(read("entries", "a.json").as_deref(), Some("a newer"));
        assert!(state.join(ENTRIES_BACK).is_dir(), "the mix is staged");
        let mut said = Vec::new();
        let other = d.finish_roll_back(&old, &before, &mut unit, &mut probe, &mut |s| said.push(s));
        assert!(other.is_none() && said.is_empty(), "another from: {said:?}");
        assert_eq!(read("entries", "a.json").as_deref(), Some("a newer"));
        d.finish_roll_back(&old, &new, &mut unit, &mut probe, &mut |s| said.push(s))
            .expect("the rollback that was killed")
            .expect("finished");
        assert!(said.join("\n").contains("entries: swapped in"), "{said:?}");
        assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
        assert!(!held(), "the rollback finished after a kill: {said:?}");
        assert!(!state.join(ROLLBACK_PENDING).exists() && !state.join(ENTRIES_BACK).exists());
        let again = d.finish_roll_back(&old, &new, &mut unit, &mut probe, &mut |s| said.push(s));
        assert!(again.is_none(), "nothing left to finish");
        // A note left by a kill after the swap was finished: the same command swaps nothing more, whatever the folder
        // holds by then.
        let ready = entries_digest(&state.join("entries")).unwrap();
        let note = format!("{} {} mix {ready}\n", to_hex(&new), to_hex(&old));
        write_whole(&state, ROLLBACK_PENDING, &note).unwrap();
        write(ENTRIES_BEFORE, "a.json", "another set");
        said.clear();
        d.finish_roll_back(&old, &new, &mut unit, &mut probe, &mut |s| said.push(s))
            .expect("the note")
            .expect("finished");
        assert!(said.join("\n").contains("entries: swapped in"), "{said:?}");
        assert_eq!(
            sets(),
            are("a", "c changed", Some("a newer"), Some("another set"))
        );
        // The record beside the kept set: it names the build that served it, and that very set.
        released();
        assert!(!kept_served(&state, &to_hex(&old)), "no record");
        note_kept(&state, &old, &new).unwrap();
        assert!(kept_served(&state, &to_hex(&old)));
        assert!(!kept_served(&state, &to_hex(&new)), "another build");
        write(ENTRIES_BEFORE, "a.json", "changed since");
        assert!(!kept_served(&state, &to_hex(&old)), "another set");
        // Killed once the mix has its name, and at each step of its swap: `entries/` is the release's set or the mix,
        // whole, and what the kill left is settled.
        for step in ["placed", "noted", "exchanged", "named"] {
            released();
            write(ENTRIES_BACK, "a.json", "a");
            write(ENTRIES_BACK, "c.json", "c changed");
            place_back(&state).unwrap();
            assert_eq!(
                sets(),
                are("a newer", "c changed", None, Some("a")),
                "{step}"
            );
            assert_eq!(read(ENTRIES_BEFORE, "c.json").as_deref(), Some("c changed"));
            if step != "placed" {
                killed(false, step);
                settle_entries(&state).expect("settled");
            }
            let whole = (read("entries", "a.json"), read("entries", "c.json"));
            let own = |s: &str| Some(s.to_owned());
            let release = (own("a newer"), own("c changed"));
            let mix = (own("a"), own("c changed"));
            assert!(whole == release || whole == mix, "{step}: {whole:?}");
            assert_eq!(
                whole == mix,
                matches!(step, "exchanged" | "named"),
                "{step}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
