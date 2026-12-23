//! TRIAL, never merged (#9512): the put-back with the program of a released build. `OLD_WORLDD` is that build's
//! `worldd`, `OLD_KINDS` its release's `content/kinds`.

use super::*;

fn said(mut c: Command) -> (i32, String) {
    let out = c.output().expect("runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap_or(-1), said)
}

fn asked(dir: &Path, old: &Path, scratch: &Path) -> Vec<String> {
    let t0 = Instant::now();
    let left = supervisor::deploy::left_out(old, dir, scratch, None, Duration::from_secs(300));
    let tail: Vec<String> = std::fs::read_to_string(scratch.join("worldd.err"))
        .unwrap_or_default()
        .lines()
        .rev()
        .take(6)
        .map(str::to_owned)
        .collect();
    println!(
        "asked in {:?}; the copy's last lines: {tail:#?}",
        t0.elapsed()
    );
    let left = left.expect("asked");
    for (kind, why) in &left {
        println!("  left out: {kind}: {why}");
    }
    left.into_keys().collect()
}

fn back(dir: &Path, old: &Path, scratch: &Path, kinds: Option<&Path>) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_worldd"));
    c.args(["entries", "back", "--dir"])
        .arg(dir)
        .arg("--old")
        .arg(old)
        .arg("--scratch")
        .arg(scratch)
        .args(["--old-hash", &replica::encode::to_hex(b"old")]);
    if let Some(k) = kinds {
        c.arg("--kinds").arg(k);
    }
    let t0 = Instant::now();
    let (code, out) = said(c);
    println!("entries back: exit {code} in {:?}\n{out}", t0.elapsed());
    (code, out)
}

/// The rollback's own two steps after the pin.
fn swap_in(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.join("entries.before"));
    std::fs::rename(dir.join("entries.back"), dir.join("entries.before")).unwrap();
    supervisor::deploy::swap_entries(dir, false).unwrap();
}

#[test]
fn trial_9512_the_put_back_with_a_released_program() {
    let (Some(old), Some(old_kinds)) = (
        std::env::var_os("OLD_WORLDD").map(PathBuf::from),
        std::env::var_os("OLD_KINDS").map(PathBuf::from),
    ) else {
        panic!("OLD_WORLDD and OLD_KINDS name the released build");
    };
    let new_kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let d = scratch("t9512");
    let room = d.join("r");
    let facts_text = testworld::generate(1, 0).expect("the test world").text;
    let seed_by = |program: &Path, name: &str, kinds: &Path| {
        let at = d.join(name);
        std::fs::create_dir_all(&at).unwrap();
        let facts = at.join("facts.json");
        std::fs::write(&facts, &facts_text).unwrap();
        let mut c = Command::new(program);
        c.args(["seed", "--facts"])
            .arg(&facts)
            .arg("--dir")
            .arg(at.join("w"))
            .args(["--souls", "1", "--at", "-40,30", "--entries"])
            .arg(kinds);
        let (code, out) = said(c);
        assert_eq!(code, 0, "seed {name}: {out}");
        at.join("w")
    };

    println!("== a world born on the old release, moved to this one, and back");
    let a = seed_by(&old, "a", &old_kinds);
    let own = asked(&a, &old, &room);
    println!("the old build on its own entries leaves out {own:?}");
    let mut c = Command::new(env!("CARGO_BIN_EXE_worldd"));
    c.args(["entries", "stage", "--dir"])
        .arg(&a)
        .arg("--kinds")
        .arg(&new_kinds);
    let (code, out) = said(c);
    let lines: Vec<&str> = out.lines().collect();
    println!(
        "stage: exit {code}; {} lines; last: {:?}",
        lines.len(),
        lines.last()
    );
    assert!(a.join("entries.next").is_dir(), "{out}");
    supervisor::deploy::swap_entries(&a, true).unwrap();
    // No record yet: nothing known of the kept set, no library given.
    let (code, out) = back(&a, &old, &room, None);
    assert_eq!(code, 0, "{out}");
    assert!(
        !a.join("entries.back").exists(),
        "unknown set, no library: {out}"
    );
    supervisor::deploy::note_kept(&a, b"old", b"new").unwrap();
    let moved = asked(&a, &old, &room);
    println!(
        "BEFORE the put-back, on the release's entries, the old build leaves out {} kinds: {moved:?}",
        moved.len()
    );
    let more: Vec<&String> = moved.iter().filter(|k| !own.contains(k)).collect();
    assert!(
        !more.is_empty(),
        "the release brought nothing the old build cannot read"
    );
    let (code, out) = back(&a, &old, &room, None);
    assert_eq!(code, 0, "{out}");
    assert!(a.join("entries.back").is_dir(), "a mix is staged: {out}");
    swap_in(&a);
    let after = asked(&a, &old, &room);
    println!(
        "AFTER the put-back the old build leaves out {} kinds: {after:?}",
        after.len()
    );
    for k in &more {
        let held = out.contains(&format!(": w: {k}: "));
        assert!(
            !after.contains(k) || held,
            "{k} is neither put back nor held"
        );
    }
    assert!(after.len() < moved.len());

    println!("== a world born on this release (no entries.before), back to the old build");
    let b = seed_by(Path::new(env!("CARGO_BIN_EXE_worldd")), "b", &new_kinds);
    let moved = asked(&b, &old, &room);
    println!("BEFORE: {} kinds left out: {moved:?}", moved.len());
    let (code, out) = back(&b, &old, &room, None);
    assert_eq!(code, 0, "{out}");
    assert!(
        !b.join("entries.back").exists(),
        "no earlier entry anywhere: {out}"
    );
    let (code, out) = back(&b, &old, &room, Some(&old_kinds));
    assert_eq!(code, 0, "{out}");
    if b.join("entries.back").is_dir() {
        swap_in(&b);
        let after = asked(&b, &old, &room);
        println!("AFTER: {} kinds left out: {after:?}", after.len());
        assert!(after.len() < moved.len());
    } else {
        println!("nothing staged for the world born on the release");
    }
}
