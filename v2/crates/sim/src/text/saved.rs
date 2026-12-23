//! What O20's backup saves of the store: its files as they are while they are whole, and mended from the copy saved
//! last when one is damaged. So a damaged file is never saved over a whole copy, and what is saved opens in every
//! build.
//!
//! Both files only grow and a record keeps its place (an erasure writes zeros where the words were), so what a damaged
//! place held lies in the last copy at the same bytes.
//!
//! 1. **A record is taken from the last copy** only when it starts at the byte where one is missing, checks, and ends
//!    within the damaged place. One that either copy's list erases is taken without its words.
//! 2. **Words that the last copy does not hold are lost.** Records without words fill their place in what is saved
//!    ([`LOST`]), so every record after it keeps its own. What follows the last whole record is left off, as an
//!    opening cuts a torn end.
//! 3. **A damaged removal list that the last copy does not mend is not saved** (`text-corrupt`), and no words beside
//!    it.
//! 4. **Nothing is saved over a copy that is damaged too**, or that does not open: which of the two is the better one is
//!    a person's to say.

use std::collections::BTreeSet;
use std::ops::Range;

use replica::ids::{Id, Scope};
use replica::world_model::Audience;

use super::{
    FRAME, Grade, KIND_TEXT, MAX_TEXT, META, R, REMOVAL, REMOVED, TEXT, frame, headed, meta,
    read_meta, read_removal, refuse, whole,
};

/// A copy of the store as the backup packs it: each file's path under the store's folder and its bytes. The copy of
/// the removal list alone has it under no name.
pub type Files = Vec<(String, Vec<u8>)>;

/// The scope of the references of the records that fill a lost place (rule 2): nobody mints in it, and no log names one.
pub const LOST: Scope = Scope(*b"souls/text/lost!");

/// A copy to be saved in the place of a damaged one.
#[derive(Debug)]
pub struct Mended {
    pub files: Files,
    /// How many damaged places its files have; none when only an end was torn.
    pub places: usize,
}

/// A file read as an opening reads it, over its damaged places.
struct Read<'a> {
    bodies: Vec<&'a [u8]>,
    /// Each from the byte where a record should start to the next whole one, or to the file's end.
    gaps: Vec<Range<usize>>,
}

fn read<'a>(b: &'a [u8], name: &str, gone: &BTreeSet<Id>) -> Read<'a> {
    let (mut bodies, mut gaps) = (Vec::new(), Vec::new());
    let mut at = 0;
    while at < b.len() {
        if let Some(end) = ends(b, name, at, gone) {
            bodies.push(&b[at + FRAME..end]);
            at = end;
            continue;
        }
        let next = (at + 1..b.len()).find(|&next| whole(b, name, next));
        let next = next.unwrap_or(b.len());
        gaps.push(at..next);
        at = next;
    }
    Read { bodies, gaps }
}

/// Where the record at byte `at` ends, if it is whole or an erasure cut short: one of the references `gone` that takes
/// no whole record along.
fn ends(b: &[u8], name: &str, at: usize, gone: &BTreeSet<Id>) -> Option<usize> {
    let end = at + FRAME + headed(b, name, at)?;
    let body = b.get(at + FRAME..end)?;
    let cut_short = || {
        read_meta(body).is_some_and(|(_, r, _, _)| gone.contains(&r))
            && !(at + 1..end).any(|next| whole(b, name, next))
    };
    (whole(b, name, at) || cut_short()).then_some(end)
}

/// Whether `gap` is an end that a write or a power cut left half done, and no damage. An entry of the list has one
/// length, so one that is all there and does not check is damage.
fn torn(b: &[u8], name: &str, gap: &Range<usize>) -> bool {
    let left = b.len() - gap.start;
    let Some(len) = b.get(gap.start..gap.start + FRAME) else {
        return true;
    };
    let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize;
    gap.end == b.len()
        && match name {
            REMOVED => left < FRAME + REMOVAL,
            _ => len >= left - FRAME,
        }
}

/// The references that a list erases: for good, whatever follows.
fn erased(list: &Read) -> BTreeSet<Id> {
    let entries = list.bodies.iter().filter_map(|b| read_removal(b));
    entries
        .filter(|e| e.grade == Grade::Erased)
        .map(|e| e.reference)
        .collect()
}

