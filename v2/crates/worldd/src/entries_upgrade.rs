//! A running world's library entries brought up to a release's (`worldd entries plan|stage`), or to entries its
//! own operator chose (`worldd entries take`, at the end).
//!
//! `worldd seed` copies the entries it is given into the world's folder (`<world>/entries/`, one `<kind>.json` each,
//! after C13's stand-point repair) and every start reads them from there ([`crate::serve`]'s module notes). Nothing
//! after the seed wrote them again, so a release's content fix never reached a world that was not reseeded. This is
//! that step, for the release's move (`v2/tools/ops/release/release.sh`):
//!
//! `worldd entries plan|stage --dir <world folder> --kinds <the release's content/kinds>`
//!
//! - An entry of the world whose kind the release has, repaired as the seed repairs it against the world's own facts,
//!   is changed when its text differs. One the release lacks is the world's own and is kept. One only the release has
//!   is added (#4954), as `<namespace>.<name>.json` as a seed writes it: the release's library is every world's, so a
//!   new Soul Action reaches a running world with the release, no reseed. The world's header is fixed for its life, so
//!   its next start defines the added kinds in its history, as a creator's kinds are (`serve::added_kinds`, the
//!   engine's first tick), and its log before them replays unchanged. The library's names are the shared names (its
//!   namespace, `eden:` today, is in every pin, role and link of every world, so it is not renamed; a Soul is offered
//!   an action by its plain name): a world's own entry of the same name in its own namespace overrides one, which is
//!   then not added.
//! - A fork (a world made from a template, `worldd fork`) has its `boot` and its header written once, at the fork
//!   (#6802): `boot` names each entry file it was made with by its hash, the header its kinds, each with the hash of its
//!   definition. Neither is ever written again. An entry of it is changed as a seeded world's is (#10234), but for two
//!   things, each held by name:
//!   - **A start can go on from the kind's hash.** The header, and every record of the log, names a kind's hash for good,
//!     and the release's entry may give it another (its slots' numbers and what they admit, what it may hold, its
//!     roles). A start takes the one the header names from the kinds text the world keeps and reads it by the entry of
//!     that name, and an activity by the pin that text names (`serve::kept_revisions`, #9078): the log says what was
//!     done, not what was allowed, and replays the same. So such an entry goes (#12025; what the world uses holds it
//!     like any other, below), its line ending `; its kind gets another hash`. One whose hash that text does not have is
//!     `entries.pin-changed`; and so is every one with `stage --keep-hashes`, with which the release's move stages a
//!     world again whose rehearsal failed on such entries.
//!   - **Nobody but a release wrote the entry.** Its bytes are the ones `boot` names or ones a release put there
//!     ([`Changes`]); any other text is the creator's, `entries.changed-here`, and so is one the world's operator took
//!     (`take`), for every release. A file `boot` does not name (a kind added since) counts as the release's from the
//!     first stage that finds it byte for byte the release's own.
//!
//!   `stage` first keeps the entry the world was made with and writes the new one's hash down, in
//!   `<world>/`[`ENTRIES_MADE`], and only then stages: a kill at any moment leaves a folder a start takes, on the old
//!   entries or the new ones. On the way back to a build that does not know that list, `worldd entries back` gives such a
//!   world the entries it was made with, all of them, and keeps what they replaced (`left/`, [`LEFT`]): things may hold
//!   state by those, so the next release's entry of such a kind is judged by both ([`unfit_after`]), and a number that
//!   entry gave a field is no unknown one. One only the release has is added as for a seeded world, but not one of a kind
//!   its header already pins by some revision (from its facts); its start takes an entry `boot` does not name as an
//!   added kind (`serve`'s fork check) and defines it in its history (`serve::added_kinds`). The rehearsal below holds
//!   for it too, and any pin of its header the build would leave with no definition, and the world keeps none of (#7715),
//!   refuses it (`entries.kind-unpaired`): a fork serves only under every pin its header holds.
//! - A change is held, by name, where the world's state may no longer fit it: a state field gone that an entry the world
//!   keeps may read or not everyone may see (`entries.state-removed`, as [`crate::held_entries`] reads them from the
//!   world; any field gone from a body's entry), or, until they have left, that somebody may still go by who is in a
//!   thing with a value of it or in an open activity of the kind (a value nobody uses is no reason, #12205: it stays in
//!   its thing under a number no entry names, and the log says so),
//!   one given another number or type (`entries.state-retyped`), a new one whose number a thing of the kind has a
//!   value under already (`entries.state-number-held`) or another owner (`entries.owner-changed`). And, only while
//!   somebody or something in the world uses what goes, whom the line names: an enum value gone
//!   (`entries.state-value-removed`), an int's range narrowed (`entries.state-narrowed`), a slot gone, renumbered or
//!   admitting less (`entries.slot-removed`, `entries.slot-renumbered`, `entries.slot-narrowed`) and a role gone
//!   (`entries.role-removed`); of a body's kind always, since a Soul may come to it at any moment. The world's first
//!   start on the staged entries asks that once more ([`again`]), and every later release's stage asks anew. The world keeps its own entry of that kind,
//!   so what holds it keeps its rules, and the release's other changes and added kinds are staged (#7412: one held
//!   change kept fourteen new library kinds out of production Eden on 0.159).
//! - A world is refused where, built from its facts with the staged entries under its own header (as a start builds
//!   it, [`crate::serve`]'s `adopt`), it would not build (`entries.build-refused`) or would leave a revision it pins of
//!   a changed or added kind with no definition (`entries.kind-unpaired`). A world that keeps no header (seeded before
//!   K16) is refused `entries.header-missing`: its start would rebuild the header and refuse the log.
//! - The code hatches' modules the release's changed and added entries name (`"hatch": {"module": "prov-1220<hex>"}`,
//!   #3713) go with them (#7616): one the world's `hatches/` lacks is taken from the release's `.wasm` files by its hash, as
//!   a seed ships them, and `stage` installs it there (`hatch <module>` in the log), so a world that takes a new entry
//!   with a hatch can run it at its next start instead of refusing every act `hatch-module-missing`. A module named
//!   that the release ships no file of that hash for, or whose file does not load, is refused by name
//!   (`entries.hatch-unshipped`, `entries.hatch-refused`) and nothing is installed or staged.
//! - One refusal and nothing of that world is staged. `plan` changes nothing. `stage` writes the world's whole
//!   entries with the changes as `<world>/entries.next` (built beside it, then renamed in; owned as `entries/` is),
//!   and never touches `entries/` itself: the release's `deploy` rehearses the new build on `entries.next` and swaps it
//!   in between the pin and the restart (`supervisor::deploy::swap_entries`), so the build that reads the new entries
//!   is the one that was checked with them. With nothing to change it removes a stale `entries.next`. Every line
//!   printed is the log: `entries: <world>: change <kind> <old>..<new>`, with the entry's SHA-256 (first 12 hex)
//!   before and after, `entries: <world>: who is told what is in <kind>, of the past as well: was ..., now ...` where that
//!   changes, and so for each state field, `who is told the <field> of <kind>, ...` (an entry's `closed` and its fields'
//!   audiences: each start makes the kept history again from the world's records, and tells it by the entries the world
//!   has then), `entries: <world>: add <kind> <new>`, `kept: entries.<name>: <world>: <kind>: <why>` (a
//!   held change, one line per reason), or `refused: entries.<name>: <world>: <why>`.
//!
//! `worldd entries take --dir <world folder> --kinds <a folder of entries> [--start-within-s <n>]` (#9462) is for whoever
//! runs a world's programs on their own computer, where no release's `deploy` comes: `stage`, then the deploy's own
//! rehearsal (`supervisor::deploy::rehearse`: this build on a scratch copy of the world with the staged entries, its last
//! recorded intents, the operator's probe), then the staged entries put in place of the world's, which are kept as
//! `entries.before`. The world may be running: it reads its entries at its start only, so it takes them when it is next
//! stopped and started, by its operator. A change that is held, or a refusal, is `stage`'s, by the same names. Anything
//! that fails (`entries.*`, `rehearsal.*`, `canary.*`) leaves the entries and the hatches as they were and nothing
//! staged. The two folders change places in one step of the file system ([`put_in_place`]), so a kill at any moment
//! leaves the old entries or the new, whole, and the same command run again finishes. Two at once on one world: the
//! second is refused (`entries.busy`, by a lock in the world's folder, [`TAKE_LOCK`]) before it touches anything. A
//! world of a hosting machine is refused (`entries.hosted`): its entries come with its deploy.
//!
//! The gateway hands clients a world's entries as its folder has them now (`gatewayd::entries`), and the world runs
//! those it started with, so until its restart a client that fetched them since may offer what the world refuses by
//! name: a form only the new entry has, `form-unknown`; a kind only the new entries have, `edit.kind-unknown`.
//!
//! Exits 0 when the world has changes (staged, taken), held ones only, or nothing to change, 3 when refused, 1 on an
//! error.

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use replica::encode::{Name, Value as Cbor, to_hex};
use replica::ids::{Id, sha256};
use replica::rules::json::{self, Value as Json};
use replica::world_model::{plain, show};

use supervisor::deploy::{
    Canary, ENTRIES_BEFORE, ENTRIES_NEXT, Probe, Rehearsal, rehearse, settle_entries,
    with_last_said,
};

use worldd::boot::{By, Changes, ENTRIES_MADE, LEFT, boot_entries};

use crate::held_entries::{Kept, OWN_LIST, Things, Use, User, open, reads};
use crate::serve;

pub(crate) mod again;
mod back;

type R<T> = Result<T, String>;

/// One entry the release changes: its file in the world's folder, the world's entry and the release's.
pub(crate) struct Change {
    pub kind: String,
    pub path: PathBuf,
    pub old: Json,
    pub new: Json,
    /// Its kind gets another hash than the one a fork's history names (#12025).
    pub rehashed: bool,
}

/// What `plan` found for one world.
#[derive(Default)]
pub(crate) struct Plan {
    pub changes: Vec<Change>,
    pub unchanged: usize,
    /// The world's own entries, which the release has no entry of.
    pub own: Vec<String>,
    /// The release's entries of kinds the world has none of, each with the release's entry: added.
    pub added: Vec<(String, Json)>,
    /// The release's entries a world's own entry of the same name (in its own namespace) overrides: not added.
    pub overridden: Vec<String>,
    /// The world's own entries a release change of would not fit its state, each `entries.<name>: <kind>: <why>`:
    /// kept as they are, the rest staged (#7412).
    pub held: Vec<String>,
    /// Every kind the release has an entry of.
    pub offered: BTreeSet<String>,
    /// The state fields a change drops: each whether things keep a value of it, `: <kind>: <field>` ([`gone`]).
    pub dropped: Vec<String>,
    /// `entries.<name>: <kind>: <why>` each: nothing of the world is staged.
    pub refused: Vec<String>,
    /// A fork's own record of its entries (#10234); of any other world, none.
    made: Option<Made>,
    /// A fork's entry files `boot` does not name whose bytes are the release's own, each with their hash.
    same: Vec<(String, [u8; 32])>,
    /// The release's entries of kinds a fork's header pins already, by some revision (from its facts): not added.
    pub in_header: Vec<String>,
    /// Why nothing was looked at: no entries.
    pub kept: Option<&'static str>,
    /// The hatch modules the staged entries name that the world's `hatches/` lacks, each with the release's file of
    /// its hash: installed by `stage` (#7616).
    pub hatches: Vec<(String, PathBuf)>,
}

/// Which entries a fork was made with, and which a release or its operator wrote since (#10234).
struct Made {
    /// Each entry file `boot` names, with its hash; empty when `boot` does not read.
    boot: BTreeMap<String, Vec<u8>>,
    changes: Changes,
}

impl Made {
    fn read(dir: &Path) -> R<Made> {
        let boot = std::fs::read(dir.join("boot")).ok();
        Ok(Made {
            boot: boot
                .and_then(|b| boot_entries(&b))
                .unwrap_or_default()
                .into_iter()
                .collect(),
            changes: Changes::read(dir)?,
        })
    }

    /// The release's entry that a rollback took out of `file` ([`LEFT`]), where `hash` is the one the world was made with
    /// again: some of what its things hold may be by that release's.
    fn left(&self, dir: &Path, file: &str, hash: &[u8]) -> Option<Json> {
        self.boot.get(file).filter(|h| h.as_slice() == hash)?;
        let bytes = std::fs::read(dir.join(ENTRIES_MADE).join(LEFT).join(file)).ok()?;
        self.changes.by(file, &sha256(&bytes))?;
        json::parse(std::str::from_utf8(&bytes).ok()?).ok()
    }

    /// Why the entry `file`, of the bytes of `hash`, is not `by`'s to change; none where it is.
    fn others(&self, file: &str, hash: &[u8], by: By) -> Option<String> {
        if self.boot.get(file).is_some_and(|h| h == hash) {
            return None;
        }
        match self.changes.by(file, hash) {
            Some(By::Release) => None,
            Some(By::Taken) if by == By::Taken => None,
            Some(By::Taken) => Some(format!("the world's operator took {file} for it")),
            None => Some(match self.boot.contains_key(file) {
                true => {
                    format!(
                        "{file} is neither what the world was made with nor what a release put there"
                    )
                }
                false => format!(
                    "{file} came after the world was made, and no release is known to have put it there"
                ),
            }),
        }
    }
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// A file's own name.
fn name_of(path: &Path) -> &str {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("")
}

fn arg<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|k| args.get(k + 1))
}

/// An entry's revision as the log names it: the first 12 hex of its text's SHA-256.
fn rev(v: &Json) -> String {
    to_hex(&sha256(v.to_json().as_bytes()))[..12].to_owned()
}

/// The world's `souls-entry/1` files, by kind, each with its path (as [`serve::entries`] reads them).
fn world_entries(dir: &Path, out: &mut BTreeMap<String, (PathBuf, Json)>) -> R<()> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(io(dir))?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            world_entries(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&p).map_err(io(&p))?;
            let Ok(v) = json::parse(&text) else { continue };
            if v.get("format").and_then(Json::str) != Some("souls-entry/1") {
                continue;
            }
            if let Some(kind) = v.get("kind").and_then(Json::str) {
                out.insert(kind.to_owned(), (p.clone(), v.clone()));
            }
        }
    }
    Ok(())
}

fn obj<'a>(v: &'a Json, key: &str) -> &'a [(String, Json)] {
    v.get(key).and_then(Json::obj).unwrap_or(&[])
}

