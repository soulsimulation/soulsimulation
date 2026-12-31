//! `carry:turn` (#5067, Gene's "orienting"): a crew turns the load it carries about its middle, on open ground.
//!
//! - **The ask.** Any member asks, the crew's activity as the target, parameter 3 the load's heading wanted on the plan
//!   (`[x, z]`, from its back toward its front: the field a front's walk names its heading in). A carry on a lift's or
//!   a set-down's track, or broken off, is refused by name.
//! - **The turn.** The shorter way round, at most [`RATE`] a tick (30 degrees a second), so in whole ticks. Each
//!   carrier, the front, the back and every side, is walked by the world round the load's middle on its own arc, a
//!   point every tick, at the pace that has it there when the turn ends: they keep their places at their grips. The
//!   carry's own step puts the load between its front and its back each tick, so the load turns with them, one motion
//!   sample a tick, and goes on at its new heading.
//! - **Refused before anything moves** (`carry-turn-blocked`): when the load, as it is held, would meet fixed
//!   geometry at any tick of the turn (naming where), or a carrier's arc would take its body into it (naming it).
//! - **Refused until the way is clear** (`carry-turn-way-occupied`, #6502): when a carrier's way round, from where it
//!   stands, passes within [`LANDING_ROOM`] of a body outside the crew on the crew's ground, naming the carrier, the
//!   point and that body: still, walking or carried, a holder of a standing part included. Like
//!   `carry-turn-walking`, it is a wait: asked again once that body has moved away, the turn goes ahead. Bodies count
//!   where they are when the turn is asked; one that walks into the way after the turn has begun is not stopped by it.
//!   #8419 checks actual body sizes and the material sweep along the supported preview before the turn.
//! - **Refused before anything moves, out of reach** (`part.grip-out-of-reach`, #6502): when a carrier stands farther
//!   than [`GRIP_REACH`] from its hold on the plan as the turn begins (its crew drifted apart as it walked), measured
//!   as a lift measures it. The whole turn is rigid, so the distance at its start is the distance all through. A load
//!   whose kind keeps no holds is not refused.
//! - **Refused before anything moves, off support** (`carry-turn-blocked`, #7758): when a carrier's own walk round
//!   the load, as its controller will step it tick by tick, would leave the surface it stands on, change its support,
//!   cross a step between two supported places, or not land exactly where its arc ends. Checked on a copy of the
//!   carrier, before any walk is installed. The world's step length must be known for that, or the turn is refused
//!   (`carry-turn-duration`).
//! - **Words.** `souls:carry-track` `souls:turn` with the turn's start and end.

use replica::effects::{Actor, Cause};
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::activity::carry::{Fixed, GRIP_REACH, HOIST_TICK, outline};
use sim::controller::{Controller, LANDING_ROOM, Track};
use sim::walk::town::Town;

use super::{Act, Engine, R, refusal, stands};

/// Half the side of the square a carrier's body takes on the plan, µm: its radius (0.28 m).
const BODY_HALF: i64 = 280_000;

/// How far a carried load turns in one tick at most, millidegrees: 30 degrees a second at 20 ticks a second.
pub const RATE: i64 = 1_500;

/// The yaw of `d` on the plan, millidegrees in `[0, 360000)`, as `Quat::from_yaw_mdeg` turns +x: the nearest whole
/// one, found by a search (no floating point).
fn yaw_of(d: [i64; 2]) -> R<i64> {
    let pose = |e| refusal("part-pose", format!("{e:?}"));
    let dot = |m: i64| -> R<i128> {
        let v = Quat::from_yaw_mdeg(m)
            .and_then(|q| q.rotate(Vec3::new(1 << 20, 0, 0)))
            .map_err(pose)?;
        Ok(i128::from(v.x) * i128::from(d[0]) + i128::from(v.z) * i128::from(d[1]))
    };
    let mut best = (0, i128::MIN);
    for step in [1_000, 10, 1] {
        let (lo, hi) = if step == 1_000 {
            (0, 359_999)
        } else {
            (best.0 - step * 100, best.0 + step * 100)
        };
        let mut m = lo;
        while m <= hi {
            let d = dot(m)?;
            if d > best.1 {
                best = (m, d);
            }
            m += step;
        }
    }
    Ok(best.0.rem_euclid(360_000))
}

