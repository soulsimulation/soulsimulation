//! Standing spots, approach, and a crowd around a point (Engine v2 N9, #2678): each body sent to a point gets its
//! own legal place to stand near it, so thirty sent to one point form a crowd, not a knot.
//!
//! - **Places.** Round a target, on rings [`PITCH`] apart out to [`RINGS`] of them (on out to [`OVERFLOW`], to the first
//!   ring with one, when those have none: a pond's bank), `⌊2πk⌋` places on ring `k` (so
//!   neighbours on a ring are at least about a pitch apart), the target itself ring 0. A place is kept only where the
//!   target's node has walkable ground ([`Ground::stand`]), and never in a doorway or on a stair
//!   ([`Ground::passage`]); a target in a doorway's or a stair's clearance has the nearest points [`CLEAR`] off the
//!   passage ([`Ground::in_passage_itself`], #5254; A3), so a walk there is moved off to them, and says how far
//!   (`walk.goal-moved`). That rule is about the engine's choice only: a body whose own order is to stay in a
//!   doorway is not a walker here, and nothing here refuses it.
//! - **One table per target, owned by the target's node** ([`Spots::owners`]); a place has one holder. A walker never
//!   writes it: it marks what it asks (the walk skill's `Mark::spot`), and at the start of each tick the owner reads
//!   the marks of the last tick (T1) and grants, in id order, as N8's turns do ([`Spots::write`]).
//! - **The target itself** (#5592): a target that is clear ground, that nobody holds and that is not kept for
//!   another body's room, is granted when the asker's walk reaches it, with nothing compared, however long the walk.
//!   One kept for another's room has the fine places a target off its ground has (#7483): a walk to a point another
//!   body stands beside ends as near as a body fits, not a full ring off.
//!   A body that holds another place for the target keeps it while it asks for the same order (the engine's own
//!   resends); a new order is checked once the same way, and its hold moves to the target if it passes.
//! - **Nearest**, for any other ask, is by walking, never through a wall: the free place with the least walking
//!   distance from where the asker stands ([`Ground::walk`]) plus [`WEIGHT`] times its straight gap to the target,
//!   ties by (ring, place). The walk keeps a place behind a wall far; the weight fills the rings nearest the target
//!   first. When the target is itself clear ground, a place must also be joined to it on foot: a walk between them
//!   within [`DETOUR`] times their straight gap plus a pitch. A target that is not (in a box, a wall, a doorway, on a
//!   stair, on water, off the ground) is bound to the nearest clear place beside it the same way, and so is a clear
//!   target the asker's walk does not reach (a pocket of ground walled in by a desk's legs and the chairs round it,
//!   #4072). Where the rings have no such place within [`CLOSE`] of it on its own side of every wall (a small room
//!   full of furniture), the floor that near is looked over on rings [`REACH_PITCH`] apart before one farther out is
//!   given ([`Table::refine`], #11708). Where that gives none either, its whole room is, and last the mouths of its
//!   doorways ([`Table::anywhere`], #12085): whoever is sent into a room gets in where a body can stand in it at all. A place of the overflow with a wall between it and the target is behind that wall
//!   ([`Granted::behind`]): a walk that ends out of doors is no arrival at a thing in a room.
//! - **From where its walk leaves** (0.137 trial): an asker not on a standing point (a body left a little inside an
//!   obstacle's cut, over a stump or against a basin) asks from the nearest point of the ground its walk leaves from
//!   ([`Ground::start`]), so it is never refused every target for where it stands.
//! - **Recorded as the engine's.** Each grant is an [`Entry::Grant`] with the actor the world and the cause the
//!   asker's order; the same marks give the same grants every run (integers, id order, no hashing).
//! - **Released** when its holder no longer asks for it: it left (its mark asks for another target or none,
//!   `spot-left`) or its order ended (no mark, `order-ended`), and when its walk there ended short of it, as near as
//!   the crowd allows (0.133 A2-4: no mark, `order-ended`; the body is not settled).
//! - **Bodies holding no place** (#5617). A body standing on walkable ground that asks for no place (its grant lost at
//!   a restart, which builds the bodies from the log's rows, not their asks; its walk ended short; at rest, its grant
//!   taken by a change of the ground, #5760; it rose, was born or arrived some other way), that no skill runs on, not
//!   held and in no crew counts as holding the place it stands on, by the same room as a holder of another target
//!   (#5605: both radii for two standard bodies), so nobody is granted a place on it. A holder is compared on its
//!   target's node; a body at rest, which has no target, on any node within `LEVEL` of the place's height. It stands
//!   off the ring's grid, so it can block up to three places, more than a holder's one; in a full room with no
//!   overflow that can leave none free. One seated or lying (the controller's rested bodies, which have no mark),
//!   carried or on its way keeps none. Read from the marks the tables already take, at the first ask a pass answers.
//! - **Whoever is down on the floor** (#11884): who sits or lies there, with an act running or none, takes up the floor
//!   it is on, one that lies all along its length ([`Spots::down`]). It keeps from that line the room one that stands
//!   keeps from its point (#11992), so nobody is granted a place in it or between two that lie side by side, the target's
//!   own spot neither, but to a crew's member, placed by its load, and to one walking to a thing's own place (a
//!   bed's stand point at a sleeper's feet), which has no other.
//! - **A crew's member holding a claim** (#6940). A crew's member keeps no rest room (#5605), but one at rest with a
//!   hand on what it holds is never stepped aside by the world. No place within [`HOLDER_ROOM`] of where it stands,
//!   the walk's own room for two bodies, is granted to an asker in no crew, the target's own spot neither: the walk
//!   takes the nearest other place. An asker in a crew is placed by its load; held off by a holder, its walk ends by
//!   name.
//!
//! - **A place to act from** (C15, #3447, [`within`]). A form's walk to a point a body cannot stand on goes to the
//!   nearest place within the body's reach of it, by the same rule on finer rings ([`REACH_PITCH`]), held by no one:
//!   the act is brief, and the walk keeps bodies apart. A form's walk to a thing with a footprint (its entry's
//!   bounds, [`footprint`]: a workbench, a shelf against a wall, a window in one) goes to the nearest place within
//!   that reach of its outline, not of its middle; a walk to be at a walkable one ([`walkable`]: a stage, a rug, a
//!   deck) ends on it ([`within_footprint`], #4072). When the walk reaches no such place clear of every doorway and
//!   stair, it goes to the nearest one at a doorway's mouth ([`Ground::mouth`]: within [`CLEAR`] of its end, on the
//!   room's side, never in the doorway or on a stair), as a person steps just inside a kitchen's door to reach its
//!   table when its chairs and counter leave floor only there (#5003's Eden audit). The spot tables give one only in a
//!   room with no other floor to stand on.
//!
//! - **Overflow** (0.133 A2-5, a crowded meetup ends as near as the crowd allows, never refused). When every place
//!   of a target is held or kept for another's room, and one of those its walk reaches, the asker is granted the
//!   nearest free standing point on the open ground round it ([`Ground::overflow_at`]), on rings [`PITCH`] apart out
//!   to [`OVERFLOW`], by the same cost, none within half a pitch of the target's own places nor in another body's
//!   space, and each joined on foot to the target's centre there (or, where no body stands at it, to the target's
//!   own place nearest it) within [`DETOUR`] times their straight gap plus a pitch, so never behind a wall or in a
//!   room. A target the asker cannot reach at all does not overflow: it is refused `spot-none-free` as before. It is held and released like
//!   any place, and kept across a change of the ground while its point is still one; a holder whose place a change
//!   took away is released (`ground-changed`) and named to the runner ([`Spots::revoked`]), which plans it again.
//!   The walk there ends `done`, as near as the crowd allows ([`Granted::overflow`]). One pass chooses at most
//!   [`OVERFLOW_EACH`] overflow points; the rest of a burst are answered in the passes after, never refused.
//!
//! Refusals: `spot-none-near` (no walkable place on the rings, nor on the rings past them out to [`OVERFLOW`]), `spot-none-free` (every place held or out of reach,
//! and no free standing point within [`OVERFLOW`] of the target either).
//! Not here: seats (B3), facing (B11), formations and conversation circles, spots described in words (E2), perches
//! and staying in a doorway or on a stair (E3), spots by a thing's kind (K3).

use replica::effects::{Actor, Cause, Refusal};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::world_model::show;
use std::collections::{BTreeMap, BTreeSet};

/// Between rings, and between neighbouring places on a ring, µm.
pub const PITCH: i64 = 700_000;
/// Rings round the target (ring 0 is the target).
pub const RINGS: i64 = 10;
/// No place within this of a link's end, nor within half this of its line (a flight's: and half its width; a
/// doorway's between its ends: and half its widest end), µm: the engine never stops a walker in a doorway or on a
/// stair (`walk::town::in_passage`).
pub const CLEAR: i64 = 700_000;
/// The fine rings round a target a body cannot stand at (#5254): their step and their reach, µm (within a walker's
/// 0.4 m goal tolerance), and the points on each.
pub const NEAR_PITCH: i64 = 100_000;
pub const NEAR_MOST: i64 = 400_000;
pub const NEAR_EACH: i64 = 12;
/// Beside a target nobody stands on: how far off, µm, its places are looked for on finer rings ([`Table::refine`]) before
/// one farther out is taken; and how far apart those lie at least, half a [`PITCH`].
pub const CLOSE: i64 = 2 * PITCH;
/// How far apart, µm, a straight way is looked at for a doorway on it: less than any doorway's passage is deep.
const DOORWAY_LOOK: usize = 200_000;
/// The asker's walk to each place measured so far, by its number in the table, µm; none where no way was found.
type Walks = BTreeMap<usize, Option<i64>>;

/// How many of `walks` found no way.
fn no_ways(walks: &Walks) -> usize {
    walks.values().filter(|w| w.is_none()).count()
}

/// How many places of the overflow, the cheapest first, are asked which side of a wall they are on.
const SIDES_MOST: usize = 256;
/// The fine rings around a target, in table order. Distances in µm.
/// Used also to explain a refused station, within its arrival tolerance.
pub fn fine_places(t: Vec3, within: i64) -> impl Iterator<Item = Vec3> {
    (1..=NEAR_MOST.min(within) / NEAR_PITCH)
        .map(|i| i * NEAR_PITCH)
        .flat_map(move |r| {
            (0..NEAR_EACH).map(move |j| {
                let off = Quat::from_yaw_mdeg(j * 360_000 / NEAR_EACH)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, r)))
                    .unwrap_or(Vec3::ZERO);
                Vec3::new(t.x + off.x, t.y, t.z + off.z)
            })
        })
}

/// Horizontal room (µm) for a standing pair at an ordinary or fine place.
pub fn still_room(size: Size, s: Size, fine: bool) -> i64 {
    let both = size.radius_mm() + s.radius_mm();
    let extra = if size == Size::Standard && s == Size::Standard && !fine {
        0
    } else {
        140
    };
    (both + extra) * 1000
}

/// Does a stationary body at w keep the place q for a worker of size
/// `size`? Both positions in world µm, after the ground lookup.
pub fn kept_by_standing(size: Size, q: Vec3, fine: bool, s: Size, w: Vec3) -> bool {
    (w.y - q.y).abs() < LEVEL && flat(w, q) < still_room(size, s, fine)
}

/// How far round a crowded target its overflow points lie, µm (A2-5): a walker is refused `spot-none-free` only when
/// no free standing point is within this.
pub const OVERFLOW: i64 = 15_000_000;
/// The most overflow points one pass of the tables chooses (A2-5): a burst beyond it is answered over the next passes,
/// so the other answers of a planner's batch never wait behind a crowd moment.
pub const OVERFLOW_EACH: usize = 4;
/// How often, in world time, the tables no one holds a place in are dropped (world-memory-growth): each target ever
/// asked kept its table, about 30 kB, so a world whose Souls walk to new points grew without end (8.5 MB a minute at
/// 100 walkers). A table is made again, the same, when its target is next asked.
pub const SWEEP_EVERY: Micros = 60_000_000;
/// Bodies this far apart in height stand on different levels: neither keeps the other from a place, µm.
const LEVEL: i64 = 1_000_000;
/// A place's way in (#6040). Within this of the asker, µm, a place is granted only if the asker's way in to it keeps
/// both radii and [`WAY_SLACK`] from every body at rest ([`way_in_shut`]: straight, or round the one body that alone
/// shuts the straight way and keeps the target's point or stands beside the asker, #7491, #10188); farther, only if
/// bodies at rest have not walled it in ([`walled`]) and the asker's way in to it keeps as clear of the bodies at rest
/// round the target, those among its table's places (#6776: a body beside a far asker shuts nothing, the line there is
/// not yet the walk). So the places deep in a crowd go to those who can still walk in, in the order they arrive,
/// whatever order their walks were sent in; a walker asking again from inside a crowd keeps a place beside it; and a
/// walk granted again from outside a crowd is given a place at its edge, or one farther in where one body alone shuts
/// the way and may be walked round.
pub const LANE: i64 = 6_000_000;
/// How often a walk round a body ([`way_in_shut`]) is looked at along its legs for ground to stand on, µm.
const ROUND_STEP: i64 = 250_000;
/// Kept on top of both radii along a way out of a place, µm: the walk's own slack (`skills::route::SLACK`) and a margin.
pub const WAY_SLACK: i64 = 20_000;
/// The room a crew's member holding a claim keeps where it stands from the places of walkers in no crew, µm (#6940):
/// the walk's own room for two bodies (`unstick::APART`), nearer than which no walk ends beside a body that stays.
/// Less than a body at rest keeps (both radii): a crew works within reach of others (#5605).
pub const HOLDER_ROOM: i64 = crate::unstick::APART;
/// A holder this near its place stands on it, µm: a body at rest for the others' places.
pub const ARRIVED: i64 = 100_000;
/// A holder on its way that has moved less than this, µm, for [`STUCK`] stands held (#6040).
pub const STIR: i64 = 100_000;
/// How long a holder on its way stands held before its place is looked at again, µs (#6040): before the never-stuck
/// ladder's first rung (`unstick::REROUTE`), so a walker whose way in bodies at rest have shut since its place was
/// granted is granted one it can walk to from where it stands, and never squeezes into a crowd.
pub const STUCK: Micros = 2_000_000;
/// How far a way out of a place is followed, µm, in steps of [`OPEN_STEP`]: past the ring of places round it.
pub const OPEN: i64 = 2_000_000;
pub const OPEN_STEP: i64 = 500_000;
/// The ways out of a place [`walled`] tries, as (cos, sin) × 1000: every 22.5°.
const WAYS: [(i64, i64); 16] = [
    (1000, 0),
    (924, 383),
    (707, 707),
    (383, 924),
    (0, 1000),
    (-383, 924),
    (-707, 707),
    (-924, 383),
    (-1000, 0),
    (-924, -383),
    (-707, -707),
    (-383, -924),
    (0, -1000),
    (383, -924),
    (707, -707),
    (924, -383),
];

/// How far a place may be stepped off a member at rest of the asker's own activity to clear it, µm (#6950).
pub const NUDGE: i64 = 200_000;

/// The bodies the world will not move for a walk, as one ask of the tables sees them: those at rest that ask for no
/// place (who, where in the ground's frame, class), and the crew's members holding a claim (who, where), which are
/// empty for an asker in a crew.
#[derive(Clone, Copy)]
struct Stay<'a> {
    still: &'a [(Id, Vec3, Size)],
    holders: &'a [(Id, Vec3)],
    /// Those down on the floor, each with the line it takes (#11884); empty for an asker in a crew or on its way to a
    /// thing's own place.
    down: &'a [(Id, [Vec3; 2], Size)],
    /// Per body, the thing or activity whose places it stands among ([`Spots::places_of`]).
    places_of: &'a BTreeMap<Id, Id>,
}