fn int(v: &Json, key: &str) -> Option<i128> {
    match v.get(key) {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

/// What a field that is gone is looked for in: the world's things, read once and only when an entry lost a field, and the
/// entries the world keeps.
pub(crate) struct World<'a> {
    pub things: &'a dyn Fn() -> &'a R<Things>,
    pub kept: Vec<(&'a str, &'a Json)>,
    /// Whether the first start on the new entries asks once more who uses what goes ([`again`]). A rollback's starts a
    /// build that may not: there whatever goes is taken to be used.
    pub again: bool,
    /// Whether the new entry is the one the world had right before the old: a rollback's.
    pub had: bool,
}

impl World<'_> {
    /// State field `field` (`was`) of `kind` goes: which things a value of it stays in, that nobody reads any more
    /// (#12205); or why it may not go. A body's never goes: a Soul may write it at any moment. Nor does one of a kind with
    /// an activity open, which goes on over the restart by the new entry's forms from what the old one's left, nor one
    /// somebody sits or lies in a thing with a value of, until they have left; nor one not everyone may see; nor any while
    /// the world cannot be read. For a rollback any value holds.
    fn goes(&self, kind: &str, old: &Json, field: &str, was: &Json) -> R<Vec<Id>> {
        let n = int(was, "n").and_then(|n| u64::try_from(n).ok());
        let (Some(n), false) = (n, old.get("owner").and_then(Json::str) == Some("family")) else {
            return Err("things may hold it".into());
        };
        if !self.again && old.get("roles").is_some() {
            return Err("an open activity of it may go by it".into());
        }
        if !open(old, field, was) {
            return Err("things may hold it, for not everyone to see".into());
        }
        let things = match (self.things)() {
            Ok(t) => t,
            Err(e) => {
                return Err(format!("things may hold it (the world was not read: {e})"));
            }
        };
        let made = things.made().iter().map(|(k, e)| (k.as_str(), e));
        let mut kept = self.kept.iter().map(|(k, e)| (*k, *e)).chain(made);
        if let Some((k, _)) = kept.find(|(k, e)| *k != kind && reads(e, field)) {
            return Err(format!("{k}, which the world keeps, may read it"));
        }
        let having: Vec<Id> = things.values(kind, n).iter().map(|(id, _)| *id).collect();
        if !self.again && !having.is_empty() {
            return Err(format!("a value of it is in {}", count(having.len())));
        }
        // What ends by itself comes last: the reason says so ([`passes`]).
        if let (Some(_), [open, ..]) = (old.get("roles"), things.opened(kind)) {
            return Err(format!("the activity {} {OPEN}", show(*open)));
        }
        match things.bodies_in(kind, &having).first() {
            Some(sits) => Err(format!("{}, {HAS_ONE}", sits.said())),
            None => Ok(having),
        }
    }

    /// Who in the world uses what goes from the kind of entry `old`, if anybody does, as `users` tells it. Of a body's
    /// kind always somebody: a Soul may come to it at any moment. So too while the world cannot be read.
    fn used(&self, old: &Json, users: &dyn Fn(&Things) -> Vec<String>) -> Option<String> {
        if old.get("owner").and_then(Json::str) == Some("family") {
            return Some(format!("{ALWAYS}: it is a body's"));
        }
        if !self.again {
            return Some(format!("{ALWAYS} until the restart"));
        }
        let users = match (self.things)() {
            Ok(t) => users(t),
            Err(e) => return Some(format!("{ALWAYS}: the world was not read: {e}")),
        };
        match users.len() {
            0 => None,
            n if n <= NAMED => Some(users.join(", ")),
            n => {
                let first = users[..NAMED].join(", ");
                Some(format!("{first}, and {} more", n - NAMED))
            }
        }
    }
}

/// What holds an entry whatever the world does now: no waiting ends it.
const ALWAYS: &str = "somebody may use it";

/// What holds a state field that goes only until the activity is over (after its id), or the body has left the thing.
const OPEN: &str = "is open and may go by it";
const HAS_ONE: &str = "which has a value of it";

/// How many users of what goes a held entry's reason names, and things a value stays in.
const NAMED: usize = 3;

/// `n` things, for the log.
fn count(n: usize) -> String {
    match n {
        1 => "1 thing".into(),
        n => format!("{n} things"),
    }
}

/// Whether a held entry's reason ends by itself once who it names is gone: the next release's stage asks again.
fn passes(held: &str) -> bool {
    let name = held.split_once(": ").map_or(held, |(name, _)| name);
    let by_use = [
        "entries.slot-removed",
        "entries.slot-renumbered",
        "entries.slot-narrowed",
        "entries.role-removed",
        "entries.state-value-removed",
        "entries.state-narrowed",
    ];
    match name {
        "entries.state-removed" => [OPEN, HAS_ONE].iter().any(|l| held.ends_with(l)),
        _ => by_use.contains(&name) && ![ALWAYS, OWN_LIST].iter().any(|l| held.contains(l)),
    }
}

/// Why the world's state may no longer fit `new` where it fitted `old`, each `entries.<name>: <kind>: <why>`.
pub(crate) fn unfit(
    kind: &str,
    old: &Json,
    new: &Json,
    world: &World<'_>,
    dropped: &mut Vec<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    let (oo, no) = (
        old.get("owner").and_then(Json::str),
        new.get("owner").and_then(Json::str),
    );
    if oo != no {
        out.push(format!(
            "entries.owner-changed: {kind}: owner {} is now {}",
            oo.unwrap_or("none"),
            no.unwrap_or("none")
        ));
    }
    let new_state = obj(new, "state");
    for (field, was) in obj(old, "state") {
        let Some((_, now)) = new_state.iter().find(|(f, _)| f == field) else {
            match world.goes(kind, old, field, was) {
                Err(why) => out.push(format!(
                    "entries.state-removed: {kind}: state field {field} is gone, and {why}"
                )),
                Ok(having) => dropped.push(gone(kind, field, &having)),
            }
            continue;
        };
        let ty = |v: &Json| v.get("type").and_then(Json::str).map(str::to_owned);
        if int(was, "n") != int(now, "n") || ty(was) != ty(now) {
            out.push(format!(
                "entries.state-retyped: {kind}: state field {field} was n {} {}, now n {} {}",
                int(was, "n").map_or("none".into(), |n| n.to_string()),
                ty(was).unwrap_or_default(),
                int(now, "n").map_or("none".into(), |n| n.to_string()),
                ty(now).unwrap_or_default()
            ));
            continue;
        }
        let values = |v: &Json| -> Vec<String> {
            v.get("values")
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .filter_map(|x| x.str().map(str::to_owned))
                .collect()
        };
        let n = int(was, "n").and_then(|n| u64::try_from(n).ok());
        // The things of the kind with a value in the field that `goes`.
        let holding = |t: &Things, goes: &dyn Fn(&Cbor) -> bool| -> Vec<String> {
            let held = n.map_or(&[][..], |n| t.values(kind, n)).iter();
            held.filter(|(_, v)| goes(v))
                .map(|(id, _)| format!("{} has it", show(*id)))
                .collect()
        };
        let kept = values(now);
        for v in values(was).iter().filter(|v| !kept.contains(v)) {
            let goes = |is: &Cbor| match is {
                Cbor::Text(is) => is.as_str() == v,
                _ => true,
            };
            if let Some(who) = world.used(old, &|t| holding(t, &goes)) {
                out.push(format!(
                    "entries.state-value-removed: {kind}: state field {field} no longer has value {v}, and {who}"
                ));
            }
        }
        let narrowed = |key: &str, lower: bool| match (int(was, key), int(now, key)) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(a), Some(b)) => (lower && b > a) || (!lower && b < a),
        };
        if narrowed("min", true) || narrowed("max", false) {
            let (min, max) = (int(now, "min"), int(now, "max"));
            let goes = |is: &Cbor| {
                let is = match is {
                    Cbor::Uint(v) => i128::from(*v),
                    Cbor::Nint(v) => -1 - i128::from(*v),
                    _ => return true,
                };
                min.is_some_and(|m| is < m) || max.is_some_and(|m| is > m)
            };
            if let Some(who) = world.used(old, &|t| holding(t, &goes)) {
                out.push(format!(
                    "entries.state-narrowed: {kind}: state field {field}'s range narrowed, and a value is outside it: \
                     {who}"
                ));
            }
        }
    }
    // A value a thing kept under a number no entry had for a while is never read as a new field's. A body needs no such
    // look: an entry of a body that loses a field is always held ([`World::goes`]), so no number of one is ever free.
    if no != Some("family") {
        let old_state = obj(old, "state");
        for (field, now) in new_state {
            let n = int(now, "n").and_then(|n| u64::try_from(n).ok());
            // Nor as that of a field gone in this same change: its values stay where they are (#12205).
            // An entry the world had right before finds the values it left when it went, where the old one names nothing
            // by their number.
            let left = world.had
                && old_state
                    .iter()
                    .all(|(_, was)| int(was, "n") != int(now, "n"));
            let known = left || old_state.iter().any(|(f, _)| f == field);
            let Some(n) = n.filter(|_| !known) else {
                continue;
            };
            let why = match (world.things)() {
                Ok(t) => match t.values(kind, n).len() {
                    0 => continue,
                    1 => "1 thing of this kind holds an older value under it".into(),
                    c => format!("{c} things of this kind hold an older value under it"),
                },
                Err(e) => {
                    format!("things may hold an older value under it (the world was not read: {e})")
                }
            };
            out.push(format!(
                "entries.state-number-held: {kind}: new state field {field} is number {n}, and {why}"
            ));
        }
    }
    // Slots are numbered in the entry's order (1, 2, ...): one gone or moved renumbers what a body or a thing holds.
    // Only who holds one now is in the way: its number in what they keep would be another's, or no one's. A thing's own
    // list of its places goes by the number too, but not for a seat: where a body sits there, the entry says.
    let new_slots = obj(new, "slots");
    for ((slot, was), number) in obj(old, "slots").iter().zip(1_u64..) {
        let at = new_slots.iter().position(|(s, _)| s == slot);
        let now = at.map(|at| (at as u64 + 1, &new_slots[at].1));
        if let Some((_, is)) = now.filter(|(n, _)| *n == number) {
            let fewer = fewer_bodies(kind, old, new, number);
            for (why, unfit) in slot_narrowed(was, is).into_iter().chain(fewer) {
                if let Some(who) = world.used(old, &|t| unfit.whom(t.users(kind, number))) {
                    out.push(format!(
                        "entries.slot-narrowed: {kind}: slot {slot} {why}, and {who}"
                    ));
                    break;
                }
            }
            continue;
        }
        let bodies = was.get("admits").and_then(Json::str) == Some("body");
        let who = world.used(old, &|t| {
            let held = t.users(kind, number).iter();
            let held = held.filter(|u| !(bodies && u.how == Use::Listed));
            let open = t.opened(kind).iter();
            held.map(User::said)
                .chain(open.map(|a| format!("the activity {} is open", show(*a))))
                .collect()
        });
        match (who, now) {
            (None, _) => {}
            (Some(who), None) => out.push(format!(
                "entries.slot-removed: {kind}: slot {slot} is gone, and {who}"
            )),
            (Some(who), Some((now, _))) => out.push(format!(
                "entries.slot-renumbered: {kind}: slot {slot} was number {number}, now {now}, and {who}"
            )),
        }
    }
    // An activity's members each hold a role: one gone leaves them holding nothing.
    let new_roles = obj(new, "roles");
    for (role, _) in obj(old, "roles") {
        if new_roles.iter().any(|(r, _)| r == role) {
            continue;
        }
        let who = world.used(old, &|t| {
            let holds = t.members(kind).iter().filter(|(_, _, r)| r == role);
            let body = |b: &Option<Id>| b.map_or_else(|| "a member".to_owned(), show);
            holds
                .map(|(on, b, _)| format!("{} holds it in the activity {}", body(b), show(*on)))
                .collect()
        });
        if let Some(who) = who {
            out.push(format!(
                "entries.role-removed: {kind}: role {role} is gone, and {who}"
            ));
        }
    }
    out
}

/// The log's words for state field `field` of `kind` that goes: held by nothing, or its value left in the things `having`.
fn gone(kind: &str, field: &str, having: &[Id]) -> String {
    if having.is_empty() {
        return format!("held by nothing in the world: {kind}: {field}");
    }
    let first: Vec<String> = having.iter().take(NAMED).map(|t| show(*t)).collect();
    let more = match having.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!(
        "its value stays in {} and nobody reads it any more ({}{more}): {kind}: {field}",
        count(having.len()),
        first.join(", ")
    )
}

/// [`unfit`] of a fork's entry `old`, the one it was made with, which came back in place of a release's, `left` (#10234).
/// What the world's things hold may be by either, so `new` has to fit after both, each with the state fields only the
/// other has: a value under a number `left` gave a field is that field's, and no unknown one.
fn unfit_after(
    kind: &str,
    old: &Json,
    left: Option<&Json>,
    new: &Json,
    world: &World<'_>,
    dropped: &mut Vec<String>,
) -> Vec<String> {
    let Some(left) = left else {
        return unfit(kind, old, new, world, dropped);
    };
    let mut out = unfit(kind, &with_state(old, left), new, world, dropped);
    let mut again = Vec::new();
    for why in unfit(kind, &with_state(left, old), new, world, &mut again) {
        if !out.contains(&why) {
            out.push(why);
        }
    }
    for field in again {
        if !dropped.contains(&field) {
            dropped.push(field);
        }
    }
    out
}

/// `entry` with each state field that only `other` has.
fn with_state(entry: &Json, other: &Json) -> Json {
    let mut state = obj(entry, "state").to_vec();
    for (field, is) in obj(other, "state") {
        if state.iter().all(|(f, _)| f != field) {
            state.push((field.clone(), is.clone()));
        }
    }
    let mut sections = entry.obj().unwrap_or(&[]).to_vec();
    sections.retain(|(k, _)| k != "state");
    sections.push(("state".into(), Json::Obj(state)));
    Json::Obj(sections)
}

/// What a change of `kind` from `old` to `new` does to who is told what, in the kept history as well, which each start
/// tells anew: a line for what is in a thing of the kind (an entry's `closed` section; without one, everyone), and one
/// for each state field of `old` (its audience; without one, or with the field gone, everyone). None where it is the same.
fn told(kind: &str, old: &Json, new: &Json) -> Vec<String> {
    let of = |rule: Option<&Json>| match rule {
        Some(r) if r.str().or_else(|| r.get("rule")?.str()) != Some("everyone") => r.to_json(),
        _ => "everyone".to_owned(),
    };
    let mut out = Vec::new();
    let mut line = |what: String, was: Option<&Json>, now: Option<&Json>| {
        let (was, now) = (of(was), of(now));
        if was != now {
            out.push(format!(
                "who is told {what}, of the past as well: was {was}, now {now}"
            ));
        }
    };
    let (was, now) = (old.get("closed"), new.get("closed"));
    line(format!("what is in {kind}"), was, now);
    let now = replica::unnamed::field_audiences(new);
    for (n, was) in replica::unnamed::field_audiences(old) {
        let mut names = obj(old, "state").iter();
        let named = names.find(|(_, f)| int(f, "n") == Some(n.into()));
        let field = named.map_or("", |(name, _)| name.as_str());
        let now = now.iter().find(|(m, _)| *m == n).and_then(|(_, a)| *a);
        line(format!("the {field} of {kind}"), was, now);
    }
    out
}

/// Whom a slot that takes less no longer fits.
enum Unfit {
    /// Whoever uses it: it takes something else, is arranged otherwise (#6479: a body held in one would be at a place
    /// the slot no longer has) or takes a smaller size, which is not measured.
    All,
    /// Those of none of these kinds.
    Kinds(Vec<String>),
    /// Those of a slot with more in it than this.
    Most(i128),
}

impl Unfit {
    /// Of a slot's `users`, those it no longer fits.
    fn whom(&self, users: &[User]) -> Vec<String> {
        let users = users.iter().filter(|u| u.how != Use::Listed);
        let said = |us: Vec<&User>| us.into_iter().map(User::said).collect();
        match self {
            Unfit::All => said(users.collect()),
            // A crew carries its load there: which kind that is, the crew's own node does not say.
            Unfit::Kinds(kinds) => said(
                users
                    .filter(|u| u.how == Use::Goal || !kinds.iter().any(|k| u.kinds.contains(k)))
                    .collect(),
            ),
            Unfit::Most(most) => {
                let mut on: BTreeMap<Id, Vec<&User>> = BTreeMap::new();
                for u in users {
                    on.entry(u.on).or_default().push(u);
                }
                let over = on.into_values().filter(|us| us.len() as i128 > *most);
                said(over.flatten().collect())
            }
        }
    }
}

