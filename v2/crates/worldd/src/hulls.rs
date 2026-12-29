//! The way a boat takes over the water, kept clear for the whole of it (#11169): its width and its length, off the shore,
//! off what stands in the water or on it, and off whatever else lies there on a course of its own. It is a
//! boat by what its entry says ([`crate::courses::boat_speed`]), a library's or a creator's own, and so is how large it is
//! ([`size`]). The way itself is [`sim::courses::punts::reach_whole`], round what lies in it
//! [`sim::courses::punts::through`]. Anything else on a course is steered as before.
//! What it meets once it is under way is [`gives_way`]'s.

use std::collections::BTreeMap;

use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::schedule::F_COURSE;
use replica::schedule::course::{Course, place_at};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::courses::punts::{
    ASIDE, Hull, Shut, There, first_box, reach, reach_whole, takes_up, through,
};
use sim::ground::Terrain;
use sim::ground::scene::{F_SOLIDS, Solid, solids_there, solids_under};
use sim::walk::town::Town;

use crate::courses::Waters;

pub mod gives_way;

/// How far off, µm, the point is that somebody whose way is shut is told instead, or half of it ([`instead`]).
const NEAR: i64 = 10_000_000;

/// What stands about a way, to read it from: every kind's entry, and the ground the walkers have.
#[derive(Clone, Copy)]
pub struct About<'a> {
    pub entries: &'a Json,
    pub town: &'a Town,
}

/// The hull of `thing`, a boat ([`size`]). `None` for what is no boat.
fn hull(live: &Tree, entries: &Json, thing: Id) -> Option<Hull> {
    let n = live.node(live.handle(thing)?)?;
    let entry = crate::edit_places::entry_of(live, entries, n.kind().as_str(), n.fields())?;
    crate::courses::boat_speed(&entry)?;
    size(live, Some(&*entry), thing)
}

/// How large `thing` is on the water, its origin in the middle: its hull by the boxes its `entry` says, else by its bounds,
/// which its oars and its sail are in too, as [`Hull::wide`] is; one with no entry by its own boxes. Not by the boxes a
/// seeded one has of its own: they are what a Soul bumps into aboard, a canoe's thwarts and no more of a sailboat than its
/// mast.
pub fn size(live: &Tree, entry: Option<&Json>, thing: Id) -> Option<Hull> {
    let h = live.handle(thing)?;
    let geometry = entry.and_then(|e| e.get("geometry"));
    let said = geometry.and_then(|g| g.get("solids_mm")).and(entry);
    let said = said.and_then(replica::kinds::defined::solids_of);
    let rings: Vec<[[i64; 2]; 4]> = match (said, geometry) {
        (Some(rows), _) => {
            let of = BTreeMap::from([(F_SOLIDS, rows)]);
            let boxes = replica::kinds::solid::now(&of, Vec3::ZERO, Quat::IDENTITY);
            boxes.ok()?.iter().map(|b| b.ring).collect()
        }
        (None, Some(g)) if g.get("bounds_mm").is_some() => Vec::new(),
        (None, _) => {
            let boxes = solids_under(live, h, h).unwrap_or_default();
            boxes.iter().map(|b| b.ring).collect()
        }
    };
    let far = |k: usize| rings.iter().flatten().map(|p| p[k].abs()).max();
    let bounds = |k: usize| match geometry?.get("bounds_mm")?.arr()?.get(k)? {
        Json::Int(n) => i64::try_from(*n).ok()?.checked_mul(500),
        _ => None,
    };
    let half = [far(0).or_else(|| bounds(0))?, far(1).or_else(|| bounds(2))?];
    Some(Hull {
        half,
        wide: bounds(0).unwrap_or(0).max(half[0]),
    })
}

/// A box on a way: whose it is, and the same with its oars out, as is all of a boat there.
struct Lies {
    id: Id,
    boat: bool,
    solid: Solid,
    out: Solid,
}

