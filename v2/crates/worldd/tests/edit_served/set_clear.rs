//! #9242: a part that would tip where it is laid down to be raised is set down clear of that ground, and a build with
//! nothing else to go on with tries its places again by itself.
use super::parts_anywhere::{
    Beside, Came, Crew, Lies, PLANS, Plan, USUAL, goes_up, goes_up_beside,
};

/// Two gates of 3 m that are stood up where they were laid down, and two lintels across them: not a rack.
const GATEWAY: Plan = Plan {
    file: "../../v2/crates/worldd/tests/edit_served/parts_turned/gateway",
    hash: "5f4eac77b254c265e8dbf39d6696a2d6b8799dcf378198b48b506607bfa7b03f",
};

/// A row of three arches with a span between each two: not a rack either.
const ARCADE: Plan = Plan {
    file: "../../v2/crates/worldd/tests/edit_served/parts_turned/arcade",
    hash: "25e8e5f38f7a81059e16ca1a6e450739ea63b6d3294e78cfdd7a03e10fc71757",
};

/// Two gates of two kinds, 3 m apart in one row: each is laid down beside the other to be raised.
const TWO_KINDS: Plan = Plan {
    file: "../../v2/crates/worldd/tests/edit_served/parts_turned/two_gates",
    hash: "63573c913e4f687e48fe9d4f66c6423428366c0bb763fee174f6f699265bc8b5",
};

/// The parts of a rack of two bays and two storeys, 43, as six had them round it on 28 December 2026: the boards at the
/// other end than usual, all but the frames a little shifted and turned, and the frames as they lay once one was brought
/// to its place and another, that tipped, was set down again on its way.
const PILE: [(&str, Lies); 43] = [
    ("frame_1", (-8, 3_048, 270_000)),
    ("frame_2", (2_900, 3_048, 90_000)),
    ("beam_1_low_l", (-4_807, 1_411, 1_394)),
    ("beam_1_low_r", (4_813, 1_440, 393)),
    ("beam_1_high_l", (-6_286, 1_437, 2_752)),
    ("beam_1_high_r", (6_273, 1_454, 1_340)),
    ("frame_3", (-778, -6_440, 283_270)),
    ("beam_2_low_l", (-4_808, -1_438, 2_083)),
    ("beam_2_low_r", (4_873, -1_423, 357_656)),
    ("beam_2_high_l", (-6_289, -1_410, 1_681)),
    ("beam_2_high_r", (6_180, -1_402, 2_401)),
    ("joist_1_1", (2_757, -4_007, 9_715)),
    ("joist_1_2", (2_598, -5_103, 302)),
    ("joist_1_3", (2_700, -6_007, 354_818)),
    ("joist_1_4", (2_810, -7_114, 351_427)),
    ("joist_1_5", (2_612, -8_024, 1_272)),
    ("joist_2_1", (-2_643, -4_014, 7_784)),
    ("joist_2_2", (-2_815, -5_092, 353_516)),
    ("joist_2_3", (-2_774, -5_986, 352_077)),
    ("joist_2_4", (-2_762, -7_062, 1_911)),
    ("joist_2_5", (-2_707, -7_959, 3_385)),
    ("sheet_1_1", (-3_026, 7_773, 1_468)),
    ("sheet_1_2", (-3_155, 9_813, 894)),
    ("sheet_2_1", (3_029, 7_937, 5_693)),
    ("sheet_2_2", (3_083, 9_736, 6_406)),
    ("beam_1_upper_l", (-7_577, 1_452, 174)),
    ("beam_1_upper_r", (7_456, 1_417, 2_506)),
    ("beam_2_upper_l", (-7_591, -1_479, 359_746)),
    ("beam_2_upper_r", (7_542, -1_416, 357_393)),
    ("joist_1_1_upper", (5_649, -3_909, 350_124)),
    ("joist_1_2_upper", (5_560, -5_014, 350_204)),
    ("joist_1_3_upper", (5_648, -5_971, 2_301)),
    ("joist_1_4_upper", (5_633, -7_030, 8_825)),
    ("joist_1_5_upper", (5_538, -7_935, 355_185)),
    ("joist_2_1_upper", (-5_703, -3_966, 8_316)),
    ("joist_2_2_upper", (-5_483, -4_970, 358_489)),
    ("joist_2_3_upper", (-5_596, -5_943, 355_731)),
    ("joist_2_4_upper", (-5_626, -6_901, 8_647)),
    ("joist_2_5_upper", (-5_652, -8_042, 351_155)),
    ("sheet_1_1_upper", (-5_870, 7_887, 6_380)),
    ("sheet_1_2_upper", (-6_014, 9_714, 354_477)),
    ("sheet_2_1_upper", (5_858, 7_838, 358_374)),
    ("sheet_2_2_upper", (5_920, 9_595, 6_331)),
];

