//! #10024: a world made from a template starts only with the entry files its `boot` names, each by its hash
//! ([`worldd::boot::fits`]). One of them that was changed is put back before that check from a copy on this machine
//! with exactly that hash. The hash decides, and the check then runs as ever. A file with a text a release put there
//! ([`Changes`], #10234) is not a changed one; one changed since comes back as the world was made with it, and the next
//! release mends it again.
//!
//! - **Where:** the world's own `entries.made` (what a release changed, as it was) and `entries.before`, each
//!   template's `entries/`, then those of the templates set aside (`.aside/`), and in each only the file of the same
//!   name. At most [`MOST_PLACES`] folders, [`MOST_FILE`] bytes a file and [`MOST_READ`] in all, so a start is not held
//!   up. A file `boot` does not name is left alone.
//! - **How:** every copy is found before anything is written. The changed file is kept as
//!   [`DAMAGED`]`/<file>.<UTC time>`; the copy is written beside `entries/`, flushed, and renamed into its place. A
//!   kill at any moment leaves each file as it was or mended, and the next start goes on from there.
//! - **Without a copy** nothing is touched and the start is refused `served-fork-support-mismatch`, as the check would,
//!   with the files' names and what an operator does.

use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use replica::ids::sha256;
use supervisor::deploy::{ENTRIES_BEFORE, now_us};
use worldd::boot::{Changes, ENTRIES_MADE, boot_entries};

type R<T> = Result<T, String>;

/// Where a changed file is kept, in the world's folder.
const DAMAGED: &str = "entries.damaged";
/// Where `v2/tools/ops/install.sh` puts a machine's templates; `$WORLDD_TEMPLATES` names another folder.
const TEMPLATES: &str = "/usr/local/lib/souls/templates";
/// How many folders are looked in.
const MOST_PLACES: usize = 64;
/// The largest copy that is read, bytes.
const MOST_FILE: u64 = 4 << 20;
/// How much is read of copies in all, bytes.
const MOST_READ: u64 = 64 << 20;
/// How many files a refusal names.
const MOST_NAMED: usize = 5;

/// One file put back: from which folder, and where the changed one is kept (none when there was no file).
#[derive(Debug, PartialEq)]
struct Mended {
    file: String,
    from: PathBuf,
    kept: Option<PathBuf>,
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| refused(&format!("{}: {e}", path.display()))
}

fn refused(why: &str) -> String {
    format!("served-fork-support-mismatch: {why}")
}

/// Before the start of a world made from a template reads its entries: [`mend`], each file said once in the log.
/// Whether any was put back.
// Real time: the name a changed file is kept under, and how long the start spent here.
#[allow(clippy::disallowed_methods)]
pub fn at_start(dir: &Path) -> R<bool> {
    let templates = templates_folder();
    let began = std::time::Instant::now();
    let mended = mend(dir, &templates, now_us(), &mut |_| {})?;
    let ms = began.elapsed().as_millis();
    for m in &mended {
        let kept = m.kept.as_ref().map_or_else(
            || "it was gone".to_owned(),
            |k| format!("the changed one is {}", k.display()),
        );
        let _ = writeln!(
            std::io::stderr(),
            "worldd: entries.mended: {}: put back from {}, which has it by the hash `boot` gives; {kept} ({ms} ms)",
            m.file,
            m.from.display()
        );
    }
    Ok(!mended.is_empty())
}

fn templates_folder() -> PathBuf {
    let named = std::env::var_os("WORLDD_TEMPLATES");
    named.map_or_else(|| PathBuf::from(TEMPLATES), PathBuf::from)
}

/// Each entry file `boot` names that is not, byte for byte, the one the world at `dir` was made with, and that one's
/// bytes where a copy of it is: what a world going back to an older build gets (#10234), which may not know that a
/// release changed them.
pub(crate) fn originals(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let boot = std::fs::read(dir.join("boot")).ok();
    let mut named = boot.and_then(|b| boot_entries(&b)).unwrap_or_default();
    named.retain(|(file, hash)| {
        let now = std::fs::read(dir.join("entries").join(file));
        plain_name(file) && !now.is_ok_and(|b| sha256(&b).as_slice() == hash)
    });
    let places = places(dir, &templates_folder());
    let mut left = MOST_READ;
    let mut found = |file: &str, hash: &[u8]| {
        let mut at = places.iter().map(|p| p.join(file));
        at.find_map(|p| copy(&p, hash, &mut left))
    };
    let each = named.into_iter().map(|(file, hash)| {
        let bytes = found(&file, &hash);
        (file, bytes)
    });
    each.collect()
}

