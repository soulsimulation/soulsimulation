//! #9359. Only an active ordinary lift with a change of tilt needs
//! this extra checkpoint fact. The crew's last sample alone has lost
//! the position from which the load started turning. Save the same
//! admission that is visible while replaying a lift from the log.

use super::*;
use replica::effects::{Body, Change, TransferRec};
use replica::pose::{Frame, Pose, Support};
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
    /// The matching grip publication has its own cause. Check both
    /// identities even after the request has already been answered.
    grip_order: Id,
    grips: Holds,
    returning: Option<ReturnLeg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReturnLeg {
    cut: (Micros, Pose),
    start: Micros,
    end: Micros,
}

pub(crate) type Turns = BTreeMap<Id, Turn>;
pub(crate) type Notices = BTreeMap<Id, Id>;
pub(crate) const MISSING: &str = "carry.lift-source-missing";

fn time(v: &Value) -> Option<Micros> {
    let Value::Uint(t) = v else { return None };
    Micros::try_from(*t).ok()
}

pub(crate) fn stored(turns: &Turns, notices: &Notices) -> Value {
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
                t.grip_order.to_value(),
                Value::Map(t.grips.fields(t.crew).expect("recorded holds")),
                Value::Array(t.returning.map_or_else(Vec::new, |leg| {
                    vec![
                        Value::Uint(leg.cut.0 as u64),
                        leg.cut.1.to_value(),
                        Value::Uint(leg.start as u64),
                        Value::Uint(leg.end as u64),
                    ]
                })),
            ])
        })
        .collect();
    let stops = notices
        .iter()
        .map(|(crew, board)| Value::Array(vec![crew.to_value(), board.to_value()]))
        .collect();
    Value::Array(vec![
        Value::Uint(1),
        Value::Array(rows),
        Value::Array(stops),
    ])
}