fn lay(parts: &[(&str, Lies)]) -> Vec<(String, Lies)> {
    let named = |(label, at): &(&str, Lies)| ((*label).to_owned(), *at);
    parts.iter().map(named).collect()
}

/// Two frames, each in the other's way, lie where the row's next one is laid down to be raised. All three go up. Before,
/// the build stood for good with one of them in its place: a frame that tipped was set down on the ground of its own
/// place, and the next one tipped on it.
#[test]
fn i9242_a_rack_goes_on_from_a_pile_where_its_frames_lie_in_each_others_way() {
    let mut crew = Crew::of(vec![1_720, 1_840, 1_750, 1_700, 1_800, 1_760]);
    crew.from = vec![
        (5_500, -1_000),
        (-5_500, -1_500),
        (5_500, 1_800),
        (-5_500, 1_300),
        (-600, 7_400),
        (0, -3_700),
    ];
    let came = goes_up("clear-pile", PLANS[2], &lay(&PILE), &crew, 4);
    assert!(came.set >= 4, "{came:?}");
}

/// The gates of `plan`, `parts`, with a stool on the ground of each place that lies at one of `stools`, mm along z, in a
/// world with the switches `env`.
fn gates(
    tag: &str,
    plan: Plan,
    parts: &[(&str, Lies)],
    (stools, env): (&[i64], &[(&'static str, &'static str)]),
    enough: usize,
) -> Came {
    gates_by(tag, plan, parts, ("eden:stool", stools, env), enough)
}

/// [`gates`], with `thing` in the stools' place. Nobody can carry a stool.
fn gates_by(
    tag: &str,
    plan: Plan,
    parts: &[(&str, Lies)],
    (thing, at, env): (&str, &[i64], &[(&'static str, &'static str)]),
    enough: usize,
) -> Came {
    let beside = Beside {
        things: at.iter().map(|z| (thing, (850, *z, 0))).collect(),
        // With no ground a crew holds its part for a minute and a half first: time for what comes after it.
        until: (!env.is_empty()).then_some(150),
        ..Beside::default()
    };
    let mut crew = Crew::of(vec![USUAL; 5]);
    crew.env = env.to_vec();
    let came = goes_up_beside(tag, plan, &lay(parts), &crew, &beside, enough);
    eprintln!("{tag}: {came:?}");
    came
}

/// Two gates lie side by side across the ground of the first place, a stool on that of the second. The first that is
/// brought there tips on the other. It is set down clear of that ground: then the other one goes up, the next that is
/// lifted at all.
#[test]
fn i9242_a_gate_that_would_tip_is_set_down_clear_of_where_the_other_goes_up() {
    let parts = [
        ("gate_1", (-1_650, -4_000, 0)),
        ("gate_2", (1_650, -4_000, 0)),
    ];
    let came = gates("clear-gates", GATEWAY, &parts, (&[3_000], &[]), 1);
    assert!(
        came.told.contains_key("carry.unbalanced"),
        "SETUP: {came:?}"
    );
    assert!(came.set >= 1, "{came:?}");
    assert_eq!(came.lifted, 2, "{came:?}");
}

