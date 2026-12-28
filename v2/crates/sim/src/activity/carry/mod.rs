//! Carrying together (Engine v2 B9, #2741): two Souls carry one long thing, in the simplest form that passes a door.
//! It is E23's moving group (`v2/docs/moving-group.md`, `replica::group`), used and not defined again: the carry is a
//! joint activity (B5), its node is the group's node, the board rides it and the two carriers are linked to it.
//!
//! - **The group** ([`group`]): the activity's node whose frame moves; the board its rider, at the frame's origin in
//!   its slot [`SLOT`], so it is in nobody's hand slot; the carriers its walkers, linked by B5's join, at the
//!   fixture's places (+1.35 m in front, which leads, and −1.35 m behind). Its outline is the fixture's rigid
//!   3.3 m by 0.56 m and its leave rule is stop and set down.
//! - **The leader walks an ordinary route; the follower keeps to its trail.** Each carrier walks its own route (N7's
//!   walk), the follower from [`SPAN`] behind to [`SPAN`] short of the leader's goal, so on a route that is straight
//!   through the door the two keep to one line. The activity owns the frame's motion (T4, `Owner::Mover`): each tick
//!   [`Carry::step`] writes one motion sample of its node, centred between the carriers and turned to face from the
//!   follower to the leader. That sample is the board's track in the log.
//! - **The sweep before the lift** ([`sweep`]): the board is moved along the whole planned route (on the open
//!   ground's plan, from the follower's start), the follower [`SPAN`] behind the leader on the trail, and at every
//!   [`SWEEP_STEP`] the board's outline is checked against fixed geometry ([`Fixed`]). A clip refuses the carry
//!   before the lift as `carry-board-clips`, naming where; nothing is written.
//! - **Fixed geometry** ([`Fixed`]): the boxes above open ground and on the lowest floor of each building,
//!   on the open ground's plan. Walkers and loads each check the height span they occupy.
//! - **Lift and set down are short tracks** (#5067, [`Hoist`]): one change of parent each (T1's leave and arrive under
//!   one transfer id) where the load already is, and a track of the node, one motion sample a tick, with the load in
//!   its slot all the while. A lift ([`Carry::lift`]) puts the load in the slot with the node's first sample where the
//!   held load lies exactly as it lay ([`Load::lying`]); the node then goes up into its carriers' hands, its position
//!   in a straight line and its turn blended ([`between`]), toward where they have the frame at each tick. A set-down
//!   ([`Carry::set_down`], [`Carry::lower`]) takes the node straight down from its last sample until the held load is
//!   where it rests, then puts it at rest on the node it is in (the floor both carriers stand on, or the open ground),
//!   in that node's frame. Each takes [`hoist_time`] of its rise: 0.6 s to 1.2 s in whole ticks. worldd's engine says
//!   each track's start and end (`souls:carry-track`, `Activities::carry_track`).
//!
//! - **A load from its own entry (0.135 C2).** A load whose kind has an entry is carried as the entry states it
//!   ([`Load::of`]): its longest side is carried lengthways, its width on the plan is the larger of its other two
//!   sides, its two outermost grips along its length are where its carriers hold it, each carrier standing [`REACH`]
//!   beyond its grip, and its `carry_crew` (else its `hold_crew`, 0.135 C6) is how many must carry it. Before the
//!   lift ([`Load::check`]) a crew smaller than that is refused `carry-crew-too-small`, a carrier more than
//!   [`GRIP_REACH`] from its grip
//!   `carry-grip-out-of-reach`, and, when the lift names where the front goes, a load whose outline would meet fixed
//!   geometry on the straight way there ([`sweep_load`]) and on every way that turns it (0.135 R2, below)
//!   `carry-load-blocked`; nothing is written. A load whose kind
//!   has no entry is B9's 2 m board, as before.
//!
//! - **Held lengthwise (0.135 C4).** The carry's +x runs from the back carrier to the front, so a load is held in the
//!   carry's slot turned so its longest side runs along it ([`Load::turn`]: a quarter turn about y for a beam whose
//!   length is its z; an upright, whose length is its y, laid flat), its middle at the slot's origin ([`Load::held`]);
//!   set down, it lies the same way, its middle between the carriers and its lowest side on the floor
//!   ([`Load::resting`]). B9's board, whose length is its x, is held as before.
//! - **A carry that breaks off sets its load down where it is (0.135 C3).** A partner's leave, carriers drifted more
//!   than [`STRETCH`] from their span at the lift (one stopped, or its connection is gone, while the other walked
//!   on), and a restart (a carry is not stored, so the load found riding is set down at the first tick) each set
//!   the load down at its last sample, at rest on the ground, on a set-down's track ([`Carry::release`]: a lift's
//!   broken off goes back along its track to where the load lay); the world says why
//!   (`souls:carry-set-down`, worldd's engine).
//!
//! - **Carriers at every grip (0.135 C5).** The front and the back are the carry's ends as above; each member after
//!   them is a side carrier, beside one of the load's grips between its ends ([`Load::inner`]; its places, from the back
//!   toward the front, alternating sides: [`Load::side_places`]), the sides paired with those grips in order along
//!   the load ([`pair_sides`], E202, #7604). More members than grips is refused
//!   `carry-crew-too-large`, and each side is checked at its grip by name ([`Load::check_sides`]). The frame's pose is
//!   still the front's and the back's: each side walks its own way, and one that drifts more than [`STRETCH`] from
//!   its place at the lift ([`Carry::sides`]) breaks the carry off. A side's leave with the load's crew left goes on,
//!   its place empty (worldd's engine, `souls:carrier-left`); below the crew it is set down.
//!
//! - **Every step checked (0.135 C7).** The lift's sweep covers only a named destination's straight way; while the
//!   load is carried, each [`Carry::step`] first checks the way from its last sample ([`way`]): the load's outline
//!   between its carriers at every [`SWEEP_STEP`] of either end, as it is held ([`Load::as_held`]: its bounds turned
//!   by [`Load::turn`], at carrying height), against its ground's fixed geometry, each box with its height above its
//!   floor ([`Fixed::heights`]: a load passes over a beam seated low in a bay, not one at its own height). A step into it
//!   is refused `carry-load-blocked` and nothing is written; worldd's engine then sets the load down at its last
//!   sample (`souls:carry-blocked`), so it is never moved through a wall nor moved anywhere else, and its carriers are
//!   free; stopped over a low box it was carried over, it is set down on top of it ([`rest_top`]). Every box above a
//!   step is read, however high (a lintel, a beam seated high); B9's checks still read only those a walking body meets
//!   ([`Fixed::hit`], [`Fixed::within`]). What the load met where the carry began (a part taken from beside the parts
//!   of its bay) does not count until it is clear of it ([`Carry::began_in`], [`step_way`]), so it can be carried out
//!   from there and not back through it; the load itself, as it is carried (its own outline on the plan where its node
//!   is written, a take's track included, and the heights it spans as carried), may leave such a box or slide along
//!   it, never go deeper into it than it began ([`no_deeper`], #5733): not at all for a taken part, held where it rested
//!   ([`DRIFT_SLACK`], #6152), and by its carriers' drift for one held at their middle ([`CENTRED_SLACK`]).
//!
//! - **A way that turns (0.135 R2, #2814).** When the straight way to a lift's destination clips, [`turn`] searches
//!   the load's poses for a way that turns it (through a door narrower than its length, say), each move checked by
//!   [`way`]; no way is refused `carry-load-blocked` before the lift, a search past its small budget
//!   `carry-unproven`. The sweep and the search run off the world's clock: worldd's engine asks a lift's way
//!   ([`Load::way_to`]) of a thread of its own, and answers the lift when the way comes back. The way is kept
//!   on the carry ([`Carry::way`]) and said to its audience at the lift (`souls:carry-way`, worldd's engine): its
//!   carriers walk it pose by pose, each tick checked as above.
//!
//! - **On a building's floor (#8784).** A crew's node is always a child of the open ground, whose frame holds every
//!   building, and never changes parent. The carry works in the frame of the floor its carriers stand on at the lift
//!   ([`Carry::ground`]): its track, its fixed geometry ([`Fixed::of`], from that floor's own surface) and its set-down
//!   are said there, and only the node's own samples are written in the open ground's frame ([`node_frame`],
//!   [`onto`]). A member's step onto another node (a doorway, a stair's top step) is not taken: worldd's engine holds
//!   the crew and stops its walk, told why.
//!
//! Not here, proposed as tasks: carriers that swing about their grips (a corner between 1.2 m corridors); stairs;
//! turning with three carriers or more; a sweep that counts the sides' bodies; a blocked
//! set-down; walking on after a restart; the gathering walk to the ends (the carriers start at their places); a crew
//! carried from one floor onto another (through a doorway, up a stair).

pub mod clear;
pub mod grips;
pub mod raise;
mod released;
pub mod room;
#[cfg(test)]
mod tall_tests;
#[cfg(test)]
mod tests;
pub mod trail;
pub mod turn;
mod whole;

pub use whole::Reading;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::effects::{Body as EffectBody, Change, ChangeRec, Header, Refusal, Rest, TransferRec};
use replica::group::{Belonging, Group, Leave, Member, Outline};
use replica::ids::Id;
use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{Handle, Tree};
use replica::world_model::{Audience, plain};

use crate::ground::grid::{BoxGrid, CELL};
use crate::ground::scene::{FLOOR, GROUND, Scene, Xform, Xz, carried, xform_to};
use crate::ground::{BODY_HIGH, BODY_LOW};
use crate::slots::hands::{Entry, Log};

type R<T> = Result<T, Refusal>;

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// Half the board's length, µm: a 2 m board.
pub const HALF_LENGTH: i64 = 1_000_000;
/// Half the board's width, µm.
pub const HALF_WIDTH: i64 = 150_000;
/// From a carrier's centre to its end of the board, µm: the fixture's places at ±1.35 m.
pub const REACH: i64 = 350_000;
/// Between the two carriers' centres, µm.
pub const SPAN: i64 = 2 * (HALF_LENGTH + REACH);
/// The board's height above its carriers' feet while carried, µm (#5067: 1.05 m, where a standing body holds a load
/// up to 0.3 m in front of it without bending its knees, so a carrier a few centimetres off its place still stands
/// upright; at 0.9 m no hold let it).
pub const HEIGHT: i64 = 1_050_000;
/// The nearest a carrier's place is to its end grip along a low load, µm, and how far beyond the load's end it is
/// then at least ([`Load::reach`]).
pub const REACH_NEAR: i64 = 250_000;
/// How high above its carriers' feet a load that stands as it is held is lifted, µm (#5067): its foot. A standing frame
/// is lifted clear of the ground and walked, never raised to [`HEIGHT`] (its foot a metre up, its top over three).
pub const STAND_LIFT: i64 = 150_000;
/// The least a carried load's lowest side is above its carriers' feet, µm (E210, #5462, E103 D4).
pub const LOW_CLEAR: i64 = 50_000;
/// The highest a load carried by its grips may reach above its carriers' feet, µm (E210, E103 D4): a doorway's clear
/// height. A load whose top would be higher is carried with its node at [`HEIGHT`], as before.
pub const TOP_CLEAR: i64 = 2_100_000;
/// How far beyond a low load's end its end carrier stands at least, µm (E202, #5424, the coordinator's refinement of
/// E103 D2): a body's radius and the clearance kept beyond it ([`crate::ground::HUMAN_RADIUS`],
/// [`crate::ground::MARGIN`]), 0.34 m, so its whole footprint is clear of the part's outline ([`Load::reach`]).
pub const END_CLEAR: i64 = (crate::ground::HUMAN_RADIUS + crate::ground::MARGIN) * 1000;
/// The sweep's step along the route, µm.
pub const SWEEP_STEP: i64 = 50_000;
/// The activity kind's slot the board rides in.
pub const SLOT: u64 = 1;
/// A crew's goal (#5373, T3 of #5269), a field of its activity node: `[bay id, slot number]`, the slot its load is
/// carried to, set by its opener (`carry:goal`, worldd's engine) and set to `[]` when a part is seated there or the
/// load is set down. Only on the node, so it goes with its crew. Not 7: a crew's node is a child of its ground, where 7
/// is a door's link (`crate::ground::scene::F_OPEN_DOOR_LINK`), read on every child; 148 is the next free after
/// `structure::F_WAITS` (147, #5374).
pub const F_GOAL: u64 = 148;
/// A crew's load (#5412, T3b of #5269), a field of its activity node beside [`F_GOAL`]: `[load id]`, the load its goal
/// names (`carry:goal` parameter 3) while the crew holds none and was opened on none, written in the same commit as
/// the goal; `[]` once the goal is cleared, or once the crew holds anything. A crew's `ready` and its goal's slot are
/// judged against its load: the part it holds, else the load it was opened on, else this field. Only on the node, so
/// it survives a restart with its goal. 149: 8 is a window's width (`crate::setdown::F_WIDTH`), 148 the goal.
pub const F_LOAD: u64 = 149;
/// Whether a crew has held anything since its goal was named (#8910), a field of its activity node beside [`F_GOAL`]:
/// `[1]` once it has, written with its first hold; `[]` when its goal is named while it holds nothing. Its goal ends
/// once a load it held is set down, so after a restart this says whether a crew with a goal and empty hands set its
/// load down already: the world alone cannot tell, as a goal may name no load. Only on the node, so it survives a
/// restart with its goal. 163: the next free after `F_MEMBER_WAIT` (162).
pub const F_HELD: u64 = 163;
/// A crew's load set down by the world, not by its crew (#5665), a field of its activity node: `[load id, why]`, the
/// load and the set-down's reason (`souls:world-restarted`), written with the set-down a restart begins; `[]` once the
/// crew holds anything again. A walk that still names the crew is refused with it, never walked as its Soul's own. Only
/// on the node, so it survives another restart and goes with its crew. 151: 150 is `structure::F_BRACED`.
pub const F_SET_DOWN: u64 = 151;
/// The floor a crew's carry works on (#8784), a field of its activity node: `[floor id]` while that floor is another
/// node than the one the crew's node is in (a building's floor, the node on the open ground), `[]` once a carry of it
/// works on the node's own ground again. Written by the carry itself with whatever it writes first ([`Carry::write`]),
/// however it began (a lift, a take, a raise, a part come back), so it is never left from an earlier carry. A restart,
/// which keeps no carry, sets a load still held down on that floor. Only on the node, so it survives a restart. 164:
/// the next free after [`F_HELD`] (163).
pub const F_FLOOR: u64 = 164;
/// A crew's load a start leaves held (#9464), a field of its activity node: `[load id, why, build, tried, at]` while it
/// is: an earlier start of the same `build` ended itself while it worked out where to set that load down (its tick
/// passed the watchdog's limit), told by the note of unix ms `at`; `tried` is 1 once one ended so again when the crew
/// asked or left, 2 once the work was seen to be quick beside the clock, 3 once one ended so even then. `[at]` once the load is out of the crew's slot, so the same note is never taken twice. Only on the
/// node, so a restart reads it with no note, and it goes with its crew. 166: the next free after worldd's 165.
pub const F_LEFT_HELD: u64 = 166;
/// Where and when a load was let go in the air with nobody left at it (#9493), a field of the load's own node:
/// `[pose, world time in µs]`, the pose as [`Pose::to_value`] writes it, set as the last carrier goes and no place near
/// takes the load; `[]` once it is anywhere else: taken up, moved by a creator, or down. Only while the load is at that
/// very pose is it one that hangs: where a thing is says nothing of why, and a creator may want one in the air. 167:
/// the next free after [`F_LEFT_HELD`] (166).
pub const F_LEFT_IN_AIR: u64 = 167;
/// A part's origin (#5453, task 1 of the take-down), a field of the part's own node: `[pose]`, where it lay or stood
/// before a crew first took it up from rest (its support and the slot of it it was in, if any, its position and turn
/// there), as [`Pose::to_value`] writes a pose; `[]` once it is laid back there. Written in the same part as the take
/// or lift that takes it up from rest, when it has none ([`origin_taken`]), so a part set down on the way and taken
/// again keeps its first; set to `[]` in the same part as the put or set-down that lays it back at it
/// ([`origin_laid`]), so a part laid home is plain stock again. A part taken out of an assembly's place records
/// nothing. Only on the part's node, so it goes with the part. 161: 160 is `structure::F_KEEPS`.
pub const F_ORIGIN: u64 = 161;
/// How near a part laid on its origin's support is on the plan to its origin's point, µm, to be laid back at it
/// ([`origin_laid`]): a put at that point lays it there; a crew's set-down rests it between its carriers.
pub const ORIGIN_NEAR: i64 = 100_000;

/// `part`'s origin ([`F_ORIGIN`]) as `tree` holds it; None when it has none.
pub fn origin(tree: &Tree, part: Id) -> Option<Pose> {
    let n = tree.node(tree.handle(part)?)?;
    match n.fields().get(&F_ORIGIN)? {
        replica::encode::Value::Array(v) if v.len() == 1 => Pose::from_value(&v[0]).ok(),
        _ => None,
    }
}

/// The change that records where `part` lies or stands in `tree` now as its origin ([`F_ORIGIN`]), for the take or
/// lift that takes it up from rest; None when it has an origin already or is nowhere. The caller asks it only for a
/// part that is not in an assembly's place.
pub fn origin_taken(tree: &Tree, part: Id) -> Option<Change> {
    if origin(tree, part).is_some() {
        return None;
    }
    let n = tree.node(tree.handle(part)?)?;
    let at = n.place()?;
    let pose = Pose {
        frame: Frame {
            node: n.parent()?,
            slot: n.slot(),
        },
        position: at.position,
        orientation: at.orientation,
        support: at.support,
    };
    Some(Change::Set {
        node: part,
        field: F_ORIGIN,
        to: replica::encode::Value::Array(vec![pose.to_value()]),
        by: None,
    })
}

/// The change that clears `part`'s origin ([`F_ORIGIN`] to `[]`) when it is laid in frame `to` at `position` turned
/// `orientation` there, at its origin: the same node and slot, the same way up (its up within about 10° of its
/// origin's: a standing part laid down where it stood is not back; its yaw is not read), and in no slot within
/// [`ORIGIN_NEAR`] of its point on the plan. None when it has no origin or is laid elsewhere.
pub fn origin_laid(
    tree: &Tree,
    part: Id,
    to: Frame,
    position: Vec3,
    orientation: Quat,
) -> Option<Change> {
    let o = origin(tree, part)?;
    if o.frame != to {
        return None;
    }
    let up = |q: Quat| q.rotate(Vec3::new(0, 1 << 20, 0)).ok();
    let (a, b) = (up(o.orientation)?, up(orientation)?);
    let dot = i128::from(a.x) * i128::from(b.x)
        + i128::from(a.y) * i128::from(b.y)
        + i128::from(a.z) * i128::from(b.z);
    // cos 10° is 0.985 of the product of the two lengths, each 2^20.
    if dot * 1000 < 985 * (1i128 << 40) {
        return None;
    }
    let (dx, dz) = (
        i128::from(position.x - o.position.x),
        i128::from(position.z - o.position.z),
    );
    if to.slot.is_none() && dx * dx + dz * dz > i128::from(ORIGIN_NEAR).pow(2) {
        return None;
    }
    Some(Change::Set {
        node: part,
        field: F_ORIGIN,
        to: replica::encode::Value::Array(Vec::new()),
        by: None,
    })
}
/// How far off its load's side a side carrier's place is, µm (0.135 C5; #5067): 0.11 m more than the room a body's
/// ground keeps from a part at its height (`crate::ground`: its radius, 0.28 m, and 0.06 m), so a side carrier who
/// walks a few centimetres off its place still stands on ground when the part is seated beside it (at [`REACH`],
/// 0.35 m, a rack beam seated at hip height left a side carrier 10 mm of ground), and 0.25 m inside [`GRIP_REACH`].
pub const SIDE_REACH: i64 = 450_000;
/// The farthest a carrier may stand from where it holds its load on the plan, µm: a touch's reach (0.134). The one reach
/// for a carrier's hands (#6502): a lift, a take and a turn refuse beyond it, and a walking crew's [`STRETCH`] is
/// derived from it.
pub const GRIP_REACH: i64 = 700_000;
/// How many grips a load has between its ends, at most, that carriers take (0.135 C5): a crew of six, less its front
/// and its back.
pub const INNER: usize = 4;
/// The world's tick, µs (20 a second): a lift's or a set-down's track lasts whole ticks (#5067).
pub const HOIST_TICK: Micros = 50_000;
/// How fast a crew raises or lowers a load, µm a second (#5067): from the floor to carrying height in about a second.
pub const HOIST_PACE: i64 = 1_000_000;
/// The fewest and the most ticks a lift's or a set-down's track lasts (#5067): 0.6 s to 1.2 s, what a crew can do.
pub const HOIST_LEAST: i64 = 12;
pub const HOIST_MOST: i64 = 24;

/// How far apart the rings are on which a place beside is looked for, µm ([`Carry::clear_aside`]).
const RING: i64 = 100_000;
/// How far apart the places are that all the looks between those rings take together, µm, and how many looks that is
/// ([`shift_of`]).
const FINE: i64 = 25_000;
pub const SHIFTS: u32 = ((RING / FINE) * (RING / FINE)) as u32;

/// #9719: how far the places of the `n`th look between the rings lie from whole rings along each axis, µm. Always in
/// this one order, so that which place is found first follows from what stands there alone.
pub fn shift_of(n: u32) -> Xz {
    let side = RING / FINE;
    let n = i64::from(n % SHIFTS);
    [n % side * FINE, n / side * FINE]
}

/// The places out to `far` that lie whole rings from `shift` along both axes, nearest first, each as its distance and
/// its direction (ppm of a unit step).
fn places_between(shift: Xz, far: i64) -> Vec<(i64, [i64; 2])> {
    let n = far / RING + 1;
    let mut all: Vec<(i64, [i64; 2])> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |j| [i * RING + shift[0], j * RING + shift[1]]))
        .filter_map(|d| {
            let r = len(d);
            (r > 0 && r <= far).then(|| (r, d.map(|v| v * 1_000_000 / r)))
        })
        .collect();
    all.sort_unstable();
    all
}

type Corner<'a> = dyn FnMut(Xz, Id, &Quad, [i64; 2]) -> Option<Xz> + 'a;
struct Detour<'a> {
    reaches: &'a dyn Fn(Xz) -> bool,
    corner: &'a mut Corner<'a>,
}

/// How far beside to look, between which rings if not on them, and which places are wanted by where they are.
type Among<'a> = (i64, Option<Xz>, Option<&'a dyn Fn(Xz) -> bool>);

/// Longest path that can be timed on a single hoist leg without speeding it up.
const LEG_LIMIT: i64 = HOIST_PACE * HOIST_TICK * HOIST_MOST / 1_000_000;
fn leg_distance(x: i64, z: i64) -> i64 {
    let n = i128::from(x).pow(2) + i128::from(z).pow(2);
    let floor = n.isqrt();
    (floor + i128::from(floor * floor != n)) as i64
}

/// Return two track durations only when neither leg exceeds its speed limit.
pub fn bend_times([x, z]: Xz, [dx, dz]: Xz, drop: i64) -> Option<(Micros, Micros)> {
    if !(0..=LEG_LIMIT).contains(&drop)
        || [x, z, dx, dz]
            .iter()
            .any(|v| v.unsigned_abs() > (2 * LEG_LIMIT) as u64)
    {
        return None;
    }
    let a = leg_distance(x, z);
    let b = leg_distance(dx - x, dz - z) + drop;
    (a <= LEG_LIMIT && b <= LEG_LIMIT).then(|| (hoist_time(a), hoist_time(b)))
}

/// How long a lift or a set-down that raises or lowers the carry's node `rise` µm takes (#5067): at [`HOIST_PACE`],
/// in whole ticks, from [`HOIST_LEAST`] to [`HOIST_MOST`].
pub fn hoist_time(rise: i64) -> Micros {
    let us = i128::from(rise.unsigned_abs()) * 1_000_000 / i128::from(HOIST_PACE);
    let tick = i128::from(HOIST_TICK);
    let ticks = i64::try_from((us + tick - 1) / tick).unwrap_or(HOIST_MOST);
    ticks.clamp(HOIST_LEAST, HOIST_MOST) * HOIST_TICK
}

/// Which track a carry's node is on (#5067, [`Hoist`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Raised from where its load lay into its carriers' hands, at carrying height between them.
    Lift,
    /// Lowered by its crew (`carry:set-down`) to rest where they stand.
    SetDown,
    /// Lowered as the carry broke off, the world's word why (`souls:partner-left`, `souls:carriers-apart`,
    /// `souls:carry-blocked`, `souls:world-restarted`): from carrying height to rest under it, or, a lift broken off,
    /// back along its track to where its load lay.
    Release(&'static str),
}

/// Only admitted time advances a lift. Keep its original times for event and release
/// history, even when several controller ticks precede one write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiftClock {
    last: Option<Micros>,
    paused: Micros,
    waiting: bool,
    announced: bool,
    // Height of the floor used to choose the rest. Hoist::floor is
    // the lowest *corner*, which may be on top of a removable support.
    ground: Option<i64>,
    /// The descent now targets a rest other than the original one.
    /// Its old landing judgment cannot authorize an emergency write.
    pub changed_rest: bool,
    /// The release began beside its original position. A changed support
    /// can restart the descent vertically above that same offset.
    pub offset_release: bool,
    // A tilted recovery has no verified level lay to return to (#9359).
    // Preserve the admitted height only while its support stays put.
    tilted_top: Option<i64>,
    missing_origin: bool,
    /// Its landing was refused for somebody in its way, and is asked again (#9665).
    pub held_off: bool,
    /// A lift undone: it goes back along its own track to where the load lay (#9665).
    pub undoes_lift: bool,
}

/// A lift's or a set-down's track (#5067): the carry's node goes from `from` at `t0` to `to` at `t1` (the open ground's
/// frame, µm), written as one motion sample a tick ([`Carry::step`], [`Carry::lower`]), its position in a straight
/// line and its turn between the two. A lift's `to` is where its carriers have the node at each tick, so a crew that
/// walks as it lifts takes the load with it. The load rides the node's slot all the while, so it has one motion owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hoist {
    pub clock: LiftClock,
    pub phase: Phase,
    pub t0: Micros,
    pub t1: Micros,
    pub from: (Vec3, Quat),
    pub to: (Vec3, Quat),
    /// The node's last sample.
    pub at: (Vec3, Quat),
    /// Where the load lies, on which node, its position and turn in that node's frame: a lift's where it lay at `t0`
    /// (a lift broken off sets it back there), a set-down's where it comes to rest at `t1`.
    pub rest: (Id, Vec3, Quat),
    /// The intent and Soul a set-down's entries are written for; none for the world's.
    pub by: Option<(Id, Id)>,
    /// The transfer id a crew's set-down was given when asked, for the load's change of parent at its end.
    pub transfer: Option<Id>,
    /// The lowest the held load goes on the track, y µm (the open ground's frame): the lower of its lowest corner at
    /// the track's two ends. A sample whose blended turn would take a corner lower is raised to it ([`Carry::floored`]),
    /// so a standing frame laid flat as it is lifted never swings through the floor.
    pub floor: i64,
}

impl Hoist {
    /// Continue a verified return where its last written sample stopped.
    /// Preserve the interpolation interval across a blocked or delayed restart.
    /// The first fresh sample checks at most one tick and a resumed track
    /// states its adjusted end when it is clear to move.
    pub fn resume_return(&mut self, ground: i64, last: Micros, now: Micros) -> Option<()> {
        if self.phase != Phase::Release("souls:world-restarted") {
            return None;
        }
        let last = last.max(self.t0);
        let paused = now.checked_sub(last)?.saturating_sub(HOIST_TICK).max(0);
        self.t1 = self.t1.checked_add(paused)?;
        self.clock = LiftClock {
            undoes_lift: true,
            ground: Some(ground),
            last: Some(last.checked_add(paused)?),
            paused,
            waiting: paused != 0,
            ..Default::default()
        };
        Some(())
    }

    /// A tilt without a verified lift source cannot be lowered or
    /// transferred. Keep its actual occupied pose for the crew.
    pub fn unverified(now: Micros, ground: Id, at: (Vec3, Quat), announced: bool) -> Self {
        Self {
            clock: LiftClock {
                missing_origin: true,
                announced,
                ..Default::default()
            },
            phase: Phase::Release("souls:world-restarted"),
            t0: now,
            t1: now + HOIST_TICK,
            from: at,
            to: at,
            at,
            rest: (ground, at.0, at.1),
            by: None,
            transfer: None,
            floor: at.0.y,
        }
    }
}

