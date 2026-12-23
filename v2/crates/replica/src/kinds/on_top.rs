//! What stands on a closed container, told from what is in it (#3915). Both are its children, so a container that keeps
//! what it holds to some asks here which of the two a child is. Nothing is written for it: the child's own place says.
//!
//! - **In a numbered place** a child is on the container when the kind's entry has that place at the kind's full height
//!   or over (a dresser's top), and in it in any other.
//! - **With no numbered place** (set down on it by a Soul or a creator) it is on the container when it rests on it, is
//!   higher than every place its entry has inside, and nothing of the container's own boxes over that spot reaches
//!   higher. A kind with no place inside gives no such height: there it must be as high as the highest box. One at or
//!   beyond a side of all the boxes is on it too: set down on what was up while the container lay on its side.
//! - **On any doubt it is in it,** hidden as everything the container holds: a surface of another thing, a container
//!   with no boxes, one that does not read, a thing at its underside.
//!
//! All of it is read in the container's own frame, so to carry, turn or tip the container changes no answer.

use std::collections::BTreeSet;

use super::solid::{self, Solid};
use crate::encode::Value;
use crate::ids::Id;
use crate::pose::{Pose, Support, Vec3};
use crate::rules::json::Value as Json;
use crate::tree::NodeRef;

/// How far under a top still counts as on it, µm.
const SLACK: i64 = 1_000;

/// Where a child is in the container that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub slot: Option<u64>,
    pub position: Vec3,
    pub support: Support,
}

impl From<&Pose> for At {
    fn from(p: &Pose) -> At {
        At {
            slot: p.frame.slot,
            position: p.position,
            support: p.support,
        }
    }
}

impl At {
    /// Where `n` is; none for the zone's root.
    pub fn of(n: &NodeRef<'_>) -> Option<At> {
        n.place().map(|p| At {
            slot: n.slot(),
            position: p.position,
            support: p.support,
        })
    }
}

/// What a kind's entry says of its places: which are on top of it, and how high those inside go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tops {
    places: BTreeSet<u64>,
    /// The highest place inside, µm; none for a kind with no place inside.
    inside: Option<i64>,
}

/// The height of a point `[x, y, z]`, whole mm; 0 for one not given, as a place's own is.
fn height(point: Option<&Json>) -> i64 {
    match point.and_then(Json::arr).and_then(|a| a.get(1)) {
        Some(Json::Int(y)) => i64::try_from(*y).unwrap_or(0),
        _ => 0,
    }
}

impl Tops {
    /// Read from a kind's entry. Its places are numbered from 1, in the order they are written.
    pub fn of(entry: &Json) -> Tops {
        let bounds = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
        let full = Some(height(bounds)).filter(|h| *h > 0);
        let mut out = Tops::default();
        let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        for (number, (_, slot)) in (1..).zip(slots) {
            let each = slot.get("places_mm").and_then(Json::arr).unwrap_or(&[]);
            let mut heights: Vec<i64> = each.iter().map(|p| height(Some(p))).collect();
            if heights.is_empty() {
                heights.push(height(slot.get("at_mm")));
            }
            if full.is_some_and(|full| heights.iter().all(|y| *y >= full)) {
                out.places.insert(number);
            } else {
                let most = heights.into_iter().max().unwrap_or(0);
                out.inside = out.inside.max(Some(most.saturating_mul(1_000)));
            }
        }
        out
    }

    /// Whether a child of `container` that is `at` stands on it. `boxes`: the container's own ordinary boxes, its field
    /// [`solid::F_SOLIDS`].
    pub fn bears(&self, container: Id, boxes: Option<&Value>, at: &At) -> bool {
        if let Some(slot) = at.slot {
            return self.places.contains(&slot);
        }
        let Support::Surface { surface, .. } = at.support else {
            return false;
        };
        if surface != container {
            return false;
        }
        let Some(Ok(boxes)) = boxes.map(solid::own) else {
            return false;
        };
        let Some(highest) = boxes.iter().map(|b| b.y1).max() else {
            return false;
        };
        let p = at.position;
        if beside(&boxes, p) {
            return true;
        }
        let over = |b: &&Solid| covers(b, p);
        let above_inside = match self.inside {
            Some(inside) => p.y > inside.saturating_add(SLACK),
            None => p.y.saturating_add(SLACK) >= highest,
        };
        let top = boxes.iter().filter(over).map(|b| b.y1).max();
        above_inside && top.is_some_and(|top| p.y.saturating_add(SLACK) >= top)
    }
}

