//! #11488: a joined build's crew brings a part to its place however it lies turned there. It comes turned as the part is
//! seated, and turns on the way only where the part has room to.
use super::parts_anywhere::{
    Beside, Came, Crew, Lies, PLANS, Plan, SHADE, USUAL, goes_up, goes_up_beside,
};

/// A row of three arches with a span between each two, the middle one facing the other way: neither a shade nor a rack.
const ARCADE: Plan = Plan {
    file: "../../v2/crates/worldd/tests/edit_served/parts_turned/arcade",
    hash: "25e8e5f38f7a81059e16ca1a6e450739ea63b6d3294e78cfdd7a03e10fc71757",
};

fn lay(parts: &[(&str, Lies)]) -> Vec<(String, Lies)> {
    let named = |(label, at): &(&str, Lies)| ((*label).to_owned(), *at);
    parts.iter().map(named).collect()
}

/// One arch of the shade alone, east of its place, lying at `yaw` thousandths of a degree, with `beside` about it.
fn one_arch(tag: &str, yaw: i64, beside: &Beside<'_>) -> Came {
    let lay = lay(&[("bent_a", (3_600, -1_500, yaw))]);
    goes_up_beside(tag, SHADE, &lay, &Crew::of(vec![USUAL; 5]), beside, 1)
}

/// The arch goes in from each of 24 turns, 15 degrees apart. Before, at 60 degrees or more from its seat no place near by
/// would do for its crew as it was turned: it stood with the arch for a minute and set it down again, every time.
#[test]
fn i11488_a_part_is_brought_to_its_place_however_it_lies_turned() {
    let next = std::sync::atomic::AtomicI64::new(0);
    let left = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|on| {
        for _ in 0..4 {
            on.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= 24 {
                        return;
                    }
                    let came = one_arch(&format!("turned-{k}"), k * 15_000, &Beside::default());
                    if came.set != 1 || came.after > 30 {
                        left.lock().unwrap().push((k * 15, came));
                    }
                }
            });
        }
    });
    let left = left.into_inner().unwrap();
    assert!(left.is_empty(), "{left:?}");
}

/// Stools stand in two rows along the way to the arch's place: between them it passes only turned as it is seated. Its
/// crew turns it before it comes in between.
#[test]
fn i11488_a_part_is_turned_where_there_is_room_for_it() {
    let row = |z: i64| (0..5).map(move |k| ("eden:stool", (400 + k * 600, -1_500 + z, 0)));
    let beside = Beside {
        things: row(-1_100).chain(row(1_100)).collect(),
        ..Beside::default()
    };
    let came = one_arch("turned-between", 90_000, &beside);
    assert_eq!(came.set, 1, "{came:?}");
}

/// Stools stand close about the arch, which lies across the only gap between them: nobody can turn it there. Its crew lays
/// it down again each time it has lifted it, once for each place it fits, and the build says that there is no way with it.
#[test]
fn i11488_a_part_with_no_room_to_turn_stays_and_the_build_says_why() {
    let side = |x: i64| (0..7).map(move |k| ("eden:stool", (x, -3_300 + k * 600, 0)));
    let end = |z: i64| [3_000, 3_600, 4_200].map(|x| ("eden:stool", (x, z, 0)));
    let things = (side(2_450).filter(|s| s.1.1 != -1_500))
        .chain(side(4_750))
        .chain(end(-3_900))
        .chain(end(900));
    let beside = Beside {
        things: things.collect(),
        ..Beside::default()
    };
    let came = one_arch("turned-shut-in", 90_000, &beside);
    assert_eq!(came.set, 0, "{came:?}");
    assert!(came.says.contains("carry-load-blocked"), "{came:?}");
    assert!(came.lifted == 2 && came.released == 2, "{came:?}");
}

/// Somebody stands where the arch would sweep round, and stays for a minute and a half: nobody turns it through them, and
/// it goes in once they have left.
#[test]
fn i11488_a_part_is_not_turned_through_somebody_who_stands_there() {
    let beside = Beside {
        souls: vec![(1_100, -2_500), (1_100, -500)],
        until: Some(90),
        ..Beside::default()
    };
    let came = one_arch("turned-somebody", 180_000, &beside);
    assert!(came.set == 1 && came.after >= 90, "{came:?}");
}

/// The arcade's three arches lie turned 60, 90 and 180 degrees from their seats, and all three go up.
#[test]
fn i11488_an_arcades_arches_go_up_from_parts_that_lie_turned() {
    let lay = lay(&[
        ("arch_1", (4_500, -4_000, 60_000)),
        ("arch_2", (5_000, 0, 270_000)),
        ("arch_3", (4_500, 4_500, 180_000)),
        ("span_1", (-4_000, -1_500, 0)),
        ("span_2", (-5_500, 3_000, 90_000)),
    ]);
    let came = goes_up("turned-arcade", ARCADE, &lay, &Crew::of(vec![USUAL; 6]), 3);
    assert!(came.set >= 3, "{came:?}");
}

