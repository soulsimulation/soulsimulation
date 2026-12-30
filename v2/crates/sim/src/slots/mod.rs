//! Postures and seats (Engine v2 B3, #2682): a body sits, lies and rises by moves (B2's data) that hand it between the
//! floor and a seat's slot through the controller, and a seat holds one body at each of its places.
//!
//! - **A seat** is one slot of a thing, with its kind's data ([`replica::moves::Place`]): the slot's height above the
//!   floor from the kind's model geometry, and a stand point. A seat higher than the body's standing reach
//!   ([`standing_reach`], today's SEATDEF: the overhead reach of its admitted build) is refused `place-out-of-reach`,
//!   by its height alone (#3600). The move's own reach is horizontal: how far the body is from the seat at contact.
//! - **Reserved at commit.** The requests of one tick are taken together ([`Slots::commit`]) and ordered by a stable
//!   key, the body's id and then the seat's, never by arrival. The first takes the seat; every later one is refused
//!   `place-taken`, naming the holder. The hold is a field of this table, keyed by the seat's thing and slot, so the
//!   holder is one lookup and never a scan.
//! - **A thing with several seats** (C19, #3457): a sofa's three, a bed's two sides, a bench's two. Each is its own
//!   place, keyed by (thing, slot). A request naming a slot takes that one; a request naming only the thing takes the
//!   free slot whose stand point is nearest the body (ties by slot number), picked in the tick's stable order, so three
//!   bodies asking for one sofa in one tick each get their own slot and a fourth is refused `place-taken`, naming the
//!   holders.
//! - **A slot that holds several bodies** (E16): a tent's `sleep` slot, or any shared slot, declares `most` above one.
//!   Its seat has that many places ([`PlaceAt::more`]): the slot's own point, then the others its registration found,
//!   each a body's clearance apart and inside its thing. A body takes the lowest free place, and is handed into the slot
//!   at that place, so no two bodies are at one point; once every place is held the next is refused `place-taken`,
//!   naming the holders. A rise frees exactly that body's place.
//! - **Contact hands the body over.** At the sit's (or lie's) contact instant the body is handed from the floor into
//!   the slot ([`Controller::slot_in`], T4's hand-off from mover to slot) with the stance the request named; at the rise's
//!   contact it is handed back onto the floor ([`Controller::stand`]), standing, where it sat. Neither is a jump (P4d):
//!   over the sit's start-up the world glides the body from where it stands onto its place in the seat
//!   ([`Controller::glide`], eased), so contact finds it there; from the rise's contact it glides it to the stand point
//!   over [`STEP_OFF`], or at walking pace when the stand point is farther ([`step_off_time`]). Each glide's line is a way out, as a climb out's is; where it is not (a chair under a table) the
//!   body is handed over at contact as before. A body that stood in a standing slot (its point is where the feet
//!   are, perhaps raised: a lectern, a stage) is never glided or handed over at once: from the slot's point, its height
//!   kept, the world carries it to the stand point at walking speed and no faster up or down than a walk climbs
//!   ([`step_down_track`], #5669), keeping its height while over its thing's own boxes; with no way out there it
//!   climbs out the same way, or stays. A sit (not a lie) turns the body the way the seat faces when it starts,
//!   and a body stood up from a sit faces that way too. A sit cut before contact glides the body back to where it
//!   began. Postures are the controller's stance input: stand, sit, lie.
//! - **A seated body has no timer and no mover.** When the move is done, a driver with no timer ([`seated_shape`])
//!   holds its legs and its stance, and the controller's tick never visits it.
//! - **The engine releases the seat**, never the skill: when the holder rises (at the rise's contact), and when the
//!   sit is cancelled before contact (a later claim on its legs, `claim-taken`). A body is never left stuck: when a
//!   later claim cancels a sit after contact, or a rise before it, the body is handed back onto the floor at the stand
//!   point under that claim's driver and the seat is released, since a tick never steps a body in a slot.
//! - **Climbing out** (E11d). A rise whose stand point and the short search beside it ([`rise_point`]) are all off the
//!   floor (a boat moored with its stand point's side away from the bank, the floor cut back under a seat) is not
//!   refused while there is floor near: [`climb_point`] takes the thing's other stand points, then the nearest floor
//!   within [`CLIMB_BOUND`] of the seat, within a step's height of its floor and clear of standing bodies, by a
//!   straight line that passes off the floor only over water or the seat's thing's own boxes ([`Slots::footprint`]),
//!   never another cut (a wall, a fence, another hull). At the rise's
//!   contact the body is handed onto the floor's frame at the seat's point and the world carries it along that line
//!   at walking speed ([`Controller::carry`], N10's walk-out): it never appears there, and the climb is named
//!   ([`ClimbOut`], `climb-out`). With no such floor the rise ends `off-surface` and the body stays seated, its seat
//!   held: it acts seated, leaves the world as any seated body does, and rises once there is floor near again.
//! - **Rising onto a taken spot.** The stand point may be taken: [`clear_spot`] finds the nearest clear point, and the
//!   body walks there by the mover. It never appears there.
//! - **Rising clear of the place left** (#8853). A rise that steps off ends, where it can, a walk's room from the
//!   place's stand point and off the line from it to the place, by a step that passes no body and no other thing
//!   ([`rise_clear`]): the next body can stand there and sit at once. With no such point the rise is as below.
//! - **Rising in a crowd** (#7469). A rise keeps the classes' distance apart from the bodies near it where it can; where
//!   no point by a way out is that far from every body, it keeps at most two standard bodies' distance, then only
//!   [`crate::controller::LANDING_ROOM`], never landing on a body, so a body allowed to sit is never kept seated by a
//!   crowd's spacing.
//!
//! - **A seat that moves with its cabin** (N14, [`Slots::run`]): a cable car's cabin, a big wheel's gondola. Its run is
//!   a course of the slot in its thing's frame (`crate::courses::rides::seat_runs`), read from the formula, never stepped;
//!   a seated body moves with it because its frame is the slot. It is taken only while it stands at its own stop (the
//!   one whose stand point a form walks its rider to), with [`crate::links::boarding::CROSSING`] of the stop left and
//!   the whole way in where that is longer (#11280), its
//!   height there measured over the floor under that stop's stand point; a rise is started at any stop where riders get
//!   on and off, and stands the body at that stop's stand point. Anywhere else both are refused `boarding-frame-away` and the rider stays in its seat, carried on to the
//!   next stop; a body whose legs another claim took is never set down from a seat that is away from a stop.
//!
//! Not here: choosing among things (I5), queueing for one (B7), sitting where there is no seat (E3), sleep, a seat
//! edited away under its sitter (G2), writing the hold into the tree (the writer's).
//!
//! **Hands** (B4, #2739, [`hands`]) are slots of the same model: a slot of a node, named by a [`Frame`], holds one
//! occupant. A seat holds a body (this table, until the hold is written into the tree); a hand's slot, a shelf's or a
//! table's holds a thing, as a child of that slot in the tree. [`Slots::occupant`] answers who is in a slot for both,
//! so a thing is never put into a seat a body holds, and take and put refuse a filled slot by one name.

use std::collections::{BTreeMap, BTreeSet};

use replica::bodies::{Class, SkillShape, Want};
use replica::effects::{Body, Change, Effect, Refusal, Told, TransferRec};
use replica::encode::Name;
use replica::ids::{Id, Minter};
use replica::kinds::sizes::{Build, Size};
use replica::moves::{Move, Place};
use replica::pose::{Frame, HandOff, Pose, Quat, Support, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;

use crate::controller::{Controller, Driver, Part, Stance};
use crate::mover::{Floors, Surface};
use crate::moves::{Fired, Instance, Moves, Reach};
use crate::timers::{DueList, Timer};

type R<T> = Result<T, Refusal>;

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// The step, µm, of the search out from a seat's stand point along its exit ([`rise_point`]).
pub const RISE_STEP: i64 = 10_000;

/// How many ways round its stand point a rise looks when its exit holds no point ([`rise_point`]): every 11.25
/// degrees, 255 mm of arc at a giant's 1.3 m bound.
pub const RISE_WAYS: i64 = 32;

/// The most step lines a rise tries for a point clear of the place it leaves ([`rise_clear`], #8853): as many as the
/// ways round a stand point ([`RISE_WAYS`]).
pub const RISE_LINES: usize = RISE_WAYS as usize;

/// Where a body of `build` rising from the seat `at` stands on `floor` (#1960): the seat's stand point when the body
/// stands there, else the first point out from it along the seat's exit (from the slot to the stand point), every
/// [`RISE_STEP`], whose support and clearance hold, no farther from the stand point than the body's own clearance
/// radius for its class ([`rise_bound`]: a rise is a step off the seat, never a move); with none on the exit, the
/// nearest such point round the stand point within the same bound ([`rise_point_by`]). A chair whose stand point lies
/// in its own collider's clearance (Eden's `e_3403bec8`, 19 mm in) is risen from just past it. A point `taken` calls
/// taken (a body stands there, P4e R2) is passed over for the next one out, within the same bound. `None`: nowhere
/// within that bound.
pub fn rise_point(
    floor: &Surface,
    at: &PlaceAt,
    body: Id,
    build: Build,
    taken: &dyn Fn(Vec3) -> bool,
) -> R<Option<Vec3>> {
    Ok(rise_point_by(floor, at, body, build, taken)?.map(|(p, _)| p))
}

/// [`rise_point`], and whether the point lies on the seat's exit. Off the exit (#6607): the stand point is placed for
/// a standard body, and a larger class's ground lies its own clearance from each thing, which need not be along the
/// exit (a bench's stand point moved clear past a table's corner exits toward the table). So, with no point on the
/// exit, ring by ring out from the stand point every [`RISE_STEP`] to the same bound, [`RISE_WAYS`] ways round, each
/// ring from the exit's way round both sides alternately. Bounded (at most bound / step + 1 points on the exit, then
/// bound / step × (RISE_WAYS − 1) round it: 4,030 for a giant), the same for the same inputs.
pub fn rise_point_by(
    floor: &Surface,
    at: &PlaceAt,
    body: Id,
    build: Build,
    taken: &dyn Fn(Vec3) -> bool,
) -> R<Option<(Vec3, bool)>> {
    let frame = Frame {
        node: at.floor,
        slot: None,
    };
    let holds = |p: Vec3| !taken(p) && floor.place_built(body, frame, p, at.facing, build).is_ok();
    rise_search(at, rise_bound(build), &holds)
}

/// [`rise_point_by`]'s search on its own (#8000): the first point, in the rise's order, that `holds`, within `bound` of
/// the stand point of seat `at`, and whether it lies on the seat's exit.
fn rise_search(at: &PlaceAt, bound: i64, holds: &dyn Fn(Vec3) -> bool) -> R<Option<(Vec3, bool)>> {
    let stand = at.stand()?;
    let (dx, dz) = (stand.x - at.point.x, stand.z - at.point.z);
    let len = (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt() as i64;
    let turned = |e: replica::pose::PoseRefusal| Refusal {
        name: e.name(),
        detail: "a slot's facing".into(),
    };
    // The exit: away from the slot through the stand point; a stand point on the slot exits the way the seat faces.
    let dir = if len > 0 {
        [dx * 1_000_000 / len, dz * 1_000_000 / len]
    } else {
        let f = at.front()?;
        [f.x, f.z]
    };
    let out = |d: [i64; 2], k: i64| {
        Vec3::new(
            stand.x + d[0] * k * RISE_STEP / 1_000_000,
            0,
            stand.z + d[1] * k * RISE_STEP / 1_000_000,
        )
    };
    for k in 0..=bound / RISE_STEP {
        if holds(out(dir, k)) {
            return Ok(Some((out(dir, k), true)));
        }
    }
    let ways = (1..RISE_WAYS)
        .map(|i| {
            let turn = if i % 2 == 1 { i / 2 + 1 } else { -(i / 2) };
            let q = Quat::from_yaw_mdeg(turn * 360_000 / RISE_WAYS).map_err(turned)?;
            let d = q.rotate(Vec3::new(dir[0], 0, dir[1])).map_err(turned)?;
            Ok([d.x, d.z])
        })
        .collect::<R<Vec<[i64; 2]>>>()?;
    for k in 1..=bound / RISE_STEP {
        for &d in &ways {
            if holds(out(d, k)) {
                return Ok(Some((out(d, k), false)));
            }
        }
    }
    Ok(None)
}

/// The ground a body's rise is looked for on, on its seat's floor (#8000): the running world's surfaces ([`OnFloor`]),
/// or a route map's, where BUILDSAFE asks the same rise of the ground after an edit (`crate::edit::safety`). Points are
/// µm in the floor's frame, read by x and z.
pub(crate) trait Footing {
    /// Where the body stands at `p`, its hover included: none off the floor.
    fn stand(&self, p: Vec3) -> Option<Vec3>;
    /// Whether the body stands at `p`.
    fn holds(&self, p: Vec3) -> bool {
        self.stand(p).is_some()
    }
    /// Whether `p` lies over water or wading ground ([`Floors::wet`]).
    fn wet(&self, p: Vec3) -> bool;
    /// Whether the dry ground at `p` is sealed off from the main ground ([`Floors::sealed`]).
    fn sealed(&self, p: Vec3) -> bool;
}

/// [`Footing`] on the running world's floor `floor`, node `node`.
struct OnFloor<'a> {
    floor: &'a Surface,
    floors: &'a dyn Floors,
    body: Id,
    node: Id,
    facing: Quat,
    build: Build,
}

impl Footing for OnFloor<'_> {
    fn stand(&self, p: Vec3) -> Option<Vec3> {
        let frame = Frame {
            node: self.node,
            slot: None,
        };
        self.floor
            .place_built(self.body, frame, p, self.facing, self.build)
            .ok()
            .map(|b| b.pose.position)
    }

    fn wet(&self, p: Vec3) -> bool {
        self.floors.wet(self.node, p)
    }

    fn sealed(&self, p: Vec3) -> bool {
        self.floors.sealed(self.node, p, self.build)
    }
}

/// [`Footing`] on the walk map of a town's view, floor `node`, whose ground is asked for about height `y`: for a place that
/// nobody is at yet ([`apart`]).
struct OnMap<'a, 'v> {
    view: &'a crate::walk::town::View<'v>,
    node: Id,
    y: i64,
}

impl Footing for OnMap<'_, '_> {
    fn stand(&self, p: Vec3) -> Option<Vec3> {
        self.view
            .stand_near(self.node, Vec3::new(p.x, self.y, p.z), 1, None)
    }

    fn wet(&self, _: Vec3) -> bool {
        false
    }

    fn sealed(&self, p: Vec3) -> bool {
        self.view.sealed(self.node, p)
    }
}

/// What a thing gives the rises of the bodies held in it: its own boxes ([`Slots::footprint`]) and its seats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    pub own: Footprint,
    pub places: Vec<PlaceAt>,
}

/// Where a body held in a place rises from, and what its rise passes over: all [`find_rise`] reads besides the ground and
/// the other bodies (#8000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rise {
    /// Its seat, moved to its own place for a body standing in a place of several (#5883 review: a dancer rises from its
    /// own place's stand point, never the seat's).
    pub from: PlaceAt,
    /// Its seat at the body's own place in it (E16: a bench's places): where a step off or a climb out starts.
    pub here: PlaceAt,
    /// Whether it stands there (a lectern, a dance floor's place), rather than sits or lies.
    pub stood: bool,
    /// Whether its place is reached by a line of holds (#7373): it is climbed down.
    pub holds: bool,
    pub build: Build,
    pub around: std::sync::Arc<Around>,
}

/// How a held body rises, and where it stands then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Risen {
    /// It steps off at this point, the rise search's ([`rise_search`]); `way` when the straight line there is a way out.
    Steps { to: Vec3, way: bool },
    /// It climbs down its place's holds to this point.
    Down(Vec3),
    /// It climbs out to this point ([`climb_point`]).
    Climbs(Vec3),
    /// It is stood beside the exit's point that bodies take (#7647).
    Beside(Vec3),
}

impl Risen {
    /// Where it stands then (x and z).
    pub(crate) fn to(self) -> Vec3 {
        match self {
            Risen::Steps { to, .. } | Risen::Down(to) | Risen::Climbs(to) | Risen::Beside(to) => to,
        }
    }
}

/// How and where the body of `r` rises on `g`, passing over the points `taken` calls taken and, where it can, those
/// `in_way` calls in the way into another seat (#6718): the one rule of a rise, for the world's ([`Slots::stand`]) and for
/// BUILDSAFE's question whether an edit leaves one (`crate::edit::safety`, #8000). `None`: it has no way out.
///
/// With `leave_clear` (a rise that steps off and gives its place up, never a dry run nor BUILDSAFE's question, so what
/// is admitted does not change), a point clear of the place it leaves first ([`rise_clear`], #8853), the step lines it
/// tried counted into `leave_clear`, whose test says which points are in the way into a place a body holds (kept clear
/// by this first choice only). Then, as before it:
/// the rise search's point ([`rise_search`]), off the seat's exit or for a body that stood only by a way out; then a
/// climb out; then, for a seat with no holds, a point beside an exit that bodies take.
pub(crate) fn find_rise(
    g: &dyn Footing,
    r: &Rise,
    taken: &dyn Fn(Vec3) -> bool,
    in_way: Option<&dyn Fn(Vec3) -> bool>,
    leave_clear: Option<LeaveClear<'_>>,
) -> R<Option<Risen>> {
    let bound = rise_bound(r.build);
    let search = |holds: &dyn Fn(Vec3) -> bool| rise_search(&r.from, bound, holds);
    let free = |q: Vec3| !taken(q) && g.holds(q);
    // The step's line is a way out, as a climb out's is: off the floor only over water or the seat's own thing, never
    // through another cut (a table in front of the chair); else it stands at the stand point at once.
    let clear = Climb::of(g, &r.here, &r.around.own, &|_| false, r.build);
    // First, where it is asked and the place has no holds, a point clear of the place it leaves (#8853).
    if let Some((lines, kept)) = leave_clear
        && !r.holds
        && let Some(to) = rise_clear(g, r, &clear, taken, in_way, kept, lines)?
    {
        return Ok(Some(Risen::Steps { to, way: true }));
    }
    // A point clear of the ways is kept only where the body would stand on it (below): else the rise is chosen as it is
    // with no ways to keep clear of, never newly climbed out or refused.
    let stands = |(p, on_exit): (Vec3, bool)| {
        let way = clear.way_out(p);
        if r.stood { way } else { on_exit || way }
    };
    let apart = match in_way {
        Some(in_way) => search(&|q| !in_way(q) && free(q))?.filter(|&f| stands(f)),
        None => None,
    };
    let found = match apart {
        Some(found) => Some(found),
        None => search(&free)?,
    };
    if let Some((to, on_exit)) = found {
        if r.holds {
            return Ok(Some(Risen::Down(to)));
        }
        let way = clear.way_out(to);
        // A body that stood, with no way out along its step, is never put at the stand point at once: it climbs out
        // below, or stays. Nor is a body seated whose rise point lies off the exit (#6607) with no way out to it: it is
        // never set down beside its seat past a cut; it climbs out below instead.
        if way || (!r.stood && on_exit) {
            // Over a steep bank it walks out as it walked in ([`Climb::way_in`], #11181), never set on the bank at once.
            let way = way || clear.way_in(to);
            return Ok(Some(Risen::Steps { to, way }));
        }
    }
    if let Some(to) = climb_point(g, &r.here, &r.around, taken, r.build)? {
        return Ok(Some(Risen::Climbs(to)));
    }
    // #7647: a seated body is stood on its seat's exit at once, way or none (above), and its sit was admitted for that
    // ([`Slots::can_rise`]). Where bodies take every point there and nothing else holds it (no way out, no climb out), it
    // is stood instead at a point beside the exit's, within the same bound, that the floor reaches from it with no cut
    // between ([`Climb::way_out`] from that point): so an admitted sit can rise wherever bodies leave it room, never
    // refused `off-surface` because the seat's own point has no straight way to the side.
    if r.holds || r.stood {
        return Ok(None);
    }
    let Some((e, _)) = search(&|q| g.holds(q))?.filter(|&(_, on_exit)| on_exit) else {
        return Ok(None);
    };
    let beside = Climb {
        from: Vec3::new(e.x, 0, e.z),
        ..clear
    };
    Ok(search(&|q| free(q) && beside.way_out(q))?.map(|(p, _)| Risen::Beside(p)))
}

/// A point for the body of `r` to step off to that leaves its place free for the next body (#8853): a body standing
/// still within [`crate::controller::LANDING_ROOM`] of the line from a place's stand point to the place refuses the
/// next sit there ([`way_taken`]), and one risen onto the stand point keeps the next one from standing on it. So, of
/// the rise's own search round the seat's stand point (out along the exit first, then round it, nearest first:
/// [`rise_search`]), the first point that
/// - is at least a walk's room from the stand point, the seat's and the body's own place's
///   ([`Size::room_mm`] of the rising body's class against a standard one: the next body is taken to be standard, 560
///   mm for two; a larger next body may still find the stand point too near), and no farther from the seat's than that
///   room and the body's own radius ([`rise_bound`]);
/// - is not within [`crate::controller::LANDING_ROOM`] of the line from either stand point to the body's place, nor of
///   any place of the body's own slot or that place's stand point, free or taken (a floor of several places);
/// - is not `taken`, nor `in_way` into another place (#6718), nor `kept` (in the way into a place a body holds: its
///   own way out, and the way back to it), and holds the body within a step's height of the floor it leaves
///   ([`crate::ground::STEP`], as a climb out lands) on ground not sealed off from the main ground;
/// - is reached by a straight step whose every sample is clear ([`Climb::way_clear`]): on the floor, or in the one
///   stretch of the thing's own cut the place lies in ([`OwnCut`]), and not `taken`, so the step passes no body, no
///   landing under way and no other cut (never over a table's top past the seat).
///
/// The own cut is measured: its end on the exit is the first point there that holds the body, the point the rise of
/// before lands on with no body near; with none within [`rise_bound`] of the stand point there is no such step.
///
/// The tests run in that order, the line last, and at most [`RISE_LINES`] lines are tried, counted into `lines`: once
/// per rise, each line its samples (every [`CLIMB_SAMPLE`], 25 over 1.2 m) times one ground test and one `taken`.
/// The most ground tests of one search, for a standard body: about 1,500 (one for each searched point that passes the
/// tests before it, and 32 lines of 26), and up to 897 more to find the first floor point on the exit; a giant's
/// search is wider. A rise in a crowd searches up to three times ([`Slots::stand`] relaxes its spacing twice), so
/// three times that at most. Nothing per tick. `None`: no such point, and the rise is as it was before this rule.
fn rise_clear(
    g: &dyn Footing,
    r: &Rise,
    clear: &Climb,
    taken: &dyn Fn(Vec3) -> bool,
    in_way: Option<&dyn Fn(Vec3) -> bool>,
    kept: &dyn Fn(Vec3) -> bool,
    lines: &std::cell::Cell<usize>,
) -> R<Option<Vec3>> {
    let place = clear.from;
    let stands = [r.from.stand()?, r.here.stand()?];
    let room = r.build.size.room_mm(Size::Standard) * 1000;
    let d2 = |a: Vec3, b: Vec3| {
        let (dx, dz) = (i128::from(a.x - b.x), i128::from(a.z - b.z));
        dx * dx + dz * dz
    };
    // The distance², x and z, from `q` to the segment from `a` to `b`, as `way_taken` measures it.
    let to_line2 = |q: Vec3, a: Vec3, b: Vec3| {
        let (ux, uz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
        let (wx, wz) = (i128::from(q.x - a.x), i128::from(q.z - a.z));
        let len2 = ux * ux + uz * uz;
        let t = (wx * ux + wz * uz).clamp(0, len2.max(1));
        let (ex, ez) = if len2 == 0 {
            (wx, wz)
        } else {
            (wx - ux * t / len2, wz - uz * t / len2)
        };
        ex * ex + ez * ez
    };
    let (room2, way2) = (
        i128::from(room) * i128::from(room),
        i128::from(crate::controller::LANDING_ROOM) * i128::from(crate::controller::LANDING_ROOM),
    );
    // The first floor point on the exit of the body's own place: where the thing's own cut ends there.
    let Some((first, _)) =
        rise_search(&r.here, rise_bound(r.build), &|q| g.holds(q))?.filter(|&(_, on_exit)| on_exit)
    else {
        return Ok(None);
    };
    // The exit's way: from the place to its stand point, or the way the seat faces where they coincide.
    let mut out = [stands[1].x - place.x, stands[1].z - place.z];
    if out == [0, 0] {
        let f = r.here.front()?;
        out = [f.x, f.z];
    }
    let own = OwnCut {
        out,
        end: i128::from(first.x - place.x) * i128::from(out[0])
            + i128::from(first.z - place.z) * i128::from(out[1]),
        most: d2(first, place).isqrt() as i64 + rise_bound(r.build),
    };
    // Every place of the body's own slot and its stand point (a floor of several places).
    let mut spots = Vec::new();
    for p in r
        .around
        .places
        .iter()
        .filter(|p| p.thing == r.from.thing && p.place.slot == r.from.place.slot)
    {
        for k in 0..p.most() {
            if let (Ok(d), Ok(stand)) = (p.facing.rotate(p.spot(k)), p.stand()) {
                spots.push(Vec3::new(p.point.x + d.x, 0, p.point.z + d.z));
                spots.push(Vec3::new(stand.x + d.x, 0, stand.z + d.z));
            }
        }
    }
    let holds = |q: Vec3| {
        if lines.get() >= RISE_LINES
            || stands
                .iter()
                .any(|&s| d2(q, s) < room2 || to_line2(q, s, place) < way2)
            || spots.iter().any(|&s| d2(q, s) < way2)
            || taken(q)
            || in_way.is_some_and(|w| w(q))
            || kept(q)
            // It lands as a climb out does: within a step's height of the floor it leaves, never in ground sealed off
            // from the main ground (it reaches 840 mm from the stand point, where the floor may be another level).
            || !clear.landing(q).is_some_and(|l| clear.open(l))
        {
            return false;
        }
        lines.set(lines.get() + 1);
        clear.way_clear(q, &own, taken)
    };
    Ok(rise_search(&r.from, room + rise_bound(r.build), &holds)?.map(|(p, _)| p))
}

/// The one stretch of its thing's own cut a place lies in, as a step off it may cross (#8853): along the exit `out`
/// (x and z, any length) not behind the place and not past the first floor point there (`end`, that point's offset
/// from the place dotted with `out`), and no farther from the place than `most` µm (that point's distance and the
/// body's radius: as far to the side as the body standing there reaches).
struct OwnCut {
    out: [i64; 2],
    end: i128,
    most: i64,
}

/// Whether a body of `build` held in place `spot` of seat `at`, sitting or standing (`stance`), has somewhere to rise
/// to on `floor` (#1960), as [`Slots::stand`] will look: a rise point on the seat's exit; or one off it (#6607) with a
/// way out to it from the body's own place in the seat, else a climb out from there (`climb_point`); for a body
/// standing there, the rise's own rule (`find_rise`), as a body that stood (#8451). So no body is seated or stands where its rise
/// would be refused. The rise point is the one [`Slots::stand`] takes: from the place's own stand point for a body
/// standing in a seat of several places (#5883), else the seat's. `holds` is whether the place is reached by a line of
/// holds ([`Slots::holds_of`]), `around` what its thing gives its rises ([`Slots::around`]).
///
/// The one entry rule of a place: a hand-in is refused `place-no-stand-point` where it is false ([`Slots::commit`]),
/// and worldd's published place classes list a class as unable where it is false for that class's body (#8476), so
/// the fact an agent reads agrees with what the world accepts.
#[allow(clippy::too_many_arguments)]
pub fn rises_out(
    floors: &dyn Floors,
    floor: &Surface,
    at: &PlaceAt,
    spot: u32,
    stance: Stance,
    body: Id,
    build: Build,
    holds: bool,
    around: std::sync::Arc<Around>,
) -> R<bool> {
    let place = at.facing.rotate(at.spot(spot)).map_err(|e| Refusal {
        name: e.name(),
        detail: "a slot's place".into(),
    })?;
    let mut from = at.clone();
    if stance == Stance::Stand && at.most() > 1 {
        from.point.x += place.x;
        from.point.z += place.z;
    }
    // Where the step or the climb starts: the body's own place in the seat (E16), as [`Slots::stand`] takes it.
    let mut here = at.clone();
    if !at.more.is_empty() {
        here.point.x += place.x;
        here.point.z += place.z;
    }
    let ground = OnFloor {
        floor,
        floors,
        body,
        node: at.floor,
        facing: at.facing,
        build,
    };
    // A body that would stand there is let out by the rise's own rule for a body that stood (#8451): a way out
    // along its step, or a climb out, never a rise point on the exit alone. Admitted on the seated rule, a body
    // handed into a standing place in a cut's clearance had every rise refused `off-surface`, its place held.
    if stance == Stance::Stand {
        let rise = Rise {
            from,
            here,
            stood: true,
            holds,
            build,
            around,
        };
        return Ok(find_rise(&ground, &rise, &|_| false, None, None)?.is_some());
    }
    let Some((p, on_exit)) = rise_point_by(floor, &from, body, build, &|_| false)? else {
        return Ok(false);
    };
    if on_exit {
        return Ok(true);
    }
    if Climb::of(&ground, &here, &around.own, &|_| false, build).way_out(p) {
        return Ok(true);
    }
    Ok(climb_point(&ground, &here, &around, &|_| false, build)?.is_some())
}

/// Hands `body` into place `key.2` of seat `at` under driver `d` at `now`, held turned as its place faces (#6774), and
/// marks it among the near where it is held: the place's point on the seat's floor. A sit at its contact and a restart
/// handing a body back into its seat both take this one path, so a body restored into a seat is seen where it sits, as
/// one that sat there is, never where the restart first added it standing (#6995).
fn hand_in(
    c: &mut Controller,
    at: &PlaceAt,
    key: Spot,
    body: Id,
    d: Driver,
    now: Micros,
) -> R<HandOff> {
    let frame = Frame {
        node: key.0,
        slot: Some(key.1),
    };
    let spot = at.spot(key.2);
    // Everything that can refuse is worked out first: a body is handed in and marked, or neither.
    let turn = at.turn(key.2)?;
    let o = at.facing.rotate(spot).map_err(|e| Refusal {
        name: e.name(),
        detail: "a place's offset".into(),
    })?;
    let h = c.slot_in_turned(body, d, frame, spot, turn, now)?;
    mark_held(c, at, key.2, body, o);
    Ok(h)
}

/// Marks `body`, held in place `k` of seat `at` (`o` from its point), among the near on the seat's floor, with the way it
/// would lie there ([`Controller::mark_held`]).
fn mark_held(c: &mut Controller, at: &PlaceAt, k: u32, body: Id, o: Vec3) {
    let front = front_of(at, k, at.facing);
    c.mark_held(body, at.floor, [at.point.x + o.x, at.point.z + o.z], front);
}

/// The way a body in place `k` of seat `at` faces, its thing standing as `facing` says (x, z, 1 m long).
fn front_of(at: &PlaceAt, k: u32, facing: Quat) -> [i64; 2] {
    let own = slot_front(at.yaw).ok().zip(at.turn(k).ok());
    let front = own.and_then(|(f, turn)| facing.rotate(turn.rotate(f).ok()?).ok());
    front.map_or([0, 0], |f| [f.x, f.z])
}

/// The world's reach for a body moving over to another place of the thing it sits in (#7265): its sit is made in the
/// place it is handed into at the start, so it reaches that seat's contact from there; everything else, as `geo` answers.
struct Over<'a, G: Reach> {
    geo: &'a G,
    body: Id,
    thing: Id,
    point: &'a Name,
}

impl<G: Reach> Reach for Over<'_, G> {
    fn distance(
        &self,
        body: Id,
        effector: &replica::moves::Effector,
        limb: Option<&Name>,
        target: Id,
        point: &Name,
    ) -> Option<i64> {
        match body == self.body && target == self.thing && point == self.point {
            true => Some(0),
            false => self.geo.distance(body, effector, limb, target, point),
        }
    }

    fn tip(&self, body: Id, limb: &Name) -> Option<Name> {
        self.geo.tip(body, limb)
    }

    fn aimed(&self, body: Id, point: &Name) -> Option<Id> {
        self.geo.aimed(body, point)
    }

    fn cut_off(&self, body: Id, target: Id, point: &Name) -> Option<i64> {
        self.geo.cut_off(body, target, point)
    }

    fn seen(&self, body: Id, thing: Id) -> bool {
        self.geo.seen(body, thing)
    }

    fn side(&self, body: Id, target: Id, point: &Name) -> Option<crate::moves::Side> {
        self.geo.side(body, target, point)
    }

    fn round(&self, body: Id, target: Id, point: &Name) -> Option<([i64; 2], i64)> {
        self.geo.round(body, target, point)
    }
    fn stand_within(&self, body: Id, target: Id, point: &Name, reach: i64) -> Option<[i64; 2]> {
        self.geo.stand_within(body, target, point, reach)
    }

    fn no_stand(
        &self,
        body: Id,
        target: Id,
        point: &Name,
        reach: i64,
    ) -> Option<crate::moves::NoStand> {
        self.geo.no_stand(body, target, point, reach)
    }

    fn on_plan(&self, body: Id, floor: Id, at: Vec3) -> Option<[i64; 2]> {
        self.geo.on_plan(body, floor, at)
    }
}

/// How far apart `a` and `b` are across the floor, as the nearest free place to a body is chosen: the larger of the x
/// and z gaps, µm.
fn far_between(a: Vec3, b: Vec3) -> i64 {
    a.minus(b).map_or(i64::MAX, |d| d.x.abs().max(d.z.abs()))
}

/// How far apart `a` and `b` are across the floor in a straight line, µm, as a glide between them is timed
/// ([`step_off_time`]): on a diagonal the larger axis gap is as little as 1/√2 of it, and a glide timed by that peaked
/// at 1.4 times a walk (#9035).
fn plan_between(a: Vec3, b: Vec3) -> i64 {
    a.minus(b).map_or(i64::MAX, |d| {
        let (x, z) = (i128::from(d.x), i128::from(d.z));
        i64::try_from((x * x + z * z).isqrt()).unwrap_or(i64::MAX)
    })
}

/// The stand point of place `k` of seat `at` (#5883): the seat's stand point moved by the place's offset, turned as
/// the seat faces, at the stand point's height.
fn spot_stand(at: &PlaceAt, k: u32) -> Option<Vec3> {
    let (stand, d) = (at.stand().ok()?, at.facing.rotate(at.spot(k)).ok()?);
    Some(Vec3::new(stand.x + d.x, stand.y, stand.z + d.z))
}

