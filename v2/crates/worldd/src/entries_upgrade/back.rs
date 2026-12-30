//! A world going back to an older build gets back the entries that build cannot read (#9512).
//!
//! A rollback takes a world's code back and leaves it the release's library entries. A build from before a release
//! leaves out every entry with a section it does not know, so what those kinds do is gone there until their earlier
//! entries are back. The rollback (`supervisor::deploy::Deploy::roll_back_with`) runs this by the build being left,
//! which reads both sets, before the pin moves:
//!
//! `worldd entries back --dir <world folder> --old <the old build> --scratch <an empty folder> [--old-hash <the old
//! build's hash>] [--kinds <the old release's library>] [--within-s <n>, 300]`
//!
//! 1. The old build is asked which kinds it leaves out (`supervisor::deploy::asked`): on a scratch copy of the
//!    world, by `worldd entries unread` where it has that command, else by its start, which names each. None: done.
//! 2. Only those kinds are taken back, each to an entry known to be what the old build served. That is the one in
//!    `entries.before` only where the deploy's record beside it (`entries.before.served`, written with its swap)
//!    names the old build (`--old-hash`): the set is whatever the last swap replaced, and after a release that
//!    brought this world no entries it is older than the old build. With no such record (a set kept by a deploy from
//!    before this, or none) the entry is the one in `--kinds`, repaired against the world's facts as a seed repairs
//!    it. A kind whose entry there is the world's stays. Every other entry stays the release's: the old build reads
//!    it, and the world may hold things of it.
//!    A kind the old build names nothing of may still hold a key it has no reader for, and pass over it without a
//!    word: one whose entry, by the same source, differs and lacks a key the world's has, at any depth, goes back
//!    too.
//! 3. The world's state must fit the earlier entry, by the rules of an upgrade the other way round
//!    ([`super::unfit`], from the release's entry to the earlier one): a state field, slot or role only the release's
//!    entry has, a narrowed range and the rest hold the kind, by the same names. A value that the earlier entry left when it
//!    went (#12205) is its own again where it comes from `entries.before`, and holds nothing. A kind with no earlier entry is
//!    named with the number of its things. A kind the old build reads as it is (the last case of 2) is held too while
//!    the world uses what only the release's entry has ([`in_use`]): a link of a type the earlier one lacks
//!    (`entries.link-removed`), or a thing in a slot that only the release's forms take things out of
//!    (`entries.slot-unopened`). A kind held keeps the release's entry; one the old build leaves out it goes on
//!    leaving out.
//!    **A world made from a template** (#10234), where a release changed entries it was made with: an old build that
//!    does not know a release may do so starts with none but those. So before it is asked anything, the world's set with
//!    each of them as `boot` names it (from `entries.made`) is staged whole as `entries.back`, and what the release had
//!    in their place is kept in `entries.made/left`, for the next release's move to know what the world's things hold.
//!    An old build that says it starts with the release's ([`ENTRIES_FIT`]; where a release changed an entry's roles, that
//!    it starts with those, [`ROLES_FIT`], #12025) makes the staged set go again: the steps above and below hold for this
//!    world as for any. For any other that set is what goes back, whatever the old
//!    build says, however late or not at all: nothing holds these, and what the world uses of the release's is said
//!    (`unserved`). The other kinds go by the steps, and join the staged set in one step of the file system once the
//!    old build was tried on the mix. Whatever is put back in such a world is an entry its start takes: the one
//!    `boot` names, or one a release is known to have put there. Where that set cannot be had ready (a full disk, an
//!    entry it was made with that no copy is left of) and the old build does not say it starts with the release's, that
//!    build would not start: `refused: entries.made-not-ready`, and the rollback ends there, before its pin.
//! 4. The mix is tried once: the old build is asked again on the scratch copy with it, and must leave out none of
//!    the kinds put back.
//! 5. The mix is written whole as `<world>/entries.back` (built beside it, renamed last). The rollback gives it the
//!    name `entries.before` and swaps it in, in one step each, between the pin and the restart.
//!
//! One line for each kind put back (`entries: <world>: put back <kind> <release's>..<earlier> (<from>)`), one for each
//! held (`kept: entries.<name>: <world>: <kind>: <why>`), one for each such use of a kind that goes back all the same,
//! since the old build does not read the release's entry of it (`unserved: entries.<name>: <world>: <kind>: ...`).
//! Nothing else here stops a rollback: whatever fails, or is late, is said (`entries: <world>: not put back: <why>`, or `only
//! the entries the world was made with are put back: <why>`) and the entries stay as they are but for those. A change of who
//! is told what is in a thing, or one of its state fields, has a line of its own. Exits 0 (a mix is staged when `entries.back` is there), 3
//! when nothing could be put back for a failure, 4 for that refusal, 2 for its arguments.
//!
//! `worldd entries unread --dir <a folder with entries/>` prints `unread <kind>: <why>` for each entry this build
//! leaves out of the kinds its acts read fields from, `entries-fit` for a world made from a template that would start with
//! them, and `entries-fit-roles` as it would with another activity than its header names, then `entries-unread <n>`.