/// Two gates of two kinds, so that neither will do for the other's place, and each lies on the other's ground, near enough
/// to its own place that its crew could carry it back. The one that tips first is not carried back there, and both go up.
#[test]
fn i9242_two_gates_on_each_others_ground_do_not_go_to_and_fro() {
    let parts = [
        ("gate_1", (1_500, -4_700, 90_000)),
        ("gate_2", (-1_500, -4_700, 90_000)),
    ];
    let came = gates("clear-two-kinds", TWO_KINDS, &parts, (&[], &[]), 2);
    assert!(
        came.told.contains_key("carry.unbalanced"),
        "SETUP: {came:?}"
    );
    assert_eq!(came.set, 2, "{came:?}");
}

/// A gate from the ground of its own place would tip there on a stool, and there is no free ground near. Its crew looks
/// farther off by itself, before the build has to say that it gets no further.
#[test]
fn i9242_with_no_ground_near_a_gate_that_would_tip_goes_farther_off() {
    let parts = [("gate_1", (-1_500, -4_000, 0))];
    let env = [("WORLDD_TEST_NO_GROUND", "near")];
    let came = gates("clear-far", GATEWAY, &parts, (&[-3_000, 3_000], &env), 1);
    assert!(
        came.told.contains_key("carry.unbalanced"),
        "SETUP: {came:?}"
    );
    // A crew that is stuck is let go back after a minute and a half.
    assert!(came.let_go.is_some_and(|s| s < 90), "{came:?}");
    assert!(came.lifted >= 2, "{came:?}");
}

/// The same with no free ground near or far. The crew holds it until it is plain that it gets no further, then carries it
/// back all the same, and lets go of it.
#[test]
fn i9242_with_no_ground_anywhere_a_gate_goes_back_to_its_places_own() {
    let parts = [("gate_1", (-1_500, -4_000, 0))];
    let env = [("WORLDD_TEST_NO_GROUND", "all")];
    let came = gates("clear-back", GATEWAY, &parts, (&[-3_000, 3_000], &env), 1);
    assert!(
        came.told.contains_key("carry.unbalanced"),
        "SETUP: {came:?}"
    );
    // Which of the two it says goes by whether the build's own look or a refused set-down found the way.
    let stuck = ["member.backs-out", "member.nothing-done"];
    let stuck = stuck.iter().any(|n| came.told.contains_key(*n));
    assert!(stuck, "SETUP: {came:?}");
    // Let go of, or nobody could take it up again.
    assert!(came.lifted >= 2, "{came:?}");
}

/// The same, and the crew's walk with it is broken off there: its carriers were too far apart (forced here, once, with
/// `WORLDD_TEST_APART`). A crew kept so gets no step of any other kind any more, and there is no ground to let go on.
/// After a minute and a half it walks on with its gate by itself.
#[test]
fn i11485_a_crew_whose_walk_broke_off_over_no_ground_goes_on_by_itself() {
    let parts = [("gate_1", (-1_500, -4_000, 0))];
    let env = [("WORLDD_TEST_NO_GROUND", "all"), ("WORLDD_TEST_APART", "1")];
    let came = gates("clear-broken", GATEWAY, &parts, (&[-3_000, 3_000], &env), 1);
    for why in ["carry.unbalanced", "souls:carriers-apart"] {
        assert!(came.told.contains_key(why), "SETUP: {came:?}");
    }
    assert!(came.lifted >= 2, "{came:?}");
}

/// Only one gate, and crates where it is laid down for either place, which four could carry and nobody does. The build
/// says until when it waits, and tries again by itself, ever more seldom.
#[test]
fn i9242_a_build_with_nothing_else_to_do_tries_again_by_itself() {
    let parts = [("gate_1", (-6_000, 0, 0))];
    let crates = ("mars:pallet_crates", &[-3_000, 3_000][..], &[][..]);
    let came = gates_by("clear-alone", GATEWAY, &parts, crates, 1);
    assert_eq!(came.set, 0, "SETUP: {came:?}");
    // Once for each place, and then again.
    assert!((3..=6).contains(&came.lifted), "{came:?}");
    assert!(came.by_time >= 1, "{came:?}");
}