/// Each way slot `now` takes less than `was` did: what it admits, which kinds, how many, how large, or how its places
/// are arranged. Each with whom it no longer fits.
fn slot_narrowed(was: &Json, now: &Json) -> Vec<(String, Unfit)> {
    let mut out = Vec::new();
    let text = |v: &Json, key: &str| v.get(key).map(Json::to_json);
    if text(was, "arrange") != text(now, "arrange") {
        let said = format!(
            "arranged {}, now {}",
            text(was, "arrange").unwrap_or_else(|| "as a grid".into()),
            text(now, "arrange").unwrap_or_else(|| "as a grid".into())
        );
        out.push((said, Unfit::All));
    }
    if text(was, "admits") != text(now, "admits") {
        let said = format!(
            "admits {}, now {}",
            text(was, "admits").unwrap_or_default(),
            text(now, "admits").unwrap_or_default()
        );
        out.push((said, Unfit::All));
    }
    let list = |v: &Json| -> Option<Vec<String>> {
        let kinds = v.get("kinds")?.arr()?.iter();
        Some(kinds.filter_map(|k| Some(k.str()?.to_owned())).collect())
    };
    match (list(was), list(now)) {
        (None, Some(b)) => out.push(("now admits only some kinds".into(), Unfit::Kinds(b))),
        (Some(a), Some(b)) if a.iter().any(|k| !b.contains(k)) => {
            out.push(("admits fewer kinds".into(), Unfit::Kinds(b)));
        }
        _ => {}
    }
    match (int(was, "most"), int(now, "most")) {
        (None, Some(b)) => out.push((format!("now holds at most {b}"), Unfit::Most(b))),
        (Some(a), Some(b)) if b < a => {
            out.push((format!("holds at most {b}, was {a}"), Unfit::Most(b)));
        }
        _ => {}
    }
    let size = |v: &Json| -> Option<Vec<i128>> {
        v.get("fits_mm")?
            .arr()?
            .iter()
            .map(|x| match x {
                Json::Int(n) => Some(*n),
                _ => None,
            })
            .collect()
    };
    // What a body's slot states is no size to fit but the room its places lie in ([`fewer_bodies`]).
    let body = |v: &Json| v.get("admits").and_then(Json::str) == Some("body");
    match (size(was), size(now)) {
        _ if body(was) && body(now) => {}
        (None, Some(_)) => out.push(("now fits only a size".into(), Unfit::All)),
        (Some(a), Some(b)) if a.len() != b.len() || a.iter().zip(&b).any(|(x, y)| y < x) => {
            out.push(("fits a smaller size".into(), Unfit::All));
        }
        _ => {}
    }
    out
}

/// That place `number` of `kind` has room for fewer bodies by entry `new` than by `old` (#12096).
fn fewer_bodies(kind: &str, old: &Json, new: &Json, number: u64) -> Option<(String, Unfit)> {
    let id = Id::new(replica::ids::Scope([0; 16]), 1)?;
    let holds = |entry: &Json| -> Option<i128> {
        let entries = [(kind.to_owned(), entry.clone())];
        let all = import_eden::body_slots_of(id, kind, &BTreeMap::new(), &entries);
        let slot = all.into_iter().find(|s| s.slot == number)?;
        Some(slot.more.len() as i128 + 1)
    };
    let (was, now) = (holds(old)?, holds(new)?);
    (now < was).then(|| {
        let said = format!("has room for {now}, had for {was}");
        (said, Unfit::All)
    })
}

/// Of the entries `goes` of the fork at `dir`, each with the release's, those the fork must keep because a kind would
/// get another hash and its history names the one it has (#10234), each with why. That is so only where a start could
/// not go on: it takes a kind it pins, and this build does not make, from the kinds text the fork keeps
/// ([`serve::kept_pins`]), and reads it as this build reads its entry (#9078), so an entry whose kind's pin is there
/// goes (#12025), but with `keep`. Beside them all whose kind gets another hash, going or not. The world is built from
/// its facts with its own entries (`was`, built once) and with the release's; one that does not build, or that moves
/// another kind's hash than its own, is no matter here: the plan's last build says so and refuses it.
fn repinned(
    dir: &Path,
    header: Option<&replica::effects::Header>,
    facts: &str,
    world: &BTreeMap<String, (PathBuf, Json)>,
    goes: &BTreeMap<&str, &Json>,
    was: &std::cell::OnceCell<R<Vec<Name>>>,
    keep: bool,
) -> R<(Whys, BTreeSet<String>)> {
    if goes.is_empty() {
        return Ok(Default::default());
    }
    let own = || world.iter().map(|(k, (_, e))| (k.clone(), e.clone()));
    let was = was.get_or_init(|| serve::pins(facts, &own().collect::<Vec<_>>()));
    let was = was.as_ref().map_err(Clone::clone)?;
    let next: Vec<(String, Json)> = own()
        .map(|(k, e)| {
            let e = goes.get(k.as_str()).map_or(e, |new| (*new).clone());
            (k, e)
        })
        .collect();
    let Ok(now) = serve::pins(facts, &next) else {
        return Ok(Default::default());
    };
    let of_kind = |p: &Name, kind: &str| {
        let p = plain(p.as_str());
        p == kind || p.strip_suffix("_activity") == Some(kind)
    };
    let moved: Vec<&Name> = was
        .iter()
        .chain(&now)
        .filter(|k| !was.contains(k) || !now.contains(k))
        .collect();
    let kinds: Vec<&str> = goes
        .keys()
        .copied()
        .filter(|k| moved.iter().any(|p| of_kind(p, k)))
        .collect();
    let rehashed: BTreeSet<String> = kinds.iter().map(|k| (*k).to_owned()).collect();
    if keep {
        let why = "its kind would get another hash, and the world is to keep those it has";
        let held = |k: &str| {
            (
                k.to_owned(),
                vec![format!("entries.pin-changed: {k}: {why}")],
            )
        };
        return Ok((kinds.into_iter().map(held).collect(), rehashed));
    }
    let (Some(header), false) = (header, kinds.is_empty()) else {
        return Ok((Vec::new(), rehashed));
    };
    let Ok(mut built) = serve::build_with(None, facts, &next) else {
        return Ok((Vec::new(), rehashed));
    };
    // The pins of the header a start would neither make nor take from the fork's kept kinds text.
    let kept = serve::kept_pins(dir, header, &mut built);
    let has = |k: &Name| now.contains(k) || kept.contains(k);
    let lost: Vec<&Name> = header.kinds.iter().filter(|k| !has(k)).collect();
    let why = "its kind would get another hash, and the world's history names the one it has";
    let kept = kinds
        .into_iter()
        .filter(|k| lost.iter().any(|p| of_kind(p, k)))
        .map(|k| {
            let why = format!("entries.pin-changed: {k}: {why}");
            (k.to_owned(), vec![why])
        })
        .collect();
    Ok((kept, rehashed))
}

/// Kinds, each with why it is held.
type Whys = Vec<(String, Vec<String>)>;
/// What else holds some of the entries that would change, each kind with the release's entry: which, and why.
type More<'a> = dyn Fn(&BTreeMap<&str, &Json>) -> R<Whys> + 'a;

/// Which kinds of `world` keep their entry though `release` has another, each with why, added to `held`; and in
/// `dropped` the state fields that go with nobody the worse. `left` is what a rollback took out of a fork ([`Made::left`]).
/// A kind held keeps its own entry, which may read a field of another: looked at again until no more are held.
fn judge<'a>(
    world: &'a BTreeMap<String, (PathBuf, Json)>,
    release: &BTreeMap<String, Json>,
    things: &'a dyn Fn() -> &'a R<Things>,
    left: &BTreeMap<&str, Json>,
    held: &mut BTreeMap<&'a str, Vec<String>>,
    dropped: &mut Vec<String>,
    also: &More,
) -> R<()> {
    loop {
        let keeps = |kind: &str| !release.contains_key(kind) || held.contains_key(kind);
        let of = World {
            things,
            kept: world
                .iter()
                .filter(|(k, _)| keeps(k))
                .map(|(k, (_, e))| (k.as_str(), e))
                .collect(),
            again: true,
            had: false,
        };
        let mut more = Vec::new();
        dropped.clear();
        for (kind, (_, old)) in world.iter().filter(|(k, _)| !keeps(k)) {
            let mut gone = Vec::new();
            let after = left.get(kind.as_str());
            let why = unfit_after(kind, old, after, &release[kind], &of, &mut gone);
            if why.is_empty() {
                dropped.extend(gone);
            } else {
                more.push((kind.clone(), why));
            }
        }
        if more.is_empty() {
            let goes = world
                .iter()
                .filter(|(k, (_, old))| !keeps(k) && release[*k].to_json() != old.to_json())
                .map(|(k, _)| (k.as_str(), &release[k]))
                .collect();
            more = also(&goes)?;
        }
        if more.is_empty() {
            return Ok(());
        }
        for (kind, why) in more {
            if let Some((kind, _)) = world.get_key_value(&kind) {
                held.insert(kind, why);
            }
        }
    }
}

/// What `by` would change in the world at `dir`, from the release's entries under `kinds`.
#[cfg(test)]
fn plan(dir: &Path, kinds: &Path, by: By) -> R<Plan> {
    plan_keeping(dir, kinds, by, false)
}