/// How far from a seat's stand point a rising body may stand, µm: its own clearance radius for its admitted class.
pub fn rise_bound(build: Build) -> i64 {
    build.size.radius_mm() * 1000
}

/// How far from its seat's point a body that cannot rise at the stand point climbs out, µm (E11d): a step off a boat
/// onto the bank, never a walk.
pub const CLIMB_BOUND: i64 = 3_000_000;

/// The grid, µm, on which the nearest floor within [`CLIMB_BOUND`] is searched.
pub const CLIMB_STEP: i64 = 100_000;

/// How often, µm, a climb out's line is sampled for the floor (a cut for a wall or a box is at least two body radii wide).
pub const CLIMB_SAMPLE: i64 = 50_000;

/// What a climb out is named in [`Slots::climbs`].
pub const CLIMB_OUT: &str = "climb-out";

/// A body that rose where its stand point and the short search beside it were off the floor (E11d), carried from its
/// seat's point to `to` on the floor at walking speed ([`crate::gaits::WALK`]), in a straight line, from `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClimbOut {
    pub body: Id,
    pub thing: Id,
    pub from: Vec3,
    pub to: Vec3,
    pub at: Micros,
}

/// A thing's own boxes on its floor (`crate::ground::scene::Solid`'s rings, µm, x and z in the floor's frame): what a
/// body climbing out of one of its seats may pass over ([`Slots::footprint`]).
pub type Footprint = Vec<[[i64; 2]; 4]>;

/// Whether `p` lies within `grow` of the convex ring `r` (x and z, µm): inside it, or that near one of its edges.
fn near_ring(r: &[[i64; 2]; 4], p: [i64; 2], grow: i64) -> bool {
    let o = |a: [i64; 2], b: [i64; 2]| {
        i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
            - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0])
    };
    let sides: Vec<i128> = (0..4).map(|k| o(r[k], r[(k + 1) % 4])).collect();
    if sides.iter().all(|&s| s >= 0) || sides.iter().all(|&s| s <= 0) {
        return true;
    }
    let g = i128::from(grow);
    (0..4).any(|k| {
        let (a, b) = (r[k], r[(k + 1) % 4]);
        let (dx, dz) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
        let (px, pz) = (i128::from(p[0] - a[0]), i128::from(p[1] - a[1]));
        let l2 = dx * dx + dz * dz;
        let t = if l2 == 0 {
            0
        } else {
            ((px * dx + pz * dz) * 1_000_000 / l2).clamp(0, 1_000_000)
        };
        let (cx, cz) = (dx * t / 1_000_000 - px, dz * t / 1_000_000 - pz);
        cx * cx + cz * cz <= g * g
    })
}

/// The points a climb out looks at, as squared distance, x and z from the seat's point: the grid of [`CLIMB_STEP`] within
/// [`CLIMB_BOUND`], nearest first (ties by x, then z). Sorted once.
fn climb_grid() -> &'static [(i64, i64, i64)] {
    static GRID: std::sync::OnceLock<Vec<(i64, i64, i64)>> = std::sync::OnceLock::new();
    GRID.get_or_init(|| {
        let n = CLIMB_BOUND / CLIMB_STEP;
        let mut grid: Vec<(i64, i64, i64)> = (-n..=n)
            .flat_map(|i| (-n..=n).map(move |j| (i * CLIMB_STEP, j * CLIMB_STEP)))
            .map(|(dx, dz)| (dx * dx + dz * dz, dx, dz))
            .filter(|(d2, ..)| *d2 <= CLIMB_BOUND * CLIMB_BOUND)
            .collect();
        grid.sort_unstable();
        grid
    })
}

/// What a climb out (E11d) is checked against: the floor and the water on it ([`Footing`]), the boxes of the thing
/// climbed out of, and whether a body already stands at a point; from where (`from`, x and z) and the height of
/// the floor it starts from (`base`).
struct Climb<'a> {
    ground: &'a dyn Footing,
    own: &'a [[[i64; 2]; 4]],
    taken: &'a dyn Fn(Vec3) -> bool,
    from: Vec3,
    base: i64,
    build: Build,
}

impl<'a> Climb<'a> {
    /// From the point of seat `at`, whose thing's own boxes are `own`.
    fn of(
        ground: &'a dyn Footing,
        at: &PlaceAt,
        own: &'a [[[i64; 2]; 4]],
        taken: &'a dyn Fn(Vec3) -> bool,
        build: Build,
    ) -> Climb<'a> {
        Climb {
            ground,
            own,
            taken,
            from: Vec3::new(at.point.x, 0, at.point.z),
            base: at.point.y - at.place.height,
            build,
        }
    }

    /// Where the body stands at `p` on the floor, when it may land there: a dry floor point within a step's height
    /// ([`crate::ground::STEP`]) of the floor it starts from, where no body stands.
    fn landing(&self, p: Vec3) -> Option<Vec3> {
        let at = self.ground.stand(p)?;
        let foot = at.y - self.build.hover_mm * 1000;
        ((foot - self.base).abs() <= crate::ground::STEP * 1000 && !(self.taken)(at)).then_some(at)
    }

    /// Whether landing at `l` leaves the body on the main ground: not in ground sealed off from it for its size
    /// ([`Floors::sealed`]), where it would be shut in.
    fn open(&self, l: Vec3) -> bool {
        !self.ground.sealed(l)
    }

    /// Whether the straight line from `from` to `to` is a way out, sampled every [`CLIMB_SAMPLE`]: each point off the
    /// floor lies over water or wading ground, or on the boxes of the thing climbed out of (grown by the body's
    /// clearance), never on another cut (a wall, a fence, a box, another hull); and once on the floor it stays on it.
    fn way_out(&self, to: Vec3) -> bool {
        self.way(to, 0)
    }

    /// [`Climb::way_out`] for a sit, whose body stands at `to` already, and for a rise to the seat's own exit: between
    /// the water and the floor there may lie a strip that is neither, narrower than the body's clearance: a bank too
    /// steep to stand on, which it steps over (#11181). A cut is never that narrow, since each takes the clearance from
    /// floor and water on both its sides.
    fn way_in(&self, to: Vec3) -> bool {
        let clearance = (self.build.size.radius_mm() + crate::ground::MARGIN) * 1000;
        self.way(to, clearance / CLIMB_SAMPLE)
    }

    /// [`Climb::way_out`], with at most `steep` samples between the water and the floor that are neither.
    fn way(&self, to: Vec3, steep: i64) -> bool {
        let from = self.from;
        let grow = (self.build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let len = (dx * dx + dz * dz).isqrt() as i64;
        let n = len / CLIMB_SAMPLE + 1;
        let (mut on, mut over, mut bank) = (false, false, 0);
        for k in 0..=n {
            let p = Vec3::new(
                from.x + (dx * i128::from(k) / i128::from(n)) as i64,
                0,
                from.z + (dz * i128::from(k) / i128::from(n)) as i64,
            );
            let here = self.ground.holds(p);
            if on && !here {
                return false;
            }
            if !here && !self.passes(p, grow) {
                bank += 1;
                if !over || bank > steep {
                    return false;
                }
            } else if bank > 0 && self.ground.wet(p) {
                return false;
            }
            over |= !here && self.ground.wet(p);
            on |= here;
        }
        on
    }

    /// Whether a way may lead over `p`, a point off the floor: over water or wading ground, or on the boxes of the thing
    /// climbed out of, grown by `grow`; or on the line where the floor begins. The water is asked by the whole
    /// millimetre and the floor by the micrometre, so up to half a millimetre before a quay's edge a point is neither:
    /// there the floor is asked by the same whole millimetre (#11181: a sample there left no way into a boat).
    fn passes(&self, p: Vec3, grow: i64) -> bool {
        let whole = |um: i64| (um + 500 * um.signum()) / 1000 * 1000;
        self.ground.wet(p)
            || self.own.iter().any(|r| near_ring(r, [p.x, p.z], grow))
            || self.ground.holds(Vec3::new(whole(p.x), p.y, whole(p.z)))
    }

    /// Whether the straight line from `from` to `to`, sampled as [`Climb::way_out`] samples it, is a step that passes
    /// nothing (#8853): each sample is on the floor, or lies on the boxes of the thing stepped off (grown by the body's
    /// clearance) within `own`, the stretch of that cut the place lies in ([`OwnCut`]); once on the floor it stays on
    /// it; and no sample is `near` a body. Never over water, so every such line is a way out too.
    fn way_clear(&self, to: Vec3, own: &OwnCut, near: &dyn Fn(Vec3) -> bool) -> bool {
        let from = self.from;
        let grow = (self.build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let n = (dx * dx + dz * dz).isqrt() as i64 / CLIMB_SAMPLE + 1;
        let most2 = i128::from(own.most) * i128::from(own.most);
        let mut on = false;
        for k in 0..=n {
            let (sx, sz) = (
                dx * i128::from(k) / i128::from(n),
                dz * i128::from(k) / i128::from(n),
            );
            let p = Vec3::new(from.x + sx as i64, 0, from.z + sz as i64);
            let here = self.ground.holds(p);
            if !here {
                let along = sx * i128::from(own.out[0]) + sz * i128::from(own.out[1]);
                if on
                    || along < 0
                    || along > own.end
                    || sx * sx + sz * sz > most2
                    || !self.own.iter().any(|r| near_ring(r, [p.x, p.z], grow))
                {
                    return false;
                }
            }
            if near(p) {
                return false;
            }
            on |= here;
        }
        on
    }

    /// Whether the straight line from `from` to `to`, sampled as [`Climb::way_out`] samples it, passes only over open
    /// floor, water or wading ground, or the boxes of the thing it is in (grown by the body's clearance): never through
    /// another cut (a wall, a box, another hull). A move over between two places of one thing (#7265) takes it.
    fn way_over(&self, to: Vec3) -> bool {
        let from = self.from;
        let grow = (self.build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let n = (dx * dx + dz * dz).isqrt() as i64 / CLIMB_SAMPLE + 1;
        (0..=n).all(|k| {
            let p = Vec3::new(
                from.x + (dx * i128::from(k) / i128::from(n)) as i64,
                0,
                from.z + (dz * i128::from(k) / i128::from(n)) as i64,
            );
            self.ground.holds(p) || self.passes(p, grow)
        })
    }

    /// Where the straight line from `from` to `to` first stands on the floor, sampled as [`Climb::way_out`] samples it
    /// (x and z; `to` when no sample does). Before it the line is over water or the thing's own boxes (#5669: a body
    /// stepping off a raised slot keeps its height until here, so it never sinks into its thing's own boxes).
    fn first_on(&self, to: Vec3) -> Vec3 {
        let from = self.from;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let n = (dx * dx + dz * dz).isqrt() as i64 / CLIMB_SAMPLE + 1;
        (0..=n)
            .map(|k| {
                Vec3::new(
                    from.x + (dx * i128::from(k) / i128::from(n)) as i64,
                    0,
                    from.z + (dz * i128::from(k) / i128::from(n)) as i64,
                )
            })
            .find(|&p| self.ground.holds(p))
            .unwrap_or(to)
    }

    /// How far a floor or a box reaches past the last point the body stands at, µm.
    fn clearance(&self) -> i64 {
        (self.build.size.radius_mm() + crate::ground::MARGIN) * 1000
    }

    /// How far from `from` toward `to` the thing's own boxes reach, µm (x and z, sampled as [`Climb::way_out`] samples
    /// it); None when they are nowhere on that line.
    fn own_to(&self, to: Vec3) -> Option<i64> {
        let from = self.from;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        let len = (dx * dx + dz * dz).isqrt() as i64;
        let n = len / CLIMB_SAMPLE + 1;
        (0..=n)
            .rev()
            .find(|k| {
                let p = [
                    from.x + (dx * i128::from(*k) / i128::from(n)) as i64,
                    from.z + (dz * i128::from(*k) / i128::from(n)) as i64,
                ];
                self.own.iter().any(|r| near_ring(r, p, 0))
            })
            .map(|k| len * k / n)
    }

    /// The open gap between the floor's edge and the thing's own boxes on the line from `from` to `to`, µm (#11181):
    /// nothing there holds a body. None when the line starts on the floor or the thing has no boxes on it.
    fn gap(&self, to: Vec3) -> Option<i64> {
        let on = self.first_on(to);
        let far = plan_between(self.from, on);
        let own = self.own_to(on)?;
        (far > 0).then(|| (far - self.clearance() - own).max(0))
    }

    /// Whether `p` is within [`CLIMB_BOUND`] of `from`.
    fn near(&self, p: Vec3) -> bool {
        let (dx, dz) = (i128::from(p.x - self.from.x), i128::from(p.z - self.from.z));
        dx * dx + dz * dz <= i128::from(CLIMB_BOUND) * i128::from(CLIMB_BOUND)
    }

    /// The nearest landing within [`CLIMB_BOUND`] of `from` with a way out, on a grid of [`CLIMB_STEP`] (ties by x,
    /// then z), on the main ground: a sealed pocket nearer is passed over for the nearest unsealed landing
    /// ([`Climb::open`]).
    fn nearest(&self) -> Option<Vec3> {
        self.nearest_where(&|l| self.open(l))
    }

    /// [`Climb::nearest`] among the landings `ok` keeps.
    fn nearest_where(&self, ok: &dyn Fn(Vec3) -> bool) -> Option<Vec3> {
        climb_grid()
            .iter()
            .map(|(_, dx, dz)| Vec3::new(self.from.x + dx, 0, self.from.z + dz))
            .find_map(|p| self.landing(p).filter(|&l| ok(l) && self.way_out(l)))
    }
}

/// Where a body of `build` that cannot rise at its seat `at`'s stand point (nor beside it, [`rise_point`]) climbs out
/// to on `ground` (E11d), with a way out from the seat's point: first the stand points of the thing's other seats
/// (`around`, by slot), each with its own short search; then the nearest point of the floor within [`CLIMB_BOUND`] of
/// the seat's point, on a grid of [`CLIMB_STEP`] (ties by x, then z). A target is a dry floor point within a step's
/// height of the seat's floor where no body stands (`taken`), and the line to it passes only over water, wading
/// ground or the seat's thing's own boxes before it reaches the floor. Never ground sealed off from the main
/// ground ([`Floors::sealed`]) while an unsealed target is within the bound; with none, the nearest sealed one, so the
/// body is never kept in its seat for good (a restart then places it out of the pocket). Bounded and the same for the
/// same inputs. `None`: no such floor within the bound.
fn climb_point(
    ground: &dyn Footing,
    at: &PlaceAt,
    around: &Around,
    taken: &dyn Fn(Vec3) -> bool,
    build: Build,
) -> R<Option<Vec3>> {
    let cl = Climb::of(ground, at, &around.own, taken, build);
    let others = around.places.iter();
    for o in others.filter(|o| o.floor == at.floor && o.place.slot != at.place.slot) {
        if let Some((p, _)) = rise_search(o, rise_bound(build), &|q| ground.holds(q))?
            && cl.near(p)
            && let Some(l) = cl.landing(p)
            && cl.open(l)
            && cl.way_out(l)
        {
            return Ok(Some(l));
        }
    }
    Ok(cl.nearest().or_else(|| cl.nearest_where(&|_| true)))
}

/// What a restart does with a body the log had standing ([`Slots::resume`], E11d).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resumed {
    /// On its floor: placed as it is.
    Stood,
    /// Off its floor (killed during a climb out), or over it but above it (killed during a step down, #5695): carried
    /// on, as a climb is, to this landing.
    Climbs(Vec3),
    /// Off its floor with no landing within [`CLIMB_BOUND`]: carried to the floor's nearest legal point
    /// ([`crate::ground::exits::nearest`]), the last resort, whose line is a way out all the same.
    Nearest(Vec3),
    /// Off its floor with no way out: never carried through a cut. The world seats it again in the seat it was
    /// climbing out of ([`Slots::over`]), so its next rise climbs out or is refused by name; with no such seat free it
    /// stands at the floor's nearest legal point (`worldd`'s `resume-placed`).
    Held,
    /// On its floor but more than [`RESUME_ABOVE`] below it (#5993: logged before its ground was corrected, as #5984
    /// raised dry ground beside water to the covers' tops): placed on the floor at once, at this point, and named
    /// (`resume-lifted`) with where the log had it, never lifted silently.
    Lifted(Vec3),
    /// Off its floor over no seat it could be climbing out of (#7129: inside a thing's boxes, as a load set down where
    /// it stood): left where it is, never moved to resolve the overlap, and named (`resume-overlap`).
    Overlaps,
}

/// What a restart does with a body it handed back into a place whose rise cannot let it out
/// ([`Slots::let_out_restored`], #8451).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LetOut {
    /// Its rise lets it out: held there, as before.
    Rises,
    /// Let go of its place and carried, along a straight way out, to this point on its floor.
    SetDown(Vec3),
    /// No way out at all: held there, refused by name ([`NO_WAY_OUT`]).
    Held(Refusal),
}

/// The refusal of a restart's way out for a body held in a place with none ([`LetOut::Held`]).
pub const NO_WAY_OUT: &str = "place-no-way-out";

/// The refusal of a take or a lift of a thing a body uses a place of, or of what such a thing rests on (#8725,
/// [`thing_in_use`]), and of a removal of the thing a form is done at with a body on or in it.
pub const THING_IN_USE: &str = "thing-in-use";

/// [`THING_IN_USE`] for `by`, who asks for what `thing` is or rests on while `user` uses a place of `thing`: it says the
/// way out.
pub fn thing_in_use(by: Option<Id>, thing: Id, user: Id) -> Refusal {
    let next = if by == Some(user) {
        "leave it first, then ask again".to_owned()
    } else {
        format!(
            "ask {} to leave it, or wait until it is free, then ask again",
            show(user)
        )
    };
    Refusal {
        name: THING_IN_USE,
        detail: format!(
            "{} uses a place of {}; next: {next}",
            show(user),
            show(thing)
        ),
    }
}

/// The refusal `slot-occupied` of a put into slot `slot` of `thing`, which holds `most` already (#8745): the way out, and
/// never what it holds, which a closed container keeps from those who may not see in.
pub fn slot_taken(thing: Id, slot: u64, most: usize) -> Refusal {
    Refusal {
        name: "slot-occupied",
        detail: format!(
            "slot {slot} of {} holds all it can (most {most}); next: choose a free place, or wait until this one is \
             free, then ask again",
            show(thing)
        ),
    }
}

/// What a rise is told while its body is still on foot on its way to its place.
pub const ON_ITS_WAY: &str = "you are still on your way into your place; next: wait until you are in it, then rise; \
     or stop, or walk off, which frees you at once";
/// And while it lets itself down into it, which runs to its end.
const ON_ITS_WAY_DOWN: &str =
    "you are still on your way into your place; next: wait until you are in it, then rise";

/// The refusal `not-seated` of a rise by a body in no place, or `on_way` (into its place, or out of it): what is so, and
/// what to do next.
pub fn not_seated(on_way: Option<&'static str>) -> Refusal {
    Refusal {
        name: "not-seated",
        detail: on_way
            .unwrap_or(
                "you are in no place to get up from; next: walk as you are, or sit or lie down somewhere first",
            )
            .to_owned(),
    }
}

/// The refusal `place-unknown` of a sit on `thing`, which has no place for a body, or, by `slot`, none in that slot.
fn place_unknown(thing: Id, slot: Option<u64>) -> Refusal {
    let thing = show(thing);
    Refusal {
        name: "place-unknown",
        detail: match slot {
            Some(slot) => format!(
                "{thing} has no place for a body in its slot {slot}; next: ask for {thing} and name no slot, and you are \
                 given a free one"
            ),
            None => format!(
                "{thing} has no place for a body to sit, lie or stand in; next: choose a thing that has one, then ask again"
            ),
        },
    }
}

/// Refuses [`THING_IN_USE`] when one of `used` (a thing, its user) is `thing` or rests on it in `tree`.
fn free_in(used: &[(Id, Id)], tree: &Tree, thing: Id, by: &[Id]) -> R<()> {
    let on = |t: Id| {
        let up = |n: &Id| tree.handle(*n).and_then(|h| tree.node(h)?.parent());
        std::iter::successors(Some(t), up)
            .take(64)
            .any(|n| n == thing)
    };
    match used.iter().find(|(t, _)| on(*t)) {
        Some(&(t, user)) => Err(thing_in_use(by.contains(&user).then_some(user), t, user)),
        None => Ok(()),
    }
}

/// #8794: the refusal of a place nobody can stand at to take it ([`Slots::set_ground`]).
pub const PLACE_NO_GROUND: &str = "place-no-ground";

/// #11559: the refusal of a place on a thing that has fallen over ([`PlaceAt::overturned`]).
pub const PLACE_OVERTURNED: &str = "place-overturned";

/// #10926: the refusal of one who asks for a place of a thing and names none, where only a place is free that the world
/// chooses for nobody ([`Slots::set_by_name`]).
pub const PLACE_BY_NAME: &str = "place-by-name";

/// #9009: the refusal of a place asked for while it waits to be judged again, past what one tick judges for intents
/// ([`Slots::set_judging`]): its answer is not yet known, and is within a few ticks.
pub const PLACE_JUDGING: &str = "place-judging";

/// #8726: the refusal of a sit, lie, join or rise on a thing that is carried ([`Slots::withhold`]).
pub const THING_NOT_AT_REST: &str = "thing-not-at-rest";

/// What a restart does with a body it finds on a line of holds (#7373, #7478, [`Slots::resume_on_holds`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnHolds {
    /// Carried down the holds below it to the foot: the line and its contacts, and where and when it lands.
    Down(replica::moves::HoldLine, replica::moves::Landing),
    /// Held on the line while the foot is taken or blocked (on its lowest point clear of other bodies): the line and its
    /// contacts, the point it is held at, and why, by name (`holds-foot-taken`, `holds-foot-blocked`).
    Waits(replica::moves::HoldLine, Vec3, &'static str),
}

impl Resumed {
    /// The landing the world carries the body to, if any.
    pub fn to(self) -> Option<Vec3> {
        match self {
            Resumed::Climbs(p) | Resumed::Nearest(p) => Some(p),
            Resumed::Stood | Resumed::Held | Resumed::Lifted(_) | Resumed::Overlaps => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Resumed::Stood => "stood",
            Resumed::Climbs(_) => CLIMB_OUT,
            Resumed::Nearest(_) => "resume-nearest",
            Resumed::Held => "resume-held",
            Resumed::Lifted(_) => "resume-lifted",
            Resumed::Overlaps => "resume-overlap",
        }
    }
}

/// A body at `at` on `floor` (`frame`'s node), placed: as the mover places it when it stands on the floor; else, off
/// the floor, where it is, its piece and triangle the floor's nearest legal point's (no step reads them before it is
/// carried or walks). `off-surface` only when the floor has no ground at all.
pub fn placed_off(
    floor: &Surface,
    id: Id,
    frame: Frame,
    at: Vec3,
    facing: Quat,
    build: Build,
) -> R<crate::mover::Body> {
    if let Ok(b) = floor.place_built(id, frame, at, facing, build) {
        return Ok(b);
    }
    let Some((_, to)) = floor.nearest(at) else {
        return refuse("off-surface", format!("({}, {}) µm: no ground", at.x, at.z));
    };
    let mut b = floor.place_built(id, frame, to, facing, build)?;
    b.pose.position.x = at.x;
    b.pose.position.z = at.z;
    b.pose.position.y = at.y;
    Ok(b)
}

/// A rise's step off its seat, µm, below which the body is stood at the stand point at once (less than a tick's walk).
pub const STEP_OFF_MIN: i64 = 50_000;

/// How long a rise's step off its seat takes at least, from its contact: as long as a sit's lowering (P4d). It outlasts
/// the rise's move; a walk asked meanwhile waits for its landing ([`crate::host::Runner`]). A longer step takes longer
/// ([`step_off_time`]).
pub const STEP_OFF: Micros = 600_000;

/// How long a rise's step off its seat takes over `len` µm, from its contact (#6823): [`STEP_OFF`], or longer where the
/// step is long, so that no tick moves the body faster than a walk ([`crate::gaits::WALK`]). The step is an eased glide
/// ([`crate::controller::Glide`], `3u² − 2u³`), at its fastest 1.5 times its mean, so it takes `3 × len ÷ (2 × walk)`, as
/// [`climb_glide`] and [`holds::up_time`] are timed (#9030: timed at a walk's mean, a step off clear of the place, 860 mm
/// and more since #8853, peaked at 2.1 m/s). A seat whose stand point is metres from it (a boat's seat and the bank it is
/// boarded from, a punt's and its plank) is stepped off at walking pace, never slid there in [`STEP_OFF`] (4.5 m in 0.6 s
/// was 7.5 m/s, faster than any gait).
pub fn step_off_time(len: i64) -> Micros {
    STEP_OFF.max(walk_glide_time(len))
}

/// `t` rounded up to whole ticks, as a move's phase is timed so that its contact is a tick's (#9035).
fn whole_ticks(t: Micros) -> Micros {
    (t.saturating_add(TICK - 1) / TICK).saturating_mul(TICK)
}

/// How long an eased glide over `len` µm takes so that at its fastest, 1.5 times its mean, it moves at a walk
/// ([`crate::gaits::WALK`]): `3 × len ÷ (2 × walk)`.
fn walk_glide_time(len: i64) -> Micros {
    let speed = crate::gaits::WALK.speed.unsigned_abs().max(1);
    let walked = 3 * u128::from(len.unsigned_abs()) * 1_000_000;
    let walked = walked.div_ceil(2 * u128::from(speed));
    Micros::try_from(walked).unwrap_or(Micros::MAX)
}

/// The world's carry of a climb out (E11d) or of its rest after a restart: along a straight line to `to` on `floor` at
/// walking speed, waiting at its end while another body stands there (#4215).
pub fn climb_track(floor: Id, to: Vec3) -> crate::controller::Track {
    crate::controller::Track {
        link: None,
        line: vec![to],
        speed: crate::gaits::WALK.speed,
        to: floor,
        arrive: None,
        hold: true,
    }
}

/// How fast the world carries a body up or down at most, µm a second: a walk ([`crate::gaits::WALK`]) up the steepest
/// ground a body stands on ([`crate::ground::STEEP`], 30°), whose rise is half its length along the slope: 35 mm a tick.
pub const CLIMB_RATE: i64 = crate::gaits::WALK.speed / 2;

/// How far below its seat the feet of a sitting body are at most, µm (#11089): on a lower seat they are where the seat
/// stands, on a higher one they hang. The page draws a sitter by the same length (`SEAT_REACH`).
pub const LEGS_HANG: i64 = 1_200_000;

/// How far below the point of a place of `at` the feet are of a body of `build` held there in `stance`, µm (#11089): none
/// where it stands, the place's height where it lies, that or [`LEGS_HANG`] where it sits. A hovering body's own point
/// is over its floor by its hover. So the way onto a place ends, and the way off it begins, where the body is drawn there.
fn feet_below(at: &PlaceAt, stance: Stance, build: Build) -> i64 {
    match stance {
        Stance::Stand => 0,
        Stance::Sit => at.place.height.min(LEGS_HANG) - build.hover_mm * 1000,
        Stance::Lie => at.place.height - build.hover_mm * 1000,
    }
}

/// How far from the way up from a place's stand point to its lowest hold a restart still finds a body on its line of
/// holds, µm ([`Slots::line_at`]): a body's own clearance, since a climb starts where the body stood.
const STEP_ASIDE_ON_LINE: i64 = 300_000;

/// How far from the line of a step off a place a restart still finds a body on it, µm ([`Slots::way_begun`], #10249):
/// the step of the grid a climb out's landing is searched on.
const ON_WAY_OUT: i64 = CLIMB_STEP;

/// How far above its floor a restart sets a body down at once, µm ([`Slots::resume`], #5695): a walk's climb in one
/// 50 ms tick at [`CLIMB_RATE`], 35 mm. A body higher above it is carried down at that rate.
pub const RESUME_ABOVE: i64 = CLIMB_RATE / 20;

/// The world's tick, µs, as [`RESUME_ABOVE`] counts it.
const TICK: Micros = 50_000;

/// How long the world's glide takes a body up or down `rise` µm at least (#5695): its ease ([`crate::controller::Glide`],
/// `3u² − 2u³`) is at its fastest 1.5 times its mean, so `3 × rise ÷ (2 × CLIMB_RATE)`, in whole ticks, keeps every
/// tick within a walk's climb ([`RESUME_ABOVE`]). 2.05 s for a stage's 940 mm; none for no rise.
pub fn climb_glide(rise: i64) -> Micros {
    let per = 2 * i128::from(RESUME_ABOVE);
    let ticks = (3 * i128::from(rise.max(0)) + per - 1) / per;
    Micros::try_from(ticks).map_or(Micros::MAX, |t| t.saturating_mul(TICK))
}

/// [`climb_track`] for a body stepping off a raised standing slot (#5669): from `from`, the slot's point with its
/// height, level to `edge` (x and z: where its line first stands on the floor, [`Climb::first_on`]), then to `to` on
/// `floor`; at walking speed, slower where a leg is steeper than [`CLIMB_RATE`] allows, so no tick moves it more than
/// a walk's step sideways or a walk's climb up or down. Its height is kept while it is over its thing's own boxes.
pub fn step_down_track(floor: Id, from: Vec3, edge: Vec3, to: Vec3) -> crate::controller::Track {
    let mut track = climb_track(floor, to);
    let level = Vec3::new(edge.x, from.y, edge.z);
    if (level.x, level.z) != (from.x, from.z) {
        track.line.insert(0, level);
    }
    track.speed = line_speed(from, &track.line);
    track
}

/// How fast at most a body is carried from `from` along `line`, µm a second: a walk, slower where a leg is steeper than
/// [`CLIMB_RATE`] allows.
fn line_speed(from: Vec3, line: &[Vec3]) -> i64 {
    let (mut speed, mut at) = (crate::gaits::WALK.speed, from);
    for &p in line {
        let rise = i128::from((at.y - p.y).abs());
        if rise > 0 {
            let most = i128::from(CLIMB_RATE) * i128::from(line_long(at, &[p])) / rise;
            speed = speed.min(i64::try_from(most).unwrap_or(i64::MAX)).max(1);
        }
        at = p;
    }
    speed
}

/// How long the way from `from` along `line` is, µm.
fn line_long(from: Vec3, line: &[Vec3]) -> i64 {
    let pts: Vec<Vec3> = std::iter::once(from).chain(line.iter().copied()).collect();
    holds::along(&pts).pop().unwrap_or(0)
}

/// How long an eased glide from `from` along `line` takes at least, in whole ticks, each piece at its own pace
/// ([`crate::controller::Controller::glide_over`]): at its fastest, 1.5 times its mean, a level one goes at a walk, and
/// only a steep one slower, down to [`CLIMB_RATE`].
fn line_glide(from: Vec3, line: &[Vec3]) -> Micros {
    let (mut walked, mut at) = (0i128, from);
    for &p in line {
        walked += i128::from(crate::controller::carried_as(at, p));
        at = p;
    }
    let per = 2 * i128::from(crate::gaits::WALK.speed.max(1));
    let us = (3 * walked * 1_000_000 + per - 1) / per;
    whole_ticks(Micros::try_from(us).unwrap_or(Micros::MAX))
}

/// Where the way between a seat more than a step below its floor (`foot`, at the feet's height) and the place `stands`
/// on that floor bends (#11089): level over the floor to its rim, then down, so nobody sinks into a deck on the way to
/// a boat. The rim is a body's clearance beyond the last point a body stands at ([`Climb::first_on`], as `clear` has
/// it from the seat). Where the thing's own boxes reach farther than a body's clearance from the seat toward the floor,
/// the way comes down just inside their side, and goes level from there to the seat (#11181); not where the gap before
/// that side is wider than [`STEP_ACROSS`], which no step crosses: there it stays one line down, as it was. From the
/// floor to the seat; empty for a seat less far down, or one with the floor under it.
fn rim(clear: &Climb<'_>, foot: Vec3, stands: Vec3) -> Vec<Vec3> {
    if stands.y - foot.y <= crate::ground::STEP * 1000 {
        return Vec::new();
    }
    let on = clear.first_on(stands);
    let far = plan_between(foot, on);
    if far == 0 {
        return Vec::new();
    }
    let out = clear.clearance();
    let along = |left: i64, y: i64| {
        let f =
            |a: i64, b: i64| a + (i128::from(b - a) * i128::from(left) / i128::from(far)) as i64;
        Vec3::new(f(foot.x, on.x), y, f(foot.z, on.z))
    };
    let edge = (far - out).max(0);
    let mut line = vec![along(edge, stands.y)];
    let inside = clear.own_to(on).map_or(0, |own| own - out).min(edge);
    if inside >= CLIMB_SAMPLE && clear.gap(on).is_some_and(|g| g <= STEP_ACROSS) {
        line.push(along(inside, foot.y));
    }
    line
}

/// The widest open gap a body steps over between its floor's edge and the side of what it gets into, µm (#11181).
pub const STEP_ACROSS: i64 = 1_000_000;
/// How far from the floor's edge the side of a thing moored right beside it is told to lie, µm ([`Apart`]).
const MOORED: i64 = 200_000;

/// How far a thing that is boarded lies from the floor it is boarded from, where that is farther than a body steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Apart {
    /// The open gap between the floor's edge and the thing's side, µm.
    pub gap: i64,
    /// What moves it to right beside that edge, µm on its floor (x and z).
    pub by: [i64; 2],
}

/// #11181: whether place `at`, boarded from its stand point, lies farther from its floor's edge than a body steps
/// ([`STEP_ACROSS`]), its thing's own boxes `own`, on the walk map of `view` for a standard body. None where a step
/// reaches it, and where that can't be told: a place with the floor under it, or a thing with no boxes toward it.
pub fn apart(
    view: &crate::walk::town::View<'_>,
    at: &PlaceAt,
    own: &[[[i64; 2]; 4]],
) -> Option<Apart> {
    let ground = OnMap {
        view,
        node: at.floor,
        y: at.point.y - at.place.height,
    };
    let clear = Climb::of(&ground, at, own, &|_| false, STANDARD_BUILD);
    let stand = at.stand().ok()?;
    let gap = clear.gap(stand).filter(|g| *g > STEP_ACROSS)?;
    let on = clear.first_on(stand);
    let far = i128::from(plan_between(clear.from, on).max(1));
    let by = |a: i64, b: i64| (i128::from(b - a) * i128::from(gap - MOORED) / far) as i64;
    Some(Apart {
        gap,
        by: [by(clear.from.x, on.x), by(clear.from.z, on.z)],
    })
}