/// The inverse turn of `q` in its one byte form (a half turn, whose w is zero, is its own inverse).
fn inverse(q: Quat) -> R<Quat> {
    let [w, x, y, z] = q.parts();
    if w == 0 {
        return Ok(q);
    }
    Quat::new(w, -x, -y, -z).map_err(pose_refusal)
}

/// The turn `n / d` of the way from `a` to `b` (#5067): the two blended and scaled back to unit length (rule 4's one
/// byte form), the shorter way round. Integers only; on the rare blend whose form a reader would refuse, the nearer end.
fn blend(a: Quat, b: Quat, n: i128, d: i128) -> R<Quat> {
    if a == b || n <= 0 {
        return Ok(a);
    }
    if n >= d {
        return Ok(b);
    }
    let (pa, mut pb) = (a.parts(), b.parts());
    let dot: i128 = (0..4).map(|i| i128::from(pa[i]) * i128::from(pb[i])).sum();
    if dot < 0 {
        pb = pb.map(|v| -v);
    }
    let raw: [i128; 4] =
        std::array::from_fn(|i| i128::from(pa[i]) * (d - n) + i128::from(pb[i]) * n);
    let root = raw.iter().map(|v| v * v).sum::<i128>().isqrt();
    if root == 0 {
        return Ok(if 2 * n < d { a } else { b });
    }
    let unit = i128::from(replica::pose::UNIT);
    let mut q = raw.map(|v| {
        let s = v * unit;
        (2 * s + s.signum() * root) / (2 * root)
    });
    if q.iter().find(|v| **v != 0).is_some_and(|v| *v < 0) {
        q = q.map(|v| -v);
    }
    let part = |v: i128| i64::try_from(v).unwrap_or(0);
    Ok(
        Quat::new(part(q[0]), part(q[1]), part(q[2]), part(q[3])).unwrap_or(if 2 * n < d {
            a
        } else {
            b
        }),
    )
}

/// The pose `at` of the way from `from` at `t0` to `to` at `t1` (#5067): its position in a straight line, its turn
/// blended ([`blend`]); `from` before `t0`, `to` from `t1`.
pub fn between(
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    (t0, t1): (Micros, Micros),
    at: Micros,
) -> R<(Vec3, Quat)> {
    if at >= t1 {
        return Ok(to);
    }
    if at <= t0 {
        return Ok(from);
    }
    let (n, d) = (i128::from(at - t0), i128::from(t1 - t0));
    let l = |a: i64, b: i64| a + i64::try_from(i128::from(b - a) * n / d).unwrap_or(0);
    let p = Vec3::new(
        l(from.0.x, to.0.x),
        l(from.0.y, to.0.y),
        l(from.0.z, to.0.z),
    );
    Ok((p, blend(from.1, to.1, n, d)?))
}

/// [`between`] for a set-down's track whose end is not straight below its start (#7270: a load set down aside): across
/// first at its start's height, then straight down, each leg its share of the time by its length; else [`between`].
pub fn across_then_down(
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    (t0, t1): (Micros, Micros),
    at: Micros,
) -> R<(Vec3, Quat)> {
    // A forced last retirement can finish both legs in the same
    // tick. Its last sample must agree with the transfer.
    if at >= t1 {
        return Ok(to);
    }
    let (a, b) = (from.0, to.0);
    let across = (i128::from(b.x - a.x).pow(2) + i128::from(b.z - a.z).pow(2)).isqrt();
    if across == 0 {
        return between(from, to, (t0, t1), at);
    }
    let down = i128::from((a.y - b.y).abs());
    let tm = t0 + i64::try_from(i128::from(t1 - t0) * across / (across + down)).unwrap_or(0);
    let over = (Vec3::new(b.x, a.y, b.z), from.1);
    if at <= tm {
        between(from, over, (t0, tm), at)
    } else {
        between(over, to, (tm, t1), at)
    }
}

/// A load as its kind's entry states it (0.135 C2), µm along and across the carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    /// Half the side it is carried along, lengthways: the one its grips are on ([`Load::of`], #8885).
    pub half_length: i64,
    /// Half its width on the plan while carried: the larger of its other two sides.
    pub half_width: i64,
    /// Its two outermost grips along its length, from its middle: the back's, then the front's.
    pub grips: [i64; 2],
    /// The grips between those, from the back toward the front (0.135 C5): each a side carrier's, beside it. A crew
    /// of six has four sides, so a load with more keeps its first four.
    pub inner: [Option<i64>; INNER],
    /// How many must carry it (`state.carry_crew`'s default, else `state.hold_crew`'s, 0.135 C6; two when it says
    /// neither).
    pub crew: u64,
    /// The turn from its own frame to the carry's (0.135 C4): its longest side along the carry's +x, from the back
    /// carrier to the front; a load whose length lies flat keeps its up, one whose length stands is laid flat.
    pub turn: Quat,
    /// The middle of its bounds in its own frame, µm: held at the carry's slot, set down between its carriers.
    pub middle: Vec3,
    /// Half its side that stands upright once turned, µm: how high its middle rests when it is set down.
    pub rest: i64,
    /// The end of its long axis in its own frame, from its middle, µm (half its length along that axis, +).
    pub long: Vec3,
    /// Half its bounds in its own frame, µm (0.135 C7: what it takes up as it is held, whichever way it is turned).
    pub half: Vec3,
    /// How high above its carriers' feet its carry's node is while it is held, µm (#5067: the carry's own height;
    /// E210, #5462: its grips at [`Load::grip`], [`Load::carried_at`]), or [`STAND_LIFT`] for a load that stands as it is
    /// held ([`Load::held_at`]).
    pub carried: i64,
    /// How far above its carry's node its middle is as it is held, µm: none for a load held by its middle
    /// ([`Load::held`]); a part taken where its origin is ([`Load::held_at`]) has its middle that far above it.
    pub above: i64,
    /// The middle of its two end grips ([`Load::grips`]) from its middle, in its own frame, µm (E210): how far its
    /// grips are above its middle as it is held is this turned as it is held.
    pub grip_mid: Vec3,
    /// Mean hand height of the crew's two ends above their supporting surface, µm.
    pub grip: i64,
}

/// Whether an entry states a load (#7136): it says how many carry it (`state.carry_crew`), or how many hold it
/// (`state.hold_crew`, the crew [`Load::of`] falls back on) and names a grip point, or gives a grip lying hand offsets
/// (`hand_offsets_mm`). Grip points alone do not: a thing held in one hand, a barrow's handles or a chest's drawer
/// pulls are grips and no load; nor does a crew that holds a part with no grip where it is seated. An entry that
/// states no load is left out by [`Load::stated`] when it does not read as one.
pub fn states_load(entry: &Json) -> bool {
    let crew = |field: &str| entry.get("state").and_then(|s| s.get(field)).is_some();
    let points = entry.get("points").and_then(Json::obj).unwrap_or(&[]);
    crew("carry_crew")
        || (crew("hold_crew")
            && points
                .iter()
                .any(|(_, p)| p.get("role").and_then(Json::str) == Some("grip")))
        || points
            .iter()
            .any(|(_, p)| p.get("hand_offsets_mm").is_some())
}

/// Which carrier of a crew: its front, its back, or a side carrier by its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    Front,
    Back,
    Side(Id),
}

/// A carrier out of reach of its grip as its crew lifts or takes (#8833): the refusal's name, its words up to its
/// next step, which carrier it is, and where that one stands to reach its grip, on the plan of the ground the crew
/// stands on, µm. The point is a value, so who answers can give it as a fact and no reader takes it out of the words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffGrip {
    pub name: &'static str,
    pub words: String,
    pub who: Holder,
    pub to: Xz,
}

/// Why a check of a crew and its grips refuses ([`Load::lift_grips`], [`Load::side_grips`], a take's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoLift {
    Refused(Refusal),
    OffGrip(OffGrip),
}

impl From<Refusal> for NoLift {
    fn from(r: Refusal) -> NoLift {
        NoLift::Refused(r)
    }
}

impl NoLift {
    /// The refusal in words alone, the point as the open ground's plan gives it: `...; next: stand at (x, z) mm`.
    pub fn said(self) -> Refusal {
        match self {
            NoLift::Refused(r) => r,
            NoLift::OffGrip(o) => Refusal {
                name: o.name,
                detail: format!(
                    "{}; next: {}",
                    o.words,
                    replica::intents::stand_words([o.to[0], 0, o.to[1]], None)
                ),
            },
        }
    }
}

impl Load {
    /// Choose a height on a copy of the kind's load, before checking reach or starting a track.
    /// Walkers of every size keep the same hand height. Stature still limits reach independently.
    pub fn for_ends(mut self, ends: [replica::kinds::sizes::Build; 2]) -> R<Self> {
        let mut sum = 0_i128;
        for end in ends {
            let h = if end.hover_mm == 0 {
                HEIGHT
            } else {
                let mm = end.grip_mm.unwrap_or(end.hover_mm.saturating_sub(300));
                let Some(h) = mm.checked_mul(1000).filter(|h| *h > 0) else {
                    return refuse(
                        "carry-grip-out-of-reach",
                        "a floating grip must be above the floor",
                    );
                };
                h
            };
            sum += i128::from(h);
        }
        self.grip = (sum / 2) as i64;
        self.carried = self.carried_at()?;
        Ok(self)
    }

    /// B9's 2 m board, held at its ends: a load whose kind has no entry.
    pub fn board() -> Load {
        Load {
            half_length: HALF_LENGTH,
            half_width: HALF_WIDTH,
            grips: [-HALF_LENGTH, HALF_LENGTH],
            inner: [None; INNER],
            crew: 2,
            turn: Quat::IDENTITY,
            middle: Vec3::ZERO,
            rest: 0,
            long: Vec3::new(HALF_LENGTH, 0, 0),
            half: Vec3::new(HALF_LENGTH, 0, HALF_WIDTH),
            carried: HEIGHT,
            above: 0,
            grip: HEIGHT,
            grip_mid: Vec3::ZERO,
        }
    }

    /// Its long axis on the plan, lying turned `o` (µm, from its middle to the + end of its length); none when that
    /// axis stands more than half upright (a standing frame: its carriers take it along the line they stand on).
    pub fn lies_along(&self, o: Quat) -> R<Option<Xz>> {
        let v = o.rotate(self.long).map_err(pose_refusal)?;
        Ok((2 * len([v.x, v.z]) >= self.half_length).then_some([v.x, v.z]))
    }

    /// The load lifted the other way round, its + end behind (0.135 C4): its grips swapped, and a half turn more so it
    /// does not swing round as it is lifted.
    pub fn reversed(&self) -> R<Load> {
        let half = Quat::from_yaw_mdeg(180_000).map_err(pose_refusal)?;
        let mut inner = [None; INNER];
        for (k, g) in self.inner.iter().flatten().rev().enumerate() {
            inner[k] = Some(-g);
        }
        Ok(Load {
            grips: [-self.grips[1], -self.grips[0]],
            inner,
            turn: half.then(self.turn).map_err(pose_refusal)?,
            ..*self
        })
    }

    /// Where the load is held in the carry's slot (0.135 C4): its middle at the slot's origin, its long axis between
    /// the carriers. Its position and orientation in the carry's frame.
    pub fn held(&self) -> R<(Vec3, Quat)> {
        let m = self.turn.rotate(self.middle).map_err(pose_refusal)?;
        Ok((Vec3::new(-m.x, -m.y, -m.z), self.turn))
    }

    /// The load held at `position` turned `turn` in its crew's slot instead of as [`Load::held`] has it (a frame taken
    /// standing from its stand), its [`Load::rest`] the half of it that stands upright so turned: set down, it rests on
    /// its lowest side on the floor, not its middle (which would sink a standing frame half its height into the ground).
    /// Its middle is [`Load::above`] its carry's node there. One that stands so held (its long axis more than half
    /// upright, [`Load::lies_along`]) is carried [`STAND_LIFT`] above its carriers' feet, any other by its grips
    /// ([`Load::carried_at`]).
    pub fn held_at(&self, position: Vec3, turn: Quat) -> R<Load> {
        let mut l = Load { turn, ..*self };
        l.rest = l.held_half()?.y;
        l.above = position.y + turn.rotate(self.middle).map_err(pose_refusal)?.y;
        l.carried = if self.lies_along(turn)?.is_none() {
            STAND_LIFT
        } else {
            l.carried_at()?
        };
        Ok(l)
    }

    /// Height of the carry node above the carriers' feet (#5462). Subtract the turned grips' mean
    /// height above the middle from the chosen [`Load::grip`], allowing [`LOW_CLEAR`] under the load.
    /// A slot at the underside also raises the grips by [`Load::above`] (51 mm on a beam). If that
    /// would put the top above [`TOP_CLEAR`], try the same grip height measured from the middle,
    /// correcting for the slot offset. Else its node is at [`HEIGHT`] when that keeps its foot [`LOW_CLEAR`] off the
    /// floor, and otherwise its foot is at [`LOW_CLEAR`] and its top as high as it is (#8885): no load is carried
    /// with its foot under the floor.
    pub fn carried_at(&self) -> R<i64> {
        let g = self.turn.rotate(self.grip_mid).map_err(pose_refusal)?.y;
        let e = self.held_half()?.y;
        let node = (i128::from(self.grip) - i128::from(g))
            .max(i128::from(LOW_CLEAR) + i128::from(e) - i128::from(self.above));
        if node + i128::from(self.above) + i128::from(e) <= i128::from(TOP_CLEAR) {
            return Ok(node as i64);
        }
        // An off-centre slot may raise a load twice. If the same grip height
        // fits with its middle over the node, place the material there and
        // express that height back in this slot's frame.
        let centre =
            (i128::from(self.grip) - i128::from(g)).max(i128::from(LOW_CLEAR) + i128::from(e));
        if centre + i128::from(e) <= i128::from(TOP_CLEAR) {
            return i64::try_from(centre - i128::from(self.above)).map_err(|_| Refusal {
                name: "carry-grip-out-of-reach",
                detail: "the height of the held part is outside its frame".into(),
            });
        }
        let low = i128::from(LOW_CLEAR) + i128::from(e) - i128::from(self.above);
        i64::try_from(i128::from(HEIGHT).max(low)).map_err(|_| Refusal {
            name: "carry-grip-out-of-reach",
            detail: "the height of the held part is outside its frame".into(),
        })
    }

    /// Where the load rests when set down (0.135 C4): its middle over `c` (on the floor, in the floor's frame, µm)
    /// and its long axis along `q`'s +x. Its position and orientation in the floor's frame.
    pub fn resting(&self, c: Vec3, q: Quat) -> R<(Vec3, Quat)> {
        let o = q.then(self.turn).map_err(pose_refusal)?;
        let m = o.rotate(self.middle).map_err(pose_refusal)?;
        Ok((Vec3::new(c.x - m.x, c.y + self.rest - m.y, c.z - m.z), o))
    }

    /// The pose of the carry's node with the load held in its slot ([`Load::held`]) exactly where it lies at `lay` (its
    /// position and turn in the node's frame): its middle, turned so the held load keeps its turn (#5067: where a
    /// lift's track starts).
    pub fn lying(&self, lay: (Vec3, Quat)) -> R<(Vec3, Quat)> {
        let m = lay.1.rotate(self.middle).map_err(pose_refusal)?;
        let q = lay.1.then(inverse(self.turn)?).map_err(pose_refusal)?;
        Ok((Vec3::new(lay.0.x + m.x, lay.0.y + m.y, lay.0.z + m.z), q))
    }

    /// The load held in the carry's slot turned as it lies (`lay`) while the carry's node is turned to its carriers'
    /// line (`line`), as a take holds one (#8486): so its carriers keep their places along that line, whatever the angle
    /// between it and the load.
    pub fn held_as_it_lies(&self, lay: Quat, line: Quat) -> R<Load> {
        let turn = inverse(line)?.then(lay).map_err(pose_refusal)?;
        Ok(Load { turn, ..*self })
    }

    /// The load an entry states, read once at a world's start (#7136): `None` for an entry that states none ([`states_load`]),
    /// its load, or why the load it states does not read, so a world never starts carrying a kind it cannot read.
    pub fn stated(entry: &Json) -> Result<Option<Load>, String> {
        match Load::of(entry) {
            Ok(load) => Ok(Some(load)),
            Err(why) if states_load(entry) => Err(why),
            Err(_) => Ok(None),
        }
    }