// Operations, not the engine: the check's limit is wall-clock time (the wall-clock rule, K7).
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use replica::ids::sha256;
use replica::rules::json::{self, Value as Json};
use replica::world_model::plain;
use supervisor::deploy::{
    Asked, ENTRIES_BACK, ENTRIES_BACK_WITHIN, ENTRIES_BEFORE, ENTRIES_FIT, ENTRIES_NEXT,
    ENTRIES_NOT_READY, ROLES_FIT, UNREAD_END, asked, kept_served, settle_entries,
};
use worldd::boot::{ENTRIES_MADE, LEFT};

use super::{
    Made, R, World, arg, copy_owned, exchange, io, name_of, obj, rev, sync_all, told, unfit,
    write_whole,
};
use crate::held_entries::Things;
use crate::serve;

/// The entries under `dir`, by kind: each file's path, its text and what it reads as.
fn files(dir: &Path, out: &mut BTreeMap<String, (PathBuf, String, Json)>) -> R<()> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(io(dir))?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            files(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&p).map_err(io(&p))?;
            let Ok(v) = json::parse(&text) else { continue };
            if v.get("format").and_then(Json::str) != Some("souls-entry/1") {
                continue;
            }
            if let Some(kind) = v.get("kind").and_then(Json::str) {
                out.insert(kind.to_owned(), (p.clone(), text, v.clone()));
            }
        }
    }
    Ok(())
}

/// `worldd entries unread --dir <folder>`.
pub(super) fn unread(args: &[String]) -> i32 {
    let Some(dir) = arg(args, "--dir") else {
        eprintln!("usage: worldd entries unread --dir <a folder with entries/>");
        return 2;
    };
    let mut entries = Vec::new();
    let at = Path::new(dir).join("entries");
    if at.is_dir()
        && let Err(e) = serve::entries(&at, &mut entries)
    {
        eprintln!("worldd entries: {e}");
        return 1;
    }
    let left: BTreeMap<String, String> = worldd::acts::left_out(&Json::Obj(entries))
        .into_iter()
        .map(|(kind, why)| (plain(&kind).to_owned(), why))
        .collect();
    for (kind, why) in &left {
        println!("unread {kind}: {why}");
    }
    if is_fork(Path::new(dir)) && worldd::boot::fork_fits(Path::new(dir)).is_ok() {
        println!("{ENTRIES_FIT}\n{ROLES_FIT}");
    }
    println!("{UNREAD_END}{}", left.len());
    0
}

/// How many things of each kind the world at `dir` has, by plain name.
fn things_by_kind(dir: &Path) -> R<BTreeMap<String, usize>> {
    let world = serve::on_disk(dir).or_else(|_| serve::on_disk(dir))?;
    let state = world.tree().to_state();
    let mut out = BTreeMap::new();
    let away = state.in_flight.values().flat_map(|f| f.nodes.values());
    for n in state.nodes.values().chain(away) {
        *out.entry(plain(n.kind.as_str()).to_owned()).or_default() += 1;
    }
    Ok(out)
}

/// One kind to put back: its file in the world's entries, the release's entry there, and the earlier one with its
/// text and where it is from.
#[derive(Clone)]
struct Earlier {
    path: PathBuf,
    now: Json,
    text: String,
    entry: Json,
    from: &'static str,
    /// For a kind the old build did not name: the keys of the release's entry that the earlier one has nowhere.
    lacks: Option<String>,
    /// The entry a fork was made with: it goes back whatever else is so (#10234).
    made: bool,
}

/// What may go back in a world made from a template (#10234).
struct Fork {
    /// Which entries it was made with, and which a release put there since.
    known: Made,
    /// Each kind whose entry is not the one the world was made with, with that one.
    was: BTreeMap<String, Earlier>,
    /// Why there is none of that kind of those, no copy being left: one each.
    gone: Vec<String>,
    /// Whether the old build starts with an entry a release put in place of one `boot` names.
    knows: bool,
}

impl Fork {
    fn read(dir: &Path) -> R<Fork> {
        let mut world = BTreeMap::new();
        files(&dir.join("entries"), &mut world)?;
        let (mut was, mut gone) = (BTreeMap::new(), Vec::new());
        for (file, bytes) in crate::entries_mend::originals(dir) {
            let Some((kind, (path, _, now))) = world.iter().find(|(_, e)| name_of(&e.0) == file)
            else {
                continue;
            };
            let text = bytes.and_then(|b| String::from_utf8(b).ok());
            let Some((text, entry)) = text.and_then(|t| json::parse(&t).ok().map(|e| (t, e)))
            else {
                gone.push(format!(
                    "no copy is left of the entry {kind} the world was made with"
                ));
                continue;
            };
            let earlier = Earlier {
                path: path.clone(),
                now: now.clone(),
                text,
                entry,
                from: "what the world was made with",
                lacks: None,
                made: true,
            };
            was.insert(kind.clone(), earlier);
        }
        Ok(Fork {
            known: Made::read(dir)?,
            was,
            gone,
            knows: false,
        })
    }

