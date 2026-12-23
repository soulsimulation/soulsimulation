//! Damage in the text store's files (`v2/crates/sim/src/text/damage.rs`, #9986): the store opens, a damaged record costs
//! that record only, what was hidden stays hidden, and what the copy saved last still has comes back.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use replica::ids::{Id, Minter, Scope};
use replica::world_model::Audience;
use sim::text::{Files, Grade, Harm, Store};

const SCOPE: Scope = Scope([0x5c; 16]);
/// A record of the words: its frame, then its kind, reference, audience and author.
const WORDS: usize = 8 + 74;
/// Where a record names its author.
const AUTHOR: usize = 8 + 1 + 24 + 1 + 24;
/// One entry of the removal list.
const ENTRY: usize = 8 + 58;

fn id(scope: u8, counter: u64) -> Id {
    Id::new(Scope([scope; 16]), counter).expect("an id")
}

fn soul(n: u64) -> Id {
    id(0xdd, n)
}

/// A world's text store in a folder of its own.
struct World {
    dir: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("i9986-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        World { dir }
    }

    fn open(&self) -> Store {
        Store::open_dir(&self.dir, Minter::new(SCOPE)).expect("opens")
    }

    fn file(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(name)).expect("a file")
    }

    fn put(&self, name: &str, bytes: &[u8]) {
        std::fs::write(self.dir.join(name), bytes).expect("written");
    }

    /// The bytes `at` of the file `name` made others.
    fn damage(&self, name: &str, at: std::ops::Range<usize>) {
        let mut b = self.file(name);
        b[at].iter_mut().for_each(|b| *b ^= 0x5a);
        self.put(name, &b);
    }

    /// The copy the backup takes of it now.
    fn copied(&self) -> Files {
        ["text", "removed"]
            .map(|name| (name.to_owned(), self.file(name)))
            .into()
    }

    /// The files of damaged bytes beside the store's own.
    fn kept(&self) -> Vec<String> {
        let names = std::fs::read_dir(&self.dir).expect("a folder");
        let names = names.map(|e| e.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.filter(|name| name.contains("damaged")).collect();
        names.sort();
        names
    }
}

fn say(store: &Store, words: &str, author: Id) -> Id {
    let said = store.write(words.as_bytes(), Audience::Everyone, author);
    said.expect("written")
}

/// The words under `r`, or why not.
fn read(store: &Store, r: Id) -> String {
    match store.read(r, &[]) {
        Ok(words) => String::from_utf8(words).expect("words"),
        Err(e) => e.name.to_owned(),
    }
}

fn all<const N: usize>(store: &Store, ids: [Id; N]) -> [String; N] {
    ids.map(|r| read(store, r))
}

fn take(store: &Store, r: Id, grade: Grade) {
    store.remove(r, id(0xaa, 1), 7, grade).expect("taken");
}

/// What `worldd::removal` asks for one author: everything the store lists as theirs.
fn take_all(store: &Store, author: Id, grade: Grade) {
    let theirs = store.written_by(&BTreeSet::from([author]));
    let theirs: Vec<Id> = theirs.iter().map(|w| w.reference).collect();
    let taken = store.remove_all(&theirs, id(0xaa, 1), 7, grade);
    taken.expect("taken");
}

/// What the backup saves of the store now, the bucket holding `last`.
fn ship(w: &World, store: &Store, last: Option<&Files>) -> Files {
    let now = w.copied();
    let saved = store.mended(&now, &|| Ok(last.cloned())).expect("saved");
    saved.map_or(now, |m| m.files)
}

fn holds(b: &[u8], words: &str) -> bool {
    b.windows(words.len()).any(|w| w == words.as_bytes())
}

/// Three sentences by three Souls, and where each starts.
fn three(w: &World) -> ([Id; 3], [usize; 4]) {
    let store = w.open();
    let ids = [("one", 1), ("two", 2), ("three", 3)].map(|(words, n)| say(&store, words, soul(n)));
    let long = |words: &str| WORDS + words.len();
    let two = long("one");
    let three = two + long("two");
    (ids, [0, two, three, three + long("three")])
}

