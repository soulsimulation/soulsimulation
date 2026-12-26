//! A world folder's `boot`: the manifest of its public, data-only support (its facts, the entry files it was made
//! with, its moves, entry point and body catalogue, each by its hash, under the kinds its header pins). `worldd serve`
//! writes it at a seed and a fork and checks a fork's at every start; `ops world-restore` asks [`fork_fits`] of a
//! restored folder before it says the world is restored (#9580), so the two never judge by different rules.
//!
//! #10234: a fork's `boot` stays as it was written, and a release may still mend an entry it names whose kind keeps its
//! hash (`entries_upgrade`). `<world>/`[`ENTRIES_MADE`] then has, for each file so changed, the entry the world was made
//! with (the one `boot` names) under the file's name, and in [`Changes`] the hash of each text a release put in its
//! place. A file is right by `boot`'s hash or by one of those. [`LEFT`] beside them has what a rollback took out.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub use directoryd::backup::ENTRIES_MADE;
use replica::effects::Header;
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::ids::sha256;

type R<T> = Result<T, String>;

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// In [`ENTRIES_MADE`]: each entry a release had put in place of one a fork was made with, as it was when a rollback put
/// that one back (#10234). What things hold since then may be by it, and the next release's entry is judged by both.
pub const LEFT: &str = "left";

/// Who wrote an entry over the one a fork was made with (#10234).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum By {
    /// A release's move (`worldd entries stage`).
    Release,
    /// The world's own operator (`worldd entries take`), from a folder of their choice.
    Taken,
}

/// Each text a release or the world's operator put in place of a fork's entry, or added to them (#10234):
/// `<world>/`[`ENTRIES_MADE`]`/`[`Changes::FILE`], one line each, `<SHA-256 in hex> <release|taken> <file>`. None is
/// ever taken away, and each is there before the entries themselves change, so the set a world has at any moment is right
/// by it. The last line of a file is of the text a start last found in its place, or of one staged since.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes(Vec<(String, String, By)>);

impl Changes {
    /// No entry's file: those end in `.json`.
    pub const FILE: &str = "changes";

    /// Those of the world at `dir`; without a list, none. A list that is there and does not read is an error: a world
    /// whose disk fails is not one that no release has changed. A line that does not read is none.
    pub fn read(dir: &Path) -> R<Changes> {
        let at = dir.join(ENTRIES_MADE).join(Self::FILE);
        let text = match std::fs::read_to_string(&at) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(io(&at)(e)),
        };
        let line = |l: &str| {
            let (hash, rest) = l.split_once(' ')?;
            let (by, file) = rest.split_once(' ')?;
            let by = match by {
                "release" => By::Release,
                "taken" => By::Taken,
                _ => return None,
            };
            Some((file.to_owned(), hash.to_owned(), by))
        };
        Ok(Changes(text.lines().filter_map(line).collect()))
    }

    /// `file` with the bytes of `hash` is `by`'s from here on, and the last of `file`.
    pub fn add(&mut self, file: &str, hash: &[u8], by: By) {
        let hash = to_hex(hash);
        self.0.retain(|(f, h, _)| f != file || *h != hash);
        self.0.push((file.to_owned(), hash, by));
    }

    /// Who wrote `file` with the bytes of `hash`, if one of them did.
    pub fn by(&self, file: &str, hash: &[u8]) -> Option<By> {
        let hash = to_hex(hash);
        let mut all = self.0.iter();
        all.find(|(f, h, _)| f == file && *h == hash)
            .map(|(_, _, by)| *by)
    }

    /// The hash of each text of `file`, in hex, the last first.
    pub fn of<'a>(&'a self, file: &'a str) -> impl Iterator<Item = &'a str> {
        let all = self.0.iter().rev().filter(move |(f, _, _)| f == file);
        all.map(|(_, hash, _)| hash.as_str())
    }

    /// The files it has a text of, each once.
    pub fn files(&self) -> BTreeSet<&str> {
        self.0.iter().map(|(file, _, _)| file.as_str()).collect()
    }

    /// The file's text.
    pub fn text(&self) -> String {
        let line = |(file, hash, by): &(String, String, By)| {
            let by = match by {
                By::Release => "release",
                By::Taken => "taken",
            };
            format!("{hash} {by} {file}\n")
        };
        self.0.iter().map(line).collect()
    }
}

/// The public boot manifest (`worldd serve`'s `public_boot`) with `kinds` pinned and the entries' files `names`
/// named, each hashed as it is now.
pub fn boot_of(dir: &Path, kinds: &[Name], names: &[String]) -> R<Vec<u8>> {
    manifest(dir, kinds, names, &|_, now| now)
}

