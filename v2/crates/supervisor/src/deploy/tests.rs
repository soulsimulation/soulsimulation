use super::*;

fn s(reads: &[&str], writes: &[&str]) -> Schemas {
    Schemas {
        reads: reads.iter().map(|x| x.to_string()).collect(),
        writes: writes.iter().map(|x| x.to_string()).collect(),
        ..Schemas::default()
    }
}

/// Writes the log in `state` on to `n` records and compacts it to begin at record `cut`, as a compactor does.
fn compacted_log(state: &Path, cut: u64, n: u64) {
    use sim::log::compact::{Cut, prepare};
    std::fs::create_dir_all(state).unwrap();
    let path = log_path(state);
    let (mut log, found) = Log::open(FileStore::open(&path).unwrap(), 1).unwrap();
    let empty = encode(&Value::Map(BTreeMap::new())).unwrap();
    for _ in found.first + found.records.len() as u64..cut {
        log.append(empty.clone()).unwrap();
    }
    log.wait_durable(cut).unwrap();
    let at = log.durable_at();
    let durable = log.durable_mark();
    durable.compact(prepare(&path, Cut { at, note: 0 }, at).unwrap().unwrap());
    for _ in cut..n {
        log.append(empty.clone()).unwrap();
    }
    log.wait_durable(n).unwrap();
    // The writer finishes the copy just after the sync that `wait_durable` saw.
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        match durable.compacted() {
            Some(done) => return assert_eq!(done.expect("compacted").at, at),
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    panic!("the log was not compacted");
}

/// #9726: the records of a world whose log was compacted count on from its cut (they counted 0), and a log that
/// cannot be read has no count.
#[test]
fn a_compacted_logs_records_are_counted_from_the_worlds_first() {
    let dir = std::env::temp_dir().join(format!("counted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    compacted_log(&dir, 12, 20);
    assert_eq!(records(&dir), Ok(20));
    let (mut log, _) = Log::open(FileStore::open(&log_path(&dir)).unwrap(), 1).unwrap();
    log.append(vec![1]).unwrap();
    log.wait_durable(21).unwrap();
    drop(log.close());
    assert_eq!(records(&dir), Ok(21), "one record more is seen");
    std::fs::remove_file(log_path(&dir)).unwrap();
    assert!(records(&dir).unwrap_err().starts_with("log-io"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A large ground's import is several records (`worldd`'s `seed_parts`), as many as the world's header says: a copy
/// holds them all, however far back its window begins, or the copied world would start with a part of its ground.
#[test]
fn a_copy_holds_every_record_of_the_import() {
    let dir = std::env::temp_dir().join(format!("import-parts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (state, scratch) = (dir.join("state"), dir.join("copy"));
    std::fs::create_dir_all(&state).unwrap();
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    for k in 0..13 {
        log.append(vec![k]).unwrap();
    }
    log.wait_durable(13).unwrap();
    drop(log.close());
    let mut copied = |window: usize| {
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        let c = copy_log(&state, &scratch, window).expect("copied");
        assert_eq!(c.from, 0, "the last {window}");
        c.to
    };
    let ends = |copied: &mut dyn FnMut(usize) -> u64| [100, 11, 10, 9, 0].map(copied);
    // A world from before a header said: its import was one record.
    assert_eq!(ends(&mut copied), [1, 2, 3, 4, 13]);
    let h = fixture_header();
    std::fs::write(state.join("header"), h.stored()).unwrap();
    assert_eq!(ends(&mut copied), [1, 2, 3, 4, 13]);
    std::fs::write(state.join("header"), h.beginning(3).unwrap().stored()).unwrap();
    assert_eq!(ends(&mut copied), [3, 3, 3, 4, 13]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn fixture_header() -> replica::effects::Header {
    use replica::effects::{FIXTURE_HEADER, Header, fixture_bytes};
    Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
}

/// #9726: a copy of a compacted log reaches the oldest checkpoint its log still reaches from the cut, not one from
/// before it: with a window that begins before the later one the copy held only the older, and a good world was
/// refused (`log-compacted-past-checkpoint`). A checkpoint removed since they were listed is passed over.
#[test]
fn i9726_a_copy_reaches_a_checkpoint_after_its_logs_cut() {
    let dir = std::env::temp_dir().join(format!("cut-ckpt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (state, scratch) = (dir.join("state"), dir.join("copy"));
    compacted_log(&state, 12, 30);
    let named = |n: u64| format!("checkpoints/ckpt-{n:020}");
    std::fs::create_dir_all(state.join("checkpoints")).unwrap();
    for n in [5, 16] {
        std::fs::write(state.join(named(n)), n.to_string()).unwrap();
    }
    // One listed and gone: a name that leads nowhere.
    std::os::unix::fs::symlink(dir.join("gone"), state.join(named(20))).unwrap();
    for (window, to) in [(20, 16), (14, 16), (13, 17), (0, 30)] {
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        let c = copy_log(&state, &scratch, window).expect("copied");
        assert_eq!((c.from, c.to), (12, to), "the last {window}");
        assert!(scratch.join(named(16)).exists(), "the last {window}");
        assert_eq!(records(&scratch), Ok(to), "the last {window}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9726: after a fault the new build is taken to have written nothing only where the log holds exactly what it held
/// before the pin. A log it had compacted in the watch counted 0 records, so the world went back to a build that
/// does not read what was written, unasked. The check compares what the two builds say they read and write, never
/// the log, so it is made for a log that cannot be read too.
#[test]
fn i9726_a_fault_after_the_new_build_compacted_the_log_asks_whether_the_old_one_reads_it() {
    use directoryd::directory::store::Memory;
    use std::os::unix::fs::PermissionsExt;
    /// The unit: its first start is the new build's, which does `wrote` to the log and ends; the next is the old
    /// build's, which serves and answers the probe.
    struct Stand {
        wrote: fn(&Path),
        state: PathBuf,
        socket: PathBuf,
        starts: usize,
    }
    impl Unit for Stand {
        fn restart(&mut self) -> Result<(), String> {
            self.starts += 1;
            if self.starts == 1 {
                (self.wrote)(&self.state);
                return Ok(());
            }
            let listener = std::os::unix::net::UnixListener::bind(&self.socket)
                .map_err(|e| format!("stand-in: {e}"))?;
            std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(10)) {
                    let Value::Map(m) = decode(&frame).unwrap().value else {
                        panic!("a map")
                    };
                    let answer = Value::Map(BTreeMap::from([
                        (1, Value::Uint(1)),
                        (wire::ASK, m[&wire::ASK].clone()),
                        (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                    ]));
                    if !send(&mut s, &encode(&answer).unwrap()) {
                        return;
                    }
                }
            });
            Ok(())
        }
        fn exited(&mut self) -> Option<String> {
            Some("canary.exited: stand-in".into())
        }
    }
    let root = std::env::temp_dir().join(format!("rf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let world = World {
        lineage: [7; 16],
        zone: Id::new(Scope([8; 16]), 1).unwrap(),
    };
    let state = state_path(&root, &world);
    let socket = served_socket(&root, &world);
    // A Unix socket's path is at most 104 bytes on macOS, whose temporary folder is a long one: the old build's
    // start fails there, once the world is pinned back.
    let fits = socket.as_os_str().len() < 104;
    // The new build is the catch-up test's fake world; it writes two schemas, and one of the old builds reads both.
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    let serves = format!(
        "export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\nexec {quoted} --exact {NAME} --nocapture"
    );
    let build = |name: &str, schemas: &str, body: &str| {
        let hash = crate::build_hash(name.as_bytes());
        let path = build_path(&root, &hash);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let schemas = format!("[ \"$1\" != schemas ] || {{ printf '{schemas}'; exit 0; }}");
        std::fs::write(&path, format!("#!/bin/sh\n{schemas}\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        hash
    };
    let reads_both = build("reads both", r"reads s\nreads t\nwrites s\n", "");
    let reads_one = build("reads one", r"reads s\nwrites s\n", "");
    let new = build("new", r"reads s\nreads t\nwrites s\nwrites t\n", &serves);
    // What the log is at the deploy, and what the new build does to it before it ends.
    let whole: fn(&Path) = |state| {
        let (mut log, _) = Log::open(FileStore::open(&log_path(state)).unwrap(), 1).unwrap();
        for _ in 0..3 {
            log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
                .unwrap();
        }
        log.wait_durable(3).unwrap();
        drop(log.close());
    };
    let compacted: fn(&Path) = |state| compacted_log(state, 5, 8);
    let more: fn(&Path) = |state| compacted_log(state, 9, 12);
    let nothing: fn(&Path) = |_| {};
    let damaged: fn(&Path) = |state| {
        let mut bytes = std::fs::read(log_path(state)).unwrap();
        bytes[sim::log::HEADER_LEN + sim::log::HEAD_LEN] ^= 1;
        std::fs::write(log_path(state), bytes).unwrap();
    };
    let fewer: fn(&Path) = |state| {
        std::fs::remove_file(log_path(state)).unwrap();
        drop(Log::open(FileStore::open(&log_path(state)).unwrap(), 1).unwrap());
    };
    let deployed = |held: fn(&Path), wrote: fn(&Path), old: &[u8], new: &[u8]| {
        let _ = std::fs::remove_dir_all(&state);
        std::fs::create_dir_all(&state).unwrap();
        held(&state);
        let store = Memory::default();
        set_pin(&store, &world, old).unwrap();
        let d = Deploy {
            store: &store,
            root: &root,
            world,
            canary: Canary {
                window: Duration::from_secs(1),
                start_within: Duration::from_secs(5),
                answer_within: Duration::from_millis(200),
                every: Duration::from_millis(100),
            },
            window: 2,
            leave_asleep: false,
        };
        let mut unit = Stand {
            wrote,
            state: state.clone(),
            socket: socket.clone(),
            starts: 0,
        };
        let (ended, tl, _) = d.run(new, &mut unit, &mut Probe::Ask(0));
        let pinned = pin(&store, &root, &world).unwrap().0;
        (ended, tl, pinned, unit.starts)
    };
    for (held, wrote, old, back, said) in [
        (whole, compacted, &reads_one, false, "gained 5 records"),
        (whole, compacted, &reads_both, true, "gained 5 records"),
        (compacted, more, &reads_one, false, "gained 4 records"),
        (compacted, more, &reads_both, true, "gained 4 records"),
        (compacted, nothing, &reads_one, true, "gained 0 records"),
        (whole, damaged, &reads_one, false, "cannot be counted"),
        (whole, damaged, &reads_both, true, "cannot be counted"),
        (whole, fewer, &reads_one, false, "holds 0 records, 3 before"),
    ] {
        let (ended, tl, pinned, starts) = deployed(held, wrote, old, &new);
        if back {
            assert_eq!((&pinned, starts), (old, 2), "{ended:?} {tl:?}");
            let rolled_back = matches!(ended, Ended::RolledBack { .. });
            assert!(rolled_back || !fits, "{ended:?} {tl:?}");
        } else {
            assert_eq!((&pinned, starts), (&new, 1), "{ended:?} {tl:?}");
            assert!(
                matches!(&ended, Ended::Refused { why } if why.starts_with("rollback.schema-unread")),
                "{ended:?} {tl:?}"
            );
        }
        assert!(tl.0.iter().any(|(_, s)| s.contains(said)), "{said}: {tl:?}");
    }
    // The same fault with a release's entries in (#10234): the deploy's own way back asks the new build for the set
    // the old one needs, and the one it had ready goes in, though the asking failed.
    let asked = "if [ \"$1\" = entries ]; then rm -rf \"$4/entries.next\"; cp -R \"$4/entries.before\" \"$4/entries.back\"; exit 1; fi";
    let brings = build(
        "brings entries",
        r"reads s\nreads t\nwrites s\nwrites t\n",
        &format!("{asked}\n{serves}"),
    );
    let with: fn(&Path) = |state| {
        compacted_log(state, 5, 8);
        for (set, text) in [("entries", "a"), (ENTRIES_NEXT, "a newer")] {
            std::fs::create_dir_all(state.join(set)).unwrap();
            std::fs::write(state.join(set).join("a.json"), text).unwrap();
        }
    };
    let (ended, tl, pinned, starts) = deployed(with, more, &reads_both, &brings);
    assert_eq!((&pinned, starts), (&reads_both, 2), "{ended:?} {tl:?}");
    let said = "the check ended 1: the set it had ready by then goes in";
    assert!(tl.0.iter().any(|(_, s)| s.contains(said)), "{tl:?}");
    let read = |set: &str| std::fs::read_to_string(state.join(set).join("a.json")).ok();
    assert_eq!(read("entries").as_deref(), Some("a"), "{tl:?}");
    assert_eq!(read(ENTRIES_NEXT).as_deref(), Some("a newer"), "{tl:?}");
    // The new build ended with nothing written, and the world's own entries cannot be put back: in a world made from
    // a template the old build would not start on the release's, so it is not pinned.
    let made: fn(&Path) = |state| {
        compacted_log(state, 5, 8);
        for (set, text) in [
            ("entries", "a"),
            ("entries.made", "a"),
            (ENTRIES_NEXT, "a newer"),
        ] {
            std::fs::create_dir_all(state.join(set)).unwrap();
            std::fs::write(state.join(set).join("a.json"), text).unwrap();
        }
    };
    let unsettled: fn(&Path) =
        |state| std::fs::write(state.join(ENTRIES_SWAPPING), "of nothing").unwrap();
    let (ended, tl, pinned, starts) = deployed(made, unsettled, &reads_both, &brings);
    assert_eq!((&pinned, starts), (&brings, 1), "{ended:?} {tl:?}");
    assert!(
        matches!(&ended, Ended::Refused { why } if why.starts_with("entries.made-not-ready: ")),
        "{ended:?} {tl:?}"
    );
    assert_eq!(read("entries").as_deref(), Some("a newer"), "{tl:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// #9486: a switch back to a build that does not read the public stream format the new one writes is said, and
/// the check itself still passes.
#[test]
fn a_rollback_that_leaves_the_public_view_down_says_so_and_is_not_refused() {
    let build = |reads: &[u64], writes: &[u64]| Schemas {
        reads: BTreeSet::from(["h".to_owned()]),
        writes: BTreeSet::from(["h".to_owned()]),
        stream_reads: reads.iter().copied().collect(),
        stream_writes: writes.iter().copied().collect(),
        ..Schemas::default()
    };
    let (old, new) = (build(&[1, 2, 3], &[3]), build(&[1, 2, 3, 4], &[4]));
    assert_eq!(rollback_check(&old, &new, true), Ok(()));
    let say = public_view_after_rollback(&old, &new).expect("said");
    assert!(
        say.contains("down")
            && say.contains("[4]")
            && say.contains("until that world runs a build that reads it"),
        "{say}"
    );
    assert_eq!(public_view_after_rollback(&new, &old), None);
    assert_eq!(public_view_after_rollback(&old, &old), None);
    // A build from before it named them: said as unknown, and nothing when neither names any.
    let silent = build(&[], &[]);
    let say = public_view_after_rollback(&silent, &new).expect("said");
    assert!(say.contains("does not say"), "{say}");
    assert_eq!(public_view_after_rollback(&silent, &silent), None);
}

#[test]
fn a4_a_rollback_to_a_build_that_cannot_read_the_new_schema_is_refused_by_name() {
    let (old, new) = (s(&["a"], &["a"]), s(&["a", "b"], &["b"]));
    let e = rollback_check(&old, &new, true).unwrap_err();
    assert!(e.starts_with("rollback.schema-unread"), "{e}");
    // Nothing written by the new build: nothing the old one must read.
    assert_eq!(rollback_check(&old, &new, false), Ok(()));
    assert_eq!(rollback_check(&new, &old, true), Ok(()));
}

/// #9726: a world goes back only to a build that reads the formats the new one keeps it in: its checkpoint's, its
/// seed's, its log's and its cut's. A build that names none reads the first of each.
#[test]
fn a_rollback_to_a_build_that_cannot_read_what_the_new_one_keeps_is_refused_by_name() {
    let says = |kept: &str| schemas_said(&format!("reads s\nwrites s\n{kept}"));
    let line = |k: &str| format!("kept-reads {k}\nkept-writes {k}\n");
    let every = FIRST_KEPT.map(line).concat();
    let (silent, first) = (says(""), says(&every));
    assert_eq!(silent, first);
    let second = says(&(every + &line("checkpoint 2")));
    let e = rollback_check(&first, &second, true).unwrap_err();
    assert!(e.starts_with("rollback.kept-unread"), "{e}");
    assert!(e.contains("[\"checkpoint 2\"]"), "{e}");
    assert_eq!(rollback_check(&first, &second, false), Ok(()));
    assert_eq!(rollback_check(&second, &first, true), Ok(()));
}

/// #10197: a build that may keep a world in blocks is left for one from before them where this world was made before
/// them, as its own header says, whatever it wrote since. One made since is refused by name, and so is one whose
/// folder does not say.
#[test]
fn a_world_from_before_blocks_goes_back_and_one_made_since_is_refused_by_name() {
    let says = |kept: &str| schemas_said(&format!("reads s\nwrites s\n{kept}"));
    let line = |k: &str| format!("kept-reads {k}\nkept-writes {k}\n");
    let old = says(&FIRST_KEPT.map(line).concat());
    let new = says(
        "kept-writes carry 1\nkept-writes checkpoint 2\nkept-writes cut 1\nkept-writes log 1\nkept-writes turned 1\n\
         stream-writes 3 4\n",
    );
    let root = std::env::temp_dir().join(format!("in-blocks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let h = fixture_header();
    for (name, header) in [
        ("before", h.stored()),
        ("since", h.beginning(1).unwrap().stored()),
        ("unread", b"not a header"),
    ] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("header"), header).unwrap();
    }
    let back = |name: &str| {
        let state = root.join(name);
        rollback_check(&old, &as_kept(new.clone(), &old, &state), true)
    };
    assert_eq!(back("before"), Ok(()));
    // Nor does it give viewers a large ground in files of its own, a format the old build does not read.
    let streams = |name: &str| as_kept(new.clone(), &old, &root.join(name)).stream_writes;
    assert_eq!(streams("before"), BTreeSet::from([3]));
    assert_eq!(streams("since"), BTreeSet::from([3, 4]));
    for name in ["since", "unread", "gone"] {
        let e = back(name).unwrap_err();
        assert!(e.starts_with("rollback.kept-unread"), "{name}: {e}");
        assert!(e.contains("[\"checkpoint 2\""), "{name}: {e}");
    }
    // One from before, once its operator had it turned; and one whose word of that does not read.
    use crate::tiles::{Form, STEP, State, Step};
    let before = root.join("before");
    let (into, back_again) = (Form::Blocks, Form::OnePiece);
    for (into, state, may) in [
        (into, State::Asked, true),
        (into, State::Begun, true),
        (into, State::Refused, true),
        (into, State::Turning, false),
        (into, State::Turned, false),
        // Turned back: in blocks until its folder says that it is done.
        (back_again, State::Asked, false),
        (back_again, State::Begun, false),
        (back_again, State::Turning, false),
        (back_again, State::Refused, false),
        (back_again, State::Turned, true),
    ] {
        Step::asked(into, "w", "b")
            .now(state, "")
            .write(&before)
            .unwrap();
        assert_eq!(back("before").is_ok(), may, "{}", state.name());
        let far = streams("before").contains(&4);
        assert_eq!(far, !may, "{}", state.name());
    }
    std::fs::write(before.join(STEP), "torn").unwrap();
    assert!(back("before").is_err());
    std::fs::remove_file(before.join(STEP)).unwrap();
    assert_eq!(back("before"), Ok(()));
    // The first builds with blocks take every world but one that was turned; one that knows a turned one takes it too.
    let first = "kept-reads checkpoint 1\nkept-reads checkpoint 2\nkept-reads carry 1\nkept-reads cut 1\nkept-reads log 1\n";
    let (first, next) = (says(first), says(&format!("{first}kept-reads turned 1\n")));
    let to = |old: &Schemas, name: &str| {
        rollback_check(old, &as_kept(new.clone(), old, &root.join(name)), true)
    };
    for name in ["before", "since"] {
        assert_eq!(to(&first, name), Ok(()), "{name}");
        assert_eq!(to(&next, name), Ok(()), "{name}");
    }
    let step = |into, state| {
        let step = Step::asked(into, "w", "b").now(state, "");
        step.write(&before).unwrap();
    };
    step(into, State::Turned);
    let e = to(&first, "before").unwrap_err();
    assert!(e.starts_with("rollback.kept-unread"), "{e}");
    assert!(e.contains("[\"turned 1\"]"), "{e}");
    assert_eq!(to(&next, "before"), Ok(()));
    step(back_again, State::Turned);
    assert_eq!(to(&first, "before"), Ok(()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a2_the_start_bound_is_the_worlds_own_else_120_s() {
    // What world-limits.mjs writes for Eden (world-limits.test.mjs checks the same text).
    let eden = "# Written by world-limits.mjs from world-limits.json (world eden); edit that file, not this one.\n\
                [Service]\nMemoryMax=8G\nEnvironment=WORLD_START_WITHIN_S=600\n";
    assert_eq!(start_within(Some(eden)), Duration::from_secs(600));
    assert_eq!(start_within(None), START_WITHIN);
    // R17: a slow store's start, not the unit's 30 s.
    assert_eq!(START_WITHIN, Duration::from_secs(120));
    assert_eq!(
        start_within(Some("[Service]\nMemoryMax=8G\n")),
        START_WITHIN
    );
    // Out of range or not a number: the unit's bound, never an unbounded wait.
    for bad in ["0", "3601", "ten", ""] {
        let t = format!("[Service]\nEnvironment=WORLD_START_WITHIN_S={bad}\n");
        assert_eq!(start_within(Some(&t)), START_WITHIN, "{bad}");
    }
}

/// R17: `NRestarts` read after the deploy's restart is the start's count; one more is an exit. A count that drops
/// (systemd reset it at the manual restart, after it was first read) becomes the start's, and an exit after it still
/// shows. No reading at all is no answer.
#[test]
fn r17_an_exit_is_a_restart_count_above_the_lowest_seen() {
    let u = "worldd@w.service";
    let mut low = Some(5);
    assert_eq!(exits_since(&mut low, 5, u), None);
    let e = exits_since(&mut low, 6, u).expect("an exit");
    assert!(
        e.starts_with("canary.exited: worldd@w.service ended"),
        "{e}"
    );
    assert!(e.contains("(1 automatic restarts"), "{e}");
    // Reset after the first reading: 0 is the start's, 0 again is no exit, 1 is one.
    let mut low = Some(5);
    assert_eq!(exits_since(&mut low, 0, u), None);
    assert_eq!(low, Some(0));
    assert_eq!(exits_since(&mut low, 0, u), None);
    assert!(exits_since(&mut low, 1, u).is_some());
    // No reading at the restart: the first one is the start's.
    let mut low = None;
    assert_eq!(exits_since(&mut low, 3, u), None);
    assert!(exits_since(&mut low, 4, u).is_some());
}

/// R17: the canary's wait for a slow start ends at once when the world's process ends, with that fault, and
/// otherwise reaches a world that serves late or fails at its bound.
#[test]
fn r17_the_start_wait_fails_at_once_on_an_exit_and_waits_out_a_slow_start() {
    let dir = std::env::temp_dir().join(format!("r17-wait-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("w.sock");
    let _ = std::fs::remove_file(&sock);
    // An exit 1 s in: the fault within about half a second of it, far under the 120 s bound.
    let t0 = Instant::now();
    let mut exited = || {
        (t0.elapsed() >= Duration::from_secs(1)).then(|| "canary.exited: worldd@w ended".to_owned())
    };
    let e = connect_or_exit(&sock, START_WITHIN, &mut exited).unwrap_err();
    assert!(e.starts_with("canary.exited"), "{e}");
    assert!(t0.elapsed() < Duration::from_secs(3), "{:?}", t0.elapsed());
    // No exit, a socket 1.5 s in: reached.
    let late = sock.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        std::os::unix::net::UnixListener::bind(&late).unwrap()
    });
    assert!(connect_or_exit(&sock, Duration::from_secs(5), &mut || None).is_ok());
    drop(t.join().unwrap());
    std::fs::remove_file(&sock).unwrap();
    // No exit, no socket: not serving at the bound.
    let e = connect_or_exit(&sock, Duration::from_millis(800), &mut || None).unwrap_err();
    assert!(
        e.starts_with("canary.not-serving: no socket within 800 ms"),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fake build of the catch-up test: this test binary, run as that test's child.
const CHILD: &str = "SOULS_REHEARSAL_CATCH_UP_CHILD";
const NAME: &str =
    "deploy::tests::a_copy_that_answers_only_after_catching_up_passes_and_a_silent_one_is_refused";

/// 0.134.0: a quiet world's copy caught its clock up for longer than a tick's wait before it answered the first
/// fed intent; every later answer then counted for the tick after it and the last was never waited for, so a
/// build that ended all 192 was refused `rehearsal.unanswered: 1 of 192`. The first answers have the start bound,
/// the last tick waits for every answer, and a build that answers nothing is still refused.
#[test]
fn a_copy_that_answers_only_after_catching_up_passes_and_a_silent_one_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    if let Some(sock) = std::env::var_os(CHILD) {
        // The fake build: serves the socket, answers nothing for `delay` (catching up), then ends each intent.
        let delay = std::env::var("SOULS_REHEARSAL_DELAY_MS").unwrap();
        // `<ms>x`: the first ask came while the copy caught up, so it expired before it was taken (0.136's Eden).
        let (delay, mut expire) = match delay.strip_suffix('x') {
            Some(d) => (d.to_owned(), true),
            None => (delay, false),
        };
        // `<ms>s<slow ms>`: the last fed intent (sequence 3) takes `slow` to check (0.147.0's Eden: a god's edit).
        let (delay, slow) = match delay.split_once('s') {
            Some((d, slow)) => (d.to_owned(), slow.parse::<u64>().unwrap()),
            None => (delay, 0),
        };
        let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
        let (mut s, _) = listener.accept().unwrap();
        let Ok(ms) = delay.parse::<u64>() else {
            loop {
                std::thread::park();
            }
        };
        std::thread::sleep(Duration::from_millis(ms));
        while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(30)) {
            let Value::Map(m) = decode(&frame).unwrap().value else {
                panic!("a map")
            };
            let answer = match m.get(&wire::ASK) {
                Some(n) if std::mem::take(&mut expire) => Value::Map(BTreeMap::from([
                    (wire::ASK, n.clone()),
                    (
                        wire::REFUSED,
                        Value::Text(Name::new("intent.expired").unwrap()),
                    ),
                ])),
                Some(n) => Value::Map(BTreeMap::from([
                    (1, Value::Uint(1)),
                    (wire::ASK, n.clone()),
                    (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                ])),
                None => {
                    if m[&5] == Value::Uint(3) {
                        std::thread::sleep(Duration::from_millis(slow));
                    }
                    Value::Map(BTreeMap::from([(
                        2,
                        Value::Map(BTreeMap::from([
                            (2, m[&5].clone()),
                            (3, Value::Uint(2)),
                            (4, Value::Text(Name::new("intent.expired").unwrap())),
                        ])),
                    )]))
                }
            };
            assert!(send(&mut s, &encode(&answer).unwrap()));
        }
        std::process::exit(0);
    }
    let dir = std::env::temp_dir().join(format!("catch-up-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = dir.join("w");
    std::fs::create_dir_all(&state).unwrap();
    // The import's part, then three ticks that each answered one intent (its sequence is all the fake reads).
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
        .unwrap();
    for seq in 1..=3 {
        let intent = Value::Map(BTreeMap::from([(5, Value::Uint(seq))]));
        let row = Value::Map(BTreeMap::from([(5, intent)]));
        let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
        log.append(encode(&part).unwrap()).unwrap();
    }
    log.wait_durable(4).unwrap();
    drop(log.close());
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    // A tick's wait is 4 × 200 ms; the copy answers 1.5 s in, well within its 5 s start bound.
    let c = Canary {
        window: Duration::from_secs(1),
        start_within: Duration::from_secs(5),
        answer_within: Duration::from_millis(200),
        every: Duration::from_millis(100),
    };
    let rehearse_with = |state: &Path, delay: &str| {
        // The rehearsal clears the build's environment, so the script names what the fake reads.
        let build = dir.join(format!("build-{delay}"));
        std::fs::write(
            &build,
            format!(
                "#!/bin/sh\nexport {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS={delay}\n\
                 exec {quoted} --exact {NAME} --nocapture\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut probe = Probe::Ask(0);
        rehearse(&build, state, &dir.join("r"), 3, &c, &mut probe)
    };
    let r = rehearse_with(&state, "1500").expect("every fed intent ended, late or not");
    assert_eq!((r.copied, r.fed, r.ended), (1, 3, 3));
    assert_eq!(r.refused.get("intent.expired"), Some(&3));
    let e = rehearse_with(&state, "never").unwrap_err();
    assert!(
        e.starts_with("rehearsal.unanswered: 3 of 3 recorded intents reached no named end: "),
        "a copy that never answers is still refused: {e}"
    );
    // 0.147.0's Eden: the window's last intent, a god's edit, took longer to check than a tick's wait (here 2 s
    // against 800 ms; live had taken 7 s against 8 s) and was refused `rehearsal.unanswered: 1 of 117`. The last
    // tick waits as long as the world keeps an act open, within the start bound.
    let r =
        rehearse_with(&state, "0s2000").expect("the last fed intent ends within its act's time");
    assert_eq!((r.copied, r.fed, r.ended), (1, 3, 3));
    // One that never ends is still refused, at the start bound.
    let e = rehearse_with(&state, "0s60000").unwrap_err();
    assert!(
        e.starts_with("rehearsal.unanswered: 1 of 3 recorded intents reached no named end: "),
        "an intent that never ends is still refused: {e}"
    );
    assert!(
        e.contains("(sequence 3): the copy's last answer none"),
        "{e}"
    );
    // 0.136's Eden: a window of quiet records feeds no intent, so the probe was the copy's first ask and met its
    // catch-up with a tick's wait (`rehearsal.canary.unanswered`). The probe then has the start bound.
    let quiet = dir.join("q");
    std::fs::create_dir_all(&quiet).unwrap();
    let (mut log, _) = Log::open(FileStore::open(&log_path(&quiet)).unwrap(), 1).unwrap();
    for _ in 0..4 {
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
    }
    log.wait_durable(4).unwrap();
    drop(log.close());
    let r = rehearse_with(&quiet, "1500").expect("the probe is answered after the catch-up");
    assert_eq!((r.copied, r.fed, r.ended), (1, 0, 0));
    assert!(
        rehearse_with(&quiet, "never").is_err(),
        "a quiet copy that never answers is still refused"
    );
    // 0.136 on 02d99b61: the probe sent during the catch-up expired before the copy took it
    // (`rehearsal.canary.refused: intent.expired`). It is sent again, and the copy caught up answers it.
    let r = rehearse_with(&quiet, "1500x").expect("a probe expired in the catch-up is sent again");
    assert_eq!((r.copied, r.fed, r.ended), (1, 0, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Soul actor `{1: 1, 2: [scope, n]}`, an intent of it fed with sequence `seq`, and an answer frame naming
/// `actor` (or none) for `seq`: a receipt, or refused `r`.
fn soul_actor(n: u64) -> Value {
    Value::Map(BTreeMap::from([
        (1, Value::Uint(1)),
        (
            2,
            Value::Array(vec![Value::Bytes(vec![0x05; 16]), Value::Uint(n)]),
        ),
    ]))
}

fn fed_of(actor: Option<Value>, seq: u64) -> Fed {
    Fed {
        bytes: Vec::new(),
        actor,
        sequence: Some(seq),
        what: format!("intent {seq}"),
        recorded: "receipt".to_owned(),
    }
}

fn answer_frame(actor: Option<Value>, seq: u64, refused: Option<&str>) -> Vec<u8> {
    let mut a = BTreeMap::from([(2, Value::Uint(seq))]);
    if let Some(actor) = actor {
        a.insert(1, actor);
    }
    match refused {
        None => a.insert(3, Value::Uint(1)),
        Some(r) => {
            a.insert(3, Value::Uint(2));
            a.insert(4, Value::Text(Name::new(r).unwrap()))
        }
    };
    encode(&Value::Map(BTreeMap::from([(2, Value::Map(a))]))).unwrap()
}

/// #7898: an answer that names its actor ends only that actor's open intent. A second end of Soul A's intent, or
/// an end for a Soul never fed, leaves Soul B's open intent of the same sequence open; an answer naming no actor
/// (the test fakes') still ends the oldest open one of its sequence.
#[test]
fn a_duplicate_end_from_one_soul_does_not_end_anothers_intent() {
    let (a, b, c) = (soul_actor(1), soul_actor(2), soul_actor(3));
    let mut heard = Heard::default();
    heard.sent(&fed_of(Some(a.clone()), 7));
    heard.sent(&fed_of(Some(b.clone()), 7));
    assert_eq!(
        heard.answer(&answer_frame(Some(a.clone()), 7, None)),
        Some(End::Receipt)
    );
    assert_eq!(heard.answer(&answer_frame(Some(a), 7, Some("left"))), None);
    assert_eq!(heard.answer(&answer_frame(Some(c), 7, None)), None);
    assert_eq!(heard.ended(), 1, "Soul B's intent is still open");
    assert!(!heard.all_ended());
    assert_eq!(
        heard.answer(&answer_frame(Some(b), 7, Some("left"))),
        Some(End::Refused("left".to_owned()))
    );
    assert!(heard.all_ended());
    // The fakes' answers name no actor: the oldest open intent of the sequence.
    let mut heard = Heard::default();
    heard.sent(&fed_of(Some(soul_actor(1)), 3));
    assert_eq!(
        heard.answer(&answer_frame(None, 3, None)),
        Some(End::Receipt)
    );
    assert!(heard.all_ended());
}

/// #7898: a build that answers nothing names the first ten intents it never ended, then how many more.
#[test]
fn the_unanswered_list_names_ten_then_counts_the_rest() {
    let fed: Vec<Vec<Fed>> = (1..=13).map(|n| vec![fed_of(None, n)]).collect();
    let mut heard = Heard::default();
    fed.iter().flatten().for_each(|f| heard.sent(f));
    let line = heard.unanswered(&fed, Instant::now());
    assert_eq!(
        line.matches("the copy's last answer none").count(),
        10,
        "{line}"
    );
    assert!(line.starts_with("intent 1: "), "{line}");
    assert!(
        line.contains("intent 10: ") && !line.contains("intent 11"),
        "{line}"
    );
    assert!(line.ends_with("; and 3 more"), "{line}");
    // Ten or fewer: every one, and no count.
    let few = &fed[..10];
    let mut heard = Heard::default();
    few.iter().flatten().for_each(|f| heard.sent(f));
    assert!(!heard.unanswered(few, Instant::now()).contains("more"));
}

/// The fake build of the two rows below: this test binary, run as their child.
const SITS: &str = "SOULS_REHEARSAL_SITS_CHILD";

/// The fake build, when this is it: a wave ends at once; a sit is accepted at once with `left` to go and gets its
/// receipt after `walk`, or no end when there is none.
fn sits(walk: Option<Duration>, left: Duration) {
    let Some(sock) = std::env::var_os(SITS) else {
        return;
    };
    let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
    let (mut s, _) = listener.accept().unwrap();
    let mut sitting = None::<(u64, Instant)>;
    let answer = |s: &mut UnixStream, seq: u64, more: &[(u64, Value)]| {
        let mut a = BTreeMap::from([(1, soul_actor(4)), (2, Value::Uint(seq))]);
        a.extend(more.iter().cloned());
        let f = Value::Map(BTreeMap::from([(2, Value::Map(a))]));
        assert!(send(s, &encode(&f).unwrap()));
    };
    let receipt = [(3, Value::Uint(1))];
    loop {
        let frame = match read_or_closed(&mut s, Duration::from_millis(20)) {
            Ok(f) => Some(f),
            Err(true) => None,
            Err(false) => std::process::exit(0),
        };
        if let Some((seq, at)) = sitting
            && Instant::now() >= at
        {
            sitting = None;
            answer(&mut s, seq, &receipt);
        }
        let Some(frame) = frame else { continue };
        let Value::Map(m) = decode(&frame).unwrap().value else {
            panic!("a map")
        };
        if let Some(n) = m.get(&wire::ASK) {
            let a = Value::Map(BTreeMap::from([
                (1, Value::Uint(1)),
                (wire::ASK, n.clone()),
                (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
            ]));
            assert!(send(&mut s, &encode(&a).unwrap()));
            continue;
        }
        let (Some(Value::Text(verb)), Some(Value::Uint(seq))) = (m.get(&2), m.get(&5)) else {
            panic!("an intent")
        };
        if verb.as_str() != "sit" {
            answer(&mut s, *seq, &receipt);
            continue;
        }
        let id = Value::Array(vec![Value::Bytes(vec![0x9e; 16]), Value::Uint(9)]);
        let left = Value::Uint(u64::try_from(left.as_micros()).unwrap());
        answer(&mut s, *seq, &[(3, Value::Uint(3)), (4, id), (LEFT, left)]);
        sitting = walk.map(|walk| (*seq, Instant::now() + walk));
    }
}

/// A world that recorded `verbs`, each answered in a tick of its own, rehearsed with test `name` as its build, and
/// how long that took. A tick's wait is 0.8 s, the last one's 10.8 s, the start bound 20 s.
fn rehearse_a_sit(name: &str, verbs: &[&str]) -> (Result<Rehearsal, String>, Duration) {
    use std::os::unix::fs::PermissionsExt;
    let dir = format!("sits-{}-{}", verbs.concat(), std::process::id());
    let dir = std::env::temp_dir().join(dir);
    let _ = std::fs::remove_dir_all(&dir);
    let state = dir.join("w");
    std::fs::create_dir_all(&state).unwrap();
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
        .unwrap();
    for (seq, verb) in (1..).zip(verbs) {
        let intent = Value::Map(BTreeMap::from([
            (1, soul_actor(4)),
            (2, Value::Text(Name::new(verb).unwrap())),
            (5, Value::Uint(seq)),
        ]));
        let frame = answer_frame(Some(soul_actor(4)), seq, None);
        let row = Value::Map(BTreeMap::from([(4, Value::Bytes(frame)), (5, intent)]));
        let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
        log.append(encode(&part).unwrap()).unwrap();
    }
    log.wait_durable(verbs.len() as u64 + 1).unwrap();
    drop(log.close());
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    let build = dir.join("build");
    let run = format!("exec {quoted} --exact deploy::tests::{name} --nocapture");
    let script = format!("#!/bin/sh\nexport {SITS}=\"$5\"\n{run}\n");
    std::fs::write(&build, script).unwrap();
    std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
    let c = Canary {
        window: Duration::from_secs(1),
        start_within: Duration::from_secs(20),
        answer_within: Duration::from_millis(200),
        every: Duration::from_millis(100),
    };
    let from = Instant::now();
    let scratch = dir.join("r");
    let probe = &mut Probe::Ask(0);
    let r = rehearse(&build, &state, &scratch, verbs.len(), &c, probe);
    let took = from.elapsed();
    let _ = std::fs::remove_dir_all(&dir);
    (r, took)
}

/// A copy of Eden: a sit was accepted and had not ended when the last wait was over, and the build was refused
/// `rehearsal.unanswered: 1 of 6`. An accepted act has as long as the copy said, the last one fed or not.
#[test]
fn a_sit_after_a_long_walk_ends_in_the_time_the_copy_gave_it() {
    const NAME: &str = "a_sit_after_a_long_walk_ends_in_the_time_the_copy_gave_it";
    sits(Some(Duration::from_secs(13)), Duration::from_secs(14));
    std::thread::scope(|s| {
        for verbs in [&["wave", "sit"][..], &["wave", "sit", "wave"]] {
            s.spawn(move || {
                let (r, took) = rehearse_a_sit(NAME, verbs);
                let r = r.expect("the walk was waited for");
                let all = verbs.len();
                assert_eq!((r.fed, r.ended, r.receipts), (all, all, all), "{r:?}");
                assert!(took >= Duration::from_secs(13), "{verbs:?}: {took:?}");
            });
        }
    });
}

/// One accepted with 13 s to go that never ends is refused as before, once its time and a tick's wait are over,
/// before the start bound.
#[test]
fn an_accepted_act_without_an_end_is_refused_once_its_time_is_over() {
    const NAME: &str = "an_accepted_act_without_an_end_is_refused_once_its_time_is_over";
    sits(None, Duration::from_secs(13));
    let (r, took) = rehearse_a_sit(NAME, &["wave", "sit", "wave", "wave"]);
    let e = r.unwrap_err();
    assert_eq!(
        e,
        "rehearsal.unanswered: 1 of 4 recorded intents reached no named end: soul 05:4 sit - (sequence 2): the \
         copy's last answer accepted, the world's receipt"
    );
    assert!(took >= Duration::from_secs(13), "{took:?}");
    assert!(took < Duration::from_secs(20), "{took:?}");
}

/// #11995: a Soul's last act in the window was asked for ten minutes, longer than any rehearsal waits, and every build
/// was refused for it. Accepted, with its time past the longest wait, it is named as still going and the build
/// passes. The wait is as long as it was, so one that ends sooner than it said still counts as ended.
#[test]
fn an_act_that_lasts_longer_than_a_rehearsal_is_still_going() {
    const NAME: &str = "an_act_that_lasts_longer_than_a_rehearsal_is_still_going";
    sits(None, Duration::from_secs(600));
    let (r, took) = rehearse_a_sit(NAME, &["wave", "sit", "wave", "sit"]);
    let r = r.expect("both sits are still going");
    assert_eq!((r.fed, r.ended, r.receipts), (4, 2, 2), "{r:?}");
    assert_eq!(r.going.len(), 2, "{r:?}");
    let said = r.still_going();
    assert!(
        said.starts_with(", 2 still going: soul 05:4 sit - (sequence 2) with 5"),
        "{said}"
    );
    assert!(took < Duration::from_secs(30), "{took:?}");
}

/// The last wait goes on for an accepted act that says how long it has, and never past the start bound, however
/// often it is accepted again. One never answered, or accepted with no time said, ends it where it always did.
#[test]
fn an_act_never_accepted_gets_no_more_time() {
    let s = Duration::from_secs;
    let accepted = |seq: u64, left: Option<u64>| {
        let mut a = BTreeMap::from([
            (1, soul_actor(1)),
            (2, Value::Uint(seq)),
            (3, Value::Uint(3)),
        ]);
        a.extend(left.map(|left| (LEFT, Value::Uint(left * 1_000_000))));
        encode(&Value::Map(BTreeMap::from([(2, Value::Map(a))]))).unwrap()
    };
    let mut heard = Heard::default();
    let now = Instant::now();
    let waits = |heard: &Heard| heard.last_wait(now + s(18), s(8), now + s(120)) - now;
    heard.sent(&fed_of(Some(soul_actor(1)), 1));
    assert_eq!(waits(&heard), s(18), "never answered");
    assert_eq!(heard.answer(&accepted(1, None)), None);
    assert_eq!(waits(&heard), s(18), "no time said");
    assert_eq!(heard.answer(&accepted(1, Some(60))), None);
    let long = waits(&heard);
    assert!((s(68)..s(100)).contains(&long), "its own 60 s: {long:?}");
    for _ in 0..3 {
        assert_eq!(heard.answer(&accepted(1, Some(500))), None);
        assert_eq!(waits(&heard), s(120), "the start bound");
    }
    assert!(!heard.all_ended(), "accepted is no end");
    let one = [vec![fed_of(Some(soul_actor(1)), 1)]];
    let going = |most: u64| heard.still_going(&one, now + s(most)).len();
    assert_eq!(going(120), 1, "it lasts past the longest wait");
    assert_eq!(going(600), 0, "it had the time to end");
    heard.sent(&fed_of(Some(soul_actor(1)), 2));
    assert_eq!(waits(&heard), s(18), "one beside it was never answered");
    let two = vec![vec![
        fed_of(Some(soul_actor(1)), 1),
        fed_of(Some(soul_actor(1)), 2),
    ]];
    let line = heard.unanswered(&two, now + s(120));
    assert_eq!(line.matches("the copy's last answer none").count(), 1);
    assert!(
        !line.contains("accepted"),
        "the long one is no fault: {line}"
    );
    assert_eq!(heard.answer(&accepted(2, Some(1))), None);
    assert_eq!(waits(&heard), s(18), "a short one has the wait it had");
}

/// The fake build of the pacing test: this test binary, run as that test's child.
const PACED: &str = "SOULS_REHEARSAL_PACED_CHILD";
const PACED_NAME: &str =
    "deploy::tests::a_tick_is_fed_once_its_own_intents_ended_and_an_unanswered_one_is_named";

/// #7893, 0.177's Eden: one Soul's window was a long act, a light, a second long act and a put-out, each answered
/// in its own tick. The first long act ended `left` only when the light came, late for its own tick's wait, and
/// that late end let the next tick be fed before the light had ended: the second long act cut the light short, the
/// put-out was refused on the unlit fire without touching the long act, and the long act never ended
/// (`rehearsal.unanswered: 1 of 5`, naming nothing). A tick is fed on once its own intents have ended or its wait
/// has passed; and an intent that still reaches no end is named, with the copy's last answer and the world's.
#[test]
fn a_tick_is_fed_once_its_own_intents_ended_and_an_unanswered_one_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let soul = || {
        Value::Map(BTreeMap::from([
            (1, Value::Uint(1)),
            (
                2,
                Value::Array(vec![Value::Bytes(vec![0x05; 16]), Value::Uint(4)]),
            ),
        ]))
    };
    let thing = || Value::Array(vec![Value::Bytes(vec![0x9e; 16]), Value::Uint(1571)]);
    if let Some(sock) = std::env::var_os(PACED) {
        // The fake build, as a world's forms run one body's acts: a walk ends at once, a new act ends the one
        // running `left`, a light lights its fire 300 ms in, and a put-out of an unlit fire is refused before
        // anything else changes.
        let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
        let (mut s, _) = listener.accept().unwrap();
        let (mut running, mut lighting, mut lit) = (None::<u64>, None::<(u64, Instant)>, false);
        let answer = |s: &mut UnixStream, seq: u64, end: Result<(), &str>| {
            let mut a = BTreeMap::from([(1, soul()), (2, Value::Uint(seq))]);
            match end {
                Ok(()) => a.insert(3, Value::Uint(1)),
                Err(r) => {
                    a.insert(3, Value::Uint(2));
                    a.insert(4, Value::Text(Name::new(r).unwrap()))
                }
            };
            let f = Value::Map(BTreeMap::from([(2, Value::Map(a))]));
            assert!(send(s, &encode(&f).unwrap()));
        };
        loop {
            let frame = match read_or_closed(&mut s, Duration::from_millis(20)) {
                Ok(f) => Some(f),
                Err(true) => None,
                Err(false) => std::process::exit(0),
            };
            if let Some((seq, at)) = lighting
                && Instant::now() >= at
            {
                lit = true;
                lighting = None;
                answer(&mut s, seq, Ok(()));
            }
            let Some(frame) = frame else { continue };
            let Value::Map(m) = decode(&frame).unwrap().value else {
                panic!("a map")
            };
            if let Some(n) = m.get(&wire::ASK) {
                let a = Value::Map(BTreeMap::from([
                    (1, Value::Uint(1)),
                    (wire::ASK, n.clone()),
                    (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                ]));
                assert!(send(&mut s, &encode(&a).unwrap()));
                continue;
            }
            let (Some(Value::Text(verb)), Some(Value::Uint(seq))) = (m.get(&2), m.get(&5)) else {
                panic!("an intent")
            };
            if verb.as_str() == "put_out" && !lit {
                answer(&mut s, *seq, Err("field_differs"));
                continue;
            }
            for left in [running.take(), lighting.take().map(|l| l.0)]
                .into_iter()
                .flatten()
            {
                answer(&mut s, left, Err("left"));
            }
            match verb.as_str() {
                "walk" => answer(&mut s, *seq, Ok(())),
                "light" => lighting = Some((*seq, Instant::now() + Duration::from_millis(300))),
                "put_out" => answer(&mut s, *seq, Ok(())),
                _ => running = Some(*seq),
            }
        }
    }
    let dir = std::env::temp_dir().join(format!("paced-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = dir.join("w");
    std::fs::create_dir_all(&state).unwrap();
    // The import's part, then the window: each intent answered in a tick of its own, as the world ended them.
    let window = |state: &Path, verbs: &[(&str, &str)]| {
        let (mut log, _) = Log::open(FileStore::open(&log_path(state)).unwrap(), 1).unwrap();
        log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
            .unwrap();
        for (seq, (verb, ended)) in (1..).zip(verbs) {
            let intent = Value::Map(BTreeMap::from([
                (1, soul()),
                (2, Value::Text(Name::new(verb).unwrap())),
                (3, thing()),
                (5, Value::Uint(seq)),
            ]));
            let mut a = BTreeMap::from([(1, soul()), (2, Value::Uint(seq))]);
            match *ended {
                "receipt" => a.insert(3, Value::Uint(1)),
                r => {
                    a.insert(3, Value::Uint(2));
                    a.insert(4, Value::Text(Name::new(r).unwrap()))
                }
            };
            let frame = encode(&Value::Map(BTreeMap::from([(2, Value::Map(a))]))).unwrap();
            let row = Value::Map(BTreeMap::from([(4, Value::Bytes(frame)), (5, intent)]));
            let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
            log.append(encode(&part).unwrap()).unwrap();
        }
        log.wait_durable(verbs.len() as u64 + 1).unwrap();
        drop(log.close());
    };
    window(
        &state,
        &[
            ("walk", "receipt"),
            ("dance", "left"),
            ("light", "receipt"),
            ("push_ups", "left"),
            ("put_out", "receipt"),
        ],
    );
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    let build = dir.join("build");
    std::fs::write(
        &build,
        format!(
            "#!/bin/sh\nexport {PACED}=\"$5\"\nexec {quoted} --exact {PACED_NAME} --nocapture\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
    // A tick's wait is 4 × 200 ms: longer than the light's 300 ms, shorter than a long act, which only a later
    // intent ends.
    let c = Canary {
        window: Duration::from_secs(1),
        start_within: Duration::from_secs(5),
        answer_within: Duration::from_millis(200),
        every: Duration::from_millis(100),
    };
    let r = rehearse(&build, &state, &dir.join("r"), 5, &c, &mut Probe::Ask(0))
        .expect("fed in the world's order, every intent ends as it did");
    assert_eq!(
        (r.copied, r.fed, r.ended, r.receipts),
        (1, 5, 5, 3),
        "{r:?}"
    );
    assert_eq!(r.refused.get("left"), Some(&2), "{r:?}");
    // A put-out with no light before it: the long act it would have ended never ends, and is named.
    let state = dir.join("w2");
    std::fs::create_dir_all(&state).unwrap();
    window(&state, &[("push_ups", "left"), ("put_out", "receipt")]);
    let e = rehearse(&build, &state, &dir.join("r2"), 2, &c, &mut Probe::Ask(0)).unwrap_err();
    assert_eq!(
        e,
        "rehearsal.unanswered: 1 of 2 recorded intents reached no named end: soul 05:4 push_ups on 9e:1571 \
         (sequence 1): the copy's last answer none, the world's refused left"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `deploy --rehearse-only`: the rehearsal alone passes or fails as a deploy's would, and moves no pin, restarts
/// nothing and writes nothing outside `rehearsals/`: the world's folder, its build and the store stay as they were.
#[test]
fn a_rehearsal_alone_moves_no_pin_and_writes_only_its_scratch() {
    use directoryd::directory::store::Memory;
    use std::os::unix::fs::PermissionsExt;
    fn files(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.is_file() {
                // Not the scratch copy's socket.
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    // Short: the scratch socket, `<root>/rehearsals/<16 hex>/gateway.sock`, must fit 104 bytes on macOS.
    let root = std::env::temp_dir().join(format!("ro-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let world = World {
        lineage: [7; 16],
        zone: Id::new(Scope([8; 16]), 1).unwrap(),
    };
    let state = state_path(&root, &world);
    std::fs::create_dir_all(&state).unwrap();
    // The import's part, then two ticks that each answered one intent.
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
        .unwrap();
    for seq in 1..=2 {
        let intent = Value::Map(BTreeMap::from([(5, Value::Uint(seq))]));
        let row = Value::Map(BTreeMap::from([(5, intent)]));
        let part = Value::Map(BTreeMap::from([(ANSWERED, Value::Array(vec![row]))]));
        log.append(encode(&part).unwrap()).unwrap();
    }
    log.wait_durable(3).unwrap();
    drop(log.close());
    let (old, new) = (crate::build_hash(b"old"), crate::build_hash(b"new"));
    let store = Memory::default();
    set_pin(&store, &world, &old).unwrap();
    // The new build staged by hash: the catch-up test's fake, answering at once.
    let build = build_path(&root, &new);
    std::fs::create_dir_all(build.parent().unwrap()).unwrap();
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    std::fs::write(
        &build,
        format!(
            "#!/bin/sh\ncat \"$3/entries/a.json\" > '{}'\n\
             export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\n\
             exec {quoted} --exact {NAME} --nocapture\n",
            root.join("rehearsals/read").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
    // The world's entries and the release's staged ones: the rehearsal runs on the release's.
    for (d, text) in [("entries", "old"), (ENTRIES_NEXT, "new")] {
        std::fs::create_dir_all(state.join(d)).unwrap();
        std::fs::write(state.join(d).join("a.json"), text).unwrap();
    }
    let mut before = BTreeMap::new();
    files(&root, &mut before);
    let d = Deploy {
        store: &store,
        root: &root,
        world,
        canary: Canary {
            window: Duration::from_secs(1),
            start_within: Duration::from_secs(5),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        },
        window: 2,
        leave_asleep: false,
    };
    let r = d
        .rehearse(&new, &mut Probe::Ask(0))
        .expect("the rehearsal passes");
    assert_eq!((r.copied, r.fed, r.ended), (1, 2, 2));
    assert!(r.served_kept, "{r:?}");
    assert!(r.scratch.starts_with(root.join("rehearsals")), "{r:?}");
    assert_eq!(
        std::fs::read_to_string(root.join("rehearsals/read")).unwrap(),
        "new",
        "rehearsed on the release's entries"
    );
    assert!(!r.scratch.exists(), "a passed rehearsal's copy is removed");
    let mut after = BTreeMap::new();
    files(&root, &mut after);
    after.retain(|p, _| !p.starts_with(root.join("rehearsals")));
    assert_eq!(after, before, "nothing outside rehearsals/ was written");
    assert_eq!(
        pin(&store, &root, &world).unwrap().0,
        old,
        "the pin never moved"
    );
    // A world its disk has no room to copy (8 TiB, a hole here) is refused by name, before anything is copied.
    let big = std::fs::File::create(state.join("library")).unwrap();
    big.set_len(8 << 40).unwrap();
    let why = d.rehearse(&new, &mut Probe::Ask(0)).unwrap_err();
    assert!(why.starts_with("rehearsal.no-room: "), "{why}");
    assert_eq!(std::fs::read_dir(&r.scratch).unwrap().count(), 0, "{why}");
    std::fs::remove_file(state.join("library")).unwrap();
    // A refused build's copy stays.
    std::fs::write(
        &build,
        "#!/bin/sh\nprintf 'a\\nb\\n\\nc\\nd\\n' >&2\nexit 1\n",
    )
    .unwrap();
    let why = d.rehearse(&new, &mut Probe::Ask(0)).unwrap_err();
    assert!(why.starts_with("rehearsal.no-start"), "{why}");
    assert!(why.ends_with(" (the copy said: b / c / d)"), "{why}");
    assert!(r.scratch.join("entries/a.json").exists(), "{why}");
    let _ = std::fs::remove_dir_all(&root);
}

/// #10197: a world turned to blocks is not deployed onto a build that does not know one, as no rollback takes it there:
/// nothing is copied, pinned or restarted. Any other world, and any build that knows a turned one, goes on to the
/// rehearsal (which ends at once here: these worlds have no log).
#[test]
fn i10197_a_turned_world_is_not_deployed_onto_a_build_that_does_not_know_one() {
    use crate::tiles::{Form, STEP, State, Step};
    use directoryd::directory::store::Memory;
    struct Never;
    impl Unit for Never {
        fn restart(&mut self) -> Result<(), String> {
            panic!("nothing is restarted here")
        }
    }
    let root = std::env::temp_dir().join(format!("kt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let world = World {
        lineage: [7; 16],
        zone: Id::new(Scope([8; 16]), 1).unwrap(),
    };
    let state = state_path(&root, &world);
    std::fs::create_dir_all(&state).unwrap();
    let says = |name: &[u8], kept: &str| {
        let text = format!("printf 'reads s\\nwrites s\\n{kept}'");
        scripted(&root, name, &text)
    };
    let blocks = "kept-reads checkpoint 1\\nkept-reads checkpoint 2\\n";
    let before = says(b"before", "");
    let first = says(b"first", blocks);
    let knows = says(b"knows", &format!("{blocks}kept-reads turned 1\\n"));
    let store = Memory::default();
    let own = crate::build_hash(b"own");
    set_pin(&store, &world, &own).unwrap();
    let short = Duration::from_millis(100);
    let deploy = Deploy {
        store: &store,
        root: &root,
        world,
        canary: Canary {
            window: short,
            start_within: short,
            answer_within: short,
            every: short,
        },
        window: 2,
        leave_asleep: false,
    };
    let refused = |new: &[u8]| {
        let alone = deploy.rehearse(new, &mut Probe::Ask(0)).unwrap_err();
        let (ended, tl, _) = deploy.run(new, &mut Never, &mut Probe::Ask(0));
        let Ended::NotDeployed { why } = ended else {
            panic!("{ended:?}: {tl:?}")
        };
        assert_eq!(pin(&store, &root, &world).unwrap().0, own, "{why}");
        let named = |why: &str| why.starts_with("deploy.kept-unread: ");
        assert_eq!(named(&alone), named(&why), "{alone}; {why}");
        assert!(named(&why) || why.starts_with("rehearsal."), "{why}");
        named(&why)
    };
    let h = fixture_header();
    let header = |bytes: Vec<u8>| std::fs::write(state.join("header"), bytes).unwrap();
    let step = |into, now| {
        let step = Step::asked(into, "w", "b").now(now, "");
        step.write(&state).unwrap();
    };
    header(h.stored().to_vec());
    for build in [&before, &first, &knows] {
        assert!(!refused(build), "never turned");
    }
    for (into, now, turned) in [
        (Form::Blocks, State::Refused, false),
        (Form::Blocks, State::Turning, true),
        (Form::Blocks, State::Turned, true),
        (Form::OnePiece, State::Refused, true),
        (Form::OnePiece, State::Turned, false),
    ] {
        step(into, now);
        assert_eq!(refused(&before), turned, "{} {}", into.name(), now.name());
        assert_eq!(refused(&first), turned, "{} {}", into.name(), now.name());
        assert!(!refused(&knows), "{} {}", into.name(), now.name());
    }
    std::fs::write(state.join(STEP), "torn").unwrap();
    assert!(refused(&first) && !refused(&knows));
    // One made in blocks is known by its header.
    step(Form::Blocks, State::Turned);
    header(h.beginning(1).unwrap().stored().to_vec());
    assert!(!refused(&first));
    let _ = std::fs::remove_dir_all(&root);
}

/// #10197: `deploy tiles` judges the world by its own start: a service manager restarts it while the process that
/// leaves still answers, and that one's answers count for nothing, nor does the time until the new one has the ask.
#[test]
fn i10197_deploy_tiles_waits_for_the_start_that_has_the_ask() {
    use crate::tiles::{Form, State, Step};
    use directoryd::directory::store::Memory;
    /// Answers every ask on every connection, from before the restart on.
    fn leaving(sock: &Path) {
        let listener = std::os::unix::net::UnixListener::bind(sock).unwrap();
        std::thread::spawn(move || {
            for mut s in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(30)) {
                        let Value::Map(m) = decode(&frame).unwrap().value else {
                            panic!("a map")
                        };
                        let answer = Value::Map(BTreeMap::from([
                            (1, Value::Uint(1)),
                            (wire::ASK, m[&wire::ASK].clone()),
                            (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                        ]));
                        if !send(&mut s, &encode(&answer).unwrap()) {
                            break;
                        }
                    }
                });
            }
        });
    }
    /// Says that it restarted at once; the start takes up the ask a second later, and has done it a while after.
    struct Later(PathBuf);
    impl Unit for Later {
        fn restart(&mut self) -> Result<(), String> {
            let state = self.0.clone();
            std::thread::spawn(move || {
                for (after, now) in [(1000, State::Begun), (300, State::Turned)] {
                    std::thread::sleep(Duration::from_millis(after));
                    let step = Step::read(&state).unwrap().unwrap();
                    step.now(now, "by the start").write(&state).unwrap();
                }
            });
            Ok(())
        }
    }
    // Short: the world's socket has the world's whole name, and must fit 104 bytes on macOS.
    let dir = Path::new("/tmp").join(format!("tu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = dir.join("w");
    std::fs::create_dir_all(dir.join("run")).unwrap();
    let world = World {
        lineage: [7; 16],
        zone: Id::new(Scope([8; 16]), 1).unwrap(),
    };
    let state = state_path(&root, &world);
    std::fs::create_dir_all(state.join("entries")).unwrap();
    std::fs::write(state.join("header"), fixture_header().stored()).unwrap();
    std::fs::write(state.join("world.json"), "{\"name\":\"a world\"}").unwrap();
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
        .unwrap();
    log.wait_durable(1).unwrap();
    drop(log.close());
    // The build: on the scratch copy it says that it turned it, and answers as the catch-up test's fake.
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    let build = scripted(
        &root,
        b"turns",
        &format!(
            "[ \"$1\" != schemas ] || {{ echo '{}'; exit 0; }}\n\
             sed 's/\"asked\"/\"turned\"/' \"$3/tiles.step\" > \"$3/said\" && mv \"$3/said\" \"$3/tiles.step\"\n\
             export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\n\
             exec {quoted} --exact {NAME} --nocapture",
            crate::tiles::SAYS
        ),
    );
    leaving(&served_socket(&root, &world));
    let store = Memory::default();
    let deploy = Deploy {
        store: &store,
        root: &root,
        world,
        canary: Canary {
            window: Duration::from_millis(300),
            start_within: Duration::from_secs(20),
            answer_within: Duration::from_secs(1),
            every: Duration::from_millis(100),
        },
        window: 2,
        leave_asleep: false,
    };
    let mut served = None;
    let done = deploy.turn(
        Form::Blocks,
        &build,
        1 << 30,
        &mut Later(state.clone()),
        &mut Probe::Ask(0),
        &mut |line| {
            println!("{line}");
            if line.starts_with("serving again after ") {
                served = Some(Step::read(&state).unwrap().unwrap().state);
            }
        },
    );
    println!("{done:?}");
    let served = served.expect("it says when the world serves again");
    assert_ne!(served, State::Asked, "by the process that leaves");
    assert!(done.unwrap().starts_with("Turned. "));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9726: a copy on the world's own disk leaves [`ROOM_LEFT`] free there. On another one, as `worldd entries take`'s
/// temporary folder may be, the copy alone has to fit: on a small disk in memory that room is never there.
#[test]
fn i9726_a_copy_on_another_disk_than_the_worlds_only_has_to_fit() {
    use std::os::unix::fs::MetadataExt as _;
    let own = format!("room-{}", std::process::id());
    let root = std::env::temp_dir().join(&own);
    let _ = std::fs::remove_dir_all(&root);
    let (state, here) = (root.join("w"), root.join("copy"));
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&here).unwrap();
    // A world (one hole) for which the disk under `scratch` has room, with half of `ROOM_LEFT` beside it at most.
    let room = |scratch: &Path| {
        let s = rustix::fs::statvfs(scratch).unwrap();
        let free = s.f_bavail * s.f_frsize;
        let hole = std::fs::File::create(state.join("library")).unwrap();
        hole.set_len(free - (free / 2).min(ROOM_LEFT / 2)).unwrap();
        room_for(&state, scratch, &state.join("entries"))
    };
    let why = room(&here).unwrap_err();
    let at = format!("to {} and {ROOM_LEFT} to leave free", here.display());
    assert!(why.starts_with("no-room: ") && why.contains(&at), "{why}");
    // Linux's disk in memory, where there is one.
    let disk = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
    let memory = Path::new("/dev/shm");
    if disk(memory).is_some_and(|d| Some(d) != disk(&state)) {
        let there = memory.join(&own);
        std::fs::create_dir_all(&there).unwrap();
        let fits = room(&there);
        let _ = std::fs::remove_dir_all(&there);
        assert_eq!(fits, Ok(()));
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// #6586 A1: with `leave_asleep`, a sleeper gets the new pin and the release's entries and is not restarted
/// (`MovedAsleep`), and a rollback of it pins it back and starts nothing. Without the flag a sleeper is restarted,
/// and with it an awake world (one an alarm started after the swap too) is restarted as before.
#[test]
fn a_sleeper_is_moved_asleep_and_an_awake_world_restarted() {
    use directoryd::directory::store::Memory;
    use std::os::unix::fs::PermissionsExt;
    /// A unit that counts its restarts; each fails, so the deploy stops there (the watch is not this test's).
    struct Stand {
        asleep: bool,
        restarts: usize,
    }
    impl Unit for Stand {
        fn restart(&mut self) -> Result<(), String> {
            self.restarts += 1;
            Err("stand-in: restarted".into())
        }
        fn asleep(&mut self) -> bool {
            self.asleep
        }
    }
    let root = std::env::temp_dir().join(format!("sl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let world = World {
        lineage: [7; 16],
        zone: Id::new(Scope([8; 16]), 1).unwrap(),
    };
    let state = state_path(&root, &world);
    std::fs::create_dir_all(&state).unwrap();
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
        .unwrap();
    log.wait_durable(1).unwrap();
    drop(log.close());
    let (old, new) = (crate::build_hash(b"old"), crate::build_hash(b"new"));
    // The new build: the catch-up test's fake world (no intents to answer here); both name their schemas.
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    let schemas = "[ \"$1\" != schemas ] || { printf 'reads s\\nwrites s\\n'; exit 0; }";
    for (b, body) in [
        (&old, String::new()),
        (
            &new,
            format!(
                "export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\nexec {quoted} --exact {NAME} --nocapture"
            ),
        ),
    ] {
        let path = build_path(&root, b);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("#!/bin/sh\n{schemas}\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let store = Memory::default();
    let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).ok();
    // The world on the old build and its own entries, the release's staged.
    let reset = || {
        set_pin(&store, &world, &old).unwrap();
        for d in ["entries", ENTRIES_NEXT, ENTRIES_BEFORE] {
            let _ = std::fs::remove_dir_all(state.join(d));
        }
        for (d, text) in [("entries", "old"), (ENTRIES_NEXT, "new")] {
            std::fs::create_dir_all(state.join(d)).unwrap();
            std::fs::write(state.join(d).join("a.json"), text).unwrap();
        }
    };
    let deploy = |leave_asleep| Deploy {
        store: &store,
        root: &root,
        world,
        canary: Canary {
            window: Duration::from_secs(1),
            start_within: Duration::from_secs(5),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        },
        window: 2,
        leave_asleep,
    };
    let pinned = || pin(&store, &root, &world).unwrap().0;

    // Asleep, with the flag: pinned, the entries swapped, nothing started.
    reset();
    let mut unit = Stand {
        asleep: true,
        restarts: 0,
    };
    let (ended, tl, r) = deploy(true).run(&new, &mut unit, &mut Probe::Ask(0));
    assert_eq!(ended, Ended::MovedAsleep, "{tl:?}");
    assert!(r.is_some(), "rehearsed as any world");
    assert_eq!(unit.restarts, 0);
    assert_eq!(pinned(), new);
    assert_eq!(
        (read("entries"), read(ENTRIES_BEFORE)),
        (Some("new".into()), Some("old".into()))
    );
    assert!(
        kept_served(&state, &to_hex(&old)) && !kept_served(&state, &to_hex(&new)),
        "the set kept is recorded as the one the old build served (#9512)"
    );
    assert!(
        tl.0.iter().any(|(_, s)| s.starts_with("moved asleep")),
        "{tl:?}"
    );
    // Its rollback: pinned back, still nothing started.
    let mut notes = Vec::new();
    deploy(true)
        .roll_back(&old, &new, false, &mut unit, &mut Probe::Ask(0), &mut |s| {
            notes.push(s)
        })
        .unwrap();
    assert_eq!((pinned(), unit.restarts), (old.clone(), 0), "{notes:?}");

    // Asleep, without the flag (the release's canary): restarted as today.
    reset();
    // What the release's stage listed as held (#7412) goes with the release's entries (#9512).
    std::fs::write(state.join(ENTRIES_HELD), "{\"held\":[],\"pinned\":1}\n").unwrap();
    let (ended, tl, _) = deploy(false).run(&new, &mut unit, &mut Probe::Ask(0));
    assert!(
        matches!(ended, Ended::NotDeployed { .. }),
        "{ended:?} {tl:?}"
    );
    assert_eq!(unit.restarts, 1);
    assert_eq!(
        read("entries"),
        Some("old".into()),
        "not restarted onto them"
    );
    assert!(!state.join(ENTRIES_HELD).exists(), "{tl:?}");
    assert!(
        tl.0.iter()
            .any(|(_, s)| s.starts_with("entries: entries.held removed")),
        "{tl:?}"
    );

    // Awake with the flag, or started by an alarm before the deploy asked: restarted as today.
    reset();
    unit.asleep = false;
    let (ended, tl, _) = deploy(true).run(&new, &mut unit, &mut Probe::Ask(0));
    assert!(
        matches!(ended, Ended::NotDeployed { .. }),
        "{ended:?} {tl:?}"
    );
    assert_eq!(unit.restarts, 2);
    let _ = std::fs::remove_dir_all(&root);
}

/// `systemctl show`'s two properties, as `sleep-rollout.sh`'s `state` reads them.
#[test]
fn asleep_is_inactive_with_last_exit_75() {
    assert!(asleep_shown("ActiveState=inactive\nExecMainStatus=75\n"));
    assert!(asleep_shown("ExecMainStatus=75\nActiveState=inactive\n"));
    assert!(!asleep_shown("ActiveState=active\nExecMainStatus=75\n"));
    assert!(!asleep_shown("ActiveState=activating\nExecMainStatus=75\n"));
    assert!(!asleep_shown("ActiveState=inactive\nExecMainStatus=0\n"));
    assert!(!asleep_shown("ActiveState=failed\nExecMainStatus=1\n"));
    assert!(!asleep_shown(""));
}

/// The restart's swap: the release's entries in, the world's own kept beside them, and back.
#[test]
fn the_release_s_entries_swap_in_and_back_whole() {
    let state = std::env::temp_dir().join(format!("swap-entries-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).unwrap();
    for (d, text) in [
        ("entries", "old"),
        (ENTRIES_BEFORE, "older"),
        (ENTRIES_NEXT, "new"),
    ] {
        std::fs::create_dir_all(state.join(d)).unwrap();
        std::fs::write(state.join(d).join("a.json"), text).unwrap();
    }
    swap_entries(&state, true).unwrap();
    assert_eq!(
        (read("entries"), read(ENTRIES_BEFORE)),
        ("new".into(), "old".into())
    );
    assert!(!state.join(ENTRIES_NEXT).exists());
    swap_entries(&state, false).unwrap();
    assert_eq!(
        (read("entries"), read(ENTRIES_NEXT)),
        ("old".into(), "new".into())
    );
    assert!(!state.join(ENTRIES_BEFORE).exists());
    // Nothing to swap in: the second rename fails, and the first is undone.
    std::fs::remove_dir_all(state.join(ENTRIES_NEXT)).unwrap();
    assert!(swap_entries(&state, true).is_err());
    assert_eq!(read("entries"), "old", "never left without entries");
    let _ = std::fs::remove_dir_all(&state);
}

/// #9483: at every step of a swap, forward or back, what a deploy killed there leaves is a whole `entries/`: the set
/// it had until the exchange, the other from then on. A second step that fails is undone, and a file system with no
/// exchange ends each way as one with it.
#[test]
fn i9483_a_deploy_killed_as_it_swaps_leaves_whole_entries() {
    type By<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;
    let state = std::env::temp_dir().join(format!("swap-killed-{}", std::process::id()));
    let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).ok();
    let write = |d: &str, text: &str| {
        std::fs::create_dir_all(state.join(d)).unwrap();
        std::fs::write(state.join(d).join("a.json"), text).unwrap();
    };
    let none = |_: &Path, _: &Path| -> std::io::Result<()> {
        Err(std::io::Error::from(rustix::io::Errno::INVAL))
    };
    for (how, by) in [("exchange", &exchange as By), ("renames", &none as By)] {
        let _ = std::fs::remove_dir_all(&state);
        write("entries", "old");
        write(ENTRIES_BEFORE, "older");
        write(ENTRIES_NEXT, "new");
        for (forward, was, is) in [(true, "old", "new"), (false, "new", "old")] {
            let mut steps = Vec::new();
            swap_by(&state, forward, by, &mut |step| {
                let want = match step {
                    "cleared" | "noted" => Some(was),
                    "out" => None,
                    _ => Some(is),
                };
                assert_eq!(read("entries").as_deref(), want, "{how}: {step}");
                steps.push(step.to_owned());
            })
            .unwrap();
            assert_eq!(steps.last().map(String::as_str), Some("named"));
            assert_eq!(steps.contains(&"exchanged".to_owned()), how == "exchange");
            let (kept, gone) = match forward {
                true => (ENTRIES_BEFORE, ENTRIES_NEXT),
                false => (ENTRIES_NEXT, ENTRIES_BEFORE),
            };
            assert_eq!((read(kept).as_deref(), read(gone)), (Some(was), None));
        }
        // Back with the released set's name taken: the swap fails, and the world has what it had.
        write(ENTRIES_BEFORE, "older");
        assert!(swap_by(&state, false, by, &mut |_| {}).is_err(), "{how}");
        assert_eq!(read("entries").as_deref(), Some("old"), "{how}");
        assert_eq!(read(ENTRIES_BEFORE).as_deref(), Some("older"), "{how}");
        assert!(!state.join(ENTRIES_SWAPPING).exists(), "{how}: undone");
    }
    let _ = std::fs::remove_dir_all(&state);
}

/// #9483: a deploy killed at each step of its swap, then the swap again, forward and then back: the release's set
/// goes in and the world's own comes back, whether the world's build keeps the digest of what it served or not. The
/// set another release stages after the kill goes in with the world's own still the one kept, when the world was
/// never started on the first. Folders no killed swap leaves are refused by name, and nothing is moved.
#[test]
fn i9483_a_swap_killed_at_any_step_is_finished_by_the_next() {
    type By<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;
    let state = std::env::temp_dir().join(format!("swap-again-{}", std::process::id()));
    let read = |d: &str| std::fs::read_to_string(state.join(d).join("a.json")).ok();
    let write = |d: &str, text: &str| {
        std::fs::create_dir_all(state.join(d)).unwrap();
        std::fs::write(state.join(d).join("a.json"), text).unwrap();
    };
    let sets = || (read("entries"), read(ENTRIES_BEFORE), read(ENTRIES_NEXT));
    let are = |live: &str, before: Option<&str>, next: Option<&str>| {
        let own = |s: Option<&str>| s.map(str::to_owned);
        (own(Some(live)), own(before), own(next))
    };
    let none = |_: &Path, _: &Path| -> std::io::Result<()> {
        Err(std::io::Error::from(rustix::io::Errno::INVAL))
    };
    let killed = |by: By, served: bool, step: &str| {
        let _ = std::fs::remove_dir_all(&state);
        write("entries", "old");
        write(ENTRIES_BEFORE, "older");
        write(ENTRIES_NEXT, "new");
        if served {
            let d = entries_digest(&state.join("entries")).unwrap();
            write_whole(&state, ENTRIES_SERVED, &d).unwrap();
        }
        let mut stop = |at: &str| {
            if at == step {
                std::panic::resume_unwind(Box::new(()));
            }
        };
        let run = std::panic::AssertUnwindSafe(|| swap_by(&state, true, by, &mut stop));
        assert!(std::panic::catch_unwind(run).is_err(), "killed at {step}");
    };
    let (one, two) = (&exchange as By, &none as By);
    for (by, step) in [
        (one, "cleared"),
        (one, "noted"),
        (one, "exchanged"),
        (one, "named"),
        (two, "noted"),
        (two, "out"),
        (two, "named"),
    ] {
        for served in [false, true] {
            let case = format!("killed at {step}, digest kept: {served}");
            killed(by, served, step);
            swap_by(&state, true, by, &mut |_| {}).unwrap();
            assert_eq!(
                sets(),
                are("new", Some("old"), None),
                "{case}, then forward"
            );
            assert!(!state.join(ENTRIES_SWAPPING).exists(), "{case}");
            swap_by(&state, false, by, &mut |_| {}).unwrap();
            assert_eq!(sets(), are("old", None, Some("new")), "{case}, then back");
        }
    }
    // Another release stages its set after the kill, as a stage does: what the kill left is settled first.
    killed(one, true, "exchanged");
    let forward = |unserved| {
        Some(Settled {
            forward: true,
            unserved,
        })
    };
    assert_eq!(settle_entries(&state), Ok(forward(true)));
    assert_eq!(sets(), are("new", Some("old"), None));
    write(ENTRIES_NEXT, "newer");
    swap_entries(&state, true).unwrap();
    assert_eq!(sets(), are("newer", Some("old"), None));
    // Started on the first set since: that one is the world's own now.
    killed(one, true, "exchanged");
    let d = entries_digest(&state.join("entries")).unwrap();
    write_whole(&state, ENTRIES_SERVED, &d).unwrap();
    assert_eq!(settle_entries(&state), Ok(forward(false)));
    write(ENTRIES_NEXT, "newer");
    swap_entries(&state, true).unwrap();
    assert_eq!(sets(), are("newer", Some("new"), None));
    // Killed on the way back, from a build that kept its digest to one that keeps none: the stage that settles it
    // removes the set it finds and stages another, which goes in.
    killed(one, false, "named");
    let d = entries_digest(&state.join("entries")).unwrap();
    write_whole(&state, ENTRIES_SERVED, &d).unwrap();
    let mut stop = |at: &str| {
        if at == "exchanged" {
            std::panic::resume_unwind(Box::new(()));
        }
    };
    let back = std::panic::AssertUnwindSafe(|| swap_by(&state, false, one, &mut stop));
    assert!(std::panic::catch_unwind(back).is_err());
    let settled = settle_entries(&state).unwrap().unwrap();
    assert_eq!((settled.forward, settled.unserved), (false, false));
    assert_eq!(sets(), are("old", None, Some("new")));
    std::fs::remove_dir_all(state.join(ENTRIES_NEXT)).unwrap();
    write(ENTRIES_NEXT, "newer");
    swap_entries(&state, true).unwrap();
    assert_eq!(sets(), are("newer", Some("old"), None));
    // Neither set is the one the note names.
    killed(one, true, "exchanged");
    write(ENTRIES_NEXT, "changed");
    let why = settle_entries(&state).unwrap_err();
    assert!(why.starts_with("entries.swap-unsettled: "), "{why}");
    let why = swap_entries(&state, true).unwrap_err().to_string();
    assert!(why.starts_with("entries.swap-unsettled: "), "{why}");
    assert_eq!(sets(), are("new", None, Some("changed")));
    let _ = std::fs::remove_dir_all(&state);
}

/// 0.136.0's move: 1dad restarted on the new build catching up two quiet hours, and the live watch's first operator
/// act had a tick's 2 s (`canary.unanswered: operator act`); the old build, restarted from the new one's records,
/// had nothing to catch up. A world that answers its first ask only after catching up, and that ask expired, is
/// watched healthy; one that never answers still fails.
#[test]
fn a_watch_waits_out_a_restarted_worlds_catch_up_and_fails_a_silent_one() {
    let dir = std::env::temp_dir().join(format!("catch-up-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let c = Canary {
        window: Duration::from_millis(600),
        start_within: Duration::from_secs(5),
        answer_within: Duration::from_millis(200),
        every: Duration::from_millis(100),
    };
    // A world that catches up for `delay` ms, then answers asks; its first ask expired in the catch-up.
    let world = |sock: PathBuf, delay: Option<u64>| {
        let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let Some(ms) = delay else {
                std::thread::sleep(Duration::from_secs(8));
                return;
            };
            std::thread::sleep(Duration::from_millis(ms));
            let mut expire = true;
            while let Ok(frame) = read_or_closed(&mut s, Duration::from_secs(10)) {
                let Value::Map(m) = decode(&frame).unwrap().value else {
                    panic!("a map")
                };
                let n = m[&wire::ASK].clone();
                let answer = if std::mem::take(&mut expire) {
                    Value::Map(BTreeMap::from([
                        (wire::ASK, n),
                        (
                            wire::REFUSED,
                            Value::Text(Name::new("intent.expired").unwrap()),
                        ),
                    ]))
                } else {
                    Value::Map(BTreeMap::from([
                        (1, Value::Uint(1)),
                        (wire::ASK, n),
                        (wire::IDS, Value::Array(vec![Value::Bytes(vec![1])])),
                    ]))
                };
                if !send(&mut s, &encode(&answer).unwrap()) {
                    return;
                }
            }
        })
    };
    let sock = dir.join("late.sock");
    let t = world(sock.clone(), Some(1500));
    watch(&sock, &c, &mut Probe::Ask(0), false).expect("healthy once caught up");
    drop(t);
    let sock = dir.join("silent.sock");
    let _t = world(sock.clone(), None);
    assert!(
        watch(&sock, &c, &mut Probe::Ask(0), false).is_err(),
        "a world that never answers still fails"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a2_the_wait_serves_a_late_world_within_its_bound_and_fails_a_hung_one_at_it() {
    let dir = std::env::temp_dir().join(format!("4013-wait-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("w.sock");
    let _ = std::fs::remove_file(&sock);
    // A world that serves after 1.5 s: reached under a 3 s bound, where a 1 s bound would have failed it.
    let late = sock.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        std::os::unix::net::UnixListener::bind(&late).unwrap()
    });
    assert!(connect(&sock, Duration::from_secs(1)).is_none());
    assert!(connect(&sock, Duration::from_secs(3)).is_some());
    let listener = t.join().unwrap();
    // A world that never serves fails at its bound, not before and not much after.
    drop(listener);
    std::fs::remove_file(&sock).unwrap();
    let t0 = Instant::now();
    assert!(connect(&sock, Duration::from_millis(800)).is_none());
    let took = t0.elapsed();
    assert!(
        took >= Duration::from_millis(800) && took < Duration::from_millis(1500),
        "{took:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A build at `<root>/builds/<its hash>/worldd`: the shell script `text` after a `schemas` that reads and writes
/// one schema.
fn planted(root: &Path, name: &[u8], text: &str) -> Vec<u8> {
    let schemas = "if [ \"$1\" = schemas ]; then echo 'reads s1'; echo 'writes s1'; exit 0; fi";
    scripted(root, name, &format!("{schemas}\n{text}"))
}

/// A build named `name` that is the script `text`, which answers `schemas` itself.
fn scripted(root: &Path, name: &[u8], text: &str) -> Vec<u8> {
    use std::os::unix::fs::PermissionsExt;
    let hash = crate::build_hash(name);
    let build = build_path(root, &hash);
    std::fs::create_dir_all(build.parent().unwrap()).unwrap();
    std::fs::write(&build, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(&build, std::fs::Permissions::from_mode(0o755)).unwrap();
    hash
}

/// The script of an old build: it has no `entries` command for the question, and its start says of every entry
/// with a `newer` section what a build that does not read a section says, then serves (the catch-up test's fake).
fn old_script() -> String {
    let exe = std::env::current_exe().unwrap();
    let quoted = format!("'{}'", exe.to_string_lossy().replace('\'', "'\\''"));
    format!(
        "if [ \"$1\" = entries ]; then echo usage >&2; exit 2; fi\n\
         for f in \"$3\"/entries/*.json; do\n\
           if grep -q newer \"$f\"; then\n\
             echo \"worldd: entry test:$(basename \"$f\" .json)@1220ab is left out of the kinds acts read their \
         fields from: entry-section-not-read: newer\" >&2\n\
           fi\n\
         done\n\
         export {CHILD}=\"$5\" SOULS_REHEARSAL_DELAY_MS=0\n\
         exec {quoted} --exact {NAME} --nocapture"
    )
}

/// #9512: the old build is asked which entries it leaves out by starting it on a scratch copy, with the world's
/// entries or a set in their place; the world's folder is only read. A build with the command answers by it, with
/// no start. One that never serves is given up at the limit, by name.
#[test]
fn i9512_a_build_is_asked_which_entries_it_leaves_out() {
    let root = std::env::temp_dir().join(format!("lo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let state = root.join("w");
    let write = |d: &str, name: &str, text: &str| {
        std::fs::create_dir_all(state.join(d)).unwrap();
        std::fs::write(state.join(d).join(name), text).unwrap();
    };
    write("entries", "a.json", "a newer");
    write("entries", "b.json", "b");
    write("mix", "a.json", "a");
    write("mix", "b.json", "b");
    let (mut log, _) = Log::open(FileStore::open(&log_path(&state)).unwrap(), 1).unwrap();
    log.append(encode(&Value::Map(BTreeMap::new())).unwrap())
        .unwrap();
    log.wait_durable(1).unwrap();
    drop(log.close());
    let served = std::fs::read(log_path(&state)).unwrap();
    let old = build_path(&root, &planted(&root, b"old", &old_script()));
    let (scratch, within) = (root.join("s"), Duration::from_secs(20));
    let left = left_out(&old, &state, &scratch, None, within).expect("asked by its start");
    let why = "entry-section-not-read: newer".to_owned();
    assert_eq!(left, BTreeMap::from([("test:a".to_owned(), why)]));
    let mix = state.join("mix");
    let left = left_out(&old, &state, &scratch, Some(&mix), within).expect("asked again");
    assert!(left.is_empty(), "with the mix: {left:?}");
    assert_eq!(std::fs::read(log_path(&state)).unwrap(), served);
    assert_eq!(
        std::fs::read_to_string(state.join("entries/a.json")).unwrap(),
        "a newer"
    );
    // A world whose log was compacted is asked as any other (#9726).
    std::fs::remove_file(log_path(&state)).unwrap();
    compacted_log(&state, 5, 9);
    let left = left_out(&old, &state, &scratch, None, within).expect("asked, compacted");
    assert_eq!(left.len(), 1, "{left:?}");
    // A build that has the command: no start (this one has none to give).
    let new = planted(
        &root,
        b"new",
        "if [ \"$2\" = unread ]; then echo 'unread test:c: entry-value: x'; echo 'entries-unread 1'; exit 0; fi\n\
         exit 9",
    );
    let left = left_out(&build_path(&root, &new), &state, &scratch, None, within).unwrap();
    let why = "entry-value: x".to_owned();
    assert_eq!(left, BTreeMap::from([("test:c".to_owned(), why)]));
    assert!(
        !asked(&build_path(&root, &new), &state, &scratch, None, within)
            .unwrap()
            .fits
    );
    // One that says it starts a world made from a template with the entries it has (#10234).
    let knows = planted(
        &root,
        b"knows",
        "echo 'unread test:c: x'; echo 'entries-fit'; echo 'entries-unread 1'",
    );
    let said = asked(&build_path(&root, &knows), &state, &scratch, None, within).unwrap();
    assert!(said.fits && said.left_out.len() == 1, "{said:?}");
    // One that ends before it serves is not waited for, and what it said is told (#10234).
    let ends = planted(
        &root,
        b"ends",
        "if [ \"$1\" = entries ]; then exit 2; fi\necho 'worldd: stand-in: refused' >&2; exit 3",
    );
    let t0 = Instant::now();
    let why = asked(&build_path(&root, &ends), &state, &scratch, None, within).unwrap_err();
    assert!(
        why.starts_with("entries.unasked: ") && why.contains("it ended, exit status: 3"),
        "{why}"
    );
    assert!(why.contains("stand-in: refused"), "{why}");
    assert!(t0.elapsed() < Duration::from_secs(10), "{:?}", t0.elapsed());
    // One whose start never serves: given up at the limit.
    let hung = planted(
        &root,
        b"hung",
        "if [ \"$1\" = entries ]; then exit 2; fi\nexec sleep 30",
    );
    let t0 = Instant::now();
    let why = left_out(
        &build_path(&root, &hung),
        &state,
        &scratch,
        None,
        Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(why.starts_with("entries.unasked: "), "{why}");
    assert!(t0.elapsed() < Duration::from_secs(10), "{:?}", t0.elapsed());
    let _ = std::fs::remove_dir_all(&root);
}

/// #9512: a rollback puts back the entries the old build cannot read. The build being left stages the mix
/// (`worldd entries back`; a stand-in here: the real one is `worldd`'s test) and the rollback swaps it in between the
/// pin and the restart, the release's set kept; a sleeper gets both and is not started. A build from before the
/// command, a check that does not come back within its limit, and a world never started on the release's set: the
/// rollback is done each time, and says what became of the entries. A kill at each step of placing and swapping the
/// mix leaves `entries/` one whole set.
#[test]
fn i9512_a_rollback_swaps_in_the_entries_put_back_for_the_old_build() {
    use directoryd::directory::store::Memory;
    struct Asleep(usize);
    impl Unit for Asleep {
        fn restart(&mut self) -> Result<(), String> {
            self.0 += 1;
            Err("stand-in: restarted".into())
        }
        fn asleep(&mut self) -> bool {
            true
        }
    }
    let root = std::env::temp_dir().join(format!("rb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let world = World {
        lineage: [9; 16],
        zone: Id::new(Scope([9; 16]), 1).unwrap(),
    };
    let state = state_path(&root, &world);
    let read = |d: &str, f: &str| std::fs::read_to_string(state.join(d).join(f)).ok();
    let write = |d: &str, f: &str, text: &str| {
        std::fs::create_dir_all(state.join(d)).unwrap();
        std::fs::write(state.join(d).join(f), text).unwrap();
    };
    // The release's set in, the world's own kept: `a` has a section the old build does not read, `c` it reads.
    let released = || {
        let _ = std::fs::remove_dir_all(&state);
        write("entries", "a.json", "a newer");
        write("entries", "c.json", "c changed");
        write(ENTRIES_BEFORE, "a.json", "a");
        write(ENTRIES_BEFORE, "c.json", "c");
        // What the release's stage listed as held (#7412).
        write("", ENTRIES_HELD, "{\"held\":[],\"pinned\":1}\n");
    };
    let held = || state.join(ENTRIES_HELD).exists();
    let old = planted(&root, b"old", &old_script());
    // The build being left: asked for the mix, it takes `a` from the set before (slowly, or not at all, by a file
    // in the world's folder).
    let new = planted(
        &root,
        b"new",
        "[ \"$2\" = back ] || exit 2\n\
         d=\"$4\"\n\
         if [ -f \"$d/slow\" ]; then sleep 30; fi\n\
         if [ -f \"$d/fails\" ]; then echo 'entries: w: not put back: stand-in'; exit 3; fi\n\
         if [ -f \"$d/stuck\" ]; then echo 'refused: entries.made-not-ready: w: stand-in'; exit 4; fi\n\
         rm -rf \"$d/entries.back\" \"$d/entries.next\"\n\
         cp -R \"$d/entries\" \"$d/entries.back\"\n\
         cp \"$d/entries.before/a.json\" \"$d/entries.back/a.json\"\n\
         if [ -f \"$d/hangs\" ]; then sleep 30; fi\n\
         echo 'entries: w: put back test:a 1..2 (from entries.before)'",
    );
    let before = planted(&root, b"before-9512", "exit 2");
    let store = Memory::default();
    let d = Deploy {
        store: &store,
        root: &root,
        world,
        canary: Canary {
            window: Duration::from_secs(1),
            start_within: Duration::from_secs(5),
            answer_within: Duration::from_millis(200),
            every: Duration::from_millis(100),
        },
        window: 2,
        leave_asleep: true,
    };
    let tried = |from: &[u8], within: u64| {
        set_pin(&store, &world, from).unwrap();
        let (mut unit, mut said) = (Asleep(0), Vec::new());
        let how = Back {
            kinds: None,
            within: Duration::from_secs(within),
        };
        let t0 = Instant::now();
        let went = d.roll_back_with(
            &old,
            from,
            true,
            Some(how),
            &mut unit,
            &mut Probe::Ask(0),
            &mut |s| said.push(s),
        );
        assert_eq!(unit.0, 0, "a sleeper is not started");
        println!("{said:#?}");
        let pinned = pin(&store, &root, &world).unwrap().0;
        (went, pinned, said.join("\n"), t0.elapsed())
    };
    let back = |from: &[u8], within: u64| {
        let (went, pinned, said, took) = tried(from, within);
        went.expect("this world's entries refuse no rollback");
        assert_eq!(pinned, old, "pinned back");
        (said, took)
    };
    let sets = || {
        (
            read("entries", "a.json"),
            read("entries", "c.json"),
            read(ENTRIES_NEXT, "a.json"),
            read(ENTRIES_BEFORE, "a.json"),
        )
    };
    let are = |a: &str, c: &str, next: Option<&str>, before: Option<&str>| {
        let own = |s: &str| Some(s.to_owned());
        (own(a), own(c), next.and_then(own), before.and_then(own))
    };
    // A build from before the command, as every rollback until now: the old build is left what it cannot read.
    released();
    let (said, _) = back(&before, 20);
    assert!(
        said.contains("entries: not put back: the build being left has no"),
        "{said}"
    );
    assert_eq!(sets(), are("a newer", "c changed", None, Some("a")));
    assert!(held(), "nothing put back: the list stands");
    // The put-back: `a` is the earlier entry again, `c` stays the release's, and the release's set is kept. The
    // release's list of kinds held goes with it.
    released();
    let (said, _) = back(&new, 20);
    assert!(said.contains("put back test:a"), "{said}");
    assert!(said.contains("entries: swapped in"), "{said}");
    assert!(said.contains("entries: entries.held removed"), "{said}");
    assert!(!held(), "the list of the release the world left");
    assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
    assert!(!state.join(ENTRIES_BACK).exists() && !state.join(ENTRIES_SWAPPING).exists());
    assert!(!state.join(ROLLBACK_PENDING).exists());
    // The check fails, or does not come back within its limit: the code goes back, the entries stay, and it says so.
    released();
    write("", "fails", "");
    let (said, _) = back(&new, 20);
    assert!(said.contains("not put back: stand-in"), "{said}");
    assert!(
        said.contains("entries: not put back: the check ended 3"),
        "{said}"
    );
    assert!(held() && !said.contains("entries.held removed"), "{said}");
    assert_eq!(sets(), are("a newer", "c changed", None, Some("a")));
    released();
    write("", "slow", "");
    let (said, took) = back(&new, 1);
    assert!(said.contains("did not end within 1 s"), "{said}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    assert_eq!(sets(), are("a newer", "c changed", None, Some("a")));
    // A check that had its set ready and then does not come back, as one that waits for the old build: that set goes
    // in (#10234).
    released();
    write("", "hangs", "");
    let (said, took) = back(&new, 1);
    assert!(
        said.contains("did not end within 1 s: the set it had ready by then goes in"),
        "{said}"
    );
    assert!(took < Duration::from_secs(10), "{took:?}");
    assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
    // A world made from a template, one of whose entries the release changed, with no set ready: an old build that did
    // not say it starts with the release's would not. The rollback is refused before its pin, by the word of the
    // build being left or, where it has none, by the world's folder, and nothing is said to have gone back.
    for (how, from, within) in [
        ("stuck", &new, 20),
        ("slow", &new, 1),
        ("no such command", &before, 20),
    ] {
        released();
        write("", how, "");
        write("entries.made", "a.json", "a");
        let (went, pinned, said, _) = tried(from, within);
        let why = went.expect_err(how);
        assert!(why.starts_with("entries.made-not-ready: "), "{how}: {why}");
        assert!(
            said.contains(&format!("rollback refused: {why}")) && !said.contains("asleep"),
            "{how}: {said}"
        );
        assert_eq!(&pinned, from, "{how}: still pinned");
        assert!(held() && !state.join(ROLLBACK_PENDING).exists(), "{how}");
        assert_eq!(
            sets(),
            are("a newer", "c changed", None, Some("a")),
            "{how}"
        );
    }
    // Not by the word that the old build starts with what the world has, nor where the entry it was made with is in.
    for (how, was) in [("fails", "a"), ("slow", "a newer")] {
        released();
        write("", how, "");
        write("entries.made", "a.json", was);
        let (said, _) = back(&new, if how == "slow" { 1 } else { 20 });
        assert!(said.contains("the code goes back as it is"), "{said}");
    }
    // A deploy killed as it swapped the release's set in, the world never started on it: its own set goes back whole.
    let _ = std::fs::remove_dir_all(&state);
    write("entries", "a.json", "a");
    write("entries", "c.json", "c");
    write(ENTRIES_NEXT, "a.json", "a newer");
    write(ENTRIES_NEXT, "c.json", "c changed");
    let served = entries_digest(&state.join("entries")).unwrap();
    write_whole(&state, ENTRIES_SERVED, &served).unwrap();
    write("", ENTRIES_HELD, "{\"held\":[],\"pinned\":1}\n");
    let killed = |forward: bool, step: &str| {
        let mut stop = |at: &str| {
            if at == step {
                std::panic::resume_unwind(Box::new(()));
            }
        };
        let run = std::panic::AssertUnwindSafe(|| swap_by(&state, forward, &exchange, &mut stop));
        assert!(std::panic::catch_unwind(run).is_err(), "killed at {step}");
    };
    killed(true, "exchanged");
    let (said, _) = back(&new, 20);
    assert!(
        said.contains("it was never started on the release's"),
        "{said}"
    );
    assert!(!held(), "the world's own put back whole: {said}");
    assert_eq!(sets(), are("a", "c", Some("a newer"), None));
    // A world moved asleep and never woken on the release's set: its own goes back whole, with no check.
    released();
    let kept = entries_digest(&state.join(ENTRIES_BEFORE)).unwrap();
    write_whole(&state, ENTRIES_SERVED, &kept).unwrap();
    note_kept(&state, &old, &new).unwrap();
    let (said, _) = back(&new, 20);
    assert!(
        said.contains("it was never started on the release's"),
        "{said}"
    );
    assert!(!said.contains("put back test:a"), "{said}");
    assert_eq!(sets(), are("a", "c", Some("a newer"), None));
    // Asleep through the old build's own release as well, and the one after it brought this world no entries: the
    // set kept is from before the old build, as its record says (or there is none). It does not go back whole;
    // the check decides by kind.
    for recorded in [true, false] {
        released();
        write_whole(&state, ENTRIES_SERVED, &kept).unwrap();
        if recorded {
            note_kept(&state, &before, &old).unwrap();
        }
        let (said, _) = back(&new, 20);
        assert!(
            !said.contains("it was never started on the release's"),
            "{said}"
        );
        assert!(said.contains("put back test:a"), "{said}");
        assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
    }
    // Killed right after the pin, the mix staged and not yet swapped in: the same rollback again finishes it, and
    // one from another build finds nothing to finish.
    released();
    set_pin(&store, &world, &new).unwrap();
    let mut stop = |s: String| {
        if s.starts_with("pinned back") {
            std::panic::resume_unwind(Box::new(()));
        }
    };
    let (mut unit, mut probe) = (Asleep(0), Probe::Ask(0));
    let how = Some(Back::default());
    let run = std::panic::AssertUnwindSafe(|| {
        d.roll_back_with(&old, &new, true, how, &mut unit, &mut probe, &mut stop)
    });
    assert!(
        std::panic::catch_unwind(run).is_err(),
        "killed after the pin"
    );
    assert_eq!(pin(&store, &root, &world).unwrap().0, old, "pinned back");
    assert_eq!(read("entries", "a.json").as_deref(), Some("a newer"));
    assert!(state.join(ENTRIES_BACK).is_dir(), "the mix is staged");
    let mut said = Vec::new();
    let other = d.finish_roll_back(&old, &before, &mut unit, &mut probe, &mut |s| said.push(s));
    assert!(other.is_none() && said.is_empty(), "another from: {said:?}");
    assert_eq!(read("entries", "a.json").as_deref(), Some("a newer"));
    d.finish_roll_back(&old, &new, &mut unit, &mut probe, &mut |s| said.push(s))
        .expect("the rollback that was killed")
        .expect("finished");
    assert!(said.join("\n").contains("entries: swapped in"), "{said:?}");
    assert_eq!(sets(), are("a", "c changed", Some("a newer"), None));
    assert!(!held(), "the rollback finished after a kill: {said:?}");
    assert!(!state.join(ROLLBACK_PENDING).exists() && !state.join(ENTRIES_BACK).exists());
    let again = d.finish_roll_back(&old, &new, &mut unit, &mut probe, &mut |s| said.push(s));
    assert!(again.is_none(), "nothing left to finish");
    // A note left by a kill after the swap was finished: the same command swaps nothing more, whatever the folder
    // holds by then.
    let ready = entries_digest(&state.join("entries")).unwrap();
    let note = format!("{} {} mix {ready}\n", to_hex(&new), to_hex(&old));
    write_whole(&state, ROLLBACK_PENDING, &note).unwrap();
    write(ENTRIES_BEFORE, "a.json", "another set");
    said.clear();
    d.finish_roll_back(&old, &new, &mut unit, &mut probe, &mut |s| said.push(s))
        .expect("the note")
        .expect("finished");
    assert!(said.join("\n").contains("entries: swapped in"), "{said:?}");
    assert_eq!(
        sets(),
        are("a", "c changed", Some("a newer"), Some("another set"))
    );
    // The record beside the kept set: it names the build that served it, and that very set.
    released();
    assert!(!kept_served(&state, &to_hex(&old)), "no record");
    note_kept(&state, &old, &new).unwrap();
    assert!(kept_served(&state, &to_hex(&old)));
    assert!(!kept_served(&state, &to_hex(&new)), "another build");
    write(ENTRIES_BEFORE, "a.json", "changed since");
    assert!(!kept_served(&state, &to_hex(&old)), "another set");
    // Killed once the mix has its name, and at each step of its swap: `entries/` is the release's set or the mix,
    // whole, and what the kill left is settled.
    for step in ["placed", "noted", "exchanged", "named"] {
        released();
        write(ENTRIES_BACK, "a.json", "a");
        write(ENTRIES_BACK, "c.json", "c changed");
        place_back(&state).unwrap();
        assert_eq!(
            sets(),
            are("a newer", "c changed", None, Some("a")),
            "{step}"
        );
        assert_eq!(read(ENTRIES_BEFORE, "c.json").as_deref(), Some("c changed"));
        if step != "placed" {
            killed(false, step);
            settle_entries(&state).expect("settled");
        }
        let whole = (read("entries", "a.json"), read("entries", "c.json"));
        let own = |s: &str| Some(s.to_owned());
        let release = (own("a newer"), own("c changed"));
        let mix = (own("a"), own("c changed"));
        assert!(whole == release || whole == mix, "{step}: {whole:?}");
        assert_eq!(
            whole == mix,
            matches!(step, "exchanged" | "named"),
            "{step}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