/// Any byte of the words' file damaged, the last record's too: the store opens, every other sentence is read, no file is
/// shorter, and no new sentence gets the reference of the lost one. The store opens the same way again.
#[test]
fn any_damaged_byte_costs_at_most_its_own_sentence() {
    let w = World::new("byte");
    let (ids, starts) = three(&w);
    let whole = w.file("text");
    for at in 0..whole.len() {
        w.put("text", &whole);
        w.damage("text", at..at + 1);
        let hit = (0..3).find(|n| at < starts[n + 1]).unwrap();
        for _ in 0..2 {
            let store = w.open();
            let mut want = ["one", "two", "three"];
            let length = at - starts[hit] < 4;
            if !length {
                want[hit] = "text-unknown";
            }
            assert_eq!(all(&store, ids), want, "byte {at}");
            let lost = usize::from(!length);
            assert_eq!(store.harm(), Harm { lost, held: 0 }, "byte {at}");
            drop(store);
            assert_eq!(w.file("text").len(), whole.len(), "byte {at}");
        }
        let store = w.open();
        let new = say(&store, "four", soul(4));
        assert!(!ids.contains(&new), "byte {at}");
        assert_eq!(read(&store, new), "four");
        drop(store);
        for kept in w.kept() {
            assert!(
                w.file(&kept) != whole[starts[hit]..starts[hit + 1]],
                "byte {at}"
            );
            std::fs::remove_file(w.dir.join(kept)).unwrap();
        }
    }
}

/// One damaged byte of the removal list is mended, whichever it is.
#[test]
fn a_damaged_byte_of_the_list_is_mended() {
    let w = World::new("list-byte");
    let (ids, _) = three(&w);
    let store = w.open();
    take(&store, ids[0], Grade::Hidden);
    take(&store, ids[1], Grade::Hidden);
    drop(store);
    let whole = w.file("removed");
    for at in 0..whole.len() {
        w.put("removed", &whole);
        w.damage("removed", at..at + 1);
        let store = w.open();
        assert_eq!(all(&store, ids), ["removed", "removed", "three"]);
        assert_eq!(store.harm(), Harm::default(), "byte {at}");
        assert_eq!(w.file("removed"), whole, "byte {at}");
    }
}

/// An entry of the list that can't be mended: what it hid stays hidden, and so does everything said before, until a
/// person shows it or the list is mended. What is said after is read.
#[test]
fn a_lost_entry_holds_back_what_was_said_before() {
    let w = World::new("entry");
    let (ids, _) = three(&w);
    let store = w.open();
    take(&store, ids[0], Grade::Hidden);
    take(&store, ids[1], Grade::Hidden);
    drop(store);
    let whole = w.copied();
    for entry in [0, 1] {
        w.put("removed", &whole[1].1);
        w.damage("removed", entry * ENTRY..(entry + 1) * ENTRY);
        let store = w.open();
        assert_eq!(all(&store, ids), ["removed"; 3]);
        assert_eq!(store.harm(), Harm { lost: 0, held: 2 });
        let new = say(&store, "after", soul(1));
        assert_eq!(read(&store, new), "after");
        drop(store);
        // The place still damaged, as a power cut before it was filled leaves it: the same again, and nothing twice.
        let listed = w.file("removed");
        let mut half = listed.clone();
        half[entry * ENTRY..(entry + 1) * ENTRY].fill(0xee);
        w.put("removed", &half);
        let store = w.open();
        assert_eq!(all(&store, ids), ["removed"; 3]);
        assert_eq!(read(&store, new), "removed", "said before this opening");
        assert_eq!(w.file("removed").len(), listed.len() + ENTRY);
        // A person shows one, and hides another by name.
        take(&store, ids[2], Grade::Restored);
        let held = |r| {
            let theirs = store.written_by(&BTreeSet::from([soul(1)]));
            theirs.iter().any(|w| w.reference == r && w.held)
        };
        assert!(held(new));
        take(&store, new, Grade::Hidden);
        assert!(!held(new));
        // The list mended from the copy saved last: what was held back is let go, what a person did stays.
        ship(&w, &store, Some(&whole));
        assert_eq!(all(&store, ids), ["removed", "removed", "three"]);
        assert_eq!(read(&store, new), "removed");
        assert_eq!(store.harm(), Harm::default());
        drop(store);
        let store = w.open();
        assert_eq!(all(&store, ids), ["removed", "removed", "three"]);
        assert_eq!(read(&store, new), "removed");
        drop(store);
        w.put("text", &whole[0].1);
        for kept in w.kept() {
            std::fs::remove_file(w.dir.join(kept)).unwrap();
        }
    }
}