/// Where `asker` (of class `size`) may stand for place `p` of a table on `node`, by every body the world will not move
/// (`stay`); `None` when one keeps the place from the asker. One room for each, sized by what the body is to the asker:
///
/// - a body at rest keeps both radii (and 140 mm more for any pair but two standard bodies, or a fine place, #5617);
/// - a crew's member holding a claim keeps the walk's room for two bodies ([`HOLDER_ROOM`], #6940);
/// - one down on the floor keeps the room of a body at rest from all of the line it takes (#11884, #11992);
/// - a member at rest of the asker's own activity keeps a body's room too, but the place is stepped straight off it,
///   by at most [`NUDGE`] in all, when that leaves the point clear of every room above and on ground the asker stands
///   on (#6950): its shape's place, as near as the members allow, never inside one. A place on another node's frame
///   than the ground's, or a member standing on the place itself, is kept.
///
/// The point returned is the place's own, or the stepped one: the one every other rule of the chooser tests, and the
/// one granted.
fn stand(stay: Stay, asker: Id, size: Size, p: &Place, g: &dyn Ground, node: Id) -> Option<Vec3> {
    let fine = p.ring == 0 && p.k > 0;
    let room = |s: Size| still_room(size, s, fine);
    let level = |w: Vec3, q: Vec3| (w.y - q.y).abs() < LEVEL;
    let within = |w: Vec3, s: Size, q: Vec3| kept_by_standing(size, q, fine, s, w);
    let mine = stay.places_of.get(&asker);
    // Clear of every body that stays, each by its own room.
    let clear = |q: Vec3| {
        !stay.still.iter().any(|&(_, w, s)| within(w, s, q))
            && !stay
                .holders
                .iter()
                .any(|&(who, w)| who != asker && level(w, q) && flat(w, q) < HOLDER_ROOM)
            && !(stay.down.iter()).any(|&(who, [a, b], s)| {
                who != asker && level(a, q) && to_segment(q, a, b) < room(s)
            })
    };
    let mut q = p.world;
    for &(who, w, s) in stay.still {
        if !within(w, s, q) {
            continue;
        }
        let d = flat(w, q);
        if mine.is_none() || stay.places_of.get(&who) != mine || d == 0 || p.at != p.world {
            return None;
        }
        let c = i128::from(room(s));
        let (dx, dz) = (i128::from(q.x - w.x), i128::from(q.z - w.z));
        let d = i128::from(d);
        q = Vec3::new(
            w.x + (dx * c / d) as i64 + dx.signum() as i64,
            q.y,
            w.z + (dz * c / d) as i64 + dz.signum() as i64,
        );
    }
    let stepped = q != p.world;
    (clear(q) && (!stepped || (flat(q, p.world) <= NUDGE && g.stand(node, q).is_some())))
        .then_some(q)
}

/// Whether a body of class `size` walking straight from `from` to `to` (the ground's frame) passes within both radii
/// and [`WAY_SLACK`] of a body at rest in `rest` ahead of it (#6040): `who` itself aside, and bodies on another level
/// or behind it.
fn way_shut(rest: &[(Id, Vec3, Size)], who: Id, size: Size, from: Vec3, to: Vec3) -> bool {
    let (ex, ez) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
    let (x0, x1) = (from.x.min(to.x), from.x.max(to.x));
    let (z0, z1) = (from.z.min(to.z), from.z.max(to.z));
    rest.iter().any(|&(id, o, s)| {
        let room = (size.radius_mm() + s.radius_mm()) * 1000 + WAY_SLACK;
        // Farther than `room` outside the way's box is farther than `room` from the way.
        o.x > x0 - room
            && o.x < x1 + room
            && o.z > z0 - room
            && o.z < z1 + room
            && id != who
            && (o.y - to.y).abs() < LEVEL
            && i128::from(o.x - from.x) * ex + i128::from(o.z - from.z) * ez > 0
            && to_segment(o, from, to) < room
    })
}

/// Whether a body of class `size` at `from` has no way in to `to` (the ground's frame; #6040, #7491). Its straight way
/// in ([`way_shut`]) is open, or shut by one body at rest alone, the one that keeps the target's `point` (its room
/// takes the point in) or one that stands beside the asker (less than a [`PITCH`] past both bodies' room from `from`,
/// #10188: near enough to put every place by the target in its shadow), and a walk round that body is open: from `from`
/// straight to a point of the ring round it, along the ring's sides one way, and from a point of it straight to `to`,
/// each leg keeping both radii and [`WAY_SLACK`] from every body at rest as [`way_shut`] judges it. The ring has a
/// point at each of [`WAYS`], far enough out that each side between two keeps the room too. The walk round keeps to
/// ground: every point of the ring it uses, and a point every [`ROUND_STEP`] along each of its legs, `stands` (the
/// asker's class may stand there), so a walk round through a wall or furniture is not open. A body beside a place keeps
/// it from no one who can walk round it, from any side; a place deep in a crowd, whose straight way in crosses more
/// than one body, still goes only to those whose straight way in is clear.
fn way_in_shut(
    rest: &[(Id, Vec3, Size)],
    who: Id,
    size: Size,
    from: Vec3,
    to: Vec3,
    stands: &dyn Fn(Vec3) -> bool,
    point: Option<Vec3>,
) -> bool {
    if !way_shut(rest, who, size, from, to) {
        return false;
    }
    let mut shutting = rest
        .iter()
        .filter(|b| way_shut(std::slice::from_ref(*b), who, size, from, to));
    let (Some(&(_, o, s)), None) = (shutting.next(), shutting.next()) else {
        return true;
    };
    let room = (size.radius_mm() + s.radius_mm()) * 1000 + WAY_SLACK;
    // Only the body that keeps the target's point, one whose room (both radii) takes the point in, or one beside the
    // asker (#10188).
    let keeps = point.is_some_and(|p| (p.y - o.y).abs() < LEVEL && flat(p, o) < room);
    let beside = (from.y - o.y).abs() < LEVEL && flat(from, o) < room + PITCH;
    if !keeps && !beside {
        return true;
    }
    // Each side between two of the ring's points comes within R × cos(11.25°) (0.981, over 0.975 for the table's
    // rounding) of its middle: R keeps `room` along every side.
    let r = room * 1000 / 975 + 1_000;
    let ring: Vec<Vec3> = WAYS
        .iter()
        .map(|&(c, n)| Vec3::new(o.x + r * c / 1000, to.y, o.z + r * n / 1000))
        .collect();
    // Ground along a leg from the ring point `near` towards `far`, every [`ROUND_STEP`], and no farther than [`LANE`]
    // from the ring: past that the straight rule never judged ground either, and a long leg stays cheap.
    let on_ground = |near: Vec3, far: Vec3| {
        let len = flat(near, far);
        let n = len.min(LANE) / ROUND_STEP;
        (1..=n).all(|i| {
            let d = i * ROUND_STEP;
            let f =
                |u: i64, v: i64| u + ((i128::from(v - u) * i128::from(d)) / i128::from(len)) as i64;
            stands(Vec3::new(f(near.x, far.x), to.y, f(near.z, far.z)))
        })
    };
    let ok: Vec<bool> = ring.iter().map(|&p| stands(p)).collect();
    let open =
        |near: Vec3, far: Vec3| !way_shut(rest, who, size, near, far) && on_ground(near, far);
    let k = ring.len();
    // Each judged once: the way out to `to` from each point, and each side from point `i` to point `i + 1`.
    let out: Vec<bool> = (0..k).map(|i| ok[i] && open(ring[i], to)).collect();
    let side: Vec<bool> = (0..k)
        .map(|i| ok[i] && ok[(i + 1) % k] && open(ring[i], ring[(i + 1) % k]))
        .collect();
    (0..k)
        .filter(|&i| ok[i] && !way_shut(rest, who, size, from, ring[i]) && on_ground(ring[i], from))
        .all(|i| {
            [1, k - 1].iter().all(|&turn| {
                let mut at = i;
                for _ in 0..k {
                    if out[at] {
                        return false;
                    }
                    let next = (at + turn) % k;
                    let along = if turn == 1 { side[at] } else { side[next] };
                    if !along {
                        return true;
                    }
                    at = next;
                }
                true
            })
        })
}

/// Whether a place at `at` on `node` (at `world` in the ground's frame) is walled in for a body of class `size`
/// (#6040): no straight way out of it, [`OPEN`] long on ground a body may stand on, keeps both radii and
/// [`WAY_SLACK`] from every body at rest in `rest` (`who` itself aside, and bodies on another level). A body on the
/// place itself walls it in.
fn walled(
    g: &dyn Ground,
    node: Id,
    place: &Place,
    rest: &[(Id, Vec3, Size)],
    who: Id,
    size: Size,
) -> bool {
    let world = place.world;
    let near: Vec<(Vec3, i64)> = rest
        .iter()
        .filter(|&&(id, o, s)| {
            let far = OPEN + (size.radius_mm() + s.radius_mm()) * 1000 + WAY_SLACK;
            (o.x - world.x).abs() < far
                && (o.z - world.z).abs() < far
                && id != who
                && (o.y - world.y).abs() < LEVEL
                // `flat(o, world) < far`, without its square root.
                && i128::from(o.x - world.x).pow(2) + i128::from(o.z - world.z).pow(2) < i128::from(far).pow(2)
        })
        .map(|&(_, o, s)| (o, (size.radius_mm() + s.radius_mm()) * 1000 + WAY_SLACK))
        .collect();
    if near.is_empty() {
        return false;
    }
    !ways_out(g, node, place).iter().flatten().any(|&end| {
        near.iter()
            .all(|&(o, room)| to_segment(o, world, end) >= room)
    })
}

/// Where each of a place's [`WAYS`] out ends, [`OPEN`] on (the ground's frame), or `None` where a step of it leaves
/// ground a body may stand on. The ground alone decides them, so they are worked out once, when first needed, for the
/// table's life: tables are made again when the geometry changes ([`Spots::invalidate_geometry`]).
fn ways_out<'a>(g: &dyn Ground, node: Id, place: &'a Place) -> &'a [Option<Vec3>; 16] {
    place.ways.get_or_init(|| {
        let at = place.at;
        WAYS.map(|(c, s)| {
            let mut end = place.world;
            for k in 1..=OPEN / OPEN_STEP {
                let d = k * OPEN_STEP;
                let q = Vec3::new(at.x + c * d / 1000, at.y, at.z + s * d / 1000);
                end = g.stand(node, q)?.1;
            }
            Some(end)
        })
    })
}
/// Whether a free place of a table is kept from an asker for another body's room (#5605, #5617) or walled in by
/// bodies at rest (#6040), asked of one place at a time as the chooser weighs it.
type Kept<'a> = dyn Fn(&dyn Ground, &Place) -> bool + 'a;

/// The weight of a place's straight gap to the target against the walk to it.
pub const WEIGHT: i64 = 3;
/// A place is joined to a clear target when walked to from it within this many times their straight gap, plus a pitch.
pub const DETOUR: i64 = 2;
/// A search for a place to stand gives up after this many route searches that find no way (#4072). A place the ground
/// already knows no walk reaches ([`Ground::may_reach`], a lookup) is skipped without one and is not counted, so a
/// target cut off from the asker (a floor with no way up) costs lookups, and at most this many failed searches.
pub const MISSES_MOST: usize = 64;

/// The ground as the spot tables read it. All µm.
pub trait Ground {
    /// Where a body may stand at `p` on `node`: the point on its walkable ground there, and that point in the ground's
    /// frame; `None` off it.
    fn stand(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)>;
    /// The point of the floor `node`'s frame that lies at `w` in the ground's frame: where a walk round a body, whose
    /// points are the ground's, asks a floor with a frame of its own whether one may stand there (#10188). A ground
    /// that cannot tell says `None`, and a place on such a floor is judged by the straight way alone.
    fn local(&self, _node: Id, _w: Vec3) -> Option<Vec3> {
        None
    }
    /// Whether `p` on `node` lies in a doorway or on a stair.
    fn passage(&self, node: Id, p: Vec3) -> bool;
    /// Whether a body standing at `p` on `node` would be in a doorway or on a stair: within [`CLEAR`] of the passage
    /// (#5254; A3). A target in a passage ([`Ground::passage`]) is stood at as far off as this needs. A ground that
    /// cannot tell says [`Ground::passage`].
    fn in_passage_itself(&self, node: Id, p: Vec3) -> bool {
        self.passage(node, p)
    }
    /// Whether `p` on `node`, in a passage ([`Ground::passage`]), lies only at a doorway's mouth: within [`CLEAR`] of
    /// a doorway's end, on the room's side of it, off every line and every end but a doorway's
    /// (`walk::town::in_mouth_indexed`).
    /// A brief act may stand there when no place clear of every passage is reached ([`within`]). A ground that cannot
    /// tell says `false`.
    fn mouth(&self, _node: Id, _p: Vec3) -> bool {
        false
    }
    /// Whether [`Ground::stand`] gives the point it was asked, to the millimetre across x and z, as a walk map's spot
    /// does. Then every place of one of [`within`]'s rings lies nearer the target than any place of the next ring
    /// ([`REACH_PITCH`] apart), and with no walker to measure a walk for, the nearest place is on the first ring that
    /// has one: the rings past it are not tried (#8943). A ground that cannot tell says `false`, and every ring is
    /// tried.
    fn stands_where_asked(&self) -> bool {
        false
    }
    /// The walking distance from `a` on node `an` to `b` on node `bn`, never through a wall; `None` with no way there.
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64>;
    /// Whether a walk from `a` to `b` may find a way: `false` only when none can (no portal or link joins them),
    /// told without a route search (#4072). A ground that cannot tell says `true`.
    fn may_reach(&self, _an: Id, _a: Vec3, _bn: Id, _b: Vec3) -> bool {
        true
    }
    /// Where a crowded target `p` on `node` overflows to (A2-5): each node whose walkable ground is round it, in the
    /// order tried, and the point there. None, the default: it does not overflow.
    fn overflow_at(&self, _node: Id, _p: Vec3) -> Vec<(Id, Vec3)> {
        Vec::new()
    }
    /// Whether a walk by `body` standing at `from` (a node and the point in its frame, height included) to point `p`
    /// of `node` ends on `node` (#8964), as its own walk judges the ground there: with its own abilities (a body that
    /// may wade or swim stands in water a walker does not, #8992). A point of the open ground is walked to on the level the walk's own rule picks
    /// at that point of its plan (`walk::View::level_under`: of the open ground and the floors over it there, the one
    /// nearest the walker's own level that its walk may reach), so from a deck a point on the ground under that deck
    /// is walked to on the deck. A point of any other node is walked to on that node. Map lookups only, no route
    /// search. A ground that cannot tell says `true`.
    fn walk_ends_on(&self, _body: Id, _from: (Id, Vec3), _node: Id, _p: Vec3) -> bool {
        true
    }
    /// The walls within `far` (µm, on the level) of `at` on `node`, `at` at its floor's height: the corners, x and z of
    /// `node`'s frame, of every box that divides one side of a floor from the other ([`WALL`]), but those that hold `at`
    /// itself (the thing standing there). A ground that cannot tell names none, and no place is behind a wall.
    fn walls(&self, _node: Id, _at: Vec3, _far: i64) -> Vec<[[i64; 2]; 4]> {
        Vec::new()
    }
    /// The room of `node` that `p` lies in; none out of every room, or on a floor with none named.
    fn room(&self, _node: Id, _p: Vec3) -> Option<Id> {
        None
    }
    /// Whether `p` of `node` lies in `room`, one [`Ground::room`] named.
    fn in_room(&self, room: Id, node: Id, p: Vec3) -> bool {
        self.room(node, p) == Some(room)
    }
    /// Where an asker at `p` on `node` leaves from: where it stands, else the nearest point of the walkable ground
    /// within the walk's own reach of it (a body pressed on an obstacle's edge, its centre a hair off the ground), as
    /// [`Ground::stand`] gives it; `None` when there is none. The default: [`Ground::stand`].
    fn start(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.stand(node, p)
    }
}

