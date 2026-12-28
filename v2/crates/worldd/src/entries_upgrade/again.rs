//! The second look at the entries a release staged, at the first start on them.
//!
//! A stage judges them while the world runs on ([`super::plan`]); the deploy swaps them in minutes later, or a world
//! asleep starts on them days later. Who came to use something in between (sat down in a seat that goes) is asked once
//! more here, before the start reads any entry:
//!
//! - Only at the first start after a swap: `entries.served` still names the set in `entries.before`, not the one in
//!   `entries/`. Any other start reads two digests and goes on. A rehearsal's copy has no `entries.before`; nor has a
//!   world started in the instant between a killed swap's two steps, which takes the set as it came.
//! - Nothing can begin between the look and the step after it: the world does not run yet.
//! - Judged as the stage judges, from the set served last to the one that came. The world is read from its disk only
//!   where something goes that somebody could use, and one that cannot be read holds every such kind.
//! - A kind held gets its old file back: the mix is written whole beside `entries/`, built from as a start builds, and
//!   changes places with it in one step. A mix that does not build is the whole old set. `entries.before` is only read,
//!   so a rollback has it whole. `entries.held` names what is kept before the step, so a kill leaves it right.
//! - A kill anywhere leaves a set that is whole, and the next start looks again.
//!
//! The next release's stage looks first too, where the world was never started on the set it has: that one would
//! otherwise compare two releases that both lack what the world still uses.
//!
//! Nothing here stops a start. One that cannot put a file back says so (`entries.not-looked-again`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sim::clock::Clock as _;
use supervisor::deploy::{ENTRIES_BEFORE, ENTRIES_SERVED, entries_digest};

use super::{Made, R, copy_owned, exchange, io, judge, name_of, sha256, sync_all, world_entries};
use crate::held_entries::{Kept, Things};
use crate::serve;
use crate::watchdog::Real;

/// The mix, as it is written beside `entries/`.
const MIX: &str = ".entries.mix";

/// Whether the world at `dir` has a set in `entries/` it was never started on, and in `entries.before` the one it
/// served last.
fn fresh(dir: &Path) -> bool {
    let Ok(served) = std::fs::read_to_string(dir.join(ENTRIES_SERVED)) else {
        return false;
    };
    let is = |name: &str| entries_digest(&dir.join(name)).as_deref() == Some(served.trim());
    dir.join(ENTRIES_BEFORE).is_dir() && !is("entries") && is(ENTRIES_BEFORE)
}

