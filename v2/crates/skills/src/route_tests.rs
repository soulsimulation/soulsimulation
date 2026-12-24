//! #9252: round whom a walker keeps to a way: somebody who stands there; not one who waits their turn at a link, nor
//! what the world gives no distance at rest for (a load held still, somebody in a seat). `cargo test -p skills route`.

use std::collections::BTreeMap;

use super::*;
use replica::effects::{Event, Refusal};
use replica::host::Seen;
use replica::ids::Scope;

const SPACE: i64 = 300_000;
const GOAL: Vec3 = Vec3 {
    x: 0,
    y: 0,
    z: 2_000_000,
};
/// The walker came from here and stands at the point beside the body, which stands at the origin.
const FROM: Vec3 = Vec3 {
    x: 0,
    y: 0,
    z: -420_000,
};
const BESIDE_IT: Vec3 = Vec3 {
    x: -400_000,
    y: 0,
    z: 0,
};

fn id(n: u64) -> Id {
    Id::new(Scope([9; 16]), n).unwrap()
}

/// Open ground, on which the world's way to the goal leads through the gap behind the body.
struct Gap {
    /// The world's next turn on the way to [`GOAL`].
    way: Vec3,
    mark: Option<Value>,
    apart: Option<i64>,
}

impl Host for Gap {
    fn now(&self) -> Micros {
        0
    }
    fn body(&self) -> Id {
        id(1)
    }
    fn read(&self, node: Id) -> Option<Seen> {
        Some(Seen {
            id: node,
            kind: Name::new("souls:body").unwrap(),
            parent: None,
            position: Vec3::ZERO,
            fields: self
                .mark
                .iter()
                .map(|m| (F_WAITING, m.clone()))
                .collect::<BTreeMap<_, _>>(),
        })
    }
    fn ask(&self, q: &Ask) -> Option<Answer> {
        match q {
            Ask::Toward { to, .. } if *to == GOAL => Some(Answer::Point(self.way)),
            Ask::Toward { to, .. } => Some(Answer::Point(*to)),
            _ => None,
        }
    }
    fn apart(&self, _: Id) -> Option<i64> {
        self.apart
    }
    fn set_timer(&mut self, _: Micros, _: Name) -> Id {
        unreachable!()
    }
    fn clear_timer(&mut self, _: Id) {}
    fn draw(&mut self) -> u64 {
        unreachable!()
    }
    fn control(&mut self, _: ControllerInput) {}
    fn cross(&mut self, _: Id, _: i64) {}
    fn emit(&mut self, _: Vec<Change>, _: Option<Event>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// Beside the body with `left` ticks of its way there left: the next point it walks to, and whether it is still on a
/// way round.
fn beside(mut g: Gap, left: u32) -> (Option<Vec3>, bool) {
    let b = Near {
        id: id(2),
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        end: false,
    };
    let leg = Leg {
        to: GOAL,
        link: None,
    };
    let mut r = Route::new(vec![leg], 1_400_000, 50_000);
    r.round = r.begin_round(&g, b, &[b], SPACE, (FROM, BESIDE_IT), false);
    let on = r.on_round(
        &mut g,
        (BESIDE_IT, GOAL),
        (BESIDE_IT, left),
        &[b],
        |_: &Near| SPACE,
    );
    (on.map(|(s, _)| s), r.round.is_some())
}

#[test]
fn i9252_a_way_is_kept_round_somebody_who_stands_there_only() {
    let gap = |mark, apart| Gap {
        way: Vec3::new(300_000, 0, 300_000),
        mark,
        apart,
    };
    let (on, kept) = beside(gap(None, Some(549_000)), 10);
    let s = on.expect("round one who stands there");
    assert!(kept && s.x < 0 && s.z > 0, "on round it: {s:?}");
    let mark = Value::Array(vec![id(3).to_value(), Value::Uint(500_000)]);
    assert_eq!(
        beside(gap(Some(mark), Some(549_000)), 10),
        (None, false),
        "one who waits their turn at a link"
    );
    assert_eq!(
        beside(gap(None, None), 10),
        (None, false),
        "one the world gives no distance at rest for"
    );
}

/// #10258: somebody lying is three points under one id, here with the feet at the origin and the rest along x. A way
/// round the feet goes on round them, and is that body's one way: another begins from none of its points.
#[test]
fn i9252_a_way_is_kept_round_the_feet_of_one_who_lies() {
    let point = |x, end| Near {
        id: id(2),
        position: Vec3::new(x, 0, 0),
        velocity: Vec3::ZERO,
        end,
    };
    let feet = point(0, true);
    let near = [point(600_000, false), feet, point(1_200_000, true)];
    let mut g = Gap {
        way: Vec3::new(300_000, 0, 300_000),
        mark: None,
        apart: Some(549_000),
    };
    let leg = Leg {
        to: GOAL,
        link: None,
    };
    let mut r = Route::new(vec![leg], 1_400_000, 50_000);
    r.round = r.begin_round(&g, feet, &near, SPACE, (FROM, BESIDE_IT), false);
    let ways = ((BESIDE_IT, GOAL), (BESIDE_IT, 10));
    let on = r.on_round(&mut g, ways.0, ways.1, &near, |_: &Near| SPACE);
    let (s, _) = on.expect("on round the feet");
    assert!(r.round.is_some() && s.x < 0 && s.z > 0, "{s:?}");
    for b in near {
        let again = r.begin_round(&g, b, &near, SPACE, (FROM, BESIDE_IT), false);
        assert!(again.is_none(), "once while it lies there: {b:?}");
    }
}

/// The world still looks for the way on and answers with the walker's own place: it waits its ticks there, and then is
/// on no way round any more.
#[test]
fn i9252_a_way_round_ends_when_its_ticks_run_out() {
    let looking = || Gap {
        way: BESIDE_IT,
        mark: None,
        apart: Some(549_000),
    };
    assert_eq!(beside(looking(), 1), (Some(BESIDE_IT), true));
    assert_eq!(beside(looking(), 0), (None, false));
}