    /// Whether the old build starts with `text` as the entry `file`, and a later release finds it one it may change.
    fn takes(&self, file: &str, text: &str) -> bool {
        let hash = sha256(text.as_bytes());
        match self.known.boot.get(file) {
            Some(made) if *made == hash => true,
            Some(_) if !self.knows => false,
            _ => self.known.changes.by(file, &hash).is_some(),
        }
    }

    /// Keeps, in [`LEFT`], each entry a release put where one the world was made with now goes back.
    fn keep_left(&self, dir: &Path) -> R<()> {
        let meta = std::fs::metadata(dir.join("entries")).map_err(io(dir))?;
        let own = |at: &Path| {
            let _ = std::os::unix::fs::chown(at, Some(meta.uid()), Some(meta.gid()));
        };
        let folder = dir.join(ENTRIES_MADE).join(LEFT);
        for e in self.was.values() {
            let (file, now) = (
                name_of(&e.path),
                std::fs::read(&e.path).map_err(io(&e.path))?,
            );
            if self.known.changes.by(file, &sha256(&now)).is_none() {
                continue;
            }
            if !folder.is_dir() {
                std::fs::create_dir(&folder).map_err(io(&folder))?;
                own(&folder);
            }
            write_whole(&folder, file, &now, &own, &mut |_| {})?;
        }
        sync_all(&dir.join(ENTRIES_MADE))
    }
}

/// Every key `v` holds, at any depth.
fn keys<'a>(v: &'a Json, out: &mut BTreeSet<&'a str>) {
    match v {
        Json::Obj(fields) => {
            for (k, x) in fields {
                out.insert(k.as_str());
                keys(x, out);
            }
        }
        Json::Arr(items) => items.iter().for_each(|x| keys(x, out)),
        _ => {}
    }
}

/// Whether a form of `entry` moves what is in its slot `slot` out of it: into a hand, or anywhere but a slot of the
/// thing. A form that takes from no slot by name takes from every one; one that moves the thing itself, from none. A
/// body gets up from a slot that admits bodies and is no way to a thing in another, nor the other way round.
fn takes_out(entry: &Json, slot: &str) -> bool {
    let list = |f: &Json, key: &str| f.get(key).and_then(Json::arr).unwrap_or(&[]).to_vec();
    let is = |v: &Json, key: &str, word: &str| v.get(key).and_then(Json::str) == Some(word);
    let admits = obj(entry, "slots").iter().find(|(s, _)| s == slot);
    let admits = admits
        .and_then(|(_, s)| s.get("admits"))
        .and_then(Json::str);
    obj(entry, "forms").iter().any(|(_, f)| {
        let out = list(f, "effects").iter().any(|e| {
            let into = e.get("into").and_then(Json::str);
            is(e, "change", "reparent")
                && !is(e, "what", "this")
                && admits.is_none_or(|a| (a == "body") == is(e, "what", "actor"))
                && into.is_some_and(|i| obj(entry, "slots").iter().all(|(s, _)| s != i))
        });
        let steps = list(f, "steps");
        let takes = steps.iter().filter(|s| is(s, "step", "take"));
        let mut named = takes.map(|s| s.get("slot").and_then(Json::str)).peekable();
        out && (named.peek().is_none() || named.any(|s| s.is_none_or(|s| s == slot)))
    })
}

/// What the world's things of `kind` use of the release's entry `now` that the earlier one has not: each a reason to
/// keep `now` where the old build reads it, and something to say where it does not, since nobody could use a thing of
/// the kind at all with an entry left out. Asked of a kind going back only, never of one a release changes.
fn in_use<'a>(
    kind: &str,
    now: &Json,
    earlier: &Json,
    things: &'a dyn Fn() -> &'a R<Things>,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut ask = |name: &str, what: String, count: &dyn Fn(&Things) -> usize| {
        let held = match things() {
            Ok(t) => match count(t) {
                0 => return,
                n => n.to_string(),
            },
            Err(e) => format!("an unknown number (the world was not read: {e})"),
        };
        out.push(format!("entries.{name}: {kind}: {what}: {held}"));
    };
    for (link, _) in obj(now, "links") {
        if obj(earlier, "links").iter().all(|(l, _)| l != link) {
            let ty = replica::audience::link_type(kind, link);
            ask(
                "link-removed",
                format!("link {link} is gone, and things of this kind have it"),
                &|t| t.linked(kind, &ty),
            );
        }
    }
    // Slots are numbered in the entry's order, from 1.
    for (number, (slot, _)) in (1..).zip(obj(now, "slots")) {
        if takes_out(now, slot) && !takes_out(earlier, slot) {
            ask(
                "slot-unopened",
                format!("no form takes out of slot {slot} any more, and things are in it"),
                &|t| t.filling(kind, number),
            );
        }
    }
    out
}

