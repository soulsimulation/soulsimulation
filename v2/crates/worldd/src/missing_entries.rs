//! #9483: a world that starts with no library entries (`entries/`) though it ran with some.
//!
//! A start reads `entries/` and takes none as none, so such a world runs on without its kinds. A deploy killed between
//! two renames could leave one so. A start never refuses for it. Instead:
//!
//! - Each start that has entries keeps their digest, `entries.served`: which set the world last served.
//! - A start that finds none, with `entries.before` holding exactly that set, puts it back (one rename) and says it once:
//!   `worldd: entries.put-back`.
//! - Where that is not certain (no digest yet, another set, no `entries.before`) nothing is moved. When the world's header
//!   names kinds this start cannot make, it says `worldd: entries.missing` with what an operator does, and `health.json`
//!   has `entries` until a start with entries.
//!
//! #10016: a start that finds an entry file it can't read (its bytes are no text, or no whole JSON) passes it over and
//! names it, `worldd: entries.unread`, and `health.json` has `entries` until a start that reads them all. The world's
//! header and history pin its kinds, not the file, so a thing of that kind keeps what is recorded of it.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use replica::rules::json;
use supervisor::deploy::{
    ENTRIES_BEFORE, ENTRIES_NEXT, ENTRIES_SERVED, entries_digest, write_whole,
};
use worldd::measures;

fn served(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(ENTRIES_SERVED)).ok()?;
    Some(text.trim().to_owned())
}

/// Whether the world served a set of entries before.
pub fn had(dir: &Path) -> bool {
    served(dir).is_some()
}

/// Before the start reads the entries: puts back a set that is certainly the one the world last served. The digest of
/// the entries the start then reads, for [`keep`].
pub fn put_back(dir: &Path) -> Option<String> {
    let live = dir.join("entries");
    if let Some(d) = entries_digest(&live) {
        return Some(d);
    }
    let before = dir.join(ENTRIES_BEFORE);
    let d = entries_digest(&before).filter(|d| served(dir).as_ref() == Some(d))?;
    // An empty folder is replaced; anything else there fails the rename and is left.
    match std::fs::rename(&before, &live) {
        Ok(()) => {
            let _ = writeln!(
                std::io::stderr(),
                "worldd: entries.put-back: the world had no entries; {ENTRIES_BEFORE} held the set it last served and \
                 is its entries again"
            );
            Some(d)
        }
        Err(e) => {
            let _ = writeln!(
                std::io::stderr(),
                "worldd: entries.put-back: {ENTRIES_BEFORE} not put back: {e}"
            );
            None
        }
    }
}

/// An entry file's text, for a start's read of them: none for one that can't be read, which goes to `unread` with why.
pub fn text(file: &Path, unread: &mut Vec<(PathBuf, String)>) -> Option<String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string());
    match text.and_then(|t| json::parse(&t).map(|_| t)) {
        Ok(t) => Some(t),
        Err(why) => {
            unread.push((file.to_owned(), why));
            None
        }
    }
}

/// The entry files a start passed over ([`text`]): each said in the log, and in `health.json` how many and what to do.
pub fn tell(unread: &[(PathBuf, String)]) {
    for (f, why) in unread {
        let _ = writeln!(
            std::io::stderr(),
            "worldd: entries.unread: {}: {why}: passed over; things of its kind keep what is recorded of them",
            f.display()
        );
    }
    if !unread.is_empty() {
        let act = "stop the world, bring the entry files its log names (entries.unread) back from a backup, start it";
        let _ = measures::ENTRIES_UNREAD.set((unread.len(), act));
    }
}

/// The start came through with the entries of `read`: the set the world serves from here. Written only when it is
/// another than the last, beside its place and on the disk before it is renamed in: a kill leaves the old digest or the
/// new, whole.
pub fn keep(dir: &Path, read: Option<&String>) {
    let Some(d) = read.filter(|d| served(dir).as_ref() != Some(d)) else {
        return;
    };
    let written = write_whole(dir, ENTRIES_SERVED, &format!("{d}\n"));
    if let Err(e) = written {
        let _ = writeln!(std::io::stderr(), "worldd: {ENTRIES_SERVED} not kept: {e}");
    }
}