/// The boxes within `bb` (x and z on `ground`, µm: least, then most) that `thing` may meet. What is on a course of its own
/// is where it stands now, and one under way at its home, where it comes to stand; a boat there with all of its hull.
fn boxes(
    live: &Tree,
    about: About<'_>,
    (thing, ground): (Id, Id),
    bb: [i64; 4],
    now: Micros,
) -> Vec<Lies> {
    let goes = |id: Id| {
        let n = live.handle(id).and_then(|h| live.node(h));
        n.is_some_and(|n| n.fields().get(&F_COURSE).and_then(Course::read).is_some())
    };
    let one = |id: Id, solid: Solid| Lies {
        id,
        boat: false,
        out: solid.clone(),
        solid,
    };
    let mut all: Vec<_> = (about.town.boxes_near(bb, thing))
        .filter(|(id, _)| !goes(*id))
        .map(|(id, b)| one(id, b.clone()))
        .collect();
    let Some(gh) = live.handle(ground) else {
        return all;
    };
    // By the box itself, never by its thing's middle: a long hull reaches into a way its middle is far from.
    let meets = |b: &Solid| {
        let over = |k: usize, least: i64, most: i64| {
            b.ring.iter().any(|p| p[k] >= least) && b.ring.iter().any(|p| p[k] <= most)
        };
        over(0, bb[0], bb[2]) && over(1, bb[1], bb[3])
    };
    for &c in live.children(gh).unwrap_or(&[]) {
        let Some(n) = live.node(c) else {
            continue;
        };
        let id = n.id();
        let (Some(home), Some(placed)) = (crate::carrier::home_of(n.fields()), n.place()) else {
            continue;
        };
        if id == thing {
            continue;
        }
        let (at, speed) = place_at(n.fields(), placed.position, now);
        let at = if speed == Vec3::ZERO { at } else { home };
        let there = solids_there(live, c, (gh, at, placed.orientation), gh).unwrap_or_default();
        let ahead = placed.orientation.rotate(Vec3::new(0, 0, 1_000_000)).ok();
        let boat = hull(live, about.entries, id).zip(ahead).and_then(|(h, d)| {
            let [solid, out] = [h, h.out()].map(|h| takes_up(at, [at.x + d.x, at.z + d.z], 0, h));
            let (solid, out) = (solid?, out?);
            Some(Lies {
                id,
                boat: true,
                solid,
                out,
            })
        });
        // First, so that a box of its own as far out doesn't stand for it.
        all.extend(boat.filter(|b| meets(&b.out)));
        all.extend(there.into_iter().filter(|b| meets(b)).map(|b| one(id, b)));
    }
    all
}

/// The first thing `thing` meets on the straight leg of its way over the water from `from` to `to` on `ground`, with all of its
/// width and length: `None` when it comes through (#11552). For whatever goes over water on a course, steered or on a round of
/// its own; one that says no size is taken as large as a round is laid out for ([`Hull::ROUND`]). The shore is not asked about.
/// What is on a course of its own is where it stands at `now`, and one under way at its home.
pub fn across(
    live: &Tree,
    about: About<'_>,
    (thing, ground): (Id, Id),
    (from, to): (Vec3, [i64; 2]),
    now: Micros,
) -> Option<Id> {
    let n = live.node(live.handle(thing)?)?;
    let entry = crate::edit_places::entry_of(live, about.entries, n.kind().as_str(), n.fields());
    let hull = size(live, entry.as_deref(), thing).unwrap_or(Hull::ROUND);
    let more = 2 * (hull.half[0] + hull.half[1]);
    let bb = [
        from.x.min(to[0]) - more,
        from.z.min(to[1]) - more,
        from.x.max(to[0]) + more,
        from.z.max(to[1]) + more,
    ];
    let there = boxes(live, about, (thing, ground), bb, now);
    let solids: Vec<&Solid> = there.iter().map(|b| &b.solid).collect();
    let (n, near) = first_box(from, to, hull, &solids)?;
    let (dx, dz) = (i128::from(to[0] - from.x), i128::from(to[1] - from.z));
    let reached = (dx * dx + dz * dz).isqrt() + i128::from(hull.half[1]);
    (i128::from(near) < reached).then(|| there[n].id)
}

/// A point the hull that `goes` all the way there can set off to, in the direction nearest to the one asked for (`to`), by
/// turns of 15 degrees to either side: told whoever steers it when that one is shut. Whole tenths of a metre, as told.
fn instead(here: Vec3, to: [i64; 2], goes: impl Fn([i64; 2]) -> bool) -> Option<[i64; 2]> {
    let (dx, dz) = (i128::from(to[0] - here.x), i128::from(to[1] - here.z));
    let len = (dx * dx + dz * dz).isqrt().max(1);
    let ahead = |far: i64| {
        let part = |d: i128| (d * i128::from(far) / len) as i64;
        Vec3::new(part(dx), 0, part(dz))
    };
    let tenth = |v: i64| (v + 50_000).div_euclid(100_000) * 100_000;
    (1..=12)
        .flat_map(|k| [k * 15_000, k * -15_000])
        .flat_map(|turn| [(turn, NEAR), (turn, NEAR / 2)])
        .filter_map(|(turn, far)| Quat::from_yaw_mdeg(turn).ok()?.rotate(ahead(far)).ok())
        .map(|p| [tenth(here.x + p.x), tenth(here.z + p.z)])
        .find(|to| goes(*to))
}