/// Both files damaged, a start, and the next save: the right word and the right entry are taken back from the copy saved
/// last, and are never written over with what filled their places.
#[test]
fn a_start_and_a_save_after_damage_bring_everything_back() {
    let w = World::new("back");
    let (ids, starts) = three(&w);
    let store = w.open();
    take(&store, ids[1], Grade::Hidden);
    drop(store);
    let last = w.copied();
    w.damage("text", starts[0] + WORDS..starts[1]);
    w.damage("removed", 0..ENTRY);
    let store = w.open();
    assert_eq!(all(&store, ids), ["text-unknown", "removed", "removed"]);
    assert_eq!(store.harm(), Harm { lost: 1, held: 2 });
    assert_eq!(w.kept(), ["removed.damaged-0", "text.damaged-0"]);
    let seen = store.list_entries();
    let new = say(&store, "after", soul(1));
    let saved = ship(&w, &store, Some(&last));
    assert_eq!(all(&store, ids), ["one", "removed", "three"]);
    assert_eq!(store.harm(), Harm::default());
    assert!(store.list_entries() > seen, "the views see that it changed");
    // The saved copy, the files themselves, and both opened again.
    assert!(saved == w.copied());
    assert_eq!(saved[0].1[..starts[3]], last[0].1);
    assert_eq!(saved[1].1[..ENTRY], last[1].1);
    assert_eq!(w.kept(), ["removed.damaged-0"]);
    drop(store);
    let store = w.open();
    assert_eq!(all(&store, ids), ["one", "removed", "three"]);
    assert_eq!(read(&store, new), "after");
    let again = store.mended(&w.copied(), &|| panic!("nothing is damaged"));
    assert!(again.expect("whole").is_none());
}

/// No copy has the lost word: it is saved as it stands, the damaged bytes stay on the machine, and no copy has them.
#[test]
fn without_a_copy_the_damaged_bytes_are_kept() {
    let w = World::new("kept");
    let (ids, starts) = three(&w);
    w.damage("text", starts[1] + WORDS..starts[1] + WORDS + 1);
    let damaged = w.file("text")[starts[1]..starts[2]].to_vec();
    let store = w.open();
    let name = format!("text.damaged-{}", starts[1]);
    assert_eq!(w.kept(), [name.as_str()]);
    assert_eq!(w.file(&name), damaged);
    let older = {
        let mut files = w.copied();
        files[0].1.truncate(starts[1]);
        files
    };
    for last in [None, Some(&older)] {
        let saved = ship(&w, &store, last);
        assert!(saved == w.copied());
        assert_eq!(all(&store, ids), ["one", "text-unknown", "three"]);
        assert_eq!(w.kept(), [name.as_str()]);
    }
    // One that is damaged at the same place later is kept beside it.
    drop(store);
    w.damage("text", starts[1]..starts[1] + 9);
    let store = w.open();
    assert_eq!(all(&store, ids), ["one", "text-unknown", "three"]);
    assert_eq!(w.kept().len(), 2);
}

