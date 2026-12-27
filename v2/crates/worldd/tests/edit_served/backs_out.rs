//! #11485: whatever stops a joined build with a part in its crew's hands, the build finds a way out by itself. The stop
//! is forced here (`WORLDD_TEST_STOPS`: every step of a crew that holds the part of that place is refused), so that
//! these rows hold for any stop, those that nobody has met yet too.
use super::member_bay::{pinned, staging};
use super::parts_anywhere::{Came, Crew, Lies, PLANS, Plan, SHADE, USUAL, goes_up};
use super::*;
use replica::rules::json::Value as J;

/// The timber shade, its parts round it with room to walk between them.
fn shade() -> (Plan, Vec<(String, Lies)>) {
    let lay = [
        ("bent_a", (-3_600, -1_500, 0)),
        ("bent_b", (3_600, 1_500, 0)),
        ("rail_l", (-3_400, 1_500, 0)),
        ("rail_r", (3_400, -1_500, 0)),
        ("cloth", (0, 5_500, 0)),
    ];
    (SHADE, lay.map(|(label, at)| (label.to_owned(), at)).to_vec())
}

/// A deck of one bay, its parts as a tidy crew stages them.
fn deck() -> (Plan, Vec<(String, Lies)>) {
    let plan = PLANS[1];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let entry = pinned(&root.join(format!("content/kinds/{}.json", plan.file)), plan.hash);
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let rows = staging(slots, &root, true).into_iter();
    (plan, rows.map(|(label, dx, dz, yaw)| (label, (dx, dz, yaw))).collect())
}

/// A floor of six sheets laid side by side on the ground: nothing in it stands, and nothing rests on anything.
fn floor() -> (Plan, Vec<(String, Lies)>) {
    let plan = Plan {
        file: "../../v2/crates/worldd/tests/edit_served/camp_floor",
        hash: "70383509c88d3692d7a55cd5017cb755d7ad2c9702552e3276ec3b6d2756fe32",
    };
    let lay = [-5_500, 5_500].into_iter();
    let lay = lay.flat_map(|x| [-1_800, 0, 1_800].map(|z| (x, z, 0)));
    let lay = (1..).zip(lay).map(|(n, at)| (format!("sheet_{n}"), at));
    (plan, lay.collect())
}

/// Five builders at `what`, with these switches.
fn built(
    tag: &str,
    (plan, lay): (Plan, Vec<(String, Lies)>),
    env: &[(&'static str, &'static str)],
) -> Came {
    let mut crew = Crew::of(vec![USUAL; 5]);
    crew.env = env.to_vec();
    let came = goes_up(tag, plan, &lay, &crew, usize::MAX);
    eprintln!("{tag}: {came:?}");
    came
}

/// How often the build found a way out.
fn acts(came: &Came) -> usize {
    came.told.get("member.backs-out").copied().unwrap_or(0)
}

/// The first lift of a rail, of a beam or of a sheet is stopped for good: the crew carries it off, sets it down, and the whole
/// goes up, with that part too.
#[test]
fn i11485_a_build_stopped_for_good_sets_its_part_down_and_goes_on() {
    for (tag, what, stops) in [
        ("out-shade", shade(), "3:1"),
        ("out-deck", deck(), "3:1"),
        ("out-floor", floor(), "3:1"),
    ] {
        let came = built(tag, what, &[("WORLDD_TEST_STOPS", stops)]);
        assert_eq!(came.set, came.of, "{tag}: {came:?}");
        assert!((1..=3).contains(&acts(&came)), "{tag}: {came:?}");
        assert!(came.longest <= 150, "{tag}: {came:?}");
    }
}

/// With nothing in the way the same three go up, and never need it.
#[test]
fn i11485_a_tidy_build_never_needs_a_way_out() {
    for (tag, what) in [
        ("tidy-shade", shade()),
        ("tidy-deck", deck()),
        ("tidy-floor", floor()),
    ] {
        let came = built(tag, what, &[]);
        assert_eq!((came.set, acts(&came)), (came.of, 0), "{tag}: {came:?}");
    }
}

/// A beam that is stopped in every lift: all that doesn't rest on it goes up, and it is tried again less and less often.
#[test]
fn i11485_a_place_that_fails_again_is_left_for_ever_longer() {
    let came = built("out-again", deck(), &[("WORLDD_TEST_STOPS", "3:99")]);
    // Both frames and the three other beams: every joist rests on the one that is stopped.
    assert_eq!(came.set, 5, "{came:?}");
    assert!((2..=8).contains(&acts(&came)), "{came:?}");
}

/// With no ground to set it down on, the build says that once, in plain words, and nobody lets go of the part.
#[test]
fn i11485_with_nowhere_to_set_it_down_the_build_says_so_once() {
    let env = [("WORLDD_TEST_STOPS", "3:99"), ("WORLDD_TEST_NO_ASIDE", "1")];
    let came = built("out-nowhere", deck(), &env);
    assert!(came.set < 5, "{came:?}");
    assert!((1..=2).contains(&acts(&came)), "{came:?}");
    assert!(came.says.contains("no free level ground"), "{came:?}");
}
