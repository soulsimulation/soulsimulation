//! #9242: a part that would tip where it is laid down to be raised is set down clear of that ground, and a build with
//! nothing else to go on with tries its places again by itself.
use super::parts_anywhere::{Beside, Came, Crew, Lies, PLANS, Plan, USUAL, goes_up, goes_up_beside};

/// Two gates of 3 m that are stood up where they were laid down, and two lintels across them: not a rack.
const GATEWAY: Plan = Plan {
    file: "../../v2/crates/worldd/tests/edit_served/parts_turned/gateway",
    hash: "5f4eac77b254c265e8dbf39d6696a2d6b8799dcf378198b48b506607bfa7b03f",
};

/// The pile of a rack of two bays and two storeys, 43 parts, as six met it on 28 December 2026: the boards at the other end
/// than usual, and all but the frames a little shifted and turned.
const PILE: [(&str, Lies); 43] = [
    ("frame_2", (-2_900, 3_048, 270_000)),
    ("frame_1", (2_900, 3_048, 90_000)),
    ("beam_1_low_l", (-4_807, 1_411, 1_394)),
    ("beam_1_low_r", (4_813, 1_440, 393)),
    ("beam_1_high_l", (-6_286, 1_437, 2_752)),
    ("beam_1_high_r", (6_273, 1_454, 1_340)),
    ("frame_3", (0, -6_500, 270_000)),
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
        (6_000, -6_000),
        (-9_600, -6_800),
        (8_000, 3_600),
        (-11_200, 2_000),
        (-1_600, 11_600),
        (2_400, -11_600),
    ];
    let came = goes_up("clear-pile", PLANS[2], &lay(&PILE), &crew, 4);
    assert!(came.set >= 4, "{came:?}");
}

/// The gateway's gates, `parts`, with a stool on the ground of each place that lies at one of `stools`, mm along z.
fn gates(tag: &str, parts: &[(&str, Lies)], stools: &[i64]) -> Came {
    let stool = |z: &i64| ("eden:stool", (850, *z, 0));
    let beside = Beside {
        things: stools.iter().map(stool).collect(),
        ..Beside::default()
    };
    let crew = Crew::of(vec![USUAL; 5]);
    goes_up_beside(tag, GATEWAY, &lay(parts), &crew, &beside, 1)
}

/// A gate lies across the ground of the first place, a stool on that of the second, and the crew comes with the other
/// gate. It would tip there, and is set down clear of it: then the gate that lies there goes up.
#[test]
fn i9242_a_gate_that_would_tip_is_set_down_clear_of_where_the_other_goes_up() {
    let parts = [
        ("gate_1", (-7_500, -5_000, 0)),
        ("gate_2", (1_500, -4_000, 0)),
    ];
    let came = gates("clear-gates", &parts, &[3_000]);
    assert!(came.told.contains_key("carry.unbalanced"), "SETUP: {came:?}");
    assert!(came.set >= 1, "{came:?}");
}

/// Only one gate, and a stool where it is laid down for either place. Nobody moves the stools: the build says until when
/// it waits, and tries again by itself, ever more seldom.
#[test]
fn i9242_a_build_with_nothing_else_to_do_tries_again_by_itself() {
    let parts = [("gate_1", (-6_000, 0, 0))];
    let came = gates("clear-alone", &parts, &[-3_000, 3_000]);
    assert_eq!(came.set, 0, "SETUP: {came:?}");
    // Once for each place, and then again.
    assert!((3..=6).contains(&came.lifted), "{came:?}");
    assert!(came.says.contains(" passed"), "{came:?}");
}