/// Every word of an author erased while one that may be theirs is lost: its damaged bytes go, and it doesn't come back
/// from the copy saved last, nor is it saved again.
#[test]
fn a_word_erased_while_it_was_lost_never_comes_back() {
    let w = World::new("erased");
    let store = w.open();
    let secret = say(&store, "the first secret", soul(1));
    let aloud = say(&store, "said aloud", soul(500));
    drop(store);
    let whole = w.copied();
    let erased = |damaged: std::ops::Range<usize>, author: Id| {
        w.put("text", &whole[0].1);
        w.put("removed", &whole[1].1);
        w.damage("text", damaged);
        let store = w.open();
        assert_eq!(all(&store, [secret, aloud]), ["text-unknown", "said aloud"]);
        assert_eq!(w.kept(), ["text.damaged-0"]);
        take_all(&store, author, Grade::Erased);
        (store, w.kept())
    };
    // The last byte of the words, which leaves its author's name; and the name itself.
    for damaged in [WORDS + 15..WORDS + 16, AUTHOR + 16..AUTHOR + 18] {
        let (store, kept) = erased(damaged, soul(1));
        assert!(kept.is_empty());
        for _ in 0..2 {
            let saved = ship(&w, &store, Some(&whole));
            assert!(!holds(&saved[0].1, "secret"));
            assert!(!holds(&w.file("text"), "secret"));
            assert_eq!(all(&store, [secret, aloud]), ["text-unknown", "said aloud"]);
        }
        assert_eq!(store.harm(), Harm::default(), "given up");
        drop(store);
        let store = w.open();
        assert_eq!(all(&store, [secret, aloud]), ["text-unknown", "said aloud"]);
    }
    // The damaged bytes name another author the store knows, by more than one byte: they are not this one's.
    let store = w.open();
    for n in [1, 500] {
        say(&store, "again", soul(n));
    }
    drop(store);
    w.put("text", &{
        let again = w.file("text");
        [&whole[0].1[..], &again[whole[0].1.len()..]].concat()
    });
    w.put("removed", &whole[1].1);
    let more = w.copied();
    w.damage("text", WORDS + 15..WORDS + 16);
    let store = w.open();
    take_all(&store, soul(500), Grade::Erased);
    assert_eq!(w.kept(), ["text.damaged-0"]);
    ship(&w, &store, Some(&more));
    assert_eq!(
        all(&store, [secret, aloud]),
        ["the first secret", "removed"]
    );
    assert!(w.kept().is_empty());
}

/// Erased between the copy that a save has taken and the putting back: the word stays away, and the next copy lacks it.
#[test]
fn a_word_erased_while_it_was_being_saved_never_comes_back() {
    let w = World::new("erased-between");
    let (ids, starts) = three(&w);
    let last = w.copied();
    w.damage("text", starts[1] + WORDS..starts[2]);
    let store = w.open();
    let now = w.copied();
    take_all(&store, soul(2), Grade::Erased);
    let saved = store.mended(&now, &|| Ok(Some(last.clone())));
    assert!(saved.expect("saved").is_some());
    assert_eq!(store.regain(&last).unwrap(), 0, "it is not missing");
    assert!(!holds(&w.file("text"), "two"));
    assert_eq!(all(&store, ids), ["one", "text-unknown", "three"]);
    let saved = ship(&w, &store, Some(&last));
    assert!(!holds(&saved[0].1, "two"));
}

/// Every word of an author hidden while one that may be theirs is lost: it comes back hidden, and can be shown again.
#[test]
fn a_word_hidden_while_it_was_lost_comes_back_hidden() {
    let w = World::new("hidden");
    let (ids, starts) = three(&w);
    let last = w.copied();
    w.damage("text", starts[1] + AUTHOR..starts[2]);
    let store = w.open();
    take_all(&store, soul(2), Grade::Hidden);
    assert_eq!(w.kept().len(), 1, "hiding can be undone, so they stay");
    let saved = ship(&w, &store, Some(&last));
    assert_eq!(all(&store, ids), ["one", "removed", "three"]);
    assert!(saved == w.copied(), "the saved list hides it too");
    take(&store, ids[1], Grade::Restored);
    assert_eq!(read(&store, ids[1]), "two");
}

