//! A new world's first cut: what the world is made of. A large one is in a baseline alone, never in a part as well; a
//! small one is the first part, as it always was.

use super::*;

/// The entries that make things `from..from + n` under the zone, all at world time `at`, as one record.
fn things(h: &Header, from: u64, n: u64, at: i64) -> Vec<u8> {
    let made = (from..from + n).map(|seq| {
        let id = Id::new(Scope([75; 16]), seq + 1).unwrap();
        let mut e = w3e_create(h, seq, id, h.zone, Audience::Everyone);
        e.envelope.at = at;
        e
    });
    w3e_packet(h, made.collect())
}

/// Entry `seq`: the first thing's field set.
fn step(h: &Header, seq: u64, at: i64) -> Vec<u8> {
    let id = Id::new(Scope([75; 16]), 1).unwrap();
    let rest = Rest::new();
    let change = set(id, 40, Value::Uint(seq));
    let body = Body::Changes(vec![ChangeRec { change, rest }]);
    let mut e = w3e_effect(seq, id, Audience::Everyone, body);
    e.envelope.at = at;
    w3e_packet(h, vec![e])
}

fn nodes(state: &Value) -> usize {
    let Value::Map(m) = state else {
        panic!("a state")
    };
    let Some(Value::Array(rows)) = m.get(&2) else {
        panic!("its nodes")
    };
    rows.len()
}

type Files = Vec<(String, Vec<u8>)>;

fn parts(files: &Files) -> Vec<&str> {
    let names = files.iter().map(|(name, _)| name.as_str());
    names.filter(|n| n.parse::<u64>().is_ok()).collect()
}

fn bytes<'a>(files: &'a Files, name: &str) -> &'a [u8] {
    &files.iter().find(|(n, _)| n == name).expect("the file").1
}

fn current<S: ObjectStore>(w: &PublicWriter<S>) -> String {
    let dir = w.generation_dir();
    dir.file_name().unwrap().to_str().unwrap().to_owned()
}