/// What [`mix`] decided.
#[derive(Default)]
struct Mixed {
    back: BTreeMap<String, Earlier>,
    /// `entries.<name>: <kind>: <why>` each: the kind keeps the release's entry.
    held: Vec<String>,
    /// `entries.<name>: <kind>: <why>` each, of a kind that goes back though the world uses what only the release's
    /// entry has: the old build does not read that entry, so nothing of the kind could be used with it.
    lost: Vec<String>,
}

/// Which of the kinds `left` (the old build's own list, each with its reason) get their earlier entry, and which are
/// held (steps 2 and 3 of the module's notes). `fork` for a world made from a template.
fn mix(
    dir: &Path,
    kinds: Option<&Path>,
    old: Option<&str>,
    left: &BTreeMap<String, String>,
    fork: Option<&Fork>,
) -> R<Mixed> {
    let mut world = BTreeMap::new();
    files(&dir.join("entries"), &mut world)?;
    // The set kept from before counts only where its record says the old build served it: it is whatever the last
    // swap replaced, and after a release that brought this world no entries it is older than the old build.
    let known = old.is_some_and(|build| kept_served(dir, build));
    let unknown = !known && dir.join(ENTRIES_BEFORE).is_dir();
    let mut before = BTreeMap::new();
    if known {
        files(&dir.join(ENTRIES_BEFORE), &mut before)?;
    }
    let facts_path = dir.join("facts.json");
    let facts = std::fs::read_to_string(&facts_path).map_err(io(&facts_path))?;
    // The old release's entries as a seed would have written them for this world (as `plan` reads a release's).
    let mut library = Vec::new();
    if let Some(kinds) = kinds.filter(|k| k.is_dir()) {
        serve::entries(kinds, &mut library)?;
        let _ = import_eden::clear_stand_points(&import_eden::load(&facts)?, &mut library);
    }
    let library: BTreeMap<String, Json> = library.into_iter().collect();
    let mut out = Mixed::default();
    // The entries a fork was made with, first: an old build that knows no other starts with no other.
    if let Some(f) = fork.filter(|f| !f.knows) {
        out.back = f.was.clone();
    }
    let counted = std::cell::OnceCell::new();
    // The entry of `kind` the old build was given, where it differs from the world's `now`: the world's own from before
    // when that set is known to be what the old build served, else its release's library's. Of a fork, only one its start
    // takes.
    let earlier = |kind: &str, path: &Path, now: &Json| {
        let differs = |e: &Json| e.to_json() != now.to_json();
        let found = match known {
            true => before
                .get(kind)
                .filter(|(_, _, e)| differs(e))
                .map(|(_, text, e)| (text.clone(), e.clone(), ENTRIES_BEFORE)),
            false => library
                .get(kind)
                .filter(|e| differs(e))
                .map(|e| (e.to_json(), e.clone(), "the old release's library")),
        };
        found.filter(|(text, _, _)| fork.is_none_or(|f| f.takes(name_of(path), text)))
    };
    // The one a fork was made with, for a kind the old build leaves out.
    let made = |kind: &str| {
        let e = fork?.was.get(kind)?;
        Some((e.text.clone(), e.entry.clone(), e.from))
    };
    for (kind, why) in left {
        if out.back.contains_key(kind) {
            continue;
        }
        let Some((path, _, now)) = world.get(kind) else {
            out.held.push(format!(
                "entries.unread-no-file: {kind}: the old build leaves it out ({why}), and the world's entries hold \
                 no file of it"
            ));
            continue;
        };
        let Some((text, entry, from)) = earlier(kind, path, now).or_else(|| made(kind)) else {
            let things = counted.get_or_init(|| things_by_kind(dir));
            let of = match things {
                Ok(t) => match t.get(kind.as_str()).copied().unwrap_or(0) {
                    1 => "1 thing of it is in the world".to_owned(),
                    n => format!("{n} things of it are in the world"),
                },
                Err(e) => format!("its things were not counted: {e}"),
            };
            out.held.push(format!(
                "entries.no-earlier: {kind}: the old build leaves it out ({why}), and there is no earlier entry of \
                 it{}; {of}",
                match (unknown, fork) {
                    (true, _) => " known to be what that build served (the set kept from before has no record of it)",
                    (_, Some(_)) => " that a start of this world would take",
                    _ => "",
                }
            ));
            continue;
        };
        let (path, now) = (path.clone(), now.clone());
        out.back.insert(
            kind.clone(),
            Earlier {
                path,
                now,
                text,
                entry,
                from,
                lacks: None,
                made: false,
            },
        );
    }
    // A kind the old build names nothing of may still hold a key it has no reader for, which it passes over without a
    // word: where the entry it was given differs and lacks a key the world's has, the kind goes back too.
    for (kind, (path, _, now)) in world.iter().filter(|(k, _)| !left.contains_key(*k)) {
        if out.back.contains_key(kind) {
            continue;
        }
        let Some((text, entry, from)) = earlier(kind, path, now) else {
            continue;
        };
        let lacks = {
            let (mut has, mut had) = (BTreeSet::new(), BTreeSet::new());
            keys(now, &mut has);
            keys(&entry, &mut had);
            let lacks: Vec<&str> = has.difference(&had).copied().collect();
            // The first few say which; a rewritten entry has dozens.
            match lacks.len() {
                0..=6 => lacks.join(" "),
                n => format!("{} and {} more keys", lacks[..6].join(" "), n - 6),
            }
        };
        if lacks.is_empty() {
            continue;
        }
        let lacks = Some(lacks);
        let (path, now) = (path.clone(), now.clone());
        out.back.insert(
            kind.clone(),
            Earlier {
                path,
                now,
                text,
                entry,
                from,
                lacks,
                made: false,
            },
        );
    }
    // The fit, an upgrade's rules from the release's entry to the earlier one. A kind held keeps the release's entry,
    // which may read a field of another: looked at again until no more are held.
    let read = std::cell::OnceCell::new();
    let things = || read.get_or_init(|| Things::read(dir));
    loop {
        let of = |had: bool| World {
            things: &things,
            kept: world
                .iter()
                .filter(|(k, _)| !out.back.contains_key(*k))
                .map(|(k, (_, _, e))| (k.as_str(), e))
                .collect(),
            again: false,
            had,
        };
        let mut more = Vec::new();
        for (kind, e) in out.back.iter().filter(|(_, e)| !e.made) {
            let mut why = unfit(
                kind,
                &e.now,
                &e.entry,
                &of(e.from == ENTRIES_BEFORE),
                &mut Vec::new(),
            );
            if e.lacks.is_some() {
                why.extend(in_use(kind, &e.now, &e.entry, &things));
            }
            if !why.is_empty() {
                more.push((kind.clone(), why));
            }
        }
        if more.is_empty() {
            break;
        }
        for (kind, why) in more {
            out.back.remove(&kind);
            out.held.extend(why);
        }
    }
    for (kind, e) in out.back.iter().filter(|(_, e)| e.lacks.is_none()) {
        if e.made {
            let of = World {
                things: &things,
                kept: Vec::new(),
                again: false,
                had: true,
            };
            out.lost
                .extend(unfit(kind, &e.now, &e.entry, &of, &mut Vec::new()));
        }
        out.lost.extend(in_use(kind, &e.now, &e.entry, &things));
    }
    if out.back.is_empty() {
        return Ok(out);
    }
    // The engine's own word, as an upgrade asks it: the world built from its facts with the mix under the header it
    // keeps. A kind whose pin the mix would leave with no definition is held.
    let header = match std::fs::read(dir.join("header")) {
        Ok(bytes) => replica::effects::Header::read(&bytes)
            .map_err(|e| format!("{}: {}: {}", dir.join("header").display(), e.name, e.detail))?,
        Err(e) => return Err(io(&dir.join("header"))(e)),
    };
    let mut candidate: Vec<(String, Json)> = Vec::new();
    serve::entries(&dir.join("entries"), &mut candidate)?;
    for (kind, entry) in candidate.iter_mut() {
        if let Some(e) = out.back.get(kind) {
            *entry = e.entry.clone();
        }
    }
    let mut built = serve::build_with(None, &facts, &candidate)
        .map_err(|e| format!("with the earlier entries the world would not build: {e}"))?;
    for pin in serve::adopt(&mut built, header, &serve::owners(dir)) {
        let name = plain(&pin);
        // The entries a fork was made with make what its header pins, or its kinds text keeps it (#7715).
        let of = out
            .back
            .iter()
            .filter(|(_, e)| !e.made)
            .map(|(k, _)| k)
            .find(|k| name == k.as_str() || name == format!("{k}_activity"))
            .cloned();
        if let Some(kind) = of {
            out.back.remove(&kind);
            out.held.push(format!(
                "entries.kind-unpaired: {kind}: with its earlier entry the world's {pin} would have no definition"
            ));
        }
    }
    Ok(out)
}