pub(crate) fn read(v: &Value) -> Option<(Turns, Notices)> {
    let Value::Array(fields) = v else { return None };
    let [Value::Uint(1), Value::Array(rows), Value::Array(stops)] = fields.as_slice() else {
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
            grip_order,
            grips,
            Value::Array(back),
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
            grip_order: read_id(grip_order).ok()?,
            grips: Holds::read(grips)?,
            returning: match back.as_slice() {
                [] => None,
                [at, p, start, end] => Some(ReturnLeg {
                    cut: (time(at)?, Pose::from_value(p).ok()?),
                    start: time(start)?,
                    end: time(end)?,
                }),
                _ => return None,
            },
        };
        if t.order != t.grip_order
            || t.grips.fields(crew).ok().map(Value::Map).as_ref() != Some(grips)
            || t.grips.load != t.board
            || t.grips.phase != grips::CARRY
            || t.grips.since > t.start
            || t.grips.since < 0
            || t.returning.is_some_and(|leg| {
                leg.cut.0 < t.start
                    || leg.cut.0 >= t.end
                    || leg.cut.0 > leg.start
                    || leg.start >= leg.end
                    || leg.cut.0 > t.last.0
                    || t.last.0 >= leg.end
            })
            || t.end <= t.start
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
    let mut notices = Notices::new();
    for v in stops {
        let Value::Array(a) = v else { return None };
        let [crew, board] = a.as_slice() else {
            return None;
        };
        if notices
            .insert(read_id(crew).ok()?, read_id(board).ok()?)
            .is_some()
        {
            return None;
        }
    }
    Some((out, notices))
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
                let mut hands = effects.iter().filter_map(|e| {
                    let Cause::Intent(id) = e.envelope.cause else {
                        return None;
                    };
                    let event = e.events.iter().flatten().find(|ev| {
                        ev.name.as_str() == "souls:carry-grips"
                            && ev.fields.get(&1) == Some(&crew.to_value())
                            && ev.fields.get(&2) == Some(&board.to_value())
                    })?;
                    let h = Holds::read(&Value::Map(event.fields.clone()))?;
                    (h.phase == grips::CARRY && h.since <= start && id == order).then_some((id, h))
                });
                let (grip_order, grips) = hands.next()?;
                if hands.next().is_some() {
                    return None;
                }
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
                    grip_order,
                    grips,
                    returning: None,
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
pub(crate) fn advance(active: &mut Turns, notices: &mut Notices, effects: &[Effect]) {
    for e in effects {
        match &e.body {
            Body::Changes(cs) if !active.is_empty() => {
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
                notices.retain(|_, b| *b != *node);
                active.retain(|_, t| t.board != *node || t.slot.frame == pose.frame)
            }
            _ => {}
        }
        for ev in e.events.iter().flatten() {
            if ev.name.as_str() == "souls:set-down-waiting"
                && let Some(Value::Bytes(reason)) = ev.fields.get(&3)
                && reason.as_slice() == MISSING.as_bytes()
                && let (Some(a), Some(b)) = (
                    ev.fields.get(&1).and_then(|v| read_id(v).ok()),
                    ev.fields.get(&2).and_then(|v| read_id(v).ok()),
                )
            {
                notices.insert(a, b);
            }
            if ev.name.as_str() != "souls:carry-track" {
                continue;
            }
            let Some(id) = ev.fields.get(&1).and_then(|v| read_id(v).ok()) else {
                continue;
            };
            notices.remove(&id);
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
                    "souls:lift-cancelled" => t.returning = None,
                    "souls:set-down" => {
                        let (Some(start), Some(end)) = (
                            ev.fields.get(&4).and_then(time),
                            ev.fields.get(&5).and_then(time),
                        ) else {
                            continue;
                        };
                        if let Some(leg) = &mut t.returning {
                            // A pause shifts the end by exactly the duration
                            // waited. The original interpolation is unchanged.
                            leg.start += end - leg.end;
                            leg.end = end;
                        } else {
                            t.returning = Some(ReturnLeg {
                                cut: t.last,
                                start,
                                end,
                            });
                        }
                    }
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
        now: Micros,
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
            || holds.phase != grips::CARRY
            || holds.until.is_some()
            || holds
                .holds
                .iter()
                .map(|h| h.body)
                .collect::<BTreeSet<_>>()
                .len()
                != holds.holds.len()
            || holds
                .holds
                .iter()
                .any(|h| !members.iter().any(|m| m.body == h.body) || c.body(h.body).is_none())
        {
            return None;
        }
        let source = if let Some(t) = recorded {
            if t.order != t.grip_order
                || t.grips.load != board
                || t.grips.phase != holds.phase
                || t.grips.since > t.start
                || (t.returning.is_none() && t.grips != holds)
                || !holds.holds.iter().all(|h| t.grips.of(h.body) == Some(h))
                || t.board != board
                || t.crew != crew
                || t.last.0 != moved.at
                || t.last.1.frame.node != body.parent()?
                || t.last.1.frame.slot != body.slot()
                || t.last.1.position != body.place()?.position
                || t.last.1.orientation != body.place()?.orientation
                || t.last.1.support != body.place()?.support
                || t.slot.position != slot.position
                || t.slot.orientation != slot.orientation
                || t.slot.support != slot.support
                || t.first.support != t.last.1.support
                || t.first.support
                    != (Support::Surface {
                        surface: t.first.frame.node,
                        height: 0,
                    })
                || t.first.frame != t.last.1.frame
            {
                return None;
            }
            t.source
        } else {
            carry::origin(tree, board)?
        };
        if source.support
            != (Support::Surface {
                surface: ground,
                height: 0,
            })
            || source.frame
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
        // Compare in the frame that actually recorded the sample.
        // A rotated floor rounds the forward transform. Inverting the
        // rounded coordinates need not recover the local integer pose.
        let parent = body.parent()?;
        let written = |(p, q)| {
            if parent == ground || std::env::var_os("PLANT_TURN").is_some() {
                return Some((p, q));
            }
            let (_, x) = carry::node_frame(tree, crew, ground)?;
            Some((x.point(p).ok()?, x.rot.then(q).ok()?))
        };
        if let Some(t) = recorded
            && written(from)? != (t.first.position, t.first.orientation)
        {
            return None;
        }
        let height = floor.checked_add(load.carried)?;
        let t1 = t0.checked_add(carry::hoist_time(height.checked_sub(from.0.y)?))?;
        if recorded.is_some_and(|t| t.end != t1) {
            return None;
        }
        let returning = recorded.and_then(|t| t.returning);
        let to = if returning.is_some() {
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
        let mut back = None;
        let sample = if let Some(leg) = returning {
            if leg.cut.0 < t0
                || leg.cut.0 >= t1
                || leg.cut.0 > leg.start
                || leg.cut.0 > moved.at
                || moved.at >= leg.end
                || leg.cut.1.frame
                    != (Frame {
                        node: body.parent()?,
                        slot: None,
                    })
                || leg.cut.1.support != body.place()?.support
            {
                return None;
            }
            let turn = if body.parent()? == ground {
                (leg.cut.1.position, leg.cut.1.orientation)
            } else {
                let (_, x) = carry::node_frame(tree, crew, ground)?;
                carry::back_onto(&x, leg.cut.1.position, leg.cut.1.orientation).ok()?
            };
            if leg.end - leg.start != carry::hoist_time(turn.0.y.checked_sub(from.0.y)?) {
                return None;
            }
            back = Some((leg, turn));
            carry::across_then_down(turn, from, (leg.start, leg.end), moved.at).ok()?
        } else {
            carry::between(from, to, (t0, t1), moved.at).ok()?
        };
        if written(carry.floored(low, sample).ok()?)?
            != (body.place()?.position, body.place()?.orientation)
        {
            return None;
        }
        let mut h = Hoist {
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
        };
        if let Some((leg, turn)) = back {
            // The cut belongs to the original lift. A restart on the
            // way back is still the same lowering, even past lift end.
            h.phase = Phase::Release("souls:world-restarted");
            h.t0 = leg.start;
            h.t1 = leg.end;
            h.from = turn;
            h.to = from;
            h.resume_return(floor, moved.at, now)?;
        }
        Some(h)
    }
}

impl Engine {
    /// A verified interrupted pickup reverses through real space. Only
    /// current, still assigned hands are exempt from the body sweep.
    pub(super) fn return_room(
        &self,
        tree: &Tree,
        controller: Option<&Controller>,
        carry: &Carry,
        now: Micros,
    ) -> R<()> {
        let steps = carry.restart_turn(now)?;
        if steps.is_empty() {
            return Ok(());
        }
        let c = controller
            .ok_or_else(|| refusal("carry-geometry", "no current positions for the return"))?;
        let points = self.slot_points();
        let places = carry_room::places_at(tree, c, Some(&*points), now);
        let holds = holds_on(tree, carry.activity);
        let members = self.activities.everyone(carry.activity).unwrap_or_default();
        let assigned = |id| {
            members.iter().any(|m| m.body == id)
                && holds.as_ref().is_some_and(|g| {
                    g.load == carry.board && g.phase == grips::CARRY && g.of(id).is_some()
                })
        };
        // A walker can be on the tree before the controller has a
        // row. A different ground cannot obstruct this turn. Floors
        // of the same ground still count, in the working frame.
        let scene = |mut id| loop {
            let n = tree.node(tree.handle(id)?)?;
            if replica::world_model::plain(n.kind().as_str()) == sim::ground::scene::GROUND {
                return Some(id);
            }
            id = n.parent()?;
        };
        let root = scene(carry.ground);
        let mut extra = Vec::new();
        let unknown = || {
            refusal(
                "carry.return-body-unknown",
                "wait for the body at the return to be placed",
            )
        };
        for who in crate::buildsafe::souls_in(tree, &self.rules.kinds) {
            let frame = who.pose.frame;
            if c.body(who.body).is_some()
                || matches!((root,scene(frame.node)),(Some(a),Some(b)) if a!=b)
                || sim::setdown::carried_away(tree, frame, now)
            {
                continue;
            }
            // The same reader as startup. An authored body needs
            // its catalogue. Never shrink it to a default walker.
            let node = tree
                .handle(who.body)
                .and_then(|h| tree.node(h))
                .ok_or_else(unknown)?;
            let build = skills::wear::built(None, node.fields()).map_err(|_| unknown())?;
            let mut at = who.pose.position;
            if frame.slot.is_some() {
                let offset =
                    carry_room::place_now(tree, frame, Some(&*points), now).ok_or_else(unknown)?;
                at = at.plus(offset).map_err(|_| unknown())?;
            }
            if frame.node != carry.ground {
                at = crate::swing::into_frame(tree, frame.node, at, carry.ground)
                    .ok_or_else(unknown)?;
            }
            extra.push(
                carry_room::Path::recorded(at, build, frame.slot.is_some()).ok_or_else(unknown)?,
            );
        }
        for step in steps {
            if !extra.is_empty() {
                let sweep = carry_room::Sweep::new(&carry.load, carry.load.held()?, step)
                    .ok_or_else(unknown)?;
                if extra.iter().any(|p| !sweep.clear(*p)) {
                    return Err(refusal(
                        "carry-load-blocked",
                        "clear the return to the original lay",
                    ));
                }
            }

            if lift_room::body_in_rise(
                tree,
                c,
                carry.ground,
                &carry.load,
                step,
                &places,
                c.ids().filter(|id| !assigned(*id)),
            )?
            .is_some()
            {
                return Err(refusal(
                    "carry-load-blocked",
                    "clear the return to the original lay",
                ));
            }
        }
        Ok(())
    }
}
