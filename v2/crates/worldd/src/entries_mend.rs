//! #10024: a world made from a template starts only with the entry files its `boot` names, each by its hash
//! ([`worldd::boot::fits`]). One of them that was changed is put back before that check from a copy on this machine
//! with exactly that hash. The hash decides, and the check then runs as ever. A file with a text a release put there
//! ([`Changes`], #10234) is not a changed one; one changed since comes back with that text, by its hash, where a copy of it
//! is, else as the world was made with it, and the next release mends it again. Such a file put back keeps the rule that
//! stood for its kind ([`stood`], `worldd::closed::kept`), until a release or the world's operator gives it another text.
//!
//! - **Where:** the world's own `entries.made` (what a release changed, as it was; and what a rollback took out) and
//!   `entries.before`, each template's `entries/`, then those of the templates set aside (`.aside/`), and in each only
//!   the file of the same name. At most [`MOST_PLACES`] folders, [`MOST_FILE`] bytes a file and [`MOST_READ`] in all, so
//!   a start is not held up. A file `boot` does not name is left alone.
//! - **How:** every copy is found before anything is written. The changed file is kept as
//!   [`DAMAGED`]`/<file>.<UTC time>`; the copy is written beside `entries/`, flushed, and renamed into its place. A
//!   kill at any moment leaves each file as it was or mended, and the next start goes on from there.
//! - **Without a copy** nothing is touched and the start is refused `served-fork-support-mismatch`, as the check would,
//!   with the files' names and what an operator does.

use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use replica::encode::to_hex;
use replica::ids::sha256;
use replica::rules::json::{self, Value as Json};
use replica::world_model::plain;
use supervisor::deploy::{ENTRIES_BEFORE, now_us, write_whole};
use worldd::boot::{By, Changes, ENTRIES_MADE, LEFT, boot_entries};
use worldd::closed::kept;

type R<T> = Result<T, String>;

/// Where a changed file is kept, in the world's folder.
const DAMAGED: &str = "entries.damaged";
/// In [`ENTRIES_MADE`]: the rule that stands for each kind whose entry file was put back though a release had changed it
/// (#10234), one JSON object by the files' names, each `{"kind", "text": <SHA-256 of what was put back>, "rule"}`. It
/// holds while the file has that text.
const STOOD: &str = "stood";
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

/// One file put back: from which folder, whether with a text a release gave it, and where the changed one is kept (none
/// when there was no file).
#[derive(Debug, PartialEq)]
struct Mended {
    file: String,
    from: PathBuf,
    releases: bool,
    kept: Option<PathBuf>,
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| refused(&format!("{}: {e}", path.display()))
}

fn refused(why: &str) -> String {
    format!("served-fork-support-mismatch: {why}")
}

/// Before the start of a world made from a template reads its entries: [`mend`], each file said once in the log, and
/// [`last`]. Whether any was put back.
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
        let by = match m.releases {
            true => "as a release put it there",
            false => "by the hash `boot` gives",
        };
        let _ = writeln!(
            std::io::stderr(),
            "worldd: entries.mended: {}: put back from {}, which has it {by}; {kept} ({ms} ms)",
            m.file,
            m.from.display()
        );
    }
    if let Err(why) = last(dir) {
        let _ = writeln!(
            std::io::stderr(),
            "worldd: {ENTRIES_MADE}/{}: not written: {why}",
            Changes::FILE
        );
    }
    Ok(!mended.is_empty())
}

/// Of each file a release changed, the text it has now becomes the last on the list ([`Changes`]): the one [`mend`] looks
/// for first, whatever was staged and never came in, or came in and went out again. Only a text the list has, or the one
/// `boot` names: any other is somebody's own, and a start never writes it down as a release's.
pub(crate) fn last(dir: &Path) -> R<()> {
    let mut changes = Changes::read(dir)?;
    let boot = std::fs::read(dir.join("boot")).ok();
    let boot = boot.and_then(|b| boot_entries(&b)).unwrap_or_default();
    let named = |file: &str, now: &[u8]| boot.iter().any(|(f, hash)| f == file && hash == now);
    let mut moved = Vec::new();
    for file in changes.files() {
        let Ok(now) = std::fs::read(dir.join("entries").join(file)) else {
            continue;
        };
        let now = sha256(&now);
        if changes.of(file).next() != Some(to_hex(&now).as_str()) {
            let made = named(file, &now).then_some(By::Release);
            if let Some(by) = changes.by(file, &now).or(made) {
                moved.push((file.to_owned(), now, by));
            }
        }
    }
    if moved.is_empty() {
        return Ok(());
    }
    for (file, now, by) in moved {
        changes.add(&file, &now, by);
    }
    let written = write_whole(&dir.join(ENTRIES_MADE), Changes::FILE, &changes.text());
    written.map_err(|e| e.to_string())
}

/// The rules written down in [`STOOD`], by the files' names; none where they do not read.
fn rules(dir: &Path) -> Vec<(String, Json)> {
    let text = std::fs::read_to_string(dir.join(ENTRIES_MADE).join(STOOD)).ok();
    let read = text.and_then(|t| json::parse(&t).ok());
    read.and_then(|v| Some(v.obj()?.to_vec()))
        .unwrap_or_default()
}

