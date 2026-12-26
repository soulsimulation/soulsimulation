//! How much more memory this program may take before the kernel ends it (#10130): what is left under the limit of the
//! group it runs in (a world's unit) and of each group above that one (the slice the machine's worlds share), whichever
//! is least. Work a world can do without asks first (`town_compare`).
use std::path::Path;

/// Where Linux tells a program its groups, and where the groups' numbers are (cgroup v2).
const MINE: &str = "/proc/self/cgroup";
const GROUPS: &str = "/sys/fs/cgroup";

/// The bytes left; none where no limit is set or none can be read (a laptop, a test, cgroup v1).
pub fn left() -> Option<u64> {
    left_in(&std::fs::read_to_string(MINE).ok()?, Path::new(GROUPS))
}

/// The bytes left to a program whose groups `mine` tells (`0::/a/b`), their folders under `groups`.
fn left_in(mine: &str, groups: &Path) -> Option<u64> {
    let own = mine.lines().find_map(|l| l.strip_prefix("0::/"))?;
    (Path::new(own.trim_end()).ancestors())
        .filter_map(|g| left_to(&groups.join(g)))
        .min()
}

/// What the group in the folder `g` has left under its own limit, if it has one. Files the kernel only keeps at hand
/// count as free: it gives them up before it ends a program.
fn left_to(g: &Path) -> Option<u64> {
    let read = |name: &str| std::fs::read_to_string(g.join(name)).ok();
    let number = |name: &str| read(name)?.trim().parse::<u64>().ok();
    let (limit, taken) = (number("memory.max")?, number("memory.current")?);
    let at_hand: u64 = (read("memory.stat").unwrap_or_default().lines())
        .filter_map(|l| l.split_once(' '))
        .filter(|(k, _)| matches!(*k, "active_file" | "inactive_file"))
        .filter_map(|(_, n)| n.trim().parse::<u64>().ok())
        .sum();
    Some(limit.saturating_sub(taken.saturating_sub(at_hand)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_is_the_least_under_any_limit_above() {
        let root = std::env::temp_dir().join(format!("memory-room-{}", std::process::id()));
        let group = |name: &str, max: &str, current: u64, at_hand: u64| {
            let g = root.join(name);
            std::fs::create_dir_all(&g).unwrap();
            std::fs::write(g.join("memory.max"), format!("{max}\n")).unwrap();
            std::fs::write(g.join("memory.current"), format!("{current}\n")).unwrap();
            let stat = format!("anon 5\nfile 9999\ninactive_file {at_hand}\nactive_file 10\n");
            std::fs::write(g.join("memory.stat"), stat).unwrap();
        };
        let left = |mine: &str| left_in(mine, &root);
        group("all.slice", "max", 900, 0);
        group("all.slice/one", "1000", 700, 90);
        assert_eq!(
            left("0::/all.slice/one\n"),
            Some(400),
            "files at hand are free"
        );
        group("all.slice", "1500", 1300, 0);
        assert_eq!(left("0::/all.slice/one\n"), Some(210), "the slice has less");
        group("all.slice/one", "1000", 1200, 0);
        assert_eq!(left("0::/all.slice/one\n"), Some(0), "over it");
        assert_eq!(left("0::/all.slice\n"), Some(210));
        // No limit anywhere, a group whose folder is not there, and cgroup v1.
        group("free", "max", 900, 0);
        assert_eq!(left("0::/free\n"), None);
        assert_eq!(left("0::/none/such\n"), None);
        assert_eq!(left("4:memory:/all.slice/one\n"), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
