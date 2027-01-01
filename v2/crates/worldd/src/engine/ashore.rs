//! A boat put down where somebody in it can step ashore ([`crate::ashore`], #11169).

use super::*;
use replica::effects::{Body, TransferRec};

impl Engine {
    /// Boat `thing` is put down at `at`, where it stands on its course, turned as it is, whoever sits in it with it: it lies
    /// there on `course`, its own from now on, and nobody steers it any more. Once: nothing while that waits to be written.
    pub(crate) fn lies_ashore(
        &mut self,
        live: &Tree,
        thing: Id,
        at: Vec3,
        course: &replica::schedule::course::Course,
        now: Micros,
    ) -> R<()> {
        use crate::carrier::{entry, put_down, set};
        let leaves = |e: &Effect| match &e.body {
            Body::Transfer(TransferRec::Leave { node, .. }) => *node == thing,
            _ => false,
        };
        if self.out.iter().any(leaves) {
            return Ok(());
        }
        let side = (live.handle(thing).and_then(|h| live.node(h)))
            .and_then(|n| n.place())
            .and_then(|p| p.orientation.rotate(Vec3::new(1_000_000, 0, 0)).ok())
            .ok_or_else(|| refusal("not-a-carrier", show(thing)))?;
        let yaw = sim::activity::places::yaw_of(side.x, side.z)?;
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        let world = (Cause::World, Actor::World);
        let mut out = put_down(live, &self.header, transfer, thing, at, yaw, now, world)?;
        let none = Value::Map(BTreeMap::new());
        let what = vec![
            set(thing, replica::schedule::F_COURSE, course.to_value()),
            set(thing, replica::schedule::F_STEER, none),
        ];
        out.push(entry(live, thing, what, now, world.0, world.1)?);
        self.out.extend(out);
        self.ashore.insert(thing);
        Ok(())
    }

    /// What was put down ashore is written, or was refused: from now on nothing takes a boat from under whoever sits in it.
    pub(crate) fn ashore_written(&mut self) {
        self.ashore.clear();
    }
}