    /// A load from its kind's entry (`souls-entry/1`): `geometry.bounds_mm`, the `grip` points and
    /// `state.carry_crew` (else `state.hold_crew`). An entry with no bounds, or fewer than two grips apart along one of
    /// its sides, is not a load.
    pub fn of(entry: &Json) -> Result<Load, String> {
        let bounds: Vec<i64> = entry
            .get("geometry")
            .and_then(|g| g.get("bounds_mm"))
            .and_then(Json::arr)
            .ok_or("a load states geometry.bounds_mm")?
            .iter()
            .map(|v| match v {
                Json::Int(n) => i64::try_from(*n).map_err(|_| "geometry.bounds_mm: a side in mm"),
                _ => Err("geometry.bounds_mm: a side in mm"),
            })
            .collect::<Result<_, _>>()?;
        let [w, h, d] = bounds[..] else {
            return Err("geometry.bounds_mm are three sides".into());
        };
        let sides = [w, h, d];
        let longest = (0..3).max_by_key(|i| (sides[*i], 3 - *i)).unwrap_or(2);
        // Every grip's point in its own frame, mm.
        let grips_mm: Vec<[i64; 3]> = entry
            .get("points")
            .and_then(Json::obj)
            .unwrap_or(&[])
            .iter()
            .filter(|(_, p)| p.get("role").and_then(Json::str) == Some("grip"))
            .filter_map(|(_, p)| {
                let at = p.get("at_mm").and_then(Json::arr)?;
                let c = |k: usize| match at.get(k)? {
                    Json::Int(n) => i64::try_from(*n).ok(),
                    _ => None,
                };
                Some([c(0)?, c(1)?, c(2)?])
            })
            .collect();
        // #8885: a stated load is carried along the side its grips are on, the one on which its outermost grips are
        // farthest apart; its longest side only breaks a tie. So grips at the two ends of a level side carry a tall
        // thing standing, and grips up its height lay it lengthways. An entry that states no load keeps its longest
        // side, so grip points alone never make one ([`Load::stated`]).
        let apart = |i: usize| {
            let at = grips_mm.iter().map(|g| g[i]);
            at.clone().max().unwrap_or(0) - at.min().unwrap_or(0)
        };
        let axis = if states_load(entry) {
            (0..3)
                .max_by_key(|i| (apart(*i), *i == longest, sides[*i], 3 - *i))
                .unwrap_or(longest)
        } else {
            longest
        };
        let across = (0..3)
            .filter(|i| *i != axis)
            .map(|i| sides[i])
            .max()
            .unwrap_or(0);
        // The entry's frame: x and z centred, y from the floor up (entry-format.md, section 5).
        let middle = if axis == 1 { h / 2 } else { 0 };
        // Each grip along its length from its middle, and its point in its own frame (µm), in order along it.
        let mut points: Vec<(i64, Vec3)> = grips_mm
            .iter()
            .map(|at| {
                (
                    (at[axis] - middle) * 1000,
                    Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000),
                )
            })
            .collect();
        points.sort_by_key(|(a, _)| *a);
        let along: Vec<i64> = points.iter().map(|(a, _)| *a).collect();
        let (Some(&(back, b_at)), Some(&(front, f_at))) = (points.first(), points.last()) else {
            return Err("a load names its grip points (points with role grip and at_mm)".into());
        };
        if front <= back {
            return Err("a load's outermost grip points are apart along one of its sides".into());
        }
        let mut inner = [None; INNER];
        let between = &along[1..along.len() - 1];
        for (k, g) in between.iter().take(INNER).enumerate() {
            inner[k] = Some(*g);
        }
        // 0.135 C6: how many carry it is its own field, so a part one holds standing can take four to carry.
        let count = |field| {
            entry
                .get("state")
                .and_then(|s| s.get(field))
                .and_then(|c| c.get("default"))
        };
        let crew = match count("carry_crew").or_else(|| count("hold_crew")) {
            Some(Json::Int(n)) => u64::try_from(*n)
                .map_err(|_| "state.carry_crew (else state.hold_crew) is a count")?,
            _ => 2,
        };
        // Its longest side onto the carry's +x (0.135 C4): x stays; z by a quarter turn about y; y laid flat, by the
        // turn that takes y to x, x to z and z to y, so its wider side lies across as `half_width` has it.
        let (turn, up) = match axis {
            0 => (Ok(Quat::IDENTITY), h),
            1 => (Quat::new(1 << 29, -(1 << 29), -(1 << 29), -(1 << 29)), d),
            _ => (Quat::from_yaw_mdeg(90_000), h),
        };
        let mut load = Load {
            half_length: sides[axis] * 500,
            half_width: across * 500,
            grips: [back, front],
            inner,
            crew,
            turn: turn.map_err(|e| format!("a load's turn: {e:?}"))?,
            middle: Vec3::new(0, h * 500, 0),
            rest: up * 500,
            long: match axis {
                0 => Vec3::new(w * 500, 0, 0),
                1 => Vec3::new(0, h * 500, 0),
                _ => Vec3::new(0, 0, d * 500),
            },
            half: Vec3::new(w * 500, h * 500, d * 500),
            carried: HEIGHT,
            above: 0,
            // E210: the middle of its end grips from its middle (`middle` below), µm.
            grip: HEIGHT,
            grip_mid: Vec3::new(
                (b_at.x + f_at.x) / 2,
                (b_at.y + f_at.y) / 2 - h * 500,
                (b_at.z + f_at.z) / 2,
            ),
        };
        load.carried = load
            .carried_at()
            .map_err(|e| format!("a load's height: {e:?}"))?;
        Ok(load)
    }

    /// What it takes up as it is held turned [`Load::turn`] (0.135 C7), about its middle at the carry's slot: half its
    /// extent along the carry (x), up (y) and across (z), µm, the bounds of its turned corners.
    pub fn held_half(&self) -> R<Vec3> {
        let h = self.half;
        let mut e = Vec3::ZERO;
        for k in 0..8 {
            let s = |b: i64, v: i64| if k & b == 0 { v } else { -v };
            let c = self
                .turn
                .rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
                .map_err(pose_refusal)?;
            e = Vec3::new(e.x.max(c.x.abs()), e.y.max(c.y.abs()), e.z.max(c.z.abs()));
        }
        Ok(e)
    }

    /// At recovery use the recorded carry node above its verified floor for both support
    /// and collision checks, even when the carry never reached its cruising height.
    pub fn at_height(mut self, node_y: i64, floor: i64) -> Self {
        self.carried = node_y - floor;
        self
    }

    /// Its outline as it is held, as a load to draw on the plan ([`outline`]), and the heights it spans, µm above its
    /// carriers' feet: its middle [`Load::above`] its node at [`Load::carried`] (0.135 C7).
    pub fn as_held(&self) -> R<(Load, [i64; 2])> {
        let e = self.held_half()?;
        let plan = Load {
            half_length: e.x,
            half_width: e.z,
            ..*self
        };
        let middle = self.carried + self.above;
        Ok((plan, [middle - e.y, middle + e.y]))
    }

    /// Where a carrier at the grip `along` its length (µm from its middle) holds it: the middle of its two hands, each
    /// [`grips::HAND_HALF`] from the grip and kept within its length, as [`grips::assign`] places them (#5067). A grip
    /// nearer its end than a hand's width is held that much nearer its middle (a timber bundle's end grip, 0.1 m), so
    /// the lift's checks and a seating's measure a carrier's reach to the same place.
    pub fn hold_along(&self, along: i64) -> i64 {
        let h = self.half_length;
        ((along - grips::HAND_HALF).clamp(-h, h) + (along + grips::HAND_HALF).clamp(-h, h)) / 2
    }

    /// How far beyond its end grip each end carrier stands, µm, the back's then the front's (#5067; E202, #5424: each
    /// end by itself). [`REACH`] for a load that blocks a walking body where it is set down (a body's ground keeps
    /// 0.34 m from it: nearer, its own carriers would stand on none). For one too low to block (a beam, a rail, a
    /// cloth, a frame laid flat): as near as [`REACH_NEAR`], so its far hand is 0.35 m ahead of it and it stands
    /// upright, but never nearer that end of the load than [`END_CLEAR`] beyond it, so no part of its body stands on
    /// the load's outline (the load is not carried through its carrier, nor taken from on top of it: a lying frame's
    /// grips are 0.13 m and 0.32 m in from its ends). B9's board, of no entry, keeps [`REACH`].
    pub fn reach(&self) -> [i64; 2] {
        let low = self.rest > 0 && 2 * self.rest <= crate::ground::BODY_LOW * 1000;
        if !low {
            return [REACH; 2];
        }
        let end = |over: i64| (over + END_CLEAR).max(REACH_NEAR);
        [
            end(self.half_length + self.grips[0]),
            end(self.half_length - self.grips[1]),
        ]
    }

    /// Where its back and front carriers stand along the carry, from its middle: [`Load::reach`] beyond each grip.
    pub fn places(&self) -> [i64; 2] {
        let [b, f] = self.reach();
        [self.grips[0] - b, self.grips[1] + f]
    }

    /// How many carriers it takes at most (0.135 C5): one at each grip.
    pub fn most(&self) -> usize {
        2 + self.inner.iter().flatten().count()
    }

    /// Where its side carriers stand (0.135 C5), in join order: each beside its grip between the ends, from the back
    /// toward the front, [`SIDE_REACH`] off its side, the first on its + side, then alternating. Each `[along, across]`
    /// from its middle, µm, in the carry's frame: along its +x, from the back toward the front, and across its +z.
    pub fn side_places(&self) -> Vec<[i64; 2]> {
        let off = self.half_width + SIDE_REACH;
        self.inner
            .iter()
            .flatten()
            .enumerate()
            .map(|(k, g)| [*g, if k % 2 == 0 { off } else { -off }])
            .collect()
    }

    /// A place on the plan `[along, across]` from the load's middle at `middle` (µm), along its axis `a` (from the back
    /// toward the front) and across it (+ to `a`'s left: `[-a.z, a.x]`): where a refusal says to stand (E202).
    pub fn stand_at(middle: Xz, a: Xz, [along, across]: [i64; 2]) -> Xz {
        let (l, u) = (len(a), scale(a, along, len(a)));
        let n = scale([-a[1], a[0]], across, l);
        [middle[0] + u[0] + n[0], middle[1] + u[1] + n[1]]
    }

    /// Whether it is held the other way round ([`Load::reversed`]): its own + end at the carry's back.
    fn turned_round(&self) -> bool {
        self.turn.rotate(self.long).is_ok_and(|v| v.x < 0)
    }

    /// Its grips between its ends ([`Load::inner`], µm along the carry from its middle) in its own order, from its own
    /// − end (E202, #5424: `side 1` first, whichever way round it is held).
    pub fn inner_own(&self) -> Vec<i64> {
        let mut v: Vec<i64> = self.inner.iter().flatten().copied().collect();
        if self.turned_round() {
            v.reverse();
        }
        v
    }

    /// The name of its grip `k` in its own order (0 its own − end's, its last its own + end's) in `names` (its kind's
    /// grips in that order, [`grips::grips_of`]); `its grip` when its kind names none there.
    fn grip_name(names: &[grips::Grip], k: usize) -> &str {
        names.get(k).map_or("its grip", |g| g.name.as_str())
    }

    /// The checks before the lift of its side carriers (0.135 C5), after [`Load::check`]'s: `crew` carriers, more than
    /// its grips refused `carry-crew-too-large`; and each side carrier in `sides` (in join order, where it stands on the
    /// open ground's plan, µm) within [`GRIP_REACH`] of where it holds the load ([`Load::hold_along`] its grip, at the
    /// load's edge as it is held on the side it stands: [`grips::assign`]'s contact, #5067), or refused
    /// `carry-grip-out-of-reach`, naming it, its grip (by its point name in `names`, its kind's grips in its own order)
    /// and where to stand: beside that grip, [`SIDE_REACH`] off the load's side it is on. The sides hold the grips between
    /// the ends in order along the load ([`pair_sides`], E202, #7604). The load's middle at `middle`,
    /// its grips along `axis` (the front's and the back's line when none), from the back at `back` toward the front at
    /// `front`.
    #[allow(clippy::too_many_arguments)]
    pub fn check_sides(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        sides: &[(Id, Xz)],
        names: &[grips::Grip],
    ) -> R<()> {
        self.side_grips(crew, front, back, middle, axis, sides, names)
            .map_err(NoLift::said)
    }

    /// [`Load::check_sides`], a carrier out of reach of its grip told as a fact beside its words ([`OffGrip`], #8833).
    #[allow(clippy::too_many_arguments)]
    pub fn side_grips(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        sides: &[(Id, Xz)],
        names: &[grips::Grip],
    ) -> Result<(), NoLift> {
        if crew > self.most() {
            return Err(NoLift::Refused(Refusal {
                name: "carry-crew-too-large",
                detail: format!("{crew} carrying; it has {} grips", self.most()),
            }));
        }
        let a = axis.unwrap_or([front[0] - back[0], front[1] - back[1]]);
        let l = len(a);
        // Its edge as it is held: half what it takes up across the carry, not the larger of its other two sides (a
        // beam's 51 mm, not its 102 mm height).
        let across = self.held_half()?.z;
        let own = self.inner_own();
        // Paired as `grips::assign` pairs them at the lift (one rule, the same measure): each grip where it will be held,
        // the load's middle between the front and the back, and each side along their line from their middle
        // (`Carry::place_of`'s along).
        let line = [front[0] - back[0], front[1] - back[1]];
        let mid = [(front[0] + back[0]) / 2, (front[1] + back[1]) / 2];
        let along_of = |at: Xz| {
            let d = [at[0] - mid[0], at[1] - mid[1]];
            let dot =
                i128::from(line[0]) * i128::from(d[0]) + i128::from(line[1]) * i128::from(d[1]);
            i64::try_from(dot / i128::from(len(line).max(1))).unwrap_or(0)
        };
        // Which side of the line each stands on, and each grip lies on, as it is held (`grips::assign`'s measure).
        let side_of = |at: Xz| {
            let d = [at[0] - mid[0], at[1] - mid[1]];
            let cross =
                i128::from(line[0]) * i128::from(d[1]) - i128::from(line[1]) * i128::from(d[0]);
            i64::try_from(cross / i128::from(len(line).max(1))).unwrap_or(0)
        };
        let held = self.held().map_err(NoLift::Refused)?;
        let lies = |k: usize| -> i64 {
            names
                .get(k + 1)
                .and_then(|g| held.1.rotate(g.at).ok())
                .map_or(0, |p| p.z + held.0.z)
        };
        let own_at: Vec<(i64, i64)> = own.iter().enumerate().map(|(k, a)| (*a, lies(k))).collect();
        let stood: Vec<(i64, i64)> = sides
            .iter()
            .map(|(_, at)| (along_of(*at), side_of(*at)))
            .collect();
        let paired = pair_sides_across(&own_at, &stood);
        for ((who, at), k) in sides.iter().zip(paired.iter().copied()) {
            // A side with no grip on the side it stands while one is free on the other holds nothing where it is:
            // refused, with the place beside the free grip (a load with fewer grips than sides was refused above).
            let Some(k) = k else {
                let Some(free) = (0..own.len()).find(|j| !paired.contains(&Some(*j))) else {
                    continue;
                };
                let sign = if own_at[free].1 < 0 { -1 } else { 1 };
                let off = sign * (self.half_width + SIDE_REACH);
                let to = Load::stand_at(middle, a, [own[free], off]);
                return Err(NoLift::OffGrip(OffGrip {
                    name: "carry-grip-out-of-reach",
                    words: format!(
                        "the side carrier {} has no grip on the side of the load it stands on: each grip there is \
                         another carrier's; {} on its other side is free, held from ({}, {}) mm",
                        replica::world_model::show(*who),
                        Load::grip_name(names, free + 1),
                        to[0] / 1000,
                        to[1] / 1000,
                    ),
                    who: Holder::Side(*who),
                    to,
                }));
            };
            let along = own[k];
            let u = scale(a, self.hold_along(along), l);
            let grip = [middle[0] + u[0], middle[1] + u[1]];
            // Its edge on the carrier's side: across the axis by half the load's extent that way.
            let d = [at[0] - grip[0], at[1] - grip[1]];
            let plus =
                i128::from(a[0]) * i128::from(d[1]) - i128::from(a[1]) * i128::from(d[0]) > 0;
            let sign = if plus { 1 } else { -1 };
            let n = scale([-a[1], a[0]], across, l);
            let edge = [grip[0] + sign * n[0], grip[1] + sign * n[1]];
            let off = len([at[0] - edge[0], at[1] - edge[1]]);
            if off > GRIP_REACH {
                let to = Load::stand_at(middle, a, [along, sign * (self.half_width + SIDE_REACH)]);
                return Err(NoLift::OffGrip(OffGrip {
                    name: "carry-grip-out-of-reach",
                    words: format!(
                        "the side carrier {} stands {} mm from {}, its grip between its ends in order along the load, at ({}, {}) \
                         mm; at most {} mm",
                        replica::world_model::show(*who),
                        off / 1000,
                        Load::grip_name(names, k + 1),
                        edge[0] / 1000,
                        edge[1] / 1000,
                        GRIP_REACH / 1000,
                    ),
                    who: Holder::Side(*who),
                    to,
                }));
            }
        }
        Ok(())
    }

    /// The checks before the lift (see the module's notes): `crew` carriers, the front at `front` and the back at
    /// `back`, the load's middle at `middle` (each the open ground's plan, µm), its grips along `axis` on the plan from
    /// the back toward the front ([`Load::lies_along`]; the carriers' own line when it stands); and, if the lift names
    /// one, the front's destination `to` and the fixed geometry on the way, straight or turning (0.135 R2).
    /// `carry-crew-too-small`, `carry-grip-out-of-reach`, `carry-load-blocked`, `carry-unproven`. A way that turns it,
    /// when the straight way clips: where its carriers stand at each pose ([`turn::turn_way`]).
    pub fn check(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        to: Option<(Xz, &Fixed)>,
    ) -> R<Option<Vec<turn::Ends>>> {
        self.check_lift(crew, front, back, middle, axis, &[])?;
        match to {
            Some((to, fixed)) => self.way_to(fixed, front, back, to),
            None => Ok(None),
        }
    }

    /// [`Load::check`] but the way: its crew and its grips, each end carrier within [`GRIP_REACH`] of where it holds
    /// the load ([`Load::hold_along`] its grip). worldd's engine has the way ([`Load::way_to`]) found off the clock and
    /// answers the lift when it comes back.
    pub fn check_lift(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        names: &[grips::Grip],
    ) -> R<()> {
        self.lift_grips(crew, front, back, middle, axis, names)
            .map_err(NoLift::said)
    }

    /// [`Load::check_lift`], an end carrier out of reach of its grip told as a fact beside its words ([`OffGrip`],
    /// #8833).
    pub fn lift_grips(
        &self,
        crew: usize,
        front: Xz,
        back: Xz,
        middle: Xz,
        axis: Option<Xz>,
        names: &[grips::Grip],
    ) -> Result<(), NoLift> {
        if (crew as u64) < self.crew {
            return Err(NoLift::Refused(Refusal {
                name: "carry-crew-too-small",
                detail: format!("{crew} carrying; it takes {}", self.crew),
            }));
        }
        let d = [front[0] - back[0], front[1] - back[1]];
        // 0.135 C4: the grips lie along the load's own long axis, so carriers beside it are not at its grips. #5067:
        // each is measured to where it holds the load (`Load::hold_along`), as its hold is said and a seating checks it.
        let a = axis.unwrap_or(d);
        // E202: each end's grip by its point name, its own − end's first; held the other way round, the front holds it.
        let last = names.len().saturating_sub(1);
        let (fk, bk) = if self.turned_round() {
            (0, last)
        } else {
            (last, 0)
        };
        let [b_at, f_at] = self.places();
        // #8446: a crew of two at a lying load's two opposed side holds is measured to those contacts, where its
        // hands will be said to be, and told to stand beside them.
        let side = match axis {
            Some(_) if crew == 2 => self.side_holds(names)?,
            _ => None,
        };
        for (who, end, at, along, k, place) in [
            (
                "front",
                Holder::Front,
                front,
                self.hold_along(self.grips[1]),
                fk,
                f_at,
            ),
            (
                "back",
                Holder::Back,
                back,
                self.hold_along(self.grips[0]),
                bk,
                b_at,
            ),
        ] {
            let grip = match side {
                Some(pair) => Load::stand_at(middle, a, pair[k]),
                None => {
                    let u = scale(a, along, len(a));
                    [middle[0] + u[0], middle[1] + u[1]]
                }
            };
            let off = len([at[0] - grip[0], at[1] - grip[1]]);
            if off > GRIP_REACH {
                let station = match side {
                    Some(pair) => self.beside(pair[k])?,
                    None => [place, 0],
                };
                let p = Load::stand_at(middle, a, station);
                return Err(NoLift::OffGrip(OffGrip {
                    name: "carry-grip-out-of-reach",
                    words: format!(
                        "the {who} stands {} mm from {} at ({}, {}) mm; at most {} mm",
                        off / 1000,
                        Load::grip_name(names, k),
                        grip[0] / 1000,
                        grip[1] / 1000,
                        GRIP_REACH / 1000,
                    ),
                    who: end,
                    to: p,
                }));
            }
        }
        Ok(())
    }

    /// A pair of authored holds on opposite sides, measured in the level load frame.
    fn lateral_pair(&self, names: &[grips::Grip]) -> R<Option<[Xz; 2]>> {
        let [a, b] = names else { return Ok(None) };
        if a.hand_offsets.is_none() || b.hand_offsets.is_none() {
            return Ok(None);
        }
        let plan = |g: &grips::Grip| -> R<Xz> {
            let p = self
                .turn
                .rotate(g.at.minus(self.middle).map_err(pose_refusal)?)
                .map_err(pose_refusal)?;
            Ok([p.x, p.z])
        };
        let (a, b) = (plan(a)?, plan(b)?);
        Ok((a[1].signum() * b[1].signum() < 0).then_some([a, b]))
    }

    /// Whether two explicit grip pairs approach the load from opposite sides.
    pub fn has_side_pair(&self, names: &[grips::Grip]) -> R<bool> {
        self.lateral_pair(names).map(|v| v.is_some())
    }

    /// The two opposed side holds a crew of two lifts it by where it lies (#8446): each hold's contact, the middle of
    /// its two authored hands, `[along, across]` from the load's middle in the level load frame as it is held (µm), in
    /// its kind's own order (`names`, [`grips::grips_of`]). None unless its kind states exactly two holds, both with
    /// authored hands, on opposite sides of its long axis, and the load's middle lies inside its four hand points on
    /// the plan by [`SIDE_SUPPORT`]: two holds at one end, or in a line that passes beside its middle, do not bear it
    /// level, and such a load is lifted by its ends or not at all.
    pub fn side_holds(&self, names: &[grips::Grip]) -> R<Option<[Xz; 2]>> {
        let Some(pair) = self.lateral_pair(names)? else {
            return Ok(None);
        };
        let mut hands: Vec<Xz> = Vec::with_capacity(4);
        for g in names {
            for o in g.hand_offsets.into_iter().flatten() {
                let at =
                    g.at.plus(o)
                        .and_then(|p| p.minus(self.middle))
                        .map_err(pose_refusal)?;
                let p = self.turn.rotate(at).map_err(pose_refusal)?;
                hands.push([p.x, p.z]);
            }
        }
        Ok(inside_by(&hands, SIDE_SUPPORT).then_some(pair))
    }

    /// Where a carrier stands for the side hold whose contact is `hold` (`[along, across]` from the load's middle,
    /// [`Load::side_holds`]): beside it, [`SIDE_REACH`] off the load's side the hold is on.
    pub fn beside(&self, hold: Xz) -> R<Xz> {
        Ok([
            hold[0],
            hold[1].signum() * (self.held_half()?.z + SIDE_REACH),
        ])
    }

    /// Where its two carriers stand for its side holds ([`Load::side_holds`], none when it has none), the back's then
    /// the front's, on the plan (µm): the load's middle at `middle`, its long axis along `axis` from the back toward
    /// the front. What a refusal of a side lift says next (#8446).
    pub fn side_stations(&self, names: &[grips::Grip], middle: Xz, axis: Xz) -> R<Option<[Xz; 2]>> {
        let Some(pair) = self.side_holds(names)? else {
            return Ok(None);
        };
        let (fk, bk) = if self.turned_round() { (0, 1) } else { (1, 0) };
        Ok(Some([
            Load::stand_at(middle, axis, self.beside(pair[bk])?),
            Load::stand_at(middle, axis, self.beside(pair[fk])?),
        ]))
    }

    /// The way for its front from `front` to `to`, its back at `back` (the open ground's plan, µm), past `fixed`:
    /// none when the straight way is clear, else one that turns it (0.135 R2, [`turn::turn_way`]: where its carriers
    /// stand at each pose), or `carry-load-blocked` or `carry-unproven`. A sweep and a search, so worldd runs it off
    /// the clock.
    pub fn way_to(&self, fixed: &Fixed, front: Xz, back: Xz, to: Xz) -> R<Option<Vec<turn::Ends>>> {
        let span = len([front[0] - back[0], front[1] - back[1]]);
        let met = match sweep_met(&[back, front, to], fixed, self, span) {
            Ok(Ok(_)) => return Ok(None),
            Ok(Err(met)) => Some(met),
            // A way shorter than the carriers stand apart is not swept; the search answers it.
            Err(_) => None,
        };
        // #8885: when no way that turns it is found either, the refusal also says what the straight way met, with
        // both heights, the load's as carried and the box's: short, so the whole fits an answer's detail.
        turn::turn_way(self, fixed, front, back, to, turn::BUDGET)
            .map(Some)
            .map_err(|r| match (r.name, &met) {
                ("carry-load-blocked" | "carry-unproven", Some(m)) => Refusal {
                    name: r.name,
                    detail: format!(
                        "{}; straight on, the load, from {} to {} mm above the floor, meets the box at ({}, {}) mm, {}",
                        r.detail,
                        m.held[0] / 1000,
                        m.held[1] / 1000,
                        m.fixed[0][0] / 1000,
                        m.fixed[0][1] / 1000,
                        span_words(m.span)
                    ),
                },
                _ => r,
            })
    }
}

/// The carry as E23's group (`v2/docs/moving-group.md`, the `carried-load` fixture with this carry's ids): the board
/// rides `activity`'s node, `leader` walks in front and steers, `follower` walks behind.
pub fn group(activity: Id, board: Id, leader: Id, follower: Id) -> Group {
    let walker = |node, x, steers| Member {
        node,
        belongs: Belonging::Walker {
            place: Vec3::new(x, 0, 0),
        },
        steers,
    };
    Group {
        node: activity,
        track: false,
        members: vec![
            Member {
                node: board,
                belongs: Belonging::Rider,
                steers: false,
            },
            walker(leader, HALF_LENGTH + REACH, true),
            walker(follower, -(HALF_LENGTH + REACH), false),
        ],
        outline: Outline::Rigid {
            half_length: HALF_LENGTH + REACH + 300_000,
            half_width: 280_000,
        },
        leave: Some(Leave::StopAndSetDown),
    }
}

/// A four-cornered outline on the open ground's plan, µm.
pub type Quad = [Xz; 4];

fn len(d: Xz) -> i64 {
    (i128::from(d[0]).pow(2) + i128::from(d[1]).pow(2)).isqrt() as i64
}

/// Which grip between its ends each side carrier of a load holds (E202, #5424, #7604): the sides in order along the
/// load with the grips in order along it (on a line, the nearest pairings never cross), the pairing whose farthest side
/// stands least far from its grip, and of those the one least far in sum. A crew standing off the load's middle by more
/// than half a grip's pitch has each side one grip along, never one side left with the far grip; and no side is sent
/// farther than another order would send it, the reach each is checked by. On a tie a side takes the grip earlier
/// along `grips`' measure. `grips`: where each of those grips lies along the load, in its own order (from its own −
/// end: `side 1` first); `sides`: where each side carrier stands along it, from the same origin, in join order. Each
/// side's grip as its index in `grips`; with more sides than grips, the sides the pairing leaves out hold none.
/// [`Load::check_sides`] and [`grips::assign`] both pair by it ([`pair_sides_across`]), so the lift checks the hold it
/// says.
pub fn pair_sides(grips: &[i64], sides: &[i64]) -> Vec<Option<usize>> {
    let mut g: Vec<usize> = (0..grips.len()).collect();
    g.sort_by_key(|k| (grips[*k], *k));
    let mut s: Vec<usize> = (0..sides.len()).collect();
    s.sort_by_key(|k| (sides[*k], *k));
    let (n, m) = (s.len(), g.len());
    let apart = |i: usize, j: usize| (i128::from(sides[s[i]]) - i128::from(grips[g[j]])).abs();
    // `table[i][j]`: the least over the pairings of sides `s[i..]` with grips `g[j..]` (every side held while the
    // grips last) of what `take` makes of a pair and the rest's least; none where no pairing is allowed.
    let least = |take: &dyn Fn(i128, i128) -> Option<i128>| {
        let mut table = vec![vec![Some(0_i128); m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                let paired = table[i + 1][j + 1].and_then(|rest| take(apart(i, j), rest));
                let skipped = if n - i < m - j {
                    table[i][j + 1]
                } else if n - i > m - j {
                    table[i + 1][j]
                } else {
                    None
                };
                table[i][j] = match (paired, skipped) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
            }
        }
        table
    };
    // The farthest any side must stand from its grip, then the least sum within it.
    let farthest = least(&|d, rest| Some(d.max(rest)))[0][0].unwrap_or(0);
    let sum = least(&|d, rest| (d <= farthest).then_some(d + rest));
    let mut out = vec![None; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        let d = apart(i, j);
        let paired = sum[i + 1][j + 1]
            .filter(|_| d <= farthest)
            .map(|rest| d + rest);
        if paired.is_some() && paired == sum[i][j] {
            out[s[i]] = Some(g[j]);
            (i, j) = (i + 1, j + 1);
        } else if n - i < m - j {
            j += 1;
        } else {
            i += 1;
        }
    }
    out
}

/// A grip that lies within this of its load's centre line (its own long axis, however it lies between its carriers) is
/// on the line (a beam's): a side carrier on either side may hold it. One farther off lies at an edge (a sheet's side grip).
pub const ON_LINE: i64 = 10_000;

/// [`pair_sides`] for a load whose grips between its ends may lie off its centre line (a sheet's, one on each long
/// edge at the same place along it): a grip off the line goes only to a side carrier on its own side, one on the line
/// to either. `grips` and `sides` as there, each with where it lies across the carry from the load's centre line
/// (µm, signed: a grip's own place, a carrier's where it stands). With every grip on the line it is [`pair_sides`]
/// itself. Otherwise the carriers on the − side are paired first, with the − grips and those on the line, then the +
/// side's with the + grips and the line's the first left.
pub fn pair_sides_across(grips: &[(i64, i64)], sides: &[(i64, i64)]) -> Vec<Option<usize>> {
    let along = |v: &[(i64, i64)]| v.iter().map(|p| p.0).collect::<Vec<_>>();
    if grips.iter().all(|g| g.1.abs() <= ON_LINE) {
        return pair_sides(&along(grips), &along(sides));
    }
    let mut out = vec![None; sides.len()];
    let mut taken = vec![false; grips.len()];
    for minus in [true, false] {
        let who: Vec<usize> = (0..sides.len())
            .filter(|k| (sides[*k].1 < 0) == minus)
            .collect();
        let free: Vec<usize> = (0..grips.len())
            .filter(|k| !taken[*k] && (grips[*k].1.abs() <= ON_LINE || (grips[*k].1 < 0) == minus))
            .collect();
        let g: Vec<i64> = free.iter().map(|k| grips[*k].0).collect();
        let s: Vec<i64> = who.iter().map(|k| sides[*k].0).collect();
        for (w, k) in who.iter().zip(pair_sides(&g, &s)) {
            if let Some(k) = k {
                out[*w] = Some(free[k]);
                taken[free[k]] = true;
            }
        }
    }
    out
}

fn scale(d: Xz, by: i64, of: i64) -> Xz {
    [
        (i128::from(d[0]) * i128::from(by) / i128::from(of.max(1))) as i64,
        (i128::from(d[1]) * i128::from(by) / i128::from(of.max(1))) as i64,
    ]
}

/// The board between a leader standing at `front` and a follower at `back`: centred between them, along the line
/// from one to the other.
pub fn board(front: Xz, back: Xz) -> Quad {
    outline(front, back, &Load::board())
}

/// `load`'s outline between a leader at `front` and a follower at `back`, centred between them, along the line from
/// one to the other.
pub fn outline(front: Xz, back: Xz, load: &Load) -> Quad {
    let c = [(front[0] + back[0]) / 2, (front[1] + back[1]) / 2];
    let d = [front[0] - back[0], front[1] - back[1]];
    let l = len(d);
    let u = scale(d, load.half_length, l);
    let n = scale([-d[1], d[0]], load.half_width, l);
    [
        [c[0] + u[0] + n[0], c[1] + u[1] + n[1]],
        [c[0] + u[0] - n[0], c[1] + u[1] - n[1]],
        [c[0] - u[0] - n[0], c[1] - u[1] - n[1]],
        [c[0] - u[0] + n[0], c[1] - u[1] + n[1]],
    ]
}

/// What a load meets things with on the plan while it is carried. Held level, it is its own rectangle, turned as it is
/// held, as a set-in and a set-down read it ([`level_outline`]). Its bounds along its carriers' line ([`Load::as_held`])
/// are much larger where it lies across that line: a beam 2.7 m long and 51 mm wide, its carriers to either side of it,
/// is 2.4 by 1.4 m by its bounds, and is stopped by posts it would pass. What a carry began in is still read by the
/// bounds ([`step_way`]): a box right beside the load is on that list, and its carriers may drift there.
pub struct Meets {
    bounds: Load,
    /// The heights it spans, µm above its carriers' feet ([`Load::as_held`]).
    pub band: [i64; 2],
    /// Its corners off its middle, `[along, across]` its node. None where its bounds serve: held off level, or to a
    /// millimetre along its node or square to it.
    own: Option<[Xz; 4]>,
    /// How far any point of it may go from one look to the next, µm.
    step: i64,
}

impl Meets {
    pub fn of(load: &Load) -> R<Meets> {
        let (bounds, band) = load.as_held()?;
        let ([_, x, _, z], h) = (load.turn.parts(), load.half);
        let turned = |x: i64, z: i64| {
            let v = load.turn.rotate(Vec3::new(x, 0, z));
            v.map(|v| [v.x, v.z]).map_err(pose_refusal)
        };
        let level = x == 0 && z == 0;
        let own = if level && turned(h.x.max(h.z), 0)?.iter().all(|v| v.abs() >= 1_000) {
            Some([
                turned(h.x, h.z)?,
                turned(h.x, -h.z)?,
                turned(-h.x, -h.z)?,
                turned(-h.x, h.z)?,
            ])
        } else {
            None
        };
        // No further than it is wide: where it goes sideways, what one look leaves out the next has.
        let wide = 2 * h.x.min(h.z);
        let step = own.map_or(SWEEP_STEP, |_| wide.clamp(SWEEP_STEP / 5, SWEEP_STEP));
        Ok(Meets {
            bounds,
            band,
            own,
            step,
        })
    }

    /// Its outline with the ends of its node at `front` and `back`.
    pub fn at(&self, front: Xz, back: Xz) -> Quad {
        let Some(own) = self.own else {
            return outline(front, back, &self.bounds);
        };
        let middle = [(front[0] + back[0]) / 2, (front[1] + back[1]) / 2];
        let line = [front[0] - back[0], front[1] - back[1]];
        own.map(|p| Load::stand_at(middle, line, p))
    }

    /// In how many looks its way from `from` to `to` (each the ends of its node) is covered: at every [`SWEEP_STEP`] of
    /// either end, and for its own rectangle, whose corners reach beyond those ends, of any corner too.
    pub fn looks(&self, from: (Xz, Xz), to: (Xz, Xz)) -> i64 {
        let moved = |a: Xz, b: Xz| len([b[0] - a[0], b[1] - a[1]]);
        let ends = moved(from.0, to.0).max(moved(from.1, to.1));
        let far = match self.own {
            Some(_) => {
                let corners = self.at(from.0, from.1).into_iter().zip(self.at(to.0, to.1));
                corners.map(|(a, b)| moved(a, b)).fold(ends, i64::max)
            }
            None => ends,
        };
        far.div_euclid(self.step) + 1
    }
}

/// How far inside its four hand points a load's middle must lie on the plan for two opposed side holds to bear it
/// level ([`Load::side_holds`], #8446), µm.
pub const SIDE_SUPPORT: i64 = 50_000;