/// `b` with each of its `gaps` mended from `saved`, the same file as it was saved last (rules 1 to 3).
fn mend(
    b: &[u8],
    name: &str,
    gaps: &[Range<usize>],
    saved: &[u8],
    gone: &BTreeSet<Id>,
) -> R<Vec<u8>> {
    let mut out = b.to_vec();
    for gap in gaps {
        let last = gap.end == b.len();
        // The records the last copy holds from the gap's first byte on, by their ends.
        let mut held = vec![gap.start];
        let mut at = gap.start;
        while let Some(end) = ends(saved, name, at, gone).filter(|end| *end <= gap.end) {
            held.push(end);
            at = end;
        }
        // As many of them as leave a rest that can be left off or filled.
        let fits = |at: &usize| match (gap.end - at, name) {
            (0, _) => true,
            (left, REMOVED) => last && left < FRAME + REMOVAL,
            (left, _) => last || left >= FRAME + META,
        };
        let Some(n) = held.iter().rposition(fits) else {
            return refuse(
                "text-corrupt",
                format!(
                    "{name}: damaged at byte {}, and the copy saved last does not mend it",
                    gap.start
                ),
            );
        };
        for w in held[..=n].windows(2) {
            lay(&mut out[w[0]..w[1]], &saved[w[0]..w[1]], gone);
        }
        match last {
            true => out.truncate(held[n]),
            false => fill(&mut out[..gap.end], held[n])?,
        }
    }
    Ok(out)
}

/// A record of the last copy in its place; one that is erased since without its words.
fn lay(to: &mut [u8], record: &[u8], gone: &BTreeSet<Id>) {
    to.copy_from_slice(record);
    let body = &record[FRAME..];
    if read_meta(body).is_some_and(|(kind, r, _, _)| kind == KIND_TEXT && gone.contains(&r)) {
        let mut wiped = body[..META].to_vec();
        wiped.resize(body.len(), 0);
        let mut record = Vec::with_capacity(to.len());
        frame(&mut record, &wiped);
        to.copy_from_slice(&record);
    }
}

/// Records without words from byte `at` to the end of `to`, each for no reader and under a reference of its own place.
fn fill(to: &mut [u8], mut at: usize) -> R<()> {
    const LEAST: usize = FRAME + META;
    while at < to.len() {
        let left = to.len() - at;
        let mut n = left.min(LEAST + MAX_TEXT);
        if (1..LEAST).contains(&(left - n)) {
            n -= LEAST;
        }
        let (Some(place), Some(nobody)) = (Id::new(LOST, at as u64), Id::new(LOST, 0)) else {
            return refuse("text-corrupt", format!("no reference for byte {at}"));
        };
        let mut body = meta(KIND_TEXT, place, Audience::Of(nobody), nobody);
        body.resize(n - FRAME, 0);
        let mut record = Vec::with_capacity(n);
        frame(&mut record, &body);
        to[at..at + n].copy_from_slice(&record);
        at += n;
    }
    Ok(())
}

fn file<'a>(files: &'a Files, name: &str) -> Option<&'a [u8]> {
    let found = files.iter().find(|(n, _)| n == name);
    found.map(|(_, b)| b.as_slice())
}

/// The store's two files in a copy: the words, none in a copy of the list alone, and the list.
fn both(files: &Files) -> (&[u8], &[u8]) {
    let list = file(files, REMOVED).or_else(|| file(files, ""));
    let text = file(files, TEXT);
    (text.unwrap_or_default(), list.unwrap_or_default())
}

/// What is saved in the place of `files`, a copy of the store or of its removal list alone: `None` when they are whole,
/// so they are saved as they are. `last` gives the copy saved last, `None` when there is none; it is asked only for a
/// file that is not whole. A refusal means that nothing is to be saved (rules 3 and 4).
///
/// It reads every byte once, so it is for a copy that has changed, and never for the clock's thread.
pub fn mended(files: &Files, last: &dyn Fn() -> R<Option<Files>>) -> R<Option<Mended>> {
    let (text, list) = both(files);
    let entries = read(list, REMOVED, &BTreeSet::new());
    let mut gone = erased(&entries);
    if entries.gaps.is_empty() && read(text, TEXT, &gone).gaps.is_empty() {
        return Ok(None);
    }
    let saved = last()?.unwrap_or_default();
    let (saved_text, saved_list) = both(&saved);
    gone.extend(erased(&read(saved_list, REMOVED, &BTreeSet::new())));
    for (b, name) in [(saved_list, REMOVED), (saved_text, TEXT)] {
        let gaps = read(b, name, &gone).gaps;
        if let Some(gap) = gaps.iter().find(|gap| !torn(b, name, gap)) {
            return refuse(
                "text-corrupt",
                format!(
                    "the copy saved last is damaged too: {name} at byte {}",
                    gap.start
                ),
            );
        }
    }
    let words = read(text, TEXT, &gone);
    let places = |b: &[u8], name: &str, r: &Read| {
        let damaged = r.gaps.iter().filter(|gap| !torn(b, name, gap));
        damaged.count()
    };
    let places = places(list, REMOVED, &entries) + places(text, TEXT, &words);
    let new_list = mend(list, REMOVED, &entries.gaps, saved_list, &gone)?;
    let new_text = mend(text, TEXT, &words.gaps, saved_text, &gone)?;
    let mut files = files.clone();
    for (name, b) in &mut files {
        match name.as_str() {
            TEXT => b.clone_from(&new_text),
            REMOVED | "" => b.clone_from(&new_list),
            _ => {}
        }
    }
    Ok(Some(Mended { files, places }))
}
