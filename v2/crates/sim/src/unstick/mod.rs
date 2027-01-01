//! The never-stuck ladder (Engine v2 N10, #2657): no walking body is ever left stuck. A walker that makes no progress
//! climbs rungs by time, and its order ends by name before it could be parked; a body found on illegal ground walks
//! out to the nearest legal point.
//!
//! - **Time without progress.** Each second in which a walker comes at least a quarter of its free speed's worth
//!   nearer than it has ever been by its way left (through the corner its line aims at, to its leg's end), or nearer
//!   the corner it aims at, is progress and takes the second off its time without progress (to no less than none);
//!   any other second adds itself. A walker going round a block at full speed, its route heading away from its leg's
//!   end, comes nearer its corner; one held against a thing or a crowd comes nearer neither. A corner counts when
//!   aimed at the whole second (nearer than ever while aimed at) or turned to in it (nearer than where the second
//!   began), and one turned back to within [`LONG`] keeps the least distance it had (after the stall watch's), so a
//!   walker rocking or going to and fro between corners gains on none after its first swing. A tick with no line for
//!   the leg (the planner's answer pending) measures nothing. A new leg starts the clock again, and so does, while it
//!   waits for a link taken in turns (N8), that link's owner letting someone in or turning it (the queue moves). The
//!   rungs go by this time, so a walker circling a goal it cannot reach, or nudged forward now and then, still climbs
//!   them: coming nearer a corner counts only while its least way left has shrunk by [`GAIN`], or what is left of its
//!   whole way by every corner to come ([`Town::way_left`]) by [`WAY_GAIN`], within [`LONG`] (the backstop, as the stall watch's: a
//!   way round that leads away from the leg's end for longer than that is walked to its end). A new route to the same leg's end (the reroute rung) keeps its least way left,
//!   so one going to and fro climbs too; a new leg's end is measured again once a clock and keeps the backstop's time,
//!   so one routed again and again still ends.
//! - **The rungs** (the declared timings, [`REROUTE`], [`MAKE_WAY`], [`SHOULDER`], [`END`]): at 3 s it is routed
//!   again once from where it stands; at 5 s each still body in its way (within [`NEAR`] of it, or within [`ROOM`]
//!   of the far end of the link it waits for or stands at the end of) that has no order to stay there is sent
//!   `make-way`, and the world steps it aside ([`Rung::StepAside`]); at 9 s it passes with a shoulder turn (no
//!   neighbour pushes it, and it may squeeze
//!   past the still bodies within [`NEAR`] of it then, named in `F_SHOULDER`: `skills::route`, E16); at 15 s its
//!   order ends by name, `goal-unreachable`, naming what it
//!   waited for and a next step ([`UNREACHABLE_NEXT`]); one that ends inside another body's room is then stepped back
//!   out of it, as a step aside of its own body, so it stands with the room a walk answered done keeps ([`back_out`],
//!   #5711). Each is a [`Record`] in [`Ladder::log`]. Where somebody lies at an end of its way with no room
//!   beside, no rung helps: it is planned round them, or the world walks one who sleeps aside, or its order ends and
//!   says who lies there ([`lying`], #11528).
//! - **Still bodies** (Gene's decision, 0.132 A2-3: no Soul is left stuck). When the only way is blocked, the world
//!   moves a still body aside by the smallest step that clears the walker's line: across that line, to
//!   [`CLEAR`] from it, onto legal ground and clear of every other body, the nearer side first, at walking speed and
//!   in a straight line, as the last rung walks (nothing teleports); where no straight way keeps two bodies' room (a
//!   body in a ring's gap), in two legs, first out along the walker's line, then across it ([`way_aside`], #6196).
//!   None found (a body in a doorway, whose every way aside is through a wall): it is not moved. One that sat or lay
//!   on the ground gets up for it, and stands where it went (#12167); one that sleeps is not asked. Each tick of that
//!   step is guarded as a walk's step is (#4215, #6178): one that would close on a body near it on its level ends the
//!   step where the body stands (`Ladder::guard_steps`), and the step's record is written again where it stops; so does
//!   one that has not moved its body for a second, whatever refused it (#9409: material in somebody's hands, say), which
//!   would else stay in force and keep the body from every later order. A
//!   form's stalled walk (a sit's, a use's, a take's: a walk the ladder does not keep) makes way by the same rule,
//!   once, through [`Ladder::make_way_for`]: one make-way (#6188). A body staying by its own order (E3;
//!   `Runner::staying`) is sent nothing and never moved, nor is a body holding a running claim (a hand on its crew's
//!   load, or on a part it keeps standing, #6940: a step aside would take it off its hold; the spot tables give no
//!   walk a place on it, `spots::HOLDER_ROOM`), except for a walker that shares its claim. The walker passes one staying (other bodies are a preference, not
//!   a wall), except where it stands on a crossing's landing with no free spot beside it: the crossing is held
//!   (#6263).
//! - **The last rung.** A body found on illegal ground (by [`crate::ground::exits::check`], on a rebuild, a size
//!   change or a birth) walks at its own speed in a straight line to the nearest legal point, collision off
//!   ([`Unstick::out_to`], #7145: never into ground sealed off from the main ground, never within a body's room of
//!   another body or of where one is going, by a line that leaves only the cut it stands in; with none within
//!   [`OUT_REACH`] it waits, refused [`NO_ROOM`]): a `walk-out` record that names it when it starts, `walked-out` when it stands on the ground again. The controller
//!   carries it, by the world's own rule ([`crate::controller::Controller::carry`]), and its walk stands meanwhile.
//!   Nothing teleports: no tick moves it further than its speed allows.
//! - **Through the host** (T9c #3127). The walk is a skill (`skills::route`) run by the [`Runner`]; the ladder reaches
//!   it only by fields the world sets on the walker's body: `F_ROUTE` (routed again), `F_SHOULDER` (the shoulder
//!   turn) and `F_HELD` (walked out). Ending an order by name ends its run ([`Runner::end`]). The ladder keeps each
//!   walker's legs, and a leg ends when the controller has carried the body across the leg's link.
//! - **Water** (N11b, #3198). Water is legal ground for a body that may use it ([`may_stand`]: wading ground with
//!   wading, water with swimming), and illegal for any other: [`in_water`] lists a body on water it may not use
//!   (`in-water`), which the last rung walks out to the nearest ground it may stand on (a walker's surface holds dry
//!   ground only), and a body afloat on water with no way to a shore (`no-shore`: no chain of wet pieces, each
//!   touching the next, reaches dry ground). A swimmer whose order ends stays afloat where it is.
//! - **Changed ground** (G3, #2760). Before each tick, once the runner has found its bodies again on ground an edit
//!   changed (`Runner::reground`), the walks planned on that ground (`Town::stale`) are planned again from where
//!   they stand: those whose body stands on a changed node at once, the rest nearest the change first (by how soon
//!   their route reaches it), spread over [`REPLAN_WITHIN`]. A walk with no plan now ends by the plan's refusal
//!   (`destination-gone`, `no-route`, ...); the engine chooses no other goal. A body carried across a link finishes
//!   the crossing first, and one found off the ground is walked out first (the last rung, below).
//! - **One trait.** What the ladder reads of the world beyond walking's [`World`] goes through [`Unstick`].
//!
//! Integers only: µm and µs. Not here: the order to stay (E3), refusing edits (G2), the auditor (K11), births (K10).

pub mod lying;
pub mod town;

use crate::controller::Track;
use crate::gaits::Ground;
use crate::ground::Piece;
use crate::ground::exits::{self, Finding};
use crate::host::{Runner, lies_on_floor, named, waiting};
use crate::links::turns::ROOM;
use crate::routes::Mask;
use crate::slots::Slots;
use crate::walk::stall::OnLine;
use crate::walk::town::{Found, LYING_NEAR, Town};
use crate::walk::{Leg, World, node_of};
use lying::{LYING_BY, Past};
use replica::effects::Refusal;
use replica::encode::Value;
use replica::host::{F_HELD, F_SHOULDER, Progress};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Support, Vec3};
use replica::time::Micros;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// Progress is judged once a second, µs.
pub const SECOND: Micros = 1_000_000;
/// Without progress this long, a walker is routed again once, µs.
pub const REROUTE: Micros = 3_000_000;
/// Then `make-way` to the agents of still bodies in its way, and each is stepped aside (0.132 A2-3: after 5 s).
pub const MAKE_WAY: Micros = 5_000_000;
/// Then it passes with a shoulder turn.
pub const SHOULDER: Micros = 9_000_000;
/// The next step a `goal-unreachable` ending names (E16): what its Soul can do that the ladder has not.
pub const UNREACHABLE_NEXT: &str =
    "next: ask those in the way to make way, then walk again, or walk by another way";
/// And one whose way ends where somebody lies (#11528), whom asking does not move while they sleep.
pub const LIES_NEXT: &str =
    "next: walk by another way, or walk again when nobody lies there any more";
/// Then its order ends by name. The design's 20 s is a bound; 15 s ends a jam that starts within 5 s of a walk's
/// start inside 20 s of it.
pub const END: Micros = 15_000_000;
// A turn held with no progress is taken back only after the last rung (#6911): where the ladder runs, it acts first.
const _: () = assert!(crate::links::turns::HELD > END);
/// The backstop: a walker coming nearer its corner counts as progress only while its least way left has shrunk by
/// [`GAIN`] within this, µs (the stall watch's, `crate::walk::stall::LONG`).
pub const LONG: Micros = crate::walk::stall::LONG;
/// What the least way left must shrink by to keep the backstop off, µm (`crate::walk::stall::GAIN`).
pub const GAIN: i64 = crate::walk::stall::GAIN;
/// What is left of the whole way must shrink by to keep the backstop off, µm (`crate::walk::stall::WAY_GAIN`).
pub const WAY_GAIN: i64 = crate::walk::stall::WAY_GAIN;
/// A still body this near a walker is in its way, µm: the walk's push range (`skills::route::RANGE`).
pub const NEAR: i64 = 1_200_000;
/// A still body stepped aside stands at least this far across the walker's line, µm: two standard bodies' radii and
/// 0.1 m, so a walker passes it.
pub const CLEAR: i64 = (2 * crate::ground::HUMAN_RADIUS + 100) * 1000;
/// Two bodies' own room together, µm: the walk's room, both radii and slack (`skills::route`, #4215). A still body
/// stepped aside closes on no body inside it ([`Ladder::stepping_aside`], #6178).
pub const APART: i64 = 2 * skills::route::ROOM + skills::route::SLACK;
/// The walks planned on changed ground are all planned again within this, µs (G3's bar is 2 s).
pub const REPLAN_WITHIN: Micros = 1_000_000;

/// Whether a body with abilities `has` may stand on `ground` (the routes' own rule, N11c #3218).
pub use crate::routes::may_stand;

/// Across `line` at `at`, as [`aside`] steps: the direction across (x, z), how far across the line `at` is (0 for a line
/// of no length, whose direction is across the way from the walker to `at`), and the direction's length, rounded down.
fn across(at: Vec3, line: (Vec3, Vec3)) -> (i64, i64, i64, i64) {
    let (a, b) = line;
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let d = len(a, b);
    let (nx, nz, lat) = if d > 0 {
        let lat = (i128::from(at.x - a.x) * i128::from(-dz)
            + i128::from(at.z - a.z) * i128::from(dx))
            / i128::from(d);
        (-dz, dx, lat as i64)
    } else {
        (at.z - a.z, a.x - at.x, 0)
    };
    (nx, nz, lat, len(Vec3::ZERO, Vec3::new(nx, 0, nz)))
}

/// How far from `at` a place in `taken` that keeps `apart` µm from the stepping body ([`Size::apart_mm`], the pair's
/// least distance) can be and still change what [`way_aside`] answers for `at` and `line`: a place farther than this
/// is that far or more from every spot it tries, so leaving it out gives the same answer. A step is under four
/// [`CLEAR`]s across, after a first leg of at most [`LEG_MAX`], but its direction's length is rounded down (a short
/// line's is a few µm), so a spot can be up to `1 + 1/n` times as far; one µm more for the rounding of `len`, and a
/// millimetre to spare. 0 for a line `aside` steps nothing off.
pub fn away(at: Vec3, line: (Vec3, Vec3), apart: i64) -> i64 {
    let (_, _, _, n) = across(at, line);
    if n == 0 {
        return 0;
    }
    let far = 4 * CLEAR + LEG_MAX;
    far + (far + n - 1) / n + 1 + apart + 1_000
}

/// The smallest step that takes a still body at `at` on `node` out of the walker's `line` (from, to), when it is on
/// that line (within [`CLEAR`] across it, between the walker and the line's end): across the line to [`CLEAR`] from
/// it, the nearer side first, then each side a [`CLEAR`] further, up to three; a point whose straight way from `at`
/// stays on legal ground ([`legal_way`], #6187), at least the pair's both radii from every body in `taken` (each place
/// with its body's class, the stepping body of class `size`: [`Size::apart_mm`], #6376), whose
/// straight way there passes none nearer than [`APART`] or than it stands (#6182), and one `walks` says the body could
/// walk to from where it stands (#5628: never across a fence or a wall into ground no walk leaves,
/// `Town::may_walk_to`). None when no such point is found: the body is not moved, and the walker waits or goes round
/// as for any blocked way.
pub fn aside(
    world: &impl Unstick,
    node: Id,
    (at, size): (Vec3, Size),
    line: (Vec3, Vec3),
    taken: &[(Vec3, Size)],
    walks: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let (nx, nz, lat, n) = on_the_way(at, line)?;
    spots(at, (nx, nz, lat, n)).find(|&to| {
        free(to, size, taken)
            && passes(at, to, at, taken)
            && legal_way(world, node, at, to)
            && walks(to)
    })
}

/// How far the first leg of a way aside in two legs goes at most, µm ([`way_aside`]): three half [`CLEAR`]s.
pub const LEG_MAX: i64 = 3 * CLEAR / 2;

/// The way a still body at `at` on `node` steps out of the walker's `line` (#6196): [`aside`]'s one straight step
/// when there is one, else two legs. A body in a ring's gap has no straight way aside that keeps [`APART`] from the
/// bodies either side of it (#6187's review: 459 mm from each, a spot 660 mm across is 294 mm from one, and the way to
/// one 1,320 mm across passes 176 mm from one). Its first leg goes out of the gap, a half [`CLEAR`] to [`LEG_MAX`]
/// along the walker's line, onward first and then turned each side by 30° more to straight back ([`BACK_TURNS`]); the
/// second goes from there across the line to a spot [`aside`] would take. A first leg that already ends a [`CLEAR`]
/// from the walker's whole line, on a free spot, is the way alone (a body at a link's far end in a narrow passage steps
/// on along it, away from the end). Each leg stays on legal ground
/// ([`legal_way`]), passes no place in `taken` nearer than [`APART`] or than the body stands at `at`, never closes on
/// one faster than the guard lets a step aside close ([`guarded`], #6178), and `walks` says the body could walk it
/// (from, to); its end is the pair's both radii from every place in `taken` ([`free`]). With neither, a body at a wide step's end
/// steps through it to the next tread ([`through`], #6179). The points to walk through in order, None when none is
/// found.
pub fn way_aside(
    world: &impl Unstick,
    node: Id,
    (at, size): (Vec3, Size),
    line: (Vec3, Vec3),
    taken: &[(Vec3, Size)],
    walks: impl Fn(Vec3, Vec3) -> bool,
) -> Option<Vec<Vec3>> {
    if let Some(to) = aside(world, node, (at, size), line, taken, |to| walks(at, to)) {
        return Some(vec![to]);
    }
    let (nx, nz, lat, n) = on_the_way(at, line)?;
    // Along the line: the direction across it turned a quarter back.
    let (ux, uz) = (i128::from(nz), i128::from(-nx));
    let n128 = i128::from(n);
    for k in 1..=LEG_MAX / (CLEAR / 2) {
        let d = i128::from(k * CLEAR / 2);
        for (c, s) in BACK_TURNS {
            let (c, s) = (i128::from(c), i128::from(s));
            let (rx, rz) = ((ux * c - uz * s) / 1000, (ux * s + uz * c) / 1000);
            let mid = Vec3::new(
                at.x + (rx * d / n128) as i64,
                at.y,
                at.z + (rz * d / n128) as i64,
            );
            let leg = |a: Vec3, b: Vec3| {
                passes(a, b, at, taken)
                    && guarded(a, b, taken)
                    && legal_way(world, node, a, b)
                    && walks(a, b)
            };
            if !leg(at, mid) {
                continue;
            }
            // The first leg alone, where it ends out of the walker's whole way (a body at a link's far end steps on
            // along its own ground, away from the end).
            if free(mid, size, taken) && to_segment(line.0, line.1, mid) >= CLEAR {
                return Some(vec![mid]);
            }
            // How far across the line the first leg's end is.
            let lat = lat
                + ((i128::from(mid.x - at.x) * i128::from(nx)
                    + i128::from(mid.z - at.z) * i128::from(nz))
                    / n128) as i64;
            if let Some(to) =
                spots(mid, (nx, nz, lat, n)).find(|&to| free(to, size, taken) && leg(mid, to))
            {
                return Some(vec![mid, to]);
            }
        }
    }
    through(world, node, (at, size), line, taken, &walks)
}

/// How far off a place is looked for to one who stands where a walker comes off a link, and how far apart the places tried
/// are, µm ([`beyond_aside`]).
const BEYOND_REACH: i64 = 2_100_000;
const BEYOND_STEP: i64 = 150_000;

/// [`way_aside`] for a still body where a walker comes off a link: `on` are the corners of the walker's way from there on,
/// the link's end first. A step that clears the `line` up to that end alone may lead right into the way on (down an aisle,
/// say, where the walker then stands before it). So its place is off all of that way: a [`CLEAR`] off, or [`APART`] where
/// there is no such place; the one [`way_aside`] finds if it is, else the nearest about it with a straight way there.
/// None with neither: it stays, and the walker waits on its own side.
fn beyond_aside(
    world: &impl Unstick,
    node: Id,
    (at, size): (Vec3, Size),
    (line, on): ((Vec3, Vec3), &[Vec3]),
    taken: &[(Vec3, Size)],
    walks: impl Fn(Vec3, Vec3) -> bool,
) -> Option<Vec<Vec3>> {
    let off = |q: Vec3| {
        let on = on.windows(2).map(|w| to_segment(w[0], w[1], q));
        on.fold(to_segment(line.0, line.1, q), i64::min)
    };
    let way = way_aside(world, node, (at, size), line, taken, &walks);
    if let Some(way) = way.filter(|way| way.last().is_some_and(|&to| off(to) >= CLEAR)) {
        return Some(way);
    }
    let n = BEYOND_REACH / BEYOND_STEP;
    let mut about: Vec<(bool, i64, Vec3)> = (-n..=n)
        .flat_map(|x| (-n..=n).map(move |z| (x * BEYOND_STEP, z * BEYOND_STEP)))
        .map(|(x, z)| Vec3::new(at.x + x, at.y, at.z + z))
        .filter(|&to| len(at, to) <= BEYOND_REACH && len(to, line.1) >= ROOM)
        .map(|to| (off(to), to))
        .filter(|&(off, to)| off >= APART && free(to, size, taken))
        .map(|(off, to)| (off < CLEAR, len(at, to), to))
        .collect();
    about.sort_by_key(|&(near, d, _)| (near, d));
    let to = about.into_iter().map(|(_, _, to)| to).find(|&to| {
        passes(at, to, at, taken)
            && guarded(at, to, taken)
            && legal_way(world, node, at, to)
            && walks(at, to)
    })?;
    Some(vec![to])
}