/// The same with stools, which nobody can carry. The gate is lifted once for each place and then lies: nobody heaves it
/// against the same stools again and again. The build says who can move them. After three minutes they are taken away:
/// then the gate goes up, the next time it is lifted.
#[test]
fn i9242_no_part_is_lifted_again_against_what_nobody_can_carry() {
    let stools = [-3_000, 3_000].map(|z| ("eden:stool", (850, z, 0)));
    let beside = Beside {
        things: stools.to_vec(),
        until: Some(180),
        clears: true,
        ..Beside::default()
    };
    let parts = lay(&[("gate_1", (-6_000, 0, 0))]);
    let crew = Crew::of(vec![USUAL; 5]);
    let came = goes_up_beside("clear-stools", GATEWAY, &parts, &crew, &beside, 1);
    eprintln!("clear-stools: {came:?}");
    assert!(came.set == 1 && came.after >= 180, "{came:?}");
    assert_eq!((came.lifted, came.by_time), (3, 0), "{came:?}");
    let creator = "the world's creator can move";
    assert!(came.most_said.1.contains(creator), "{came:?}");
}

/// Four walls with no way in stand round the first place of a gateway, and three gates lie outside. Each two of four who
/// all differ in height bring one there and find no way, and one such crew does with another gate. Then they leave that
/// place alone, and the second gate goes up. Those who are free still try the first place once more, for the build has
/// changed; then they come back to it only as the clock says, for no search named the walls. Before, they carried gates to
/// the first place for good, and the second gate never went up.
#[test]
fn i9142_a_place_with_no_way_for_anybody_is_left_for_another() {
    let parts = [
        ("gate_1", (-6_000, -2_500, 0)),
        ("gate_1", (-6_000, 3_000, 0)),
        ("gate_2", (6_000, 3_000, 0)),
    ];
    let beside = Beside {
        things: vec![("atelier:pen", (0, -3_000, 0))],
        ..Beside::default()
    };
    let crew = Crew::of(vec![1_840, 1_700, 1_800, 1_760]);
    let tag = "clear-pen";
    let came = goes_up_beside(tag, GATEWAY, &lay(&parts), &crew, &beside, usize::MAX);
    eprintln!("{tag}: {came:?}");
    // Six crews and once the other gate, then the second place.
    assert_eq!(came.set, 1, "{came:?}");
    assert!(came.lifted > 6, "SETUP: each crew has tried it: {came:?}");
    // Before the second gate stands: four make six crews of two, each once; one of them once more with the other gate like
    // it; and the lift for the second place. Then one of the four holds that gate, and the other three make three crews,
    // each once, and one once more with the other gate. The time that passes brings one back after a minute, and then
    // after two.
    let (first, again) = (6 + 1 + 1, 3 + 1);
    assert!(came.by_time <= 2, "{came:?}");
    assert!(came.lifted <= first + again + came.by_time, "{came:?}");
    // It says that it is not for want of trying the other gates.
    let tried = "parts like it were tried";
    assert!(came.says.contains(tried), "{came:?}");
    // What somebody can do is said once none is left to be brought by the build itself.
    let next = |s: &&String| s.contains("next: one from the ");
    let advice: Vec<_> = came.all_said.iter().filter(next).collect();
    assert!(!advice.is_empty(), "{came:?}");
    assert!(advice.iter().all(|s| s.contains(tried)), "{advice:?}");
}