/// A start without entries (`read`) whose header names `unknown` kinds it has no definition of: said in the log and in
/// `health.json`, with what to do.
pub fn say(dir: &Path, read: Option<&String>, unknown: &[String]) {
    // A file the disk does not give leaves no digest either: that set is not gone, and was told of ([`tell`]).
    if read.is_some() || unknown.is_empty() || measures::ENTRIES_UNREAD.get().is_some() {
        return;
    }
    let last = served(dir);
    let is_last = |name: &str| last.is_some() && entries_digest(&dir.join(name)) == last;
    let act = if is_last(ENTRIES_NEXT) {
        format!(
            "{ENTRIES_NEXT} holds the set it last served: stop the world, run `mv {ENTRIES_NEXT} entries` in its \
             folder, start it"
        )
    } else if entries_digest(&dir.join(ENTRIES_BEFORE)).is_some() {
        format!(
            "{ENTRIES_BEFORE} holds a set, not known to be the one it last served: look at it, then stop the world, \
             run `mv {ENTRIES_BEFORE} entries` in its folder, start it"
        )
    } else {
        "no earlier set stands in its folder: stop the world, bring its entries folder back from a backup, start it"
            .to_owned()
    };
    let _ = writeln!(
        std::io::stderr(),
        "worldd: entries.missing: the world has no entries and its header names {} kinds it cannot make without them; \
         it runs on; {act}",
        unknown.len()
    );
    let _ = measures::ENTRIES_MISSING.set((unknown.len(), act));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entries taken (`worldd entries take`) and lost before the world was started on them: the set it last served is the
    /// one it had, and comes back. Lost after that start: the older set beside them is not what it served, and stays.
    #[test]
    fn i9483_entries_taken_and_lost_before_or_after_the_restart() {
        let d = std::env::temp_dir().join(format!("taken-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (live, before) = (d.join("entries"), d.join(ENTRIES_BEFORE));
        for restarted in [false, true] {
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&live).unwrap();
            std::fs::write(live.join("a.json"), "had").unwrap();
            let had = put_back(&d);
            keep(&d, had.as_ref());
            std::fs::create_dir_all(d.join(ENTRIES_NEXT)).unwrap();
            std::fs::write(d.join(ENTRIES_NEXT).join("a.json"), "taken").unwrap();
            crate::entries_upgrade::put_in_place(&d, &mut |_| {}).unwrap();
            assert_eq!(served(&d), had, "taken, not yet served");
            if restarted {
                keep(&d, put_back(&d).as_ref());
                assert_ne!(served(&d), had);
            }
            std::fs::remove_dir_all(&live).unwrap();
            assert_eq!(put_back(&d), had.filter(|_| !restarted));
            assert_eq!((live.exists(), before.exists()), (!restarted, restarted));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The set last served is put back from `entries.before`, by its bytes; another set, an earlier one or one with no
    /// digest kept, is left where it is.
    #[test]
    fn i9483_only_the_set_last_served_is_put_back() {
        let d = std::env::temp_dir().join(format!("missing-entries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let write = |set: &str, text: &str| {
            std::fs::create_dir_all(d.join(set).join("sub")).unwrap();
            std::fs::write(d.join(set).join("sub/a.json"), text).unwrap();
        };
        let has = |set: &str| std::fs::read_to_string(d.join(set).join("sub/a.json")).ok();
        write(ENTRIES_BEFORE, "one");
        assert_eq!(put_back(&d), None, "no digest was kept");
        assert_eq!(
            (has("entries"), has(ENTRIES_BEFORE)),
            (None, Some("one".into()))
        );
        write("entries", "one");
        let one = put_back(&d);
        assert!(one.is_some());
        keep(&d, one.as_ref());
        std::fs::remove_dir_all(d.join("entries")).unwrap();
        write(ENTRIES_BEFORE, "another");
        assert_eq!(put_back(&d), None, "not the set last served");
        assert_eq!(has(ENTRIES_BEFORE), Some("another".into()));
        write(ENTRIES_BEFORE, "one");
        // An empty folder is no entries.
        std::fs::create_dir_all(d.join("entries")).unwrap();
        assert_eq!(put_back(&d), one);
        assert_eq!(
            (has("entries"), has(ENTRIES_BEFORE)),
            (Some("one".into()), None)
        );
        assert_eq!(put_back(&d), one, "and stays");
        let _ = std::fs::remove_dir_all(&d);
    }
}
