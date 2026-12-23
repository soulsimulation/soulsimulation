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

#[allow(unused_variables, clippy::all)]
fn frames_in(
    w: &Seeded,
    im: &import_eden::Import,
    slots: &BTreeMap<String, u64>,
    mut hands: &mut Vec<Hand>,
) {
    let (bay, fa, fb) = (
        im.nodes["site-bay"],
        im.nodes["yard-frame-1"],
        im.nodes["yard-frame-2"],
    );
    let g = w.ground;
    let both = |hands: &mut [Hand], (a, b): (usize, usize), pa: Vec3, pb: Vec3, what: &str| {
        let legs = frame_legs(crew_now(w, hands[a].soul, hands[b].soul), (pa, pb));
        let led = legs.len() > 1;
        for (pa, pb) in legs {
            if led {
                hands[a].send("eden:walk", g, heading_walk(pa, pb));
                let x = socket_end(&mut hands[a].s);
                assert_eq!(x.kind, 1, "{what}: {x:?}");
                settled(w, hands[b].soul, pb, what);
                hands[b].walk_to(g, pb);
                let y = socket_end(&mut hands[b].s);
                assert_eq!(y.kind, 1, "{what}: {y:?}");
                continue;
            }
            // The first walk births a body. Finish it before the next Soul acts so body ids and
            // approach paths do not depend on which connection the server happens to read first.
            hands[a].walk_to(g, pa);
            let x = socket_end(&mut hands[a].s);
            hands[b].walk_to(g, pb);
            let y = socket_end(&mut hands[b].s);
            assert_eq!((x.kind, y.kind), (1, 1), "{what}: {x:?} {y:?}");
        }
    };
    let crew = |hands: &mut [Hand], (a, b): (usize, usize)| {
        let body = body_of(w, w.souls[b]);
        let got = hands[a].act(
            "activity:offer",
            g,
            BTreeMap::from([
                (1, pinned_activity(w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(vec![body.to_value()])),
            ]),
        );
        assert_eq!(got.kind, 1, "offered: {got:?}");
        let made = created_by(w, &got.entries, "mars:carry_activity@");
        let got = hands[b].act("activity:accept", made, BTreeMap::new());
        assert_eq!(got.kind, 1, "accepted: {got:?}");
        made
    };
    let part = |p: Id| BTreeMap::from([(1, p.to_value())]);
    let into = |slot: &str| BTreeMap::from([(1, bay.to_value()), (2, Value::Uint(slots[slot]))]);
    let slot_at = |slot: &str| {
        let k = slots[slot];
        let (copy, _) = served_copy(w);
        let t = copy.tree();
        sim::ground::scene::slot_points(t, t.handle(bay).unwrap(), t.handle(g).unwrap())
            .unwrap()
            .into_iter()
            .find(|(n, _)| *n == k)
            .unwrap()
            .1
    };
    let ends = |at: Vec3| frame_ends(v3(at.x, 0, at.z));
    // Two answers sent together: each its own crew's, both admitted.
    let together = |hands: &mut [Hand],
                    x: (usize, &str, Id, BTreeMap<u64, Value>),
                    y: (usize, &str, Id, BTreeMap<u64, Value>),
                    what: &str| {
        hands[x.0].send(x.1, x.2, x.3);
        hands[y.0].send(y.1, y.2, y.3);
        let (a, b) = (socket_end(&mut hands[x.0].s), socket_end(&mut hands[y.0].s));
        println!("{what}: {a:?} {b:?}");
        assert_eq!((a.kind, b.kind), (1, 1), "{what}: {a:?} {b:?}");
    };

    // Crews A (Souls 1, 2) and B (Souls 3, 4) each take a frame off the stand and carry it to its slot.
    let (p, q) = ends(where_is(w, fa).2);
    both(&mut hands[..], (0, 1), p, q, "crew A to frame A");
    let crew_a = crew(&mut hands[..], (0, 1));
    assert_eq!(
        hands[0].act("part:take", crew_a, part(fa)).kind,
        1,
        "frame A taken"
    );
    let (p, q) = ends(where_is(w, fb).2);
    both(&mut hands[..], (2, 3), p, q, "crew B to frame B");
    let crew_b = crew(&mut hands[..], (2, 3));
    assert_eq!(
        hands[2].act("part:take", crew_b, part(fb)).kind,
        1,
        "frame B taken"
    );
    let (ua, ub) = (slot_at("upright_a"), slot_at("upright_b"));
    let (p, q) = ends(ua);
    both(&mut hands[..], (0, 1), p, q, "frame A to upright_a");
    let (p, q) = ends(ub);
    both(&mut hands[..], (2, 3), p, q, "frame B to upright_b");

    // Two frames put in together: the beams wait on nothing, whichever seating committed last.
    together(
        &mut hands[..],
        (0, "part:put", crew_a, into("upright_a")),
        (2, "part:put", crew_b, into("upright_b")),
        "both frames put in",
    );
    assert_eq!(
        (where_is(w, fa).0, where_is(w, fb).0),
        (Some(bay), Some(bay))
    );
    assert_eq!(
        waits_of(w, bay),
        Some(rack_waits(&slots, &["upright_a", "upright_b"])),
        "waits with both frames in"
    );
    // The put's receipt precedes the holders' steps round their frame ends. The beam needs those
    // paths clear; wait for the world's final stances before bringing its crew through them.
    at_stances(w, crew_a, fa, "frame A held");
    at_stances(w, crew_b, fb, "frame B held");
}

#[allow(unused_variables, clippy::all)]
fn beam_in(
    w: &Seeded,
    im: &import_eden::Import,
    slots: &BTreeMap<String, u64>,
    mut hands: &mut Vec<Hand>,
) {
    let (bay, fa, fb) = (
        im.nodes["site-bay"],
        im.nodes["yard-frame-1"],
        im.nodes["yard-frame-2"],
    );
    let g = w.ground;
    let both = |hands: &mut [Hand], (a, b): (usize, usize), pa: Vec3, pb: Vec3, what: &str| {
        let legs = frame_legs(crew_now(w, hands[a].soul, hands[b].soul), (pa, pb));
        let led = legs.len() > 1;
        for (pa, pb) in legs {
            if led {
                hands[a].send("eden:walk", g, heading_walk(pa, pb));
                let x = socket_end(&mut hands[a].s);
                assert_eq!(x.kind, 1, "{what}: {x:?}");
                settled(w, hands[b].soul, pb, what);
                hands[b].walk_to(g, pb);
                let y = socket_end(&mut hands[b].s);
                assert_eq!(y.kind, 1, "{what}: {y:?}");
                continue;
            }
            // The first walk births a body. Finish it before the next Soul acts so body ids and
            // approach paths do not depend on which connection the server happens to read first.
            hands[a].walk_to(g, pa);
            let x = socket_end(&mut hands[a].s);
            hands[b].walk_to(g, pb);
            let y = socket_end(&mut hands[b].s);
            assert_eq!((x.kind, y.kind), (1, 1), "{what}: {x:?} {y:?}");
        }
    };
    let crew = |hands: &mut [Hand], (a, b): (usize, usize)| {
        let body = body_of(w, w.souls[b]);
        let got = hands[a].act(
            "activity:offer",
            g,
            BTreeMap::from([
                (1, pinned_activity(w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(vec![body.to_value()])),
            ]),
        );
        assert_eq!(got.kind, 1, "offered: {got:?}");
        let made = created_by(w, &got.entries, "mars:carry_activity@");
        let got = hands[b].act("activity:accept", made, BTreeMap::new());
        assert_eq!(got.kind, 1, "accepted: {got:?}");
        made
    };
    let part = |p: Id| BTreeMap::from([(1, p.to_value())]);
    let into = |slot: &str| BTreeMap::from([(1, bay.to_value()), (2, Value::Uint(slots[slot]))]);
    let slot_at = |slot: &str| {
        let k = slots[slot];
        let (copy, _) = served_copy(w);
        let t = copy.tree();
        sim::ground::scene::slot_points(t, t.handle(bay).unwrap(), t.handle(g).unwrap())
            .unwrap()
            .into_iter()
            .find(|(n, _)| *n == k)
            .unwrap()
            .1
    };
    let ends = |at: Vec3| frame_ends(v3(at.x, 0, at.z));
    // Two answers sent together: each its own crew's, both admitted.
    let together = |hands: &mut [Hand],
                    x: (usize, &str, Id, BTreeMap<u64, Value>),
                    y: (usize, &str, Id, BTreeMap<u64, Value>),
                    what: &str| {
        hands[x.0].send(x.1, x.2, x.3);
        hands[y.0].send(y.1, y.2, y.3);
        let (a, b) = (socket_end(&mut hands[x.0].s), socket_end(&mut hands[y.0].s));
        println!("{what}: {a:?} {b:?}");
        assert_eq!((a.kind, b.kind), (1, 1), "{what}: {a:?} {b:?}");
    };

    // Crew C (Souls 5, 6) puts beam 1 in beam_low_l, joined to both frames.
    let b1 = im.nodes["yard-beam-1"];
    let (p, q) = beam_ends(where_is(w, b1).2);
    both(&mut hands[..], (4, 5), p, q, "crew C to beam 1");
    let crew_c = crew(&mut hands[..], (4, 5));
    assert_eq!(
        hands[4].act("part:take", crew_c, part(b1)).kind,
        1,
        "beam 1 taken"
    );
    let (p, q) = beam_ends(slot_at("beam_low_l"));
    both(&mut hands[..], (4, 5), p, q, "beam 1 to the bay");
    let got = hands[4].act("part:put", crew_c, into("beam_low_l"));
    assert_eq!(got.kind, 1, "beam 1 in: {got:?}");
}

fn set(program: &Path) {
    *PROGRAM.lock().unwrap() = Some(program.to_owned());
}

/// Serves with `program`, printing what its start says of entries, activities and joints.
fn started(w: &Seeded, socket: &Path, program: &Path) -> Served {
    set(program);
    let _ = std::fs::remove_file(socket);
    let s = serve_with(w, socket, None);
    loop {
        let l = s
            .lines
            .recv_timeout(Duration::from_secs(180))
            .expect("listening");
        if [
            "left out",
            "not restored",
            "refus",
            "dropped",
            "kept",
            "error",
        ]
        .iter()
        .any(|k| l.contains(k))
        {
            println!("  start: {}", l.chars().take(400).collect::<String>());
        }
        if l.starts_with("listening ") {
            return s;
        }
    }
}

fn at(w: &Seeded, im: &import_eden::Import, what: &str) -> Vec<String> {
    let all: Vec<String> = ["yard-frame-1", "yard-frame-2", "yard-beam-1"]
        .iter()
        .map(|n| {
            let id = im.nodes[*n];
            format!(
                "{n}: {:?}, joints {}, crews {:?}",
                where_is(w, id),
                joints_at(w, id),
                crews_on(w, id)
            )
        })
        .collect();
    let bay = im.nodes["site-bay"];
    println!(
        "{what}: {all:#?}\n  the bay's waits: {:?}",
        waits_of(w, bay)
    );
    all
}

fn hands_of(w: &Seeded, socket: &Path, from: u64) -> Vec<Hand> {
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(socket, w, *s)).collect();
    hands.iter_mut().for_each(|h| h.sequence = from);
    hands
}

/// A world of the old release moved to this one and back. `seated`: the two frames are put in the bay under this
/// release, before the rollback; else after it, by the old build. Then, on the old build, two Souls put the beam in.
fn there_and_back(tag: &str, seated: bool) {
    let old = PathBuf::from(std::env::var_os("OLD_WORLDD").expect("OLD_WORLDD"));
    let new = PathBuf::from(env!("CARGO_BIN_EXE_worldd"));
    let old_kinds = PathBuf::from(std::env::var_os("OLD_KINDS").expect("OLD_KINDS"));
    let d = scratch(tag);
    let room = d.join("r");
    *YARD_KINDS.lock().unwrap() = Some(old_kinds);
    let (facts, slots) = yard_world(&d);
    *YARD_KINDS.lock().unwrap() = None;
    let n = d.join("n");
    std::fs::create_dir_all(&n).unwrap();
    let (_, new_slots) = yard_world(&n);
    println!(
        "== {tag}; the bay's slots the same in both releases: {}",
        slots == new_slots
    );
    let im = import_eden::load(&facts).unwrap();
    set(&old);
    let w = seed_entries(&d, &facts, 6, (36, -20), Some(&d.join("entries")));
    println!(
        "the old build on its own entries leaves out {:?}",
        asked(&w.dir, &old, &room)
    );

    let mut c = Command::new(&new);
    c.args(["entries", "stage", "--dir"])
        .arg(&w.dir)
        .arg("--kinds")
        .arg(n.join("entries"));
    let (code, out) = said(c);
    println!("stage: exit {code}: {:?}", out.lines().last());
    assert!(w.dir.join("entries.next").is_dir(), "{out}");
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    supervisor::deploy::note_kept(&w.dir, b"old", b"new").unwrap();

    let socket = d.join("s");
    let s = started(&w, &socket, &new);
    if seated {
        let mut hands = hands_of(&w, &socket, 0);
        frames_in(&w, &im, &slots, &mut hands);
        for h in hands.iter_mut().take(4) {
            h.send_to(answers::LEAVE, None, BTreeMap::new());
            assert_eq!(socket_end(&mut h.s).kind, 1, "leaves");
        }
    } else {
        std::thread::sleep(Duration::from_secs(5));
    }
    drop(s);
    let before = at(&w, &im, "UNDER THE NEWER ENTRIES");

    let moved = asked(&w.dir, &old, &room);
    println!("before the put-back the old build leaves out {moved:?}");
    assert!(!moved.is_empty());
    let (code, out) = back(&w.dir, &old, &room, None);
    assert_eq!(code, 0, "{out}");
    assert!(
        w.dir.join("entries.back").is_dir(),
        "a mix is staged: {out}"
    );
    swap_in(&w.dir);
    println!(
        "after the put-back it leaves out {:?}",
        asked(&w.dir, &old, &room)
    );

    let s = started(&w, &socket, &old);
    std::thread::sleep(Duration::from_secs(5));
    let after = at(&w, &im, "ON THE OLD BUILD, AFTER THE ROLLBACK");
    println!("PARTS THE SAME: {}", before == after);
    let mut hands = hands_of(&w, &socket, 1000);
    if !seated {
        frames_in(&w, &im, &slots, &mut hands);
        at(&w, &im, "BOTH FRAMES PUT IN ON THE OLD BUILD");
    }
    beam_in(&w, &im, &slots, &mut hands);
    at(&w, &im, "THE BEAM PUT IN BY TWO SOULS ON THE OLD BUILD");
    let bay = im.nodes["site-bay"];
    assert_eq!(where_is(&w, im.nodes["yard-beam-1"]).0, Some(bay));
    assert!(
        joints_at(&w, im.nodes["yard-beam-1"]) >= 2,
        "joined to both frames"
    );
    drop(s);
    let s = started(&w, &socket, &old);
    at(&w, &im, "AFTER ONE MORE RESTART OF THE OLD BUILD");
    drop(s);
    assert_eq!(before, after, "the parts, their places and links");
}

#[test]
fn trial_9512_two_souls_build_after_the_rollback() {
    there_and_back("t9512a", false);
}

#[test]
fn trial_9512_a_part_seated_under_the_newer_entries_then_the_rollback() {
    there_and_back("t9512b", true);
}
