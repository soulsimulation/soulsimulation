//! #9422. Only a pair already holding its load under the same carry
//! can take a step together. Also check their actual relative motion
//! after a walk stops, while a standing order can still try to catch up.
use super::*;
use replica::encode::Value;
use replica::kinds::solid;
use replica::pose::Quat;
use sim::activity::carry::clear::{Stands, keeps_clear};
use sim::mover::Body;

/// A geometric condition of the current walk, never movement authority.
/// The crew owns the leg and the leg already names its front and walk.
/// Preserve which end each carrier held, including when the back leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FixedPair {
    board: Id,
    ends: [Id; 2],
    back_leads: bool,
}

impl Led {
    pub(super) fn covers(&self, board: Id, ends: [Id; 2]) -> bool {
        self.fixed
            == Some(FixedPair {
                board,
                ends,
                back_leads: self.front == ends[1],
            })
            && self.out_from == self.out
            && ends.contains(&self.front)
    }
}

pub(super) fn fixed_pair(
    e: &Engine,
    crew: Id,
    lead: Id,
    turn: Option<[i64; 2]>,
    start: i64,
    end: i64,
) -> Option<FixedPair> {
    if start != end {
        return None;
    }
    let carry = e.carries.get(&crew)?;
    let [first, last] = e.activities.members(crew)? else {
        return None;
    };
    let ends = [first.body, last.body];
    let leader = ends.iter().position(|&body| body == lead)?;
    let other = 1 - leader;
    let a = crew_place(carry, leader, lead, start)?;
    let b = crew_place(carry, other, ends[other], end)?;
    let place = [b[0].checked_sub(a[0])?, b[1].checked_sub(a[1])?];
    let (f, b) = carry.ends().ok()??;
    let heading = [f[0].checked_sub(b[0])?, f[1].checked_sub(b[1])?];
    if heading == [0, 0] || turn.is_some_and(|to| on_plan(place, to) != on_plan(place, heading)) {
        return None;
    }
    Some(FixedPair {
        board: carry.board,
        back_leads: leader == 1,
        ends,
    })
}

// Do not use a step across frames to establish a fixed pair.
pub(super) fn same_space(
    ground: Id,
    ends: [Id; 2],
    path: &dyn Fn(Id) -> Option<[Body; 2]>,
) -> bool {
    ends.into_iter().all(|body| {
        path(body).is_some_and(|p| {
            p.iter()
                .all(|b| b.pose.frame.node == ground && b.pose.frame.slot.is_none())
        })
    })
}

impl CarryJoint<'_> {
    pub(super) fn pair_for(&self, body: Id, order: Id, offset: [i64; 2]) -> Option<(Id, Id, Id)> {
        let e = &self.e;
        let crew = e.activities.holder(body)?;
        let f = self.follows?.get(&(crew, body))?;
        let led = f.led;
        if !f.keeps_offset(
            order,
            *e.led.get(&crew)?,
            e.carries.get(&crew)?.board,
            offset,
        ) || led.front == body
            || e.activities.holder(led.front) != Some(crew)
            || e.kept.contains_key(&crew)
        {
            return None;
        }
        let [x, y] = e.activities.members(crew)? else {
            return None;
        };
        let ends = [x.body, y.body];
        if !led.covers(e.carries.get(&crew)?.board, ends)
            || !ends.contains(&body)
            || !ends.contains(&led.front)
        {
            return None;
        }
        held_pair(2, self.live, e.carries.get(&crew)?, ends)?;
        Some((crew, led.front, led.walk))
    }
}