/// [`plan`]; with `hashes`, a fork keeps every entry whose kind the release's would give another hash (#12025).
fn plan_keeping(dir: &Path, kinds: &Path, by: By, hashes: bool) -> R<Plan> {
    let mut p = Plan::default();
    let meta_path = dir.join("world.json");
    let meta = json::parse(&std::fs::read_to_string(&meta_path).map_err(io(&meta_path))?)?;
    let fork = meta.get("fork") == Some(&Json::Bool(true));
    let mut world = BTreeMap::new();
    if dir.join("entries").is_dir() {
        world_entries(&dir.join("entries"), &mut world)?;
    }
    if world.is_empty() {
        p.kept = Some("no entries");
        return Ok(p);
    }
    let facts =
        std::fs::read_to_string(dir.join("facts.json")).map_err(io(&dir.join("facts.json")))?;
    // The release's entries as the seed would have written them for this world: C13's stand-point repair on its facts.
    let mut release = Vec::new();
    serve::entries(kinds, &mut release)?;
    if release.is_empty() {
        return Err(format!(
            "no souls-entry/1 entries under {}",
            kinds.display()
        ));
    }
    let _ = import_eden::clear_stand_points(&import_eden::load(&facts)?, &mut release);
    let release: BTreeMap<String, Json> = release.into_iter().collect();
    p.offered = release.keys().cloned().collect();
    let read = std::cell::OnceCell::new();
    let things = || read.get_or_init(|| Things::read(dir));
    let mut held: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut left: BTreeMap<&str, Json> = BTreeMap::new();
    // Of a fork, only what it was made with or a release wrote is a release's to change (#10234).
    if fork {
        let made = Made::read(dir)?;
        for (kind, (path, old)) in &world {
            let Some(new) = release.get(kind) else {
                continue;
            };
            let hash = sha256(&std::fs::read(path).map_err(io(path))?);
            let file = name_of(path);
            if new.to_json() == old.to_json() {
                if !made.boot.contains_key(file) && made.changes.by(file, &hash).is_none() {
                    p.same.push((file.to_owned(), hash));
                }
            } else if let Some(why) = made.others(file, &hash, by) {
                held.insert(kind, vec![format!("entries.changed-here: {kind}: {why}")]);
            } else if let Some(entry) = made.left(dir, file, &hash) {
                left.insert(kind, entry);
            }
        }
        p.made = Some(made);
    }
    let header =
        match std::fs::read(dir.join("header")) {
            Ok(bytes) => Some(replica::effects::Header::read(&bytes).map_err(|e| {
                format!("{}: {}: {}", dir.join("header").display(), e.name, e.detail)
            })?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(io(&dir.join("header"))(e)),
        };
    let was = std::cell::OnceCell::new();
    let rehashed = std::cell::RefCell::new(BTreeSet::new());
    let more: &More = &|goes| match fork {
        true => {
            let header = header.as_ref();
            let (kept, all) = repinned(dir, header, &facts, &world, goes, &was, hashes)?;
            *rehashed.borrow_mut() = all;
            Ok(kept)
        }
        false => Ok(Vec::new()),
    };
    judge(
        &world,
        &release,
        &things,
        &left,
        &mut held,
        &mut p.dropped,
        more,
    )?;
    for (kind, (path, old)) in &world {
        match release.get(kind) {
            None => p.own.push(kind.clone()),
            Some(new) if new.to_json() == old.to_json() => p.unchanged += 1,
            Some(new) => {
                if let Some(why) = held.remove(kind.as_str()) {
                    p.held.extend(why);
                    continue;
                }
                p.changes.push(Change {
                    kind: kind.clone(),
                    path: path.clone(),
                    old: old.clone(),
                    new: new.clone(),
                    rehashed: rehashed.borrow().contains(kind),
                });
            }
        }
    }
    // A fork's start takes an extra entry only of a kind its header pins by no revision, nor its activity
    // (`serve`'s fork check): one its facts already make is not added.
    let pinned = |kind: &str| {
        header.as_ref().is_some_and(|h| {
            h.kinds.iter().any(|k| {
                let p = plain(k.as_str());
                p == kind || p.strip_suffix("_activity") == Some(kind)
            })
        })
    };
    // A name without its namespace: a world's own entry of one overrides the library's.
    let bare = |k: &str| k.split_once(':').map_or(k, |(_, n)| n).to_owned();
    let own: Vec<String> = p.own.iter().map(|k| bare(k)).collect();
    for (kind, entry) in release.iter().filter(|(k, _)| !world.contains_key(*k)) {
        if own.contains(&bare(kind)) {
            p.overridden.push(kind.clone());
        } else if fork && pinned(kind) {
            p.in_header.push(kind.clone());
        } else {
            p.added.push((kind.clone(), entry.clone()));
        }
    }
    // The hatch modules the release's changed and added entries name (a world's own entries keep what they had).
    let mut named = BTreeSet::new();
    for entry in p
        .changes
        .iter()
        .map(|c| &c.new)
        .chain(p.added.iter().map(|(_, e)| e))
    {
        named_modules(entry, &mut named);
    }
    let (install, refused) = hatch_modules(&named, &dir.join("hatches"), kinds)?;
    p.hatches = install;
    p.refused.extend(refused);
    if (p.changes.is_empty() && p.added.is_empty()) || !p.refused.is_empty() {
        return Ok(p);
    }
    // The engine's own word: the world built from its facts with the new entries, as its next start builds it, under
    // the header it keeps.
    let Some(header) = header else {
        p.refused.push(
            "entries.header-missing: the world: it keeps no header (seeded before K16), so a start with other \
             entries would rebuild its header and refuse its log"
                .into(),
        );
        return Ok(p);
    };
    let mut candidate: Vec<(String, Json)> = Vec::new();
    serve::entries(&dir.join("entries"), &mut candidate)?;
    for (kind, entry) in candidate.iter_mut() {
        if let Some(c) = p.changes.iter().find(|c| &c.kind == kind) {
            *entry = c.new.clone();
        }
    }
    candidate.extend(p.added.iter().cloned());
    let mut built = match serve::build_with(None, &facts, &candidate) {
        Ok(b) => b,
        Err(e) => {
            p.refused.push(format!(
                "entries.build-refused: the world: with the new entries it would not start: {e}"
            ));
            return Ok(p);
        }
    };
    // The pins a fork's start takes from the kinds text it keeps (#7715) are made too.
    let kept = match fork {
        true => serve::kept_pins(dir, &header, &mut built),
        false => Vec::new(),
    };
    let unknown = serve::adopt(&mut built, header, &serve::owners(dir));
    for pin in unknown {
        if kept.iter().any(|k| k.as_str() == pin) {
            continue;
        }
        let name = plain(&pin);
        // A fork serves only under every pin its header holds (`serve`'s fork check): any left with no definition
        // would stop its start, so the added entries are not staged.
        if fork {
            p.refused.push(format!(
                "entries.kind-unpaired: {name}: the fork's {pin} would have no definition"
            ));
            continue;
        }
        if let Some(kind) = p
            .changes
            .iter()
            .map(|c| &c.kind)
            .chain(p.added.iter().map(|(k, _)| k))
            .find(|k| name == k.as_str() || name == format!("{k}_activity"))
        {
            p.refused.push(format!(
                "entries.kind-unpaired: {kind}: the world's {pin} would have no definition"
            ));
        }
    }
    Ok(p)
}

/// Hatch modules to install: each module's name and the release's file of its hash.
type Install = Vec<(String, PathBuf)>;

/// Every hatch module `v` names (`"hatch": {"module": ...}` at any depth: a form's hatch).
pub(crate) fn named_modules(v: &Json, out: &mut BTreeSet<String>) {
    match v {
        Json::Obj(fields) => {
            for (k, x) in fields {
                if k == "hatch"
                    && let Some(m) = x.get("module").and_then(Json::str)
                {
                    out.insert(m.to_owned());
                }
                named_modules(x, out);
            }
        }
        Json::Arr(xs) => xs.iter().for_each(|x| named_modules(x, out)),
        _ => {}
    }
}

/// Of the modules `named` (`prov-1220<64 hex>`), those the world's hatches folder `have` lacks, each with the file under
/// `kinds` whose SHA-256 it names (every `.wasm` there, as `worldd seed --entries` ships them), checked as a start
/// loads it; and the refusals, by the module's name, of one the release ships no file of that hash for or whose file
/// does not load. Nothing is written.
pub(crate) fn hatch_modules(
    named: &BTreeSet<String>,
    have: &Path,
    kinds: &Path,
) -> R<(Install, Vec<String>)> {
    let mut files = Vec::new();
    serve::wasm_files(kinds, &mut files)?;
    let mut shipped = BTreeMap::new();
    for f in files {
        let bytes = std::fs::read(&f).map_err(io(&f))?;
        shipped.insert(to_hex(&sha256(&bytes)), (f, bytes));
    }
    let (mut install, mut refused) = (Vec::new(), Vec::new());
    for m in named {
        let hex = m
            .strip_prefix("prov-1220")
            .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        let Some(hex) = hex else {
            refused.push(format!(
                "entries.hatch-unshipped: {m}: not a module's name (prov-1220 and its SHA-256)"
            ));
            continue;
        };
        if have.join(format!("1220{hex}.wasm")).is_file() {
            continue;
        }
        let Some((file, bytes)) = shipped.get(hex) else {
            refused.push(format!(
                "entries.hatch-unshipped: {m}: the release ships no module of that hash, so the entry naming it \
                 would refuse every act it runs"
            ));
            continue;
        };
        let mut name = vec![replica::ids::SHA2_256, 32];
        name.extend(sha256(bytes));
        if let Err(r) = replica::hatch::Loaded::load(bytes, &name) {
            refused.push(format!(
                "entries.hatch-refused: {m}: {}: {}: {}",
                file.display(),
                r.name,
                r.detail
            ));
            continue;
        }
        install.push((m.clone(), file.clone()));
    }
    Ok((install, refused))
}

/// Installs `p`'s hatch modules in `<dir>/hatches/`, each as `1220<hex>.wasm` (written beside, then renamed in), owned as
/// the world's entries are. A module is named by its hash, so one installed early changes nothing the world runs before
/// its entries name it.
fn install_hatches(dir: &Path, p: &Plan) -> R<()> {
    if p.hatches.is_empty() {
        return Ok(());
    }
    let meta = std::fs::metadata(dir.join("entries")).map_err(io(&dir.join("entries")))?;
    let at = dir.join("hatches");
    if !at.is_dir() {
        std::fs::create_dir_all(&at).map_err(io(&at))?;
        let _ = std::os::unix::fs::chown(&at, Some(meta.uid()), Some(meta.gid()));
    }
    for (m, file) in &p.hatches {
        let bytes = std::fs::read(file).map_err(io(file))?;
        let hex = m.trim_start_matches("prov-1220");
        if to_hex(&sha256(&bytes)) != hex {
            return Err(format!(
                "{}: changed since the plan: not {m}",
                file.display()
            ));
        }
        let (to, building) = (
            at.join(format!("1220{hex}.wasm")),
            at.join(format!(".1220{hex}.wasm.new")),
        );
        std::fs::write(&building, &bytes).map_err(io(&building))?;
        let _ = std::os::unix::fs::chown(&building, Some(meta.uid()), Some(meta.gid()));
        std::fs::File::open(&building)
            .and_then(|f| f.sync_all())
            .map_err(io(&building))?;
        std::fs::rename(&building, &to).map_err(io(&to))?;
    }
    Ok(())
}

/// An added entry's file in the world's entries, as a seed names it: `<namespace>.<name>.json`.
fn added_file(kind: &str) -> String {
    format!("{}.json", kind.replace(':', "."))
}

/// Copies the folder `from` to `to`, each folder and file with its mode and owned by `uid`:`gid` (as root, the
/// release, the world's account keeps its files; as that account, they already are its).
fn copy_owned(from: &Path, to: &Path, uid: u32, gid: u32) -> R<()> {
    std::fs::create_dir_all(to).map_err(io(to))?;
    let mode = std::fs::metadata(from).map_err(io(from))?.permissions();
    std::fs::set_permissions(to, mode).map_err(io(to))?;
    let _ = std::os::unix::fs::chown(to, Some(uid), Some(gid));
    for e in std::fs::read_dir(from).map_err(io(from))? {
        let e = e.map_err(io(from))?;
        let (p, t) = (e.path(), to.join(e.file_name()));
        if p.is_dir() {
            copy_owned(&p, &t, uid, gid)?;
        } else {
            std::fs::copy(&p, &t).map_err(io(&t))?;
            let _ = std::os::unix::fs::chown(&t, Some(uid), Some(gid));
        }
    }
    Ok(())
}

/// `<folder>/<name>` with `bytes`, on the disk and `own`ed before it has its name. `at` is told each step done.
fn write_whole(
    folder: &Path,
    name: &str,
    bytes: &[u8],
    own: &dyn Fn(&Path),
    at: &mut dyn FnMut(&str),
) -> R<()> {
    let building = folder.join(format!(".{name}.new"));
    std::fs::write(&building, bytes).map_err(io(&building))?;
    own(&building);
    std::fs::File::open(&building)
        .and_then(|f| f.sync_all())
        .map_err(io(&building))?;
    at("written");
    std::fs::rename(&building, folder.join(name)).map_err(io(&building))?;
    at("in place");
    Ok(())
}

/// Before a fork's entries change (#10234): each entry `boot` names that `p` changes, as the world was made with it, in
/// `<dir>/`[`ENTRIES_MADE`], then the hash of what `p` puts there, by whom. Each file is written beside and renamed in,
/// the hashes last, and nothing is taken away, so a kill leaves the world's entries right by what was there or is.
/// Nothing to say, nothing written. `at` is told each step done (the tests look at what a kill there leaves).
fn keep_made(dir: &Path, p: &Plan, by: By, at: &mut dyn FnMut(&str)) -> R<()> {
    let Some(made) = &p.made else {
        return Ok(());
    };
    let same = p.same.iter().filter(|_| by == By::Release);
    if p.changes.is_empty() && p.added.is_empty() && same.clone().next().is_none() {
        return Ok(());
    }
    let live = dir.join("entries");
    let owner = std::fs::metadata(&live).map_err(io(&live))?;
    let own = |at: &Path| {
        let _ = std::os::unix::fs::chown(at, Some(owner.uid()), Some(owner.gid()));
    };
    let folder = dir.join(ENTRIES_MADE);
    if !folder.is_dir() {
        std::fs::create_dir(&folder).map_err(io(&folder))?;
        own(&folder);
    }
    at("folder");
    let mut write = |name: &str, bytes: &[u8]| write_whole(&folder, name, bytes, &own, at);
    let mut changes = made.changes.clone();
    for c in &p.changes {
        let file = name_of(&c.path);
        let now = std::fs::read(&c.path).map_err(io(&c.path))?;
        if made.boot.get(file).is_some_and(|h| *h == sha256(&now)) {
            write(file, &now)?;
        }
        changes.add(file, &sha256(c.new.to_json().as_bytes()), by);
    }
    for (kind, entry) in &p.added {
        let text = entry.to_json();
        changes.add(&added_file(kind), &sha256(text.as_bytes()), by);
    }
    for (file, hash) in same {
        changes.add(file, hash, By::Release);
    }
    write(Changes::FILE, changes.text().as_bytes())?;
    for on in [folder.as_path(), dir] {
        std::fs::File::open(on)
            .and_then(|f| f.sync_all())
            .map_err(io(on))?;
    }
    Ok(())
}

/// The world's whole entries with `p`'s changes, as `<dir>/entries.next`: built beside it, then renamed in.
fn stage(dir: &Path, p: &Plan) -> R<PathBuf> {
    let (live, next) = (dir.join("entries"), dir.join(ENTRIES_NEXT));
    let building = dir.join(format!(".{ENTRIES_NEXT}.new"));
    let meta = std::fs::metadata(&live).map_err(io(&live))?;
    let _ = std::fs::remove_dir_all(&building);
    copy_owned(&live, &building, meta.uid(), meta.gid())?;
    for c in &p.changes {
        let at = building.join(c.path.strip_prefix(&live).map_err(|e| e.to_string())?);
        // Over the copy: its mode and owner stay the world's file's.
        std::fs::write(&at, c.new.to_json()).map_err(io(&at))?;
        std::fs::File::open(&at)
            .and_then(|f| f.sync_all())
            .map_err(io(&at))?;
    }
    for (kind, entry) in &p.added {
        let at = building.join(added_file(kind));
        std::fs::write(&at, entry.to_json()).map_err(io(&at))?;
        let _ = std::os::unix::fs::chown(&at, Some(meta.uid()), Some(meta.gid()));
        std::fs::File::open(&at)
            .and_then(|f| f.sync_all())
            .map_err(io(&at))?;
    }
    let _ = std::fs::remove_dir_all(&next);
    std::fs::rename(&building, &next).map_err(io(&next))?;
    Ok(next)
}

/// Every file and folder under `at`, on the disk.
fn sync_all(at: &Path) -> R<()> {
    if at.is_dir() {
        for e in std::fs::read_dir(at).map_err(io(at))? {
            sync_all(&e.map_err(io(at))?.path())?;
        }
    }
    std::fs::File::open(at)
        .and_then(|f| f.sync_all())
        .map_err(io(at))
}

/// The lock a `take` holds from before it stages to its end, in the world's folder, so that any two of one world see
/// each other whatever account or temporary folder each has. The file stays.
const TAKE_LOCK: &str = "entries.take.lock";

/// `supervisor::deploy::exchange`, a file system that has none refused by name.
fn exchange(a: &Path, b: &Path) -> R<()> {
    use supervisor::deploy::no_exchange;
    supervisor::deploy::exchange(a, b).map_err(|e| {
        if no_exchange(&e) {
            format!(
                "entries.no-exchange: this disk cannot swap two folders in one step ({e}); nothing was moved"
            )
        } else {
            format!("{}: {e}", a.display())
        }
    })
}

/// Puts the staged entries in place of the world's, which are kept as [`ENTRIES_BEFORE`]. Unlike the
/// deploy's `supervisor::deploy::swap_entries`, the old ones are copied to [`ENTRIES_BEFORE`] first, so a run again after
/// a kill, which stages anew, never drops the only copy of them; then the two folders change places in one step
/// ([`exchange`]), so `entries/` is the old set or the new, whole, at every moment. One that fails leaves both as they
/// were: an earlier [`ENTRIES_BEFORE`] is itself exchanged for the copy, and back. `at` is told each step done (the
/// tests look at what a kill there would leave).
pub(crate) fn put_in_place(dir: &Path, at: &mut dyn FnMut(&str)) -> R<()> {
    let (live, next, before) = (
        dir.join("entries"),
        dir.join(ENTRIES_NEXT),
        dir.join(ENTRIES_BEFORE),
    );
    let building = dir.join(format!(".{ENTRIES_BEFORE}.new"));
    let meta = std::fs::metadata(&live).map_err(io(&live))?;
    let _ = std::fs::remove_dir_all(&building);
    copy_owned(&live, &building, meta.uid(), meta.gid())?;
    sync_all(&building)?;
    sync_all(&next)?;
    at("copied");
    let earlier = before.exists();
    if earlier {
        exchange(&building, &before)?;
    } else {
        std::fs::rename(&building, &before).map_err(io(&before))?;
    }
    at("kept");
    exchange(&live, &next).inspect_err(|_| {
        let _ = match earlier {
            true => exchange(&building, &before),
            false => std::fs::remove_dir_all(&before).map_err(io(&before)),
        };
    })?;
    at("exchanged");
    // The new entries are the world's: nothing after this undoes them. What came out is in `entries.before` already.
    let _ = std::fs::remove_dir_all(&next);
    let _ = std::fs::remove_dir_all(&building);
    at("cleaned");
    let _ = std::fs::File::open(dir).and_then(|f| f.sync_all());
    Ok(())
}

/// Whether `dir` is a world of a hosting machine: under its worlds' folder (`$WORLDS_ROOT`, as the launcher and the
/// deploy read it).
fn hosted(dir: &Path) -> bool {
    [
        std::env::var_os("WORLDS_ROOT").map(PathBuf::from),
        Some("/var/lib/souls/worlds".into()),
    ]
    .into_iter()
    .flatten()
    .filter_map(|root| std::fs::canonicalize(root).ok())
    .any(|root| dir.starts_with(root))
}

/// A folder of this account alone, outside the world's, for the rehearsal's copy of the world: the same one for the
/// same world, its path short (a Unix socket's holds 104 bytes on macOS).
fn room(world: &Path) -> R<PathBuf> {
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::DirBuilderExt as _;
    let name = to_hex(&sha256(world.as_os_str().as_bytes()));
    let at = std::env::temp_dir().join(format!("souls-take-{}", &name[..12]));
    match std::fs::DirBuilder::new().mode(0o700).create(&at) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            // An interrupted run's. Another account's is not used: it would read this world.
            let m = std::fs::symlink_metadata(&at).map_err(io(&at))?;
            if !m.is_dir()
                || m.mode() & 0o077 != 0
                || m.uid() != rustix::process::geteuid().as_raw()
            {
                return Err(format!("{}: not this account's own folder", at.display()));
            }
        }
        r => r.map_err(io(&at))?,
    }
    Ok(at)
}

/// The deploy's rehearsal of the world at `dir` with what is staged, by this build, in `room`. A refusal ends with the
/// last the copy said.
fn rehearsed(dir: &Path, room: &Path, within: Option<u64>, probe: &mut Probe) -> R<Rehearsal> {
    let build = std::env::current_exe().map_err(|e| format!("rehearsal.no-start: {e}"))?;
    let within = within.map(|s| format!("Environment=WORLD_START_WITHIN_S={s}"));
    // The deploy's own bounds and window (`v2/tools/ops/src/deploy.rs`). `window` is its watch's: none here.
    let canary = Canary {
        window: std::time::Duration::ZERO,
        start_within: supervisor::deploy::start_within(within.as_deref()),
        answer_within: std::time::Duration::from_secs(2),
        every: std::time::Duration::from_millis(500),
    };
    let scratch = room.join("w");
    rehearse(&build, dir, &scratch, 200, &canary, probe)
        .map_err(|why| with_last_said(why, &scratch))
}

