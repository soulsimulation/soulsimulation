//! Two carriers may already touch opposite ends of the load they took.
//! On a voluntary break-off remember only those original contacts, never
//! infer them from feet under a load after departure or a restart.
use super::*;
use replica::kinds::{sizes::Build, solid::Solid};
use replica::pose::{Pose, Quat};

type Sample = (Vec3, Quat);

pub(super) struct Contacts {
    start: Sample,
    board: Id,
    ground: Id,
    slot: (u64, replica::tree::Place),
    original: [(Id, Pose, Build); 2],
    remaining: grips::Hold,
    boxes: [Solid; 2],
}

fn boxes(tree: &Tree, carry: &Carry, start: Sample) -> Option<[Solid; 2]> {
    let id = (carry.activity, carry.board);
    let (ring, [y0, y1]) = held_outline(tree, id, &carry.load, start)?;
    if carry.lowering_outline(start, 0).ok()? != (ring, [y0, y1]) {
        return None;
    }
    let n = tree.node(tree.handle(carry.board)?)?;
    let slot = n.place()?;
    let p = start.0.plus(start.1.rotate(slot.position).ok()?).ok()?;
    let q = start.1.then(slot.orientation).ok()?;
    if !matches!(q.parts(), [_, 0, _, 0]) {
        return None;
    }
    let [row] = replica::kinds::solid::now(n.fields(), p, q)
        .ok()?
        .try_into()
        .ok()?;
    Some([Solid { ring, y0, y1 }, row])
}

fn standing(c: &Controller, id: Id, ground: Id) -> Option<(Id, Pose, Build)> {
    let p = c.body(id)?.pose;
    (stands_to_hold(c, id)
        && p.frame.node == ground
        && c.input(id)?.stance == sim::controller::Stance::Stand)
        .then_some((id, p, c.build(id)?))
}

impl Engine {
    pub(super) fn retain_contacts(&mut self, tree: &Tree, c: &Controller) {
        self.offset_contacts.retain(|a, pair| {
            self.activities.holder(pair.remaining.body) == Some(*a)
                && self
                    .carries
                    .get(a)
                    .is_some_and(|carry| pair.unchanged(tree, c, carry))
        });
    }
}

impl Contacts {
    pub(super) fn at_leave(
        e: &Engine,
        tree: &Tree,
        c: &Controller,
        carry: &Carry,
        leaving: Id,
    ) -> Option<Self> {
        let a = carry.activity;
        if carry.hoist.is_some()
            || carry.staged.is_some()
            || steps::member_parent(tree, a).is_some()
        {
            return None;
        }
        let &(_, p, q) = carry.track.last()?;
        let start = (p, q);
        let h = holds_on(tree, a)?;
        let [x, y] = h.holds.as_slice() else {
            return None;
        };
        if h.phase != grips::CARRY
            || h.load != carry.board
            || x.body == y.body
            || h.of(leaving).is_none()
        {
            return None;
        }
        let remaining = if x.body == leaving { y } else { x };
        let check = |who| {
            let mut one = h.clone();
            one.holds.retain(|g| g.body == who);
            e.offset_holder(tree, c, carry, &one, start)?;
            standing(c, who, carry.ground)
        };
        let node = tree.node(tree.handle(carry.board)?)?;
        Some(Self {
            start,
            board: carry.board,
            ground: carry.ground,
            slot: (node.slot()?, node.place()?),
            original: [check(x.body)?, check(y.body)?],
            remaining: remaining.clone(),
            boxes: boxes(tree, carry, start)?,
        })
    }

    pub(super) fn still_here(&self, c: &Controller) -> bool {
        self.original
            .iter()
            .all(|p| standing(c, p.0, self.ground) == Some(*p))
    }

    fn original_load(&self, tree: &Tree, carry: &Carry) -> bool {
        carry.board == self.board
            && carry.ground == self.ground
            && tree
                .handle(self.board)
                .and_then(|id| tree.node(id))
                .is_some_and(|n| n.slot() == Some(self.slot.0) && n.place() == Some(self.slot.1))
            && boxes(tree, carry, self.start).as_ref() == Some(&self.boxes)
    }

    // Called on every clock step even during map preparation. Once lost,
    // coming back to the same spot cannot restore this evidence.
    fn unchanged(&self, tree: &Tree, c: &Controller, carry: &Carry) -> bool {
        self.still_here(c)
            && sim::slots::hands::on_load(tree, self.remaining.body)
                .is_some_and(|x| x.activity == carry.activity && x.load == self.board)
            && holds_on(tree, carry.activity).is_some_and(|h| {
                h.load == carry.board
                    && h.phase == grips::CARRY
                    && h.holds.as_slice() == std::slice::from_ref(&self.remaining)
            })
            && self.original_load(tree, carry)
    }