/// The way through a wide step a still body stands at the end of, when no way aside stays on its own tread (#6179): a
/// flight of wide steps is treads about 0.6 m deep, each joined to the next by a link as wide as the flight
/// ([`Unstick::steps`]), and a tread crowded along its length has no free spot. Within [`turns::ROOM`] of the link's
/// end (where it blocks that end's room), the body walks to the end at its own place across it (a radius in from
/// either side), steps across to the far end's same place, as a crossing of that link would carry it, and from there
/// stands at that place or a [`CLEAR`], two or three along the far tread: the first spot the pair's both radii from
/// every place in `taken` ([`free`]), a [`CLEAR`] from the walker's whole line, and [`turns::ROOM`] from the far end's middle (it keeps
/// the room of the end it lands by). Each leg passes no place in `taken` nearer than [`APART`] or than the body stands,
/// and closes on none faster than the guard allows ([`guarded`]); the legs on a tread stay on legal ground and `walks`
/// says the body could walk them. The whole way stays within [`away`]'s reach. None when no such way is found.
fn through(
    world: &impl Unstick,
    node: Id,
    (at, size): (Vec3, Size),
    line: (Vec3, Vec3),
    taken: &[(Vec3, Size)],
    walks: &impl Fn(Vec3, Vec3) -> bool,
) -> Option<Vec<Vec3>> {
    use crate::links::turns;
    let r = crate::ground::HUMAN_RADIUS * 1000;
    let reach = 4 * CLEAR + LEG_MAX;
    let mid = |a: Vec3, b: Vec3| Vec3::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2);
    let on = |a: Vec3, b: Vec3| {
        passes(a, b, at, taken)
            && guarded(a, b, taken)
            && legal_way(world, node, a, b)
            && walks(a, b)
    };
    for [(na, nb), (fa, fb)] in world.steps(node, at, turns::ROOM) {
        let (w, nm, fm) = (len(na, nb), mid(na, nb), mid(fa, fb));
        if w < 2 * r || len(nm, fm) > LEG_MAX {
            continue;
        }
        // Where across the near end the body stands, a radius in from either side.
        let t = (i128::from(at.x - na.x) * i128::from(nb.x - na.x)
            + i128::from(at.z - na.z) * i128::from(nb.z - na.z))
            / i128::from(w);
        let t = t.clamp(i128::from(r), i128::from(w - r));
        let p = Vec3::new(
            na.x + (i128::from(nb.x - na.x) * t / i128::from(w)) as i64,
            at.y,
            na.z + (i128::from(nb.z - na.z) * t / i128::from(w)) as i64,
        );
        // Its same place at the far end and a radius on, on that tread's legal ground (its edge is the ground's edge,
        // which a straight walk along it may leave).
        let (dx, dz, d) = (fm.x - nm.x, fm.z - nm.z, len(nm, fm).max(1));
        let across = Vec3::new(
            p.x + dx + (i128::from(dx) * i128::from(r) / i128::from(d)) as i64,
            fm.y,
            p.z + dz + (i128::from(dz) * i128::from(r) / i128::from(d)) as i64,
        );
        let Some(q) = world.nearest(node, across).filter(|&q| len(q, across) <= r) else {
            continue;
        };
        if to_segment(fa, fb, q) > 2 * r || (p != at && !on(at, p)) {
            continue;
        }
        // The step across: over the riser, which is no tread's legal ground, as the link's crossing goes.
        if !(passes(p, q, at, taken) && guarded(p, q, taken)) {
            continue;
        }
        // Along the far tread: the far end's direction.
        let fw = len(fa, fb).max(1);
        let ends = [0, 1, -1, 2, -2, 3, -3].map(|k| {
            Vec3::new(
                q.x + (i128::from(fb.x - fa.x) * i128::from(k * CLEAR) / i128::from(fw)) as i64,
                q.y,
                q.z + (i128::from(fb.z - fa.z) * i128::from(k * CLEAR) / i128::from(fw)) as i64,
            )
        });
        let found = ends.into_iter().find(|&to| {
            free(to, size, taken)
                && len(at, to) <= reach
                && to_segment(line.0, line.1, to) >= CLEAR
                && len(to, fm) >= turns::ROOM
                && (to == q || on(q, to))
        });
        if let Some(to) = found {
            let mut way = Vec::new();
            if p != at {
                way.push(p);
            }
            way.push(q);
            if to != q {
                way.push(to);
            }
            return Some(way);
        }
    }
    None
}

/// Across `line` at `at` ([`across`]), when `at` is on the walker's way: within [`CLEAR`] across the line, and not
/// behind the walker or past the line's end. None otherwise, or for a line of no length with `at` on its point.
fn on_the_way(at: Vec3, line: (Vec3, Vec3)) -> Option<(i64, i64, i64, i64)> {
    let (a, b) = line;
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let d = len(a, b);
    let (nx, nz, lat, n) = across(at, line);
    if n == 0 {
        return None;
    }
    if d > 0 {
        let along = (i128::from(at.x - a.x) * i128::from(dx)
            + i128::from(at.z - a.z) * i128::from(dz))
            / i128::from(d);
        let r = crate::ground::HUMAN_RADIUS * 1000;
        if lat.abs() >= CLEAR || along < i128::from(-r) || along > i128::from(d + CLEAR) {
            return None;
        }
    }
    Some((nx, nz, lat, n))
}

/// The spots [`aside`] tries from `at`, `lat` across the line whose direction across is (`nx`, `nz`) of length `n`: to
/// [`CLEAR`] across the line, the side `at` is on first, then each side a [`CLEAR`] further, up to three.
fn spots(at: Vec3, (nx, nz, lat, n): (i64, i64, i64, i64)) -> impl Iterator<Item = Vec3> {
    let side = if lat < 0 { -1 } else { 1 };
    (0..3).flat_map(move |k| {
        [side, -side].map(|s| {
            let step = s * (CLEAR + k * CLEAR) - lat;
            Vec3::new(
                at.x + (i128::from(nx) * i128::from(step) / i128::from(n)) as i64,
                at.y,
                at.z + (i128::from(nz) * i128::from(step) / i128::from(n)) as i64,
            )
        })
    })
}

/// Whether `to` is far enough from every place in `taken` for a body of class `size` to stand there: each pair's both
/// radii, by each body's own class ([`Size::apart_mm`], #6376). Checked first: in a crowd most spots are taken, and
/// the ground is the dearer question.
fn free(to: Vec3, size: Size, taken: &[(Vec3, Size)]) -> bool {
    taken
        .iter()
        .all(|&(t, other)| len(t, to) >= size.apart_mm(other) * 1000)
}

/// Whether the straight way from `a` to `b` passes no place in `taken` nearer than [`APART`], or than the body stood
/// from it at `at`, where its step aside began (#6182).
fn passes(a: Vec3, b: Vec3, at: Vec3, taken: &[(Vec3, Size)]) -> bool {
    taken
        .iter()
        .all(|&(t, _)| to_segment(a, b, t) >= len(t, at).min(APART))
}

/// A way aside is checked against the guard in steps of this, µm ([`guarded`]): longer than a walking step aside's
/// tick (1.4 m/s for 50 ms), so a step closes more in one of these than in a tick, and is held sooner.
pub const GUARD_STEP: i64 = 100_000;

/// Whether the guard would let a step aside walk the straight way from `a` to `b` past the places in `taken` (#6178,
/// [`Ladder::stepping_aside`]): in steps of [`GUARD_STEP`], none closes on a place by more than half the gap beyond
/// [`APART`], nor at all inside it. A way the guard would cut short leaves the body on the walker's way.
fn guarded(a: Vec3, b: Vec3, taken: &[(Vec3, Size)]) -> bool {
    let n = (len(a, b) + GUARD_STEP - 1) / GUARD_STEP;
    let at = |i: i64| {
        Vec3::new(
            a.x + (i128::from(b.x - a.x) * i128::from(i) / i128::from(n)) as i64,
            a.y,
            a.z + (i128::from(b.z - a.z) * i128::from(i) / i128::from(n)) as i64,
        )
    };
    (0..n).all(|i| {
        let (p, next) = (at(i), at(i + 1));
        taken.iter().all(|&(t, _)| {
            let (was, will) = (len(t, p), len(t, next));
            will >= was || was - will <= ((was - APART) / 2).max(0)
        })
    })
}

/// A walk refused `goal-unreachable` inside a body's room steps back by at most this, µm ([`back_out`]).
pub const BACK_MAX: i64 = 2_000_000;
/// The steps [`back_out`] tries grow by this, µm.
pub const BACK_STEP: i64 = 50_000;
/// How far apart the points [`Ladder::full_about`] looks at are, µm.
const FULL_STEP: i64 = 100_000;
/// The ways [`back_out`] tries, as (cos, sin) × 1000 of a turn from straight back: straight back first, then each
/// side by 30° more, to straight on.
const BACK_TURNS: [(i64, i64); 12] = [
    (1000, 0),
    (866, 500),
    (866, -500),
    (500, 866),
    (500, -866),
    (0, 1000),
    (0, -1000),
    (-500, 866),
    (-500, -866),
    (-866, 500),
    (-866, -500),
    (-1000, 0),
];
/// Of those a Soul with no way out stands inside of, this many are asked to step out instead, the nearest first
/// ([`Ladder::ask_others`]): two can shut it in from behind and one beside it. Who stands inside of more is in the
/// middle of a crowd, where one of them stepping makes no room.
const SHUT_BY: usize = 3;
/// Of those asked to step for another this many look for a place in one tick ([`Ladder::step_for_others`]): one look
/// among fifty who stand crowded takes up to a third of a millisecond.
const LOOKS: usize = 2;
/// How many at most look a tick for where to make room for those who get up ([`Ladder::room_to_rise`]).
const ROOM_LOOKS: usize = 8;
/// Each of [`BACK_TURNS`] alone.
const AS_THEY_ARE: &[(i64, i64)] = &[(1000, 0)];
/// Each of [`BACK_TURNS`] and those up to 15° to its sides, so every 5°: for a strip of ground too narrow for steps 30°
/// apart, an aisle between rows of seats say, whose walkable middle is a hand wide.
const EVERY_FIVE: &[(i64, i64)] = &[
    (1000, 0),
    (996, 87),
    (996, -87),
    (985, 174),
    (985, -174),
    (966, 259),
];

/// How near a body [`back_out`]'s way passes another, µm: one radius and slack, as the shoulder turn squeezes past
/// still bodies (`skills::route`, E16). A walker refused in the middle of a crowd (#5605's probe) is ringed by bodies
/// nearer than both radii, so no way out keeps them.
pub const BACK_SQUEEZE: i64 = skills::route::ROOM + skills::route::SLACK;

/// How near `p` the segment from `a` to `b` comes, on the plan, µm.
/// A step aside's way is checked on legal ground at least this often, µm ([`legal_way`]).
pub const WAY_STEP: i64 = 50_000;

/// Whether the straight way from `a` to `b` on `node`, checked at points [`WAY_STEP`] or less apart, ends on legal
/// ground and, once on it, never leaves it (#6187: a step cut on its way stands where it is cut). A body that starts
/// off it (in a doorway's opening, say) may step onto it, as a walk-out does.
fn legal_way(world: &impl Unstick, node: Id, a: Vec3, b: Vec3) -> bool {
    let n = len(a, b) / WAY_STEP + 1;
    let mut on = world.legal(node, a);
    for i in 1..=n {
        let p = Vec3::new(
            a.x + (i128::from(b.x - a.x) * i128::from(i) / i128::from(n)) as i64,
            b.y,
            a.z + (i128::from(b.z - a.z) * i128::from(i) / i128::from(n)) as i64,
        );
        let legal = world.legal(node, p);
        if on && !legal {
            return false;
        }
        on |= legal;
    }
    on
}

fn to_segment(a: Vec3, b: Vec3, p: Vec3) -> i64 {
    let (dx, dz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let l2 = dx * dx + dz * dz;
    if l2 == 0 {
        return len(a, p);
    }
    let t = (i128::from(p.x - a.x) * dx + i128::from(p.z - a.z) * dz).clamp(0, l2);
    let q = Vec3::new(a.x + (dx * t / l2) as i64, p.y, a.z + (dz * t / l2) as i64);
    len(q, p)
}

/// Where a walker of class `size` whose walk was refused `goal-unreachable` at `at` on `node` steps back to (#5711), so
/// that it stands with both bodies' room (both radii, as a spot place keeps from another's, #5605; each by its own
/// class, [`Size::apart_mm`], #6376) from every place in `taken`,
/// as a walk answered done does: the smallest step, up to [`BACK_MAX`] by [`BACK_STEP`]s, away from `goal` (the end
/// it could not reach) first and then turned each side ([`BACK_TURNS`]); a point on legal ground that `walks` says it
/// could walk to (#5628), whose straight way there never comes nearer a place in `taken` than it is now, or than
/// [`BACK_SQUEEZE`] if it is farther. None when it has that room already, or no such point is found: it stays where it
/// is.
pub fn back_out(
    world: &impl Unstick,
    node: Id,
    (at, size): (Vec3, Size),
    goal: Vec3,
    taken: &[(Vec3, Size)],
    walks: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    back_out_within(world, node, (at, size), goal, taken, BACK, |to| {
        On::of(walks(to))
    })
}

/// How a way out is looked for ([`back_out_within`]).
#[derive(Clone, Copy)]
struct How {
    /// The longest step, µm.
    limit: i64,
    /// The turns to the side of each of [`BACK_TURNS`].
    turns: &'static [(i64, i64)],
    /// Whether a way ends where it leaves legal ground, as a step aside does ([`legal_way`]).
    legal: bool,
}

/// How a Soul steps back out of others' room ([`Ladder::step_back`]).
const BACK: How = How {
    limit: BACK_MAX,
    turns: AS_THEY_ARE,
    legal: false,
};
/// How one steps out for another who has no way out ([`Ladder::step_for_others`]).
const FOR_ANOTHER: How = How {
    limit: BACK_MAX,
    turns: EVERY_FIVE,
    legal: true,
};

/// Whether the way from `a` to `b` passes `p` no nearer than `least`, which `a` is not nearer than ([`to_segment`]; asked of
/// many ways, most of which pass it far off or lead away from it, and those take no division).
fn passes_by(a: Vec3, b: Vec3, p: Vec3, least: i64) -> bool {
    let (dx, dz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let (px, pz) = (i128::from(p.x - a.x), i128::from(p.z - a.z));
    let (along, across) = (px * dx + pz * dz, px * dz - pz * dx);
    let (l2, far) = (dx * dx + dz * dz, i128::from(least) + 2);
    along <= 0 || across * across >= far * far * l2 || to_segment(a, b, p) >= least
}

/// What a point on a way out is for the one who steps ([`back_out_within`]).
#[derive(PartialEq)]
enum On {
    /// It may step there.
    Place,
    /// Not there, perhaps farther on.
    No,
    /// Not there nor farther on: something stands in the way.
    Shut,
}

impl On {
    fn of(may: bool) -> On {
        if may { On::Place } else { On::No }
    }
}

fn back_out_within(
    world: &impl Unstick,
    node: Id,
    (at, size): (Vec3, Size),
    goal: Vec3,
    taken: &[(Vec3, Size)],
    How {
        limit,
        turns,
        legal,
    }: How,
    on: impl Fn(Vec3) -> On,
) -> Option<Vec3> {
    let apart = |other: Size| size.apart_mm(other) * 1000;
    let nearest = taken
        .iter()
        .filter(|&&(t, other)| len(t, at) < apart(other))
        .min_by_key(|&&(t, _)| len(t, at))?
        .0;
    // Straight back: away from the goal, or (standing on it) away from the nearest body it is inside.
    let from = if len(at, goal) > 0 { goal } else { nearest };
    let n = i128::from(len(at, from));
    let (ux, uz, n) = if n == 0 {
        // On both the goal and another body's centre there is no preferred
        // direction. Start the same twelve guarded turns along positive x.
        (1000, 0, 1000)
    } else if n < 1000 {
        // A sub-millimetre offset has fewer units than the turn scale.
        // At one micrometre both components of a 30-degree turn would
        // round to zero. Scale before taking the length and rotating.
        let x = i128::from(at.x - from.x) * 1_000_000;
        let z = i128::from(at.z - from.z) * 1_000_000;
        (x, z, (x * x + z * z).isqrt())
    } else {
        (i128::from(at.x - from.x), i128::from(at.z - from.z), n)
    };
    // A queue can end at a narrow strip along the edge of a stairwell.
    // If the ordinary directions miss it, also try the floor axes. The
    // ordinary step's range and directions are unchanged.
    // The nearest first, each with how far it is: a step of a length meets nobody farther off than that and a room, so
    // it is held against the few about it and not against a whole crowd.
    let mut near: Vec<(i64, Vec3, i64)> = (taken.iter())
        .map(|&(t, other)| (len(t, at), t, apart(other)))
        .collect();
    near.sort_unstable_by_key(|&(d, t, _)| (d, t.x, t.z));
    let room = near.iter().map(|&(.., apart)| apart).max().unwrap_or(0);
    let legal = legal && world.legal(node, at);
    let look = |to: Vec3| {
        let within = len(at, to) + room + 1;
        let about = || near.iter().take_while(|&&(d, ..)| d <= within);
        if !about().all(|&(d, t, _)| passes_by(at, to, t, d.min(BACK_SQUEEZE))) {
            return On::Shut;
        }
        // The integer length above rounds down. A last step based on it
        // must still stay in the radius covered by the room scan.
        let clear = i128::from(to.x - at.x).pow(2) + i128::from(to.z - at.z).pow(2)
            <= i128::from(limit).pow(2)
            && about().all(|&(_, t, apart)| len(t, to) >= apart);
        match clear {
            true if world.legal(node, to) => on(to),
            true if legal => On::Shut,
            _ => On::No,
        }
    };
    // A way that passes somebody too near, or meets a wall, does so however much farther it goes.
    let mut shut = vec![false; BACK_TURNS.len() * turns.len()];
    for k in 1..=limit / BACK_STEP {
        let d = i128::from(k * BACK_STEP);
        for (i, (c, s)) in BACK_TURNS.into_iter().enumerate() {
            for (j, &(tc, ts)) in turns.iter().enumerate() {
                let way = i * turns.len() + j;
                if shut[way] {
                    continue;
                }
                let (c, s) = ((c * tc - s * ts) / 1000, (c * ts + s * tc) / 1000);
                let (c, s) = (i128::from(c), i128::from(s));
                let (rx, rz) = ((ux * c - uz * s) / 1000, (ux * s + uz * c) / 1000);
                let to = Vec3::new(at.x + (rx * d / n) as i64, at.y, at.z + (rz * d / n) as i64);
                match look(to) {
                    On::Place => return Some(to),
                    On::Shut => shut[way] = true,
                    On::No => {}
                }
            }
        }
    }
    if limit > BACK_MAX {
        for k in 1..=limit / BACK_STEP {
            let d = k * BACK_STEP;
            for (x, z) in [(d, 0), (-d, 0), (0, d), (0, -d)] {
                let to = Vec3::new(at.x + x, at.y, at.z + z);
                if look(to) == On::Place {
                    return Some(to);
                }
            }
        }
    }
    None
}

/// The point `who` steps straight out of the rooms in `taken` to ([`back_out`]), away from `goal` first, of those `may`
/// allows: on its own walkable surface all the way, and where a walk may end ([`rests_at`]), in one of the directions
/// `how` gives. The first on the ground where a link's queue stands is kept in `queue`, if asked for.
fn way_out(
    runner: &Runner,
    town: &Town,
    who: Id,
    goal: Vec3,
    taken: &[(Vec3, Size)],
    (how, queue): (How, Option<&Cell<Option<Vec3>>>),
    may: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let body = *runner.controller.body(who)?;
    let (node, at, size) = (node_of(&body), body.pose.position, size_of(runner, who));
    back_out_within(town, node, (at, size), goal, taken, how, |to| {
        if (how.legal && !legal_way(town, node, at, to)) || !town.walks_straight(&body, to) {
            return On::Shut;
        }
        if !(may(to) && town.may_walk_to(&body, to)) {
            return On::No;
        }
        let rests = rests_at(town, &body, (node, to), Some(goal));
        if let Some(q) = queue
            && !rests
            && q.get().is_none()
            && town.walk_spot(&body, node, to).is_some()
        {
            q.set(Some(to));
        }
        On::of(rests)
    })
}

/// Whether `body`, on its way to `goal`, may be stepped to `to` on `node` to stay (#9248): where a walk may end
/// ([`Town::walk_spot`]), and off the ground where a link's queue stands ([`skills::route::QUEUE_GROUND`], #9251) unless
/// `goal` is on it, as a walk ends.
fn rests_at(
    town: &Town,
    body: &crate::mover::Body,
    (node, to): (Id, Vec3),
    goal: Option<Vec3>,
) -> bool {
    let queue = |p| town.in_passage_by(body, node, p, skills::route::QUEUE_GROUND);
    town.walk_spot(body, node, to).is_some() && (!queue(to) || goal.is_some_and(queue))
}

/// Whether `way` leads `body` on from where it stands, each stretch of it straight on its own walkable ground.
fn holds_straight(town: &Town, mut body: crate::mover::Body, way: &[Vec3]) -> bool {
    way.iter().all(|&p| {
        let leads = p == body.pose.position
            || (town.may_walk_to(&body, p) && town.walks_straight(&body, p));
        body.pose.position = p;
        leads
    })
}

/// How far `who` stands from `other`, µm, where it stands inside of their room: nearer than both bodies' radii, on one node.
fn stands_inside(runner: &Runner, who: Id, other: Id) -> Option<i64> {
    let (a, b) = (runner.controller.body(who)?, runner.controller.body(other)?);
    let (p, q) = (a.pose.position, b.pose.position);
    let room = size_of(runner, who).apart_mm(size_of(runner, other)) * 1000;
    let near = node_of(a) == node_of(b) && (p.x - q.x).abs() < room && (p.z - q.z).abs() < room;
    near.then(|| len(p, q)).filter(|&d| d < room)
}

/// Whether `b` stands still with no walk, no move the host keeps in place, no seat and no order to stay, is not carried,
/// and is not among `outs`, walking out ([`Ladder::make_way`]).
fn stands_still(
    runner: &Runner,
    running: &BTreeSet<Id>,
    outs: &BTreeSet<Id>,
    b: &crate::mover::Body,
) -> bool {
    !running.contains(&b.id)
        && b.pose.support != Support::Slot
        && !runner.staying.contains(&b.id)
        && !runner.in_place.contains(&b.id)
        && !outs.contains(&b.id)
        && !runner.controller.carried(b.id)
}

/// Whether `body` holds something: by a running claim, or as the world's contacts say (#7756). What it only has in its hand,
/// a mug say, is neither.
pub fn holds(runner: &Runner, body: Id) -> bool {
    let claims = runner.controller.claims(body);
    runner.holding(body) || claims.is_none_or(|k| !k.running().is_empty())
}

/// Whether `body` holds nothing that a walk of its own would not end: on the ground in a posture it settled into, say
/// (C25), whose claim on its legs any walk ends.
pub fn walks_off(runner: &Runner, body: Id) -> bool {
    let ends = |i: &replica::bodies::Instance| {
        let ends = &i.shape.cancelled_by;
        ends.contains(&replica::bodies::Class::Locomotion)
    };
    let claims = runner.controller.claims(body);
    !runner.holding(body) && claims.is_some_and(|k| k.running().values().all(ends))
}

/// Each body's place and class (body, point, class), by node.
type PlacesByNode = BTreeMap<Id, Vec<(Id, Vec3, Size)>>;

/// A body's size class, as its controller slot holds it (standard for one it does not hold).
fn size_of(runner: &Runner, body: Id) -> Size {
    runner
        .controller
        .build(body)
        .map_or(Size::Standard, |b| b.size)
}

/// Whether two pieces touch: a corner of either lies on an edge of the other, within [`exits::ON`].
fn touch(a: &Piece, b: &Piece) -> bool {
    let bounds = |p: &Piece| {
        p.outline
            .iter()
            .flatten()
            .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |r, v| {
                let (x, z) = (i64::from(v[0]), i64::from(v[2]));
                [r[0].min(x), r[1].min(z), r[2].max(x), r[3].max(z)]
            })
    };
    let (ba, bb) = (bounds(a), bounds(b));
    let on = exits::ON;
    if ba[0] > bb[2] + on || bb[0] > ba[2] + on || ba[1] > bb[3] + on || bb[1] > ba[3] + on {
        return false;
    }
    let meets = |p: &Piece, q: &Piece| {
        p.outline.iter().flatten().any(|v| {
            let c = [i128::from(v[0]), i128::from(v[2])];
            q.outline.iter().any(|ring| {
                (0..ring.len()).any(|k| {
                    let (s, e) = (ring[k], ring[(k + 1) % ring.len()]);
                    let (s, e) = (
                        [i128::from(s[0]), i128::from(s[2])],
                        [i128::from(e[0]), i128::from(e[2])],
                    );
                    let d = [e[0] - s[0], e[1] - s[1]];
                    let dd = d[0] * d[0] + d[1] * d[1];
                    let t = ((c[0] - s[0]) * d[0] + (c[1] - s[1]) * d[1]).clamp(0, dd.max(1));
                    let n = if dd == 0 {
                        s
                    } else {
                        [s[0] + d[0] * t / dd, s[1] + d[1] * t / dd]
                    };
                    let (x, z) = (c[0] - n[0], c[1] - n[1]);
                    x * x + z * z <= i128::from(on * on)
                })
            })
        })
    };
    meets(a, b) || meets(b, a)
}

/// Of `bodies` (each with its abilities and its centre, µm, in the node's frame), the ones standing in water among
/// `pieces` (one node's dry and wet ground, mm): on water it may not use (`in-water`), or afloat with no way to a
/// shore (`no-shore`), in the order given.
pub fn in_water(pieces: &[Piece], bodies: &[(Id, Mask, Vec3)]) -> Vec<Finding> {
    // The wet pieces a shore is reached from: touching dry ground, or a wet piece that does.
    let mut shore: Vec<bool> = pieces.iter().map(|p| p.ground == Ground::Dry).collect();
    let mut grew = true;
    while grew {
        grew = false;
        for q in 0..pieces.len() {
            if !shore[q] && (0..pieces.len()).any(|o| shore[o] && touch(&pieces[q], &pieces[o])) {
                shore[q] = true;
                grew = true;
            }
        }
    }
    bodies
        .iter()
        .filter_map(|&(body, has, at)| {
            let q = exits::piece_of(pieces, at)?;
            let ground = pieces[q as usize].ground;
            let why = if ground == Ground::Dry {
                return None;
            } else if !may_stand(ground, has) {
                "in-water"
            } else if !shore[q as usize] {
                "no-shore"
            } else {
                return None;
            };
            Some(Finding {
                body,
                at,
                why,
                piece: Some(q),
            })
        })
        .collect()
}

/// How far from where it stands a walk-out looks for a point clear of other bodies, µm ([`Unstick::out_to`]).
pub const OUT_REACH: i64 = 5_000_000;

/// A walk-out's refusal when no point near is clear of other bodies, out of every pocket, by a clean line (#7145): the
/// body waits where it is, held, and is asked again ([`OUT_AGAIN`] later).
pub const NO_ROOM: &str = "no-room";

/// How long a walk-out refused [`NO_ROOM`] waits before it is asked again, µs: the others move on in that time, and
/// the search is not run each tick.
pub const OUT_AGAIN: Micros = 1_000_000;

/// How a walk that got where it was going comes to rest among the bodies there ([`Ladder::stand_apart`], #9248).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rest {
    /// It stands with both bodies' room from every other.
    Room,
    /// It is stepped to the nearest place that has that room.
    Stepping,
    /// No such place is near: the bodies whose room it stands in, nearest first.
    Crowded(Vec<Id>),
}