/// `worldd entries take`: stage, rehearse, put in place (the module's notes).
fn take(dir: &Path, world: &str, kinds: &Path, within: Option<u64>) -> i32 {
    let refused = |why: &str| {
        let (name, why) = why.split_once(": ").unwrap_or((why, ""));
        println!("refused: {name}: {world}: {why}");
        3
    };
    let whole = match std::fs::canonicalize(dir) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("worldd entries: {world}: {}: {e}", dir.display());
            return 1;
        }
    };
    if hosted(&whole) {
        return refused(
            "entries.hosted: a world of a hosting machine takes its entries with its deploy; nothing changed",
        );
    }
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(TAKE_LOCK));
    // Held to the end of this function.
    let _lock = match lock {
        Ok(f) if f.try_lock().is_ok() => f,
        Ok(_) => {
            return refused(
                "entries.busy: another `worldd entries take` of this world is running; this one changed nothing",
            );
        }
        Err(e) => return refused(&format!("entries.not-written: {TAKE_LOCK}: {e}")),
    };
    let (room, mut probe) = match room(&whole).and_then(|at| {
        let probe = Probe::operator(&at.join("take.probe"))?;
        Ok((at, probe))
    }) {
        Ok(r) => r,
        Err(why) if why.starts_with("canary.") => return refused(&why),
        Err(why) => return refused(&format!("rehearsal.scratch: {why}")),
    };
    let mut left = Left::default();
    let had_hatches = dir.join("hatches").is_dir();
    let mut code = plan_or_stage("take", dir, world, kinds, false, &mut left);
    let staged = code == 0 && dir.join(ENTRIES_NEXT).is_dir();
    if staged {
        println!(
            "entries: {world}: rehearsing on a copy of the world; its own folder is only read"
        );
        code = match rehearsed(dir, &room, within, &mut probe) {
            Ok(r) => {
                println!(
                    "entries: {world}: rehearsed: {} records copied, {} recorded intents fed, {} named ends",
                    r.copied, r.fed, r.ended
                );
                match put_in_place(dir, &mut |_| {}) {
                    Ok(()) => 0,
                    Err(why) if why.starts_with("entries.") => refused(&why),
                    Err(why) => refused(&format!("entries.not-written: {why}")),
                }
            }
            Err(why) => refused(&why),
        };
    }
    drop(probe);
    let _ = std::fs::remove_dir_all(&room);
    if code == 0 && !left.offered.is_empty() {
        Kept::read(dir).with(left.kept, &left.offered).write(dir);
    }
    if code != 0 {
        let _ = std::fs::remove_dir_all(dir.join(ENTRIES_NEXT));
        let _ = std::fs::remove_dir_all(dir.join(format!(".{ENTRIES_BEFORE}.new")));
        for file in &left.installed {
            let _ = std::fs::remove_file(file);
        }
        if !had_hatches {
            // Only one this run made, and only when it is empty.
            let _ = std::fs::remove_dir(dir.join("hatches"));
        }
        println!(
            "entries: {world}: not taken: the world keeps its own entries. Correct what is named above, or leave it out \
             of {}, and run this again",
            kinds.display()
        );
    } else if staged {
        println!(
            "entries: {world}: taken; the entries before are in {ENTRIES_BEFORE}. Now stop the world and start it again: \
             it reads its entries at its start. Until then it runs on the entries it had, while its clients are given \
             the new ones, so it refuses what is new in them: placing a new kind, edit.kind-unknown; a new form, \
             form-unknown"
        );
    } else {
        println!(
            "entries: {world}: nothing to take: the world's folder has them already, or keeps its own (above). A world \
             not started since they came serves them from its next start"
        );
    }
    code
}

/// `worldd entries plan|stage|take --dir <world> --kinds <dir>`.
pub fn run(args: &[String]) -> i32 {
    let usage = "usage: worldd entries plan|stage|take --dir <world folder> --kinds <a folder of entries> \
                 [--keep-hashes, stage's: a world made from a template keeps each entry whose kind would get \
                 another hash] [--start-within-s <n>, take's bound on the copy's start, 120]";
    // A world going back to an older build (#9512).
    match args.get(2).map(String::as_str) {
        Some("back") => return back::run(args),
        Some("unread") => return back::unread(args),
        _ => {}
    }
    let within = arg(args, "--start-within-s").map(|s| s.parse::<u64>());
    let (
        Some(act @ ("plan" | "stage" | "take")),
        Some(dir),
        Some(kinds),
        None | Some(Ok(1..=3600)),
    ) = (
        args.get(2).map(String::as_str),
        arg(args, "--dir"),
        arg(args, "--kinds"),
        &within,
    )
    else {
        eprintln!("{usage}");
        return 2;
    };
    let (dir, kinds) = (Path::new(dir), Path::new(kinds));
    let world = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("world")
        .to_owned();
    if act == "take" {
        return take(dir, &world, kinds, within.and_then(Result::ok));
    }
    let mut left = Left::default();
    let hashes = act == "stage" && args.iter().any(|a| a == "--keep-hashes");
    let code = plan_or_stage(act, dir, &world, kinds, hashes, &mut left);
    // A release offers every library entry, so its list replaces the last one whole.
    if act == "stage" && code == 0 && !left.offered.is_empty() {
        left.kept.write(dir);
    }
    code
}

/// What [`plan_or_stage`] leaves for its caller.
#[derive(Default)]
struct Left {
    /// The hatch files it installed.
    installed: Vec<PathBuf>,
    /// The kinds the folder has an entry of; none when nothing was planned.
    offered: BTreeSet<String>,
    /// Those the world keeps its own entry of.
    kept: Kept,
}

/// What an operator is to know of plan `p` before the release: of each kind held, whether that ends by itself, and
/// which things the page draws by the release's library while the world goes by its own entry; and of each kind that
/// changes, which things keep a place where it was.
fn foreseen(dir: &Path, p: &Plan) -> Vec<String> {
    let mut why: BTreeMap<&str, Vec<&String>> = BTreeMap::new();
    for h in &p.held {
        if let Some(kind) = h.split(": ").nth(1) {
            why.entry(kind).or_default().push(h);
        }
    }
    let moved: Vec<(&str, Vec<&str>)> = p.changes.iter().map(|c| (&*c.kind, moved(c))).collect();
    let moved: Vec<_> = moved.into_iter().filter(|(_, s)| !s.is_empty()).collect();
    if why.is_empty() && moved.is_empty() {
        return Vec::new();
    }
    let things = match Things::read(dir) {
        Ok(t) => t,
        Err(e) => return vec![format!("which things it is about is not known: {e}")],
    };
    let ids = |of: Vec<Id>| of.into_iter().map(show).collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for (kind, why) in why {
        let ends = match why.iter().all(|w| passes(w)) {
            true => "waits until who is named above is gone; the next release after that brings it",
            false => {
                "stays as it is with every release, until somebody changes what is named above"
            }
        };
        let of = things.of(kind);
        let of = match of.len() {
            0 => "the world has none".to_owned(),
            n => format!(
                "page and world differ for {n} of it until then: {}",
                ids(of.to_vec())
            ),
        };
        out.push(format!("{kind} {ends}; {of}"));
    }
    for (kind, slots) in moved {
        let old = obj(
            p.changes
                .iter()
                .find(|c| c.kind == kind)
                .map_or(&Json::Null, |c| &c.old),
            "slots",
        );
        let mut of = BTreeSet::new();
        for ((slot, _), n) in old.iter().zip(1_u64..) {
            if slots.contains(&slot.as_str()) {
                let users = things.users(kind, n).iter();
                of.extend(users.filter(|u| u.how == Use::Listed).map(|u| u.on));
            }
        }
        if !of.is_empty() {
            out.push(format!(
                "{kind}: {} moved: these keep the old place until put down again: {}",
                slots.join(", "),
                ids(of.into_iter().collect())
            ));
        }
    }
    out
}

/// The places for things that change `c` puts elsewhere on its kind.
fn moved(c: &Change) -> Vec<&str> {
    let new = obj(&c.new, "slots");
    let body = |s: &Json| s.get("admits").and_then(Json::str) == Some("body");
    let elsewhere = |slot: &str, was: &Json| {
        let now = new.iter().find(|(s, _)| s == slot);
        now.is_some_and(|(_, now)| {
            let at = |s: &Json| s.get("at_mm").map(Json::to_json);
            at(was) != at(now)
        })
    };
    obj(&c.old, "slots")
        .iter()
        .filter(|(slot, was)| !body(was) && elsewhere(slot, was))
        .map(|(slot, _)| slot.as_str())
        .collect()
}

/// The end of a change's line whose kind gets another hash: the release's move reads it (`release.sh`, #12025).
const REHASHED: &str = "; its kind gets another hash";

