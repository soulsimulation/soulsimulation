//! #9422. Only a pair already holding its load under the same carry
//! can take a step together. Also check their actual relative motion
//! after a walk stops, while a standing order can still try to catch up.
use super::*;
use replica::encode::Value;
use replica::kinds::solid;
use replica::pose::Quat;
use sim::activity::carry::clear::{Stands, keeps_clear};
use sim::mover::Body;

impl CarryJoint<'_> {
    pub(super) fn pair_for(&self, body: Id, order: Id) -> Option<(Id, Id, Id)> {
        let e = &self.e;
        let crew = e.activities.holder(body)?;
        let f = self.follows?.get(&(crew, body))?;
        let led = f.led;
        if f.order != order
            || e.carries.get(&crew)?.board != f.board
            || led.front == body
            || e.activities.holder(led.front) != Some(crew)
            || e.led.get(&crew) != Some(&led)
            || led.out_from != led.out
            || e.kept.contains_key(&crew)
        {
            return None;
        }
        let [x, y] = e.activities.members(crew)? else {
            return None;
        };
        let ends = [x.body, y.body];
        if !ends.contains(&body) || !ends.contains(&led.front) {
            return None;
        }
        held_pair(2, self.live, e.carries.get(&crew)?, ends)?;
        Some((crew, led.front, led.walk))
    }
}

pub(super) fn held_pair(count: usize, tree: &Tree, c: &Carry, ends: [Id; 2]) -> Option<Holds> {
    if count != 2
        || c.hoist.is_some()
        || !c.back
        || c.across
        || !c.sides.is_empty()
        || c.held.is_none()
    {
        return None;
    }
    let h = holds_on(tree, c.activity)?;
    if h.load != c.board || h.phase != grips::CARRY || h.holds.len() != 2 {
        return None;
    }
    for body in ends {
        h.of(body)?;
        let bond = sim::slots::hands::on_load(tree, body)?;
        if bond.activity != c.activity || bond.load != c.board {
            return None;
        }
    }
    Some(h)
}

pub(super) fn clear(
    tree: &Tree,
    c: &Controller,
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
    carry: &Carry,
    samples: [(Vec3, Quat); 2],
    holds: Holds,
    grips: &BTreeMap<String, Vec<Grip>>,
) -> bool {
    let Some(board) = tree.handle(carry.board).and_then(|k| tree.node(k)) else {
        return false;
    };
    let Some(slot) = board.place() else {
        return false;
    };
    let entries = grips
        .for_kind(board.kind().as_str())
        .map_or(&[][..], Vec::as_slice);
    let rows = match board.fields().get(&solid::F_SOLIDS) {
        Some(Value::Array(s)) => s.as_slice(),
        None => &[],
        _ => return false,
    };
    let pose = |p: Vec3, q: Quat| {
        Some((
            p.plus(q.rotate(slot.position).ok()?).ok()?,
            q.then(slot.orientation).ok()?,
        ))
    };
    let safe = |h: &grips::Hold| {
        let body = h.body;
        let [a, b] = path(body)?;
        let point = |v| carry_room::point(tree, carry.ground, v, None);
        let (start, end) = (point(a)?, point(b)?);
        if start == end && samples[0] == samples[1] {
            return Some(true);
        }
        let build = c.build(body)?;
        let holder = Stands {
            body,
            feet: start,
            radius: build.size.radius_mm() * 1000,
            height: build.height_mm * 1000,
        };
        let local = |v| slot.position.plus(slot.orientation.rotate(v).ok()?).ok();
        let hands = if crate::assembly::authored_hands(entries, h) {
            h.hands
        } else {
            [h.middle(); 2]
        };
        let support = [
            feet_on(tree, carry.ground, &a)?,
            feet_on(tree, carry.ground, &b)?,
        ];
        if !carry_room::reaches(
            support,
            sim::slots::standing_reach(build),
            [local(hands[0])?, local(hands[1])?],
            samples,
        )? {
            return Some(false);
        }
        // The slot supplies the load's transform. Check its full bounds
        // and each recorded box separately, preserving openings and odd
        // half-sides. No solid is inferred for an absent or empty row.
        if !keeps_clear(samples, holder, end, |p, q| {
            let (at, rot) = pose(p, q)?;
            solid::corners(carry.load.middle, carry.load.half, at, rot).ok()
        })? {
            return Some(false);
        }
        for row in rows {
            if !keeps_clear(samples, holder, end, |p, q| {
                let (at, rot) = pose(p, q)?;
                solid::row_corners(row, at, rot).ok()
            })? {
                return Some(false);
            }
        }
        Some(true)
    };
    holds.holds.iter().all(|h| safe(h) == Some(true))
}