/// The same geometry questions selected for one admitted footprint. Reservations are never stored here.
pub trait ClassGround {
    fn stand(&self, size: Size, node: Id, p: Vec3) -> Option<(Vec3, Vec3)>;
    /// [`Ground::local`] for a body of class `size`.
    fn local(&self, _size: Size, _node: Id, _w: Vec3) -> Option<Vec3> {
        None
    }
    fn passage(&self, size: Size, node: Id, p: Vec3) -> bool;
    /// [`Ground::walls`], the same for every class.
    fn walls(&self, _size: Size, _node: Id, _at: Vec3, _far: i64) -> Vec<[[i64; 2]; 4]> {
        Vec::new()
    }
    /// [`Ground::room`], the same for every class.
    fn room(&self, _size: Size, _node: Id, _p: Vec3) -> Option<Id> {
        None
    }
    fn in_room(&self, size: Size, room: Id, node: Id, p: Vec3) -> bool {
        self.room(size, node, p) == Some(room)
    }
    /// [`Ground::in_passage_itself`] for a body of class `size`.
    fn in_passage_itself(&self, size: Size, node: Id, p: Vec3) -> bool {
        self.passage(size, node, p)
    }
    fn mouth(&self, _size: Size, _node: Id, _p: Vec3) -> bool {
        false
    }
    fn walk(&mut self, size: Size, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64>;
    fn may_reach(&self, _size: Size, _an: Id, _a: Vec3, _bn: Id, _b: Vec3) -> bool {
        true
    }
    fn overflow_at(&self, _size: Size, _node: Id, _p: Vec3) -> Vec<(Id, Vec3)> {
        Vec::new()
    }
    /// [`Ground::walk_ends_on`] for a body of class `size`.
    fn walk_ends_on(&self, _size: Size, _body: Id, _from: (Id, Vec3), _node: Id, _p: Vec3) -> bool {
        true
    }
    fn start(&self, size: Size, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.stand(size, node, p)
    }
}
struct Selected<'a> {
    ground: &'a mut dyn ClassGround,
    size: Size,
}
impl Ground for Selected<'_> {
    fn stand(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.ground.stand(self.size, node, p)
    }
    fn local(&self, node: Id, w: Vec3) -> Option<Vec3> {
        self.ground.local(self.size, node, w)
    }
    fn passage(&self, node: Id, p: Vec3) -> bool {
        self.ground.passage(self.size, node, p)
    }
    fn in_passage_itself(&self, node: Id, p: Vec3) -> bool {
        self.ground.in_passage_itself(self.size, node, p)
    }
    fn mouth(&self, node: Id, p: Vec3) -> bool {
        self.ground.mouth(self.size, node, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.ground.walk(self.size, an, a, bn, b)
    }
    fn may_reach(&self, an: Id, a: Vec3, bn: Id, b: Vec3) -> bool {
        self.ground.may_reach(self.size, an, a, bn, b)
    }
    fn overflow_at(&self, node: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        self.ground.overflow_at(self.size, node, p)
    }
    fn walk_ends_on(&self, body: Id, from: (Id, Vec3), node: Id, p: Vec3) -> bool {
        self.ground.walk_ends_on(self.size, body, from, node, p)
    }
    fn walls(&self, node: Id, at: Vec3, far: i64) -> Vec<[[i64; 2]; 4]> {
        self.ground.walls(self.size, node, at, far)
    }
    fn room(&self, node: Id, p: Vec3) -> Option<Id> {
        self.ground.room(self.size, node, p)
    }
    fn in_room(&self, room: Id, node: Id, p: Vec3) -> bool {
        self.ground.in_room(self.size, room, node, p)
    }
    fn start(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.ground.start(self.size, node, p)
    }
}
struct Standard<'a>(&'a mut dyn Ground);
impl ClassGround for Standard<'_> {
    fn stand(&self, size: Size, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        (size == Size::Standard)
            .then(|| self.0.stand(node, p))
            .flatten()
    }
    fn local(&self, size: Size, node: Id, w: Vec3) -> Option<Vec3> {
        (size == Size::Standard)
            .then(|| self.0.local(node, w))
            .flatten()
    }
    fn passage(&self, _size: Size, node: Id, p: Vec3) -> bool {
        self.0.passage(node, p)
    }
    fn in_passage_itself(&self, _size: Size, node: Id, p: Vec3) -> bool {
        self.0.in_passage_itself(node, p)
    }
    fn mouth(&self, _size: Size, node: Id, p: Vec3) -> bool {
        self.0.mouth(node, p)
    }
    fn walk(&mut self, size: Size, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        (size == Size::Standard)
            .then(|| self.0.walk(an, a, bn, b))
            .flatten()
    }
    fn may_reach(&self, _size: Size, an: Id, a: Vec3, bn: Id, b: Vec3) -> bool {
        self.0.may_reach(an, a, bn, b)
    }
    fn overflow_at(&self, _size: Size, node: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        self.0.overflow_at(node, p)
    }
    fn walk_ends_on(&self, _size: Size, body: Id, from: (Id, Vec3), node: Id, p: Vec3) -> bool {
        self.0.walk_ends_on(body, from, node, p)
    }
    fn walls(&self, _size: Size, node: Id, at: Vec3, far: i64) -> Vec<[[i64; 2]; 4]> {
        self.0.walls(node, at, far)
    }
    fn room(&self, _size: Size, node: Id, p: Vec3) -> Option<Id> {
        self.0.room(node, p)
    }
    fn in_room(&self, _size: Size, room: Id, node: Id, p: Vec3) -> bool {
        self.0.in_room(room, node, p)
    }
    fn start(&self, size: Size, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        (size == Size::Standard)
            .then(|| self.0.start(node, p))
            .flatten()
    }
}

/// A target: a point (µm) in the frame of a node (a floor, or the open ground).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Target {
    pub node: Id,
    pub at: [i64; 3],
}

impl Target {
    pub fn new(node: Id, at: Vec3) -> Target {
        Target {
            node,
            at: [at.x, at.y, at.z],
        }
    }

    pub fn point(&self) -> Vec3 {
        Vec3::new(self.at[0], self.at[1], self.at[2])
    }
}

/// How high over the floor a box reaches that divides one side of it from the other, µm: a wall, a fence or a counter,
/// not a bed or a table.
pub const WALL: i64 = 800_000;

/// What an asker was granted: the node it stands on there, the point (µm, that node's frame), whether it is an
/// overflow point round a crowded target rather than one of the target's own places (A2-5), and whether a wall stands
/// between it and the target or it is another room, as no place on the target's own side could be walked to: a walk
/// there is no arrival.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Granted {
    pub node: Id,
    pub at: Vec3,
    pub overflow: bool,
    pub behind: bool,
}

/// One place round a target.
#[derive(Clone, Debug)]
pub struct Place {
    pub ring: u16,
    pub k: u16,
    /// Where a body stands, µm, the target node's frame.
    pub at: Vec3,
    pub holder: Option<Id>,
    /// The same point in the ground's frame.
    world: Vec3,
    /// Joined to a clear target on foot (computed on first need).
    joined: Option<bool>,
    /// A wall stands between it and the target ([`Table::sides`]).
    behind: bool,
    /// It lies in another room than the target, farther from it than [`CLOSE`] ([`Table::rooms`]).
    away: bool,
    /// Found in the target's own room ([`Table::anywhere`]): what stands between it and the target is no wall.
    inside: bool,
    /// Where one asker stood when it asked, by the target already ([`Table::where_it_stands`]): that asker's alone.
    stood: bool,
    /// Its ways out ([`ways_out`], computed on first need, #6040).
    ways: std::cell::OnceCell<[Option<Vec3>; 16]>,
}

impl Place {
    /// Whether a body there is not at the target, however near: a wall stands between, or it is another room.
    fn off(&self) -> bool {
        self.behind || self.away
    }
}

/// One target's places.
#[derive(Clone, Debug)]
pub struct Table {
    /// Whether the target is itself clear ground.
    pub clear: bool,
    pub places: Vec<Place>,
    /// Whether its places know their side of the walls ([`Table::sides`]).
    sided: bool,
    /// Whether they know their room ([`Table::rooms`]).
    roomed: bool,
    /// Whether closer places were looked for ([`Table::refine`]), and any were found.
    refined: Option<bool>,
    /// Whether the target's room was looked over for any place at all ([`Table::anywhere`]): clear of its doorways, and
    /// at their mouths.
    looked: [bool; 2],
    /// Whether that found any for one asker's sake, since the table was made.
    grown: bool,
    /// Whether walls divide every place from the target and none is in its room ([`Table::sides`]).
    divided: bool,
}

/// An asker, as its mark of the last tick says: where it stands (µm, its node's frame), what it asks, for which order,
/// and whether the world is carrying it, across a link (a stair, a doorway, #4171) or off a seat (a rise's step off, a
/// climb out): then it may stand on no floor's ground until it lands, and a new ask waits for that instead of being
/// refused.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub who: Id,
    pub order: Id,
    pub node: Id,
    pub from: Vec3,
    pub target: Target,
    pub carried: bool,
}

/// The record of the tables' changes, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// `who` was granted place (ring, k) at `to` for `target`, at a cost (µm): the engine's choice.
    Grant {
        at: Micros,
        who: Id,
        target: Target,
        place: (u16, u16),
        to: Vec3,
        cost: i64,
        cause: Cause,
        actor: Actor,
    },
    /// The place `who` held was released, and why.
    Release {
        at: Micros,
        who: Id,
        target: Target,
        place: (u16, u16),
        why: &'static str,
    },
    /// `who` asked for `target` and was refused by name.
    Refuse {
        at: Micros,
        who: Id,
        target: Target,
        name: &'static str,
    },
}

/// The spot tables, by owning node and target, with what each asker holds or was refused.
#[derive(Default)]
pub struct Spots {
    pub owners: BTreeMap<Id, BTreeMap<[i64; 3], Table>>,
    /// Every grant, release and refusal, in order, unless the record is not kept ([`Spots::forget_record`]).
    pub record: Vec<Entry>,
    /// The record is not kept.
    unrecorded: bool,
    /// Per asker: the target and place it holds.
    held: BTreeMap<Id, Held>,
    /// Geometry caches only: every class uses the one held/refused/record authority below.
    sized: BTreeMap<(Size, Target), Table>,
    invalid_geometry: bool,
    /// Per asker: the target it was refused, and the refusal's name.
    refused: BTreeMap<Id, (Target, Size, &'static str)>,
    /// Each crowded target's overflow points (A2-5), by class: for each ground round it, in the order tried, where
    /// they lie and their table.
    overflow: BTreeMap<(Size, Target), Vec<(Round, Table)>>,
    /// The askers whose place a change of the ground took away (`ground-changed`), until the runner reads them: it
    /// lets go of their old grant and plans each again ([`Spots::revoked`]).
    revoked: Vec<Id>,
    /// The bodies in a crew, as the marks of this pass say (#5605): a place one holds keeps no room from another
    /// target's places, as the world moves it with its crew's load or keeps it at its grip.
    pub crews: BTreeSet<Id>,
    /// The crew's members at rest that hold a claim, as the marks of this pass say (#6940): who, the node it stands on,
    /// where (µm, that node's frame) and its class. The world never steps one aside, so a place within
    /// [`HOLDER_ROOM`] of one is kept from an asker in no crew: its walk could end there only by moving the holder off
    /// what it holds.
    pub holding: Vec<(Id, Id, Vec3, Size)>,
    /// Whoever is down on the floor (#11884): who, the node, the line it takes there ([`crate::walk::Mark::down`]) and
    /// its class.
    pub down: Vec<(Id, Id, [Vec3; 2], Size)>,
    /// Per asker, the thing whose place it asks for, as the marks of this pass say (#5605): two places of one thing
    /// keep no room from each other, as the thing's def spaced them. Per body that asks for no place, the activity it
    /// belongs to whose places others ask for (#6950): those places keep no room from where it stands.
    pub places_of: BTreeMap<Id, Id>,
    /// Each current place walk's touch partner. Membership alone gives no such permission.
    pub place_partners: BTreeMap<Id, Id>,
    /// The world time the tables no one holds a place in were last dropped ([`SWEEP_EVERY`]).
    swept: Micros,
    /// Each holder on its way to its place (#6040): where it stood and since when, while it has moved less than
    /// [`STIR`] since.
    stood: BTreeMap<Id, (Vec3, Micros)>,
}

/// Where a crowded target's overflow points lie on one ground (A2-5): its centre there (the target's point in that
/// node's frame) and in the ground's frame, and the anchor each point must be joined to on foot: the centre where a
/// body may stand on it, else the target's own place nearest it.
#[derive(Clone, Debug)]
struct Round {
    centre: Target,
    centre_world: Vec3,
    anchor: (Id, Vec3),
    anchor_world: Vec3,
    /// The target itself, in its own node's frame, and the walls round it there: none when they divide it from every
    /// place of its own ([`Table::sides`]).
    target: Target,
    walls: Vec<[[i64; 2]; 4]>,
}

impl Round {
    /// Whether a wall stands between the target and the point `at` of the overflow's node, at `world` in the ground's
    /// frame. One the ground cannot place beside the target is behind none.
    fn behind(&self, g: &dyn Ground, at: Vec3, world: Vec3) -> bool {
        let of = self.target.node;
        let p = match self.walls.is_empty() {
            true => None,
            false if self.centre.node == of => Some(at),
            false => g.local(of, world),
        };
        p.is_some_and(|p| through(&self.walls, p, self.target.point()))
    }
}

/// Whether the straight line between two points of a floor crosses one of its `walls` ([`Ground::walls`]).
fn through(walls: &[[[i64; 2]; 4]], a: Vec3, b: Vec3) -> bool {
    (walls.iter()).any(|w| crate::reach::crosses(w, [a.x, a.z], [b.x, b.z]))
}

#[derive(Clone, Copy)]
struct Held {
    target: Target,
    /// The order it was granted or last asked for (#5592): a new order is checked once for the target itself.
    order: Id,
    index: usize,
    size: Size,
    at: Vec3,
    world: Vec3,
    place: (u16, u16),
    /// The node it stands on, and the overflow table its place is in, if it is an overflow point (A2-5).
    node: Id,
    overflow: Option<usize>,
    /// It was granted stepped off its table's place, clear of a member at rest of its activity ([`stand`], #6950): it
    /// is no longer where its thing's def spaced it, so it keeps a body's room from every other place.
    stepped: bool,
    /// A wall stands between it and the target ([`Granted::behind`]).
    behind: bool,
}

/// The straight distance in x and z, µm.
pub fn flat(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

/// The distance from `p` to the segment `a`–`b`, x and z, µm.
pub fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> i64 {
    flat(p, on_segment(p, a, b))
}

/// The point of the segment `a`–`b` nearest to `p` on the plan (x and z), at the segment's height there.
pub fn on_segment(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let (ex, ez) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let l2 = (ex * ex + ez * ez).max(1);
    let t = (i128::from(p.x - a.x) * ex + i128::from(p.z - a.z) * ez).clamp(0, l2);
    let on = |from: i64, e: i128| from + (e * t / l2) as i64;
    Vec3::new(on(a.x, ex), on(a.y, i128::from(b.y - a.y)), on(a.z, ez))
}

impl Table {
    /// The places round `target`: on walkable ground, out of doorways and off stairs. A target with no place on its
    /// [`RINGS`] (the middle of a pond wider than they reach) has the rings go on out to [`OVERFLOW`], to the first ring
    /// that has one, so a walk to it ends on its nearest bank instead of being refused (0.133 Q1).
    pub fn new(g: &dyn Ground, target: Target) -> Table {
        let t = target.point();
        let mut places = Vec::new();
        for ring in 0..=OVERFLOW / PITCH {
            if ring > RINGS && !places.is_empty() {
                break;
            }
            let n = if ring == 0 { 1 } else { 6_283 * ring / 1_000 };
            for k in 0..n {
                let off = Quat::from_yaw_mdeg(k * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, ring * PITCH)))
                    .unwrap_or(Vec3::ZERO);
                let p = Vec3::new(t.x + off.x, t.y, t.z + off.z);
                let Some((at, world)) = g.stand(target.node, p) else {
                    continue;
                };
                if g.passage(target.node, at) {
                    continue;
                }
                places.push(Place {
                    ring: ring as u16,
                    k: k as u16,
                    at,
                    holder: None,
                    world,
                    joined: None,
                    behind: false,
                    away: false,
                    inside: false,
                    stood: false,
                    ways: Default::default(),
                });
            }
        }
        let stands = g.stand(target.node, t).is_some();
        let passage = g.passage(target.node, t);
        let clear = stands && !passage;
        // #5254: a target in a doorway's or a stair's clearance (on ground a body stands on, or in the opening itself)
        // is stood at [`CLEAR`] off the passage ([`Ground::in_passage_itself`]; A3: no standing place narrows a
        // doorway or a stair for others): its places clear of it, on fine rings [`NEAR_PITCH`] apart from the target
        // itself out to twice [`CLEAR`], numbered after the target on its ring 0. The nearest is granted first, and the
        // walk says how far it was moved, and why (`walk.goal-moved`). Fine places are a body's room apart from every
        // holder, as the full rings' pitch keeps theirs (below).
        if passage {
            let mut k = 0u16;
            for i in 0..=2 * CLEAR / NEAR_PITCH {
                let n = if i == 0 {
                    1
                } else {
                    (6_283 * i / 1_000).max(NEAR_EACH)
                };
                for j in 0..n {
                    let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                        .and_then(|q| q.rotate(Vec3::new(0, 0, i * NEAR_PITCH)))
                        .unwrap_or(Vec3::ZERO);
                    let p = Vec3::new(t.x + off.x, t.y, t.z + off.z);
                    k = k.saturating_add(1);
                    let Some((at, world)) = g.stand(target.node, p) else {
                        continue;
                    };
                    // Clear of the passage by [`CLEAR`] (A3: no standing place within a walker's clearance of it).
                    if g.in_passage_itself(target.node, at) {
                        continue;
                    }
                    places.push(Place {
                        ring: 0,
                        k,
                        at,
                        holder: None,
                        world,
                        joined: None,
                        behind: false,
                        away: false,
                        inside: false,
                        stood: false,
                        ways: Default::default(),
                    });
                }
            }
        }
        // #5254: a target a body cannot stand at (off its ground) is stood at only as far off as needed: on fine rings
        // [`NEAR_PITCH`] apart out to [`NEAR_MOST`], within a walker's own goal tolerance, before the first full ring;
        // numbered after the target on its ring 0. #7483: so is a clear target kept for another body's room (both
        // radii): the walk ends as near as a body fits beside that body, not a full ring off. A held target keeps
        // every fine place in its holder's room, so a crowd still stands on the rings.
        if !passage {
            let mut k = 1u16;
            for p in fine_places(t, NEAR_MOST) {
                k += 1;
                let Some((at, world)) = g.stand(target.node, p) else {
                    continue;
                };
                if g.passage(target.node, at) {
                    continue;
                }
                places.push(Place {
                    ring: 0,
                    k,
                    at,
                    holder: None,
                    world,
                    joined: None,
                    behind: false,
                    away: false,
                    inside: false,
                    stood: false,
                    ways: Default::default(),
                });
            }
        }
        let mut table = Table {
            clear,
            places,
            sided: false,
            roomed: false,
            // One in a passage has its fine rings as far out already.
            refined: passage.then_some(false),
            looked: [false; 2],
            grown: false,
            divided: false,
        };
        if table.places.is_empty() && !table.refine(g, target) {
            let _ = table.anywhere(g, target, false) || table.anywhere(g, target, true);
            table.grown = false;
        }
        table
    }