/// #11181: how far below the ground at its stand point the floor of `at`'s own thing lies (a boat's bottom under the deck
/// one boards it from), µm, as a standard body stands there on the ground of `view`: how far down it steps to take the
/// place. Below zero for one it steps up to; None where nobody stands at that point.
pub fn down(view: &crate::walk::town::View<'_>, at: &PlaceAt) -> Option<i64> {
    let ground = view.surfaces().get(&at.floor)?;
    let frame = Frame {
        node: at.floor,
        slot: None,
    };
    let on = ground.place(at.thing, frame, at.stand().ok()?, Quat::IDENTITY);
    Some(on.ok()?.pose.position.y - (at.point.y - at.place.height))
}

/// Today's standing reach of the standard 1.75 m body (`BODY_MODEL.overheadMax`, 2.06 m), µm: the highest seat top it
/// gets onto. Above it a body would have to climb.
pub const STANDARD_REACH: i64 = 2_060_000;

/// The build a body has until its admitted one is given ([`Slots::admit`]): today's walking body, 1.75 m.
pub const STANDARD_BUILD: Build = Build {
    size: Size::Standard,
    height_mm: 1_750,
    hover_mm: 0,
    grip_mm: None,
};

/// A body's standing reach, µm (today's `seatReach`, #1083): [`STANDARD_REACH`] scaled by its height over the standard
/// 1.75 m; a hovering body (a floater) reaches the standard height, unscaled.
pub fn standing_reach(build: Build) -> i64 {
    if build.hover_mm > 0 {
        return STANDARD_REACH;
    }
    let h = i128::from(build.height_mm.max(0));
    i64::try_from(i128::from(STANDARD_REACH) * h / i128::from(STANDARD_BUILD.height_mm))
        .unwrap_or(i64::MAX)
}

/// The standing-height admission shared by a slot take and template audits. `holds` contains only a line the
/// caller may climb from its floor; an empty line judges the seat itself. Passing a possible line in an audit is a
/// lower bound: refusal proves the seat unreachable even if that line were usable, but success does not prove it.
pub fn check_place_reach(thing: Id, height: i64, holds: &[Vec3], reach: i64) -> R<()> {
    let height = holds
        .iter()
        .map(|h| height.saturating_add(h.y))
        .min()
        .unwrap_or(height);
    if height > reach {
        return refuse(
            "place-out-of-reach",
            format!(
                "{}: {} µm above the floor, standing reach {} µm",
                show(thing),
                height,
                reach
            ),
        );
    }
    Ok(())
}

/// A seat where it is: its thing, its kind's data, its slot's point in the floor's frame (µm), its thing's turn and its
/// own, and the floor's node, whose surface a body stands on to sit and is set back on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceAt {
    pub thing: Id,
    pub place: Place,
    pub point: Vec3,
    /// How its thing is turned in the floor's frame. The stand point and the places' offsets are in the thing's axes,
    /// which the slot's own turn ([`PlaceAt::yaw`]) does not turn.
    pub facing: Quat,
    /// The slot's own turn in its thing's axes, millidegrees about +y (its `yaw_mdeg`): its front is the thing's +z
    /// turned by it ([`PlaceAt::front`]). A body in the slot is held in the thing's axes, its pose without this turn: the
    /// page adds it as it draws the body.
    pub yaw: i64,
    pub floor: Id,
    /// The slot's other places when it holds more than one body (E16, its `most`): each one's offset from the slot's
    /// point in the slot's own frame, µm. Empty for a slot of one body, held at its point.
    pub more: Vec<Vec3>,
    /// Each place's turn from the slot's front, millidegrees about +y (#6774): its arrangement's facing less the slot's
    /// own yaw (`replica::arrange`), place 0's first. A body handed into place k is held turned by it in the slot's
    /// frame, so it faces the way its place does (rows toward a stage, pairs each other); unturned (the slot's front, as
    /// before) for a place it does not name. Empty for a slot of one body.
    pub turns: Vec<i64>,
}

impl PlaceAt {
    /// How many bodies the seat holds: its point and its other places.
    pub fn most(&self) -> u32 {
        u32::try_from(self.more.len()).map_or(u32::MAX, |n| n.saturating_add(1))
    }

    /// Place `k`'s position in the slot's frame, µm: 0 is the slot's point.
    pub fn spot(&self, k: u32) -> Vec3 {
        match k.checked_sub(1) {
            Some(i) => self.more.get(i as usize).copied().unwrap_or(Vec3::ZERO),
            None => Vec3::ZERO,
        }
    }

    /// How a body held in place `k` is turned in the slot's frame ([`PlaceAt::turns`]): unturned when it names none.
    pub fn turn(&self, k: u32) -> R<Quat> {
        match self.turns.get(k as usize) {
            Some(&t) if t != 0 => Quat::from_yaw_mdeg(t).map_err(|e| Refusal {
                name: e.name(),
                detail: "a place's turn".into(),
            }),
            _ => Ok(Quat::IDENTITY),
        }
    }

    /// #11559: whether its thing has fallen over: turned so far that its top points more to the side, or down, than up
    /// (more than 45 degrees off level, whichever way). One leaning less is used as it is.
    pub fn overturned(&self) -> bool {
        let [w, x, y, z] = self.facing.parts().map(i128::from);
        // How far the thing's own up still points up, of `UNIT` squared.
        let up = w * w + y * y - x * x - z * z;
        let unit = i128::from(replica::pose::UNIT);
        up <= 0 || 2 * up * up < unit.pow(4)
    }

    /// The stand point in the floor's frame, µm (its height is the floor's, found when the body is placed).
    pub fn stand(&self) -> R<Vec3> {
        let [x, z] = self.place.stand;
        let d = self
            .facing
            .rotate(Vec3::new(x, 0, z))
            .map_err(|e| Refusal {
                name: e.name(),
                detail: "a stand point".into(),
            })?;
        Ok(Vec3::new(self.point.x + d.x, 0, self.point.z + d.z))
    }

    /// The point a walk to take this place aims at, µm, the floor's frame (#7671): its stand point at the floor's
    /// height under the slot (its point less its height). worldd's act walks there before a sit, and its published
    /// place classes judge it ([`crate::walk::town::View::walk_end`]).
    pub fn walk_end(&self) -> R<Vec3> {
        let stand = self.stand()?;
        Ok(Vec3::new(
            stand.x,
            self.point.y - self.place.height,
            stand.z,
        ))
    }

    /// The point a walk to take place `k` of this seat in `stance` aims at, µm, the floor's frame (#8492): for a body
    /// standing, that place's own stand point (the seat's moved by the place's offset, where a hand-in measures it,
    /// [`spot_stand`]; worldd's `aim_places` walks each walker there); for a body seated, the seat's
    /// ([`PlaceAt::walk_end`]), whichever place it takes. worldd's act and its published place classes both ask it.
    pub fn walk_end_of(&self, k: u32, stance: Stance) -> R<Vec3> {
        let end = self.walk_end()?;
        if stance != Stance::Stand || k == 0 {
            return Ok(end);
        }
        let d = self.facing.rotate(self.spot(k)).map_err(|e| Refusal {
            name: e.name(),
            detail: "a slot's place".into(),
        })?;
        Ok(Vec3::new(end.x + d.x, end.y, end.z + d.z))
    }

    /// The way the slot faces, a level vector of 1 m in the floor's frame: the thing's +z turned by the slot's own
    /// [`PlaceAt::yaw`], then as its thing stands ([`PlaceAt::facing`]). The page faces a sitter the same way.
    pub fn front(&self) -> R<Vec3> {
        slot_front(self.yaw)
            .and_then(|f| self.facing.rotate(f))
            .map_err(|e| Refusal {
                name: e.name(),
                detail: "a slot's facing".into(),
            })
    }

    /// The facing of a body that sits in this place, or stands up from it: the way the seat faces ([`PlaceAt::front`]),
    /// as a body faces, its +x turned on the level ([`crate::controller::facing_toward`]). Not the seat's own turn,
    /// which would face the body along the seat's +x, a quarter turn off.
    pub fn sat_facing(&self) -> R<Quat> {
        let out = self.front()?;
        crate::activity::carry::yaw_toward([out.x, out.z])
    }
}

/// The front of a slot turned `yaw` millidegrees in its thing's axes: their +z, 1 m long, turned by it. The one rule for
/// the way a body in a slot faces ([`PlaceAt::front`] on its floor, the served world's reach in the slot's frame).
pub fn slot_front(yaw: i64) -> Result<Vec3, replica::pose::PoseRefusal> {
    Quat::from_yaw_mdeg(yaw)?.rotate(Vec3::new(0, 0, 1_000_000))
}

/// One request of a tick: `body` asks to take the seat of `thing` in `slot` by move `mv`, to be held there in
/// `stance`; with no slot, the world picks the thing's free slot nearest the body (C19, #3457).
#[derive(Clone, Debug)]
pub struct Request<'a> {
    pub body: Id,
    pub thing: Id,
    pub slot: Option<u64>,
    pub mv: &'a Move,
    pub stance: Stance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The sit or lie in progress; `in_slot` once its contact handed the body over; `from`, where the body stood
    /// when the world began gliding it onto the seat (none with no glide); `over`, the place of the same thing it
    /// moves over from (#7265), still held, and its pose still in that place's frame, until contact hands it over.
    Lowering {
        instance: Instance,
        in_slot: bool,
        from: Option<Vec3>,
        over: Option<Spot>,
    },
    /// In the slot, its legs held by a driver with no timer (none when another claim took them).
    Seated(Option<Driver>),
    Rising(Instance),
}

#[derive(Clone, Copy, Debug)]
struct Hold {
    body: Id,
    stance: Stance,
    state: State,
}

/// What the slots know of a thing that goes from stop to stop ([`Slots::calls`]).
#[derive(Clone, Debug)]
struct Calling {
    /// The stops of a lap: each one's station of its course, the thing it stands at there, and that thing's place in the
    /// frame the course is in.
    stops: Vec<(usize, Id, Vec3)>,
    /// How long past its time it waits at a stop for one who is on the way to it, µs.
    waits: Micros,
    /// Where it is put down, until its places have followed it there: nobody gets on or off before that.
    to: Option<Vec3>,
    /// From when on nobody new gets on where it stands, once it waits there ([`Slots::shuts`]).
    shuts: Option<Micros>,
    /// Nobody drives it: it goes to its next stop and stands there until somebody does ([`Slots::stays`]).
    stays: bool,
}

/// How near to a stop one is told to wait there, not to walk there, µm.
const BY_A_STOP: i64 = 12_000_000;

/// How long before a line leaves its stop a rider may still begin to get off, µs: a few ticks, so that it is never begun
/// in the tick it leaves in. It then waits for them.
const LEAVING: Micros = 200_000;

/// The claim that holds a seated body's legs and stance: no timer, nothing cancels it; [`Slots::rise`] ends it.
pub fn seated_shape() -> SkillShape {
    SkillShape {
        name: Name::new("souls:seated").unwrap_or_else(|| unreachable!("a literal name")),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    }
}

/// A seat's key: its thing and its slot (C19, #3457).
type Key = (Id, u64);

/// A body's place in a seat (E16): the seat's thing and slot, and which of its places ([`PlaceAt::spot`]).
type Spot = (Id, u64, u32);

fn seat_of(s: Spot) -> Key {
    (s.0, s.1)
}

/// Every seat, and who holds each of its places.
#[derive(Default)]
pub struct Slots {
    places: BTreeMap<Key, PlaceAt>,
    held: BTreeMap<Spot, Hold>,
    by_body: BTreeMap<Id, Spot>,
    changed: Vec<Id>,
    /// The climbs out begun (E11d), drained by the world ([`Slots::climbs`]).
    climbs: Vec<ClimbOut>,
    /// The bodies whose rise under way ends at the stand point as before #8853 ([`Slots::rise_stays`]).
    rise_near: BTreeSet<Id>,
    /// How many step lines the last rise tried for a point clear of its place ([`Slots::rise_lines`]).
    rise_lines: usize,
    /// Each seat's thing's own boxes on its floor, which a body climbing out of it may pass over (E11d).
    footprints: BTreeMap<Id, Footprint>,
    /// Each body's admitted build, as its adapter gave it; [`STANDARD_BUILD`] when none was.
    builds: BTreeMap<Id, Build>,
    /// The things that move on a course (a punt, #3603): their loaded tracks and their homes. A seat on one is taken
    /// only while it stands at its home with time to cross left, and left only there.
    moving: BTreeMap<Id, (crate::courses::Table, Vec3)>,
    /// Those of them that go from stop to stop (#10182): got on and off wherever they are put down.
    calling: BTreeMap<Id, Calling>,
    /// Those of them somebody drives (#4932): nobody gets on or off one until it is put down.
    driven: BTreeSet<Id>,
    /// The seats that move with their cabin (N14): each one's loaded run, and the seat as it stands at each station
    /// where riders get on and off.
    runs: BTreeMap<Key, Run>,
    /// The things whose runs were registered or retired since the world last asked ([`Slots::runs_changed`]).
    runs_changed: std::collections::BTreeSet<Id>,
    /// The stop each rise from a moving seat was started at: where it stands the body.
    rising: BTreeMap<Spot, PlaceAt>,
    /// Each place's line of holds (#7373, [`holds`]): each hold's offset from the slot's point in its frame, µm, foot to
    /// top. A place with none is got into as before.
    holds: BTreeMap<Key, Vec<Vec3>>,
    /// Each line's grips (#7525): points of the thing only hands hold, never stood on or passed through, as offsets
    /// from the slot's point in its frame, µm, as its holds are.
    grips: BTreeMap<Key, Vec<Vec3>>,
    /// The places the world never chooses for anybody, each with how it is asked for ([`Slots::set_by_name`]).
    by_name: BTreeMap<Key, String>,
    /// The line each climb down begun at a rise's contact publishes, and where and when it lands, by body: taken by
    /// [`Slots::fire`] onto the rise's record.
    down: BTreeMap<Id, (replica::moves::HoldLine, replica::moves::Landing)>,
    /// The bodies climbing down a thing's line of holds, by body: the thing, and the floor and point it lands on at the
    /// foot. On the thing until it lands there ([`Slots::climbing_on`]).
    on_line: BTreeMap<Id, (Id, Id, Vec3)>,
    /// What each ride's trip end sets back (`crate::courses::rides::trip_ends`), and whether its seats were between
    /// stops when last asked ([`Slots::trip_ended`]).
    trips: BTreeMap<Id, (Vec<(u64, replica::encode::Value)>, bool)>,
    /// The courses the world gives at its start and after an edit to things that have one of their own where they stand
    /// ([`Slots::give_course`]), drained by its next tick ([`Slots::courses_given`]), which writes each.
    given: Vec<(Id, Option<crate::courses::Course>)>,
    /// #8726: the things carried now (in a hand, on a crew's frame), whose places are not offered
    /// ([`Slots::withhold`]).
    withheld: BTreeSet<Id>,
    /// #11441: the grounds that are worked on, where nobody lies down ([`Slots::work_on`]). Never stored: a world opened
    /// again is given them again.
    worked: Vec<worked::Worked>,
    /// #8726: the things that moved while a body was on its way into or out of one of their places, so those could not
    /// follow ([`Slots::follow`]): read again once they can ([`Slots::to_read_again`]).
    stale: BTreeSet<Id>,
    /// #4932: the places whose things give them no more, each kept for whoever is in it ([`Slots::keeps`]): read again
    /// once all of them have left ([`Slots::to_read_again`]). Each with whether that was asked for since.
    kept: BTreeMap<Key, bool>,
    /// #4932: the things put down where their courses had them, until their places have followed them there
    /// ([`Slots::puts_down`]).
    unfollowed: BTreeSet<Id>,
    /// #8794: the places nobody can stand at to take them, not offered until somebody can ([`Slots::set_ground`]).
    /// Worked out from the ground, never stored: a world opened again works it out again.
    no_ground: BTreeSet<Key>,
    /// #9009: the places asked for while they wait to be judged again, past what one tick judges for intents: neither
    /// offered nor refused [`PLACE_NO_GROUND`] on an answer that may be old, but refused [`PLACE_JUDGING`] until judged
    /// ([`Slots::set_judging`]). Never stored.
    judging: BTreeSet<Key>,
    /// #8794: the places by the ground they are taken from: the floor and each of its squares
    /// ([`crate::ground::SQUARE`]) within [`GROUND_NEAR`] of where a walk to one ends. So ground cut again gives the
    /// places on it with one lookup a square ([`Slots::on_ground`]).
    by_ground: BTreeMap<(Id, (i32, i32)), BTreeSet<Key>>,
    /// #9016: how far the world's clock has got, the start of the newest tick due, given by the world each tick
    /// ([`Slots::set_clock`]). A restarted world runs the ticks it owes, each at its own past start: whether a seat or
    /// a thing on a course stands at a stop, for a rise, a board or a leave, is judged where the clock has it
    /// ([`Slots::judged`]), never at an owed tick's start.
    newest_due: Option<Micros>,
    /// #9016: the clock's time when a judgement read it past the tick's start: told to the recorder as the tick's
    /// `Late` input ([`Slots::counted_late`]), so a replay judges at the same time; 0 when none was (a clock past a
    /// tick's start is past 0). Atomic, so a judgement keeps it through `&self` wherever the slots are read.
    counted_late: std::sync::atomic::AtomicI64,
}

/// How far from where a walk to a place ends ground cut again has the place judged again, µm (#8794): beyond a step clear
/// of what is in the way and the widest body's radius.
const GROUND_NEAR: i64 = 3_000_000;

/// The ground `at` is taken from, as [`Slots::on_ground`] looks it up.
fn ground_of(at: &PlaceAt) -> BTreeSet<(Id, (i32, i32))> {
    let side = crate::ground::SQUARE * 1000;
    let square = |v: i64| i32::try_from(v.div_euclid(side)).unwrap_or(i32::MAX);
    let mut out = BTreeSet::new();
    for end in (0..at.most()).filter_map(|k| at.walk_end_of(k, Stance::Stand).ok()) {
        for i in square(end.x - GROUND_NEAR)..=square(end.x + GROUND_NEAR) {
            for j in square(end.z - GROUND_NEAR)..=square(end.z + GROUND_NEAR) {
                out.insert((at.floor, (i, j)));
            }
        }
    }
    out
}

impl Slots {
    pub fn new() -> Slots {
        Slots::default()
    }

    /// #9016: how far the world's clock has got for the tick about to run (`None`: no further than its start).
    pub fn set_clock(&mut self, newest_due: Option<Micros>) {
        self.newest_due = newest_due;
    }

    /// #9016: the time a judgement of where a moving seat or thing stands is made at for a tick starting at `now`: the
    /// clock's, when it has got past `now`, which is then kept for [`Slots::counted_late`].
    fn judged(&self, now: Micros) -> Micros {
        match self.newest_due {
            Some(due) if due > now => {
                self.counted_late
                    .store(due, std::sync::atomic::Ordering::Relaxed);
                due
            }
            _ => now,
        }
    }

    /// #9016: the clock's time a judgement read this tick past its start, once: the world records it as the tick's
    /// `Late` input.
    pub fn counted_late(&mut self) -> Option<Micros> {
        Some(std::mem::take(self.counted_late.get_mut())).filter(|t| *t > 0)
    }

    /// Gives `body`'s admitted build, whose standing reach a seat's height is compared with ([`standing_reach`]).
    pub fn admit(&mut self, body: Id, build: Build) {
        self.builds.insert(body, build);
    }

    /// How high `body` holds, raises and seats a part, µm: as high as anybody else, whatever its build (#9242).
    pub fn reach_of(&self, _body: Id) -> i64 {
        STANDARD_REACH
    }

    /// `body`'s own standing reach, µm: its admitted build's, else the standard body's. A seat's height is judged by it.
    pub fn own_reach(&self, body: Id) -> i64 {
        standing_reach(self.builds.get(&body).copied().unwrap_or(STANDARD_BUILD))
    }

    /// The reach `bodies` share, µm: the least of theirs ([`Slots::reach_of`]), as a carry, take or raise holds a part
    /// only where every one of its carriers reaches. No bodies share the standard body's.
    pub fn shared_reach(&self, bodies: &[Id]) -> i64 {
        bodies
            .iter()
            .map(|&b| self.reach_of(b))
            .min()
            .unwrap_or(STANDARD_REACH)
    }

    /// Forgets a retired `body`'s admitted build.
    pub fn forget_build(&mut self, body: Id) {
        self.builds.remove(&body);
    }

    /// Thing `thing` moves on `course` (#3603, N12's boarding rule), its home at `home`: its seats are boarded only
    /// while it stands at its home with [`crate::links::boarding::CROSSING`] of the stop left, and left only while it
    /// stands there; else `boarding-frame-away`, and nobody moves. Called again when its course changes (a steer). A
    /// course that does not load is refused by its own name.
    pub fn moving(&mut self, thing: Id, course: &crate::courses::Course, home: Vec3) -> R<()> {
        self.moving.insert(thing, (course.load()?, home));
        self.driven.remove(&thing);
        self.unfollowed.remove(&thing);
        Ok(())
    }

    /// #10182: thing `thing` goes from stop to stop on `course`, last put down at `home`. `stops`: the station of each
    /// stop, the thing it stands at there and that thing's place; `waits`: how long it waits there for one on the way to
    /// it. It is got on and off where it was last put down ([`Slots::puts`]) while it stands there: at any of its stops,
    /// and off only where it stands between two of them. Called again when its course changes.
    pub fn calls(
        &mut self,
        thing: Id,
        course: &crate::courses::Course,
        home: Vec3,
        stops: Vec<(usize, Id, Vec3)>,
        waits: Micros,
    ) -> R<()> {
        self.moving(thing, course, home)?;
        let was = self.calling.get(&thing);
        let (to, shuts) = (was.and_then(|c| c.to), was.and_then(|c| c.shuts));
        let stays = was.is_some_and(|c| c.stays);
        let now = Calling {
            stops,
            waits,
            to,
            shuts,
            stays,
        };
        self.calling.insert(thing, now);
        Ok(())
    }

    /// #10182: from `at` on nobody new gets on `thing` where it stands, however long it waits there for those who are
    /// getting on or off; `None`: as long as its stop lasts.
    pub fn shuts(&mut self, thing: Id, at: Option<Micros>) {
        if let Some(c) = self.calling.get_mut(&thing) {
            c.shuts = at;
        }
    }

    /// #10926: nobody drives `thing`, which goes from stop to stop: it goes to its next stop and no farther, and is got on
    /// and off there for as long as it stands there, or, `stays` false, it goes on from stop to stop.
    pub fn stays(&mut self, thing: Id, stays: bool) {
        if let Some(c) = self.calling.get_mut(&thing) {
            c.stays = stays;
        }
    }

    /// #10182: `thing`, on its way from stop to stop, is put down at `at`. Nobody gets on or off it before its places
    /// have followed it there ([`Slots::follow`]).
    pub fn puts(&mut self, thing: Id, at: Vec3) {
        if let Some(c) = self.calling.get_mut(&thing) {
            c.to = Some(at);
        }
    }

    /// Whether `thing` was moved, or put down, and its places have not followed it yet ([`Slots::follow`]).
    pub fn follows(&self, thing: Id) -> bool {
        self.stale.contains(&thing)
            || self.unfollowed.contains(&thing)
            || self.calling.get(&thing).is_some_and(|c| c.to.is_some())
    }

    /// #4932: thing `thing` is driven on `course`, over ground where it may stop anywhere: nobody gets on or off it, at
    /// its course's end neither, until it is put down there ([`Slots::puts_down`]). Called again when its course changes.
    pub fn drives(&mut self, thing: Id, course: &crate::courses::Course) -> R<()> {
        let end = course.stations.last().map_or(Vec3::ZERO, |s| s.at);
        self.moving(thing, course, end)?;
        self.driven.insert(thing);
        Ok(())
    }

    /// #4932: thing `thing` moves on no course any more: it stands where it was put last, and its places are there.
    pub fn stands(&mut self, thing: Id) {
        self.moving.remove(&thing);
        self.calling.remove(&thing);
        self.driven.remove(&thing);
        self.unfollowed.remove(&thing);
    }

    /// #4932: thing `thing` moves on no course any more and is put down where its course had it. Nobody gets on or off it
    /// before that is written and its places have followed it there ([`Slots::follow`]): until then they are given by
    /// where it stood before its course.
    pub fn puts_down(&mut self, thing: Id) {
        self.stands(thing);
        self.unfollowed.insert(thing);
    }

    /// Whether `thing` was [put down](Slots::puts_down) and its places are still where it stood before.
    pub fn is_put_down(&self, thing: Id) -> bool {
        self.unfollowed.contains(&thing)
    }

    /// Whether any thing was [put down](Slots::puts_down) whose places have not followed it.
    pub fn any_put_down(&self) -> bool {
        !self.unfollowed.is_empty()
    }

    /// Those [put down](Slots::puts_down), as is `written` by now, that have no places to follow them, or are gone, are
    /// waited for no longer. One somebody is still on their way into or out of is read again.
    pub fn followed(&mut self, written: impl Fn(Id) -> bool) {
        let stale = &self.stale;
        self.unfollowed
            .retain(|t| stale.contains(t) || !written(*t));
    }

    /// #4932: where thing `thing` is at `now` while it is driven, in the open ground's frame.
    pub fn driven_at(&self, thing: Id, now: Micros) -> Option<Vec3> {
        let (table, _) = self
            .moving
            .get(&thing)
            .filter(|_| self.driven.contains(&thing))?;
        Some(table.pose(table.phase(now).ok()?.0).0)
    }

