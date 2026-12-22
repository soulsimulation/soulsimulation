//! Two carriers may already touch opposite ends of the load they took.
//! On a voluntary break-off remember only those original contacts, never
//! infer them from feet under a load after departure or a restart.
use super::*;
use replica::kinds::{sizes::Build, solid::Solid};
use replica::pose::{Pose, Quat};

type Sample = (Vec3, Quat);

pub(super) struct Contacts {
    start: Sample,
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
        Some(Self {
            start,
            original: [check(x.body)?, check(y.body)?],
            remaining: remaining.clone(),
            boxes: boxes(tree, carry, start)?,
        })
    }

    // Called on every clock step even during map preparation. Once lost,
    // coming back to the same spot cannot restore this evidence.
    pub(super) fn unchanged(&self, tree: &Tree, c: &Controller, carry: &Carry) -> bool {
        self.original
            .iter()
            .all(|p| standing(c, p.0, carry.ground) == Some(*p))
            && holds_on(tree, carry.activity).is_some_and(|h| {
                h.load == carry.board
                    && h.phase == grips::CARRY
                    && h.holds.as_slice() == std::slice::from_ref(&self.remaining)
            })
            && boxes(tree, carry, self.start).as_ref() == Some(&self.boxes)
    }

    pub(super) fn opens(&self, tree: &Tree, c: &Controller, carry: &Carry, id: Id) -> bool {
        let Some(h) = carry.hoist else {
            return false;
        };
        let Some(&(_, p, b)) = self.original.iter().find(|r| r.0 == id) else {
            return false;
        };
        if h.from != self.start
            || h.to.1 != h.from.1
            || h.at.1 != h.from.1
            || h.at.0.y != h.from.0.y
            || carry.bend.is_some()
            || carry.remaining_corner().is_some()
            || standing(c, id, carry.ground) != Some((id, p, b))
            || boxes(tree, carry, h.from).as_ref() != Some(&self.boxes)
        {
            return false;
        }
        let d = [h.to.0.x - h.from.0.x, h.to.0.z - h.from.0.z];
        {let ok=self.boxes.iter().all(|s| opens(s,p.position,b,d));eprintln!("EDGE admits {:?} {:?} {} {ok}",h.at.0,d,id.counter());ok}
    }
}

// For a single axial translation each coordinate of the gap from the
// feet to this rectangle is constant or grows. This also covers integer
// interpolation and the first few samples sliding along an end face.
fn opens(s: &Solid, p: Vec3, b: Build, [dx, dz]: [i64; 2]) -> bool {
    if (dx == 0) == (dz == 0) || p.y >= s.y1 || s.y0 >= p.y + b.height_mm * 1000 || s.y0 >= s.y1 {
        return false;
    }
    let [a, _, c, _] = s.ring;
    let mut distance = 0i128;
    for (i, x, step) in [(0, p.x, dx), (1, p.z, dz)] {
        let (lo, hi) = (a[i].min(c[i]), a[i].max(c[i]));
        if lo == hi || s.ring.iter().any(|v| v[i] != lo && v[i] != hi) {
            return false;
        }
        if (x < lo && step < 0) || (x > hi && step > 0) {
            return false;
        }
        let gap = i128::from(x) - i128::from(x.clamp(lo, hi));
        distance += gap * gap;
    }
    distance > 0 && distance < i128::from(b.size.radius_mm() * 1000).pow(2)
}