/// Whether the origin lies inside the convex outline round `points` on the plan, at least `margin` from each of its
/// edges (µm). Fewer than three points apart, or all in one line, enclose nothing.
fn inside_by(points: &[Xz], margin: i64) -> bool {
    let cross = |o: Xz, a: Xz, b: Xz| {
        i128::from(a[0] - o[0]) * i128::from(b[1] - o[1])
            - i128::from(a[1] - o[1]) * i128::from(b[0] - o[0])
    };
    let mut sorted = points.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() < 3 {
        return false;
    }
    // The outline round them, counter-clockwise (a monotone chain).
    let mut hull: Vec<Xz> = Vec::with_capacity(2 * sorted.len());
    for pass in 0..2 {
        let start = hull.len();
        let row: Vec<Xz> = match pass {
            0 => sorted.clone(),
            _ => sorted.iter().rev().copied().collect(),
        };
        for p in row {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    if hull.len() < 3 {
        return false;
    }
    (0..hull.len()).all(|i| {
        let (p, r) = (hull[i], hull[(i + 1) % hull.len()]);
        // The origin's distance inside this edge, times the edge's length.
        let inside = cross(p, r, [0, 0]);
        let edge = len([r[0] - p[0], r[1] - p[1]]);
        inside >= i128::from(margin) * i128::from(edge)
    })
}

/// A load that nobody holds must balance on its actual contacts. A fed load with a
/// hand still holding the other end only needs [`node_bears`]. At rest the centre
/// must lie inside the convex hull of all patches that touch at the same height.
/// A pair of supports may span it, but a shelf along one edge cannot (#9306).
pub fn borne_at_top(fixed: &Fixed, top: i64, q: Quad) -> bool {
    if top == 0 {
        return true;
    }
    let mut contacts = Vec::new();
    for i in fixed.near(bounds(&q)) {
        let [lo, hi] = fixed.heights[i];
        let f = &fixed.quads[i];
        if lo < hi && hi.abs_diff(top) <= RESTS_ON as u64 && overlap(&q, f) {
            contact_patch(&q, f, &mut contacts);
        }
    }
    let centre = [q[0][0].midpoint(q[2][0]), q[0][1].midpoint(q[2][1])];
    for p in &mut contacts {
        p[0] -= centre[0];
        p[1] -= centre[1];
    }
    // Intersections and the centre are rounded to whole micrometres. Keep
    // three micrometres inside so rounding cannot turn a tip into a rest.
    inside_by(&contacts, 3)
}

/// The intersection of two convex quads has only included corners and
/// crossings of edges as vertices. Collinear edges need just their corners.
fn contact_patch(a: &Quad, b: &Quad, out: &mut Vec<Xz>) {
    let diff = |a: Xz, b: Xz| [a[0] - b[0], a[1] - b[1]];
    let cross =
        |a: Xz, b: Xz| i128::from(a[0]) * i128::from(b[1]) - i128::from(a[1]) * i128::from(b[0]);
    let edges = |q: &Quad| [0, 1, 2, 3].map(|i| (q[i], diff(q[(i + 1) % 4], q[i])));
    for (inner, outer) in [(a, b), (b, a)] {
        for &p in inner {
            let sides = edges(outer).map(|(x, d)| cross(d, diff(p, x)));
            if sides.iter().all(|v| *v >= 0) || sides.iter().all(|v| *v <= 0) {
                out.push(p);
            }
        }
    }
    for (x, d) in edges(a) {
        for (y, e) in edges(b) {
            let den = cross(d, e);
            let delta = diff(y, x);
            let (u, v) = (cross(delta, e), cross(delta, d));
            let on = |n: i128| (den.min(0)..=den.max(0)).contains(&n);
            if den != 0 && on(u) && on(v) {
                let at = |i: usize| {
                    i128::from(d[i])
                        .checked_mul(u)
                        .map(|n| x[i] + (n / den) as i64)
                };
                if let (Some(x), Some(z)) = (at(0), at(1)) {
                    out.push([x, z]);
                }
            }
        }
    }
}

/// Whether two convex outlines overlap (separating axes on every edge of both); touching is not overlapping.
pub fn overlap(a: &Quad, b: &Quad) -> bool {
    for q in [a, b] {
        for i in 0..4 {
            let (p, r) = (q[i], q[(i + 1) % 4]);
            let axis = [i128::from(p[1] - r[1]), i128::from(r[0] - p[0])];
            let proj = |s: &Quad| {
                s.iter().fold((i128::MAX, i128::MIN), |(lo, hi), v| {
                    let d = axis[0] * i128::from(v[0]) + axis[1] * i128::from(v[1]);
                    (lo.min(d), hi.max(d))
                })
            };
            let ((a0, a1), (b0, b1)) = (proj(a), proj(b));
            if a1 <= b0 || b1 <= a0 {
                return false;
            }
        }
    }
    true
}

/// A level slide beginning inside a box may only separate from it.
/// A translated convex face covers its old footprint plus the strips
/// swept by outward-moving edges. The trailing strips include material
/// it is leaving. No box may enter the new area or touch the final
/// footprint in depth. Check both windings, without a contact allowance.
fn separating_slide(fixed: &Fixed, from: Quad, to: Quad, band: [i64; 2]) -> bool {
    let delta = |a: Xz, b: Xz| {
        [
            i128::from(a[0]) - i128::from(b[0]),
            i128::from(a[1]) - i128::from(b[1]),
        ]
    };
    let d = delta(to[0], from[0]);
    if (1..4).any(|i| delta(to[i], from[i]) != d) || fixed.hit_but(&to, band, &[]).is_some() {
        return false;
    }
    for i in 0..4 {
        let j = (i + 1) % 4;
        let [x, z] = delta(from[j], from[i]);
        let side = |[u, v]: [i128; 2]| (x * v - z * u).signum();
        let inside = side(delta(from[(i + 2) % 4], from[i]));
        if inside == 0
            || (side(d) == -inside
                && fixed
                    .hit_but(&[from[i], from[j], to[j], to[i]], band, &[])
                    .is_some())
        {
            return false;
        }
    }
    // Containment alone could still allow driving farther over a
    // small box before leaving it. On every separating axis the two
    // directed distances out are affine in time. If a shortest one is
    // shrinking at the start, their minimum can only decrease. Round
    // against accepting ambiguous comparisons between different axes.
    for k in fixed.near(bounds(&from)) {
        let [lo, hi] = fixed.heights[k];
        let f = &fixed.quads[k];
        if lo >= band[1] || hi <= band[0] || !overlap(&from, f) {
            continue;
        }
        let mut shrinking = i128::MAX;
        let mut other = i128::MAX;
        for q in [&from, f] {
            for i in 0..4 {
                let [x, z] = delta(q[(i + 1) % 4], q[i]);
                let project = |[u, v]: [i128; 2]| x * v - z * u;
                let speed = project(d);
                let span = |r: &Quad| {
                    let p = r.map(|v| project(delta(v, q[i])));
                    (*p.iter().min().unwrap(), *p.iter().max().unwrap())
                };
                let ((a, b), (c, e)) = (span(&from), span(f));
                let sq = x * x + z * z;
                let len = sq.isqrt();
                if len == 0 {
                    return false;
                }
                let upper = len + i128::from(len * len != sq);
                for (distance, rate) in [(b - c, speed), (e - a, -speed)] {
                    if rate < 0 {
                        shrinking = shrinking.min((distance + len - 1) / len);
                    } else {
                        other = other.min(distance / upper);
                    }
                }
            }
        }
        if shrinking >= other {
            return false;
        }
    }
    true
}

fn bounds(q: &Quad) -> [i64; 4] {
    q.iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, v| {
            [
                b[0].min(v[0]),
                b[1].min(v[1]),
                b[2].max(v[0]),
                b[3].max(v[1]),
            ]
        })
}

/// Preserve the surface used for body-height and overhead boxes. Only a box that
/// was below every such span needs a new reference height. A nearby higher floor
/// must never turn an existing lintel into a low support.
fn floor_band(y0: i64, y1: i64, levels: impl Iterator<Item = i64> + Clone) -> Option<[i64; 2]> {
    let above = |clearance| {
        levels
            .clone()
            .filter(|&y| y1 > y + clearance && y <= y0 + BODY_LOW * 1000)
            .max()
    };
    let floor = levels
        .clone()
        .find(|&y| y1 > y + BODY_LOW * 1000 && y0 < y + BODY_HIGH * 1000)
        .or_else(|| above(BODY_LOW * 1000))
        .or_else(|| above(0))?;
    Some([y0 - floor, y1 - floor])
}

/// The fixed geometry a carried board must not overlap, on its ground's plan (µm), indexed by 4 m cells: on the open
/// ground, the boxes above it and on the lowest floor of each building on it; on a floor, the boxes of its building
/// that rise above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixed {
    /// Shared with the copies of this geometry until one is written to: a ground's is read many times a tick and is
    /// large (#9440).
    boxes: Arc<FixedBoxes>,
    /// On a floor: the height in its frame (its building's, the same on every storey) its boxes are measured from, its
    /// own surface's; a reader standing at another height takes them from there ([`Fixed::seen_from`], #8766). None on
    /// the open ground, where each box is measured from the ground under it.
    level: Option<i64>,
    /// On a floor: its building's boxes that do not rise above [`Fixed::level`] (a storey below, a footing), each with
    /// its span from that level. No reader at that level meets them; one standing lower may.
    under: Vec<(Quad, [i64; 2])>,
}

/// The boxes of a [`Fixed`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixedBoxes {
    pub quads: Vec<Quad>,
    /// Each outline's height span above the floor or ground under it, µm (0.135 C7: a load carried over a low box
    /// passes it).
    pub heights: Vec<[i64; 2]>,
    cells: BoxGrid,
}

impl std::ops::Deref for Fixed {
    type Target = FixedBoxes;
    fn deref(&self) -> &FixedBoxes {
        &self.boxes
    }
}

/// Writing takes a copy of its own first, where the boxes are shared.
impl std::ops::DerefMut for Fixed {
    fn deref_mut(&mut self) -> &mut FixedBoxes {
        Arc::make_mut(&mut self.boxes)
    }
}

impl Fixed {
    /// The fixed geometry of `ground`, the one reading every check of a carry takes (#8766: its steps and turns, its
    /// set-down, the place beside, a lay-down). The open ground's: the boxes above it, each measured from the ground
    /// under it, and those on the lowest floor of each building standing on it. A floor's: its building's boxes, each
    /// measured from the floor's own surface, never from the building's origin, so on any storey a box is as high as
    /// it stands over that storey, and one that stands on another is not on this one. Readers whose carriers stand at
    /// another height of that building (a stair, the next storey) take it from there ([`Fixed::seen_from`]).
    ///
    /// The open ground's is kept between readings and only what has changed is read again (#9440, [`whole`]): the
    /// same boxes in the same order as [`Fixed::afresh`].
    pub fn of(tree: &Tree, ground: Id) -> Result<Fixed, String> {
        if let Some(fixed) = whole::read_already(tree, ground) {
            return Ok(fixed);
        }
        let fixed = whole::of(tree, ground).unwrap_or_else(|| Fixed::afresh(tree, ground))?;
        whole::keep_for_now(tree, ground, &fixed);
        Ok(fixed)
    }

    /// Runs `look`, in which [`Fixed::of`] reads each ground of `tree` once: a look at many places beside a load asks
    /// for the same ground at each, and to see that nothing of it changed is to go over every node on it (#10083).
    /// `tree` is borrowed all the while, so nothing can write to it. Another tree in it, a copy that is planned on, is
    /// read as ever.
    pub fn at_one_time<T>(tree: &Tree, look: impl FnOnce() -> T) -> T {
        whole::at_one_time(tree, look)
    }

    /// [`Fixed::of`] read whole from `tree`, nothing kept.
    pub fn afresh(tree: &Tree, ground: Id) -> Result<Fixed, String> {
        let gh = tree.handle(ground).ok_or("no such ground")?;
        // A node that is neither an open ground nor a floor has no ground of its own, so nothing on it is cut out of
        // a walk: it has no fixed geometry (0.135 C7: a carry over it is not stopped for want of a scene).
        let kind = plain(tree.node(gh).ok_or("no such ground")?.kind().as_str()).to_owned();
        if kind != GROUND && kind != FLOOR {
            return Ok(Fixed::new(Vec::new()));
        }
        let scene = Scene::of(tree, ground)?;
        if kind == FLOOR {
            // A floor's own surfaces come first in its scene (the treads up to a low one after them).
            let level = scene.surfaces.first().map_or(0, |s| s.y);
            let boxes = scene
                .solids
                .iter()
                .map(|s| (s.ring, [s.y0 - level, s.y1 - level]));
            return Ok(Fixed::on_floor(boxes, level));
        }
        // On the open ground a box is read against the ground's height under it (its terrain's, raised or sloped).
        let t = scene.terrain.as_ref();
        let mut quads: Vec<Quad> = Vec::new();
        let mut heights = Vec::new();
        for s in &scene.solids {
            if let Some((q, h)) = whole::over_ground(t, s) {
                quads.push(q);
                heights.push(h);
            }
        }
        // The lowest floor of each building: by parent, the floor whose frame stands lowest on the ground.
        let mut lowest: BTreeMap<Handle, (i64, Handle)> = BTreeMap::new();
        let mut stack = vec![gh];
        while let Some(h) = stack.pop() {
            let kids = tree.children(h).ok_or("a node that is gone")?;
            for &c in kids.iter() {
                // A thing being carried is nowhere on the ground: neither it nor a floor it holds is fixed geometry,
                // its own carriers' included (racks T9).
                if carried(tree, c) {
                    continue;
                }
                let n = tree.node(c).ok_or("a node that is gone")?;
                if plain(n.kind().as_str()) == FLOOR {
                    let y = xform_to(tree, c, gh)?.pos.y;
                    let e = lowest.entry(h).or_insert((y, c));
                    if y < e.0 {
                        *e = (y, c);
                    }
                } else {
                    stack.push(c);
                }
            }
        }
        for &(_, h) in lowest.values() {
            for (q, band) in whole::on_lowest(tree, gh, h, None)? {
                quads.push(q);
                heights.push(band);
            }
        }
        Ok(Fixed::with_heights(quads, heights))
    }

    /// The boxes of a floor whose own surface is `level` up in its frame, each with its span from there: those that
    /// rise above it are its outlines, the rest are kept for a reader standing lower ([`Fixed::seen_from`]).
    fn on_floor(boxes: impl Iterator<Item = (Quad, [i64; 2])>, level: i64) -> Fixed {
        let (over, under): (Vec<_>, Vec<_>) = boxes.partition(|(_, h)| h[1] > 0);
        let (quads, heights) = over.into_iter().unzip();
        Fixed {
            level: Some(level),
            under,
            ..Fixed::with_heights(quads, heights)
        }
    }

    /// The height its boxes are measured from, when it is a floor's: the floor's own surface in its building's frame.
    pub fn level(&self) -> Option<i64> {
        self.level
    }

    /// This geometry as carriers whose floor is `floor` up in its ground's frame meet it (their feet's height, µm): a
    /// floor's boxes each as high as it stands over their feet, and one that does not rise above them is none; so a
    /// crew that has walked up a stair of its building, or onto its next storey, reads the boxes there and not those
    /// it left below (#8766). Itself at its own level, and on the open ground, whose boxes follow the ground under
    /// them.
    pub fn seen_from(&self, floor: i64) -> std::borrow::Cow<'_, Fixed> {
        use std::borrow::Cow;
        match self.level {
            Some(level) if level != floor => {
                let d = level - floor;
                let all = (self.quads.iter().copied().zip(self.heights.iter().copied()))
                    .chain(self.under.iter().copied())
                    .map(|(q, [lo, hi])| (q, [lo.saturating_add(d), hi.saturating_add(d)]));
                Cow::Owned(Fixed::on_floor(all, floor))
            }
            _ => Cow::Borrowed(self),
        }
    }

    /// This geometry with more outlines on its ground, each with its height span measured as its own are (from the
    /// floor's own surface on a floor, [`Fixed::level`]): they are read from another height with them.
    pub fn with(&self, quads: &[Quad], heights: &[[i64; 2]]) -> Fixed {
        let mut all = self.clone();
        all.add(quads.iter().copied().zip(heights.iter().copied()));
        all
    }

    /// This geometry of `ground`, all but the boxes of `thing` on it: what is in the way of that thing itself as it goes
    /// into its place there or comes out of it (#9142). Another's with the same outline, over or under it, stays.
    pub fn without(&self, tree: &Tree, ground: Id, thing: Id) -> Result<Fixed, String> {
        let own = whole::own(tree, ground, self.level, thing)?;
        if own.is_empty() {
            return Ok(self.clone());
        }
        let others = |b: &(Quad, [i64; 2])| !own.contains(b);
        let boxes = self.quads.iter().copied().zip(self.heights.iter().copied());
        let (quads, heights) = boxes.filter(others).unzip();
        let under = self.under.iter().copied().filter(others).collect();
        Ok(Fixed {
            level: self.level,
            under,
            ..Fixed::with_heights(quads, heights)
        })
    }

    /// Outlines of any height.
    pub fn new(quads: Vec<Quad>) -> Fixed {
        let heights = vec![[i64::MIN, i64::MAX]; quads.len()];
        Fixed::with_heights(quads, heights)
    }

    /// Outlines, each with its height span above its floor (µm).
    pub fn with_heights(quads: Vec<Quad>, heights: Vec<[i64; 2]>) -> Fixed {
        let mut all = Fixed {
            boxes: Arc::default(),
            level: None,
            under: Vec::new(),
        };
        all.add(quads.into_iter().zip(heights));
        all
    }

    /// More outlines, last. With none, what is shared stays shared.
    fn add(&mut self, more: impl Iterator<Item = (Quad, [i64; 2])>) {
        let mut more = more.peekable();
        if more.peek().is_none() {
            return;
        }
        let FixedBoxes {
            quads,
            heights,
            cells,
        } = &mut **self;
        for (q, height) in more {
            cells.enter(quads.len() as u32, bounds(&q));
            quads.push(q);
            heights.push(height);
        }
    }

    /// The same clearance rule while choosing an aside and while
    /// rechecking its remaining sweep before the next sample.
    fn slide_clear(&self, material: Quad, band: [i64; 2]) -> impl Fn(&Quad) -> bool + '_ {
        // A shelf already touching within RESTS_ON may be slid off at
        // constant height. Keep checking every other solid, even a second
        // box with the same footprint but a different height.
        let touching = self
            .near(bounds(&material))
            .into_iter()
            .filter(|&k| {
                let [lo, hi] = self.heights[k];
                lo < band[1]
                    && hi > band[0]
                    && hi.abs_diff(band[0]) <= RESTS_ON as u64
                    && overlap(&material, &self.quads[k])
            })
            .collect::<BTreeSet<_>>();
        move |q: &Quad| {
            if touching.is_empty() {
                self.hit_but(q, band, &[]).is_none()
            } else {
                self.near(bounds(q)).into_iter().all(|k| {
                    let [lo, hi] = self.heights[k];
                    touching.contains(&k)
                        || lo >= band[1]
                        || hi <= band[0]
                        || !overlap(q, &self.quads[k])
                })
            }
        }
    }

    /// The first fixed outline `q` overlaps that a walking body meets (a height span within [`BODY_LOW`] to
    /// [`BODY_HIGH`] of its floor), if any.
    pub fn hit(&self, q: &Quad) -> Option<&Quad> {
        self.hit_but(q, [BODY_LOW * 1000, BODY_HIGH * 1000], &[])
    }

    /// The first fixed outline `q` overlaps whose height span meets `band` (µm above the floor)
    /// and that is not one of `but`, if any (0.135 C7).
    pub fn hit_but(&self, q: &Quad, band: [i64; 2], but: &[Quad]) -> Option<&Quad> {
        self.hit_span(q, band, but).map(|(f, _)| f)
    }

    /// [`Fixed::hit_but`] with the heights of the outline met (µm above the floor): what a refusal says was compared.
    pub fn hit_span(&self, q: &Quad, band: [i64; 2], but: &[Quad]) -> Option<(&Quad, [i64; 2])> {
        let b = bounds(q);
        // Reuse the cell query's bounds when two successive edges already
        // supply both axes of the overlap test. An interval that only touches
        // separates too. Read each fixed outline as it stands on this call.
        let axes = |p: &Quad| {
            (p[0][0] == p[1][0] && p[1][1] == p[2][1]) || (p[0][1] == p[1][1] && p[1][0] == p[2][0])
        };
        let aligned = axes(q);
        let meets_plan = |f: &Quad| {
            if aligned || axes(f) {
                let a = bounds(f);
                if a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1] {
                    return false;
                }
            }
            overlap(q, f)
        };
        let k = self.cells.first(b, |k| {
            let f = &self.quads[k as usize];
            let [lo, hi] = self.heights[k as usize];
            if lo >= band[1] || hi <= band[0] {
                return false;
            }
            let hit = meets_plan(f);
            #[cfg(test)]
            assert_eq!(hit, overlap(q, f));
            hit && !but.contains(f)
        })?;
        Some((&self.quads[k as usize], self.heights[k as usize]))
    }

    /// Every fixed outline `q` overlaps, each once.
    pub fn hits(&self, q: &Quad) -> Vec<Quad> {
        let mut out: Vec<Quad> = Vec::new();
        for k in self.near(bounds(q)) {
            let f = &self.quads[k];
            if overlap(q, f) && !out.contains(f) {
                out.push(*f);
            }
        }
        out
    }

    /// All material indexed in cells touched by a closed rectangle, in encounter order.
    /// Reading the box bounds avoids enumerating every cell of a long, diagonal journey.
    pub fn in_cells(&self, area: [i64; 4]) -> impl Iterator<Item = (Quad, [i64; 2])> + '_ {
        let cells = area.map(|x| x.div_euclid(CELL));
        self.quads
            .iter()
            .copied()
            .zip(self.heights.iter().copied())
            .filter(move |(q, _)| {
                let b = bounds(q).map(|x| x.div_euclid(CELL));
                (0..2).all(|i| b[i] <= cells[i + 2] && cells[i] <= b[i + 2])
            })
    }

    /// The outlines that may meet the box `b` (`[x0, z0, x1, z1]`, µm: each one's own box does), with their heights, in
    /// their order.
    pub fn boxes_in(&self, b: [i64; 4]) -> Vec<(Quad, [i64; 2])> {
        (self.near(b).into_iter())
            .map(|k| (self.quads[k], self.heights[k]))
            .filter(|(q, _)| crate::ground::scene::meets(bounds(q), b))
            .collect()
    }

    /// The indices of the outlines indexed in the cells that meet the box `b`, each once.
    fn near(&self, b: [i64; 4]) -> BTreeSet<usize> {
        self.cells.near(b)
    }

    /// Whether this is the very reading `other` is, with nothing read anew between them.
    pub fn same_reading(&self, other: &Fixed) -> bool {
        Arc::ptr_eq(&self.boxes, &other.boxes)
    }

    /// The outlines within about `far` of `q` with their heights, in an order of their own: two readings that give the
    /// same have the same standing there (#10083).
    pub fn about(&self, q: &Quad, far: i64) -> Vec<(Quad, [i64; 2])> {
        let [x0, z0, x1, z1] = bounds(q);
        let [x0, z0, x1, z1] = [x0 - far, z0 - far, x1 + far, z1 + far];
        let near = self.near([x0, z0, x1, z1]);
        // Those under its floor too: a crew that stands lower meets them ([`Fixed::seen_from`]).
        let under = self.under.iter().copied().filter(|(q, _)| {
            let [a0, c0, a1, c1] = bounds(q);
            a0 <= x1 && a1 >= x0 && c0 <= z1 && c1 >= z0
        });
        let mut all: Vec<_> = (near.into_iter())
            .map(|k| (self.quads[k], self.heights[k]))
            .chain(under)
            .collect();
        all.sort_unstable();
        all
    }

    /// The fixed outlines a walking body meets that meet the box `b` (`[x0, z0, x1, z1]`, µm), each once: for
    /// drawing, and B9's checks.
    pub fn within(&self, b: [i64; 4]) -> Vec<&Quad> {
        let body = |k: &usize| {
            let [lo, hi] = self.heights[*k];
            lo < BODY_HIGH * 1000 && hi > BODY_LOW * 1000
        };
        self.near(b)
            .into_iter()
            .filter(body)
            .map(|k| &self.quads[k])
            .collect()
    }
}

/// The point `along` µm from the start of the polyline `path` (its end beyond it).
fn at(path: &[Xz], along: i64) -> Xz {
    let mut left = along;
    for w in path.windows(2) {
        let l = len([w[1][0] - w[0][0], w[1][1] - w[0][1]]);
        if left <= l {
            let d = scale([w[1][0] - w[0][0], w[1][1] - w[0][1]], left, l);
            return [w[0][0] + d[0], w[0][1] + d[1]];
        }
        left -= l;
    }
    *path.last().unwrap_or(&[0, 0])
}

/// Where the follower is on the trail when the leader is `along` µm from its start: the point behind it, on the
/// path, [`SPAN`] away (to within a millimetre).
fn trail(path: &[Xz], along: i64, span: i64) -> Xz {
    let lead = at(path, along);
    let (mut lo, mut hi) = (0, along);
    while hi - lo > 1_000 {
        let mid = (lo + hi) / 2;
        let p = at(path, mid);
        if len([lead[0] - p[0], lead[1] - p[1]]) > span {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(path, lo)
}

/// Sweeps the board along `path` (the open ground's plan, µm), the follower starting at its first point and the leader
/// [`SPAN`] along it, the leader walking on to its end and the follower keeping to its trail. Refused before the lift
/// as `carry-board-clips` at the first pose whose board overlaps fixed geometry: how far along, and where.
pub fn sweep(path: &[Xz], fixed: &Fixed) -> R<u64> {
    sweep_load(path, fixed, &Load::board(), SPAN)
}

/// What a refusal says of a load that meets a fixed box (#8885): the load's outline and the heights it spans as it
/// is carried, the box and its heights, each as they were compared and nothing else. A box of every height (one with
/// no heights given) is said so.
fn met_words(what: &str, q: &Quad, held: [i64; 2], f: &Quad, span: [i64; 2]) -> String {
    format!(
        "the {what} between ({}, {}) and ({}, {}) mm, from {} to {} mm above the floor, meets the box at ({}, {}) mm, {}",
        q[0][0] / 1000,
        q[0][1] / 1000,
        q[2][0] / 1000,
        q[2][1] / 1000,
        held[0] / 1000,
        held[1] / 1000,
        f[0][0] / 1000,
        f[0][1] / 1000,
        span_words(span)
    )
}

/// A box's heights in words, mm above the floor; one with no heights given spans all of them.
fn span_words([lo, hi]: [i64; 2]) -> String {
    if lo == i64::MIN || hi == i64::MAX {
        "of every height".to_owned()
    } else {
        format!("from {} to {} mm above the floor", lo / 1000, hi / 1000)
    }
}

/// Where a sweep's load first met a fixed box: how far along the route, its outline there and the heights it spans
/// as it is carried, the box and its heights.
struct Met {
    along: i64,
    load: Quad,
    held: [i64; 2],
    fixed: Quad,
    span: [i64; 2],
}

/// [`sweep`] for `load`, its carriers `span` µm apart (0.135 C2), as it is carried ([`Load::as_held`]).
pub fn sweep_load(path: &[Xz], fixed: &Fixed, load: &Load, span: i64) -> R<u64> {
    sweep_met(path, fixed, load, span)?.map_err(|m| Refusal {
        name: "carry-board-clips",
        detail: format!(
            "{} mm along the route, {}",
            m.along / 1000,
            met_words("load", &m.load, m.held, &m.fixed, m.span)
        ),
    })
}

/// [`sweep_load`], its first meeting as what was compared ([`Met`]) for the caller to say.
fn sweep_met(path: &[Xz], fixed: &Fixed, load: &Load, span: i64) -> R<Result<u64, Met>> {
    // #8885: the shape as it is carried, its own rectangle on the plan and the heights from its foot to its top,
    // joined with a walking body's: every box a body meets stops it as before, and so does a lintel over a body's
    // head that the load reaches, or a low box its foot does.
    let (plan, held) = load.as_held()?;
    let band = [held[0].min(BODY_LOW * 1000), held[1].max(BODY_HIGH * 1000)];
    let total: i64 = path
        .windows(2)
        .map(|w| len([w[1][0] - w[0][0], w[1][1] - w[0][1]]))
        .sum();
    if total < span {
        return refuse("carry-route-too-short", format!("{total} µm"));
    }
    let mut poses = 0;
    let mut along = span;
    loop {
        let lead = at(path, along);
        let q = outline(lead, trail(path, along, span), &plan);
        if let Some((f, span_of)) = fixed.hit_span(&q, band, &[]) {
            return Ok(Err(Met {
                along: along - span,
                load: q,
                held,
                fixed: *f,
                span: span_of,
            }));
        }
        poses += 1;
        if along >= total {
            return Ok(Ok(poses));
        }
        along = (along + SWEEP_STEP).min(total);
    }
}

/// Whether `load` may be carried from carriers at `from` to carriers at `to` (each `(front, back)` on the open ground's
/// plan, µm) without meeting fixed geometry (0.135 C7): its outline between them at every [`SWEEP_STEP`] of either
/// end on the way, both ends moving together, clear of `fixed` but the outlines in `but` and those wholly above or
/// below it, as it is held ([`Meets`], [`Load::as_held`]); else `carry-load-blocked`, naming where.
pub fn way(fixed: &Fixed, load: &Load, from: (Xz, Xz), to: (Xz, Xz), but: &[Quad]) -> R<()> {
    let own = Meets::of(load)?;
    let band = own.band;
    let n = own.looks(from, to);
    let between = |a: Xz, b: Xz, k: i64| {
        let d = scale([b[0] - a[0], b[1] - a[1]], k, n);
        [a[0] + d[0], a[1] + d[1]]
    };
    for k in 1..=n {
        let q = own.at(between(from.0, to.0, k), between(from.1, to.1, k));
        if let Some((f, span)) = fixed.hit_span(&q, band, but) {
            return refuse("carry-load-blocked", met_words("load", &q, band, f, span));
        }
    }
    Ok(())
}

/// The outline on the plan of `load`'s own material with its carry's node at `(p, q)` (its position and turn on its
/// ground, µm), when it lies level there and is turned only about the vertical (the node's turn, and that turn with
/// the load's own on it, are both yaws): the rectangle of its length and width as the two turns leave it on its
/// ground, about its middle over the node. A yaw-held load keeps its original rectangle: bounding it in the crew
/// frame first and then turning that box would enlarge the occupied material when the two representations
/// counter-rotate (a load held from opposite sides, off its ends, lies across its carriers' line). None for a node or
/// a load turned off level, whose outline each reader bounds.
fn level_outline(load: &Load, (p, q): (Vec3, Quat)) -> R<Option<Quad>> {
    let material = q.then(load.turn).map_err(pose_refusal)?;
    let [_, qx, _, qz] = q.parts();
    let [_, mx, _, mz] = material.parts();
    if qx != 0 || qz != 0 || mx != 0 || mz != 0 {
        return Ok(None);
    }
    let corner = |x: i64, z: i64| -> R<Xz> {
        let v = material
            .rotate(Vec3::new(x * load.half.x, 0, z * load.half.z))
            .map_err(pose_refusal)?;
        let v = p.plus(v).map_err(pose_refusal)?;
        Ok([v.x, v.z])
    };
    Ok(Some([
        corner(1, 1)?,
        corner(1, -1)?,
        corner(-1, -1)?,
        corner(-1, 1)?,
    ]))
}

/// The outline on the plan of `load` at rest under its carry's node at `(p, q)` (its position and turn on its
/// ground, µm: a set-down rests its middle under the node, turned as it is held, [`Load::resting`]): the material
/// that a box under it can bear up ([`rest_top`], #8569). A load lying level, turned only about the vertical, has
/// its own rectangle on its ground, the one [`outline_at`] takes it to occupy, whichever way its carriers' line runs
/// under it; one turned off level keeps the bounds of its turned corners along the node's turn ([`Load::as_held`]).
pub fn resting_outline(load: &Load, (p, q): (Vec3, Quat)) -> R<Quad> {
    if let Some(own) = level_outline(load, (p, q))? {
        return Ok(own);
    }
    let (plan, _) = load.as_held()?;
    let d = q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose_refusal)?;
    let h = scale([d.x, d.z], 1_000_000, len([d.x, d.z]));
    let (front, back) = ([p.x + h[0], p.z + h[1]], [p.x - h[0], p.z - h[1]]);
    Ok(outline(front, back, &plan))
}

/// `load`'s outline on the plan with its carry's node at `node` (its position and turn on its ground, µm), and the
/// heights it spans above `floor` (its carriers' feet, µm in the ground's frame): what it takes up as it is held
/// about its middle, on a set-in's track as on a carry. Yaw-held material uses its composed orientation directly;
/// tilted material retains the conservative held-frame bounds ([`Load::held_half`]).
pub fn outline_at(load: &Load, (p, q): (Vec3, Quat), floor: i64) -> R<(Quad, [i64; 2])> {
    if let Some(own) = level_outline(load, (p, q))? {
        let middle = p.y + load.above - floor;
        return Ok((own, [middle - load.half.y, middle + load.half.y]));
    }
    let e = load.held_half()?;
    let u = q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose_refusal)?;
    if u.x == 0 && u.z == 0 {
        return refuse(
            "part-pose",
            "a load held on end has no outline along the ground",
        );
    }
    let plan = Load {
        half_length: e.x,
        half_width: e.z,
        ..*load
    };
    let middle = p.y + load.above - floor;
    Ok((
        outline([p.x + u.x, p.z + u.z], [p.x - u.x, p.z - u.z], &plan),
        [middle - e.y, middle + e.y],
    ))
}

