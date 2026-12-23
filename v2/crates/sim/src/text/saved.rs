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
//!    opening cuts a torn end. A place that an opening filled so (`damage`) counts as damaged here too: what the last
//!    copy holds of it is saved, and put back into the store itself ([`super::Store::mended`]). One whose filling
//!    record is erased is given up: its words may be erased ones, so nothing of it is taken.
//! 3. **A damaged removal list that the last copy does not mend is not saved** (`text-corrupt`), and no words beside
//!    it. One that an opening filled is: it holds back every word that the lost entry may have hidden.
//! 4. **Nothing is saved over a copy that is damaged too**, or that does not open: which of the two is the better one is
//!    a person's to say.

use std::collections::BTreeSet;
use std::ops::Range;

use replica::ids::{Id, Scope};
use replica::world_model::Audience;

use super::{
    FRAME, Grade, KIND_TEXT, LEAST, MAX_TEXT, META, R, REMOVAL, REMOVED, TEXT, frame, headed, meta,
    read_meta, read_removal, refuse, whole,
};

/// A copy of the store as the backup packs it: each file's path under the store's folder and its bytes. The copy of
/// the removal list alone has it under no name.
pub type Files = Vec<(String, Vec<u8>)>;

/// The scope of the references of the records that fill a lost place (rule 2), each with the byte it starts at: nobody
/// mints in it, and no log names one.
pub const LOST: Scope = Scope(*b"souls/text/lost!");

/// A copy to be saved in the place of a damaged one.
#[derive(Debug)]
pub struct Mended {
    pub files: Files,
    /// How many damaged places its files have; none when only an end was torn.
    pub places: usize,
    /// How many of them no opening has filled.
    pub unfilled: usize,
    /// What the last copy holds of them, for the store's own files.
    pub back: Vec<Back>,
}

/// A place of one of the store's files, and what belongs there.
#[derive(Debug)]
pub struct Back {
    pub(super) name: &'static str,
    pub(super) at: usize,
    pub(super) old: Vec<u8>,
    pub(super) new: Vec<u8>,
}

/// A file read as an opening reads it, over its damaged places.
pub(super) struct Read<'a> {
    /// Each record's first byte and its body.
    pub(super) bodies: Vec<(usize, &'a [u8])>,
    /// Each from the byte where a record should start to the next whole one, or to the file's end.
    pub(super) gaps: Vec<Range<usize>>,
    /// The places that an opening filled and that are not given up: words' that touch as one, each entry's by itself.
    pub(super) lost: Vec<Range<usize>>,
}

/// Whether a record fills a lost place that is not given up (rule 2): its reference is not one of the erased, `gone`.
fn fills(body: &[u8], gone: &BTreeSet<Id>) -> bool {
    let word = read_meta(body).map(|(_, r, _, _)| r);
    let word = word.is_some_and(|r| r.scope() == LOST && !gone.contains(&r));
    word || read_removal(body).is_some_and(|e| e.fills())
}

/// Reads the file `name`, of which the references `gone` are erased.
pub(super) fn read<'a>(b: &'a [u8], name: &str, gone: &BTreeSet<Id>) -> Read<'a> {
    let (mut bodies, mut gaps) = (Vec::new(), Vec::new());
    let mut lost: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    while at < b.len() {
        if let Some(end) = ends(b, name, at, gone) {
            let body = &b[at + FRAME..end];
            bodies.push((at, body));
            if fills(body, gone) {
                match lost.last_mut() {
                    Some(place) if name == TEXT && place.end == at => place.end = end,
                    _ => lost.push(at..end),
                }
            }
            at = end;
            continue;
        }
        let next = (at + 1..b.len()).find(|&next| whole(b, name, next));
        let next = next.unwrap_or(b.len());
        gaps.push(at..next);
        at = next;
    }
    Read { bodies, gaps, lost }
}

/// Where the record at byte `at` ends, if it is whole or an erasure cut short: one of the references `gone` that takes
/// no whole record along, and after which another starts or the file ends (else its length is what is damaged).
fn ends(b: &[u8], name: &str, at: usize, gone: &BTreeSet<Id>) -> Option<usize> {
    let end = at + FRAME + headed(b, name, at)?;
    let body = b.get(at + FRAME..end)?;
    let is_gone = |body| read_meta(body).is_some_and(|(_, r, _, _)| gone.contains(&r));
    let follows = || {
        let next = headed(b, name, end).and_then(|len| b.get(end + FRAME..end + FRAME + len));
        end == b.len()
            || whole(b, name, end)
            || next.is_some_and(is_gone)
            || torn(b, name, &(end..b.len()))
    };
    let cut_short =
        || is_gone(body) && follows() && !(at + 1..end).any(|next| whole(b, name, next));
    (whole(b, name, at) || cut_short()).then_some(end)
}

