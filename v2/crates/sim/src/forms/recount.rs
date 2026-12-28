//! A count is changed as an act's effects are written, never from a number read earlier.
//!
//! What an act makes of a count (one more, two taken out of another, all there is room for) is worked out as its
//! effects are emitted, and they are written later: at the end of the tick, or some ticks on, when they also move
//! something walkers go round and the walkers' maps are prepared first ([`Forms::map_effects`]). Another act may change
//! the count in between, and the number worked out before would undo that. So each such effect is remembered with what
//! it read ([`Counted`]), and where the count is no longer that as the effects are written, the same effect is worked
//! out again on the count as it is then ([`Forms::recount`]): both changes stand, and one the count has no room for any
//! more is refused.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Body, Change, Effect, Refusal};
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter};
use replica::tree::Tree;
use replica::world_model::Audience;
use skills::form_runner::Effect as Bound;

use super::{Forms, World, amounts, key_of};
use crate::controller::Controller;
use crate::host::Geometry;
use crate::moves::Reach;

/// One entry an effect writes: its node, who may see it, and what it says.
type Entry = (Id, Audience, Body);

/// An effect that moves a count, as it was worked out.
#[derive(Clone, Debug)]
pub(super) struct Counted {
    effect: Bound,
    body: Id,
    soul: Id,
    node: Id,
    kinds: BTreeMap<Id, Name>,
    reserved: Vec<Id>,
    /// How many entries it wrote.
    entries: usize,
    /// Each field it wrote, as it was read: as the world held it and what was emitted before it had made of it.
    was: Vec<(Id, u64, Option<Value>)>,
}

impl Counted {
    /// Effect `effect`, worked out in `cx` as `entries`, when it moves a count.
    pub(super) fn of(effect: &Bound, cx: &amounts::Cx<'_>, entries: &[Entry]) -> Option<Counted> {
        let counts = matches!(
            effect,
            Bound::Add { .. }
                | Bound::AddWithin { .. }
                | Bound::Transfer { .. }
                | Bound::TransferHeld { .. }
                | Bound::Timed { .. }
        );
        if !counts || entries.is_empty() {
            return None;
        }
        let changes = entries.iter().flat_map(|(_, _, body)| match body {
            Body::Changes(changes) => changes.as_slice(),
            _ => &[],
        });
        let was = changes.filter_map(|c| match &c.change {
            Change::Set { node, field, .. } => Some((*node, *field, cx.view.field(*node, *field))),
            _ => None,
        });
        Some(Counted {
            effect: effect.clone(),
            body: cx.body,
            soul: cx.soul,
            node: cx.node,
            kinds: cx.kinds.clone(),
            reserved: cx.reserved.to_vec(),
            entries: entries.len(),
            was: was.collect(),
        })
    }

    /// Whether it would read something else in `view` than it did, on things that are all still there.
    fn changed(&self, view: &amounts::View<'_>) -> bool {
        (self.was.iter()).all(|(node, ..)| view.tree.handle(*node).is_some())
            && (self.was.iter()).any(|(node, field, was)| view.field(*node, *field) != *was)
    }
}

impl Forms {
    /// `emitted`, as they are to be written on `tree`: each count they move worked out again where it is no longer what it
    /// was read as. The first of them that cannot be done any more is told by its act's intent and why: `emitted` are
    /// then not to be written with that act's among them.
    ///
    /// `emitted` are always the effects as they were emitted, never what this gave before: what is remembered of a count
    /// ([`Counted`]) is what it read and how many entries it was then, and worked out again it may be fewer.
    pub fn recount(&self, tree: &Tree, emitted: &[Effect]) -> Result<Vec<Effect>, (Id, Refusal)> {
        let mut effects = emitted.to_vec();
        let mut next = 0;
        while next < effects.len() {
            let at = next;
            next += 1;
            let Some((key, ..)) = key_of(&effects[at]) else {
                continue;
            };
            let out = &effects[..at];
            let view = amounts::View { tree, out };
            let Some(counted) = self.counts.get(&key).filter(|c| c.changed(&view)) else {
                continue;
            };
            let entries = match self.count_again(tree, out, counted, &effects[at]) {
                Ok(entries) => entries,
                Err(r) => return Err((key.0, r)),
            };
            let was = effects[at].clone();
            let again = entries.into_iter().enumerate();
            let again: Vec<Effect> = again
                .map(|(i, (node, audience, body))| {
                    let mut e = was.clone();
                    (e.envelope.node, e.envelope.audience, e.body) = (node, audience, body);
                    let changes = match &e.body {
                        Body::Changes(all) => (0..all.len() as u64).collect(),
                        _ => Vec::new(),
                    };
                    // (the first carries the effect's key, which says which of its changes are the effect's)
                    e.events = e.events.filter(|_| i == 0);
                    for key in e.events.iter_mut().flatten().take(1) {
                        key.changes.clone_from(&changes);
                    }
                    e
                })
                .collect();
            next = at + again.len();
            effects.splice(at..at + counted.entries, again);
        }
        Ok(effects)
    }

    /// The entries effect `counted` writes now, `out` written before it.
    fn count_again(
        &self,
        tree: &Tree,
        out: &[Effect],
        counted: &Counted,
        first: &Effect,
    ) -> Result<Vec<Entry>, Refusal> {
        let cx = amounts::Cx {
            view: amounts::View { tree, out },
            limits: &self.limits,
            defs: &self.defs,
            header: self.header.as_ref(),
            body: counted.body,
            soul: counted.soul,
            hands: &[],
            controller: &Controller::new(),
            node: counted.node,
            reserved: &counted.reserved,
            used: &[],
            now: first.envelope.at,
            stocks: &self.stocks,
            timed: &self.timed,
            within_reach: &|_| None,
            pushed: &|_, _| None,
            pushes: &BTreeSet::new(),
            body_place: &|_, _| false,
            kinds: &counted.kinds,
            rules: &self.hand_rules,
        };
        // (a count makes nothing: no id is minted)
        let mut entries = cx.entries(&mut Minter::new(counted.node.scope()), &counted.effect)?;
        if entries.is_empty() {
            // (nothing left to move: its receipt stays in the log, as a move of nothing has)
            entries.push((counted.node, Audience::Everyone, Body::Changes(Vec::new())));
        }
        Ok(entries)
    }

    /// Whether act `intent`'s effects, held back until the walkers' maps were ready, may land now, and what they are now:
    /// what it needs of its thing is asked again, as it is of one that lands at once, and its counts are worked out on
    /// the world as it is.
    pub fn landing<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        intent: Id,
        effects: &[Effect],
    ) -> Result<Vec<Effect>, Refusal> {
        let run = self.by_intent.get(&intent);
        if let Some(told) = run.and_then(|run| self.still_needed(w, *run)) {
            return Err(told.refusal);
        }
        self.recount(w.tree, effects).map_err(|(_, r)| r)
    }

    /// What was emitted is written or refused: only the counts of acts whose effects are still held back are kept.
    pub fn counts_written(&mut self) {
        let mut counts = std::mem::take(&mut self.counts);
        counts.retain(|(intent, _), _| self.committing(*intent));
        self.counts = counts;
    }
}