/// The points `thing`, on `ground` at `here`, comes through on its way toward `to` over `waters`, all of it clear, round what
/// lies there ([`through`]); else why it does not set off and what `rider`, who steers it, can do: `None` when it has no more
/// to say than that there is no water that way. It is not sent off to end before what it cannot come round either, but told
/// how far it would come.
pub fn way(
    live: &Tree,
    about: About<'_>,
    rider: Id,
    (thing, ground): (Id, Id),
    (waters, terrain): &Waters,
    (here, to): (Vec3, [i64; 2]),
    now: Micros,
) -> Result<Vec<Vec3>, Option<Refusal>> {
    let terrain = terrain.as_ref();
    let Some(hull) = hull(live, about.entries, thing) else {
        return reach(waters, terrain, here, to)
            .map(|p| vec![p])
            .ok_or(None);
    };
    let tops = about.town.open_ground().and_then(|(_, tops)| tops);
    let tops: Option<&Terrain> = tops.as_deref().or(terrain);
    let more = 2 * (hull.half[0] + hull.half[1]);
    let near = |bb| boxes(live, about, (thing, ground), bb, now);
    let go = |to, near: &[Lies]| {
        let solids: Vec<&Solid> = near.iter().map(|b| &b.solid).collect();
        reach_whole((waters, terrain, tops), here, to, hull, &solids)
    };
    let aside = ASIDE + more;
    let there = near([
        here.x.min(to[0]) - aside,
        here.z.min(to[1]) - aside,
        here.x.max(to[0]) + aside,
        here.z.max(to[1]) + aside,
    ]);
    let named = |n: usize| {
        let closed = crate::closed::Closed::of(about.entries.obj().unwrap_or(&[]));
        let id = there[n].id;
        match closed.tells_of(live, id, Some(rider)) {
            true => show(id),
            false => "something".to_owned(),
        }
    };
    let m = |um: i64| um as f64 / 1e6;
    let size = format!(
        "{}, {:.1} m wide and {:.1} m long,",
        show(thing),
        m(2 * hull.half[0]),
        m(2 * hull.half[1])
    );
    let solids: Vec<&Solid> = there.iter().map(|b| &b.solid).collect();
    let out: Vec<&Solid> = there.iter().map(|b| &b.out).collect();
    let home = (live.handle(thing)).and_then(|h| crate::carrier::home_of(live.node(h)?.fields()));
    let go_by = |hull, boxes: &[&Solid]| {
        let boats = there.iter().zip(boxes).filter(|(l, _)| l.boat);
        let boats: Vec<&Solid> = boats.map(|(_, b)| *b).collect();
        let there = There {
            boxes,
            out: &out,
            boats: &boats,
            berth: home,
        };
        through((waters, terrain, tops), here, to, hull, &there)
    };
    let shut = match go_by(hull, &solids[..]) {
        Ok((points, None)) => {
            // With its oars clear of all that lies there, where it comes as far so.
            if hull.out() == hull {
                return Ok(points);
            }
            return match go_by(hull.out(), &out[..]) {
                Ok((clear, None)) if clear.last() == points.last() => Ok(clear),
                _ => Ok(points),
            };
        }
        Ok((points, Some(n))) => {
            let end = points.last().unwrap_or(&here);
            return Err(Some(Refusal {
                name: "no-water-route",
                detail: format!(
                    "{size} has no room to go by {}, which lies in its way toward ({:.0}, {:.0}) m; next: steer it to \
                     ({:.1}, {:.1}), as far as it comes that way, or another way",
                    named(n),
                    m(to[0]),
                    m(to[1]),
                    m(end.x),
                    m(end.z),
                ),
            }));
        }
        Err(shut) => shut,
    };
    let what = match shut {
        Shut::Land => "the shore or a pier".to_owned(),
        Shut::Box(n) => named(n),
    };
    let far = NEAR + more;
    let round = near([here.x - far, here.z - far, here.x + far, here.z + far]);
    let open = |to: [i64; 2]| go(to, &round).is_ok_and(|end| [end.x, end.z] == to);
    let next = match instead(here, to, open) {
        Some(p) => format!(
            "steer it to ({:.1}, {:.1}) first: that way is open",
            m(p[0]),
            m(p[1])
        ),
        None => "rise: no way of 5 m from here is open to it until what lies about it is moved"
            .to_owned(),
    };
    Err(Some(Refusal {
        name: "no-water-route",
        detail: format!(
            "{size} has no room to go toward ({:.0}, {:.0}) m: {what} is in its way; next: {next}",
            m(to[0]),
            m(to[1]),
        ),
    }))
}