/// The damaged bytes of a word that is erased already are not kept, and a word whose length was mended is erased like any
/// other.
#[test]
fn an_erasure_reaches_damaged_and_mended_words() {
    let w = World::new("reaches");
    let (ids, starts) = three(&w);
    let last = w.copied();
    let store = w.open();
    take(&store, ids[0], Grade::Erased);
    drop(store);
    // Its reference is what is damaged, so it reads as another's.
    w.damage("text", 8 + 1 + 16..8 + 1 + 18);
    w.damage("text", starts[2]..starts[2] + 4);
    let store = w.open();
    assert!(w.kept().is_empty());
    assert_eq!(all(&store, ids), ["text-unknown", "two", "three"]);
    let saved = ship(&w, &store, Some(&last));
    assert!(!holds(&saved[0].1, "one") && !holds(&w.file("text"), "one"));
    assert_eq!(all(&store, ids), ["removed", "two", "three"]);
    take_all(&store, soul(3), Grade::Erased);
    assert!(!holds(&w.file("text"), "three"));
    assert_eq!(all(&store, ids), ["removed", "two", "removed"]);
}

/// Both files end too early, where a record does: they open as whole ones, a new sentence gets no reference that a missing
/// one has, and what the copy saved last has comes back to the end of the files, once.
#[test]
fn an_end_that_is_missing_comes_back() {
    for left in [1, 2] {
        let w = World::new(&format!("short-{left}"));
        let (ids, starts) = three(&w);
        let store = w.open();
        take(&store, ids[1], Grade::Hidden);
        take(&store, ids[2], Grade::Erased);
        drop(store);
        let last = w.copied();
        w.put("text", &last[0].1[..starts[left]]);
        w.put("removed", &[]);
        let store = w.open();
        assert_eq!(read(&store, ids[2]), "text-unknown");
        store.number_from(1_000);
        let new = say(&store, "four", soul(4));
        assert_eq!(new.counter(), 1_000);
        let seen = store.list_entries();
        assert_eq!(store.regain(&last).unwrap(), 2 + (3 - left));
        assert!(store.list_entries() > seen, "the views see that it changed");
        let want = ["one", "removed", "removed"];
        assert_eq!(all(&store, ids), want);
        assert_eq!(read(&store, new), "four");
        assert!(!holds(&w.file("text"), "three"), "erased for good");
        assert_eq!(store.regain(&last).unwrap(), 0);
        let saved = ship(&w, &store, Some(&last));
        assert!(saved == w.copied());
        drop(store);
        let store = w.open();
        assert_eq!(all(&store, ids), want);
        assert_eq!(read(&store, new), "four");
        assert_eq!(store.regain(&last).unwrap(), 0);
        take(&store, ids[1], Grade::Restored);
        assert_eq!(read(&store, ids[1]), "two");
        store.number_from(5);
        assert_eq!(say(&store, "five", soul(4)).counter(), 1_001);
    }
}

/// A damaged last entry of the removal list comes back from the copy as well.
#[test]
fn a_damaged_last_entry_of_the_list_comes_back() {
    let w = World::new("last-entry");
    let (ids, _) = three(&w);
    let store = w.open();
    take(&store, ids[0], Grade::Hidden);
    take(&store, ids[2], Grade::Hidden);
    drop(store);
    let last = w.copied();
    let mut list = w.file("removed");
    *list.last_mut().expect("an entry") ^= 1;
    w.put("removed", &list);
    let store = w.open();
    assert_eq!(store.regain(&last).unwrap(), 1);
    assert_eq!(all(&store, ids), ["removed", "two", "removed"]);
    assert_eq!(store.regain(&last).unwrap(), 0);
}

/// The words' file has lost all it had, and the removal list still names one of them: its number stays taken.
#[test]
fn a_number_that_only_the_removal_list_has_stays_taken() {
    let w = World::new("listed-number");
    let (ids, _) = three(&w);
    let store = w.open();
    take(&store, ids[2], Grade::Hidden);
    drop(store);
    w.put("text", &[]);
    let store = w.open();
    let new = say(&store, "four", soul(4));
    assert_eq!(new.counter(), ids[2].counter() + 1);
    assert_eq!(read(&store, new), "four");
}

