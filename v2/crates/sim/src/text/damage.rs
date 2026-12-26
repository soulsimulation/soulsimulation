//! Damage in the store's files (#9986): a damaged record costs that record, never the world, and nothing that was hidden
//! comes back.
//!
//! Each record keeps the byte it starts at, so a damaged one is mended or filled in its place, and no file gets shorter.
//! What fills a place is a record as every build reads them.
//!
//! 1. **What the checksum mends is mended:** a record of which only the length is damaged, and an entry of the removal
//!    list with one damaged byte.
//! 2. **Other damaged words are lost, and only they.** Records without words fill their place, each under a reference
//!    of its own ([`LOST`]); the log's reference to the lost words is an unknown one. Their bytes are kept beside the
//!    file for a person ([`Place::keep`]), unless they may be erased words.
//! 3. **A damaged entry of the removal list holds back every word there is** that is not removed already: each is hidden
//!    by an entry whose `by` is a place of the list and no person. Those entries count while a filled place is in the
//!    list. They are written before the place is filled, so a power cut between leaves a list still damaged.
//! 4. **What a copy saved before still has is put back** ([`Store::mended`]), into the files and into what is served; a
//!    mended list lets go of what it held back. An erased word is put back without its words, and one lost in a place
//!    that has been hidden since comes back hidden.
//! 5. **A removal reaches lost words too.** The places that may have been a removed author's are removed with their words
//!    ([`Store::written_by`]): an erased one is given up, and with it goes what was kept of its bytes.

use std::path::PathBuf;

use super::saved::{Back, erased, fill, lay, read, torn};
use super::{
    BTreeMap, BTreeSet, Disk, Entry, FRAME, File, Files, Grade, Id, Index, LEAST, LOST, Mended,
    Place, R, REMOVAL, REMOVED, Removal, Storage, Store, TEXT, Write, fs, headed, io, lock, mended,
    read_meta, read_removal, refuse, sync_dir, whole,
};

/// One entry of the removal list with its frame: they are all of this length.
const SLOT: usize = FRAME + REMOVAL;
/// How far past the highest known reference a store with lost words goes on: the lost ones may have been higher, and no
/// words may get a reference that the log has for others.
pub(super) const UNKNOWN: u64 = 1 << 20;
/// Set in the reference of a filled entry's place, so it is never one of the words' places.
const LISTED: u64 = 1 << 52;

/// What damage costs a store now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Harm {
    /// Places of lost words that are not given up.
    pub lost: usize,
    /// Words held back until the removal list is mended (rule 3).
    pub held: usize,
}

/// A file of damaged bytes beside the words.
pub(super) struct Kept {
    path: PathBuf,
    at: u64,
    len: u64,
    /// The author that the bytes name, where they are one record's by its length.
    author: Option<Id>,
}

impl Kept {
    /// Whether some of them lay where `e` is.
    pub(super) fn of(&self, e: &Entry) -> bool {
        self.at < e.at + FRAME as u64 + u64::from(e.len) && e.at < self.at + self.len
    }
}

impl Removal {
    /// Whether it fills the place of a damaged entry (rule 3).
    pub(super) fn fills(&self) -> bool {
        self.by.scope() == LOST && self.reference == self.by
    }
}

/// Both files as they are once opened, and what they say.
pub(super) struct Opened {
    pub text: Vec<u8>,
    pub removed: BTreeMap<Id, Removal>,
    pub history: Vec<Removal>,
    pub kept: Vec<Kept>,
}

/// Reads both files, cuts their torn tails and mends or fills what is damaged (rules 1 to 3).
pub(super) fn open(text: &mut Disk, list: &mut Disk, place: &Place) -> R<Opened> {
    let (mut entries, broken) = open_list(list, place)?;
    let gone = erased(&read(&entries, REMOVED, &BTreeSet::new()));
    let words = open_text(text, place, &gone)?;
    if let Some(first) = broken.first() {
        let by = listed(*first)?;
        let (removed, _) = replay(&entries, true);
        let held = |r: Id| Removal {
            reference: r,
            by,
            when_us: 0,
            grade: Grade::Hidden,
        };
        let mut recs = Vec::new();
        for (_, body) in read(&words, TEXT, &gone).bodies {
            if let Some((_, r, _, _)) = read_meta(body).filter(|m| !removed.contains_key(&m.1)) {
                held(r).framed(&mut recs);
            }
        }
        list.append(&recs).and_then(|_| list.sync())?;
        entries.extend_from_slice(&recs);
        for at in broken {
            let mut filler = Vec::with_capacity(SLOT);
            Removal {
                by: listed(at)?,
                ..held(listed(at)?)
            }
            .framed(&mut filler);
            let damaged = &mut entries[at..at + SLOT];
            place.keep(REMOVED, at, damaged)?;
            place.overwrite(REMOVED, at as u64, &filler)?;
            damaged.copy_from_slice(&filler);
        }
    }
    let (removed, history) = replay(&entries, false);
    Ok(Opened {
        text: words,
        removed,
        history,
        kept: place.kept()?,
    })
}

