//! Ground that is worked on (#11441): while a joint activity puts something up or takes it apart, nobody lies down to
//! sleep where its crews work. The world gives each such ground ([`super::Slots::work_on`]); whoever lies there already
//! is left alone, for nobody moves a sleeper.
use std::collections::BTreeSet;

use replica::effects::Refusal;
use replica::ids::Id;
use replica::kinds::sizes::Build;
use replica::pose::Vec3;
use replica::world_model::show;

use super::{PlaceAt, Slots};
use crate::controller::Stance;

type R<T> = Result<T, Refusal>;

/// The refusal of lying down in a place that stands on ground worked on.
pub const PLACE_WORKED_ON: &str = "place-worked-on";

/// The ground one activity works on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worked {
    /// The activity.
    pub by: Id,
    /// The node its ground is.
    pub floor: Id,
    /// Stretches on that ground, x and z in µm, and how far the edge of a body stays off each.
    pub ways: Vec<([Vec3; 2], i64)>,
    /// The floors of what it works on: all of each is worked on.
    pub up: BTreeSet<Id>,
    /// The middle of what it works on, on `floor`, x and z in µm.
    pub middle: [i64; 2],
}

impl Worked {
    /// Whether a body of radius `radius` µm at point `p` (x, z µm) of node `on` is on it.
    pub fn holds(&self, (on, [x, z]): (Id, [i64; 2]), radius: i64) -> bool {
        let at = Vec3::new(x, 0, z);
        self.up.contains(&on)
            || on == self.floor
                && (self.ways.iter())
                    .any(|([a, b], by)| crate::spots::to_segment(at, *a, *b) < by + radius)
    }
}

impl Slots {
    /// The grounds that are worked on from now.
    pub fn work_on(&mut self, grounds: Vec<Worked>) {
        self.worked = grounds;
    }

    /// The grounds that are worked on now.
    pub fn worked(&self) -> &[Worked] {
        &self.worked
    }

    /// Whether a body of radius `radius` µm at point `p` (x, z µm) of node `on` is on ground worked on.
    pub fn worked_at(&self, at: (Id, [i64; 2]), radius: i64) -> bool {
        self.worked.iter().any(|w| w.holds(at, radius))
    }

    /// Refuses [`PLACE_WORKED_ON`] to `body` lying down in slot `slot` of `thing`, or in any with none named, where every
    /// place asked about stands on ground worked on. Not to one that lies in that thing already.
    pub fn may_lie(&self, body: Id, thing: Id, slot: Option<u64>) -> R<()> {
        if self.worked.is_empty()
            || self.held_by(body) == Some(thing) && self.stance(body) == Some(Stance::Lie)
        {
            return Ok(());
        }
        let build = self.builds.get(&body).copied().unwrap_or(Build::STANDARD);
        let radius = build.size.radius_mm() * 1000;
        let on = |at: &PlaceAt| self.worked_at((at.floor, [at.point.x, at.point.z]), radius);
        let mut asked = (self.places.range((thing, 0)..=(thing, u64::MAX)))
            .filter(|((_, s), _)| slot.is_none_or(|slot| slot == *s))
            .map(|(_, at)| at)
            .peekable();
        if asked.peek().is_none() || !asked.all(on) {
            return Ok(());
        }
        Err(Refusal {
            name: PLACE_WORKED_ON,
            detail: format!(
                "{}: nobody lies down there while something is built or taken apart round it, for nobody moves a \
                 sleeper; next: lie down somewhere else, or here once that work is over",
                show(thing)
            ),
        })
    }
}