/// Whether `load` may rise from where it lies, its carry's node at `from`, straight up to `to` (its place on the
/// plan and its turn kept, [`Carry::straight_up`]; both on its ground, µm) past `fixed`, read as its carriers at
/// `floor` meet it (their feet's height, [`Fixed::seen_from`]): its own outline, every height it passes from its
/// lowest side at rest to its top as it is held, against every box, low ones too. A box is judged by its heights,
/// never by its outline: whatever reaches into the heights above the load's top at rest stops it, and one that only
/// stands within its heights at rest (one it lies against) it may leave, as a carry's first step may
/// ([`Carry::began_in`]); one it only touches (what it rests on) it does not meet. `fixed` is read without the load
/// itself, whose own box is not in its way. Else `carry-load-blocked`, naming the box (#8446: the whole rise is
/// judged before the load changes hands).
pub fn rise_way(
    fixed: &Fixed,
    load: &Load,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    floor: i64,
) -> R<()> {
    let (q, rest) = outline_at(load, from, floor)?;
    let (_, top) = outline_at(load, to, floor)?;
    let band = [rest[0].min(top[0]), rest[1].max(top[1])];
    let stops = |k: &usize| {
        let [lo, hi] = fixed.heights[*k];
        let over = rest[1] < band[1] && lo < band[1] && hi > rest[1];
        let under = hi <= rest[0] && hi > band[0];
        (over || under) && overlap(&q, &fixed.quads[*k])
    };
    match fixed.near(bounds(&q)).into_iter().find(stops) {
        Some(k) => refuse(
            "carry-load-blocked",
            format!(
                "lifted straight up from {} mm to {} mm above its carriers' floor, the load meets the box at ({}, {}) \
                 mm; next: clear what is over it",
                band[0] / 1000,
                band[1] / 1000,
                fixed.quads[k][0][0] / 1000,
                fixed.quads[k][0][1] / 1000
            ),
        ),
        None => Ok(()),
    }
}

/// Whether `load` may be lifted from where it lies, its carry's node at `from`, into its carriers' hands, its node
/// at `to` (#8885: any lift, a tall load's above all), past `fixed` read as its carriers at `floor` meet it: its
/// outline as it is carried against every box that reaches into the heights between its top at rest and its top as
/// carried. A box it already meets where it lies (one it stands against, its own) is not counted: the rise brings it
/// into nothing new there, and its first step may leave it ([`Carry::began_in`]). One outline, once per lift. Else
/// `carry-load-blocked` with the heights compared, the load's as carried and the box's, and the next
/// ([`lift_advice`]): where its two carriers stand to lift it from where it lies, else to clear what is in its way.
/// The words fit [`LIFT_WORDS_MOST`]: when they would not, the box's clause goes first.
pub fn lift_way(
    fixed: &Fixed,
    load: &Load,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    floor: i64,
) -> R<()> {
    let Some((k, top)) = lift_meets(fixed, load, from, to, floor, 0)? else {
        return Ok(());
    };
    refuse(
        "carry-load-blocked",
        lift_words(fixed, k, top, lift_advice(fixed, load, from, floor)),
    )
}

/// [`lift_way`]'s words for the box `k` of `fixed` met, the load's heights as carried `top` (µm above the floor), and
/// the places [`lift_advice`] found. Advice that could not be worked out (`Err`) is the plain next: it never replaces
/// the refusal (#8961). Within [`LIFT_WORDS_MOST`]: when the whole would not be, the box's clause goes first.
fn lift_words(fixed: &Fixed, k: usize, top: [i64; 2], advice: R<Option<[Xz; 2]>>) -> String {
    let next = match advice {
        Ok(Some([back, front])) => format!(
            "lift it where it lies, front at ({}, {}) mm, back at ({}, {}) mm",
            front[0] / 1000,
            front[1] / 1000,
            back[0] / 1000,
            back[1] / 1000
        ),
        _ => "clear what is in its way".to_owned(),
    };
    let reach = format!(
        "lifted, it reaches from {} to {} mm above the floor",
        top[0] / 1000,
        top[1] / 1000
    );
    let words = format!(
        "{reach}; the box at ({}, {}) mm is {}; next: {next}",
        fixed.quads[k][0][0] / 1000,
        fixed.quads[k][0][1] / 1000,
        span_words(fixed.heights[k])
    );
    if words.len() > LIFT_WORDS_MOST {
        format!("{reach}; next: {next}")
    } else {
        words
    }
}

/// The most bytes of [`lift_way`]'s words, so the whole refusal fits an answer's detail
/// (`replica::intents::DETAIL_MOST`, 240): what is left of it after the thing's short id and `: ` that worldd puts
/// first (`ff:` and a counter of up to 20 digits, 25 bytes).
pub const LIFT_WORDS_MOST: usize = 240 - 25;

/// How much a lift [`lift_way`] advises is grown on the plan each way when it is judged, µm: a holder this near its
/// place stands on it ([`crate::spots::ARRIVED`]), so carriers who arrive that far off the places it names bring the
/// load at most that far off too, and a lift clear by a hair is not advised and then refused again in the same words.
pub const LIFT_ADVICE_MARGIN: i64 = crate::spots::ARRIVED;

/// Where the back and the front carrier of `load` stand on the plan (µm) to lift it from where it lies, its carry's
/// node at `from`, when that is worth saying (#8961: carriers off its line bring it between them, onto what is beside
/// it): at [`Load::places`] along it, each where a standing body keeps its ground clear of `fixed` (the octagon
/// within [`END_CLEAR`]'s disc, in a walking body's heights: no post or wall where it would stand), and the load lifted from there, grown by
/// [`LIFT_ADVICE_MARGIN`], meeting nothing. None otherwise. Only the boxes are read, not the ground under the places.
fn lift_advice(fixed: &Fixed, load: &Load, from: (Vec3, Quat), floor: i64) -> R<Option<[Xz; 2]>> {
    let Some([back, front]) = lift_stations(load, from)? else {
        return Ok(None);
    };
    // The ground a standing body keeps from a box ([`END_CLEAR`]: a standard body's radius and the walk's margin), as
    // the regular octagon within that disc, its corners on it at 22.5° and every 45° after: as three quads, a middle
    // band and a cap either side of it. Nearer than its sides (0.92 of the disc) there is no box, so none within a
    // body's own radius either.
    let (c, n) = (END_CLEAR * 924 / 1000, END_CLEAR * 383 / 1000);
    let body = |p: Xz| -> [Quad; 3] {
        let v = [
            [c, n],
            [n, c],
            [-n, c],
            [-c, n],
            [-c, -n],
            [-n, -c],
            [n, -c],
            [c, -n],
        ]
        .map(|d| [p[0] + d[0], p[1] + d[1]]);
        [
            [v[0], v[1], v[2], v[3]],
            [v[0], v[3], v[4], v[7]],
            [v[4], v[5], v[6], v[7]],
        ]
    };
    if [back, front]
        .into_iter()
        .flat_map(body)
        .any(|q| fixed.hit(&q).is_some())
    {
        return Ok(None);
    }
    let there = Carry::pose_at(
        Vec3::new(front[0], floor, front[1]),
        Vec3::new(back[0], floor, back[1]),
        load.carried,
    )?;
    Ok(
        lift_meets(fixed, load, from, there, floor, LIFT_ADVICE_MARGIN)?
            .is_none()
            .then_some([back, front]),
    )
}

/// [`lift_way`]'s judgement: the first box of `fixed` the load lifted from `from` to `to` newly meets, its outline
/// there grown by `grow` each way on the plan (µm), and its heights as carried there (µm above `floor`), or None.
fn lift_meets(
    fixed: &Fixed,
    load: &Load,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    floor: i64,
    grow: i64,
) -> R<Option<(usize, [i64; 2])>> {
    let (q, top) = outline_at(load, to, floor)?;
    let q = grown(&q, grow);
    // A load lying at a pose with no outline along the ground is in nothing by that measure.
    let lies = outline_at(load, from, floor).ok();
    let rest_top = lies.map_or(top[0], |(_, rest)| rest[1]);
    if top[1] <= rest_top {
        return Ok(None);
    }
    let stops = |k: &usize| {
        let [lo, hi] = fixed.heights[*k];
        let f = &fixed.quads[*k];
        let began = lies.is_some_and(|(at, rest)| lo < rest[1] && hi > rest[0] && overlap(&at, f));
        lo < top[1] && hi > rest_top && !began && overlap(&q, f)
    };
    Ok(fixed
        .near(bounds(&q))
        .into_iter()
        .find(stops)
        .map(|k| (k, top)))
}

/// The rectangle `q` (its corners in order round it) grown by `by` µm each way along its own two sides.
fn grown(q: &Quad, by: i64) -> Quad {
    if by == 0 {
        return *q;
    }
    let side = |a: Xz, b: Xz| {
        let d = [b[0] - a[0], b[1] - a[1]];
        scale(d, by, len(d).max(1))
    };
    let (u, v) = (side(q[0], q[1]), side(q[0], q[3]));
    let c = [
        (q[0][0] + q[1][0] + q[2][0] + q[3][0]) / 4,
        (q[0][1] + q[1][1] + q[2][1] + q[3][1]) / 4,
    ];
    let dot =
        |a: Xz, b: Xz| i128::from(a[0]) * i128::from(b[0]) + i128::from(a[1]) * i128::from(b[1]);
    q.map(|p| {
        let d = [p[0] - c[0], p[1] - c[1]];
        let (su, sv) = (dot(d, u).signum() as i64, dot(d, v).signum() as i64);
        [p[0] + su * u[0] + sv * v[0], p[1] + su * u[1] + sv * v[1]]
    })
}

/// Where the back and the front carrier of `load` stand on the plan (µm) to lift it from where it lies, its carry's
/// node at `from`: along the node's +x (from the back toward the front), at [`Load::places`] from its middle. None
/// when that axis is upright, with no line on the plan.
fn lift_stations(load: &Load, from: (Vec3, Quat)) -> R<Option<[Xz; 2]>> {
    let x = from
        .1
        .rotate(Vec3::new(1_000_000, 0, 0))
        .map_err(pose_refusal)?;
    let a = [x.x, x.z];
    if 2 * len(a) < 1_000_000 {
        return Ok(None);
    }
    let middle = [from.0.x, from.0.z];
    let [b, f] = load.places();
    Ok(Some([
        Load::stand_at(middle, a, [b, 0]),
        Load::stand_at(middle, a, [f, 0]),
    ]))
}

/// Whether `load` may go from its node at `from` to its node at `to` (position in a straight line, turn blended, as
/// [`between`] has it) without meeting fixed geometry: its outline at every [`SWEEP_STEP`] of the way, at the height
/// it has there, against every box of `fixed` it does not pass over or under; touching is not meeting (a part slides
/// on the top of the one it will rest on). Else `part.way-blocked`, naming where and what.
pub fn node_way(
    fixed: &Fixed,
    load: &Load,
    floor: i64,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
) -> R<()> {
    // #8784: read from its carriers' height, as a step and a set-down read it.
    let fixed = &*fixed.seen_from(floor);
    let d = |a: i64, b: i64| i128::from(a - b).pow(2);
    let far = (d(from.0.x, to.0.x) + d(from.0.y, to.0.y) + d(from.0.z, to.0.z)).isqrt();
    // A turn moves its ends: counted as a quarter circle of its half length at most.
    let swing = if from.1 == to.1 {
        0
    } else {
        i128::from(load.half_length) * 2
    };
    let n = i64::try_from((far + swing) / i128::from(SWEEP_STEP) + 1).unwrap_or(i64::MAX);
    // Equal turns stay equal throughout `between`. For a level load the rotated corners
    // have zero rise, so keep their offsets and do the same checked additions at each sample.
    let offsets = if from.1 == to.1 {
        level_outline(load, (Vec3::ZERO, from.1))?
    } else {
        None
    };
    for k in 0..=n {
        let at = between(from, to, (0, n), k)?;
        let (q, band) = if let Some(corners) = &offsets {
            let mut quad = *corners;
            for v in &mut quad {
                let p = at.0.plus(Vec3::new(v[0], 0, v[1])).map_err(pose_refusal)?;
                *v = [p.x, p.z];
            }
            let middle = at.0.y + load.above - floor;
            (quad, [middle - load.half.y, middle + load.half.y])
        } else {
            outline_at(load, at, floor)?
        };
        #[cfg(test)]
        assert_eq!((q, band), outline_at(load, at, floor)?);
        if let Some(f) = fixed.hit_but(&q, band, &[]) {
            return refuse(
                "part.way-blocked",
                format!(
                    "at ({}, {}) mm, {} mm up, it meets the box at ({}, {}) mm",
                    at.0.x / 1000,
                    at.0.z / 1000,
                    band[0] / 1000,
                    f[0][0] / 1000,
                    f[0][1] / 1000
                ),
            );
        }
    }
    Ok(())
}

/// How far a load's underside may be from the top of a box and still rest on it, µm: within a millimetre (a joist on
/// the beam it slides over, [`node_bears`]); a load that far into a box from above is on it, not in it ([`depth_in`]).
pub const RESTS_ON: i64 = 1_000;
/// A set-down refused before motion because the load would tip at this spot.
pub const UNBALANCED: &str = "carry.unbalanced";

/// Whether `load`, its carry's node at `node`, rests on a fixed box: one under its outline whose top is where its
/// underside is, within [`RESTS_ON`] (a joist on the beam it slides over).
pub fn node_bears(fixed: &Fixed, load: &Load, floor: i64, node: (Vec3, Quat)) -> R<bool> {
    let (q, band) = outline_at(load, node, floor)?;
    Ok(fixed.near(bounds(&q)).into_iter().any(|k| {
        let [lo, hi] = fixed.heights[k];
        lo < hi && (hi - band[0]).abs() <= RESTS_ON && overlap(&q, &fixed.quads[k])
    }))
}

/// One step of a carry (0.135 C7): [`way`] from carriers at `from` to `to`, passing the outlines in `but`, which then
/// keeps only those the load still meets at `to`: what it began in is passed only until it is clear of it, and never
/// gone deeper into ([`no_deeper`], [`Carry::step`]).
pub fn step_way(
    fixed: &Fixed,
    load: &Load,
    from: (Xz, Xz),
    to: (Xz, Xz),
    but: &mut Vec<Quad>,
) -> R<()> {
    way(fixed, load, from, to, but)?;
    let (plan, _) = load.as_held()?;
    let now = fixed.hits(&outline(to.0, to.1, &plan));
    but.retain(|q| now.contains(q));
    Ok(())
}

/// How deep `load` is in the fixed box `f`, its carry's node at `node` (µm), in three dimensions: how far it would
/// have to move to be clear of it, the least, across any edge of the box or of the load on the plan, of how far the
/// load's own outline there (the corners of its bounds turned as it is held, about its middle over the node, which its
/// held outline bounds, [`outline_at`]) must go either way along it to clear the box, and up, how far the heights the
/// load spans as it is carried ([`Load::as_held`], the heights [`way`] reads) must go up or down to clear the box's,
/// less [`RESTS_ON`] (a load on a box's top is on it, not in it); 0 when they are apart or touch. A box that runs
/// through the load is as deep as the way out is far, not as the load is thick. The deepest of the boxes of `fixed`
/// with that outline (#5733).
pub fn depth_in(fixed: &Fixed, load: &Load, (p, q): (Vec3, Quat), f: &Quad) -> R<i64> {
    let (_, band) = load.as_held()?;
    let o = q.then(load.turn).map_err(pose_refusal)?;
    let h = load.half;
    let mut points = [[0; 2]; 8];
    for (k, c) in points.iter_mut().enumerate() {
        let s = |b: usize, v: i64| if k & b == 0 { v } else { -v };
        let v = o
            .rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
            .map_err(pose_refusal)?;
        *c = [p.x + v.x, p.z + v.z];
    }
    // Its outline's edges lie along its three sides as turned, seen from above; the box's along its own.
    let mut axes = Vec::with_capacity(7);
    for v in [
        Vec3::new(h.x, 0, 0),
        Vec3::new(0, h.y, 0),
        Vec3::new(0, 0, h.z),
    ] {
        let d = o.rotate(v).map_err(pose_refusal)?;
        axes.push([-i128::from(d.z), i128::from(d.x)]);
    }
    for i in 0..4 {
        let (a, b) = (f[i], f[(i + 1) % 4]);
        axes.push([i128::from(a[1] - b[1]), i128::from(b[0] - a[0])]);
    }
    let mut deepest = 0;
    for k in fixed.near(bounds(f)) {
        let [lo, hi] = fixed.heights[k];
        if fixed.quads[k] != *f || lo >= band[1] || hi <= band[0] {
            continue;
        }
        // Up: how far the load must go up or down to clear the box, but what a load resting on its top (or a box on the
        // load's) has; a box with no heights given spans all of them.
        let up = band[1].saturating_sub(lo).min(hi.saturating_sub(band[0])) - RESTS_ON;
        let mut least = i128::from(up.max(0));
        for a in &axes {
            let l = (a[0] * a[0] + a[1] * a[1]).isqrt();
            if l == 0 {
                continue;
            }
            let shadow = |s: &[Xz]| {
                s.iter().fold((i128::MAX, i128::MIN), |(lo, hi), v| {
                    let d = a[0] * i128::from(v[0]) + a[1] * i128::from(v[1]);
                    (lo.min(d), hi.max(d))
                })
            };
            let ((a0, a1), (b0, b1)) = (shadow(&points), shadow(f));
            least = least.min((a1 - b0).min(b1 - a0).max(0) / l);
        }
        deepest = deepest.max(i64::try_from(least).unwrap_or(i64::MAX));
    }
    Ok(deepest)
}

/// How much deeper than it began a taken load may go into a box it began in, µm: none. A take keeps its part where it
/// rested (it goes straight up and its carriers reach) and holds it there off them (#6152, [`Carry::held`]), so it
/// moves only by its carriers' common motion. Measured from the depth the carry began at, never step by step.
pub const DRIFT_SLACK: i64 = 0;

/// How much deeper than it began a load its carriers hold at their middle may go (a lift's, an unseat's: no
/// [`Carry::held`]), µm: it follows their middle, so their drift of a few millimetres moves it (#5733).
pub const CENTRED_SLACK: i64 = 5_000;

/// Whether `load`, its carry's node going from `was` to `now` as it is written (a lift's track included: where the
/// load is on the plan, not where its carriers have it; up, the heights it spans as it is carried), never goes deeper
/// into a box it began in (#5733): `began`, each box with how deep the load was in it when the carry began
/// ([`depth_in`]), at every [`SWEEP_STEP`] of the way no deeper than that and `slack` ([`Carry::slack`]). It may leave
/// the box or slide along it. Else `carry-load-blocked`, naming where. Returns how deep it is in each at `now`.
pub fn no_deeper(
    fixed: &Fixed,
    load: &Load,
    was: (Vec3, Quat),
    now: (Vec3, Quat),
    began: &[(Quad, i64)],
    slack: i64,
) -> R<Vec<i64>> {
    let mut most: Vec<i64> = began.iter().map(|b| b.1).collect();
    if began.is_empty() {
        return Ok(most);
    }
    let d = |a: i64, b: i64| i128::from(a - b).pow(2);
    let far = (d(was.0.x, now.0.x) + d(was.0.y, now.0.y) + d(was.0.z, now.0.z)).isqrt();
    let swing = if was.1 == now.1 {
        0
    } else {
        i128::from(load.half_length) * 2
    };
    let n = i64::try_from((far + swing) / i128::from(SWEEP_STEP) + 1).unwrap_or(i64::MAX);
    for k in 1..=n {
        let at = between(was, now, (0, n), k)?;
        for ((f, first), most) in began.iter().zip(most.iter_mut()) {
            let deep = depth_in(fixed, load, at, f)?;
            if deep > first.saturating_add(slack) {
                return refuse(
                    "carry-load-blocked",
                    format!(
                        "at ({}, {}) mm the load would go {deep} µm into the box at ({}, {}) mm it began in, deeper \
                         than its {first} µm and {slack} µm",
                        at.0.x / 1000,
                        at.0.z / 1000,
                        f[0][0] / 1000,
                        f[0][1] / 1000,
                    ),
                );
            }
            *most = deep;
        }
    }
    Ok(most)
}

/// How far above its carriers' floor `load` comes to rest when set down under its carry's node at `at` (its position
/// and turn on its ground, µm), turned as it is held (0.135 C7): on the top of the highest fixed box under the
/// material resting there ([`resting_outline`], #8569: never the wider rectangle along its carriers' line, whose
/// corners hold no material when the load lies across that line) that lies below it as it is carried (one it was
/// carried over) and is not one of `own` (the load's own boxes, when it is not carried but seated), else on the floor.
pub fn rest_top(fixed: &Fixed, load: &Load, at: (Vec3, Quat), own: &[Quad]) -> R<i64> {
    top_below(fixed, load, at, own, false)
}

/// For a descent, a starting contact within the same tolerance as
/// [`node_bears`] must stop it too. A taller box already intersecting
/// the load permits downward escape only if that cannot increase
/// [`depth_in`]. Ordinary measurements keep the strict [`rest_top`] rule.
fn top_below(fixed: &Fixed, load: &Load, at: (Vec3, Quat), own: &[Quad], lowering: bool) -> R<i64> {
    let (_, band) = load.as_held()?;
    let q = resting_outline(load, at)?;
    let mut top = 0;
    for k in fixed.near(bounds(&q)) {
        let [lo, hi] = fixed.heights[k];
        let f = &fixed.quads[k];
        if hi <= top || lo >= hi || own.contains(f) || !overlap(&q, f) {
            continue;
        }
        if hi <= band[0] {
            top = hi;
        } else if lowering && lo < band[1] {
            if hi.abs_diff(band[0]) <= RESTS_ON as u64 {
                top = hi;
            } else if band[1].abs_diff(lo) > hi.abs_diff(band[0]) {
                // The distance out downward would shrink, but the shorter
                // distance out upward would grow. No deeper step is allowed.
                return refuse(
                    "carry-load-blocked",
                    "lowering here would go deeper into a solid. Move clear before setting down.",
                );
            }
        }
    }
    Ok(top)
}

/// The yaw that turns +x toward `d` (x and z), to the nearest millidegree: whole-number search on T4's integer
/// rotation, so no float and no platform trigonometry.
pub fn yaw_toward(d: Xz) -> R<Quat> {
    let r = |mdeg: i64| -> R<(Quat, i128, i128)> {
        let q = Quat::from_yaw_mdeg(mdeg).map_err(pose_refusal)?;
        let v = q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose_refusal)?;
        let dot = i128::from(v.x) * i128::from(d[0]) + i128::from(v.z) * i128::from(d[1]);
        let cross = i128::from(v.x) * i128::from(d[1]) - i128::from(v.z) * i128::from(d[0]);
        Ok((q, dot, cross))
    };
    // The quarter nearest, then halving: within 90 degrees of it the cross product changes sign once.
    let mut best = (0, i128::MIN);
    for m in [0, 90_000, 180_000, 270_000] {
        let (_, dot, _) = r(m)?;
        if dot > best.1 {
            best = (m, dot);
        }
    }
    let (_, _, c0) = r(best.0)?;
    let (mut lo, mut hi) = (best.0, best.0);
    if c0 != 0 {
        // Which way the yaw grows the cross product, found by a small turn.
        let (_, _, c1) = r(best.0 + 1_000)?;
        let up = (c1 - c0).signum() == -c0.signum();
        if up {
            hi = best.0 + 90_000;
        } else {
            lo = best.0 - 90_000;
        }
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            let (_, _, c) = r(mid)?;
            if c == 0 {
                lo = mid;
                break;
            }
            if (c.signum() == c0.signum()) == up {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    Ok(r(lo)?.0)
}

fn pose_refusal(e: replica::pose::PoseRefusal) -> Refusal {
    Refusal {
        name: "carry-pose",
        detail: format!("{e:?}"),
    }
}

/// The carry's writer: the activity's node, the board and the world's log they are written to (B4's part writer, so
/// each change is all or none and checked by T2 at commit).
pub struct Carry {
    pub activity: Id,
    pub board: Id,
    pub ground: Id,
    pub audience: Audience,
    pub log: Log,
    /// The carry's frame at each sample of the activity's node (at, where its carriers hold it at carrying height in the
    /// open ground's frame, µm, and its turn, [`Carry::node_at`]): the board's track. While the node is on a lift's or a
    /// set-down's track ([`Carry::hoist`]) the sample written is the hoist's, and this is still where its carriers have
    /// the frame.
    pub track: Vec<(Micros, Vec3, Quat)>,
    /// How far apart its carriers stood at the lift, µm on the plan (0.135 C3).
    pub span: i64,
    /// What it carries, as its kind's entry states it (B9's board when it has none): how it is held and set down
    /// (0.135 C4).
    pub load: Load,
    /// Its side carriers, beside it between the front and the back (0.135 C5): each body and where it stood at the
    /// lift, `[along, across]` in the carry's frame, µm ([`Carry::place_of`]). Each walks its own way; one that drifts
    /// more than [`STRETCH`] from its place breaks the carry off, as its ends do.
    pub sides: Vec<(Id, [i64; 2])>,
    /// The fixed outlines its load already met where the carry began (0.135 C7: a part taken from beside the parts of
    /// its bay), read at its first step and kept only while it still meets them ([`step_way`]): the way is checked
    /// against every other. None before its first step.
    pub began_in: Option<Vec<Quad>>,
    /// How deep the load itself was in each of [`Carry::began_in`]'s boxes when the carry began, in its order, µm
    /// ([`depth_in`], #5733): it may leave one or slide along it, never go deeper than that and its slack
    /// ([`Carry::slack`], [`no_deeper`]).
    pub began_deep: Vec<i64>,
    /// Where a step of its was last refused, and how far above its carriers' floor its load comes to rest there, µm
    /// (0.135 C7: a carry stopped over a low box sets its load on top of it, [`rest_top`]): the point on that floor
    /// under its node and the node's turn, on its ground. It says nothing of any other place (#8741).
    pub stopped: Option<((Vec3, Quat), i64)>,
    /// The way its carriers walk it when the lift found one that turns it (0.135 R2, [`turn::turn_way`]): where they
    /// stand at each pose, `(front, back)` on the open ground's plan, µm, said to its audience at the lift
    /// (`souls:carry-way`). Empty for a straight way.
    pub way: Vec<turn::Ends>,
    /// The lift's or the set-down's track the node is on, if any (#5067).
    pub hoist: Option<Hoist>,
    /// Whether a lift's track broken off goes back to where the load lay ([`Hoist::rest`]). Not for a part taken out
    /// of a slot or a stand ([`Carry::take_up`]): it was unjoined as it was taken, so set back there it would hang;
    /// it goes straight down from where it is, to rest on the ground.
    pub back: bool,
    /// Where the node is held off its carriers' pose (#6152): its position from their middle at its carrying height
    /// and its turn from their line's, both in their frame, µm. Set at a take, where its part rested (it goes straight
    /// up from there and its carriers reach), and kept through every step and the set-down, so carriers that drift move
    /// it only by their common motion and it is never re-centred on them ([`Carry::node_at`]). None: the node between
    /// them (a lift's, an unseat's).
    pub held: Option<(Vec3, Quat)>,
    /// Whether it was lifted by its side holds, across the line between its carriers ([`Carry::lift_as`] with `kept`,
    /// #8446): chosen at the lift and kept, never read off the angle it is held at ([`Carry::held_across`]).
    pub across: bool,
    /// How far aside of straight down its next break-off sets the load down, on the plan, µm (#7270: a carrier gone
    /// from the world, its load set down on the nearest clear ground, [`Carry::clear_aside`]). Taken by that
    /// break-off's track: the node goes down and across to it together.
    pub aside: Option<Xz>,
    /// Horizontal offset from the starting pose to the one optional corner
    /// of a release. Never reused for a different landing or a vertical extension.
    pub bend: Option<Xz>,
    // A restarted load's one bounds-derived solid, if it loses part of a
    // millimetre at release. Copies used to judge a landing retain the proof.
    released: Option<Box<released::BoxAtRest>>,
    /// A step its carriers have taken with it whose sample is not written yet (#6300, [`Carry::stage`]).
    pub staged: Option<Staged>,
}

/// A carry's step checked and taken with its carriers' own, before its sample is written (#6300): the controller may
/// tick more than once before the world writes, and each of its ticks moves the crew and the load together or not at
/// all. Where its carriers have the frame, the node's sample there (a lift's is its track's), and the lift's track it
/// was on before the first such step, for the one that ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Staged {
    pub node: (Vec3, Quat),
    pub sample: (Vec3, Quat),
    pub lift: Option<Hoist>,
}

