//! #9131: the plywood sheet's four side grips, two along each long edge, so that Souls below and Souls above can hold it
//! at the same time. Its ends' grips are as they were: who carries it by the ends stands and holds as before.
use replica::ids::{Id, Scope};
use replica::pose::Vec3;
use replica::rules::json;
use sim::activity::carry::{
    Carry, Load,
    grips::{Hold, assign, grips_of},
};

fn id(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

/// The holds of a crew of the sheet with `sides` more than its two ends, each side at the place its load gives it, in
/// join order; `round`: lifted with its own + end behind.
fn holds(sides: usize, round: bool) -> Vec<Hold> {
    let entry = json::parse(include_str!(
        "../../../../content/kinds/construction/plywood_sheet.json"
    ))
    .unwrap();
    let own = Load::of(&entry).unwrap();
    let load = if round { own.reversed().unwrap() } else { own };
    let grips = grips_of(&entry).unwrap();
    let [back, front] = load.places();
    let (front, back) = (Vec3::new(front, 0, 0), Vec3::new(back, 0, 0));
    let places = load.side_places();
    let taken: Vec<[i64; 2]> = places.into_iter().take(sides).collect();
    load.check_sides(
        2 + sides,
        [front.x, 0],
        [back.x, 0],
        [0, 0],
        None,
        &taken
            .iter()
            .zip(3..)
            .map(|(p, n)| (id(n), *p))
            .collect::<Vec<_>>(),
        &grips,
    )
    .unwrap();
    let stood: Vec<(Id, [i64; 2])> = (taken.iter().zip(3..))
        .map(|(p, n)| {
            (
                id(n),
                Carry::place_of(front, back, Vec3::new(p[0], 0, p[1])),
            )
        })
        .collect();
    let held = load.held().unwrap();
    assign(&grips, &own, held, id(1), id(2), &stood).unwrap()
}

fn names(h: &[Hold]) -> Vec<&str> {
    h.iter().map(|h| h.grip.as_str()).collect()
}

/// Each of two to six holds a grip of its own, the two ends the grips they always had.
#[test]
fn i9131_each_of_a_sheets_crew_holds_a_grip_of_its_own() {
    for (round, ends) in [
        (false, ["grip_front", "grip_back"]),
        (true, ["grip_back", "grip_front"]),
    ] {
        for sides in 0..=4 {
            let held = holds(sides, round);
            let mut own = names(&held);
            assert_eq!(own[..2], ends);
            own.sort_unstable();
            own.dedup();
            assert_eq!(own.len(), 2 + sides, "a grip each: {:?}", names(&held));
        }
    }
}
