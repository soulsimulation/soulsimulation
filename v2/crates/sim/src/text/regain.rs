//! Records that the store's files lost at their end (#9986). A file that ends where a record does reads as a whole one, so
//! only the copy saved last can tell. [`Store::regain`] compares the two once after a start, before anything is saved
//! over that copy.
//!
//! 1. **What the copy has and the store lacks goes to the end of the files,** each record as it is in the copy: a file
//!    only grows, and other words may lie where it was by now. A place in the middle that was damaged is not missing:
//!    `damage` mends it where it is.
//! 2. **An entry of the removal list comes back** unless the list has a newer one for the same words; an erasure always
//!    does. The entries are back before the words, so nothing that was hidden is seen.
//! 3. **No reference is given twice.** The caller has new words numbered from past every number that was used before
//!    ([`Store::number_from`]).

use std::collections::BTreeSet;

use super::saved::{Files, LOST, both, erased, lay, read};
use super::{
    Disk, FRAME, Grade, Id, KIND_UPLOAD, R, REMOVED, Removal, Storage, Store, TEXT, fs, lock,
    read_meta, read_removal, upload_name,
};

impl Store {
    /// Puts back what `last`, the copy saved last, has and this store lacks (rules 1 and 2): how many records that were.
    /// What is saved after it has to be copied anew.
    pub fn regain(&self, last: &Files) -> R<usize> {
        let (text, entries) = both(last);
        // Held throughout, so no removal falls between what is looked up and what is written.
        let mut list = lock(&self.list);
        let mut back = self.entries_lacking(&mut list, entries)?;
        let none = BTreeSet::new();
        let gone = erased(&read(entries, REMOVED, &none));
        // Read before the index is locked: the clock's thread takes that lock for every sentence it keeps.
        let saved = read(text, TEXT, &gone);
        let mut words = Vec::new();
        {
            let ix = lock(&self.index);
            let lost = ix.entries.iter().filter(|(r, _)| r.scope() == LOST);
            let lost = lost.map(|(_, e)| e.at..e.at + FRAME as u64 + u64::from(e.len));
            let lost: Vec<_> = lost.collect();
            for (at, body) in saved.bodies {
                let Some((kind, r, _, _)) = read_meta(body) else {
                    continue;
                };
                let end = at + FRAME + body.len();
                let filled = |place: &std::ops::Range<u64>| {
                    place.start < end as u64 && (at as u64) < place.end
                };
                if r.scope() != LOST && !ix.entries.contains_key(&r) && !lost.iter().any(filled) {
                    words.push((kind, r, &text[at..end]));
                }
            }
            // While an entry of the list is lost, it may have hidden any of these too (`damage`, rule 3).
            let filler = ix.history.iter().chain(&back).find(|e| e.fills()).copied();
            if let Some(filler) = filler {
                let known =
                    |r: &Id| ix.removed.contains_key(r) || back.iter().any(|e| e.reference == *r);
                let held = words.iter().filter(|w| !known(&w.1)).map(|w| Removal {
                    reference: w.1,
                    ..filler
                });
                let held: Vec<_> = held.collect();
                back.extend(held);
            }
        }
        if !back.is_empty() {
            let mut recs = Vec::new();
            back.iter().for_each(|e| e.framed(&mut recs));
            list.append(&recs).and_then(|_| list.sync())?;
            self.relist(&mut list, &recs)?;
        }
        let gone = {
            let ix = lock(&self.index);
            let gone = ix.removed.values().filter(|e| e.grade == Grade::Erased);
            gone.map(|e| e.reference).collect::<BTreeSet<Id>>()
        };
        let mut n = 0;
        for (kind, r, record) in &words {
            if *kind == KIND_UPLOAD && !gone.contains(r) {
                let name = format!("uploads/{}", upload_name(*r));
                if let Some((_, bytes)) = last.iter().find(|(file, _)| *file == name) {
                    self.lay_upload(*r, bytes)?;
                }
            }
            let mut whole = record.to_vec();
            lay(&mut whole, record, &gone);
            n = self.push(&whole)?;
        }
        self.wait(n)?;
        if !words.is_empty() {
            lock(&self.index).mended += 1;
        }
        Ok(back.len() + words.len())
    }

    /// The entries of `saved`, a copy of the removal list, that this store's list lacks (rule 2).
    fn entries_lacking(&self, list: &mut Disk, saved: &[u8]) -> R<Vec<Removal>> {
        let none = BTreeSet::new();
        let now = list.read()?;
        let (now_end, now, saved) = (
            now.len(),
            read(&now, REMOVED, &none).bodies,
            read(saved, REMOVED, &none).bodies,
        );
        let here: BTreeSet<&[u8]> = now.iter().map(|(_, b)| *b).collect();
        let there: BTreeSet<&[u8]> = saved.iter().map(|(_, b)| *b).collect();
        // What was held back at an opening is nobody's newer word.
        let newer = here.difference(&there).filter_map(|b| read_removal(b));
        let newer = newer.filter(|e| e.by.scope() != LOST);
        let newer: BTreeSet<Id> = newer.map(|e| e.reference).collect();
        // Where the list has a damaged or a filled place, the entry is not missing: `damage` puts it back there. Later it
        // would count as newer than what follows that place.
        let sound = now
            .iter()
            .filter(|(_, b)| !read_removal(b).is_some_and(|e| e.fills()));
        let sound: BTreeSet<usize> = sound.map(|(at, _)| *at).collect();
        let lacking = saved
            .iter()
            .filter(|(at, b)| !here.contains(b) && (*at >= now_end || sound.contains(at)));
        let lacking = lacking.filter_map(|(at, b)| Some((*at, read_removal(b)?)));
        // An entry that only fills a place counts while that place is not there again.
        let counts = |(at, e): &(usize, Removal)| match e.fills() {
            true => *at >= now_end,
            false => e.grade == Grade::Erased || !newer.contains(&e.reference),
        };
        Ok(lacking.filter(counts).map(|(_, e)| e).collect())
    }

    /// The file of the upload `r`, where it is not there.
    fn lay_upload(&self, r: Id, bytes: &[u8]) -> R<()> {
        let there = self.place.uploads()?.join(upload_name(r));
        match fs::exists(&there).map_err(super::io)? {
            true => Ok(()),
            false => self.write_upload(r, bytes),
        }
    }
}
