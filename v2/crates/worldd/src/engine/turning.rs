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
        // Its own corners reach beyond its carriers: as often as they need, and at every tick.
        let own = sim::activity::carry::Meets::of(&carry.load)?;
        let (f, b) = (
            turned(f0, mid, turn / ticks)?,
            turned(b0, mid, turn / ticks)?,
        );
        let looks = ticks * own.looks((front, back), ([f.x, f.z], [b.x, b.z]));
        for k in 1..=looks {
            let m = turn * k / looks;
            let (f, b) = (turned(f0, mid, m)?, turned(b0, mid, m)?);
            let q = own.at([f.x, f.z], [b.x, b.z]);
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
pub(crate) mod support_tests {
    use super::*;
    use replica::activity::ActivityKind;
    use replica::bodies::{Class, Family, Resource};
    use replica::effects::{
        Body, Change, ChangeRec, Effect, Envelope, Header, Part, Rest, schema_hash,
    };
    use replica::encode::{Name, Value, encode};
    use replica::ids::{Hash, Minter, Purpose, Scope};
    use replica::pose::{Frame, Pose, Support};
    use replica::world_model::{Audience, Kind};
    use sim::activity::{
        Ask,
        carry::{
            Carry,
            grips::{Hold, Holds},
        },
    };
    use sim::ground::Piece;
    use sim::mover::Surface;
    use std::collections::BTreeMap;

    const ACTIVITY: &str =
        "souls:carry@12200000000000000000000000000000000000000000000000000000000000000b91";
    pub(in crate::engine) const BOARD: &str =
        "souls:board@12200000000000000000000000000000000000000000000000000000000000000b92";
    const WALKER: &str =
        "souls:walker@12200000000000000000000000000000000000000000000000000000000000000b93";

    pub(in crate::engine) fn n(s: &str) -> Name {
        Name::new(s).expect("a name")
    }

    pub(in crate::engine) fn humanoid() -> Family {
        let r = |s: &str, class| Resource {
            name: n(s),
            class,
            slot: None,
        };
        Family {
            name: n("souls:humanoid"),
            resources: vec![
                r("souls:leg-left", Class::Locomotion),
                r("souls:leg-right", Class::Locomotion),
            ],
        }
    }

    /// The carry: two roles, front and back, each holding its body's legs.
    fn carry_kind(receiver: bool) -> ActivityKind {
        let role = |r: &str| {
            Value::Map(BTreeMap::from([
                (1, Value::Text(n(r))),
                (2, Value::Text(n(&format!("{r}-place")))),
                (
                    3,
                    Value::Array(vec![Value::Map(BTreeMap::from([
                        (1, Value::Uint(1)),
                        (2, Value::Uint(1)),
                    ]))]),
                ),
            ]))
        };
        let mut roles = vec![role("souls:carry-front"), role("souls:carry-back")];
        if receiver {
            roles.push(role("souls:receiver"));
        }
        ActivityKind::from_value(&Value::Map(BTreeMap::from([
            (1, Value::Text(n(ACTIVITY))),
            (2, Value::Uint(1)),
            (3, Value::Array(roles)),
            (4, Value::Uint(60_000_000)),
            (5, Value::Uint(400_000)),
            (6, Value::Uint(if receiver { 3 } else { 2 })),
        ])))
        .expect("the carry kind")
    }

    fn header(root: Id, ground_kind: &str) -> Header {
        let kinds = [ACTIVITY, BOARD, WALKER, ground_kind]
            .iter()
            .map(|k| Value::Text(n(k)))
            .collect();
        let v = Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"souls/b9-carry/1").to_bytes()),
            ),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(kinds)),
            (7, Value::Array(Vec::new())),
        ]));
        Header::read(&encode(&v).expect("bytes")).expect("a header")
    }

    pub(in crate::engine) fn part(header: &Header, effects: &[Effect]) -> Part {
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (
                2,
                Value::Array(effects.iter().map(Effect::to_value).collect()),
            ),
        ]));
        Part::read(&encode(&v).expect("bytes")).expect("a part")
    }

    pub(in crate::engine) fn fixture(
        stranger: Option<Vec3>,
        reach: i64,
    ) -> (Engine, Tree, Controller, Act) {
        fixture_with_hover(stranger, reach, 0)
    }

    fn fixture_with_hover(
        stranger: Option<Vec3>,
        reach: i64,
        hover_mm: i64,
    ) -> (Engine, Tree, Controller, Act) {
        shifted_fixture(stranger, reach, hover_mm, 0, false)
    }

    fn shifted_fixture(
        stranger: Option<Vec3>,
        reach: i64,
        hover_mm: i64,
        z: i64,
        receiver: bool,
    ) -> (Engine, Tree, Controller, Act) {
        board_fixture(stranger, reach, hover_mm, z, false, receiver)
    }

    pub(in crate::engine) fn board_fixture(
        stranger: Option<Vec3>,
        reach: i64,
        hover_mm: i64,
        z: i64,
        solid: bool,
        receiver: bool,
    ) -> (Engine, Tree, Controller, Act) {
        entry_fixture(stranger, reach, hover_mm, z, solid, receiver, None)
    }

    fn entry_fixture(
        stranger: Option<Vec3>,
        reach: i64,
        hover_mm: i64,
        z: i64,
        solid: bool,
        receiver: bool,
        entry: Option<&replica::rules::json::Value>,
    ) -> (Engine, Tree, Controller, Act) {
        oriented_fixture(stranger, reach, hover_mm, z, solid, receiver, entry, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn oriented_fixture(
        stranger: Option<Vec3>,
        reach: i64,
        hover_mm: i64,
        z: i64,
        solid: bool,
        receiver: bool,
        entry: Option<&replica::rules::json::Value>,
        turn: Option<Quat>,
    ) -> (Engine, Tree, Controller, Act) {
        let zs = [z];
        let (e, tree, c, mut acts) =
            crews_fixture(stranger, reach, hover_mm, &zs, solid, receiver, entry, turn);
        (e, tree, c, acts.remove(0))
    }

    /// As [`board_fixture`], with a crew, its load and a third body at each of `zs`; `stranger` is where the first's is.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn crews_fixture(
        stranger: Option<Vec3>,
        reach: i64,
        hover_mm: i64,
        zs: &[i64],
        solid: bool,
        receiver: bool,
        entry: Option<&replica::rules::json::Value>,
        turn: Option<Quat>,
    ) -> (Engine, Tree, Controller, Vec<Act>) {
        let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
        let (mut tree, mut rules, ground, root) =
            (im.tree, im.rules, im.nodes["ground"], im.nodes["world"]);
        let mut mint = Minter::new(Scope([0x71; 16]));
        let three = 0..3 * zs.len();
        let bodies: Vec<_> = three.clone().map(|_| mint.mint().unwrap()).collect();
        let souls: Vec<_> = three.map(|_| mint.mint().unwrap()).collect();
        let boards: Vec<_> = zs.iter().map(|_| mint.mint().unwrap()).collect();
        let gk = tree
            .node(tree.handle(ground).unwrap())
            .unwrap()
            .kind()
            .as_str()
            .to_owned();
        rules
            .kinds
            .get_mut(&gk)
            .unwrap()
            .children
            .extend([ACTIVITY, BOARD, WALKER].map(|k| k.split('@').next().unwrap().to_owned()));
        let kind = |owner: &str| Kind {
            owner: owner.into(),
            children: Default::default(),
            slots: BTreeMap::new(),
            hands: None,
            fields: Default::default(),
        };
        let mut activity = kind("activity");
        activity
            .slots
            .insert(sim::activity::carry::SLOT, ["thing".to_owned()].into());
        rules.kinds.insert(ACTIVITY.into(), activity);
        rules.kinds.insert(BOARD.into(), kind("thing"));
        rules.kinds.insert(WALKER.into(), kind("family"));
        rules.souls.extend(souls.iter().copied());
        let header = header(root, &gk);
        let third = stranger.unwrap_or(Vec3::new(8_000_000, 0, 0));
        let feet: Vec<_> = (zs.iter())
            .flat_map(|&z| {
                [
                    Vec3::new(1_500_000, 0, z),
                    Vec3::new(-1_500_000, 0, z),
                    Vec3::new(third.x, third.y, third.z + z - zs[0]),
                ]
            })
            .collect();
        let pose = |at| Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position: at,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        };
        let creates = bodies
            .iter()
            .zip(feet.iter())
            .map(|(b, at)| (*b, WALKER, *at))
            .chain((boards.iter().zip(zs)).map(|(b, z)| (*b, BOARD, Vec3::new(0, 0, *z))))
            .map(|(node, kind, at)| ChangeRec {
                change: Change::Create {
                    node,
                    kind: n(kind),
                    pose: pose(at),
                    audience: Audience::Everyone,
                    fields: if let Some(entry) = entry.filter(|_| kind == BOARD) {
                        let solids = sim::ground::scene::solids_for_entry(entry)
                            .unwrap()
                            .unwrap();
                        BTreeMap::from([(sim::ground::scene::F_SOLIDS, solids)])
                    } else if solid && kind == BOARD {
                        let row =
                            Value::Array([0, 0, 1200, 100, 0, 0, 40].map(Value::Uint).to_vec());
                        BTreeMap::from([(sim::ground::scene::F_SOLIDS, Value::Array(vec![row]))])
                    } else {
                        BTreeMap::new()
                    },
                },
                rest: Rest::new(),
            })
            .collect();
        let e = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: ground,
            },
            body: Body::Changes(creates),
            events: None,
            rest: Rest::new(),
        };
        tree.commit(&header, &part(&header, &[e]), &rules).unwrap();
        let z = zs.iter().max().unwrap();
        let corners = vec![
            [-20_000, 0, -20_000],
            [20_000, 0, -20_000],
            [20_000, 0, 20_000 + i32::try_from(z / 1000).unwrap()],
            [-20_000, 0, 20_000 + i32::try_from(z / 1000).unwrap()],
        ];
        let floor = Surface::new(
            ground,
            vec![Piece {
                outline: vec![corners.clone()],
                vertices: corners,
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let mut c = Controller::new();
        for (b, &at) in bodies.iter().zip(&feet) {
            use replica::kinds::sizes::Build;
            let build = Build {
                hover_mm: if *b == bodies[0] { hover_mm } else { 0 },
                ..Build::STANDARD
            };
            c.add_built(
                humanoid(),
                floor
                    .place_built(*b, pose(at).frame, at, Quat::IDENTITY, build)
                    .unwrap(),
                build,
            )
            .unwrap();
        }
        let mut engine = Engine::new(
            header.clone(),
            rules.clone(),
            vec![carry_kind(receiver)],
            Scope([0x72; 16]),
        );
        let acts = (zs.iter().enumerate())
            .map(|(k, &z)| {
                let (of, first) = (3 * k..3 * k + 3, 100 + 10 * k as u64);
                let crew = (
                    &bodies[of.clone()],
                    &souls[of.clone()],
                    boards[k],
                    &feet[of],
                );
                let made = (&mut engine, &mut tree, &mut mint, &mut c);
                let with = (header.clone(), rules.clone(), ground);
                one_crew(made, with, crew, (z, reach, receiver, first), (entry, turn))
            })
            .collect();
        (engine, tree, c, acts)
    }

    /// One crew of two of [`crews_fixture`] with its load up: `(bodies, souls, load, feet)`, its intents from `first` on.
    fn one_crew(
        (engine, tree, mint, c): (&mut Engine, &mut Tree, &mut Minter, &mut Controller),
        (header, rules, ground): (Header, replica::tree::Rules, Id),
        (bodies, souls, board, feet): (&[Id], &[Id], Id, &[Vec3]),
        (z, reach, receiver, first): (i64, i64, bool, u64),
        (entry, turn): (Option<&replica::rules::json::Value>, Option<Quat>),
    ) -> Act {
        let ask = |who: usize, intent| Ask {
            soul: souls[who],
            intent,
            at: 0,
        };
        engine.activities.next = tree.next();
        let a = engine
            .activities
            .propose(tree, mint, ask(0, mint_id(first)), &n(ACTIVITY), ground)
            .unwrap();
        let mut roles = vec!["souls:carry-front", "souls:carry-back"];
        if receiver {
            engine
                .activities
                .set_apart([n("souls:receiver")].into_iter().collect());
            roles.push("souls:receiver");
        }
        for (who, role) in roles.iter().enumerate() {
            engine
                .activities
                .join(
                    tree,
                    mint,
                    c,
                    ask(who, mint_id(first + 1 + who as u64)),
                    bodies[who],
                    a,
                    &n(role),
                    1,
                )
                .unwrap();
        }
        let mut carry = Carry::new(a, board, ground, Audience::Everyone, header, rules);
        if let Some(entry) = entry {
            carry.load = sim::activity::carry::Load::of(entry).unwrap();
            if let Some(q) = turn {
                carry.load.turn = q;
            }
            engine.loads.insert(BOARD.into(), carry.load);
        }
        carry
            .lift(
                tree,
                0,
                feet[0],
                feet[1],
                (Vec3::new(0, 0, z), Quat::IDENTITY),
                mint.mint().unwrap(),
            )
            .unwrap();
        carry
            .step(tree, 5_000_000, feet[0], feet[1], &Fixed::new(vec![]))
            .unwrap();
        let held = carry.load.held().unwrap();
        let mut holds = Holds {
            load: board,
            phase: sim::activity::carry::grips::CARRY.into(),
            since: 0,
            until: None,
            holds: bodies[..2]
                .iter()
                .zip([1, -1])
                .map(|(b, side)| {
                    let p = Vec3::new(side * (1_500_000 - reach), 0, 0);
                    assert_eq!(held.1, turn.unwrap_or(Quat::IDENTITY));
                    let p = held.1.unrotate(p.minus(held.0).unwrap()).unwrap();
                    Hold {
                        body: *b,
                        grip: "end".into(),
                        at: p,
                        hands: [p, p],
                    }
                })
                .collect(),
        };
        if receiver {
            // As during a hand-up: both regular members remain, but the
            // receiver now holds one of the two grips.
            holds.holds[1] = Hold {
                body: bodies[2],
                grip: "side".into(),
                at: Vec3::ZERO,
                hands: [Vec3::ZERO; 2],
            };
        }
        engine.activities.next = tree.next();
        engine
            .activities
            .carry_grips(tree, a, &holds, (5_000_000, Actor::World, Cause::World))
            .unwrap();
        engine.carries.insert(a, carry);
        engine.out.clear();
        Act {
            id: mint.mint().unwrap(),
            soul: souls[0],
            body: bodies[0],
            verb: super::super::Verb::Turn,
            target: Some(a),
            params: BTreeMap::from([(
                3,
                Value::Array(vec![Value::Uint(0), Value::Uint(0), Value::Uint(1_000_000)]),
            )]),
        }
    }
    #[test]
    fn i9386_a_moved_ancestor_displaces_the_material_of_its_child() {
        use sim::ground::scene::F_SOLIDS;
        let (mut e, tree, _, act) = board_fixture(None, 400_000, 0, 0, false, false);
        let c = &e.carries[&act.target.unwrap()];
        let ground = c.ground;
        let mut rules = e.rules.clone();
        rules
            .kinds
            .get_mut(BOARD)
            .unwrap()
            .children
            .extend(["souls:board".into(), "souls:carry".into()]);
        let (parent, child) = (mint_id(900), mint_id(901));
        let pose = |node, x| Pose {
            frame: Frame { node, slot: None },
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: node,
                height: 0,
            },
        };
        let row = Value::Array([0, 0, 100, 100, 0, 0, 3000].map(Value::Uint).to_vec());
        let apply = |e: &Engine, tree: &Tree, changes: Vec<Change>| {
            let effects: Vec<_> = changes
                .into_iter()
                .zip(tree.next()..)
                .map(|(change, sequence)| {
                    let node = match &change {
                        Change::Create { pose, .. } => pose.frame.node,
                        Change::Reparent { node, .. }
                        | Change::Set { node, .. }
                        | Change::Remove { node } => *node,
                        _ => unreachable!(),
                    };
                    Effect {
                        envelope: Envelope {
                            sequence,
                            at: 5_500_000,
                            cause: Cause::World,
                            actor: Actor::World,
                            audience: Audience::Everyone,
                            node,
                        },
                        body: Body::Changes(vec![ChangeRec {
                            change,
                            rest: Rest::new(),
                        }]),
                        events: None,
                        rest: Rest::new(),
                    }
                })
                .collect();
            let mut preview = tree.frozen();
            preview
                .commit(&e.header, &part(&e.header, &effects), &rules)
                .unwrap();
            let clear = e.clear_of_loads(tree, &preview, &effects);
            (preview, clear)
        };
        let create = |x| {
            vec![
                Change::Create {
                    node: parent,
                    kind: n(BOARD),
                    pose: pose(ground, x),
                    audience: Audience::Everyone,
                    fields: BTreeMap::new(),
                },
                Change::Create {
                    node: child,
                    kind: n(BOARD),
                    pose: pose(parent, 0),
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([(F_SOLIDS, Value::Array(vec![row.clone()]))]),
                },
            ]
        };
        let build = |tree: &Tree, changes| apply(&e, tree, changes);
        // This test board has no stored definition or catalogue entry.
        // Its carry envelope alone supplies no solid. Neither does an
        // explicitly empty list.
        let material = |rows| Change::Set {
            node: c.board,
            field: F_SOLIDS,
            to: Value::Array(rows),
            by: None,
        };
        build(&tree, create(0)).1.unwrap();
        let empty = build(&tree, vec![material(vec![])]).0;
        build(&empty, create(0)).1.unwrap();
        let board = Value::Array([0, 0, 1200, 100, 0, 0, 40].map(Value::Uint).to_vec());
        let tree = build(&empty, vec![material(vec![board])]).0;
        let (far, clear) = build(&tree, create(5_000_000));
        clear.unwrap();
        let (near, blocked) = build(&tree, create(0));
        assert_eq!(blocked.unwrap_err().name, "carry.occupied");
        let moved = |x| Change::Reparent {
            node: parent,
            from: pose(ground, 0).frame,
            pose: pose(ground, x),
        };
        assert_eq!(
            build(&far, vec![moved(0)]).1.unwrap_err().name,
            "carry.occupied"
        );
        build(&near, vec![moved(5_000_000)]).1.unwrap();
        build(&near, vec![Change::Remove { node: parent }])
            .1
            .unwrap();
        // A new row clear of the load does not turn the unchanged one
        // into a second addition, even with a changed ancestor.
        let distant = Value::Array([8000, 0, 100, 100, 0, 0, 3000].map(Value::Uint).to_vec());
        let set = |rows| Change::Set {
            node: child,
            field: F_SOLIDS,
            to: Value::Array(rows),
            by: None,
        };
        build(&near, vec![moved(0), set(vec![distant, row.clone()])])
            .1
            .unwrap();
        build(&near, vec![set(vec![])]).1.unwrap();

        // An upstairs crew and the edited post belong to sibling
        // branches. Both must use the ground coordinates.
        let shelf = mint_id(902);
        let mut high = pose(ground, 0);
        high.position.y = 4_000_000;
        let held = tree
            .node(tree.handle(c.activity).unwrap())
            .unwrap()
            .place()
            .unwrap();
        let mut upstairs = build(
            &tree,
            vec![Change::Create {
                node: shelf,
                kind: n(BOARD),
                pose: high,
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            }],
        )
        .0;
        use replica::effects::TransferRec;
        let transfer = mint_id(903);
        let effects: Vec<_> = [
            (
                c.activity,
                TransferRec::Leave {
                    transfer,
                    node: c.activity,
                    lineage: e.header.lineage,
                    zone: e.header.zone,
                    pose: Pose {
                        position: held.position,
                        orientation: held.orientation,
                        ..pose(shelf, 0)
                    },
                },
            ),
            (
                shelf,
                TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                },
            ),
        ]
        .into_iter()
        .zip(upstairs.next()..)
        .map(|((node, transfer), sequence)| Effect {
            envelope: Envelope {
                sequence,
                at: 5_500_000,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Transfer(transfer),
            events: None,
            rest: Rest::new(),
        })
        .collect();
        upstairs
            .commit(&e.header, &part(&e.header, &effects), &rules)
            .unwrap();
        e.carries.get_mut(&act.target.unwrap()).unwrap().ground = shelf;
        apply(&e, &upstairs, create(0)).1.unwrap();
        let mut above = create(0);
        if let Change::Create { pose, .. } = &mut above[0] {
            pose.position.y = 4_000_000;
        }
        assert_eq!(
            apply(&e, &upstairs, above).1.unwrap_err().name,
            "carry.occupied"
        );
    }

    pub(in crate::engine) fn mint_id(n: u64) -> Id {
        Id::new(Scope([0x73; 16]), n).unwrap()
    }

    fn with_receiver() -> (Engine, Tree, Controller, Act) {
        let pair = shifted_fixture(Some(Vec3::new(0, 0, 500_000)), 400_000, 0, 0, true);
        let key = pair.3.target.unwrap();
        assert_eq!(pair.0.activities.members(key).unwrap().len(), 2);
        assert_eq!(pair.0.activities.everyone(key).unwrap().len(), 3);
        pair
    }

    /// A member who joined apart can still have a hand on the load.
    /// A different Soul, body or load cannot take it.
    #[test]
    fn i9364_a_departure_requires_the_actual_member_and_bearer() {
        let (mut e, mut tree, _, act) = with_receiver();
        let key = act.target.unwrap();
        let m = e.activities.everyone(key).unwrap()[2].clone();
        let spare = e.activities.everyone(key).unwrap()[1].clone();
        let before = super::super::holds_on(&tree, key).unwrap();
        let ask = Ask {
            soul: m.soul,
            intent: m.intent,
            at: 6_000_000,
        };
        let untouched = (tree.next(), e.activities.stream.len());
        e.departing_grip(
            &mut tree,
            key,
            spare.body,
            Ask {
                soul: spare.soul,
                ..ask
            },
        )
        .unwrap();
        e.departing_grip(
            &mut tree,
            key,
            m.body,
            Ask {
                soul: act.soul,
                ..ask
            },
        )
        .unwrap();
        e.departing_grip(&mut tree, key, act.body, ask).unwrap();
        e.departing_grip(&mut tree, act.body, m.body, ask).unwrap();
        let load = e.carries[&key].board;
        e.carries.get_mut(&key).unwrap().board = act.body;
        e.departing_grip(&mut tree, key, m.body, ask).unwrap();
        e.carries.get_mut(&key).unwrap().board = load;
        assert_eq!(untouched, (tree.next(), e.activities.stream.len()));
        assert_eq!(super::super::holds_on(&tree, key), Some(before.clone()));
        e.departing_grip(&mut tree, key, m.body, ask).unwrap();
        e.departing_grip(&mut tree, key, m.body, ask).unwrap();
        let g = super::super::holds_on(&tree, key).unwrap();
        assert_eq!(g.holds.len(), 1);
        assert_eq!(g.of(act.body), before.of(act.body));
        assert_eq!(g.since, ask.at);
        assert_eq!(e.activities.stream.len(), untouched.1 + 1);
        assert!(sim::slots::hands::on_load(&tree, m.body).is_none());
        assert_eq!(
            sim::slots::hands::on_load(&tree, act.body).unwrap().load,
            load
        );
    }

    #[test]
    fn i9364_a_client_away_keeps_its_body_and_only_the_other_grip_survives() {
        let (mut e, mut tree, mut c, act) = with_receiver();
        let key = act.target.unwrap();
        let m = e.activities.everyone(key).unwrap()[2].clone();
        let initial = super::super::holds_on(&tree, key).unwrap();
        assert!(e.gone_one(&mut tree, &mut c, m.soul, 5_000_000, 6_000_000));
        assert!(c.body(m.body).is_some());
        assert_eq!(e.activities.everyone(key).unwrap().len(), 2);
        let g = super::super::holds_on(&tree, key).unwrap();
        assert_eq!(g.phase, sim::activity::carry::grips::CARRY);
        assert_eq!(g.since, 6_000_000);
        assert_eq!(g.holds.len(), 1);
        assert_eq!(g.of(act.body), initial.of(act.body));
        assert!(sim::slots::hands::on_load(&tree, m.body).is_none());
        assert_eq!(
            sim::slots::hands::on_load(&tree, act.body).unwrap().load,
            initial.load
        );
    }

    /// A turn with the world's step length unknown, zero or negative is refused by name before anything is changed.
    #[test]
    fn turn_without_a_positive_step_length_refuses_before_tracks() {
        for duration in [None, Some(0), Some(-1)] {
            refused_duration(duration);
        }
    }

    fn refused_duration(duration: Option<Micros>) {
        let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
        e.controller_tick = duration;
        let town = town(&e, &tree, &act);
        let before = tree.to_state();
        let bodies: Vec<_> = c.bodies().copied().collect();
        let error = e
            .turn_act(&mut tree, &mut c, &town, &act, 5_000_000)
            .expect_err("Turn needs the actual positive controller duration");
        assert_eq!(error.name, "carry-turn-duration");
        assert_eq!(tree.to_state(), before);
        assert_eq!(c.bodies().copied().collect::<Vec<_>>(), bodies);
        assert!(c.ids().all(|b| !c.carried(b)));
        assert!(e.out.is_empty());
    }

    /// #8442. N2's front hall door, crossing from one real node to another.
    /// The two holders take the same supported step together through CarryJoint.
    /// The outsider uses an ordinary walk and the world's normal planner and ladder.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Response8442 {
        Denied,
        Wait,
        Stop,
        Replace,
        Clear,
    }

    fn hall8442(entrance: bool, staged: bool, action: Response8442) {
        use crate::bodies::{Ask as MoveAsk, Asked, Bodies, Cut, WALK};
        use Response8442::*;
        const DT: i64 = 50_000;
        let crew_z = if entrance { 41_325_000 } else { 40_950_000 };
        let (mut e, mut tree, mut c, act) = shifted_fixture(None, 400_000, 0, crew_z, false);
        let key = act.target.unwrap();
        let ground = e.carries[&key].ground;
        let doors = sim::links::Doors::new(e.header.clone(), e.rules.clone(), tree.next());
        let t = Town::new(tree.frozen(), ground, doors).unwrap();
        let door = t
            .buildings
            .iter()
            .flat_map(|b| &b.links)
            .find(|l| l.ends[0].is_some_and(|x| x.floor == ground && x.middle().z == 41_459_000))
            .unwrap();
        let (link, hall) = (door.id, door.ends[1].unwrap().floor);
        let (from, at, to, end, alt) = if entrance {
            (ground, 40_865_000, hall, -17_000_000, 38_000_000)
        } else {
            (hall, -19_300_000, ground, 40_250_000, -17_000_000)
        };
        // Before the first tick use the actual town's admission and its triangles.
        let who = c
            .ids()
            .find(|&id| c.body(id).unwrap().pose.position.x == 8_000_000)
            .unwrap();
        c.remove(who);
        let holders = c.ids().collect::<Vec<_>>();
        assert_eq!(holders.len(), 2);
        for &id in &holders {
            let body = *c.body(id).unwrap();
            let placed = t.surfaces[&ground]
                .place(id, body.pose.frame, body.pose.position, Quat::IDENTITY)
                .unwrap();
            c.regrounded(id, Some(placed)).unwrap();
        }
        let mut b = Bodies::new(t, DT).unwrap();
        b.runner.controller = c;
        let start = Vec3::new(0, 0, at);
        let frame = Frame {
            node: from,
            slot: None,
        };
        let walker = b.town.surfaces[&from]
            .place(who, frame, start, Quat::IDENTITY)
            .unwrap();
        b.add_body(humanoid(), walker).unwrap();
        b.begin(6_000_000);
        let walk = |b: &mut Bodies, order, node, z| {
            let ask = Asked {
                body: who,
                actor: Actor::Soul(Id::new(who.scope(), 6).unwrap()),
                ask: MoveAsk::Walk {
                    node,
                    point: Some(Vec3::new(0, 0, z)),
                    gait: None,
                },
                fallbacks: vec![],
            };
            let result = b.start_committed(vec![(order, ask)]);
            assert_eq!(result.len(), 1);
            result[0].1.as_ref().unwrap();
        };
        let drive = |b: &mut Bodies, z| {
            for &id in &holders {
                let m = b.runner.controller.body(id).unwrap();
                let p = m.pose.position;
                let target = Vec3::new(p.x, p.y, z);
                b.town.surfaces[&ground]
                    .check_level_chord(m, target)
                    .unwrap();
                let leg = Track {
                    link: None,
                    line: vec![target],
                    speed: 900_000,
                    to: ground,
                    arrive: None,
                    hold: false,
                };
                b.runner.controller.carry(id, leg).unwrap();
            }
        };
        let (order, other, back) = (mint_id(80), mint_id(81), mint_id(82));
        walk(&mut b, order, to, end);
        if staged {
            // Explicit host-level first-step case. The ordinary reverse order
            // in the other entrance test stops before it asks for a crossing.
            let driver = b.runner.runs.iter().find(|r| r.body == who).unwrap().driver;
            let mut commands = sim::host::Staged::default();
            let speed = if action == Denied { 400_000 } else { WALK };
            commands.crossings.push((who, driver, link, speed));
            for i in 0..2 {
                let refused = sim::host::carry(
                    &commands,
                    &mut b.runner.controller,
                    &mut b.town,
                    6_000_000 + i * DT,
                );
                assert!(refused.is_empty(), "{refused:?}");
                if b.runner.controller.carrying(who) == Some(link) {
                    break;
                }
            }
            assert_eq!(b.runner.controller.carrying(who), Some(link));
        }
        let radius = b.runner.controller.build(who).unwrap().size.radius_mm() * 1000;
        let half = e.carries[&key].load.half.z;
        assert_eq!((radius, half), (280_000, 150_000));
        let mut before = crate::swing::into_frame(&tree, from, start, ground).unwrap();
        let (occupant, fresh) = (Id::new(who.scope(), 98000).unwrap(), mint_id(83));
        let mut home = start;
        if entrance {
            home.z -= if action == Denied { 550_000 } else { 400_000 };
        }
        let retry = if entrance { home.z } else { alt };
        let (mut entered, mut exited) = (0, 0);
        let (mut blocked, mut on_link) = (0, false);
        let mut replies = Vec::new();
        b.moved();
        for tick in 1..=450 {
            let now = 6_000_000 + tick * DT;
            b.runner
                .carrying(e.carried_loads(&tree, &b.runner.controller));
            b.runner.crews(e.crew_bodies(&tree));
            let mut joint = e.joint(&tree, &b.town.versions);
            let results = b.step_jointly(now, &mut joint);
            replies.extend(results);
            let load = e.carries.get_mut(&key).unwrap();
            load.write_staged(&mut tree, now).unwrap();
            let (_, centre, turn) = *load.track.last().unwrap();
            assert_eq!(turn, Quat::IDENTITY);
            let c = &b.runner.controller;
            let m = *c.body(who).unwrap();
            let p = crate::swing::into_frame(&tree, m.pose.frame.node, m.pose.position, ground)
                .unwrap();
            let progress = c.crossing(who);
            let sign = if entrance { -1 } else { 1 };
            // Fixed separating axis at every pair of adjacent samples,
            // including the crew's approach and withdrawal.
            let room = (p.z - centre.z) * sign - half;
            assert!(room >= radius, "tick={tick} room={room}");
            for &id in &holders {
                let h = c.body(id).unwrap().pose.position;
                assert_eq!(h.z, centre.z);
                assert!(h.x.abs() - p.x.abs() >= 2 * radius);
                assert_eq!(h.y, 0);
            }
            assert_eq!(p.y, 0);
            let d = p.minus(before).unwrap();
            assert!(
                d.z * d.z + d.x * d.x <= 70_002_i64.pow(2),
                "tick={tick} {before:?} -> {p:?}"
            );
            if let Some((id, _)) = progress {
                assert_eq!(id, link);
                assert_eq!(p.x, 0);
                assert!((40_865_000..=42_351_000).contains(&p.z));
                assert!(c.crossers().any(|o| o.id == who));
                if p == before {
                    blocked += 1;
                }
            } else {
                assert!(
                    matches!(m.pose.support,Support::Surface{surface,..} if surface == m.pose.frame.node)
                );
                let floor = &b.town.surfaces[&m.pose.frame.node];
                let at = floor
                    .place(who, m.pose.frame, m.pose.position, m.pose.orientation)
                    .unwrap();
                assert_eq!(at.pose.position, m.pose.position);
            }
            let rows = b.moved();
            if on_link && progress.is_none() {
                // Leaving the crossing needs a grounded row even on an
                // exact return to the last position recorded off the link.
                assert!(
                    rows.iter().any(|(id, pose, _, link, _)| *id == who
                        && *pose == m.pose
                        && link.is_none()),
                    "missing landing at tick {tick}"
                );
                exited += 1;
            }
            if !on_link && progress.is_some() {
                entered += 1;
                if !entrance && entered == 1 {
                    home = crate::swing::into_frame(&tree, ground, before, from).unwrap();
                    // Initially the landing was clear. Only now does the crew move.
                    assert!(p.z < 42_341_000 && p.z > 41_459_000);
                    assert!(centre.z + half + radius < 41_459_000);
                    drive(&mut b, 41_265_000);
                }
            }
            before = p;
            on_link = progress.is_some();
            if tick == 20 {
                if action == Denied || (staged && action == Stop) {
                    let gap = if action == Denied { 570_000 } else { 400_000 };
                    if entrance {
                        assert_eq!(p.z - home.z, gap);
                    }
                    let resident = b.town.surfaces[&from]
                        .place(occupant, frame, home, Quat::IDENTITY)
                        .unwrap();
                    b.add_body(humanoid(), resident).unwrap();
                }
                match action {
                    Stop => {
                        assert!(matches!(b.cancel(order), Some(Cut::Stopped)));
                    }
                    Denied => {
                        walk(&mut b, other, from, retry);
                        if !entrance {
                            drive(&mut b, 39_265_000);
                        }
                    }
                    Replace => walk(&mut b, other, from, alt),
                    Clear => {
                        assert!(blocked > 0);
                        drive(&mut b, 39_265_000);
                    }
                    Wait => {}
                }
            }
            if action == Stop && staged && tick == 21 {
                assert_eq!((p, on_link), (start, false));
            }
            if action == Denied {
                if (21..=190).contains(&tick) {
                    assert!(progress.is_some());
                    assert!((home.z - m.pose.position.z).abs() >= 2 * radius);
                }
                if tick == 100 {
                    walk(&mut b, back, from, retry);
                }
                if tick == 190 {
                    assert!(b.runner.controller.remove(occupant));
                }
                if tick == 220 {
                    assert!(!on_link);
                    walk(&mut b, fresh, from, alt);
                }
            }
            if tick == 120 && action == Clear {
                assert!(replies.contains(&(order, Ok(()))));
                walk(&mut b, back, from, alt);
            }
        }
        if !entrance {
            assert!(entered > 0);
        }
        assert!(!on_link, "blocked link still owns this body after 22.5 s");
        assert_eq!(entered, exited);
        assert!(b.moving(who).is_none());
        assert_eq!(b.runner.controller.body(who).unwrap().pose.frame.node, from);
        match action {
            Clear => {
                assert_eq!(replies, [(order, Ok(())), (back, Ok(()))]);
                assert_eq!(entered, 2);
            }
            Replace => {
                assert_eq!(
                    replies,
                    [(order, Err("claim-taken".into())), (other, Ok(()))]
                );
                let p = b.runner.controller.body(who).unwrap().pose.position;
                assert!((p.z - alt).abs() < 100_000);
            }
            Denied => assert_eq!(
                replies,
                [
                    (order, Err("claim-taken".into())),
                    (other, Err("goal-unreachable".into())),
                    (back, Err("goal-unreachable".into())),
                    (fresh, Ok(()))
                ]
            ),
            Stop => assert!(replies.is_empty()),
            Wait => assert_eq!(replies, [(order, Err("goal-unreachable".into()))]),
        }
    }
    #[test]
    fn link8442_occupied_target() {
        hall8442(true, true, Response8442::Denied);
    }
    #[test]
    fn link8442_occupied_source() {
        hall8442(false, false, Response8442::Denied);
    }
    #[test]
    fn link8442_approach() {
        hall8442(true, false, Response8442::Wait);
    }
    #[test]
    fn link8442_approach_retreat() {
        hall8442(true, false, Response8442::Replace);
    }
    #[test]
    fn link8442_first_step_stop() {
        hall8442(true, true, Response8442::Stop);
    }
    #[test]
    fn link8442_after_entry_wait() {
        hall8442(false, false, Response8442::Wait);
    }
    #[test]
    fn link8442_after_entry_stop() {
        hall8442(false, false, Response8442::Stop);
    }
    #[test]
    fn link8442_after_entry_replace() {
        hall8442(false, false, Response8442::Replace);
    }
    #[test]
    fn link8442_after_entry_clear_and_reverse() {
        hall8442(false, false, Response8442::Clear);
    }

    fn walk_driver(c: &mut Controller, start: Vec3) -> (Id, sim::controller::Driver) {
        use replica::bodies::{SkillShape, Want};
        let who = c
            .ids()
            .find(|&id| c.body(id).unwrap().pose.position == start)
            .unwrap();
        let driver = c
            .claim(
                who,
                &SkillShape {
                    name: n("souls:walk"),
                    claims: vec![Want::All(Class::Locomotion)],
                    blocks: vec![],
                    cancelled_by: vec![],
                },
            )
            .unwrap();
        (who, driver)
    }

    #[test]
    fn i9355_offsets_check_a_tall_start_a_late_change_and_the_low_last_edge() {
        use super::super::carry_room::{PlacesAt, offset_free};
        use replica::kinds::sizes::Build;
        for (z, short_ok) in [(0, true), (350_000, false), (700_000, false)] {
            let start = Vec3::new(0, 0, z);
            let (mut e, tree, mut c, act) = fixture(Some(start), 400_000);
            let (who, _) = walk_driver(&mut c, start);
            let held = e.carries.get_mut(&act.target.unwrap()).unwrap();
            held.load.half.y = 100_000;
            held.load.rest = 100_000;
            held.aside = Some([0, 700_000]);
            held.bend = Some([50_000, 525_000]);
            let ground = held.ground;
            let t0 = 6_020_000;
            held.release(&tree, t0, ground, None, "souls:carry-blocked")
                .unwrap()
                .unwrap();
            let fits = |c: &Controller, h: &Carry| offset_free(&tree, c, h, &PlacesAt::new(), None);
            assert!(!fits(&c, held));
            let short = Build {
                height_mm: 700,
                ..Build::STANDARD
            };
            c.admit_height(who, short).unwrap();
            assert_eq!(fits(&c, held), short_ok);
            if short_ok {
                let start = held.hoist.unwrap().at;
                let end = held.hoist.unwrap().t1;
                c.admit_height(who, Build::STANDARD).unwrap();
                assert!(!fits(&c, held));
                assert!(!held.adjust_descent(
                    t0 + 50_000,
                    Err(super::super::refusal("carry.occupied", "occupied"))
                ));
                assert_eq!(held.hoist.unwrap().at, start);
                assert_eq!(held.hoist.unwrap().t1, end + 50_000);
                c.admit_height(who, short).unwrap();
                assert!(fits(&c, held));
            }
        }
    }

    #[test]
    fn i9355_a_vertical_extension_keeps_the_body_check_at_the_offset() {
        use super::super::carry_room::{PlacesAt, offset_free};
        use replica::kinds::sizes::Build;
        let target = Vec3::new(0, 0, 700_000);
        let (mut e, mut tree, mut c, act) = fixture(Some(target), 400_000);
        let (who, _) = walk_driver(&mut c, target);
        let moved = *c.body(who).unwrap();
        assert!(c.remove(who));
        let held = e.carries.get_mut(&act.target.unwrap()).unwrap();
        held.load.half.y = 100_000;
        held.load.rest = 100_000;
        held.aside = Some([0, 700_000]);
        let ground = held.ground;
        let (_, end) = held
            .release(&tree, 6_020_000, ground, None, "souls:carry-blocked")
            .unwrap()
            .unwrap();
        assert!(offset_free(&tree, &c, held, &PlacesAt::new(), None));
        assert!(
            !held
                .lower(&mut tree, end - 100_000, || unreachable!())
                .unwrap()
        );
        assert!(held.adjust_descent(end - 50_000, Ok(20_000)));
        let h = held.hoist.unwrap();
        assert!(h.clock.offset_release && h.clock.changed_rest);
        assert_eq!((h.from.0.x, h.from.0.z), (h.to.0.x, h.to.0.z));
        assert!(h.at.0.y > h.to.0.y);
        assert!(offset_free(&tree, &c, held, &PlacesAt::new(), None));
        c.add_built(humanoid(), moved, Build::STANDARD).unwrap();
        assert!(!offset_free(&tree, &c, held, &PlacesAt::new(), None));
        assert!(c.remove(who));
        assert!(offset_free(&tree, &c, held, &PlacesAt::new(), None));
    }

    #[test]
    fn i9355_the_physical_end_is_checked_again_at_the_offset_write() {
        use crate::engine::holds_on;
        let (mut e, mut tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        let key = act.target.unwrap();
        let mut carry = e.carries.remove(&key).unwrap();
        let ground = carry.ground;
        let mut holds = holds_on(&tree, key).unwrap();
        holds.holds.truncate(1);
        holds.since = 5_500_000;
        e.activities.next = tree.next();
        e.activities
            .carry_grips(
                &mut tree,
                key,
                &holds,
                (holds.since, Actor::World, Cause::World),
            )
            .unwrap();
        carry.load.middle.y = 20_000;
        carry.load.half.y = 20_000;
        carry.held = Some((Vec3::ZERO, Quat::IDENTITY));
        carry.load = carry.load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
        carry.aside = Some([0, 450_000]);
        let now = 6_000_000;
        let (_, end) = carry
            .release(&tree, now, ground, None, "souls:partner-left")
            .unwrap()
            .unwrap();
        assert!(carry.hoist.unwrap().clock.offset_release);
        e.physical_descent_clear(&tree, &carry, &c, now, 0).unwrap();
        let who = c
            .ids()
            .find(|&id| c.body(id).unwrap().pose.position.x == 8_000_000)
            .unwrap();
        let mut bystander = *c.body(who).unwrap();
        let build = c.build(who).unwrap();
        assert!(c.remove(who));
        assert!(e.physical_descent_clear(&tree, &carry, &c, now, 0).is_err());
        c.add_built(humanoid(), bystander, build).unwrap();
        // A stranger at the very same local coordinates on a different
        // ground has no bearing on this transfer.
        let elsewhere = mint_id(800);
        let root = tree.node(tree.root()).unwrap().id();
        let ground_kind = tree
            .node(tree.handle(ground).unwrap())
            .unwrap()
            .kind()
            .clone();
        for (node, kind, parent) in [
            (elsewhere, ground_kind, root),
            (mint_id(801), n(WALKER), elsewhere),
        ] {
            let effect = Effect {
                envelope: Envelope {
                    sequence: tree.next(),
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: parent,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Create {
                        node,
                        kind,
                        pose: Pose {
                            frame: Frame {
                                node: parent,
                                slot: None,
                            },
                            position: Vec3::new(0, 0, 450_000),
                            orientation: Quat::IDENTITY,
                            support: Support::Surface {
                                surface: parent,
                                height: 0,
                            },
                        },
                        audience: Audience::Everyone,
                        fields: BTreeMap::new(),
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            tree.commit(&e.header, &part(&e.header, &[effect]), &e.rules)
                .unwrap();
        }
        e.release_descent_clear(&tree, &carry, Some(&c), now + 50_000, 0)
            .unwrap();
        e.activities.next = tree.next();
        e.activities.stream.clear();
        carry.log.parts.clear();
        e.prepare_landing(&tree, key, carry, end).unwrap();
        let ready = e.carry_ready.pop().unwrap();
        assert!(!e.landing_changed(&tree, &ready, None));
        assert!(!e.fit_landing_occupied(&tree, &ready, Some(&c), end + 50_000));
        // Only the installed 40 mm high solid, extending 200 mm beyond
        // the load, touches the newly arrived foot.
        assert!(c.remove(who));
        bystander.pose.position = Vec3::new(1_450_000, 0, 450_000);
        c.add_built(humanoid(), bystander, build).unwrap();
        assert!(e.fit_landing_occupied(&tree, &ready, Some(&c), end + 100_000));
        assert!(!e.same_landing(&ready));
        assert_eq!(holds_on(&tree, key).unwrap().holds, holds.holds);
        let carry = e.carries.remove(&key).unwrap();
        assert!(
            e.release_descent_clear(&tree, &carry, Some(&c), end + 150_000, 0)
                .is_err()
        );
        assert!(c.remove(who));
        bystander.pose.position.x = 1_500_000;
        c.add_built(humanoid(), bystander, build).unwrap();
        e.release_descent_clear(&tree, &carry, Some(&c), end + 200_000, 0)
            .unwrap();
        assert!(
            e.release_descent_clear(&tree, &carry, Some(&c), end + 200_000, 250_000)
                .is_err()
        );
        e.prepare_landing(&tree, key, carry, end + 250_000).unwrap();
        let retry = e.carry_ready.pop().unwrap();
        assert!(c.remove(who));
        assert!(e.fit_landing_occupied(&tree, &retry, Some(&c), end + 300_000));
        assert!(!e.same_landing(&retry));
        assert!(e.carries.contains_key(&key));
    }

    #[test]
    fn i9355_a_walker_and_a_second_crews_carrier_meet_the_real_corner() {
        use replica::kinds::sizes::Build;
        use sim::controller::Joint;
        let start = Vec3::new(1_500_000, 0, 400_000);
        let (mut e, tree, mut c, act) = fixture(Some(start), 400_000);
        let key = act.target.unwrap();
        let town = town(&e, &tree, &act);
        let (who, _) = walk_driver(&mut c, start);
        let held = e.carries.get_mut(&key).unwrap();
        held.load.half.y = 300_000;
        held.load.rest = 300_000;
        held.aside = Some([0, 400_000]);
        held.bend = Some([390_000, 400_000]);
        let ground = held.ground;
        let t0 = 6_020_000;
        held.release(&tree, t0, ground, None, "souls:carry-blocked")
            .unwrap()
            .unwrap();
        let contact = |c: &mut Controller, e: &mut Engine, build: Build| {
            c.admit_height(who, build).unwrap();
            let mut joint = e.joint(&tree, &town.versions);
            assert!(joint.crews(t0 + 50_000).is_empty());
            let step = [1_500_000, 1_470_000].map(|x| {
                let mut m = *c.body(who).unwrap();
                m.pose.position = Vec3::new(x, 0, 400_000);
                m
            });
            let walks = joint.passes(c, step);
            let across = super::super::carry_room::avoids(
                &joint.loads,
                mint_id(200),
                &tree,
                c,
                &|_| Some(step),
                std::iter::once(who),
            );
            (walks, across)
        };
        assert_eq!(contact(&mut c, &mut e, Build::STANDARD), (false, false));
        let short = Build {
            height_mm: 700,
            ..Build::STANDARD
        };
        assert_eq!(contact(&mut c, &mut e, short), (true, true));
        e.carries.get_mut(&key).unwrap().bend = None;
        assert_eq!(contact(&mut c, &mut e, Build::STANDARD), (true, true));
    }

    #[test]
    fn a_set_down_reserves_the_remaining_descent_after_the_first_sample() {
        descent(0);
    }
    #[test]
    fn a_release_aside_reserves_the_remaining_descent_before_the_turn_down() {
        descent(1_200_000);
    }

    fn descent(aside: i64) {
        use replica::pose::Mode;
        use sim::controller::Part as Control;
        let side = if aside == 0 { -1 } else { 1 };
        let start = Vec3::new(0, 0, aside + side * 435_000);
        let (mut e, mut tree, mut c, act) = fixture(Some(start), 400_000);
        let key = act.target.unwrap();
        let town = town(&e, &tree, &act);
        let (who, driver) = walk_driver(&mut c, start);
        use replica::kinds::sizes::Build;
        let short = Build {
            height_mm: 700,
            ..c.build(who).unwrap()
        };
        c.admit_height(who, short).unwrap();
        let held = e.carries.get_mut(&key).unwrap();
        // The held part's underside starts at 750 mm. A 700 mm body can
        // stand beneath it before lowering begins.
        held.load.half.y = 300_000;
        held.load.rest = 300_000;
        let t0 = 6_020_000;
        let ground = held.ground;
        if aside == 0 {
            let front = Vec3::new(1_500_000, 0, 0);
            let back = Vec3::new(-1_500_000, 0, 0);
            held.set_down(&tree, t0, ground, front, back, None, mint_id(300))
                .unwrap();
        } else {
            held.aside = Some([0, aside]);
            held.release(&tree, t0, ground, None, "souls:carry-blocked")
                .unwrap()
                .unwrap();
        }
        let t = t0 + 30_000;
        assert!(!held.lower(&mut tree, t, || unreachable!()).unwrap());
        let h = held.hoist.unwrap();
        let low = held.low(h.at).unwrap();
        assert!(low > short.height_mm * 1000);
        assert_eq!(h.to.0.z, aside);
        let edge = held.load.half.z + short.size.radius_mm() * 1000;
        assert!(side * (start.z - aside) > edge);
        let (_, band) = e.carried_loads(&tree, &c)[0].outline.unwrap();
        if aside == 0 {
            assert_eq!(low, 720_000);
            assert_eq!(band[0], h.floor);
        } else {
            use sim::controller::Joint;
            // Midway across, outside both endpoint footprints, the part
            // is still high. Only the shorter walker can go underneath it.
            assert!(band[0] > short.height_mm * 1000);
            let mut joint = e.joint(&tree, &town.versions);
            assert!(joint.crews(t + 50_000).is_empty());
            for (build, passes) in [(Build::STANDARD, false), (short, true)] {
                c.admit_height(who, build).unwrap();
                let step = [1_285_000, 1_255_000].map(|x| {
                    let mut m = *c.body(who).unwrap();
                    m.pose.position = Vec3::new(x, 0, aside / 2);
                    m
                });
                assert_eq!(joint.passes(&c, step), passes);
            }
        }
        let walk = |c: &mut Controller, e: &mut Engine, tree: &Tree, at, direction| {
            let v = Vec3::new(0, 0, direction * 600_000_i64);
            c.set(who, driver, Control::Velocity(v, Mode::Surface))
                .unwrap();
            let mut joint = e.joint(tree, &town.versions);
            let out = c.step_jointly(|_, _, _| Some(&town.surfaces), 50_000, at, 1, &mut joint);
            assert!(out.refused.is_empty());
            c.body(who).unwrap().pose.position
        };
        let at = t + 50_000;
        let entered = walk(&mut c, &mut e, &tree, at, -side);
        let held = e.carries.get_mut(&key).unwrap();
        assert!(!held.lower(&mut tree, at, || unreachable!()).unwrap());
        let next = held.low(held.hoist.unwrap().at).unwrap();
        if aside == 0 {
            assert!(next < short.height_mm * 1000);
        }
        assert_eq!(entered, start);
        let clear = walk(&mut c, &mut e, &tree, t + 100_000, side);
        assert!(side * (clear.z - start.z) > 0, "walker can go back out");
    }

    #[test]
    fn a_departed_side_cannot_cross_the_load_or_freeze_unrelated_walkers() {
        use replica::pose::Mode;
        use sim::controller::Part as Control;
        let mut results = Vec::new();
        for lowering in [false, true] {
            for near in [false, true] {
                let start = Vec3::new(if near { 0 } else { 3_000_000 }, 0, -435_000);
                let (mut e, tree, mut c, act) = fixture(Some(start), 400_000);
                let key = act.target.unwrap();
                let town = town(&e, &tree, &act);
                let (who, driver) = walk_driver(&mut c, start);
                let held = e.carries.get_mut(&key).unwrap();
                // A required side stays on the load's record across departure.
                // One is retired. The other may still walk after leaving.
                held.load.crew = 4;
                held.sides = vec![
                    (mint_id(301), [0, 600_000]),
                    (if near { who } else { mint_id(302) }, [0, -600_000]),
                ];
                let t = 6_000_000;
                if lowering {
                    held.release(&tree, t, held.ground, None, "souls:partner-left")
                        .unwrap()
                        .unwrap();
                } else {
                    e.kept.insert(key, ("souls:partner-left", None));
                }
                let v = Vec3::new(0, 0, 600_000);
                c.set(who, driver, Control::Velocity(v, Mode::Surface))
                    .unwrap();
                let mut joint = e.joint(&tree, &town.versions);
                let at = t + 50_000;
                let out = c.step_jointly(|_, _, _| Some(&town.surfaces), 50_000, at, 1, &mut joint);
                assert!(out.refused.is_empty());
                let after = c.body(who).unwrap().pose.position;
                results.push((
                    after.z - start.z,
                    e.carried_loads(&tree, &c)[0].carriers.len(),
                ));
            }
        }
        assert_eq!(results, [(30_000, 2), (0, 2), (30_000, 2), (0, 2)]);
    }

    // A 2.5 m rail held slightly diagonally. Its grips stay within
    // 0.4 m of the two carriers at either angle.
    fn stationary_rail(yaw: i64, stranger: Option<Vec3>) -> (Engine, Tree, Controller, Act) {
        let entry = replica::rules::json::parse(
            r#"{
                "format":"souls-entry/1","kind":"souls:board","owner":"thing",
                "points":{"a":{"role":"grip","at_mm":[-1200,50,0]},
                          "b":{"role":"grip","at_mm":[1200,50,0]}},
                "geometry":{"bounds_mm":[2500,100,100]}
            }"#,
        )
        .unwrap();
        oriented_fixture(
            stranger,
            300_000,
            0,
            0,
            false,
            false,
            Some(&entry),
            Some(Quat::from_yaw_mdeg(yaw).unwrap()),
        )
    }

    #[test]
    fn stationary_points_follow_the_rail_at_either_angle_and_only_at_rest() {
        for yaw in [-8000, 0, 8000] {
            let (mut e, tree, c, act) = stationary_rail(yaw, None);
            let a = act.target.unwrap();
            let view = |e: &Engine| e.carried_loads(&tree, &c).remove(0);
            let held = e.carries.get_mut(&a).unwrap();
            let (t, p, q) = *held.track.last().unwrap();
            let twist = Quat::from_yaw_mdeg(1000).unwrap();
            held.track = vec![(t - 50_000, p, twist), (t, p, q)];
            let turning = view(&e);
            assert_eq!(turning.velocity, Vec3::ZERO);
            e.carries.get_mut(&a).unwrap().track[0].2 = q;
            let still = view(&e);
            assert_eq!(turning.outline, still.outline);
            assert_eq!(turning.carriers, still.carriers);
            if yaw == 0 {
                assert_eq!(turning, still);
            } else {
                assert_ne!(turning.points, still.points);
                let turn = Quat::from_yaw_mdeg(yaw).unwrap();
                let xs: Vec<_> = still
                    .points
                    .iter()
                    .map(|pt| {
                        let local = turn.unrotate(Vec3::new(pt.x - p.x, 0, pt.z - p.z)).unwrap();
                        assert!(local.z.abs() <= 3);
                        local.x
                    })
                    .collect();
                assert!(
                    *xs.iter().min().unwrap() <= -1_099_990
                        && *xs.iter().max().unwrap() >= 1_099_990
                );
            }
            let tilt = Quat::new(0, 1 << 30, 0, 0).unwrap();
            e.carries.get_mut(&a).unwrap().track[0].2 = tilt;
            assert!(!super::super::still_askew(
                &tree,
                &e.carries[&a],
                (p, tilt),
                None
            ));
            e.carries.get_mut(&a).unwrap().track[0].2 = q;
            let staged = sim::activity::carry::Staged {
                node: (p, q),
                sample: (p, twist),
                lift: None,
            };
            e.carries.get_mut(&a).unwrap().staged = Some(staged);
            assert_eq!(turning.points, view(&e).points);
            e.carries.get_mut(&a).unwrap().staged = None;
            e.carries.get_mut(&a).unwrap().track[0].1.x -= 10_000;
            let walking = view(&e);
            assert_ne!(walking.velocity, Vec3::ZERO);
            assert_eq!(turning.points, walking.points);
            e.carries.get_mut(&a).unwrap().track[0].1 = p;
            assert_eq!(still, view(&e));
            let held = e.carries.get_mut(&a).unwrap();
            held.track.clear();
            held.span = 0;
            e.kept
                .insert(a, ("souls:world-restarted", Some(((p, q), Some(0)))));
            assert_eq!(still, view(&e));
        }
    }

    #[test]
    fn a_missing_holder_does_not_prove_the_rail_is_stationary() {
        let (mut e, tree, mut c, act) = stationary_rail(8_000, None);
        let a = act.target.unwrap();
        let held = e.carries.get_mut(&a).unwrap();
        let (t, p, q) = *held.track.last().unwrap();
        held.track = vec![
            (t - 50_000, p, Quat::from_yaw_mdeg(1000).unwrap()),
            (t, p, q),
        ];
        let original = e.carried_loads(&tree, &c).remove(0);
        let held = e.carries.get_mut(&a).unwrap();
        held.track.clear();
        held.span = 0;
        e.kept
            .insert(a, ("souls:world-restarted", Some(((p, q), Some(0)))));
        assert_ne!(e.carried_loads(&tree, &c)[0].points, original.points);
        e.carries
            .get_mut(&a)
            .unwrap()
            .sides
            .push((mint_id(301), [0, 600_000]));
        assert_eq!(e.carried_loads(&tree, &c)[0].points, original.points);
        e.carries.get_mut(&a).unwrap().sides.clear();
        assert_eq!(original.carriers.len(), 2);
        for id in original.carriers {
            assert!(c.remove(id));
            assert_eq!(e.carried_loads(&tree, &c)[0].points, original.points);
        }
    }

    #[test]
    fn the_sweep_still_stops_a_step_into_either_side_of_a_stationary_rail() {
        for side in [-1, 1] {
            let at = Vec3::new(0, 0, side * 360_000);
            for recovered in [false, true] {
                for inward in [false, true] {
                    let (mut e, tree, mut c, act) = stationary_rail(side * 8000, Some(at));
                    let key = act.target.unwrap();
                    let town = town(&e, &tree, &act);
                    let who = c
                        .ids()
                        .find(|&id| c.body(id).unwrap().pose.position == at)
                        .unwrap();
                    let held = e.carries.get_mut(&key).unwrap();
                    let ground = held.ground;
                    let (t, p, q) = *held.track.last().unwrap();
                    if recovered {
                        held.track.clear();
                        held.span = 0;
                        e.kept
                            .insert(key, ("souls:world-restarted", Some(((p, q), Some(0)))));
                    } else {
                        held.track = vec![(t - 50_000, p, q), (t, p, q)];
                    }
                    assert!(e.carried_loads(&tree, &c)[0].outline.is_some());
                    let goal = Vec3::new(0, 0, side * if inward { 290_000 } else { 430_000 });
                    c.carry(who, track(vec![at, goal], ground, 1_400_000))
                        .unwrap();
                    let mut joint = e.joint(&tree, &town.versions);
                    let out = c.step_jointly(
                        |_, _, _| Some(&town.surfaces),
                        50_000,
                        t + 50_000,
                        1,
                        &mut joint,
                    );
                    assert!(out.refused.is_empty());
                    assert_eq!(
                        c.body(who).unwrap().pose.position,
                        if inward { at } else { goal },
                        "side={side} recovered={recovered}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_walker_cannot_cross_a_waiting_load_when_no_crew_is_stepping() {
        for landing in [false, true] {
            for (x, clear) in [(0, false), (3_000_000, true)] {
                let at = Vec3::new(x, 0, -1_100_000);
                let goal = Vec3::new(x, 0, 1_100_000);
                let (mut e, mut tree, mut c, act) = fixture(Some(at), 400_000);
                let key = act.target.unwrap();
                let town = town(&e, &tree, &act);
                let who = c
                    .ids()
                    .find(|&id| c.body(id).unwrap().pose.position == at)
                    .unwrap();
                let ground = e.carries[&key].ground;
                if landing {
                    let mut held = e.carries.remove(&key).unwrap();
                    let (_, end) = held
                        .release(&tree, 6_000_000, ground, None, "souls:carry-blocked")
                        .unwrap()
                        .unwrap();
                    assert!(!held.lower(&mut tree, end - 1, || unreachable!()).unwrap());
                    e.activities.next = tree.next();
                    e.prepare_landing(&tree, key, held, end).unwrap();
                } else {
                    let held = e.carries.get_mut(&key).unwrap();
                    let (t, p, q) = *held.track.last().unwrap();
                    let mut earlier = p;
                    earlier.x -= 10_000;
                    held.track = vec![(t - 50_000, earlier, q), (t, p, q)];
                    let before = e.carried_loads(&tree, &c);
                    assert_eq!(before.len(), 1);
                    assert!(before[0].outline.is_some());
                    assert_ne!(before[0].velocity, Vec3::ZERO);
                    e.kept
                        .insert(key, ("souls:world-restarted", Some(((p, q), Some(0)))));
                    assert_eq!(e.carried_loads(&tree, &c)[0].velocity, Vec3::ZERO);
                    let held = e.carries.get_mut(&key).unwrap();
                    held.track.clear();
                    held.span = 0;
                    let after = e.carried_loads(&tree, &c);
                    assert_eq!(after.len(), 1);
                    assert_eq!(after[0].outline, before[0].outline);
                    assert_eq!(after[0].points, before[0].points);
                    assert_eq!(after[0].velocity, Vec3::ZERO);
                }
                c.carry(who, track(vec![at, goal], ground, 2_200_000))
                    .unwrap();
                let mut joint = e.joint(&tree, &town.versions);
                let out = c.step_jointly(
                    |_, _, _| Some(&town.surfaces),
                    1_000_000,
                    12_000_000,
                    1,
                    &mut joint,
                );
                assert!(out.refused.is_empty());
                assert_eq!(
                    c.body(who).unwrap().pose.position,
                    if clear { goal } else { at },
                    "landing={landing}, x={x}"
                );
            }
        }
    }

    #[test]
    fn a_second_crew_cannot_step_under_a_set_down_or_into_a_release_aside() {
        use sim::controller::Joint;
        for aside in [0, 1_200_000] {
            let start = Vec3::new(0, 0, aside + 435_000);
            let (mut e, mut tree, mut c, act) = fixture(Some(start), 400_000);
            let key = act.target.unwrap();
            let town = town(&e, &tree, &act);
            let who = c
                .ids()
                .find(|&id| c.body(id).unwrap().pose.position == start)
                .unwrap();
            let mut short = c.build(who).unwrap();
            short.height_mm = 700;
            c.admit_height(who, short).unwrap();
            let held = e.carries.get_mut(&key).unwrap();
            held.load.half.y = 300_000;
            held.load.rest = 300_000;
            let t0 = 6_020_000;
            let ground = held.ground;
            if aside == 0 {
                held.set_down(
                    &tree,
                    t0,
                    ground,
                    Vec3::new(1_500_000, 0, 0),
                    Vec3::new(-1_500_000, 0, 0),
                    None,
                    mint_id(300),
                )
                .unwrap();
            } else {
                held.aside = Some([0, aside]);
                held.release(&tree, t0, ground, None, "souls:carry-blocked")
                    .unwrap()
                    .unwrap();
            }
            let t = t0 + 30_000;
            assert!(!held.lower(&mut tree, t, || unreachable!()).unwrap());
            let h = held.hoist.unwrap();
            assert!(held.low(h.at).unwrap() > short.height_mm * 1000);
            assert_eq!(h.to.0.z, aside);
            let edge = held.load.half.z + short.size.radius_mm() * 1000;
            let mut joint = e.joint(&tree, &town.versions);
            assert!(joint.crews(t + 50_000).is_empty());
            let crosses = |from, z| {
                let path = |id| {
                    Some([from, z].map(|at| {
                        let mut m = *c.body(id).unwrap();
                        m.pose.position = Vec3::new(0, 0, at);
                        m
                    }))
                };
                super::super::carry_room::avoids(
                    &joint.loads,
                    mint_id(200),
                    &tree,
                    &c,
                    &path,
                    std::iter::once(who),
                )
            };
            // The next sample alone would allow both steps underneath.
            assert!(crosses(aside + edge + 35_000, aside + edge + 5_000));
            if aside > 0 {
                assert!(crosses(aside / 2, aside / 2 - 30_000));
            }
            assert!(!crosses(aside + edge + 5_000, aside + edge - 25_000));
        }
    }

    /// A material change to the riding node is relevant while lowering
    /// and at the prepared end, even though it is absent from the map.
    #[test]
    fn i9377_lowering_checks_the_same_box_until_the_actual_transfer() {
        use super::super::clear_of_lowering;
        use replica::rules::json::parse;
        use sim::ground::scene::{F_SOLIDS, solids_for_entry, solids_under};
        let (mut e, mut tree, _, act) = fixture(None, 400_000);
        let key = act.target.unwrap();
        let mut held = e.carries.remove(&key).unwrap();
        let board = held.board;
        let ground = held.ground;
        let entry = include_str!("../../../sim/src/structure/fixtures/test_two_by_four.json")
            .replace("mars:test_two_by_four", "souls:board");
        let entries = parse(&format!("{{\"sample\":{entry}}}")).unwrap();
        let entry = entries.get("sample").unwrap();
        // Rebuild as a restart does. No earlier walking samples survive it.
        let (_, at, heading) = held.track.pop().unwrap();
        held.track.clear();
        let place = tree
            .node(tree.handle(board).unwrap())
            .unwrap()
            .place()
            .unwrap();
        held.load = sim::activity::carry::Load::of(entry)
            .unwrap()
            .held_at(place.position, place.orientation)
            .unwrap()
            .at_height(at.y, 0);
        let row = solids_for_entry(entry).unwrap().unwrap();
        let header = e.header.clone();
        let rules = e.rules.clone();
        let set = |tree: &mut Tree, field, to, at| {
            let effect = Effect {
                envelope: Envelope {
                    sequence: tree.next(),
                    at,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: board,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node: board,
                        field,
                        to,
                        by: None,
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            tree.commit(&header, &part(&header, &[effect]), &rules)
                .unwrap();
        };
        set(&mut tree, F_SOLIDS, row.clone(), 5_100_000);
        held.check_released_box(&tree, &entries, heading);
        let (_, end) = held
            .release(
                &tree,
                6_000_000,
                ground,
                Some(((at, heading), Some(0))),
                "souls:world-restarted",
            )
            .unwrap()
            .unwrap();
        let mut same = tree.frozen();
        set(&mut same, F_SOLIDS, row, 6_000_001);
        clear_of_lowering(&held, &same, &[board]).unwrap();
        set(&mut same, 501, Value::Uint(1), 6_000_002);
        clear_of_lowering(&held, &same, &[board]).unwrap();
        let mut changed = tree.frozen();
        set(&mut changed, F_SOLIDS, Value::Array(Vec::new()), 6_000_001);
        assert!(clear_of_lowering(&held, &changed, &[board]).is_err());

        assert!(
            !held
                .lower(&mut tree, end - HOIST_TICK, || unreachable!())
                .unwrap()
        );
        let mut actual = held.planning_copy();
        held.log.parts.clear();
        e.activities.next = tree.next();
        e.activities.stream.clear();
        e.prepare_landing(&tree, key, held, end).unwrap();
        assert!(clear_of_lowering(e.lowering_poses().next().unwrap(), &changed, &[board]).is_err());
        let ready = e.carry_ready.pop().unwrap();
        assert!(!e.landing_changed(&tree, &ready, None));
        assert!(e.landing_changed(&changed, &ready, None));
        assert!(e.carries[&key].check_box_current(&changed).is_err());
        actual.check_box_current(&tree).unwrap();
        assert!(actual.lower(&mut tree, end, || Ok(mint_id(600))).unwrap());
        let solids = solids_under(
            &tree,
            tree.handle(board).unwrap(),
            tree.handle(ground).unwrap(),
        )
        .unwrap();
        assert_eq!(solids.len(), 1);
        let b = &solids[0];
        assert_eq!((b.y0, b.y1), (0, 89000));
        assert!(
            b.ring
                .iter()
                .all(|p| p[0].abs() == 914000 && p[1].abs() == 19000)
        );
        set(&mut tree, F_SOLIDS, Value::Array(Vec::new()), end + 1);
        assert!(
            solids_under(
                &tree,
                tree.handle(board).unwrap(),
                tree.handle(ground).unwrap()
            )
            .unwrap()
            .is_empty()
        );
    }

    // Stage a second already-held pose at commit. A last step of
    // 50 mm would put the solid through it. This tests the handback
    // to the clock, independent of how the crews reached the spot.
    #[test]
    fn i9351_a_prepared_landing_waits_for_another_held_load() {
        for requested in [true, false] {
            let (mut e, mut tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
            let key = act.target.unwrap();
            let town = town(&e, &tree, &act);
            let mut held = e.carries.remove(&key).unwrap();
            let ground = held.ground;
            let by = requested.then_some((act.id, act.soul));
            let t0 = 6_000_000;
            let (_, end) = if requested {
                held.set_down(
                    &tree,
                    t0,
                    ground,
                    Vec3::new(1_500_000, 0, 0),
                    Vec3::new(-1_500_000, 0, 0),
                    by,
                    mint_id(300),
                )
                .unwrap()
            } else {
                held.release(&tree, t0, ground, None, "souls:partner-left")
                    .unwrap()
                    .unwrap()
            };
            assert!(
                !held
                    .lower(&mut tree, end - HOIST_TICK, || unreachable!())
                    .unwrap()
            );
            held.log.parts.clear();
            let h = held.hoist.unwrap();
            assert!(h.at.0.y > 30_000);
            let mut other = held.planning_copy();
            let second = mint_id(400);
            other.activity = second;
            other.board = mint_id(401);
            other.load.half.y = 10_000;
            other.hoist.as_mut().unwrap().at.0.y = 20_000;
            e.activities.next = tree.next();
            e.activities.stream.clear();
            e.prepare_landing(&tree, key, held, end).unwrap();
            let prepared = e.carry_ready.pop().unwrap();
            assert_eq!(prepared.by, by);
            let transfer = e.carry_landings[&key].1.clone();
            e.carry_landings.insert(second, (other, transfer));
            let refused = e
                .direct_landing_clear(&tree, &e.carry_landings[&key].0, end, false)
                .unwrap_err();
            assert_eq!(refused.name, "carry.lowering-occupied");
            e.resume_landing(&prepared);
            let mut slots = sim::slots::Slots::new();
            for n in 0..3 {
                e.tick(&tree, &mut c, &mut slots, &town, end + n * HOIST_TICK);
                let kept = e.carries[&key].hoist.unwrap();
                assert_eq!((kept.by, kept.at), (by, h.at));
                assert!(e.carries[&key].descent_waiting());
                assert!(e.carry_ready.is_empty());
                assert!(!e.landings_unmapped.contains(&key));
            }
            let waits = e
                .out
                .iter()
                .flat_map(|e| e.events.iter().flatten())
                .filter(|e| e.name.as_str() == "souls:set-down-waiting")
                .collect::<Vec<_>>();
            assert_eq!(waits.len(), 1);
            assert_eq!(
                waits[0].fields.get(&3),
                Some(&Value::Bytes(b"carry.lowering-occupied".to_vec()))
            );
            e.carry_landings.remove(&second);
            let now = end + 3 * HOIST_TICK;
            e.tick(&tree, &mut c, &mut slots, &town, now);
            assert_eq!(e.carry_ready.len(), 1);
            let ready = e.carry_ready.pop().unwrap();
            e.resume_landing(&prepared);
            assert!(e.same_landing(&ready));
            assert_eq!((ready.by, ready.holders.clone()), (by, prepared.holders));
            assert_eq!(ready.answer_intent(), by.map(|(i, _)| i));
            e.part_written(&ready, true, now, &tree);
            assert!(!e.carries.contains_key(&key));
            assert!(!e.carry_landings.contains_key(&key));
            assert!(e.carry_ready.is_empty());
        }
    }

    #[test]
    fn i9357_final_retirement_requires_a_verified_rest() {
        let tilt = Quat::new(929_887_697, 309_962_566, 309_962_566, 309_962_566).unwrap();
        for (q, can_land) in [(tilt, false), (Quat::IDENTITY, true)] {
            let (mut e, tree, c, act) = board_fixture(None, 400_000, 0, 0, true, false);
            let key = act.target.unwrap();
            let mut carry = e.carries.remove(&key).unwrap();
            let requested = Some((act.id, act.soul));
            let mut from = carry.track.last().unwrap().1;
            from.y = 2_000_000;
            carry.track.clear();
            let ground = carry.ground;
            carry
                .release(
                    &tree,
                    6_000_000,
                    ground,
                    Some(((from, q), Some(0))),
                    "souls:world-restarted",
                )
                .unwrap()
                .unwrap();
            carry.hoist.as_mut().unwrap().by = requested;
            let h = carry.hoist.unwrap();
            e.answering.insert(key, act.id);
            // With all three bodies missing from the controller the old
            // fixture has no proof. With the real bodies it is a clear,
            // low beam in the open and only the tilt prevents landing.
            assert!(
                e.retirement_rest(&Controller::new(), &tree, &mut carry, 6_050_000, None, true)
                    .is_err()
            );
            let rest = e.retirement_rest(&c, &tree, &mut carry, 6_050_000, None, true);
            assert_eq!(rest.ok().map(|r| r.0), can_land.then_some([0, 0]));
            if !can_land {
                assert_eq!(carry.hoist.unwrap().at, h.at);
                e.retirement_reply(&tree, &carry, Some(h), false);
                assert_eq!(e.interrupted_landings.len(), 1);
                let (id, soul, why) = &e.interrupted_landings[0];
                assert_eq!((*id, *soul), (act.id, act.soul));
                assert_eq!(why.name, "act.interrupted");
                assert!(why.detail.contains("unsupported"));
                assert!(!e.answering.contains_key(&key));
            }
        }
    }

    /// The same transfer can be prepared twice at the same tick. The
    /// replica may not yet have seen a grip change on the first read.
    #[test]
    fn i9357_same_transfer_after_a_hand_changes() {
        for departed in [false, true] {
            let (mut e, mut tree, _, act) = fixture(None, 400_000);
            let key = act.target.unwrap();
            let mut held = e.carries.remove(&key).unwrap();
            let (_, end) = held
                .set_down(
                    &tree,
                    6_000_000,
                    held.ground,
                    Vec3::new(1_500_000, 0, 0),
                    Vec3::new(-1_500_000, 0, 0),
                    Some((act.id, act.soul)),
                    mint_id(300),
                )
                .unwrap();
            assert!(
                !held
                    .lower(&mut tree, end - HOIST_TICK, || unreachable!())
                    .unwrap()
            );
            held.log.parts.clear();
            let mut latest = tree.frozen();
            let mut grips = super::super::holds_on(&tree, key).unwrap();
            for (i, current) in [&mut tree, &mut latest].into_iter().enumerate() {
                if i == 1 {
                    if departed {
                        grips.holds.pop();
                    } else {
                        grips.holds[0].hands[0].x += 1;
                    }
                }
                e.activities.next = current.next();
                e.activities
                    .carry_grips(current, key, &grips, (end, Actor::World, Cause::World))
                    .unwrap();
            }
            e.activities.stream.clear();
            e.activities.next = tree.next();
            e.prepare_landing(&tree, key, held, end).unwrap();
            let old = e.carry_ready.pop().unwrap();
            let initial = e.carry_landings[&key].1.clone();
            assert!(e.landing_changed(&latest, &old, None));
            let held = e.carries.remove(&key).unwrap();
            e.activities.next = latest.next();
            e.prepare_landing(&latest, key, held, end).unwrap();
            let current = e.carry_ready.pop().unwrap();
            let final_record = &e.carry_landings[&key].1;
            assert_eq!(initial.transfer, final_record.transfer);
            assert_ne!(initial.release, final_record.release);
            assert_eq!(final_record.release.as_ref().unwrap().holds, grips.holds);
            assert!(e.landing_changed(&latest, &old, None));
            assert!(!e.retry(old.clone(), end, &latest));
            e.part_written(&old, false, end, &latest);
            assert!(e.same_landing(&current));
            assert!(!e.landing_changed(&latest, &current, None));
        }
    }

    /// #9464: the load a run ended itself on is left held at the next start, and said on its crew's node at the first
    /// tick. A replay given the recorded input does the same with neither the note nor the build's name; with no such
    /// input it leaves nothing held. A note of another build, or one already taken, changes nothing.
    #[test]
    fn i9464_a_load_left_held_is_on_the_log_and_replays_without_the_note() {
        use crate::stalled::{Left, Note};
        type Given = Option<BTreeMap<Id, Left>>;
        let run = |build: &str, note: Option<&str>, given: Given| {
            let (mut e, tree, mut c, act) = fixture(None, 400_000);
            let town = town(&e, &tree, &act);
            let key = act.target.unwrap();
            let load = e.carries.remove(&key).unwrap().board;
            e.activities.next = tree.next();
            e.riding.push((key, load));
            let note = note.map(|build| Note {
                build: build.into(),
                crew: key,
                load,
                at: 7,
            });
            let mut e = e.with_note(build.into(), note, given, Default::default());
            e.tick(
                &tree,
                &mut c,
                &mut sim::slots::Slots::new(),
                &town,
                6_000_000,
            );
            let held = e.kept.contains_key(&key);
            (e.out.clone(), std::mem::take(&mut e.left_now), held)
        };
        let (live, recorded, held) = run("b1", Some("b1"), None);
        assert!(held, "it is not tried again unasked");
        assert_eq!(recorded.len(), 1);
        use replica::effects::{Body, Change};
        let written = live.iter().any(|e| match &e.body {
            Body::Changes(cs) => cs.iter().any(|c| match &c.change {
                Change::Set {
                    node, field, to, ..
                } => {
                    *field == sim::activity::carry::F_LEFT_HELD
                        && (*node, to) == (recorded[0].0, &recorded[0].1)
                }
                _ => false,
            }),
            _ => false,
        });
        assert!(written, "the fact is on the crew's node");
        let given: BTreeMap<Id, Left> = recorded
            .iter()
            .map(|(crew, v)| (*crew, Left::read(v).expect("what the node says")))
            .collect();
        let (replayed, again, _) = run("another", None, Some(given));
        assert_eq!(replayed, live, "the same effects without the note");
        assert_eq!(again, recorded);
        let (plain, none, held) = run("b1", None, None);
        assert!(!held && none.is_empty() && plain != live);
        assert_eq!(
            run("b1", Some("b0"), None),
            (plain.clone(), Vec::new(), false)
        );
        assert_eq!(run("b1", None, Some(BTreeMap::new())).0, plain);
    }

    /// #9464, #5665: no walk of a crew is taken while a restart still holds its load, and its answer says why.
    #[test]
    fn i9464_no_walk_is_taken_with_a_load_the_restart_still_holds() {
        let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
        let key = act.target.unwrap();
        let load = e.carries.remove(&key).unwrap().board;
        let first = e.activities.members(key).unwrap()[0].clone();
        let front = first.body;
        let ask = sim::activity::Ask {
            soul: first.soul,
            intent: act.id,
            at: 5_000_000,
        };
        e.activities.next = tree.next();
        e.activities.start(&mut tree, &mut c, ask, key).unwrap();
        e.activities.next = tree.next();
        assert!(e.rider_held(
            &mut tree,
            &c,
            (key, load),
            6_000_000,
            None,
            super::super::RESTARTED
        ));
        let walk = |e: &Engine, tree: &Tree| {
            let named = BTreeMap::from([(super::super::CREW_WALK, key.to_value())]);
            e.bound(tree, front, "eden:walk", None, &named)
                .map(|r| (r.name, r.detail.to_string()))
        };
        let refused = |said: Option<(&'static str, String)>, why: &str| {
            let (name, detail) = said.expect("refused");
            assert_eq!(name, "in-a-crew");
            assert!(detail.contains(why), "{detail}");
        };
        refused(walk(&e, &tree), "in its turn, so this walk");
        // Its turn came, and its landing is judged off the clock, or found no room.
        e.owed.clear();
        refused(walk(&e, &tree), "once it can rest there");
        // #9719: as long as places between the rings are still to be looked at, too. Once none near takes it, only its
        // crew can bring it to one, and the walk is taken.
        e.between.insert(key, super::super::SHIFTS - 1);
        assert!(e.looks_on(key));
        refused(walk(&e, &tree), "once it can rest there");
        e.between.insert(key, super::super::SHIFTS);
        assert!(!e.looks_on(key));
        e.no_ground.insert(key);
        // Not known to hold it as they must, they would leave it behind: refused, with what they can do.
        refused(walk(&e, &tree), "cannot carry it on");
        refused(walk(&e, &tree), "try: activity:leave");
        e.carries.get_mut(&key).unwrap().span = 3_000_000;
        assert_eq!(walk(&e, &tree), None);
        // Nor can too few of them.
        let takes = std::mem::replace(&mut e.carries.get_mut(&key).unwrap().load.crew, 3);
        refused(walk(&e, &tree), "cannot carry it on");
        e.carries.get_mut(&key).unwrap().load.crew = takes;
        // Nor with one of its sides in the place of an end that left.
        let back = e.activities.members(key).unwrap()[1].body;
        e.carries.get_mut(&key).unwrap().sides = vec![(back, [0, 0])];
        refused(walk(&e, &tree), "cannot carry it on");
        e.carries.get_mut(&key).unwrap().sides.clear();
        // The walk takes the load along: it is kept no more, though no landing of it is being judged.
        let (kept, said, judged) = (
            e.kept.clone(),
            e.waiting_said.clone(),
            e.kept_judged.clone(),
        );
        e.no_break_off(key);
        e.walked(&tree, &mut c, front, act.id, 6_000_000, true, None, None);
        assert!(!e.kept.contains_key(&key));
        (e.kept, e.waiting_said, e.kept_judged) = (kept, said, judged);
        e.led.clear();
        e.carries.get_mut(&key).unwrap().span = 0;
        e.no_ground.clear();
        e.between.clear();
        use crate::stalled::Tried;
        for (tried, next) in [
            (Tried::No, "carry:set-down tries"),
            (Tried::Asked, "when its last holder leaves"),
            (Tried::Ended, "only another build"),
        ] {
            let left = crate::stalled::Left {
                load: Some(load),
                build: "b".into(),
                tried,
                at: 1,
            };
            e.left.insert(key, left);
            refused(walk(&e, &tree), next);
        }
        // Owed again, it is set down in its turn.
        e.left.clear();
        e.owed.insert(key);
        assert!(e.restart_owes());
        let town = town(&e, &tree, &act);
        let mut slots = sim::slots::Slots::new();
        e.tick(&tree, &mut c, &mut slots, &town, 6_050_000);
        assert!(!e.restart_owes());
        assert!(e.carries.get(&key).is_none_or(Carry::lowering));
    }

    /// #9464: of loads held one above another the lowest is set down first; the one above waits while that one is still
    /// to come down, and is never set down through one that stays held.
    #[test]
    fn i9464_a_load_held_above_another_waits_for_it() {
        let (mut e, mut tree, c, act) = fixture(None, 400_000);
        let upper = act.target.unwrap();
        let high = e.carries.remove(&upper).unwrap();
        let mut low = high.planning_copy();
        let (lower, apart) = (mint_id(400), mint_id(402));
        low.activity = lower;
        low.board = mint_id(401);
        let mut far = high.planning_copy();
        far.activity = apart;
        far.board = mint_id(403);
        let at = |x: i64, y: i64| Some(((Vec3::new(x, y, 0), Quat::IDENTITY), None));
        for (a, k, here) in [
            (upper, high, at(0, 1_200_000)),
            (lower, low, at(100_000, 700_000)),
            (apart, far, at(20_000_000, 1_500_000)),
        ] {
            let mut k = k;
            k.track.clear();
            k.hoist = None;
            e.carries.insert(a, k);
            e.kept.insert(a, (super::super::RESTARTED, here));
            e.owed.insert(a);
        }
        e.activities.next = tree.next();
        assert_eq!(e.held_below(upper), Some(lower));
        assert_eq!((e.held_below(lower), e.held_below(apart)), (None, None));
        assert_eq!(e.kept_turn(&mut tree, &c, 6_000_000), Some(lower));
        // The lower one is left held: the one beside goes on, and the one above is held too, never tried.
        e.owed.remove(&lower);
        let left = crate::stalled::Left {
            load: None,
            build: String::new(),
            tried: crate::stalled::Tried::No,
            at: 1,
        };
        e.left.insert(lower, left);
        assert_eq!(e.kept_turn(&mut tree, &c, 6_000_000), Some(apart));
        e.owed.remove(&apart);
        e.carries.remove(&apart);
        e.kept.remove(&apart);
        assert_eq!(e.kept_turn(&mut tree, &c, 6_000_000), None);
        assert!(!e.owed.contains(&upper));
        // Once it is gone the one above is tried.
        e.carries.remove(&lower);
        e.kept.remove(&lower);
        assert_eq!(e.kept_turn(&mut tree, &c, 6_000_000), Some(upper));
    }

    #[test]
    fn i9372_expiry_over_a_bystander_keeps_the_ordinary_restart_clearance() {
        let run = |early: bool| {
            // Unlike the zero-thickness generic plank, give the load both
            // the declared resting bounds and the material they generate.
            let entry = replica::rules::json::parse(
                r#"{
              "format":"souls-entry/1","kind":"souls:board","owner":"thing",
              "points":{"a":{"role":"grip","at_mm":[-1100,20,0]},
                        "b":{"role":"grip","at_mm":[1100,20,0]}},
              "geometry":{"bounds_mm":[2400,40,300]}
            }"#,
            )
            .unwrap();
            let (mut e, mut tree, mut c, act) =
                entry_fixture(Some(Vec3::ZERO), 400_000, 0, 0, false, false, Some(&entry));
            let key = act.target.unwrap();
            let all = e.activities.everyone(key).unwrap().to_vec();
            let held = e.carries.remove(&key).unwrap();
            let board = held.board;
            let ground = held.ground;
            let now = 6_000_000;
            e.activities.next = tree.next();
            if early {
                e.riding.push((key, board));
            } else {
                e.resume_rider(&mut tree, &c, key, board, now);
                assert!(e.kept.contains_key(&key));
            }
            for (step, m) in all.iter().enumerate() {
                e.activities.next = tree.next();
                assert!(e.gone_one(&mut tree, &mut c, m.soul, 5_000_000, now));
                assert!(e.riding.is_empty());
                if step == 0 {
                    let n = tree.node(tree.handle(board).unwrap()).unwrap();
                    assert_eq!(n.parent(), Some(key));
                    let holds = super::super::holds_on(&tree, key).unwrap();
                    assert_eq!(holds.holds.len(), 1);
                    assert!(holds.of(all[1].body).is_some());
                }
            }
            assert!(tree.handle(key).is_none());
            let n = tree.node(tree.handle(board).unwrap()).unwrap();
            assert_eq!((n.parent(), n.slot()), (Some(ground), None));
            let p = n.place().unwrap();
            assert_eq!(p.orientation, Quat::IDENTITY);
            eprintln!("occupied restart early {early} rest {:?}", p.position);
            assert_eq!(p.position.y, 0);
            assert!(p.position.z.abs() >= 150_000 + 280_000, "{p:?}");
            p.position
        };
        assert_eq!(run(true), run(false));
    }

    /// The final member, including an apart receiver, removes the
    /// activity node. Every earlier departure leaves the load in its
    /// slot and the remaining member's assignment unchanged.
    #[test]
    fn i9372_expiry_consumes_only_its_rider_in_either_order() {
        for order in [[0, 1], [1, 0]] {
            let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
            let key = act.target.unwrap();
            let all = e.activities.everyone(key).unwrap().to_vec();
            e.activities
                .set_apart([all[1].role.clone()].into_iter().collect());
            let carry = e.carries.remove(&key).unwrap();
            let board = carry.board;
            // Sentinels for the riders on either side in the restore list.
            let mut ids = Minter::new(Scope([0x72; 16]));
            let mut pair = || (ids.mint().unwrap(), ids.mint().unwrap());
            let kept = [pair(), pair()];
            e.riding = vec![kept[0], (key, board), kept[1]];
            for (step, index) in order.into_iter().enumerate() {
                e.activities.next = tree.next();
                let gone = e.gone_one(&mut tree, &mut c, all[index].soul, 5_000_000, 6_000_000);
                assert_eq!(gone, step == 0);
                assert_eq!(e.riding, kept);
                let n = tree.node(tree.handle(board).unwrap()).unwrap();
                if step == 0 {
                    assert_eq!(n.parent(), Some(key));
                    let holds = super::super::holds_on(&tree, key).unwrap();
                    assert_eq!(holds.holds.len(), 1);
                    assert!(holds.of(all[1 - index].body).is_some());
                    assert!(e.carries.contains_key(&key));
                } else {
                    // #9493: nobody has judged a landing here, so the last one's body holds on.
                    assert_eq!(n.parent(), Some(key));
                    let holds = super::super::holds_on(&tree, key).unwrap();
                    assert!(holds.of(all[index].body).is_some());
                    assert!(e.carries.contains_key(&key));
                }
                for m in &all {
                    assert!(c.body(m.body).is_some());
                }
            }
        }
    }

    /// #9493: the last holder of a load nobody can set down yet. Its client lost, its body holds on, also where this
    /// build must not work the load out (#9464). Its kind withdrawn, it is let go and the activity ends, as before.
    #[test]
    fn i9493_only_a_lost_client_holds_on() {
        use super::super::{Left, WorldLeave};
        use crate::stalled::Tried;
        for (why, left_out) in [
            (WorldLeave::Gone(5_000_000), None),
            (WorldLeave::Gone(5_000_000), Some(Tried::No)),
            (WorldLeave::Gone(5_000_000), Some(Tried::Ended)),
            (WorldLeave::Withdrawn("souls:kind-withdrawn"), None),
        ] {
            let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
            // Its landing is judged beside the clock: with nobody to judge it, it would be on its way down at once.
            e.judges = matches!(why, WorldLeave::Gone(_)) && left_out.is_none();
            let key = act.target.unwrap();
            let all = e.activities.everyone(key).unwrap().to_vec();
            let board = e.carries[&key].board;
            e.activities.next = tree.next();
            assert!(e.gone_one(&mut tree, &mut c, all[0].soul, 5_000_000, 6_000_000));
            e.no_ground.insert(key);
            if let Some(tried) = left_out {
                let left = crate::stalled::Left {
                    load: Some(board),
                    build: String::new(),
                    tried,
                    at: 1,
                };
                e.left.insert(key, left);
            }
            e.activities.next = tree.next();
            let holds_on = matches!(why, WorldLeave::Gone(_));
            let left = e.leave_for_world(&mut tree, &mut c, key, all[1].soul, why, 6_050_000);
            // Asked about again when something changes, not every so often: that would keep the world awake.
            assert!(left != Left::Again, "left out {left_out:?}");
            assert_eq!(e.activities.members(key).is_some(), holds_on);
            let n = tree.node(tree.handle(board).unwrap()).unwrap();
            assert_eq!(n.parent() == Some(key), holds_on);
            assert_eq!(e.held_on.len(), usize::from(holds_on));
            if !holds_on {
                continue;
            }
            assert!(e.kept_changed().is_empty(), "nothing changed");
            assert!(!e.landing_judged(), "and the world may sleep");
            // Its load lies: it is asked again, once.
            let carry = e.carries.remove(&key).unwrap();
            assert_eq!(e.kept_changed(), [(all[1].soul, 5_000_000)]);
            assert!(e.kept_changed().is_empty());
            // So it is when another takes hold, and never once its client is back.
            e.carries.insert(key, carry);
            e.held_on.insert((key, all[1].soul), (5_000_000, 0));
            assert_eq!(e.kept_changed(), [(all[1].soul, 5_000_000)]);
            e.held_on.insert((key, all[1].soul), (5_000_000, 0));
            e.kept_retain(|_| None);
            assert!(e.held_on.is_empty());
        }
    }

    /// #9493: a load only a lost client's body holds, and nothing takes, is judged at once, then after 1, 2, 4 s and so
    /// on to 60 s; at once again when a body in its way moves or its crew changes.
    #[test]
    fn i9493_a_load_nothing_takes_is_judged_at_a_slowing_pace() {
        const S: i64 = 1_000_000;
        let (mut e, tree, c, act) = fixture(None, 400_000);
        let key = act.target.unwrap();
        let due = |e: &Engine, now| e.slow_due(&tree, &c, key, now, &Default::default());
        assert!(due(&e, 0), "one not asked slowly always is");
        e.slow_down(key, 0);
        let mut now = 0;
        for wait in [1, 2, 4, 8, 16, 32, 60, 60] {
            assert!(due(&e, now));
            e.slow_judged(&tree, &c, key, None, now);
            assert!(!due(&e, now + wait * S - 1));
            now += wait * S;
        }
        // One in its way who has gone since.
        e.waiting_said.insert(key, [mint_id(900)].into());
        e.slow_judged(&tree, &c, key, None, now);
        assert!(!due(&e, now + S));
        let slow = e.slow.get_mut(&key).unwrap();
        slow.near.insert(mint_id(900), (Some(Vec3::ZERO), false));
        assert!(due(&e, now + S));
        e.slow_judged(&tree, &c, key, None, now + S);
        assert!(due(&e, now + 2 * S), "and starts anew");
        e.slow_judged(&tree, &c, key, None, now + 2 * S);
        e.slow.get_mut(&key).unwrap().crew += 1;
        assert!(due(&e, now + 2 * S));
    }

    /// #10083: what the clock does not watch can end unseen. Met at any one look of a round, it has the load judged every
    /// second until something watched changes; not one whose client is lost.
    #[test]
    fn i10083_what_is_not_watched_is_asked_again_every_second() {
        use super::super::lowering::Barred;
        const S: i64 = 1_000_000;
        let round = i64::from(super::super::SHIFTS) + 1;
        let there = Vec3::new(0, 0, 1_000_000);
        let (mut e, mut tree, mut c, act) = fixture(Some(there), 400_000);
        let key = act.target.unwrap();
        let who = |id: &Id| c.body(*id).unwrap().pose.position == there;
        let who = c.ids().find(who).unwrap();
        e.kept.insert(key, ("souls:partner-left", None));
        e.between.insert(key, super::super::SHIFTS);
        e.no_ground.insert(key);
        // Whether it is judged at `now`: it finds no place, and `more` says that a guard refused one.
        let mut judged = |e: &mut Engine, c: &Controller, more: bool, now: i64| {
            let turn = e.kept_turn(&mut tree, c, now) == Some(key);
            if turn {
                let by = c.body(who).map(|_| who).into_iter().collect();
                e.slow_judged(&tree, c, key, Some(Barred { by, more }), now);
            }
            turn
        };
        for n in 0..round {
            assert!(judged(&mut e, &c, n == 2, n * HOIST_TICK), "look {n}");
        }
        let mut last = (round - 1) * HOIST_TICK;
        for n in 0..20 {
            assert!(!judged(&mut e, &c, false, last + S - 1), "{n}");
            last += S;
            assert!(judged(&mut e, &c, false, last), "{n}");
        }
        // The one in the way has gone: a round anew, and nothing unseen in it.
        c.remove(who);
        for n in 1..=round {
            assert!(
                judged(&mut e, &c, false, last + n * HOIST_TICK),
                "again {n}"
            );
        }
        last += round * HOIST_TICK;
        for wait in [1, 2, 4] {
            assert!(!judged(&mut e, &c, false, last + wait * S - 1), "{wait} s");
            last += wait * S;
            assert!(judged(&mut e, &c, false, last), "{wait} s");
        }
        // One whose client is lost is judged ever more seldom all the same.
        e.slow_down(key, last);
        for wait in [8, 16, 32, 60] {
            assert!(
                !judged(&mut e, &c, true, last + wait * S - 1),
                "lost, {wait} s"
            );
            last += wait * S;
            assert!(judged(&mut e, &c, true, last), "lost, {wait} s");
        }
    }

    /// #10083: a crew's load that no place near takes is judged at every tick until every place was looked at, then after
    /// 1, 2, 4 s and so on to 16 s. As soon as one who barred a place stands otherwise, a thing near it comes or goes or
    /// one of its crew asks to leave, it is judged at every tick again until every place was looked at anew.
    #[test]
    fn i10083_a_load_nothing_takes_is_judged_again_once_what_bars_it_changes() {
        use super::super::lowering::Barred;
        const S: i64 = 1_000_000;
        let round = i64::from(super::super::SHIFTS) + 1;
        let there = Vec3::new(0, 0, 1_000_000);
        let (mut e, mut tree, mut c, act) = fixture(Some(there), 400_000);
        let key = act.target.unwrap();
        let who = |id: &Id| c.body(*id).unwrap().pose.position == there;
        let who = c.ids().find(who).unwrap();
        e.kept.insert(key, ("souls:partner-left", None));
        e.between.insert(key, super::super::SHIFTS);
        e.no_ground.insert(key);
        // One tick at `now`: whether the load is judged. It finds no place, `by` in the way.
        let judged = |e: &mut Engine, tree: &mut Tree, c: &Controller, by: &[Id], now| {
            let turn = e.kept_turn(tree, c, now) == Some(key);
            if turn {
                let barred = Barred {
                    by: by.iter().copied().collect(),
                    more: false,
                };
                e.slow_judged(tree, c, key, Some(barred), now);
            }
            turn
        };
        // At how many ticks in a row from `now` on it is judged, and the last of them.
        let row = |e: &mut Engine, tree: &mut Tree, c: &Controller, by: &[Id], now: i64| {
            let n = (0..100).take_while(|n| judged(e, tree, c, by, now + n * HOIST_TICK));
            let n = i64::try_from(n.count()).unwrap();
            (n, now + (n - 1) * HOIST_TICK)
        };
        let (times, mut last) = row(&mut e, &mut tree, &c, &[who], 0);
        assert_eq!(times, round, "every place is looked at first");
        for wait in [1, 2, 4, 8, 16, 16] {
            assert!(!judged(&mut e, &mut tree, &c, &[who], last + wait * S - 1));
            last += wait * S;
            assert!(judged(&mut e, &mut tree, &c, &[who], last), "{wait} s");
        }
        // The one in the way has gone.
        c.remove(who);
        let (times, last) = row(&mut e, &mut tree, &c, &[], last + HOIST_TICK);
        assert_eq!(times, round, "gone");
        assert!(!judged(&mut e, &mut tree, &c, &[], last + S - 1));
        // A thing far off changes nothing, one near does, and so does its going.
        let ground = e.carries[&key].ground;
        let set = |tree: &Tree, change: Change, node: Id| {
            let effect = Effect {
                envelope: Envelope {
                    sequence: tree.next(),
                    at: 5_500_000,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            let (header, mut next) = (e.header.clone(), tree.frozen());
            let rules = e.rules.clone();
            next.commit(&header, &part(&header, &[effect]), &rules)
                .unwrap();
            next
        };
        let post = |node: Id, x: i64| {
            let row = Value::Array([0, 0, 100, 100, 0, 0, 3000].map(Value::Uint).to_vec());
            Change::Create {
                node,
                kind: n(BOARD),
                pose: Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position: Vec3::new(x, 0, 2_000_000),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([(sim::ground::scene::F_SOLIDS, Value::Array(vec![row]))]),
            }
        };
        let mut far = set(&tree, post(mint_id(910), 15_000_000), ground);
        let mut near = set(&far, post(mint_id(911), 500_000), ground);
        let gone = Change::Remove { node: mint_id(911) };
        let mut gone = set(&near, gone, mint_id(911));
        let now = last + HOIST_TICK;
        assert!(!judged(&mut e, &mut far, &c, &[], now), "far off");
        let (times, last) = row(&mut e, &mut near, &c, &[], now);
        assert_eq!(times, round, "a post beside it");
        let (times, last) = row(&mut e, &mut gone, &c, &[], last + HOIST_TICK);
        assert_eq!(times, round, "and gone again");
        // A leave is not kept waiting for the next time, nor does it have the load judged at every tick while it waits.
        let first = e.activities.everyone(key).unwrap()[0].clone();
        let mut leave = act.clone();
        (leave.id, leave.verb) = (mint_id(912), super::super::Verb::Leave);
        (leave.body, leave.soul) = (first.body, first.soul);
        e.held.insert(key, vec![leave]);
        let (times, last) = row(&mut e, &mut gone, &c, &[], last + HOIST_TICK);
        assert_eq!(times, round, "a leave");
        assert!(!judged(&mut e, &mut gone, &c, &[], last + S - 1));
        assert!(judged(&mut e, &mut gone, &c, &[], last + S));
        // The world does not sleep over one whose client is there.
        assert!(!e.slow[&key].lost);
    }

    #[test]
    fn i9357_apart_receiver_can_leave_first_or_last_during_a_prepared_release() {
        for order in [[0, 1], [1, 0]] {
            let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
            let key = act.target.unwrap();
            let all = e.activities.everyone(key).unwrap().to_vec();
            e.activities
                .set_apart([all[1].role.clone()].into_iter().collect());
            let mut held = e.carries.remove(&key).unwrap();
            let board = held.board;
            let ground = held.ground;
            let (_, end) = held
                .release(&tree, 6_000_000, ground, None, "souls:carry-blocked")
                .unwrap()
                .unwrap();
            assert!(!held.lower(&mut tree, end - 1, || unreachable!()).unwrap());
            let original = super::super::holds_on(&tree, key).unwrap();
            for (k, index) in order.into_iter().enumerate() {
                let now = end + k as i64 * 50_000;
                e.activities.next = tree.next();
                held.log.parts.clear();
                e.prepare_landing(&tree, key, held, now).unwrap();
                let ready = e.assembled().0.pop().unwrap();
                e.activities.next = tree.next();
                let gone = e.gone_one(&mut tree, &mut c, all[index].soul, 5_000_000, now);
                assert_eq!(gone, k == 0);
                // #9493: the last one's body holds on, so the landing prepared for it stands.
                assert_eq!(e.landing_changed(&tree, &ready, None), k == 0);
                let n = tree
                    .node(tree.handle(board).expect("the load survives its crew"))
                    .unwrap();
                if k == 1 {
                    assert_eq!(n.parent(), Some(key));
                    assert!(e.carry_landings.contains_key(&key));
                    break;
                }
                assert_eq!(e.activities.everyone(key).unwrap().len(), 1);
                assert_eq!(e.activities.members(key).unwrap().len(), index);
                let now_holds = super::super::holds_on(&tree, key).unwrap();
                let other = all[1 - index].body;
                assert_eq!(now_holds.holds.len(), 1);
                assert_eq!(now_holds.of(other), original.of(other));
                assert_eq!(
                    (n.parent(), n.slot()),
                    (Some(key), Some(sim::activity::carry::SLOT))
                );
                held = e.carries.remove(&key).unwrap();
            }
        }
    }

    /// A return can still have two contacts. Losing one joined apart
    /// must update the real holds, even after a map check has started.
    #[test]
    fn i9352_an_apart_hand_can_go_when_another_still_holds() {
        use sim::activity::carry::grips::SUPPORTED_RETURN;
        for prepared in [false, true] {
            let (mut e, mut tree, c, act) = fixture(None, 400_000);
            let key = act.target.unwrap();
            let member = e.activities.everyone(key).unwrap()[1].clone();
            e.activities
                .set_apart([member.role.clone()].into_iter().collect());
            assert_eq!(e.activities.members(key).unwrap().len(), 1);
            let mut grips = super::super::holds_on(&tree, key).unwrap();
            grips.phase = SUPPORTED_RETURN.into();
            grips.since = 6_000_000;
            e.activities.next = tree.next();
            e.activities
                .carry_grips(
                    &mut tree,
                    key,
                    &grips,
                    (grips.since, Actor::World, Cause::World),
                )
                .unwrap();
            let mut held = e.carries.remove(&key).unwrap();
            let (_, end) = held
                .release(
                    &tree,
                    grips.since,
                    held.ground,
                    None,
                    "souls:world-restarted",
                )
                .unwrap()
                .unwrap();
            let pending = if prepared {
                assert!(!held.lower(&mut tree, end - 1, || unreachable!()).unwrap());
                e.activities.next = tree.next();
                e.prepare_landing(&tree, key, held, end).unwrap();
                e.assembled().0.pop()
            } else {
                e.carries.insert(key, held);
                None
            };
            assert_eq!(prepared, pending.is_some());
            e.carrier_leaves(
                &c,
                &mut tree,
                key,
                member.body,
                end,
                (act.id, member.soul),
                super::super::Departure::Forced(None),
            )
            .unwrap();
            if let Some(old) = pending {
                assert!(e.landing_changed(&tree, &old, None));
            }
            assert!(e.carries[&key].lowering());
            let remaining = e.supported_return(&tree, key).unwrap();
            assert_eq!(remaining.since, end);
            assert_eq!(remaining.holds.len(), 1);
            assert_eq!(remaining.of(act.body), grips.of(act.body));
            assert!(remaining.of(member.body).is_none());
        }
    }

    #[test]
    fn i9357_a_late_landing_does_not_consume_its_replacement() {
        let (mut e, mut tree, _, act) = fixture(None, 400_000);
        let key = act.target.unwrap();
        let mut held = e.carries.remove(&key).unwrap();
        let (_, end) = held
            .release(&tree, 6_000_000, held.ground, None, "souls:carry-blocked")
            .unwrap()
            .unwrap();
        assert!(!held.lower(&mut tree, end - 1, || unreachable!()).unwrap());
        e.activities.next = tree.next();
        e.prepare_landing(&tree, key, held, end).unwrap();
        let old = e.assembled().0.pop().unwrap();
        let (held, _) = e.carry_landings.remove(&key).unwrap();
        assert!(e.landing_changed(&tree, &old, None));
        e.prepare_landing(&tree, key, held, end + 50_000).unwrap();
        let current = e.assembled().0.pop().unwrap();
        assert!(e.landing_changed(&tree, &old, None));
        assert!(!e.retry(old.clone(), end + 50_000, &tree));
        assert!(e.ready_current(&old).is_err());
        for written in [false, true] {
            e.part_written(&old, written, end + 50_000, &tree);
            assert!(e.same_landing(&current));
            assert!(!e.retried.contains_key(&key));
            assert!(e.answered().is_empty());
        }
        assert!(e.ready_current(&current).is_ok());
        assert!(e.retry(current, end + 50_000, &tree));
        assert_eq!(e.assembled().0.len(), 1);
    }

    #[test]
    fn a_load_awaiting_landing_commit_only_blocks_a_nearby_crew() {
        use sim::controller::Joint;
        for (z, clear) in [(0, false), (5_000_000, true)] {
            let feet = Vec3::new(0, 0, z);
            let (mut e, mut tree, c, act) = fixture(Some(feet), 400_000);
            let key = act.target.unwrap();
            let town = town(&e, &tree, &act);
            let other = c
                .ids()
                .find(|&id| c.body(id).unwrap().pose.position == feet)
                .unwrap();
            // Lower on the live tree, then prepare the last transfer on its copy.
            let mut held = e.carries.remove(&key).unwrap();
            let ground = held.ground;
            let (_, end) = held
                .release(&tree, 6_000_000, ground, None, "souls:carry-blocked")
                .unwrap()
                .unwrap();
            assert!(!held.lower(&mut tree, end - 1, || unreachable!()).unwrap());
            e.activities.next = tree.next();
            e.prepare_landing(&tree, key, held, end).unwrap();
            assert!(e.carry_landings.contains_key(&key));
            let mut joint = e.joint(&tree, &town.versions);
            assert!(joint.crews(end).is_empty());
            assert_eq!(
                super::super::carry_room::avoids(
                    &joint.loads,
                    mint_id(200),
                    &tree,
                    &c,
                    &|id| Some([*c.body(id)?; 2]),
                    std::iter::once(other)
                ),
                clear
            );
        }
    }

    #[test]
    fn a_recovered_load_held_over_an_obstruction_only_blocks_a_nearby_crew() {
        use sim::controller::Joint;
        for (z, clear) in [(0, false), (5_000_000, true)] {
            let feet = Vec3::new(0, 0, z);
            let (mut e, tree, c, act) = fixture(Some(feet), 400_000);
            let key = act.target.unwrap();
            let town = town(&e, &tree, &act);
            let other = c
                .ids()
                .find(|&id| c.body(id).unwrap().pose.position == feet)
                .unwrap();
            // A restart keeps the loaded slot and a recovered pose, but no movement history.
            let held = e.carries.get_mut(&key).unwrap();
            let (_, p, q) = *held.track.last().unwrap();
            held.track.clear();
            assert!(held.hoist.is_none() && held.staged.is_none());
            e.kept
                .insert(key, ("souls:world-restarted", Some(((p, q), Some(0)))));
            let mut joint = e.joint(&tree, &town.versions);
            assert!(joint.crews(6_000_000).is_empty());
            assert_eq!(
                super::super::carry_room::avoids(
                    &joint.loads,
                    mint_id(200),
                    &tree,
                    &c,
                    &|id| Some([*c.body(id)?; 2]),
                    std::iter::once(other)
                ),
                clear
            );
        }
    }

    #[test]
    fn turn_refuses_body_and_material_passes_before_installing_tracks() {
        // Both are outside the old 315 mm arc guard. Only the load reaches the second one.
        for r in [1_360_000, 500_000] {
            let (mut e, mut tree, mut c, act) = fixture(Some(Vec3::new(r, 0, r)), 400_000);
            e.controller_tick = Some(125_000);
            let town = town(&e, &tree, &act);
            let before = tree.to_state();
            let bodies: Vec<_> = c.bodies().copied().collect();
            let error = e
                .turn_act(&mut tree, &mut c, &town, &act, 5_000_000)
                .expect_err("the turn is blocked before anyone starts");
            assert_eq!(error.name, "carry-turn-way-occupied");
            assert_eq!(tree.to_state(), before);
            assert_eq!(c.bodies().copied().collect::<Vec<_>>(), bodies);
            assert!(c.ids().all(|b| !c.carried(b)));
            assert!(e.out.is_empty());
        }
    }

    #[test]
    fn turn_clear_with_explicit_controller_duration_installs_tracks() {
        let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
        e.controller_tick = Some(125_000);
        let town = town(&e, &tree, &act);
        e.turn_act(&mut tree, &mut c, &town, &act, 5_000_000)
            .expect("clear turn with actual duration");
        assert!(c.carried(act.body));
    }

    /// #7773, the read of cut 2h: a crew restored without its claims, its bodies in the world, is not refused a turn
    /// for want of them: the turn reads a body's family from the body itself. Only a body the controller does not have
    /// has none, and that one is refused before (`body is missing`).
    #[test]
    fn i7773_a_crew_that_holds_no_claims_turns_its_load() {
        let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
        e.controller_tick = Some(125_000);
        let town = town(&e, &tree, &act);
        let crew: Vec<Id> = e
            .activities
            .members(act.target.unwrap())
            .unwrap()
            .iter()
            .map(|m| m.body)
            .collect();
        for &b in &crew {
            let held: Vec<_> = c.claims(b).unwrap().running().keys().copied().collect();
            println!("i7773: {} held {} claim(s)", show(b), held.len());
            for d in held {
                c.release(b, d).unwrap();
            }
            assert!(c.claims(b).unwrap().running().is_empty());
        }
        e.turn_act(&mut tree, &mut c, &town, &act, 5_000_000)
            .expect("a crew with no claims turns");
        assert!(crew.iter().all(|b| c.carried(*b)));
        let gone = mint_id(9_999);
        assert!(c.body(gone).is_none() && c.claims(gone).is_none());
        let track = track(vec![Vec3::new(1, 0, 1)], crew[0], 1_000);
        let r = check_track_support(&c, gone, &track, &town, 125_000, 0).unwrap_err();
        assert!(r.detail.contains("body is missing"), "{r:?}");
    }

    fn rectangle(x0: i32, z0: i32, x1: i32, z1: i32) -> Piece {
        let vertices = vec![[x0, 0, z0], [x1, 0, z0], [x1, 0, z1], [x0, 0, z1]];
        Piece {
            outline: vec![vertices.clone()],
            vertices,
            triangles: vec![[0, 2, 1], [0, 3, 2]],
            ground: sim::gaits::Ground::Dry,
        }
    }

    pub(in crate::engine) fn town(e: &Engine, tree: &Tree, act: &Act) -> Town {
        let ground = e.carries[&act.target.unwrap()].ground;
        let mut town = Town::new(
            tree.frozen(),
            ground,
            sim::links::Doors::new(e.header.clone(), e.rules.clone(), tree.next()),
        )
        .unwrap();
        town.surfaces.insert(
            ground,
            Surface::new(ground, vec![rectangle(-20_000, -20_000, 20_000, 20_000)]),
        );
        town
    }

    fn ridge(ground: Id, later: bool) -> Surface {
        // The preserved 009e witness: 10mm crest inside the first ~39mm Turn chord.
        let strips = if later {
            // Start strictly in the flat strip: the first carrier must complete its
            // positive-z preview before the second crosses the negative-z crest.
            vec![(-20_000, 0), (-39, 0), (-20, 10), (-1, 0), (20_000, 0)]
        } else {
            vec![(-20_000, 0), (0, 0), (20, 10), (39, 0), (20_000, 0)]
        };
        let vertices: Vec<_> = strips
            .iter()
            .flat_map(|&(z, y)| [[-20_000, y, z], [20_000, y, z]])
            .collect();
        let triangles = (0..strips.len() - 1)
            .flat_map(|i| {
                let a = (i * 2) as u32;
                [[a, a + 2, a + 1], [a + 1, a + 2, a + 3]]
            })
            .collect();
        Surface::new(
            ground,
            vec![Piece {
                outline: vec![vec![vertices[0], vertices[1], vertices[9], vertices[8]]],
                vertices,
                triangles,
                ground: sim::gaits::Ground::Dry,
            }],
        )
    }

    fn assert_atomic_support_refusal(later: bool) {
        let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
        e.controller_tick = Some(50_000);
        let mut town = town(&e, &tree, &act);
        let ground = e.carries[&act.target.unwrap()].ground;
        town.surfaces.insert(ground, ridge(ground, later));
        let floor = &town.surfaces[&ground];
        let body = if later {
            e.activities.members(act.target.unwrap()).unwrap()[1].body
        } else {
            act.body
        };
        let moved = *c.body(body).unwrap();
        let z = if later { -20_000 } else { 20_000 };
        assert_eq!(
            floor
                .place(
                    body,
                    moved.pose.frame,
                    Vec3::new(moved.pose.position.x, 0, z),
                    Quat::IDENTITY
                )
                .unwrap()
                .pose
                .position
                .y,
            10_000,
            "actual Town has the preserved crest"
        );
        let end = turned(moved.pose.position, Vec3::ZERO, -RATE).unwrap();
        let footing = floor
            .place(body, moved.pose.frame, moved.pose.position, Quat::IDENTITY)
            .unwrap();
        let probe = Controller::probe(
            floor,
            &footing,
            replica::pose::ControllerInput {
                velocity: end.minus(moved.pose.position).unwrap(),
                mode: replica::pose::Mode::Surface,
            },
            1_000_000,
            5_000_000,
        )
        .unwrap();
        assert_eq!(
            probe.pose.position, end,
            "endpoint probe misses the interior ridge"
        );
        e.led.insert(
            act.target.unwrap(),
            super::super::Led {
                front: act.body,
                walk: act.id,
                turn: None,
                from: 0,
                goal: None,
                out: 0,
                out_from: 0,
            },
        );
        let before = tree.to_state();
        let bases: Vec<_> = c.ids().map(|b| c.build_basis(b).unwrap()).collect();
        let stream = e.activities.stream.clone();
        let out = e.out.clone();
        let led = e.led.clone();
        let carry_track = e.carries[&act.target.unwrap()].track.clone();
        let error = e
            .turn_act(&mut tree, &mut c, &town, &act, 5_000_000)
            .expect_err("actual carrier track crosses the ridge");
        assert_eq!(error.name, "carry-turn-blocked");
        assert!(
            error.detail.starts_with(&format!("{}:", show(body))),
            "{error:?}"
        );
        assert_eq!(tree.to_state(), before);
        assert_eq!(
            c.ids()
                .map(|b| c.build_basis(b).unwrap())
                .collect::<Vec<_>>(),
            bases
        );
        assert_eq!(e.activities.stream, stream);
        assert_eq!(e.out, out);
        assert_eq!(e.led, led);
        assert_eq!(e.carries[&act.target.unwrap()].track, carry_track);
    }

    #[test]
    fn support_ridge_between_supported_chord_endpoints_refuses_before_tracks() {
        assert_atomic_support_refusal(false);
    }

    #[test]
    fn support_later_carrier_ridge_keeps_all_live_state() {
        assert_atomic_support_refusal(true);
    }

    fn controller_on(c: &Controller, body: Id, floor: &Surface, at: Vec3) -> Controller {
        let mut preview = Controller::new();
        let old = c.body(body).unwrap();
        preview
            .add_built(
                c.claims(body).unwrap().family().clone(),
                floor
                    .place_built(
                        body,
                        old.pose.frame,
                        at,
                        old.pose.orientation,
                        c.build(body).unwrap(),
                    )
                    .unwrap(),
                c.build(body).unwrap(),
            )
            .unwrap();
        preview
    }

    fn track(line: Vec<Vec3>, ground: Id, speed: i64) -> Track {
        Track {
            link: None,
            line,
            speed,
            to: ground,
            arrive: None,
            hold: false,
        }
    }

    #[test]
    fn support_rounded_partial_controller_endpoint_is_certified() {
        let (e, tree, c, act) = fixture(None, 400_000);
        let mut town = town(&e, &tree, &act);
        let ground = c.body(act.body).unwrap().pose.frame.node;
        let vertices = vec![[0, 0, 0], [10_000, 0, 20_000], [10_000, 0, -10_000]];
        let floor = Surface::new(
            ground,
            vec![Piece {
                outline: vec![vertices.clone()],
                vertices,
                triangles: vec![[0, 1, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let c = controller_on(&c, act.body, &floor, Vec3::ZERO);
        let end = Vec3::new(1001, 0, 2002);
        floor
            .check_level_chord(c.body(act.body).unwrap(), end)
            .expect("the authored segment follows the supported z=2x boundary");
        town.surfaces.insert(ground, floor);
        let track = track(vec![end], ground, 8008);
        let mut actual = controller_on(&c, act.body, &town.surfaces[&ground], Vec3::ZERO);
        actual.carry_on(act.body, track.clone()).unwrap();
        assert!(actual.step(&town.surfaces, 125_000, 0).refused.is_empty());
        assert!(actual.carried(act.body), "a partial step");
        assert_eq!(
            actual.body(act.body).unwrap().pose.position,
            Vec3::new(447, 0, 895)
        );
        assert_eq!(
            check_track_support(&c, act.body, &track, &town, 125_000, 0)
                .expect_err("rounded endpoint lies 1um outside supported boundary")
                .name,
            "carry-turn-blocked"
        );
    }

    #[test]
    fn support_actual_tick_crossing_multiple_corners_checks_its_chord() {
        let (e, tree, c, act) = fixture(None, 400_000);
        let mut town = town(&e, &tree, &act);
        let ground = c.body(act.body).unwrap().pose.frame.node;
        // One connected, shared-edge mesh: each authored leg stays in its 2mm corridor.
        let vertices = vec![
            [-1, 0, -1],
            [19, 0, -1],
            [21, 0, -1],
            [21, 0, 1],
            [21, 0, 19],
            [41, 0, 19],
            [41, 0, 21],
            [21, 0, 21],
            [19, 0, 21],
            [19, 0, 19],
            [19, 0, 1],
            [-1, 0, 1],
        ];
        let floor = Surface::new(
            ground,
            vec![Piece {
                outline: vec![vertices.clone()],
                vertices,
                triangles: vec![
                    [0, 10, 1],
                    [0, 11, 10],
                    [1, 3, 2],
                    [1, 10, 3],
                    [10, 4, 3],
                    [10, 9, 4],
                    [9, 7, 4],
                    [9, 8, 7],
                    [4, 6, 5],
                    [4, 7, 6],
                ],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let c = controller_on(&c, act.body, &floor, Vec3::ZERO);
        let line = vec![
            Vec3::new(20_000, 0, 0),
            Vec3::new(20_000, 0, 20_000),
            Vec3::new(40_000, 0, 20_000),
        ];
        let mut from = Vec3::ZERO;
        for end in &line {
            let footing = floor
                .place(
                    act.body,
                    c.body(act.body).unwrap().pose.frame,
                    from,
                    Quat::IDENTITY,
                )
                .unwrap();
            floor
                .check_level_chord(&footing, *end)
                .expect("each authored segment is continuously supported");
            from = *end;
        }
        town.surfaces.insert(ground, floor);
        let track = track(line, ground, 480_000);
        let mut actual = controller_on(&c, act.body, &town.surfaces[&ground], Vec3::ZERO);
        actual.carry_on(act.body, track.clone()).unwrap();
        assert!(actual.step(&town.surfaces, 125_000, 0).refused.is_empty());
        assert!(
            !actual.carried(act.body),
            "real tick crossed both corners and landed"
        );
        assert_eq!(
            actual.body(act.body).unwrap().pose.position,
            Vec3::new(40_000, 0, 20_000)
        );
        assert_eq!(
            check_track_support(&c, act.body, &track, &town, 125_000, 0)
                .expect_err("actual integer chord cuts across unsupported space")
                .name,
            "carry-turn-blocked"
        );
    }

    #[test]
    fn support_clear_turn_executes_to_exact_supported_final_placement() {
        clear_turn(0);
    }

    #[test]
    fn support_clear_turn_keeps_the_floating_carrier_at_its_height_throughout() {
        clear_turn(1450);
    }

    fn clear_turn(hover_mm: i64) {
        let (mut e, mut tree, mut c, act) = fixture_with_hover(None, 400_000, hover_mm);
        assert_eq!(c.body(act.body).unwrap().pose.position.y, hover_mm * 1000);
        e.controller_tick = Some(125_000);
        let town = town(&e, &tree, &act);
        let initial: Vec<_> = e
            .activities
            .members(act.target.unwrap())
            .unwrap()
            .iter()
            .map(|m| *c.body(m.body).unwrap())
            .collect();
        e.turn_act(&mut tree, &mut c, &town, &act, 5_000_000)
            .unwrap();
        let mut now = 5_000_000;
        while initial.iter().any(|b| c.carried(b.id)) {
            assert!(c.step(&town.surfaces, 125_000, now).refused.is_empty());
            for before in &initial {
                let after = c.body(before.id).unwrap();
                assert_eq!(after.pose.position.y, before.pose.position.y);
                assert_eq!(after.pose.support, before.pose.support);
            }
            now += 125_000;
            assert!(now < 15_000_000, "finite quarter turn");
        }
        for before in initial {
            let after = c.body(before.id).unwrap();
            assert_eq!(
                after.pose.position,
                turned(before.pose.position, Vec3::ZERO, -90_000).unwrap()
            );
            assert_eq!(after.pose.frame, before.pose.frame);
            assert_eq!(after.pose.support, before.pose.support);
        }
    }
    #[test]
    fn support_zero_progress_refuses_finitely() {
        let (e, tree, c, act) = fixture(None, 400_000);
        let town = town(&e, &tree, &act);
        let moved = c.body(act.body).unwrap();
        let end = Vec3::new(moved.pose.position.x + 1_000, 0, moved.pose.position.z);
        let track = track(vec![end], moved.pose.frame.node, 1);
        assert_eq!(
            check_track_support(&c, act.body, &track, &town, 125_000, 0)
                .expect_err("rounded reach is zero and cannot complete this track")
                .name,
            "carry-turn-blocked"
        );
    }

    #[test]
    fn support_missing_admitted_size_bank_refuses() {
        let (e, tree, original, act) = fixture(None, 400_000);
        let town = town(&e, &tree, &act);
        let moved = *original.body(act.body).unwrap();
        let mut c = Controller::new();
        c.add_built(
            original.claims(act.body).unwrap().family().clone(),
            moved,
            replica::kinds::sizes::Build {
                size: replica::kinds::sizes::Size::Large,
                ..original.build(act.body).unwrap()
            },
        )
        .unwrap();
        let end = Vec3::new(moved.pose.position.x + 1_000, 0, moved.pose.position.z);
        let track = track(vec![end], moved.pose.frame.node, 1_000);
        assert_eq!(
            check_track_support(&c, act.body, &track, &town, 125_000, 0)
                .expect_err("a standard-class surface cannot certify the admitted large body")
                .name,
            "carry-turn-blocked"
        );
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;

    /// #6502: `near_chord` measures a stranger against a segment of a carrier's way round, exactly: strictly within the
    /// room is near, at the room or beyond is not; past an end it measures to that end.
    #[test]
    fn a_body_near_a_carriers_way_round_is_near_and_one_at_the_room_is_not() {
        let (a, b) = (Vec3::new(0, 0, 0), Vec3::new(1_000_000, 0, 0));
        let r = LANDING_ROOM;
        assert!(near_chord(a, b, Vec3::new(500_000, 0, r - 1), r));
        assert!(!near_chord(a, b, Vec3::new(500_000, 0, r), r));
        assert!(near_chord(a, b, Vec3::new(-r + 1, 0, 0), r));
        assert!(!near_chord(a, b, Vec3::new(-r, 0, 0), r));
        assert!(near_chord(a, b, Vec3::new(1_000_000 + r - 1, 0, 0), r));
        assert!(!near_chord(a, b, Vec3::new(1_000_000, 0, r + 1), r));
        // A step of nothing measures to its point.
        assert!(near_chord(a, a, Vec3::new(0, 0, r - 1), r));
        assert!(!near_chord(a, a, Vec3::new(0, 0, r), r));
        // Far, but not too far to square, is not near; too far to square counts as near.
        assert!(!near_chord(a, b, Vec3::new(i64::MAX, 0, i64::MAX), r));
        let min = Vec3::new(i64::MIN, 0, i64::MIN);
        assert!(near_chord(min, min, Vec3::new(i64::MAX, 0, i64::MAX), r));
    }
}
