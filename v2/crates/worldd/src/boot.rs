//! A world folder's `boot`: the manifest of its public, data-only support (its facts, the entry files it was made
//! with, its moves, entry point and body catalogue, each by its hash, under the kinds its header pins). `worldd serve`
//! writes it at a seed and a fork and checks a fork's at every start; `ops world-restore` asks [`fork_fits`] of a
//! restored folder before it says the world is restored (#9580), so the two never judge by different rules.

use std::collections::BTreeMap;
use std::path::Path;

use replica::effects::Header;
use replica::encode::{Name, Value, decode, encode};
use replica::ids::sha256;

type R<T> = Result<T, String>;

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

/// The public boot manifest (`worldd serve`'s `public_boot`) with `kinds` pinned and the entries' files `names`
/// named, each hashed as it is now.
pub fn boot_of(dir: &Path, kinds: &[Name], names: &[String]) -> R<Vec<u8>> {
    let hash = |p: &Path| -> R<Value> {
        Ok(Value::Bytes(
            sha256(&std::fs::read(p).map_err(io(p))?).to_vec(),
        ))
    };
    let mut files = Vec::new();
    for name in names {
        files.push(Value::Array(vec![
            Value::Bytes(name.as_bytes().to_vec()),
            hash(&dir.join("entries").join(name))?,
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
/// entry file it names, the facts, moves, entry point and body catalogue, each by its hash) under `header`'s kinds.
/// The entry files it names; else what differs.
pub fn fits(dir: &Path, header: &Header) -> R<Vec<String>> {
    let boot = std::fs::read(dir.join("boot")).map_err(io(dir))?;
    let named = boot_files(&boot).ok_or("boot does not read")?;
    match boot_of(dir, &header.kinds, &named) {
        Ok(b) if b == boot => Ok(named),
        Ok(_) => Err("boot, the world's header or a file boot names differs".into()),
        Err(e) => Err(format!("a file boot names: {e}")),
    }
}

/// [`fits`] under the folder's own `header`: whether a fork's folder holds the support its `boot` names. Reads no
/// kinds and builds nothing.
pub fn fork_fits(dir: &Path) -> R<()> {
    let bytes = std::fs::read(dir.join("header")).map_err(io(dir))?;
    let header = Header::read(&bytes).map_err(|e| format!("{}: {}", e.name, e.detail))?;
    fits(dir, &header).map(|_| ())
}