/// Puts back each entry file `boot` names that is not as it names it. `at` is told each step done (the tests look at
/// what a kill there leaves).
fn mend(dir: &Path, templates: &Path, now: i64, at: &mut dyn FnMut(&str)) -> R<Vec<Mended>> {
    let live = dir.join("entries");
    let boot = std::fs::read(dir.join("boot")).ok();
    // No `boot` that reads, one that names no plain file, or no entries at all: the start's own checks say so.
    let Some(named) = boot.and_then(|b| boot_entries(&b)) else {
        return Ok(Vec::new());
    };
    if !live.is_dir() || !named.iter().all(|(file, _)| plain_name(file)) {
        return Ok(Vec::new());
    }
    let changes = Changes::read(dir).map_err(|why| refused(&why))?;
    let whole = |file: &str, hash: &[u8]| {
        std::fs::read(live.join(file)).is_ok_and(|b| {
            let now = sha256(&b);
            now.as_slice() == hash || changes.by(file, &now).is_some()
        })
    };
    let changed: Vec<_> = named.iter().filter(|(f, h)| !whole(f, h)).collect();
    if changed.is_empty() {
        return Ok(Vec::new());
    }
    let places = places(dir, templates);
    let mut left = MOST_READ;
    let (mut found, mut lost) = (Vec::new(), Vec::new());
    for (file, hash) in changed {
        let copy = |p: &PathBuf| Some((p.clone(), copy(&p.join(file), hash, &mut left)?));
        match places.iter().find_map(copy) {
            Some((from, bytes)) => found.push((file, from, bytes)),
            None => lost.push(format!("entries/{file}")),
        }
    }
    if !lost.is_empty() {
        let more = lost.len().saturating_sub(MOST_NAMED);
        lost.truncate(MOST_NAMED);
        let more = if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        };
        return Err(refused(&format!(
            "{}{more} not as the world's boot names it by hash, and no copy with that hash is in its {ENTRIES_MADE}, \
             its {ENTRIES_BEFORE} or this machine's templates ({}): restore a backup into a new folder (`ops \
             world-restore`), copy only the files named here from its `entries/` into the stopped world, start it; \
             nothing was changed",
            lost.join(", "),
            templates.display()
        )));
    }
    let (kept_in, new) = (dir.join(DAMAGED), dir.join(".entries.mended.new"));
    let mut out = Vec::new();
    for (file, from, bytes) in found {
        let place = live.join(file);
        let kept = keep(&place, &kept_in, &format!("{file}.{}", utc(now)))?;
        at("kept");
        let mut f = std::fs::File::create(&new).map_err(io(&new))?;
        at("begun");
        f.write_all(&bytes)
            .and_then(|()| f.sync_all())
            .map_err(io(&new))?;
        at("written");
        std::fs::rename(&new, &place).map_err(io(&place))?;
        at("in place");
        out.push(Mended {
            file: file.clone(),
            from,
            kept,
        });
    }
    std::fs::File::open(&live)
        .and_then(|f| f.sync_all())
        .map_err(io(&live))?;
    Ok(out)
}

/// Whether `file` names a file of a folder, and nothing beside or above it.
fn plain_name(file: &str) -> bool {
    let mut parts = Path::new(file).components();
    matches!(parts.next(), Some(Component::Normal(n)) if n == file) && parts.next().is_none()
}

/// The folders a copy may lie in, in the order they are asked.
fn places(dir: &Path, templates: &Path) -> Vec<PathBuf> {
    let within = |at: &Path| {
        let each = std::fs::read_dir(at).into_iter().flatten().flatten();
        let mut all: Vec<PathBuf> = each.map(|e| e.path().join("entries")).collect();
        all.retain(|p| p.is_dir());
        all.sort();
        all
    };
    let mut out = vec![dir.join(ENTRIES_MADE), dir.join(ENTRIES_BEFORE)];
    out.extend(within(templates));
    out.extend(within(&templates.join(".aside")));
    out.truncate(MOST_PLACES);
    out
}

/// The bytes of `file` if they have `hash`: none of one that is larger than may be read, or once `left` is used up.
fn copy(file: &Path, hash: &[u8], left: &mut u64) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(file).ok().filter(|m| m.is_file())?;
    if meta.len() > MOST_FILE.min(*left) {
        return None;
    }
    *left -= meta.len();
    let bytes = std::fs::read(file).ok()?;
    (sha256(&bytes).as_slice() == hash).then_some(bytes)
}

