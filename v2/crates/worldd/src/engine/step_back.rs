//! #9261: a crew's part comes down loose on the ground, and a carrier whose own body reaches over its edge there steps
//! back first. How far follows from the body's radius and the part's outline where it comes to rest, never from a kind
//! or a class by name. A put at a point and a set-down both ask here, so they never disagree about one act.
use super::carry_room::{PlacesAt, apart as clear_of, body_path, place_unknown};
use super::{class_radius, quad_distance, root_at, way_is_ground};
use crate::assembly::{
    Carrier, Stated, WAY_BLOCKED, Walk, in_the_way, met_at_rest, out_of_reach, pace, set_in_time,
    walk_clear, way_blocked,
};
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::activity::Tested;
use sim::activity::carry::Quad;
use sim::controller::Controller;
use std::collections::BTreeSet;

/// How far apart the points of a step back are tried, µm.
const BY: i64 = 10_000;
/// How far beyond a body's radius it stands from the outline, µm: the part's own sweep down ([`super::fit_room`]) rounds
/// its room out by less.
const OFF: i64 = 2_000;
/// The ways a step back is tried: straight off the part's edge, then turned 15°, 30° and 45° either way, as cosine and
/// sine in millionths.
const TURNS: [(i64, i64); 7] = [
    (1_000_000, 0),
    (965_926, 258_819),
    (965_926, -258_819),
    (866_025, 500_000),
    (866_025, -500_000),
    (707_107, 707_107),
    (707_107, -707_107),
];

/// What a crew's step back is judged against: the world as it is at the ask.
pub(super) struct Yard<'a> {
    pub tree: &'a Tree,
    pub c: &'a Controller,
    pub town: &'a sim::walk::town::Town,
    pub ground: Id,
    pub places_at: &'a PlacesAt,
    /// The kinds of closed container: a body in one is never named (#8717).
    pub closed: &'a BTreeSet<String>,
}

/// The way off `outline` at `p`, on the plan: from the outline's nearest point, or from its middle for a point on it.
fn way_off(outline: &Quad, p: Vec3) -> [i64; 2] {
    let edge = |k: usize| {
        let (a, b) = (outline[k], outline[(k + 1) % 4]);
        let d = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
        let w = [i128::from(p.x - a[0]), i128::from(p.z - a[1])];
        let dd = (d[0] * d[0] + d[1] * d[1]).max(1);
        let t = (w[0] * d[0] + w[1] * d[1]).clamp(0, dd);
        [w[0] - d[0] * t / dd, w[1] - d[1] * t / dd]
    };
    let far = |v: &[i128; 2]| v[0] * v[0] + v[1] * v[1];
    let nearest = (0..4).map(edge).min_by_key(far);
    match nearest.filter(|v| far(v) > 0 && quad_distance(outline, [p.x, p.z]) > 0) {
        Some(v) => v.map(|n| n as i64),
        None => {
            let middle = |i: usize| outline.iter().map(|q| q[i] / 4).sum::<i64>();
            [p.x - middle(0), p.z - middle(1)]
        }
    }
}

/// The steps back of the carriers whose bodies would be over `outline`, the part's where it rests: `stands`, each
/// carrier where it is now and where it would stand as the part comes down. A step ends at the first point off the
/// outline by the body's own radius that the carrier may walk straight to over its ground, that keeps its room from
/// everybody, and that its hold is in reach from with the crew's node at each of `nodes`. None where nobody needs one.
/// Refused, naming the first carrier with no such point and what is behind it: nobody has moved then.
pub(super) fn steps_back(
    on: &Yard,
    (crew, part): (Id, Id),
    stands: &[(Carrier, Vec3)],
    nodes: &[(Vec3, Quat)],
    outline: &Quad,
) -> Result<Vec<Walk>, Stated> {
    let mut ends: Vec<(Id, Vec3)> = stands.iter().map(|(c, to)| (c.body, *to)).collect();
    let mut steps = Vec::new();
    for (k, (carrier, to)) in stands.iter().enumerate() {
        let who = carrier.body;
        let room = class_radius(on.c, who) * 1000 + OFF;
        let short = room - quad_distance(outline, [to.x, to.z]);
        if short <= 0 {
            continue;
        }
        let way = way_off(outline, *to);
        let long = (i128::from(way[0]).pow(2) + i128::from(way[1]).pow(2))
            .isqrt()
            .max(1);
        let out = |(cos, sin): (i64, i64), far: i64| {
            let (x, z) = (i128::from(way[0]), i128::from(way[1]));
            let (cos, sin) = (i128::from(cos), i128::from(sin));
            let by = |v: i128| (v * i128::from(far) / 1_000_000 / long) as i64;
            Vec3::new(
                to.x + by(x * cos - z * sin),
                to.y,
                to.z + by(x * sin + z * cos),
            )
        };
        let reaches = |p: Vec3| {
            let there = Carrier {
                feet: p,
                ..*carrier
            };
            nodes.iter().all(|n| out_of_reach(&[there], *n).is_ok())
        };
        // Twice what is short takes a way turned 45° clear, and one off a corner.
        let points = TURNS
            .iter()
            .flat_map(|&t| (0..=(2 * short) / BY + 1).map(move |n| (t, n * BY)));
        let found = points.map(|(t, far)| out(t, far)).find(|p| {
            quad_distance(outline, [p.x, p.z]) >= room
                && reaches(*p)
                && way_is_ground(on.c, on.town, on.ground, who, carrier.feet, *p)
                && met(on, &ends, who, *p).is_none()
        });
        let Some(p) = found else {
            let behind = out(TURNS[0], short + BY);
            let held = reaches(behind);
            return Err(no_room(on, (crew, part), &ends, carrier, behind, held));
        };
        ends[k].1 = p;
        steps.push(Walk {
            body: who,
            from: carrier.feet,
            to: p,
            speed: 0,
        });
    }
    Ok(steps)
}