    /// The things that take their riders along over the ground, for [`Slots::near_on_the_way`]: each sort is named here
    /// and nowhere else. One that goes from stop to stop (#10182) not while it is put down and its places have not
    /// followed it yet: they are given by where it stood before.
    fn on_the_way(&self) -> impl Iterator<Item = Id> + '_ {
        let calling = self.calling.keys().copied();
        let calling = calling.filter(|&thing| !self.follows(thing));
        self.driven.iter().copied().chain(calling)
    }

    /// #4932: whoever sits in a thing on its way is among the near ([`Controller::mark_held`]) where that thing is at
    /// `now`, not where it was put last: met there, and in nobody's way where it set off. `home` is where the
    /// world has each thing put, which its places are given by.
    pub fn near_on_the_way(
        &self,
        c: &mut Controller,
        home: &dyn Fn(Id) -> Option<Vec3>,
        now: Micros,
    ) {
        for thing in self.on_the_way() {
            if self.held_on(thing).next().is_none() {
                continue;
            }
            let Some(((table, _), home)) = self.moving.get(&thing).zip(home(thing)) else {
                continue;
            };
            let Ok((phase, _)) = table.phase(now) else {
                continue;
            };
            let (is, heading) = table.pose(phase);
            for (key, h) in self.held_on(thing) {
                let Some(at) = self.places.get(&seat_of(*key)) else {
                    continue;
                };
                // The place in its thing's own axes, turned as the thing is now.
                let (from, k) = (
                    Vec3::new(at.point.x - home.x, 0, at.point.z - home.z),
                    key.2,
                );
                let faces = heading.map_or(Ok(at.facing), Quat::from_yaw_mdeg);
                let own = at.facing.unrotate(from);
                let own = own.map(|o| Vec3::new(o.x + at.spot(k).x, 0, o.z + at.spot(k).z));
                let on = own.and_then(|o| {
                    let faces = faces?;
                    Ok((faces.rotate(o)?, front_of(at, k, faces)))
                });
                if let Ok((o, front)) = on {
                    c.mark_held(h.body, at.floor, [is.x + o.x, is.z + o.z], front);
                }
            }
        }
    }

    /// The body that has the place `slot` of `thing`, and whether it is settled there: not on its way into it or out of
    /// it.
    pub fn in_place(&self, thing: Id, slot: u64) -> Option<(Id, bool)> {
        let mut at = self.held.range((thing, slot, 0)..=(thing, slot, u32::MAX));
        at.next()
            .map(|(_, h)| (h.body, matches!(h.state, State::Seated(_))))
    }

    /// The first body on its way into a place of `thing` or out of it.
    pub fn unsettled(&self, thing: Id) -> Option<Id> {
        let (_, h) = self
            .held_on(thing)
            .find(|(_, h)| !matches!(h.state, State::Seated(_)))?;
        Some(h.body)
    }

    /// Thing `thing`, whose kind has a course of its own (a ride that flies a loop from its stop, a boat at its mooring),
    /// is to be given `course`, or to go on none: put down by an edit, or found at a start with none in the tree. The
    /// world's next tick takes it ([`Slots::courses_given`]), starts it from that tick at its home, writes it into the
    /// tree and moves the thing on it ([`Slots::moving`]). Until then it stands. The last one given to a thing counts.
    pub fn give_course(&mut self, thing: Id, course: Option<crate::courses::Course>) {
        self.given.retain(|(t, _)| *t != thing);
        self.given.push((thing, course));
    }

    /// The courses given since this was last asked ([`Slots::give_course`]), each with its thing.
    pub fn courses_given(&mut self) -> Vec<(Id, Option<crate::courses::Course>)> {
        std::mem::take(&mut self.given)
    }

    /// The slot `slot` of `thing` moves with its cabin on `course` (N14, the thing's frame), standing where riders get on
    /// and off as `stops` says (each a station of the course and the place there, in the floor's frame); it is boarded at
    /// the stations `own` names (where a form walks its rider). Called again when its thing is registered again. A
    /// course that does not load is refused by its own name.
    pub fn run(
        &mut self,
        thing: Id,
        slot: u64,
        course: &crate::courses::Course,
        stops: Vec<(usize, PlaceAt)>,
    ) -> R<()> {
        let table = course.load()?;
        self.runs.insert(
            (thing, slot),
            Run {
                course: course.clone(),
                table,
                stops: stops.into_iter().collect(),
            },
        );
        self.runs_changed.insert(thing);
        Ok(())
    }

    /// Every slot that moves with its cabin (N14), by thing and slot, with its course in the thing's frame.
    pub fn slot_courses(&self) -> impl Iterator<Item = (Id, u64, &crate::courses::Course)> {
        self.runs.iter().map(|(k, r)| (k.0, k.1, &r.course))
    }

    /// `thing` holds courses of its slots an earlier start wrote (#10108): it is among the changed, so that where its
    /// slots run no more (an entry a release changed) those are cleared, and where they do nothing is written.
    pub fn runs_written(&mut self, thing: Id) {
        self.runs_changed.insert(thing);
    }

    /// The things whose runs were registered or retired (a start, a god edit) since this was last asked, and those with
    /// courses written before ([`Slots::runs_written`]): the world writes their courses again (N14).
    pub fn runs_changed(&mut self) -> std::collections::BTreeSet<Id> {
        std::mem::take(&mut self.runs_changed)
    }

    /// What the end of a trip of ride `thing` sets back (N14, `crate::courses::rides::trip_ends`): each field by number
    /// and its default. Called with its seats' runs.
    pub fn trip_ends(&mut self, thing: Id, ends: Vec<(u64, replica::encode::Value)>) {
        self.trips.insert(thing, (ends, false));
    }

    /// The rides whose seats came to a stop since this was last asked at an earlier `now` (N14): a trip ends there.
    /// Each with what its end sets back. A ride first asked about is taken as it stands, so a start ends no trip. A
    /// ride with no seats that move but that moves itself on a course (a balloon's loop aloft) ends its trip when it
    /// next stands at its home.
    pub fn trip_ended(&mut self, now: Micros) -> Vec<(Id, Vec<(u64, replica::encode::Value)>)> {
        let mut out = Vec::new();
        let things: Vec<Id> = self.trips.keys().copied().collect();
        for thing in things {
            let mut places = self.runs.range((thing, 0)..=(thing, u64::MAX)).peekable();
            let away = if places.peek().is_none() && self.moving.contains_key(&thing) {
                self.at_home(thing, now, 0).is_err()
            } else {
                places.any(|(_, r)| !matches!(r.table.stopped(now), Ok(Some(_))))
            };
            if let Some((ends, was)) = self.trips.get_mut(&thing) {
                if *was && !away && !ends.is_empty() {
                    out.push((thing, ends.clone()));
                }
                *was = away;
            }
        }
        out
    }

    /// When the trip of ride `thing` under way next ends (#8184), world µs, as [`Slots::trip_ended`] will find it: when
    /// its seats next all stand at a stop after being away. A seat that comes to its stop first may leave it again
    /// before another arrives, so the time moves on to the last arrival until every seat stands then. `None` for a thing
    /// with no trip to end, no seats that move (a ride that moves itself, a balloon's loop, is not read here), or seats
    /// not seen to stand together.
    pub fn trip_ends_at(&self, thing: Id, now: Micros) -> Option<Micros> {
        /// Up to how many arrivals it looks past.
        const ARRIVALS_MOST: usize = 64;
        let (_, was) = self.trips.get(&thing)?;
        let runs: Vec<&Run> = self
            .runs
            .range((thing, 0)..=(thing, u64::MAX))
            .map(|(_, r)| r)
            .collect();
        let stopped = |r: &Run, t: Micros| matches!(r.table.stopped(t), Ok(Some(_)));
        let mut at = now;
        if runs.iter().all(|r| stopped(r, now)) {
            if *was && !runs.is_empty() {
                return Some(now);
            }
            // Standing, with no trip under way: the next one sets off as the first seat leaves.
            at = runs
                .iter()
                .filter_map(|r| Some(r.table.next(now, None, 1).first()?.leaves))
                .min()?;
        }
        for _ in 0..ARRIVALS_MOST {
            let mut last = at;
            for r in runs.iter().filter(|r| !stopped(r, at)) {
                last = last.max(r.table.next(at, None, 1).first()?.arrives);
            }
            if last == at {
                return Some(at);
            }
            at = last;
        }
        None
    }

    /// Why the rise of `body`, in a place, would not free its legs now, and what does (#10315): it is on its way down or
    /// up, or what it sits in is away from its stop, or not at rest. None where a rise does.
    pub fn rise_waits(&self, body: Id, now: Micros) -> Option<String> {
        let key = *self.by_body.get(&body)?;
        match self.held.get(&key)?.state {
            State::Lowering { .. } => {
                let words = "you are still on your way down into it; next: wait until you are in it, rise, then ask again";
                return Some(words.to_owned());
            }
            State::Rising(_) => {
                let words =
                    "you are getting up already; next: wait until you stand, then ask again";
                return Some(words.to_owned());
            }
            State::Seated(_) => (),
        }
        // As [`Slots::rise`] judges it: a cabin with time left at its stop to stand up in.
        let to_stand = crate::links::boarding::CROSSING;
        let r = (self.leavable(key.0, now).err())
            .or_else(|| self.at_rest(key.0).err())
            .or_else(|| self.stop_now(seat_of(key), None, now, to_stand).err())?;
        Some(match r.detail.contains("next: ") {
            true => r.detail,
            false => format!("{}; next: rise there, then ask again", r.detail),
        })
    }

    /// Whether the seat of `thing` in `slot` moves with its cabin (N14).
    pub fn runs(&self, thing: Id, slot: u64) -> bool {
        self.runs.contains_key(&(thing, slot))
    }

    /// Where the riders of the seat of `thing` in `slot`, one that moves with its cabin, get off at `now` (#8926): the
    /// floor and the stand point on it (floor frame, µm; its height is the floor's) of the stop the seat stands at, as
    /// registered (moved clear of a wall, as the case may be): where a rider who gets off is stood. The inner `None`
    /// while it is between stops or stands where nobody gets off; `None` for a seat that does not run.
    pub fn off_at(&self, thing: Id, slot: u64, now: Micros) -> Option<Option<(Id, Vec3)>> {
        let r = self.runs.get(&(thing, slot))?;
        let stop = match r.table.stopped(now) {
            Ok(Some(s)) => r.stops.get(&s.station),
            _ => None,
        };
        Some(stop.and_then(|p| Some((p.floor, p.stand().ok()?))))
    }

    /// The place `key` as it stands now: `None` when it does not move (its place is its registered one); the place at
    /// the stop it stands at with `left` of the stop to spare, and whether that stop is where one who stands at `from`
    /// gets on ([`Run::stops_by`]); else `boarding-frame-away`, saying when it is next back there.
    fn stop_now(
        &self,
        key: Key,
        from: Option<Vec3>,
        now: Micros,
        left: Micros,
    ) -> R<Option<(&PlaceAt, bool)>> {
        let Some(r) = self.runs.get(&key) else {
            return Ok(None);
        };
        let now = self.judged(now);
        match r.table.stopped(now) {
            Ok(Some(s)) if s.left >= left => match r.stops.get(&s.station) {
                Some(p) => Ok(Some((p, r.stops_by(from).any(|i| i == s.station)))),
                None => refuse(
                    "boarding-frame-away",
                    format!(
                        "{} slot {}: it stands aloft{}",
                        show(key.0),
                        key.1,
                        back(r, from, now)
                    ),
                ),
            },
            _ => refuse(
                "boarding-frame-away",
                format!(
                    "{} slot {}: it is between stops{}",
                    show(key.0),
                    key.1,
                    back(r, from, now)
                ),
            ),
        }
    }

    /// Whether one who stands at `from` (its floor's frame, µm; `None`: anybody, at any of its stops) can board the slot
    /// `slot` of `thing` at `now`: it does not move, or it stands at the stop nearest to them with a crossing's time of it
    /// left (N14, #12107). The free-slot choice skips one that cannot be.
    pub fn at_stop(&self, thing: Id, slot: u64, from: Option<Vec3>, now: Micros) -> bool {
        matches!(
            self.stop_now((thing, slot), from, now, crate::links::boarding::CROSSING),
            Ok(None | Some((_, true)))
        )
    }

    /// `boarding-frame-away` unless the moving `thing` stands at its home at `now` with `left` of its stop to spare.
    fn at_home(&self, thing: Id, now: Micros, left: Micros) -> R<()> {
        match self.off_its_stop(thing, now, left) {
            None => Ok(()),
            Some((words, _)) => refuse("boarding-frame-away", words),
        }
    }

    /// That the moving `thing` does not stand at its home at `now` with `left` of its stop to spare, in words, and in
    /// how many whole seconds it does, when its course brings it back; `None` while it does, or does not move.
    fn off_its_stop(&self, thing: Id, now: Micros, left: Micros) -> Option<Away> {
        if self.unfollowed.contains(&thing) {
            let words = format!(
                "{} is just coming to a stand: nobody gets on or off it before it is put down there; next: ask again",
                show(thing)
            );
            return Some((words, None));
        }
        let (t, home) = self.moving.get(&thing)?;
        if self.driven.contains(&thing) {
            let words = format!(
                "{} is on its way: nobody gets on or off it until it stands; next: a rider stops it anywhere with \
                 carrier:stop, and then rises",
                show(thing)
            );
            return Some((words, None));
        }
        let now = self.judged(now);
        if let Some(line) = self.calling.get(&thing) {
            return off_its_call(thing, line, (t, *home), now, left);
        }
        let here = t.at(now).map(|(p, _)| p);
        match (t.stopped(now), here) {
            (Ok(Some(s)), Ok(p)) if s.left >= left && p == *home => None,
            _ => {
                let back = home_back(t, *home, now, left).map(|b| (b, secs_until(b, now)));
                let when = back.map_or(String::new(), |(_, s)| {
                    format!("; back at its stop in {s} s")
                });
                let words = format!("{} is not at its stop{when}", show(thing));
                Some((words, back.map(|(_, s)| s)))
            }
        }
    }

    /// `boarding-frame-away` unless `thing`, when it moves on a course, stands at its home at `now` with
    /// [`crate::links::boarding::CROSSING`] of its stop left: asked before a form walks a body to it (#3603), so a body
    /// is never walked toward a boat that has left. The refusal's next step is the wait until it is back (#9480).
    pub fn boardable(&self, thing: Id, now: Micros) -> Result<(), Told> {
        match self.off_its_stop(thing, now, crate::links::boarding::CROSSING) {
            None => Ok(()),
            Some((words, wait)) => Err(wait_told("boarding-frame-away", words, wait)),
        }
    }

    /// [`Slots::boardable`] of one who asks from `from`, in the frame the thing's course is in (#10182): a thing that goes
    /// from stop to stop is walked to only where it stands long enough for that walk, at `speed` µm a second; else the
    /// refusal names the stop nearest to the asker, and when it stands there.
    pub fn boardable_from(
        &self,
        thing: Id,
        now: Micros,
        from: Vec3,
        speed: i64,
    ) -> Result<(), Told> {
        let (Some((t, home)), Some(line)) = (self.moving.get(&thing), self.calling.get(&thing))
        else {
            return self.boardable(thing, now);
        };
        let at = self.judged(now);
        let away = |p: &Vec3| {
            let d = [p.x - from.x, p.z - from.z].map(i128::from);
            (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
        };
        let left = t.stopped(at).ok().flatten().map_or(0, |s| s.left);
        let walk = (i128::from(away(home)) * 1_000_000 / i128::from(speed.max(1))) as i64;
        let here = self.off_its_stop(thing, now, crate::links::boarding::CROSSING);
        if here.is_none() && (line.stays || walk <= left.saturating_add(line.waits)) {
            return Ok(());
        }
        // One that nobody drives comes to its next stop alone, and stands there for whoever walks to it.
        let next = t.next(at, None, 1).first().map(|s| s.station);
        let stops = (line.stops.iter()).filter(|(k, ..)| !line.stays || next == Some(*k));
        let Some((_, stop, place)) = stops.min_by_key(|(.., p)| away(p)) else {
            return self.boardable(thing, now);
        };
        // The next time it stands there that leaves room for the walk, and to cross.
        let far = away(place);
        let walk = (i128::from(far) * 1_000_000 / i128::from(speed.max(1))) as i64;
        let same = |k: &usize| line.stops.iter().any(|(j, s, _)| j == k && s == stop);
        let comes = (t.next(at, None, 2 * line.stops.len()).into_iter())
            .filter(|s| same(&s.station) && s.arrives > at)
            .find(|s| line.stays || s.leaves.saturating_add(line.waits) >= at.saturating_add(walk));
        let Some(comes) = comes else {
            return self.boardable(thing, now);
        };
        let s = secs_until(comes.arrives, at);
        let how = match (&here, t.stopped(at).ok().flatten()) {
            (None, _) => "leaves its stop before you are there",
            (_, Some(_)) => "is leaving its stop",
            _ => "is on its way",
        };
        let held = if held(t) { HELD } else { "" };
        let by = far <= BY_A_STOP;
        let near = if by {
            format!("you are at {}", show(*stop))
        } else {
            let m = far / 1_000_000;
            let which = if line.stays {
                "its next stop"
            } else {
                "the stop nearest to you"
            };
            format!("{which} is {}, {m} m off", show(*stop))
        };
        let words = format!(
            "{} {how}; {near}, and it stands there in {s} s{held}",
            show(thing)
        );
        // Whoever is at the stop waits there; whoever is not goes there first.
        if by {
            return Err(wait_told("boarding-frame-away", words, Some(s.max(1))));
        }
        let detail = format!("{words}; next: walk there and ask again as it stands");
        Err(Told::from(Refusal {
            name: "boarding-frame-away",
            detail,
        }))
    }

    /// The place of slot `slot` of `thing` where one who stands at `from` (its floor's frame, µm) gets into it: for one
    /// that moves with its cabin the place at the stop nearest to them ([`Run::stops_by`], #12107), its registered place
    /// for every other and for a `from` nobody knows. A walk to it ends there.
    pub fn place_by(&self, thing: Id, slot: u64, from: Option<Vec3>) -> Option<&PlaceAt> {
        let run = from.and(self.runs.get(&(thing, slot)));
        run.and_then(|r| r.stops.get(&r.stops_by(from).next()?))
            .or_else(|| self.place_in(thing, slot))
    }

    /// Where `body` stands, for [`Slots::place_by`] of `thing`: `None` off the floor its places are on, where a caller
    /// that knows the world's frames says it.
    pub fn asks_by(&self, c: &Controller, body: Id, thing: Id) -> Option<Vec3> {
        let (b, floor) = (c.body(body)?, self.place(thing)?.floor);
        (crate::walk::node_of(b) == floor).then_some(b.pose.position)
    }

    /// Whether `thing` goes from stop to stop ([`Slots::calls`]): one asks for it from a stop ([`Slots::boardable_from`]).
    pub fn has_stops(&self, thing: Id) -> bool {
        self.calling.contains_key(&thing)
    }

    /// #9075: when thing `thing`, moving on a course of its own, next rests at a stop from world time `now`, with a
    /// crossing's time of that stop left ([`Slots::rests_on_course`]): world µs, and the whole seconds until then from
    /// the time it is judged at ([`Slots::judged`]); `None` for one on no course here, or whose course never stops
    /// that long.
    pub fn next_rest(&self, thing: Id, now: Micros) -> Option<(Micros, Micros)> {
        let (t, _) = self.moving.get(&thing)?;
        let now = self.judged(now);
        t.next(now, None, 16)
            .into_iter()
            .map(|stop| (stop.arrives.max(now), stop.leaves))
            .find(|(from, leaves)| leaves.saturating_sub(*from) >= crate::links::boarding::CROSSING)
            .map(|(from, _)| (from, secs_until(from, now)))
    }

    /// #9075: whether thing `thing`, moving on a course of its own, is at rest at `now`: stopped at one of its stops
    /// with [`crate::links::boarding::CROSSING`] of the stop left, as [`Slots::boardable`] asks of its home. `None` for
    /// one on no course here.
    pub fn rests_on_course(&self, thing: Id, now: Micros) -> Option<bool> {
        let (t, _) = self.moving.get(&thing)?;
        Some(matches!(
            t.stopped(self.judged(now)),
            Ok(Some(s)) if s.left >= crate::links::boarding::CROSSING
        ))
    }

    /// `boarding-frame-away` unless `thing`, when it moves on a course, stands at its home at `now`: where its riders
    /// rise from it. The refusal says when it is back there.
    pub fn leavable(&self, thing: Id, now: Micros) -> R<()> {
        self.at_home(thing, now, 0)
    }

    /// `boarding-frame-away` unless a seat of `thing` that moves with its cabin (N14) stands at `now` at the stop nearest
    /// to `from` ([`Slots::at_stop`]) with a crossing's time of it left (a thing with none is not asked): asked before a
    /// form that sits walks a body to it, so nobody is walked to a cabin that is away. The refusal says when the next with
    /// a free place is back at that stop, world µs, so a client can time itself, and its next step is the wait until then
    /// (#9480).
    pub fn boardable_seat(&self, thing: Id, from: Option<Vec3>, now: Micros) -> Result<(), Told> {
        self.boardable_seat_unless(thing, from, now, None, &|_| false)
    }

    /// When the cabin of `thing` that slot `slot` moves with next stands at the stop nearest to `from`
    /// ([`Slots::at_stop`]), `now` or later, with a crossing's time of it left, if it does within [`PLATFORM_WAIT`]: who is
    /// there by then waits for it (#11813). Only on a ride whose cabins come to the platform one after another (a big
    /// wheel): one that stands with all its seats at once and then goes with all of them is asked for again when it stands.
    pub fn cabin_comes(
        &self,
        thing: Id,
        slot: u64,
        from: Option<Vec3>,
        now: Micros,
    ) -> Option<Micros> {
        let now = self.judged(now);
        let of = |r: &Run| next_here(r, from, now, crate::links::boarding::CROSSING);
        let comes = of(self.runs.get(&(thing, slot))?)?;
        let one_by_one =
            (self.runs.range((thing, 0)..=(thing, u64::MAX))).any(|(_, r)| of(r) != Some(comes));
        (one_by_one && comes.saturating_sub(now) <= PLATFORM_WAIT).then_some(comes)
    }

    /// When `body`, walking at `pace` µm a second from where it is now, is by the stand point of the seat `at`: the
    /// straight way there and a quarter more, for the way round what is between.
    fn by_its_stand(
        &self,
        c: &Controller,
        body: Id,
        at: Key,
        pace: i64,
        now: Micros,
    ) -> Option<Micros> {
        let from = c.body(body)?.pose.position;
        let stand = self.place_by(at.0, at.1, self.asks_by(c, body, at.0))?;
        let stand = stand.stand().ok()?;
        let d = [stand.x - from.x, stand.z - from.z].map(i128::from);
        let far = (d[0] * d[0] + d[1] * d[1]).isqrt();
        let takes = far * 1_250_000 / i128::from(pace.max(1));
        Some(now.saturating_add(i64::try_from(takes).ok()?))
    }

    /// Whether the cabin of `slot` of `thing` comes to the platform soon enough for `body`, asked now to sit in it, once
    /// it has walked there at `pace` µm a second ([`Slots::cabin_comes`]).
    pub fn cabin_in_time(
        &self,
        c: &Controller,
        body: Id,
        (thing, slot): (Id, u64),
        pace: i64,
        now: Micros,
    ) -> bool {
        (self.by_its_stand(c, body, (thing, slot), pace, now)).is_some_and(|there| {
            self.cabin_comes(thing, slot, self.asks_by(c, body, thing), there)
                .is_some()
        })
    }

    /// Of the places of `thing` that come to the platform one after another, the free one `body` waits for least once it
    /// has walked there at `pace` µm a second, and of two such the one that stays longer (#11813): the one at the platform
    /// now has left by the time a walk ends. None for a thing with no such places. `taken` as [`Slots::free_unless`] has
    /// it.
    pub fn free_soonest(
        &self,
        c: &Controller,
        body: Id,
        thing: Id,
        pace: i64,
        now: Micros,
        taken: &dyn Fn(u64) -> bool,
    ) -> Option<u64> {
        let from = self.asks_by(c, body, thing);
        (self.runs.range((thing, 0)..=(thing, u64::MAX)))
            .filter(|(key, _)| self.free_spot(**key).is_some() && !taken(key.1))
            .filter(|(key, _)| !self.by_name.contains_key(*key))
            .filter_map(|(key, r)| {
                let there = self.by_its_stand(c, body, *key, pace, now)?;
                let comes = self.cabin_comes(thing, key.1, from, there)?;
                Some((
                    comes,
                    std::cmp::Reverse(boards_until(r, from, comes)),
                    key.1,
                ))
            })
            .min()
            .map(|(.., slot)| slot)
    }

    /// [`Slots::boardable_seat`] asked by `body`, whose own place is free to it, with no place free in each slot `taken`
    /// says is taken ([`Slots::free_unless`]).
    pub fn boardable_seat_unless(
        &self,
        thing: Id,
        from: Option<Vec3>,
        now: Micros,
        body: Option<Id>,
        taken: &dyn Fn(u64) -> bool,
    ) -> Result<(), Told> {
        match self.cabins_away(thing, from, now, body, taken) {
            None => Ok(()),
            Some((words, wait)) => Err(wait_told("boarding-frame-away", words, wait)),
        }
    }

    /// That no cabin of `thing` can be boarded at `now` where one at `from` gets on, in words, and in how many whole
    /// seconds the next with a free place can, when one comes back; `None` while a cabin stands there, full or not, or when
    /// none of its seats moves with a cabin. A cabin whose places are all held, or `taken`, is passed over: a wait for it would end in no
    /// place (#9480). Not so the one `body` itself has a place in: its own place is free to it. With no place free in
    /// any that comes back, the words say that, and no wait.
    fn cabins_away(
        &self,
        thing: Id,
        from: Option<Vec3>,
        now: Micros,
        body: Option<Id>,
        taken: &dyn Fn(u64) -> bool,
    ) -> Option<Away> {
        let now = self.judged(now);
        let its_own = |slot| body.is_some_and(|b| self.holders_in(thing, slot).contains(&b));
        let no_place = |slot| (self.full(thing, slot) && !its_own(slot)) || taken(slot);
        let mut back: Option<Micros> = None;
        let (mut any, mut full) = (false, false);
        for ((_, slot), r) in self.runs.range((thing, 0)..=(thing, u64::MAX)) {
            any = true;
            match next_here(r, from, now, crate::links::boarding::CROSSING) {
                Some(at) if at <= now => return None,
                Some(_) if no_place(*slot) => full = true,
                Some(at) => back = Some(back.map_or(at, |b| b.min(at))),
                None => {}
            }
        }
        any.then(|| match back.map(|t| secs_until(t, now)) {
            // #8184: and in how many seconds, as `at_home` says it: the words a Soul waits by.
            Some(s) => (
                format!(
                    "{}: its cabins are away; the next with a free place is back at its stop in {s} s",
                    show(thing)
                ),
                Some(s),
            ),
            None if full => (
                format!(
                    "{}: its cabins are away, and no place in them is free; next: wait until one is free, or ask for another place",
                    show(thing)
                ),
                None,
            ),
            None => (
                format!("{}: no cabin of it stops where it is boarded", show(thing)),
                None,
            ),
        })
    }

    /// Seat ownership changes, drained by the world to wake standing queues.
    pub fn changes(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.changed)
    }

    /// Gives `thing`'s own boxes on its seats' floor (E11d): a body climbing out of one of its seats may pass over
    /// them. A thing with none given is passed over only where there is water.
    pub fn footprint(&mut self, thing: Id, own: Footprint) {
        self.footprints.insert(thing, own);
    }

    /// What a restart does with a body the log had standing at `at` on `floor` (`frame`'s node), E11d. Standing on the
    /// floor, it stands ([`Resumed::Stood`]); over it but more than [`RESUME_ABOVE`] above it (a step down from a raised
    /// standing slot under way, #5669), it is carried on down to the floor under it ([`Resumed::Climbs`], #5695); more
    /// than [`RESUME_ABOVE`] below it (its ground corrected since), it is placed on it, named ([`Resumed::Lifted`]). Off
    /// it over no seat it could be climbing out of (inside a thing's boxes, #7129), it is left where it is
    /// ([`Resumed::Overlaps`]). Off it near a seat (a kill during a step off or a climb out), it goes on along the line
    /// it was on, to where that line ends (#10249, [`Slots::way_begun`]); with none it is on, or none that is free, it
    /// climbs on by the climb's own rule from where it is: the nearest landing within [`CLIMB_BOUND`] whose line
    /// passes off the floor only over water or the boxes of a thing on that floor that hold `at` (both
    /// [`Resumed::Climbs`]); else the floor's nearest legal point, when its line is such a way out
    /// ([`Resumed::Nearest`]); else it is left where it is ([`Resumed::Held`]): never carried through a cut. Only the
    /// line it was on is asked of the bodies standing (`taken`: whether one stands too near a point for this body): a
    /// restart adds them one by one, and the carry waits at its end while one stands there.
    #[allow(clippy::too_many_arguments)]
    pub fn resume(
        &self,
        floors: &dyn Floors,
        floor: &Surface,
        id: Id,
        frame: Frame,
        at: Vec3,
        facing: Quat,
        build: Build,
        taken: &dyn Fn(Vec3) -> bool,
    ) -> Resumed {
        // A body the log had in ground sealed off from the main ground (a pocket no walk from outside reaches) is not
        // left there: it is placed out of it like a body off its floor.
        let sealed = |p: Vec3| floors.sealed(frame.node, p, build);
        let placed = floor.place_built(id, frame, at, facing, build);
        if let Ok(b) = &placed
            && !sealed(at)
        {
            // Over its floor but above it (killed while the world carried it down from a raised standing slot,
            // #5669): carried on down to the floor under it, never set down there at once (#5695).
            if at.y - b.pose.position.y > RESUME_ABOVE {
                return Resumed::Climbs(b.pose.position);
            }
            // Below its floor (its ground corrected since the log was written, #5993): set on it at once, as a body is
            // never left inside the ground, but named, never silently.
            if b.pose.position.y - at.y > RESUME_ABOVE {
                return Resumed::Lifted(b.pose.position);
            }
            return Resumed::Stood;
        }
        let over = self.over(frame.node, at, build);
        // #7129: off its floor over no seat it could be climbing out of (inside a thing's boxes: a load set down where
        // it stood, say), it is left where it is, named; a restart never moves a body to resolve an overlap.
        if placed.is_err() && over.is_empty() {
            return Resumed::Overlaps;
        }
        let own: Vec<[[i64; 2]; 4]> = over
            .iter()
            .flat_map(|t| self.footprints[t].iter().copied())
            .collect();
        let ground = OnFloor {
            floor,
            floors,
            body: id,
            node: frame.node,
            facing,
            build,
        };
        let cl = Climb {
            ground: &ground,
            own: &own,
            taken: &|_| false,
            from: Vec3::new(at.x, 0, at.z),
            base: at.y - build.hover_mm * 1000,
            build,
        };
        let begun = self.way_begun(&cl, &over, taken);
        if let Some(l) = begun.or_else(|| cl.nearest()) {
            return Resumed::Climbs(l);
        }
        if let Some((_, to)) = floor.nearest_where(at, &|p| !sealed(p))
            && let Ok(b) = floor.place_built(id, frame, to, facing, build)
            && cl.way_out(b.pose.position)
        {
            return Resumed::Nearest(b.pose.position);
        }
        Resumed::Held
    }

    /// Where the step off or the climb out was going that a restart finds a body in the middle of (#10249), where `cl`
    /// starts: of the lines a rise takes out of the places of `things` ([`find_rise`]), from the body's own place in each
    /// to where it lands, the nearest that passes within [`ON_WAY_OUT`] of the body, when what is left of it is a way out
    /// ([`Climb::way_out`]) with no body too near any of it (`taken`), not into ground sealed off. So a body leaves a
    /// thing on the side it was leaving it by, never out through another. `None`: it is on no such line (its thing was
    /// moved, or a crowd had it land beside the way out), or none is free. A place with a line of holds is left out: a
    /// body on that is brought down it ([`Slots::resume_on_holds`]).
    fn way_begun(
        &self,
        cl: &Climb<'_>,
        things: &[Id],
        taken: &dyn Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let at = cl.from;
        let off = |a: Vec3, b: Vec3| {
            let (ux, uz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
            let (vx, vz) = (i128::from(at.x - a.x), i128::from(at.z - a.z));
            let uu = (ux * ux + uz * uz).max(1);
            let t = (vx * ux + vz * uz).clamp(0, uu);
            ((vx - ux * t / uu).pow(2) + (vz - uz * t / uu).pow(2)).isqrt()
        };
        let mut lines: Vec<(i128, Vec3)> = Vec::new();
        for &thing in things {
            let around = std::sync::Arc::new(self.around(thing));
            for pl in &around.places {
                if !self.holds_of(thing, pl.place.slot).is_empty() {
                    continue;
                }
                for k in 0..pl.most() {
                    let Ok(d) = pl.facing.rotate(pl.spot(k)) else {
                        continue;
                    };
                    let mut here = pl.clone();
                    here.point.x += d.x;
                    here.point.z += d.z;
                    if plan_between(here.point, at) > CLIMB_BOUND {
                        continue;
                    }
                    // One who sat or lay in a place of several rises from the seat's stand point, one who stood from
                    // their own place's; whoever gives the place up lands clear of it, whoever stays by it does not
                    // ([`Slots::rise_from`], [`rise_clear`]). The log does not say which of them the body was.
                    let several = if pl.most() > 1 { 2 } else { 1 };
                    for from in [pl, &here].into_iter().take(several) {
                        let rise = Rise {
                            from: from.clone(),
                            here: here.clone(),
                            stood: true,
                            holds: false,
                            build: cl.build,
                            around: std::sync::Arc::clone(&around),
                        };
                        let (tried, none) = (std::cell::Cell::new(0), |_: Vec3| false);
                        let clear: LeaveClear<'_> = (&tried, &none);
                        for clear in [Some(clear), None] {
                            if let Ok(Some(r)) = find_rise(cl.ground, &rise, taken, None, clear) {
                                lines.push((off(here.point, r.to()), r.to()));
                            }
                        }
                    }
                }
            }
        }
        let nobody_on = |to: Vec3| {
            let (n, dx, dz) = (
                plan_between(at, to) / CLIMB_SAMPLE + 1,
                to.x - at.x,
                to.z - at.z,
            );
            (0..=n).all(|i| !taken(Vec3::new(at.x + dx * i / n, 0, at.z + dz * i / n)))
        };
        lines.retain(|(far, _)| *far <= i128::from(ON_WAY_OUT));
        // To the centimetre, else in the order above: a rounded place on two lines that leave one place is on the first.
        lines.sort_by_key(|(far, _)| *far / 10_000);
        lines.into_iter().find_map(|(_, to)| {
            let l = cl.ground.stand(to)?;
            (cl.open(l) && cl.way_out(l) && nobody_on(l)).then_some(l)
        })
    }

    /// The things with seats on `floor` whose own boxes (grown by `build`'s clearance) hold `at`, by id: what a body
    /// standing off the floor there is over (E11d).
    pub fn over(&self, floor: Id, at: Vec3, build: Build) -> Vec<Id> {
        let grow = (build.size.radius_mm() + crate::ground::MARGIN + 10) * 1000;
        self.footprints
            .iter()
            .filter(|(thing, rings)| {
                self.place(**thing).is_some_and(|p| p.floor == floor)
                    && rings.iter().any(|r| near_ring(r, [at.x, at.z], grow))
            })
            .map(|(t, _)| *t)
            .collect()
    }

    /// The climbs out begun since the last call (E11d), in the order they began.
    pub fn climbs(&mut self) -> Vec<ClimbOut> {
        std::mem::take(&mut self.climbs)
    }

    /// Adds a seat (`place-duplicate` when its thing has one in that slot).
    pub fn add(&mut self, place: PlaceAt) -> R<()> {
        let key = (place.thing, place.place.slot);
        if self.places.contains_key(&key) {
            return refuse(
                "place-duplicate",
                format!("{} slot {}", show(place.thing), key.1),
            );
        }
        self.put_places([(key, place)]);
        Ok(())
    }

    /// Registers `places`, each under the ground it is taken from.
    fn put_places(&mut self, places: impl IntoIterator<Item = (Key, PlaceAt)>) {
        for (key, at) in places {
            for g in ground_of(&at) {
                self.by_ground.entry(g).or_default().insert(key);
            }
            // #11559: who waits for it is told that it has fallen over, and (below) that it stands again.
            if at.overturned() {
                self.changed.push(key.0);
            }
            self.places.insert(key, at);
        }
    }

    /// Takes every place of `thing` away, with what is said of its ground.
    fn drop_places(&mut self, thing: Id) {
        let keys: Vec<Key> = self
            .places_of(thing)
            .map(|p| (thing, p.place.slot))
            .collect();
        for key in keys {
            self.no_ground.remove(&key);
            self.judging.remove(&key);
            self.kept.remove(&key);
            let Some(at) = self.places.remove(&key) else {
                continue;
            };
            if at.overturned() {
                self.changed.push(thing);
            }
            for g in ground_of(&at) {
                if let Some(on) = self.by_ground.get_mut(&g) {
                    on.remove(&key);
                    if on.is_empty() {
                        self.by_ground.remove(&g);
                    }
                }
            }
        }
    }

    /// #8794: the places taken from ground `cut` again: those by the open ground `ground`'s squares, and those of the
    /// floors read again. One lookup for each square and floor, never a walk over every place, but for an open ground
    /// built whole.
    pub fn on_ground(&self, ground: Id, cut: &crate::walk::town::Recut) -> BTreeSet<Key> {
        let of = |floor: Id| {
            let all = (floor, (i32::MIN, i32::MIN))..=(floor, (i32::MAX, i32::MAX));
            self.by_ground.range(all).flat_map(|(_, on)| on)
        };
        let mut out: BTreeSet<Key> = cut.floors.iter().flat_map(|f| of(*f)).copied().collect();
        if cut.whole {
            out.extend(of(ground));
        } else {
            let squares = cut.squares.iter();
            out.extend(
                squares
                    .filter_map(|sq| self.by_ground.get(&(ground, *sq)))
                    .flatten(),
            );
        }
        out
    }

    /// #8794: whether somebody can stand where `thing`'s place in `slot` is taken from. Where nobody can, it is not
    /// offered, not counted free and not chosen, and asked for by name it is refused [`PLACE_NO_GROUND`]; a body in it
    /// keeps it, and leaves it as any place is left. A place whose thing moves, or that runs with its cabin, is judged
    /// nowhere: it is always offered as its course offers it. Whether that changed.
    pub fn set_ground(&mut self, thing: Id, slot: u64, some: bool) -> bool {
        let key = (thing, slot);
        let changed = if some || self.moves(thing) || !self.places.contains_key(&key) {
            self.no_ground.remove(&key)
        } else {
            self.no_ground.insert(key)
        };
        if changed {
            self.changed.push(thing);
        }
        changed
    }

    /// Whether nobody can stand where `thing`'s place in `slot` is taken from ([`Slots::set_ground`]).
    pub fn no_ground(&self, thing: Id, slot: u64) -> bool {
        self.no_ground.contains(&(thing, slot))
    }

    /// #11559: whether `thing`'s place in `slot` is on a thing that has fallen over ([`PlaceAt::overturned`]): it is not
    /// offered, not counted free and not chosen, and asked for by name it is refused [`PLACE_OVERTURNED`], until its
    /// thing is upright again; a body in it keeps it. Read from the place as it is filed, never stored. A place whose
    /// thing moves, or that runs with its cabin, is offered as its course offers it.
    pub fn overturned(&self, thing: Id, slot: u64) -> bool {
        let at = self.places.get(&(thing, slot));
        at.is_some_and(PlaceAt::overturned) && !self.moves(thing)
    }

    /// #9009: `thing`'s place in `slot` was asked for while it waits to be judged again (`judging` true), or has been
    /// judged (false). While it waits so it is not offered, and asked for by name it is refused [`PLACE_JUDGING`]:
    /// whether somebody can stand at it is not yet known. A place of a thing on a course is never so (its ground is
    /// not judged), nor one no longer held. Returns whether that changed; a change is a seat change
    /// ([`Slots::changes`]), so a queue for the thing is woken when it is judged.
    pub fn set_judging(&mut self, thing: Id, slot: u64, judging: bool) -> bool {
        let key = (thing, slot);
        let changed = if judging && !self.moves(thing) && self.places.contains_key(&key) {
            self.judging.insert(key)
        } else {
            self.judging.remove(&key)
        };
        if changed {
            self.changed.push(thing);
        }
        changed
    }

    /// #9009: whether `thing`'s place in `slot` waits to be judged again, asked for ([`Slots::set_judging`]).
    pub fn judging(&self, thing: Id, slot: u64) -> bool {
        self.judging.contains(&(thing, slot))
    }

    /// #8794: why `thing`'s place in `slot` (with none, the first such place of it) is not offered to `body` though
    /// nobody holds all of it: nobody can stand where it is taken from. #11559: or, held or not, its thing has fallen
    /// over. `None` when neither is why, and for a body seated in another place of `thing`, which moves over to it
    /// without standing up (#7265).
    pub fn ground_refused(&self, body: Id, thing: Id, slot: Option<u64>) -> Option<Refusal> {
        if self.seated_in(body).is_some_and(|(t, _)| t == thing) {
            return None;
        }
        let range = (thing, slot.unwrap_or(0))..=(thing, slot.unwrap_or(u64::MAX));
        // #11559: a fallen thing's place is none, whatever its ground, and to wait until its sitter leaves is no use.
        if let Some((_, n)) = (self.places.range(range.clone()).map(|(key, _)| *key))
            .find(|key| self.overturned(key.0, key.1))
        {
            return Some(Refusal {
                name: PLACE_OVERTURNED,
                detail: format!(
                    "slot {n} of {}: it has fallen over, so nobody can sit, lie or stand in this place; next: ask \
                     for a place on another thing, or pick it up and set it down again; its creator can stand it up",
                    show(thing)
                ),
            });
        }
        // #9009: a place that waits to be judged again is not refused on an answer that may be old.
        if let Some((_, n)) = self
            .judging
            .range(range.clone())
            .find(|key| self.unheld_spot(**key, &|_| true).is_some())
        {
            return Some(Refusal {
                name: PLACE_JUDGING,
                detail: format!(
                    "slot {n} of {}: where somebody can stand to take this place is being worked out again; next: ask \
                     again in a moment",
                    show(thing)
                ),
            });
        }
        let (_, n) = *self
            .no_ground
            .range(range)
            .find(|key| self.unheld_spot(**key, &|_| true).is_some())?;
        Some(Refusal {
            name: PLACE_NO_GROUND,
            detail: format!(
                "slot {n} of {}: nobody can stand where this place is taken from, or beside it with nothing solid in the \
                 way of the step onto it; next: move the thing away from what is next to it (water, a wall, a \
                 door, other furniture), or ask for another place",
                show(thing)
            ),
        })
    }

    /// Replaces an unoccupied thing's declared places after an edit; an empty list retires them.
    /// Occupied places and their body/hold indexes are never changed by an edit.
    pub fn replace(&mut self, thing: Id, places: Vec<PlaceAt>) -> R<()> {
        if self.holder(thing).is_some() {
            return refuse("place-taken", show(thing));
        }
        let mut next = BTreeMap::new();
        for p in places {
            if p.thing != thing || next.insert((thing, p.place.slot), p).is_some() {
                return refuse("place-duplicate", show(thing));
            }
        }
        self.drop_places(thing);
        if self
            .runs
            .range((thing, 0)..=(thing, u64::MAX))
            .next()
            .is_some()
        {
            self.runs_changed.insert(thing);
        }
        self.runs.retain(|(id, _), _| *id != thing);
        self.trips.remove(&thing);
        self.put_places(next);
        Ok(())
    }

    /// A thing moved by an ordinary act (#8385: set down from a hand, landed from a carry or a push): its places are
    /// `places`, where it rests now, in place of those registered where it stood before. Only the places change: its
    /// lines of holds, its boxes and every other thing's places and holds stay. Nothing changes, and `false`, when it
    /// moves on a course, its seats run with their cabin or its trips end somewhere (a ride's places are registered
    /// with its runs, by an edit), or when `places` is empty, names another thing or names one slot twice.
    ///
    /// #8726: a body settled in one of its places was moved with the thing, in the thing's own frame, so the place is
    /// registered where both now are and the body is not moved: its rise then steps off there, never back where the
    /// thing stood before. While a body is on its way into a place or out of it (on the floor beside where the thing
    /// was), or holds a place `places` no longer has, nothing changes and the thing is kept to be read again
    /// ([`Slots::to_read_again`]).
    pub fn follow(&mut self, thing: Id, places: Vec<PlaceAt>) -> bool {
        // One that goes from stop to stop has its places where it was put down.
        let put = self.calling.get(&thing).and_then(|c| c.to);
        if places.is_empty()
            || (self.moves(thing) && put.is_none())
            || self.trips.contains_key(&thing)
        {
            return false;
        }
        let mut next = BTreeMap::new();
        for p in places {
            if p.thing != thing || next.insert((thing, p.place.slot), p).is_some() {
                return false;
            }
        }
        let kept = |(k, h): (&Spot, &Hold)| {
            matches!(h.state, State::Seated(_))
                && next.get(&seat_of(*k)).is_some_and(|p| k.2 < p.most())
        };
        if !self.held_on(thing).all(kept) {
            self.stale.insert(thing);
            return false;
        }
        self.drop_places(thing);
        self.put_places(next);
        self.stale.remove(&thing);
        self.unfollowed.remove(&thing);
        if let Some(at) = put {
            if let Some((_, home)) = self.moving.get_mut(&thing) {
                *home = at;
            }
            if let Some(c) = self.calling.get_mut(&thing) {
                c.to = None;
            }
        }
        true
    }

    /// The places of `thing` bodies are settled in: the slot of each, and which of the slot's places it is.
    pub fn settled_on(&self, thing: Id) -> Vec<(u64, u32)> {
        self.held_on(thing)
            .filter(|(_, h)| matches!(h.state, State::Seated(_)))
            .map(|(k, _)| (k.1, k.2))
            .collect()
    }

    /// #4932: `slot` of `thing`, registered now, is given no more and stays only for whoever is in it.
    pub fn keeps(&mut self, thing: Id, slot: u64) {
        self.kept.insert((thing, slot), false);
    }

    /// Whether `thing` has places that stay only for whoever is in them ([`Slots::keeps`]).
    pub fn keeping(&self, thing: Id) -> bool {
        self.kept
            .range((thing, 0)..=(thing, u64::MAX))
            .next()
            .is_some()
    }

    /// Whether nobody is in a place of `thing` that stays only for whoever is in it ([`Slots::keeps`]).
    fn left_kept(&self, thing: Id) -> bool {
        let kept = |(k, _): (&Spot, &Hold)| self.kept.contains_key(&seat_of(*k));
        !self.held_on(thing).any(kept)
    }

    /// Each hold of a place of `thing`.
    fn held_on(&self, thing: Id) -> impl Iterator<Item = (&Spot, &Hold)> {
        self.held.range((thing, 0, 0)..=(thing, u64::MAX, u32::MAX))
    }

    /// #8726: `thing` moved while a body climbs down its line of holds ([`Slots::climbing_on`]): its places are read
    /// again once none does ([`Slots::to_read_again`]).
    pub fn moved_in_use(&mut self, thing: Id) {
        self.stale.insert(thing);
    }

    /// #8726: takes `thing`'s places back while it is carried (`held`: in a hand, on a crew's frame), or offers them
    /// again. Taken back, a sit, a lie, a join and a rise there are refused [`THING_NOT_AT_REST`].
    pub fn withhold(&mut self, thing: Id, held: bool) {
        if held {
            self.withheld.insert(thing);
        } else {
            self.withheld.remove(&thing);
        }
    }

    /// Whether `thing`'s places are taken back while it is carried ([`Slots::withhold`]).
    pub fn withheld(&self, thing: Id) -> bool {
        self.withheld.contains(&thing)
    }

    /// Refuses [`THING_NOT_AT_REST`] while `thing` is carried, or in another thing at no point of it.
    fn at_rest(&self, thing: Id) -> R<()> {
        if self.withheld(thing) {
            return refuse(
                THING_NOT_AT_REST,
                format!(
                    "{} is not at rest: it is in a hand, on a crew's frame or packed in another thing. Its places are \
                     offered once it is set down; next: ask again once it is set down",
                    show(thing)
                ),
            );
        }
        Ok(())
    }

    /// #8726: the things moved while their places could not follow ([`Slots::follow`]) and that can now: no body is
    /// on its way into or out of a place of theirs, or climbing down them. #4932: so those that kept a place for
    /// somebody who has left it ([`Slots::keeps`]).
    pub fn to_read_again(&self, c: &Controller) -> Vec<Id> {
        let kept = self.kept.iter().filter(|(_, asked)| !**asked);
        let kept: BTreeSet<Id> = (kept.map(|(k, _)| k.0))
            .filter(|t| self.left_kept(*t))
            .collect();
        self.stale
            .union(&kept)
            .copied()
            .filter(|t| {
                self.held_on(*t)
                    .all(|(_, h)| matches!(h.state, State::Seated(_)))
                    && self.climbing_on(c, *t).is_none()
            })
            .collect()
    }

    /// [`Slots::to_read_again`], each taken off the list as it is read: one that still cannot follow is put back by
    /// [`Slots::follow`] or [`Slots::moved_in_use`], and one carried or gone meanwhile is not asked again each tick.
    pub fn read_again(&mut self, c: &Controller) -> Vec<Id> {
        let again = self.to_read_again(c);
        for thing in &again {
            self.stale.remove(thing);
            if self.left_kept(*thing) {
                let kept = self.kept.range_mut((*thing, 0)..=(*thing, u64::MAX));
                kept.for_each(|(_, asked)| *asked = true);
            }
        }
        again
    }

    /// #8725: refuses [`THING_IN_USE`] when a body uses a place of `thing` or of a thing that rests on it in `tree`,
    /// for `by`, the bodies that ask: one of them that uses it is told to leave it.
    pub fn not_in_use(&self, c: &Controller, tree: &Tree, thing: Id, by: &[Id]) -> R<()> {
        free_in(&self.in_use(c), tree, thing, by)
    }

    /// #8725: the rule asked again where `effects` are written, over `tree` as they find it. Their own check
    /// (`forms::amounts`, the crew's lift) can be ticks older, a walkers' map prepared between, and a body may have
    /// taken a place since: each thing they move or remove that a body uses a place of, or that such a thing rests on,
    /// is refused [`THING_IN_USE`], nothing written. Whoever is written first has it.
    ///
    /// #8774: nor is one moved while another body stands on a floor of it, lying on the ground as in an assembly:
    /// `part.stood-on`, in the words the assembly's own check says it.
    ///
    /// A thing already carried is passed over: its places are taken back ([`Slots::withhold`]), so nobody took one
    /// since the check, and a crew's landing or a put is never held up in its hands. `by`: the bodies that ask, besides
    /// whoever a thing goes to.
    pub fn still_free(&self, c: &Controller, tree: &Tree, effects: &[Effect], by: &[Id]) -> R<()> {
        let mut moved: Vec<(Id, Option<Id>)> = Vec::new();
        for e in effects {
            match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. }) => {
                    moved.push((*node, Some(pose.frame.node)));
                }
                Body::Changes(changes) => moved.extend(changes.iter().filter_map(|c| {
                    Some(match &c.change {
                        Change::Reparent { node, pose, .. } => (*node, Some(pose.frame.node)),
                        Change::Remove { node } => (*node, None),
                        _ => return None,
                    })
                })),
                _ => {}
            }
        }
        if moved.is_empty() {
            return Ok(());
        }
        let mut used = self.in_use(c);
        used.retain(|(t, _)| !self.withheld(*t));
        for (thing, to) in moved {
            let by: Vec<Id> = by.iter().copied().chain(to).collect();
            free_in(&used, tree, thing, &by)?;
            if self.withheld(thing) {
                continue;
            }
            // #8774: nor is it taken from under a body, however it got there; whoever takes it steps back as it lifts.
            let standing = c.bodies().filter(|m| !by.contains(&m.id)).map(|m| {
                let mut at = m.pose.position;
                if let Support::Surface { height, .. } = m.pose.support {
                    at.y -= height;
                }
                (m.id, crate::index::place_of(m).0, at)
            });
            if let Some(on) = crate::ground::scene::on_floor_of(tree, thing, standing) {
                return Err(crate::structure::part_stood_on(tree, thing, on, false));
            }
        }
        Ok(())
    }

    /// #8725: every thing a body uses a place of, with that body: in it, on its way into it, or climbing down its line
    /// of holds. A take or put of one, or of a thing it rests on, is refused `thing-in-use` (`forms::amounts`).
    pub fn in_use(&self, c: &Controller) -> Vec<(Id, Id)> {
        let mut out: Vec<(Id, Id)> = self.held.iter().map(|(k, h)| (k.0, h.body)).collect();
        out.extend(
            self.on_line
                .iter()
                .filter(|(b, (_, floor, at))| c.lands_at(**b) == Some((*floor, *at)))
                .map(|(b, (t, ..))| (*t, *b)),
        );
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Gives `thing`'s place in `slot` its line of holds (#7373): each hold's offset from the slot's point in the slot's
    /// frame, µm, foot to top; none takes it away. Kept by thing and slot, so it holds wherever the thing is placed.
    pub fn set_holds(&mut self, thing: Id, slot: u64, holds: Vec<Vec3>) {
        if holds.is_empty() {
            self.holds.remove(&(thing, slot));
        } else {
            self.holds.insert((thing, slot), holds);
        }
    }

    /// Gives `thing`'s place in `slot`'s line of holds its grips (#7525): points only the hands hold, each an offset
    /// from the slot's point in the slot's frame, µm, as a hold is; none takes them away.
    pub fn set_grips(&mut self, thing: Id, slot: u64, grips: Vec<Vec3>) {
        if grips.is_empty() {
            self.grips.remove(&(thing, slot));
        } else {
            self.grips.insert((thing, slot), grips);
        }
    }

    /// #10926: the places of `thing` that the world never chooses for anybody, by their slots, each with how it is asked for
    /// in words: whoever asks for a place of it and names none is given another, or refused [`PLACE_BY_NAME`]. Kept by thing
    /// and slot, as its holds are; none takes them away.
    pub fn set_by_name(&mut self, thing: Id, places: impl IntoIterator<Item = (u64, String)>) {
        self.by_name.retain(|(t, _), _| *t != thing);
        let own = places.into_iter().map(|(slot, ask)| ((thing, slot), ask));
        self.by_name.extend(own);
    }

    /// Why whoever asks for a place of `thing` is given none though one is free: the world chooses that one for nobody.
    /// `None` when none of these is free.
    pub fn only_by_name(&self, thing: Id) -> Option<Refusal> {
        let mut own = self.by_name.range((thing, 0)..=(thing, u64::MAX));
        let (_, ask) = own.find(|(key, _)| self.free_spot(**key).is_some())?;
        Some(Refusal {
            name: PLACE_BY_NAME,
            detail: format!(
                "{}: every place the world gives by itself is taken; only {ask}",
                show(thing)
            ),
        })
    }

    /// `thing`'s place in `slot`'s line's grips ([`Slots::set_grips`]); empty when it has none.
    pub fn grips_of(&self, thing: Id, slot: u64) -> &[Vec3] {
        self.grips.get(&(thing, slot)).map_or(&[], Vec::as_slice)
    }

    /// A body still climbing down `thing`'s line of holds (#7373): the world carries it toward the foot it lands at. The
    /// thing is in use while it does, as it is while a body holds one of its places.
    pub fn climbing_on(&self, c: &Controller, thing: Id) -> Option<Id> {
        self.on_line
            .iter()
            .find(|(b, (t, floor, at))| *t == thing && c.lands_at(**b) == Some((*floor, *at)))
            .map(|(b, _)| *b)
    }

    /// `thing`'s place in `slot`'s line of holds ([`Slots::set_holds`]); empty when it has none.
    pub fn holds_of(&self, thing: Id, slot: u64) -> &[Vec3] {
        self.holds.get(&(thing, slot)).map_or(&[], Vec::as_slice)
    }

    /// Seats registered, every slot counted.
    pub fn places(&self) -> usize {
        self.places.len()
    }

    /// The seat of `thing` in its lowest slot.
    pub fn place(&self, thing: Id) -> Option<&PlaceAt> {
        self.places_of(thing).next()
    }

    /// The seat of `thing` in `slot`.
    pub fn place_in(&self, thing: Id, slot: u64) -> Option<&PlaceAt> {
        self.places.get(&(thing, slot))
    }

    /// Whether a body of `build` handed into place `spot` of `at`, sitting or standing (`stance`), is let out again:
    /// the check a hand-in makes before anything moves ([`Slots::can_rise`]; for a standing place the rise's own rule
    /// for a body that stood, [`find_rise`], #8451), refused `place-no-stand-point` where false. `None` where `floors`
    /// holds no surface of `at`'s floor for `build`, which the hand-in passes over. The standing sweep (#8468) asks it
    /// of every placed place, for each body class.
    #[allow(clippy::too_many_arguments)]
    pub fn lets_out(
        &self,
        floors: &dyn Floors,
        at: &PlaceAt,
        spot: u32,
        stance: Stance,
        body: Id,
        build: Build,
    ) -> R<Option<bool>> {
        let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor)) else {
            return Ok(None);
        };
        self.can_rise(floors, floor, at, spot, stance, body, build)
            .map(Some)
    }

    /// Whether place `spot` of seat `at` takes `body` of `build` in `stance` by the hand-in's entry rule (#8492):
    /// [`Slots::lets_out`], true where `floors` holds no surface of the seat's floor for the build (the hand-in passes
    /// over it), false where the rule is refused. The one predicate the hand-in's choice of place ([`Slots::commit`]),
    /// a walk's aim (`worldd::acts`'s `aim_places`, [`Slots::place_stand`]) and the published place classes (worldd's
    /// `place_classes`, by [`rises_out`]) agree by, so a place the fact offers is the one the body is sent to.
    #[allow(clippy::too_many_arguments)]
    pub fn takes(
        &self,
        floors: &dyn Floors,
        at: &PlaceAt,
        spot: u32,
        stance: Stance,
        body: Id,
        build: Build,
    ) -> bool {
        self.lets_out(floors, at, spot, stance, body, build)
            .is_ok_and(|out| out.unwrap_or(true))
    }

    /// Whether a body of `build` held in place `spot` of seat `at`, sitting or standing (`stance`), has somewhere to
    /// rise to on `floor` (#1960): [`rises_out`] with this world's holds and what the seat's thing gives its rise.
    #[allow(clippy::too_many_arguments)]
    fn can_rise(
        &self,
        floors: &dyn Floors,
        floor: &Surface,
        at: &PlaceAt,
        spot: u32,
        stance: Stance,
        body: Id,
        build: Build,
    ) -> R<bool> {
        let holds = !self.holds_of(at.thing, at.place.slot).is_empty();
        let around = std::sync::Arc::new(self.around(at.thing));
        rises_out(floors, floor, at, spot, stance, body, build, holds, around)
    }

    /// Every registered place, by thing and slot (#7688).
    pub fn every_place(&self) -> impl Iterator<Item = &PlaceAt> {
        self.places.values()
    }

    /// Every seat of `thing`, by slot.
    pub fn places_of(&self, thing: Id) -> impl Iterator<Item = &PlaceAt> {
        self.places
            .range((thing, 0)..=(thing, u64::MAX))
            .map(|(_, p)| p)
    }

    /// [`Slots::places_of`], one that moves with its cabin at each stop where one gets on it (N14).
    pub fn stands_of(&self, thing: Id) -> impl Iterator<Item = &PlaceAt> {
        self.places_of(thing).flat_map(move |p| {
            let run = self.runs.get(&(thing, p.place.slot));
            let still = run.is_none_or(|r| r.stops.is_empty()).then_some(p);
            still
                .into_iter()
                .chain(run.into_iter().flat_map(|r| r.stops.values()))
        })
    }

    /// Who holds a seat of `thing`, its lowest held slot first.
    pub fn holder(&self, thing: Id) -> Option<Id> {
        self.holders(thing).first().copied()
    }

    /// Who holds the seat of `thing` in `slot`, its lowest held place first.
    pub fn holder_in(&self, thing: Id, slot: u64) -> Option<Id> {
        self.holders_in(thing, slot).first().copied()
    }

    /// Everyone holding a place of the seat of `thing` in `slot`, by place.
    pub fn holders_in(&self, thing: Id, slot: u64) -> Vec<Id> {
        self.held
            .range((thing, slot, 0)..=(thing, slot, u32::MAX))
            .map(|(_, h)| h.body)
            .collect()
    }

    /// Everyone holding a seat of `thing`, by slot and place, each once: a body moving over between two places of
    /// the thing holds both until contact (#7265), and is named at the first (#7292).
    pub fn holders(&self, thing: Id) -> Vec<Id> {
        let mut seen = BTreeSet::new();
        self.held
            .range((thing, 0, 0)..=(thing, u64::MAX, u32::MAX))
            .map(|(_, h)| h.body)
            .filter(|b| seen.insert(*b))
            .collect()
    }

    /// Whether the seat of `thing` in `slot` has no free place (E16: a tent with two sleepers, not one); false for a
    /// slot that is no seat.
    pub fn full(&self, thing: Id, slot: u64) -> bool {
        self.places.contains_key(&(thing, slot)) && self.free_spot((thing, slot)).is_none()
    }

    /// Whether every place of the seat of `thing` in `slot` is held, offered or not (#8794); false for a slot that is no
    /// seat.
    pub fn all_held(&self, thing: Id, slot: u64) -> bool {
        let key = (thing, slot);
        self.places.contains_key(&key) && self.unheld_spot(key, &|_| true).is_none()
    }

    /// The lowest free place of the seat `key`, if it has one (E16).
    fn free_spot(&self, key: Key) -> Option<u32> {
        self.free_spot_where(key, &|_| true)
    }

    /// The lowest free place of the seat `key` that `ok` keeps (#8492: one that takes the body, [`Slots::takes`]); none of
    /// a seat nobody can stand at (#8794), or of a thing that has fallen over (#11559).
    fn free_spot_where(&self, key: Key, ok: &dyn Fn(u32) -> bool) -> Option<u32> {
        if self.no_ground.contains(&key)
            || self.judging.contains(&key)
            || self.overturned(key.0, key.1)
        {
            return None;
        }
        self.unheld_spot(key, ok)
    }

    /// The lowest place of the seat `key` nobody holds that `ok` keeps, offered or not.
    fn unheld_spot(&self, key: Key, ok: &dyn Fn(u32) -> bool) -> Option<u32> {
        let most = self.places.get(&key)?.most();
        (0..most).find(|k| !self.held.contains_key(&(key.0, key.1, *k)) && ok(*k))
    }

    /// The free places of the seat of `thing` in `slot`, lowest first (E16); none for a slot that is no seat, or that
    /// nobody can stand at (#8794) or whose thing has fallen over (#11559).
    pub fn free_places(&self, thing: Id, slot: u64) -> Vec<u32> {
        let at = self.places.get(&(thing, slot));
        let most = at
            .filter(|_| {
                !self.no_ground(thing, slot)
                    && !self.judging(thing, slot)
                    && !self.overturned(thing, slot)
            })
            .map_or(0, PlaceAt::most);
        (0..most)
            .filter(|k| !self.held.contains_key(&(thing, slot, *k)))
            .collect()
    }

    /// The free place of seat `key` (at `at`) nearest where `body` stands on its floor, x and z, ties by place number
    /// (#5883): a body handed into a standing slot of several places (a dance floor's) takes the place it walked to,
    /// not the lowest, measured from each place's stand point (where a walk to it ends, [`spot_stand`]). A walker is
    /// sent to the lowest free place (`worldd::acts`'s `aim_places`), so bodies fill a slot in its places' order, an
    /// arrangement's fill order (#6774: the front row first, a line from its head). The lowest free place when the body
    /// stands on no floor of the seat's. Only places `ok` keeps (#8492: those that take the body, [`Slots::takes`]).
    fn nearest_free_spot(
        &self,
        key: Key,
        at: &PlaceAt,
        c: &Controller,
        body: Id,
        ok: &dyn Fn(u32) -> bool,
    ) -> Option<u32> {
        let Some(me) = c
            .body(body)
            .map(|b| b.pose)
            .filter(|p| p.frame.node == at.floor && p.frame.slot.is_none())
        else {
            return self.free_spot_where(key, ok);
        };
        (0..at.most())
            .filter(|k| !self.held.contains_key(&(key.0, key.1, *k)) && ok(*k))
            .filter_map(|k| {
                let s = spot_stand(at, k)?;
                let dx = i128::from(s.x - me.position.x);
                let dz = i128::from(s.z - me.position.z);
                Some((dx * dx + dz * dz, k))
            })
            .min()
            .map(|(_, k)| k)
    }

    /// Where `body` stands to be handed standing into the seat of `thing` in `slot` when it has several places (#5883):
    /// the stand point of the free place it would take ([`Slots::take`]: the one nearest it), the seat's stand point
    /// moved by that place's offset, as a walk to it aims; for one that moves with its cabin, at the stop `body` is by
    /// ([`Slots::place_by`], #12107). None for a seat of one place, or with no place free. On `floors`, as the hand-in
    /// picks ([`Slots::takes`], #8492).
    pub fn place_stand(
        &self,
        c: &Controller,
        floors: &dyn Floors,
        body: Id,
        thing: Id,
        slot: u64,
    ) -> Option<Vec3> {
        let at = self
            .place_by(thing, slot, self.asks_by(c, body, thing))
            .filter(|p| p.most() > 1)?;
        let ok = self.taking(c, floors, at, Stance::Stand, body);
        spot_stand(at, self.nearest_free_spot((thing, slot), at, c, body, &ok)?)
    }

    /// [`Slots::takes`] for `body` as `c` holds its build, by place: no place takes a body `c` does not hold.
    fn taking<'s>(
        &'s self,
        c: &'s Controller,
        floors: &'s dyn Floors,
        at: &'s PlaceAt,
        stance: Stance,
        body: Id,
    ) -> impl Fn(u32) -> bool + 's {
        let build = c.build(body);
        move |k| build.is_some_and(|b| self.takes(floors, at, k, stance, body, b))
    }

    /// The stand point of the place `body` holds standing in a seat of several places (#5883): the seat's stand point
    /// moved by its place's offset, where it was handed in ([`Slots::held_from`]) and where its hand-off and rise are
    /// measured. None for a body seated, lying, in a seat of one place or in none.
    pub fn held_stand(&self, c: &Controller, body: Id) -> Option<Vec3> {
        let key = self.by_body.get(&body)?;
        if self.held.get(key)?.stance != Stance::Stand {
            return None;
        }
        spot_stand(self.held_from(c, body).filter(|p| p.most() > 1)?, key.2)
    }

    /// The free slot of `thing` whose stand point is nearest where `body` stands (x and z), ties by slot number: the
    /// one a request naming only the thing takes (C19, #3457). None when every slot is held or it has none.
    pub fn free(&self, c: &Controller, body: Id, thing: Id) -> Option<u64> {
        self.free_unless(c, body, thing, &|_| false)
    }

    /// What a sit of `body` into `thing`'s free slot nearest it would be refused for its way now (P4e R1), as
    /// [`Slots::commit`] would refuse it (`place-way-taken` or [`WAY_CROSSING`]), for a caller that waits instead of
    /// asking: a queue's head, offered its seat only once the way is clear (main, 29 Nov). None when the way is clear
    /// or there is no free slot (the sit answers that itself).
    pub fn way_refused(&self, c: &Controller, body: Id, thing: Id) -> Option<Refusal> {
        self.way_of(c, body, thing).map(|w| way_refusal(thing, w))
    }

    /// [`Slots::way_refused`]'s fact: the body in the way of a sit of `body` into `thing`'s free slot nearest it, and
    /// whether it moves across the way (`true`) or stands still in it (#8853).
    pub fn way_of(&self, c: &Controller, body: Id, thing: Id) -> Option<(Id, bool)> {
        let slot = self.free(c, body, thing)?;
        // Boarding a seat that moves with its cabin is never judged for the way (main, 28 Nov).
        if self.runs.contains_key(&(thing, slot)) {
            return None;
        }
        let key = (thing, slot);
        let at = self.places.get(&key)?;
        let spot = self.free_spot(key)?;
        way_taken(c, at, spot, body)
    }

    /// The body in the way of a sit of `body` into slot `slot` of `thing` now, and whether it moves across the way
    /// (`true`) or stands still in it ([`way_taken`]'s fact, nothing more): for a caller that waits on a still body
    /// and tells it so (#8853). None when the way is clear, or the slot has no free place.
    pub fn way_body(&self, c: &Controller, body: Id, thing: Id, slot: u64) -> Option<(Id, bool)> {
        let key = (thing, slot);
        let at = self.places.get(&key)?;
        let spot = self.free_spot(key)?;
        way_taken(c, at, spot, body)
    }

    /// The point a sit into slot `slot` of `thing` goes to, where [`way_taken`]'s line from the one who sits ends (#8941):
    /// the floor the seat is reached from, and the free place's point in that floor's frame, µm. A Soul told it stands in
    /// that line steps off the line to this point, not to the thing's middle. None when the slot has no free place.
    pub fn way_to(&self, thing: Id, slot: u64) -> Option<(Id, Vec3)> {
        let key = (thing, slot);
        let at = self.places.get(&key)?;
        let spot = self.free_spot(key)?;
        let d = at.facing.rotate(at.spot(spot)).ok()?;
        Some((
            at.floor,
            Vec3::new(
                at.point.x.saturating_add(d.x),
                at.point.y.saturating_add(d.y),
                at.point.z.saturating_add(d.z),
            ),
        ))
    }

    /// [`Slots::free`], skipping each slot `taken` says is taken (#4575: every place of it reserved by other runs), and
    /// each that the world chooses for nobody ([`Slots::set_by_name`]).
    pub fn free_unless(
        &self,
        c: &Controller,
        body: Id,
        thing: Id,
        taken: &dyn Fn(u64) -> bool,
    ) -> Option<u64> {
        let from = c.body(body).map_or(Vec3::ZERO, |b| b.pose.position);
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        self.places_of(thing)
            .filter(|p| self.free_spot((thing, p.place.slot)).is_some() && !taken(p.place.slot))
            .filter(|p| !self.by_name.contains_key(&(thing, p.place.slot)))
            .filter_map(|p| {
                let s = p.stand().ok()?;
                Some((d(s.x, from.x) + d(s.z, from.z), p.place.slot))
            })
            .min()
            .map(|(_, slot)| slot)
    }

    /// Who is in slot `at` (a node and its slot): the body holding it when it is a seat, else the thing the tree
    /// holds there. None for a frame with no slot, or an empty one.
    pub fn occupant(&self, tree: &Tree, at: Frame) -> Option<Id> {
        let slot = at.slot?;
        self.places
            .get(&(at.node, slot))
            .and_then(|_| self.holder_in(at.node, slot))
            .or_else(|| in_slot(tree, at.node, slot))
    }

    /// Every body but `but` in a place on floor `floor`, or on its way into one or out of it (#11914): who, and its
    /// place's point there, x and z µm. In the order of the places.
    pub fn in_places_on(&self, floor: Id, but: Id) -> Vec<(Id, [i64; 2])> {
        (self.held.iter())
            .filter(|(_, h)| h.body != but)
            .filter_map(|(spot, h)| {
                let at = self
                    .places
                    .get(&seat_of(*spot))
                    .filter(|p| p.floor == floor)?;
                let d = at.facing.rotate(at.spot(spot.2)).ok()?;
                Some((h.body, [at.point.x + d.x, at.point.z + d.z]))
            })
            .collect()
    }

    /// Every body that sits in its place (not on its way into it or out of it): who, and the place's thing, its slot and
    /// which of the slot's places it has (#12145). In the order of the places.
    pub fn sitting(&self) -> impl Iterator<Item = (Id, (Id, u64, u32))> {
        let sits = |h: &Hold| {
            let in_it = matches!(
                h.state,
                State::Seated(_) | State::Lowering { in_slot: true, .. }
            );
            in_it && h.stance == Stance::Sit
        };
        (self.held.iter())
            .filter(move |(_, h)| sits(h))
            .map(|(spot, h)| (h.body, *spot))
    }

    /// The thing whose seat `body` holds, if any.
    pub fn held_by(&self, body: Id) -> Option<Id> {
        self.by_body.get(&body).map(|k| k.0)
    }

    /// Every body holding a place here (taken or being taken).
    pub fn holding_bodies(&self) -> impl Iterator<Item = Id> + '_ {
        self.by_body.keys().copied()
    }

    /// Whether `thing` moves (on a course, #3603) or has seats that move with their cabin (N14): a ride or a boat. A
    /// question about the thing; whether a body in one of its places rides is [`crate::reach::rides`]'s, of its own seat
    /// (#8971): one in a seat that stays still on a ride does not.
    pub fn moves(&self, thing: Id) -> bool {
        self.moving.contains_key(&thing)
            || self
                .runs
                .range((thing, 0)..=(thing, u64::MAX))
                .next()
                .is_some()
    }

    /// The seat `body` holds, if any.
    pub fn held_place(&self, body: Id) -> Option<&PlaceAt> {
        self.places.get(&seat_of(*self.by_body.get(&body)?))
    }

    /// The seat `body` holds, as its way into it is measured: for one that moves with its cabin at the stop where the body
    /// gets on ([`Slots::place_by`], #12107), told by where it stood as the world began to glide it in.
    pub fn held_from(&self, c: &Controller, body: Id) -> Option<&PlaceAt> {
        let p = self.held_place(body)?;
        let from = self
            .sit_from(body)
            .or_else(|| self.asks_by(c, body, p.thing));
        self.place_by(p.thing, p.place.slot, from)
    }

    /// Releases the seat `body` holds (a retirement, K10 #2673): the seat's thing, and the sit or rise under way.
    pub fn release_body(&mut self, body: Id) -> Option<(Id, Option<Instance>)> {
        let key = self.by_body.remove(&body)?;
        self.rising.remove(&key);
        let under_way = match self.held.remove(&key)?.state {
            State::Lowering { instance, over, .. } => {
                if let Some(left) = over {
                    self.held.remove(&left);
                    self.changed.push(left.0);
                }
                Some(instance)
            }
            State::Rising(instance) => Some(instance),
            State::Seated(_) => None,
        };
        self.changed.push(key.0);
        Some((key.0, under_way))
    }

    /// The bodies holding a seat, each once (#7292: a body moving over holds two places until contact).
    pub fn len(&self) -> usize {
        self.held
            .values()
            .map(|h| h.body)
            .collect::<BTreeSet<_>>()
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Commits one tick's requests at `now`, in the stable order (body id, then seat), whatever order they came in.
    /// Each is reserved and its move started, or refused by name: `place-unknown`, `place-taken` (naming the holder, or
    /// every holder when a request naming only the thing finds no slot free),
    /// `place-already-held` (the body holds another), `place-out-of-reach`, or the move's own refusals (B2).
    #[allow(clippy::too_many_arguments)]
    pub fn commit(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        floors: &dyn crate::mover::Floors,
        requests: &[Request],
        now: Micros,
    ) -> Vec<(Id, R<Instance>)> {
        let mut order: Vec<&Request> = requests.iter().collect();
        order.sort_by_key(|r| (r.body, r.thing, r.slot));
        order
            .into_iter()
            .map(|r| (r.body, self.take(c, due, mint, moves, geo, floors, r, now)))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn take(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        floors: &dyn crate::mover::Floors,
        r: &Request,
        now: Micros,
    ) -> R<Instance> {
        self.at_home(r.thing, now, crate::links::boarding::CROSSING)?;
        self.at_rest(r.thing)?;
        let stands = self.asks_by(c, r.body, r.thing);
        let slot = match r.slot {
            Some(s) => s,
            // A slot whose cabin is not where the body gets on is not free to take now (N14).
            None => match self.free_unless(c, r.body, r.thing, &|s| {
                !self.at_stop(r.thing, s, stands, now)
            }) {
                Some(s) => s,
                None if self.place(r.thing).is_none() => return Err(place_unknown(r.thing, None)),
                // A slot is free but its cabin is away: say when the next is back.
                None if self.free(c, r.body, r.thing).is_some() => {
                    // A sit under way answers in words alone.
                    if let Some((words, _)) =
                        self.cabins_away(r.thing, stands, now, Some(r.body), &|_| false)
                    {
                        return refuse("boarding-frame-away", words);
                    }
                    return refuse("boarding-frame-away", show(r.thing));
                }
                None => {
                    if let Some(e) = self.ground_refused(r.body, r.thing, None) {
                        return Err(e);
                    }
                    if let Some(e) = self.only_by_name(r.thing) {
                        return Err(e);
                    }
                    let by: Vec<String> = self.holders(r.thing).into_iter().map(show).collect();
                    return refuse(
                        "place-taken",
                        format!("{}: held by {}", show(r.thing), by.join(", ")),
                    );
                }
            },
        };
        let key = (r.thing, slot);
        let Some(at) = self.places.get(&key) else {
            let slot = self.place(r.thing).map(|_| slot);
            return Err(place_unknown(r.thing, slot));
        };
        if let Some(e) = self.ground_refused(r.body, r.thing, Some(slot)) {
            return Err(e);
        }
        if r.stance == Stance::Lie {
            self.may_lie(r.body, r.thing, Some(slot))?;
        }
        // A body handed in standing into a slot of several places takes the free one nearest it (#5883), the place its
        // walk aimed at; every other the lowest free place, as before. #8492: of the places that take it
        // ([`Slots::takes`]), as its walk was aimed; where none does, the place it would have taken, refused below.
        // Judged where the seat stands now: a slot that moves with its cabin at the stop where the body gets on, as
        // `can_rise` judges it below (its refusals by name come there, after `place-taken`).
        let here = match self.stop_now(key, stands, now, crate::links::boarding::CROSSING) {
            Ok(Some((p, true))) => p,
            _ => at,
        };
        let pick = |ok: &dyn Fn(u32) -> bool| {
            if r.stance == Stance::Stand && here.most() > 1 {
                self.nearest_free_spot(key, here, c, r.body, ok)
            } else {
                // Its ground was asked of above.
                self.unheld_spot(key, ok)
            }
        };
        let spot = if here.most() > 1 {
            pick(&self.taking(c, floors, here, r.stance, r.body))
        } else {
            None
        }
        .or_else(|| pick(&|_| true));
        let Some(spot) = spot else {
            let by: Vec<String> = self
                .holders_in(r.thing, slot)
                .into_iter()
                .map(show)
                .collect();
            return refuse(
                "place-taken",
                format!("{}: held by {}", show(r.thing), by.join(", ")),
            );
        };
        // A body seated in another place of this same thing moves over to it (#7265: a passenger taking the helm of the
        // boat it sits in): it never stands up in between, so it never leaves the thing. Only from a finished sit, and
        // never from or to a seat that moves with its cabin (N14), and only in the posture it holds (#7272); a body
        // still lowering or rising, or held by another thing, is refused as before.
        let over = match self.by_body.get(&r.body) {
            Some(&t)
                if t.0 == r.thing
                    && t.1 != slot
                    && !self.runs.contains_key(&(r.thing, slot))
                    && self.seated_in(r.body) == Some(seat_of(t))
                    && self.held.get(&t).map(|h| h.stance) == Some(r.stance) =>
            {
                Some(t)
            }
            Some(t) => {
                return refuse(
                    "place-already-held",
                    format!("{} holds {}", show(r.body), show(t.0)),
                );
            }
            None => None,
        };
        // A slot that moves with its cabin is boarded where it stands at the stop nearest to the body, where that was
        // walked to, and measured there (N14, #12107).
        let at = match self.stop_now(key, stands, now, crate::links::boarding::CROSSING)? {
            Some((_, false)) => {
                return refuse(
                    "boarding-frame-away",
                    format!(
                        "{} slot {slot}: its cabin stands at another stop{}",
                        show(r.thing),
                        self.runs.get(&key).map_or(String::new(), |run| back(
                            run,
                            stands,
                            self.judged(now)
                        ))
                    ),
                );
            }
            Some((p, true)) => p,
            None => at,
        };
        let reach = self.own_reach(r.body);
        // A place with a line of holds is climbed to from its floor (#7373): its lowest hold is what the body reaches
        // from there. From anywhere else (another frame) it is handed in as any place is, and its own height counts.
        let held_line = self.holds_of(r.thing, slot).to_vec();
        let climb = Self::hold_climb(c, at, spot, r.body, &held_line)?;
        check_place_reach(
            r.thing,
            at.place.height,
            if climb.is_some() { &held_line } else { &[] },
            reach,
        )?;
        // A body never sits where it cannot rise (#1960): somewhere within its reach out of the seat must hold it.
        let build = c.build(r.body).ok_or_else(|| Refusal {
            name: "body-missing",
            detail: show(r.body),
        })?;
        if let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor))
            && !self.can_rise(floors, floor, at, spot, r.stance, r.body, build)?
        {
            return refuse(
                "place-no-stand-point",
                format!(
                    "{}: nowhere to stand on rising within {} µm of its stand point",
                    show(r.thing),
                    rise_bound(build)
                ),
            );
        }
        if let Some(from) = over {
            let at = at.clone();
            return self.move_over(c, due, mint, moves, geo, floors, r, &at, from, spot, now);
        }
        // A sit whose way is taken is refused (P4e R1): a body standing still on the seat's floor within LANDING_ROOM
        // of the line from where this one stands to its place in the seat. One moving across that line (a walk, a
        // glide or a carry in progress) makes it wait: refused `place-way-crossing`, which the caller holds and asks
        // again the next tick (main's decision, 28 Nov). Nothing is reserved and no move starts. A sit the move's own
        // reach refuses is left to it (`out-of-reach`, below), never held or refused for the way (review of #5409).
        // Boarding a seat that moves with its cabin, at its stop, is never judged for the way: riders board together
        // (main, 28 Nov).
        let beyond = geo
            .distance(r.body, &r.mv.effector, None, r.thing, &r.mv.contact)
            .is_some_and(|d| d > r.mv.reach);
        let boarding = self.runs.contains_key(&(r.thing, slot));
        if let Some(w) = (!beyond && !boarding)
            .then(|| way_taken(c, at, spot, r.body))
            .flatten()
        {
            return Err(way_refusal(r.thing, w));
        }
        // A body handed in to a place above or below it (#5695, #11089) goes up or down with its glide at a walk's
        // climb at most: the move's start-up, and so its contact and the hand-in, waits as long as that takes. A seat
        // that moves with its cabin is got into at its stop's height, as before.
        let rise = (r.stance == Stance::Stand || !boarding)
            .then(|| Self::raised(c, at, spot, r.body, r.stance))
            .flatten();
        let bend = rise.and_then(|(top, _)| self.bend(c, floors, at, spot, r.body, top));
        // A line of holds is climbed from where the body stands on the place's floor, through each hold, to its place
        // (#7373): the start-up lasts as long as that climb takes.
        // A sit's glide onto its place across its floor over the start-up ([`Slots::glide_on`]) keeps to a walk at its
        // fastest as a step off does (#9035): a start-up too short for it waits as long as that glide takes, in whole
        // ticks, as a climb's does, so its contact is a tick's.
        let across = || {
            let b = c.body(r.body)?;
            let d = at.facing.rotate(at.spot(spot)).ok()?;
            let len = plan_between(
                b.pose.position,
                Vec3::new(at.point.x + d.x, 0, at.point.z + d.z),
            );
            (b.pose.frame.node == at.floor && len >= STEP_OFF_MIN)
                .then(|| whole_ticks(walk_glide_time(len)))
        };
        let paced = climb
            .as_ref()
            .map(|(pts, _)| holds::up_time(pts))
            .or_else(|| {
                rise.map(|(top, y)| climb_glide((top - y).abs()))
                    .max(across())
                    .max(bend.as_ref().map(|(from, line)| line_glide(*from, line)))
            })
            .filter(|&least| r.mv.phases.first().is_some_and(|p| p.length < least))
            .map(|least| {
                let mut mv = r.mv.clone();
                mv.phases[0].length = least;
                mv
            });
        let mv = paced.as_ref().unwrap_or(r.mv);
        // A place that runs is one to be in before it goes on: whoever would still be on the way in would be handed in
        // where it no longer is (#11280). They wait for its next stop that lasts as long as the way in; where none does,
        // it is boarded as any other.
        if let Some(run) = self.runs.get(&key) {
            let (from, way) = (self.judged(now), mv.phases.first().map_or(0, |p| p.length));
            let way = way.max(crate::links::boarding::CROSSING);
            if let Some(t) = next_here(run, stands, from, way).filter(|t| *t > from) {
                let s = secs_until(t, from);
                let words = format!(
                    "{} slot {slot}: it leaves its stop before you are in it; back at its stop in {s} s",
                    show(r.thing)
                );
                return Err(wait_told("boarding-frame-away", words, Some(s)).refusal);
            }
        }
        let instance = match moves.start(c, due, mint, geo, r.body, mv, r.thing, now) {
            Err(e) if beyond && e.name == "out-of-reach" => {
                return Err(seat_out_of_reach(c, geo, at, spot, r.body, e));
            }
            started => started?,
        };
        // A sit begins facing the way the seat faces (P4d D3): the world turns it at once, the page eases it.
        if r.stance == Stance::Sit
            && let Some(d) = moves.driver(instance)
        {
            c.face_now(r.body, d, at.sat_facing()?)?;
        }
        let from = match &climb {
            Some((pts, to)) => self.climb_on(c, moves, at, r, pts, *to, instance, now),
            None => {
                let via = bend.map_or_else(Vec::new, |(_, mut line)| {
                    line.pop();
                    line
                });
                self.glide_on(c, moves, floors, at, spot, r.body, rise, via, instance, now)
            }
        };
        let key = (r.thing, slot, spot);
        self.held.insert(
            key,
            Hold {
                body: r.body,
                stance: r.stance,
                state: State::Lowering {
                    instance,
                    in_slot: false,
                    from,
                    over: None,
                },
            },
        );
        self.by_body.insert(r.body, key);
        self.changed.push(key.0);
        Ok(instance)
    }

    /// The bodies in a slot, with the seat's thing and the stance: those whose sit has handed them over (seated, or
    /// in the slot with the sit still finishing). What a restart seats again (K18c, #3176).
    pub fn seated(&self) -> Vec<(Id, Id, Stance)> {
        self.held
            .iter()
            .filter(|(_, h)| {
                matches!(
                    h.state,
                    State::Seated(_) | State::Lowering { in_slot: true, .. }
                )
            })
            .map(|(k, h)| (h.body, k.0, h.stance))
            .collect()
    }

    /// Where `body` stood when the world began gliding it onto the seat its sit holds (P4d), while it has not reached
    /// contact: a sit's reach is measured from there, as before the glide, since the world carries the body the rest
    /// of the way.
    pub fn sit_from(&self, body: Id) -> Option<Vec3> {
        match self.held.get(self.by_body.get(&body)?)?.state {
            State::Lowering {
                in_slot: false,
                from,
                ..
            } => from,
            _ => None,
        }
    }

    /// The pose `body` will have in the place it is on its way into, while it is not in it yet (#9747): that place is
    /// taken, so nothing may be stood against it meanwhile.
    pub fn going_into(&self, body: Id) -> Option<Pose> {
        let key = *self.by_body.get(&body)?;
        let State::Lowering { in_slot: false, .. } = self.held.get(&key)?.state else {
            return None;
        };
        let at = self.places.get(&seat_of(key))?;
        Some(Pose {
            frame: Frame {
                node: key.0,
                slot: Some(key.1),
            },
            position: at.spot(key.2),
            orientation: at.turn(key.2).ok()?,
            support: Support::Slot,
        })
    }

    /// The stance `body` holds its seat in, whether it is lowering, seated or rising: what a checkpoint keeps of a body
    /// in a slot.
    pub fn stance(&self, body: Id) -> Option<Stance> {
        self.held.get(self.by_body.get(&body)?).map(|h| h.stance)
    }

    /// Where in its seat `body` is held (E16): the seat's thing, slot and place; place 0 is the slot's point.
    pub fn spot_of(&self, body: Id) -> Option<(Id, u64, u32)> {
        self.by_body.get(&body).copied()
    }

    /// A restart (K18c, #3176): `body`, standing on the floor, is handed back into the seat of `thing` in `slot` (its
    /// lowest when none is named) at `at`, held there in `stance` by a driver with no timer, as a sit that finished
    /// leaves it. The hold is this table's again, so a rise or another sit sees the seat taken. In a slot of several
    /// places (E16) it is the place at `was`, the body's position in the slot's frame as the checkpoint had it, so a
    /// restart never moves a body to another place; the free place nearest `was` only when that one is gone or taken,
    /// and the lowest free place when no position was kept. `place-unknown`, `place-taken` or `place-already-held` as
    /// for a sit.
    ///
    /// A `was` that is no place's is a move over the restart cut (#7265): the body is held in `from`, the place it
    /// was held in as the log kept it ([`Slots::held_off_spot`]), where the log had it, and glides back to that
    /// place's spot, as a move over given back does; never moved at once, never into a place it did not hold. With no
    /// `from` kept, the slot's only place; in a slot of several, never a guess: refused `place-unkept`. When a body
    /// stands in that way back, it stays where the log had it, seated in that place, and the reason is returned
    /// (`place-way-taken` or `place-way-crossing`, as a move over is refused).
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        &mut self,
        c: &mut Controller,
        body: Id,
        (thing, slot): (Id, Option<u64>),
        was: Option<Vec3>,
        from: Option<u32>,
        stance: Stance,
        at: Micros,
    ) -> R<Option<Refusal>> {
        let place = match slot {
            Some(s) => self.place_in(thing, s),
            None => self.place(thing),
        };
        let Some(place) = place else {
            let slot = slot.filter(|_| self.place(thing).is_some());
            return Err(place_unknown(thing, slot));
        };
        let n = place.place.slot;
        let free = |k: u32| !self.held.contains_key(&(thing, n, k));
        let mid = was.filter(|&p| (0..place.most()).all(|k| place.spot(k) != p));
        let own = match (mid, was) {
            // The place it was held in, and only that one: kept, or the slot's only place.
            (Some(_), _) => {
                let kept = from.or((place.most() == 1).then_some(0));
                let Some(k) = kept.filter(|&k| k < place.most()) else {
                    return refuse(
                        "place-unkept",
                        format!(
                            "{} slot {n}: which of its places {} was held in is not kept",
                            show(thing),
                            show(body)
                        ),
                    );
                };
                Some(k).filter(|&k| free(k))
            }
            // Its own place, else the free one nearest where it was.
            (None, Some(p)) => (0..place.most())
                .filter(|&k| free(k))
                .min_by_key(|&k| far_between(place.spot(k), p)),
            (None, None) => None,
        };
        let own = match mid {
            Some(_) => own,
            // Its seat is its own though nobody could stand at it now (#8794).
            None => own.or_else(|| self.unheld_spot((thing, n), &|_| true)),
        };
        let Some(spot) = own else {
            let by: Vec<String> = self.holders_in(thing, n).into_iter().map(show).collect();
            return refuse(
                "place-taken",
                format!("{}: held by {}", show(thing), by.join(", ")),
            );
        };
        if self.by_body.contains_key(&body) {
            return refuse("place-already-held", show(body));
        }
        let to = place.spot(spot);
        let on_floor = |v: Vec3| {
            place
                .facing
                .rotate(v)
                .ok()
                .and_then(|o| place.point.plus(o).ok())
                .map(|w| [w.x, w.z])
        };
        let blocked = match mid.and_then(on_floor).zip(on_floor(to)) {
            Some((a, b)) => self.in_the_way(c, place.floor, a, b, body),
            None => None,
        };
        let turn = place.turn(spot)?;
        let key = (thing, n, spot);
        let d = c.claim(body, &seated_shape())?;
        hand_in(c, place, key, body, d, at)?;
        if let Some(p) = mid {
            let frame = Frame {
                node: thing,
                slot: Some(n),
            };
            c.slot_over(body, d, frame, p, turn, at)?;
            if blocked.is_none() {
                c.glide(
                    body,
                    crate::controller::Glide {
                        to,
                        from_at: at,
                        by: at.saturating_add(step_off_time(plan_between(to, p))),
                        land: None,
                    },
                )?;
            }
        }
        c.set(body, d, Part::Stance(stance))?;
        self.held.insert(
            key,
            Hold {
                body,
                stance,
                state: State::Seated(Some(d)),
            },
        );
        self.by_body.insert(body, key);
        self.changed.push(key.0);
        Ok(blocked.map(|w| way_refusal(thing, w)))
    }

    /// A restart's way out for `body`, sitting or standing, just handed back into its place ([`Slots::restore`]) where
    /// its rise cannot let it out ([`Slots::can_rise`]: no rise point by a way out, no climb out): a place an older
    /// build handed it into, which no hand-in admits now (#8451), or one whose floor was cut since. Left there, the
    /// restart would hand it back the same way on every start, held for good. Its rise already takes every climb out
    /// the world has, so what is left is the restart's own last resort for a body it finds where it may not stand
    /// ([`Slots::resume`]'s [`Resumed::Nearest`]): the floor's nearest point within [`CLIMB_BOUND`] of its place (a
    /// climb out's own bound, so it is never carried far over water or its thing), off any sealed pocket and where no
    /// body stands (`taken`), whose straight line from the body's place is a way out (over water, wading ground or its
    /// thing's own boxes, never through another cut), its height off by more than a step where a climb out would refuse
    /// it. There it is handed onto its floor at its place, its height kept, let go of its place, and carried by the
    /// world down to that point at a walk's pace ([`step_down_track`]), never set down at once, never through geometry.
    /// Nothing is changed unless all of that is: a carry refused part way hands it back into its place as the restore
    /// left it. With no such point, or a carry refused, it stays held and is refused by name, `place-no-way-out`, for
    /// its restart to say. `Rises` for a body whose rise lets it out, or one held in no place, or still moving into or
    /// out of one.
    pub fn let_out_restored(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        taken: &dyn Fn(Vec3) -> bool,
        now: Micros,
    ) -> R<LetOut> {
        let Some(&key) = self.by_body.get(&body) else {
            return Ok(LetOut::Rises);
        };
        let Some(Hold {
            stance,
            state: State::Seated(driver),
            ..
        }) = self.held.get(&key).copied()
        else {
            return Ok(LetOut::Rises);
        };
        let Some(at) = self.places.get(&seat_of(key)).cloned() else {
            return Ok(LetOut::Rises);
        };
        let Some(build) = c.build(body) else {
            return Ok(LetOut::Rises);
        };
        let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor)) else {
            return Ok(LetOut::Rises);
        };
        if self.can_rise(floors, floor, &at, key.2, stance, body, build)? {
            return Ok(LetOut::Rises);
        }
        // From its own place in the seat (E16), as its rise would start.
        let mut here = at.clone();
        if let Ok(o) = at.facing.rotate(at.spot(key.2)) {
            here.point.x += o.x;
            here.point.z += o.z;
        }
        let ground = OnFloor {
            floor,
            floors,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let own = self
            .footprints
            .get(&at.thing)
            .map_or(&[][..], Vec::as_slice);
        let cl = Climb::of(&ground, &here, own, &|_| false, build);
        let frame = Frame {
            node: at.floor,
            slot: None,
        };
        let base = Vec3::new(here.point.x, at.point.y - at.place.height, here.point.z);
        let placed = |p: Vec3| floor.place_built(body, frame, p, at.facing, build).ok();
        // Within a climb out's bound of its place, as a climb out lands: never carried far over water or its thing.
        let within = |p: Vec3| {
            let (dx, dz) = (i128::from(p.x - base.x), i128::from(p.z - base.z));
            dx * dx + dz * dz <= i128::from(CLIMB_BOUND) * i128::from(CLIMB_BOUND)
        };
        let out = floor
            .nearest_within(base, CLIMB_BOUND, &|p| {
                within(p)
                    && !floors.sealed(at.floor, p, build)
                    && placed(p)
                        .is_some_and(|m| !taken(m.pose.position) && cl.way_out(m.pose.position))
            })
            .and_then(|(_, p)| placed(p));
        let held = |why: String| {
            Ok(LetOut::Held(Refusal {
                name: NO_WAY_OUT,
                detail: format!("{}: {why}; held there", show(at.thing)),
            }))
        };
        let (Some(to), Some(d)) = (out, driver) else {
            return held(format!(
                "no rise, no climb out and no straight way out to its floor within {CLIMB_BOUND} µm of {}'s place",
                show(body)
            ));
        };
        let mut from = to;
        from.pose.position = here.point;
        let track = step_down_track(
            at.floor,
            here.point,
            cl.first_on(to.pose.position),
            to.pose.position,
        );
        // Nothing is changed unless all of it is: handed out, its seated driver ended and its carry begun, or, should
        // the driver's end or the carry be refused, handed back into its place as the restore left it, still held.
        c.stand(body, d, from, now)?;
        let released = c.release(body, d);
        let carried = match &released {
            Ok(()) => c.carry_out(body, track),
            Err(e) => Err(e.clone()),
        };
        if let Err(e) = carried {
            let back = match released {
                Ok(()) => c.claim(body, &seated_shape())?,
                Err(_) => d,
            };
            hand_in(c, &at, key, body, back, now)?;
            c.set(body, back, Part::Stance(stance))?;
            self.held.insert(
                key,
                Hold {
                    body,
                    stance,
                    state: State::Seated(Some(back)),
                },
            );
            return held(format!(
                "its way out to its floor could not be taken ({}: {})",
                e.name, e.detail
            ));
        }
        self.release_body(body);
        Ok(LetOut::SetDown(to.pose.position))
    }

    /// The place of the slot its pose's frame names that `body`, at `position` in that frame, is held in while away
    /// from that place's spot (#7265): the place a move over moves from until its contact, or the place a seated body
    /// glides to (back from a move over cut, or after a restart). The fact a restart needs to hand it back there, as
    /// its log row keeps it; `None` for a body at its place's spot or in no seat.
    pub fn held_off_spot(&self, body: Id, position: Vec3) -> Option<u32> {
        let key = *self.by_body.get(&body)?;
        match self.held.get(&key)?.state {
            State::Lowering {
                over: Some(left), ..
            } => Some(left.2),
            State::Seated(_) => {
                let at = self.places.get(&seat_of(key))?;
                (at.spot(key.2) != position).then_some(key.2)
            }
            _ => None,
        }
    }

    /// Starts `body` rising from its seat by move `mv` at `now`: the seated driver ends and the rise claims the legs,
    /// holding the stance until contact. `not-seated` when it is in no seat or still on its way down.
    #[allow(clippy::too_many_arguments)]
    pub fn rise(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        body: Id,
        mv: &Move,
        now: Micros,
    ) -> R<Instance> {
        self.rise_near.remove(&body);
        let Some(&key) = self.by_body.get(&body) else {
            return Err(not_seated(None));
        };
        let Some(hold) = self.held.get(&key).copied() else {
            return Err(not_seated(None));
        };
        let driver = match hold.state {
            State::Seated(driver) => driver,
            State::Lowering { .. } => {
                return Err(not_seated(Some(ON_ITS_WAY_DOWN)));
            }
            State::Rising(_) => {
                return Err(not_seated(Some(
                    "you are getting up already; next: wait until you stand, then walk where you like",
                )));
            }
        };
        self.leavable(key.0, now)?;
        self.at_rest(key.0)?;
        // From a seat that moves with its cabin, only at a stop, with time to stand up before it leaves (N14).
        let stop = self
            .stop_now(seat_of(key), None, now, crate::links::boarding::CROSSING)?
            .map(|(p, _)| p.clone());
        // A body moving across the stand point holds the rise in place, seated (P4e R2, main 28 Nov): refused
        // `place-way-crossing`, which the caller holds and asks again the next tick. A still one there is the step
        // off's to pass over (`Slots::stand`). Riders leaving a cabin at its stop step off together.
        if stop.is_none()
            && let Some(at) = self.places.get(&seat_of(key))
            && let Ok(p) = at.stand()
            && let Some(by) = c
                .near()
                .bodies_within(at.floor, [p.x, p.z], crate::controller::LANDING_ROOM)
                .into_iter()
                .map(|(o, _)| o)
                .find(|&o| {
                    o != body
                        && (c.carried(o) || c.input(o).is_some_and(|i| i.velocity != Vec3::ZERO))
                })
        {
            return refuse(
                WAY_CROSSING,
                format!("{}: {} crosses where it stands up", show(key.0), show(by)),
            );
        }
        if let Some(d) = driver {
            c.release(body, d)?;
        }
        match moves.start(c, due, mint, geo, body, mv, key.0, now) {
            Ok(n) => {
                if let Some(d) = moves.driver(n) {
                    c.set(body, d, Part::Stance(hold.stance))?;
                }
                self.set(key, State::Rising(n));
                if let Some(p) = stop {
                    self.rising.insert(key, p);
                }
                Ok(n)
            }
            Err(r) => {
                self.sit_still(c, key);
                Err(r)
            }
        }
    }

    /// Carries `body`, on `at`'s floor's frame at `from` (its place, or a point part-way down its line of holds), down
    /// each hold below it to `to` on the floor at the foot (#7373, [`holds::down_track`]), replacing a restart's own
    /// carry if one is under way; it is on the thing until it lands. The line and its contacts, and where and when it
    /// lands.
    fn climb_down(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        body: Id,
        from: Vec3,
        to: Vec3,
        now: Micros,
    ) -> R<(replica::moves::HoldLine, replica::moves::Landing)> {
        let line = self.hold_points(at);
        let down: Vec<Vec3> = line
            .iter()
            .rev()
            .filter(|h| h.y < from.y - holds::ON_HOLD)
            .copied()
            .collect();
        let track = holds::down_track(at.floor, &down, to);
        let speed = track.speed.max(1);
        let when = move |d: i64| {
            now.saturating_add(
                Micros::try_from(i128::from(d) * 1_000_000 / i128::from(speed))
                    .unwrap_or(Micros::MAX),
            )
        };
        let mut all = vec![from];
        all.extend(down.iter().copied());
        all.push(to);
        let len = all
            .windows(2)
            .map(|w| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                i64::try_from((d(w[0].x, w[1].x) + d(w[0].y, w[1].y) + d(w[0].z, w[1].z)).isqrt())
                    .unwrap_or(i64::MAX)
            })
            .fold(0i64, i64::saturating_add);
        let contacts = holds::contacts(
            at.floor,
            &line,
            &self.grip_points(at),
            at.point,
            from,
            to,
            false,
            true,
            holds::HandReach::of(c.build(body).unwrap_or(STANDARD_BUILD)),
            &c.limbs(body, replica::bodies::Class::Locomotion),
            &c.climbing_hands(body),
            now,
            &when,
        );
        c.recarry(body, track)?;
        // Only bodies still on their way down are kept: one that landed or was moved since is off the line.
        self.on_line
            .retain(|b, (_, f, p)| c.lands_at(*b) == Some((*f, *p)));
        self.on_line.insert(body, (at.thing, at.floor, to));
        Ok((
            contacts,
            replica::moves::Landing {
                at: when(len),
                on: at.floor,
                position: to,
            },
        ))
    }

    /// The place whose line of holds `at` (µm, on floor `node`'s frame) lies on, above the floor (#7373): within
    /// [`holds::ON_LINE`] of the line from its lowest hold up to its place, or below its lowest hold within a body's
    /// step of the way up to it from its stand point. What a restart finds a body on that it killed mid-climb.
    pub fn line_at(&self, node: Id, at: Vec3) -> Option<(Id, u64)> {
        let off = |a: Vec3, b: Vec3, q: Vec3| -> i128 {
            let u = [b.x - a.x, b.y - a.y, b.z - a.z].map(i128::from);
            let v = [q.x - a.x, q.y - a.y, q.z - a.z].map(i128::from);
            let uu = u.iter().map(|x| x * x).sum::<i128>().max(1);
            let t = u
                .iter()
                .zip(&v)
                .map(|(x, y)| x * y)
                .sum::<i128>()
                .clamp(0, uu);
            (0..3)
                .map(|i| (v[i] - u[i] * t / uu).pow(2))
                .sum::<i128>()
                .isqrt()
        };
        self.holds.keys().copied().find(|key| {
            let Some(p) = self.places.get(key).filter(|p| p.floor == node) else {
                return false;
            };
            let base = p.point.y - p.place.height;
            let (Ok(pts), Ok(stand)) = (holds::points(p, &self.holds[key]), p.stand()) else {
                return false;
            };
            if at.y <= base + RESUME_ABOVE {
                return false;
            }
            let mut line = pts.clone();
            line.push(p.point);
            let near = |a: Vec3, b: Vec3, r: i64| off(a, b, at) <= i128::from(r);
            line.windows(2).any(|w| near(w[0], w[1], holds::ON_LINE))
                || (at.y <= pts[0].y
                    && near(
                        Vec3::new(stand.x, base, stand.z),
                        pts[0],
                        STEP_ASIDE_ON_LINE,
                    ))
        })
    }

    /// A restart's body found on a line of holds part-way up or down it (#7373, [`Slots::line_at`]): carried down the
    /// holds below it to its place's stand point on the floor (where it lands, [`rise_point`]'s), in place of the
    /// restart's straight carry, never straight down through the thing ([`OnHolds::Down`]). With its foot taken by
    /// another body or blocked (#7478, [`Slots::foot`]), never brought down through them: held on the line instead
    /// ([`Slots::hold_on_holds`]), by name, until the foot is clear ([`OnHolds::Waits`]). `None` when it is on no line.
    pub fn resume_on_holds(
        &mut self,
        c: &mut Controller,
        floors: &dyn Floors,
        body: Id,
        now: Micros,
    ) -> Option<R<OnHolds>> {
        let p = c.body(body)?.pose;
        let key = self.line_at(p.frame.node, p.position)?;
        let at = self.places.get(&key)?.clone();
        Some(match self.foot(c, floors, &at, body, p.position) {
            Ok(to) => self
                .climb_down(c, &at, body, p.position, to, now)
                .map(|(line, land)| OnHolds::Down(line, land)),
            Err(why) => self
                .hold_on_holds(c, &at, body, p.position, now)
                .map(|(line, on)| OnHolds::Waits(line, on, why)),
        })
    }

    /// Whether `body` is still held where [`Slots::hold_on_holds`] left it (#7478): the world's glide that holds it
    /// there is its own, not one it has begun since.
    pub fn held_on_line(&self, c: &Controller, body: Id) -> bool {
        self.on_line
            .get(&body)
            .is_some_and(|&(_, f, p)| c.lands_at(body) == Some((f, p)))
    }

    /// Whether the foot of the line of holds `body` is on is clear for it to come down to now (#7478): what
    /// [`Slots::resume_on_holds`] would bring it down to. False when it is on no line.
    pub fn foot_clear(&self, c: &Controller, floors: &dyn Floors, body: Id) -> bool {
        let Some(p) = c.body(body).map(|b| b.pose) else {
            return false;
        };
        let Some(at) = self
            .line_at(p.frame.node, p.position)
            .and_then(|key| self.places.get(&key))
        else {
            return false;
        };
        self.foot(c, floors, at, body, p.position).is_ok()
    }

    /// Where `body`, at `from`, stands at the foot of `at`'s line of holds (#7478): its place's rise point
    /// ([`rise_point`]) with no other body standing or landing within the pair's least distance of it, nor of its way
    /// down to it (each hold below it, then across to the rise point; [`Slots::clear_of`]). With none, why by name:
    /// `holds-foot-taken` when only other bodies keep it, else `holds-foot-blocked` (no floor there to stand on: a
    /// thing set down at the foot since).
    fn foot(
        &self,
        c: &Controller,
        floors: &dyn Floors,
        at: &PlaceAt,
        body: Id,
        from: Vec3,
    ) -> Result<Vec3, &'static str> {
        const TAKEN: &str = "holds-foot-taken";
        const BLOCKED: &str = "holds-foot-blocked";
        let build = c.build(body).ok_or(BLOCKED)?;
        let floor = floors
            .for_build(build)
            .and_then(|f| f.get(&at.floor))
            .ok_or(BLOCKED)?;
        let stand = at.stand().map_err(|_| BLOCKED)?;
        let reach = i64::try_from(
            (i128::from(stand.x - from.x).pow(2) + i128::from(stand.z - from.z).pow(2)).isqrt(),
        )
        .unwrap_or(i64::MAX)
        .saturating_add(rise_bound(build));
        let others = Self::others_near(c, at.floor, body, stand, reach);
        let taken = |q: Vec3| !Self::clear_of(&others, q);
        let frame = Frame {
            node: at.floor,
            slot: None,
        };
        // Its way down: each hold below it, then on to where it lands, every 50 mm, each clear of every other body.
        let line = self.hold_points(at);
        let below: Vec<Vec3> = line
            .iter()
            .rev()
            .filter(|h| h.y < from.y - holds::ON_HOLD)
            .copied()
            .collect();
        let way_clear = |to: Vec3| {
            let mut pts = below.clone();
            pts.push(to);
            pts.iter().all(|&h| Self::clear_of(&others, h))
                && pts.windows(2).all(|w| {
                    let (a, b) = (w[0], w[1]);
                    let len = (i128::from(b.x - a.x).pow(2) + i128::from(b.z - a.z).pow(2)).isqrt();
                    let n = i64::try_from(len / 50_000).unwrap_or(0).clamp(1, 1_000);
                    (1..n).all(|i| {
                        let q = Vec3::new(a.x + (b.x - a.x) * i / n, 0, a.z + (b.z - a.z) * i / n);
                        Self::clear_of(&others, q)
                    })
                })
        };
        match rise_point(floor, at, body, build, &taken) {
            Ok(Some(found)) => {
                let to = floor
                    .place_built(body, frame, found, at.facing, build)
                    .map(|m| m.pose.position)
                    .map_err(|_| BLOCKED)?;
                if way_clear(to) { Ok(to) } else { Err(TAKEN) }
            }
            _ if matches!(rise_point(floor, at, body, build, &|_| false), Ok(Some(_))) => {
                Err(TAKEN)
            }
            _ => Err(BLOCKED),
        }
    }

    /// Holds `body`, at `from` on `at`'s line of holds, while its foot is taken or blocked (#7478): on the lowest point
    /// of the line (each hold, then the place while no body holds it) that every other body on the floor stands its
    /// own room from ([`Slots::clear_of`]), else on the lowest hold. Glided along the line to it, through each hold
    /// between, at the climb's pace, never off the line, and left there, the world's, until
    /// [`Slots::resume_on_holds`] brings it down; the thing is in use meanwhile. The line and its contacts
    /// ([`holds::holding`]), and the point it is held at.
    fn hold_on_holds(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        body: Id,
        from: Vec3,
        now: Micros,
    ) -> R<(replica::moves::HoldLine, Vec3)> {
        let line = self.hold_points(at);
        if line.is_empty() {
            return refuse("place-has-no-holds", replica::world_model::show(at.thing));
        }
        let place_free = self.holders_in(at.thing, at.place.slot).is_empty();
        let mut all = line.clone();
        all.push(at.point);
        let reach = all
            .iter()
            .map(|q| {
                i64::try_from(
                    (i128::from(q.x - from.x).pow(2) + i128::from(q.z - from.z).pow(2)).isqrt(),
                )
                .unwrap_or(i64::MAX)
            })
            .max()
            .unwrap_or(0);
        let others = Self::others_near(c, at.floor, body, from, reach);
        // With no point of the line clear, it holds where it is: never moved nearer another body.
        let k = (0..all.len())
            .filter(|&j| j < line.len() || place_free)
            .find(|&j| Self::clear_of(&others, all[j]));
        let to = k.map_or(from, |k| all[k]);
        let (lo, hi) = (from.y.min(to.y), from.y.max(to.y));
        let mut via: Vec<Vec3> = line
            .iter()
            .enumerate()
            .filter(|&(j, h)| {
                Some(j) != k && h.y > lo + holds::ON_HOLD && h.y < hi - holds::ON_HOLD
            })
            .map(|(_, h)| *h)
            .collect();
        if to.y < from.y {
            via.reverse();
        }
        let mut pts = vec![from];
        pts.extend(via.iter().copied());
        pts.push(to);
        let by = now.saturating_add(holds::up_time(&pts));
        let len = pts
            .windows(2)
            .map(|w| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                i64::try_from((d(w[0].x, w[1].x) + d(w[0].y, w[1].y) + d(w[0].z, w[1].z)).isqrt())
                    .unwrap_or(i64::MAX)
            })
            .fold(0i64, i64::saturating_add);
        let when = move |d: i64| holds::eased_time(len, now, by, d);
        let contacts = holds::holding(
            at.floor,
            &line,
            &self.grip_points(at),
            at.point,
            from,
            k,
            holds::HandReach::of(c.build(body).unwrap_or(STANDARD_BUILD)),
            &c.limbs(body, replica::bodies::Class::Locomotion),
            &c.climbing_hands(body),
            now,
            &when,
        );
        c.reglide(
            body,
            crate::controller::Glide {
                to,
                from_at: now,
                by,
                land: None,
            },
            via,
        )?;
        self.on_line
            .retain(|b, (_, f, p)| c.lands_at(*b) == Some((*f, *p)));
        self.on_line.insert(body, (at.thing, at.floor, to));
        Ok((contacts, to))
    }

    /// The bodies but `body` on floor `node`, standing or landing, within `r` µm of `p` across the floor, each with
    /// the least distance the pair keeps (`Size::apart_mm`), µm (#7478): gathered once for every point a check tries.
    fn others_near(c: &Controller, node: Id, body: Id, p: Vec3, r: i64) -> Vec<([i64; 2], i64)> {
        let size = c.build(body).map_or(Size::Standard, |b| b.size);
        let apart = |o: Id| size.apart_mm(c.build(o).map_or(Size::Standard, |b| b.size)) * 1000;
        let r = r + size.apart_mm(Size::Giant) * 1000;
        let near = |q: Vec3| {
            i128::from(q.x - p.x).pow(2) + i128::from(q.z - p.z).pow(2) <= i128::from(r).pow(2)
        };
        let mut out: Vec<([i64; 2], i64)> = c
            .near()
            .bodies_within(node, [p.x, p.z], r)
            .iter()
            .filter(|&&(o, _)| o != body)
            .filter_map(|&(o, _)| {
                c.body(o)
                    .map(|b| ([b.pose.position.x, b.pose.position.z], apart(o)))
            })
            .collect();
        out.extend(
            c.landings()
                .filter(|&(o, n, q)| o != body && n == node && near(q))
                .map(|(o, _, q)| ([q.x, q.z], apart(o))),
        );
        out
    }

    /// Whether `p` is at least each of `others`' least distance from it across the floor ([`Slots::others_near`]).
    fn clear_of(others: &[([i64; 2], i64)], p: Vec3) -> bool {
        others.iter().all(|&(q, apart)| {
            i128::from(q[0] - p.x).pow(2) + i128::from(q[1] - p.z).pow(2)
                >= i128::from(apart).pow(2)
        })
    }

    /// A climb up `holds` into place `spot` of seat `at` (#7373): the way from where `body` stands through each hold's
    /// point to the place, on the place's floor's frame, and the place's point. None when the place has no holds or
    /// the body is not on that floor's frame (it is handed in at contact as before).
    fn hold_climb(
        c: &Controller,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        holds: &[Vec3],
    ) -> R<Option<(Vec<Vec3>, Vec3)>> {
        let Some(p) = c.body(body).map(|b| b.pose) else {
            return Ok(None);
        };
        if holds.is_empty() || p.frame.node != at.floor {
            return Ok(None);
        }
        let d = at.facing.rotate(at.spot(spot)).map_err(|e| Refusal {
            name: e.name(),
            detail: "a place".into(),
        })?;
        let to = Vec3::new(at.point.x + d.x, at.point.y + d.y, at.point.z + d.z);
        let mut pts = vec![p.position];
        pts.extend(holds::points(at, holds)?);
        pts.push(to);
        Ok(Some((pts, to)))
    }

    /// The glide of a climb up a line of holds (#7373, [`Slots::hold_climb`]): from where the body stands through each
    /// hold to its place `to`, arriving at the move's contact, and the line and its contacts written on the move's
    /// record. Where it began.
    #[allow(clippy::too_many_arguments)]
    fn climb_on(
        &self,
        c: &mut Controller,
        moves: &mut Moves,
        at: &PlaceAt,
        r: &Request,
        pts: &[Vec3],
        to: Vec3,
        instance: Instance,
        now: Micros,
    ) -> Option<Vec3> {
        let by = *moves.record(instance)?.ends.first()?;
        let from = pts[0];
        let via = pts[1..pts.len() - 1].to_vec();
        let g = crate::controller::Glide {
            to,
            from_at: now,
            by,
            land: None,
        };
        c.glide_along(r.body, g, via.clone()).ok()?;
        let len = pts
            .windows(2)
            .map(|w| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                i64::try_from((d(w[0].x, w[1].x) + d(w[0].y, w[1].y) + d(w[0].z, w[1].z)).isqrt())
                    .unwrap_or(i64::MAX)
            })
            .fold(0i64, i64::saturating_add);
        let line = holds::contacts(
            at.floor,
            &via,
            &self.grip_points(at),
            to,
            from,
            to,
            true,
            r.stance == Stance::Stand,
            holds::HandReach::of(c.build(r.body).unwrap_or(STANDARD_BUILD)),
            &c.limbs(r.body, replica::bodies::Class::Locomotion),
            &c.climbing_hands(r.body),
            now,
            &|d| holds::eased_time(len, now, by, d),
        );
        moves.hold_line(instance, line);
        Some(from)
    }

    /// The height at which `body` has its feet in place `spot` of seat `at` in `stance` ([`feet_below`]), and its own, on
    /// the floor's frame, when the two are more than [`RESUME_ABOVE`] apart: a raised standing place (#5695), a seat in a
    /// boat below its jetty or on something high (#11089). It goes up or down to it with its glide. None for a place
    /// level with it, as a chair on its floor is, or a body off the floor's frame.
    fn raised(
        c: &Controller,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        stance: Stance,
    ) -> Option<(i64, i64)> {
        let p = c.body(body)?.pose;
        if p.frame.node != at.floor {
            return None;
        }
        let off = at.facing.rotate(at.spot(spot)).ok()?.y;
        let top = at.point.y + off - feet_below(at, stance, c.build(body)?);
        ((top - p.position.y).abs() > RESUME_ABOVE).then_some((top, p.position.y))
    }

    /// A sit's glide onto its seat over its start-up (P4d D2): from where `body` stands to its place `spot` in seat
    /// `at` on the floor's frame (its own height kept where the place is level with it), arriving at the move's contact.
    /// None, and no glide (it is handed over at contact as before), when it does not stand on the seat's floor, the way from the seat to it is
    /// no way in ([`Climb::way_in`]), or it is nearer than [`STEP_OFF_MIN`]. Where it began.
    /// A place above or below ([`Slots::raised`], `rise` its height) is glided up or down to as well, the start-up
    /// lasting at least [`climb_glide`] (#5695, #11089); where it would be no glide, it glides in height only, and the
    /// hand-in at contact moves it the rest of the way as before. Never down where it stands with its place somewhere
    /// else: that would be into its floor. Down from a deck it goes by its rim (`via`, [`Slots::bend`]).
    #[allow(clippy::too_many_arguments)]
    fn glide_on(
        &self,
        c: &mut Controller,
        moves: &Moves,
        floors: &dyn crate::mover::Floors,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        rise: Option<(i64, i64)>,
        via: Vec<Vec3>,
        instance: Instance,
        now: Micros,
    ) -> Option<Vec3> {
        let p = c.body(body)?.pose;
        let by = *moves.record(instance)?.ends.first()?;
        // In height only, where it is: the way to its place is too short or no way out (#5695).
        let up = |c: &mut Controller, over: bool| {
            let (top, _) = rise.filter(|&(top, own)| over || top > own)?;
            let g = crate::controller::Glide {
                to: Vec3::new(p.position.x, top, p.position.z),
                from_at: now,
                by,
                land: None,
            };
            c.glide(body, g).ok()?;
            Some(p.position)
        };
        let build = c.build(body)?;
        let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor)) else {
            return up(c, false);
        };
        if p.frame.node != at.floor {
            return None;
        }
        let d = at.facing.rotate(at.spot(spot)).ok()?;
        let y = rise.map_or(p.position.y, |(top, _)| top);
        let here = Vec3::new(at.point.x + d.x, y, at.point.z + d.z);
        let (dx, dz) = (
            i128::from(p.position.x - here.x),
            i128::from(p.position.z - here.z),
        );
        if (dx * dx + dz * dz).isqrt() < i128::from(STEP_OFF_MIN) {
            return up(c, true);
        }
        let own = self
            .footprints
            .get(&at.thing)
            .map_or(&[][..], Vec::as_slice);
        let ground = OnFloor {
            floor,
            floors,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let clear = Climb {
            ground: &ground,
            own,
            taken: &|_| false,
            from: Vec3::new(here.x, 0, here.z),
            base: at.point.y + d.y - at.place.height,
            build,
        };
        if !clear.way_in(p.position) {
            return up(c, false);
        }
        let g = crate::controller::Glide {
            to: here,
            from_at: now,
            by,
            land: None,
        };
        c.glide_over(body, g, via).ok()?;
        Some(p.position)
    }

    /// Where `body` stands, and its way from there into place `spot` of seat `at`, its feet at `top` there (over the rim of
    /// its floor, down and to the seat, [`rim`], #11089). None for a way that is straight.
    fn bend(
        &self,
        c: &Controller,
        floors: &dyn crate::mover::Floors,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        top: i64,
    ) -> Option<(Vec3, Vec<Vec3>)> {
        let (p, build) = (c.body(body)?.pose, c.build(body)?);
        let floor = floors.for_build(build)?.get(&at.floor)?;
        let d = at.facing.rotate(at.spot(spot)).ok()?;
        let foot = Vec3::new(at.point.x + d.x, top, at.point.z + d.z);
        let ground = OnFloor {
            floor,
            floors,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let clear = Climb {
            ground: &ground,
            own: self
                .footprints
                .get(&at.thing)
                .map_or(&[][..], Vec::as_slice),
            taken: &|_| false,
            from: Vec3::new(foot.x, 0, foot.z),
            base: at.point.y + d.y - at.place.height,
            build,
        };
        let mut line = rim(&clear, foot, p.position);
        if line.is_empty() {
            return None;
        }
        line.push(foot);
        Some((p.position, line))
    }

    /// A sit cut before contact (P4d D2) glides its body back from where it is to `from`, where its glide onto the
    /// seat began, over as long as it had glided (at least a tick, at least a walk's pace at its fastest over the
    /// straight line back, #9082, and for a body part-way up to a raised standing place at least [`climb_glide`] of its
    /// way down, #5695), and stands it on the seat's floor.
    #[allow(clippy::too_many_arguments)]
    fn glide_back(
        c: &mut Controller,
        at: &PlaceAt,
        body: Id,
        from: Option<Vec3>,
        start: Micros,
        now: Micros,
        line: &[Vec3],
    ) {
        let Some(p) = from else {
            return;
        };
        let here = c.body(body).map(|b| b.pose.position);
        let down = here.map_or(0, |q| (q.y - p.y).abs());
        // Part-way up a line of holds (#7373), it climbs back down through the holds below it, never straight across.
        // Below a deck, by the rim it came down over ([`rim`], #11089).
        let via: Vec<Vec3> = here.map_or_else(Vec::new, |q| match line {
            [] => c
                .glide_via(body)
                .iter()
                .filter(|h| h.y > q.y || (h.y == q.y && h.y < p.y))
                .rev()
                .copied()
                .collect(),
            _ => line.iter().rev().filter(|h| h.y < q.y).copied().collect(),
        });
        // #9082: and across its floor at a walk at its fastest, by the straight line it has left to go back, in whole
        // ticks, as the glide on's start-up is paced (#9035): timed only by how long it had glided, an eased glide cut
        // three quarters through went back at 1.125 times its own peak, over a walk.
        let across = here.map_or(0, |q| {
            (walk_glide_time(plan_between(q, p)).saturating_add(TICK - 1) / TICK)
                .saturating_mul(TICK)
        });
        let mut least = climb_glide(down).max(TICK).max(across);
        if let Some(q) = here
            && line.is_empty()
            && !via.is_empty()
        {
            let line: Vec<Vec3> = via.iter().copied().chain([p]).collect();
            least = least.max(line_glide(q, &line));
        } else if let Some(q) = here
            && !via.is_empty()
        {
            let pts: Vec<Vec3> = std::iter::once(q)
                .chain(via.iter().copied())
                .chain(std::iter::once(p))
                .collect();
            least = least.max(holds::up_time(&pts));
        }
        let g = crate::controller::Glide {
            to: p,
            from_at: now,
            by: now.saturating_add(now.saturating_sub(start).max(least)),
            land: Some(at.floor),
        };
        let _ = match line {
            [] => c.glide_over(body, g, via),
            _ => c.glide_along(body, g, via),
        };
    }

    /// The points of `at`'s place's line of holds on its floor's frame (#7373); empty when it has none.
    fn hold_points(&self, at: &PlaceAt) -> Vec<Vec3> {
        holds::points(at, self.holds_of(at.thing, at.place.slot)).unwrap_or_default()
    }

    /// The points of `at`'s place's line's grips on its floor's frame (#7525); empty when it has none.
    fn grip_points(&self, at: &PlaceAt) -> Vec<Vec3> {
        holds::points(at, self.grips_of(at.thing, at.place.slot)).unwrap_or_default()
    }

    fn set(&mut self, key: Spot, state: State) {
        if let Some(h) = self.held.get_mut(&key) {
            h.state = state;
        }
    }

    fn release(&mut self, key: Spot) {
        self.rising.remove(&key);
        if let Some(h) = self.held.remove(&key) {
            self.by_body.remove(&h.body);
            self.changed.push(key.0);
        }
    }

    /// `r.body`, seated at `from`, moves over to place `spot` of seat `at`, another slot of the same thing (#7265): its
    /// seated driver ends and the sit (or lie) move starts and claims the legs. The world glides the body, in the frame
    /// of the place it sits in, to the place it takes, over the sit's start-up and at a walk's pace at most
    /// ([`step_off_time`]); at the sit's contact it is handed from that slot to the new one, where it has arrived
    /// ([`Slots::fire`]), and the place it left is given back. Until then that place stays its own (`over`), as the
    /// world's tree has it: a restart in between seats it there again, its pose agreeing. It never stands up, never
    /// touches a floor and never appears anywhere. The sit is measured from the place it takes. A place farther than
    /// [`CLIMB_BOUND`] from the one it sits in, or on another floor, is refused `out-of-reach`: a step over, never a
    /// walk. A way over that passes a body (seated or standing) or anything but the thing's own boxes is refused as a
    /// sit's way is (`place-way-taken`, or `place-way-crossing` while that body moves). Cut before contact, it glides
    /// back to the place it left and is seated there ([`Slots::back_over`]), or is handed onto the floor from there
    /// when another claim took its legs. Refused, it stays seated where it was.
    #[allow(clippy::too_many_arguments)]
    fn move_over(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        floors: &dyn crate::mover::Floors,
        r: &Request,
        at: &PlaceAt,
        from: Spot,
        spot: u32,
        now: Micros,
    ) -> R<Instance> {
        let offset = |e: replica::pose::PoseRefusal| Refusal {
            name: e.name(),
            detail: "a place's offset".into(),
        };
        // Where it sits and where it goes, on the seats' floor's frame, height and all.
        let Some(left) = self.places.get(&seat_of(from)).cloned() else {
            return refuse(
                "place-unknown",
                format!(
                    "the place of {} you are in is not known to the world any more, so you cannot be moved from it to another; \
                     asking again does not help",
                    show(r.thing)
                ),
            );
        };
        let here = left
            .point
            .plus(left.facing.rotate(left.spot(from.2)).map_err(offset)?)
            .map_err(offset)?;
        let there = at
            .point
            .plus(at.facing.rotate(at.spot(spot)).map_err(offset)?)
            .map_err(offset)?;
        let (dx, dy, dz) = (
            i128::from(here.x - there.x),
            i128::from(here.y - there.y),
            i128::from(here.z - there.z),
        );
        let far = i64::try_from((dx * dx + dy * dy + dz * dz).isqrt()).unwrap_or(i64::MAX);
        if left.floor != at.floor {
            return refuse(
                "out-of-reach",
                format!(
                    "{} slot {}: on another floor than the place it sits in; next: rise, walk there, then ask again",
                    show(r.thing),
                    at.place.slot,
                ),
            );
        }
        if far > CLIMB_BOUND {
            // Said in metres to a tenth, rounded up, so it never reads as within the step.
            let tenths = far.saturating_add(99_999) / 100_000;
            return refuse(
                "out-of-reach",
                format!(
                    "{} slot {}: {}.{} m from the place it sits in, and a step over reaches {} m; next: rise, walk \
                     there, then ask again",
                    show(r.thing),
                    at.place.slot,
                    tenths / 10,
                    tenths % 10,
                    CLIMB_BOUND / 1_000_000,
                ),
            );
        }
        // Its way over passes through nobody and nothing but its own thing: no body, seated or standing, within a
        // body's room of the line, and every point of it on open floor, over water or over the thing's own boxes.
        if let Some(w) = self.in_the_way(c, at.floor, [here.x, here.z], [there.x, there.z], r.body)
        {
            return Err(way_refusal(r.thing, w));
        }
        let build = c.build(r.body).ok_or_else(|| Refusal {
            name: "body-missing",
            detail: show(r.body),
        })?;
        let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor)) else {
            return refuse("no-surface", show(at.floor));
        };
        let own = self
            .footprints
            .get(&at.thing)
            .map_or(&[][..], Vec::as_slice);
        let ground = OnFloor {
            floor,
            floors,
            body: r.body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let way = Climb {
            ground: &ground,
            own,
            taken: &|_| false,
            from: Vec3::new(here.x, 0, here.z),
            base: there.y - at.place.height,
            build,
        };
        if !way.way_over(Vec3::new(there.x, 0, there.z)) {
            return refuse(
                "place-way-taken",
                format!(
                    "{} slot {}: something other than {} stands between the place it sits in and the place it \
                     takes; next: rise, walk there, then ask again",
                    show(r.thing),
                    at.place.slot,
                    show(r.thing)
                ),
            );
        }
        // In the frame of the place it sits in: where it glides to, the place it takes. It stays in that frame, as
        // the world's tree has it, until the sit's contact hands it over there.
        let to = left
            .facing
            .unrotate(there.minus(left.point).map_err(offset)?)
            .map_err(offset)?;
        // A step of metres is walked (#6823): the start-up lasts at least that long, in whole ticks, so its contact is
        // a tick's (#9035).
        let least = whole_ticks(step_off_time(far));
        let paced =
            r.mv.phases
                .first()
                .is_some_and(|p| p.length < least)
                .then(|| {
                    let mut mv = r.mv.clone();
                    mv.phases[0].length = least;
                    mv
                });
        let mv = paced.as_ref().unwrap_or(r.mv);
        if let Some(Hold {
            state: State::Seated(Some(d)),
            ..
        }) = self.held.get(&from).copied()
        {
            c.release(r.body, d)?;
        }
        // The sit is made in the place it takes: its reach to that seat is measured from there.
        let geo = Over {
            geo,
            body: r.body,
            thing: r.thing,
            point: &mv.contact,
        };
        let instance = match moves.start(c, due, mint, &geo, r.body, mv, r.thing, now) {
            Ok(n) => n,
            Err(e) => {
                self.sit_still(c, from);
                return Err(e);
            }
        };
        let key = (r.thing, at.place.slot, spot);
        let d = moves.driver(instance).unwrap_or(0);
        let by = moves
            .record(instance)
            .and_then(|m| m.ends.first().copied())
            .unwrap_or(now);
        let glided = c.set(r.body, d, Part::Stance(r.stance)).and_then(|()| {
            c.glide(
                r.body,
                crate::controller::Glide {
                    to,
                    from_at: now,
                    by,
                    land: None,
                },
            )
        });
        if let Err(e) = glided {
            moves.cancel(c, due, instance, now, lit(e.name));
            self.sit_still(c, from);
            return Err(e);
        }
        // The place it leaves stays its own until contact: its legs are the sit's now.
        self.set(from, State::Seated(None));
        self.held.insert(
            key,
            Hold {
                body: r.body,
                stance: r.stance,
                state: State::Lowering {
                    instance,
                    in_slot: false,
                    from: None,
                    over: Some(from),
                },
            },
        );
        self.by_body.insert(r.body, key);
        self.changed.push(key.0);
        Ok(instance)
    }

    /// The first body other than `body` within [`crate::controller::LANDING_ROOM`] of the line from `a` to `b` (x and z,
    /// µm, on `floor`'s frame), standing on that floor or held in a seat there (where it is in its slot's frame: at
    /// its place, or on its way for a body moving over, #7292), and whether it moves: what a move over between two
    /// places of a thing would pass through (#7265).
    fn in_the_way(
        &self,
        c: &Controller,
        floor: Id,
        a: [i64; 2],
        b: [i64; 2],
        body: Id,
    ) -> Option<(Id, bool)> {
        let on = Frame {
            node: floor,
            slot: None,
        };
        let (ux, uz) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
        let len2 = ux * ux + uz * uz;
        let len = i64::try_from(len2.isqrt()).unwrap_or(i64::MAX);
        let mid = [a[0] + (b[0] - a[0]) / 2, a[1] + (b[1] - a[1]) / 2];
        let room = i128::from(crate::controller::LANDING_ROOM);
        c.near()
            .bodies_within(floor, mid, crate::controller::LANDING_ROOM + len / 2 + 1)
            .into_iter()
            .map(|(o, _)| o)
            .filter(|&o| o != body)
            .filter_map(|o| match self.by_body.get(&o) {
                // Where it is (#7292): its pose in the frame of the slot it is in, which a body moving over glides
                // in until contact; else its place's spot.
                Some(&k) => {
                    let here = c.body(o).and_then(|b| {
                        let q = b.pose;
                        Some((self.places.get(&(q.frame.node, q.frame.slot?))?, q.position))
                    });
                    let (p, at) = match here {
                        Some(h) => h,
                        None => {
                            let p = self.places.get(&seat_of(k))?;
                            (p, p.spot(k.2))
                        }
                    };
                    let d = p.facing.rotate(at).ok()?;
                    Some((o, [p.point.x + d.x, p.point.z + d.z]))
                }
                None => {
                    let q = c.body(o)?.pose;
                    (q.frame == on).then_some((o, [q.position.x, q.position.z]))
                }
            })
            .filter(|(_, q)| {
                let (wx, wz) = (i128::from(q[0] - a[0]), i128::from(q[1] - a[1]));
                let t = (wx * ux + wz * uz).clamp(0, len2.max(1));
                let (ex, ez) = if len2 == 0 {
                    (wx, wz)
                } else {
                    (wx - ux * t / len2, wz - uz * t / len2)
                };
                ex * ex + ez * ez < room * room
            })
            .map(|(o, _)| {
                let moving = c.carried(o) || c.input(o).is_some_and(|i| i.velocity != Vec3::ZERO);
                (o, moving)
            })
            .min_by_key(|&(o, moving)| (moving, o))
    }

    /// The seat `body` sits in with its sit finished (not lowering, not rising), unless that seat moves with its cabin
    /// (N14): the place it may move over from to another of the same thing (#7265).
    pub fn seated_in(&self, body: Id) -> Option<(Id, u64)> {
        let key = *self.by_body.get(&body)?;
        let seated = matches!(self.held.get(&key)?.state, State::Seated(_));
        (seated && !self.runs.contains_key(&seat_of(key))).then_some(seat_of(key))
    }

    /// A move over from `left` to `key` that ends before its contact (#7265): the place it was moving to is given
    /// back, the body is held at `left` again, seated with no timer if it can be, and glides back to its place there
    /// in that frame, which it never left.
    fn back_over(&mut self, c: &mut Controller, key: Spot, left: Spot, now: Micros) {
        let Some(h) = self.held.remove(&key) else {
            return;
        };
        self.changed.push(key.0);
        self.by_body.insert(h.body, left);
        self.sit_still(c, left);
        if let Some(at) = self.places.get(&seat_of(left)) {
            let to = at.spot(left.2);
            let far = c
                .body(h.body)
                .map_or(0, |b| plan_between(b.pose.position, to));
            let _ = c.glide(
                h.body,
                crate::controller::Glide {
                    to,
                    from_at: now,
                    by: now + step_off_time(far),
                    land: None,
                },
            );
        }
    }

    /// The body stays in the slot with no move: a driver with no timer holds its legs and its stance, if it can.
    fn sit_still(&mut self, c: &mut Controller, key: Spot) {
        let Some(h) = self.held.get(&key).copied() else {
            return;
        };
        let d = c.claim(h.body, &seated_shape()).ok();
        if let Some(d) = d {
            let _ = c.set(h.body, d, Part::Stance(h.stance));
        }
        self.set(key, State::Seated(d));
    }

    /// A body left in its slot while another driver holds its legs (a walk claimed them and cancelled the sit after
    /// contact, or the rise before it) would be stuck: a tick never steps a body in a slot. So it is handed back onto
    /// the floor at the stand point under that driver, standing, and the seat is released.
    fn give_way(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        key: Spot,
        now: Micros,
    ) -> Option<R<HandOff>> {
        let h = self.held.get(&key).copied()?;
        if h.state != State::Seated(None) {
            return None;
        }
        // A seat away from a stop carries its rider on (N14); at a stop the body is set down at that stop's stand point.
        let stop = self
            .stop_now(seat_of(key), None, now, 0)
            .ok()?
            .map(|(p, _)| p.clone());
        let at = stop.as_ref().unwrap_or(at);
        let claims = c.claims(h.body)?;
        let leg = claims
            .family()
            .resources
            .iter()
            .find(|r| r.class == Class::Locomotion)?;
        let d = claims.holder(&leg.name)?;
        let handed = self.stand(c, at, floors, h.body, d, now, false);
        if handed.is_ok() {
            let _ = c.set(h.body, d, Part::Stance(Stance::Stand));
            self.release(key);
        }
        Some(handed)
    }

    /// Runs a due timer through [`Moves::fire`], then does what it means for a seat: at a sit's contact the body is
    /// handed into the slot, at a rise's onto the floor where it sat (its surface in `floors`) and carried to the stand
    /// point over [`step_off_time`] ([`Controller::glide`]), and the seat is released; a sit done leaves it seated; a sit cancelled before contact releases the seat. Returns what the move
    /// did and the hand-off made, or why it could not be (the move is then cancelled by that name: a rise's body stays
    /// seated, a sit's seat is released).
    #[allow(clippy::too_many_arguments)]
    pub fn fire(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        floors: &dyn crate::mover::Floors,
        t: &Timer,
    ) -> Option<(Fired, Option<R<HandOff>>)> {
        let fired = moves.fire(c, due, mint, geo, t)?;
        let Some(&key) = self.by_body.get(&t.node) else {
            return Some((fired, None));
        };
        let (hold, at) = (
            self.held.get(&key).copied()?,
            match self.rising.get(&key) {
                Some(p) => p.clone(),
                None => self.held_from(c, t.node)?.clone(),
            },
        );
        let instance = match hold.state {
            State::Lowering { instance, .. } | State::Rising(instance) => instance,
            State::Seated(_) => return Some((fired, None)),
        };
        let mine = matches!(fired, Fired::Phase { instance: n, .. } if n == instance)
            || moves.record(instance).is_none();
        if !mine {
            return Some((fired, None));
        }
        let (body, now) = (hold.body, t.due);
        let handed = match (&fired, hold.state) {
            // Moving over from another place of its thing (#7265): handed from that slot to this one where it has
            // glided to, and the place it left given back.
            (
                Fired::Phase { phase: 1, .. },
                State::Lowering {
                    over: Some(left), ..
                },
            ) => {
                let d = moves.driver(instance).unwrap_or(0);
                let h = at.turn(key.2).and_then(|turn| {
                    c.slot_over(
                        body,
                        d,
                        Frame {
                            node: key.0,
                            slot: Some(key.1),
                        },
                        at.spot(key.2),
                        turn,
                        now,
                    )
                });
                match &h {
                    Ok(_) => {
                        if let Ok(o) = at.facing.rotate(at.spot(key.2)) {
                            mark_held(c, &at, key.2, body, o);
                        }
                        self.held.remove(&left);
                        self.changed.push(left.0);
                        self.set(
                            key,
                            State::Lowering {
                                instance,
                                in_slot: true,
                                from: None,
                                over: None,
                            },
                        );
                    }
                    Err(r) => {
                        moves.cancel(c, due, instance, now, lit(r.name));
                        self.back_over(c, key, left, now);
                    }
                }
                Some(h)
            }
            (Fired::Phase { phase: 1, .. }, State::Lowering { .. }) => {
                let d = moves.driver(instance).unwrap_or(0);
                let h = hand_in(c, &at, key, body, d, now)
                    .and_then(|h| c.set(body, d, Part::Stance(hold.stance)).map(|()| h));
                match &h {
                    Ok(_) => self.set(
                        key,
                        State::Lowering {
                            instance,
                            in_slot: true,
                            from: None,
                            over: None,
                        },
                    ),
                    // Refused into the slot (E11c review): the sit ends by that name and the seat is given back, so
                    // no seat is held by a body that never got into it; it glides back to where it began.
                    Err(r) => {
                        let start = moves.record(instance).map_or(now, |r| r.start);
                        moves.cancel(c, due, instance, now, lit(r.name));
                        self.release(key);
                        if let State::Lowering { from, .. } = hold.state {
                            let line = self.hold_points(&at);
                            Self::glide_back(c, &at, body, from, start, now, &line);
                        }
                    }
                }
                Some(h)
            }
            (Fired::Phase { phase: 1, .. }, State::Rising(_)) => {
                let d = moves.driver(instance).unwrap_or(0);
                let h = self.stand(c, &at, floors, body, d, now, true);
                match &h {
                    Ok(_) => {
                        self.rise_near.remove(&body);
                        let _ = c.set(body, d, Part::Stance(Stance::Stand));
                        self.release(key);
                        // A climb down a line of holds (#7373): its record carries the line, its contacts and where and
                        // when it lands at the foot.
                        if let Some((line, land)) = self.down.remove(&body) {
                            moves.land(instance, land);
                            moves.hold_line(instance, line);
                        }
                        // A step off the seat: its record says where and when it lands (#6951).
                        if let (Some(by), Some((on, position))) =
                            (c.glide_ends(body), c.lands_at(body))
                        {
                            moves.land(
                                instance,
                                replica::moves::Landing {
                                    at: by,
                                    on,
                                    position,
                                },
                            );
                        }
                    }
                    Err(r) => {
                        moves.cancel(c, due, instance, now, lit(r.name));
                        self.sit_still(c, key);
                    }
                }
                Some(h)
            }
            (Fired::Done(_), State::Lowering { .. }) => {
                self.sit_still(c, key);
                None
            }
            (Fired::Cancelled(r), state) => {
                self.cancelled(c, &at, floors, key, state, r.start, now)
            }
            _ => None,
        };
        // A body whose legs another claim took is handed out of its place down its line of holds (#7373,
        // [`Slots::give_way`]): the cancelled record, which the world writes again, carries the line and its landing.
        let mut fired = fired;
        if let Fired::Cancelled(r) = &mut fired
            && let Some((line, land)) = self.down.remove(&body)
        {
            r.holds = Some(line);
            r.land = Some(land);
        }
        Some((fired, handed))
    }

    /// Cancels `instance`, `body`'s sit, lie or rise under way, as `how` (its form run ended: a leave, a deadline,
    /// E11b), and does for the seat what [`Slots::fire`] does for a move cancelled under it: a sit not yet in the slot
    /// releases the seat; a body in the slot is left seated (handed onto the floor at the stand point when another
    /// driver holds its legs). Whether the body holds the seat after; `None`, and nothing cancelled, when `instance`
    /// is not `body`'s seat move.
    #[allow(clippy::too_many_arguments)]
    pub fn cancel(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        moves: &mut Moves,
        floors: &dyn crate::mover::Floors,
        body: Id,
        instance: Instance,
        now: Micros,
        how: Name,
    ) -> Option<bool> {
        let key = *self.by_body.get(&body)?;
        let hold = self.held.get(&key).copied()?;
        let (State::Lowering { instance: n, .. } | State::Rising(n)) = hold.state else {
            return None;
        };
        if n != instance {
            return None;
        }
        let at = self.places.get(&seat_of(key))?.clone();
        let start = moves.record(instance).map_or(now, |r| r.start);
        moves.cancel(c, due, instance, now, how);
        let _ = self.cancelled(c, &at, floors, key, hold.state, start, now);
        Some(self.by_body.contains_key(&body))
    }

    /// What a seat move cancelled in `state` leaves: the seat released before contact (the body glided back to where
    /// its glide onto the seat began, the move having started at `start`), else the body seated still.
    #[allow(clippy::too_many_arguments)]
    fn cancelled(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        key: Spot,
        state: State,
        start: Micros,
        now: Micros,
    ) -> Option<R<HandOff>> {
        // A move over cut before contact (#7265): back to the place it left, which it still holds.
        if let State::Lowering {
            in_slot: false,
            over: Some(left),
            ..
        } = state
        {
            self.back_over(c, key, left, now);
            let at = self.places.get(&seat_of(left))?.clone();
            return self.give_way(c, &at, floors, left, now);
        }
        if let State::Lowering {
            in_slot: false,
            from,
            ..
        } = state
        {
            let body = self.held.get(&key).map(|h| h.body);
            self.release(key);
            if let Some(body) = body {
                let line = self.hold_points(at);
                Self::glide_back(c, at, body, from, start, now, &line);
            }
            return None;
        }
        self.sit_still(c, key);
        self.give_way(c, at, floors, key, now)
    }

    /// Hands `body` from its seat `at` onto the floor under `driver`, standing: at the stand point or the first point
    /// out from it ([`rise_point`]); else it climbs out ([`climb_point`], E11d): handed onto the floor's frame at the
    /// seat's point and carried by the world at walking speed in a straight line to the floor, never appearing there
    /// ([`ClimbOut`]). `off-surface` when there is no floor within [`CLIMB_BOUND`] by a way out: the body stays seated.
    /// With `step_off` (a rise's contact), a body rising at the stand point is put on its feet where it sat and glided
    /// there in a straight line over [`step_off_time`], eased ([`Controller::glide`]): standing up is a step off the seat,
    /// never a jump to the stand point. Without it (a claim that took the legs), it stands there at once. A body that
    /// sat (not lay) stands facing the way the seat faces (P4d D5), under `driver`. A body that stood in its slot (a
    /// lectern, a stage, a phone box: #5669) is carried from the slot's point, its height kept, along a way out at
    /// walking speed ([`step_down_track`]), with or without `step_off`; with no way out along its step it climbs out by
    /// the same carry, else stays, refused `off-surface`. It is never set down at the floor's height or at the stand
    /// point at once.
    ///
    /// A rise keeps the two classes' distance apart from the bodies near it where it can (#6718). Where no point by a
    /// way out is that far from every body (a crowd round the seat, all rising at once), it keeps at most two standard
    /// bodies' distance apart, and failing that [`crate::controller::LANDING_ROOM`], never landing on a body: a body
    /// allowed to sit is never kept seated by a crowd's spacing (#7469).
    /// Where another body is what keeps it there (a landing with room for one), the refusal names it and says what to do
    /// next.
    #[allow(clippy::too_many_arguments)]
    fn stand(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        body: Id,
        driver: Driver,
        now: Micros,
        step_off: bool,
    ) -> R<HandOff> {
        self.stand_spaced(c, at, floors, body, driver, now, step_off, false)?
            .ok_or_else(|| Refusal {
                name: "body-missing",
                detail: show(body),
            })
    }

    /// Whether `body`, held standing in a place of a thing, has a way out now by [`Slots::stand`]'s own search (the
    /// stand point, the nearest clear point out, a climb out), asked without moving anything (#7472): its refusal
    /// (`off-surface`, naming a body standing where it would rise) when every exit spot is taken by bodies or solids.
    /// `Ok` for a body held in no place, or seated: their rise is as before.
    pub fn way_out(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        now: Micros,
    ) -> R<()> {
        let Some(&key) = self.by_body.get(&body) else {
            return Ok(());
        };
        let Some(hold) = self.held.get(&key).copied() else {
            return Ok(());
        };
        if hold.stance != Stance::Stand || !matches!(hold.state, State::Seated(_)) {
            return Ok(());
        }
        self.rise_asked(c, floors, body, now)
    }

    /// [`Slots::way_out`] for a body held in a place in any stance (#8000): its rise's refusal as [`Slots::stand`] would
    /// answer it now, nothing moved. `Ok` for a body held in no place.
    pub fn rise_asked(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        now: Micros,
    ) -> R<()> {
        let Some(at) = self
            .by_body
            .get(&body)
            .and_then(|&k| self.places.get(&seat_of(k)))
            .cloned()
        else {
            return Ok(());
        };
        self.stand_spaced(c, &at, floors, body, 0, now, true, true)
            .map(|_| ())
    }

    /// The rise of `body` now under way ends at its stand point, as before #8853, not clear of the place: its run goes
    /// on at the thing it rises from, and measures from the stand point. Until that rise ends or another begins.
    /// With `stays` false it gives the place up after all (its run was left).
    pub fn rise_stays(&mut self, body: Id, stays: bool) {
        if stays {
            self.rise_near.insert(body);
        } else {
            self.rise_near.remove(&body);
        }
    }

    /// How many step lines the last rise tried for a point clear of the place it left (#8853), at most
    /// [`RISE_LINES`]: the rule's cost, for a test or a gauge to read.
    pub fn rise_lines(&self) -> usize {
        self.rise_lines
    }

    /// What `thing` gives the rises of the bodies held in it ([`Around`]).
    pub fn around(&self, thing: Id) -> Around {
        Around {
            own: self.footprints.get(&thing).cloned().unwrap_or_default(),
            places: self.places_of(thing).cloned().collect(),
        }
    }

    /// Where `body`, held in a place with `position` in its slot's frame, would rise from (#8000): what
    /// [`Slots::stand`] raises it by, for a body of `build`; `around` is what its thing gives ([`Slots::around`]), one
    /// for every body held in it. None for a body held in no place.
    pub fn rise_of(
        &self,
        body: Id,
        build: Build,
        position: Vec3,
        around: &mut BTreeMap<Id, std::sync::Arc<Around>>,
    ) -> Option<Rise> {
        let at = self.places.get(&seat_of(*self.by_body.get(&body)?))?;
        let around = around
            .entry(at.thing)
            .or_insert_with(|| std::sync::Arc::new(self.around(at.thing)));
        let around = std::sync::Arc::clone(around);
        Some(self.rise_from(at, body, build, Some(position), around))
    }

    /// Where `body` rises from out of seat `at`.
    fn rise_from(
        &self,
        at: &PlaceAt,
        body: Id,
        build: Build,
        position: Option<Vec3>,
        around: std::sync::Arc<Around>,
    ) -> Rise {
        let moved = |by: Vec3| {
            let mut to = at.clone();
            if let Ok(d) = at.facing.rotate(by) {
                to.point.x += d.x;
                to.point.z += d.z;
            }
            to
        };
        let key = self.by_body.get(&body);
        let stood = key
            .and_then(|k| self.held.get(k))
            .is_some_and(|h| h.stance == Stance::Stand);
        Rise {
            from: match key {
                Some(&(_, _, k)) if stood && at.most() > 1 => moved(at.spot(k)),
                _ => at.clone(),
            },
            here: match position {
                Some(p) if !at.more.is_empty() => moved(Vec3::new(p.x, 0, p.z)),
                _ => at.clone(),
            },
            stood,
            holds: !self.holds_of(at.thing, at.place.slot).is_empty(),
            build,
            around,
        }
    }

    /// [`Slots::stand`]'s search as a crowd relaxes it (#7469): the classes' distance apart first, then at most two
    /// standard bodies' distance, then [`crate::controller::LANDING_ROOM`]. With `ask`, only whether it would hand the
    /// body out (#7472): `Ok(None)` before anything is moved, and its refusal where it would refuse.
    #[allow(clippy::too_many_arguments)]
    fn stand_spaced(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        body: Id,
        driver: Driver,
        now: Micros,
        step_off: bool,
        ask: bool,
    ) -> R<Option<HandOff>> {
        let standard = Size::Standard.apart_mm(Size::Standard) * 1000;
        let mut r = self.stand_keeping(c, at, floors, body, driver, now, step_off, ask, None);
        for most in [standard, crate::controller::LANDING_ROOM] {
            if !matches!(&r, Err(e) if e.name == "off-surface") {
                break;
            }
            r = self.stand_keeping(c, at, floors, body, driver, now, step_off, ask, Some(most));
        }
        r
    }

    /// [`Slots::stand`], keeping the classes' distance apart from the bodies near, at most `most` µm when given
    /// (#7469); with `ask`, only whether it would (#7472).
    #[allow(clippy::too_many_arguments)]
    fn stand_keeping(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        body: Id,
        driver: Driver,
        now: Micros,
        step_off: bool,
        ask: bool,
        most: Option<i64>,
    ) -> R<Option<HandOff>> {
        // A dry run (`ask`) moves and forgets nothing.
        if !ask {
            self.down.remove(&body);
            self.on_line.remove(&body);
        }
        let build = c.build(body).ok_or_else(|| Refusal {
            name: "body-missing",
            detail: show(body),
        })?;
        let all = floors;
        let floors = floors.for_build(build).ok_or_else(|| Refusal {
            name: "body-class-unprepared",
            detail: "no prepared support surfaces".into(),
        })?;
        let Some(floor) = floors.get(&at.floor) else {
            return refuse("no-surface", show(at.floor));
        };
        let frame = Frame {
            node: at.floor,
            slot: None,
        };
        // A step off or a climb out starts from the body's own place in the seat, and a body that stood in a place of
        // several rises from its own place's stand point ([`Rise`]). A body that stood in its slot (a standing slot: its
        // point is where the feet are, #5669) steps off it as a walk would: handed onto the floor's frame at the slot's
        // point, its height kept, and carried by the world to where it stands ([`step_down_track`]), never set down at
        // the floor's height at once, never put at the stand point at once. With no way out it climbs out by the same
        // carry, or stays, refused by name.
        let rise = self.rise_from(
            at,
            body,
            build,
            c.body(body).map(|b| b.pose.position),
            std::sync::Arc::new(self.around(at.thing)),
        );
        let Rise { here, stood, .. } = &rise;
        let stood = *stood;
        // A rise never lands on a body (P4e R2): a point within LANDING_ROOM of one held in a seat is taken, and within
        // the two classes' distance apart ([`Size::apart_mm`], as make-way and a restart's placing keep it, #6718) of
        // one standing on the floor, or of where the world is moving one to (a step off or a climb out begun before it,
        // this tick or earlier: [`Controller::landings`]), for the rise as for the climb out. So is one another stands
        // on within LANDING_ROOM while held standing in this seat (#5883 review: a dancer on its place, in the slot's
        // frame, which the floor's index does not hold).
        let near = c.near();
        let apart = |o: Id| {
            let a = build
                .size
                .apart_mm(c.build(o).map_or(Size::Standard, |b| b.size))
                * 1000;
            most.map_or(a, |m| a.min(m))
        };
        // A climb out lands within CLIMB_BOUND of the body's place in the seat, a rise within its bound of a stand point
        // nearer than that: the bodies a landing keeps its distance from are within this of that place.
        let reach = Size::Giant.apart_mm(build.size) * 1000 + CLIMB_BOUND + rise_bound(build);
        let kept: BTreeMap<Id, i64> = near
            .bodies_within(at.floor, [here.point.x, here.point.z], reach)
            .into_iter()
            .filter(|(o, _)| *o != body)
            .map(|(o, _)| {
                let seated = c.body(o).is_some_and(|m| m.pose.frame.slot.is_some());
                (
                    o,
                    if seated {
                        crate::controller::LANDING_ROOM
                    } else {
                        apart(o)
                    },
                )
            })
            .collect();
        let going: Vec<(Id, Vec3, i64)> = c
            .landings()
            .filter(|(o, node, _)| *o != body && *node == at.floor)
            .map(|(o, _, p)| (o, p, apart(o)))
            .collect();
        let others: Vec<(Id, Vec3)> = self
            .held
            .range((at.thing, at.place.slot, 0)..=(at.thing, at.place.slot, u32::MAX))
            .filter(|(_, h)| h.body != body && h.stance == Stance::Stand)
            .filter_map(|(k, h)| {
                let d = at.facing.rotate(at.spot(k.2)).ok()?;
                Some((h.body, Vec3::new(at.point.x + d.x, 0, at.point.z + d.z)))
            })
            .collect();
        let within = |p: Vec3, q: Vec3, r: i64| {
            let (dx, dz) = (i128::from(p.x - q.x), i128::from(p.z - q.z));
            dx * dx + dz * dz < i128::from(r) * i128::from(r)
        };
        let taken = |p: Vec3| {
            let most = kept.values().copied().max().unwrap_or(0);
            near.bodies_within(at.floor, [p.x, p.z], most)
                .iter()
                .any(|(o, d)| kept.get(o).is_some_and(|r| d < r))
                || going.iter().any(|(_, q, r)| within(p, *q, *r))
                || others
                    .iter()
                    .any(|(_, q)| within(p, *q, crate::controller::LANDING_ROOM))
        };
        // Nor, where it can, in the way into another seat's free place (#6718): within LANDING_ROOM of the line from a
        // place's stand point to a place no one holds, a body standing still refuses a sit there (P4e R1,
        // [`way_taken`]), and one who walked there to sit is left standing beside it. With no point clear of every such
        // way, it lands as before.
        let held = &self.held;
        let ways: Vec<(Vec3, Vec3)> = self
            .places
            .iter()
            .filter(|(k, p)| p.floor == at.floor && **k != (at.thing, at.place.slot))
            .filter(|(_, p)| within(p.point, here.point, reach))
            .flat_map(|((thing, slot), p)| {
                (0..p.most()).filter_map(move |k| {
                    if held.contains_key(&(*thing, *slot, k)) {
                        return None;
                    }
                    let d = p.facing.rotate(p.spot(k)).ok()?;
                    Some((
                        spot_stand(p, k)?,
                        Vec3::new(p.point.x + d.x, 0, p.point.z + d.z),
                    ))
                })
            })
            .collect();
        let in_way = |q: Vec3| near_way(&ways, q);
        let ground = OnFloor {
            floor,
            floors: all,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        // Where it steps off and gives its place up (not a dry run, which changes no answer; not a rise its run follows
        // with more at the same thing, [`Slots::rise_stays`]), it first looks for a point clear of the place it leaves
        // (#8853).
        let lines = std::cell::Cell::new(0);
        // The first choice keeps out of the ways into the places bodies hold too (their own way out, and the way back
        // to each): `in_way` reads only free places, and a point clear of a seated body can still lie on its line.
        let held_ways: Vec<(Vec3, Vec3)> = self
            .places
            .iter()
            .filter(|(k, p)| p.floor == at.floor && **k != (at.thing, at.place.slot))
            .filter(|(_, p)| within(p.point, here.point, reach))
            .flat_map(|((thing, slot), p)| {
                (0..p.most()).filter_map(move |k| {
                    if !held.contains_key(&(*thing, *slot, k)) {
                        return None;
                    }
                    let d = p.facing.rotate(p.spot(k)).ok()?;
                    Some((
                        spot_stand(p, k)?,
                        Vec3::new(p.point.x + d.x, 0, p.point.z + d.z),
                    ))
                })
            })
            .collect();
        let kept = |q: Vec3| near_way(&held_ways, q);
        let leave = (step_off && !ask && !self.rise_near.contains(&body))
            .then_some((&lines, &kept as &dyn Fn(Vec3) -> bool));
        let risen = find_rise(&ground, &rise, &taken, Some(&in_way), leave)?;
        if !ask {
            self.rise_lines = lines.get();
        }
        let Some(risen) = risen else {
            // P4e: when a body is the reason, the words name it: one that stands, or is about to, where this one would
            // rise with nobody there. A rise asked for says what to do next; a dry run's asker says what follows itself.
            // Only the last try's words are read ([`Slots::stand_spaced`]), so only that one looks for whom to name.
            let room = crate::controller::LANDING_ROOM;
            let alone = match most {
                Some(m) if m <= room => find_rise(&ground, &rise, &|_| false, None, None)?,
                _ => None,
            };
            let by = alone.and_then(|risen| {
                let p = risen.to();
                let there = near.bodies_within(at.floor, [p.x, p.z], room);
                let stands = there.into_iter().map(|(o, _)| o).find(|&o| o != body);
                let held = || others.iter().find(|(_, q)| within(p, *q, room));
                let lands = || going.iter().find(|(_, q, _)| within(p, *q, room));
                stands
                    .or_else(|| held().map(|(o, _)| *o))
                    .map(|o| (o, "stands"))
                    .or_else(|| lands().map(|(o, ..)| (*o, "is about to stand")))
            });
            let (by, next) = match by {
                Some((o, how)) => (
                    format!("{} {how} where it would rise, and ", show(o)),
                    match ask {
                        true => "",
                        false => "; next: ask again once they step aside",
                    },
                ),
                None => (String::new(), ""),
            };
            return refuse(
                "off-surface",
                format!(
                    "{}: {by}no floor within {CLIMB_BOUND} µm of the slot by a way out{next}",
                    show(at.thing)
                ),
            );
        };
        // The first floor pose is recorded at handoff, before the mover next applies its input.
        // A sitter must face its seat's way in both records. A body that lay or stood keeps the old rule.
        let stance = self
            .by_body
            .get(&body)
            .and_then(|k| self.held.get(k))
            .map(|h| h.stance);
        let sat = stance == Some(Stance::Sit);
        let facing = if sat { at.sat_facing()? } else { at.facing };
        let placed = floor.place_built(body, frame, risen.to(), facing, build)?;
        if ask {
            return Ok(None);
        }
        let stand = |c: &mut Controller, from| {
            let h = c.stand(body, driver, from, now)?;
            if sat {
                c.set(body, driver, Part::Facing(facing))?;
            }
            Ok::<_, Refusal>(h)
        };
        // #11089: whoever sat or lay above or below that floor goes up or down on the way, as it came: it is handed onto
        // the floor's frame with its feet where they were. None on a floor level with them, or for a seat that moves
        // with its cabin.
        let own = stance
            .filter(|_| !stood && !self.runs.contains_key(&(at.thing, at.place.slot)))
            .map(|s| here.point.y - feet_below(at, s, build))
            .filter(|y| (y - placed.pose.position.y).abs() > RESUME_ABOVE);
        let edge = || {
            Climb::of(&ground, here, &rise.around.own, &|_| false, build)
                .first_on(placed.pose.position)
        };
        let bend = |from: Vec3| {
            let clear = Climb::of(&ground, here, &rise.around.own, &|_| false, build);
            let mut line = rim(&clear, from, placed.pose.position);
            line.reverse();
            line
        };
        match risen {
            // A place with a line of holds is climbed down (#7373): handed onto the floor's frame at its place, its
            // height kept, and carried down through each hold to where it stands at the foot, never set down at once.
            Risen::Down(_) => {
                let mut from = placed;
                from.pose.position = here.point;
                let h = stand(c, from)?;
                let down = self.climb_down(c, at, body, here.point, placed.pose.position, now)?;
                self.down.insert(body, down);
                Ok(Some(h))
            }
            Risen::Steps { .. } if stood => {
                let mut from = placed;
                from.pose.position = here.point;
                let h = stand(c, from)?;
                c.carry_out(
                    body,
                    step_down_track(at.floor, here.point, edge(), placed.pose.position),
                )?;
                Ok(Some(h))
            }
            Risen::Steps { way, .. } => {
                let (dx, dz) = (
                    i128::from(placed.pose.position.x - here.point.x),
                    i128::from(placed.pose.position.z - here.point.z),
                );
                let len = (dx * dx + dz * dz).isqrt();
                if !step_off || (len < i128::from(STEP_OFF_MIN) && own.is_none()) || !way {
                    let h = stand(c, placed)?;
                    return Ok(Some(h));
                }
                let mut from = placed;
                from.pose.position.x = here.point.x;
                from.pose.position.z = here.point.z;
                from.pose.position.y = own.unwrap_or(from.pose.position.y);
                let (start, to) = (from.pose.position, placed.pose.position);
                let via: Vec<Vec3> = own.map_or_else(Vec::new, |_| bend(start));
                let up = match via[..] {
                    [] => climb_glide((start.y - to.y).abs()),
                    _ => {
                        let line: Vec<Vec3> = via.iter().copied().chain([to]).collect();
                        line_glide(start, &line)
                    }
                };
                let takes = step_off_time(i64::try_from(len).unwrap_or(i64::MAX));
                let h = stand(c, from)?;
                c.glide_over(
                    body,
                    crate::controller::Glide {
                        to,
                        from_at: now,
                        by: now.saturating_add(takes.max(up)),
                        land: Some(at.floor),
                    },
                    via,
                )?;
                Ok(Some(h))
            }
            Risen::Beside(_) => {
                let h = stand(c, placed)?;
                Ok(Some(h))
            }
            Risen::Climbs(_) => {
                let mut up = placed;
                up.pose.position.x = here.point.x;
                up.pose.position.z = here.point.z;
                if stood {
                    up.pose.position.y = here.point.y;
                } else if let Some(y) = own {
                    up.pose.position.y = y;
                }
                let from = up.pose.position;
                let to = placed.pose.position;
                let h = stand(c, up)?;
                let track = if stood {
                    step_down_track(at.floor, from, edge(), to)
                } else if own.is_some() {
                    let mut track = step_down_track(at.floor, from, from, to);
                    let over = bend(from);
                    if !over.is_empty() {
                        track.line.splice(0..0, over);
                        track.speed = line_speed(from, &track.line);
                    }
                    track
                } else {
                    climb_track(at.floor, to)
                };
                c.carry_out(body, track)?;
                self.climbs.push(ClimbOut {
                    body,
                    thing: at.thing,
                    from,
                    to,
                    at: now,
                });
                Ok(Some(h))
            }
        }
    }
}

