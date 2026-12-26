//! What a program run by hand on the directory's machine needs to write the store the directory reads
//! (`register-world`, `directoryd site-operator`): the unit's settings, the store they name, and the folder's owner.

use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::folder::{self, Folder};
use super::s3::S3;
use super::store::{R, Store, refuse};
use crate::worlds::list::{WORLD_STORE_DEFAULT, WORLD_STORE_ENV};

/// The `KEY=value` lines of `files`, as a unit's `EnvironmentFile=` has them; a later file's over an earlier one's.
pub fn settings(files: &[String]) -> R<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for f in files {
        let text =
            std::fs::read_to_string(f).or_else(|e| refuse("env-file", format!("{f}: {e}")))?;
        for line in text.lines() {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            if line.starts_with('#') || k.is_empty() {
                continue;
            }
            let v = v.trim();
            let v = [('"', '"'), ('\'', '\'')]
                .iter()
                .find_map(|(a, b)| v.strip_prefix(*a)?.strip_suffix(*b))
                .unwrap_or(v);
            out.insert(k.trim().to_owned(), v.to_owned());
        }
    }
    Ok(out)
}

/// The store the directory picks from its environment, and what to call it (never its address): the bucket
/// `DIRECTORY_STORE_*` names, else the folder [`WORLD_STORE_ENV`], which must be there already: a folder made by root
/// would shut the directory out of its own store. `set` is read over this process's environment.
#[allow(clippy::type_complexity)]
pub fn store(
    set: &BTreeMap<String, String>,
) -> R<(Box<dyn Store + Send + Sync>, Option<PathBuf>, String)> {
    let var = |k: &str| {
        set.get(k)
            .cloned()
            .or_else(|| std::env::var(k).ok())
            .filter(|v| !v.is_empty())
    };
    if let Some(bucket) = S3::from_vars(var) {
        return Ok((Box::new(bucket?), None, "the offsite bucket".to_owned()));
    }
    let root = PathBuf::from(var(WORLD_STORE_ENV).unwrap_or_else(|| WORLD_STORE_DEFAULT.into()));
    if !root.is_dir() {
        return refuse(
            "store-missing",
            format!("{}: no such folder", root.display()),
        );
    }
    let said = format!("the folder {}", root.display());
    Ok((Box::new(Folder::new(root.clone())), Some(root), said))
}

/// Hands what a root run made in the folder store at `root` to the folder's owner: `keys`, the folders they lie in,
/// and the folder's lock files ([`folder::LOCKS`]).
pub fn hand_over(root: &Path, keys: &[String]) -> R<()> {
    let owner = std::fs::metadata(root).or_else(|e| refuse("store-error", e.to_string()))?;
    let locks = std::fs::read_dir(root.join(folder::LOCKS))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| format!("{}/{}", folder::LOCKS, e.file_name().to_string_lossy()));
    let above = keys
        .iter()
        .filter_map(|k| k.split_once('/').map(|(a, _)| a.to_owned()));
    let named = [folder::LOCKS.to_owned()]
        .into_iter()
        .chain(above)
        .chain(keys.iter().cloned())
        .chain(locks);
    for p in named {
        let p = root.join(p);
        let Ok(m) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if (m.uid(), m.gid()) != (owner.uid(), owner.gid()) {
            std::os::unix::fs::lchown(&p, Some(owner.uid()), Some(owner.gid())).or_else(|e| {
                refuse(
                    "store-owner",
                    format!(
                        "{}: {e}: run it as the store folder's owner or root",
                        p.display()
                    ),
                )
            })?;
        }
    }
    Ok(())
}
