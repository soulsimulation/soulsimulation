//! A creator's undo and redo, served (Engine v2 G4 on the wire, #3694). The engine's history (`sim::edit::undo`) is
//! kept on the clock thread, which records each committed edit's before-values and, asked for an undo or a redo,
//! previews the inverse effects it would write (G1's gate and what changed since, lookups only). The edit checker's
//! thread then does here what it does for an edit: it confirms the asker is the world's creator or an operator of its
//! site (each undoes its own edits, and the other's by name), judges the would-be
//! part by G2's safety rule on its town (BUILDSAFE: an undo that would bury a Soul, cut it off or change what it uses
//! is refused by name, never repaired), and prepares the walkers' maps from the same part, and the places of what it
//! brings back, takes away or moves (#10360). What would stand through another thing is put beside it first, or stays
//! as it is ([`aside`]).
//! At the next tick the clock writes the undo through the history, whose rule
//! finds the same effects and judges the bodies as they stand.

use crate::answers::definition_basis;
use crate::buildsafe::{self, PreparedMaps, TownCopy};
use crate::edit_places::Projection;
use crate::engine::Physical;
use crate::measures;
use aside::Settled;
use replica::apply::Replica;
use replica::edit::{Refused, Unsafe};
use replica::effects::{Actor, Body, Change, ChangeRec, Effect, Header, Part};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::rules::json::Value as Json;
use replica::world_model::Kind;
use sim::edit::PlannedMap;
use sim::edit::safety::{self, Guard, Known, Stood, Who};
use sim::edit::terrain;
use sim::edit::undo::{Asides, Found, Held, Preview};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// An undo or a redo checked off the clock: the effects previewed, G2's guard for them with the Souls it judged, and
/// the walkers' maps when the world has walkers.
pub struct Checked {
    pub redo: bool,
    pub effects: Vec<Effect>,
    pub guard: Guard,
    /// The guard for each body size other than the standard one (as an edit's, `sim::edit::plan_classes`).
    pub classes: BTreeMap<Size, Guard>,
    /// Where it makes the open ground higher or lower: refused while a Soul stands there, as an edit is (#10541).
    pub land: Option<terrain::Guard>,
    pub souls: Vec<Who>,
    pub maps: Option<PreparedMaps>,
    /// The places of the things it changes, filed as an edit's are.
    pub places: Projection,
    /// What of `effects` stands beside its place and what is not among them, for another thing stands there by now, and
    /// what the things they move, remove or reshape stand through before them.
    pub found: Found,
    /// What the definitions it brings back or takes away leave the world with, by which of them there are then: the clock
    /// need not read them all again (#10541). None where it changes none.
    pub defined: Option<(Vec<String>, Physical)>,
    /// What it was found from, to be looked at again whole when the walkers' map changed meanwhile (#10418): on the world
    /// as it is then, another thing may stand in the way, or none.
    pub would: Preview,
}

fn refused(name: &'static str, detail: impl Into<String>) -> Refused {
    Refused {
        op: None,
        name,
        detail: detail.into(),
    }
}

/// `effects` as a part on `copy`, numbered from its version, not applied.
pub fn part_on(copy: &Replica, effects: Vec<Effect>) -> Result<Part, Refused> {
    part_from(copy.header(), copy.version(), effects)
}

/// `effects` as a part of the world of `header`, numbered from `first`.
fn part_from(header: &Header, first: u64, mut effects: Vec<Effect>) -> Result<Part, Refused> {
    for (k, e) in effects.iter_mut().enumerate() {
        e.envelope.sequence = first + k as u64;
    }
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ]));
    let bytes = encode(&v).map_err(|e| refused("encoding", e.to_string()))?;
    Part::read(&bytes).map_err(|r| refused(r.name, r.detail))
}

/// The first unsafe body, in the words of an edit's refusal: who, where, and what to do.
pub fn verdict(v: &[Unsafe]) -> Result<(), Refused> {
    v.first().map_or(Ok(()), |u| Err(u.refused()))
}

