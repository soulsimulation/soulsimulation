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
mod tests;
