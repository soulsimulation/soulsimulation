//! #9359. Only an active ordinary lift with a change of tilt needs
//! this extra checkpoint fact. The crew's last sample alone has lost
//! the position from which the load started turning. Save the same
//! admission that is visible while replaying a lift from the log.

use super::*;
use replica::effects::{Body, Change, TransferRec};
use replica::pose::{Frame, Pose};
use sim::activity::carry::SLOT;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    pub(crate) crew: Id,
    board: Id,
    order: Id,
    start: Micros,
    end: Micros,
    source: Pose,
    slot: Pose,
    first: Pose,
    last: (Micros, Pose),
    returning: bool,
}

pub(crate) type Turns = BTreeMap<Id, Turn>;

fn time(v: &Value) -> Option<Micros> {
    let Value::Uint(t) = v else { return None };
    Micros::try_from(*t).ok()
}

pub(crate) fn stored(turns: &Turns) -> Value {
    let rows = turns
        .values()
        .map(|t| {
            Value::Array(vec![
                t.crew.to_value(),
                t.board.to_value(),
                t.order.to_value(),
                Value::Uint(t.start as u64),
                Value::Uint(t.end as u64),
                t.source.to_value(),
                t.slot.to_value(),
                t.first.to_value(),
                Value::Uint(t.last.0 as u64),
                t.last.1.to_value(),
                Value::Uint(u64::from(t.returning)),
            ])
        })
        .collect();
    Value::Array(vec![Value::Uint(1), Value::Array(rows)])
}

pub(crate) fn read(v: &Value) -> Option<Turns> {
    let Value::Array(fields) = v else { return None };
    let [Value::Uint(1), Value::Array(rows)] = fields.as_slice() else {
        return None;
    };
    let mut out = Turns::new();
    for row in rows {
        let Value::Array(a) = row else { return None };
        let [
            crew,
            board,
            order,
            start,
            end,
            source,
            slot,
            first,
            at,
            now,
            back,
        ] = a.as_slice()
        else {
            return None;
        };
        let crew = read_id(crew).ok()?;
        let t = Turn {
            crew,
            board: read_id(board).ok()?,
            order: read_id(order).ok()?,
            start: time(start)?,
            end: time(end)?,
            source: Pose::from_value(source).ok()?,
            slot: Pose::from_value(slot).ok()?,
            first: Pose::from_value(first).ok()?,
            last: (time(at)?, Pose::from_value(now).ok()?),
            returning: match back {
                Value::Uint(0) => false,
                Value::Uint(1) => true,
                _ => return None,
            },
        };
        if t.end <= t.start
            || t.last.0 < t.start
            || t.slot.frame
                != (Frame {
                    node: crew,
                    slot: Some(SLOT),
                })
            || out.insert(crew, t).is_some()
        {
            return None;
        }
    }
    Some(out)
}

/// Read before applying the transfer. No state changes on a rejected part.
/// An unseat is not an ordinary pickup and never starts here.
pub(crate) fn admissions(tree: &Tree, effects: &[Effect]) -> Vec<Turn> {
    let mut out = Vec::new();
    for e in effects {
        for ev in e.events.iter().flatten() {
            if ev.name.as_str() != "souls:carry-track"
                || !matches!(ev.fields.get(&3),Some(Value::Text(s)) if s.as_str()=="souls:lift")
            {
                continue;
            }
            let Cause::Intent(order) = e.envelope.cause else {
                continue;
            };
            let Some(turn) = (|| {
                let crew = read_id(ev.fields.get(&1)?).ok()?;
                let board = read_id(ev.fields.get(&2)?).ok()?;
                let start = time(ev.fields.get(&4)?)?;
                let end = time(ev.fields.get(&5)?)?;
                let first = effects.iter().find_map(|e| {
                    if e.envelope.cause != Cause::Intent(order) {
                        return None;
                    }
                    let Body::Changes(cs) = &e.body else {
                        return None;
                    };
                    cs.iter().find_map(|c| match &c.change {
                        Change::Motion(m) if m.node == crew && m.at == start => Some(m.pose),
                        _ => None,
                    })
                })?;
                let [_, x, _, z] = first.orientation.parts();
                if x == 0 && z == 0 {
                    return None;
                }
                let slot = effects.iter().find_map(|e| match &e.body {
                    Body::Transfer(TransferRec::Leave { node, pose, .. })
                        if e.envelope.cause == Cause::Intent(order)
                            && *node == board
                            && pose.frame
                                == (Frame {
                                    node: crew,
                                    slot: Some(SLOT),
                                }) =>
                    {
                        Some(*pose)
                    }
                    _ => None,
                })?;
                let n = tree.node(tree.handle(board)?)?;
                if n.slot().is_some() {
                    return None;
                }
                let p = n.place()?;
                let source = Pose {
                    frame: Frame {
                        node: n.parent()?,
                        slot: None,
                    },
                    position: p.position,
                    orientation: p.orientation,
                    support: p.support,
                };
                Some(Turn {
                    crew,
                    board,
                    order,
                    start,
                    end,
                    source,
                    slot,
                    first,
                    last: (start, first),
                    returning: false,
                })
            })() else {
                continue;
            };
            out.push(turn);
        }
    }
    out
}

