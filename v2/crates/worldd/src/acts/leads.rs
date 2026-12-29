//! #11936. Where a thing that is steered can go, for a steer that names no place: what its own steer would take it to,
//! nearest first, each found by the check that judges the steer afterwards. Read from the kinds' data, no kind is named
//! here.
//!
//! - On water ([`crate::carrier::Leads`]) the landings and the shores: a thing with a deck to walk on, and one drawn as a
//!   line or an outline on the ground.
//! - On level ground the buildings, and the things as large as one ([`LARGE`]) with an area of their own to do something in.
//!   A way there takes a search off the clock, so the engine asks one after the other ([`Where`]).
use super::{Acts, Json, nearest_on_drawn_shape, refusal, steer_point};
use crate::carrier::Leads;
use crate::engine::driven::{Near, Where};
use replica::effects::Told;
use replica::encode::Name;
use replica::ids::Id;
use replica::intents::{NextStep, StepArg};
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use replica::world_model::{plain, show};
use sim::courses::punts::SHORT_OF_SHORE;
use std::collections::{BTreeMap, BTreeSet};

/// The most places named.
const NAMED: usize = 3;
/// The most places asked about, nearest first.
const ASKED: usize = 256;
/// How near the place it is steered to a boat's way ends for it to be told as one it reaches, µm: a boat keeps
/// [`SHORT_OF_SHORE`] off, and its way is looked at every metre.
const REACHED: i64 = SHORT_OF_SHORE + 1_000_000;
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
        let leads = Leads::of(tree, vehicle, now)?;
        let there = self.places_it_reaches(tree, body, (vehicle, entry), &leads, now);
        let none = format!(
            "no landing and no shore lies open to it over the water from here; next: name a thing on this water, or \
             carrier:land on {} to go back",
            show(vehicle)
        );
        Some(told(vehicle, (form, key), &there, &none))
    }

    /// The same for `vehicle` driven on level ground: what the engine asks a way to, one after the other, nearest first.
    /// None for a thing that is not driven so, or with no such place about.
    pub(super) fn drive_where(
        &self,
        tree: &Tree,
        body: Id,
        (vehicle, entry): (Id, &Json),
        (form, key): (&str, &str),
        now: Micros,
    ) -> Option<Where> {
        crate::engine::driven::drives(entry).then_some(())?;
        let place = |n: &NodeRef<'_>, _: [i64; 2]| {
            super::entry_in(&self.kinds, tree, n).is_some_and(|e| {
                let large = e.get("areas").is_some() && super::half_um(&e) >= LARGE;
                e.get("building").is_some() || large
            })
        };
        let about = self.places_about(tree, body, (vehicle, entry), place, now);
        let asks: Vec<Near> = (about.into_iter())
            .filter(|p| p.far >= OFF)
            .take(SEARCHED)
            .collect();
        (!asks.is_empty()).then(|| Where::new((form, key), asks))
    }

    /// The landings and the shores on the vehicle's ground that `leads` takes it to, nearest first, each with how far it
    /// is, whole metres: none it is over already, and none kept from `body`.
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
        let place = |n: &NodeRef<'_>, here: [i64; 2]| match nearest_on_drawn_shape(n, here) {
            Some(p) => [p.x, p.z] != here,
            None => {
                let own = super::entry_of(n);
                let own = own.split_once('@').map_or(own, |(k, _)| k);
                decks.contains(plain(n.kind().as_str())) || decks.contains(own)
            }
        };
        let about = self.places_about(tree, body, (vehicle, entry), place, now);
        (about.iter().take(ASKED))
            .filter(|p| {
                let ends = leads.to(p.to).ok();
                let ends = ends.map(|e| (e.x - p.to[0], e.z - p.to[1]));
                ends.is_some_and(|(x, z)| x.abs().max(z.abs()) <= REACHED)
            })
            .map(|p| (p.id, p.metres()))
            .take(NAMED)
            .collect()
    }

    /// The things on the vehicle's ground that are a `place`, asked with where the vehicle is, each with the point a steer
    /// to it goes to ([`steer_point`]), nearest first: none kept from `body`.
    fn places_about(
        &self,
        tree: &Tree,
        body: Id,
        (vehicle, entry): (Id, &Json),
        place: impl Fn(&NodeRef<'_>, [i64; 2]) -> bool,
        now: Micros,
    ) -> Vec<Near> {
        let who = (super::soul_of(tree, body), body);
        let ground = (tree.handle(vehicle).and_then(|h| tree.node(h))).and_then(|n| n.parent());
        let here = super::node_where(tree, &self.kinds, vehicle, now)
            .and_then(|p| super::into_frame(tree, ground?, p, now))
            .map(|p| [p.x, p.z]);
        let Some(here) = here else {
            return Vec::new();
        };
        let on_ground = ground
            .and_then(|g| tree.children(tree.handle(g)?))
            .unwrap_or(&[]);
        let mut about: Vec<Near> = (on_ground.iter())
            .filter_map(|&h| tree.node(h))
            .filter(|n| n.id() != vehicle && place(n, here))
            .filter_map(|n| {
                let to = (n.id(), None);
                let asked = steer_point(tree, &self.kinds, (vehicle, entry), to, now)?;
                Near::new(n.id(), here, &asked)
            })
            .filter(|p| {
                replica::who_may::kept_from(tree, p.id, who).is_none()
                    && self.closed.tells_of(tree, p.id, Some(body))
            })
            .collect();
        about.sort_unstable_by_key(|p| (p.far, p.id));
        about
    }
}
