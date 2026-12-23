//! The crossings a world keeps open though a whole body has no room on them, each a floor's last way (#9126,
//! `sim::links::last_way`), and those that lead through their own thing's boxes, which nothing holds them against
//! (#9127): told once at the start of a world, for each body class its ground is cut for. None while the whole-body
//! room check is off (`sim::links::WHOLE_BODY`).

use std::path::Path;

use replica::kinds::sizes::Size;
use sim::links::last_way::{KEPT, KeptWay, UNHELD, kept_ways, own_ways};
use sim::walk::town::Town;
use supervisor::deploy::write_whole;

/// The whole list, a line each, in the world's folder; no file when there is none.
const FILE: &str = "crossings.kept";

/// How many the log names; the rest are in [`FILE`].
const NAMED: usize = 5;

/// The start of the world at `dir`: which crossings its town keeps or holds against too little, in its log and in
/// [`FILE`].
pub(crate) fn tell(dir: &Path, town: &mut Town) {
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
    if let Some(line) = keep(dir, &kept, &through) {
        eprintln!("{line}");
    }
}

/// Keeps the list in the world's folder, whole or not at all: the last ways, then those `through` their own thing's
/// boxes; what the log says of it, if there is any.
fn keep(dir: &Path, kept: &[String], through: &[String]) -> Option<String> {
    let all = [kept, through].concat();
    let done = if all.is_empty() {
        match std::fs::remove_file(dir.join(FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        write_whole(dir, FILE, &format!("{}\n", all.join("\n")))
    };
    let list = match done {
        Ok(()) => format!("the whole list is the world's {FILE}"),
        Err(e) => format!("{FILE} not written: {e}"),
    };
    let named = &all[..all.len().min(NAMED)];
    (!all.is_empty()).then(|| {
        format!(
            "worldd: {} crossings are open with no room for a whole body: {} {KEPT}, each a floor's last way; {} \
             {UNHELD}, each of a thing with no floor, held against nothing of its own ({list}): {}",
            all.len(),
            kept.len(),
            through.len(),
            named.join("; ")
        )
    })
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
        let line = keep(&d, &kept[..299], &kept[299..]).expect("told");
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
        assert_eq!(keep(&d, &[], &[]), None);
        assert!(!d.join(FILE).exists());
        assert_eq!(keep(&d, &[], &[]), None, "no list to take away");
    }
}
