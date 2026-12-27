//! A copied world whose ground is dug many times within one minute: the minute is kept, stays small, and plays as the
//! ground stood.

use super::*;
use archive::{WINDOW, seek};
use replica::history::DayIndex;

const DIGS: i64 = 200;
/// Its first dig; the others but the last follow in the same minute.
const FIRST: i64 = 60 * MINUTE;
/// The largest that stays in a bundle as its tiles, so nothing but the digs keeps the minute small.
const WIDE: i64 = 7;

/// Where dig `n` is, and how high it leaves the tile: each tenth undoes the one before it, each tenth from the fifth digs
/// the same tile once more.
fn dig(n: i64) -> (At, i32) {
    let of = |n: i64| ((n * 5) % (WIDE * 4) - 8, (n * 3) % (WIDE * 4) - 8);
    match n % 10 {
        1 => (of(n - 1), 0),
        5 => (of(n - 1), 900),
        _ => (of(n), 100 + n as i32),
    }
}

#[test]
fn a_copied_worlds_minute_of_two_hundred_digs_is_kept_and_plays_as_the_ground_stood() {
    let rows = ground(WIDE, WIDE);
    let mut fork = Fork::new("large-ground-dug", &rows);
    let (land, base) = (fork.land, fork.base.clone());
    let store = Memory::default();
    let mut a = Archiver::open_based(&store, PREFIX, &base).expect("opens");
    a.push(0, fork.world.head.clone()).expect("archives");
    let mut dug = Vec::new();
    // The last is in the minute after.
    for n in 0..=DIGS {
        let at = match n {
            DIGS => FIRST + WINDOW + 5_000_000,
            _ => FIRST + n * 290_000,
        };
        let (place, up) = dig(n);
        let change = fork.rows(vec![tile(place, up)]);
        let part = fork.part(at, change);
        a.push(n as u64 + 1, part).expect("archives");
        dug.push((at, place, up));
    }
    a.flush().expect("flushes");
    assert!(a.left_out().is_empty(), "every minute is kept");

    let day = store.get(&format!("{PREFIX}bundles/00000000/index"));
    let day = DayIndex::read(&day.expect("get").expect("a day").bytes).expect("reads");
    // A copied world's minutes count from its own first change.
    let (start, key, _) = day
        .bundles
        .iter()
        .rfind(|b| b.0 <= FIRST)
        .expect("the minute");
    assert!(dug[DIGS as usize - 1].0 < start + WINDOW && dug[DIGS as usize].0 >= start + WINDOW);
    let minute = store.get(key).expect("get").expect("there").bytes;
    let minute = bundle_body(&minute).expect("inflates").len();
    let whole = encode(&Value::Array(rows.clone())).expect("bytes").len();
    assert!(minute < 4 * whole, "{minute} bytes, a ground of {whole}");

    // Into its middle, on, back, and into the minute after.
    let header = fork.world.header.clone();
    let last = DIGS as usize;
    for n in [90, 91, 95, 40, 0, 1, last - 1, 5, last, 90] {
        let mut hill = by_place(&rows);
        for (_, place, up) in &dug[..=n] {
            hill.insert(*place, tile(*place, *up));
        }
        let at = dug[n].0 + 1_000;
        let state = seek(&store, PREFIX, &header, at).expect("a moment").state;
        let Value::Array(now) = &state.nodes[&land].fields[&TILES] else {
            panic!("its tiles")
        };
        assert!(by_place(now) == hill, "after dig {n}");
    }
    let _ = std::fs::remove_dir_all(&fork.dir);
}