/// The look, and what it did, a line each; none where this is no first start on a set, or nothing could be in the way.
fn look(dir: &Path) -> R<Vec<String>> {
    if !fresh(dir) {
        return Ok(Vec::new());
    }
    let mut clock = Real::start();
    let began = clock.now();
    let (live, before) = (dir.join("entries"), dir.join(ENTRIES_BEFORE));
    let (mut was, mut now) = (BTreeMap::new(), BTreeMap::new());
    world_entries(&before, &mut was)?;
    world_entries(&live, &mut now)?;
    let came: BTreeMap<_, _> = now
        .iter()
        .map(|(k, (_, e))| (k.clone(), e.clone()))
        .collect();
    // What a rollback took out before counts here as it did for the stage: a value may be by that release's entry.
    let made = Made::read(dir)?;
    let mut left = BTreeMap::new();
    for (kind, (path, _)) in &was {
        let hash = sha256(&std::fs::read(path).map_err(io(path))?);
        if let Some(entry) = made.left(dir, name_of(path), &hash) {
            left.insert(kind.as_str(), entry);
        }
    }
    let read = std::cell::OnceCell::new();
    let things = || read.get_or_init(|| Things::read(dir));
    let mut held = BTreeMap::new();
    judge(
        &was,
        &came,
        &things,
        &left,
        &mut held,
        &mut Vec::new(),
        &|_| Ok(Vec::new()),
    )?;
    if read.get().is_none() {
        return Ok(Vec::new());
    }
    let changed = |kind: &str| {
        let (old, new) = (was.get(kind), came.get(kind));
        old.zip(new)
            .is_some_and(|((_, old), new)| old.to_json() != new.to_json())
    };
    held.retain(|kind, _| changed(kind));
    let mut looked = |n: usize| {
        format!(
            "looked again at who uses what goes, in {} ms: {n} kinds keep the world's own entry",
            (clock.now() - began) / 1000
        )
    };
    if held.is_empty() {
        return Ok(vec![looked(0)]);
    }
    let mut lines: Vec<String> = held.values().flatten().cloned().collect();

    let mix = dir.join(MIX);
    let owner = std::fs::metadata(&live).map_err(io(&live))?;
    let owner = (
        std::os::unix::fs::MetadataExt::uid(&owner),
        std::os::unix::fs::MetadataExt::gid(&owner),
    );
    let anew = |from: &Path| -> R<()> {
        let _ = std::fs::remove_dir_all(&mix);
        copy_owned(from, &mix, owner.0, owner.1)
    };
    anew(&live)?;
    for kind in held.keys() {
        let (old, new) = (&was[*kind].0, &now[*kind].0);
        let under = |p: &Path, root: &Path| -> R<_> {
            Ok(mix.join(p.strip_prefix(root).map_err(|e| e.to_string())?))
        };
        let (to, gone) = (under(old, &before)?, under(new, &live)?);
        if to != gone {
            std::fs::remove_file(&gone).map_err(io(&gone))?;
        }
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(io(folder))?;
        }
        std::fs::copy(old, &to).map_err(io(&to))?;
        std::os::unix::fs::chown(&to, Some(owner.0), Some(owner.1)).map_err(io(&to))?;
    }
    let mut offered: BTreeSet<String> = held.keys().map(|k| (*k).to_owned()).collect();
    let facts = dir.join("facts.json");
    let facts = std::fs::read_to_string(&facts).map_err(io(&facts))?;
    let mut entries = Vec::new();
    serve::entries(&mix, &mut entries)?;
    if let Err(e) = serve::build_with(None, &facts, &entries) {
        anew(&before)?;
        offered = was.keys().filter(|k| changed(k)).cloned().collect();
        lines.extend(
            offered
                .iter()
                .filter(|k| !held.contains_key(k.as_str()))
                .map(|k| {
                    format!(
                        "entries.build-refused: {k}: it does not build beside the entries kept: {e}"
                    )
                }),
        );
    }
    sync_all(&mix)?;
    Kept::read(dir).with(Kept::of(&lines), &offered).write(dir);
    in_place(&mix, &live)?;
    let _ = std::fs::remove_dir_all(&mix);
    lines.push(looked(offered.len()));
    Ok(lines)
}

/// The two folders change places in one step; on a disk that has none, in two. A kill between those leaves the world no
/// `entries/`, and its start puts `entries.before` back ([`crate::missing_entries`]).
fn in_place(mix: &Path, live: &Path) -> R<()> {
    match exchange(mix, live) {
        Err(why) if why.starts_with("entries.no-exchange") => {
            let out = live.with_file_name(format!("{MIX}.out"));
            let _ = std::fs::remove_dir_all(&out);
            std::fs::rename(live, &out).map_err(io(live))?;
            std::fs::rename(mix, live).map_err(io(mix))?;
            let _ = std::fs::remove_dir_all(&out);
            Ok(())
        }
        done => done,
    }
}

/// The start of the world at `dir`, before it reads its entries: what the look did, in its log.
pub(crate) fn at_start(dir: &Path) {
    for line in said(dir) {
        eprintln!("worldd: {line}");
    }
}

/// The look's lines; one that failed left the entries as they came, and says so.
pub(super) fn said(dir: &Path) -> Vec<String> {
    look(dir).unwrap_or_else(|why| {
        vec![format!(
            "entries.not-looked-again: who uses what the release's entries no longer have was not asked, they came in \
             as staged: {why}"
        )]
    })
}