/// One slot's run (N14): its course in the thing's frame, loaded; and the place at each station where riders get on and
/// off.
#[derive(Clone, Debug)]
struct Run {
    course: crate::courses::Course,
    table: crate::courses::Table,
    stops: BTreeMap<usize, PlaceAt>,
}

impl Run {
    /// The stops where one who stands at `from` (their floor's frame, µm) gets on: those whose stand point, at its
    /// floor's height ([`PlaceAt::walk_end`]: a lift stops above itself), is nearest to it, ties by the course's order;
    /// every stop for a `from` nobody knows (#12107).
    fn stops_by(&self, from: Option<Vec3>) -> impl Iterator<Item = usize> + '_ {
        let near = from.and_then(|from| {
            (self.stops.values())
                .filter_map(|p| p.walk_end().ok())
                .min_by_key(|s| off(*s, from))
        });
        // (round a ring the stand point is one, to the rounding of its turn)
        let at = move |p: &PlaceAt| match near {
            Some(n) => p.walk_end().is_ok_and(|s| off(s, n) <= 100),
            None => true,
        };
        (self.stops.iter()).filter_map(move |(i, p)| at(p).then_some(*i))
    }
}

/// The square of the distance from `a` to `b`, µm².
fn off(a: Vec3, b: Vec3) -> i128 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
}