/// Whether `a` writes what `b` does: the same changes by the same nodes to the same audiences, in order (their
/// sequences and times aside).
pub fn same(a: &[Effect], b: &[Effect]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.body == y.body
                && x.envelope.node == y.envelope.node
                && x.envelope.audience == y.envelope.audience
                && x.envelope.cause == y.envelope.cause
        })
}

/// Each body judged by the guard for its size: the standard guard, or its class's; a body whose class has no guard
/// is refused `edit.class-unchecked`, as an edit's commit refuses it.
pub fn judge(
    guard: &Guard,
    classes: &BTreeMap<Size, Guard>,
    sizes: &BTreeMap<Id, Size>,
    bodies: &[Who],
) -> Result<(), Refused> {
    for body in bodies {
        let size = sizes.get(&body.body).copied().unwrap_or(Size::Standard);
        let g = if size == Size::Standard {
            guard
        } else {
            classes.get(&size).ok_or_else(|| {
                refused(
                    "edit.class-unchecked",
                    "the current body's footprint was not prepared",
                )
            })?
        };
        verdict(&g.judge(std::slice::from_ref(body)))?;
    }
    Ok(())
}

/// What the edit checker's thread reads for one undo.
pub struct Ask<'a> {
    pub actor: Actor,
    pub creator: Option<Id>,
    pub redo: bool,
    pub would: Preview,
    pub copy: &'a Replica,
    pub kinds: &'a BTreeMap<String, Kind>,
    /// The entries a thing reads its places from.
    pub entries: &'a Arc<Json>,
    pub moving: &'a [Who],
    pub sizes: &'a BTreeMap<Id, Size>,
    pub source: Option<&'a buildsafe::MapBasis>,
    pub movers: &'a [sim::controller::BuildBasis],
    /// Where its time goes, recorded as an edit's (#5216, #8714).
    pub stages: &'a measures::EditStages,
    /// Whether its asker still waits for it (#10418).
    pub awaited: &'a dyn Fn() -> bool,
}