/// What the ladder reads of the world beyond walking's.
pub trait Unstick: World {
    /// When the owner of link `link` last let someone in or turned it, µs, if it takes it in turns.
    fn moved(&self, link: Id) -> Option<Micros>;
    /// What link `link` is, in plain words, for what a Soul is told.
    fn called(&self, link: Id) -> &'static str {
        let _ = link;
        "way through"
    }
    /// The far end of `link` for a body on `node` at `at`: its node and middle (µm, that node's frame).
    fn far_end(&self, link: Id, node: Id, at: Vec3) -> Option<(Id, Vec3)>;
    /// Point `p` of `from`'s frame in `to`'s (µm): where a walker on one side of a link stands, as the other side has it
    /// (#11875). A world that cannot tell names none between two nodes.
    fn seen_from(&self, from: Id, p: Vec3, to: Id) -> Option<Vec3> {
        (from == to).then_some(p)
    }
    /// Whether the two ends of `link` lie level: one apart in height by no more than a body steps over
    /// ([`crate::ground::STEP`]). Not where that is not known.
    fn level(&self, link: Id) -> bool {
        let _ = link;
        false
    }
    /// The nearest legal point on `node` to `at` (µm): `at` itself when it is legal.
    fn nearest(&self, node: Id, at: Vec3) -> Option<Vec3>;
    /// [`Unstick::nearest`] for `body` by its own size class's ground (#7129: a medium body walked out to a point
    /// only a standard body may stand on would be off its ground still). A world with one class answers `nearest`.
    fn nearest_for(&self, body: Id, node: Id, at: Vec3) -> Option<Vec3> {
        let _ = body;
        self.nearest(node, at)
    }
    /// Where body `body`, found off the ground on `node` at `at`, walks out to (the last rung, #7145): the nearest point
    /// its own size class may stand on that is not ground sealed off from the main ground, at least each pair's least
    /// distance from every point of `taken` (another body, or where one is going: the point and that distance, µm),
    /// and whose straight line from `at` leaves only what holds the body ([`leaves_only`]). None when no such point
    /// is near. A world with no pockets and no plan of its ground answers its nearest point when that is clear.
    fn out_to(&self, body: Id, node: Id, at: Vec3, taken: &[(Vec3, i64)]) -> Option<Vec3> {
        self.nearest_for(body, node, at)
            .filter(|&p| clear_of(p, taken))
    }
    /// Whether `at` is legal on `node`: its own nearest legal point. A world may answer it faster, never otherwise.
    fn legal(&self, node: Id, at: Vec3) -> bool {
        self.nearest(node, at).is_some_and(|q| len(q, at) == 0)
    }
    /// The open step links (walked, `links::Kind::Step`) with both ends on `node` (a flight of wide steps, each tread
    /// joined to the next, #6179) that have an end within `within` of `at`: each one's ends as (a, b) segments, the
    /// end nearer `at` first (µm, the node's frame). None in a world without them.
    fn steps(&self, node: Id, at: Vec3, within: i64) -> Vec<[(Vec3, Vec3); 2]> {
        let _ = (node, at, within);
        Vec::new()
    }
}

/// One rung climbed, or the last rung walked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rung {
    /// Routed again from where it stood.
    Reroute,
    /// Sent to the agent of still body `to`: make way.
    MakeWay { to: Id },
    /// Still body `body` stepped aside by the world, on node `node` from `from` to `to` (µm, that node's frame).
    StepAside {
        body: Id,
        node: Id,
        from: Vec3,
        to: Vec3,
    },
    /// Passes with a shoulder turn.
    Shoulder,
    /// Its order ended by name.
    Ended { name: &'static str, detail: String },
    /// Found on illegal ground on node `node` at `from`: walks to `to` (µm, that node's frame), collision off.
    WalkOut { node: Id, from: Vec3, to: Vec3 },
    /// Stands on legal ground again at `at`.
    WalkedOut { at: Vec3 },
}

impl Rung {
    /// The event's name.
    pub fn name(&self) -> &'static str {
        match self {
            Rung::Reroute => "reroute",
            Rung::MakeWay { .. } => "make-way",
            Rung::StepAside { .. } => "step-aside",
            Rung::Shoulder => "shoulder-turn",
            Rung::Ended { .. } => "order-ended",
            Rung::WalkOut { .. } => "walk-out",
            Rung::WalkedOut { .. } => "walked-out",
        }
    }
}

/// A record of the ladder: at world time `at`, body `who` (for its order `order`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub at: Micros,
    pub who: Id,
    pub order: Id,
    pub rung: Rung,
}

/// The least way left before a tick with a line has measured it (a new clock, or a new leg's end from a reroute).
const UNSET: i64 = i64::MAX;
/// How many of the corners a walker turned away from its progress remembers.
const GONE: usize = 4;

/// A walker's progress: its leg, the least way left to that leg's end (through the corner its line aims at), the
/// time without progress (µs) and the rungs climbed.
#[derive(Clone, Copy)]
struct Clock {
    leg: usize,
    /// [`UNSET`] until a tick with a line for the leg measures it.
    best: i64,
    /// The least way left at the last second's mark, where the walker stood then, and when that was.
    mark: i64,
    from: [i64; 2],
    at: Micros,
    idle: Micros,
    rung: u8,
    /// The corner aimed at (x and z µm), since when, the least distance to it while aimed at, and that at the last
    /// mark; whether the aim turned this second to a corner not turned back to.
    aim: Option<[i64; 2]>,
    aimed: Micros,
    near: i64,
    near_mark: i64,
    turned: bool,
    /// The last [`GONE`] corners turned away from: each, its least distance then, and when.
    gone: [([i64; 2], i64, Micros); GONE],
    /// The least way left when it last shrank by [`GAIN`], and when (the backstop): the way left through the corner aimed
    /// at, or the whole way's.
    long: (i64, Micros),
    /// The least left of its whole way, by every corner to come, when that last shrank by [`WAY_GAIN`]
    /// ([`UNSET`]: not measured).
    whole: i64,
    /// A reroute has given this clock a new leg's end.
    moved: bool,
    /// Back at a leg's end it had left, and not yet nearer it than it had been ([`Clock::back`]).
    behind: bool,
    /// The way left now, and at the last second's mark.
    way: i64,
    way_mark: i64,
}

impl Walker {
    /// A reroute led it away from the leg's end `to` on node `node`, where its clock stood at `clock`.
    fn leaves(&mut self, node: Id, to: Vec3, clock: Clock) {
        self.left.retain(|l| l.0 != (node, to));
        self.left.push(((node, to), clock));
    }
}

impl Clock {
    fn new(leg: usize, now: Micros) -> Clock {
        Clock {
            leg,
            best: UNSET,
            mark: UNSET,
            from: [0, 0],
            at: now,
            idle: 0,
            rung: 0,
            aim: None,
            aimed: Micros::MAX,
            near: UNSET,
            near_mark: UNSET,
            turned: false,
            gone: [([0, 0], 0, Micros::MIN); GONE],
            long: (UNSET, now),
            whole: UNSET,
            moved: false,
            behind: false,
            way: UNSET,
            way_mark: UNSET,
        }
    }

    /// A tick of the walker at `here` (x and z µm), its line aiming at `aim` on the way to its leg's end `end`
    /// (`None`: no line for this leg, the planner's answer pending). A tick with no line is no tick of walking (as
    /// the stall watch skips a walk aimed at its own place): its straight distance is no way left.
    fn seen(&mut self, now: Micros, here: [i64; 2], aim: Option<[i64; 2]>, end: [i64; 2]) {
        let Some(aim) = aim else {
            return;
        };
        let near = dist(here, aim);
        let left = near.saturating_add(dist(aim, end));
        if self.best == UNSET {
            // Measured from here; the backstop's time goes on.
            (self.best, self.mark, self.from, self.long.0) = (left, left, here, left);
        }
        self.behind &= left >= self.best;
        self.way = left;
        self.best = self.best.min(left);
        if self.best.saturating_add(GAIN) <= self.long.0 {
            self.long = (self.best, now);
        }
        if self.aim == Some(aim) {
            self.near = self.near.min(near);
            return;
        }
        // A new corner is measured from where the walker stands when it turns to it. One it turned away from within
        // [`LONG`] keeps the least distance it had then (after the stall watch's rule that a corner turned back to is
        // no new corner, kept longer and with its distance), so a walker going to and fro between corners gains on
        // none after its first swing.
        let back = self
            .gone
            .iter()
            .find(|g| g.0 == aim && g.2 > now - LONG)
            .map(|g| g.1);
        if let Some(old) = self.aim {
            self.gone.rotate_right(1);
            self.gone[0] = (old, self.near, now);
        }
        self.near = back.map_or(near, |b| b.min(near));
        (self.aim, self.aimed, self.near_mark, self.turned) =
            (Some(aim), now, self.near, back.is_none());
    }

    /// A second's mark, the walker at `here` at free speed `speed`. Progress is coming a quarter of that speed's
    /// worth nearer than ever by the way left, or, while the backstop holds, nearer the corner aimed at: aimed at the
    /// whole second, nearer than ever while aimed at; turned to this second, nearer than where it stood at the last
    /// mark. It takes the second off the time without progress (to no less than none); any other second adds itself, but
    /// one that brings a walker back ([`Clock::back`]) as much nearer than at the last mark: it is on its way again to
    /// where it had stood, which is neither. `whole` is what is left of its whole way, by every corner to come: a way
    /// round something can lead away from the leg's end for longer than [`LONG`], and one who walks it has less and
    /// less of it left, which keeps the backstop off. One who circles has not: each time round it is as long again.
    /// Nor has one who goes to and fro before others who stand in its way: another line there is shorter by a step, not
    /// by [`WAY_GAIN`].
    fn second(&mut self, now: Micros, here: [i64; 2], speed: i64, whole: Option<i64>) {
        let span = now - self.at;
        if let Some(w) = whole
            && (self.whole == UNSET || w.saturating_add(WAY_GAIN) <= self.whole)
        {
            if self.whole != UNSET {
                self.long.1 = now;
            }
            self.whole = w;
        }
        // At least 1 µm: a walker given no speed still climbs.
        let q = (speed * span / 4_000_000).max(1);
        let on_left = self.mark - self.best >= q;
        let on_corner = now - self.long.1 < LONG
            && self.aim.is_some_and(|aim| {
                if self.aimed <= self.at {
                    self.near_mark - self.near >= q
                } else {
                    self.turned && dist(self.from, aim) - dist(here, aim) >= q
                }
            });
        if on_left || on_corner {
            self.idle = (self.idle - span).max(0);
        } else if !(self.behind && self.way_mark.saturating_sub(self.way) >= q) {
            self.idle += span;
        }
        self.way_mark = self.way;
        (self.mark, self.near_mark, self.from, self.at, self.turned) =
            (self.best, self.near, here, now, false);
    }

    /// A reroute gave the walk a new leg's end: its way left is measured again at its next tick with a line, once a
    /// clock. Its time without progress, its rungs, the backstop's time and the corners it turned from are kept, so a
    /// walker going to and fro that is routed again and again still climbs (and a second new end is measured against
    /// the least way left so far).
    fn rerouted(&mut self) {
        if !self.moved {
            (self.moved, self.best, self.mark) = (true, UNSET, UNSET);
        }
    }

    /// This clock going on at `now` on leg `leg`, the walker at `here`: on its way again to the leg's end a reroute led it
    /// away from, from wherever the way round brought it. Until it is nearer than it had been, coming nearer costs it no
    /// time and gives it none.
    fn back(mut self, leg: usize, now: Micros, here: [i64; 2]) -> Clock {
        (self.leg, self.from, self.at, self.turned) = (leg, here, now, false);
        (self.behind, self.way, self.way_mark) = (true, UNSET, UNSET);
        self
    }
}

/// The distance between two points (x and z µm), µm; [`i64::MAX`] past that (no input overflows).
fn dist(a: [i64; 2], b: [i64; 2]) -> i64 {
    let d = |u: i64, v: i64| (i128::from(u) - i128::from(v)).unsigned_abs();
    let (x, z) = (d(a[0], b[0]), d(a[1], b[1]));
    x.checked_mul(x)
        .zip(z.checked_mul(z))
        .and_then(|(x, z)| x.checked_add(z))
        .and_then(|s| i64::try_from(s.isqrt()).ok())
        .unwrap_or(i64::MAX)
}

/// A walker as the ladder knows it: its order, free speed, goal (node and point, µm) and legs, the leg it walks, and
/// whether the controller was carrying it across a link at the last tick's end.
struct Walker {
    order: Id,
    speed: i64,
    goal: (Id, Vec3),
    legs: Vec<Leg>,
    leg: usize,
    carried: bool,
    /// Each leg's end (node and point) a reroute led it away from, and its clock there: led round over a link and back to
    /// it, the walk is on no new leg (#10258).
    left: Vec<((Id, Vec3), Clock)>,
}

/// A body the ladder steps on its own ground: a still one stepped aside ([`Ladder::make_way`]), each tick's step guarded
/// (#6178) and cut only on legal ground (#6187), or where it stands on its way back (#6196); or one stepped back out of
/// others' room ([`Ladder::carry_out`]). Either step ends once it has not moved the body for [`SECOND`] (#9409).
#[derive(Clone, Copy)]
struct Stepping {
    /// Its speed, µm/s.
    speed: i64,
    /// The last legal point it stood on.
    last: Vec3,
    /// Whether it is going back to `last`.
    back: bool,
    /// The walker it steps aside for and that walker's order (the walker's own id for a form's walk), and where its
    /// step began: a step the guard cuts is recorded on them, where the body stops.
    walker: Id,
    order: Id,
    from: Vec3,
    /// Where the ladder's track ends: a track that ends elsewhere is not the ladder's to end.
    to: Vec3,
    /// Where it stood when it last moved, and since when.
    seen: (Vec3, Micros),
}

/// The walker a make-way is for ([`Ladder::make_way`]): it (id, order, speed), where it stands (node, point), the line
/// it must clear (from where it stands to its leg's end, or to the corner it aims at), the corner it walks to next where
/// its way turns before that end, the link's far end it waits at, if any (node, point), and the corners of its way from
/// there on, that end first, where they are known.
struct Way {
    walker: (Id, Id, i64),
    at: (Id, Vec3),
    line: (Vec3, Vec3),
    turns: Option<Vec3>,
    far: Option<(Id, Vec3)>,
    on: Vec<Vec3>,
}

/// A step aside a make-way began: the body's node, from, to.
type Aside = (Id, Vec3, Vec3);

/// What one tick's make-ways read once (N17b), the first time a walker asks: nothing between moves a body, starts a
/// run or changes the walk-outs, so 1,000 bodies on a node do not read each other again for each walker.
#[derive(Default)]
struct Reads {
    /// The still bodies, as they stand now: body, node, point, and whether it holds a running claim (#6940).
    still: Option<Vec<(Id, Id, Vec3, bool)>>,
    /// Every body's place and class by node: what a step aside keeps apart from.
    placed: Option<PlacesByNode>,
}

/// A walker's way beyond the link it waits at: its leg's end there, when the planner was asked, and its corners once known.
struct WayOn {
    to: Vec3,
    asked: Micros,
    way: Option<Vec<Vec3>>,
}

/// One asked to step out of another's room ([`Ladder::ask_others`]), as a world keeps it for its next start
/// ([`Ladder::asks`]): that one's order and speed, and the points left of its way, once it has looked and steps. One who
/// steps back out of a room itself is its own asker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub order: Id,
    pub speed: i64,
    pub way: Vec<Vec3>,
}

/// Who is asked, and for whom.
pub type Asks = BTreeMap<(Id, Id), Asked>;