/// When run `r` next stands with `left` of its stop to spare where one at `from` gets on ([`Run::stops_by`]): `now` when
/// it does now.
fn next_here(r: &Run, from: Option<Vec3>, now: Micros, left: Micros) -> Option<Micros> {
    next_stand(r, from, now, left).map(|(at, _)| at)
}

/// [`next_here`], and until when it stands there.
fn next_stand(r: &Run, from: Option<Vec3>, now: Micros, left: Micros) -> Option<(Micros, Micros)> {
    r.stops_by(from)
        .filter_map(|station| {
            r.table
                .next(now, Some(station), 2)
                .into_iter()
                .map(|stop| (stop.arrives.max(now), stop.leaves))
                .find(|(from, leaves)| leaves.saturating_sub(*from) >= left)
        })
        .min()
}

/// Until when run `r`, standing at `now` where one at `from` gets on, can be boarded there: over the next such stop too,
/// where it goes from one straight to another (the two gondolas a big wheel has at its platform).
fn boards_until(r: &Run, from: Option<Vec3>, now: Micros) -> Micros {
    use crate::links::boarding::CROSSING;
    let mut until = now;
    for _ in &r.stops {
        match next_stand(r, from, until, CROSSING) {
            Some((from, leaves)) if from.saturating_sub(until) <= 5 * CROSSING => until = leaves,
            _ => break,
        }
    }
    until
}