#[test]
fn a_large_worlds_first_cut_is_in_a_baseline_and_in_no_part() {
    let h = header();
    let d = scratch("first-large");
    let store = directoryd::directory::store::Memory::default();
    let mut w = beside_writer(&d.join("views"), &d.join("spool"), &store, &h, 240);
    let empty = current(&w);
    assert!(nodes(w.public_player().state()) <= 1, "the root alone");
    // The world comes in two records of one moment, as an import does.
    w.push(0, &things(&h, 0, 700, 0)).unwrap();
    w.push(1, &things(&h, 700, 500, 0)).unwrap();
    w.flush().unwrap();
    let begun = current(&w);
    assert_ne!(begun, empty);
    let all = beside_generations(&w);
    assert_eq!(all.len(), 2, "the empty one and the world's");
    assert!(parts(&all[&empty]).is_empty() && parts(&all[&begun]).is_empty());
    let pointer = fs::read(w.dir.join(POINTER)).unwrap();
    assert_eq!(stream::Pointer::read(&pointer).unwrap().newest, None);
    let named = object_map(&pointer).unwrap();
    assert_eq!(
        named.get(&8).map(|v| match v {
            Value::Bytes(id) => replica::encode::to_hex(id),
            _ => panic!("a generation's id"),
        }),
        Some(begun.clone())
    );
    assert!(
        !named.contains_key(&9) && !named.contains_key(&10),
        "no hand-off: a page that had the empty world takes this one's baseline"
    );
    let mut reader = PublicPlayer::start(h.stored(), bytes(&all[&begun], "baseline")).unwrap();
    assert!(nodes(reader.state()) >= 1200, "the whole world");
    assert_eq!(reader.hash().unwrap(), w.public_player().hash().unwrap());
    // What comes next is a part, and a small one.
    w.push(2, &step(&h, 1200, 2_000_000)).unwrap();
    w.flush().unwrap();
    assert_eq!(current(&w), begun);
    let all = beside_generations(&w);
    assert_eq!(parts(&all[&begun]), ["0"]);
    let part = bytes(&all[&begun], "0");
    assert!(part.len() < 2_000, "{} bytes", part.len());
    reader.play(part).unwrap();
    assert_eq!(reader.hash().unwrap(), w.public_player().hash().unwrap());
    drop(w);
    fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_small_worlds_first_cut_is_its_first_part_as_before() {
    let h = header();
    let d = scratch("first-small");
    let store = directoryd::directory::store::Memory::default();
    let mut w = beside_writer(&d.join("views"), &d.join("spool"), &store, &h, 240);
    let empty = current(&w);
    w.push(0, &things(&h, 0, LARGE_FIRST_CUT as u64 - 1, 0))
        .unwrap();
    w.flush().unwrap();
    assert_eq!(current(&w), empty);
    let all = beside_generations(&w);
    assert_eq!(all.len(), 1);
    assert_eq!(parts(&all[&empty]), ["0"]);
    drop(w);
    fs::remove_dir_all(&d).unwrap();
}

/// A creator who puts a thousand things into a world in one act: open pages play it as a part and go on, also when it is
/// the first cut of a generation.
#[test]
fn many_things_put_into_a_world_that_is_there_are_a_part() {
    let h = header();
    let d = scratch("first-later");
    let store = directoryd::directory::store::Memory::default();
    let mut w = beside_writer(&d.join("views"), &d.join("spool"), &store, &h, 1);
    w.push(0, &things(&h, 0, 10, 0)).unwrap();
    w.flush().unwrap();
    let small = current(&w);
    assert_eq!(w.public_player().next(), 0, "a new generation, no part yet");
    let many = LARGE_FIRST_CUT as u64 + 200;
    w.push(1, &things(&h, 10, many, 2_000_000)).unwrap();
    w.flush().unwrap();
    assert_eq!(parts(&beside_generations(&w)[&small]), ["0"]);
    let pointer = object_map(&fs::read(w.dir.join(POINTER)).unwrap()).unwrap();
    assert!(pointer.contains_key(&10), "open pages cross over");
    drop(w);
    fs::remove_dir_all(&d).unwrap();
}

/// The world's start killed at every file it writes, syncs or names, on the stream's own thread (as a start reads its log)
/// and with the part writer's beside it: what the pointer names is there whole, and the start after it leaves the files
/// of one that was never killed.
#[test]
fn a_kill_at_a_large_first_cut_leaves_what_a_whole_start_does() {
    use directoryd::directory::store::Memory;
    let h = header();
    let d = scratch("first-kill");
    let records = [
        things(&h, 0, LARGE_FIRST_CUT as u64, 0),
        step(&h, 1000, 2_000_000),
        step(&h, 1001, 4_000_000),
    ];
    let take = |w: &mut PublicWriter<&Memory>| -> R<()> {
        for r in w.source_cursor()..records.len() as u64 {
            w.push(r, &records[r as usize])?;
            w.flush()?;
        }
        w.wait_written()
    };
    let reference = {
        let store = Memory::default();
        let mut w = beside_writer(&d.join("ref-views"), &d.join("ref-spool"), &store, &h, 240);
        take(&mut w).unwrap();
        (beside_generations(&w), current(&w))
    };
    assert_eq!(parts(&reference.0[&reference.1]), ["0", "1"]);
    let mut kills = [[0; 2]; 3];
    for (point, beside) in [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)] {
        for n in 1.. {
            let at = format!(
                "a kill at {}, the {n}th, beside {beside}",
                ["a writing", "a sync", "a name"][point]
            );
            let run = d.join(format!("{point}-{beside}-{n}"));
            let (views, spool) = (run.join("views"), run.join("spool"));
            let store = Memory::default();
            let mut out = beside_writer(&views, &spool, &store, &h, 240);
            let staged = [
                &crate::view_out::io::KILL_WRITE_AT,
                &crate::view_out::io::KILL_SYNC_AT,
                &crate::view_out::io::KILL_AT,
            ][point];
            staged.set(n);
            if beside == 1 {
                out.write_beside().unwrap();
            }
            let killed = take(&mut out).is_err();
            let dir = out.dir.clone();
            drop(out);
            staged.set(0);
            crate::view_out::io::KILLED.set(false);
            beside_shown_is_written(&dir, &at);
            if !killed {
                break;
            }
            kills[point][beside] += 1;
            let mut again = beside_writer(&views, &spool, &store, &h, 240);
            take(&mut again).unwrap();
            assert_eq!(current(&again), reference.1, "{at}");
            assert!(beside_generations(&again) == reference.0, "{at}: the files");
            drop(again);
            fs::remove_dir_all(&run).unwrap();
        }
    }
    println!("{kills:?} kills (a writing, a sync, a name; on the stream's thread, or beside it)");
    assert!(
        kills.iter().flatten().all(|k| *k >= 3),
        "all along the first cut: {kills:?}"
    );
    fs::remove_dir_all(&d).unwrap();
}