/// The ladder over one runner's walkers.
#[derive(Default)]
pub struct Ladder {
    walkers: BTreeMap<Id, Walker>,
    clocks: BTreeMap<Id, Clock>,
    /// The walk-outs under way.
    outs: BTreeSet<Id>,
    /// Every rung climbed, in order.
    pub log: Vec<Record>,
    /// Each walk planned again on changed ground (G3): who, when (µs of world time), and the name it ended by when no
    /// plan was found.
    pub replans: Vec<(Id, Micros, Option<&'static str>)>,
    /// Plans a tick for the stale walks of the ground change under way (0: none under way).
    spread: usize,
    /// Where still bodies stepped aside this tick are going (node, point and the body's class), so two are not sent to
    /// one place.
    aside: Vec<(Id, Vec3, Size)>,
    /// The still bodies being stepped aside ([`Stepping`]).
    stepping: BTreeMap<Id, Stepping>,
    /// Who is asked to step out of whose room, with that one's order and speed, until they have looked
    /// ([`Ladder::ask_others`]).
    for_others: BTreeMap<(Id, Id), (Id, i64)>,
    /// Those of [`Ladder::stepping`] who step because they were asked so.
    gone_for: BTreeSet<Id>,
    /// Who stood on the line of each walk this ended `goal-unreachable`, by its order, read before the ending let the line
    /// go: those who could step aside ([`Ladder::closers`], #9344) and those in their places
    /// ([`Ladder::placed_closers`]). The caller takes them as it answers the walk.
    pub closed: BTreeMap<Id, (OnLine, OnLine)>,
    /// #11082: the same by the walker, the nearest first, until it walks again: what sent it there by the world's own
    /// rule, with no order that is answered, says who kept it from its place.
    pub shut: BTreeMap<Id, Vec<Id>>,
    /// Who stands for something on its way that goes by, as long as an end of that is known (#4932): no rung for them,
    /// and their time without progress begins anew after it. The caller says who.
    pub let_by: BTreeSet<Id>,
    /// The walks that stand before a way at whose end somebody lies ([`lying`], #11528).
    lying: BTreeMap<Id, lying::Lying>,
    /// Whether the caller answers [`Ladder::lie_before`]: the world walks one who sleeps out of a way. Else such a walk
    /// ends.
    pub asks_who_lies: bool,
    /// The way each walker takes beyond the link it waits at, as a served world's planner was asked for it.
    ways_on: BTreeMap<Id, WayOn>,
    /// What to ask the planner for that, with this tick's other questions: the body as it will stand off the link, and its
    /// leg's end there. The caller takes them, and gives the answers to [`Ladder::ways_found`].
    pub way_asks: Vec<(crate::mover::Body, Vec3)>,
    /// A served world's ladder (`worldd`, 0.133 N1): no route search on the clock thread; the reroute rung asks the
    /// world's planner again ([`Ladder::served`]).
    served: bool,
}

/// Where a track from `p` through the points of `line` reaches after `reach` µm, as the controller advances one (on
/// the plan; the height of the point it is going to).
fn along(mut p: Vec3, line: &[Vec3], mut reach: i64) -> Vec3 {
    for &next in line {
        let d = len(p, next);
        if d <= reach {
            reach -= d;
            p = next;
            continue;
        }
        return Vec3::new(
            p.x + (i128::from(next.x - p.x) * i128::from(reach) / i128::from(d)) as i64,
            next.y,
            p.z + (i128::from(next.z - p.z) * i128::from(reach) / i128::from(d)) as i64,
        );
    }
    p
}

fn len(a: Vec3, b: Vec3) -> i64 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    (d(a.x, b.x) + d(a.z, b.z)).isqrt() as i64
}

/// Whether `p` is at least each pair's least distance from every point of `taken` (the point and that distance, µm).
pub fn clear_of(p: Vec3, taken: &[(Vec3, i64)]) -> bool {
    taken.iter().all(|&(t, apart)| len(t, p) >= apart)
}

/// How far apart, µm, [`leaves_only`] reads the ground along a walk-out's line: under half a body's width, so no
/// ground a body may stand on lies between two reads unseen.
const OUT_READ: i64 = 50_000;

/// Whether the straight line from `from` to `to` leaves only what holds a body at `from` (#7145): once on ground it
/// may stand on (`stands`), it stays on such ground to `to`, so a walk-out never crosses that ground into another
/// thing's boxes or a wall. Read every [`OUT_READ`] along the line, and at `to`.
pub fn leaves_only(from: Vec3, to: Vec3, stands: &dyn Fn(Vec3) -> bool) -> bool {
    let whole = len(from, to);
    let n = whole / OUT_READ + 1;
    let mut on = false;
    for k in 1..=n {
        let p = Vec3::new(
            from.x + (i128::from(to.x - from.x) * i128::from(k) / i128::from(n)) as i64,
            to.y,
            from.z + (i128::from(to.z - from.z) * i128::from(k) / i128::from(n)) as i64,
        );
        let here = stands(p);
        if on && !here {
            return false;
        }
        on |= here;
    }
    true
}

impl Ladder {
    pub fn new() -> Ladder {
        Ladder::default()
    }

    /// A ladder for a served world, whose routes are searched off the clock (K18b): the reroute rung lets go the walk's
    /// granted place, so the runner asks the planner for its place and legs again from where it stands, and the walk
    /// is given them a tick later ([`Ladder::routed`]).
    pub fn served() -> Ladder {
        Ladder {
            served: true,
            ..Ladder::default()
        }
    }

    /// `who`'s walk, for the order the ladder keeps, was given new legs from where it stands (a served world's planner
    /// answered its reroute): it walks them from the first, and keeps its least way left to its leg's end, as a reroute
    /// does (#3168); a new leg's end is measured again once a clock ([`Clock::rerouted`]).
    pub fn routed(&mut self, runner: &Runner, who: Id, legs: Vec<Leg>) {
        let Some(w) = self.walkers.get_mut(&who) else {
            return;
        };
        let old = w.legs.get(w.leg).copied();
        (w.legs, w.leg) = (legs, 0);
        if let (Some(c), Some(first), Some(body)) = (
            self.clocks.get_mut(&who),
            w.legs.first().copied(),
            runner.controller.body(who),
        ) {
            c.leg = 0;
            if old.is_none_or(|l| l.to != first.to) {
                if let Some(old) = old {
                    w.leaves(node_of(body), old.to, *c);
                }
                c.rerouted();
            }
        }
    }

    /// Keeps a walker the runner walks along `legs` for the order `order`, at free speed `speed`, to `goal` on
    /// `node`, for routing it again.
    pub fn add(&mut self, who: Id, order: Id, speed: i64, node: Id, goal: Vec3, legs: Vec<Leg>) {
        // A new walk is a new leg: its clock starts again.
        self.clocks.remove(&who);
        self.shut.remove(&who);
        self.walkers.insert(
            who,
            Walker {
                order,
                speed,
                goal: (node, goal),
                legs,
                leg: 0,
                carried: false,
                left: Vec::new(),
            },
        );
    }

    /// The order the ladder keeps `who`'s walk for.
    pub fn order(&self, who: Id) -> Option<Id> {
        self.walkers.get(&who).map(|w| w.order)
    }

    /// Lets go every walker whose run has ended and that is not walking out (a served world keeps no walk it no longer
    /// runs).
    pub fn forget_ended(&mut self, runner: &Runner) {
        let running = runner.running_bodies();
        let outs = &self.outs;
        self.walkers
            .retain(|who, _| running.contains(who) || outs.contains(who));
        let walkers = &self.walkers;
        self.clocks.retain(|who, _| walkers.contains_key(who));
        self.ways_on.retain(|who, _| walkers.contains_key(who));
        let walks = |who: &Id, order: Id| walkers.get(who).is_some_and(|w| w.order == order);
        self.lying.retain(|who, l| walks(who, l.order));
        self.shut
            .retain(|who, _| runner.controller.body(*who).is_some());
    }

    /// Who closes the way of `who`'s walk (#9344, [`crate::walk::stall::closers`]): those on the line to the corner it
    /// aims at on its way to its leg's end. That is the line it has, or, while it steps round somebody or its legs are
    /// asked for again, the last one the ladder watched. `None` unless the walk has made no progress for [`REROUTE`] (one
    /// that walks freely is in nobody's hands) and with no line. One the ground keeps it from walking up to (a wall put up
    /// since, between the two) is left out. At a link those who stand at its far end close the way too (#11875): alone
    /// they do while it waits for its turn there or is held at the link's end. No route is searched.
    pub fn closers(&self, runner: &Runner, town: &Town, who: Id) -> Option<OnLine> {
        self.on_line(runner, town, who, false)
    }

    /// [`Ladder::closers`] of those held in a place of a thing (#10423, [`crate::walk::stall::placed_closers`]).
    pub fn placed_closers(&self, runner: &Runner, town: &Town, who: Id) -> Option<OnLine> {
        self.on_line(runner, town, who, true)
    }

    /// Where `who`, at `p` on `node`, comes off the link it waits for, is held at or has come up to: the floor and the
    /// point there.
    fn beyond(
        &self,
        runner: &Runner,
        town: &Town,
        who: Id,
        (node, p): (Id, Vec3),
    ) -> Option<(Id, Vec3)> {
        // A held carry: where it lands is what it waits at (#6263). One at its link's end is held by whoever stands
        // beyond it, waiting its turn or not (#10258).
        if runner.controller.carrying(who).is_some() {
            return runner.controller.lands_at(who);
        }
        town.far_end(self.link_at(runner, who, p)?, node, p)
    }

    /// The link `who`, at `p`, is carried along, waits for or has come up to.
    fn link_at(&self, runner: &Runner, who: Id, p: Vec3) -> Option<Id> {
        let waits = || waiting(runner.fields.get(&who)).map(|(l, _)| l);
        let at_link = || {
            let (_, leg) = self.leg(who)?;
            leg.link
                .filter(|_| len(p, leg.to) <= skills::route::NEAR_LINK)
        };
        (runner.controller.carrying(who))
            .or_else(waits)
            .or_else(at_link)
    }

    /// Where `body`'s walk goes on floor `floor` once it is off the link that ends there at `end`: it as it will stand
    /// there, and its next leg's end. None on the open ground, where a walk goes round whoever stands there, and on a last
    /// leg.
    fn next_leg(
        &self,
        town: &Town,
        body: &crate::mover::Body,
        far: (Id, Vec3),
    ) -> Option<(crate::mover::Body, Vec3)> {
        let w = self.walkers.get(&body.id)?;
        let leg = w.legs.get(w.leg + 1).filter(|_| far.0 != town.ground)?;
        Some((town.stood_at(body, far)?, leg.to))
    }

    /// Asks for the way of `body`'s walk beyond the link it waits at ([`Ladder::next_leg`]), when it is not asked for or has
    /// gone a [`SECOND`] with no answer. The planner keeps one answer a body, so this may take the place of one to the
    /// walk's own question; the walk asks again the next round. It cannot be kept from its line so: this asks at most once a
    /// second, only between [`REROUTE`] and [`SHOULDER`] without progress, and never again once answered.
    fn ask_way_on(
        &mut self,
        now: Micros,
        body: &crate::mover::Body,
        next: (crate::mover::Body, Vec3),
    ) {
        let known = self.ways_on.get(&body.id).filter(|w| w.to == next.1);
        if known.is_none_or(|w| w.way.is_none() && now - w.asked >= SECOND) {
            let way = WayOn {
                to: next.1,
                asked: now,
                way: None,
            };
            self.ways_on.insert(body.id, way);
            self.way_asks.push(next);
        }
    }

    /// The lines a served world's planner found, by walker ([`Ladder::way_asks`]): each that answers a question of the
    /// ladder's is kept for the walker's make-way.
    pub fn ways_found(&mut self, found: &Found) {
        for (who, w) in &mut self.ways_on {
            if let Some((to, Ok(line))) = found.get(who)
                && *to == w.to
            {
                w.way = Some(line.corners());
            }
        }
    }

    /// The corners of the way of `body`'s walk beyond the link that ends at `far`, that end first: none where it is not
    /// known. A served world's was asked of its planner while the walker waited; another searches it here.
    fn way_on(&self, town: &mut Town, body: &crate::mover::Body, far: (Id, Vec3)) -> Vec<Vec3> {
        let Some((there, to)) = self.next_leg(town, body, far) else {
            return Vec::new();
        };
        if self.served {
            let known = self.ways_on.get(&body.id).filter(|w| w.to == to);
            return known.and_then(|w| w.way.clone()).unwrap_or_default();
        }
        town.line(&there, to).map_or(Vec::new(), |l| l.corners())
    }

    /// [`Ladder::closers`] of those at the far end of the link `who` is at, those in a place of a thing or the others.
    fn closers_beyond(
        &self,
        runner: &Runner,
        town: &Town,
        who: Id,
        placed: bool,
    ) -> Option<OnLine> {
        let on = &runner.controller;
        let body = on.body(who)?;
        let (node, p) = (node_of(body), body.pose.position);
        let (floor, end) = self.beyond(runner, town, who, (node, p))?;
        let from = town.seen_from(node, p, floor)?;
        let mut by: OnLine = on
            .near()
            .bodies_within(floor, [end.x, end.z], ROOM)
            .into_iter()
            .filter_map(|(id, _)| {
                let b = on.body(id).filter(|_| id != who)?;
                let here = (b.pose.support == Support::Slot) == placed;
                (here && waiting(runner.fields.get(&id)).is_none()).then(|| {
                    let far = len(from, b.pose.position);
                    (id, far, b.linear == Vec3::ZERO)
                })
            })
            .collect();
        by.sort_unstable_by_key(|&(id, far, _)| (far, id));
        Some(by)
    }

    fn on_line(&self, runner: &Runner, town: &Town, who: Id, placed: bool) -> Option<OnLine> {
        self.clocks.get(&who).filter(|c| c.idle >= REROUTE)?;
        let on = &runner.controller;
        let beyond = self.closers_beyond(runner, town, who, placed);
        if waiting(runner.fields.get(&who)).is_some() || on.carrying(who).is_some() {
            return beyond;
        }
        let body = on.body(who)?;
        let (node, p) = (node_of(body), body.pose.position);
        let (_, leg) = self.leg(who)?;
        let aim = self.next_aim(town, who, node, leg.to)?;
        let closers = match placed {
            true => crate::walk::stall::placed_closers,
            false => crate::walk::stall::closers,
        };
        let mut by = closers(on, who, node, [p.x, p.z], aim);
        // Up to it is nearer than both bodies' radii: with a wall between them they stand farther apart than that.
        let radius = |b: Id| size_of(runner, b).radius_mm() * 1000;
        by.retain(|&(id, _, _)| {
            on.body(id).is_some_and(|b| {
                let at = crate::host::near_point(on, b);
                town.walks_within(body, at, radius(who) + radius(id) - 1)
            })
        });
        for b in beyond.into_iter().flatten() {
            if !by.iter().any(|(id, ..)| *id == b.0) {
                by.push(b);
            }
        }
        Some(by)
    }

    /// The corner that `who`, on `node`, walks to next on its leg to `end`, x and z µm in that node's frame; once the
    /// line is forgotten, the one it aimed at last.
    fn next_aim(&self, town: &Town, who: Id, node: Id, end: Vec3) -> Option<[i64; 2]> {
        town.next_corner_toward(who)
            .filter(|&(n, _, to)| n == node && to == Some([end.x, end.z]))
            .map(|(_, aim, _)| aim)
            .or_else(|| self.clocks.get(&who)?.aim)
    }

    /// The leg `who` walks as the ladder keeps it: its index in the route and the leg.
    pub fn leg(&self, who: Id) -> Option<(usize, Leg)> {
        let w = self.walkers.get(&who)?;
        Some((w.leg, *w.legs.get(w.leg)?))
    }

    /// The node that `who`'s walk goes to, while the ladder keeps one (#11082).
    pub fn goes_to(&self, who: Id) -> Option<Id> {
        self.walkers.get(&who).map(|w| w.goal.0)
    }

    /// Whether every walk has ended (arrived or by name) and no walk-out is under way.
    pub fn done(&self, runner: &Runner) -> bool {
        self.outs.is_empty() && runner.runs.is_empty()
    }

    /// Whether still body `body` is being stepped aside, its next step guarded (#6178).
    pub fn stepping_aside(&self, body: Id) -> bool {
        self.stepping.get(&body).is_some_and(|e| e.walker != body)
    }

    fn record(&mut self, at: Micros, who: Id, order: Id, rung: Rung) {
        self.log.push(Record {
            at,
            who,
            order,
            rung,
        });
    }

    /// Ends `who`'s order by name: its run ends, and the record says why.
    fn end(&mut self, runner: &mut Runner, who: Id, order: Id, name: &'static str, detail: String) {
        runner.end(who, named(name));
        self.clocks.remove(&who);
        self.record(runner.now, who, order, Rung::Ended { name, detail });
    }

    /// Steps `who`, whose walk toward `goal` was just refused `goal-unreachable`, back out of every body's room by
    /// [`back_out`] (#5711), at its walking speed in a straight line, as a step aside: recorded on it, as the body
    /// moved. The room is kept from every body on its node (one the world is carrying, where it lands), every place
    /// granted there, and the points bodies stepped aside this tick go to; none from a crew's member, nor from a walk
    /// to a place of the same `thing` (#5605's two places of one thing). Its straight way there stays on its own
    /// walkable surface ([`Town::walks_straight`]): it never crosses a wall or a fence, and ends where a walk may
    /// ([`Town::walk_spot`]), in no doorway and on no stair's end (#9248). A crew's member is not stepped
    /// back: the world keeps it at its grip. Returns where it is carried to, if anywhere.
    #[allow(clippy::too_many_arguments)]
    pub fn step_back(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        who: Id,
        order: Id,
        speed: i64,
        goal: Vec3,
        thing: Option<Id>,
    ) -> Option<Vec3> {
        if runner.in_crew(who) {
            return None;
        }
        let taken = self.rooms_about(runner, who, thing, BACK_MAX);
        self.step_out(runner, town, (who, order, speed), goal, &taken, |_| true)
    }

    /// Whether `who` stands in the room of anybody [`Ladder::step_back`] would step it out of.
    pub fn in_a_room(&self, runner: &Runner, who: Id) -> bool {
        let Some(at) = runner.controller.body(who).map(|b| b.pose.position) else {
            return false;
        };
        let size = size_of(runner, who);
        (self.rooms_about(runner, who, None, 0).iter())
            .any(|&(p, s)| len(p, at) < size.apart_mm(s) * 1000)
    }

    /// Who fills the ground within `within` of `about` (a point in `who`'s node's frame) for `who` (#9248): none where
    /// nobody is, or it has a place there with both bodies' room, of those a walk of it may end at and has a way to
    /// ([`Town::walk_spot`]), looked for all round the point and not from where it stands. Else those whose room
    /// reaches there, one still on its way to its own place among them, the nearest to the point first.
    pub fn full_about(
        &self,
        runner: &Runner,
        town: &Town,
        who: Id,
        (about, within): (Vec3, i64),
    ) -> Option<Vec<Id>> {
        let body = runner.controller.body(who)?;
        let (node, size) = (node_of(body), size_of(runner, who));
        let landing = |b: &crate::mover::Body| {
            let there = runner.controller.lands_at(b.id);
            let (n, p) = there.unwrap_or((node_of(b), b.pose.position));
            (n == node && b.id != who).then_some((b.id, p))
        };
        let granted = runner.granted.iter().filter(|(id, _)| {
            **id != who
                && !runner.overflow.contains(id)
                && runner.asks.get(id).is_some_and(|(t, _)| t.node == node)
        });
        let room = |id: Id| size.apart_mm(size_of(runner, id)) * 1000;
        let mut taken: Vec<(i64, Id, Vec3)> = runner
            .controller
            .bodies()
            .filter_map(landing)
            .chain(granted.map(|(&id, &p)| (id, p)))
            .map(|(id, p)| (len(p, about), id, p))
            .filter(|&(d, id, _)| d < within + room(id))
            .collect();
        let steps = within / FULL_STEP;
        let free = (-steps..=steps)
            .flat_map(|x| (-steps..=steps).map(move |z| (x * FULL_STEP, z * FULL_STEP)))
            .map(|(x, z)| Vec3::new(about.x + x, body.pose.position.y, about.z + z))
            .filter(|&p| len(p, about) <= within)
            .filter(|&p| taken.iter().all(|&(_, id, t)| len(t, p) >= room(id)))
            .any(|p| town.walk_spot(body, node, p).is_some());
        if free {
            return None;
        }
        taken.sort_unstable_by_key(|&(d, id, _)| (d, id));
        let mut there: Vec<Id> = Vec::new();
        for (_, id, _) in taken {
            if !there.contains(&id) {
                there.push(id);
            }
        }
        (!there.is_empty()).then_some(there)
    }