    /// The grounds a crowded target `t` overflows onto ([`Ground::overflow_at`]), each with its points; `own` is the
    /// target's own table. A ground with no anchor (no standing at its centre and no own place) gives none.
    fn rounds(g: &dyn Ground, t: Target, own: &mut Table) -> Vec<(Round, Table)> {
        let mut walls = own.walls(g, t, OVERFLOW);
        if !own.clear {
            // Every place of the rings behind a wall: the closer ones say on which side the target lies, if any.
            let all = (own.places.iter()).all(|p| !p.inside && through(&walls, p.at, t.point()));
            if all && !own.refine(g, t) {
                walls.clear();
            }
            own.sides(g, t);
        }
        g.overflow_at(t.node, t.point())
            .into_iter()
            .filter_map(|(node, p)| {
                let worlds: Vec<Vec3> = own.places.iter().map(|q| q.world).collect();
                let tb = Table::around(g, node, p, &worlds);
                // The overflow lies on the open ground, whose frame is the ground's: its centre is `p` there.
                let (anchor, anchor_world) = match g.stand(node, p) {
                    Some((at, w)) if !g.passage(node, at) => ((node, at), w),
                    _ => {
                        let q = own
                            .places
                            .iter()
                            .filter(|q| !q.stood && !q.off())
                            .min_by_key(|q| (flat(q.world, p), q.ring, q.k))?;
                        ((t.node, q.at), q.world)
                    }
                };
                let centre_world = p;
                Some((
                    Round {
                        centre: Target::new(node, p),
                        centre_world,
                        anchor,
                        anchor_world,
                        target: t,
                        walls: walls.clone(),
                    },
                    tb,
                ))
            })
            .collect()
    }

    /// The free overflow point of round `r` nearest `ask` (whose place on the ground's frame is `a`), by the cost of
    /// [`Table::nearest`] measured to the centre, joined on foot to the anchor within [`DETOUR`] times their straight
    /// gap plus a pitch, and clear of every body in `held` (the ground's frame, and how far each keeps others off). Where
    /// a wall stands between that one and the target ([`Round::behind`]), the nearest with none, of the [`SIDES_MOST`]
    /// cheapest; without one, that one, marked so.
    fn nearest_round(
        &mut self,
        g: &mut dyn Ground,
        ask: &Ask,
        a: Vec3,
        r: &Round,
        held: &[(Vec3, i64)],
    ) -> Option<(usize, i64)> {
        let gap = |p: &Place| flat(p.world, r.centre_world);
        let mut order: Vec<(i64, u16, u16, usize)> = self
            .places
            .iter()
            .enumerate()
            .filter(|(_, p)| p.holder.is_none())
            .map(|(i, p)| (flat(p.world, a) + WEIGHT * gap(p), p.ring, p.k, i))
            .collect();
        order.sort_unstable();
        let found = self.nearest_of(g, ask, r, held, &order)?;
        let behind = |g: &dyn Ground, p: &Place| r.behind(g, p.at, p.world);
        if !behind(&*g, &self.places[found.0]) {
            self.places[found.0].behind = false;
            return Some(found);
        }
        order.truncate(SIDES_MOST);
        order.retain(|o| !behind(&*g, &self.places[o.3]));
        let (i, cost) = self.nearest_of(g, ask, r, held, &order).unwrap_or(found);
        self.places[i].behind = i == found.0;
        Some((i, cost))
    }

    /// [`Table::nearest_round`] among the places `order` (by a bound below their cost, sorted), whatever their side.
    fn nearest_of(
        &mut self,
        g: &mut dyn Ground,
        ask: &Ask,
        r: &Round,
        held: &[(Vec3, i64)],
        order: &[(i64, u16, u16, usize)],
    ) -> Option<(usize, i64)> {
        let node = r.centre.node;
        let gap = |p: &Place| flat(p.world, r.centre_world);
        let mut best: Option<(i64, u16, u16, usize)> = None;
        let mut misses = 0;
        for &(bound, ring, k, i) in order {
            if best.is_some_and(|b| bound > b.0) {
                break;
            }
            let (at, world) = (self.places[i].at, self.places[i].world);
            if held
                .iter()
                .any(|(h, c)| (h.y - world.y).abs() < LEVEL && flat(*h, world) < *c)
                || !g.may_reach(ask.node, ask.from, node, at)
            {
                continue;
            }
            let joined = *self.places[i].joined.get_or_insert_with(|| {
                g.walk(node, at, r.anchor.0, r.anchor.1)
                    .is_some_and(|w| w <= DETOUR * flat(world, r.anchor_world) + PITCH)
            });
            if !joined {
                continue;
            }
            let Some(walk) = g.walk(ask.node, ask.from, node, at) else {
                misses += 1;
                if misses >= MISSES_MOST {
                    break;
                }
                continue;
            };
            let key = (walk + WEIGHT * gap(&self.places[i]), ring, k, i);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
        best.map(|(cost, .., i)| (i, cost))
    }

    /// Whether the target's own places failed `ask` for the crowd alone (A2-5): one held by another, or kept from it
    /// for another's room (`blocked`), is one its walk reaches (and, for a clear target, joined to it). A target the
    /// asker cannot reach at all is no crowd: it does not overflow. Nor are those behind a wall from a target nobody
    /// stands on.
    fn crowded(&mut self, g: &mut dyn Ground, ask: &Ask, blocked: &Kept) -> bool {
        let Some((_, a)) = g.stand(ask.node, ask.from) else {
            return false;
        };
        let t = ask.target;
        // Places by distance; whether a free one is kept is asked only when it comes up.
        let mut taken: Vec<(i64, usize)> = self
            .places
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.stood && !p.away && (self.clear || !p.behind))
            .map(|(i, p)| (flat(p.world, a), i))
            .collect();
        taken.sort_unstable();
        let mut misses = 0;
        for (_, i) in taken {
            if self.places[i].holder.is_none() && !blocked(&*g, &self.places[i]) {
                continue;
            }
            let at = self.places[i].at;
            if !g.may_reach(ask.node, ask.from, t.node, at) || self.clear && !self.joined(g, t, i) {
                continue;
            }
            if g.walk(ask.node, ask.from, t.node, at).is_some() {
                return true;
            }
            misses += 1;
            if misses >= MISSES_MOST {
                return false;
            }
        }
        false
    }

    /// The overflow points round a crowded target (A2-5): on `node`'s walkable ground about `p`, rings [`PITCH`]
    /// apart out to [`OVERFLOW`], out of doorways and off stairs, none within half a pitch of `own` (the target's own
    /// places, the ground's frame).
    fn around(g: &dyn Ground, node: Id, p: Vec3, own: &[Vec3]) -> Table {
        let mut places = Vec::new();
        for ring in 0..=OVERFLOW / PITCH {
            let n = if ring == 0 { 1 } else { 6_283 * ring / 1_000 };
            for k in 0..n {
                let off = Quat::from_yaw_mdeg(k * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, ring * PITCH)))
                    .unwrap_or(Vec3::ZERO);
                let q = Vec3::new(p.x + off.x, p.y, p.z + off.z);
                let Some((at, world)) = g.stand(node, q) else {
                    continue;
                };
                if g.passage(node, at) || own.iter().any(|o| flat(*o, world) < PITCH / 2) {
                    continue;
                }
                places.push(Place {
                    ring: ring as u16,
                    k: k as u16,
                    at,
                    holder: None,
                    world,
                    joined: None,
                    behind: false,
                    away: false,
                    inside: false,
                    stood: false,
                    ways: Default::default(),
                });
            }
        }
        Table {
            clear: false,
            places,
            sided: false,
            roomed: false,
            refined: Some(false),
            looked: [false; 2],
            grown: false,
            divided: false,
        }
    }

    /// The free place nearest `ask` (module docs), with its cost (µm), or a refusal's name.
    fn nearest(
        &mut self,
        g: &mut dyn Ground,
        ask: &Ask,
        blocked: &Kept,
    ) -> Result<(usize, i64), &'static str> {
        if self.places.is_empty() {
            return Err("spot-none-near");
        }
        let Some((_, a)) = g.stand(ask.node, ask.from) else {
            return Err("spot-none-free");
        };
        // A clear target's own place, its first, when it is free and the asker's walk reaches it: granted, with nothing
        // compared (#5592).
        let mut unreached = false;
        self.rooms(&*g, ask.target);
        match self.itself(g, ask, blocked) {
            Some(Some(cost)) => return Ok((0, cost)),
            Some(None) => unreached = true,
            None => {}
        }
        // Of a target nobody stands on (in a box, in a doorway's clearance), those on its own side of every wall.
        if !self.clear {
            return self.nearest_own(g, ask, a, blocked);
        }
        let found = self.nearest_by(g, ask, a, blocked, None, &mut Walks::new());
        // A clear target the asker's walk does not reach (a pocket under a desk, #4072) is bound to the nearest place
        // beside it, as a target in a box is. A crowd that holds every joined place of a reached target is still
        // refused. The walk to the target is not measured again when it found no way above.
        match found {
            Err(_)
                if unreached
                    || g.walk(ask.node, ask.from, ask.target.node, ask.target.point())
                        .is_none() =>
            {
                (self.nearest_own(g, ask, a, blocked))
                    .or_else(|no| self.nearest_behind(g, ask, blocked).ok_or(no))
            }
            r => r,
        }
    }

    /// [`Table::nearest_by`] among the places on the target's own side of every wall. Where that gives none within
    /// [`CLOSE`] of it (a tight room, whose floor the rings a pitch apart miss, or one whose places there are taken),
    /// closer ones are looked for, once a table ([`Table::refine`]), and it is asked again with them. A walk may be a
    /// search across the whole world, so none is measured twice, and those that find no way are bounded over both
    /// askings: where no place within [`CLOSE`] is free they are looked for before the first, else the second is given
    /// the walks of the first.
    fn nearest_own(
        &mut self,
        g: &mut dyn Ground,
        ask: &Ask,
        a: Vec3,
        blocked: &Kept,
    ) -> Result<(usize, i64), &'static str> {
        let t = ask.target;
        self.sides(&*g, t);
        let close = |p: &Place| flat(p.at, t.point()) <= CLOSE;
        let free = |p: &Place| p.holder.is_none() && !p.stood && !p.off() && close(p);
        if self.refined.is_none()
            && !(self.places.iter()).any(|p| free(p) && !blocked(&*g, p))
            && self.refine(&*g, t)
        {
            self.sides(&*g, t);
            self.rooms(&*g, t);
        }
        if self.divided && [false, true].iter().any(|&m| self.anywhere(&*g, t, m)) {
            self.sides(&*g, t);
            self.rooms(&*g, t);
        }
        let mut walks = Walks::new();
        let mut found = self.nearest_by(g, ask, a, blocked, Some(false), &mut walks);
        if self.refined.is_none()
            && !found.is_ok_and(|(i, _)| close(&self.places[i]))
            && no_ways(&walks) < MISSES_MOST
            && self.refine(&*g, t)
        {
            self.sides(&*g, t);
            self.rooms(&*g, t);
            found = self.nearest_by(g, ask, a, blocked, Some(false), &mut walks);
        }
        // Not one of them can be walked to, and for no crowd's sake: anywhere in its room, then.
        for mouths in [false, true] {
            let shut = |(i, p): (usize, &Place)| p.stood || p.off() || walks.get(&i) == Some(&None);
            if found.is_ok()
                || no_ways(&walks) >= MISSES_MOST
                || !self.places.iter().enumerate().all(shut)
                || !self.anywhere(&*g, t, mouths)
            {
                continue;
            }
            self.sides(&*g, t);
            self.rooms(&*g, t);
            found = self.nearest_by(g, ask, a, blocked, Some(false), &mut walks);
        }
        found
    }

    /// Looks for places closer to a target `t` nobody stands on, once: on rings [`REACH_PITCH`] apart out to [`CLOSE`],
    /// on walkable ground, out of doorways and off stairs, with no wall between them and it, the nearest first and none
    /// within half a [`PITCH`] of another, so there are few to walk to. They are numbered after the fine places on its
    /// ring 0, and keep a fine place's room. Whether it has any.
    fn refine(&mut self, g: &dyn Ground, t: Target) -> bool {
        if let Some(any) = self.refined {
            return any;
        }
        let (to, walls) = (t.point(), self.walls(g, t, CLOSE));
        let mut found: Vec<Place> = Vec::new();
        let mut k = (1 + NEAR_EACH * NEAR_MOST / NEAR_PITCH) as u16;
        for ring in NEAR_MOST / REACH_PITCH + 1..=CLOSE / REACH_PITCH {
            let n = 6_283 * ring / 1_000;
            for j in 0..n {
                k += 1;
                let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, ring * REACH_PITCH)))
                    .unwrap_or(Vec3::ZERO);
                let p = Vec3::new(to.x + off.x, to.y, to.z + off.z);
                if found.iter().any(|q| flat(q.at, p) < PITCH / 2) {
                    continue;
                }
                let Some((at, world)) = g.stand(t.node, p) else {
                    continue;
                };
                if through(&walls, at, to) || g.passage(t.node, at) {
                    continue;
                }
                found.push(Place {
                    ring: 0,
                    k,
                    at,
                    holder: None,
                    world,
                    joined: None,
                    behind: false,
                    away: false,
                    inside: false,
                    stood: false,
                    ways: Default::default(),
                });
            }
        }
        let any = !found.is_empty();
        self.refined = Some(any);
        self.sided &= !any;
        self.roomed &= !any;
        self.places.append(&mut found);
        any
    }

    /// Looks for a place anywhere in the room of a target `t` that has none (a small room full of furniture), once: on
    /// rings [`REACH_PITCH`] apart from the target out to the end of its room, at most as far as its rings go, on walkable
    /// ground, none within half a [`PITCH`] of another. Clear of doorways and stairs; with `mouths`, at a doorway's mouth
    /// ([`Ground::mouth`]), for a room whose only free floor is there: whoever is sent into a room gets in where a body can
    /// stand in it at all. They are numbered on, on its ring 0, and keep a fine place's room. A target in no room has none.
    /// Whether it found any.
    fn anywhere(&mut self, g: &dyn Ground, t: Target, mouths: bool) -> bool {
        if std::mem::replace(&mut self.looked[usize::from(mouths)], true) {
            return false;
        }
        let Some(room) = Table::own_room(g, t) else {
            return false;
        };
        let to = t.point();
        let mut k = (self.places.iter().filter(|p| p.ring == 0))
            .map(|p| p.k)
            .max()
            .unwrap_or(0);
        let mut found: Vec<Place> = Vec::new();
        for ring in 1..=RINGS * PITCH / REACH_PITCH {
            let n = 6_283 * ring / 1_000;
            let mut in_it = false;
            for j in 0..n {
                let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, ring * REACH_PITCH)))
                    .unwrap_or(Vec3::ZERO);
                let p = Vec3::new(to.x + off.x, to.y, to.z + off.z);
                if !g.in_room(room, t.node, p) {
                    continue;
                }
                in_it = true;
                if found.iter().any(|q| flat(q.at, p) < PITCH / 2) {
                    continue;
                }
                let Some((at, world)) = g.stand(t.node, p) else {
                    continue;
                };
                if g.passage(t.node, at) != mouths || mouths && !g.mouth(t.node, at) {
                    continue;
                }
                k = k.saturating_add(1);
                found.push(Place {
                    ring: 0,
                    k,
                    at,
                    holder: None,
                    world,
                    joined: None,
                    behind: false,
                    away: false,
                    inside: true,
                    stood: false,
                    ways: Default::default(),
                });
            }
            if !in_it {
                break;
            }
        }
        let any = !found.is_empty();
        self.grown |= any;
        self.sided &= !any;
        self.roomed &= !any;
        self.places.append(&mut found);
        any
    }

    /// The nearest place behind a wall from a target nobody stands on, or in another room, for an asker whom neither a
    /// place on the target's own side nor one of the overflow round it took: the grant says so ([`Granted::behind`]).
    fn nearest_behind(
        &mut self,
        g: &mut dyn Ground,
        ask: &Ask,
        blocked: &Kept,
    ) -> Option<(usize, i64)> {
        if !self.places.iter().any(Place::off) {
            return None;
        }
        let (_, a) = g.stand(ask.node, ask.from)?;
        self.nearest_by(g, ask, a, blocked, Some(true), &mut Walks::new())
            .ok()
    }

    /// Marks each place a wall divides from the target `t` ([`Ground::walls`]), once a table. Where walls divide every
    /// place from it (a target inside a thing of several boxes, a full room), they say nothing of its side: then its room
    /// does, if it is in one, and a place out of that room farther off than [`CLOSE`] is marked.
    fn sides(&mut self, g: &dyn Ground, t: Target) {
        if std::mem::replace(&mut self.sided, true) {
            return;
        }
        let walls = self.walls(g, t, 0);
        let cut = |p: &Place| !p.inside && through(&walls, p.at, t.point());
        let laid = || self.places.iter().filter(|p| !p.stood);
        let all = laid().all(cut);
        let room = (all && !walls.is_empty())
            .then(|| Table::own_room(g, t))
            .flatten();
        let out = |p: &Place| room.is_some_and(|r| !g.in_room(r, t.node, p.at));
        let divided = room.is_some() && laid().all(out);
        self.divided = divided;
        for p in &mut self.places {
            p.behind = match all {
                true => out(p) && flat(p.at, t.point()) > CLOSE,
                false => cut(p),
            };
        }
    }

    /// The walls that say on which side of the target `t` a place lies: none where they divide every place from it.
    fn dividing(&self, g: &dyn Ground, t: Target) -> Vec<[[i64; 2]; 4]> {
        let mut walls = self.walls(g, t, 0);
        let laid = || self.places.iter().filter(|p| !p.stood);
        if laid().all(|p| !p.inside && through(&walls, p.at, t.point())) {
            walls.clear();
        }
        walls
    }

    /// Marks each place in another room than the target `t`, once a table: a walk to a thing in a kitchen ends in that
    /// kitchen, though the next room is seen through its doorway.
    fn rooms(&mut self, g: &dyn Ground, t: Target) {
        if std::mem::replace(&mut self.roomed, true) {
            return;
        }
        if let Some(room) = Table::own_room(g, t) {
            for p in &mut self.places {
                p.away = Table::away(g, t, room, p.at);
            }
        }
    }

    /// The room the target `t` is in. None for a point in a doorway that a body may stand on: it is as much the one
    /// room's as the other's, so a walk there may end on either side (A3). A thing beside a doorway is in its room.
    fn own_room(g: &dyn Ground, t: Target) -> Option<Id> {
        let to = t.point();
        let doorway = g.in_passage_itself(t.node, to) && g.stand(t.node, to).is_some();
        (!doorway).then(|| g.room(t.node, to)).flatten()
    }

    /// Whether the point `p` lies in another room than the target `t` in `room`: out of that room, farther off than
    /// [`CLOSE`], and the straight way there leads through a doorway. A kitchen open to the living room, with neither
    /// wall nor doorway between, is one room with it here.
    fn away(g: &dyn Ground, t: Target, room: Id, p: Vec3) -> bool {
        let from = t.point();
        let far = flat(p, from);
        if far <= CLOSE || g.in_room(room, t.node, p) {
            return false;
        }
        let on = |s: i64| {
            let part = |a: i64, b: i64| a + (b - a) / 1_000 * s / (far / 1_000);
            Vec3::new(part(from.x, p.x), part(from.y, p.y), part(from.z, p.z))
        };
        // Where the way leaves the room, to within a few millimetres: a doorway before that is not between.
        let (mut inside, mut out) = (0, far);
        while out - inside > 4_000 {
            let mid = inside.midpoint(out);
            if g.in_room(room, t.node, on(mid)) {
                inside = mid;
            } else {
                out = mid;
            }
        }
        let mut looks = (out..far).step_by(DOORWAY_LOOK);
        looks.any(|s| g.passage(t.node, on(s)))
    }

    /// Where `ask`'s body stands already, as a place of a target nobody stands on, with its cost: when no place is given
    /// it (`found`) and it is within [`CLOSE`] of the target, or the place given it lies farther off. Only on the
    /// target's own side and in its room, out of every passage, and where it has the room (`apart`) that a walk's end
    /// has beside a body that stays. So one who got up beside a table is at it, though another stands so near that no
    /// place there is free to a third.
    fn where_it_stands(
        &mut self,
        g: &dyn Ground,
        ask: &Ask,
        found: Option<usize>,
        apart: &dyn Fn(Vec3) -> bool,
    ) -> Option<(usize, i64)> {
        let t = ask.target;
        if self.clear || ask.node != t.node {
            return None;
        }
        let (at, world) = g.stand(ask.node, ask.from)?;
        let far = flat(at, t.point());
        let most = found.map_or(CLOSE, |i| flat(self.places[i].at, t.point()) - 1);
        if far > most || g.passage(t.node, at) || !apart(world) {
            return None;
        }
        let away = Table::own_room(g, t).is_some_and(|r| Table::away(g, t, r, at));
        if away || through(&self.dividing(g, t), at, t.point()) {
            return None;
        }
        let k = self
            .places
            .iter()
            .filter(|p| p.ring == 0)
            .map(|p| p.k)
            .max();
        let place = Place {
            ring: 0,
            k: k.unwrap_or(0) + 1,
            at,
            holder: None,
            world,
            joined: None,
            behind: false,
            away: false,
            inside: false,
            stood: true,
            ways: Default::default(),
        };
        // One such place nobody holds any more is written anew, so a table grows no larger than its crowd.
        let i = (self.places.iter()).position(|p| p.stood && p.holder.is_none());
        let i = i.unwrap_or(self.places.len());
        match self.places.get_mut(i) {
            Some(p) => *p = Place { k: p.k, ..place },
            None => self.places.push(place),
        }
        Some((i, WEIGHT * far))
    }

    /// Whether anybody holds one of its places.
    fn held(&self) -> bool {
        self.places.iter().any(|p| p.holder.is_some())
    }

    /// The walls round the target `t` ([`Ground::walls`]), as far out as its places lie, and at least `far` (µm).
    fn walls(&self, g: &dyn Ground, t: Target, far: i64) -> Vec<[[i64; 2]; 4]> {
        let to = t.point();
        let Some(floor) = self.places.iter().map(|p| p.at.y).min() else {
            return Vec::new();
        };
        let far = self
            .places
            .iter()
            .map(|p| flat(p.at, to))
            .fold(far, i64::max);
        g.walls(t.node, Vec3::new(to.x, floor, to.z), far)
    }

    /// A clear target's own place, its first, when it is free, not kept for another body's room and may be reached
    /// (#5592): its cost (µm) by the asker's walk, or `Some(None)` when that walk finds no way; `None` when it is not
    /// asked so. One walk measured at most.
    fn itself(&self, g: &mut dyn Ground, ask: &Ask, blocked: &Kept) -> Option<Option<i64>> {
        let own = self.places.first()?;
        (self.clear
            && (own.ring, own.k) == (0, 0)
            && own.holder.is_none()
            && !blocked(&*g, own)
            && g.may_reach(ask.node, ask.from, ask.target.node, own.at))
        .then(|| {
            g.walk(ask.node, ask.from, ask.target.node, own.at)
                .map(|walk| walk + WEIGHT * flat(own.at, ask.target.point()))
        })
    }

    /// [`Table::nearest`] from the asker's place in the ground's frame `a`: with no `side`, among the places joined on
    /// foot to the target and in its room; else among those that are off it ([`Place::off`]), or those that are not.
    /// `walks` are those measured for this ask already; the others it measures are kept there. No more than
    /// [`MISSES_MOST`] of them all find no way.
    fn nearest_by(
        &mut self,
        g: &mut dyn Ground,
        ask: &Ask,
        a: Vec3,
        blocked: &Kept,
        side: Option<bool>,
        walks: &mut Walks,
    ) -> Result<(usize, i64), &'static str> {
        let t = ask.target;
        let gap = |p: &Place| flat(p.at, t.point());
        // Free places by a bound below their cost: the straight way there plus the weighted gap. Whether one is kept
        // for another's room is asked only of the places weighed, as they come up.
        let mut order: Vec<(i64, u16, u16, usize)> = self
            .places
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.holder.is_none() && !p.stood && side.map_or(!p.away, |off| p.off() == off)
            })
            .map(|(i, p)| (flat(p.world, a) + WEIGHT * gap(p), p.ring, p.k, i))
            .collect();
        order.sort_unstable();
        let mut best: Option<(i64, u16, u16, usize)> = None;
        let mut misses = no_ways(walks);
        for (bound, ring, k, i) in order {
            if best.is_some_and(|b| bound > b.0) {
                break;
            }
            if blocked(&*g, &self.places[i]) {
                continue;
            }
            if !g.may_reach(ask.node, ask.from, t.node, self.places[i].at)
                || side.is_none() && !self.joined(g, t, i)
            {
                continue;
            }
            let at = self.places[i].at;
            let known = walks.get(&i).copied();
            let walk = known.unwrap_or_else(|| g.walk(ask.node, ask.from, t.node, at));
            walks.insert(i, walk);
            let Some(walk) = walk else {
                misses += usize::from(known.is_none());
                if misses >= MISSES_MOST {
                    break;
                }
                continue;
            };
            let key = (walk + WEIGHT * gap(&self.places[i]), ring, k, i);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
        best.map(|(cost, .., i)| (i, cost)).ok_or("spot-none-free")
    }

    /// Whether place `i` is joined on foot to the (clear) target `t`.
    fn joined(&mut self, g: &mut dyn Ground, t: Target, i: usize) -> bool {
        if let Some(j) = self.places[i].joined {
            return j;
        }
        let at = self.places[i].at;
        // Walked from the place to the target: a target on a vertex of the ground's squares is reached from every
        // side, though not every straight step leaves it.
        let j = g
            .walk(t.node, at, t.node, t.point())
            .is_some_and(|w| w <= DETOUR * flat(at, t.point()) + PITCH);
        self.places[i].joined = Some(j);
        j
    }
}