/// #9404. The last sample of a lift can already be staged while
/// the write that publishes its end is still pending. Keep that
/// sample in the same stance through additional controller steps.
pub(super) fn lifting_pair(
    tree: &Tree,
    controller: &Controller,
    c: &Carry,
    members: &[replica::activity::Member],
    grips: &BTreeMap<String, Vec<Grip>>,
) -> Option<([Id; 2], Holds)> {
    if !c.lifting() && c.staged.and_then(|s| s.lift).is_none() {
        return None;
    }
    let [a, b] = members else {
        return None;
    };
    let ends = [a.body, b.body];
    let feet = |body| feet_on(tree, c.ground, controller.body(body)?);
    if feet(a.body)?.y != feet(b.body)?.y {
        return None;
    }
    let h = pair(tree, c, ends, grips::LIFT)?;
    let board = tree.node(tree.handle(c.board)?)?;
    let entries = grips
        .for_kind(board.kind().as_str())
        .map_or(&[][..], Vec::as_slice);
    if h.holds
        .iter()
        .any(|hold| crate::assembly::authored_hands(entries, hold))
    {
        return None;
    }
    Some((ends, h))
}

pub(super) const LIFT_STOP: &str = "the carriers cannot keep their grip and room through this lift";

/// The controller and the engine's first or motionless tick must
/// check the same load. Read the actual endpoint from the stance,
/// including the lower limit on its bottom corner.
pub(super) fn lift_clear(
    tree: &Tree,
    controller: &Controller,
    carry: &Carry,
    [front, back]: [Vec3; 2],
    at: Micros,
    holds: &Holds,
    grips: &BTreeMap<String, Vec<Grip>>,
) -> bool {
    let still = |id| Some([*controller.body(id)?; 2]);
    let safe = |pair| clear(tree, controller, &still, carry, pair, holds, grips);
    let Ok(target) = carry.node_at(front, back) else {
        return false;
    };
    let Ok(step) = carry.step_samples(at, target) else {
        return false;
    };
    if let Some(h) = carry.hoist
        && (h.at == h.from || h.to != target)
    {
        let Ok(end) = carry.floored(h.floor, target) else {
            return false;
        };
        if !safe([h.at, end]) {
            return false;
        }
    }
    safe(step)
}

pub(super) fn held_pair(count: usize, tree: &Tree, c: &Carry, ends: [Id; 2]) -> Option<Holds> {
    if count != 2 || c.hoist.is_some() {
        return None;
    }
    pair(tree, c, ends, grips::CARRY)
}