/// How far the carriers may drift from their span at the lift before the carry breaks off, µm (0.135 C3): a partner
/// who stops (or whose connection is gone) while the other walks on. Derived from the one reach (#6502): the load rides
/// midway between its ends, so each end is moved off its hold by half the drift, and an end that stood [`REACH`] from
/// its hold at the lift is [`GRIP_REACH`] from it when the carry breaks off. One that stood farther off, or a side, can
/// pass that sooner: a turn refuses it.
pub const STRETCH: i64 = 2 * (GRIP_REACH - REACH);

/// #8784: where crew `activity`'s node is, when that is not `floor`, the floor its carriers work on: the node it is in
/// (the open ground that holds `floor`) and the move from `floor`'s frame to that node's. None when the node is on
/// `floor` itself, or when `floor` is not inside the node it is in (a crew's node held in a part's place).
pub fn node_frame(tree: &Tree, activity: Id, floor: Id) -> Option<(Id, Xform)> {
    let parent = holds_floor(tree, activity, floor)?;
    let x = xform_to(tree, tree.handle(floor)?, tree.handle(parent)?).ok()?;
    Some((parent, x))
}

/// The node crew `activity`'s node is in, when `floor` is another node inside it ([`node_frame`] without the move
/// between them: the parents alone say it).
fn holds_floor(tree: &Tree, activity: Id, floor: Id) -> Option<Id> {
    let parent = tree.node(tree.handle(activity)?)?.parent()?;
    if parent == floor {
        return None;
    }
    let mut up = tree.node(tree.handle(floor)?)?.parent();
    while up? != parent {
        up = tree.node(tree.handle(up?)?)?.parent();
    }
    Some(parent)
}

/// `pose`, said in a floor's frame, in the frame of `node` that holds it, `x` the move between (#8784). A surface it
/// is supported by is named as the frame is, as every sample of a crew's node names it ([`sample`]: its frame's node,
/// height 0), and its height over it is kept: the move is rigid, and a pose's surface is never another node than its
/// frame's (`frame-mismatch`).
pub fn onto(x: &Xform, node: Id, pose: Pose) -> R<Pose> {
    let frame = Frame { node, slot: None };
    Ok(Pose {
        frame,
        position: x.point(pose.position).map_err(|e| Refusal {
            name: "carry-pose",
            detail: e,
        })?,
        orientation: x.rot.then(pose.orientation).map_err(pose_refusal)?,
        support: match pose.support {
            Support::Surface { height, .. } => Support::Surface {
                surface: node,
                height,
            },
            s => s,
        },
    })
}

/// The point `p`, said in the frame of the node `x` moves a floor into, in that floor's frame (#8784).
pub fn back_onto(x: &Xform, p: Vec3, q: Quat) -> R<(Vec3, Quat)> {
    let inv = inverse(x.rot)?;
    let d = p.minus(x.pos).map_err(pose_refusal)?;
    Ok((
        inv.rotate(d).map_err(pose_refusal)?,
        inv.then(q).map_err(pose_refusal)?,
    ))
}

fn sample(node: Id, at: Micros, frame: Id, position: Vec3, orientation: Quat) -> Change {
    Change::Motion(HandOff {
        node,
        at,
        from: Owner::Mover,
        to: Owner::Mover,
        pose: Pose {
            frame: Frame {
                node: frame,
                slot: None,
            },
            position,
            orientation,
            support: Support::Surface {
                surface: frame,
                height: 0,
            },
        },
        linear: Vec3::ZERO,
        angular: Vec3::ZERO,
    })
}

impl Carry {
    pub fn new(
        activity: Id,
        board: Id,
        ground: Id,
        audience: Audience,
        header: Header,
        rules: replica::tree::Rules,
    ) -> Carry {
        Carry {
            activity,
            board,
            ground,
            audience,
            log: Log::new(header, rules, 0),
            track: Vec::new(),
            span: 0,
            load: Load::board(),
            sides: Vec::new(),
            began_in: None,
            began_deep: Vec::new(),
            stopped: None,
            way: Vec::new(),
            hoist: None,
            back: true,
            held: None,
            across: false,
            staged: None,
            aside: None,
            bend: None,
            released: None,
        }
    }

    /// A copy of the carry with an empty log of its own, at its log's next sequence: a set-down planned on it, on a copy
    /// of the tree, writes nothing of the carry's (#7353: its landing judged before the load goes down).
    pub fn planning_copy(&self) -> Carry {
        Carry {
            activity: self.activity,
            board: self.board,
            ground: self.ground,
            audience: self.audience,
            log: Log::new(
                self.log.header.clone(),
                self.log.rules.clone(),
                self.log.next,
            ),
            track: self.track.clone(),
            span: self.span,
            load: self.load,
            sides: self.sides.clone(),
            began_in: self.began_in.clone(),
            began_deep: self.began_deep.clone(),
            stopped: self.stopped,
            way: self.way.clone(),
            hoist: self.hoist,
            back: self.back,
            held: self.held,
            across: self.across,
            aside: self.aside,
            bend: self.bend,
            released: self.released.clone(),
            staged: self.staged,
        }
    }

    /// The lowest corner of the held load with the node at `(p, q)`, y µm (#5067): its middle is [`Load::above`] the
    /// node's origin.
    pub fn low(&self, (p, q): (Vec3, Quat)) -> R<i64> {
        let o = q.then(self.load.turn).map_err(pose_refusal)?;
        let h = self.load.half;
        let mut e = 0;
        for k in 0..8 {
            let s = |b: i64, v: i64| if k & b == 0 { v } else { -v };
            let c = o
                .rotate(Vec3::new(s(1, h.x), s(2, h.y), s(4, h.z)))
                .map_err(pose_refusal)?;
            e = e.max(-c.y);
        }
        Ok(p.y + self.load.above - e)
    }

    /// The node's pose `(p, q)` raised, if need be, so the held load's lowest corner is no lower than `floor` (#5067).
    pub fn floored(&self, floor: i64, (p, q): (Vec3, Quat)) -> R<(Vec3, Quat)> {
        let low = self.low((p, q))?;
        Ok((Vec3::new(p.x, p.y + (floor - low).max(0), p.z), q))
    }

    /// Whether the node is on a lift's track (#5067).
    pub fn lifting(&self) -> bool {
        self.hoist.is_some_and(|h| h.phase == Phase::Lift)
    }

    /// A lowering reservation follows the remaining path, including
    /// the first leg only until the actual sample reaches its corner.
    pub fn remaining_corner(&self) -> Option<(Vec3, Quat)> {
        let [x, z] = self.bend?;
        let h = self
            .hoist
            .filter(|h| matches!(h.phase, Phase::Release(_)))?;
        (h.clock.last.unwrap_or(h.t0) < h.t0 + h.clock.paused + hoist_time(leg_distance(x, z)))
            .then_some((
                Vec3::new(h.from.0.x + x, h.from.0.y, h.from.0.z + z),
                h.from.1,
            ))
    }

    /// Whether the node is on a set-down's track, the crew's or a release's (#5067): the load goes down to rest and
    /// leaves the crew's slot at its end ([`Carry::lower`]).
    pub fn lowering(&self) -> bool {
        self.hoist.is_some_and(|h| h.phase != Phase::Lift)
    }

    /// Where a carrier at `at` stands in the frame of a carry between `front` and `back` (0.135 C5): `[along,
    /// across]` from the frame's middle, µm, along its +x (from the back toward the front) and across its +z.
    pub fn place_of(front: Vec3, back: Vec3, at: Vec3) -> [i64; 2] {
        let d = [front.x - back.x, front.z - back.z];
        let l = i128::from(len(d).max(1));
        let p = [
            i128::from(at.x - (front.x + back.x) / 2),
            i128::from(at.z - (front.z + back.z) / 2),
        ];
        let (dx, dz) = (i128::from(d[0]), i128::from(d[1]));
        [
            ((p[0] * dx + p[1] * dz) / l) as i64,
            ((p[1] * dx - p[0] * dz) / l) as i64,
        ]
    }

    /// The first side carrier, of those standing at `at` (each body's place on the open ground, µm), that has drifted
    /// more than [`STRETCH`] from its place at the lift, with carriers at `front` and `back` (0.135 C5); a side with no
    /// place in `at` is not counted here.
    pub fn side_apart(&self, front: Vec3, back: Vec3, at: &BTreeMap<Id, Vec3>) -> Option<Id> {
        self.sides.iter().find_map(|(who, was)| {
            let now = Carry::place_of(front, back, *at.get(who)?);
            (len([now[0] - was[0], now[1] - was[1]]) > STRETCH).then_some(*who)
        })
    }

    /// Whether carriers at `front` and `back` have drifted more than [`STRETCH`] from their span at the lift: the
    /// carry has broken off (0.135 C3).
    pub fn stretched(&self, front: Vec3, back: Vec3) -> bool {
        let d = len([front.x - back.x, front.z - back.z]);
        (d - self.span).abs() > STRETCH
    }

    /// The carry broke off (0.135 C3) at `at`, the world's word `why`: its load is set down where the carry last had
    /// it, on a set-down's track (#5067, [`Phase::Release`]) from where the node is now, never dropped. Carried, it goes
    /// straight down to rest on `node` under its last sample (or under `here`, the frame's pose, when it has none: a
    /// carry found riding after a restart, `here`'s second its carriers' floor when known); on a lift's track, back along
    /// it to where it lay. Already on a set-down's track, it keeps to it. Returns the track's times when one begins.
    pub fn release(
        &mut self,
        tree: &Tree,
        at: Micros,
        node: Id,
        here: Option<((Vec3, Quat), Option<i64>)>,
        why: &'static str,
    ) -> R<Option<(Micros, Micros)>> {
        match self.hoist {
            Some(h) if h.phase != Phase::Lift => return Ok(None),
            Some(h) if !self.back => {
                // Straight down from where the node is on its track, to rest under it on its carriers' floor (the
                // track's end is between them at the carry's own height: #5067, 0.15 m for a load held standing).
                let Some((under, _)) = self.release_under(here) else {
                    return refuse("carry-set-down-nowhere", "no floor under the lift");
                };
                let floor = under.y;
                self.hoist = None;
                return self
                    .lower_from(
                        tree,
                        at,
                        node,
                        h.at,
                        h.at.0.y - floor,
                        (under, h.at.1),
                        Phase::Release(why),
                        [0, 0],
                        None,
                    )
                    .map(Some);
            }
            Some(h) => {
                let (to, rest) = (h.from, h.rest);
                let t1 = at + hoist_time(h.at.0.y - to.0.y);
                self.hoist = Some(Hoist {
                    clock: LiftClock {
                        undoes_lift: true,
                        ground: Some(h.to.0.y - self.load.carried),
                        ..LiftClock::default()
                    },
                    phase: Phase::Release(why),
                    t0: at,
                    t1,
                    from: h.at,
                    to,
                    at: h.at,
                    rest,
                    by: None,
                    transfer: None,
                    floor: h.floor,
                });
                return Ok(Some((at, t1)));
            }
            None => {}
        }
        let (Some((under, _)), Some(from)) = (
            self.release_under(here),
            self.track
                .last()
                .map(|&(_, c, q)| (c, q))
                .or(here.map(|h| h.0)),
        ) else {
            return refuse("carry-set-down-nowhere", "no sample of the carry");
        };
        let height = from.0.y - under.y;
        self.lower_from(
            tree,
            at,
            node,
            from,
            height,
            (under, from.1),
            Phase::Release(why),
            [0, 0],
            None,
        )
        .map(Some)
    }

    /// Sets the board down at once where the carry last had it (its last sample, or `here`, the frame's pose, when it
    /// has none), at rest on `node`, under the transfer id `transfer`: one change of parent, no track. For a part a lone
    /// holder lays down beside its bay, or a retiring last holder's (0.135 A2), which no crew carries; a carry that
    /// breaks off goes down on a track ([`Carry::release`]).
    pub fn set_down_here(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        node: Id,
        here: Option<(Vec3, Quat)>,
        transfer: Id,
    ) -> R<()> {
        let Some((c, q)) = self.track.last().map(|t| (t.1, t.2)).or(here) else {
            return refuse("carry-set-down-nowhere", "no sample of the carry");
        };
        let c = Vec3::new(c.x, c.y - self.load.carried, c.z);
        let c = Vec3::new(c.x, c.y + self.rests_on(tree, node, c, q)?, c.z);
        let (position, orientation) = self.load.resting(c, q)?;
        let entries = self.put_entries(tree, node, position, orientation, transfer)?;
        self.write(tree, at, entries)
    }

    /// Uses the ordinary carrying track (its last sample, or `here`), on `node` and out of the crew, under
    /// the transfer id `transfer` (#7270: a load whose carrier is gone, with no clear ground to set it down on): one
    /// change of parent, no track, nothing under it.
    pub fn leave_held(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        node: Id,
        here: Option<(Vec3, Quat)>,
        transfer: Id,
    ) -> R<()> {
        let Some((c, q)) = self.track.last().map(|t| (t.1, t.2)).or(here) else {
            return refuse("carry-set-down-nowhere", "no sample of the carry");
        };
        // Where it would rest were what is under it this high: its middle `above` the node, `rest` over that.
        let c = Vec3::new(c.x, c.y + self.load.above - self.load.rest, c.z);
        let (position, orientation) = self.load.resting(c, q)?;
        let entries = self.put_entries(tree, node, position, orientation, transfer)?;
        self.write(tree, at, entries)
    }

    /// A forced departure during an admitted descent leaves the load at
    /// the last lowering sample. The ordinary track can be a storey away.
    pub fn leave_lowering(&mut self, tree: &mut Tree, at: Micros, node: Id, transfer: Id) -> R<()> {
        let Some((c, q)) = self.hoist.filter(|_| self.lowering()).map(|h| h.at) else {
            return refuse("carry.landing-state", "no lowering on the retiring crew");
        };
        let [_, x, _, z] = q.parts();
        let (position, orientation) = if x != 0 || z != 0 {
            // The slot's offset turns with the node. A vertical offset
            // in the ground frame would move the load on transfer.
            let Some(slot) = tree
                .handle(self.board)
                .and_then(|h| tree.node(h))
                .filter(|n| n.parent() == Some(self.activity) && n.slot() == Some(SLOT))
                .and_then(|n| n.place())
            else {
                return refuse("carry.landing-state", "no held pose on the retiring crew");
            };
            let offset = q.rotate(slot.position).map_err(pose_refusal)?;
            (
                c.plus(offset).map_err(pose_refusal)?,
                q.then(slot.orientation).map_err(pose_refusal)?,
            )
        } else {
            // A level crew holds the middle directly above its node.
            let c = Vec3::new(c.x, c.y + self.load.above - self.load.rest, c.z);
            self.load.resting(c, q)?
        };
        let entries = self.put_entries(tree, node, position, orientation, transfer)?;
        self.write(tree, at, entries)
    }

