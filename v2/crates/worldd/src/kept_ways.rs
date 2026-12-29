//! The crossings a world keeps open though a whole body has no room on them, each a floor's last way (#9126,
//! `sim::links::last_way`), and those that lead through their own thing's boxes, which nothing holds them against
//! (#9127): told at the start of a world, for each body class its ground is cut for, and again after its edits
//! ([`List::renew`], on the edit checker's thread and its own town). None while the whole-body room check is off
//! (`sim::links::WHOLE_BODY`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use replica::kinds::sizes::Size;
use sim::links::last_way::{KEPT, KeptWay, UNHELD, kept_ways, own_ways};
use sim::walk::town::Town;
use supervisor::deploy::write_whole;

/// The whole list, a line each, in the world's folder; no file when there is none.
const FILE: &str = "crossings.kept";

/// How many the log names; the rest are in [`FILE`].
const NAMED: usize = 5;

/// The list as a running world keeps it.
pub struct List {
    dir: PathBuf,
    /// Its lines, as last made.
    all: Vec<String>,
    /// Whether [`FILE`] says them: a write that failed is tried again after the next edit.
    written: bool,
}

/// The start of the world at `dir`: which crossings its town keeps or holds against too little, in its log and in
/// [`FILE`].
pub fn tell(dir: &Path, town: &mut Town) -> List {
    let (kept, through) = made(town);
    let (line, written) = keep(dir, &kept, &through);
    if let Some(line) = line {
        eprintln!("{line}");
    }
    List {
        dir: dir.to_owned(),
        all: [kept, through].concat(),
        written,
    }
}

impl List {
    /// The list made again on `town`, which holds the edits since: [`FILE`] written where it changed, and what is new
    /// on it and what is gone, for the log. None where nothing is.
    pub fn renew(&mut self, town: &mut Town) -> Option<String> {
        let (kept, through) = made(town);
        let all = [kept, through].concat();
        if self.written && all == self.all {
            return None;
        }
        let done = write(&self.dir, &all);
        self.written = done.is_ok();
        let before = std::mem::replace(&mut self.all, all);
        let set = |l: &[String]| l.iter().cloned().collect::<BTreeSet<_>>();
        let (was, is) = (set(&before), set(&self.all));
        let new: Vec<String> = is.difference(&was).cloned().collect();
        let gone = was.difference(&is).count();
        let list = file(&done);
        (!new.is_empty() || gone > 0 || done.is_err()).then(|| {
            format!(
                "worldd: after an edit {} crossings are open with no room for a whole body, {} of them new, and {gone} \
                 are gone ({list}): {}",
                self.all.len(),
                new.len(),
                new[..new.len().min(NAMED)].join("; ")
            )
        })
    }
}

/// The crossings `town` keeps as a floor's last way, and those nothing holds against their own thing, a line each.
fn made(town: &mut Town) -> (Vec<String>, Vec<String>) {
    let (mut kept, mut through) = (Vec::new(), Vec::new());
    for size in Size::ALL {
        // A class the world admits no body of has no ground of its own.
        let Ok(view) = town.view_for_size(size) else {
            continue;
        };
        let said = |w: &KeptWay| format!("{} body: {w}", size.name());
        kept.extend(kept_ways(view.buildings()).iter().map(said));
        match own_ways(view.tree, view.buildings()) {
            Ok(ways) => through.extend(ways.iter().map(said)),
            Err(e) => eprintln!("worldd: {UNHELD}: not looked for, {}: {e}", size.name()),
        }
    }
    (kept, through)
}

/// [`FILE`] in `dir` with these lines, whole or not at all; none when there are none.
fn write(dir: &Path, all: &[String]) -> std::io::Result<()> {
    if all.is_empty() {
        return match std::fs::remove_file(dir.join(FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    write_whole(dir, FILE, &format!("{}\n", all.join("\n")))
}

/// Where the whole list is, for the log.
fn file(done: &std::io::Result<()>) -> String {
    match done {
        Ok(()) => format!("the whole list is the world's {FILE}"),
        Err(e) => format!("{FILE} not written: {e}"),
    }
}

/// Keeps the list in the world's folder, whole or not at all: the last ways, then those `through` their own thing's
/// boxes; what the log says of it, if there is any, and whether it was written.
fn keep(dir: &Path, kept: &[String], through: &[String]) -> (Option<String>, bool) {
    let all = [kept, through].concat();
    let done = write(dir, &all);
    let list = file(&done);
    let named = &all[..all.len().min(NAMED)];
    let line = (!all.is_empty()).then(|| {
        format!(
            "worldd: {} crossings are open with no room for a whole body: {} {KEPT}, each a floor's last way; {} \
             {UNHELD}, each where nothing holds it against its own thing ({list}): {}",
            all.len(),
            kept.len(),
            through.len(),
            named.join("; ")
        )
    });
    (line, done.is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The log names the first few and counts them all; the list is whole; nothing kept leaves neither.
    #[test]
    fn i9126_the_log_is_short_and_the_list_whole() {
        let d = std::env::temp_dir().join(format!("souls-kept-ways-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let kept: Vec<String> = (0..300).map(|k| format!("crossing {k}")).collect();
        let (line, written) = keep(&d, &kept[..299], &kept[299..]);
        let line = line.expect("told");
        assert!(written);
        assert!(line.contains(": 300 crossings"), "{line}");
        assert!(line.contains("299 link-no-room-kept"), "{line}");
        assert!(line.contains("1 link-through-own"), "{line}");
        assert!(
            line.contains("crossing 4") && !line.contains("crossing 5"),
            "{line}"
        );
        assert!(line.contains(FILE) && line.len() < 500, "{line}");
        let list = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert_eq!(list.lines().collect::<Vec<_>>(), kept);
        assert_eq!(keep(&d, &[], &[]), (None, true));
        assert!(!d.join(FILE).exists());
        assert_eq!(keep(&d, &[], &[]), (None, true), "no list to take away");
    }
}
