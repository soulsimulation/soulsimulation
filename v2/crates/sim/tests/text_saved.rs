//! What O20's backup saves of the text store (`v2/crates/sim/src/text/saved.rs`): a damaged file is mended from the
//! copy saved last, or not saved at all, and never saved over a whole one.

use std::cell::Cell;

use replica::effects::Refusal;
use replica::ids::{Id, Minter, Scope};
use replica::world_model::Audience;
use sim::log::Mem;
use sim::text::{Files, Grade, Mended, Store, mended};

const SCOPE: Scope = Scope([0x5e; 16]);

fn id(scope: u8, counter: u64) -> Id {
    Id::new(Scope([scope; 16]), counter).expect("an id")
}

/// A world's text store in memory, and its two files.
struct World {
    store: Store,
    text: Mem,
    list: Mem,
}

impl World {
    fn new() -> World {
        World::of(&copy(Vec::new(), Vec::new()))
    }

    /// Opened on a copy's files, in which nothing is to be cut or mended, so every build opens them.
    fn of(files: &Files) -> World {
        let (text, list) = (Mem::with(files[0].1.clone()), Mem::with(files[1].1.clone()));
        let store = Store::open_mem(text.clone(), list.clone(), Minter::new(SCOPE)).expect("opens");
        let world = World { store, text, list };
        assert!(world.copied() == *files, "whole records only");
        world
    }

    fn say(&self, words: &str) -> Id {
        let said = self
            .store
            .write(words.as_bytes(), Audience::Everyone, id(0xdd, 1));
        said.expect("written")
    }

    fn take(&self, r: Id, grade: Grade) {
        self.store.remove(r, id(0xaa, 1), 7, grade).expect("taken");
    }

    /// The words under `r`, or why not.
    fn read(&self, r: Id) -> String {
        match self.store.read(r, &[]) {
            Ok(words) => String::from_utf8(words).expect("words"),
            Err(e) => e.name.to_owned(),
        }
    }

    /// The copy the backup takes of it now.
    fn copied(&self) -> Files {
        let bytes = |m: &Mem| m.0.lock().unwrap().bytes.clone();
        copy(bytes(&self.text), bytes(&self.list))
    }
}

fn copy(text: Vec<u8>, list: Vec<u8>) -> Files {
    vec![("text".into(), text), ("removed".into(), list)]
}

/// The copy of the list alone, as the backup ships it by itself.
fn alone(files: &Files) -> Files {
    vec![(String::new(), files[1].1.clone())]
}

/// Where the records of a file start, and its end.
fn starts(b: &[u8]) -> Vec<usize> {
    let mut at = vec![0];
    while let Some(len) = b.get(at[at.len() - 1]..).and_then(|b| b.first_chunk()) {
        at.push(at[at.len() - 1] + 8 + u32::from_le_bytes(*len) as usize);
    }
    at
}

/// `files` with one bit of the file `which` turned at byte `at`.
fn turned(files: &Files, which: usize, at: usize) -> Files {
    let mut files = files.clone();
    files[which].1[at] ^= 1;
    files
}

/// What is saved of `files` when the bucket holds `last`.
fn save(files: &Files, last: &Files) -> Result<Option<Mended>, Refusal> {
    mended(files, &|| Ok(Some(last.clone())))
}

fn refused(r: Result<Option<Mended>, Refusal>) -> &'static str {
    r.expect_err("nothing is saved").name
}

/// Three sentences, the second hidden.
fn three() -> (World, [Id; 3]) {
    let w = World::new();
    let ids = ["one", "two", "three"].map(|words| w.say(words));
    w.take(ids[1], Grade::Hidden);
    (w, ids)
}

#[test]
fn a_whole_copy_is_saved_as_it_is_and_the_last_one_is_not_asked_for() {
    let (w, ids) = three();
    w.take(ids[0], Grade::Erased);
    let asked = Cell::new(false);
    let last = || {
        asked.set(true);
        Ok(None)
    };
    for files in [w.copied(), alone(&w.copied()), copy(Vec::new(), Vec::new())] {
        assert!(mended(&files, &last).expect("whole").is_none());
    }
    assert!(!asked.get());
}