    pub(super) fn opens(&self, tree: &Tree, c: &Controller, carry: &Carry, id: Id) -> bool {
        let Some(h) = carry.hoist else {
            return false;
        };
        let Some(&(_, p, b)) = self.original.iter().find(|r| r.0 == id) else {
            return false;
        };
        if h.phase != sim::activity::carry::Phase::Release("souls:partner-left")
            || !h.clock.offset_release
            || h.from != self.start
            || h.to.1 != h.from.1
            || h.at.1 != h.from.1
            || h.at.0.y != h.from.0.y
            || carry.bend.is_some()
            || carry.remaining_corner().is_some()
            || !self.still_here(c)
            || !self.original_load(tree, carry)
            || !(h.from.0.x.min(h.to.0.x)..=h.from.0.x.max(h.to.0.x)).contains(&h.at.0.x)
            || !(h.from.0.z.min(h.to.0.z)..=h.from.0.z.max(h.to.0.z)).contains(&h.at.0.z)
        {
            return false;
        }
        let Ok(delta) = h.to.0.minus(h.from.0) else {
            return false;
        };
        let d = [delta.x, delta.z];
        self.boxes.iter().all(|s| opens(s, p.position, b, d))
    }
}

// For a single axial translation each coordinate of the gap from the
// feet to this rectangle is constant or grows. This also covers integer
// interpolation and the first few samples sliding along an end face.
fn opens(s: &Solid, p: Vec3, b: Build, [dx, dz]: [i64; 2]) -> bool {
    if (dx == 0) == (dz == 0)
        || p.y >= s.y1
        || i128::from(s.y0) >= i128::from(p.y) + i128::from(b.height_mm) * 1000
        || s.y0 >= s.y1
    {
        return false;
    }
    let [a, _, c, _] = s.ring;
    let mut distance = 0i128;
    let radius = i128::from(b.size.radius_mm()) * 1000;
    for (i, x, step) in [(0, p.x, dx), (1, p.z, dz)] {
        let (lo, hi) = (a[i].min(c[i]), a[i].max(c[i]));
        if lo == hi || s.ring.iter().any(|v| v[i] != lo && v[i] != hi) {
            return false;
        }
        if (x < lo && step < 0) || (x > hi && step > 0) {
            return false;
        }
        let gap = i128::from(x) - i128::from(x.clamp(lo, hi));
        if gap.abs() >= radius {
            return false;
        }
        distance += gap * gap;
    }
    distance > 0 && distance < radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::turning::support_tests::{board_fixture, humanoid};

    #[test]
    fn i9355_a_straight_slide_can_only_open_the_original_end_contacts() {
        let (mut e, mut tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        let key = act.target.unwrap();
        let mut carry = e.carries.remove(&key).unwrap();
        let mut g = holds_on(&tree, key).unwrap();
        let a = g.holds[0].body;
        let b = g.holds[1].body;
        let other = c.ids().find(|id| *id != a && *id != b).unwrap();
        let put = |c: &mut Controller, id, x, z| {
            let mut body = *c.body(id).unwrap();
            let build = c.build(id).unwrap();
            assert!(c.remove(id));
            body.pose.position = Vec3::new(x, 0, z);
            c.add_built(humanoid(), body, build).unwrap();
        };
        put(&mut c, a, 1_350_000, 0);
        put(&mut c, b, -1_350_000, 0);
        // The turn fixture links its crew without starting it. Here both
        // people must really own the activity before either can leave.
        e.activities.next = tree.next();
        e.activities
            .start(
                &mut tree,
                &mut c,
                sim::activity::Ask {
                    at: 5_010_000,
                    soul: act.soul,
                    intent: act.id,
                },
                key,
            )
            .unwrap();
        assert_eq!(e.activities.holder(a), Some(key));
        assert_eq!(e.activities.holder(b), Some(key));
        carry.load.middle.y = 20_000;
        carry.load.half = Vec3::new(1_200_000, 20_000, 100_000);
        carry.held = Some((Vec3::ZERO, Quat::IDENTITY));
        carry.load = carry.load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
        let pair = Contacts::at_leave(&e, &tree, &c, &carry, a).unwrap();
        assert!(Contacts::at_leave(&e, &tree, &c, &carry, other).is_none());
        g.holds.remove(0);
        e.activities.next = tree.next();
        e.activities
            .carry_grips(&mut tree, key, &g, (5_500_000, Actor::World, Cause::World))
            .unwrap();
        assert!(Contacts::at_leave(&e, &tree, &c, &carry, a).is_none());
        assert!(pair.unchanged(&tree, &c, &carry));
        carry.aside = Some([0, 450_000]);
        carry
            .release(&tree, 6_000_000, carry.ground, None, "souls:partner-left")
            .unwrap()
            .unwrap();
        let fits = |c: &Controller, carry: &Carry, proof: Option<&Contacts>| {
            carry_room::offset_free(&tree, c, carry, &carry_room::PlacesAt::new(), proof)
        };
        assert!(!fits(&c, &carry, None));
        assert!(fits(&c, &carry, Some(&pair)));
        let mut wrong = carry.planning_copy();
        wrong.hoist.as_mut().unwrap().at.0.x += 1;
        assert!(!pair.opens(&tree, &c, &wrong, a));
        wrong.hoist.as_mut().unwrap().at.0.x -= 1;
        wrong.board = other;
        assert!(!pair.opens(&tree, &c, &wrong, a));
        wrong.board = carry.board;
        wrong.hoist.as_mut().unwrap().to.0.x += 1;
        assert!(!fits(&c, &wrong, Some(&pair)));
        wrong.hoist.as_mut().unwrap().to.0.x -= 2;
        assert!(!fits(&c, &wrong, Some(&pair)));
        wrong.hoist.as_mut().unwrap().to.1 = Quat::from_yaw_mdeg(1_000).unwrap();
        assert!(!pair.opens(&tree, &c, &wrong, a));
        put(&mut c, other, 1_350_000, 0);
        assert!(!fits(&c, &carry, Some(&pair)));
        put(&mut c, other, 8_000_000, 0);
        put(&mut c, a, 1_350_000, 1);
        assert!(!pair.opens(&tree, &c, &carry, b));
        assert!(!fits(&c, &carry, Some(&pair)));
        e.carries.insert(key, carry);
        e.offset_contacts.insert(key, pair);
        e.retain_contacts(&tree, &c);
        put(&mut c, a, 1_350_000, 0);
        e.retain_contacts(&tree, &c);
        assert!(!fits(&c, &e.carries[&key], e.offset_contacts.get(&key)));
    }
}

/// A cancelled pickup may leave walkable stock exactly where it lay
/// under the people who already held its ends. No movement is allowed.
/// This proof is made only at the successful pickup, never on recovery.
pub(super) struct Pickup {
    original: Facts,
    contacts: Vec<Id>,
}

impl Pickup {
    pub(super) fn capture(
        e: &Engine,
        t: &Tree,
        c: &Controller,
        k: &Carry,
        now: Micros,
    ) -> Option<Self> {
        let original = Facts::read(e, t, c, k)?;
        if original.members.len() < 2 || (original.members.len() as u64) < k.load.crew {
            return None;
        }
        let mut contacts =
            crate::setdown::descent_blockers(t, (&e.entries, now), c, k.ground, &original.boxes, 0)
                .ok()?;
        contacts.retain(|id| original.hands.of(*id).is_some());
        (!contacts.is_empty()).then_some(Self { original, contacts })
    }

    pub(super) fn current(&self, e: &Engine, t: &Tree, c: &Controller, k: &Carry) -> bool {
        Facts::read(e, t, c, k).as_ref() == Some(&self.original)
    }

    pub(super) fn standing(&self, c: &Controller) -> bool {
        self.original
            .feet
            .iter()
            .all(|f| standing(c, f.0, f.1.frame.node) == Some(*f))
    }

    // A disconnection has already removed its member from the engine
    // but the grip edit is written at the end of this same tick. Retain
    // only through this one gap, never use the proposed tree to release.
    pub(super) fn awaiting_loss(
        &self,
        e: &Engine,
        t: &Tree,
        c: &Controller,
        k: &Carry,
        now: Micros,
    ) -> bool {
        let after = &self.original.hands;
        if after.since != now || after.holds.is_empty() || !e.returning_pickup(k) {
            return false;
        }
        let Some(before) = holds_on(t, k.activity) else {
            return false;
        };
        before.load == after.load
            && before.phase == after.phase
            && before.until == after.until
            && before.holds.len() > after.holds.len()
            && after.holds.iter().all(|g| before.of(g.body) == Some(g))
            && e.as_written(t)
                .is_some_and(|pending| self.current(e, &pending, c, k))
    }

    pub(super) fn held_by(&self, id: Id) -> bool {
        self.contacts.contains(&id)
    }
}

impl Engine {
    /// The parent can be removed before the carrying child. Verify the
    /// exact join and every contact while both are still live.
    pub(super) fn before_lift_loss(
        &self,
        t: &Tree,
        c: &Controller,
        soul: Id,
        body: Option<Id>,
    ) -> Option<(Id, Id)> {
        self.lift_contacts.iter().find_map(|(&a, p)| {
            let member = p
                .original
                .members
                .iter()
                .find(|m| m.soul == soul && body.is_none_or(|id| id == m.body))?;
            let k = self
                .carries
                .get(&a)
                .or_else(|| self.carry_landings.get(&a).map(|r| &r.0))?;
            (self.returning_pickup(k) && p.current(self, t, c, k)).then_some((a, member.body))
        })
    }

    /// Never learn a new overlap from departure. Only the departing
    /// person may be missing and every survivor must still be unchanged.
    pub(super) fn after_lift_loss(
        &mut self,
        t: &Tree,
        c: &Controller,
        loss: Option<(Id, Id)>,
        now: Micros,
    ) {
        let Some((a, id)) = loss else { return };
        let Some(mut p) = self.lift_contacts.remove(&a) else {
            return;
        };
        let old = &mut p.original;
        old.hands.holds.retain(|g| g.body != id);
        old.hands.since = now;
        old.feet.retain(|f| f.0 != id);
        old.members.retain(|m| m.body != id);
        p.contacts.retain(|x| *x != id);
        if !p.contacts.is_empty()
            && self.activities.holder(id) != Some(a)
            && self
                .carries
                .get(&a)
                .is_some_and(|k| p.current(self, t, c, k))
        {
            self.lift_contacts.insert(a, p);
        }
    }
}

#[derive(PartialEq, Eq)]
struct Facts {
    parent: Id,
    target: (Id, u64),
    load: Load,
    place: replica::tree::Place,
    start: Sample,
    boxes: [Solid; 2],
    hands: Holds,
    members: Vec<replica::activity::Member>,
    feet: Vec<(Id, Pose, Build)>,
}

impl Facts {
    fn read(e: &Engine, t: &Tree, c: &Controller, k: &Carry) -> Option<Self> {
        let a = k.activity;
        let h = k.hoist?;
        let start = h.from;
        if !k.back
            || h.at != start
            || k.staged.is_some()
            || k.aside.is_some()
            || h.rest.0 != k.ground
            || !(k.lifting()
                || h.phase == sim::activity::carry::Phase::Release(super::LIFT_RETURN)
                    && h.to == start)
        {
            return None;
        }
        let parent = steps::member_parent(t, a)?;
        let target = goal_of(t, a)?;
        let n = t.node(t.handle(k.board)?)?;
        let place = n.place()?;
        let p = start.0.plus(start.1.rotate(place.position).ok()?).ok()?;
        let q = start.1.then(place.orientation).ok()?;
        if h.rest != (k.ground, p, q) {
            return None;
        }
        let boxes = boxes(t, k, start)?;
        let hands = holds_on(t, a)?;
        let members = e.activities.members(a)?;
        if hands.phase != grips::LIFT
            || hands.load != k.board
            || members.is_empty()
            || members.len() != hands.holds.len()
        {
            return None;
        }
        let mut feet = Vec::new();
        for m in members {
            let g = hands.of(m.body)?;
            if e.follower_join(t, m.body, m.soul) != Some((a, m.intent))
                || sim::slots::hands::on_load(t, m.body)?.hands != g.needs()
            {
                return None;
            }
            let mut one = hands.clone();
            one.holds.retain(|x| x.body == m.body);
            e.offset_holder(t, c, k, &one, start)?;
            let f = standing(c, m.body, k.ground)?;
            let y = f.1.position.y;
            if !matches!(f.1.support,replica::pose::Support::Surface {surface,height:0} if surface==k.ground)
                || boxes
                    .iter()
                    .any(|b| b.y0 < y || b.y1 > y + sim::ground::BODY_LOW * 1000)
            {
                return None;
            }
            feet.push(f);
        }
        Some(Self {
            parent,
            target,
            load: k.load,
            place,
            start,
            boxes,
            hands,
            members: members.to_vec(),
            feet,
        })
    }
}
