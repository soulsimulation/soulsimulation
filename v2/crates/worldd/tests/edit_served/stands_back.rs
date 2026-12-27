//! #11485: a builder with nothing to do who stands where its build's crew has to go with its part steps back for it.
use super::parts_anywhere::{Came, Crew, Lies, PLANS, USUAL, goes_up};

/// Where the parts of a deck of one bay lie. While the second frame is carried to its place, one who brought the first
/// stands in its way there, clear of every place of the plan.
const LAY: [(&str, Lies); 13] = [
    ("beam_1_high_l", (-5_352, 786, 135_000)),
    ("beam_1_high_r", (-3_268, 7_348, 60_000)),
    ("beam_1_low_l", (4_302, 3_748, 270_000)),
    ("beam_1_low_r", (-979, 4_634, 75_000)),
    ("frame_1", (7_911, 2_157, 45_000)),
    ("frame_2", (4_778, 5_456, 15_000)),
    ("joist_1_1", (-6_032, 7_989, 270_000)),
    ("joist_1_2", (-3_469, -1_611, 210_000)),
    ("joist_1_3", (-6_205, -4_441, 90_000)),
    ("joist_1_4", (3_329, -5_462, 270_000)),
    ("joist_1_5", (1_070, -7_450, 150_000)),
    ("sheet_1_1", (-18, -4_241, 105_000)),
    ("sheet_1_2", (6_864, -2_448, 180_000)),
];

/// Six build it until both frames stand.
fn two_frames(tag: &str, sent_leaves: bool) -> Came {
    let lay = LAY.map(|(label, at)| (label.to_owned(), at));
    let mut crew = Crew::of(vec![USUAL; 6]);
    crew.sent_leaves = sent_leaves;
    let came = goes_up(tag, PLANS[1], &lay, &crew, 2);
    eprintln!("{tag}: {came:?}");
    came
}

/// After 15 s it is sent clear of the way, and the crew brings its frame in.
#[test]
fn i11485_a_builder_who_stands_in_a_crews_way_steps_back() {
    let came = two_frames("sent-back", false);
    assert!(came.set == 2 && came.longest <= 90, "{came:?}");
    assert_eq!(came.told.get("member.clearance-waiting"), Some(&1), "{came:?}");
}

/// It leaves the build as it goes: the leave is taken at once, and the frame comes in all the same.
#[test]
fn i11485_a_builder_sent_back_may_leave_on_its_way() {
    let came = two_frames("sent-back-leaves", true);
    assert!(came.set == 2 && came.longest <= 90, "{came:?}");
}