    /// The places whose room `who` keeps out of when it is stepped out of a crowd ([`Ladder::step_back`] says which),
    /// each with its body's class, within the range of the step plus standing room.
    fn rooms_about(
        &self,
        runner: &Runner,
        who: Id,
        thing: Option<Id>,
        limit: i64,
    ) -> Vec<(Vec3, Size)> {
        let Some(body) = runner.controller.body(who) else {
            return Vec::new();
        };
        let (node, at, size) = (node_of(body), body.pose.position, size_of(runner, who));
        let keeps = |id: Id| {
            id != who && !runner.in_crew(id) && (thing.is_none() || runner.thing_of(id) != thing)
        };
        let bodies = runner
            .controller
            .bodies()
            .filter(|b| keeps(b.id))
            .map(|b| {
                let (n, p) = runner
                    .controller
                    .lands_at(b.id)
                    .unwrap_or((node_of(b), b.pose.position));
                (n, p, size_of(runner, b.id))
            })
            .filter(|&(n, _, _)| n == node)
            .map(|(_, p, s)| (p, s));
        let granted = runner
            .granted
            .iter()
            .filter(|&(&id, _)| {
                !runner.overflow.contains(&id)
                    && keeps(id)
                    && runner.asks.get(&id).is_some_and(|(t, _)| t.node == node)
            })
            .map(|(&id, &p)| (p, size_of(runner, id)));
        let aside = self
            .aside
            .iter()
            .filter(|&&(n, _, _)| n == node)
            .map(|&(_, p, s)| (p, s));
        bodies
            .chain(granted)
            .chain(aside)
            .filter(|&(p, s)| len(p, at) <= limit + size.apart_mm(s) * 1000)
            .collect()
    }

    /// Steps `who` straight out of the rooms in `taken` by [`back_out`], away from `goal` first, to a point `may` allows.
    fn step_out(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        (who, order, speed): (Id, Id, i64),
        goal: Vec3,
        taken: &[(Vec3, Size)],
        may: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let to = way_out(runner, town, who, goal, taken, (BACK, None), may)?;
        self.carry_out(runner, (who, order, speed), vec![to])
    }

    /// `who` stopped inside others' room and has no way out of it ([`Ladder::step_back`]: at the blind end of a lane, say,
    /// or in an aisle between rows of seats where somebody got up behind it): whoever it stands inside of is asked to
    /// step out instead ([`Ladder::step_for_others`]), the nearest [`SHUT_BY`] of those [`Ladder::may_step`] allows, and
    /// none at a place of the same `thing`.
    pub fn ask_others(
        &mut self,
        runner: &Runner,
        (who, order, speed): (Id, Id, i64),
        thing: Option<Id>,
    ) {
        if runner.in_crew(who) {
            return;
        }
        let running = runner.running_bodies();
        let mut inside: Vec<(i64, Id)> = (runner.controller.bodies())
            .filter(|b| b.id != who && (thing.is_none() || runner.thing_of(b.id) != thing))
            .filter_map(|b| Some((stands_inside(runner, who, b.id)?, b.id)))
            .filter(|&(_, id)| self.may_step(runner, &running, id))
            .collect();
        inside.sort_unstable();
        inside.truncate(SHUT_BY);
        let asks = inside
            .into_iter()
            .map(|(_, id)| ((id, who), (order, speed)));
        self.for_others.extend(asks);
    }

    /// Those asked to step out of somebody's room who have not looked yet, and those on their way out of one: asked so,
    /// or stepping back themselves ([`Ladder::step_back`]).
    pub fn asks(&self, runner: &Runner) -> Asks {
        let asked = |order, speed, way| Asked { order, speed, way };
        let waiting = (self.for_others.iter())
            .map(|(&pair, &(order, speed))| (pair, asked(order, speed, Vec::new())));
        let going = (self.stepping.iter())
            .filter(|&(id, s)| s.walker == *id || self.gone_for.contains(id))
            .filter_map(|(&id, s)| {
                let way = runner.controller.track_line(id)?;
                (way.last() == Some(&s.to))
                    .then(|| ((id, s.walker), asked(s.order, s.speed, way.to_vec())))
            });
        waiting.chain(going).collect()
    }

    /// The asks a world had when it stopped, at its next start: each who had not looked yet looks when its turn comes, and
    /// each who was on its way goes on along the rest of it. Where that no longer holds on the ground as it is now, it
    /// stays where it is and looks anew.
    pub fn asked_before(&mut self, runner: &mut Runner, town: &Town, asks: &Asks) {
        let running = runner.running_bodies();
        let mut anew = Vec::new();
        for (&(id, who), Asked { order, speed, way }) in asks {
            let by = (who, *order, *speed);
            let Some(to) = way.last() else {
                self.for_others.insert((id, who), (*order, *speed));
                continue;
            };
            let Some(body) = runner.controller.body(id).copied() else {
                continue;
            };
            if body.pose.position == *to || !stands_still(runner, &running, &self.outs, &body) {
                continue;
            }
            if !holds_straight(town, body, way) {
                anew.push((id, by));
            } else if self.led_along(runner, by, id, way.clone()).is_some() && id != who {
                self.gone_for.insert(id);
            }
        }
        // Once all the others are on their way: a look keeps clear of where they go.
        for (id, (who, order, speed)) in anew {
            if id != who {
                self.for_others.insert((id, who), (order, speed));
                continue;
            }
            let Some(at) = runner.controller.body(id).map(|b| b.pose.position) else {
                continue;
            };
            let out = self.step_back(runner, town, id, order, speed, at, None);
            if out.is_none() {
                self.ask_others(runner, (id, order, speed), None);
            }
        }
    }

    /// Whether `id` may be asked to step for another, as a make-way asks ([`Ladder::make_way`]): still, no order to stay,
    /// nothing in its hands, in no crew. One who sits or lies on the ground gets up for it.
    fn may_step(&self, runner: &Runner, running: &BTreeSet<Id>, id: Id) -> bool {
        let still = |b| stands_still(runner, running, &self.outs, b);
        runner.controller.body(id).is_some_and(still) && !holds(runner, id) && !runner.in_crew(id)
    }

    /// Those asked to step out of somebody's room ([`Ladder::ask_others`]) look for a place, [`LOOKS`] of them a tick, by
    /// their ids: when a crowd arrives together, many are asked at once. One steps away from the one it stands inside of,
    /// if it still does and may, by the rule of a step back. Each looks every 5°, and with no other place steps onto the
    /// ground where a link's queue stands: an aisle is narrow, and can be that ground from end to end, and standing there
    /// is better than standing in somebody. Each is recorded on that one, as a make-way's step. Returns who steps, from
    /// where to where.
    pub fn step_for_others(&mut self, runner: &mut Runner, town: &Town) -> Vec<(Id, Vec3, Vec3)> {
        let (mut moved, mut looks) = (Vec::new(), 0);
        if self.for_others.is_empty() {
            return moved;
        }
        let running = runner.running_bodies();
        while looks < LOOKS
            && let Some(((id, who), (order, speed))) = self.for_others.pop_first()
        {
            if stands_inside(runner, who, id).is_none() || !self.may_step(runner, &running, id) {
                continue;
            }
            let Some(at) = runner.controller.body(who).map(|b| b.pose.position) else {
                continue;
            };
            looks += 1;
            let taken = self.rooms_about(runner, id, None, BACK_MAX);
            let queue = Cell::new(None);
            let how = (FOR_ANOTHER, Some(&queue));
            let out = way_out(runner, town, id, at, &taken, how, |_| true);
            let step = (out.or(queue.get()))
                .and_then(|to| self.led_along(runner, (who, order, speed), id, vec![to]));
            // It looked all round: whoever else asked it gets the same answer.
            self.for_others.retain(|&(asked, _), _| asked != id);
            let Some((node, from, to)) = step else {
                continue;
            };
            self.gone_for.insert(id);
            self.guard_step(runner, town, id);
            let rung = Rung::StepAside {
                body: id,
                node,
                from,
                to,
            };
            self.record(runner.now, who, order, rung);
            moved.push((id, from, to));
        }
        moved
    }

    /// Who stands in the way of somebody getting up out of a place makes room (#12300, [`Slots::waits_for_room`]): each in
    /// that way is stepped straight out of it, away from it, to where a walk may end with everybody's room, coming no
    /// nearer to anybody than two bodies' room. One whom others shut in has them asked first: each steps off the spot it
    /// is on, away from the way, so a crowd opens from outside inwards. Asked are only those a make-way may ask
    /// ([`Ladder::may_step`]); when none of them can, and nobody walks there, the one who waits is told so and gets up as it
    /// is. At most [`ROOM_LOOKS`] look a tick, whoever waits, in the order of those who wait.
    pub fn room_to_rise(&mut self, runner: &mut Runner, town: &Town, slots: &mut Slots) {
        let waits = slots.shut_in();
        if waits.is_empty() {
            return;
        }
        let running = runner.running_bodies();
        let mut looks = 0;
        for (&riser, w) in waits.iter_mut().filter(|(_, w)| !w.given_up) {
            let size = size_of(runner, riser);
            while looks < ROOM_LOOKS
                && let Some(id) = w.ask.pop()
            {
                let Some(b) = runner.controller.body(id).copied() else {
                    continue;
                };
                let goes = (runner.controller.input(id)).is_some_and(|i| i.velocity != Vec3::ZERO);
                if goes || runner.controller.carried(id) {
                    w.moving = true;
                    continue;
                }
                if !self.may_step(runner, &running, id) {
                    continue;
                }
                looks += 1;
                let at = b.pose.position;
                let (from, to) = w.line;
                let on = crate::spots::on_segment(at, from, to);
                let on = Vec3::new(on.x, at.y, on.z);
                let apart = size_of(runner, id).apart_mm(size) * 1000;
                let others = self.rooms_about(runner, id, None, BACK_MAX);
                let mut taken = others.clone();
                // Out of the way; or, for one who only shuts another in, off the spot it is on.
                let in_way = len(at, on) < apart;
                taken.push((if in_way { on } else { at }, size));
                let may = |p: Vec3| {
                    to_segment(from, to, p) >= apart
                        && (others.iter())
                            .all(|&(t, _)| to_segment(at, p, t) >= len(t, at).min(APART))
                };
                let out = way_out(runner, town, id, on, &taken, (FOR_ANOTHER, None), may);
                let by = (riser, riser, crate::gaits::WALK.speed);
                let step = out.and_then(|to| self.led_along(runner, by, id, vec![to]));
                let Some((node, from, to)) = step else {
                    // Those beyond it are asked, the farthest first.
                    let far = len(at, on);
                    let mut beyond: Vec<(i64, Id)> = (runner.controller.near())
                        .bodies_within(node_of(&b), [at.x, at.z], 2 * APART)
                        .into_iter()
                        .filter(|(o, _)| *o != riser && !w.seen.contains(o))
                        .filter_map(|(o, _)| runner.controller.body(o))
                        .filter(|o| node_of(o) == node_of(&b) && o.pose.support != Support::Slot)
                        .map(|o| (len(o.pose.position, on), o.id))
                        .filter(|&(d, _)| d > far)
                        .collect();
                    beyond.sort_unstable();
                    w.seen.extend(beyond.iter().map(|&(_, o)| o));
                    w.ask.extend(beyond.into_iter().map(|(_, o)| o));
                    continue;
                };
                w.moving = true;
                self.gone_for.insert(id);
                self.guard_step(runner, town, id);
                let rung = Rung::StepAside {
                    body: id,
                    node,
                    from,
                    to,
                };
                self.record(runner.now, riser, riser, rung);
            }
            w.given_up = w.ask.is_empty() && !w.moving;
        }
    }

    /// `who`, whose walk ended inside another body's room with no straight way out ([`Ladder::step_back`]), goes back
    /// the way it came (#9248): along `way`, the points it walked through in its node's frame, oldest first, to the
    /// last of them that has both bodies' room from every other, in no doorway, at most [`BACK_MAX`] back. A body that walked round a
    /// corner to where it was stopped has no straight way out and this one. Each stretch is judged now, as a step back
    /// is: on its own walkable surface, and no nearer another than it is, or than [`BACK_SQUEEZE`]. Returns where it is
    /// carried to, if anywhere.
    pub fn step_back_along(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        (who, order, speed): (Id, Id, i64),
        goal: Vec3,
        way: &[Vec3],
    ) -> Option<Vec3> {
        if runner.in_crew(who) {
            return None;
        }
        let mut body = *runner.controller.body(who)?;
        let (node, at, size) = (node_of(&body), body.pose.position, size_of(runner, who));
        let taken = self.rooms_about(runner, who, None, BACK_MAX);
        let room = |p: Vec3| {
            taken
                .iter()
                .all(|&(t, s)| len(t, p) >= size.apart_mm(s) * 1000)
        };
        if room(at) {
            return None;
        }
        let (mut line, mut walked) = (Vec::new(), 0);
        for &p in way.iter().rev() {
            let from = body.pose.position;
            let step = len(from, p);
            if step == 0 {
                continue;
            }
            walked += step;
            let clear = taken
                .iter()
                .all(|&(t, _)| to_segment(from, p, t) >= len(t, at).min(BACK_SQUEEZE));
            if walked > BACK_MAX
                || !clear
                || !town.may_walk_to(&body, p)
                || !town.walks_straight(&body, p)
            {
                return None;
            }
            line.push(p);
            if room(p) && rests_at(town, &body, (node, p), Some(goal)) {
                return self.carry_out(runner, (who, order, speed), line);
            }
            body.pose.position = p;
        }
        None
    }

    /// `who`, whose walk arrived, stands with both bodies' room from every other (#9248), or is stepped to the nearest
    /// place that has it, up to [`BACK_MAX`] away, by a step back's own rule ([`back_out`]). With `about` (a point in its
    /// node's frame and a distance) it stays that near the point, or as near as it is if that is farther. It is stepped to
    /// a place a walk may end at ([`Town::walk_spot`]), so into no doorway and onto no stair.
    pub fn stand_apart(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        (who, order, speed): (Id, Id, i64),
        about: Option<(Vec3, i64)>,
    ) -> Rest {
        let Some(body) = runner.controller.body(who).copied() else {
            return Rest::Room;
        };
        let (node, at, size) = (node_of(&body), body.pose.position, size_of(runner, who));
        let taken = self.rooms_about(runner, who, None, BACK_MAX);
        if taken
            .iter()
            .all(|&(t, s)| len(t, at) >= size.apart_mm(s) * 1000)
        {
            return Rest::Room;
        }
        let near = |p: Vec3| about.is_none_or(|(c, most)| len(c, p) <= most.max(len(c, at)));
        let goal = about.map_or(at, |(c, _)| c);
        if self
            .step_out(runner, town, (who, order, speed), goal, &taken, near)
            .is_some()
        {
            return Rest::Stepping;
        }
        let mut by: Vec<(i64, Id)> = runner
            .controller
            .bodies()
            .filter(|b| b.id != who && node_of(b) == node)
            .map(|b| (len(b.pose.position, at), b.id))
            .filter(|&(d, id)| d < size.apart_mm(size_of(runner, id)) * 1000)
            .collect();
        by.sort_unstable();
        Rest::Crowded(by.into_iter().map(|(_, id)| id).collect())
    }

    /// Carries `who` along `line` on its own node at `speed`, recorded as a step aside of its own.
    fn carry_out(
        &mut self,
        runner: &mut Runner,
        (who, order, speed): (Id, Id, i64),
        line: Vec<Vec3>,
    ) -> Option<Vec3> {
        let (node, at, to) = self.led_along(runner, (who, order, speed), who, line)?;
        self.record(
            runner.now,
            who,
            order,
            Rung::StepAside {
                body: who,
                node,
                from: at,
                to,
            },
        );
        Some(to)
    }

    /// Carries `body` along `line` on its own node for `walker` (id, order, speed), and keeps the step to be guarded.
    /// Returns the node, from where, and to where; none when the controller does not take it.
    fn led_along(
        &mut self,
        runner: &mut Runner,
        (walker, order, speed): (Id, Id, i64),
        body: Id,
        line: Vec<Vec3>,
    ) -> Option<Aside> {
        let b = runner.controller.body(body)?;
        let (node, from, size) = (node_of(b), b.pose.position, size_of(runner, body));
        let to = *line.last()?;
        let track = Track {
            link: None,
            line,
            speed,
            to: node,
            arrive: None,
            hold: false,
        };
        runner.controller.carry(body, track).ok()?;
        self.aside.push((node, to, size));
        self.stepping.insert(
            body,
            Stepping {
                speed,
                last: from,
                back: false,
                walker,
                order,
                from,
                to,
                seen: (from, runner.now),
            },
        );
        // For one who does something with others: its own walk is over and it does not go back, so the place it was granted
        // for that is free for them. For everybody else's walk it keeps its place.
        if walker != body && !runner.running(body) && runner.with_others(walker) {
            runner.end_order(body);
        }
        Some((node, from, to))
    }