/// Whether `gap` is an end that a write or a power cut left half done, and no damage: shorter than any record, or the
/// head of one that would end past the file. One that is all there and does not check is damage.
pub(super) fn torn(b: &[u8], name: &str, gap: &Range<usize>) -> bool {
    let left = b.len() - gap.start;
    let least = match name {
        REMOVED => FRAME + REMOVAL,
        _ => LEAST,
    };
    gap.end == b.len()
        && (left < least || headed(b, name, gap.start).is_some_and(|len| len > left - FRAME))
}

/// The references that a list erases: for good, whatever follows.
pub(super) fn erased(list: &Read) -> BTreeSet<Id> {
    let entries = list.bodies.iter().filter_map(|(_, b)| read_removal(b));
    entries
        .filter(|e| e.grade == Grade::Erased)
        .map(|e| e.reference)
        .collect()
}

/// `b` with each of its damaged places mended from `saved`, the same file as it was saved last (rules 1 to 3).
fn mend(
    b: &[u8],
    name: &'static str,
    found: &Read,
    saved: &[u8],
    gone: &BTreeSet<Id>,
    back: &mut Vec<Back>,
) -> R<Vec<u8>> {
    let mut out = b.to_vec();
    let gaps = found.gaps.iter().map(|gap| (gap, false));
    for (gap, filled) in gaps.chain(found.lost.iter().map(|place| (place, true))) {
        let last = !filled && gap.end == b.len();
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
            (left, _) => last || left >= LEAST,
        };
        let Some(n) = held.iter().rposition(fits) else {
            // An opening filled it and holds back what it may have hidden, so the list is safe as it stands.
            if filled {
                continue;
            }
            return refuse(
                "text-corrupt",
                format!(
                    "{name}: damaged at byte {}, and the copy saved last does not mend it",
                    gap.start
                ),
            );
        };
        if filled && n == 0 {
            continue;
        }
        for w in held[..=n].windows(2) {
            lay(&mut out[w[0]..w[1]], &saved[w[0]..w[1]], gone);
        }
        match last {
            true => out.truncate(held[n]),
            false => fill(&mut out[held[n]..gap.end], held[n])?,
        }
        // Of damage that no opening has filled yet the rest stays as it is, so its bytes are kept when one does.
        let mended = gap.start..if filled { gap.end } else { held[n] };
        let (old, new) = (&b[mended.clone()], &out[mended]);
        if n > 0 && old != new {
            back.push(Back {
                name,
                at: gap.start,
                old: old.to_vec(),
                new: new.to_vec(),
            });
        }
    }
    Ok(out)
}

/// A record of the last copy in its place; one that is erased since without its words.
pub(super) fn lay(to: &mut [u8], record: &[u8], gone: &BTreeSet<Id>) {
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

/// Records without words in the whole of `to`, which starts at byte `from` of the file: each for no reader and under a
/// reference of its own place.
pub(super) fn fill(to: &mut [u8], from: usize) -> R<()> {
    let nobody = filler(0)?;
    let mut at = 0;
    while at < to.len() {
        let left = to.len() - at;
        let mut n = left.min(LEAST + MAX_TEXT);
        if (1..LEAST).contains(&(left - n)) {
            n -= LEAST;
        }
        let mut body = meta(KIND_TEXT, filler(from + at)?, Audience::Of(nobody), nobody);
        body.resize(n - FRAME, 0);
        let mut record = Vec::with_capacity(n);
        frame(&mut record, &body);
        to[at..at + n].copy_from_slice(&record);
        at += n;
    }
    Ok(())
}

/// The reference of the record that fills the place at byte `at`.
pub(super) fn filler(at: usize) -> R<Id> {
    match Id::new(LOST, at as u64) {
        Some(id) => Ok(id),
        None => refuse("text-corrupt", format!("no reference for byte {at}")),
    }
}

fn file<'a>(files: &'a Files, name: &str) -> Option<&'a [u8]> {
    let found = files.iter().find(|(n, _)| n == name);
    found.map(|(_, b)| b.as_slice())
}

/// The store's two files in a copy: the words, none in a copy of the list alone, and the list.
pub(super) fn both(files: &Files) -> (&[u8], &[u8]) {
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
    let words = read(text, TEXT, &gone);
    let sound = |r: &Read| r.gaps.is_empty() && r.lost.is_empty();
    if sound(&entries) && sound(&words) {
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
    let damaged = |b: &[u8], name: &str, r: &Read| {
        let damaged = r.gaps.iter().filter(|gap| !torn(b, name, gap));
        damaged.count()
    };
    let unfilled = damaged(list, REMOVED, &entries) + damaged(text, TEXT, &words);
    let places = unfilled + entries.lost.len() + words.lost.len();
    let mut back = Vec::new();
    let new_list = mend(list, REMOVED, &entries, saved_list, &gone, &mut back)?;
    let new_text = mend(text, TEXT, &words, saved_text, &gone, &mut back)?;
    let mut files = files.clone();
    for (name, b) in &mut files {
        match name.as_str() {
            TEXT => b.clone_from(&new_text),
            REMOVED | "" => b.clone_from(&new_list),
            _ => {}
        }
    }
    Ok(Some(Mended {
        files,
        places,
        unfilled,
        back,
    }))
}
