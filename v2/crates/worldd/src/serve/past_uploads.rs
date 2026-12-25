//! What this world's recorded past needs of its uploads, written beside them for the gateway
//! (`replica::history::uploads`, which says what the list holds and why).
//!
//! The archiver's thread writes it ([`Told`]), once it has taken every record the world handed it, when a name is new
//! and otherwise once in [`EVERY`], so that the gateway knows up to when it is whole. A start that is still making the
//! history again writes nothing: the list of the run before stays, and says itself how far it reached. A world that
//! records no history says so once ([`none`]).

use replica::history::uploads::{FILE, read, text};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often the list is written when no name is new.
const EVERY: Duration = Duration::from_secs(60);
/// The soonest it is written again for a new one.
const SOONEST: Duration = Duration::from_secs(5);

/// The list as the archiver writes it.
pub struct Told {
    path: PathBuf,
    /// How many names the last one written held (they only grow, so as many are the same), and when it was written.
    last: Option<(usize, Instant)>,
    /// A write failed, and it was said.
    failed: bool,
}

impl Told {
    /// The list of the world whose log is `log`.
    pub fn beside(log: &Path) -> Told {
        Told {
            path: log.with_file_name(FILE),
            last: None,
            failed: false,
        }
    }

    /// Writes `names`, every upload named before the world time `to`, when that is due. A disk that does not take it is
    /// said once, and tried again when it is due again: the gateway removes nothing meanwhile.
    pub fn tell(&mut self, to: i64, names: &BTreeSet<String>) {
        let due = match self.last {
            None => true,
            Some((many, at)) if many == names.len() => at.elapsed() >= EVERY,
            Some((_, at)) => at.elapsed() >= SOONEST,
        };
        if !due {
            return;
        }
        self.last = Some((names.len(), Instant::now()));
        match put(&self.path, &text(to, names)) {
            Ok(()) => self.failed = false,
            Err(e) => {
                if !std::mem::replace(&mut self.failed, true) {
                    said(&self.path, &e);
                }
            }
        }
    }
}

/// The world in `dir` records no history, so no past needs a file. A list an earlier run left, with names in it, stays: it
/// recorded one.
pub fn none(dir: &Path) {
    let path = dir.join(FILE);
    let left = std::fs::read_to_string(&path).ok().and_then(|t| read(&t));
    if left.is_some_and(|p| !p.names.is_empty()) {
        return;
    }
    if let Err(e) = put(&path, &text(i64::MAX, &BTreeSet::new())) {
        said(&path, &e);
    }
}

/// Written beside its place and renamed, so a reader never sees half of it.
fn put(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("past.new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

fn said(path: &Path, e: &std::io::Error) {
    use std::io::Write;
    let _ = writeln!(
        std::io::stderr(),
        "worldd: which uploads the recorded past needs is not written, so the gateway removes none: {}: {e}",
        path.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::history::uploads::Past;

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("worldd-past-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn there(dir: &Path) -> Option<Past> {
        read(&std::fs::read_to_string(dir.join(FILE)).ok()?)
    }

    fn names(pairs: &[&str]) -> BTreeSet<String> {
        let name = |p: &&str| format!("1220{}", p.repeat(32));
        pairs.iter().map(name).collect()
    }

    #[test]
    fn it_is_written_at_once_and_then_only_when_due() {
        let dir = folder("due");
        let mut told = Told::beside(&dir.join("log"));
        let one = names(&["ab"]);
        told.tell(5, &one);
        let first = Past { to: 5, names: one };
        assert_eq!(there(&dir), Some(first.clone()));
        told.tell(6, &first.names);
        told.tell(7, &names(&["ab", "cd"]));
        assert_eq!(there(&dir), Some(first), "neither is due yet");
        // As if the last were a while ago.
        told.last = None;
        told.tell(8, &names(&["ab", "cd"]));
        let now = there(&dir).unwrap();
        assert_eq!((now.to, now.names.len()), (8, 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_world_with_no_history_says_so_and_never_over_a_list_with_names() {
        let dir = folder("none");
        none(&dir);
        let nothing = Past {
            to: i64::MAX,
            names: BTreeSet::new(),
        };
        assert_eq!(there(&dir), Some(nothing));
        std::fs::write(dir.join(FILE), text(9, &names(&["ab"]))).unwrap();
        none(&dir);
        assert_eq!(there(&dir).unwrap().to, 9, "an earlier run recorded one");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