/// The reference that fills the entry at byte `at` of the removal list.
fn listed(at: usize) -> R<Id> {
    match Id::new(LOST, LISTED | at as u64) {
        Some(id) => Ok(id),
        None => refuse("text-corrupt", format!("no reference for byte {at}")),
    }
}

/// `b` without its torn tail, in the file too.
fn cut(disk: &mut Disk, b: &mut Vec<u8>, at: usize) -> R<()> {
    disk.truncate(at as u64)?;
    disk.sync()?;
    b.truncate(at);
    Ok(())
}

/// The removal list with what mends of it mended, and the places of the entries that do not.
fn open_list(disk: &mut Disk, place: &Place) -> R<(Vec<u8>, Vec<usize>)> {
    let mut b = disk.read()?;
    let mut broken = Vec::new();
    let gaps = read(&b, REMOVED, &BTreeSet::new()).gaps;
    for gap in gaps {
        let left = gap.len() % SLOT;
        if left > 0 && gap.end < b.len() {
            let detail = format!("removed: no entries fit at byte {}", gap.start);
            return refuse("text-corrupt", detail);
        }
        for at in (gap.start..gap.end - left).step_by(SLOT) {
            let Some(entry) = righted(&b[at..at + SLOT]) else {
                broken.push(at);
                continue;
            };
            place.overwrite(REMOVED, at as u64, &entry)?;
            b[at..at + SLOT].copy_from_slice(&entry);
        }
        if left > 0 {
            cut(disk, &mut b, gap.end - left)?;
        }
    }
    Ok((b, broken))
}

/// The entry that `slot` was before its length or any one byte was damaged: the only one so near that checks.
fn righted(slot: &[u8]) -> Option<Vec<u8>> {
    let mut b = slot.to_vec();
    b[..4].copy_from_slice(&(REMOVAL as u32).to_le_bytes());
    if whole(&b, REMOVED, 0) {
        return Some(b);
    }
    let mut found = None;
    let mut b = slot.to_vec();
    for at in 0..b.len() {
        let was = b[at];
        for turned in 1..=u8::MAX {
            b[at] = was ^ turned;
            if whole(&b, REMOVED, 0) && found.replace(b.clone()).is_some() {
                return None;
            }
        }
        b[at] = was;
    }
    found
}

/// The words' file with every damaged place mended or filled; the references `gone` are erased.
fn open_text(disk: &mut Disk, place: &Place, gone: &BTreeSet<Id>) -> R<Vec<u8>> {
    let mut b = disk.read()?;
    let found = read(&b, TEXT, gone);
    let gaps = found.gaps;
    if gaps.is_empty() {
        return Ok(b);
    }
    // An erased one that no record is of may be what is damaged.
    let known: BTreeSet<Id> = found
        .bodies
        .iter()
        .filter_map(|(_, body)| read_meta(body).map(|m| m.1))
        .collect();
    let erased = !gone.is_subset(&known);
    for gap in gaps {
        let at = gap.start;
        let mut damaged = b[gap.clone()].to_vec();
        if damaged.len() >= LEAST {
            let len = (damaged.len() - FRAME) as u32;
            damaged[..4].copy_from_slice(&len.to_le_bytes());
            if whole(&damaged, TEXT, 0) {
                place.overwrite(TEXT, at as u64, &damaged[..4])?;
                b[gap].copy_from_slice(&damaged);
                continue;
            }
        }
        if torn(&b, TEXT, &gap) {
            cut(disk, &mut b, at)?;
            continue;
        }
        if gap.len() < LEAST {
            return refuse("text-corrupt", format!("text: no record fits at byte {at}"));
        }
        if !erased {
            place.keep(TEXT, at, &b[gap.clone()])?;
        }
        fill(&mut damaged, at)?;
        place.overwrite(TEXT, at as u64, &damaged)?;
        b[gap].copy_from_slice(&damaged);
    }
    Ok(b)
}

/// The latest removal of each reference not restored, and every entry in order. `damaged`: an entry of the list is
/// lost, as while a filled place is in it, so what is held back counts.
fn replay(list: &[u8], damaged: bool) -> (BTreeMap<Id, Removal>, Vec<Removal>) {
    let list = read(list, REMOVED, &BTreeSet::new()).bodies;
    let history: Vec<Removal> = list.iter().filter_map(|(_, b)| read_removal(b)).collect();
    let held = damaged || history.iter().any(Removal::fills);
    let mut removed = BTreeMap::new();
    for e in &history {
        if e.fills() || (e.by.scope() == LOST && !held) {
            continue;
        }
        match e.grade {
            Grade::Restored => removed.remove(&e.reference),
            _ => removed.insert(e.reference, *e),
        };
    }
    (removed, history)
}