/// Before the files `found` come back, each with its text: of those a release had changed, the rule that stands for the
/// kind is written down ([`STOOD`]), as the world's last start kept it.
fn write_rules(dir: &Path, changes: &Changes, found: &[(&str, &[u8])]) -> R<()> {
    let kept = kept::rules(dir);
    let mut all = rules(dir);
    let was = all.clone();
    for (file, bytes) in found {
        if changes.of(file).next().is_none() {
            continue;
        }
        let entry = std::str::from_utf8(bytes).map(json::parse);
        let Ok(Ok(entry)) = entry else { continue };
        let Some(kind) = entry.get("kind").and_then(Json::str) else {
            continue;
        };
        let Some(rule) = kept.get(plain(kind)) else {
            continue;
        };
        all.retain(|(f, _)| f != file);
        let stands = Json::object([
            ("kind", Json::s(kind)),
            ("text", Json::s(&to_hex(&sha256(bytes)))),
            ("rule", rule.clone()),
        ]);
        all.push(((*file).to_owned(), stands));
    }
    if all == was {
        return Ok(());
    }
    let at = dir.join(ENTRIES_MADE);
    write_whole(&at, STOOD, &(Json::Obj(all).to_json() + "\n")).map_err(io(&at))
}

/// Of the world's entries `kinds`, as its start read them, each whose file is one put back ([`STOOD`]) goes by the rule
/// that stands for its kind too (`worldd::closed::kept::under`): those kinds, each with that rule.
pub fn stood(dir: &Path, kinds: &mut [(String, Json)]) -> Vec<(String, Json)> {
    let mut out = Vec::new();
    for (file, stands) in rules(dir) {
        let word = |key: &str| stands.get(key).and_then(Json::str);
        let (Some(kind), Some(text), Some(rule)) = (word("kind"), word("text"), stands.get("rule"))
        else {
            continue;
        };
        let now = std::fs::read(dir.join("entries").join(&file));
        if !now.is_ok_and(|b| to_hex(&sha256(&b)) == text) {
            continue;
        }
        if let Some((_, entry)) = kinds.iter_mut().find(|(k, _)| k == kind) {
            kept::under(entry, rule);
            out.push((kind.to_owned(), rule.clone()));
        }
    }
    out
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
        at.find_map(|p| copy(&p, &to_hex(hash), &mut left))
    };
    let each = named.into_iter().map(|(file, hash)| {
        let bytes = found(&file, &hash);
        (file, bytes)
    });
    each.collect()
}