/// Off the clock: the creator, G2's rule on `town` (or on the copy's whole ground without one) and the maps.
pub fn check(a: Ask<'_>, town: &mut TownCopy) -> Result<Checked, Refused> {
    match (a.creator, a.actor) {
        (Some(c), Actor::Creator(x)) if c == x => {}
        _ => {
            return Err(refused(
                "edit.not-the-creator",
                "only the world's creator undoes",
            ));
        }
    }
    // A live claim's area is its holder's: the lead's undo may not reach into it (#3727).
    let would = &a.would;
    replica::edit::claims::judge_effects(a.copy, &would.effects)?;
    // Asked on the world as it stood and looked at on a later copy (#10541): what it takes away can be gone by then.
    let gone = |c: &ChangeRec| match c.change {
        Change::Remove { node } => a.copy.tree().handle(node).is_none(),
        _ => false,
    };
    let mut changes = would.effects.iter().flat_map(|e| match &e.body {
        Body::Changes(cs) => cs.as_slice(),
        _ => &[],
    });
    if changes.any(gone) {
        let why = "the world changed since the undo was asked";
        return Err(refused("edit.stale", why));
    }
    let souls = buildsafe::judged(buildsafe::souls(a.copy, a.kinds), a.moving);
    let ground = buildsafe::open_ground(a.copy);
    let effects = would.effects.clone();
    let Settled {
        effects,
        asides,
        held,
        land,
    } = match ground {
        Some(ground) => {
            let bodies: Vec<Id> = souls.iter().map(|s| s.body).collect();
            let w = aside::World {
                copy: a.copy,
                ground,
                entries: a.entries,
                bodies: &bodies,
            };
            let writes = (effects, would.exact.clone());
            let without = |held: &Held| would.without(held, a.copy);
            aside::settle(&w, writes, &would.stood, without)?
        }
        None => Settled {
            effects,
            asides: Asides::new(),
            held: Held::default(),
            land: None,
        },
    };
    let follows = crate::follows::entries_with(a.entries, a.copy.tree(), &effects, 0)
        .map_err(|r| refused(r.name, r.detail))?;
    let mut effects = effects;
    effects.extend(follows.iter().cloned());
    let part = part_on(a.copy, effects.clone())?;
    let stood = ground.map_or_else(Stood::default, |g| safety::stood(a.copy.tree(), g, &part));
    let header = a.copy.header();
    let unchecked = |e: String| refused("edit.unsafe-check", e);
    // Each body class on the town's kept basis, as an edit's (#6285): no class's whole ground cut.
    let sizes: BTreeSet<Size> = a.sizes.values().copied().collect();
    a.stages.end(measures::EDIT_CHECK);
    let entry = town.entry;
    let t = town.on(a.copy, ground, false);
    a.stages.end(measures::EDIT_TOWN);
    // The ground the guard cut is kept for the walkers' maps, as an edit's is (#3743, #8714).
    let (guard, classes, kept) = match t.as_deref() {
        Some(t) => {
            let opens = crate::follows::Entries(a.entries);
            let known = Known::of(t).inside(&opens, &souls);
            safety::guard_kept_classes(a.copy.tree(), header, &part, &known, sizes)
                .map(|(g, c, r)| (g, c, Some(PlannedMap::of(part.clone(), &known, r))))
        }
        None => safety::guard(a.copy.tree(), header, ground, &part).and_then(|g| {
            let mut classes = BTreeMap::new();
            for size in sizes.into_iter().filter(|&s| s != Size::Standard) {
                let c = safety::guard_for(a.copy.tree(), header, ground, &part, size)?;
                classes.insert(size, c);
            }
            Ok((g, classes, None))
        }),
    }
    .map_err(unchecked)?;
    a.stages.end(measures::EDIT_PLAN);
    judge(&guard, &classes, a.sizes, &souls)?;
    if let Some(land) = &land {
        land.judge(&souls)?;
    }
    let mut places = Projection::of_undo(a.copy, &part, a.entries)?;
    a.stages.end(measures::EDIT_PLACES);
    let defined = defined_by(a.copy, a.entries, &part);
    let part = Arc::new(part);
    let maps = a
        .source
        .map(|s| PreparedMaps::prepare_undo(a.copy, Arc::clone(&part), kept, s, a.movers))
        .transpose()?;
    // #10384: where each place it brings back is taken from, on the ground it leaves.
    if let Some(t) = t {
        let live = maps.as_ref().and_then(|m| m.live.as_ref());
        // An undo is never refused for this: where the ground can't be tried here, the commit finds what it can on it.
        if let Err(e) = places.stands_after(t, &part, live, entry, None, a.awaited) {
            if !(a.awaited)() {
                return Err(e);
            }
            eprintln!("worldd: undo places not found off the clock: {}", e.detail);
        }
    }
    a.stages.end(measures::EDIT_MAPS);
    if let Some(live) = maps.as_ref().and_then(|m| m.live.as_ref()) {
        a.stages.ground_of(live);
    }
    Ok(Checked {
        redo: a.redo,
        effects,
        guard,
        classes,
        land,
        souls,
        maps,
        places,
        found: Found {
            asides,
            held,
            stood,
            follows,
        },
        defined,
        would: a.would,
    })
}

/// The definitions `part` leaves the world of `copy` with, and their reading; none where it leaves those there are. One
/// that does not apply is refused by the clock, which applies it again.
fn defined_by(copy: &Replica, entries: &Arc<Json>, part: &Part) -> Option<(Vec<String>, Physical)> {
    let mut after = copy.tree().frozen();
    after.apply(copy.header(), part).ok()?;
    let then = definition_basis(&after);
    (then != definition_basis(copy.tree())).then(|| (then, Physical::current(entries, &after)))
}

#[cfg(test)]
mod tests;

pub mod aside;
pub mod said;