/// Where a body may stand at `p` on `node` beside the point `to` of it (#8812): on walkable ground, out of every doorway
/// and off every stair, with a walk from there to `to` of at most [`DETOUR`] times their straight gap. `None` otherwise:
/// a wall, a fence or water lies between. One walk measured at most.
pub fn beside(g: &mut dyn Ground, node: Id, p: Vec3, to: Vec3) -> Option<Vec3> {
    let (at, _) = g.stand(node, p)?;
    (!g.passage(node, at) && !walled_off(g, node, at, to)).then_some(at)
}

/// Whether a wall, a fence or water lies between `p` and `to` of `node`: [`beside`]'s rule, wherever `p` is.
fn walled_off(g: &mut dyn Ground, node: Id, p: Vec3, to: Vec3) -> bool {
    (g.walk(node, p, node, to)).is_none_or(|w| w > DETOUR * flat(p, to))
}

/// Between the rings [`within`] tries, and between neighbouring places on a ring, µm.
pub const REACH_PITCH: i64 = 100_000;

/// Where a body may stand to act at `target` (C15, #3447): the target itself when a body may stand there and the
/// asker's walk reaches it (#4072); else the
/// nearest place within `reach` of it, on rings [`REACH_PITCH`] apart (`⌊2πk⌋` places on ring `k`), on walkable
/// ground and out of doorways and off stairs, as a table's places are. Nearest as a table's nearest: the least walk
/// from `from` (the asker's node and where it stands) plus [`WEIGHT`] times the place's gap to the target, ties by
/// (ring, place), a place with no walk there skipped; with no `from`, by the gap alone. With `from` and none reached,
/// the same over the places at a doorway's mouth ([`Ground::mouth`]). `None` when no place is.
pub fn within(
    g: &mut dyn Ground,
    target: Target,
    reach: i64,
    from: Option<(Id, Vec3)>,
) -> Option<Vec3> {
    within_by(g, target, reach, from, false).or_else(|| within_by(g, target, reach, from, true))
}

/// [`within`] for any walker (#7671): with no walker to say from which side it comes, a place at a doorway's mouth
/// counts too, as a walker through that doorway finds one there. Whatever [`within`] finds for some walker, this finds
/// a place for, so its `None` holds for every walker.
pub fn within_any(g: &mut dyn Ground, target: Target, reach: i64) -> Option<Vec3> {
    within(g, target, reach, None).or_else(|| rings(g, target, reach, None, true))
}

/// What a walk right before a move is planned with, beside the stand point it goes to: where the move touches its thing
/// and from how far, and who rests about it. With another body on the stand point the walk ends on another place the
/// same move reaches from ([`past_taken`]); with something else there, so does it where the place nearest the point is
/// out of the move's reach ([`reached_from`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// Whether another body rests on the stand point.
    pub rested: bool,
    /// Who rests on the stand point, if the one who asks may be told; a refusal says "somebody" of any other.
    pub by: Option<Id>,
    /// Where the move touches the thing, x and z µm, on the floor the walk ends on.
    pub contact: [i64; 2],
    /// The corners of the thing's box there, in order, by its entry ([`footprint`]): a move reaches the nearer of the
    /// two, as its own measure does ([`crate::reach::to_thing`]).
    pub outline: Option<[[i64; 2]; 4]>,
    /// How far from that a body's feet may be for the move to reach, µm, less how near its place a walk ends.
    pub within: i64,
    /// Every body at rest about it: where it stands, and how far apart it and the walker keep at rest, µm.
    pub rests: Vec<([i64; 2], i64)>,
}

impl Taken {
    /// Whether the move reaches from `p`, its feet at most `within` off, on the same side of its contact as the stand
    /// point `stand`: of the thing's middle, for a move at the stand point itself.
    fn reaches(&self, stand: [i64; 2], p: [i64; 2], within: i64) -> bool {
        let middle = |o: [[i64; 2]; 4]| [0, 1].map(|i| (o[0][i] + o[2][i]) / 2);
        let of = (self.outline.filter(|_| stand == self.contact)).map_or(self.contact, middle);
        let from = |a: [i64; 2]| [0, 1].map(|i| i128::from(a[i] - of[i]));
        let (s, q) = (from(stand), from(p));
        (s == [0, 0] || s[0] * q[0] + s[1] * q[1] > 0)
            && (crate::reach::flat(p, self.contact))
                .min((self.outline).map_or(i64::MAX, |o| crate::reach::to_ring(p, &o)))
                <= within
    }

    /// Whether the move reaches from `p` ([`Taken::reaches`]) with every body at rest as far off as it keeps, or
    /// `most` where that is less.
    fn allows(&self, stand: [i64; 2], p: [i64; 2], most: i64) -> bool {
        self.reaches(stand, p, self.within) && self.apart(p, most)
    }

    fn apart(&self, p: [i64; 2], most: i64) -> bool {
        (self.rests.iter()).all(|&(o, apart)| crate::reach::flat(p, o) >= apart.min(most))
    }

    /// Where a body at `p`, on any side of the thing, touches it: the nearer of the move's contact and the outline.
    fn touches(&self, p: [i64; 2]) -> [i64; 2] {
        (self.outline.map(|o| crate::reach::on_ring(p, &o)))
            .filter(|e| *e != p && crate::reach::flat(p, *e) < crate::reach::flat(p, self.contact))
            .unwrap_or(self.contact)
    }

    /// Whether the move reaches from `p`, on any side of the thing, its feet at most `within` off.
    fn touched_within(&self, p: [i64; 2], within: i64) -> bool {
        let inside = (self.outline).is_some_and(|o| crate::reach::to_ring(p, &o) == 0);
        inside || crate::reach::flat(p, self.touches(p)) <= within
    }

    /// Whether the move after a walk that ends at `at` reaches from there, wherever within its tolerance it stops.
    pub fn reached_at(&self, at: Vec3) -> bool {
        self.touched_within([at.x, at.z], self.within)
    }

    /// Whether the box `ring` is the thing's own, or something on it: its middle lies in the thing's outline, or,
    /// with none, it holds the point the move touches.
    pub fn owns(&self, ring: &[[i64; 2]; 4]) -> bool {
        let middle = [0, 1].map(|i| (ring[0][i] + ring[2][i]) / 2);
        self.outline.map_or_else(
            || crate::reach::to_ring(self.contact, ring) == 0,
            |o| crate::reach::to_ring(middle, &o) == 0,
        )
    }

    /// How far from `stand` a place it allows may lie, µm, at most [`TAKEN_MOST`].
    pub(crate) fn about(&self, stand: [i64; 2]) -> i64 {
        let corners = self.outline.iter().flatten().chain([&self.contact]);
        let far = corners.map(|c| crate::reach::flat(stand, *c)).max();
        (far.unwrap_or(0) + self.within).min(TAKEN_MOST)
    }
}

/// How far from a stand point somebody rests on [`past_taken`] looks for another place, µm: the front of a thing 5 m
/// wide.
pub const TAKEN_MOST: i64 = 3_000_000;

/// How many places [`past_taken`] measures walks for in each of its passes, whatever the move's reach.
const TAKEN_TRIES: usize = 32;