/// How long at most one stands at a ride's platform for its cabin (#11813), µs: four minutes, a big wheel's whole round.
pub const PLATFORM_WAIT: Micros = 240_000_000;

/// When the moving thing on `t` next stands at `home` (µm) with `left` of its stop to spare, world µs (now while it
/// does): at any station of its course that is its home (its own loop's first; a steered course's last, where it
/// stands for good).
fn home_back(t: &crate::courses::Table, home: Vec3, now: Micros, left: Micros) -> Option<Micros> {
    let homes: std::collections::BTreeSet<usize> = t
        .legs
        .iter()
        .filter(|l| l.from == home)
        .filter_map(|l| l.stop)
        .collect();
    homes
        .into_iter()
        .filter_map(|i| {
            t.next(now, Some(i), 2)
                .into_iter()
                .map(|stop| (stop.arrives.max(now), stop.leaves))
                .find(|(from, leaves)| leaves.saturating_sub(*from) >= left)
                .map(|(from, _)| from)
        })
        .min()
}

/// That thing `thing`, which goes from stop to stop (`line`) on `t` and was last put down at `home`, cannot be got on or
/// off at `now` with `left` of its stop to spare, in words that name its next stop, and in how many whole seconds it
/// stands there; `None` while it can (#10182).
fn off_its_call(
    thing: Id,
    line: &Calling,
    (t, home): (&crate::courses::Table, Vec3),
    now: Micros,
    left: Micros,
) -> Option<Away> {
    let put = line.to.is_none() && t.at(now).is_ok_and(|(p, v)| p == home && v == Vec3::ZERO);
    let stopped = t.stopped(now).ok().flatten();
    // Whoever gets off needs no time of its stop left: it waits for them. Nobody new gets on once its wait is over.
    let shut = left > 0 && line.shuts.is_some_and(|at| now >= at);
    let open = match stopped {
        Some(s) => s.left >= left.max(LEAVING) && !shut,
        // It stands between two stops: its riders may get off there, nobody gets on.
        None => left == 0,
    };
    if put && (open || line.stays && stopped.is_some()) {
        return None;
    }
    if line.stays && stopped.is_some() {
        let words = format!(
            "{} is just coming to a stand at its stop; next: ask again",
            show(thing)
        );
        return Some((words, Some(1)));
    }
    let next = t.next(now, None, 2);
    let comes = next.iter().find(|s| s.arrives > now).or(next.first());
    let stop = |k: usize| {
        let found = line.stops.iter().find(|(station, ..)| *station == k);
        found.map_or(String::new(), |(_, stop, _)| format!(", {},", show(*stop)))
    };
    let how = if stopped.is_some() {
        "is leaving its stop"
    } else {
        "is on its way"
    };
    let held = if stopped.is_none() && held(t) {
        HELD
    } else {
        ""
    };
    Some(match comes {
        Some(c) => {
            let at = c.arrives.max(now);
            let s = secs_until(at, now);
            let words = format!(
                "{} {how}; it stands at its next stop{} in {s} s{held}",
                show(thing),
                stop(c.station)
            );
            (words, Some(s.max(1)))
        }
        None => (format!("{} {how}", show(thing)), None),
    })
}