fn pair(tree: &Tree, c: &Carry, ends: [Id; 2], phase: &str) -> Option<Holds> {
    if !c.back || c.across || !c.sides.is_empty() || c.held.is_none() {
        return None;
    }
    let h = holds_on(tree, c.activity)?;
    if h.load != c.board || h.phase != phase || h.holds.len() != 2 {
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
    holds: &Holds,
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
        if !keeps_clear(samples, holder, end, slot.position, |p, q| {
            let (at, rot) = pose(p, q)?;
            solid::corners(carry.load.middle, carry.load.half, at, rot).ok()
        })? {
            return Some(false);
        }
        for row in rows {
            if !keeps_clear(samples, holder, end, slot.position, |p, q| {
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

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    #[test]
    fn i9404_the_controller_cannot_walk_off_before_the_lift_is_written() {
        lift_trial(None);
    }

    #[test]
    fn i9404_a_changed_endpoint_cannot_run_ahead_of_the_last_safe_sample() {
        lift_trial(Some(false));
        lift_trial(Some(true));
    }

    fn lift_trial(fail_after_stage: Option<bool>) {
        use crate::engine::turning::support_tests::{board_fixture, town};
        use replica::effects::{Actor, Cause};
        use sim::controller::Joint;
        let (mut e, mut tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        let key = act.target.unwrap();
        let town = town(&e, &tree, &act);
        let mut holds = holds_on(&tree, key).unwrap();
        let [front, back] =
            [holds.holds[0].body, holds.holds[1].body].map(|id| c.body(id).unwrap().pose.position);
        let carry = e.carries.get_mut(&key).unwrap();
        let lay = (Vec3::ZERO, Quat::IDENTITY);
        let target = carry.node_at(front, back).unwrap();
        carry.back = true;
        let (start, finish) = carry
            .take_up(
                6_000_000,
                lay,
                target,
                3_000_000,
                (carry.ground, lay.0, lay.1),
                false,
            )
            .unwrap();
        holds.phase = grips::LIFT.into();
        holds.since = start;
        holds.until = None;
        e.activities.next = tree.next();
        e.activities
            .carry_grips(&mut tree, key, &holds, (start, Actor::World, Cause::World))
            .unwrap();
        let step = |id| {
            let before = *c.body(id)?;
            let mut after = before;
            after.pose.position.x += 50_000;
            Some([before, after])
        };
        e.activities.stream.clear();
        e.take_lifting.insert(key);
        if let Some(staged) = fail_after_stage {
            let now = start + 100_000;
            if staged {
                let mut joint = e.joint(&tree, &town.versions);
                joint.crews(start + 50_000);
                assert!(!joint.admit(key, start + 50_000, &c, &step));
                assert!(joint.e.carries[&key].staged.is_some());
            }
            // The original recorded end is still in reach, but the
            // load's current offset no longer brings it to that end.
            let carry = e.carries.get_mut(&key).unwrap();
            let last = carry.hoist.unwrap().at;
            carry.held.as_mut().unwrap().0.x += 1_000_000;
            if staged {
                let mut joint = e.joint(&tree, &town.versions);
                joint.crews(now);
                assert!(!joint.admit(key, now, &c, &step));
                assert_eq!(joint.e.joint_held[&key].said, LIFT_STOP);
                assert_eq!(joint.e.carries[&key].staged.unwrap().sample, last);
            }
            e.tick(&tree, &mut c, &mut sim::slots::Slots::new(), &town, now);
            let carry = &e.carries[&key];
            assert!(carry.staged.is_none());
            assert!(carry.lowering());
            let down = carry.hoist.unwrap();
            assert_eq!(down.from, last);
            assert_eq!(down.to, lay);
            return;
        }
        let mut joint = e.joint(&tree, &town.versions);
        for at in [start + 50_000, finish, finish + 50_000, finish + 100_000] {
            joint.crews(at);
            assert!(!joint.admit(key, at, &c, &step));
            assert!(joint.e.joint_held.is_empty());
            let carry = &joint.e.carries[&key];
            assert_eq!(carry.lifting(), at < finish);
            let staged = carry.staged.unwrap();
            assert!(staged.lift.is_some());
            assert_eq!(staged.node, target);
            if at >= finish {
                assert_eq!(staged.sample, target);
            }
        }
        let write = finish + 100_000;
        e.carries
            .get_mut(&key)
            .unwrap()
            .write_staged(&mut tree, write)
            .unwrap();
        holds.phase = grips::CARRY.into();
        holds.since = write;
        holds.until = None;
        e.activities.next = tree.next();
        e.activities
            .carry_grips(&mut tree, key, &holds, (write, Actor::World, Cause::World))
            .unwrap();
        let mut joint = e.joint(&tree, &town.versions);
        joint.crews(write + 50_000);
        assert!(joint.admit(key, write + 50_000, &c, &step));
        assert_eq!(
            e.carries[&key].staged.unwrap().sample.0.x,
            target.0.x + 50_000
        );
    }

    #[test]
    fn i9422_the_fixed_leg_survives_the_last_order_only_on_those_ends() {
        let id = |n| Id::new(Scope([0x67; 16]), n).unwrap();
        let ends = [id(1), id(2)];
        let board = id(3);
        let mut leg = Led {
            front: id(2),
            walk: id(4),
            turn: None,
            out: 0,
            out_from: 0,
            goal: None,
            from: 0,
            fixed: Some(FixedPair {
                board,
                ends,
                back_leads: true,
            }),
        };
        // No running order can be required for this check.
        assert!(leg.covers(board, ends));
        assert!(!leg.covers(id(5), ends));
        assert!(!leg.covers(board, [id(5), id(2)]));
        assert!(!leg.covers(board, [id(1), id(5)]));
        assert!(!leg.covers(board, [id(2), id(1)]));
        leg.front = id(1);
        assert!(!leg.covers(board, ends));
        leg.front = id(2);
        leg.out = 1;
        assert!(!leg.covers(board, ends));
        leg.out = 0;
        leg.fixed = None;
        assert!(!leg.covers(board, ends));
    }
}