impl Place {
    /// Keeps the damaged bytes of the file `name` at byte `at` in a file beside it, `<name>.damaged-<at>`, never over
    /// others that are there. No copy or export takes it.
    fn keep(&self, name: &str, at: usize, bytes: &[u8]) -> R<()> {
        let Place::Dir(dir, _) = self else {
            return Ok(());
        };
        let mut path = dir.join(format!("{name}.damaged-{at}"));
        for more in 1.. {
            match fs::read(&path) {
                Ok(there) if there == bytes => return Ok(()),
                Ok(_) => path = dir.join(format!("{name}.damaged-{at}-{more}")),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) => return Err(io(e)),
            }
        }
        let half = path.with_extension(format!("damaged-{at}.incoming"));
        let mut f = File::create(&half).map_err(io)?;
        f.write_all(bytes).and_then(|_| f.sync_data()).map_err(io)?;
        fs::rename(&half, &path).map_err(io)?;
        sync_dir(dir)
    }

    /// What is kept beside the words so; a file that a power cut left half written goes.
    fn kept(&self) -> R<Vec<Kept>> {
        let mut out = Vec::new();
        let Place::Dir(dir, _) = self else {
            return Ok(out);
        };
        for e in fs::read_dir(dir).map_err(io)? {
            let e = e.map_err(io)?;
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(at) = name.strip_prefix("text.damaged-") else {
                continue;
            };
            if name.ends_with(".incoming") {
                fs::remove_file(e.path()).map_err(io)?;
                continue;
            }
            let Some(at) = at.split('-').next().and_then(|at| at.parse().ok()) else {
                continue;
            };
            let bytes = fs::read(e.path()).map_err(io)?;
            let one = headed(&bytes, TEXT, 0).is_some_and(|len| FRAME + len == bytes.len());
            let named = bytes.get(FRAME..).and_then(read_meta);
            out.push(Kept {
                path: e.path(),
                at,
                len: bytes.len() as u64,
                author: named.filter(|_| one).map(|(_, _, _, author)| author),
            });
        }
        Ok(out)
    }
}

impl Index {
    /// Whether the words lost at the place `e` were surely none of `authors`: what is kept of their bytes names an
    /// author the store knows, and more than one damaged byte away from each of these.
    pub(super) fn names_another(&self, e: &Entry, authors: &BTreeSet<Id>) -> bool {
        let far = |a: &Id, b: &Id| {
            let bytes = |id: &Id| [&id.scope().0[..], &id.counter().to_le_bytes()].concat();
            let pairs = bytes(a).into_iter().zip(bytes(b));
            pairs.filter(|(x, y)| x != y).count() > 1
        };
        let another = |kept: &Kept| {
            kept.author.is_some_and(|a| {
                authors.iter().all(|b| far(&a, b)) && self.entries.values().any(|e| e.author == a)
            })
        };
        let mut kept = self.kept.iter().filter(|kept| kept.of(e)).peekable();
        kept.peek().is_some() && kept.all(another)
    }
}

impl Store {
    /// What damage costs the store now.
    pub fn harm(&self) -> Harm {
        let ix = lock(&self.index);
        let grade = |r: &Id| ix.removed.get(r).map(|x| x.grade);
        let places = ix.entries.keys().filter(|r| r.scope() == LOST);
        let held = |r: &&Removal| r.by.scope() == LOST && r.reference.scope() != LOST;
        Harm {
            lost: places.filter(|r| grade(r) != Some(Grade::Erased)).count(),
            held: ix.removed.values().filter(held).count(),
        }
    }

    /// What is saved in the place of `files`, a copy of this store's files ([`mended`]). What the copy saved last still
    /// has of a damaged place is put back into the store first, so the file is mended with its copy.
    pub fn mended(&self, files: &Files, last: &dyn Fn() -> R<Option<Files>>) -> R<Option<Mended>> {
        let Some(found) = mended(files, last)? else {
            return Ok(None);
        };
        if !self.put_back(&found.back)? {
            return Ok(Some(found));
        }
        // The words up to where they were copied, so each upload among them is in the copy; the list as it is now.
        let mut now = files.clone();
        for (name, b) in &mut now {
            match name.as_str() {
                TEXT => *b = self.place.read_at(TEXT, 0, b.len())?,
                REMOVED | "" => *b = lock(&self.list).read()?,
                _ => {}
            }
        }
        let files = mended(&now, last)?.map_or(now, |m| m.files);
        Ok(Some(Mended { files, ..found }))
    }