/// [`boot_of`], each entry file named by what `named` makes of its name and its hash now.
fn manifest(
    dir: &Path,
    kinds: &[Name],
    names: &[String],
    named: &dyn Fn(&str, Vec<u8>) -> Vec<u8>,
) -> R<Vec<u8>> {
    let now = |p: &Path| -> R<Vec<u8>> { Ok(sha256(&std::fs::read(p).map_err(io(p))?).to_vec()) };
    let hash = |p: &Path| -> R<Value> { Ok(Value::Bytes(now(p)?)) };
    let mut files = Vec::new();
    for name in names {
        let is = now(&dir.join("entries").join(name))?;
        files.push(Value::Array(vec![
            Value::Bytes(name.as_bytes().to_vec()),
            Value::Bytes(named(name, is)),
        ]));
    }
    let mut values = BTreeMap::from([
        (1, Value::Bytes(b"souls/public-boot/1".to_vec())),
        (2, hash(&dir.join("facts.json"))?),
        (
            3,
            Value::Array(kinds.iter().cloned().map(Value::Text).collect()),
        ),
        (4, Value::Array(files)),
    ]);
    if dir.join("moves.json").exists() {
        values.insert(5, hash(&dir.join("moves.json"))?);
    }
    if dir.join("entry.json").exists() {
        values.insert(6, hash(&dir.join("entry.json"))?);
    }
    let bodies = dir.join("bodies.json");
    match std::fs::symlink_metadata(&bodies) {
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err("template-bodies-invalid: catalogue is a regular file".into());
            }
            let bytes = std::fs::read(&bodies).map_err(io(&bodies))?;
            skills::wear::Catalogue::read(
                std::str::from_utf8(&bytes).map_err(|_| "template-bodies-invalid")?,
            )
            .map_err(|_| "template-bodies-invalid")?;
            values.insert(7, Value::Bytes(sha256(&bytes).to_vec()));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.to_string()),
    }
    encode(&Value::Map(values)).map_err(|e| e.to_string())
}

/// The entries' files a manifest ([`boot_of`]) names, in its order.
pub fn boot_files(boot: &[u8]) -> Option<Vec<String>> {
    let named = boot_entries(boot)?.into_iter();
    Some(named.map(|(name, _)| name).collect())
}

/// [`boot_files`], each with the SHA-256 the manifest gives it.
pub fn boot_entries(boot: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let Value::Map(m) = decode(boot).ok()?.value else {
        return None;
    };
    let Value::Array(files) = m.get(&4)? else {
        return None;
    };
    files
        .iter()
        .map(|f| match f {
            Value::Array(pair) => match pair.as_slice() {
                [Value::Bytes(name), Value::Bytes(hash)] => {
                    Some((String::from_utf8(name.clone()).ok()?, hash.clone()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The first check of a fork's start: the folder's `boot` reads, and it is the manifest of the folder as it is (every
/// entry file it names, the facts, moves, entry point and body catalogue, each by its hash) under `kinds`, the world's
/// header's. An entry file with a text a release put there ([`Changes`], #10234) stands for the one `boot` names. The
/// entry files it names; else what differs.
pub fn fits(dir: &Path, kinds: &[Name]) -> R<Vec<String>> {
    let boot = std::fs::read(dir.join("boot")).map_err(io(dir))?;
    let made = boot_entries(&boot).ok_or("boot does not read")?;
    let changes = Changes::read(dir)?;
    let named = |file: &str, now: Vec<u8>| match changes.by(file, &now) {
        Some(_) => made
            .iter()
            .find(|(f, _)| f == file)
            .map_or(now, |(_, hash)| hash.clone()),
        None => now,
    };
    let names: Vec<String> = made.iter().map(|(name, _)| name.clone()).collect();
    match manifest(dir, kinds, &names, &named) {
        Ok(b) if b == boot => Ok(names),
        Ok(_) => Err("boot, the world's header or a file boot names differs".into()),
        Err(e) => Err(format!("a file boot names: {e}")),
    }
}

/// [`fits`] under the folder's own `header`: whether a fork's folder holds the support its `boot` names. Reads no
/// kinds and builds nothing.
pub fn fork_fits(dir: &Path) -> R<()> {
    let bytes = std::fs::read(dir.join("header")).map_err(io(dir))?;
    let header = Header::read(&bytes).map_err(|e| format!("{}: {}", e.name, e.detail))?;
    fits(dir, &header.kinds).map(|_| ())
}