/// Whether a thing on `t` is kept standing, or brakes for it, by what is before it or by who gets on or off.
fn held(t: &crate::courses::Table) -> bool {
    t.clock.is_some_and(|c| c.to == 0)
}

/// What is said then of the times of its next stops.
const HELD: &str = " at the soonest: it stands now for somebody or something, and is later by as long as that lasts";

/// The words a refusal adds for a run away from the stop where one at `from` gets on: in how many seconds it is back
/// there, the words a Soul waits by (#8184). Never the world's clock itself: nobody who reads a refusal can tell the time
/// by it (#11937).
fn back(r: &Run, from: Option<Vec3>, now: Micros) -> String {
    next_here(r, from, now, crate::links::boarding::CROSSING).map_or(String::new(), |t| {
        format!("; back at its stop in {} s", secs_until(t, now))
    })
}

/// That a ride is not where it was asked for, in words, and in how many whole seconds it is, where its course says.
type Away = (String, Option<Micros>);

/// The refusal `name` of one a ride is away from, saying `words`: with `wait` whole seconds until the ride is back, its
/// next step is that wait, in its words and as the fact (#9480), both from the one number. With none known there is no
/// number and no step.
pub fn wait_told(name: &'static str, words: String, wait: Option<Micros>) -> Told {
    let Some(s) = wait.and_then(|s| u64::try_from(s).ok()) else {
        let detail = words;
        return Refusal { name, detail }.into();
    };
    let detail = format!("{words}; next: wait {s} s, then ask again");
    Told {
        next: Some(Box::new(replica::intents::NextStep::Wait { s })),
        ..Told::from(Refusal { name, detail })
    }
}

/// Whole seconds from `now` until `t`, rounded up: a wait of that long reaches it.
fn secs_until(t: Micros, now: Micros) -> Micros {
    ((t - now).max(0) + 999_999) / 1_000_000
}

fn lit(s: &'static str) -> Name {
    Name::new(s).unwrap_or_else(|| unreachable!("a literal name"))
}

/// A sit's refusal while a body moving across its way (a walk, a glide or a carry in progress) is in it (P4e R1, main's
/// decision of 28 Nov): the caller holds the sit and asks again the next tick, so it waits in place; never answered.
pub const WAY_CROSSING: &str = "place-way-crossing";

/// The refusal of a sit into `thing` whose way [`way_taken`] found taken by `by`, still (`place-way-taken`) or moving
/// across it ([`WAY_CROSSING`]).
fn way_refusal(thing: Id, (by, moving): (Id, bool)) -> Refusal {
    if moving {
        return Refusal {
            name: WAY_CROSSING,
            detail: format!("{}: {} crosses the way", show(thing), show(by)),
        };
    }
    Refusal {
        name: "place-way-taken",
        detail: format!(
            "{}: {} stands in the way; ask again once it has moved, or ask it to move",
            show(thing),
            show(by)
        ),
    }
}

/// `e`, a sit of `body` out of its reach of place `spot` of seat `at`, with what to do next (#8746): where to stand, the
/// seat's own stand point on the open ground's plan, where a walk to take the place goes; and first the body
/// [`way_taken`] finds in the way, if there is one. Both, since the asker is too far whoever stands there: the other
/// moved away, it would be refused again where it is. A seat's contact is no point its entry declares, so the move's
/// own words name no place to stand. As it was when they do say what is next, and for a body that is not on the seat's
/// floor.
fn seat_out_of_reach(
    c: &Controller,
    geo: &impl Reach,
    at: &PlaceAt,
    spot: u32,
    body: Id,
    mut e: Refusal,
) -> Refusal {
    let floor = Frame {
        node: at.floor,
        slot: None,
    };
    if e.detail.contains("next: ") || c.body(body).is_none_or(|b| b.pose.frame != floor) {
        return e;
    }
    let stand = at
        .walk_end()
        .ok()
        .and_then(|p| geo.on_plan(body, at.floor, p))
        .map(|[x, z]| format!("stand at ({}, {}) mm", x / 1000, z / 1000));
    let next = match (way_taken(c, at, spot, body), stand) {
        (Some((by, _)), stand) => {
            let then = stand.map_or_else(|| "ask".to_owned(), |s| format!("{s} and ask"));
            format!(
                "; {} is in the way; next: ask it to move, or wait until it has, then {then} again",
                show(by)
            )
        }
        (None, Some(stand)) => format!("; next: {stand}"),
        (None, None) => return e,
    };
    e.detail += &next;
    e
}

/// What [`find_rise`]'s first choice reads: the count of step lines it tries, and the test of the points in the way
/// into a place a body holds.
pub type LeaveClear<'a> = (&'a std::cell::Cell<usize>, &'a dyn Fn(Vec3) -> bool);

/// Whether `q` lies within [`crate::controller::LANDING_ROOM`] of one of `ways`, each the segment, x and z, from a
/// place's stand point to the place: where a body standing still refuses a sit there ([`way_taken`]).
fn near_way(ways: &[(Vec3, Vec3)], q: Vec3) -> bool {
    ways.iter().any(|&(a, b)| {
        let (ux, uz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
        let (wx, wz) = (i128::from(q.x - a.x), i128::from(q.z - a.z));
        let len2 = ux * ux + uz * uz;
        let t = (wx * ux + wz * uz).clamp(0, len2.max(1));
        let (ex, ez) = if len2 == 0 {
            (wx, wz)
        } else {
            (wx - ux * t / len2, wz - uz * t / len2)
        };
        let room = i128::from(crate::controller::LANDING_ROOM);
        ex * ex + ez * ez < room * room
    })
}

/// The body in the way of `body`'s sit into place `spot` of seat `at` (P4e R1): of the other bodies on the seat's
/// floor's frame (not one in a slot) nearer that place than `body` (x and z; at the same distance, a lower id: main,
/// 28 Nov, so two sitters side by side never refuse each other), those whose centre is within
/// [`crate::controller::LANDING_ROOM`] of the segment, x and z, from where `body` stands to its place in the seat. The lowest id standing still, with `false`; else, when
/// every one is moving (carried, or with a velocity: a walk in progress), the lowest id, with `true`. None when `body`
/// does not stand on that floor's frame.
fn way_taken(c: &Controller, at: &PlaceAt, spot: u32, body: Id) -> Option<(Id, bool)> {
    let floor = Frame {
        node: at.floor,
        slot: None,
    };
    let me = c.body(body)?.pose;
    if me.frame != floor {
        return None;
    }
    let d = at.facing.rotate(at.spot(spot)).ok()?;
    let (a, b) = (
        [me.position.x, me.position.z],
        [at.point.x + d.x, at.point.z + d.z],
    );
    let (ux, uz) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
    let len2 = ux * ux + uz * uz;
    let len = len2.isqrt() as i64;
    let mid = [a[0] + (b[0] - a[0]) / 2, a[1] + (b[1] - a[1]) / 2];
    let room = i128::from(crate::controller::LANDING_ROOM);
    c.near()
        .bodies_within(at.floor, mid, crate::controller::LANDING_ROOM + len / 2 + 1)
        .into_iter()
        .filter(|(o, _)| *o != body)
        .filter_map(|(o, _)| {
            let q = c.body(o)?.pose;
            (q.frame == floor).then_some((o, q.position))
        })
        .filter(|(o, q)| {
            let (dx, dz) = (i128::from(q.x - b[0]), i128::from(q.z - b[1]));
            let d2 = dx * dx + dz * dz;
            d2 < len2 || (d2 == len2 && *o < body)
        })
        .filter(|(_, q)| {
            // The distance², x and z, from `q` to the segment a–b: to its nearest point, clamped to the ends.
            let (wx, wz) = (i128::from(q.x - a[0]), i128::from(q.z - a[1]));
            let t = (wx * ux + wz * uz).clamp(0, len2.max(1));
            let (ex, ez) = if len2 == 0 {
                (wx, wz)
            } else {
                (wx - ux * t / len2, wz - uz * t / len2)
            };
            ex * ex + ez * ez < room * room
        })
        .map(|(o, _)| {
            let moving = c.carried(o) || c.input(o).is_some_and(|i| i.velocity != Vec3::ZERO);
            (o, moving)
        })
        .min_by_key(|&(o, moving)| (moving, o))
}

/// The nearest point to `from` (µm, x and z) on `floor` at least `apart` µm from every point of `taken`, searched on
/// a grid of `step` µm out to `most` µm, nearest first (ties by x, then z): where a body that rose onto a taken stand
/// point walks. None when no such point is that near.
pub fn clear_spot(
    floor: &Surface,
    from: [i64; 2],
    taken: &[[i64; 2]],
    apart: i64,
    step: i64,
    most: i64,
) -> Option<[i64; 2]> {
    clear_spot_where(floor, from, taken, apart, step, most, &|_| true)
}

/// [`clear_spot`] among the points `ok` keeps: one it refuses (ground sealed off from the main ground) is passed over
/// for the next nearest.
pub fn clear_spot_where(
    floor: &Surface,
    from: [i64; 2],
    taken: &[[i64; 2]],
    apart: i64,
    step: i64,
    most: i64,
    ok: &dyn Fn([i64; 2]) -> bool,
) -> Option<[i64; 2]> {
    let n = most / step;
    let mut grid: Vec<(i64, i64, i64)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |j| (i * step, j * step)))
        .map(|(dx, dz)| (dx * dx + dz * dz, dx, dz))
        .filter(|(d2, ..)| *d2 <= most * most)
        .collect();
    grid.sort_unstable();
    let frame = Frame {
        node: floor.node,
        slot: None,
    };
    let clear = |p: [i64; 2]| {
        taken.iter().all(|q| {
            let (dx, dz) = (i128::from(p[0] - q[0]), i128::from(p[1] - q[1]));
            dx * dx + dz * dz >= i128::from(apart) * i128::from(apart)
        })
    };
    grid.into_iter()
        .map(|(_, dx, dz)| [from[0] + dx, from[1] + dz])
        .find(|&p| {
            clear(p)
                && floor
                    .place(floor.node, frame, Vec3::new(p[0], 0, p[1]), Quat::IDENTITY)
                    .is_ok()
                && ok(p)
        })
}

pub mod hand_places;
pub mod hands;
pub mod holds;
pub mod worked;
pub use hands::{
    Cx, Entry, Hand, Holding, Log, free_hands, gone, hands, in_slot, kind_words, occupies, steer,
    transfer, transfer_at,
};

#[cfg(test)]
mod hands_tests;
#[cfg(test)]
mod tests;
