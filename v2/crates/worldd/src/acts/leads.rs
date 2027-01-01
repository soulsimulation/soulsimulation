//! #11936. Where a thing that is steered can go, for a steer that names no place: what its own steer would take it to,
//! nearest first, each found by the check that judges the steer afterwards. Read from the kinds' data, no kind is named
//! here.
//!
//! - On water ([`crate::carrier::Leads`]) the landings and the shores: a thing with a deck to walk on, and one drawn as a
//!   line or an outline on the ground.
//! - On level ground the buildings, and the things as large as one ([`LARGE`]) with an area of their own to do something in.
//!   A way there takes a search off the clock, so the engine asks one after the other ([`crate::engine::driven::Where`]).
use super::{Acts, Json, nearest_on_drawn_shape, refusal, steer_point};
use crate::carrier::Leads;
use crate::engine::driven::Near;
use replica::effects::Told;
use replica::encode::Name;
use replica::ids::Id;
use replica::intents::{NextStep, StepArg};
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use replica::world_model::{plain, show};
use sim::courses::punts::{SHORT_OF_SHORE, STEER_RANGE};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The most places named.
const NAMED: usize = 3;
/// The most places asked about, nearest first.
const ASKED: usize = 256;
/// How near the place it is steered to a boat's bow comes for it to be told as one it reaches, µm: one
/// with no hull keeps [`SHORT_OF_SHORE`] off and its way is looked at every metre; a boat comes nearer (#11169).
const REACHED: i64 = SHORT_OF_SHORE + 1_000_000;
/// How far its way there takes it at least for a place to be named, µm: nearer, it lies at that place already, and a steer
/// there would not move it. As far from where the way to each place named before it ends: nearer, it is the same spot
/// under another name.
const MOVES: i64 = 2_000_000;
/// The most places a way is searched to for one steer on level ground, nearest first.
const SEARCHED: usize = 8;
/// How far off a place is at least to be named to who drives there, µm: nearer it is there already.
const OFF: i64 = 10_000_000;
/// Half the longer side of the smallest thing that is a place to drive to for the area it has, µm.
const LARGE: i64 = 2_000_000;

/// The refusal of a steer by form `form` of `vehicle` that names no place `key`, with what it can go to, `there`, nearest
/// first, and the act that goes to the first; `none` is what is said where there is nothing.
pub(crate) fn told(
    vehicle: Id,
    (form, key): (&str, &str),
    there: &[(Id, i64)],
    none: &str,
) -> Told {
    let said = |rest: String| {
        Told::from(refusal(
            "steer-needs-a-point",
            format!("{key}: the thing to steer to{rest}"),
        ))
    };
    let Some((first, _)) = there.first() else {
        return said(format!("; {none}"));
    };
    let listed: Vec<String> = (there.iter())
        .map(|(id, metres)| format!("{}, {metres} m away", show(*id)))
        .collect();
    let step = |(act, key)| {
        Box::new(NextStep::Act {
            act,
            this: vehicle,
            args: BTreeMap::from([(key, StepArg::Thing(*first))]),
        })
    };
    Told {
        next: Name::new(form).zip(Name::new(key)).map(step),
        ..said(format!(
            "; from here it can go to {}; next: {form} on {} with {key} {}",
            listed.join("; "),
            show(vehicle),
            show(*first)
        ))
    }
}

impl Acts {
    /// The refusal of a steer by `body` that names no place, with where it can go: form `form` of `vehicle`, whose entry is
    /// `entry`, its place argument `key` left out. None for a thing that is not steered on water.
    pub(super) fn steer_where(
        &self,
        tree: &Tree,
        body: Id,
        (vehicle, entry): (Id, &Json),
        (form, key): (&str, &str),
        now: Micros,
    ) -> Option<Told> {
        crate::courses::boat_speed(entry)?;
        let leads = Leads::of(tree, &self.kinds, vehicle, now)?;
        let there = match leads.too_large() {
            Some(_) => Vec::new(),
            None => self.places_it_reaches(tree, body, (vehicle, entry), &leads, now),
        };
        let none = match leads.too_large() {
            Some(why) => why.detail,
            None => format!(
                "no landing and no shore but where it lies is open to it over the water from here; next: name a thing on \
                 this water, or carrier:land on {} to go back",
                show(vehicle)
            ),
        };
        Some(told(vehicle, (form, key), &there, &none))
    }