/// Any one byte damaged that the last copy holds: what is saved is what the file was, to the byte.
#[test]
fn a_damaged_byte_is_mended_from_the_copy_saved_last() {
    let (w, ids) = three();
    let last = w.copied();
    let four = w.say("four");
    w.take(ids[0], Grade::Hidden);
    let whole = w.copied();
    for at in 0..last[0].1.len() {
        let saved = save(&turned(&whole, 0, at), &last).expect("saved");
        let saved = saved.expect("mended");
        assert!(saved.files == whole, "byte {at} of the words");
        assert_eq!(saved.places, 1, "byte {at}");
    }
    for at in 0..last[1].1.len() {
        let bad = turned(&whole, 1, at);
        let saved = save(&bad, &last).expect("saved").expect("mended");
        assert!(saved.files == whole, "byte {at} of the list");
        let saved = save(&alone(&bad), &alone(&last)).expect("saved");
        let saved = saved.expect("mended").files;
        assert!(saved == alone(&whole), "byte {at} of the list alone");
    }
    // Everything the last copy holds at once, and what was said since is there too.
    let mut bad = whole.clone();
    bad[0].1[..last[0].1.len()].fill(0);
    let saved = save(&bad, &last).expect("saved").expect("mended");
    assert!(saved.files == whole);
    assert_eq!(World::of(&saved.files).read(four), "four");
}

/// Words the last copy does not hold are lost, and only they: the copy opens under the strict rule, with every other
/// record in its place.
#[test]
fn words_that_no_copy_holds_leave_the_others_readable() {
    let (w, ids) = three();
    let whole = w.copied();
    let at = starts(&whole[0].1);
    let first = copy(whole[0].1[..at[1]].to_vec(), Vec::new());
    for last in [None, Some(first)] {
        for byte in at[1]..at[2] {
            let bad = turned(&whole, 0, byte);
            let saved = mended(&bad, &|| Ok(last.clone())).expect("saved");
            let saved = saved.expect("mended").files;
            assert_eq!(saved[0].1.len(), whole[0].1.len(), "each keeps its place");
            let back = World::of(&saved);
            let read = ids.map(|r| back.read(r));
            assert_eq!(read, ["one", "text-unknown", "three"], "byte {byte}");
        }
    }
    // A place over several records, one of them in the last copy.
    let mut bad = whole.clone();
    bad[0].1[..at[2]].fill(0xee);
    let first = copy(whole[0].1[..at[1]].to_vec(), Vec::new());
    let back = World::of(&save(&bad, &first).expect("saved").expect("mended").files);
    assert_eq!(
        ids.map(|r| back.read(r)),
        ["one", "text-unknown", "three"],
        "what the last copy has is taken"
    );
    // Lost words longer than one record holds.
    let w = World::new();
    let long = "a".repeat(sim::text::MAX_TEXT);
    let ids = [long.as_str(), &long, "after"].map(|words| w.say(words));
    let mut bad = w.copied();
    let end = starts(&bad[0].1)[2];
    bad[0].1[..end].fill(0);
    let saved = mended(&bad, &|| Ok(None)).expect("saved");
    let back = World::of(&saved.expect("mended").files);
    let read = ids.map(|r| back.read(r));
    assert_eq!(read, ["text-unknown", "text-unknown", "after"]);
}

/// An erased sentence comes back from no copy, whichever of the two lists says that it is erased.
#[test]
fn erased_words_are_never_taken_from_the_copy_saved_last() {
    let holds = |files: &Files, words: &[u8]| files[0].1.windows(words.len()).any(|w| w == words);
    let w = World::new();
    let ids = ["the first secret", "said aloud"].map(|words| w.say(words));
    let before = w.copied();
    w.take(ids[0], Grade::Erased);
    let after = w.copied();
    assert!(holds(&before, b"secret") && !holds(&after, b"secret"));
    // Its record is damaged in its length and in its kind, so it reads as no erased one.
    for byte in [0, 2, 8] {
        let saved = save(&turned(&after, 0, byte), &before).expect("saved");
        let saved = saved.expect("mended").files;
        assert!(saved == after, "byte {byte}");
        // The list on the disk does not have the entry; the last copy's list does.
        let last = copy(before[0].1.clone(), after[1].1.clone());
        let mut bad = turned(&before, 0, byte);
        bad[1].1.clear();
        let saved = save(&bad, &last).expect("saved").expect("mended").files;
        assert!(!holds(&saved, b"secret"), "byte {byte}");
        assert_eq!(World::of(&saved).read(ids[1]), "said aloud");
    }
}

