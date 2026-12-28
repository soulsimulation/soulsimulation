//! #11488: a joined build's crew brings a part to its place however it lies turned there. It comes turned as the part is
//! seated, and turns on the way only where the part has room to.
use super::parts_anywhere::{
    Beside, Came, Crew, Lies, PLANS, Plan, SHADE, USUAL, goes_up, goes_up_beside, somewhere,
};

/// Two gates of 3 m that are stood up where they were laid down, and two lintels across them: not a rack either.
const GATEWAY: Plan = Plan {
    file: "../../v2/crates/worldd/tests/edit_served/parts_turned/gateway",
    hash: "5f4eac77b254c265e8dbf39d6696a2d6b8799dcf378198b48b506607bfa7b03f",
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
fn i11574_a_build_takes_its_own_part_out_of_the_way_of_the_next() {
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

/// The gateway goes up from a lay where a lintel lies right where each of its two gates is laid down, so nothing at all
/// can be begun before they are out of the way, until `enough` places hold their part.
fn gateway(tag: &str, beside: &Beside<'_>, enough: usize) -> Came {
    let lay = lay(&[
        ("gate_1", (-5_500, 1_500, 0)),
        ("gate_2", (5_500, 0, 90_000)),
        ("lintel_1", (0, -4_000, 90_000)),
        ("lintel_2", (0, 4_000, 90_000)),
    ]);
    let crew = Crew::of(vec![USUAL; 5]);
    goes_up_beside(tag, GATEWAY, &lay, &crew, beside, enough)
}

/// The same of a plan that is no rack.
#[test]
fn i11574_a_gateway_takes_its_lintels_out_of_the_way_of_its_gates() {
    let came = gateway("own-way-gates", &Beside::default(), 2);
    assert!(came.set >= 2, "both gates stand: {came:?}");
}

/// The world is started again while a lintel is carried out of a gate's way. The lintel is set down, and the build goes
/// on.
#[test]
fn i11574_a_build_goes_on_after_a_restart_with_its_own_part_in_hand() {
    let beside = Beside {
        again: true,
        ..Beside::default()
    };
    let came = gateway("own-way-again", &beside, 2);
    assert!(came.set >= 1, "a gate stands: {came:?}");
}

/// The last low beam of a rack is set in from outside. A crew that stands in the bay with it, or swings it round there,
/// would shut one of its own in. Refused once, it goes and sets it in from where both stay out.
#[test]
fn i11574_a_crew_that_would_shut_one_of_them_in_sets_its_part_in_from_outside() {
    let lay = lay(&[
        ("beam_1_high_l", (-4_757, -3_708, 225_000)),
        ("beam_1_high_r", (-3_315, 7_757, 15_000)),
        ("beam_1_low_l", (-4_630, 3_377, 255_000)),
        ("beam_1_low_r", (-4_806, -1_886, 255_000)),
        ("frame_1", (-7_606, 4_100, 300_000)),
        ("frame_2", (1_574, -6_028, 165_000)),
        ("joist_1_1", (2_255, -3_602, 135_000)),
        ("joist_1_2", (441, 5_497, 285_000)),
        ("joist_1_3", (-2_631, -2_995, 150_000)),
        ("joist_1_4", (-5_047, 4_494, 150_000)),
        ("joist_1_5", (7_778, -2_151, 60_000)),
        ("sheet_1_1", (6_235, 7_686, 315_000)),
        ("sheet_1_2", (6_833, 2_735, 165_000)),
    ]);
    let came = goes_up("shut-in", PLANS[1], &lay, &Crew::of(vec![USUAL; 6]), 13);
    assert_eq!(came.set, 13, "{came:?}");
}

/// Then its lintels go up as well. Each is carried by two who stand to either side of it, so it lies across the line
/// between them: it goes where the lintel itself has room beside a gate's post, and through no post on its way.
#[test]
fn a_gateway_goes_up_whole_with_its_lintels_held_across() {
    let came = gateway("own-way-whole", &Beside::default(), 4);
    assert_eq!(came.set, 4, "{came:?}");
    assert!(came.walks.looks > 1_000, "{came:?}");
    assert!(came.walks.through.is_empty(), "{came:?}");
}

/// Two arches of another build stand close to either side of where a lintel goes: beside its place the lintel itself has
/// no room between their posts. It stays out, the build says why, and nothing is carried through a post.
#[test]
fn a_lintel_with_no_room_of_its_own_is_carried_through_nothing() {
    let beside = Beside {
        things: vec![
            ("atelier:arch", (1_250, 0, 90_000)),
            ("atelier:arch", (450, 0, 90_000)),
        ],
        ..Beside::default()
    };
    let came = gateway("own-way-posts", &beside, 4);
    assert!(came.set < 4 && !came.says.is_empty(), "{came:?}");
    assert!(came.walks.looks > 1_000, "{came:?}");
    assert!(came.walks.through.is_empty(), "{came:?}");
}

/// Six put a rack up whole whose parts lie as the table's row `row` has them.
fn rack_goes_up_whole(tag: &str, row: u64) {
    let deck = PLANS[1];
    let crew = Crew::of(vec![USUAL; 6]);
    let came = goes_up(tag, deck, &somewhere(deck, row), &crew, 13);
    assert_eq!(came.set, 13, "{came:?}");
}

/// Two turn a sheet on a short walk while one of their own stands by where it would pass if it did not turn. Their walk is
/// judged as they go it from its first moment to its last: nobody is asked to step clear of it for nothing. Before, it
/// was broken off as it began, and the one behind swung the sheet round into a post, three times of three.
#[test]
fn i11678_a_crews_walk_is_not_broken_off_for_one_it_does_not_come_near() {
    rack_goes_up_whole("turns-past", 27);
}

/// The build carries a beam aside so that a frame can be stood up. The beam's own place is open again once the frame
/// stands. Before, it was shut for a minute, and the beam below went in first and left it no way.
#[test]
fn i11678_a_part_that_made_way_goes_in_once_the_other_stands() {
    rack_goes_up_whole("made-way", 15);
}

/// Two carry a beam past a post on a short walk that turns them. The one behind is always a little late, and the end of the
/// beam would meet the post: they look for a better way first, and go it. Before, they were stopped there twice, the beam
/// below went in first, and this one had no way left.
#[test]
fn i11678_a_crew_keeps_off_a_post_that_its_part_meets_with_the_one_behind_late() {
    rack_goes_up_whole("one-behind", 6);
}
