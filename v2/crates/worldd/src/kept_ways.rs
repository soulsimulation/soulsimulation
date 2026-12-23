//! The crossings a world keeps open though a whole body has no room on them, each a floor's last way (#9126,
//! `sim::links::last_way`): told once at the start of a world, for each body class its ground is cut for. None while
//! the whole-body room check is off (`sim::links::WHOLE_BODY`).

use std::path::Path;

use replica::kinds::sizes::Size;
use sim::links::last_way::{KEPT, kept_ways};
use sim::walk::town::Town;
use supervisor::deploy::write_whole;

/// The whole list, a line each, in the world's folder; no file when nothing is kept.
const FILE: &str = "crossings.kept";

/// How many the log names; the rest are in [`FILE`].
const NAMED: usize = 5;

/// The start of the world at `dir`: which crossings its town keeps, in its log and in [`FILE`].
pub(crate) fn tell(dir: &Path, town: &mut Town) {
    let mut kept = Vec::new();
    for size in Size::ALL {
        // A class the world admits no body of has no ground of its own.
        let Ok(view) = town.view_for_size(size) else {
            continue;
        };
        let ways = kept_ways(view.buildings());
        kept.extend(ways.iter().map(|w| format!("{} body: {w}", size.name())));
    }
    if let Some(line) = keep(dir, &kept) {
        eprintln!("{line}");
    }
}

/// Keeps the list in the world's folder, whole or not at all; what the log says of it, if anything is kept.
fn keep(dir: &Path, kept: &[String]) -> Option<String> {
    let done = if kept.is_empty() {
        match std::fs::remove_file(dir.join(FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        write_whole(dir, FILE, &format!("{}\n", kept.join("\n")))
    };
    let list = match done {
        Ok(()) => format!("the whole list is the world's {FILE}"),
        Err(e) => format!("{FILE} not written: {e}"),
    };
    let named = &kept[..kept.len().min(NAMED)];
    (!kept.is_empty()).then(|| {
        format!(
            "worldd: {KEPT}: {} crossings with no room for a whole body are kept, each a floor's last way ({list}): {}",
            kept.len(),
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
        let line = keep(&d, &kept).expect("told");
        assert!(line.contains(": 300 crossings"), "{line}");
        assert!(
            line.contains("crossing 4") && !line.contains("crossing 5"),
            "{line}"
        );
        assert!(line.contains(FILE) && line.len() < 400, "{line}");
        let list = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert_eq!(list.lines().collect::<Vec<_>>(), kept);
        assert_eq!(keep(&d, &[]), None);
        assert!(!d.join(FILE).exists());
        assert_eq!(keep(&d, &[]), None, "no list to take away");
    }
}