/// An erased record of which the length is damaged is not taken for an erasure cut short.
#[test]
fn an_erased_record_with_a_damaged_length_is_mended() {
    let w = World::new();
    let ids = ["fifteen letters", "said aloud"].map(|words| w.say(words));
    w.take(ids[0], Grade::Erased);
    let last = w.copied();
    w.say("said since");
    let whole = w.copied();
    for bit in 0..8 {
        let mut bad = whole.clone();
        bad[0].1[0] ^= 1 << bit;
        let saved = save(&bad, &last).expect("saved").expect("mended");
        assert!(saved.files == whole, "bit {bit}");
        // One whose words' zeros are not all written yet, as a power cut leaves it, is taken as it is.
        let mut half = whole.clone();
        half[0].1[8 + 74 + 1] = b'x';
        half[0].1[4] ^= 1 << bit;
        assert!(save(&half, &last).expect("saved").is_none(), "bit {bit}");
    }
}

/// A list with a damaged entry that the last copy does not hold is not saved, and no words are saved past it.
#[test]
fn a_damaged_list_that_no_copy_mends_is_not_saved_nor_words_beside_it() {
    let (w, ids) = three();
    let last = w.copied();
    w.take(ids[0], Grade::Erased);
    w.take(ids[2], Grade::Hidden);
    let whole = w.copied();
    let at = starts(&whole[1].1);
    assert_eq!(at.len(), 4, "three entries");
    // The second entry, with one after it; and the last one, which is all there, so its end is not torn.
    for byte in at[1]..at[3] {
        let bad = turned(&whole, 1, byte);
        assert_eq!(refused(save(&bad, &last)), "text-corrupt", "byte {byte}");
        let nothing = mended(&bad, &|| Ok(None));
        assert_eq!(refused(nothing), "text-corrupt", "byte {byte}");
        let saved = save(&alone(&bad), &alone(&last));
        assert_eq!(refused(saved), "text-corrupt", "byte {byte}, alone");
    }
    // An entry half written, as the backup can read one, is no damage: it is left off.
    for end in at[2] + 1..at[3] {
        let mut half = whole.clone();
        half[1].1.truncate(end);
        let saved = save(&half, &last).expect("saved").expect("its end is torn");
        assert_eq!(saved.files[1].1, whole[1].1[..at[2]], "cut at {end}");
        assert_eq!(saved.places, 0, "no damage is told");
    }
}

/// Nothing is saved over a copy that is damaged itself, or that does not open.
#[test]
fn nothing_is_saved_over_a_copy_that_is_damaged_too() {
    let (w, _) = three();
    let whole = w.copied();
    let last = starts(&whole[0].1)[2];
    for which in [0, 1] {
        let old = turned(&whole, which, if which == 0 { 9 } else { 0 });
        for at in [0, last] {
            let saved = save(&turned(&whole, 0, at), &old);
            assert_eq!(refused(saved), "text-corrupt", "file {which}, byte {at}");
        }
    }
    let shut = || {
        Err(Refusal {
            name: "backup-sealed",
            detail: "another key's".into(),
        })
    };
    let saved = mended(&turned(&whole, 0, 0), &shut);
    assert_eq!(refused(saved), "backup-sealed");
}

/// Only what fits is taken: a copy whose records lie elsewhere mends nothing, and puts no words of its own in.
#[test]
fn a_record_that_does_not_fit_its_place_is_not_taken() {
    let (w, ids) = three();
    let whole = w.copied();
    let other = World::new();
    other.say("a sentence of another length");
    let bad = turned(&whole, 0, 8);
    let saved = save(&bad, &other.copied()).expect("saved");
    let back = World::of(&saved.expect("mended").files);
    let read = ids.map(|r| back.read(r));
    assert_eq!(read, ["text-unknown", "removed", "three"]);
}