    /// Starts a set-down's track (#5067) at `at` from the node's pose `from` (the carry's ground's frame: its carriers'
    /// floor, #8784), `height` above
    /// its carriers' floor: the node keeps its turn and goes straight down until the held load is where it rests on
    /// `node`, its middle over `rest`'s point on the floor turned `rest`'s turn (in `node`'s frame, [`Carry::rests_on`],
    /// [`Load::resting`]). Returns the track's times.
    #[allow(clippy::too_many_arguments)]
    fn lower_from(
        &mut self,
        tree: &Tree,
        at: Micros,
        node: Id,
        from: (Vec3, Quat),
        height: i64,
        rest: (Vec3, Quat),
        phase: Phase,
        shift: Xz,
        by: Option<(Id, Id)>,
    ) -> R<(Micros, Micros)> {
        if tree.handle(node).is_none() {
            return refuse("carry-set-down-nowhere", replica::world_model::show(node));
        }
        // #7270: an offset release goes straight across, then straight down.
        let [dx, dz] = match phase {
            Phase::Release(_) => self.aside.take().unwrap_or([0, 0]),
            _ => shift,
        };
        let (c, q) = rest;
        let c = Vec3::new(c.x + dx, c.y, c.z + dz);
        let held = self.load.at_height(height, 0);
        let up = self.rests_at_height(tree, node, c, q, &held, Some(phase))?;
        let (position, orientation) = self.load.resting(Vec3::new(c.x, c.y + up, c.z), q)?;
        // The node comes down until the load's middle, `above` it, is `rest` over what it rests on.
        let drop = height + self.load.above - up - self.load.rest;
        let to = (
            Vec3::new(from.0.x + dx, from.0.y - drop, from.0.z + dz),
            from.1,
        );
        let across =
            i64::try_from((i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt()).unwrap_or(0);
        if !matches!(phase, Phase::Release(_)) || [dx, dz] == [0, 0] {
            self.bend = None;
        }
        let t1 = if let Some([x, z]) = self.bend {
            let [_, qx, _, qz] = from.1.parts();
            if qx != 0 || qz != 0 {
                return refuse("carry-load-blocked", "the part must stay level");
            }
            let Some((one, two)) = bend_times([x, z], [dx, dz], drop) else {
                return refuse("carry-load-blocked", "the way beside is too long");
            };
            at + one + two
        } else {
            at + hoist_time(drop + across)
        };
        let floor = self.low(from)?.min(self.low(to)?);
        self.hoist = Some(Hoist {
            clock: LiftClock {
                offset_release: matches!(phase, Phase::Release(_)) && [dx, dz] != [0, 0],
                ground: Some(rest.0.y),
                tilted_top: {
                    let [_, x, _, z] = from.1.parts();
                    (x != 0 || z != 0).then_some(up)
                },
                ..LiftClock::default()
            },
            phase,
            t0: at,
            t1,
            from,
            to,
            at: from,
            rest: (node, position, orientation),
            by,
            transfer: None,
            floor,
        });
        Ok((at, t1))
    }

    /// A tilted crew also turns the slot's vertical offset. Enclose
    /// its actual corners for edits and for the remaining descent.
    pub fn lowering_outline(&self, (p, q): (Vec3, Quat), floor: i64) -> R<(Quad, [i64; 2])> {
        let [_, x, _, z] = q.parts();
        if x == 0 && z == 0 {
            return outline_at(&self.load, (p, q), floor);
        }
        let turn = q.then(self.load.turn).map_err(pose_refusal)?;
        let offset = q
            .rotate(Vec3::new(0, self.load.above, 0))
            .map_err(pose_refusal)?;
        let centre = p.plus(offset).map_err(pose_refusal)?;
        let e = Load { turn, ..self.load }.held_half()?;
        Ok((
            [[-1, -1], [1, -1], [1, 1], [-1, 1]]
                .map(|[x, z]| [centre.x + x * e.x, centre.z + z * e.z]),
            [centre.y - floor - e.y, centre.y - floor + e.y],
        ))
    }

    // Fixed heading throughout. Bound the slide, descent and transferred
    // middle together. This can decline a clear path near a tilted corner.
    fn tilted_path(&self, h: Hoist, fixed: &Fixed, floor: i64) -> R<()> {
        let (start, mut band) = self.lowering_outline(h.at, floor)?;
        let e = Load {
            turn: h.rest.2,
            ..self.load
        }
        .held_half()?;
        let centre = h
            .rest
            .1
            .plus(h.rest.2.rotate(self.load.middle).map_err(pose_refusal)?)
            .map_err(pose_refusal)?;
        let (end, low) = self.lowering_outline(h.to, floor)?;
        let [x0, z0, x1, z1] = bounds(&start);
        let [to_x0, to_z0, to_x1, to_z1] = bounds(&end);
        let left = x0.min(to_x0).min(centre.x - e.x);
        let right = x1.max(to_x1).max(centre.x + e.x);
        let near = z0.min(to_z0).min(centre.z - e.z);
        let far = z1.max(to_z1).max(centre.z + e.z);
        let ring = [[left, near], [right, near], [right, far], [left, far]];
        band[0] = band[0].min(low[0]).min(centre.y - floor - e.y);
        band[1] = band[1].max(low[1]).max(centre.y - floor + e.y);
        if fixed.hit_but(&ring, band, &[]).is_some() {
            return refuse("carry-load-blocked", "clear the way for the tilted load");
        }
        Ok(())
    }

    // A lift turning back to its recorded lay can finish with the
    // crew's local x pointing straight up. Its projection supplies no
    // heading. Use the material's actual face for the contact test and
    // the composed corner bounds along the original timed track.
    fn turning_back(&self, h: Hoist, fixed: &Fixed, floor: i64, now: Micros) -> R<i64> {
        let (_, p, turn) = h.rest;
        let centre = p
            .plus(turn.rotate(self.load.middle).map_err(pose_refusal)?)
            .map_err(pose_refusal)?;
        let material = Load {
            turn,
            above: 0,
            ..self.load
        };
        let Some(face) = level_outline(&material, (centre, Quat::IDENTITY))? else {
            return refuse(UNBALANCED, "the original lay has no level face");
        };
        let bottom = centre.y - self.load.half.y - floor;
        if bottom < 0 || !borne_at_top(fixed, bottom, face) {
            return refuse(UNBALANCED, "restore the support under the original lay");
        }

        // Include the actual end of this step even for a delayed check.
        // Sample both legs on the track clock. Allow for the corner
        // swing as well as the rise needed to keep above the floor.
        let from = h.clock.last.unwrap_or(h.t0);
        let until = now.min(h.t1).max(from);
        let extent = self.load.half;
        let radius = extent.x + extent.y + extent.z + self.load.above.abs();
        let delta = h.at.0.minus(h.to.0).map_err(pose_refusal)?;
        let distance = delta.x.abs() + delta.y.abs() + delta.z.abs();
        let n = 1 + (distance + 4 * radius) / SWEEP_STEP;
        for k in 0..=n {
            let time = from + (until - from) * k / n;
            let sample = if k == 0 {
                h.at
            } else {
                self.descent_sample(h, time)?
            };
            let (quad, band) = self.lowering_outline(sample, floor)?;
            if band[0] < bottom || fixed.hit_but(&quad, band, &[]).is_some() {
                return refuse("carry-load-blocked", "clear the return to the original lay");
            }
        }
        Ok(0)
    }

    /// A box bearing both ends of a level slide bears the whole way. For
    /// fixed heading the translations where two convex footprints overlap
    /// form a convex set. Two different supports could leave a gap. A tilted
    /// load's bounding box cannot prove contact with the material itself.
    pub fn bears_while_sliding(&self, fixed: &Fixed) -> R<bool> {
        let Some(h) = self.hoist else {
            return Ok(false);
        };
        let Some(floor) = h.clock.ground else {
            return Ok(false);
        };
        if h.at.1 != h.to.1 || h.at.0.y != h.to.0.y {
            return Ok(false);
        }
        let (Some(start), Some(end)) = (
            level_outline(&self.load, h.at)?,
            level_outline(&self.load, h.to)?,
        ) else {
            return Ok(false);
        };
        let fixed = fixed.seen_from(floor);
        let low = h.at.0.y + self.load.above - floor - self.load.half.y;
        Ok(fixed.near(bounds(&start)).into_iter().any(|k| {
            let [lo, hi] = fixed.heights[k];
            lo < hi
                && hi.abs_diff(low) <= RESTS_ON as u64
                && overlap(&start, &fixed.quads[k])
                && overlap(&end, &fixed.quads[k])
        }))
    }

    /// The correction in height required by the solids now under a
    /// lowering. Never choose a new place. Zero authorizes the existing
    /// track, including its final transfer. Tilted recovery retains its
    /// original rest pending #9359.
    pub fn descent_change(&self, fixed: &Fixed) -> R<i64> {
        self.descent_at(fixed, self.hoist.map_or(0, |h| h.t1))
    }

    /// Exact sample of the admitted path, including a turn back to
    /// the original heading on an interrupted lift.
    fn descent_sample(&self, h: Hoist, now: Micros) -> R<(Vec3, Quat)> {
        if let Some([x, z]) = self.bend {
            let t0 = h.t0 + h.clock.paused;
            let via = (
                Vec3::new(h.from.0.x + x, h.from.0.y, h.from.0.z + z),
                h.from.1,
            );
            let t = t0 + hoist_time(leg_distance(x, z));
            return self.floored(
                h.floor,
                if now <= t {
                    between(h.from, via, (t0, t), now)?
                } else {
                    across_then_down(via, h.to, (t, h.t1), now)?
                },
            );
        }
        self.floored(
            h.floor,
            across_then_down(h.from, h.to, (h.t0 + h.clock.paused, h.t1), now)?,
        )
    }

    /// The next leg of a return after a restart. A delayed tick still
    /// checks the original samples rather than crossing a turn in one jump.
    pub fn restart_turn(&self, now: Micros) -> R<Vec<[(Vec3, Quat); 2]>> {
        let Some(h) = self.hoist.filter(|h| {
            h.phase == Phase::Release("souls:world-restarted") && !h.clock.missing_origin
        }) else {
            return Ok(Vec::new());
        };
        let [_, x, _, z] = h.to.1.parts();
        if (x == 0 && z == 0) || h.clock.tilted_top.is_some() {
            return Ok(Vec::new());
        }
        let mut t = h.clock.last.unwrap_or(h.t0).min(h.t1);
        let mut at = h.at;
        let mut steps = Vec::new();
        let end = now.min(h.t1);
        while t < end {
            t = t.saturating_add(HOIST_TICK).min(end);
            let next = self.descent_sample(h, t)?;
            steps.push([at, next]);
            at = next;
        }
        Ok(steps)
    }

    /// Check the next actual pose as well as the rest. A release
    /// aside travels across in the current turn, before going down.
    pub fn descent_at(&self, fixed: &Fixed, now: Micros) -> R<i64> {
        let Some(h) = self.hoist.filter(|h| h.phase != Phase::Lift) else {
            return refuse("carry.landing-state", "no lowering track");
        };
        if h.clock.missing_origin {
            return refuse(
                "carry.lift-source-missing",
                "restore the interrupted lift from an earlier checkpoint",
            );
        }
        // h.to and h.rest are in the same work frame, even if the
        // activity node publishes samples in its parent's frame. Never
        // apply a correction across unmatched frames.
        if h.rest.0 != self.ground {
            return refuse("carry.landing-state", "the lowering floor changed");
        }
        let Some(floor) = h.clock.ground else {
            return refuse("carry.landing-state", "no lowering floor");
        };
        let fixed = fixed.seen_from(floor);
        let load = self.load.at_height(h.at.0.y, floor);
        let (to, q) = h.to;
        let [_, x, _, z] = q.parts();
        if h.clock.tilted_top.is_none() && (x != 0 || z != 0) {
            return self.turning_back(h, &fixed, floor, now);
        }
        let at = (to, q);
        let target = resting_outline(&load, at)?;
        let top = top_below(&fixed, &load, at, &[], true)?;
        if !borne_at_top(&fixed, top, target) || !self.box_borne(&fixed, top, at) {
            return refuse(
                UNBALANCED,
                "the support changed. Clear the ground or restore the support",
            );
        }
        let across = h.at.0.x != to.x || h.at.0.z != to.z;
        if across {
            let target = resting_outline(&load, (to, h.at.1))?;
            let (here, band) = outline_at(&load, h.at, floor)?;
            let clear = fixed.slide_clear(here, band);
            let sweep = |here: Quad, target: Quad| {
                let strips = (0..4).all(|i| {
                    let j = (i + 1) % 4;
                    let edge = [here[j][0] - here[i][0], here[j][1] - here[i][1]];
                    let d = [target[0][0] - here[0][0], target[0][1] - here[0][1]];
                    i128::from(edge[0]) * i128::from(d[1]) == i128::from(edge[1]) * i128::from(d[0])
                        || clear(&[here[i], here[j], target[j], target[i]])
                });
                clear(&target) && strips
            };
            let strips = if let Some((corner, turn)) = self.remaining_corner() {
                if turn != h.at.1 || turn != q || x != 0 || z != 0 {
                    return refuse("carry-load-blocked", "the turn changed");
                }
                let via = here.map(|p| [p[0] + corner.x - h.at.0.x, p[1] + corner.z - h.at.0.z]);
                if !sweep(here, via) || !sweep(via, target) {
                    return refuse("carry-load-blocked", "the way beside is blocked");
                }
                true
            } else {
                sweep(here, target)
            };
            let separates = || {
                h.at.1 == q
                    && h.at.0.y == to.y
                    && x == 0
                    && z == 0
                    && h.clock.tilted_top.is_none()
                    && separating_slide(&fixed, here, target, band)
            };
            if !clear(&target) || (!strips && !separates()) {
                return refuse("carry-load-blocked", "the way to the rest is blocked");
            }
        }
        if let Some(admitted) = h.clock.tilted_top {
            if top != admitted {
                return refuse(
                    UNBALANCED,
                    "the tilted load's support changed. Restore its support",
                );
            }
            self.tilted_path(h, &fixed, floor)?;
            return Ok(0);
        }
        let shift = floor + top - self.low(h.to)?;
        if h.at.1 != q {
            let sample = self.descent_sample(h, now)?;
            if sample.1 != h.at.1 {
                // The slide, if any, has its own sweep above. The
                // turning leg starts over the rest and descends.
                let over = (Vec3::new(to.x, h.at.0.y, to.z), h.at.1);
                node_way(&fixed, &load, floor, over, sample)?;
            }
            // If the support disappeared while turning, complete the
            // turn as planned, without transferring there. At the old
            // end start a vertical extension in that final heading.
            if shift < 0 && now < h.t1 {
                return Ok(0);
            }
        }
        if shift != 0 && across && self.bend.is_some() {
            return refuse("carry-load-blocked", "the support beside has changed");
        }
        if shift != 0 && ((shift > 0 && h.at.1 != q) || to.y + shift > h.at.0.y) {
            return refuse(
                "carry-load-blocked",
                "the original path to the rest is blocked",
            );
        }
        Ok(shift)
    }

    /// The last written pose and the floor under this descent. A
    /// forced retire can lose its final holder between samples.
    pub fn lowering_here(&self) -> Option<((Vec3, Quat), Option<i64>)> {
        let h = self.hoist.filter(|h| h.phase != Phase::Lift)?;
        Some((h.at, Some(h.clock.ground?)))
    }

    /// A track reconstructed from a tilted node alone still lacks a
    /// verified stable support (#9359). A lift reversing onto its own
    /// recorded lay is different, even if the crew frame turns.
    pub fn unverified_tilted_rest(&self) -> bool {
        self.hoist.is_some_and(|h| h.clock.tilted_top.is_some())
    }

    /// A visible hold ends with a fresh statement of the track times.
    pub fn descent_waiting(&self) -> bool {
        self.hoist
            .is_some_and(|h| h.phase != Phase::Lift && h.clock.waiting)
    }

    /// Whether somebody keeps the load from coming down: on its way, or where only its landing's check saw them (#9665).
    pub fn descent_stopped(&self) -> bool {
        self.descent_waiting() || self.hoist.is_some_and(|h| h.clock.held_off)
    }

    /// Continue the same vertical descent from its last written pose
    /// when a support was added or removed. Time already spent waiting
    /// cannot become motion. Preserve the original request and transfer.
    pub fn adjust_descent(&mut self, now: Micros, change: R<i64>) -> bool {
        let Some(h) = self.hoist.as_mut() else {
            return false;
        };
        let Ok(shift) = change else {
            let last = h.clock.last.unwrap_or(h.t0);
            h.clock.paused += now.saturating_sub(last).max(0);
            h.t1 += now.saturating_sub(last).max(0);
            h.clock.last = Some(now);
            h.clock.waiting = true;
            return false;
        };
        h.clock.waiting = false;
        h.clock.announced = false;
        if shift != 0 {
            // A turn can extend only at its old end. Its last checked
            // sample is due now and is the new leg's first sample.
            self.bend = None;
            h.from = if h.at.1 == h.to.1 { h.at } else { h.to };
            h.clock.changed_rest = true;
            h.clock.held_off = false;
            h.to.0.y += shift;
            h.rest.1.y += shift;
            h.floor += shift;
            h.clock.paused = now - h.t0;
            h.clock.last = Some(now);
            let dx = i128::from(h.to.0.x - h.from.0.x);
            let dz = i128::from(h.to.0.z - h.from.0.z);
            let across = (dx * dx + dz * dz).isqrt() as i64;
            h.t1 = now + hoist_time(across + h.from.0.y - h.to.0.y);
        }
        true
    }

    /// One tick `at` of a set-down's track (#5067): the node's sample on it; at its end, the node's last sample and the
    /// load's change of parent to where it rests, under the transfer id `transfer` (asked only then: `transfer` is
    /// called once). Returns whether the track has ended, the load set down.
    pub fn lower(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        transfer: impl FnOnce() -> R<Id>,
    ) -> R<bool> {
        let Some(h) = self
            .hoist
            .filter(|h| h.phase != Phase::Lift && (at > h.t0 || at >= h.t1))
        else {
            return Ok(false);
        };
        let (p, q) = self.descent_sample(h, at)?;
        let mut entries = vec![(
            self.activity,
            self.audience,
            EffectBody::Changes(vec![ChangeRec {
                change: sample(self.activity, at, self.ground, p, q),
                rest: Rest::new(),
            }]),
        )];
        let done = at >= h.t1;
        if done {
            let (node, position, orientation) = h.rest;
            let t = match h.transfer {
                Some(t) => t,
                None => transfer()?,
            };
            entries.extend(self.put_entries(tree, node, position, orientation, t)?);
        }
        self.write(tree, at, entries)?;
        if let Some(k) = self.hoist.as_mut() {
            k.at = (p, q);
            k.clock.last = Some(at);
        }
        if done {
            self.hoist = None;
        }
        Ok(done)
    }

    fn write(&mut self, tree: &mut Tree, at: Micros, mut entries: Vec<Entry>) -> R<()> {
        // #8784: the carry works in its carriers' floor's frame; its node's own samples go in the frame its node is in.
        if let Some((parent, x)) = node_frame(tree, self.activity, self.ground) {
            for (_, _, body) in &mut entries {
                let EffectBody::Changes(cs) = body else {
                    continue;
                };
                for c in cs {
                    if let Change::Motion(h) = &mut c.change
                        && h.node == self.activity
                        && h.pose.frame.node == self.ground
                    {
                        h.pose = onto(&x, parent, h.pose)?;
                    }
                }
            }
        }
        entries.extend(self.floor_entry(tree));
        self.log.next = tree.next();
        self.log.write(tree, at, entries)
    }

    /// The entry that sets [`F_FLOOR`] on the crew's node to the floor this carry works on, when the node does not say
    /// it already: `[ground]` where the carry's ground is another node inside the one the crew's node is in
    /// ([`node_frame`]), `[]` otherwise (said only over one kept from another carry).
    fn floor_entry(&self, tree: &Tree) -> Option<Entry> {
        let n = tree.node(tree.handle(self.activity)?)?;
        let want = match holds_floor(tree, self.activity, self.ground) {
            Some(_) => vec![self.ground.to_value()],
            None => Vec::new(),
        };
        let have = match n.fields().get(&F_FLOOR) {
            Some(replica::encode::Value::Array(v)) => v.as_slice(),
            _ => &[],
        };
        if have == want.as_slice() {
            return None;
        }
        let set = Change::Set {
            node: self.activity,
            field: F_FLOOR,
            to: replica::encode::Value::Array(want),
            by: None,
        };
        Some((
            self.activity,
            n.audience(),
            EffectBody::Changes(vec![ChangeRec {
                change: set,
                rest: Rest::new(),
            }]),
        ))
    }

    /// #9123: hands the carry over to floor `to`, the one every one of its carriers now stands on: its working frame
    /// moves there in one transform of all it keeps in that frame (its track, where it was last stopped, its way, the
    /// outlines it began in, a set-down's place aside), so nothing of it moves in the world: every pose is the same
    /// place said in `to`'s frame. What is kept from its carriers (its span, its sides' places, where the node is
    /// held off them) is no frame's and stays. From then on its steps, its fixed geometry and its set-down are
    /// `to`'s. Not while the node is on a lift's or a set-down's track or a step of it is not yet written
    /// (`carry-on-track`): the caller hands over at a later tick. All or nothing.
    pub fn move_onto(&mut self, tree: &Tree, to: Id) -> R<()> {
        if to == self.ground {
            return Ok(());
        }
        if self.hoist.is_some() || self.staged.is_some() {
            return refuse("carry-on-track", replica::world_model::show(self.activity));
        }
        let handle = |id: Id| {
            tree.handle(id).ok_or(Refusal {
                name: "node-unknown",
                detail: replica::world_model::show(id),
            })
        };
        // Through the node that holds both: up from the old floor, then down onto the new.
        let mut root = self.ground;
        while let Some(up) = tree.node(handle(root)?).and_then(|n| n.parent()) {
            root = up;
        }
        let said = |e: String| Refusal {
            name: "carry-pose",
            detail: e,
        };
        let up = xform_to(tree, handle(self.ground)?, handle(root)?).map_err(said)?;
        let down = xform_to(tree, handle(to)?, handle(root)?).map_err(said)?;
        let mv = |p: Vec3, q: Quat| -> R<(Vec3, Quat)> {
            back_onto(
                &down,
                up.point(p).map_err(said)?,
                up.rot.then(q).map_err(pose_refusal)?,
            )
        };
        let level = self.track.last().map_or(0, |t| t.1.y);
        let plan = |p: Xz| -> R<Xz> {
            let at = mv(Vec3::new(p[0], level, p[1]), Quat::IDENTITY)?.0;
            Ok([at.x, at.z])
        };
        let track = self
            .track
            .iter()
            .map(|&(t, p, q)| mv(p, q).map(|(p, q)| (t, p, q)))
            .collect::<R<Vec<_>>>()?;
        let stopped = self
            .stopped
            .map(|((p, q), h)| mv(p, q).map(|at| (at, h)))
            .transpose()?;
        let way = self
            .way
            .iter()
            .map(|&(f, k)| Ok((plan(f)?, plan(k)?)))
            .collect::<R<Vec<_>>>()?;
        let began_in = self
            .began_in
            .as_ref()
            .map(|quads| {
                quads
                    .iter()
                    .map(|q| Ok([plan(q[0])?, plan(q[1])?, plan(q[2])?, plan(q[3])?]))
                    .collect::<R<Vec<Quad>>>()
            })
            .transpose()?;
        // A place aside is a step from the node, not a point: turned, never shifted.
        let turn_step = |a| -> R<Xz> {
            let (o, to) = (plan([0, 0])?, plan(a)?);
            Ok([to[0] - o[0], to[1] - o[1]])
        };
        let aside = self.aside.map(turn_step).transpose()?;
        let bend = self.bend.map(turn_step).transpose()?;
        self.track = track;
        self.stopped = stopped;
        self.way = way;
        self.began_in = began_in;
        self.aside = aside;
        self.bend = bend;
        self.ground = to;
        Ok(())
    }

    /// Keeps the floor this carry works on on its node now ([`F_FLOOR`]), for a carry that begins with nothing else
    /// to write (a take with no track of its own): every other carry says it with its first write.
    pub fn keep_floor(&mut self, tree: &mut Tree, at: Micros) -> R<()> {
        let Some(entry) = self.floor_entry(tree) else {
            return Ok(());
        };
        self.log.next = tree.next();
        self.log.write(tree, at, vec![entry])
    }

    /// The frame's pose for carriers at `front` and `back` (µm, the frame of the floor they stand on), at [`HEIGHT`].
    pub fn pose(front: Vec3, back: Vec3) -> R<(Vec3, Quat)> {
        Carry::pose_at(front, back, HEIGHT)
    }

    /// The frame's pose for carriers at `front` and `back` (µm, the frame of the floor they stand on), `height` above
    /// their feet
    /// (#5067: a carry's own, [`Load::carried`]).
    pub fn pose_at(front: Vec3, back: Vec3, height: i64) -> R<(Vec3, Quat)> {
        let c = Vec3::new(
            (front.x + back.x) / 2,
            (front.y + back.y) / 2 + height,
            (front.z + back.z) / 2,
        );
        Ok((c, yaw_toward([front.x - back.x, front.z - back.z])?))
    }

    /// The node's pose with its carriers at `front` and `back` (µm, the frame of the floor they stand on, #6152): their
    /// pose at its
    /// carrying height ([`Carry::pose_at`]) and the offset it is held at ([`Carry::held`]).
    pub fn node_at(&self, front: Vec3, back: Vec3) -> R<(Vec3, Quat)> {
        self.held_off(Carry::pose_at(front, back, self.load.carried)?)
    }

    /// A carrier's place `p` from its carriers' middle (`[along, across]` in their frame, µm: the front half the span
    /// ahead, the back half behind, a side where it stood) in the frame of the node they hold off that middle
    /// ([`Carry::held`], #7579): where it stood from the part at the take, so a put keeps it there, whichever class it
    /// is. On the plan: its height left at 0.
    pub fn place_from_node(&self, p: [i64; 2]) -> R<Vec3> {
        let Some((d, t)) = self.held else {
            return Ok(Vec3::new(p[0], 0, p[1]));
        };
        let o = inverse(t)?
            .rotate(Vec3::new(p[0] - d.x, 0, p[1] - d.z))
            .map_err(pose_refusal)?;
        Ok(Vec3::new(o.x, 0, o.z))
    }

    /// Carriers' pose `(c, q)` with the node's offset ([`Carry::held`]) on it.
    fn held_off(&self, (c, q): (Vec3, Quat)) -> R<(Vec3, Quat)> {
        let Some((d, t)) = self.held else {
            return Ok((c, q));
        };
        let v = q.rotate(d).map_err(pose_refusal)?;
        let o = q.then(t).map_err(pose_refusal)?;
        Ok((Vec3::new(c.x + v.x, c.y + v.y, c.z + v.z), o))
    }

    /// Holds the node at `node` off its carriers' pose `carriers` from now on (#6152, [`Carry::held`]).
    pub fn hold_at(&mut self, carriers: (Vec3, Quat), node: (Vec3, Quat)) -> R<()> {
        let back = inverse(carriers.1)?;
        let (c, p) = (carriers.0, node.0);
        let d = back
            .rotate(Vec3::new(p.x - c.x, p.y - c.y, p.z - c.z))
            .map_err(pose_refusal)?;
        self.held = Some((d, back.then(node.1).map_err(pose_refusal)?));
        Ok(())
    }

    /// Where a take takes its node from `from`, where its part rests (turned as its carriers' line is, the part in its
    /// slot turned as it lies), with its carriers' pose `to` at its carrying height (#6152): straight up, its place on
    /// the plan and its turn kept, at their height.
    pub fn straight_up(from: (Vec3, Quat), to: (Vec3, Quat)) -> (Vec3, Quat) {
        (Vec3::new(from.0.x, to.0.y, from.0.z), from.1)
    }

    /// How much deeper than it began its load may go into a box it began in, µm ([`no_deeper`]): [`DRIFT_SLACK`] for
    /// one it holds where it was taken ([`Carry::held`]), [`CENTRED_SLACK`] for one it holds at its carriers' middle.
    pub fn slack(&self) -> i64 {
        match self.held {
            Some(_) => DRIFT_SLACK,
            None => CENTRED_SLACK,
        }
    }

    /// The ends of its held outline with its node at `(c, q)` on the plan, µm: its span apart along the node's turn,
    /// about the node, as [`outline`] and [`way`] read a carry's ends.
    fn ends_at(&self, (c, q): (Vec3, Quat)) -> R<(Xz, Xz)> {
        let d = q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose_refusal)?;
        let h = scale([d.x, d.z], self.span / 2, len([d.x, d.z]));
        Ok(([c.x + h[0], c.z + h[1]], [c.x - h[0], c.z - h[1]]))
    }

    /// The ends of its held outline ([`Carry::ends`]) with its carriers standing at `front` and `back` on the plan
    /// (µm, #6152): about the node they hold off their middle, not about their middle.
    pub fn held_ends(&self, (front, back): (Xz, Xz)) -> R<(Xz, Xz)> {
        let v = |p: Xz| Vec3::new(p[0], 0, p[1]);
        self.ends_at(self.held_off(Carry::pose_at(v(front), v(back), 0)?)?)
    }

    /// Lifts the board (#5067: a lift's track, not a jump): the board's change of parent to the frame's slot, under
    /// the transfer id `transfer`, with the frame's first sample where the held board is exactly where it lies at `lay`
    /// (its position and turn on the open ground, [`Load::lying`]), in one part. From there the node is on a lift's
    /// track ([`Hoist`], [`Carry::step`]) up into its carriers' hands, between them at carrying height, for
    /// [`hoist_time`] of the rise. Returns the track's times.
    pub fn lift(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        front: Vec3,
        back: Vec3,
        lay: (Vec3, Quat),
        transfer: Id,
    ) -> R<(Micros, Micros)> {
        self.lift_as(tree, at, front, back, lay, transfer, false)
    }

    /// Whether it was lifted by its side holds ([`Carry::lift_as`] with `kept`), whatever the angle between it and its
    /// carriers' line. A take's node is not, however far off that line its part lay.
    pub fn held_across(&self) -> bool {
        self.across
    }

    /// Its load, just lifted `kept` ([`Carry::lift_as`]), is held beside its carriers' line and not across it (#8486):
    /// off their middle and along their line, as a take's is.
    pub fn held_beside(&mut self) {
        self.across = false;
    }

    /// [`Carry::lift`] with the choice of where the node goes stated (#8446): `kept` false brings it to its carriers'
    /// middle, turned to their line, as [`Carry::lift`] does. `kept` true is for a load whose carriers stand beside
    /// it, across it from each other (two opposed side holds, [`Load::side_holds`]): the node keeps the load's own
    /// place on the plan and its own turn, goes straight up to carrying height ([`Carry::straight_up`]) and is held
    /// there off its carriers from then on ([`Carry::held`], as a take's is), so every step, the set-down and a
    /// break-off read the load's own outline at the node's turn. The caller decides which, in one place.
    #[allow(clippy::too_many_arguments)]
    pub fn lift_as(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        front: Vec3,
        back: Vec3,
        lay: (Vec3, Quat),
        transfer: Id,
        kept: bool,
    ) -> R<(Micros, Micros)> {
        // #6152: a lift still takes its load into its carriers' middle (a take goes straight up, `Carry::take_up`): a
        // loose load held off a crew's middle left a passer-by's walk round it stuck in `carry_served`'s passer test.
        let hands = Carry::pose_at(front, back, self.load.carried)?;
        let (position, orientation) = self.load.held()?;
        let from = self.load.lying(lay)?;
        // #8446: by its side holds it goes straight up from where it lies, held there off its carriers.
        let (c, q) = match kept {
            true => Carry::straight_up(from, hands),
            false => hands,
        };
        let leave = TransferRec::Leave {
            transfer,
            node: self.board,
            lineage: self.log.header.lineage,
            zone: self.log.header.zone,
            pose: Pose {
                frame: Frame {
                    node: self.activity,
                    slot: Some(SLOT),
                },
                position,
                orientation,
                support: Support::Slot,
            },
        };
        let mut entries = vec![(
            self.activity,
            self.audience,
            EffectBody::Changes(vec![ChangeRec {
                change: sample(self.activity, at, self.ground, from.0, from.1),
                rest: Rest::new(),
            }]),
        )];
        // #5453: a load lifted from rest records where it lay, once.
        if let Some(change) = origin_taken(tree, self.board) {
            entries.push((
                self.board,
                self.audience,
                EffectBody::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
            ));
        }
        entries.extend([
            (self.board, self.audience, EffectBody::Transfer(leave)),
            (
                self.activity,
                self.audience,
                EffectBody::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ),
        ]);
        self.write(tree, at, entries)?;
        // Held only once the lift is written, so a refused one leaves no offset behind.
        if kept {
            self.hold_at(hands, (c, q))?;
        }
        self.across = kept;
        self.track.push((at, c, q));
        self.span = len([front.x - back.x, front.z - back.z]);
        let t1 = at + hoist_time(c.y - from.0.y);
        let floor = self.low(from)?.min(self.low((c, q))?);
        self.hoist = Some(Hoist {
            clock: LiftClock::default(),
            phase: Phase::Lift,
            t0: at,
            t1,
            from,
            to: (c, q),
            at: from,
            rest: (self.ground, lay.0, lay.1),
            by: None,
            transfer: None,
            floor,
        });
        Ok((at, t1))
    }

    /// A take's track (#5067): the crew's node, set where its part was as it was taken (`from`: the part in its slot is
    /// exactly where it was, so its change of parent moved nothing), goes into its carriers' hands, their pose at its
    /// carrying height `to`, as a lift's does ([`Hoist`], [`Carry::step`]): one motion sample a tick, never in one
    /// step. It goes straight up from where it rests, however far that is from their middle: they reach, and it is held
    /// there off them from now on (#6152, [`Carry::held`]); but when `centred` (an unseat: a part taken out of a bay's
    /// slot comes out of it, the way a set-in goes back; or a take whose carriers do not all reach it straight up), it
    /// comes to their middle and is held there, as a lift's load is. The world chooses once, at the take. `span`: between its carriers at the take. `rest`: the ground the part was on and its place there,
    /// where a take broken off sets it back when it rested on that ground ([`Carry::back`]); one taken out of a slot or
    /// a stand goes straight down instead. It takes [`hoist_time`] of how far it goes. Returns the track's times.
    pub fn take_up(
        &mut self,
        at: Micros,
        from: (Vec3, Quat),
        to: (Vec3, Quat),
        span: i64,
        rest: (Id, Vec3, Quat),
        centred: bool,
    ) -> R<(Micros, Micros)> {
        // #6152: straight up from where it rests, its carriers reaching; held there off them from now on (a centred
        // take at their middle). Held only once the take is sure, so a refused one leaves no offset behind.
        let hands = to;
        let to = match centred {
            true => to,
            false => Carry::straight_up(from, to),
        };
        let d = |a: i64, b: i64| i128::from(a - b).pow(2);
        let far = (d(to.0.x, from.0.x) + d(to.0.y, from.0.y) + d(to.0.z, from.0.z)).isqrt();
        let t1 = at + hoist_time(i64::try_from(far).unwrap_or(i64::MAX));
        let floor = self.low(from)?.min(self.low(to)?);
        self.held = None;
        self.across = false;
        if !centred {
            self.hold_at(hands, to)?;
        }
        self.track.push((at, to.0, to.1));
        self.span = span;
        self.hoist = Some(Hoist {
            clock: LiftClock::default(),
            phase: Phase::Lift,
            t0: at,
            t1,
            from,
            to,
            at: from,
            rest,
            by: None,
            transfer: None,
            floor,
        });
        Ok((at, t1))
    }

    /// One sample of the carry's node at `p` turned `q` on its ground (#5067: a raise's track, [`raise`]), written as a
    /// step's is. Its track's last sample is this one.
    pub fn turn_to(&mut self, tree: &mut Tree, at: Micros, p: Vec3, q: Quat) -> R<()> {
        let e = (
            self.activity,
            self.audience,
            EffectBody::Changes(vec![ChangeRec {
                change: sample(self.activity, at, self.ground, p, q),
                rest: Rest::new(),
            }]),
        );
        self.write(tree, at, vec![e])?;
        match self.track.last_mut() {
            Some(last) => *last = (at, p, q),
            None => self.track.push((at, p, q)),
        }
        Ok(())
    }

    /// Puts the board at rest on `node` at `position` turned `orientation` (in its frame) at once, under the transfer id
    /// `transfer` (#5067: a part a lowering has laid down, already there): one change of parent, nothing moves.
    pub fn rest_at(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        node: Id,
        position: Vec3,
        orientation: Quat,
        transfer: Id,
    ) -> R<()> {
        let entries = self.put_entries(tree, node, position, orientation, transfer)?;
        self.write(tree, at, entries)
    }

    /// The ends of its held outline at its last sample, `(front, back)` on the open ground's plan, µm: its span apart
    /// along the sample's turn, about the node (#6152: where its carriers stood, but for the offset it is held at,
    /// [`Carry::held_ends`]). None before its first.
    pub fn ends(&self) -> R<Option<(Xz, Xz)>> {
        let Some((c, q)) = self.last() else {
            return Ok(None);
        };
        self.ends_at((c, q)).map(Some)
    }

    /// Where its carriers last had the frame: its staged step's ([`Carry::stage`]), else its last sample's.
    fn last(&self) -> Option<(Vec3, Quat)> {
        self.staged
            .map(|s| s.node)
            .or_else(|| self.track.last().map(|t| (t.1, t.2)))
    }

    /// One tick of the carry: the frame's sample where its carriers at `front` and `back` hold it (µm, the open
    /// ground's frame, [`Carry::node_at`]). The way from its
    /// last sample is checked first against `fixed`, the fixed geometry of its ground (0.135 C7, [`way`]): a step
    /// that would take the load into it is refused `carry-load-blocked` and nothing is written, so the load stays at
    /// its last sample. On a lift's track (#5067) the sample written is the lift's toward that frame, no corner of the
    /// load below the track's floor ([`Hoist::floor`]); the way is checked all the same. The check and the write are
    /// [`Carry::stage`] and [`Carry::write_staged`], apart where its carriers' own steps wait on the check (#6300). A
    /// write refused leaves the carry as when they were one: its track and lift's track as before the step, and what
    /// it began in as the check left it (read at its first step, kept from there; [`Carry::began_in`]).
    pub fn step(
        &mut self,
        tree: &mut Tree,
        at: Micros,
        front: Vec3,
        back: Vec3,
        fixed: &Fixed,
    ) -> R<()> {
        let was = (self.began_in.clone(), self.began_deep.clone(), self.hoist);
        let began = self.stage_from(at, front, back, fixed)?;
        let written = self.write_staged(tree, at);
        if written.is_err() {
            self.track.pop();
            self.hoist = was.2;
            (self.began_in, self.began_deep) = match began {
                Some((boxes, deep)) => (Some(boxes), deep),
                None => (was.0, was.1),
            };
        }
        written
    }

    /// A body stopped this step. Record only the time since the preceding decision,
    /// including any staged but unwritten step. Never change the load or its return path.
    pub fn hold_lift(&mut self, at: Micros) {
        if let Some(h) = self.hoist.as_mut().filter(|h| h.phase == Phase::Lift) {
            let last = h.clock.last.unwrap_or(h.t0);
            if at > last {
                h.clock.paused += at - last;
                h.clock.last = Some(at);
            }
            h.clock.waiting = true;
        }
    }

    /// One notice per uninterrupted wait, with the original start of the lift.
    pub fn lift_wait(&mut self) -> Option<Micros> {
        let h = self.hoist.as_mut()?;
        if !h.clock.waiting || h.clock.announced {
            return None;
        }
        h.clock.announced = true;
        Some(h.t0)
    }

    /// The actual load samples for a possible tick, including an offset grip and any lift under way.
    /// The live body check reads the same samples as staging, without changing the track or lift.
    pub fn step_samples(&self, at: Micros, node: (Vec3, Quat)) -> R<[(Vec3, Quat); 2]> {
        let lift = self.hoist.filter(|h| h.phase == Phase::Lift);
        let next = match lift {
            Some(h) => self.floored(
                h.floor,
                between(h.from, node, (h.t0, h.t1), at - h.clock.paused)?,
            )?,
            None => node,
        };
        let was = lift.map(|h| h.at).or_else(|| self.last()).unwrap_or(next);
        Ok([was, next])
    }