/// The body that `who`'s straight walk to `to` would come too near, the crew's others walking to their `ends`.
fn met(on: &Yard, ends: &[(Id, Vec3)], who: Id, to: Vec3) -> Option<Id> {
    let path = |id: Id| {
        let from = *on.c.body(id)?;
        let end = match ends.iter().find(|(b, _)| *b == id) {
            _ if id == who => Some(to),
            Some((_, p)) => Some(*p),
            None => None,
        };
        let mut there = from;
        if let Some(p) = end {
            there.pose.position = root_at(on.c, id, p).ok()?;
        }
        Some([from, there])
    };
    let body = |id| body_path(on.tree, on.ground, on.c, &path, id, Some(on.places_at));
    let Some(mine) = body(who) else {
        return Some(who);
    };
    on.c.ids()
        .filter(|id| *id != who && !place_unknown(on.c, on.places_at, *id))
        .find(|id| !body(*id).is_some_and(|other| clear_of(mine, other)))
}

/// The refusal of a put or a set-down whose carrier cannot step back to `to`: what is behind it, by name where one
/// thing or body is.
fn no_room(
    on: &Yard,
    (crew, part): (Id, Id),
    ends: &[(Id, Vec3)],
    carrier: &Carrier,
    to: Vec3,
    held: bool,
) -> Stated {
    let who = carrier.body;
    let words = |why: String| {
        format!(
            "{} has no room to step back as {} comes down: {why}; next: carry {} to another place, then put it down there",
            show(who),
            show(part),
            show(crew)
        )
    };
    if let Some(other) = met(on, ends, who, to).filter(|o| *o != who) {
        return in_the_way(WAY_BLOCKED, on.tree, on.closed, other, |it| {
            words(format!("{it} is behind it"))
        });
    }
    let room = class_radius(on.c, who) + sim::ground::CUT_ROOM;
    let meets = |fx: &sim::activity::carry::Fixed| !walk_clear(fx, carrier.feet, to, room);
    let ground = way_is_ground(on.c, on.town, on.ground, who, carrier.feet, to);
    let thing = (!ground)
        .then(|| met_at_rest(on.tree, on.ground, &meets))
        .flatten();
    let why = match thing {
        Some((it, _)) => format!("{} is behind it", show(it)),
        None if ground && !held => "it would let go of its hold".to_owned(),
        None => "no ground it can stand on is behind it".to_owned(),
    };
    let tested = Tested::AtRest {
        thing: thing.map(|t| t.0),
        loose: thing.is_some_and(|t| t.1),
    };
    way_blocked((!ground).then_some(tested), words(why))
}

/// How long `steps`, taken together, take at a set-in's pace while the part moves `least` µm; each is given the pace
/// that has it there in time. No time at all where nobody steps.
pub(super) fn time_for(steps: &mut [Walk], least: i64) -> Micros {
    let far = |w: &Walk| super::apart(w.from, w.to);
    let Some(most) = steps.iter().map(far).max() else {
        return 0;
    };
    let span = set_in_time(most.max(least));
    for w in steps {
        w.speed = pace(w.from, w.to, span);
    }
    span
}