/// Whether the world at `dir` was made from a template (`worldd fork`).
fn is_fork(dir: &Path) -> bool {
    let meta = std::fs::read_to_string(dir.join("world.json")).unwrap_or_default();
    json::parse(&meta).is_ok_and(|m| m.get("fork") == Some(&Json::Bool(true)))
}

/// Whether the entries at `dir` make an activity by another hash than the world's header names it by: a release changed
/// its roles (#12025). Also where that cannot be known.
fn other_roles(dir: &Path) -> bool {
    let read = || -> R<bool> {
        let bytes = std::fs::read(dir.join("header")).map_err(io(dir))?;
        let header = replica::effects::Header::read(&bytes)
            .map_err(|e| format!("{}: {}", e.name, e.detail))?;
        let facts = std::fs::read_to_string(dir.join("facts.json")).map_err(io(dir))?;
        let mut entries = Vec::new();
        serve::entries(&dir.join("entries"), &mut entries)?;
        let built = serve::build_with(None, &facts, &entries)?;
        let named = |a: &str| header.kinds.iter().any(|k| plain(k.as_str()) == plain(a));
        let mut made = built.activities.iter().map(|a| &a.name);
        Ok(made.any(|a| !header.kinds.contains(a) && named(a.as_str())))
    };
    read().unwrap_or(true)
}

