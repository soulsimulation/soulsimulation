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
/// How far its way there takes it at least for a place to be named, µm: nearer, it lies at that place already, and a steer
/// there would not move it. As far from where the way to each place named before it ends: nearer, it is the same spot
/// under another name.
const MOVES: i64 = 2_000_000;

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
                "; no landing and no shore but where it lies is open to it over the water from here; next: name a thing \
                 on this water, or carrier:land on {on} to go back"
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
        let mut ends = vec![here];
        (there.into_iter().take(ASKED))
            .filter(|(_, id, _)| {
                replica::who_may::kept_from(tree, *id, who).is_none()
                    && self.closed.tells_of(tree, *id, Some(body))
            })
            .filter(|(_, _, at)| {
                let Ok(end) = leads.to(*at) else {
                    return false;
                };
                let off = |p: [i64; 2]| (end.x - p[0]).abs().max((end.z - p[1]).abs());
                let new = off(*at) <= REACHED && ends.iter().all(|&p| off(p) >= MOVES);
                if new {
                    ends.push([end.x, end.z]);
                }
                new
            })
            .map(|(um, id, _)| (id, ((um + 500_000) / 1_000_000).max(1)))
            .take(NAMED)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    /// #11936: what each boat of all of Eden is told from where it lies, and how long that takes: it is worked out on the
    /// world's clock. Needs the facts file, as the rows of [`crate::acts::tests`] on all of Eden.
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
        let (mut boats, mut longest) = (0, std::time::Duration::ZERO);
        for (name, &id) in &imported.nodes {
            let Some(node) = tree.handle(id).and_then(|h| tree.node(h)) else {
                continue;
            };
            let Some(entry) = crate::acts::entry_in(&acts.kinds, tree, &node) else {
                continue;
            };
            if crate::courses::boat_speed(&entry).is_none() {
                continue;
            }
            let Some(here) = crate::acts::node_where(tree, &acts.kinds, id, 0) else {
                continue;
            };
            boats += 1;
            let from = std::time::Instant::now();
            let leads = Leads::lying(tree, id, here);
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
        println!("i11936 | {boats} boats | longest {longest:?}");
        assert!(boats > 0, "Eden has boats");
    }
}