/// The first place of a gateway is inside four walls, and so is one of four gates. One walks in through the door, but a
/// wall before it lets nothing long be carried in. The three gates outside lie nearer to that place. Each is brought there
/// once, or goes to the second place; then the one inside is, and both gates stand. Before, only one more was tried after
/// the first that found no way, the nearest, and the first place stayed empty beside the gate that would do.
#[test]
fn i9242_each_part_that_would_do_is_brought_once_and_one_has_a_way() {
    let parts = [
        ("gate_1", (-5_600, -1_500, 0)),
        ("gate_1", (-5_600, 1_500, 0)),
        ("gate_1", (6_200, -1_500, 0)),
        ("gate_2", (0, -8_200, 0)),
    ];
    let beside = Beside {
        things: vec![("atelier:fold", (500, -5_025, 0))],
        ..Beside::default()
    };
    let mut crew = Crew::of(vec![USUAL; 5]);
    crew.from = [-4_500, -5_500, -6_500, -7_500, -8_500]
        .map(|z| (-6_500, z))
        .to_vec();
    let tag = "clear-fold";
    let came = goes_up_beside(tag, GATEWAY, &lay(&parts), &crew, &beside, 2);
    eprintln!("{tag}: {came:?}");
    assert_eq!(came.set, 2, "{came:?}");
    // Each of those outside once before the second gate stands and once after it, the one that goes there, and the last.
    assert!(came.lifted <= 3 + 1 + 2 + 1, "{came:?}");
}

/// A rack of two bays with one beam of its upper row to come, as six had it on 28 December 2026: five are free, no two
/// alike. Three beams lie east of it, and what stands at its end leaves them no way round to that place; one lies west,
/// where the way is open, and farther off. It is brought there too, and goes in. Before, each two of them carried one of
/// the three there, and the one in the west lay untouched.
#[test]
fn i9242_the_part_on_the_open_side_is_brought_when_those_on_the_other_find_no_way() {
    let parts = [
        ("beam_2_high_l", (4_800, 1_440, 0)),
        ("beam_2_high_l", (4_870, -1_420, 0)),
        ("beam_2_high_l", (5_700, 1_450, 0)),
        ("beam_2_high_l", (-7_100, 1_450, 0)),
    ];
    let beside = Beside {
        stands: vec![
            "frame_1",
            "frame_2",
            "frame_3",
            "beam_1_low_l",
            "beam_1_low_r",
            "beam_1_high_l",
            "beam_1_high_r",
            "beam_2_low_l",
            "beam_2_low_r",
            "beam_2_high_r",
            "beam_1_upper_l",
            "beam_1_upper_r",
            "beam_2_upper_l",
            "beam_2_upper_r",
        ],
        // Where one of them held the last frame.
        things: vec![("eden:stool", (-160, 3_450, 0))],
        ..Beside::default()
    };
    let mut crew = Crew::of(vec![1_840, 1_700, 1_800, 1_760, 1_720]);
    crew.from = [-3_000, -2_000, -1_000, 0, 1_000]
        .map(|z| (3_000, z))
        .to_vec();
    let tag = "clear-west";
    let came = goes_up_beside(tag, PLANS[2], &lay(&parts), &crew, &beside, 1);
    eprintln!("{tag}: {came:?}");
    assert_eq!(came.set, 1, "{came:?}");
    // Each of the three at most once before it.
    assert!((2..=4).contains(&came.lifted), "{came:?}");
}

/// Four walls with no way in stand round the first of an arcade's three places, and three arches lie outside. Four who all
/// differ in height have it once, each two of them, and each arch is brought there. Then the other two go up one after the
/// other: with one more arch in the build the first place is open again, but it comes last. Before, each two of them
/// carried an arch to it again before the third went up.
#[test]
fn i9242_a_place_tried_in_vain_does_not_hold_up_the_others() {
    let parts = [
        ("arch_1", (-5_500, -3_500, 0)),
        ("arch_2", (-5_500, 2_500, 0)),
        ("arch_3", (5_500, 2_500, 0)),
    ];
    let beside = Beside {
        things: vec![("atelier:pen", (0, -4_500, 0))],
        ..Beside::default()
    };
    let crew = Crew::of(vec![1_840, 1_700, 1_800, 1_760]);
    let tag = "clear-arcade";
    let came = goes_up_beside(tag, ARCADE, &lay(&parts), &crew, &beside, 2);
    eprintln!("{tag}: {came:?}");
    assert_eq!(came.set, 2, "{came:?}");
    assert!(came.lifted > 2, "SETUP: the first place was tried: {came:?}");
    // Six crews, one of them once more with another arch at the most, and one lift for each of the two.
    assert!(came.lifted <= 6 + 1 + 2, "{came:?}");
}