/// What the list's missing end says about words that a person has acted on since: an erasure holds, a showing doesn't.
#[test]
fn a_newer_entry_stands_over_one_that_comes_back() {
    let w = World::new("newer");
    let (ids, _) = three(&w);
    let store = w.open();
    take(&store, ids[0], Grade::Hidden);
    let short = w.file("removed");
    take(&store, ids[0], Grade::Restored);
    take(&store, ids[1], Grade::Erased);
    drop(store);
    let last = w.copied();
    w.put("removed", &short);
    let store = w.open();
    store
        .remove(ids[0], id(0xaa, 2), 9, Grade::Hidden)
        .expect("taken");
    store
        .remove(ids[1], id(0xaa, 2), 9, Grade::Hidden)
        .expect("taken");
    assert_eq!(store.regain(&last).unwrap(), 1);
    assert_eq!(all(&store, ids), ["removed", "removed", "three"]);
    let shown = |r| store.remove(r, id(0xaa, 2), 10, Grade::Restored);
    assert_eq!(shown(ids[1]).unwrap_err().name, "erased");
    shown(ids[0]).expect("only hidden");
    assert_eq!(read(&store, ids[0]), "one");
}

/// An entry in a damaged place of the list is not missing at its end: put back there, one that showed a word again would
/// stand over a later one that hid it.
#[test]
fn an_entry_in_a_damaged_place_does_not_come_back_at_the_end() {
    let w = World::new("in-place");
    let (ids, _) = three(&w);
    let store = w.open();
    for grade in [Grade::Hidden, Grade::Restored, Grade::Hidden] {
        take(&store, ids[0], grade);
    }
    drop(store);
    let last = w.copied();
    w.damage("removed", ENTRY..2 * ENTRY);
    let store = w.open();
    assert_eq!(store.regain(&last).unwrap(), 0);
    ship(&w, &store, Some(&last));
    assert_eq!(all(&store, ids), ["removed", "two", "three"]);
    assert_eq!(w.file("removed")[..3 * ENTRY], last[1].1);
}

/// While a filled place is in the list, words that come back are held back like the others. An upload comes back with its
/// file.
#[test]
fn what_comes_back_is_held_back_too_while_the_list_is_damaged() {
    let w = World::new("short-held");
    let (ids, starts) = three(&w);
    let store = w.open();
    let upload = store.upload(b"a picture", Audience::Everyone, soul(1));
    let upload = upload.expect("written");
    take(&store, ids[0], Grade::Hidden);
    drop(store);
    let mut last = w.copied();
    let file = std::fs::read_dir(w.dir.join("uploads")).unwrap().next();
    let file = file.unwrap().unwrap().file_name().into_string().unwrap();
    last.push((format!("uploads/{file}"), b"a picture".to_vec()));
    w.put("text", &last[0].1[..starts[2]]);
    std::fs::remove_file(w.dir.join("uploads").join(&file)).unwrap();
    w.damage("removed", 0..ENTRY);
    let store = w.open();
    assert_eq!(store.harm(), Harm { lost: 0, held: 2 });
    // The sentence and the upload, and an entry that holds each back.
    assert_eq!(store.regain(&last).unwrap(), 4);
    assert_eq!(all(&store, ids), ["removed"; 3]);
    assert_eq!(read(&store, upload), "removed");
    ship(&w, &store, Some(&last));
    assert_eq!(all(&store, ids), ["removed", "two", "three"]);
    assert_eq!(read(&store, upload), "a picture");
}

/// Damage under a running store: the save mends the file too, from the copy saved last.
#[test]
fn a_save_mends_the_running_store() {
    let w = World::new("running");
    let (ids, starts) = three(&w);
    let store = w.open();
    take(&store, ids[2], Grade::Hidden);
    let last = w.copied();
    w.damage("text", starts[0]..starts[1]);
    w.damage("removed", 0..ENTRY);
    let saved = ship(&w, &store, Some(&last));
    assert!(saved == last && w.copied() == last);
    assert_eq!(all(&store, ids), ["one", "two", "removed"]);
}