/// Where a walk right before a move ends when another body rests on `target`, its stand point: where the asker stands,
/// if the move reaches from there and it is as near the stand point as any other place may be ([`Taken::about`]: a look
/// reaches across a square, and its form still says to walk up); else the place nearest as [`within`]'s is, among those
/// the move reaches from, on the stand point's side of what it touches and of every wall ([`beside`]'s rule), as far
/// from every body at rest as the two keep at rest; with none, as far as a walk passes one; with none of these clear of
/// every passage, the same at a doorway's mouth. `None` when there is no such place, or none among the nearest
/// [`TAKEN_TRIES`] of each.
pub fn past_taken(
    g: &mut dyn Ground,
    target: Target,
    taken: &Taken,
    from: (Id, Vec3),
) -> Option<Vec3> {
    let t = target.point();
    let stand = [t.x, t.z];
    let point = g.stand(target.node, t);
    let here = g.stand(from.0, from.1);
    // The move's own reach, less a millimetre for a place in whole millimetres.
    let reach = taken.within + skills::route::AT_SPOT - 1_000;
    if let Some((at, _)) = here.filter(|_| from.0 == target.node)
        && taken.reaches(stand, [at.x, at.z], reach)
        && crate::reach::flat([at.x, at.z], stand) <= taken.about(stand)
        && (point.is_none() || !walled_off(g, target.node, at, t))
    {
        return Some(at);
    }
    // One who stands on no ground (in water, off its edge), or whose own way to the point goes round a wall, gets the
    // place nearest the point: the straight line from there to a place says nothing of the walk.
    let from = here
        .map(|(_, w)| (from.0, from.1, w))
        .filter(|&(node, p, w)| {
            point.is_none_or(|(_, to)| {
                (g.walk(node, p, target.node, t)).is_some_and(|d| d <= DETOUR * flat(w, to))
            })
        });
    let clear = crate::unstick::APART + skills::route::AT_SPOT;
    [false, true].into_iter().find_map(|mouths| {
        [i64::MAX, clear].into_iter().find_map(|most| {
            let keep = |p: Vec3| taken.allows(stand, [p.x, p.z], most);
            let only = Only {
                keep: &keep,
                beside: point.is_some(),
            };
            rings_of(g, target, taken.about(stand), from, mouths, Some(only))
        })
    })
}

/// Where a walk right before a move ends when the place [`within`] finds beside `target`, its stand point, is out of
/// the move's reach (a bench stands on the point): where the asker stands, if the move reaches from there; else the
/// place nearest as [`within`]'s is, among those the move reaches from on any side of its thing, the bodies at rest and
/// a doorway's mouth judged as [`past_taken`] judges them. `open` says whether nothing stands between two points: a
/// place behind a wall is none. `None` when there is no such place, or no walk to one of the nearest [`TAKEN_TRIES`].
pub fn reached_from(
    g: &mut dyn Ground,
    target: Target,
    taken: &Taken,
    from: (Id, Vec3),
    open: &dyn Fn([i64; 2], [i64; 2]) -> bool,
) -> Option<Vec3> {
    let t = target.point();
    let here = g.stand(from.0, from.1);
    let clear = |p: [i64; 2]| open(p, taken.touches(p));
    let reach = taken.within + skills::route::AT_SPOT - 1_000;
    if let Some((at, _)) = here.filter(|_| from.0 == target.node)
        && taken.touched_within([at.x, at.z], reach)
        && clear([at.x, at.z])
    {
        return Some(at);
    }
    let from = here.map(|(_, w)| (from.0, from.1, w));
    let pass = crate::unstick::APART + skills::route::AT_SPOT;
    [false, true].into_iter().find_map(|mouths| {
        [i64::MAX, pass].into_iter().find_map(|most| {
            let keep = |p: Vec3| {
                let p = [p.x, p.z];
                taken.touched_within(p, taken.within) && taken.apart(p, most) && clear(p)
            };
            let only = Only {
                keep: &keep,
                beside: false,
            };
            rings_of(g, target, taken.about([t.x, t.z]), from, mouths, Some(only))
        })
    })
}

/// [`within`]'s two passes: without `mouths`, the target itself or the places clear of every passage; with `mouths`,
/// a walker's places at a doorway's mouth, else the target when a body may stand on it, though no walk reaches it.
fn within_by(
    g: &mut dyn Ground,
    target: Target,
    reach: i64,
    from: Option<(Id, Vec3)>,
    mouths: bool,
) -> Option<Vec3> {
    let t = target.point();
    let from = from.and_then(|(node, p)| Some((node, p, g.stand(node, p)?.1)));
    // A point a body may stand on is its own place, unless the asker's walk cannot reach it (a pocket under a desk,
    // walled in by its legs and the chairs round it, #4072): then the rings are tried, and the point is kept only
    // when none of them is reached either.
    let standable = g.stand(target.node, t).is_some();
    if !mouths {
        if standable && from.is_none_or(|(node, p, _)| g.walk(node, p, target.node, t).is_some()) {
            return Some(t);
        }
        return rings(g, target, reach, from, false);
    }
    let found = from.and_then(|_| rings(g, target, reach, from, true));
    if found.is_none() && standable {
        return Some(t);
    }
    found
}

/// A thing's footprint by its entry (#4072): the box its `geometry.bounds_mm` (whole mm `[x, y, z]`) gives, centred on
/// the thing's origin, as its four corners in the thing's own frame (µm, y 0, in order round it), and its height (µm).
/// The one rule for a thing's footprint: the reach a move at the thing is judged by and the place a form's walk to it
/// goes to ([`within_footprint`]) both read it. `None` when the entry gives no bounds.
pub fn footprint(entry: &replica::rules::json::Value) -> Option<([Vec3; 4], i64)> {
    let mm = |v: &replica::rules::json::Value| match v {
        replica::rules::json::Value::Int(n) => i64::try_from(*n).ok()?.checked_mul(1000),
        _ => None,
    };
    let [x, y, z] = entry.get("geometry")?.get("bounds_mm")?.arr()? else {
        return None;
    };
    let (x, y, z) = (mm(x)? / 2, mm(y)?, mm(z)? / 2);
    let c = |u: i64, v: i64| Vec3::new(u, 0, v);
    Some(([c(-x, -z), c(x, -z), c(x, z), c(-x, z)], y))
}

/// How far `p` is from the closed outline `ring` (its corners in order) across x and z, µm: 0 inside it.
pub fn to_outline(p: Vec3, ring: &[Vec3]) -> i64 {
    let k = ring.len();
    let mut odd = false;
    for i in 0..k {
        let (a, b) = (ring[i], ring[(i + 1) % k]);
        if (a.z > p.z) != (b.z > p.z) {
            let x = i128::from(a.x)
                + i128::from(b.x - a.x) * i128::from(p.z - a.z) / i128::from(b.z - a.z);
            if i128::from(p.x) < x {
                odd = !odd;
            }
        }
    }
    if odd {
        return 0;
    }
    (0..k)
        .map(|i| to_segment(p, ring[i], ring[(i + 1) % k]))
        .min()
        .unwrap_or(i64::MAX)
}

/// The most places [`within_footprint`] tries on one band round an outline: on a long one they are spread out, so
/// the work does not grow with its size (a court's, a hill's).
pub const BAND_PLACES: i64 = 48;

/// How far inside a walkable thing's outline a walk onto it ends at the least ([`within_footprint`] with `on`), µm: a
/// body's width, so the body stands on it, not on its edge.
pub const ON_DEPTH: i64 = 400_000;

/// Where a body may stand to be at, or act at, a thing whose footprint is `ring` (#4072: its corners in `target`'s
/// node's frame, in order round it; `target` its middle).
///
/// - **Beside it** (`on` false): the nearest place within `reach` of its outline, not of its middle, so a long
///   workbench, a shelf against a wall or a window in one is reached from wherever beside it the asker's walk gets
///   to. The places lie on bands round the outline, its edges moved out by 0, [`REACH_PITCH`], … `reach`, each edge's
///   line run on that far past both its corners.
/// - **On it** (`on`, a walkable thing a body goes to: a stage, a rug, a deck, a court): the nearest place inside its
///   outline, on bands moved in by [`ON_DEPTH`], then a pitch more each, to `reach`; with none reached, beside it as
///   above.
///
/// On each band at most [`BAND_PLACES`] places, a pitch apart or spread evenly round a longer band. Kept, as
/// [`within`]'s rings are, on walkable ground, out of doorways and off stairs. Nearest as [`within`]'s: the least walk
/// from `from` plus [`WEIGHT`] times the place's gap to the outline (0 inside it; a place off a walkable thing, its edge
/// too, counts `reach` more), ties by (band, edge, place); with no `from`, by the gap alone. With `from` and none
/// reached, the same over the band's places at a doorway's mouth ([`Ground::mouth`]). With no such place, [`within`]
/// at the middle, so a thing reached before still is.
pub fn within_footprint(
    g: &mut dyn Ground,
    target: Target,
    ring: &[Vec3],
    on: bool,
    reach: i64,
    from: Option<(Id, Vec3)>,
) -> Option<Vec3> {
    let t = target.point();
    let k = ring.len();
    let walker = from.and_then(|(node, p)| Some((node, p, g.stand(node, p)?.1)));
    // Twice the outline's signed area: its sign says which side of each edge is outside.
    let area: i128 = (0..k)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % k]);
            i128::from(a.x) * i128::from(b.z) - i128::from(b.x) * i128::from(a.z)
        })
        .sum();
    let out = if area > 0 { 1 } else { -1 };
    let lens: Vec<i64> = (0..k).map(|i| flat(ring[i], ring[(i + 1) % k])).collect();
    // The bands, by how far out each lies (in when below 0).
    let mut bands: Vec<i64> = Vec::new();
    if on {
        bands.extend(
            (0..)
                .map(|n| -ON_DEPTH - n * REACH_PITCH)
                .take_while(|d| -d <= reach),
        );
    }
    bands.extend((0..=reach / REACH_PITCH).map(|n| n * REACH_PITCH));
    // What a place's gap to the outline counts, on band `d`: off a walkable thing (its edge too), more than any place
    // on it.
    let cost = |gap: i64, d: i64| {
        if on && d >= 0 {
            WEIGHT * (gap + reach)
        } else {
            WEIGHT * gap
        }
    };
    let mut seen = BTreeSet::new();
    // Places by a bound below their cost: the straight way there plus the weighted gap. Those at a doorway's mouth are
    // tried only when none clear of every passage is reached, and only by a walker.
    let mut order: Vec<(i64, (usize, usize, i64), Vec3)> = Vec::new();
    let mut mouths: Vec<(i64, (usize, usize, i64), Vec3)> = Vec::new();
    for (band, &d) in bands.iter().enumerate() {
        let whole: i64 = lens.iter().map(|l| (l + 2 * d).max(0)).sum();
        let step = REACH_PITCH.max((whole + BAND_PLACES - 1) / BAND_PLACES);
        for i in 0..k {
            let (a, b, len) = (ring[i], ring[(i + 1) % k], lens[i]);
            if len == 0 || len + 2 * d <= 0 {
                continue;
            }
            // The edge's line moved out by `d`, at `s` µm along it from `a`.
            let scale = |e: i64, by: i64| {
                i64::try_from(i128::from(e) * i128::from(by) / i128::from(len)).unwrap_or(0)
            };
            let at = |s: i64| {
                let along = |u: i64, v: i64| u + scale(v - u, s);
                let n = |e: i64| scale(e, d);
                Vec3::new(
                    along(a.x, b.x) + out * n(b.z - a.z),
                    t.y,
                    along(a.z, b.z) - out * n(b.x - a.x),
                )
            };
            for j in 0..=(len + 2 * d) / step {
                let p = at(j * step - d);
                // A place on a band in is as deep inside as the band (not past the far side of a narrow thing).
                let shallow = || {
                    (0..k)
                        .map(|e| to_segment(p, ring[e], ring[(e + 1) % k]))
                        .min()
                        .is_none_or(|x| x < -d - 1)
                };
                if to_outline(p, ring) > reach || (d < 0 && shallow()) {
                    continue;
                }
                let Some((at, world)) = g.stand(target.node, p) else {
                    continue;
                };
                if !seen.insert([at.x, at.y, at.z]) {
                    continue;
                }
                let list = if !g.passage(target.node, at) {
                    &mut order
                } else if walker.is_some() && g.mouth(target.node, at) {
                    &mut mouths
                } else {
                    continue;
                };
                list.push((
                    cost(to_outline(at, ring), d) + walker.map_or(0, |(_, _, w)| flat(world, w)),
                    (band, i, j),
                    at,
                ));
            }
        }
    }
    let pick = |g: &mut dyn Ground, mut order: Vec<(i64, (usize, usize, i64), Vec3)>| {
        order.sort_unstable_by_key(|&(bound, key, _)| (bound, key));
        match walker {
            None => order.first().map(|o| o.2),
            Some((node, p, _)) => {
                let mut best: Option<(i64, (usize, usize, i64), Vec3)> = None;
                let mut misses = 0;
                for (bound, key, at) in order {
                    if best.is_some_and(|b| bound > b.0) {
                        break;
                    }
                    // As `within`'s rings: a place the ground knows no walk reaches costs no search and no miss.
                    if !g.may_reach(node, p, target.node, at) {
                        continue;
                    }
                    let Some(walk) = g.walk(node, p, target.node, at) else {
                        misses += 1;
                        if misses >= MISSES_MOST {
                            break;
                        }
                        continue;
                    };
                    let c = walk + cost(to_outline(at, ring), bands[key.0]);
                    if best.is_none_or(|b| (c, key) < (b.0, b.1)) {
                        best = Some((c, key, at));
                    }
                }
                best.map(|b| b.2)
            }
        }
    };
    // None clear found (the bands are sampled, and a search gives up after [`MISSES_MOST`] misses): [`within`] at the
    // middle, so a thing reached before is still reached; then a doorway's mouth, on the bands and at the middle. A
    // target cut off from the asker costs it lookups, not searches.
    pick(g, order)
        .or_else(|| within_by(g, target, reach, from, false))
        .or_else(|| pick(g, mouths))
        .or_else(|| within_by(g, target, reach, from, true))
}

/// Whether a body goes onto a thing to be at it (#4072), by its entry: it is a place (`owner: place`: a deck, a pier, a
/// terrace); it has an area that allows `stand`; it is no taller than a step ([`crate::ground::STEP`]) and wide enough
/// to stand on (a rug, a mat; not a bowl); or a slot a body stands in (one that admits a body with no posture) lies inside its footprint (a stage's spots, a
/// court's sides). A bed (its mattress allows only `lie` and `sit`) and a pool table (its players' slots stand round
/// it) are not. A walk to be at a walkable thing ends on it ([`within_footprint`] with `on`).
pub fn walkable(entry: &replica::rules::json::Value) -> bool {
    use replica::rules::json::Value as J;
    let mm = |v: &J| match v {
        J::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    };
    let place = entry.get("owner").and_then(J::str) == Some("place");
    let stand = match entry.get("areas") {
        Some(J::Obj(areas)) => areas
            .iter()
            .any(|(_, a)| a.get("allows").and_then(|x| x.get("stand")).is_some()),
        _ => false,
    };
    let bounds = entry
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .and_then(J::arr)
        .and_then(|b| match b {
            [x, y, z] => Some([mm(x)?, mm(y)?, mm(z)?]),
            _ => None,
        });
    // Low, and wide enough to stand on a body's width in from its edge (not a bowl).
    let wide = 2 * ON_DEPTH / 1000;
    let low = bounds.is_some_and(|[x, y, z]| y <= crate::ground::STEP && x >= wide && z >= wide);
    let standing = match (entry.get("slots"), bounds) {
        (Some(J::Obj(slots)), Some([x, _, z])) => slots.iter().any(|(_, s)| {
            let inside = match s.get("at_mm").and_then(J::arr) {
                Some([sx, _, sz]) => {
                    mm(sx).is_some_and(|v| 2 * v.abs() <= x)
                        && mm(sz).is_some_and(|v| 2 * v.abs() <= z)
                }
                _ => false,
            };
            s.get("admits").and_then(J::str) == Some("body") && s.get("posture").is_none() && inside
        }),
        _ => false,
    };
    place || stand || low || standing
}

/// [`within`]'s rings: the place within `reach` of `target` nearest by the asker's walk, or by the gap alone; with
/// `mouths`, of the places at a doorway's mouth ([`Ground::mouth`]) instead of those clear of every passage.
fn rings(
    g: &mut dyn Ground,
    target: Target,
    reach: i64,
    from: Option<(Id, Vec3, Vec3)>,
    mouths: bool,
) -> Option<Vec3> {
    rings_of(g, target, reach, from, mouths, None)
}

/// The places [`rings_of`] looks at: those `keep` keeps, and with `beside` those on the target's side of every wall
/// ([`beside`]); it measures walks for the first [`TAKEN_TRIES`] of them.
struct Only<'a> {
    keep: &'a dyn Fn(Vec3) -> bool,
    beside: bool,
}