/// `p` turned `mdeg` about `mid` on the plan.
fn turned(p: Vec3, mid: Vec3, mdeg: i64) -> R<Vec3> {
    let v = Quat::from_yaw_mdeg(mdeg)
        .and_then(|q| q.rotate(Vec3::new(p.x - mid.x, 0, p.z - mid.z)))
        .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
    Ok(Vec3::new(mid.x + v.x, p.y, mid.z + v.z))
}

/// Whether the plan segment from `a` to `b` comes strictly within `room` of `p`, exactly in integers. A distance too
/// large to square counts as near.
pub(super) fn near_chord(a: Vec3, b: Vec3, p: Vec3, room: i64) -> bool {
    let d = |u: i64, v: i64| i128::from(u) - i128::from(v);
    let (dx, dz, px, pz) = (d(b.x, a.x), d(b.z, a.z), d(p.x, a.x), d(p.z, a.z));
    let room = i128::from(room);
    let sq = |x: i128, z: i128| x.checked_mul(x)?.checked_add(z.checked_mul(z)?);
    let near = || -> Option<bool> {
        let r2 = room.checked_mul(room)?;
        let len = sq(dx, dz)?;
        let t = px.checked_mul(dx)?.checked_add(pz.checked_mul(dz)?)?;
        Some(if len == 0 || t <= 0 {
            sq(px, pz)? < r2
        } else if t >= len {
            sq(px.checked_sub(dx)?, pz.checked_sub(dz)?)? < r2
        } else {
            // Its distance from the segment's line, squared, is cross^2 / len.
            let cross = px.checked_mul(dz)?.checked_sub(pz.checked_mul(dx)?)?;
            cross.checked_mul(cross)? < r2.checked_mul(len)?
        })
    };
    near().unwrap_or(true)
}