/// The world's whole entries with `back`'s earlier entries, built at `<dir>/.entries.back.new`.
fn build(dir: &Path, back: &BTreeMap<String, Earlier>) -> R<PathBuf> {
    let live = dir.join("entries");
    let building = dir.join(format!(".{ENTRIES_BACK}.new"));
    let meta = std::fs::metadata(&live).map_err(io(&live))?;
    let _ = std::fs::remove_dir_all(&building);
    copy_owned(&live, &building, meta.uid(), meta.gid())?;
    for e in back.values() {
        let at = building.join(e.path.strip_prefix(&live).map_err(|e| e.to_string())?);
        // Over the copy: its mode and owner stay the world's file's.
        std::fs::write(&at, &e.text).map_err(io(&at))?;
    }
    sync_all(&building)?;
    Ok(building)
}

/// `worldd entries back` (the module's notes).
pub(super) fn run(args: &[String]) -> i32 {
    let within = arg(args, "--within-s").map(|s| s.parse::<u64>());
    let (Some(dir), Some(old), Some(scratch), None | Some(Ok(1..=3600))) = (
        arg(args, "--dir"),
        arg(args, "--old"),
        arg(args, "--scratch"),
        &within,
    ) else {
        eprintln!(
            "usage: worldd entries back --dir <world folder> --old <the old build> --scratch <an empty folder> \
             [--kinds <the old release's library>] [--within-s <n>, 300]"
        );
        return 2;
    };
    let within = within
        .and_then(Result::ok)
        .map_or(ENTRIES_BACK_WITHIN, Duration::from_secs);
    let until = Instant::now() + within;
    let (dir, old, scratch) = (Path::new(dir), Path::new(old), Path::new(scratch));
    let kinds = arg(args, "--kinds").map(Path::new);
    let world = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("world")
        .to_owned();
    let building = dir.join(format!(".{ENTRIES_BACK}.new"));
    let not = |why: &str| {
        println!(
            "entries: {world}: not put back: {why}; the world keeps the entries it has, and the old build leaves out \
             what it cannot read"
        );
        let _ = std::fs::remove_dir_all(&building);
        3
    };
    let staged = dir.join(ENTRIES_BACK);
    let _ = std::fs::remove_dir_all(&staged);
    let _ = std::fs::remove_dir_all(&building);
    if !dir.join("entries").is_dir() {
        println!("entries: {world}: kept: no entries");
        return 0;
    }
    let ask = |entries: Option<&Path>| {
        let time = until.saturating_duration_since(Instant::now());
        if time.is_zero() {
            return Err(format!(
                "entries.back-late: not done within {} s",
                within.as_secs()
            ));
        }
        asked(old, dir, scratch, entries, time)
    };
    // The set takes its name whole, in one step: what a rollback finds under it is always one it can use.
    let in_place = |built: &Path| -> R<()> {
        let _ = std::fs::remove_dir_all(dir.join(ENTRIES_NEXT));
        std::fs::rename(built, &staged).map_err(io(&staged))?;
        std::fs::File::open(dir)
            .and_then(|f| f.sync_all())
            .map_err(io(dir))
    };
    // Nothing stands ready for an old build that would not start with what the world has.
    let refused = |why: &str| {
        println!(
            "refused: entries.made-not-ready: {world}: {why}; a release changed entries this world was made with, and \
             the old build does not say it starts with those"
        );
        let _ = std::fs::remove_dir_all(&building);
        ENTRIES_NOT_READY
    };
    let changed = |f: &Fork| !(f.was.is_empty() && f.gone.is_empty());
    let starts = |a: &Asked| a.fits && (a.roles || !other_roles(dir));
    let ends = |why: &str, changed: bool| match changed && !ask(None).is_ok_and(|a| starts(&a)) {
        true => refused(why),
        false => not(why),
    };
    // A swap that was killed is finished first; what an earlier stage left is no release's any more.
    let settled = settle_entries(dir);
    let fork = is_fork(dir).then(|| Fork::read(dir)).transpose();
    if let Err(why) = settled {
        let same = fork.is_ok_and(|f| f.is_none_or(|f| !changed(&f)));
        return ends(&why, !same);
    }
    let mut fork = match fork {
        Ok(f) => f,
        Err(why) => return ends(&why, true),
    };
    // Before the old build is asked anything: what a fork cannot do without if that build knows no entry of it but
    // those it was made with. It may take all the time there is and say nothing.
    let (mut ready, mut short) = (false, None);
    if let Some(f) = fork.as_ref().filter(|&f| changed(f)) {
        if let Err(why) = f.keep_left(dir) {
            println!(
                "entries: {world}: the release's entries were not kept beside those it was made with ({why}): its next \
                 move may find state it does not know, and hold a kind for it"
            );
        }
        let set = match f.gone.first() {
            Some(why) => Err(why.clone()),
            None => build(dir, &f.was).and_then(|b| in_place(&b)),
        };
        short = set.err();
        ready = short.is_none();
        if ready {
            println!(
                "entries: {world}: ready for an old build that takes no other: {} entries as the world was made with them",
                f.was.len()
            );
        }
    }
    let mut said = ask(None);
    if let Some(f) = &mut fork {
        f.knows = said.as_ref().is_ok_and(starts);
        if let Some(why) = short.filter(|_| !f.knows) {
            return refused(&why);
        }
        if ready && f.knows {
            println!(
                "entries: {world}: the old build starts with the entries a release put there: they stay, but for what \
                 it cannot read"
            );
            // Out of its name in one step, too.
            if let Err(e) = std::fs::rename(&staged, &building) {
                return not(&format!("{ENTRIES_BACK}: {e}"));
            }
            let _ = std::fs::remove_dir_all(&building);
            ready = false;
        }
    }
    let put = |kind: &str, e: &Earlier| {
        let why = match &e.lacks {
            None => String::new(),
            Some(keys) => {
                format!("; the old build does not name it, and its earlier entry has no {keys}")
            }
        };
        println!(
            "entries: {world}: put back {kind} {}..{} (from {}{why})",
            rev(&e.now),
            rev(&e.entry),
            e.from
        );
        for said in told(kind, &e.now, &e.entry) {
            println!("entries: {world}: {said}");
        }
    };
    if ready {
        for (kind, e) in fork.iter().flat_map(|f| &f.was) {
            put(kind, e);
        }
        // It would not start with the release's; it does with these, and then says what else it leaves out.
        if said.is_err() {
            said = ask(Some(&staged));
        }
    }
    // Whatever fails from here on, a set that is ready goes in.
    let only = |why: &str| {
        println!("entries: {world}: only the entries the world was made with are put back: {why}");
        let _ = std::fs::remove_dir_all(&building);
        0
    };
    let fails = |why: &str| if ready { only(why) } else { not(why) };
    let mixed = said.and_then(|a| {
        mix(
            dir,
            kinds,
            arg(args, "--old-hash").map(String::as_str),
            &a.left_out,
            fork.as_ref(),
        )
    });
    let mut mixed = match mixed {
        Ok(m) => m,
        Err(why) => return fails(&why),
    };
    let held = |m: &Mixed| {
        for h in &m.held {
            let (name, why) = h.split_once(": ").unwrap_or((h, ""));
            println!("kept: {name}: {world}: {why}");
        }
    };
    let kept: BTreeSet<&str> = mixed
        .held
        .iter()
        .filter_map(|h| h.split(": ").nth(1))
        .collect();
    if mixed.back.is_empty() && kept.is_empty() {
        println!("entries: {world}: the old build reads every entry: nothing to put back");
        return 0;
    }
    if mixed.back.is_empty() {
        held(&mixed);
        println!(
            "entries: {world}: nothing put back: {} kinds keep the release's entries, and the old build leaves out \
             those it cannot read",
            kept.len()
        );
        return 0;
    }
    // Tried once: the old build with the mix leaves out none of the kinds put back. Only then is it the set that is ready.
    let tried = || {
        build(dir, &mixed.back)?;
        let still = ask(Some(&building))
            .map_err(|why| format!("the old build was not tried on the mix: {why}"))?;
        let still: Vec<&str> = still
            .left_out
            .keys()
            .filter(|k| mixed.back.get(*k).is_some_and(|e| !e.made))
            .map(String::as_str)
            .collect();
        if !still.is_empty() {
            return Err(format!(
                "entries.still-unread: with their earlier entries the old build still leaves out {}",
                still.join(" ")
            ));
        }
        if until.saturating_duration_since(Instant::now()).is_zero() {
            return Err(format!(
                "entries.back-late: not done within {} s",
                within.as_secs()
            ));
        }
        if !ready {
            return in_place(&building);
        }
        exchange(&building, &staged)?;
        let _ = std::fs::remove_dir_all(&building);
        Ok(())
    };
    // With none but those a fork was made with, the set that is ready is the mix.
    if mixed.back.values().any(|e| !e.made) {
        if let Err(why) = tried() {
            let code = fails(&why);
            if !ready {
                return code;
            }
            mixed.back.retain(|_, e| e.made);
        }
        for (kind, e) in mixed.back.iter().filter(|(_, e)| !e.made) {
            put(kind, e);
        }
    }
    for l in &mixed.lost {
        let (name, rest) = l.split_once(": ").unwrap_or((l, ""));
        let (kind, why) = rest.split_once(": ").unwrap_or((rest, ""));
        if mixed.back.contains_key(kind) {
            println!("unserved: {name}: {world}: {kind}: put back all the same: {why}");
        }
    }
    held(&mixed);
    println!(
        "entries: {world}: {} put back for the old build, {} kept as the release has them",
        mixed.back.len(),
        kept.len()
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9512: which forms take a thing out of a slot, on entries as the library writes them.
    #[test]
    fn i9512_a_form_that_takes_out_of_a_slot_is_known() {
        let of = |forms: &str| {
            json::parse(&format!(
                r#"{{"slots": {{"inside": {{}}, "top": {{}}}}, "forms": {{"f": {forms}}}}}"#
            ))
            .unwrap()
        };
        let hand = r#"{"steps": [{"step": "take", "slot": "inside"}],
            "effects": [{"change": "reparent", "what": {"arg": "thing"}, "into": "actor_hand"}]}"#;
        assert!(takes_out(&of(hand), "inside"));
        assert!(!takes_out(&of(hand), "top"), "from the other slot");
        assert!(takes_out(
            &of(&hand.replace(r#", "slot": "inside""#, "")),
            "top"
        ));
        let put = hand.replace("actor_hand", "inside").replace("take", "put");
        assert!(!takes_out(&of(&put), "inside"), "into it");
        let itself = hand.replace(r#"{"arg": "thing"}"#, r#""this""#);
        assert!(!takes_out(&of(&itself), "inside"), "the thing itself");
        assert!(!takes_out(&of("{}"), "inside"));
        let both = r#"{"step": "take", "slot": "top"}, {"step": "take", "slot": "inside"}"#;
        let two = hand.replace(r#"{"step": "take", "slot": "inside"}"#, both);
        assert!(takes_out(&of(&two), "inside") && takes_out(&of(&two), "top"));
        // A slot for bodies and one for things: who gets up takes nothing out, and a thing taken out is nobody.
        let of = |forms: &str| {
            json::parse(&format!(
                r#"{{"slots": {{"spot": {{"admits": "body"}}, "under": {{"admits": "thing"}}}}, "forms": {{"f": {forms}}}}}"#
            ))
            .unwrap()
        };
        let up = r#"{"effects": [{"change": "reparent", "what": "actor", "into": "here"}]}"#;
        assert!(takes_out(&of(up), "spot"));
        assert!(!takes_out(&of(up), "under"), "a body that gets up");
        let hand = hand.replace(r#", "slot": "inside""#, "");
        assert!(takes_out(&of(&hand), "under"));
        assert!(!takes_out(&of(&hand), "spot"), "a thing taken out");
    }

    /// #9512: a kind keeps the release's entry while a thing has a link, or is in a slot, that the earlier one could not
    /// serve; with none, or a world that uses neither, it goes back.
    #[test]
    fn i9512_what_the_world_uses_of_the_release_keeps_its_entry() {
        let of = |text: &str| json::parse(text).unwrap();
        let earlier = of(r#"{"slots": {"inside": {}}}"#);
        let now = of(
            r#"{"slots": {"inside": {}}, "links": {"user": {"n": 1}}, "forms": {"out": {
            "steps": [{"step": "take", "slot": "inside"}],
            "effects": [{"change": "reparent", "what": {"arg": "thing"}, "into": "actor_hand"}]}}}"#,
        );
        let why =
            |things: R<Things>, now: &Json, then: &Json| in_use("test:box", now, then, &|| &things);
        assert!(
            why(Ok(Things::default()), &now, &earlier).is_empty(),
            "unused"
        );
        let unread = why(Err("no log".into()), &now, &earlier);
        assert_eq!(unread.len(), 2, "{unread:?}");
        assert!(
            unread[0].starts_with("entries.link-removed: test:box: link user is gone"),
            "{unread:?}"
        );
        assert!(
            unread[1].starts_with("entries.slot-unopened: test:box: "),
            "{unread:?}"
        );
        assert!(unread[1].contains("not read: no log"), "{unread:?}");
        assert!(
            why(Err("no log".into()), &now, &now).is_empty(),
            "nothing gone"
        );
        assert!(
            why(Err("no log".into()), &earlier, &now).is_empty(),
            "nothing gone the other way"
        );
    }
}
