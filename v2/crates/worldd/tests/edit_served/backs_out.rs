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
    (
        SHADE,
        lay.map(|(label, at)| (label.to_owned(), at)).to_vec(),
    )
}

/// A deck of one bay, its parts as a tidy crew stages them.
fn deck() -> (Plan, Vec<(String, Lies)>) {
    let plan = PLANS[1];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let entry = pinned(
        &root.join(format!("content/kinds/{}.json", plan.file)),
        plan.hash,
    );
    let slots = entry.get("slots").and_then(J::obj).unwrap();
    let rows = staging(slots, &root, true).into_iter();
    (
        plan,
        rows.map(|(label, dx, dz, yaw)| (label, (dx, dz, yaw)))
            .collect(),
    )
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

/// The first lift of a rail or a beam is stopped for good: the crew carries it off, sets it down, and the whole goes up,
/// with that part too.
#[test]
fn i11485_a_build_stopped_for_good_sets_its_part_down_and_goes_on() {
    for (tag, what, stops) in [("out-shade", shade(), "3:1"), ("out-deck", deck(), "3:1")] {
        let came = built(tag, what, &[("WORLDD_TEST_STOPS", stops)]);
        assert_eq!(came.set, came.of, "{tag}: {came:?}");
        assert!((1..=3).contains(&acts(&came)), "{tag}: {came:?}");
        assert!(came.longest <= 200, "{tag}: {came:?}");
    }
}

/// With nothing in the way the same two go up, and never need it.
#[test]
fn i11485_a_tidy_build_never_needs_a_way_out() {
    for (tag, what) in [("tidy-shade", shade()), ("tidy-deck", deck())] {
        let came = built(tag, what, &[]);
        assert_eq!((came.set, acts(&came)), (came.of, 0), "{tag}: {came:?}");
    }
}

/// A place that fails twice, each time with another of its like parts: the build backs out each time, and then fills it.
#[test]
fn i11485_a_place_that_fails_again_is_backed_out_of_again() {
    let came = built("out-again", deck(), &[("WORLDD_TEST_STOPS", "3:2")]);
    assert_eq!((came.set, acts(&came)), (came.of, 2), "{came:?}");
}

/// With no ground to set it down on, the build says that once, in plain words, and nobody lets go of the part.
#[test]
fn i11485_with_nowhere_to_set_it_down_the_build_says_so_once() {
    let env = [("WORLDD_TEST_STOPS", "3:99"), ("WORLDD_TEST_NO_ASIDE", "1")];
    let came = built("out-nowhere", deck(), &env);
    assert!(came.set < 5, "{came:?}");
    assert!((1..=2).contains(&acts(&came)), "{came:?}");
    assert!(came.says.contains("no place was found"), "{came:?}");
}

#[test]
#[ignore]
fn i11485_cost() {
    use super::parts_anywhere::{Beside, goes_up_beside};
    let n: usize = std::env::var("PEOPLE").unwrap().parse().unwrap();
    let none = std::env::var_os("L27_NONE").is_some();
    let (plan, lay) = deck();
    let mut crew = Crew::of(vec![USUAL; 5]);
    crew.env = vec![("WORLDD_TEST_STOPS", "3:3")];
    let start: i64 = std::env::var("CROWD").unwrap().parse().unwrap();
    // A crowd on one side of the work, near enough for every look; the builders come from the other side.
    let mut free: Vec<(i64, i64)> = (-15..=15)
        .flat_map(|i: i64| (0..=9).map(move |j: i64| (i * 800, start + j * 800)))
        // Not on the stools that keep the ground open.
        .filter(|(x, z)| [-12_500, 0, 12_500].iter().all(|s| (x - s).abs() > 900 || (z - 11_000).abs() > 900))
        .collect();
    free.sort_by_key(|(x, z)| x * x + z * z);
    eprintln!("COST == {n} people from {start}, none {none}: {} places", free.len());
    free.truncate(n);
    // Those who stand farthest off go first, so nobody has to pass one who stands already.
    free.sort_by_key(|(x, z)| (-*z, -x.abs()));
    let beside = Beside { souls: free, ..Beside::default() };
    assert_eq!(beside.souls.len(), n);
    let came = goes_up_beside(&format!("cost-{n}-{none}"), plan, &lay, &crew, &beside, usize::MAX);
    eprintln!("COST == {n} {none}: {} of {}, says {}", came.set, came.of, came.says);
}
