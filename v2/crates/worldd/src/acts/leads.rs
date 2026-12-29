//! #11936. Where a thing that is steered on water can go, for a steer that names no place: the landings and the shores its
//! own steer would take it to, nearest first, each found by the check that judges the steer afterwards
//! ([`crate::carrier::Leads`]). Read from the kinds' data, no kind is named here: a landing is a thing with a deck to walk
//! on, a shore one drawn as a line or an outline on the ground.
use super::{Acts, Json, nearest_on_drawn_shape, refusal, steer_point};
use crate::carrier::Leads;
use replica::effects::Told;
use replica::encode::Name;
use replica::ids::Id;
use replica::intents::{NextStep, StepArg};
use replica::time::Micros;
use replica::tree::Tree;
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
        let on = show(vehicle);
        let said = |rest: String| {
            Told::from(refusal(
                "steer-needs-a-point",
                format!("{key}: the thing to steer to{rest}"),
            ))
        };
        let there = self.places_it_reaches(tree, body, (vehicle, entry), &leads, now);
        let Some((first, _)) = there.first() else {
            return Some(said(format!(
                "; no landing and no shore lies open to it over the water from here; next: name a thing on this water, \
                 or carrier:land on {on} to go back"
            )));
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
        Some(Told {
            next: Name::new(form).zip(Name::new(key)).map(step),
            ..said(format!(
                "; from here it can go to {}; next: {form} on {on} with {key} {}",
                listed.join("; "),
                show(*first)
            ))
        })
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
        let who = (super::soul_of(tree, body), body);
        let here = [leads.here.x, leads.here.z];
        let far = |p: [i64; 2]| {
            let d = |k: usize| i128::from(p[k] - here[k]) * i128::from(p[k] - here[k]);
            i64::try_from((d(0) + d(1)).isqrt()).unwrap_or(i64::MAX)
        };
        let on_ground = (tree.handle(vehicle).and_then(|h| tree.node(h)))
            .and_then(|n| tree.handle(n.parent()?))
            .and_then(|g| tree.children(g))
            .unwrap_or(&[]);
        let mut there: Vec<(i64, Id, [i64; 2])> = (on_ground.iter())
            .filter_map(|&h| tree.node(h))
            .filter(|n| n.id() != vehicle)
            .filter(|n| match nearest_on_drawn_shape(n, here) {
                Some(p) => [p.x, p.z] != here,
                None => {
                    let own = super::entry_of(n);
                    let own = own.split_once('@').map_or(own, |(k, _)| k);
                    decks.contains(plain(n.kind().as_str())) || decks.contains(own)
                }
            })
            .filter_map(|n| {
                let to = (n.id(), None);
                let asked = steer_point(tree, &self.kinds, (vehicle, entry), to, now)?;
                let at = crate::carrier::point(&asked).ok()?;
                Some((far(at), n.id(), at))
            })
            .collect();
        there.sort_unstable();
        (there.into_iter().take(ASKED))
            .filter(|(_, id, _)| {
                replica::who_may::kept_from(tree, *id, who).is_none()
                    && self.closed.tells_of(tree, *id, Some(body))
            })
            .filter(|(_, _, at)| {
                let ends = leads.to(*at).ok().map(|p| (p.x - at[0], p.z - at[1]));
                ends.is_some_and(|(x, z)| x.abs().max(z.abs()) <= REACHED)
            })
            .map(|(um, id, _)| (id, ((um + 500_000) / 1_000_000).max(1)))
            .take(NAMED)
            .collect()
    }
}