/// [`rings`], of the places `only` leaves.
fn rings_of(
    g: &mut dyn Ground,
    target: Target,
    reach: i64,
    from: Option<(Id, Vec3, Vec3)>,
    mouths: bool,
    only: Option<Only<'_>>,
) -> Option<Vec3> {
    let keep = |p: Vec3| only.as_ref().is_none_or(|o| (o.keep)(p));
    let t = target.point();
    // Places by a bound below their cost: the straight way there plus the weighted gap.
    let mut order: Vec<(i64, i64, i64, Vec3)> = Vec::new();
    // With no walker a place's cost is its gap alone, and a ring's places are all nearer than the next ring's.
    let nearest_ring = from.is_none() && g.stands_where_asked() && only.is_none();
    for ring in 1..=reach / REACH_PITCH {
        if nearest_ring && !order.is_empty() {
            break;
        }
        let n = 6_283 * ring / 1_000;
        for k in 0..n {
            let off = Quat::from_yaw_mdeg(k * 360_000 / n)
                .and_then(|q| q.rotate(Vec3::new(0, 0, ring * REACH_PITCH)))
                .unwrap_or(Vec3::ZERO);
            let p = Vec3::new(t.x + off.x, t.y, t.z + off.z);
            if !keep(p) {
                continue;
            }
            let Some((at, world)) = g.stand(target.node, p).filter(|(at, _)| keep(*at)) else {
                continue;
            };
            let kept = if mouths {
                g.mouth(target.node, at)
            } else {
                !g.passage(target.node, at)
            };
            if !kept {
                continue;
            }
            let gap = WEIGHT * flat(at, t);
            order.push((
                gap + from.map_or(0, |(_, _, a)| flat(world, a)),
                ring,
                k,
                at,
            ));
        }
    }
    order.sort_unstable_by_key(|&(bound, ring, k, _)| (bound, ring, k));
    let beside = only.as_ref().is_some_and(|o| o.beside);
    let tries = only.as_ref().map_or(usize::MAX, |_| TAKEN_TRIES);
    let Some((node, p, _)) = from else {
        return (order.into_iter().map(|o| o.3).take(tries))
            .find(|&at| !beside || !walled_off(g, target.node, at, t));
    };
    let mut best: Option<(i64, i64, i64, Vec3)> = None;
    let (mut misses, mut tried) = (0, 0);
    for (bound, ring, k, at) in order {
        if tried == tries || best.is_some_and(|b| bound > b.0) {
            break;
        }
        if !g.may_reach(node, p, target.node, at) {
            continue;
        }
        tried += 1;
        if beside && walled_off(g, target.node, at, t) {
            continue;
        }
        let Some(walk) = g.walk(node, p, target.node, at) else {
            misses += 1;
            if misses >= MISSES_MOST {
                break;
            }
            continue;
        };
        let key = (walk + WEIGHT * flat(at, t), ring, k, at);
        if best.is_none_or(|b| (key.0, key.1, key.2) < (b.0, b.1, b.2)) {
            best = Some(key);
        }
    }
    best.map(|b| b.3)
}

impl Spots {
    pub fn new() -> Spots {
        Spots::default()
    }

    /// Stops keeping the record, and drops what was kept (#2803). The record is one entry for each grant, release and
    /// refusal, which nothing drains; only tests read it. A world that runs for days (`worldd`) keeps none: at 1,000
    /// agents the record grew by about a megabyte a minute. The tables, what each asker holds and every answer are the
    /// same with or without it.
    pub fn forget_record(&mut self) {
        self.unrecorded = true;
        self.record = Vec::new();
    }

    /// Prepared geometry changed; retain shared physical holders until they are revalidated against it.
    pub fn invalidate_geometry(&mut self) {
        self.owners.clear();
        self.sized.clear();
        self.overflow.clear();
        self.refused.clear();
        self.invalid_geometry = true;
    }

    /// The table of `target`, if its owner has made one.
    pub fn table(&self, target: &Target) -> Option<&Table> {
        self.owners.get(&target.node)?.get(&target.at)
    }