    /// The same for `vehicle` driven on level ground: what the engine asks a way to, one after the other, nearest first.
    /// Asked on the world's clock, of every thing on the ground: so of each only what its entry as it is written says of
    /// all that have it, and where it is; the rest of the nearest alone.
    pub fn drive_places(&self, tree: &Tree, body: Id, vehicle: Id, now: Micros) -> Vec<Near> {
        let node = tree.handle(vehicle).and_then(|h| tree.node(h));
        let Some(entry) = node.and_then(|n| super::entry_in(&self.kinds, tree, &n)) else {
            return Vec::new();
        };
        let can = RefCell::new(BTreeMap::<String, bool>::new());
        let about = |n: &NodeRef<'_>, here: [i64; 2]| {
            let name = super::entry_of(n);
            let known = can.borrow().get(name).copied();
            let is = known.unwrap_or_else(|| {
                let written = super::entry_as_written(&self.kinds, tree, n);
                let says = |k: &&str| written.as_ref().is_some_and(|e| e.get(k).is_some());
                let is = ["building", "areas"].iter().any(says);
                can.borrow_mut().insert(name.to_owned(), is);
                is
            });
            is.then(|| match nearest_on_drawn_shape(n, here) {
                Some(p) => Some([p.x, p.z]),
                None => n.place().map(|p| [p.position.x, p.position.z]),
            })?
        };
        let place = |n: &NodeRef<'_>| {
            super::entry_in(&self.kinds, tree, n).is_some_and(|e| {
                let large = e.get("areas").is_some() && super::half_um(&e) >= LARGE;
                e.get("building").is_some() || large
            })
        };
        // Two places at one spot are searched and named as one.
        let mut spots: Vec<[i64; 2]> = Vec::new();
        self.places_about(tree, body, (vehicle, &entry), (about, place), now)
            .take_while(|p| p.far <= STEER_RANGE)
            .filter(|p| p.far >= OFF)
            .filter(|p| {
                let off = |q: &[i64; 2]| (p.to[0] - q[0]).abs().max((p.to[1] - q[1]).abs());
                let new = spots.iter().all(|q| off(q) >= MOVES);
                if new {
                    spots.push(p.to);
                }
                new
            })
            .take(SEARCHED)
            .collect()
    }

    /// The landings and the shores on the vehicle's ground that `leads` takes it to, nearest first, each with how far it
    /// is, whole metres: none it is over or lies at already, none that ends where one named before it does, and none kept
    /// from `body`.
    fn places_it_reaches(
        &self,
        tree: &Tree,
        body: Id,
        (vehicle, entry): (Id, &Json),
        leads: &Leads,
        now: Micros,
    ) -> Vec<(Id, i64)> {
        let decks: BTreeSet<&str> = (self.kinds.obj().unwrap_or(&[]).iter())
            .filter(|(_, e)| e.get("geometry").and_then(|g| g.get("deck")).is_some())
            .map(|(k, _)| k.as_str())
            .collect();
        let about = |n: &NodeRef<'_>, here: [i64; 2]| match nearest_on_drawn_shape(n, here) {
            Some(p) => Some([p.x, p.z]).filter(|p| *p != here),
            None => {
                let own = super::entry_of(n);
                let own = own.split_once('@').map_or(own, |(k, _)| k);
                let deck = decks.contains(plain(n.kind().as_str())) || decks.contains(own);
                let at = n.place().filter(|_| deck)?.position;
                Some([at.x, at.z])
            }
        };
        let mut ends = vec![[leads.here.x, leads.here.z]];
        let reached = REACHED + leads.ahead();
        self.places_about(tree, body, (vehicle, entry), (about, |_: &_| true), now)
            .take(ASKED)
            .filter(|p| {
                let Ok(end) = leads.to(p.to) else {
                    return false;
                };
                let off = |p: [i64; 2]| (end.x - p[0]).abs().max((end.z - p[1]).abs());
                let new = off(p.to) <= reached && ends.iter().all(|&p| off(p) >= MOVES);
                if new {
                    ends.push([end.x, end.z]);
                }
                new
            })
            .map(|p| (p.id, p.metres()))
            .take(NAMED)
            .collect()
    }

    /// The things on the vehicle's ground that are a place to go to, each with the point a steer to it goes to
    /// ([`steer_point`]), nearest first: none kept from `body`. `about` says where one is that may be such a place, asked of
    /// all of them with where the vehicle is; `place`, whether it is one, asked only as far as whoever reads on needs it.
    fn places_about<'a>(
        &'a self,
        tree: &'a Tree,
        body: Id,
        (vehicle, entry): (Id, &'a Json),
        (about, place): (
            impl Fn(&NodeRef<'_>, [i64; 2]) -> Option<[i64; 2]>,
            impl Fn(&NodeRef<'_>) -> bool + 'a,
        ),
        now: Micros,
    ) -> impl Iterator<Item = Near> + 'a {
        let who = (super::soul_of(tree, body), body);
        let ground = (tree.handle(vehicle).and_then(|h| tree.node(h))).and_then(|n| n.parent());
        let here = super::node_where(tree, &self.kinds, vehicle, now)
            .and_then(|p| super::into_frame(tree, ground?, p, now))
            .map(|p| [p.x, p.z]);
        let on_ground = ground
            .and_then(|g| tree.children(tree.handle(g)?))
            .unwrap_or(&[]);
        let far = |here: [i64; 2], p: [i64; 2]| {
            let square = |k: usize| i128::from(p[k] - here[k]) * i128::from(p[k] - here[k]);
            square(0) + square(1)
        };
        let mut all: Vec<(i128, Id)> = (here.iter())
            .flat_map(|&here| on_ground.iter().map(move |&h| (h, here)))
            .filter_map(|(h, here)| {
                let n = tree.node(h).filter(|n| n.id() != vehicle)?;
                Some((far(here, about(&n, here)?), n.id()))
            })
            .collect();
        all.sort_unstable();
        all.into_iter().filter_map(move |(_, id)| {
            let n = tree.node(tree.handle(id)?)?;
            let told = replica::who_may::kept_from(tree, id, who).is_none()
                && self.closed.tells_of(tree, id, Some(body));
            if !told || !place(&n) {
                return None;
            }
            let asked = steer_point(tree, &self.kinds, (vehicle, entry), (id, None), now)?;
            Near::new(id, here?, &asked)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    /// #11936: what each boat of all of Eden is told from where it lies, and how long that takes, and how long it takes to
    /// find what a way is searched to for each thing driven there: both are worked out on the world's clock. Needs the
    /// facts file, as the rows of [`crate::acts::tests`] on all of Eden.
    #[test]
    #[ignore = "needs the Eden 2026 facts file"]
    #[allow(clippy::disallowed_methods)] // It times an answer; no world reads it (K7).
    fn i11936_every_boat_of_eden_is_told_where_to_in_time() {
        let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
        let path = std::env::var("EDEN_FACTS")
            .unwrap_or_else(|_| format!("{root}/.local/import-eden/eden-2026.facts.json"));
        let facts = std::fs::read_to_string(path).expect("the Eden 2026 facts file");
        let (kinds, texts) = crate::acts::tests::content_kinds();
        let imported = import_eden::load_with(&facts, &texts).expect("Eden imports");
        let header = import_eden::header(imported.nodes["world"], &imported.rules).unwrap();
        let body = Id::new(Scope([0x73; 16]), 1).unwrap();
        let acts = Acts::new(kinds, Vec::new(), header, body.scope());
        let tree = &imported.tree;
        let (mut boats, mut driven, mut longest) = (0, 0, std::time::Duration::ZERO);
        let mut driven_longest = std::time::Duration::ZERO;
        for (name, &id) in &imported.nodes {
            let Some(node) = tree.handle(id).and_then(|h| tree.node(h)) else {
                continue;
            };
            let Some(entry) = crate::acts::entry_in(&acts.kinds, tree, &node) else {
                continue;
            };
            if crate::engine::driven::drives(&entry) {
                driven += 1;
                let from = std::time::Instant::now();
                let asked = acts.drive_places(tree, body, id, 0);
                let all = from.elapsed();
                longest = longest.max(all);
                println!("i11936 | driven {name} | {all:?} | {} places", asked.len());
                driven_longest = driven_longest.max(all);
                // Read once for each question, in the step of the world after that one.
                let from = std::time::Instant::now();
                let ground = node.parent().expect("it stands on something");
                let roads = crate::engine::driven::roads_on(tree, ground).len();
                println!("i11936 | {roads} roads read in {:?}", from.elapsed());
                continue;
            }
            if crate::courses::boat_speed(&entry).is_none() {
                continue;
            }
            let Some(here) = crate::acts::node_where(tree, &acts.kinds, id, 0) else {
                continue;
            };
            boats += 1;
            let from = std::time::Instant::now();
            let leads = Leads::lying(tree, &acts.kinds, id, here);
            let read = from.elapsed();
            let there = acts.places_it_reaches(tree, body, (id, &entry), &leads, 0);
            let all = from.elapsed();
            longest = longest.max(all);
            let there: Vec<String> = (there.iter())
                .map(|(to, metres)| {
                    let named = imported.nodes.iter().find(|(_, n)| *n == to);
                    format!("{} {metres} m", named.map_or("?", |(n, _)| n.as_str()))
                })
                .collect();
            println!(
                "i11936 | {name} | {read:?} of {all:?} | {}",
                there.join(", ")
            );
        }
        println!(
            "i11936 | {boats} boats, {driven} driven of {} things | longest {longest:?}, driven {driven_longest:?}",
            imported.nodes.len()
        );
        assert!(boats > 0, "Eden has boats");
    }
}
