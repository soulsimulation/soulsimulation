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

use std::io::Write as _;
use std::path::Path;

use replica::encode::to_hex;
use replica::ids::sha256;
use supervisor::deploy::{ENTRIES_BEFORE, ENTRIES_NEXT};
use worldd::measures;

/// The digest of the entries the world last served, in its folder.
const SERVED: &str = "entries.served";

/// The digest of the set under `at`, each file's path in it and its bytes: none for no folder, no file, or one that
/// does not read.
fn digest(at: &Path) -> Option<String> {
    fn walk(at: &Path, under: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
        for e in std::fs::read_dir(at)? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, under, out)?;
            } else {
                let name = p.strip_prefix(under).unwrap_or(&p).display().to_string();
                out.push(format!("{} {name}\n", to_hex(&sha256(&std::fs::read(&p)?))));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(at, at, &mut files).ok()?;
    files.sort();
    (!files.is_empty()).then(|| to_hex(&sha256(files.concat().as_bytes())))
}

fn served(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join(SERVED)).ok()?;
    Some(text.trim().to_owned())
}

/// Before the start reads the entries: puts back a set that is certainly the one the world last served. The digest of
/// the entries the start then reads, for [`keep`].
pub fn put_back(dir: &Path) -> Option<String> {
    let live = dir.join("entries");
    if let Some(d) = digest(&live) {
        return Some(d);
    }
    let before = dir.join(ENTRIES_BEFORE);
    let d = digest(&before).filter(|d| served(dir).as_ref() == Some(d))?;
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

/// The start came through with the entries of `read`: the set the world serves from here. Written only when it is
/// another than the last, beside its place and on the disk before it is renamed in: a kill leaves the old digest or the
/// new, whole.
pub fn keep(dir: &Path, read: Option<&String>) {
    let Some(d) = read.filter(|d| served(dir).as_ref() != Some(d)) else {
        return;
    };
    let (building, at) = (dir.join(format!(".{SERVED}.new")), dir.join(SERVED));
    let written = std::fs::write(&building, format!("{d}\n"))
        .and_then(|()| std::fs::File::open(&building)?.sync_all())
        .and_then(|()| std::fs::rename(&building, &at));
    if let Err(e) = written {
        let _ = writeln!(std::io::stderr(), "worldd: {SERVED} not kept: {e}");
    }
}

/// A start without entries (`read`) whose header names `unknown` kinds it has no definition of: said in the log and in
/// `health.json`, with what to do.
pub fn say(dir: &Path, read: Option<&String>, unknown: &[String]) {
    if read.is_some() || unknown.is_empty() {
        return;
    }
    let last = served(dir);
    let is_last = |name: &str| last.is_some() && digest(&dir.join(name)) == last;
    let act = if is_last(ENTRIES_NEXT) {
        format!(
            "{ENTRIES_NEXT} holds the set it last served: stop the world, run `mv {ENTRIES_NEXT} entries` in its \
             folder, start it"
        )
    } else if digest(&dir.join(ENTRIES_BEFORE)).is_some() {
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

    #[test]
    #[allow(clippy::disallowed_methods)]
    fn trial_time() {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        for k in 0..6 {
            let t = std::time::Instant::now();
            let d = digest(&at);
            println!("DIGEST {k} {} us {}", t.elapsed().as_micros(), d.is_some());
        }
    }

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
        assert_eq!((has("entries"), has(ENTRIES_BEFORE)), (None, Some("one".into())));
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
        assert_eq!((has("entries"), has(ENTRIES_BEFORE)), (Some("one".into()), None));
        assert_eq!(put_back(&d), one, "and stays");
        let _ = std::fs::remove_dir_all(&d);
    }
}