/// A beam of the rack lies where its second frame is laid down to be raised. With nothing else to begin, two of the
/// build take the beam aside, and the build goes on. Before, it stopped there and asked whoever may to move it.
#[test]
fn i11488_a_build_takes_its_own_part_out_of_the_way_of_the_next() {
    let lay = lay(&[
        ("beam_1_high_l", (-5_012, 1_481, 90_000)),
        ("beam_1_high_r", (5_495, 4_647, 330_000)),
        ("beam_1_low_l", (-6_234, -1_403, 240_000)),
        ("beam_1_low_r", (1_053, 6_141, 255_000)),
        ("frame_1", (2_729, 3_153, 30_000)),
        ("frame_2", (-3_294, 5_871, 195_000)),
        ("joist_1_1", (7_424, -5_331, 300_000)),
        ("joist_1_2", (684, -5_293, 225_000)),
        ("joist_1_3", (4_672, 7_292, 15_000)),
        ("joist_1_4", (-7_844, -6_208, 210_000)),
        ("joist_1_5", (1_209, -4_452, 60_000)),
        ("sheet_1_1", (4_733, -414, 30_000)),
        ("sheet_1_2", (6_219, -3_440, 0)),
    ]);
    let came = goes_up("own-way", PLANS[1], &lay, &Crew::of(vec![USUAL; 6]), 13);
    assert_eq!(came.set, 13, "{came:?}");
}

/// The same of a plan that is no rack: a rail of the shade lies on either side, right where an arch is laid down.
#[test]
fn i11488_a_shade_takes_its_rails_out_of_the_way_of_its_arches() {
    let lay = lay(&[
        ("bent_a", (-4_600, -1_500, 0)),
        ("bent_b", (-4_600, 1_500, 0)),
        ("rail_l", (0, -2_600, 90_000)),
        ("rail_r", (0, 2_600, 90_000)),
        ("cloth", (0, 6_500, 0)),
    ]);
    let crew = Crew::of(vec![USUAL; 5]);
    let came = goes_up("own-way-shade", SHADE, &lay, &crew, usize::MAX);
    assert_eq!(came.set, came.of, "{came:?}");
}

/// The frames and two beams of a rack stand when the next beam comes, and one who has set his is in its way. He goes
/// where the beam doesn't come through on the rest of its way either, or its place is never filled.
#[test]
fn i11488_who_makes_room_for_a_crew_keeps_off_the_rest_of_its_way() {
    let lay = lay(&[
        ("beam_1_high_l", (7_890, 6_808, 225_000)),
        ("beam_1_high_r", (5_559, 1_272, 45_000)),
        ("beam_1_low_l", (-4_527, 2_127, 225_000)),
        ("beam_1_low_r", (6_307, -5_147, 285_000)),
        ("frame_1", (2_767, 3_033, 180_000)),
        ("frame_2", (3_237, -3_402, 330_000)),
        ("joist_1_1", (-7_846, 7_176, 345_000)),
        ("joist_1_2", (-7_711, -897, 165_000)),
        ("joist_1_3", (-2_027, 3_512, 225_000)),
        ("joist_1_4", (7_872, 4_253, 240_000)),
        ("joist_1_5", (-7_513, 4_125, 0)),
        ("sheet_1_1", (-7_570, 2_111, 90_000)),
        ("sheet_1_2", (-4_992, 6_715, 60_000)),
    ]);
    let came = goes_up("turned-room", PLANS[1], &lay, &Crew::of(vec![USUAL; 6]), 6);
    assert!(came.set >= 6, "{came:?}");
}

/// The same from other places, where nothing that he can reach straight ahead or to a side is clear of it: he goes past
/// the others, or farther off.
#[test]
fn i11488_who_makes_room_for_a_crew_goes_as_far_as_that_takes() {
    let lay = lay(&[
        ("beam_1_high_l", (2_076, 7_514, 345_000)),
        ("beam_1_high_r", (4_477, -4_203, 240_000)),
        ("beam_1_low_l", (5_091, -7_244, 60_000)),
        ("beam_1_low_r", (-4_439, 5_704, 345_000)),
        ("frame_1", (-5_649, -1_888, 45_000)),
        ("frame_2", (-5_828, 2_188, 225_000)),
        ("joist_1_1", (7_467, 5_810, 195_000)),
        ("joist_1_2", (-1_978, 4_221, 30_000)),
        ("joist_1_3", (-7_808, 6_793, 105_000)),
        ("joist_1_4", (3_317, 2_017, 75_000)),
        ("joist_1_5", (7_897, -3_883, 150_000)),
        ("sheet_1_1", (6_071, 3_600, 75_000)),
        ("sheet_1_2", (-297, -6_960, 330_000)),
    ]);
    let came = goes_up("turned-far", PLANS[1], &lay, &Crew::of(vec![USUAL; 6]), 8);
    assert!(came.set >= 8, "{came:?}");
}