/// `carry-turn-way-occupied` when a carrier's way round the load, `paths` (each carrier's feet, then its arc a point a
/// tick), passes within [`LANDING_ROOM`] of a body outside the crew on the crew's `ground` (#6502): the room the
/// controller keeps between a body it lands and one that stands. Every such body counts where it is now, still, walking
/// or carried; a holder of a standing part too, so the crew never swings into it. A body outside the ways' bounds on
/// the plan, widened by the room, is passed over at once: no segment within them can come near it.
///
/// #9122: each body is read in `ground`'s frame, whatever node it stands on: one on another node beside the crew's
/// level (just inside a doorway) counts, one a storey up or down does not.
///
/// #9224: one in a place is where the thing's entry puts it, too (`places`); where that is not known, it is left out.
pub(super) fn check_turn_room(
    tree: &Tree,
    c: &Controller,
    ground: Id,
    paths: &[(Id, Vec<Vec3>)],
    places: super::carry_room::PlacesNow<'_>,
) -> R<()> {
    let points = paths.iter().flat_map(|(_, path)| path.iter());
    let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
    for p in points {
        lo = [lo[0].min(p.x), lo[1].min(p.z)];
        hi = [hi[0].max(p.x), hi[1].max(p.z)];
    }
    let room = |v: i64, d: i64| v.saturating_add(d);
    let (lo, hi) = (
        [room(lo[0], -LANDING_ROOM), room(lo[1], -LANDING_ROOM)],
        [room(hi[0], LANDING_ROOM), room(hi[1], LANDING_ROOM)],
    );
    let on = super::Onto::with_places(ground, places);
    let level = paths.iter().find_map(|(_, path)| path.first()).map(|p| p.y);
    for other in c.ids() {
        if paths.iter().any(|(b, _)| *b == other) {
            continue;
        }
        let Some(m) = c.body(other) else { continue };
        let Some(p) = super::feet_in(tree, &on, m) else {
            continue;
        };
        let beside = sim::index::place_of(m).0 == ground
            || level.is_some_and(|y| (p.y - y).abs() < super::NEAR_LEVEL);
        if !beside || p.x < lo[0] || p.x > hi[0] || p.z < lo[1] || p.z > hi[1] {
            continue;
        }
        for (body, path) in paths {
            if let Some(w) = path
                .windows(2)
                .find(|w| near_chord(w[0], w[1], p, LANDING_ROOM))
            {
                return Err(refusal(
                    "carry-turn-way-occupied",
                    format!(
                        "{}'s way round the load, at ({}, {}) mm, passes within {} mm of {}; next: turn it once the \
                         way is clear",
                        show(*body),
                        w[1].x / 1000,
                        w[1].z / 1000,
                        LANDING_ROOM / 1000,
                        show(other)
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// The one of `members` farthest from where it holds the load on the plan as the turn begins, how far, µm, and its hold's
/// point there (#6502): each hold kept on `activity`'s node ([`super::holds_on`]), measured to the middle of its two
/// hands as a lift measures it (`Hold::middle`), the load where the crew's node holds it now. None for a load whose
/// kind keeps no holds. The farthest is the one who is farthest past its own reach (#6521).
fn farthest_hold(
    tree: &Tree,
    c: &Controller,
    activity: Id,
    node: (Vec3, Quat),
    members: &[Id],
) -> Option<(Id, i64, Vec3)> {
    let holds = super::holds_on(tree, activity)?;
    let load = tree
        .handle(holds.load)
        .and_then(|n| tree.node(n))
        .filter(|n| n.parent() == Some(activity))
        .and_then(|n| n.place())?;
    let mut most: Option<(Id, i64, Vec3)> = None;
    for h in holds.holds.iter().filter(|h| members.contains(&h.body)) {
        let feet = c.body(h.body)?.pose.position;
        let o = load.orientation.rotate(h.middle()).ok()?;
        let add = |a: Vec3, b: Vec3| {
            Some(Vec3::new(
                a.x.checked_add(b.x)?,
                a.y.checked_add(b.y)?,
                a.z.checked_add(b.z)?,
            ))
        };
        let o = add(load.position, o)?;
        let at = add(node.0, node.1.rotate(o).ok()?)?;
        let (dx, dz) = (i128::from(at.x - feet.x), i128::from(at.z - feet.z));
        let off = i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX);
        let past = |(body, off, _): (Id, i64, Vec3)| off - super::reach_more(c, body);
        if most.is_none_or(|m| past((h.body, off, at)) > past(m)) {
            most = Some((h.body, off, at));
        }
    }
    most
}

/// How far inside [`GRIP_REACH`] of its hold the place told to a carrier out of reach is, µm.
const REACH_ROOM: i64 = 50_000;

/// #6502: the refusal of a turn whose carrier `who` stands `off` µm from its hold at `at`, beyond its `reach`: its
/// crew sets the load down (straight down), it walks to the point told, on its own side of its hold and within reach,
/// and they take the load again.
fn out_of_reach(
    activity: Id,
    load: Id,
    (who, off, at): (Id, i64, Vec3),
    (feet, reach): (Vec3, i64),
) -> super::Refusal {
    let near = |hold: i64, foot: i64| {
        let d = i128::from(foot - hold) * i128::from(reach - REACH_ROOM) / i128::from(off.max(1));
        hold + i64::try_from(d).unwrap_or(0)
    };
    refusal(
        "part.grip-out-of-reach",
        format!(
            "{} stands {} mm from its grip; at most {} mm; next: carry set-down {}, then {} walk to {},{}, then part \
             take {} {}, then the same turn",
            show(who),
            off / 1000,
            reach / 1000,
            show(activity),
            show(who),
            super::metres(near(at.x, feet.x)),
            super::metres(near(at.z, feet.z)),
            show(activity),
            show(load),
        ),
    )
}

/// Whether `body`'s walk on `track` stays supported the whole way (#7758), refused `carry-turn-blocked` naming why if
/// not. A copy of the body walks the track in the controller's own steps of `dt` from `now`, so what is checked is
/// the movement the world will make: at each step it keeps its surface and support, makes progress, and crosses no
/// step between its two places (`check_level_chord`); at the end it stands exactly on the track's end, supported.
/// Nothing is changed.
pub(super) fn check_track_support(
    c: &Controller,
    body: Id,
    track: &Track,
    town: &Town,
    dt: Micros,
    now: Micros,
) -> R<Vec<sim::mover::Body>> {
    let blocked = |why: &str| {
        refusal(
            "carry-turn-blocked",
            format!(
                "{}: its way round the load leaves where it stands ({why}); next: carry it to open level ground, then \
                 turn it",
                show(body)
            ),
        )
    };
    if dt <= 0 || track.speed <= 0 {
        return Err(blocked("track needs a positive duration and speed"));
    }
    let moved = *c.body(body).ok_or_else(|| blocked("body is missing"))?;
    let build = c
        .build(body)
        .ok_or_else(|| blocked("body build is missing"))?;
    let surfaces = town
        .surfaces_for(build.size)
        .ok_or_else(|| blocked("the admitted body class has no prepared surfaces"))?;
    let floor = surfaces
        .get(&moved.pose.frame.node)
        .ok_or_else(|| blocked("the body's surface is missing"))?;
    let end = *track
        .line
        .last()
        .ok_or_else(|| blocked("track has no endpoint"))?;
    let family = c
        .claims(body)
        .ok_or_else(|| blocked("body claims are missing"))?
        .family()
        .clone();
    let mut preview = Controller::new();
    preview
        .add_built(family, moved, build)
        .map_err(|r| blocked(r.name))?;
    preview
        .carry_on(body, track.clone())
        .map_err(|r| blocked(r.name))?;
    let mut at = now;
    let mut trace = vec![moved];
    while preview.carried(body) {
        let before = *preview
            .body(body)
            .ok_or_else(|| blocked("preview body is missing"))?;
        // Track motion retains its old triangle until landing. Placement re-establishes
        // the current footing for the certificate, without changing the preview movement.
        let footing = floor
            .place_built(
                body,
                before.pose.frame,
                before.pose.position,
                before.pose.orientation,
                build,
            )
            .map_err(|r| blocked(r.name))?;
        if footing.pose != before.pose {
            return Err(blocked("the exact starting footing is no longer supported"));
        }
        let step = preview.step(surfaces, dt, at);
        if let Some((_, r)) = step.refused.first() {
            return Err(blocked(r.name));
        }
        let after = preview
            .body(body)
            .ok_or_else(|| blocked("preview body is missing"))?;
        trace.push(*after);
        if after.pose.frame != before.pose.frame || after.pose.support != before.pose.support {
            return Err(blocked("track changed frame or support"));
        }
        floor
            .check_level_chord(&footing, after.pose.position)
            .map_err(|r| blocked(r.name))?;
        if preview.carried(body) {
            if after.pose.position == before.pose.position {
                return Err(blocked("track makes no integer progress"));
            }
            at = at
                .checked_add(dt)
                .ok_or_else(|| blocked("preview time is out of range"))?;
        }
    }
    let after = preview
        .body(body)
        .ok_or_else(|| blocked("preview body is missing"))?;
    let landing = floor
        .place_built(body, after.pose.frame, end, after.pose.orientation, build)
        .map_err(|r| blocked(r.name))?;
    if after.pose.position != end || after.pose != landing.pose {
        return Err(blocked(
            "track did not land at its exact supported endpoint",
        ));
    }
    Ok(trace)
}

impl Engine {
    /// The act `carry:turn` on `tree`. See the module's notes.
    pub(super) fn turn_act(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        town: &Town,
        a: &Act,
        now: Micros,
    ) -> R<()> {
        let Some(dt) = self.controller_tick.filter(|tick| *tick > 0) else {
            return Err(refusal(
                "carry-turn-duration",
                "the world's step length is not known; next: ask again",
            ));
        };
        let activity = a
            .target
            .ok_or_else(|| refusal("carry-needs-an-activity", "a target node"))?;
        let members: Vec<Id> = self
            .activities
            .members(activity)
            .ok_or_else(|| refusal("activity-missing", show(activity)))?
            .iter()
            .map(|m| m.body)
            .collect();
        if !members.contains(&a.body) {
            return Err(refusal("not-a-member", show(a.body)));
        }
        let carry = self
            .carries
            .get(&activity)
            .ok_or_else(|| refusal("carry-not-lifted", show(activity)))?;
        if carry.lifting() {
            return Err(refusal("carry-lifting", show(activity)));
        }
        if carry.lowering() {
            return Err(refusal("carry-setting-down", show(activity)));
        }
        // #8446: a load held by its side holds lies across its carriers' line. The turn below sweeps a load held
        // along that line, so this one's turn is not proven.
        if carry.held_across() {
            return Err(refusal(
                "carry-turn-unproven",
                format!(
                    "{} holds its load by its side holds, across the line between its carriers; next: walk it \
                     where it goes as it is held, or set it down",
                    show(activity)
                ),
            ));
        }
        let want = match super::param_point(&a.params, 3, "carry-turn-heading")? {
            Some(v) if v.x != 0 || v.z != 0 => [v.x, v.z],
            _ => {
                return Err(refusal(
                    "carry-turn-heading",
                    "parameter 3: a heading [x, z]",
                ));
            }
        };
        let (front, back) = carry
            .ends()?
            .ok_or_else(|| refusal("carry-not-lifted", show(activity)))?;
        let mid = carry
            .track
            .last()
            .map(|(_, p, _)| *p)
            .ok_or_else(|| refusal("carry-not-lifted", show(activity)))?;
        let mid = Vec3::new(mid.x, 0, mid.z);
        let now_yaw = yaw_of([front[0] - back[0], front[1] - back[1]])?;
        let mut turn = (yaw_of(want)? - now_yaw).rem_euclid(360_000);
        if turn > 180_000 {
            turn -= 360_000;
        }
        let turn = turn.clamp(-179_000, 179_000);
        let mut ticks = (turn.abs() + RATE - 1) / RATE;
        if ticks == 0 {
            return Ok(());
        }
        // No carrier is walked round faster than a walk (review of #5268): a long load turns slower. Its arc is at most
        // its radius times the turn, in radians (π/180000 a millidegree, as 1745/10^8).
        let radius = members
            .iter()
            .filter_map(|b| stands(c, *b).ok())
            .map(|(_, f)| (i128::from(f.x - mid.x).pow(2) + i128::from(f.z - mid.z).pow(2)).isqrt())
            .max()
            .unwrap_or(0);
        let arc = radius * i128::from(turn.abs()) * 1745 / 100_000_000;
        let fastest = i128::from(crate::bodies::WALK) * i128::from(HOIST_TICK) / 1_000_000;
        ticks = ticks.max(i64::try_from((arc + fastest - 1) / fastest.max(1)).unwrap_or(ticks));
        let ground = carry.ground;
        // A crew still walking (its front's walk, a carrier's own) turns once it stands (review of #5268): the world
        // never walks a body round while its own walk would take it on after.
        if let Some(b) = members
            .iter()
            .find(|b| c.body(**b).is_some_and(|m| m.linear != Vec3::ZERO) || c.carried(**b))
        {
            return Err(refusal(
                "carry-turn-walking",
                format!(
                    "{} is walking; next: turn it once the crew stands",
                    show(*b)
                ),
            ));
        }
        // #6502: every carrier within reach of its hold, the crew standing.
        let farthest = carry
            .track
            .last()
            .and_then(|(_, p, q)| farthest_hold(tree, c, activity, (*p, *q), &members));
        let reach = |body| GRIP_REACH + super::reach_more(c, body);
        if let Some(far) = farthest.filter(|f| f.1 > reach(f.0)) {
            let (_, feet) = stands(c, far.0)?;
            let feet = (feet, reach(far.0));
            return Err(out_of_reach(activity, carry.board, far, feet));
        }
        // The load as it is held, at every tick of the turn, against its ground's fixed geometry.
        let fixed = Fixed::of(tree, ground).map_err(|e| refusal("carry-geometry", e))?;
        let (plan, band) = carry.load.as_held()?;
        let (f0, b0) = (
            Vec3::new(front[0], 0, front[1]),
            Vec3::new(back[0], 0, back[1]),
        );
        let start = fixed.hits(&outline(front, back, &plan));
        for k in 1..=ticks {
            let m = turn * k / ticks;
            let (f, b) = (turned(f0, mid, m)?, turned(b0, mid, m)?);
            let q = outline([f.x, f.z], [b.x, b.z], &plan);
            if let Some(hit) = fixed.hit_but(&q, band, &start) {
                return Err(refusal(
                    "carry-turn-blocked",
                    format!(
                        "turned {} degrees of {}, the load meets the box at ({}, {}) mm; next: carry it to open ground, \
                         then turn it",
                        m / 1000,
                        turn / 1000,
                        hit[0][0] / 1000,
                        hit[0][1] / 1000
                    ),
                ));
            }
        }
        // Each carrier's arc, a point a tick, over ground its body stands on.
        let span = ticks * HOIST_TICK;
        let mut walks = Vec::new();
        let mut previews = std::collections::BTreeMap::new();
        for body in &members {
            let (on, feet) = stands(c, *body)?;
            if on != ground || c.carried(*body) {
                return Err(refusal(
                    "carry-turn-blocked",
                    format!("{} does not stand on the crew's ground", show(*body)),
                ));
            }
            let mut line = Vec::new();
            let mut last = feet;
            let mut far = 0i128;
            for k in 1..=ticks {
                let p = turned(feet, mid, turn * k / ticks)?;
                // Its body's footprint against the ground's fixed geometry as the tree has it now: the load it carries
                // is not on the ground, though the walkers' map may still hold where it lay until it is rebuilt.
                let r = BODY_HALF;
                let foot = [
                    [p.x - r, p.z - r],
                    [p.x + r, p.z - r],
                    [p.x + r, p.z + r],
                    [p.x - r, p.z + r],
                ];
                if fixed.hit(&foot).is_some() {
                    return Err(refusal(
                        "carry-turn-blocked",
                        format!(
                            "{}'s way round the load, at ({}, {}) mm, meets something; next: carry it to open \
                             ground, then turn it",
                            show(*body),
                            p.x / 1000,
                            p.z / 1000
                        ),
                    ));
                }
                far += (i128::from(p.x - last.x).pow(2) + i128::from(p.z - last.z).pow(2)).isqrt();
                last = p;
                line.push(super::root_at(c, *body, p)?);
            }
            let speed = i64::try_from(far * 1_000_000 / i128::from(span))
                .unwrap_or(1)
                .max(1);
            let track = Track {
                link: None,
                line,
                speed,
                to: ground,
                arrive: None,
                hold: false,
            };
            previews.insert(*body, check_track_support(c, *body, &track, town, dt, now)?);
            walks.push((*body, super::root_at(c, *body, feet)?, track));
        }
        // #6502: each carrier's way round, from where it stands, against the bodies outside the crew, before anything
        // moves.
        let paths: Vec<(Id, Vec<Vec3>)> = walks
            .iter()
            .map(|(b, feet, track)| {
                (
                    *b,
                    std::iter::once(*feet)
                        .chain(track.line.iter().copied())
                        .collect(),
                )
            })
            .collect();
        let points = self.slot_points();
        let places = super::carry_room::PlacesNow {
            points: &*points,
            now,
        };
        check_turn_room(tree, c, ground, &paths, places)?;
        // #8419: replay the supported steps in lockstep before installing the first one. A carrier
        // already at its endpoint stands there for the remaining steps.
        let [first, second, ..] = members.as_slice() else {
            return Err(refusal("carry-not-lifted", show(activity)));
        };
        let mut from = carry
            .track
            .last()
            .map(|(_, p, q)| (*p, *q))
            .ok_or_else(|| refusal("carry-not-lifted", show(activity)))?;
        // #9097: where each place a body is held in is, read once for the whole turn.
        let places_at = super::carry_room::places_at(tree, c, Some(&*points), now);
        for i in 1..previews.values().map(Vec::len).max().unwrap_or(0) {
            let path = |id| {
                if let Some(trace) = previews.get(&id) {
                    let at = |j: usize| trace[j.min(trace.len() - 1)];
                    Some([at(i - 1), at(i)])
                } else {
                    Some([*c.body(id)?; 2])
                }
            };
            let foot = |body| {
                path(body)
                    .and_then(|[_, b]| super::feet(&b))
                    .ok_or_else(|| refusal("body-unknown", show(body)))
            };
            let to = carry.node_at(foot(*first)?, foot(*second)?)?;
            if !super::carry_room::clear(
                tree,
                c,
                &path,
                carry,
                [*first, *second],
                Some(&[from, to]),
                (&self.loads, &self.grips),
                &places_at,
            ) {
                return Err(refusal(
                    "carry-turn-way-occupied",
                    "a carrier or the load would meet a body; next: turn it once the way is clear",
                ));
            }
            from = to;
        }
        eprintln!(
            "worldd: {} turns {} degrees in {ticks} ticks; farthest carrier from its hold at the start {}",
            show(activity),
            turn / 1000,
            farthest.map_or_else(
                || "none (no holds)".to_owned(),
                |(_, r, _)| format!("{} mm", r / 1000)
            )
        );
        // A walk the front led is over: the world walks every carrier now.
        let joined = super::steps::member_parent(tree, activity).is_some();
        if joined {
            c.check_activity_track_capacity(walks.len())?;
        }
        self.led.remove(&activity);
        for (body, _, track) in walks {
            let installed = if joined {
                c.carry_for_activity(body, activity, track)
            } else {
                c.carry_on(body, track)
            };
            if let Err(e) = installed {
                eprintln!("worldd: {} was not walked round its load: {e}", show(body));
            }
        }
        let word = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
        self.activities.next = tree.next();
        let load = self
            .carries
            .get(&activity)
            .map(|c| c.board)
            .unwrap_or(activity);
        if let Err(e) = self.activities.carry_track(
            tree,
            activity,
            load,
            "souls:turn",
            (now, now + span),
            None,
            word,
        ) {
            eprintln!("worldd: a turn's track was not said: {e}");
        }
        self.collect(Some((a.id, a.soul)));
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod support_tests;

#[cfg(test)]
mod room_tests;