    /// What `who`, asking for `target`, was given: the place to stand (µm, the target node's frame) or a refusal's
    /// name; `None` until its ask is read.
    pub fn of(&self, who: Id, target: &Target) -> Option<Result<Vec3, &'static str>> {
        self.granted(who, target).map(|r| r.map(|g| g.at))
    }

    /// The askers whose place a change of the ground took away since the last call (A2-5's review): each lets go of
    /// its grant and is planned again from the place it is granted next.
    pub fn revoked(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.revoked)
    }

    /// As [`Spots::of`], with the node the place stands on and whether it is an overflow point (A2-5).
    pub fn granted(&self, who: Id, target: &Target) -> Option<Result<Granted, &'static str>> {
        if let Some(held) = self.held.get(&who)
            && &held.target == target
        {
            return Some(Ok(Granted {
                node: held.node,
                at: held.at,
                overflow: held.overflow.is_some(),
                behind: held.behind,
            }));
        }
        match self.refused.get(&who) {
            Some((t, _, name)) if t == target => Some(Err(*name)),
            _ => None,
        }
    }

    /// The owners read the asks of the last tick (in id order) and write their tables for world time `at`: release
    /// what no ask holds any more, then grant each new ask its nearest free place.
    pub fn write(&mut self, g: &mut dyn Ground, asks: &[Ask], at: Micros) -> Result<(), Refusal> {
        self.write_sized(
            &mut Standard(g),
            &asks
                .iter()
                .map(|a| (*a, Size::Standard))
                .collect::<Vec<_>>(),
            &[],
            at,
        )
    }

    /// One release/grant pass in the existing caller order, with shared physical occupancy across class caches.
    /// `others` are the bodies that ask for no place (#5617): each as its mark gives it (who, the node it stands on,
    /// where, µm, that node's frame) and its class. Where one stands on walkable ground, no place within both bodies'
    /// radii of it is granted, as if it held one there: a body standing on a point it holds no place for (its grant lost at
    /// a restart, its walk ended short, it rose or arrived another way) is never given to another to stand on.
    pub fn write_sized(
        &mut self,
        grounds: &mut dyn ClassGround,
        asks: &[(Ask, Size)],
        others: &[(Id, Id, Vec3, Size)],
        at: Micros,
    ) -> Result<(), Refusal> {
        // Where each body that asks for no place stands, in the ground's frame, and its class; one the ground gives no
        // start keeps no place from anyone here (seated and lying bodies are not among `others`: they have no mark).
        // Read once, at the first ask to be answered.
        let mut still: Option<Vec<(Id, Vec3, Size)>> = None;
        // Where each crew's member holding a claim stands, in the ground's frame (#6940), read the same way.
        let mut holders: Option<Vec<(Id, Vec3)>> = None;
        let mut down: Option<Vec<(Id, [Vec3; 2], Size)>> = None;
        if self.invalid_geometry {
            let holders: Vec<_> = self.held.iter().map(|(&id, &h)| (id, h)).collect();
            for (who, h) in holders {
                let selected = Selected {
                    ground: grounds,
                    size: h.size,
                };
                let table = if h.size == Size::Standard {
                    self.owners
                        .entry(h.target.node)
                        .or_default()
                        .entry(h.target.at)
                        .or_insert_with(|| Table::new(&selected, h.target))
                } else {
                    self.sized
                        .entry((h.size, h.target))
                        .or_insert_with(|| Table::new(&selected, h.target))
                };
                // An overflow point is kept as any place is: found again, on its node, in the rebuilt rounds (A2-5).
                let kept = match h.overflow {
                    None => {
                        let at = |tb: &Table| tb.places.iter().position(|p| p.at == h.at);
                        let mut index = at(table);
                        // One of the closer places is looked for as it was found ([`Table::refine`]).
                        if index.is_none() && h.place.0 == 0 && table.refine(&selected, h.target) {
                            index = at(table);
                        }
                        index.map(|index| {
                            table.places[index].holder = Some(who);
                            Held { index, ..h }
                        })
                    }
                    Some(_) => {
                        let rounds = self
                            .overflow
                            .entry((h.size, h.target))
                            .or_insert_with(|| Table::rounds(&selected, h.target, table));
                        rounds.iter_mut().enumerate().find_map(|(k, (r, tb))| {
                            let index = tb.places.iter().position(|p| p.at == h.at)?;
                            (r.centre.node == h.node).then(|| {
                                tb.places[index].holder = Some(who);
                                Held {
                                    index,
                                    overflow: Some(k),
                                    ..h
                                }
                            })
                        })
                    }
                };
                match kept {
                    Some(held) => {
                        self.held.insert(who, held);
                    }
                    None => {
                        self.held.remove(&who);
                        self.revoked.push(who);
                        if !self.unrecorded {
                            self.record.push(Entry::Release {
                                at,
                                who,
                                target: h.target,
                                place: h.place,
                                why: "ground-changed",
                            });
                        }
                    }
                }
            }
            self.invalid_geometry = false;
        }
        let asking: BTreeMap<Id, (&Ask, Size)> =
            asks.iter().map(|(a, size)| (a.who, (a, *size))).collect();
        // Each holder on its way, where it stands (the ground's frame); a holder standing on its own place is a body at
        // rest for the ways into places (#6040), as is each body that asks for no place.
        let mut rest: Vec<(Id, Vec3, Size)> = Vec::new();
        let mut on_way: Vec<(Id, Vec3)> = Vec::new();
        for (a, size) in asks {
            let Some(h) = self.held.get(&a.who) else {
                continue;
            };
            if h.target != a.target || h.size != *size || a.carried {
                continue;
            }
            let Some((_, w)) = grounds.start(*size, a.node, a.from) else {
                continue;
            };
            if (w.y - h.world.y).abs() < LEVEL && flat(w, h.world) <= ARRIVED {
                rest.push((a.who, h.world, h.size));
            } else if !self.crews.contains(&a.who) && !self.places_of.contains_key(&a.who) {
                on_way.push((a.who, w));
            }
        }
        // Held where it stands for [`STUCK`] (#6040).
        let stood = std::mem::take(&mut self.stood);
        let mut stuck = Vec::new();
        for &(who, w) in &on_way {
            let since = match stood.get(&who) {
                Some(&(was, since)) if flat(was, w) < STIR => {
                    self.stood.insert(who, (was, since));
                    since
                }
                _ => {
                    self.stood.insert(who, (w, at));
                    at
                }
            };
            if at.saturating_sub(since) >= STUCK && flat(w, self.held[&who].world) <= LANE {
                stuck.push((who, w));
            }
        }
        let answers = asks
            .iter()
            .any(|(a, _)| self.held.get(&a.who).is_none_or(|h| h.order != a.order));
        if answers || !stuck.is_empty() {
            rest.extend(others.iter().filter_map(|&(who, node, p, size)| {
                grounds.start(size, node, p).map(|(_, w)| (who, w, size))
            }));
        }
        // A holder held on its way whose straight way in bodies at rest have shut lets its place go (#7491: straight,
        // not round a body: a walk round one that has stood still this long is not open, whatever the line says) (the target's own
        // spot aside, as in the grant below), and is granted
        // again from where it stands, in this pass, a place it can walk to (#6040). The runner plans it again
        // ([`Spots::revoked`]).
        let shut: BTreeSet<Id> = stuck
            .iter()
            .filter(|&&(who, w)| {
                let h = &self.held[&who];
                h.place != (0, 0) && way_shut(&rest, who, h.size, w, h.world)
            })
            .map(|&(who, _)| who)
            .collect();
        for who in &shut {
            self.stood.remove(who);
        }
        self.revoked.extend(shut.iter().copied());
        // A wall may have been put up or taken away since a place was granted: for a new order its side is read again.
        for (a, size) in asks {
            let Some(h) = self.held.get_mut(&a.who).filter(|h| {
                h.order != a.order
                    && h.target == a.target
                    && h.size == *size
                    && h.overflow.is_none()
            }) else {
                continue;
            };
            let table = match h.size {
                Size::Standard => {
                    (self.owners.get_mut(&h.target.node)).and_then(|m| m.get_mut(&h.target.at))
                }
                _ => self.sized.get_mut(&(h.size, h.target)),
            };
            if let Some(tb) = table.filter(|tb| !tb.clear) {
                let g = Selected {
                    ground: grounds,
                    size: h.size,
                };
                tb.sides(&g, h.target);
                tb.rooms(&g, h.target);
                h.behind = tb.places.get(h.index).is_some_and(Place::off);
            }
        }
        let gone: Vec<(Id, &'static str)> = self
            .held
            .iter()
            .filter_map(|(who, held)| match asking.get(who) {
                None => Some((*who, "order-ended")),
                Some((a, _)) if a.target != held.target => Some((*who, "spot-left")),
                Some((_, size)) if *size != held.size => Some((*who, "body-class-changed")),
                Some(_) if shut.contains(who) => Some((*who, "way-shut")),
                // One kept behind a wall is chosen again for a new order: a way to the target's side may have opened.
                Some((a, _)) if held.behind && a.order != held.order => Some((*who, "asked-again")),
                Some(_) => None,
            })
            .collect();
        let mut refused = None;
        // Overflow points chosen in this pass (A2-5): a burst beyond [`OVERFLOW_EACH`] waits for the next pass.
        let mut overflowed = 0;
        for (who, why) in gone {
            let held = self.held.remove(&who).expect("held");
            let table = if let Some(k) = held.overflow {
                self.overflow
                    .get_mut(&(held.size, held.target))
                    .and_then(|o| o.get_mut(k).map(|(_, tb)| tb))
            } else if held.size == Size::Standard {
                self.owners
                    .get_mut(&held.target.node)
                    .and_then(|m| m.get_mut(&held.target.at))
            } else {
                self.sized.get_mut(&(held.size, held.target))
            };
            let Some(p) = table.and_then(|tb| tb.places.get_mut(held.index)) else {
                refused.get_or_insert(Refusal {
                    name: "spot-table-missing",
                    detail: show(held.target.node),
                });
                continue;
            };
            p.holder = None;
            if !self.unrecorded {
                self.record.push(Entry::Release {
                    at,
                    who,
                    target: held.target,
                    place: (p.ring, p.k),
                    why,
                });
            }
        }
        // One with closer places, or with more of its room for one asker's sake, that nobody holds any more is made again
        // when it is asked next, as if it had been dropped ([`Spots::sweep`]): what a pass grants never depends on that.
        let stays = |tb: &Table| tb.refined != Some(true) && !tb.grown || tb.held();
        for m in self.owners.values_mut() {
            m.retain(|_, tb| stays(tb));
        }
        self.sized.retain(|_, tb| stays(tb));
        self.refused.retain(|who, (t, size, _)| {
            asking
                .get(who)
                .is_some_and(|(a, s)| a.target == *t && s == size)
        });
        for (a, size) in asks {
            // A new order to the target it holds a place beside (#5592): the target's own place is checked once, as a
            // new ask's is, and the hold moves there if it passes; else it keeps its place. The engine's own resends
            // keep their order, so they keep their place.
            let moving = self
                .held
                .get(&a.who)
                .is_some_and(|h| h.order != a.order && h.overflow.is_none() && h.place != (0, 0));
            if (self.held.contains_key(&a.who) && !moving) || self.refused.contains_key(&a.who) {
                continue;
            }
            // Carried by the world (part way up a stair, #4171; stepping off a bench, still at the seat's point) the
            // asker may be on no piece of ground, and every place would be refused `spot-none-free` though none is
            // held. It is asked again each tick and answered once it lands.
            if a.carried {
                continue;
            }
            let still: &[(Id, Vec3, Size)] = still.get_or_insert_with(|| {
                others
                    .iter()
                    .filter_map(|&(who, node, p, size)| {
                        grounds
                            .start(size, node, p)
                            .map(|(_, world)| (who, world, size))
                    })
                    .collect()
            });
            // An asker in a crew is placed by its crew's load, never by the room of another crew's holder (#5605).
            let holders: &[(Id, Vec3)] = match self.crews.contains(&a.who) {
                true => &[],
                false => holders.get_or_insert_with(|| {
                    self.holding
                        .iter()
                        .filter_map(|&(who, node, p, size)| {
                            grounds.start(size, node, p).map(|(_, world)| (who, world))
                        })
                        .collect()
                }),
            };
            // An end that lies where nobody stands (a head over a kerb) counts as far as the other.
            let sent = self.crews.contains(&a.who) || self.places_of.contains_key(&a.who);
            let down: &[(Id, [Vec3; 2], Size)] = match sent {
                true => &[],
                false => down.get_or_insert_with(|| {
                    let line = |&(who, node, ends, size): &(Id, Id, [Vec3; 2], Size)| {
                        let on = ends.map(|p| grounds.start(size, node, p).map(|(_, w)| w));
                        let one = on[0].or(on[1])?;
                        Some((who, on.map(|w| w.unwrap_or(one)), size))
                    };
                    self.down.iter().filter_map(line).collect()
                }),
            };
            let t = a.target;
            let mut g = Selected {
                ground: grounds,
                size: *size,
            };
            // An asker a hair off the ground (pressed on a stump's or a basin's edge, its centre rounded just off the
            // piece) leaves from the nearest point of the ground, as its walk does: never refused every target for
            // where it stands (0.137 trial).
            let a = &match g.stand(a.node, a.from) {
                Some(_) => *a,
                None => Ask {
                    from: g.start(a.node, a.from).map_or(a.from, |s| s.0),
                    ..*a
                },
            };
            let tb = if *size == Size::Standard {
                self.owners
                    .entry(t.node)
                    .or_default()
                    .entry(t.at)
                    .or_insert_with(|| Table::new(&g, t))
            } else {
                self.sized
                    .entry((*size, t))
                    .or_insert_with(|| Table::new(&g, t))
            };
            // Standard/standard keeps the existing exact table policy. Every pair involving another class
            // must retain the existing standard clearance beyond the sum of its admitted radii.
            // The room a place keeps from a body holding or standing at another (#5605, #5617), µm: two standard
            // bodies keep both radii, any other pair or a fine place both radii and 140 mm more; `None` when `free`
            // (one target, one crew, two places of one thing) for a standard pair.
            let room = |other: Size, fine: bool, free: bool| {
                let standard = *size == Size::Standard && other == Size::Standard;
                match (standard, fine) {
                    (true, false) if free => None,
                    (true, true) => Some((size.room_mm(other) + 140) * 1000),
                    _ => Some(size.room_mm(other) * 1000),
                }
            };
            // A crew's member, or one going to a thing's place (spaced by the thing's def), is not held to the ways
            // into a place (#6040).
            let walls = !self.crews.contains(&a.who) && !self.places_of.contains_key(&a.who);
            let way_from = g.start(a.node, a.from).map(|(_, w)| w).filter(|_| walls);
            // #7491: the target's point on the ground, whose keeper a way in may walk round.
            let point = g.start(t.node, t.point()).map(|(_, w)| w);
            // Only bodies at rest within reach of this table's places (and the asker's way in) can wall one in: both
            // checks below refuse a body farther than its reach outside that box, so the rest are left out once per
            // ask instead of once per place.
            let rest_here: Vec<(Id, Vec3, Size)> = match walls {
                false => Vec::new(),
                true => {
                    let mut b = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
                    for q in tb.places.iter().map(|p| p.world).chain(way_from) {
                        b = (b.0.min(q.x), b.1.max(q.x), b.2.min(q.z), b.3.max(q.z));
                    }
                    rest.iter()
                        .filter(|&&(_, o, s)| {
                            let far = OPEN + (size.radius_mm() + s.radius_mm()) * 1000 + WAY_SLACK;
                            o.x > b.0 - far && o.x < b.1 + far && o.z > b.2 - far && o.z < b.3 + far
                        })
                        .copied()
                        .collect()
                }
            };
            // Of them, the bodies at rest among the table's own places: the crowd round the target (#6776).
            let crowd: Vec<(Id, Vec3, Size)> = match walls {
                false => Vec::new(),
                true => {
                    let mut b = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
                    for q in tb.places.iter().map(|p| p.world) {
                        b = (b.0.min(q.x), b.1.max(q.x), b.2.min(q.z), b.3.max(q.z));
                    }
                    rest_here
                        .iter()
                        .filter(|&&(_, o, _)| o.x >= b.0 && o.x <= b.1 && o.z >= b.2 && o.z <= b.3)
                        .copied()
                        .collect()
                }
            };
            // Whether place `p` is kept from the asker, `held` being the places held now. The chooser asks it of a place
            // only when it comes to weigh that place, so the rules below run for the few places it weighs, not for
            // every place of the table on every ask.
            let stay = Stay {
                still,
                holders,
                down,
                places_of: &self.places_of,
            };
            let kept = |held: &BTreeMap<Id, Held>, g: &dyn Ground, p: &Place| -> bool {
                // Where the asker would stand for this place: the place itself, or stepped off a member at rest of
                // its own activity (#6950). A body the world will not move keeps it (#5617, #6940): a body at rest
                // that asks for no place, by the same room as a holder of another target; a crew's member holding a
                // claim, by the walk's room. Every rule below tests that one point.
                let Some(q) = stand(stay, a.who, *size, p, g, t.node) else {
                    return true;
                };
                let stepped = q != p.world;
                held.iter()
                    .filter(|(who, _)| **who != a.who)
                    .any(|(who, h)| {
                        // A body on an overflow point keeps its space from every table's places (A2-5).
                        if h.overflow.is_some() {
                            let c = (size.radius_mm() + h.size.radius_mm() + 140) * 1000;
                            return (h.world.y - q.y).abs() < LEVEL && flat(h.world, q) < c;
                        }
                        // A fine place round a target in a passage or off its ground (ring 0 past the target,
                        // #5254) lies nearer its neighbours than a pitch: it keeps a body's room from every holder,
                        // and every place keeps it from a holder of one.
                        let fine = |(ring, k): (u16, u16)| ring == 0 && k > 0;
                        if h.target.node != t.node {
                            return false;
                        }
                        // A holder of another target on the same node keeps the two bodies from overlapping
                        // (both radii): two points sent to a step apart are never granted places inside each
                        // other (#5605). A crew's member is not kept so: the world moves it with its load or
                        // keeps it at its grip, and a crew works within reach of its own and other crews. Nor are
                        // two places of one target or of one thing (a loose load's stand places): its def spaced
                        // them, unless either was stepped off where the def put it (#6950), which then keeps a
                        // body's room as any other.
                        let one_thing = self
                            .places_of
                            .get(who)
                            .is_some_and(|w| self.places_of.get(&a.who) == Some(w));
                        let spaced = (h.target == t || one_thing) && !stepped && !h.stepped;
                        // #8383: only the two authored points of a touch use the pair's
                        // spacing. Detours, displaced grants and other members keep their room.
                        if one_thing
                            && spaced
                            && (p.ring, p.k) == (0, 0)
                            && h.place == (0, 0)
                            && self.place_partners.get(&a.who) == Some(who)
                            && self.place_partners.get(who) == Some(&a.who)
                        {
                            return false;
                        }
                        let free = spaced || self.crews.contains(who);
                        let Some(clearance) = room(h.size, fine((p.ring, p.k)) || fine(h.place), free)
                        else {
                            return false;
                        };
                        let dx = i128::from(q.x - h.world.x);
                        let dz = i128::from(q.z - h.world.z);
                        dx * dx + dz * dz < i128::from(clearance) * i128::from(clearance)
                    })
                    // A place bodies at rest have walled in is not granted (#6040): it goes to one who can walk in.
                    // The target's own spot is the asker's to reach, by the ladder's make-way if need be (A2-4);
                    // only the places given in its stead must have a way in.
                    || walls && (p.ring, p.k) != (0, 0) && {
                        // A stepped place's ways out are its own point's, read afresh (never the table's cache).
                        let moved;
                        let p = match stepped {
                            false => p,
                            true => {
                                moved = Place {
                                    at: q,
                                    world: q,
                                    ways: Default::default(),
                                    ..p.clone()
                                };
                                &moved
                            }
                        };
                        // #7491: a walker just let go for its way in held shut is granted again from where it
                        // stands by the straight way alone, as before: it is not sent round a body again.
                        // The walk round's points are the ground's: a floor with a frame of its own is asked at the
                        // same points in its frame (#10188); a place whose floor cannot tell them is judged straight.
                        let on_floor = |x: Vec3| match p.at == p.world {
                            true => Some(x),
                            false => g.local(t.node, x),
                        };
                        let stands =
                            |x: Vec3| on_floor(x).is_some_and(|q| g.stand(t.node, q).is_some());
                        let round = !shut.contains(&a.who) && on_floor(p.world).is_some();
                        let way_in = |rest: &[(Id, Vec3, Size)], w: Vec3| match round {
                            false => way_shut(rest, a.who, *size, w, q),
                            true => way_in_shut(rest, a.who, *size, w, q, &stands, point),
                        };
                        match way_from {
                            Some(w) if flat(w, q) <= LANE => way_in(&rest_here, w),
                            // From afar: not walled in, nor across the crowd round the target (#6776).
                            Some(w) => {
                                walled(g, t.node, p, &rest_here, a.who, *size)
                                    || way_in(&crowd, w)
                            }
                            None => walled(g, t.node, p, &rest_here, a.who, *size),
                        }
                    }
            };
            let moved = match moving {
                true => {
                    let cost = g
                        .stand(a.node, a.from)
                        .and_then(|_| tb.itself(&mut g, a, &|g, p| kept(&self.held, g, p)))
                        .flatten();
                    let h = self.held.get_mut(&a.who).expect("held");
                    h.order = a.order;
                    let Some(cost) = cost else {
                        continue;
                    };
                    tb.places[h.index].holder = None;
                    let place = h.place;
                    self.held.remove(&a.who);
                    if !self.unrecorded {
                        self.record.push(Entry::Release {
                            at,
                            who: a.who,
                            target: t,
                            place,
                            why: "spot-moved",
                        });
                    }
                    Some(cost)
                }
                false => None,
            };
            // The target's own places all held or out of reach: the nearest free overflow point round it (A2-5).
            let mut found = match moved {
                Some(cost) => Ok((0, cost, None)),
                None => tb
                    .nearest(&mut g, a, &|g, p| kept(&self.held, g, p))
                    .map(|(i, cost)| (i, cost, None)),
            };
            // Where the asker stands already, by the target, is nearer it than what it was given, if anything. Not for
            // one on its way to a thing's place, or in a crew: there it is that place that counts.
            if walls && moved.is_none() {
                let apart = |w: Vec3| {
                    let near = |p: Vec3| (p.y - w.y).abs() < LEVEL && flat(p, w) < HOLDER_ROOM;
                    let stays =
                        still.iter().any(|b| near(b.1)) || holders.iter().any(|b| near(b.1));
                    let mut held = self.held.iter().filter(|(who, _)| **who != a.who);
                    !stays && !held.any(|(_, h)| near(h.world))
                };
                let given = found.as_ref().ok().map(|&(i, ..)| i);
                if let Some((i, cost)) = tb.where_it_stands(&g, a, given, &apart) {
                    found = Ok((i, cost, None));
                }
            }
            let crowded = found == Err("spot-none-free")
                && tb.crowded(&mut g, a, &|g, p| kept(&self.held, g, p));
            // A thing in a room, every place by it taken: refused by name, and the walk's answer says who stands there.
            // Nobody is sent to another room or out of the house for it.
            let full = crowded && Table::own_room(&g, t).is_some();
            if crowded && !full {
                // A burst of overflow asks (a crowd moment) is spread over passes: each choice costs route searches,
                // and with a planner every other answer of the batch waits for them. The rest are answered next pass,
                // none refused (A2-5's review).
                if overflowed >= OVERFLOW_EACH {
                    continue;
                }
                overflowed += 1;
                let rounds = self
                    .overflow
                    .entry((*size, t))
                    .or_insert_with(|| Table::rounds(&g, t, tb));
                if let Some((_, asker)) = g.stand(a.node, a.from) {
                    let r = (*size).radius_mm();
                    // Each ground round it in turn: the bodies holding a place near it, and how far each keeps others.
                    for (k, (round, otb)) in rounds.iter_mut().enumerate() {
                        // Every body that could keep a point within OVERFLOW off: the widest room two bodies keep.
                        let reach = OVERFLOW
                            + Size::ALL
                                .iter()
                                .map(|z| (2 * z.radius_mm() + 140) * 1000)
                                .max()
                                .unwrap_or(0);
                        let held: Vec<(Vec3, i64)> = self
                            .held
                            .values()
                            .map(|h| (h.world, h.size))
                            .chain(still.iter().map(|&(_, w, s)| (w, s)))
                            .filter(|(w, _)| flat(*w, round.centre_world) <= reach)
                            .map(|(w, s)| (w, (r + s.radius_mm() + 140) * 1000))
                            .chain((down.iter()).filter(|d| d.0 != a.who).flat_map(
                                |&(_, [a, b], s)| {
                                    let part = |k: i64| {
                                        let on = |a: i64, b: i64| a + (b - a) * k / 4;
                                        Vec3::new(on(a.x, b.x), a.y, on(a.z, b.z))
                                    };
                                    let room = (r + s.radius_mm() + 140) * 1000;
                                    [0, 1, 2, 3, 4].map(|k| (part(k), room))
                                },
                            ))
                            .collect();
                        if let Some((i, cost)) = otb.nearest_round(&mut g, a, asker, round, &held) {
                            found = Ok((i, cost, Some(k)));
                            break;
                        }
                    }
                }
            }
            // Behind a wall only when the target's own side and the overflow round it gave none: a place of its own
            // before one of the overflow (out of doors, for a thing in a room).
            let outside = |k: usize, i: usize| {
                (self.overflow.get(&(*size, t))).is_some_and(|o| o[k].1.places[i].behind)
            };
            let last = match found {
                Ok((i, _, Some(k))) => outside(k, i),
                Ok(_) => false,
                Err(_) => !full,
            };
            if last {
                let tb = match *size {
                    Size::Standard => self.owners.get_mut(&t.node).and_then(|m| m.get_mut(&t.at)),
                    _ => self.sized.get_mut(&(*size, t)),
                };
                if let Some((i, cost)) = tb
                    .filter(|tb| !tb.clear)
                    .and_then(|tb| tb.nearest_behind(&mut g, a, &|g, p| kept(&self.held, g, p)))
                {
                    found = Ok((i, cost, None));
                }
            }
            match found {
                Ok((i, cost, overflow)) => {
                    let (node, p) = match overflow {
                        Some(k) => {
                            let (r, otb) = &mut self
                                .overflow
                                .get_mut(&(*size, t))
                                .expect("the overflow tables")[k];
                            (r.centre.node, &mut otb.places[i])
                        }
                        None => {
                            let tb = if *size == Size::Standard {
                                self.owners.get_mut(&t.node).and_then(|m| m.get_mut(&t.at))
                            } else {
                                self.sized.get_mut(&(*size, t))
                            };
                            (t.node, &mut tb.expect("the table").places[i])
                        }
                    };
                    // A place stepped off a member at rest of the asker's own activity is granted where the chooser
                    // tested it (#6950): the same point, by the same rule ([`stand`]; on the ground's frame, so the
                    // place's own frame too).
                    let (to, world) = match overflow {
                        Some(_) => (p.at, p.world),
                        None => {
                            let stay = Stay {
                                still,
                                holders,
                                down,
                                places_of: &self.places_of,
                            };
                            stand(stay, a.who, *size, p, &g, t.node).map_or((p.at, p.world), |q| {
                                (if q == p.world { p.at } else { q }, q)
                            })
                        }
                    };
                    p.holder = Some(a.who);
                    self.held.insert(
                        a.who,
                        Held {
                            target: t,
                            order: a.order,
                            index: i,
                            size: *size,
                            at: to,
                            world,
                            place: (p.ring, p.k),
                            node,
                            overflow,
                            stepped: world != p.world,
                            behind: p.off(),
                        },
                    );
                    if !self.unrecorded {
                        self.record.push(Entry::Grant {
                            at,
                            who: a.who,
                            target: t,
                            place: (p.ring, p.k),
                            to,
                            cost,
                            cause: Cause::Intent(a.order),
                            actor: Actor::World,
                        });
                    }
                }
                Err(name) => {
                    self.refused.insert(a.who, (t, *size, name));
                    if !self.unrecorded {
                        self.record.push(Entry::Refuse {
                            at,
                            who: a.who,
                            target: t,
                            name,
                        });
                    }
                }
            }
        }
        if at >= self.swept.saturating_add(SWEEP_EVERY) {
            self.swept = at;
            self.sweep();
        }
        refused.map_or(Ok(()), Err)
    }

    /// Drops every table in which no place is held (world-memory-growth): a table is its target's geometry and its
    /// holders, and one with no holder is made again, the same, by [`Table::new`] when its target is next asked, as
    /// [`Spots::invalidate_geometry`] makes them all again. The tables held are kept whole, so no grant moves. Public
    /// so a test may drop them at every pass (`tests/spot_drops.rs`).
    pub fn sweep(&mut self) {
        self.owners.retain(|_, m| {
            m.retain(|_, tb| tb.held());
            !m.is_empty()
        });
        self.sized.retain(|_, tb| tb.held());
        self.overflow
            .retain(|_, rounds| rounds.iter().any(|(_, tb)| tb.held()));
    }

    /// How many tables are kept: the targets' own, the other body classes', and the overflow rounds'.
    pub fn tables(&self) -> usize {
        self.owners.values().map(BTreeMap::len).sum::<usize>()
            + self.sized.len()
            + self.overflow.values().map(Vec::len).sum::<usize>()
    }
}

#[cfg(test)]
mod tests;