/// Whether `p` is at or beyond a side of all of `boxes`.
fn beside(boxes: &[Solid], p: Vec3) -> bool {
    [(0, p.x), (1, p.z)].into_iter().any(|(axis, at)| {
        let sides = || boxes.iter().flat_map(|b| b.ring).map(|c| c[axis]);
        let (low, high) = (sides().min(), sides().max());
        low.is_some_and(|low| at <= low.saturating_add(SLACK))
            || high.is_some_and(|high| at >= high.saturating_sub(SLACK))
    })
}

/// Whether `p` is over or under box `b`, its edge counted.
fn covers(b: &Solid, p: Vec3) -> bool {
    (0..4).all(|i| {
        let ([ax, az], [bx, bz]) = (b.ring[i], b.ring[(i + 1) % 4]);
        let d = |to: i64, from: i64| i128::from(to) - i128::from(from);
        d(bx, ax) * d(p.z, az) - d(bz, az) * d(p.x, ax) >= 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::Scope;
    use crate::rules::json::parse;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    /// A row `[cx, cz, hx, hz, yaw, y0, y1]`, mm.
    fn boxes(rows: &[[i64; 7]]) -> Value {
        let int = |n: &i64| match u64::try_from(*n) {
            Ok(n) => Value::Uint(n),
            Err(_) => Value::Nint(n.unsigned_abs() - 1),
        };
        let row = |r: &[i64; 7]| Value::Array(r.iter().map(int).collect());
        Value::Array(rows.iter().map(row).collect())
    }

    /// At `[x, y, z]` mm, with no numbered place, resting on `surface`.
    fn set(surface: Id, [x, y, z]: [i64; 3]) -> At {
        At {
            slot: None,
            position: Vec3::new(x * 1_000, y * 1_000, z * 1_000),
            support: Support::Surface { surface, height: 0 },
        }
    }

    fn numbered(slot: u64) -> At {
        At {
            slot: Some(slot),
            position: Vec3::ZERO,
            support: Support::Slot,
        }
    }

    /// The entry's own words, for a kind of any maker: this reads no name.
    fn tops(entry: &str) -> Tops {
        Tops::of(&parse(entry).unwrap())
    }

    /// A kind with a place at its full height and places inside: the number says which.
    #[test]
    fn i3915_a_numbered_place_at_the_full_height_is_on_top_and_any_other_is_inside() {
        let t = tops(
            r#"{"geometry": {"bounds_mm": [800, 600, 400]}, "slots": {
                "shelf": {"at_mm": [0, 300, 0]},
                "lid": {"at_mm": [0, 600, 0], "places_mm": [[-200, 600, 0], [200, 610, 0]]},
                "both": {"places_mm": [[-200, 600, 0], [200, 100, 0]]},
                "nowhere": {}}}"#,
        );
        let b = boxes(&[[0, 0, 400, 200, 0, 0, 600]]);
        let on = |n| t.bears(id(1), Some(&b), &numbered(n));
        assert_eq!(
            [on(1), on(2), on(3), on(4), on(5)],
            [false, true, false, false, false]
        );
        // The number alone is asked: a container whose boxes are not known has the same places.
        assert!(t.bears(id(1), None, &numbered(2)));
        // A kind whose height is not written has no place on top.
        let none = tops(r#"{"slots": {"lid": {"at_mm": [0, 600, 0]}}}"#);
        assert!(!none.bears(id(1), Some(&b), &numbered(1)));
    }

    /// Set down with no number: by what of the container is over that very spot, not by its highest point.
    #[test]
    fn i3915_a_thing_set_down_is_on_top_where_nothing_of_the_container_is_higher() {
        // A lid at 390 between two bands at 425, one place inside at 60.
        let t = tops(
            r#"{"geometry": {"bounds_mm": [950, 636, 540]}, "slots": {"inside": {"at_mm": [0, 60, 0]}}}"#,
        );
        let b = boxes(&[
            [0, 0, 475, 270, 0, 0, 390],
            [-300, 0, 30, 270, 0, 0, 425],
            [300, 0, 30, 270, 0, 0, 425],
        ]);
        let on = |at| t.bears(id(1), Some(&b), &set(id(1), at));
        assert!(on([0, 390, 0]), "on the lid, lower than the bands");
        assert!(on([300, 425, 0]), "on a band");
        assert!(!on([300, 390, 0]), "inside the band");
        assert!(!on([0, 60, 0]), "at the height of its place inside");
        assert!(!on([0, 200, 0]) && !on([0, 0, 0]));
        // Resting on another thing, or on nothing, is no word of standing on this one.
        assert!(!t.bears(id(1), Some(&b), &set(id(2), [0, 390, 0])));
        let mut flying = set(id(1), [0, 390, 0]);
        flying.support = Support::None;
        assert!(!t.bears(id(1), Some(&b), &flying));
        // Boxes that are not there, or do not read: in it.
        assert!(!t.bears(id(1), None, &set(id(1), [0, 390, 0])));
        assert!(!t.bears(id(1), Some(&boxes(&[])), &set(id(1), [0, 390, 0])));
        assert!(!t.bears(id(1), Some(&Value::Uint(1)), &set(id(1), [0, 390, 0])));
    }

    /// An open box: its floor is the only thing over the middle, and what lies there is in it.
    #[test]
    fn i3915_the_floor_of_an_open_box_is_inside_it() {
        let shell = boxes(&[
            [0, 0, 300, 300, 0, 0, 20],
            [-290, 0, 10, 300, 0, 0, 500],
            [290, 0, 10, 300, 0, 0, 500],
        ]);
        let floor = set(id(1), [0, 20, 0]);
        let with = tops(
            r#"{"geometry": {"bounds_mm": [600, 500, 600]}, "slots": {"in": {"at_mm": [0, 20, 0]}}}"#,
        );
        assert!(!with.bears(id(1), Some(&shell), &floor));
        // With no place inside to go by, only the very top is on it.
        let none = tops(r#"{"geometry": {"bounds_mm": [600, 500, 600]}}"#);
        assert!(!none.bears(id(1), Some(&shell), &floor));
        assert!(none.bears(id(1), Some(&shell), &set(id(1), [290, 500, 0])));
    }

    /// Set down on a container that lies on its side: on the side that is up, never in it, and it stays so when the
    /// container is set upright again. All in the container's frame, which is all that is asked.
    #[test]
    fn i3915_a_thing_on_a_container_on_its_side_is_on_it_and_not_in_it() {
        let t = tops(r#"{"geometry": {"bounds_mm": [570, 570, 470]}}"#);
        let b = boxes(&[[0, 0, 285, 235, 0, 0, 570]]);
        let on = |at| t.bears(id(1), Some(&b), &set(id(1), at));
        assert!(
            on([285, 200, 0]) && on([-285, 200, 0]) && on([0, 300, 235]) && on([40, 300, -240])
        );
        assert!(on([0, 570, 0]), "upright, on its top");
        assert!(!on([200, 200, 0]), "within its walls");
        assert!(!on([0, 0, 0]), "at its underside: a doubt, so in it");
        // A box turned about the upright: its own corners are its sides, and only beyond all of it is beside it.
        let turned = boxes(&[[0, 0, 200, 200, 45_000, 0, 500]]);
        let at = |x| t.bears(id(1), Some(&turned), &set(id(1), [x, 100, 0]));
        assert!(!at(0) && !at(200) && at(284));
    }
}