/// Puts back each entry file `boot` names that is neither as it names it nor as a release put it there. `at` is told each
/// step done (the tests look at what a kill there leaves).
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
    let mut look = |file: &str, hash: &str| {
        let copy = |p: &PathBuf| Some((p.clone(), copy(&p.join(file), hash, &mut left)?));
        places.iter().find_map(copy)
    };
    // The one the world was made with, for every file; then, with what is left to read, the release's own, the last first.
    let made: Vec<_> = changed.iter().map(|(f, h)| look(f, &to_hex(h))).collect();
    let (mut found, mut lost) = (Vec::new(), Vec::new());
    for ((file, hash), made) in changed.into_iter().zip(made) {
        let made = made.map(|(from, bytes)| (from, bytes, false));
        let was = to_hex(hash);
        let mut after = changes.of(file).take_while(|h| *h != was);
        let releases = after.find_map(|h| look(file, h));
        let releases = releases.map(|(from, bytes)| (from, bytes, true));
        match releases.or(made) {
            Some((from, bytes, releases)) => found.push((file, from, bytes, releases)),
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
    let texts = found.iter().map(|(f, _, b, _)| (f.as_str(), b.as_slice()));
    write_rules(dir, &changes, &texts.collect::<Vec<_>>())?;
    let (kept_in, new) = (dir.join(DAMAGED), dir.join(".entries.mended.new"));
    let mut out = Vec::new();
    for (file, from, bytes, releases) in found {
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
            releases,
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
    let made = dir.join(ENTRIES_MADE);
    let mut out = vec![made.join(LEFT), made, dir.join(ENTRIES_BEFORE)];
    out.extend(within(templates));
    out.extend(within(&templates.join(".aside")));
    out.truncate(MOST_PLACES);
    out
}

/// The bytes of `file` if they have `hash` (hex): none of one that is larger than may be read, or once `left` is used up.
fn copy(file: &Path, hash: &str, left: &mut u64) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(file).ok().filter(|m| m.is_file())?;
    if meta.len() > MOST_FILE.min(*left) {
        return None;
    }
    *left -= meta.len();
    let bytes = std::fs::read(file).ok()?;
    (to_hex(&sha256(&bytes)) == hash).then_some(bytes)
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
            releases: false,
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

    /// #10234: a file a release changed comes back with the release's own text, the one the world was last on first, where
    /// a copy with its hash is; else as the world was made with it, and the rule kept for its kind stands while it has
    /// that text. One no release changed keeps none.
    #[test]
    fn i10234_a_file_a_release_changed_comes_back_as_the_release_left_it() {
        let d = folder("release");
        let entry = |kind: &str, more: &str| {
            format!(r#"{{"format": "souls-entry/1", "kind": "eden:{kind}"{more}}}"#)
        };
        let shut = |rule: &str| format!(r#", "closed": {{"audience": {{"rule": "{rule}"}}}}"#);
        let (made, one, two, three) = (
            entry("box", ""),
            entry("box", &shut("owner")),
            entry("box", &shut("creator")),
            entry("box", &shut("linked")),
        );
        let bin = entry("bin", "");
        let w = world(&d, &[("a.json", &made), ("b.json", &bin)]);
        let (t, list) = (d.join("templates"), w.join(ENTRIES_MADE));
        put(&list, &[("a.json", &made)]);
        put(&w.join(ENTRIES_BEFORE), &[("b.json", &bin)]);
        let rule = |rule: &str| {
            json::parse(&format!(
                r#"{{"closed": {{"audience": {{"rule": "{rule}"}}}}}}"#
            ))
            .unwrap()
        };
        let shown = Json::object([
            ("format", Json::s("souls/entries-shown/1")),
            (
                "kinds",
                Json::object([("eden:box", rule("creator")), ("eden:bin", rule("owner"))]),
            ),
        ]);
        std::fs::write(w.join("entries.shown"), shown.to_json()).unwrap();
        let mut changes = Changes::default();
        for text in [&one, &two] {
            changes.add("a.json", &sha256(text.as_bytes()), By::Release);
        }
        std::fs::write(list.join(Changes::FILE), changes.text()).unwrap();
        let order = || -> Vec<String> {
            let read = Changes::read(&w).unwrap();
            read.of("a.json").map(str::to_owned).collect()
        };
        let hex = |text: &str| to_hex(&sha256(text.as_bytes()));
        let comes_back = |from: &Path, releases: bool, text: &str| {
            for f in ["a.json", "b.json"] {
                put(&w.join("entries"), &[(f, "cut")]);
            }
            let done = mend(&w, &t, NOW, &mut |_| {}).unwrap();
            assert_eq!((&*done[0].from, done[0].releases), (from, releases));
            assert_eq!((done[1].file.as_str(), done[1].releases), ("b.json", false));
            assert_eq!(files(&w.join("entries"))["a.json"], text);
        };
        // How many kinds a start has go by a rule that stood, and what the box then keeps.
        let goes_by = || {
            let now = std::fs::read_to_string(w.join("entries/a.json")).unwrap();
            let kinds = [now, bin.clone()].map(|e| json::parse(&e).unwrap());
            let mut kinds: Vec<_> = ["eden:box", "eden:bin"]
                .map(str::to_owned)
                .into_iter()
                .zip(kinds)
                .collect();
            let stood = stood(&w, &mut kinds);
            assert!(stood.iter().all(|(k, _)| k == "eden:box"), "{stood:?}");
            assert!(kinds[1].1.get("closed").is_none(), "no release changed it");
            (stood.len(), kinds[0].1.get("closed").map(Json::to_json))
        };
        let creators = rule("creator").get("closed").map(Json::to_json);
        assert_eq!(goes_by(), (0, None), "nothing was put back yet");
        // No copy of a release's text: the one the world was made with, and the rule that stood.
        comes_back(&list, false, &made);
        for _ in 0..2 {
            assert_eq!(goes_by(), (1, creators.clone()));
        }
        // It is the last the world was on, now; and a text the world was on before is one of the release's too.
        assert_eq!(order(), [hex(&two), hex(&one)]);
        last(&w).unwrap();
        assert_eq!(order(), [hex(&made), hex(&two), hex(&one)]);
        put(&w.join("entries"), &[("a.json", &two)]);
        last(&w).unwrap();
        assert_eq!(order(), [hex(&two), hex(&made), hex(&one)]);
        assert_eq!(goes_by().0, 0, "another text goes by itself");
        put(&t.join("old/entries"), &[("a.json", &one)]);
        comes_back(&list, false, &made);
        put(&t.join("new/entries"), &[("a.json", &two)]);
        comes_back(&t.join("new/entries"), true, &two);
        // What a rollback took out lies in the world itself. A text staged and never put there is the last until a start.
        put(&list.join(LEFT), &[("a.json", &two)]);
        comes_back(&list.join(LEFT), true, &two);
        changes.add("a.json", &sha256(three.as_bytes()), By::Release);
        std::fs::write(list.join(Changes::FILE), changes.text()).unwrap();
        last(&w).unwrap();
        assert_eq!(order()[..2], [hex(&two), hex(&three)]);
        // With every copy of the release's and of the first one gone, the start is refused, as ever.
        for gone in [list.join("a.json"), list.join(LEFT).join("a.json")] {
            std::fs::remove_file(gone).unwrap();
        }
        std::fs::remove_dir_all(&t).unwrap();
        put(&w.join("entries"), &[("a.json", "cut")]);
        let why = mend(&w, &t, NOW, &mut |_| {}).expect_err("no copy");
        assert!(why.contains("entries/a.json not as"), "{why}");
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
