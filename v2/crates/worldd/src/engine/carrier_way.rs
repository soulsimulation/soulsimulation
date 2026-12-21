//! #8776: whether a body keeps a standing crew's carrier from its place by standing in the way of the load.
use super::{Engine, carry_room, feet};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::time::Micros;
use replica::tree::Tree;
use sim::controller::Controller;
use sim::mover::Body;

/// The way is judged in steps of at most this, µm: the check of one step bounds a turn within it.
const STEP: i64 = 50_000;

impl Engine {
    /// Whether the crew's step would be refused ([`carry_room::clear`], the check every loaded step is given) somewhere
    /// on `walker`'s straight way to `to`, the rest of the crew of carry `a` standing: a body where the load or the
    /// carrier would pass. `None` when it is no carrier with a body, or the load has no place there.
    pub(crate) fn carrier_way_held(
        &self,
        tree: &Tree,
        c: &Controller,
        a: Id,
        (walker, to): (Id, Vec3),
        now: Micros,
    ) -> Option<bool> {
        let carry = self.carries.get(&a)?;
        let [front, back, ..] = self.activities.members(a)? else {
            return None;
        };
        let ends = [front.body, back.body];
        let from = *c.body(walker)?;
        let p = from.pose.position;
        let d = [to.x - p.x, to.z - p.z];
        let steps = d[0].abs().max(d[1].abs()) / STEP + 1;
        let on = |i: i64| -> Body {
            let mut m = from;
            m.pose.position = Vec3::new(p.x + d[0] * i / steps, p.y, p.z + d[1] * i / steps);
            m
        };
        let at = |id: Id, i: i64| {
            if id == walker {
                Some(on(i))
            } else {
                c.body(id).copied()
            }
        };
        let node = |i: i64| {
            let [f, k] = ends.map(|id| at(id, i).and_then(|m| feet(&m)));
            carry.node_at(f?, k?).ok()
        };
        let places_at = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
        for i in 0..steps {
            let samples = [node(i)?, node(i + 1)?];
            let path = |id: Id| Some([at(id, i)?, at(id, i + 1)?]);
            let entries = (&self.loads, &self.grips);
            if !carry_room::clear(
                tree,
                c,
                &path,
                carry,
                ends,
                Some(&samples),
                entries,
                &places_at,
            ) {
                return Some(true);
            }
        }
        Some(false)
    }
}