/// `plan`, or `stage` (for the deploy, or for [`take`]), its lines printed and its exit code. `hashes`: [`plan_keeping`].
fn plan_or_stage(
    act: &str,
    dir: &Path,
    world: &str,
    kinds: &Path,
    hashes: bool,
    left: &mut Left,
) -> i32 {
    // A stage replaces what an earlier one left: only this release's entries go with this release's deploy.
    // After a deploy killed as it swapped the entries, that may be the world's own set: it gets its name first (#9483).
    if act != "plan" {
        match settle_entries(dir) {
            Ok(Some(s)) if s.forward => println!(
                "entries: {world}: an earlier deploy was killed as it swapped them: the release's are in; the world's \
                 own kept in {ENTRIES_BEFORE}"
            ),
            Ok(_) => {}
            Err(why) => {
                let (name, why) = why.split_once(": ").unwrap_or((&why, ""));
                println!("refused: {name}: {world}: {why}");
                return 3;
            }
        }
        let _ = std::fs::remove_dir_all(dir.join(ENTRIES_NEXT));
        for line in again::said(dir) {
            println!("entries: {world}: never started on the entries it has: {line}");
        }
    }
    let by = match act {
        "take" => By::Taken,
        _ => By::Release,
    };
    let p = match plan_keeping(dir, kinds, by, hashes) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("worldd entries: {world}: {e}");
            return 1;
        }
    };
    if let Some(why) = p.kept {
        println!("entries: {world}: kept: {why}");
        return 0;
    }
    left.offered.clone_from(&p.offered);
    left.kept = Kept::of(&p.held);
    for c in &p.changes {
        println!(
            "entries: {world}: change {} {}..{} ({}){}",
            c.kind,
            rev(&c.old),
            rev(&c.new),
            name_of(&c.path),
            if c.rehashed { REHASHED } else { "" }
        );
        for said in told(&c.kind, &c.old, &c.new) {
            println!("entries: {world}: {said}");
        }
    }
    if !p.own.is_empty() {
        println!(
            "entries: {world}: the world's own, not in the release, kept: {}",
            p.own.join(" ")
        );
    }
    for (kind, entry) in &p.added {
        println!(
            "entries: {world}: add {kind} {} ({})",
            rev(entry),
            added_file(kind)
        );
    }
    for (m, file) in &p.hatches {
        println!("entries: {world}: hatch {m} ({})", name_of(file));
    }
    if !p.overridden.is_empty() {
        println!(
            "entries: {world}: the world's own entry of the same name overrides, not added: {}",
            p.overridden.join(" ")
        );
    }
    if !p.in_header.is_empty() {
        println!(
            "entries: {world}: the fork's header pins them already, not added: {}",
            p.in_header.join(" ")
        );
    }
    for f in &p.dropped {
        println!("entries: {world}: state field gone, {f}");
    }
    for h in &p.held {
        let (name, why) = h.split_once(": ").unwrap_or((h, ""));
        println!("kept: {name}: {world}: {why}");
    }
    let held: std::collections::BTreeSet<&str> =
        p.held.iter().filter_map(|h| h.split(": ").nth(1)).collect();
    if !held.is_empty() {
        println!(
            "entries: {world}: {} kept as they are: the release's change of each does not fit this world (above)",
            held.len()
        );
    }
    if act == "plan" {
        for line in foreseen(dir, &p) {
            println!("entries: {world}: {line}");
        }
    }
    if !p.refused.is_empty() {
        for r in &p.refused {
            let (name, why) = r.split_once(": ").unwrap_or((r, ""));
            println!("refused: {name}: {world}: {why}");
        }
        println!(
            "entries: {world}: refused, nothing changed ({} would change, {} would be added, {} unchanged)",
            p.changes.len(),
            p.added.len(),
            p.unchanged
        );
        return 3;
    }
    if act != "plan" && !p.hatches.is_empty() {
        left.installed.extend(p.hatches.iter().map(|(m, _)| {
            let hex = m.trim_start_matches("prov-1220");
            dir.join("hatches").join(format!("1220{hex}.wasm"))
        }));
        if let Err(e) = install_hatches(dir, &p) {
            eprintln!("worldd entries: {world}: hatch modules not installed: {e}");
            return 1;
        }
        println!(
            "entries: {world}: {} hatch modules installed in hatches",
            p.hatches.len()
        );
    }
    if act != "plan"
        && let Err(e) = keep_made(dir, &p, by, &mut |_| {})
    {
        eprintln!("worldd entries: {world}: not staged: {ENTRIES_MADE}: {e}");
        return 1;
    }
    if act == "plan" || (p.changes.is_empty() && p.added.is_empty()) {
        println!(
            "entries: {world}: {} would change, {} would be added, {} unchanged ({})",
            p.changes.len(),
            p.added.len(),
            p.unchanged,
            if act == "plan" {
                "plan: nothing changed"
            } else {
                "nothing to stage"
            }
        );
        return 0;
    }
    match stage(dir, &p) {
        Ok(next) => {
            println!(
                "entries: {world}: {} changed and {} added staged, {} unchanged, in {}{}",
                p.changes.len(),
                p.added.len(),
                p.unchanged,
                next.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(ENTRIES_NEXT),
                if act == "stage" {
                    " (the deploy swaps them in at its restart)"
                } else {
                    ""
                }
            );
            0
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(dir.join(ENTRIES_NEXT));
            eprintln!("worldd entries: {world}: not staged: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The chess table's entry and its move check as the release ships them (#7333).
    fn chess() -> (Json, Vec<u8>) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/games");
        let entry =
            json::parse(&std::fs::read_to_string(root.join("chess_table.json")).unwrap()).unwrap();
        (entry, std::fs::read(root.join("chess_move.wasm")).unwrap())
    }

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("entries-hatch-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("kinds")).unwrap();
        std::fs::create_dir_all(d.join("world/entries")).unwrap();
        d
    }

    /// A thing or an activity of `kind`.
    fn node(kind: &str, fields: &[(u64, Cbor)]) -> replica::effects::NodeState {
        replica::effects::NodeState {
            kind: Name::new(&format!("{kind}@00")).unwrap(),
            parent: None,
            slot: None,
            audience: replica::world_model::Audience::Everyone,
            fields: fields.iter().cloned().collect::<BTreeMap<_, _>>().into(),
            place: None,
            motion: None,
        }
    }

    fn id(n: u64) -> Id {
        Id::new(replica::ids::Scope([7; 16]), n).unwrap()
    }

    /// What is read of a world with these nodes, numbered from 1.
    fn world_of(nodes: Vec<replica::effects::NodeState>) -> R<Things> {
        let nodes = (1..).map(id).zip(nodes).collect();
        let mut out = Things::default();
        out.add_all(&nodes, &BTreeMap::new(), [].iter());
        Ok(out)
    }

    /// An `a:b` with an open activity, one member of it as `diner`.
    fn dining() -> Things {
        let word = |w: &str| Cbor::Text(Name::new(w).unwrap());
        let row = Cbor::Array(vec![word("a:diner"), id(9).to_value()]);
        let members = Cbor::Array(vec![row]);
        let open = node("a:b_activity", &[(replica::activity::F_MEMBERS, members)]);
        world_of(vec![node("a:b", &[]), open]).unwrap()
    }

    /// Why `a:b`'s entry of `old` may not give way to that of `new` among `things`.
    fn keeps(things: &R<Things>, old: &str, new: &str) -> Vec<String> {
        let (old, new) = (of_thing(old.into()), of_thing(new.into()));
        let world = World {
            things: &|| things,
            kept: Vec::new(),
            again: true,
            had: false,
        };
        unfit("a:b", &old, &new, &world, &mut Vec::new())
    }

    /// The entry of a thing with the sections `inner`.
    fn of_thing(inner: String) -> Json {
        json::parse(&format!(r#"{{"owner": "thing", {inner}}}"#)).unwrap()
    }

    /// Each use of a slot that goes, and each that does not count.
    #[test]
    fn a_slot_that_goes_is_held_by_whoever_uses_it() {
        let slots = |admits: &str| {
            format!(
                r#""slots": {{"one": {{"admits": "{admits}"}}, "two": {{"admits": "{admits}"}}}}"#
            )
        };
        let less = |admits: &str| format!(r#""slots": {{"one": {{"admits": "{admits}"}}}}"#);
        let why = |nodes: Vec<_>, admits: &str| {
            keeps(&world_of(nodes), &slots(admits), &less(admits)).concat()
        };
        let stand = || node("a:b", &[]);
        let into = |slot: u64| replica::effects::NodeState {
            parent: Some(id(1)),
            slot: Some(slot),
            ..node("a:small", &[])
        };
        assert_eq!(why(vec![stand()], "things"), "");
        assert_eq!(
            why(vec![stand(), into(1)], "things"),
            "",
            "in the one that stays"
        );
        let said = why(vec![stand(), into(2)], "things");
        assert!(said.starts_with("entries.slot-removed: a:b: slot two is gone, and "));
        assert!(said.contains("(a:small) is in it at "), "{said}");
        // An open crew carries its load there.
        let goal = Cbor::Array(vec![id(1).to_value(), Cbor::Uint(2)]);
        let crew = node("a:crew", &[(sim::activity::carry::F_GOAL, goal)]);
        let said = why(vec![stand(), crew], "things");
        assert!(said.contains("carries its load to it at "), "{said}");
        // A list of the thing's own places counts for things, never for a seat: where a body sits, the entry says.
        let list = Cbor::Array(vec![Cbor::Array(vec![Cbor::Uint(2)])]);
        let listed = || node("a:b", &[(sim::ground::scene::F_SLOTS, list.clone())]);
        let said = why(vec![listed()], "things");
        assert!(
            said.contains("stands with a list of its own places"),
            "{said}"
        );
        assert!(!passes(&said), "no waiting ends that");
        assert_eq!(why(vec![listed()], "body"), "");
        // Who cannot be asked is taken to use it.
        let unread = Err("no log".to_owned());
        let said = keeps(&unread, &slots("body"), &less("body")).concat();
        assert!(
            said.contains("not read: no log") && !passes(&said),
            "{said}"
        );
        // Nor is it asked for a rollback, whose start does not ask again.
        let (old, new) = [slots("body"), less("body")].map(of_thing).into();
        let world = World {
            things: &|| unreachable!("the world is not read"),
            kept: Vec::new(),
            again: false,
            had: false,
        };
        let said = unfit("a:b", &old, &new, &world, &mut Vec::new()).concat();
        assert!(
            said.ends_with("somebody may use it until the restart"),
            "{said}"
        );
    }

    /// A slot that takes less is held by what is over or of another kind, not by what still fits.
    #[test]
    fn a_slot_that_takes_less_is_held_by_what_no_longer_fits() {
        let into = |kind: &str| replica::effects::NodeState {
            parent: Some(id(1)),
            slot: Some(1),
            ..node(kind, &[])
        };
        let slot = |rest: &str| format!(r#""slots": {{"one": {{"admits": "things", {rest}}}}}"#);
        let two = world_of(vec![node("a:b", &[]), into("a:small"), into("a:small")]);
        let why = |old: &str, new: &str| keeps(&two, &slot(old), &slot(new)).concat();
        assert_eq!(why(r#""most": 4"#, r#""most": 2"#), "");
        let said = why(r#""most": 4"#, r#""most": 1"#);
        assert!(
            said.starts_with("entries.slot-narrowed: a:b: slot one holds at most 1, was 4, and ")
        );
        let kinds = r#""kinds": ["a:small", "a:large"]"#;
        assert_eq!(why(kinds, r#""kinds": ["a:small"]"#), "");
        assert!(why(kinds, r#""kinds": ["a:large"]"#).contains("admits fewer kinds, and "));
        assert!(!why(r#""fits_mm": [90, 90]"#, r#""fits_mm": [80, 90]"#).is_empty());
    }

    /// A role that goes is held by who has it, a value and a range by a thing with one that goes.
    #[test]
    fn a_role_and_a_value_that_go_are_held_by_who_has_them() {
        let roles = r#""roles": {"cook": {"most": 1}, "diner": {"most": 4}}"#;
        let (cook, diner) = (
            r#""roles": {"cook": {"most": 1}}"#,
            r#""roles": {"diner": {"most": 4}}"#,
        );
        assert_eq!(keeps(&Ok(Things::default()), roles, cook).concat(), "");
        assert_eq!(
            keeps(&Ok(dining()), roles, diner).concat(),
            "",
            "nobody cooks"
        );
        let said = keeps(&Ok(dining()), roles, cook).concat();
        assert!(
            said.starts_with("entries.role-removed: a:b: role diner is gone, and "),
            "{said}"
        );

        let state = |of: &str| format!(r#""state": {{"level": {{"n": 62, {of}}}}}"#);
        let has = |v: Cbor| world_of(vec![node("a:b", &[(62, v)])]);
        let word = |w: &str| Cbor::Text(Name::new(w).unwrap());
        let (more, less) = (
            state(r#""type": "enum", "values": ["low", "high"]"#),
            state(r#""type": "enum", "values": ["low"]"#),
        );
        assert_eq!(keeps(&has(word("low")), &more, &less).concat(), "");
        let said = keeps(&has(word("high")), &more, &less).concat();
        assert!(
            said.starts_with("entries.state-value-removed: a:b: "),
            "{said}"
        );
        let (wide, narrow) = (
            state(r#""type": "int", "min": 0, "max": 9"#),
            state(r#""type": "int", "min": 0, "max": 5"#),
        );
        assert_eq!(keeps(&has(Cbor::Uint(5)), &wide, &narrow).concat(), "");
        let said = keeps(&has(Cbor::Uint(6)), &wide, &narrow).concat();
        assert!(said.starts_with("entries.state-narrowed: a:b: "), "{said}");
    }

    /// #7412: a field gone holds the entry where that cannot be told: the world does not read, the field has no number, or
    /// it is a body's.
    #[test]
    fn i7412_a_field_that_is_gone_holds_where_the_world_cannot_tell() {
        let of = |text: &str| json::parse(text).unwrap();
        let (unread, empty) = (Err("no log".to_owned()), Ok(Things::default()));
        let why = |things: &R<Things>, entry: &str, field: &str| {
            let old = of(&format!(r#"{{{entry}, "state": {{"gone": {field}}}}}"#));
            let new = of(&format!("{{{entry}}}"));
            let world = World {
                things: &|| things,
                kept: Vec::new(),
                again: true,
                had: false,
            };
            let mut dropped = Vec::new();
            let why = unfit("a:b", &old, &new, &world, &mut dropped);
            assert_eq!(why.len() + dropped.len(), 1);
            why.concat()
        };
        let (thing, family) = (r#""owner": "thing""#, r#""owner": "family""#);
        let numbered = r#"{"n": 62, "type": "int", "audience": {"rule": "everyone"}}"#;
        assert_eq!(why(&empty, thing, numbered), "");
        let said = why(&unread, thing, numbered);
        assert!(said.starts_with("entries.state-removed: a:b: "), "{said}");
        assert!(said.contains("not read: no log"), "{said}");
        assert!(!why(&empty, thing, r#"{"type": "int"}"#).is_empty());
        assert!(!why(&empty, family, numbered).is_empty());
        let said = why(&empty, thing, r#"{"n": 62, "type": "int"}"#);
        assert!(said.contains("not everyone"), "{said}");
        // One with roles only while an activity of it is open.
        let meal = r#""owner": "thing", "roles": {"diner": {"most": 4}}"#;
        assert_eq!(why(&empty, meal, numbered), "");
        let said = why(&Ok(dining()), meal, numbered);
        assert!(said.contains("is open"), "{said}");
    }

    /// #7412: a new field never reads what a thing kept under its number from an entry before the last.
    #[test]
    fn i7412_a_new_field_waits_while_a_thing_has_a_value_under_its_number() {
        let of = |text: &str| json::parse(text).unwrap();
        let (unread, empty) = (Err("no log".to_owned()), Ok(Things::default()));
        let mut one = Things::default();
        one.add(
            id(1),
            "a:b@00",
            &BTreeMap::from([(62, replica::encode::Value::Uint(7))]),
        );
        let one = Ok(one);
        let old = of(r#"{"owner": "thing", "state": {"level": {"n": 28, "type": "int"}}}"#);
        let why = |things: &R<Things>, n: u64| {
            let new = of(&format!(
                r#"{{"owner": "thing", "state": {{"level": {{"n": 28, "type": "int"}}, "tilt": {{"n": {n}, "type": "int"}}}}}}"#
            ));
            let world = World {
                things: &|| things,
                kept: Vec::new(),
                again: true,
                had: false,
            };
            unfit("a:b", &old, &new, &world, &mut Vec::new()).concat()
        };
        assert_eq!(why(&empty, 62), "");
        assert_eq!(why(&one, 63), "");
        let said = why(&one, 62);
        assert!(
            said.starts_with("entries.state-number-held: a:b: "),
            "{said}"
        );
        assert!(said.contains("1 thing of this kind"), "{said}");
        assert!(why(&unread, 62).contains("not read: no log"));

        // The number of a field gone in the same change: its values are no values of the new one (#12205).
        let gone = |things: &R<Things>| {
            let of = |field: &str| {
                json::parse(&format!(
                    r#"{{"owner": "thing", "state": {{"{field}": {{"n": 62, "type": "int", "audience": {{"rule": "everyone"}}}}}}}}"#
                ))
                .unwrap()
            };
            let world = World {
                things: &|| things,
                kept: Vec::new(),
                again: true,
                had: false,
            };
            unfit("a:b", &of("level"), &of("tilt"), &world, &mut Vec::new()).concat()
        };
        assert_eq!(gone(&empty), "");
        let said = gone(&one);
        assert!(
            said.starts_with("entries.state-number-held: a:b: "),
            "{said}"
        );
        assert!(said.contains("1 thing of this kind"), "{said}");
    }

    /// #12205: a value of a field that goes holds the entry only while somebody is on the thing that has it, or an activity
    /// of the kind is open, and says so as something that ends; else it stays in its thing and the log names both.
    #[test]
    fn i12205_a_value_nobody_uses_does_not_hold_the_entry() {
        let field =
            r#""state": {"gone": {"n": 62, "type": "int", "audience": {"rule": "everyone"}}}"#;
        let asked = |things: &R<Things>, again: bool, more: &str| {
            let old = of_thing(format!("{field}{more}"));
            let new = of_thing(format!(r#""state": {{}}{more}"#));
            let world = World {
                things: &|| things,
                kept: Vec::new(),
                again,
                had: false,
            };
            let mut dropped = Vec::new();
            let why = unfit("a:b", &old, &new, &world, &mut dropped);
            assert_eq!(why.len() + dropped.len(), 1, "one or the other");
            (why.concat(), dropped.concat())
        };
        let has = || node("a:b", &[(62, Cbor::Uint(7))]);
        let on = |kind: &str| replica::effects::NodeState {
            parent: Some(id(1)),
            slot: Some(1),
            ..node(kind, &[])
        };
        let (why, dropped) = asked(&world_of(vec![has()]), true, "");
        assert_eq!(why, "");
        let named = format!(
            "its value stays in 1 thing and nobody reads it any more ({}): a:b: gone",
            show(id(1))
        );
        assert_eq!(dropped, named);
        let five = world_of((0..5).map(|_| has()).collect());
        let (_, dropped) = asked(&five, true, "");
        assert!(dropped.contains("stays in 5 things"), "{dropped}");
        assert!(dropped.contains(" and 2 more)"), "{dropped}");
        // A thing lying on it, or somebody on another one that has no value.
        assert_eq!(asked(&world_of(vec![has(), on("a:small")]), true, "").0, "");
        let other = world_of(vec![node("a:b", &[]), on("souls:body"), has()]);
        assert_eq!(asked(&other, true, "").0, "");
        let (why, _) = asked(&world_of(vec![has(), on("souls:body")]), true, "");
        assert!(
            why.starts_with("entries.state-removed: a:b: state field gone is gone, and "),
            "{why}"
        );
        assert!(
            why.contains("(souls:body) is in it at ") && passes(&why),
            "{why}"
        );
        // An open activity of the kind, whatever has a value.
        let meal = r#", "roles": {"diner": {"most": 4}}"#;
        let (why, _) = asked(&Ok(dining()), true, meal);
        assert!(
            why.contains("is open and may go by it") && passes(&why),
            "{why}"
        );
        // On the way back, whose start does not ask again, any value holds, and no waiting ends the others.
        let (why, _) = asked(&world_of(vec![has()]), false, "");
        assert!(
            why.ends_with("a value of it is in 1 thing") && !passes(&why),
            "{why}"
        );
        let (why, _) = asked(&Err("no log".to_owned()), true, "");
        assert!(why.contains("not read: no log") && !passes(&why), "{why}");
    }

    /// #12205: an entry that comes back on a rollback finds the values it left when it went, but none of a field that the
    /// entry between gave the same number.
    #[test]
    fn i12205_an_entry_that_comes_back_finds_its_own_values_only() {
        let field = |name: &str| {
            of_thing(format!(
                r#""state": {{"{name}": {{"n": 62, "type": "int", "audience": {{"rule": "everyone"}}}}}}"#
            ))
        };
        let one = world_of(vec![node("a:b", &[(62, Cbor::Uint(7))])]);
        let why = |now: &Json, had: bool| {
            let world = World {
                things: &|| &one,
                kept: Vec::new(),
                again: false,
                had,
            };
            unfit("a:b", now, &field("level"), &world, &mut Vec::new()).concat()
        };
        let none = of_thing(r#""state": {}"#.into());
        assert_eq!(why(&none, true), "");
        // One from a library, which the world may never have had.
        let held = "entries.state-number-held: a:b: ";
        assert!(why(&none, false).starts_with(held));
        assert!(why(&field("tilt"), true).contains(held));
    }

    /// #7616: the module an entry names is taken from the release by its hash and installed in the world's hatches
    /// under that hash; one the world has already is not taken again.
    #[test]
    fn i7616_the_module_a_new_entry_names_is_installed_by_its_hash() {
        let (entry, module) = chess();
        let mut named = BTreeSet::new();
        named_modules(&entry, &mut named);
        let hex = to_hex(&sha256(&module));
        assert_eq!(
            named,
            BTreeSet::from([format!("prov-1220{hex}")]),
            "the entry names its module once"
        );
        let d = scratch("ok");
        std::fs::write(d.join("kinds/chess_move.wasm"), &module).unwrap();
        let (install, refused) =
            hatch_modules(&named, &d.join("world/hatches"), &d.join("kinds")).unwrap();
        assert_eq!(refused, Vec::<String>::new());
        assert_eq!(install.len(), 1);
        let p = Plan {
            hatches: install,
            ..Plan::default()
        };
        install_hatches(&d.join("world"), &p).unwrap();
        let at = d.join(format!("world/hatches/1220{hex}.wasm"));
        assert_eq!(
            std::fs::read(&at).unwrap(),
            module,
            "installed under its hash"
        );
        let (again, _) = hatch_modules(&named, &d.join("world/hatches"), &d.join("kinds")).unwrap();
        assert!(
            again.is_empty(),
            "a module the world has is not taken again"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #7616: a release whose module does not hash to the name its entry gives is refused by that name, and nothing is
    /// installed.
    #[test]
    fn i7616_a_module_of_another_hash_is_refused_by_name_and_not_installed() {
        let (entry, mut module) = chess();
        let mut named = BTreeSet::new();
        named_modules(&entry, &mut named);
        let last = module.len() - 1;
        module[last] ^= 0xff;
        let d = scratch("wrong");
        std::fs::write(d.join("kinds/chess_move.wasm"), &module).unwrap();
        let (install, refused) =
            hatch_modules(&named, &d.join("world/hatches"), &d.join("kinds")).unwrap();
        assert!(install.is_empty(), "nothing to install: {install:?}");
        let name = named.iter().next().unwrap();
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(
            refused[0].starts_with(&format!("entries.hatch-unshipped: {name}: ")),
            "{}",
            refused[0]
        );
        assert!(
            !d.join("world/hatches").exists(),
            "no hatches folder written"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #6479: a slot arranged otherwise, or arranged where it was a grid, moves its places under whoever holds them.
    /// #9462: at every step of putting staged entries in place, what a kill there would leave is a whole `entries/`, the
    /// old set until the exchange and the new from then on, never none and never a mix; a staged set that is not
    /// there moves nothing.
    #[test]
    fn i9462_a_kill_at_any_step_leaves_the_old_entries_or_the_new_whole() {
        let d = scratch("take");
        let w = d.join("world");
        let set = |at: &Path, files: &[(&str, &str)]| {
            std::fs::create_dir_all(at.join("sub")).unwrap();
            for (name, text) in files {
                std::fs::write(at.join(name), text).unwrap();
            }
        };
        let read = |at: &Path| -> Vec<(String, String)> {
            let mut out = Vec::new();
            for sub in [at.to_owned(), at.join("sub")] {
                for f in std::fs::read_dir(&sub).unwrap().flatten() {
                    if f.path().is_file() {
                        let name = f.path().strip_prefix(at).unwrap().display().to_string();
                        out.push((name, std::fs::read_to_string(f.path()).unwrap()));
                    }
                }
            }
            out.sort();
            out
        };
        let (live, next) = (w.join("entries"), w.join(ENTRIES_NEXT));
        set(&live, &[("a.json", "old"), ("sub/b.json", "old")]);
        let old = read(&live);
        // An earlier taking's, and one cut off while it copied: neither is mistaken for this one's.
        set(&w.join(ENTRIES_BEFORE), &[("stale.json", "stale")]);
        set(&w.join(".entries.before.new"), &[("half.json", "half")]);
        assert!(put_in_place(&w, &mut |_| {}).is_err(), "nothing is staged");
        assert_eq!(read(&live), old, "so nothing moved");
        let staged = [("a.json", "new"), ("c.json", "new"), ("sub/b.json", "new")];
        set(&next, &staged);
        // An exchange that fails (its other folder gone) puts back the entries kept before.
        let lost = put_in_place(&w, &mut |step| {
            if step == "kept" {
                std::fs::remove_dir_all(&next).unwrap();
            }
        });
        assert!(lost.is_err());
        assert_eq!(read(&live), old);
        assert_eq!(
            read(&w.join(ENTRIES_BEFORE)),
            [("stale.json".to_owned(), "stale".to_owned())],
            "the earlier kept ones"
        );
        set(&next, &staged);
        let new = read(&next);
        let mut steps = Vec::new();
        put_in_place(&w, &mut |step| {
            let want = match step {
                "copied" | "kept" => &old,
                _ => &new,
            };
            assert_eq!(&read(&live), want, "after {step}");
            if step != "copied" {
                assert_eq!(read(&w.join(ENTRIES_BEFORE)), old, "after {step}");
            }
            steps.push(step.to_owned());
        })
        .unwrap();
        assert_eq!(steps, ["copied", "kept", "exchanged", "cleaned"]);
        assert!(!next.exists(), "nothing staged is left");
        assert!(!w.join(".entries.before.new").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_slot_arranged_otherwise_is_narrowed() {
        let slot = |arrange: &str| {
            json::parse(&format!(
                r#"{{"admits": "body", "most": 40, "at_mm": [0, 0, 0]{arrange}}}"#
            ))
            .unwrap()
        };
        let (grid, rows, line) = (
            slot(""),
            slot(r#", "arrange": {"shape": "rows"}"#),
            slot(r#", "arrange": {"shape": "line"}"#),
        );
        let said = |was: &Json, now: &Json| -> Vec<String> {
            let all = slot_narrowed(was, now).into_iter();
            all.map(|(why, _)| why).collect()
        };
        assert!(said(&rows, &rows).is_empty());
        assert_eq!(
            said(&grid, &rows),
            [r#"arranged as a grid, now {"shape":"rows"}"#]
        );
        assert_eq!(said(&rows, &line).len(), 1);
    }

    /// #12096: a place for bodies is held when it has room for fewer of them; the room it states, with no fewer, holds none.
    #[test]
    fn a_place_with_room_for_fewer_bodies_is_narrowed() {
        let wheel = |most: u8, fits: &str| {
            json::parse(&format!(
                r#"{{"points": {{"by": {{"at_mm": [0, 0, 900]}}}}, "geometry": {{"bounds_mm": [9000, 9000, 9000]}},
                "slots": {{"car": {{"admits": "body", "most": {most}, "at_mm": [0, 0, 0], "stand": "by"{fits}}}}}}}"#
            ))
            .unwrap()
        };
        let (none, two) = (wheel(2, ""), wheel(2, r#", "fits_mm": [1680, 1200, 820]"#));
        let slot = |e: &Json| obj(e, "slots")[0].1.clone();
        assert!(slot_narrowed(&slot(&none), &slot(&two)).is_empty());
        let said = |a: &Json, b: &Json| fewer_bodies("a:wheel", a, b, 1).map(|(why, _)| why);
        assert_eq!(said(&none, &two), None);
        assert_eq!(said(&two, &none).unwrap(), "has room for 1, had for 2");
    }

    /// #6802: a fork whose release brings one new kind with no roles and one new group Soul Action takes both. A group
    /// one is a child of the open ground's kind, and that changes no pin the fork's header holds: the rehearsal under
    /// the fork's header leaves none of them with no definition, and nothing is refused.
    #[test]
    fn a_fork_takes_a_new_kind_and_a_new_group_soul_action() {
        let d = std::env::temp_dir().join(format!("fork-groups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let (old, release) = (d.join("old"), d.join("release"));
        for f in [&old, &release] {
            std::fs::create_dir_all(f).unwrap();
            std::fs::copy(content.join("body/humanoid.json"), f.join("humanoid.json")).unwrap();
        }
        std::fs::copy(content.join("places/part.json"), release.join("part.json")).unwrap();
        let wave = content.join("greetings/wave_together.json");
        std::fs::copy(&wave, release.join("wave_together.json")).unwrap();
        let group = json::parse(&std::fs::read_to_string(&wave).unwrap()).unwrap();
        assert!(
            group
                .get("roles")
                .and_then(Json::obj)
                .is_some_and(|r| r.len() >= 2),
            "a group Soul Action"
        );
        let facts = d.join("facts.json");
        std::fs::write(&facts, testworld::generate(1, 0).unwrap().text).unwrap();
        let world = d.join("w");
        let args = [
            "worldd",
            "seed",
            "--facts",
            facts.to_str().unwrap(),
            "--entries",
            old.to_str().unwrap(),
            "--souls",
            "0",
            "--at",
            "0,0",
            "--dir",
            world.to_str().unwrap(),
        ]
        .map(str::to_owned);
        assert_eq!(serve::seed(&args), 0, "seeded");
        // As `worldd fork` leaves a world: marked a fork, and keeping no owners of its header's kinds.
        let meta = std::fs::read_to_string(world.join("world.json")).unwrap();
        let (fields, _) = meta.rsplit_once('}').unwrap();
        std::fs::write(
            world.join("world.json"),
            format!("{fields}, \"fork\": true}}"),
        )
        .unwrap();
        let _ = std::fs::remove_file(world.join("header.kinds"));
        let p = plan(&world, &release, By::Release).unwrap();
        let added: Vec<&str> = p.added.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            added,
            ["eden:part", group.get("kind").and_then(Json::str).unwrap()],
            "both added"
        );
        assert!(
            p.refused.is_empty() && p.changes.is_empty(),
            "{:?}",
            p.refused
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Every file under `at`, by its path there.
    fn files(at: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(at: &Path, under: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
            for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), under, out);
                } else {
                    let name = e.path().strip_prefix(under).unwrap().display().to_string();
                    out.insert(name, std::fs::read(e.path()).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(at, at, &mut out);
        out
    }

    /// A made-up stool that says `name`.
    fn stool(name: &str) -> String {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "test:stool", "owner": "thing",
                "geometry": {{"bounds_mm": [400, 450, 400]}}, "text": {{"name": "{name}"}}}}"#
        )
    }

    /// A folder of the body's entry and `more`, each `(file, text)`.
    fn library(at: &Path, more: &[(&str, String)]) -> PathBuf {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let _ = std::fs::remove_dir_all(at);
        std::fs::create_dir_all(at).unwrap();
        std::fs::copy(content.join("body/humanoid.json"), at.join("humanoid.json")).unwrap();
        for (file, text) in more {
            std::fs::write(at.join(file), text).unwrap();
        }
        at.to_owned()
    }

    /// A world made with the entries of `library`, marked as `worldd fork` leaves one.
    fn fork_with(d: &Path, library: &Path) -> PathBuf {
        let (facts, world) = (d.join("facts.json"), d.join("w"));
        std::fs::write(&facts, testworld::generate(1, 0).unwrap().text).unwrap();
        let mut args = vec!["worldd", "seed", "--souls", "0", "--at", "0,0"];
        args.extend(["--facts", facts.to_str().unwrap()]);
        args.extend(["--entries", library.to_str().unwrap()]);
        args.extend(["--dir", world.to_str().unwrap()]);
        let args: Vec<String> = args.into_iter().map(str::to_owned).collect();
        assert_eq!(serve::seed(&args), 0, "seeded");
        let meta = std::fs::read_to_string(world.join("world.json")).unwrap();
        let (fields, _) = meta.rsplit_once('}').unwrap();
        let fork = format!("{fields}, \"fork\": true}}");
        std::fs::write(world.join("world.json"), fork).unwrap();
        let _ = std::fs::remove_file(world.join("header.kinds"));
        worldd::boot::fork_fits(&world).expect("as made");
        world
    }

    /// `act` on the fork at `w` with `library`, and what it staged put in place as a deploy or a take does.
    fn given(act: &str, w: &Path, library: &Path) {
        assert_eq!(
            plan_or_stage(act, w, "w", library, false, &mut Left::default()),
            0
        );
        if w.join(ENTRIES_NEXT).is_dir() {
            put_in_place(w, &mut |_| {}).unwrap();
        }
        worldd::boot::fork_fits(w).expect("a start takes it");
    }

    /// #10234: a fork's entry is a release's to change where the world was made with it or a release wrote it, and
    /// nobody's where anybody else did: a text of the creator's, one the operator took, a file nothing says who put there.
    #[test]
    fn a_forks_entry_is_a_releases_only_where_a_release_wrote_it() {
        let d = scratch("made");
        let release = |name: &str| library(&d.join("release"), &[("stool.json", stool(name))]);
        let w = fork_with(
            &d,
            &library(&d.join("old"), &[("stool.json", stool("first"))]),
        );
        let file = w.join("entries/test.stool.json");
        let first = std::fs::read(&file).unwrap();
        let says = |name: &str| {
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.contains(&format!("\"{name}\"")), "{name}: {text}");
        };
        let asked = |name: &str, by: By| {
            let p = plan(&w, &release(name), by).unwrap();
            assert!(p.refused.is_empty(), "{:?}", p.refused);
            (p.changes.len(), p.held.concat())
        };
        // As the world was made, then as a release left it, and so again. The one it was made with is kept.
        for name in ["second", "third"] {
            assert_eq!(asked(name, By::Release), (1, String::new()));
            given("stage", &w, &release(name));
            says(name);
        }
        let kept = w.join(ENTRIES_MADE).join("test.stool.json");
        assert_eq!(std::fs::read(&kept).unwrap(), first);
        // The creator's own text: kept, whoever asks, and by its name.
        std::fs::write(&file, stool("mine")).unwrap();
        for by in [By::Release, By::Taken] {
            let (changes, held) = asked("fourth", by);
            assert_eq!(changes, 0);
            assert!(
                held.starts_with("entries.changed-here: test:stool: test.stool.json is neither "),
                "{held}"
            );
        }
        // Staged all the same, with a kind of the release's more: that one goes, the creator's text stays as it was.
        let more = stool("new").replace("test:stool", "test:bench");
        let both = [("stool.json", stool("fourth")), ("bench.json", more)];
        let next = library(&d.join("release"), &both);
        let code = plan_or_stage("stage", &w, "w", &next, false, &mut Left::default());
        assert_eq!(code, 0);
        let staged = files(&w.join(ENTRIES_NEXT));
        assert_eq!(staged["test.stool.json"], stool("mine").as_bytes());
        assert!(staged.contains_key("test.bench.json"), "{staged:?}");
        std::fs::remove_dir_all(w.join(ENTRIES_NEXT)).unwrap();
        // What the operator took stays for every release, and is the operator's to change again.
        std::fs::write(&file, &first).unwrap();
        given("take", &w, &release("taken"));
        says("taken");
        let (changes, held) = asked("fourth", By::Release);
        assert_eq!(changes, 0);
        assert!(
            held.contains("the world's operator took test.stool.json"),
            "{held}"
        );
        assert_eq!(asked("fourth", By::Taken), (1, String::new()));
        // A file that came after the world was made: nobody's, until a release's own text is found in it.
        let bench = |name: &str| stool(name).replace("test:stool", "test:bench");
        let offers = |name: &str| library(&d.join("release"), &[("bench.json", bench(name))]);
        std::fs::write(w.join("entries/test.bench.json"), bench("one")).unwrap();
        let p = plan(&w, &offers("two"), By::Release).unwrap();
        assert!(p.changes.is_empty());
        let why = "entries.changed-here: test:bench: test.bench.json came after the world was made";
        assert!(p.held.concat().starts_with(why), "{:?}", p.held);
        given("stage", &w, &offers("one"));
        let p = plan(&w, &offers("two"), By::Release).unwrap();
        assert_eq!((p.changes.len(), p.held.len()), (1, 0));
        // Changed by hand since, a listed file is nobody's again, and no start of the world writes it down as a
        // release's: neither one that came after the world was made, nor one the operator took.
        for (name, mine) in [
            ("test.bench.json", bench("mine")),
            ("test.stool.json", stool("mine")),
        ] {
            let at = w.join("entries").join(name);
            let whole = std::fs::read(&at).unwrap();
            std::fs::write(&at, &mine).unwrap();
            let list = || std::fs::read(w.join(ENTRIES_MADE).join(Changes::FILE)).unwrap();
            let was = list();
            // The start of the one `boot` names is only this last step: before it, the file is put back.
            crate::entries_mend::last(&w).unwrap();
            assert_eq!(list(), was, "{name}");
            if name == "test.bench.json" {
                assert!(!crate::entries_mend::at_start(&w).unwrap());
                let p = plan(&w, &offers("two"), By::Release).unwrap();
                assert!(p.changes.is_empty(), "a stranger's text is overwritten");
                assert!(p.held.concat().starts_with(why), "{:?}", p.held);
            }
            assert_eq!(std::fs::read(&at).unwrap(), mine.as_bytes());
            std::fs::write(&at, whole).unwrap();
        }
        // A list that is there and does not read is no word that no release changed anything.
        let list = w.join(ENTRIES_MADE).join(Changes::FILE);
        std::fs::remove_file(&list).unwrap();
        std::fs::create_dir(&list).unwrap();
        for why in [
            worldd::boot::fork_fits(&w).expect_err("a start"),
            plan(&w, &offers("two"), By::Release)
                .err()
                .expect("a stage"),
            crate::entries_mend::at_start(&w).expect_err("a mend"),
        ] {
            assert!(why.contains("entries.made/changes: "), "{why}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// #10234: who is told what is in a thing, and who is told each of its state fields, is said where it changes, and
    /// nowhere else.
    #[test]
    fn who_is_told_is_said_of_what_is_in_a_thing_and_of_each_field() {
        let of = |text: &str| json::parse(text).unwrap();
        let entry = |closed: &str, phase: &str| {
            of(&format!(
                r#"{{"owner": "thing"{closed}, "state": {{"count": {{"n": 28, "type": "int"}},
                "phase": {{"n": 62, "type": "int"{phase}}}}}}}"#
            ))
        };
        let shut = r#", "closed": {"audience": {"rule": "owner"}, "fields": ["count"]}"#;
        let to = |rule: &str| format!(r#", "audience": {{"rule": "{rule}"}}"#);
        let (open, all) = (entry("", ""), entry("", &to("everyone")));
        assert_eq!(told("a:b", &open, &all), Vec::<String>::new());
        let creators = entry(shut, &to("creator"));
        assert_eq!(told("a:b", &creators, &creators), Vec::<String>::new());
        let (rule, closed) = (
            |r: &str| format!(r#"{{"rule":"{r}"}}"#),
            creators.get("closed").unwrap().to_json(),
        );
        let was = |what: &str, was: &str, now: &str| {
            format!("who is told {what}, of the past as well: was {was}, now {now}")
        };
        let (owners, creator) = (rule("owner"), rule("creator"));
        assert_eq!(
            told("a:b", &all, &creators),
            [
                was("what is in a:b", "everyone", &closed),
                was("the count of a:b", "everyone", &owners),
                was("the phase of a:b", "everyone", &creator),
            ]
        );
        assert_eq!(
            told("a:b", &creators, &all)[2],
            was("the phase of a:b", &creator, "everyone")
        );
        // A field that is gone has no rule: what a thing holds under its number is everyone's.
        let none = of(r#"{"owner": "thing"}"#);
        assert_eq!(
            told("a:b", &entry("", &to("creator")), &none),
            [was("the phase of a:b", &creator, "everyone")]
        );
    }

    /// #10234: where a release's entry was the world's for a while and the one it was made with came back, the next is
    /// judged by both. A value under the number the release gave a field is that field's, and a change it would not fit
    /// is held by the same names as ever.
    #[test]
    fn a_value_by_a_releases_entry_is_known_after_that_entry_went_back() {
        let of = |text: &str| json::parse(text).unwrap();
        let mut one = Things::default();
        one.add(
            id(1),
            "a:b@00",
            &BTreeMap::from([(62, replica::encode::Value::Uint(7))]),
        );
        let one: R<Things> = Ok(one);
        let entry = |state: &str| of(&format!(r#"{{"owner": "thing", "state": {{{state}}}}}"#));
        let turn = |ty: &str, max: u64| {
            format!(
                r#""turn": {{"n": 62, "type": "{ty}", "max": {max}, "audience": {{"rule": "everyone"}}}}"#
            )
        };
        let (old, left) = (of(r#"{"owner": "thing"}"#), entry(&turn("int", 9)));
        let why = |left: Option<&Json>, new: &Json| {
            let world = World {
                things: &|| &one,
                kept: Vec::new(),
                again: true,
                had: false,
            };
            unfit_after("a:b", &old, left, new, &world, &mut Vec::new()).join("\n")
        };
        let said = why(None, &left);
        assert!(
            said.starts_with("entries.state-number-held: a:b: "),
            "{said}"
        );
        assert_eq!(why(Some(&left), &left), "");
        let more = format!(r#"{}, "more": {{"n": 63, "type": "int"}}"#, turn("int", 9));
        assert_eq!(why(Some(&left), &entry(&more)), "");
        assert_eq!(why(Some(&left), &old), "", "nobody reads it any more");
        for (new, name) in [
            (
                entry(r#""tilt": {"n": 62, "type": "int"}"#),
                "entries.state-number-held: ",
            ),
            (entry(&turn("bool", 9)), "entries.state-retyped: "),
            (entry(&turn("int", 5)), "entries.state-narrowed: "),
        ] {
            let said = why(Some(&left), &new);
            assert!(said.starts_with(name), "{name}: {said}");
            assert_eq!(said.lines().count(), 1, "said once: {said}");
        }
    }

    /// #12025: an entry that gives its kind another hash goes to a fork that keeps the kinds text its own is read from,
    /// whatever the change to its places: one more, one put before another, one that admits something else. In a world
    /// whose text lacks that kind, or that has none, it is kept by name (#10234), and so it is where the world is to keep
    /// its hashes; the release's other changes go all the same.
    #[test]
    fn a_fork_takes_a_kind_of_another_hash_where_it_has_the_text_of_its_own() {
        let d = scratch("pins");
        let rack = |places: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "test:rack", "owner": "thing",
                    "geometry": {{"bounds_mm": [900, 900, 400]}}, "slots": {{{places}}}}}"#
            )
        };
        let one = r#""low": {"admits": "thing", "most": 1, "at_mm": [0, 300, 0], "fits_mm": [300, 300, 300]}"#;
        let two = r#""high": {"admits": "thing", "most": 1, "at_mm": [0, 700, 0], "fits_mm": [300, 300, 300]}"#;
        let old = [("stool.json", stool("first")), ("rack.json", rack(one))];
        let w = fork_with(&d, &library(&d.join("old"), &old));
        // As `worldd fork` leaves it: the kinds text its pins are read from.
        let (_, text) = serve::template_pins(&w).unwrap();
        let kept = w.join("world.kinds");
        std::fs::write(&kept, &text).unwrap();
        let asked_keeping = |places: &str, hashes: bool| {
            let release = [("stool.json", stool("second")), ("rack.json", rack(places))];
            let release = library(&d.join("release"), &release);
            let p = plan_keeping(&w, &release, By::Release, hashes).unwrap();
            assert!(p.refused.is_empty(), "{:?}", p.refused);
            let changes: Vec<String> = p.changes.iter().map(|c| c.kind.clone()).collect();
            let rehashed: Vec<String> = (p.changes.iter().filter(|c| c.rehashed))
                .map(|c| c.kind.clone())
                .collect();
            (changes, p.held, rehashed)
        };
        let asked = |places: &str| {
            let (changes, held, _) = asked_keeping(places, false);
            (changes, held)
        };
        // Where the place is and what has room in it: the hash is the same.
        let moved = one.replace("[0, 300, 0]", "[0, 320, 0]");
        let wider = moved.replace("[300, 300, 300]", "[400, 300, 300]");
        assert_eq!(
            asked(&wider),
            (vec!["test:rack".into(), "test:stool".into()], vec![])
        );
        let body =
            r#""beside": {"admits": "body", "posture": "sit", "most": 1, "at_mm": [200, 300, 0]}"#;
        let for_souls = body.replace("beside", "low");
        // A place for a Soul alone is in no hash of a kind that joins nothing: it needs no text.
        for (added, hashed) in [
            (format!("{one}, {two}"), true),
            (format!("{one}, {body}"), false),
            (format!("{one}, {two}, {body}"), true),
            (format!("{two}, {one}"), true),
            (for_souls.clone(), true),
            (format!("{for_souls}, {two}"), true),
        ] {
            let both = vec!["test:rack".to_owned(), "test:stool".to_owned()];
            let rack = || hashed.then(|| "test:rack".to_owned());
            let goes = (both.clone(), vec![], Vec::from_iter(rack()));
            assert_eq!(asked_keeping(&added, false), goes, "{added}");
            let (changes, held, rehashed) = asked_keeping(&added, true);
            assert_eq!(rehashed, [""; 0], "{added}: one that stays is no change");
            assert_eq!(changes, both[usize::from(hashed)..], "{added}: kept");
            assert_eq!(held.len(), usize::from(hashed), "{added}: {held:?}");
            // Without the text, and with one that lacks the rack.
            let others = text.lines().filter(|l| !l.contains("\"test:rack\""));
            let others: String = others.map(|l| format!("{l}\n")).collect();
            assert_ne!(others, text, "SETUP: the text names the rack");
            for text in [None, Some(others)] {
                match &text {
                    None => std::fs::remove_file(&kept).unwrap(),
                    Some(text) => std::fs::write(&kept, text).unwrap(),
                }
                let (changes, held) = asked(&added);
                if !hashed {
                    assert_eq!((changes, held), (both.clone(), vec![]), "{added}: {text:?}");
                    continue;
                }
                assert_eq!(changes, ["test:stool"], "{added}: {text:?}");
                assert_eq!(held.len(), 1, "{added}: {held:?}");
                let why = "entries.pin-changed: test:rack: ";
                assert!(held[0].starts_with(why), "{added}: {held:?}");
            }
            std::fs::write(&kept, &text).unwrap();
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// #10926: the bus of release 0.200, which went by itself, and the shipped one that is driven from one of its places: its line names that
    /// place, which the world chooses for nobody, one act takes it, and its points and what is drawn of it are others. Its
    /// slots are the same in number and in what they take, so a release brings the entry to a world as it is, and to a
    /// fork as well: nothing is held.
    #[test]
    fn a_line_that_is_driven_now_comes_to_a_world_and_to_a_fork() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let shipped = std::fs::read_to_string(content.join("vehicles/open_bus.json")).unwrap();
        let own =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/edit_served/bus_by_itself.json");
        let was = std::fs::read_to_string(own).unwrap();
        let d = scratch("driven");
        let file = |at: &str, text: String| library(&d.join(at), &[("open_bus.json", text)]);
        let (old, new) = (file("old", was), file("release", shipped));
        let w = fork_with(&d, &old);
        let (at, fork) = (w.join("world.json"), ", \"fork\": true");
        let marked = std::fs::read_to_string(&at).unwrap();
        assert!(marked.contains(fork), "SETUP: marked as a fork");
        for meta in [marked.replace(fork, ""), marked] {
            std::fs::write(&at, meta).unwrap();
            let p = plan(&w, &new, By::Release).unwrap();
            assert!(p.refused.is_empty(), "{:?}", p.refused);
            let changes: Vec<&str> = p.changes.iter().map(|c| c.kind.as_str()).collect();
            assert_eq!((changes, p.held), (vec!["eden:open_bus"], vec![]));
        }
        given("stage", &w, &new);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// #11932: that two of an activity's members need the ground between them free (`roles.across`) is no part of its
    /// pin: the shipped entries that say it come to a world and to a fork that have them without it, and go back.
    #[test]
    fn a_line_beside_the_roles_comes_to_a_world_and_to_a_fork() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/together");
        let d = scratch("across");
        let (mut had, mut has) = (Vec::new(), Vec::new());
        let mut files: Vec<PathBuf> = std::fs::read_dir(content)
            .unwrap()
            .map(|f| f.unwrap().path())
            .collect();
        files.sort();
        for f in files {
            let shipped = std::fs::read_to_string(&f).unwrap();
            let without = shipped.replacen("  \"across\": true,\n", "", 1);
            if without != shipped {
                had.push((name_of(&f).to_owned(), without));
                has.push((name_of(&f).to_owned(), shipped));
            }
        }
        assert!(has.len() >= 7, "SETUP: {} say it", has.len());
        let of = |at: &str, files: &[(String, String)]| {
            let files: Vec<_> = files.iter().map(|(n, t)| (n.as_str(), t.clone())).collect();
            library(&d.join(at), &files)
        };
        let (old, new) = (of("old", &had), of("release", &has));
        let across = |at: &Path| {
            let mut entries = Vec::new();
            serve::entries(at, &mut entries).unwrap();
            let kinds = worldd::activity_kinds::activity_kinds(&entries).unwrap();
            assert_eq!(kinds.len(), has.len());
            let says = kinds.iter().filter(|k| k.across).count();
            let pins: Vec<Name> = kinds.into_iter().map(|k| k.name).collect();
            (says, pins)
        };
        let ((none, was), (all, now)) = (across(&old), across(&new));
        assert_eq!((none, all), (0, has.len()));
        assert_eq!(was, now, "the pins");
        for (made, from, to) in [("there", &old, &new), ("back", &new, &old)] {
            std::fs::create_dir_all(d.join(made)).unwrap();
            let w = fork_with(&d.join(made), from);
            let (at, fork) = (w.join("world.json"), ", \"fork\": true");
            let marked = std::fs::read_to_string(&at).unwrap();
            assert!(marked.contains(fork), "SETUP: marked as a fork");
            for meta in [marked.replace(fork, ""), marked] {
                std::fs::write(&at, meta).unwrap();
                let p = plan(&w, to, By::Release).unwrap();
                assert!(p.refused.is_empty(), "{:?}", p.refused);
                assert_eq!((p.changes.len(), p.held), (has.len(), vec![]), "{made}");
            }
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// #10234: a kill at any step of what a stage writes for a fork leaves its entries as they were, right by its
    /// start's check; the stage run again finishes, and the check takes what it puts in. A kill at any step of the swap
    /// leaves the old entries or the new ones, whole, and the check takes either.
    #[test]
    fn a_kill_while_a_fork_is_staged_leaves_what_a_start_takes() {
        let d = scratch("killed");
        let kinds = |name: &str| {
            let bench = stool(name).replace("test:stool", "test:bench");
            [("stool.json", stool(name)), ("bench.json", bench)]
        };
        let w = fork_with(&d, &library(&d.join("old"), &kinds("first")));
        let release = library(&d.join("release"), &kinds("second"));
        let was = files(&w.join("entries"));
        let copy = |to: &Path| {
            let meta = std::fs::metadata(&w).unwrap();
            copy_owned(&w, to, meta.uid(), meta.gid()).unwrap();
        };
        let p = plan(&w, &release, By::Release).unwrap();
        let mut left = Vec::new();
        keep_made(&w, &p, By::Release, &mut |step| {
            let at = d.join(format!("k{}", left.len()));
            copy(&at);
            left.push((step.to_owned(), at));
        })
        .unwrap();
        // The folder, then each of two entries and the list of hashes, written and in place.
        assert_eq!(left.len(), 7, "{left:?}");
        stage(&w, &p).unwrap();
        let at = d.join("staged");
        copy(&at);
        left.push(("staged".into(), at));
        // Then what puts the staged ones in place: the world's entries are the old set or the new, whole, each right.
        let mut swapped = Vec::new();
        put_in_place(&w, &mut |step| {
            let at = d.join(format!("s{}", swapped.len()));
            copy(&at);
            swapped.push((step.to_owned(), at));
        })
        .unwrap();
        let next = files(&w.join("entries"));
        let steps: Vec<&str> = swapped.iter().map(|(s, _)| s.as_str()).collect();
        assert_eq!(steps, ["copied", "kept", "exchanged", "cleaned"]);
        for (i, (step, at)) in swapped.iter().enumerate() {
            worldd::boot::fork_fits(at).unwrap_or_else(|e| panic!("{step}: {e}"));
            let has = files(&at.join("entries"));
            assert!(
                has == if i < 2 { was.clone() } else { next.clone() },
                "{step}"
            );
        }
        for (step, at) in left {
            worldd::boot::fork_fits(&at).unwrap_or_else(|e| panic!("{step}: {e}"));
            assert_eq!(files(&at.join("entries")), was, "{step}");
            given("stage", &at, &release);
            let now = files(&at.join("entries"));
            for file in ["test.stool.json", "test.bench.json"] {
                assert_ne!(now[file], was[file], "{step}: {file}");
                assert_eq!(files(&at.join(ENTRIES_MADE))[file], was[file], "{step}");
            }
            // Without the list, as a copy of the world from a tool that does not know it: refused, never taken as whole.
            std::fs::remove_dir_all(at.join(ENTRIES_MADE)).unwrap();
            let why = worldd::boot::fork_fits(&at).expect_err("no list");
            assert!(why.contains("a file boot names differs"), "{why}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