/// Advance only with written samples. Never let the original lay of an
/// earlier pickup survive the end of the track or a transfer out.
pub(crate) fn advance(active: &mut Turns, effects: &[Effect]) {
    if active.is_empty() {
        return;
    }
    for e in effects {
        match &e.body {
            Body::Changes(cs) => {
                for c in cs {
                    if let Change::Motion(m) = &c.change
                        && let Some(t) = active.get_mut(&m.node)
                        && m.at >= t.last.0
                    {
                        t.last = (m.at, m.pose);
                    }
                }
            }
            Body::Transfer(TransferRec::Leave { node, pose, .. }) => {
                active.retain(|_, t| t.board != *node || t.slot.frame == pose.frame)
            }
            _ => {}
        }
        for ev in e.events.iter().flatten() {
            if ev.name.as_str() != "souls:carry-track" {
                continue;
            }
            let Some(id) = ev.fields.get(&1).and_then(|v| read_id(v).ok()) else {
                continue;
            };
            let Some(t) = active.get_mut(&id) else {
                continue;
            };
            if ev.fields.get(&2) != Some(&t.board.to_value()) || e.envelope.at < t.start {
                continue;
            }
            if let Some(Value::Text(phase)) = ev.fields.get(&3) {
                match phase.as_str() {
                    "souls:lifted" | "souls:released" => {
                        active.remove(&id);
                    }
                    "souls:lift-cancelled" | "souls:set-down" => t.returning = true,
                    _ => {}
                }
            }
        }
    }
}

use sim::activity::carry::{self, Hoist, Phase};

/// A lift's horizontal carried pose can be reconstructed from its
/// actual holders. The motion sample must also agree with the original
/// lay, the slot and the elapsed interval. The first origin alone is
/// never evidence for a later lift.
impl Engine {
    pub(super) fn interrupted_lift(
        &self,
        tree: &Tree,
        c: &Controller,
        carry: &Carry,
        here: Here,
        recorded: Option<&Turn>,
    ) -> Option<Hoist> {
        let (at, floor) = here;
        let floor = floor?;
        let (crew, board, ground) = (carry.activity, carry.board, carry.ground);
        let n = tree.node(tree.handle(board)?)?;
        let slot = n.place()?;
        let load = self.loads.for_kind(n.kind().as_str())?;
        if n.parent() != Some(crew)
            || n.slot() != Some(SLOT)
            || load.held().ok()? != (slot.position, slot.orientation)
        {
            return None;
        }
        let body = tree.node(tree.handle(crew)?)?;
        let moved = body.moved()?;
        let holds = holds_on(tree, crew)?;
        let members = self.activities.members(crew)?;
        if holds.load != board
            || holds.holds.is_empty()
            || holds
                .holds
                .iter()
                .any(|h| !members.iter().any(|m| m.body == h.body) || c.body(h.body).is_none())
        {
            return None;
        }
        let source = if let Some(t) = recorded {
            if t.board != board
                || t.crew != crew
                || t.last.0 != moved.at
                || t.last.1.frame.node != body.parent()?
                || t.last.1.frame.slot != body.slot()
                || t.last.1.position != body.place()?.position
                || t.last.1.orientation != body.place()?.orientation
                || t.last.1.support != body.place()?.support
                || t.slot.position != slot.position
                || t.slot.orientation != slot.orientation
                || t.first.frame != t.last.1.frame
            {
                return None;
            }
            t.source
        } else {
            carry::origin(tree, board)?
        };
        if source.frame
            != (Frame {
                node: ground,
                slot: None,
            })
        {
            return None;
        }
        let rest = (ground, source.position, source.orientation);
        let from = load.lying((rest.1, rest.2)).ok()?;
        let t0 = recorded.map_or(holds.since, |t| t.start);
        if let Some(t) = recorded {
            let first = if body.parent()? == ground {
                (t.first.position, t.first.orientation)
            } else {
                let (_, x) = carry::node_frame(tree, crew, ground)?;
                carry::back_onto(&x, t.first.position, t.first.orientation).ok()?
            };
            if first != from {
                return None;
            }
        }
        let height = floor.checked_add(load.carried)?;
        let t1 = t0.checked_add(carry::hoist_time(height.checked_sub(from.0.y)?))?;
        if recorded.is_some_and(|t| t.end != t1) {
            return None;
        }
        let returning = recorded.is_some_and(|t| t.returning);
        let to = if returning {
            (
                Vec3::new(at.0.x, height, at.0.z),
                replica::pose::Quat::IDENTITY,
            )
        } else {
            if moved.at < t0 || moved.at >= t1 || holds.phase != grips::CARRY {
                return None;
            }
            let front = holds.holds.first()?.body;
            let back = holds.holds.get(1)?.body;
            if front == back {
                return None;
            }
            let feet = |id| feet_on(tree, ground, c.body(id)?);
            Carry::pose_at(feet(front)?, feet(back)?, load.carried).ok()?
        };
        let low = carry.low(from).ok()?.min(carry.low(to).ok()?);
        if !returning
            && carry
                .floored(low, carry::between(from, to, (t0, t1), moved.at).ok()?)
                .ok()?
                != at
        {
            return None;
        }
        Some(Hoist {
            clock: Default::default(),
            phase: Phase::Lift,
            t0,
            t1,
            from,
            to,
            at,
            rest,
            by: None,
            transfer: None,
            floor: low,
        })
    }
}
