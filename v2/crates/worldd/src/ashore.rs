//! Getting out of a boat where it was steered to (#11169), not only at its mooring. It is a boat by what its entry says
//! ([`crate::courses::boat_speed`]), a library's or a creator's own; what is driven over the ground is put down at the end
//! of every way already ([`crate::engine::driven`]).
//!
//! - **It is put down where somebody in it can step ashore**: where it stands out on its course and dry, firm ground is
//!   near enough to the place of somebody sitting in it, by the search a start makes for the ground a place is taken from
//!   ([`crate::edit_places::ashore`]). From then on that is its mooring: whoever rides rises there as anywhere, whoever
//!   stays goes on with it, anybody gets in there, and it stays until somebody steers it. So nothing of it is remembered
//!   beside the tree, and a restart finds the same places.
//! - **Where nobody can**, or nothing floats it any more, it holds and goes back to its mooring as ever
//!   ([`crate::carrier`]). Whoever would rise is told so, and the nearest place to steer to where somebody can
//!   ([`sim::slots::Slots::no_shore`]). It is looked at again every [`AGAIN`], since somebody may lay a jetty beside it.

use std::collections::BTreeSet;

use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::schedule::calls::{Calls, F_CALLS};
use replica::schedule::course::Course;
use replica::schedule::{F_COURSE, F_STEER};
use replica::time::Micros;
use replica::tree::Tree;
use sim::controller::Controller;
use sim::courses::punts::{self, Steer, once_through};
use sim::slots::Slots;
use sim::walk::town::Town;

/// How long after a look that found no ground the next one is, µs.
const AGAIN: Micros = 1_000_000;
/// How far off the nearest place to step ashore is looked for, µm, in how many directions, and how many of the shores
/// found are asked whether somebody can.
const FAR: i64 = 200_000_000;
const WAYS: i64 = 16;
const ASKED: usize = 6;

/// What [`look`] found: the boats to put down, each where and with its course there, and those whose places it read again.
#[derive(Default)]
pub struct Found {
    pub lies: Vec<(Id, Vec3, Course)>,
    pub again: BTreeSet<Id>,
}

/// Looks at every boat somebody sits in, as `tree` (the live one) has it at `now`.
pub fn look(
    (slots, town, c): (&mut Slots, &mut Town, &Controller),
    tree: &Tree,
    entries: &Json,
    now: Micros,
) -> Found {
    let things: BTreeSet<Id> = (slots.seated().iter())
        .map(|&(_, thing, _)| thing)
        .filter(|&thing| slots.home_of(thing).is_some())
        .collect();
    let mut found = Found::default();
    for thing in things {
        let sits: BTreeSet<u64> = slots.settled_on(thing).iter().map(|s| s.0).collect();
        let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
            continue;
        };
        let fields = n.fields();
        let (Some(course), Some(home), Some(placed)) = (
            fields.get(&F_COURSE).and_then(Course::read),
            crate::carrier::home_of(fields),
            n.place(),
        ) else {
            continue;
        };
        if fields.get(&F_CALLS).and_then(Calls::read).is_some() || n.parent() != Some(town.ground) {
            continue;
        }
        let Some(steer) = fields.get(&F_STEER).and_then(Steer::read) else {
            // Put down, and written since: its places follow it there, and it lies on its own course.
            let down = crate::carrier::one_place(home, placed.position);
            if down && slots.home_of(thing) != Some(home) && boat(tree, entries, thing) {
                slots.puts_down(thing);
                let moved = BTreeSet::from([thing]);
                let none = BTreeSet::new();
                crate::edit_places::follow(slots, town, c, tree, entries, (&moved, &none));
                if let Err(r) = slots.moving(thing, &course, home) {
                    eprintln!("worldd: a boat lies on no course: {r}");
                }
                found.again.insert(thing);
            }
            continue;
        };
        let looked = slots.shore_looked(thing);
        if looked.is_some_and(|(at, _)| now < at.saturating_add(AGAIN)) {
            continue;
        }
        let Ok(table) = course.load() else { continue };
        let Ok((here, _)) = table.at(now) else {
            continue;
        };
        let stands = matches!(table.stopped(now), Ok(Some(_)));
        if here == home || !stands || !boat(tree, entries, thing) {
            continue;
        }
        let out = |town: &mut Town, at: Vec3| {
            let from = crate::edit_places::ashore(town, tree, entries, thing, at);
            !from.is_disjoint(&sits)
        };
        // One whose water was taken from under it is put down nowhere: it brings them back first.
        let afloat = |ground: Id| {
            let waters = punts::waters_of(tree, ground);
            waters.is_ok_and(|(w, t)| punts::floating(&w, t.as_ref(), here.x, here.z))
        };
        if out(town, here) && afloat(town.ground) {
            match once_through(here, &[], now, steer.own.speed) {
                Ok(course) => found.lies.push((thing, here, course)),
                Err(r) => eprintln!("worldd: a boat is not put down: {r}"),
            }
            continue;
        }
        let nearest = match looked {
            Some((_, told)) => told,
            None => shores(tree, entries, thing, now)
                .into_iter()
                .take(ASKED)
                .find(|at| out(town, *at))
                .map(|at| [at.x, at.z]),
        };
        slots.no_shore(thing, now, nearest);
    }
    found
}

/// Whether `thing` is a boat by its entry.
fn boat(tree: &Tree, entries: &Json, thing: Id) -> bool {
    let n = tree.handle(thing).and_then(|h| tree.node(h));
    n.and_then(|n| crate::edit_places::entry_of(tree, entries, n.kind().as_str(), n.fields()))
        .is_some_and(|e| crate::courses::boat_speed(&e).is_some())
}

/// Where a steer of `thing` from where it is ends short of a shore, in whole tenths of a metre as it is told, the nearest
/// first.
fn shores(tree: &Tree, entries: &Json, thing: Id, now: Micros) -> Vec<Vec3> {
    let Some(leads) = crate::carrier::Leads::of(tree, entries, thing, now) else {
        return Vec::new();
    };
    let here = leads.here;
    let tenth = |v: i64| (v + 50_000).div_euclid(100_000) * 100_000;
    let gap = |p: &Vec3| i128::from(p.x - here.x).pow(2) + i128::from(p.z - here.z).pow(2);
    let mut all: Vec<Vec3> = (0..WAYS)
        .filter_map(|k| {
            let way = Quat::from_yaw_mdeg(k * 360_000 / WAYS).ok()?;
            let d = way.rotate(Vec3::new(0, 0, FAR)).ok()?;
            let to = [here.x + d.x, here.z + d.z];
            let end = leads.to(to).ok()?;
            let told = [tenth(end.x), tenth(end.z)];
            ([end.x, end.z] != to)
                .then(|| leads.to(told).ok())
                .flatten()
        })
        .collect();
    all.sort_by_key(|p| (gap(p), p.x, p.z));
    all
}