    /// The check of one step, and the step taken when it passes (#6300): with its carriers at `front` and `back` at
    /// `at`, the way from where they last had the frame (its staged step, else its last sample) against `fixed`,
    /// exactly as [`Carry::step`] says. Passed, the step is the carry's: what it began in and its lift's track are as
    /// after it, and its sample waits to be written ([`Carry::write_staged`], [`Carry::staged`]). Refused, nothing is
    /// taken, and it rests on what it was carried over when set down from there ([`Carry::stopped`]).
    pub fn stage(&mut self, at: Micros, front: Vec3, back: Vec3, fixed: &Fixed) -> R<()> {
        self.stage_from(at, front, back, fixed).map(|_| ())
    }

    /// [`Carry::stage`], and what it began in and how deep when this step is the first to read them (`None` when an
    /// earlier step did): a write refused after it keeps those, as [`Carry::step`] always has.
    fn stage_from(
        &mut self,
        at: Micros,
        front: Vec3,
        back: Vec3,
        fixed: &Fixed,
    ) -> R<Option<(Vec<Quad>, Vec<i64>)>> {
        if self.lowering() {
            return refuse("carry-setting-down", "the load is on its way down");
        }
        // #8766: its ground's boxes as they stand over its carriers' feet now (between them, when they stand on two
        // floors), whichever floor of its building they have walked to.
        let fixed = fixed.seen_from((front.y + back.y) / 2);
        let fixed = &*fixed;
        // #6152: the node held off its carriers as it was at the take, never re-centred on them.
        let (c, q) = self.node_at(front, back)?;
        let to = self.ends_at((c, q))?;
        // Where its carriers last had the node ([`Carry::ends`] reads its ends there), else where they have it now.
        let here = self.last().unwrap_or((c, q));
        let from = self.ends_at(here)?;
        let (plan, _) = self.load.as_held()?;
        // #5067: on a lift's track the node's sample is the lift's, toward where its carriers have the frame now.
        let lift = self.hoist.filter(|h| h.phase == Phase::Lift);
        let [was, (p, o)] = self.step_samples(at, (c, q))?;
        let mut first = None;
        if self.began_in.is_none() {
            let boxes = fixed.hits(&outline(from.0, from.1, &plan));
            let mut deep = Vec::with_capacity(boxes.len());
            for f in &boxes {
                deep.push(depth_in(fixed, &self.load, was, f)?);
            }
            first = Some((boxes.clone(), deep.clone()));
            (self.began_in, self.began_deep) = (Some(boxes), deep);
        }
        let boxes = self.began_in.clone().unwrap_or_default();
        let began: Vec<(Quad, i64)> = boxes
            .iter()
            .copied()
            .zip(self.began_deep.iter().copied())
            .collect();
        let mut but = boxes;
        let checked = step_way(fixed, &self.load, from, to, &mut but)
            .and_then(|()| no_deeper(fixed, &self.load, was, (p, o), &began, self.slack()));
        if let Err(r) = checked {
            eprintln!(
                "worldd: DBGP {} board {:?} from {from:?} to {to:?}: {}",
                at / 1000,
                self.board,
                r.detail
            );
            // Set down where it stopped, it rests on what its material was carried over (0.135 C7, #8569).
            let up = rest_top(fixed, &self.load, here, &[])?;
            let (c, q) = here;
            let under = Vec3::new(c.x, c.y - self.load.carried, c.z);
            self.stopped = Some(((under, q), up));
            return Err(r);
        }
        // Each box it still meets keeps the depth it began at (its slack is from there, never from the last step).
        let (kept, deep): (Vec<Quad>, Vec<i64>) = began
            .iter()
            .filter(|(f, _)| but.contains(f))
            .copied()
            .unzip();
        (self.began_in, self.began_deep) = (Some(kept), deep);
        // The lift's track as it was before the first step not yet written: the write that ends it says so once.
        let begun = self.staged.map_or(lift, |s| s.lift);
        if let Some(h) = lift {
            self.hoist = (at - h.clock.paused < h.t1).then_some(Hoist {
                clock: LiftClock {
                    last: Some(at),
                    paused: h.clock.paused,
                    ..LiftClock::default()
                },
                to: (c, q),
                at: (p, o),
                ..h
            });
        }
        self.staged = Some(Staged {
            node: (c, q),
            sample: (p, o),
            lift: begun,
        });
        Ok(first)
    }

    /// Writes the sample of its staged step ([`Carry::stage`]) at `at`, the node where that step has it, and counts
    /// it in the board's track; nothing when no step waits. The step was taken with its carriers' own, so it is in
    /// the track whether or not its entry is written; a refused write is returned.
    pub fn write_staged(&mut self, tree: &mut Tree, at: Micros) -> R<()> {
        let Some(Staged {
            node: (c, q),
            sample: (p, o),
            ..
        }) = self.staged.take()
        else {
            return Ok(());
        };
        self.track.push((at, c, q));
        let e = (
            self.activity,
            self.audience,
            EffectBody::Changes(vec![ChangeRec {
                change: sample(self.activity, at, self.ground, p, o),
                rest: Rest::new(),
            }]),
        );
        self.write(tree, at, vec![e])
    }

    /// Sets the board down at rest on `node`, the node both carriers stand on, between them where they stand
    /// (`front` and `back` in that node's frame, µm), for `by`'s intent and Soul (#5067: a set-down's track, not a
    /// jump): the node goes straight down from its last sample until the held board is where it rests; at the track's
    /// end ([`Carry::lower`]) the board's change of parent, under the transfer id `transfer`. Refused `carry-lifting`
    /// while its lift's track runs and `carry-setting-down` while it is already on its way down. Returns the track's
    /// times.
    #[allow(clippy::too_many_arguments)]
    pub fn set_down(
        &mut self,
        tree: &Tree,
        at: Micros,
        node: Id,
        front: Vec3,
        back: Vec3,
        by: Option<(Id, Id)>,
        transfer: Id,
    ) -> R<(Micros, Micros)> {
        self.set_down_by(tree, at, node, (front, back), by, transfer, [0, 0])
    }

    /// A joined crew giving up a blocked walk may lower beside the original
    /// spot after testing its sweep and reach. Ordinary set-downs stay exact.
    #[allow(clippy::too_many_arguments)]
    pub fn set_down_by(
        &mut self,
        tree: &Tree,
        at: Micros,
        node: Id,
        (front, back): (Vec3, Vec3),
        by: Option<(Id, Id)>,
        transfer: Id,
        shift: Xz,
    ) -> R<(Micros, Micros)> {
        match self.hoist.map(|h| h.phase) {
            Some(Phase::Lift) => return refuse("carry-lifting", "the load is on its way up"),
            Some(_) => return refuse("carry-setting-down", "the load is on its way down"),
            None => {}
        }
        // #6152: to rest under the node held off its carriers (in `node`'s frame), not under their middle.
        let (c, q) = self.node_at(front, back)?;
        let from = self.track.last().map_or((c, q), |t| (t.1, t.2));
        let height = self.load.carried;
        let floor = Vec3::new(c.x, c.y - height, c.z);
        if shift != [0, 0] && from != (c, q) {
            return refuse(UNBALANCED, "the crew moved since the landing was checked");
        }
        let times = self.lower_from(
            tree,
            at,
            node,
            from,
            height,
            (floor, q),
            Phase::SetDown,
            shift,
            by,
        )?;
        if let Some(h) = self.hoist.as_mut() {
            h.transfer = Some(transfer);
        }
        Ok(times)
    }

    /// The load's outline on the plan where a set-down by carriers at `front` and `back` (the open ground's frame, µm)
    /// rests it, as [`Carry::set_down`] does: its middle under the node held off its carriers, turned as it is held
    /// (#7129: what a set-down must find clear of every body that does not hold it). A load lying level has its own
    /// rectangle; one turned off level, the box on the plan round its corners.
    pub fn landing(&self, front: Vec3, back: Vec3) -> R<Quad> {
        self.outline(self.node_at(front, back)?)
    }

    /// The load's outline on the plan where breaking the carry off now would rest it, as [`Carry::release`] lowers it:
    /// straight down from its last sample, or from where its lift's track has the node (#7250: a leave that breaks a
    /// carry off must find it clear of every body that does not hold it, as an asked set-down must; #7259: every
    /// break-off). With no sample, from `here`, the node's pose as [`Carry::release`] is given it (a carry found riding
    /// after a restart). None when it keeps a track already (on its way down, or back along its lift to where it lay) or
    /// has no sample and no `here`.
    pub fn release_landing(&self, here: Option<(Vec3, Quat)>) -> R<Option<Quad>> {
        let from = match self.hoist {
            Some(h) if h.phase == Phase::Lift && !self.back => Some(h.at),
            Some(_) => None,
            None => self.track.last().map(|t| (t.1, t.2)).or(here),
        };
        from.map(|p| self.outline(p)).transpose()
    }

    /// The load's outline on the plan where a lift that goes back rests it: straight under its track, where it was taken up
    /// (#9242). None for any other carry, which [`Carry::release_landing`] tells of.
    pub fn back_landing(&self) -> R<Option<Quad>> {
        let back = (self.hoist).filter(|h| h.phase == Phase::Lift && self.back);
        back.map(|h| self.outline(h.at)).transpose()
    }

    /// Where breaking the carry off now would set its load down, before any step aside ([`Carry::release`]): the point
    /// on its carriers' floor under the node, and the node's turn. Under its last sample, at the carry's height above
    /// that floor; with none, under `here` (the frame's pose, its second the carriers' floor when known); on a lift's
    /// track, under where the node is, on the floor its last sample or its track's end has. None when it is on a
    /// set-down's track already, goes back along its lift, or has no sample and no `here`.
    pub fn release_under(&self, here: Option<((Vec3, Quat), Option<i64>)>) -> Option<(Vec3, Quat)> {
        match self.hoist {
            Some(h) if h.phase == Phase::Lift && !self.back => {
                let floor = match (self.track.last(), here) {
                    (Some(&(_, c, _)), _) => c.y - self.load.carried,
                    (None, Some((_, Some(f)))) => f,
                    _ => h.to.0.y - self.load.carried,
                };
                Some((Vec3::new(h.at.0.x, floor, h.at.0.z), h.at.1))
            }
            Some(_) => None,
            None => {
                let (from, height) = match (self.track.last(), here) {
                    (Some(&(_, c, q)), _) => ((c, q), self.load.carried),
                    (None, Some((p, floor))) => (p, floor.map_or(self.load.carried, |f| p.0.y - f)),
                    (None, None) => return None,
                };
                Some((Vec3::new(from.0.x, from.0.y - height, from.0.z), from.1))
            }
        }
    }

    /// The node can be between its lift's endpoints. Its actual height
    /// determines both the horizontal sweep and what it can lower onto.
    fn releasing(&self, here: Option<((Vec3, Quat), Option<i64>)>, floor: i64) -> Load {
        let at = self
            .hoist
            .map(|h| h.at.0)
            .or_else(|| self.track.last().map(|p| p.1))
            .or_else(|| here.map(|p| p.0.0));
        at.map_or(self.load, |p| self.load.at_height(p.y, floor))
    }

    /// How far above its carriers' floor the load comes to rest straight down ([`Carry::release_borne`]). None when that
    /// is not known, or its landing is chosen already.
    pub fn release_top(
        &self,
        fixed: &Fixed,
        here: Option<((Vec3, Quat), Option<i64>)>,
    ) -> Option<i64> {
        let (under, q) = self.release_under(here)?;
        let load = self.releasing(here, under.y);
        top_below(&fixed.seen_from(under.y), &load, (under, q), &[], true).ok()
    }

    /// A release straight down can balance on its highest contact. A lowering
    /// already under way and a lift that goes back along its own track have
    /// their rest already chosen. The caller judges bodies separately.
    pub fn release_borne(&self, fixed: &Fixed, here: Option<((Vec3, Quat), Option<i64>)>) -> bool {
        let Some((under, q)) = self.release_under(here) else {
            return true;
        };
        let load = self.releasing(here, under.y);
        let fixed = fixed.seen_from(under.y);
        let at = (under, q);
        match (
            top_below(&fixed, &load, at, &[], true),
            resting_outline(&self.load, at),
        ) {
            (Ok(top), Ok(ring)) => {
                borne_at_top(&fixed, top, ring) && self.box_borne(&fixed, top, at)
            }
            _ => false,
        }
    }

    /// The nearest place beside where breaking the carry off now would rest its load ([`Carry::release_landing`]) where
    /// it may rest (#7270; `rests`, given its outline there and the heights it spans resting there, judges the bodies
    /// about it, its carriers too, as its landing will for burying and contact), reached straight across at the height
    /// it is held, each 100 mm of the way meeting no body (`bodies`, those standing inside an outline) but those
    /// already under it and no fixed box of `fixed` at that height ([`Fixed::hit_but`], as a carry is judged, 0.135
    /// C7; a box lower than that is one it then comes down onto, as any release does): searched outward from there in
    /// rings 100 mm apart, sixteen ways round each, out to the load's own length, the offset on the plan, µm. None
    /// when no such place is that near, or the landing has no outline.
    ///
    /// Not judged here: whether its landing would cut a body off (`edit.would-cut-off`), which only the landing's own
    /// guard judges, off the clock (#7353): the caller asks it of each place in turn ([`Carry::clear_asides`]) before
    /// the load goes down, and the load is held meanwhile.
    pub fn clear_aside(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
    ) -> R<Option<Xz>> {
        Ok(self
            .clear_asides(here, fixed, bodies, rests, 1)?
            .first()
            .copied())
    }

    /// The first `most` places beside of [`Carry::clear_aside`], nearest first (#7353: each judged in turn by its
    /// landing's own guard, off the clock, before the load goes down).
    pub fn clear_asides(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
        most: usize,
    ) -> R<Vec<Xz>> {
        self.accepted_asides(here, fixed, bodies, |_, q, band| rests(q, band), most)
    }

    /// The places between those of [`Carry::clear_asides`] (#9719), by its rules, each a whole number of rings from
    /// `shift` along both axes ([`shift_of`]).
    pub fn asides_between(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
        most: usize,
        shift: Xz,
    ) -> R<Vec<Xz>> {
        let far = 2 * self.load.half.x.max(self.load.half.z).max(self.load.half.y);
        let rests = |_, q: &Quad, band| rests(q, band);
        let among = (far, Some(shift), None);
        self.search_asides(here, fixed, bodies, rests, most, among, None)
    }

    /// As [`Carry::clear_asides`], allowing a caller to check a
    /// candidate's actual transfer before looking for the next one.
    pub fn accepted_asides(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
    ) -> R<Vec<Xz>> {
        self.asides_within(
            here,
            fixed,
            bodies,
            rests,
            most,
            2 * self.load.half.x.max(self.load.half.z).max(self.load.half.y),
        )
    }

    /// The same checked sweep, limited to the nearest ring for a crew still
    /// in place with its hands on the load.
    pub fn near_asides(
        &self,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl Fn(&Quad, [i64; 2]) -> bool,
        most: usize,
    ) -> R<Vec<Xz>> {
        self.asides_within(
            None,
            fixed,
            bodies,
            |_, q, band| rests(q, band),
            most,
            100_000,
        )
    }

    fn asides_within(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        far: i64,
    ) -> R<Vec<Xz>> {
        self.search_asides(here, fixed, bodies, rests, most, (far, None, None), None)
    }

    /// As [`Carry::accepted_asides`], out to `far` and among those places alone that `wanted` takes by where they are:
    /// that is asked first, before anything of the way there is worked out (#9142).
    #[allow(clippy::too_many_arguments)]
    pub fn asides_where(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        far: i64,
        wanted: &dyn Fn(Xz) -> bool,
    ) -> R<Vec<Xz>> {
        let among = (far, None, Some(wanted));
        self.search_asides(here, fixed, bodies, rests, most, among, None)
    }

    /// Same plan, with an active holder. Reject impossible offsets before testing
    /// their geometry, and allow a single corner when a person bars the direct slide.
    /// With `shift`, the places between those instead ([`Carry::asides_between`]).
    #[allow(clippy::too_many_arguments)]
    pub fn around_body<'a>(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        reaches: &'a dyn Fn(Xz) -> bool,
        corner: &'a mut Corner<'a>,
        shift: Option<Xz>,
    ) -> R<Vec<Xz>> {
        let far = 2 * self.load.half.x.max(self.load.half.z).max(self.load.half.y);
        self.search_asides(
            here,
            fixed,
            bodies,
            rests,
            most,
            (far, shift, None),
            Some(Detour { reaches, corner }),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn search_asides(
        &self,
        here: Option<((Vec3, Quat), Option<i64>)>,
        fixed: &Fixed,
        bodies: impl Fn(&Quad) -> BTreeSet<Id>,
        mut rests: impl FnMut(Xz, &Quad, [i64; 2]) -> bool,
        most: usize,
        (far, shift, wanted): Among<'_>,
        mut detour: Option<Detour<'_>>,
    ) -> R<Vec<Xz>> {
        let (Some(landing), Some((under, turn))) = (
            self.release_landing(here.map(|h| h.0))?,
            self.release_under(here),
        ) else {
            return Ok(Vec::new());
        };
        // #8766: its ground's boxes as they stand over its carriers' floor, as its landing reads them.
        let fixed = fixed.seen_from(under.y);
        let fixed = &*fixed;
        let load = self.releasing(here, under.y);
        let material = resting_outline(&load, (under, turn))?;
        // The heights it spans resting `d` aside, as [`Carry::lower_from`] sets it there: from its carriers' floor, or
        // the top of a low box of `fixed` under it ([`rest_top`]), up its upright side. As [`Carry::rests_on`] on its
        // ground: `fixed` is that ground's, and a held load is carried, never among its boxes, so none are its own.
        let resting = |d: Xz| -> R<[i64; 2]> {
            let c = Vec3::new(under.x + d[0], under.y, under.z + d[1]);
            let low = under.y + top_below(fixed, &load, (c, turn), &[], true)?;
            Ok([low, low + 2 * self.load.rest])
        };
        // Sixteen ways round, ppm of a unit step (cos, sin of k * 22.5 degrees).
        const ROUND: [[i64; 2]; 16] = [
            [1_000_000, 0],
            [923_880, 382_683],
            [707_107, 707_107],
            [382_683, 923_880],
            [0, 1_000_000],
            [-382_683, 923_880],
            [-707_107, 707_107],
            [-923_880, 382_683],
            [-1_000_000, 0],
            [-923_880, -382_683],
            [-707_107, -707_107],
            [-382_683, -923_880],
            [0, -1_000_000],
            [382_683, -923_880],
            [707_107, -707_107],
            [923_880, -382_683],
        ];
        let mut found = Vec::new();
        let shifted = |d: [i64; 2]| landing.map(|p| [p[0] + d[0], p[1] + d[1]]);
        let (_, band) = load.as_held()?;
        let first = bodies(&landing);
        let clear = fixed.slide_clear(material, band);

        let free = |q: &Quad| clear(q) && bodies(q).is_subset(&first);
        // A grip that starts and finishes inside the reach circle can translate
        // by at most its diameter. Only unused rings can fund the half-angles.
        let primary = if detour.is_some() {
            far.min(2 * GRIP_REACH)
        } else {
            far
        };
        let mut secondary = Vec::new();
        let guided = detour.is_some();
        let way = |r: i64, [cx, sz]: [i64; 2]| {
            guided
                || (1..=(r + RING - 1) / RING).all(|k| {
                    let s = r.min(RING * k);
                    free(&shifted([s * cx / 1_000_000, s * sz / 1_000_000]))
                })
        };
        const HALF: [[i64; 2]; 16] = [
            [980785, 195090],
            [831470, 555570],
            [555570, 831470],
            [195090, 980785],
            [-195090, 980785],
            [-555570, 831470],
            [-831470, 555570],
            [-980785, 195090],
            [-980785, -195090],
            [-831470, -555570],
            [-555570, -831470],
            [-195090, -980785],
            [195090, -980785],
            [555570, -831470],
            [831470, -555570],
            [980785, -195090],
        ];
        // Each place as its distance and the direction it lies in, ppm of a unit step.
        let rings = |n: i64, round: [[i64; 2]; 16]| -> Vec<(i64, [i64; 2])> {
            let ring = |k: i64| round.map(|way| (RING * k, way));
            (1..=n.min(primary / RING)).flat_map(ring).collect()
        };
        let looks = match shift {
            None => [
                rings(far / RING, ROUND),
                rings(far / RING - primary / RING, HALF),
            ],
            Some(by) => [places_between(by, primary), Vec::new()],
        };
        for look in looks {
            for (r, toward) in look {
                let d = toward.map(|v| r * v / 1_000_000);
                if wanted.is_some_and(|wanted| !wanted(d)) {
                    continue;
                }
                if let Some(extra) = detour.as_ref()
                    && !(extra.reaches)(d)
                {
                    continue;
                }
                // Between the rings the place itself is asked first: most fall there, and it costs less.
                if shift.is_none() && !way(r, toward) {
                    continue;
                }
                let target = shifted(d);
                let below = resting(d)?;
                let top = below[0] - under.y;
                let contact = material.map(|p| [p[0] + d[0], p[1] + d[1]]);
                if !borne_at_top(fixed, top, contact)
                    || !self.box_borne(
                        fixed,
                        top,
                        (Vec3::new(under.x + d[0], under.y, under.z + d[1]), turn),
                    )
                    || fixed.hit_but(&target, [top, band[1]], &[]).is_some()
                    || (shift.is_some() && !way(r, toward))
                {
                    continue;
                }
                if let Some(extra) = detour.as_mut() {
                    if !rests(d, &target, below) {
                        continue;
                    }
                    let sweep = |a: Xz, b: Xz| -> Result<(), Option<Id>> {
                        let q = shifted(a);
                        let end = shifted(b);
                        let dir = [b[0] - a[0], b[1] - a[1]];
                        // A person already below can stay beneath a high leg.
                        // After separation no later leg can cross that person.
                        let allowed = bodies(&q);
                        if !allowed.is_subset(&first) {
                            return Err(None);
                        }
                        let hit = |o: &Quad| {
                            if !clear(o) {
                                return Err(None);
                            }
                            if let Some(id) = bodies(o).difference(&allowed).next() {
                                return Err(Some(*id));
                            }
                            Ok(())
                        };
                        let n = (leg_distance(dir[0], dir[1]) + RING - 1) / RING;
                        if n == 0 || n > (far + RING - 1) / RING {
                            return Err(None);
                        }
                        for k in 1..=n {
                            let p = shifted([a[0] + k * dir[0] / n, a[1] + k * dir[1] / n]);
                            hit(&p)?;
                        }
                        for i in 0..4 {
                            let j = (i + 1) % 4;
                            if i128::from(q[j][0] - q[i][0]) * i128::from(dir[1])
                                != i128::from(q[j][1] - q[i][1]) * i128::from(dir[0])
                            {
                                hit(&[q[i], q[j], end[j], end[i]])?;
                            }
                        }
                        Ok(())
                    };
                    match sweep([0, 0], d) {
                        Ok(()) => found.push(d),
                        Err(None) => continue,
                        Err(Some(id)) => {
                            if secondary.len() < most
                                && let Some(m) = (extra.corner)(d, id, &landing, below)
                                && sweep([0, 0], m).is_ok()
                                && sweep(m, d).is_ok()
                            {
                                secondary.push(d);
                            }
                        }
                    }
                } else {
                    // The track goes across at the held height before lowering.
                    // The four strips swept by the edges close gaps between probes.
                    let clear = (0..4).all(|i| {
                        let j = (i + 1) % 4;
                        let strip = [landing[i], landing[j], target[j], target[i]];
                        let edge = [landing[j][0] - landing[i][0], landing[j][1] - landing[i][1]];
                        i128::from(edge[0]) * i128::from(d[1])
                            == i128::from(edge[1]) * i128::from(d[0])
                            || free(&strip)
                    });
                    if clear && rests(d, &target, below) {
                        found.push(d);
                    }
                }
                if found.len() >= most {
                    return Ok(found);
                }
            }
            if !found.is_empty() || !secondary.is_empty() {
                break;
            }
        }
        found.extend(secondary.into_iter().take(most.saturating_sub(found.len())));
        Ok(found)
    }

    /// The outline on the plan of the load resting under its node held at `(c, q)` ([`Carry::landing`]).
    fn outline(&self, (c, q): (Vec3, Quat)) -> R<Quad> {
        let o = q.then(self.load.turn).map_err(pose_refusal)?;
        let h = self.load.half;
        let corner = |x: i64, y: i64, z: i64| -> R<Xz> {
            let v = o
                .rotate(Vec3::new(x * h.x, y * h.y, z * h.z))
                .map_err(pose_refusal)?;
            Ok([c.x + v.x, c.z + v.z])
        };
        let [_, ox, _, oz] = o.parts();
        if ox == 0 && oz == 0 {
            return Ok([
                corner(1, 0, 1)?,
                corner(1, 0, -1)?,
                corner(-1, 0, -1)?,
                corner(-1, 0, 1)?,
            ]);
        }
        let mut b = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
        for k in 0..8 {
            let s = |bit: i64| if k & bit == 0 { 1 } else { -1 };
            let p = corner(s(1), s(2), s(4))?;
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        }
        Ok([[b[0], b[1]], [b[2], b[1]], [b[2], b[3]], [b[0], b[3]]])
    }

    /// How far above the floor at `c` its load comes to rest, set down there turned `q` on `node` (0.135 C7, every
    /// set-down: the crew's, and a carry broken off as its partner leaves, its carriers drift apart, the world
    /// restarts or a step is blocked): on the top of a low box under it ([`rest_top`], the fixed geometry of `node`
    /// read now, whichever its carriers walked to, #8741), else on the floor. When that geometry cannot be read, what
    /// the step refused at this very place found ([`Carry::stopped`]); refused elsewhere or never, nothing is known but
    /// the floor its carriers stand on.
    pub fn rests_on(&self, tree: &Tree, node: Id, c: Vec3, q: Quat) -> R<i64> {
        self.rests_at_height(tree, node, c, q, &self.load, None)
    }

    fn rests_at_height(
        &self,
        tree: &Tree,
        node: Id,
        c: Vec3,
        q: Quat,
        load: &Load,
        phase: Option<Phase>,
    ) -> R<i64> {
        let Ok(fixed) = Fixed::of(tree, node) else {
            let here = self
                .stopped
                .filter(|(at, _)| node == self.ground && *at == (c, q));
            return Ok(here.map_or(0, |(_, up)| up));
        };
        // A part laid down from its bay's slot is fixed geometry itself until it is moved: its own boxes do not count.
        let own: Vec<Quad> = match (tree.handle(self.board), tree.handle(node)) {
            (Some(b), Some(g)) => crate::ground::scene::solids_under(tree, b, g)
                .map(|v| v.into_iter().map(|s| s.ring).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let fixed = fixed.seen_from(c.y);
        let top = top_below(&fixed, load, (c, q), &own, phase.is_some())?;
        // A requested set-down is at this spot. The world chooses a place
        // beside it only on a break-off, never on the crew's behalf here.
        if matches!(phase, Some(Phase::SetDown))
            && top > 0
            && !borne_at_top(&fixed, top, resting_outline(load, (c, q))?)
        {
            return refuse(
                UNBALANCED,
                format!(
                    "the load would tip here. Move it over level ground. next: carry to {crew} <x,z>, then carry set-down {crew}",
                    crew = replica::world_model::show(self.activity)
                ),
            );
        }
        Ok(top)
    }

    /// The board's leave and its arrival at rest on `node`, at `position` turned `orientation` in its frame, under
    /// `transfer`.
    fn put_entries(
        &self,
        tree: &Tree,
        node: Id,
        position: Vec3,
        orientation: Quat,
        transfer: Id,
    ) -> R<Vec<Entry>> {
        if tree.handle(node).is_none() {
            return refuse("carry-set-down-nowhere", replica::world_model::show(node));
        }
        let leave = TransferRec::Leave {
            transfer,
            node: self.board,
            lineage: self.log.header.lineage,
            zone: self.log.header.zone,
            pose: Pose {
                frame: Frame { node, slot: None },
                position,
                orientation,
                support: Support::Surface {
                    surface: node,
                    height: 0,
                },
            },
        };
        let mut out = Vec::new();
        // #5453: a load laid back where it came from is plain stock again.
        let laid = Frame { node, slot: None };
        if let Some(change) = origin_laid(tree, self.board, laid, position, orientation) {
            out.push((
                self.board,
                self.audience,
                EffectBody::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
            ));
        }
        out.extend([
            (self.board, self.audience, EffectBody::Transfer(leave)),
            (
                node,
                self.audience,
                EffectBody::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ),
        ]);
        Ok(out)
    }
}