    /// Gives `who` a new route from where it stands to its goal (`F_ROUTE`), or ends its order by the plan's
    /// refusal, which is returned. A walk planned again is no longer stale (G3).
    fn reroute(
        &mut self,
        runner: &mut Runner,
        town: &mut Town,
        who: Id,
    ) -> Result<(), &'static str> {
        if self.served {
            // A served world searches no route on its clock: the planner plans it again from where it stands, and its
            // answer comes to [`Ladder::routed`] (0.133 N1).
            runner.granted.remove(&who);
            runner.overflow.remove(&who);
            return Ok(());
        }
        let (Some(w), Some(body)) = (self.walkers.get_mut(&who), runner.controller.body(who))
        else {
            return Ok(());
        };
        town.stale.remove(&who);
        let (node, goal) = w.goal;
        match town.plan(body, node, goal) {
            Ok(legs) => {
                runner.route(who, &legs);
                (w.legs, w.leg) = (legs, 0);
                Ok(())
            }
            Err(e) => {
                let order = w.order;
                self.end(runner, who, order, e.name, e.detail);
                Err(e.name)
            }
        }
    }

    /// Changed ground (G3, see the module's notes): the stale walks planned again, those on a changed node at once and
    /// the rest by rank, a share a tick so that all are within [`REPLAN_WITHIN`].
    fn replan(&mut self, runner: &mut Runner, town: &mut Town) {
        let running = runner.running_bodies();
        town.stale
            .retain(|who, _| running.contains(who) && self.walkers.contains_key(who));
        if town.stale.is_empty() {
            self.spread = 0;
            return;
        }
        if self.spread == 0 {
            let ticks = (REPLAN_WITHIN / runner.tick.max(1)).max(1) as usize;
            self.spread = town.stale.len().div_ceil(ticks);
        }
        let mut order: Vec<(usize, Id)> = town
            .stale
            .iter()
            .filter(|(who, _)| {
                !runner.controller.carried(**who)
                    && !runner.off_ground.contains(*who)
                    && !self.outs.contains(*who)
            })
            .map(|(who, rank)| (*rank, *who))
            .collect();
        order.sort();
        let mut budget = self.spread;
        for (rank, who) in order {
            if rank > 0 {
                if budget == 0 {
                    break;
                }
                budget -= 1;
            }
            self.clocks.remove(&who);
            let ended = self.reroute(runner, town, who).err();
            self.replans.push((who, runner.now, ended));
        }
    }

    /// The last rung: body `who`, found on illegal ground, walks to the nearest legal point ([`Unstick::out_to`]): never
    /// into ground sealed off from the main ground, never within a body's room of another body or of where one is
    /// going (#7145). Refused when it is on legal ground already (`on-ground`), crossing a link (`crossing`), its node
    /// has no ground (`no-ground`), or no such point is near ([`NO_ROOM`]: it waits, and may be asked again).
    pub fn walk_out(
        &mut self,
        runner: &mut Runner,
        world: &impl Unstick,
        who: Id,
    ) -> Result<(), Refusal> {
        let refuse = |name: &'static str| Refusal {
            name,
            detail: replica::world_model::show(who),
        };
        let w = self
            .walkers
            .get(&who)
            .ok_or_else(|| refuse("body-missing"))?;
        let b = *runner
            .controller
            .body(who)
            .ok_or_else(|| refuse("body-missing"))?;
        if runner.controller.carried(who) {
            return Err(refuse("crossing"));
        }
        let node = node_of(&b);
        let from = b.pose.position;
        let near = world
            .nearest_for(who, node, from)
            .ok_or_else(|| refuse("no-ground"))?;
        if near == from {
            return Err(refuse("on-ground"));
        }
        // Never to where another body stands or is going (#7145): each other body on the node by where it stands, or
        // where the world is carrying it (a walk-out or a step aside under way), each pair by its least distance. A
        // body still on ground no body may stand on (inside a thing's boxes, waiting to walk out) stands nowhere a
        // walk-out could go and is not counted; one walked out and landed is, wherever it is listed. Only bodies
        // within the search's reach are read.
        let size = size_of(runner, who);
        let c = &runner.controller;
        let reach = OUT_REACH + size.apart_mm(Size::Large) * 1000;
        let taken: Vec<(Vec3, i64)> = c
            .bodies()
            .filter(|o| o.id != who)
            .filter_map(|o| match c.lands_at(o.id) {
                Some((n, at)) => (n == node).then_some((at, o.id)),
                None => (node_of(o) == node
                    && len(o.pose.position, from) <= reach
                    && world.legal(node, o.pose.position))
                .then_some((o.pose.position, o.id)),
            })
            .map(|(at, o)| (at, size.apart_mm(size_of(runner, o)) * 1000))
            .chain(
                self.aside
                    .iter()
                    .filter(|&&(n, _, _)| n == node)
                    .map(|&(_, at, z)| (at, size.apart_mm(z) * 1000)),
            )
            .collect();
        // None clear, out of every pocket, by a clean line: it waits, by name, and is asked again.
        let to = world
            .out_to(who, node, from, &taken)
            .ok_or_else(|| refuse(NO_ROOM))?;
        if to == from {
            return Err(refuse("on-ground"));
        }
        let track = Track {
            link: None,
            line: vec![to],
            speed: w.speed,
            to: node,
            arrive: None,
            hold: false,
        };
        runner.controller.carry(who, track)?;
        if runner.running(who) {
            runner
                .fields
                .entry(who)
                .or_default()
                .insert(F_HELD, Value::Uint(1));
        }
        let order = w.order;
        self.outs.insert(who);
        self.clocks.remove(&who);
        self.record(runner.now, who, order, Rung::WalkOut { node, from, to });
        Ok(())
    }

    /// One tick: changed ground first (its bodies found again on it, the walks planned on it planned again, G3), then
    /// the runner's tick (the walk-outs under way are carried in it), then each walker the tick refused
    /// ended, then the walk-outs ended, then each walker's clock and rungs. A refusal of one walker in the runner's
    /// tick (`Runner::refused`, #3275) is its fault alone: a walk-out under way is dropped, and its order ends by the
    /// refusal's name, with its record ([`Rung::Ended`]); it never stops the ladder for the others. A refusal of the
    /// world's own in the runner's tick is returned once the rungs are climbed.
    pub fn step(&mut self, runner: &mut Runner, town: &mut Town) -> Result<(), Refusal> {
        runner.reground(town);
        self.replan(runner, town);
        let ticked = runner.tick(town);
        self.faults(runner);
        self.turned_back(runner, town);
        self.climb(runner, town);
        ticked
    }

    /// The rungs after a tick a served world ran itself (`worldd` steps the runner with the planner's answers, K18b):
    /// each walker the tick refused ended, the walk-outs ended, then each walker's clock and rungs, as [`Ladder::step`]
    /// does after its own tick.
    pub fn after(&mut self, runner: &mut Runner, town: &mut Town) {
        self.faults(runner);
        self.turned_back(runner, town);
        self.climb(runner, town);
    }

    /// #11442: whoever came to a door that was locked before them is planned again at once from where they stand: round
    /// by another door, or refused by name.
    fn turned_back(&mut self, runner: &mut Runner, town: &mut Town) {
        for who in std::mem::take(&mut town.turned_back) {
            if self.walkers.contains_key(&who) && runner.running(who) {
                self.clocks.remove(&who);
                let _ = self.reroute(runner, town, who);
            }
        }
    }

    /// Each walker refused in the last tick (its first refusal) whose walk the tick ended or whose walk-out was under
    /// way: the walk-out dropped, its order ended by name. A body with neither (it stood still) has nothing to end.
    fn faults(&mut self, runner: &mut Runner) {
        if runner.refused.is_empty() {
            return;
        }
        let start = runner.now - runner.tick;
        let mut seen = BTreeSet::new();
        let refused: Vec<(Id, Refusal)> = runner
            .refused
            .iter()
            .filter(|(who, _)| {
                self.walkers.contains_key(who)
                    && (self.outs.contains(who)
                        || matches!(runner.ended.get(who), Some((t, Progress::Failed(_))) if *t == start))
                    && seen.insert(*who)
            })
            .cloned()
            .collect();
        for (who, r) in refused {
            if self.outs.remove(&who)
                && let Some(f) = runner.fields.get_mut(&who)
            {
                f.remove(&F_HELD);
            }
            let order = self.walkers[&who].order;
            self.end(runner, who, order, r.name, r.detail);
        }
    }

    fn climb(&mut self, runner: &mut Runner, town: &mut Town) {
        let now = runner.now;
        self.aside.clear();
        // A forced landing can start in the middle of a queue wider than an
        // ordinary step back (#6263). Search through the extra queue band,
        // checking rooms over that same distance. A carry sent back can land
        // on another floor, where the walk's goal means nothing.
        for (who, speed) in runner.controller.landed_by_bound() {
            if runner.in_crew(who) {
                continue;
            }
            let Some(body) = runner.controller.body(who).copied() else {
                continue;
            };
            let (node, at, size) = (node_of(&body), body.pose.position, size_of(runner, who));
            let (order, speed, goal) = match self.walkers.get(&who) {
                Some(w) => (w.order, w.speed, (w.goal.0 == node).then_some(w.goal.1)),
                None => (who, speed, None),
            };
            let band = skills::route::QUEUE_GROUND;
            let queue = |p| town.in_passage_by(&body, node, p, band);
            let limit = BACK_MAX + if queue(at) { band } else { 0 };
            let taken = self.rooms_about(runner, who, runner.thing_of(who), limit);
            let to = back_out_within(
                town,
                node,
                (at, size),
                goal.unwrap_or(at),
                &taken,
                How { limit, ..BACK },
                |to| {
                    On::of(
                        town.may_walk_to(&body, to)
                            && rests_at(town, &body, (node, to), goal)
                            && town.walks_straight(&body, to)
                            && legal_way(town, node, at, to),
                    )
                },
            );
            if let Some(to) = to {
                self.carry_out(runner, (who, order, speed), vec![to]);
            }
        }
        // The walk-outs the controller has stood on the ground: the order, if it has one still, goes on from there.
        let outs: Vec<Id> = self.outs.iter().copied().collect();
        for who in outs {
            if runner.controller.carried(who) {
                continue;
            }
            self.outs.remove(&who);
            let Some(at) = runner.controller.body(who).map(|b| b.pose.position) else {
                continue;
            };
            let order = self.walkers.get(&who).map_or(who, |w| w.order);
            self.record(now, who, order, Rung::WalkedOut { at });
            if let Some(f) = runner.fields.get_mut(&who) {
                f.remove(&F_HELD);
            }
            if runner.running(who) {
                self.clocks.remove(&who);
                let _ = self.reroute(runner, town, who);
            }
        }
        // Who runs, taken once (each walker below changes only its own run, after it is read).
        let running = runner.running_bodies();
        // The still bodies and every body's place, read the first time a walker asks this tick ([`Reads`]).
        let mut once = Reads::default();
        let ids: Vec<Id> = self.walkers.keys().copied().collect();
        // Each walker's own reads, on the runner's threads (N17b): nothing below changes another walker's.
        let reads = crate::par::map(&ids, runner.threads, 256, |&who| {
            runner.controller.body(who).copied().map(|b| {
                (
                    b,
                    runner.controller.carrying(who).is_some(),
                    running.contains(&who),
                    waiting(runner.fields.get(&who)),
                )
            })
        });
        for (who, read) in ids.into_iter().zip(reads) {
            let Some((body, carried, runs, waits)) = read else {
                continue;
            };
            // A leg ends when the controller has carried the body across its link (`carried`).
            let w = self.walkers.get_mut(&who).expect("a walker");
            if w.carried && !carried {
                w.leg += 1;
            }
            w.carried = carried;
            // A carry taken in turns held at its end, its landing taken, climbs as any walker held (#6263): the bodies
            // standing where it lands are asked to make way, and at END its order ends and it is carried back or set
            // down ([`Controller::set_down`]).
            let held = carried && runner.controller.held(who);
            if !runs
                || self.outs.contains(&who)
                || runner.staying.contains(&who)
                || self.let_by.contains(&who)
                || (carried && !held)
            {
                self.clocks.remove(&who);
                continue;
            }
            let Some(&leg) = w.legs.get(w.leg) else {
                self.clocks.remove(&who);
                continue;
            };
            let (order, speed, wleg) = (w.order, w.speed, w.leg);
            // One sent again while it is held there is planned only once it has landed: till then the ladder keeps the walk
            // it is on, its goal and its clock, and what it does and says is for the order that runs. Its clock starts as
            // the hold does, so [`END`] comes before the hold's own bound (`controller::HOLD_MAX`), however often it is
            // sent again.
            let runs_now = runner.asks.get(&who).filter(|_| held);
            let order = runs_now.map_or(order, |&(_, o)| o);
            let last = wleg + 1 == w.legs.len();
            let p = body.pose.position;
            let gap = len(p, leg.to);
            // The corner its line aims at on the way to this leg's end: the way left goes through it. A route round a
            // block heads away from the leg's end, and a walker going round it at full speed comes no nearer that end
            // for a while (#4914's long walks to a landform, round the vineyard). No line for this leg (the planner's
            // answer pending): nothing is measured.
            let end = [leg.to.x, leg.to.z];
            let here = [p.x, p.z];
            let aim = town
                .next_corner_toward(who)
                .filter(|&(n, _, to)| n == node_of(&body) && to == Some(end))
                .map(|(_, c, _)| c);
            let fresh = Clock::new(wleg, now);
            // Back at the leg's end a reroute led it away from, its clock goes on (#10258): else one led round over a
            // deck and back to where it had stood would begin again each time, for ever.
            let left = w.left.iter().find(|l| l.0 == (node_of(&body), leg.to));
            let next = left.map_or(fresh, |l| l.1.back(wleg, now, here));
            let c = self.clocks.entry(who).or_insert(next);
            // A new leg, or a queue that moved, starts the clock again.
            let moved = waits
                .and_then(|(l, _)| town.moved(l))
                .is_some_and(|m| m > c.at);
            if c.leg != wleg || moved {
                *c = if moved { fresh } else { next };
                c.seen(now, here, aim, end);
                if let Some(f) = runner.fields.get_mut(&who) {
                    f.remove(&F_SHOULDER);
                }
                continue;
            }
            // Each second's progress, by [`Clock::second`]: the way left, or the corner aimed at while the backstop
            // holds, so a walker circling a block, rocking between corners or going to and fro still climbs.
            c.seen(now, here, aim, end);
            if now - c.at >= SECOND {
                // What is left of its whole way, read once a second.
                let whole = town
                    .way_left(who, here)
                    .filter(|&(n, to, _)| n == node_of(&body) && to == end)
                    .map(|(_, _, left)| left);
                c.second(now, here, speed, whole);
                if c.idle == 0 {
                    c.rung = 0;
                    if let Some(f) = runner.fields.get_mut(&who) {
                        f.remove(&F_SHOULDER);
                    }
                }
            }
            let idle = c.idle;
            // Before a link, or as near it as whoever lies there lets it come.
            let link = waits
                .map(|(l, _)| l)
                .or(leg.link.filter(|_| gap <= LYING_BY));
            let lies = match link {
                Some(l) if !held && (idle >= REROUTE || self.lying.contains_key(&who)) => {
                    let to = (l, leg.link.map(|_| leg.to));
                    lying::lie_at(runner, town, who, to, &BTreeSet::new())
                }
                _ => OnLine::new(),
            };
            let lies = match self.past_lying(runner, town, (who, order), link, lies) {
                Past::Shut(by) => by,
                Past::Open(false) => OnLine::new(),
                Past::Open(true) => {
                    self.clocks.insert(who, fresh);
                    continue;
                }
                Past::Waits => {
                    if let Some(c) = self.clocks.get_mut(&who) {
                        c.at = now;
                    }
                    continue;
                }
            };
            let Some(c) = self.clocks.get_mut(&who) else {
                continue;
            };
            if idle >= END || !lies.is_empty() {
                // E16: the ending names a next step, as every refusal does.
                let way =
                    |l: Id| format!("the {} ({})", town.called(l), replica::world_model::show(l));
                let place = match (waits, leg.link) {
                    (_, Some(l)) if held => {
                        format!("waiting for room at the other end of {}", way(l))
                    }
                    (Some((l, _)), _) => format!("waiting for your turn at {}", way(l)),
                    (None, link) => {
                        let point = match last {
                            true => "where you were going",
                            false => "the next point on your way",
                        };
                        format!(
                            "{}.{} m short of {}",
                            gap / 1_000_000,
                            gap % 1_000_000 / 100_000,
                            link.map_or(point.to_owned(), way)
                        )
                    }
                };
                let detail = match link {
                    Some(l) if !lies.is_empty() => format!(
                        "somebody lies at {}, with no room beside; {LIES_NEXT}",
                        way(l)
                    ),
                    _ => format!(
                        "you came no nearer for {} seconds, {place}; {UNREACHABLE_NEXT}",
                        idle / SECOND
                    ),
                };
                // #5711: read before the ending drops its ask.
                let thing = runner.thing_of(who);
                if self.served && !lies.is_empty() {
                    let mut near: Vec<_> = lies.iter().map(|&(id, far, _)| (far, id)).collect();
                    near.sort_unstable();
                    self.shut
                        .insert(who, near.into_iter().map(|(_, id)| id).collect());
                    self.closed.insert(order, (lies, OnLine::new()));
                } else if self.served
                    && let Some(by) = self.closers(runner, town, who)
                {
                    let placed = self.placed_closers(runner, town, who).unwrap_or_default();
                    let on_line = by.iter().chain(&placed).map(|(id, ..)| *id).collect();
                    self.shut.insert(who, on_line);
                    self.closed.insert(order, (by, placed));
                }
                self.end(runner, who, order, "goal-unreachable", detail);
                if held {
                    // Carried back to where it began if that is free, held there as the carry was; else its hold runs
                    // out and it lands on its track's end ([`Controller::set_down`]), stepped back out of any body's
                    // room once it stands (#5711).
                    let _ = runner.controller.set_down(who);
                    continue;
                }
                // It stops with the room a walk answered done keeps (#5605): stepped back out of any body's room.
                // With no way out of it, whoever it stands inside of and can steps out instead.
                let goal = leg.to;
                if (self.step_back(runner, town, who, order, speed, goal, thing)).is_none() {
                    self.ask_others(runner, (who, order, speed), thing);
                }
                continue;
            }
            let was = c.rung;
            if idle >= SHOULDER && c.rung < 3 {
                c.rung = 3;
                // E16: the bodies it may squeeze past, named once as the turn begins: those within NEAR of it standing
                // still with no walk of their own (staying by their own order, or with none), not in a queue, not
                // being walked out or carried across a link. A walker held by its own guard, a carried load and
                // anyone who comes later keep their whole space.
                let (node, here) = crate::index::place_of(&body);
                let past: Vec<Value> = runner
                    .controller
                    .near()
                    .bodies_within(node, here, NEAR)
                    .into_iter()
                    .filter(|&(id, _)| {
                        id != who
                            && (runner.staying.contains(&id) || !running.contains(&id))
                            && !self.outs.contains(&id)
                            && !runner.controller.carried(id)
                            && waiting(runner.fields.get(&id)).is_none()
                            && runner
                                .controller
                                .body(id)
                                .is_some_and(|b| b.linear == Vec3::ZERO)
                    })
                    .map(|(id, _)| id.to_value())
                    .collect();
                runner
                    .fields
                    .entry(who)
                    .or_default()
                    .insert(F_SHOULDER, Value::Array(past));
                self.record(now, who, order, Rung::Shoulder);
            }
            // Beyond a link whose two ends lie level, who stands there clears the walker's way on too. Beyond one that
            // climbs it steps off the end alone: sent on sooner, two who pass meet where a flight ends, nearer to each
            // other than along it (#8772).
            let level = (self.link_at(runner, who, p)).is_some_and(|l| town.level(l));
            // At such a link it asks again at the shoulder turn: who stands beyond it was not in its way yet when it
            // asked on this side (#11875), and nobody squeezes past one there.
            let turns = level && idle >= SHOULDER && was < 3;
            let asks = (MAKE_WAY..SHOULDER).contains(&idle) && was < 2;
            let soon = level && self.served && (REROUTE..SHOULDER).contains(&idle);
            let far = (asks || turns || soon)
                .then(|| self.beyond(runner, town, who, (node_of(&body), p)))
                .flatten();
            // The way on beyond is the planner's to find: asked for while it waits, known by the time of the make-way.
            if soon && let Some(next) = far.and_then(|far| self.next_leg(town, &body, far)) {
                self.ask_way_on(now, &body, next);
            }
            if asks || turns && far.is_some() {
                if asks && let Some(c) = self.clocks.get_mut(&who) {
                    c.rung = 2;
                }
                let node = node_of(&body);
                let way = Way {
                    walker: (who, order, speed),
                    at: (node, p),
                    line: (p, leg.to),
                    turns: self
                        .next_aim(town, who, node, leg.to)
                        .map(|[x, z]| Vec3::new(x, p.y, z)),
                    far,
                    on: (far.filter(|_| level))
                        .map_or(Vec::new(), |far| self.way_on(town, &body, far)),
                };
                for (s, step) in self.make_way(runner, town, way, &mut once) {
                    self.record(now, who, order, Rung::MakeWay { to: s });
                    if let Some((node, from, to)) = step {
                        self.record(
                            now,
                            who,
                            order,
                            Rung::StepAside {
                                body: s,
                                node,
                                from,
                                to,
                            },
                        );
                    }
                }
            } else if (REROUTE..MAKE_WAY).contains(&idle) && was < 1 && !held {
                if let Some(c) = self.clocks.get_mut(&who) {
                    c.rung = 1;
                }
                self.record(now, who, order, Rung::Reroute);
                let _ = self.reroute(runner, town, who);
                // A new route to the same leg's end keeps the least way left to it: measured again from where the
                // walker stands, a walker going to and fro would count each swing back as progress, and be routed
                // again every few seconds without ever climbing further (#3168). A new leg's end is measured again
                // once a clock, and keeps the backstop's time. A served world's legs come later, to
                // [`Ladder::routed`], which does this; until then the walk keeps its leg and its clock.
                if let (false, Some(c), Some(w)) = (
                    self.served,
                    self.clocks.get_mut(&who),
                    self.walkers.get_mut(&who),
                ) {
                    c.leg = 0;
                    if w.legs[0].to != leg.to {
                        w.leaves(node_of(&body), leg.to, *c);
                        c.rerouted();
                    }
                }
            }
        }
        self.step_for_others(runner, town);
        // The next tick's step of each still body being stepped aside, those begun this tick too (#6178).
        self.guard_steps(runner, town);
        self.gone_for.retain(|id| self.stepping.contains_key(id));
    }

    /// The make-way for a walk the ladder does not keep (a form's walk: the walk inside a sit, a use, a step up, #6188):
    /// walker `walker`, stalled, asks each still body on its `line` (from where it stands to where it must get) within
    /// [`NEAR`] of it to step aside, as the make-way rung asks for a walk the ladder keeps ([`Ladder::make_way`]): the
    /// same bodies, the same places kept, the same way aside, and each step guarded from its first tick
    /// ([`Ladder::guard_steps`]). Returns each body stepped aside, from where to where; none when nothing could be. The
    /// caller writes its record; a step the guard cuts is recorded by the ladder, where the body stops.
    pub fn make_way_for(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        walker: Id,
        line: (Vec3, Vec3),
    ) -> Vec<(Id, Vec3, Vec3)> {
        let Some(body) = runner.controller.body(walker).copied() else {
            return Vec::new();
        };
        let (order, speed) = self
            .walkers
            .get(&walker)
            .map_or((walker, crate::gaits::WALK.speed), |w| (w.order, w.speed));
        let way = Way {
            walker: (walker, order, speed),
            at: (node_of(&body), body.pose.position),
            line,
            turns: None,
            far: None,
            on: Vec::new(),
        };
        let moved: Vec<(Id, Vec3, Vec3)> = self
            .make_way(runner, town, way, &mut Reads::default())
            .into_iter()
            .filter_map(|(s, step)| step.map(|(_, from, to)| (s, from, to)))
            .collect();
        // Asked after this tick's guard ran: each step's first tick is guarded now, as every later one is (#6188).
        for &(s, _, _) in &moved {
            self.guard_step(runner, town, s);
        }
        moved
    }

    /// #11082: whether `body` may be led to `to` on its own node for others' work ([`Ladder::lead_aside`]): it is still and
    /// has nothing in its hands, as for every make-way ([`Ladder::make_way`]), a straight legal way leads there, and the
    /// place is nobody's and in no passage.
    pub fn may_lead(&self, runner: &Runner, town: &Town, body: Id, to: Vec3) -> bool {
        let Some(b) = runner.controller.body(body) else {
            return false;
        };
        let size = size_of(runner, body);
        let room = |(p, s): (Vec3, Size)| len(p, to) >= size.apart_mm(s) * 1000;
        stands_still(runner, &runner.running_bodies(), &self.outs, b)
            && !holds(runner, body)
            && town.may_walk_to(b, to)
            && town.walks_straight(b, to)
            && rests_at(town, b, (node_of(b), to), None)
            && self
                .rooms_about(runner, body, None, len(b.pose.position, to))
                .into_iter()
                .all(room)
    }

    /// #11082: `body` is led aside for others' work that `walker` is at under `order`: straight to `to` on its own node at
    /// a walk, each step guarded as every step aside is ([`Ladder::guard_steps`]). Whom and where to is the caller's to
    /// say, and it writes the step. Returns from where to where; None where it may not be ([`Ladder::may_lead`]).
    pub fn lead_aside(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        (walker, order): (Id, Id),
        (body, to): (Id, Vec3),
    ) -> Option<(Vec3, Vec3)> {
        if !self.may_lead(runner, town, body, to) {
            return None;
        }
        let by = (walker, order, crate::gaits::WALK.speed);
        let (_, from, to) = self.led_along(runner, by, body, vec![to])?;
        self.guard_step(runner, town, body);
        Some((from, to))
    }

    /// The one make-way (0.132 A2-3, #6188): each still body in `way`'s way is asked to step aside, and is carried
    /// there by the world by [`way_aside`]'s way, at the walker's speed. A body is in the way within [`NEAR`] of the
    /// walker on its node, or (a walker waiting at a link or at its end, or a held carry) within [`ROOM`] of the far end.
    /// A still body has no walk, no move (none the host keeps in place, [`Runner::in_place`]), no seat, no order to stay,
    /// is not carried and is not walking out. One that holds a running claim (#6940: a hand on what it holds) is never
    /// stepped aside for a walker that does not share that claim, which would take it off its hold; a walk whose
    /// place is where it stands is given another by the spot tables (`spots::HOLDER_ROOM`), or ends by name. For a
    /// walker that shares it ([`Runner::shares_claim`]: the one it holds, hand in hand, or a carrier of the same load)
    /// it is stepped aside as any still body: the hold is between the two and moves with them. A member of the same
    /// activity that holds something else (a build's carrier beside its holder) does not move it. Its way aside keeps clear
    /// of every body (one the world is carrying, where it lands), of the places bodies stepped aside this tick go to,
    /// and of every place granted to a walker still on its way (#6040). Each body moved is kept in `stepping`, so each
    /// of its steps is guarded ([`Ladder::guard_steps`], #6178). Returns each body asked, in order, and its step if it
    /// was moved: node, from, to.
    fn make_way(
        &mut self,
        runner: &mut Runner,
        town: &Town,
        way: Way,
        reads: &mut Reads,
    ) -> Vec<(Id, Option<Aside>)> {
        let Way {
            walker: (who, order, speed),
            at: (node, p),
            line,
            turns,
            far,
            on,
        } = way;
        let outs = &self.outs;
        let still = reads.still.get_or_insert_with(|| {
            let running = runner.running_bodies();
            let still = |b: &&crate::mover::Body| stands_still(runner, &running, outs, b);
            (runner.controller.bodies().filter(still))
                .map(|b| (b.id, node_of(b), b.pose.position, holds(runner, b.id)))
                .collect()
        });
        let still: Vec<(Id, Id, Vec3, bool)> = still.clone();
        let mut out = Vec::new();
        for (s, sn, sp, holds) in still {
            let near = sn == node && len(sp, p) < NEAR;
            let blocks = far.is_some_and(|(fnode, fp)| sn == fnode && len(sp, fp) < ROOM);
            if s == who || !(near || blocks) {
                continue;
            }
            // A body holding a running claim is never stepped aside for another's walk (#6940). For a walker sharing
            // that claim it is: the two hold each other or one load. One shared activity is not enough.
            if holds && !runner.shares_claim(who, s) {
                continue;
            }
            // The line it blocks: the walker's to where it must get, or the link's far end it waits at.
            let line = match far {
                // In the frame of the floor it stands on, which a building's and the open ground's never share (#11875).
                Some((fnode, fp)) if blocks => {
                    let Some(from) = town.seen_from(node, p, fnode) else {
                        continue;
                    };
                    (from, fp)
                }
                _ => line,
            };
            // One beside the walker's next stretch of way can stand off the straight line to its end, or behind it
            // (#9142): where a way goes round a corner, that line is not where it walks.
            let next =
                (turns.map(|to| (p, to))).filter(|&next| !blocks && on_the_way(sp, next).is_some());
            let placed = reads.placed.get_or_insert_with(|| {
                let mut by = PlacesByNode::new();
                // A body the world is carrying (stepped aside a tick before, #6040) by where it lands.
                for b in runner.controller.bodies() {
                    // A crossing under way too, by where it lands (#6263).
                    let (n, at) = runner
                        .controller
                        .lands_at(b.id)
                        .unwrap_or((node_of(b), b.pose.position));
                    by.entry(n)
                        .or_default()
                        .push((b.id, at, size_of(runner, b.id)));
                }
                by
            });
            // Only the places `aside` could find too near ([`away`], by each pair's least distance): with 1,000 bodies
            // on a node, a crowd's step asides each read every one, and a tick ran over its budget.
            let size = size_of(runner, s);
            let on: &[Vec3] = if blocks { &on } else { &[] };
            let reach = match on {
                [] => away(sp, line, 0).max(next.map_or(0, |next| away(sp, next, 0))),
                _ => away(sp, line, 0).max(BEYOND_REACH + APART),
            };
            let taken = placed
                .get(&sn)
                .into_iter()
                .flatten()
                .filter(|&&(id, _, _)| id != s)
                .map(|&(_, at, z)| (at, z))
                .chain(
                    self.aside
                        .iter()
                        .filter(|&&(n, _, _)| n == sn)
                        .map(|&(_, at, z)| (at, z)),
                )
                // A place granted to a walker still on its way is its own until its walk ends (#6040): a body stepped
                // aside never lands in it, as a step back never does.
                .chain(
                    runner
                        .granted
                        .iter()
                        .filter(|&(&id, _)| {
                            id != s
                                && !runner.overflow.contains(&id)
                                && runner.asks.get(&id).is_some_and(|(t, _)| t.node == sn)
                        })
                        .map(|(&id, &at)| (at, size_of(runner, id))),
                )
                .filter(|&(at, z)| reach > 0 && len(at, sp) <= reach + size.apart_mm(z) * 1000)
                .collect::<Vec<_>>();
            // Each leg straight on its own walkable surface too, by the controller's own rule, as a step back walks
            // (never across a wall or a fence, #5628, #6187). None found: it is not moved (#6196).
            let straight = |from: Vec3, to| {
                runner.controller.body(s).is_some_and(|b| {
                    let mut b = *b;
                    b.pose.position = from;
                    town.may_walk_to(&b, to) && town.walks_straight(&b, to)
                })
            };
            let mut step = None;
            // Clear of the next stretch, and not onto what comes after it: else out of the line, as where nothing turns.
            let clear = |way: &Vec<Vec3>| {
                (way.last()).is_some_and(|&to| to_segment(line.0, line.1, to) >= CLEAR)
            };
            let way = match (on, next) {
                ([], Some(next)) => {
                    way_aside(town, sn, (sp, size), next, &taken, straight).filter(clear)
                }
                _ => None,
            }
            .or_else(|| match on {
                [] => way_aside(town, sn, (sp, size), line, &taken, straight),
                _ => beyond_aside(town, sn, (sp, size), (line, on), &taken, straight),
            });
            if let Some(way) = way {
                step = self.led_along(runner, (who, order, speed), s, way);
            }
            out.push((s, step));
        }
        out
    }

    /// Each still body being stepped aside, guarded as the walk guards a step (#4215): its next tick's step along its
    /// track (both legs of a way in two, #6196) closes on each body near it on its level by at most half the gap beyond
    /// two bodies' room ([`APART`]), and not at all when already inside it. A step the guard holds ends the step aside
    /// where the body stands when that is legal ground, else back at the last legal point it stood on this step
    /// (#6187): its track cut short along its own way, no other move. That way back is guarded too: held, it ends
    /// where the body stands (#6196). A step cut short is recorded again on its walker, where the body stops (#6188).
    /// A step that has not moved the body for [`SECOND`], whatever refused it (#9409), ends the same way, so the body is
    /// free for its next order; a step back out of others' room too, which is guarded in nothing else. A step that
    /// has ended is let go.
    fn guard_steps(&mut self, runner: &mut Runner, town: &Town) {
        let stepping: Vec<Id> = self.stepping.keys().copied().collect();
        for s in stepping {
            self.guard_step(runner, town, s);
        }
    }

    /// [`Ladder::guard_steps`] for one body `s` being stepped.
    fn guard_step(&mut self, runner: &mut Runner, town: &Town, s: Id) {
        let Some(mut e) = self.stepping.get(&s).copied() else {
            return;
        };
        let (Some(b), Some((node, _)), Some(line)) = (
            runner.controller.body(s).copied(),
            runner.controller.lands_at(s),
            runner.controller.track_line(s),
        ) else {
            self.stepping.remove(&s);
            return;
        };
        let p = b.pose.position;
        let legal = town.legal(node_of(&b), p);
        if legal {
            e.last = p;
        }
        if p != e.seen.0 {
            e.seen = (p, runner.now);
        }
        self.stepping.insert(s, e);
        let next = along(p, line, e.speed * runner.tick / 1_000_000);
        if next == p {
            return;
        }
        // An activity may have put its own track in this one's place: that one is not the ladder's to end.
        let stalled = runner.now - e.seen.1 >= SECOND && line.last() == Some(&e.to);
        if e.walker == s && !stalled {
            return;
        }
        let (n, here) = crate::index::place_of(&b);
        let close = || {
            runner
                .controller
                .near()
                .bodies_within(n, here, NEAR)
                .into_iter()
                .filter(|&(id, _)| id != s)
                .filter_map(|(id, _)| runner.controller.body(id).map(|o| o.pose.position))
                .filter(|o| (o.y - p.y).abs() < skills::route::LEVEL)
                .any(|o| {
                    let (was, will) = (len(o, p), len(o, next));
                    will < was && was - will > ((was - APART) / 2).max(0)
                })
        };
        if stalled || close() {
            // On its way back, or on legal ground (where `last` is), it stops where it stands.
            let stop = if e.back { p } else { e.last };
            let track = Track {
                link: None,
                line: vec![stop],
                speed: e.speed,
                to: node,
                arrive: None,
                hold: false,
            };
            if runner.controller.carry_on(s, track).is_ok() {
                e.back = !legal;
                (e.to, e.seen.1) = (stop, runner.now);
                self.stepping.insert(s, e);
                // The step aside's record names where the body really stops (#6188).
                self.record(
                    runner.now,
                    e.walker,
                    e.order,
                    Rung::StepAside {
                        body: s,
                        node,
                        from: e.from,
                        to: stop,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: Micros = 50_000;
    /// 1.4 m/s: 70 mm a tick.
    const SPEED: i64 = 1_400_000;

    /// Runs a walker's clock as the ladder climbs it, a tick each [`TICK`], for `ticks` ticks. `walk(t, n)` gives where
    /// the walker stands at tick `t`, the corner its line aims at (`None`: no line) and its leg's end, after `n` new
    /// reroutes; `forced(t)` whether a served planner routes it again at `t` besides the reroute rung. Returns when its
    /// order ends ([`END`] without progress), `None` if it walks on, and how many times it was routed again.
    fn run(
        ticks: i64,
        walk: impl Fn(i64, u32) -> ([i64; 2], Option<[i64; 2]>, [i64; 2]),
        forced: impl Fn(i64) -> bool,
    ) -> (Option<Micros>, u32) {
        let (mut c, mut n) = (Clock::new(0, 0), 0u32);
        for t in 0..ticks {
            let now = t * TICK;
            let (here, aim, end) = walk(t, n);
            c.seen(now, here, aim, end);
            if now - c.at >= SECOND {
                c.second(now, here, SPEED, None);
                if c.idle == 0 {
                    c.rung = 0;
                }
            }
            if c.idle >= END {
                return (Some(now), n);
            }
            let rung = if c.idle >= SHOULDER {
                c.rung = c.rung.max(3);
                false
            } else if c.idle >= MAKE_WAY {
                c.rung = c.rung.max(2);
                false
            } else if c.idle >= REROUTE && c.rung < 1 {
                c.rung = 1;
                true
            } else {
                false
            };
            if rung || forced(t) {
                n += 1;
                if walk(t, n).2 != end {
                    c.rerouted();
                }
            }
        }
        (None, n)
    }

    /// To and fro between corners `a` and `b`, aiming at the one it walks toward, at 1.4 m/s from `a`.
    fn to_and_fro(t: i64, a: [i64; 2], b: [i64; 2]) -> ([i64; 2], [i64; 2]) {
        let d = dist(a, b);
        let s = (t * 70_000) % (2 * d);
        let (from, to, f) = if s <= d { (a, b, s) } else { (b, a, s - d) };
        let here = [
            from[0] + (to[0] - from[0]) * f / d,
            from[1] + (to[1] - from[1]) * f / d,
        ];
        (here, to)
    }

    /// Along the line `line` at 1.4 m/s from its first point, aiming at the next; round and round when `closed`.
    fn along(t: i64, line: &[[i64; 2]], closed: bool) -> ([i64; 2], [i64; 2]) {
        let n = if closed { line.len() } else { line.len() - 1 };
        let lap: i64 = (0..n)
            .map(|i| dist(line[i], line[(i + 1) % line.len()]))
            .sum();
        let mut s = t * 70_000;
        if closed {
            s %= lap;
        }
        for i in 0..n {
            let (a, b) = (line[i], line[(i + 1) % line.len()]);
            let d = dist(a, b);
            if s < d {
                return (
                    [a[0] + (b[0] - a[0]) * s / d, a[1] + (b[1] - a[1]) * s / d],
                    b,
                );
            }
            s -= d;
        }
        (line[n], line[n])
    }

    /// Review of #4946: a walker held going to and fro, rocking or circling gains on no corner for ever.
    /// - To and fro between corners 10 m apart, its leg's end 20 m to the side: its first swing each way is progress
    ///   (14.3 s), and then no second is, so it ends [`END`] later, at 29 s (51 s without the stall watch's guards,
    ///   each corner measured afresh: to the backstop, then [`END`]).
    /// - Rocking 1.2 m between two near corners, turning every 0.9 s: at 16 s (28 s without the corners it remembers).
    /// - Circling a ring of more corners than it remembers: by the backstop and [`END`], at 48 s.
    #[test]
    fn a_walker_going_to_and_fro_rocking_or_circling_ends() {
        let (a, b, to) = ([0, 0], [10_000_000, 0], [5_000_000, 20_000_000]);
        let walk = |t, _| {
            let (here, aim) = to_and_fro(t, a, b);
            (here, Some(aim), to)
        };
        let at = run(4000, walk, |_| false).0.expect("to and fro ends");
        assert!(
            (END..=30_000_000).contains(&at),
            "to and fro ended at {at} µs"
        );

        let (a, b, to) = (
            [1_500_000, 500_000],
            [-300_000, 600_000],
            [5_000_000, 5_000_000],
        );
        let walk = |t: i64, _| {
            let f = (t * 70_000) % 2_400_000;
            let (x, aim) = if f <= 1_200_000 {
                (f, a)
            } else {
                (2_400_000 - f, b)
            };
            ([x, 0], Some(aim), to)
        };
        let at = run(4000, walk, |_| false).0.expect("rocking ends");
        assert!(at <= END + 2 * SECOND, "rocking ended at {at} µs");

        // Twelve corners round its leg's end, 10 m out (a lap of 45 s): each corner it aims at is one it has not
        // turned from within its memory, so only the backstop stops it gaining on them.
        let ring: Vec<[i64; 2]> = (0..12)
            .map(|i| {
                let r = std::f64::consts::TAU * f64::from(i) / 12.0;
                [(10e6 * r.cos()) as i64, (10e6 * r.sin()) as i64]
            })
            .collect();
        let walk = |t, _| {
            let (here, aim) = along(t, &ring, true);
            (here, Some(aim), [0, 0])
        };
        let at = run(4000, walk, |_| false).0.expect("circling ends");
        assert!(at <= LONG + END + 4 * SECOND, "circling ended at {at} µs");
    }

    /// Review of #4946: a walker going to and fro that is routed again and again, each time to another leg's end,
    /// still ends: by the reroute rung (37 s, its least way left measured again once), and with a served planner moving
    /// its leg's end every 3 s besides (31 s). Before, each new end started the backstop's time again, so it could
    /// walk for ever.
    #[test]
    fn a_walker_routed_again_and_again_to_new_ends_ends() {
        let (a, b) = ([0, 0], [10_000_000, 0]);
        let ends = [[5_000_000, 20_000_000], [5_000_000, -8_000_000]];
        let walk = |t, n: u32| {
            let (here, aim) = to_and_fro(t, a, b);
            (here, Some(aim), ends[n as usize % 2])
        };
        let (at, n) = run(4000, walk, |_| false);
        let at = at.expect("ends with the reroute rung");
        assert!(n >= 2, "routed again {n} times");
        assert!(at <= 38_000_000, "rerouted by the rung, ended at {at} µs");
        let (at, n) = run(4000, walk, |t| t % 60 == 59);
        let at = at.expect("ends with its end moved");
        assert!(n >= 5, "routed again {n} times");
        assert!(at <= 32_000_000, "rerouted every 3 s, ended at {at} µs");
    }

    /// One walk to one leg's end, `stops` in turn: from so many metres before it freely to so many, held there, and led
    /// round over a link and back `away` seconds later; from the last it is free all the way. How far from the end its
    /// order ends, µm, if it does.
    fn led_round(stops: &[(i64, i64)], away: i64) -> Option<i64> {
        let end = [0, 0];
        let mut now = 0;
        let mut c = Clock::new(0, now);
        for (k, &(from, to)) in stops.iter().enumerate() {
            let (mut x, to) = (from * 1_000_000, to * 1_000_000);
            if k > 0 {
                now += away * SECOND;
                c = c.back(0, now, [x, 0]);
            }
            let mut rerouted = false;
            while !rerouted {
                if x == 0 {
                    return None;
                }
                x = (x - 70_000).max(to);
                now += TICK;
                c.seen(now, [x, 0], Some(end), end);
                if now - c.at >= SECOND {
                    c.second(now, [x, 0], SPEED, None);
                    if c.idle == 0 {
                        c.rung = 0;
                    }
                }
                if c.idle >= END {
                    return Some(x);
                }
                if c.idle >= REROUTE && c.rung == 0 {
                    c.rung = 1;
                    rerouted = true;
                }
            }
        }
        panic!("the last stretch is free: {stops:?}");
    }

    /// #10258: a walker led round and back to where it had stood goes on with the time it had stood there, or it would
    /// begin again each time, for ever; but its way back there is no standing: held twice, then free, it arrives.
    #[test]
    fn a_walker_led_round_and_back_arrives_when_free_and_ends_when_held() {
        for away in [5, 15, 40, 90] {
            for (first, second) in [(45, 25), (45, 38), (45, 50), (60, 60)] {
                let free = [(60, 40), (first, 20), (second, 0)];
                assert_eq!(led_round(&free, away), None, "{free:?}, {away} s round");
            }
            // Held at the same place each time: from the second it stands on until its order ends there.
            let held = [(5, 2), (4, 2), (4, 2)];
            assert_eq!(led_round(&held, away), Some(2_000_000), "{away} s round");
        }
    }

    /// #4914's long walks, in a served world: the planner's line comes on its third tick, then leads 14 m away from
    /// the leg's end, 14 m across and 24 m back past it (47 s). The way left is measured through the corners from the
    /// first tick with a line, and coming nearer each new corner is progress: it is never routed again. Before, the
    /// straight distance on the first ticks was taken as its least way left, and it was routed again on its way.
    #[test]
    fn a_walk_round_a_block_away_from_its_end_is_progress() {
        let to = [0, -10_000_000];
        let line = [
            [0, 0],
            [0, 14_000_000],
            [14_000_000, 14_000_000],
            [14_000_000, -10_000_000],
            to,
        ];
        let walk = |t: i64, _| {
            if t < 2 {
                return ([0, 0], None, to);
            }
            let (here, aim) = along(t - 2, &line, false);
            (here, Some(aim), to)
        };
        assert_eq!(run(940, walk, |_| false), (None, 0));
        // Held where its line begins, it is routed again at 3 s and ends at [`END`].
        let held = |_, _| ([0, 0], Some([0, 14_000_000]), to);
        assert_eq!(run(1400, held, |_| false), (Some(END), 1));
    }

    /// A lane that winds away from the leg's end, 39 m of it before it turns back outside (73 m, 52 s): no corner of it
    /// is nearer that end than the first was, and what is left of the line is. Before, the backstop took it for circling
    /// at 30 s and its order ended at 45 s, at full walking speed. Without what is left of the line, it still would.
    #[test]
    fn a_long_way_round_by_many_corners_is_progress() {
        let to = [0, -2_000_000];
        let mut line = vec![[0, 0]];
        line.extend((1..=11).map(|k| [(k % 2) * 1_500_000, k * 3_000_000]));
        line.extend([[4_000_000, 34_000_000], [4_000_000, -2_000_000], to]);
        let ends = |read: bool| {
            let mut c = Clock::new(0, 0);
            (0..1_100).map(|t| t * TICK).find(|&now| {
                let (here, aim) = along(now / TICK, &line, false);
                if here == to {
                    return false;
                }
                c.seen(now, here, Some(aim), to);
                if now - c.at >= SECOND {
                    let k = line.iter().position(|p| *p == aim).expect("a corner");
                    let mut left = dist(here, aim);
                    left += line[k..].windows(2).map(|w| dist(w[0], w[1])).sum::<i64>();
                    c.second(now, here, SPEED, read.then_some(left));
                }
                c.idle >= END
            })
        };
        assert_eq!(ends(true), None);
        assert!(ends(false).is_some_and(|at| at < 48 * SECOND));
    }

    /// Open ground everywhere: every point legal, no links.
    struct Open;
    impl World for Open {
        fn plan(&mut self, _: &crate::mover::Body, _: Id, _: Vec3) -> Result<Vec<Leg>, Refusal> {
            Ok(Vec::new())
        }
    }
    impl Unstick for Open {
        fn moved(&self, _: Id) -> Option<Micros> {
            None
        }
        fn far_end(&self, _: Id, _: Id, _: Vec3) -> Option<(Id, Vec3)> {
            None
        }
        fn nearest(&self, _: Id, at: Vec3) -> Option<Vec3> {
            Some(at)
        }
    }

    /// Open ground with a pillar: no point within 0.2 m of (2 m, 0.38 m) is legal, its nearest legal point pushed out.
    struct Pillar;
    const PILLAR: (i64, i64, i64) = (2_000_000, 380_000, 200_000);
    impl World for Pillar {
        fn plan(&mut self, _: &crate::mover::Body, _: Id, _: Vec3) -> Result<Vec<Leg>, Refusal> {
            Ok(Vec::new())
        }
    }
    impl Unstick for Pillar {
        fn moved(&self, _: Id) -> Option<Micros> {
            None
        }
        fn far_end(&self, _: Id, _: Id, _: Vec3) -> Option<(Id, Vec3)> {
            None
        }
        fn nearest(&self, _: Id, at: Vec3) -> Option<Vec3> {
            let (cx, cz, r) = PILLAR;
            let d = len(at, Vec3::new(cx, at.y, cz));
            Some(if d >= r {
                at
            } else {
                Vec3::new(cx + (at.x - cx) * r / d.max(1), at.y, cz + r)
            })
        }
    }

    /// #6187: a step aside's straight way stays on legal ground. A body 0.1 m north of a walker's line along z = 0,
    /// a pillar of 0.2 m round 0.38 m north of the line: the nearer spot north (0.66 m off the line, legal) is behind the
    /// pillar, so the body steps south, and every point of its way is legal. On open ground it steps north.
    #[test]
    fn a_step_aside_never_walks_through_a_pillar() {
        let node = Id::new(replica::ids::Scope([7; 16]), 4).unwrap();
        let line = (Vec3::ZERO, Vec3::new(4_000_000, 0, 0));
        let at = Vec3::new(2_000_000, 0, 100_000);
        let open = aside(&Open, node, (at, Size::Standard), line, &[], |_| true).expect("a spot");
        assert!(open.z > 0 && Pillar.legal(node, open), "{open:?}");
        let to = aside(&Pillar, node, (at, Size::Standard), line, &[], |_| true).expect("a spot");
        assert!(to.z < 0, "{to:?}");
        assert!(legal_way(&Pillar, node, at, to));
        assert!(!legal_way(&Pillar, node, at, open));
        for i in 0..=100 {
            let p = Vec3::new(
                at.x + (to.x - at.x) * i / 100,
                0,
                at.z + (to.z - at.z) * i / 100,
            );
            assert!(Pillar.legal(node, p), "{p:?} inside the pillar");
        }
    }

    /// Two standard bodies' least distance, µm: the tests below are all standard bodies.
    const STANDARD: i64 = Size::Standard.apart_mm(Size::Standard) * 1000;

    /// Places of standard bodies.
    fn standard(at: &[Vec3]) -> Vec<(Vec3, Size)> {
        at.iter().map(|&p| (p, Size::Standard)).collect()
    }

    /// The spots [`aside`] tries for a body at `at` off `line`, in its order, among those `walks` allows: each found
    /// one ruled out by `walks` for the next (as a body there would also rule out the way past it, #6182).
    fn spots_of(node: Id, at: Vec3, line: (Vec3, Vec3), walks: impl Fn(Vec3) -> bool) -> Vec<Vec3> {
        let mut out: Vec<Vec3> = Vec::new();
        while let Some(to) = aside(&Open, node, (at, Size::Standard), line, &[], |to| {
            walks(to) && !out.contains(&to)
        }) {
            out.push(to);
        }
        out
    }

    /// The ladder leaves out of `taken` the places farther than [`away`] from the still body: `aside` gives the same
    /// answer without them, for long lines and lines of a few µm or none (whose direction across is rounded down the
    /// most), with places on every spot it tries and just past the bound.
    #[test]
    fn places_beyond_away_never_change_a_step_aside() {
        let node = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
        // The review's case: a line of 1 µm, a place on each of the six spots `aside` tries (none free), and one
        // farther out that is free only when those six are left out.
        let (line, at) = (
            (Vec3::ZERO, Vec3::new(1, 0, 1)),
            Vec3::new(330_000, 0, -329_999),
        );
        let spots = spots_of(node, at, line, |_| true);
        assert_eq!(spots.len(), 6, "{spots:?}");
        for to in &spots {
            assert!(len(*to, at) <= away(at, line, STANDARD), "{to:?} past away");
        }
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = |m: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (2 * m as u64 + 1)) as i64 - m
        };
        let mut found = 0;
        for case in 0..6000 {
            let a = Vec3::new(next(400_000), 0, next(400_000));
            // Long lines, lines of a few µm, and none.
            let reach = [3_000_000, 3_000, 2][case % 3];
            let line = (a, Vec3::new(a.x + next(reach), 0, a.z + next(reach)));
            let at = Vec3::new(a.x + next(700_000), 0, a.z + next(700_000));
            let bound = away(at, line, STANDARD);
            // Every spot it would try is taken, then places in a ring just inside and just past the bound.
            let mut taken = spots_of(node, at, line, |_| true);
            for _ in 0..1 + next(30).unsigned_abs() {
                let r = bound + next(40_000);
                let (x, z) = (next(1_000), next(1_000));
                let k = len(Vec3::ZERO, Vec3::new(x, 0, z)).max(1);
                taken.push(Vec3::new(at.x + x * r / k, 0, at.z + z * r / k));
            }
            // Free some spots at random, so some cases step aside.
            taken.retain(|_| next(2) != 0);
            let near: Vec<Vec3> = taken
                .iter()
                .copied()
                .filter(|&t| len(t, at) <= bound)
                .collect();
            let whole = aside(
                &Open,
                node,
                (at, Size::Standard),
                line,
                &standard(&taken),
                |_| true,
            );
            assert_eq!(
                aside(
                    &Open,
                    node,
                    (at, Size::Standard),
                    line,
                    &standard(&near),
                    |_| true
                ),
                whole,
                "case {case}"
            );
            found += usize::from(whole.is_some());
        }
        assert!(found > 100, "the cases step bodies aside ({found})");
    }

    /// #5628: a step aside goes only where `walks` says the body could walk. A body 0.2 m from a fence at z = 10 m,
    /// the ground past it (z above 10 m) shut off from its own, and a walker passing along a line just past the fence:
    /// `aside` steps the body onto its own side, the nearer spot first and then a step further, up to three, and never
    /// across. With every spot allowed (the rule before #5628) one is across.
    #[test]
    fn a_step_aside_never_crosses_a_fence() {
        let node = Id::new(replica::ids::Scope([7; 16]), 3).unwrap();
        let at = Vec3::new(5_000_000, 0, 9_800_000);
        let line = (
            Vec3::new(0, 0, 10_300_000),
            Vec3::new(10_000_000, 0, 10_300_000),
        );
        let taken = spots_of(node, at, line, |to: Vec3| to.z < 10_000_000);
        assert_eq!(taken.len(), 3, "{taken:?}");
        assert!(taken.iter().all(|t| t.z < 10_000_000), "{taken:?}");
        // The same steps with every spot walkable (the rule before #5628) put it across the gap.
        let before = spots_of(node, at, line, |_| true);
        assert!(before.iter().any(|t| t.z > 10_000_000), "{before:?}");
    }

    #[test]
    fn i9248_one_micrometre_short_preserves_both_oblique_exits() {
        let node = Id::new(replica::ids::Scope([7; 16]), 4).unwrap();
        for sign in [-1, 1] {
            let to = back_out(
                &Open,
                node,
                (Vec3::ZERO, Size::Standard),
                Vec3::new(-1, 0, 0),
                &standard(&[Vec3::ZERO]),
                |p| p.x >= 500_000 && sign * p.z >= 290_000,
            )
            .expect("a step thirty degrees from straight back");
            assert_eq!((to.x, to.z), (519_600, sign * 300_000));
        }
    }

    #[test]
    fn i9248_one_micrometre_diagonal_preserves_the_step_limit() {
        let node = Id::new(replica::ids::Scope([7; 16]), 4).unwrap();
        let diagonal = Vec3::new(-1, 0, -1);
        let taken = standard(&[Vec3::ZERO]);
        let step = back_out(
            &Open,
            node,
            (Vec3::ZERO, Size::Standard),
            diagonal,
            &taken,
            |_| true,
        )
        .unwrap();
        assert_eq!(step.x, step.z);
        assert!((599_999..=600_000).contains(&len(step, Vec3::ZERO)));
        for goal in [diagonal, Vec3::new(-1000, 0, -44)] {
            let too_far = back_out(
                &Open,
                node,
                (Vec3::ZERO, Size::Standard),
                goal,
                &taken,
                |p| i128::from(p.x).pow(2) + i128::from(p.z).pow(2) > i128::from(BACK_MAX).pow(2),
            );
            assert_eq!(too_far, None);
        }
    }

    #[test]
    fn i9248_a_narrow_exit_on_either_side_of_a_held_landing() {
        let node = Id::new(replica::ids::Scope([7; 16]), 4).unwrap();
        let limit = BACK_MAX + skills::route::QUEUE_GROUND;
        for exit in [
            Vec3::new(0, 0, 2_600_000),
            Vec3::new(0, 0, -2_600_000),
            Vec3::new(2_600_000, 0, 0),
        ] {
            let search = |taken: &[Vec3], max| {
                back_out_within(
                    &Open,
                    node,
                    (Vec3::ZERO, Size::Standard),
                    Vec3::new(1_000_000, 0, 1_000_000),
                    &standard(taken),
                    How { limit: max, ..BACK },
                    |p| On::of(len(exit, p) < 50_000),
                )
            };
            assert_eq!(search(&[Vec3::ZERO], BACK_MAX), None);
            assert_eq!(search(&[Vec3::ZERO], limit), Some(exit));
            assert_eq!(search(&[Vec3::ZERO, exit], limit), None);
            let between = Vec3::new(exit.x / 2, 0, exit.z / 2);
            assert_eq!(search(&[Vec3::ZERO, between], limit), None);
        }
    }

    /// #5711: a walker refused 325 mm short of a crowd's front row, the way to its goal through it, steps straight back
    /// by the least step that gives it both radii from every body, passing none nearer than it is or than
    /// [`BACK_SQUEEZE`]; with a body behind it too, it turns aside; ringed, it squeezes out between two; with that room
    /// already, or none within reach it may walk to, it stays.
    #[test]
    fn a_refused_walker_steps_back_out_of_a_crowds_room() {
        let node = Id::new(replica::ids::Scope([7; 16]), 4).unwrap();
        let apart = STANDARD;
        let goal = Vec3::new(0, 0, 0);
        let out = |at: Vec3, goal: Vec3, taken: &[Vec3], walks: fn(Vec3) -> bool| {
            back_out(
                &Open,
                node,
                (at, Size::Standard),
                goal,
                &standard(taken),
                walks,
            )
        };
        let at = Vec3::new(0, 0, 1_325_000);
        let front = [
            Vec3::new(0, 0, 1_000_000),
            Vec3::new(-560_000, 0, 1_000_000),
            Vec3::new(560_000, 0, 1_000_000),
        ];
        let ok_from = |at: Vec3, to: Vec3, taken: &[Vec3]| {
            taken.iter().all(|&t| {
                len(t, to) >= apart && to_segment(at, to, t) >= len(t, at).min(BACK_SQUEEZE)
            })
        };
        let ok = |to: Vec3, taken: &[Vec3]| ok_from(at, to, taken);
        let to = out(at, goal, &front, |_| true).expect("a step back");
        assert_eq!(
            (to.x, to.z),
            (0, 1_575_000),
            "straight back, the least step to both radii from the front row"
        );
        assert!(ok(to, &front));
        // A body behind it as well: it turns aside, still out of every body's room.
        let mut hemmed = front.to_vec();
        hemmed.push(Vec3::new(0, 0, 2_000_000));
        let to = out(at, goal, &hemmed, |_| true).expect("a step aside");
        assert!(ok(to, &hemmed) && to.z > at.z - 100_000, "{to:?}");
        // Ringed by six bodies 400 mm round it (the probe's refused walkers stood so): it squeezes out between two.
        let ring: Vec<Vec3> = [
            (400, 0),
            (200, 346),
            (-200, 346),
            (-400, 0),
            (-200, -346),
            (200, -346),
        ]
        .map(|(x, z)| Vec3::new(x * 1000, 0, z * 1000))
        .to_vec();
        let centre = Vec3::new(0, 0, 0);
        let to = out(centre, Vec3::new(1_000_000, 0, 0), &ring, |_| true).expect("out of the ring");
        assert!(ok_from(centre, to, &ring), "{to:?}");
        // Room already: it stays. Nowhere it may walk to: it stays.
        let far = [Vec3::new(0, 0, 1_000_000 - apart)];
        assert_eq!(out(at, goal, &far, |_| true), None);
        assert_eq!(out(at, goal, &front, |_| false), None);
    }

    /// A surface's `holds` (its cells, then its triangles) says a point is on the ground exactly when
    /// `exits::piece_of` (every triangle) does: inside, outside, on edges and corners, across two cells, with triangles
    /// wound either way and one of no area lying inside another.
    #[test]
    fn a_surface_holds_what_its_pieces_hold() {
        let node = Id::new(replica::ids::Scope([7; 16]), 2).unwrap();
        let piece = |vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>| crate::ground::Piece {
            outline: vec![vertices.clone()],
            vertices,
            triangles,
            ground: Ground::Dry,
        };
        let pieces = vec![
            // A square across the 16 m cells' corner, one triangle wound each way.
            piece(
                vec![
                    [10_000, 0, 10_000],
                    [22_000, 0, 10_000],
                    [22_000, 0, 22_000],
                    [10_000, 0, 22_000],
                ],
                vec![[0, 1, 2], [0, 3, 2]],
            ),
            // A thin wedge, and a triangle of no area along a line inside the square.
            piece(
                vec![
                    [-3_000, 0, -3_000],
                    [9_000, 0, -2_000],
                    [-2_000, 0, 7_000],
                    [12_000, 0, 12_000],
                    [14_000, 0, 14_000],
                    [18_000, 0, 18_000],
                ],
                vec![[0, 1, 2], [3, 4, 5]],
            ),
        ];
        let surface = crate::mover::Surface::new(node, pieces.clone());
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |m: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (2 * m as u64 + 1)) as i64 - m
        };
        let corners = [
            -3_000, 9_000, -2_000, 7_000, 10_000, 12_000, 14_000, 16_000, 18_000, 22_000,
        ];
        let (mut on, mut off) = (0, 0);
        for case in 0..20_000 {
            // Points anywhere, and points on the grid of the corners (edges and corners exactly).
            let at = if case % 2 == 0 {
                Vec3::new(
                    8_000_000 + next(16_000_000),
                    0,
                    8_000_000 + next(16_000_000),
                )
            } else {
                let c = |k: i64| corners[k.unsigned_abs() as usize % corners.len()] as i64 * 1000;
                Vec3::new(c(next(20)), 0, c(next(20)))
            };
            let held = crate::ground::exits::piece_of(&pieces, at).is_some();
            assert_eq!(surface.holds([at.x, at.z]), held, "{at:?}");
            if held { on += 1 } else { off += 1 }
        }
        assert!(on > 1000 && off > 1000, "{on} on, {off} off");
    }

    /// A surface keeps a point (its cells) exactly when `exits::nearest` (every triangle) gives that point back: on the
    /// ground, off it, within a few µm of edges and corners and of a cell's line, and at the centres of triangles so
    /// thin that the centre, rounded, lies off them. The nearest point is asked for such a centre and for nothing else.
    #[test]
    fn a_surface_keeps_the_points_that_are_their_own_nearest() {
        let node = Id::new(replica::ids::Scope([7; 16]), 2).unwrap();
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = |m: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (2 * m as u64 + 1)) as i64 - m
        };
        let mut triangles = vec![
            [[10_000, 10_000], [22_000, 10_000], [22_000, 22_000]],
            [[10_000, 10_000], [10_000, 22_000], [22_000, 22_000]],
            // Ends on a line of cells; of no area.
            [[-3_000, -3_000], [0, -2_000], [-2_000, 7_000]],
            [[12_000, 12_000], [14_000, 14_000], [18_000, 18_000]],
            // With corners and an edge exactly on lines of cells.
            [[-16_000, 0], [16_000, 0], [0, -16_000]],
        ];
        // Two so thin that the rounded centre lies off them, beside one long edge and beside another.
        let thin = [
            [[7_502, 33_931], [7_501, 31_310], [7_505, 41_793]],
            [[2_905, 42_566], [-302, 42_568], [2_904, 42_566]],
        ];
        triangles.extend(thin);
        // A 6 m square of ground moved to (30 m, -20 m) and turned by some degrees, cut in 1 m squares, on whole mm.
        for turn in [7.0_f64, 30.0, 45.0, 211.0] {
            let (sin, cos) = turn.to_radians().sin_cos();
            let at = |x: i32, z: i32| {
                let (x, z) = (f64::from(x) * 1000.0, f64::from(z) * 1000.0);
                let c = (x * cos - z * sin, x * sin + z * cos);
                [30_000 + c.0.round() as i32, -20_000 + c.1.round() as i32]
            };
            for (x, z) in (-3..3).flat_map(|x| (-3..3).map(move |z| (x, z))) {
                let corners = [at(x, z), at(x + 1, z), at(x + 1, z + 1), at(x, z + 1)];
                triangles.push([corners[0], corners[1], corners[2]]);
                triangles.push([corners[0], corners[2], corners[3]]);
            }
        }
        // Slivers: 1 mm² or so over some metres, wherever they lie.
        for _ in 0..400 {
            let a = [next(15_000) as i32, next(15_000) as i32];
            let e = [next(4_000) as i32, next(4_000) as i32];
            let off = [next(1) as i32, next(1) as i32];
            triangles.push([
                a,
                [a[0] + e[0], a[1] + e[1]],
                [a[0] + 2 * e[0] + off[0], a[1] + 2 * e[1] + off[1]],
            ]);
        }
        let pieces: Vec<_> = triangles
            .iter()
            .map(|t| {
                let vertices: Vec<[i32; 3]> = t.iter().map(|p| [p[0], 0, p[1]]).collect();
                crate::ground::Piece {
                    outline: vec![vertices.clone()],
                    vertices,
                    triangles: vec![[0, 1, 2]],
                    ground: Ground::Dry,
                }
            })
            .collect();
        let surface = crate::mover::Surface::new(node, pieces.clone());
        let um = |v: i32| i64::from(v) * 1000;
        let centre =
            |t: &[[i32; 2]; 3]| [0, 1].map(|k| (um(t[0][k]) + um(t[1][k]) + um(t[2][k])) / 3);
        let off_theirs = thin.map(|t| centre(&t)).map(|[x, z]| {
            let at = Vec3::new(x, 0, z);
            let given = crate::ground::exits::nearest(&pieces, at).map(|(_, p)| p);
            (surface.holds([x, z]), given == Some(at), surface.keeps(at))
        });
        assert_eq!(off_theirs, [(false, true, true); 2], "on, given back, kept");
        let centres: BTreeSet<[i64; 2]> = triangles.iter().map(centre).collect();
        let asked = &crate::mover::NEAREST_ASKED;
        asked.set(0);
        let mut centres_off = 0;
        let (mut on, mut off, mut rounded) = (0, 0, 0);
        for case in 0..20_000 {
            let t = triangles[next(1 << 40).unsigned_abs() as usize % triangles.len()];
            let along = |k: usize, i: i64| um(t[0][k]) + (um(t[1][k]) - um(t[0][k])) * i / 10;
            let (x, z) = match case % 4 {
                0 => (next(25_000_000), next(25_000_000)),
                // On an edge or a corner (tenths of a whole number of mm are whole µm), and beside it.
                1 => {
                    let i = next(10).abs();
                    let by = next(1) * next(4);
                    (along(0, i) + by, along(1, i) + next(1) * by)
                }
                // On a line of cells and beside it, along either axis, on the ground's own edges too.
                2 => {
                    let line = next(2) * 16_000_000 + next(1) * next(4);
                    let other = [next(24_000_000), along(1, next(10).abs())][case / 4 % 2];
                    [(line, other), (other, line)][case / 8 % 2]
                }
                _ => centre(&t).into(),
            };
            let at = Vec3::new(x, 0, z);
            let nearest = crate::ground::exits::nearest(&pieces, at).map(|(_, p)| p);
            let kept = surface.holds([x, z]) || nearest == Some(at);
            assert_eq!(surface.keeps(at), kept, "{at:?}");
            rounded += i32::from(kept && !surface.holds([x, z]));
            centres_off += usize::from(!surface.holds([x, z]) && centres.contains(&[x, z]));
            if kept { on += 1 } else { off += 1 }
        }
        println!("{on} kept, {off} not, {rounded} of those kept only as a rounded centre");
        assert!(on > 1000 && off > 1000, "{on} kept, {off} not");
        assert!(rounded > 0, "no rounded centre was met");
        assert_eq!(
            asked.get(),
            centres_off,
            "the nearest point is asked for a rounded centre only"
        );
    }
}