    /// Puts each of `back` in its place, where the file still holds what it was found for: whether any was put.
    fn put_back(&self, back: &[Back]) -> R<bool> {
        // Held throughout, so no removal falls between what is looked up and what is written.
        let mut list = lock(&self.list);
        let mut any = false;
        for b in back {
            if self.place.read_at(b.name, b.at as u64, b.old.len())? != b.old {
                continue;
            }
            any |= match b.name {
                REMOVED => self.put_entries(&mut list, b)?,
                _ => self.put_words(&mut list, b)?,
            };
        }
        Ok(any)
    }

    /// Entries of the removal list in their places again: what they removed is removed, and once no place is filled any
    /// more nothing is held back.
    fn put_entries(&self, list: &mut Disk, b: &Back) -> R<bool> {
        self.place.overwrite(REMOVED, b.at as u64, &b.new)?;
        self.relist(list, &b.new)?;
        Ok(true)
    }

    /// Takes the removal list in as its file is now; `new` are the entries that are new there, and what they erase is
    /// wiped.
    pub(super) fn relist(&self, list: &mut Disk, new: &[u8]) -> R<()> {
        let now = list.read()?;
        let mut wipe = Vec::new();
        {
            let mut ix = lock(&self.index);
            (ix.removed, ix.history) = replay(&now, false);
            ix.mended += 1;
            for r in erased(&read(new, REMOVED, &BTreeSet::new())) {
                wipe.extend(ix.entries.get(&r).map(|e| (r, *e)));
            }
        }
        for (r, e) in wipe {
            self.wipe(r, e)?;
        }
        Ok(())
    }

    /// Words in their place again (rule 4). Nothing where the place was given up since.
    fn put_words(&self, list: &mut Disk, b: &Back) -> R<bool> {
        let none = BTreeSet::new();
        let (mut new, mut hide, mut entries) = (b.new.clone(), Vec::new(), Vec::new());
        {
            let ix = lock(&self.index);
            // The filled places that are removed by now.
            let mut removed = Vec::new();
            for (at, body) in read(&b.old, TEXT, &none).bodies {
                let place = read_meta(body).filter(|m| m.1.scope() == LOST);
                if let Some(r) = place.and_then(|m| ix.removed.get(&m.1)) {
                    removed.push((at..at + FRAME + body.len(), *r));
                }
            }
            if removed.iter().any(|(_, r)| r.grade == Grade::Erased) {
                return Ok(false);
            }
            let gone = ix.removed.values().filter(|r| r.grade == Grade::Erased);
            let gone: BTreeSet<Id> = gone.map(|r| r.reference).collect();
            for (at, body) in read(&b.new, TEXT, &none).bodies {
                let Some((kind, reference, audience, author)) = read_meta(body) else {
                    continue;
                };
                let end = at + FRAME + body.len();
                lay(&mut new[at..end], &b.new[at..end], &gone);
                let hidden = removed
                    .iter()
                    .find(|(place, _)| place.start < end && at < place.end);
                if let Some((_, r)) = hidden.filter(|_| !ix.removed.contains_key(&reference)) {
                    hide.push(Removal { reference, ..*r });
                }
                let e = Entry {
                    kind,
                    audience,
                    author,
                    at: (b.at + at) as u64,
                    len: body.len() as u32,
                    n: 0,
                };
                entries.push((reference, e));
            }
        }
        // Hidden before they are there.
        if !hide.is_empty() {
            self.enter(list, &hide)?;
        }
        self.place.overwrite(TEXT, b.at as u64, &new)?;
        let place = b.at as u64..(b.at + new.len()) as u64;
        let mut ix = lock(&self.index);
        ix.entries
            .retain(|r, e| r.scope() != LOST || !place.contains(&e.at));
        for (r, e) in &entries {
            if r.scope() == ix.minter.scope() {
                ix.minter.past(r.counter());
            }
            ix.entries.insert(*r, *e);
        }
        ix.mended += 1;
        drop(ix);
        // Nothing is lost there any more, so nothing of it is kept.
        if entries.iter().all(|(r, _)| r.scope() != LOST) {
            for (_, e) in &entries {
                self.drop_kept(e)?;
            }
        }
        Ok(true)
    }

    /// Deletes the damaged bytes that are kept of the place of `e`.
    pub(super) fn drop_kept(&self, e: &Entry) -> R<()> {
        let mut ix = lock(&self.index);
        let Some(first) = ix.kept.iter().position(|kept| kept.of(e)) else {
            return Ok(());
        };
        let mut first = Some(first);
        while let Some(n) = first {
            fs::remove_file(&ix.kept[n].path).map_err(io)?;
            ix.kept.remove(n);
            first = ix.kept.iter().position(|kept| kept.of(e));
        }
        match &self.place {
            Place::Dir(dir, _) => sync_dir(dir),
            Place::Mem(_) => Ok(()),
        }
    }
}