/// Keeps the changed file `file` in `folder` as `name`, by a second name for the same bytes, so that it need not read;
/// by a copy on a disk without. None when there is no file.
fn keep(file: &Path, folder: &Path, name: &str) -> R<Option<PathBuf>> {
    if std::fs::symlink_metadata(file).is_err() {
        return Ok(None);
    }
    if !folder.is_dir() {
        std::fs::create_dir(folder).map_err(io(folder))?;
        // The new folder's own name, before the changed file leaves its place.
        if let Some(dir) = folder.parent() {
            std::fs::File::open(dir)
                .and_then(|f| f.sync_all())
                .map_err(io(dir))?;
        }
    }
    let to = folder.join(name);
    match std::fs::hard_link(file, &to) {
        Ok(()) => {}
        // Kept in this same second, by a start that was killed before the copy was in place.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => {
            std::fs::copy(file, &to).map_err(io(&to))?;
            let copied = std::fs::File::open(&to).and_then(|f| f.sync_all());
            copied.map_err(io(&to))?;
        }
    }
    std::fs::File::open(folder)
        .and_then(|f| f.sync_all())
        .map_err(io(folder))?;
    Ok(Some(to))
}

/// `us` since 1970 as a name says it: `20261223T191500Z`.
fn utc(us: i64) -> String {
    let s = us.div_euclid(1_000_000);
    let ([y, m, d], _) = replica::sky::civil_from_days(s.div_euclid(86_400));
    let t = s.rem_euclid(86_400);
    let (h, min, sec) = (t / 3_600, t / 60 % 60, t % 60);
    format!("{y:04}{m:02}{d:02}T{h:02}{min:02}{sec:02}Z")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// 23 December 2026, 19:15:00 UTC.
    const NOW: i64 = 1_798_053_300_000_000;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mend-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn put(at: &Path, files: &[(&str, &str)]) {
        std::fs::create_dir_all(at).unwrap();
        for (name, text) in files {
            std::fs::write(at.join(name), text).unwrap();
        }
    }

    /// A folder's files by name.
    fn files(at: &Path) -> BTreeMap<String, String> {
        let each = std::fs::read_dir(at).into_iter().flatten().flatten();
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        each.filter(|e| e.path().is_file())
            .map(|e| (e.file_name().into_string().unwrap(), read(e.path())))
            .collect()
    }

    /// A world's folder made with `made`: its `boot` names them.
    fn world(d: &Path, made: &[(&str, &str)]) -> PathBuf {
        let w = d.join("world");
        put(&w.join("entries"), made);
        put(&w, &[("facts.json", "{}")]);
        let names: Vec<String> = made.iter().map(|(n, _)| (*n).to_owned()).collect();
        let boot = worldd::boot::boot_of(&w, &[], &names).unwrap();
        std::fs::write(w.join("boot"), boot).unwrap();
        w
    }

    /// Whether the folder is the one its `boot` was written for.
    fn fits(w: &Path) -> bool {
        let boot = std::fs::read(w.join("boot")).unwrap();
        let names = worldd::boot::boot_files(&boot).unwrap();
        worldd::boot::boot_of(w, &[], &names).is_ok_and(|b| b == boot)
    }

    #[test]
    fn i10024_a_changed_file_is_put_back_by_the_hash_and_nothing_else_is_touched() {
        let d = folder("back");
        let w = world(&d, &[("a.json", "a1"), ("b.json", "b1"), ("c.json", "c1")]);
        let t = d.join("templates");
        // The file's name is no word for it: a later template's of the same name has other bytes.
        put(
            &w.join(ENTRIES_BEFORE),
            &[("a.json", "a0"), ("c.json", "c1")],
        );
        put(&t.join("one/entries"), &[("a.json", "a2")]);
        put(&t.join("two/entries"), &[("other.json", "b1")]);
        put(
            &t.join(".aside/one/entries"),
            &[("a.json", "a1"), ("b.json", "b1")],
        );
        assert_eq!(mend(&w, &t, NOW, &mut |_| {}), Ok(Vec::new()), "as made");
        // One changed, one gone, and one a release added, which `boot` does not name.
        put(
            &w.join("entries"),
            &[("a.json", "a1 cut"), ("added.json", "cut")],
        );
        std::fs::remove_file(w.join("entries/c.json")).unwrap();
        assert!(!fits(&w));
        let kept = w.join(DAMAGED).join("a.json.20261223T191500Z");
        let mended = |file: &str, from: PathBuf, kept: Option<PathBuf>| Mended {
            file: file.to_owned(),
            from,
            kept,
        };
        assert_eq!(
            mend(&w, &t, NOW, &mut |_| {}),
            Ok(vec![
                mended("a.json", t.join(".aside/one/entries"), Some(kept.clone())),
                mended("c.json", w.join(ENTRIES_BEFORE), None),
            ])
        );
        assert!(fits(&w), "the check's own rule");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "a1 cut");
        let now = files(&w.join("entries"));
        assert_eq!(now["added.json"], "cut", "not one of its own set");
        assert_eq!(now.len(), 4);
        assert_eq!(mend(&w, &t, NOW, &mut |_| {}), Ok(Vec::new()), "once");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Without the bytes of one, none is touched, and the refusal names it; a copy too large to read is none.
    #[test]
    fn i10024_without_a_copy_the_start_is_refused_by_the_files_name() {
        let d = folder("none");
        let large = "x".repeat(MOST_FILE as usize + 1);
        let w = world(
            &d,
            &[
                ("a.json", "a1"),
                ("b.json", "b1"),
                ("c.json", large.as_str()),
            ],
        );
        let t = d.join("templates");
        let made = [
            ("a.json", "a1"),
            ("b.json", "b2"),
            ("c.json", large.as_str()),
        ];
        put(&t.join("one/entries"), &made);
        put(
            &w.join("entries"),
            &[("a.json", "?"), ("b.json", "?"), ("c.json", "?")],
        );
        let was = files(&w.join("entries"));
        let why = mend(&w, &t, NOW, &mut |_| {}).expect_err("no copy of two");
        println!("{why}");
        assert!(
            why.starts_with("served-fork-support-mismatch: entries/b.json, entries/c.json not ")
        );
        assert!(
            why.contains("ops world-restore") && why.contains("copy only the files named here")
        );
        assert_eq!(files(&w.join("entries")), was);
        assert!(!w.join(DAMAGED).exists());
        // No template folder on this machine at all.
        assert!(mend(&w, &d.join("nowhere"), NOW, &mut |_| {}).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Killed after each step in turn: each file is the changed one or the mended one, whole, nothing else is in
    /// `entries/`, the changed bytes are kept, and the next start ends it.
    #[test]
    fn i10024_a_kill_at_any_step_leaves_each_file_as_it_was_or_mended() {
        let (made, cut) = (
            [("a.json", "a1"), ("b.json", "b1")],
            [("a.json", "a?"), ("b.json", "b?")],
        );
        let mut steps = 0;
        loop {
            let d = folder("kill");
            let w = world(&d, &made);
            put(&d.join("templates/one/entries"), &made);
            put(&w.join("entries"), &cut);
            let mut done = Vec::new();
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                mend(&w, &d.join("templates"), NOW, &mut |step| {
                    done.push(step.to_owned());
                    assert!(done.len() <= steps, "killed here");
                })
            }));
            let now = files(&w.join("entries"));
            println!("killed after {done:?}: {now:?}");
            assert_eq!(now.len(), 2);
            for ((name, whole), (_, was)) in made.iter().zip(&cut) {
                let is = now[*name].as_str();
                assert!(is == *whole || is == *was, "{name}: {is}");
                // The changed bytes are there still: in their place, or kept.
                let kept = files(&w.join(DAMAGED));
                let kept = kept.get(&format!("{name}.20261223T191500Z"));
                assert!(is == *was || kept.is_some_and(|k| k == was), "{name}");
            }
            let ended = run.is_ok();
            // The next start, in the same second and in a later one.
            let later = NOW + (steps as i64 % 2) * 1_000_000;
            mend(&w, &d.join("templates"), later, &mut |_| {}).expect("goes on");
            assert!(fits(&w));
            let _ = std::fs::remove_dir_all(&d);
            if ended {
                break;
            }
            steps += 1;
        }
        assert_eq!(steps, 8, "four steps for each of two files");
    }

    /// What a start spends here, printed: a library's worth of files as made, and all of them changed with the copies
    /// in the last of 40 folders.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn i10024_what_a_start_spends_on_it() {
        let d = folder("time");
        let made: Vec<(String, String)> = (0..500)
            .map(|k| (format!("k{k:03}.json"), format!("{k:05}").repeat(1_000)))
            .collect();
        let made: Vec<(&str, &str)> = made.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        let w = world(&d, &made);
        let t = d.join("templates");
        let other: Vec<(&str, &str)> = made.iter().map(|(n, _)| (*n, "another")).collect();
        for k in 0..39 {
            put(&t.join(format!("t{k:02}/entries")), &other);
        }
        put(&t.join(".aside/last/entries"), &made);
        let time = |what: &str, files: usize| {
            let began = std::time::Instant::now();
            assert_eq!(mend(&w, &t, NOW, &mut |_| {}).unwrap().len(), files);
            println!("{what}: {} ms", began.elapsed().as_millis());
        };
        time("500 files of 5 kB as made", 0);
        put(
            &w.join("entries"),
            &made[..1].iter().map(|(n, _)| (*n, "?")).collect::<Vec<_>>(),
        );
        time("one of them changed, its copy in the last of 40 folders", 1);
        put(&w.join("entries"), &other);
        time("all of them changed", 500);
        assert!(fits(&w));
        let _ = std::fs::remove_dir_all(&d);
    }
}
