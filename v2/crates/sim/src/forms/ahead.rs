//! What an act's effects would be refused for as they land, asked as it starts (#9940): a Soul is not sent on a walk to
//! hear at its end what the world knew before it. There is one source for both questions: the start works the effects
//! out by [`amounts::Cx::entries`], as the landing does ([`Forms::emit`]), in order, each on what those before it wrote,
//! and keeps nothing of it.
//!
//! Only a refusal the walk does not change is told at the start ([`KNOWN`]): a role already full, a count past its limit,
//! no room for an amount, too few free hands, a place that never takes the thing or that this one has not. Of any other
//! (a thing out of reach from here, in use or held by another now, a place taken) nothing is told, nor of what comes
//! after it, which it may change: the landing asks everything again, on the world as it is then.
//!
//! One thing the walk does change is refused all the same: a card player who walks off gives its cards back, which frees
//! the hand they were in. It is told to put down what it holds, which works too.

use super::*;
use form_runner::Effect as Bound;

/// The refusals of an effect that are told as the act starts.
const KNOWN: [&str; 10] = [
    "not-a-thing",
    "link-full",
    "out-of-range",
    "no-room",
    amounts::NOTHING_TO_MOVE,
    "hands-full",
    "take-needs-hands",
    "child-not-admitted",
    "solid-into-slot",
    "slot-unknown",
];

/// An act about to start, bound: what [`Forms::refused_ahead`] is asked of.
pub struct Asking<'a> {
    pub body: Id,
    pub node: Id,
    pub actor: Actor,
    /// The entry its form is of, and the form.
    pub form: (&'a replica::rules::json::Value, &'a str),
    pub steps: &'a [Step],
    pub effects: &'a [Bound],
}

impl Forms {
    /// The first of `act`'s effects the landing would refuse as the world stands, by its number, with the refusal
    /// ([`KNOWN`]). None for a leave, which is always taken. It writes nothing and mints no id of the world's. An act whose
    /// wish is true already gives [`amounts::NOTHING_NEEDED`], which is an end, not a refusal: the caller calls it done.
    pub fn refused_ahead(
        &mut self,
        tree: &Tree,
        controller: &Controller,
        mint: &Minter,
        act: &Asking<'_>,
        now: Micros,
    ) -> Option<(usize, Refusal)> {
        let mut out = std::mem::take(&mut self.out);
        let found = self.refused_on(&mut out, tree, controller, mint, act, now);
        self.out = out;
        found
    }

    /// [`Forms::refused_ahead`] of an act nobody has asked for yet, which a refusal is about to name as the way on (#9990):
    /// `out` is a copy of this tick's entries, as it was when this returns, so one serves for all a refusal asks about.
    pub fn refused_if_asked(
        &self,
        out: &mut Vec<Effect>,
        tree: &Tree,
        controller: &Controller,
        mint: &Minter,
        act: &Asking<'_>,
        now: Micros,
    ) -> Option<(usize, Refusal)> {
        self.refused_on(out, tree, controller, mint, act, now)
    }

    /// Whether `node` has any of its amount `field` to give, as `tree` stands after this tick's entries (#11753).
    pub fn gives(&self, tree: &Tree, node: Id, field: &Name) -> bool {
        let out = self.out.as_slice();
        amounts::gives(&amounts::View { tree, out }, &self.limits, node, field)
    }

    /// [`Forms::refused_ahead`] after the entries `out` of this tick, which are as they were when it returns.
    fn refused_on(
        &self,
        out: &mut Vec<Effect>,
        tree: &Tree,
        controller: &Controller,
        mint: &Minter,
        act: &Asking<'_>,
        now: Micros,
    ) -> Option<(usize, Refusal)> {
        if amounts::lets_go(act.form.0, act.form.1, act.steps, act.effects) {
            return None;
        }
        let hands = controller
            .claims(act.body)
            .map(|b| hands(b.family()))
            .unwrap_or_default();
        let kinds = amounts::kinds_named(tree, act.node, act.effects);
        let mut mint = mint.clone();
        let len = out.len();
        let mut found = None;
        for (n, e) in act.effects.iter().enumerate() {
            // Told by the forms' own writer, or placed by the world once the steps are done: neither is refused here.
            if matches!(
                e,
                Bound::End { .. }
                    | Bound::Make {
                        into: form_runner::Place::Here,
                        ..
                    }
            ) {
                continue;
            }
            let made = pin_made(self.header.as_ref(), e);
            let e = made.as_ref().unwrap_or(e);
            let cx = amounts::Cx {
                view: amounts::View {
                    tree,
                    out: out.as_slice(),
                },
                limits: &self.limits,
                defs: &self.defs,
                header: self.header.as_ref(),
                body: act.body,
                soul: match act.actor {
                    Actor::Soul(s) => s,
                    _ => act.body,
                },
                hands: &hands,
                controller,
                node: act.node,
                // Who holds or uses what, and what is near, is the landing's to ask: it changes with the walk.
                reserved: &[],
                used: &[],
                now,
                stocks: &self.stocks,
                timed: &self.timed,
                within_reach: &|_| None,
                pushed: &|_, _| None,
                pushes: &BTreeSet::new(),
                body_place: &|_, _| false,
                kinds: &kinds,
                rules: &self.hand_rules,
            };
            // #11753: what it is for is so already; told as it starts, and no refusal to whoever reads the name.
            if n == 0 && cx.already(act.effects) {
                found = Some((
                    0,
                    Refusal {
                        name: amounts::NOTHING_NEEDED,
                        detail: amounts::FULL_ALREADY.to_owned(),
                    },
                ));
                break;
            }
            // Nothing of it would move, and nothing makes room by itself on the way.
            if n == 0
                && !act.effects.iter().any(|e| cx.changes_by_itself(e))
                && let Some(none) = cx.nothing_to_move(act.effects)
            {
                found = Some(none);
                break;
            }
            match cx.entries(&mut mint, e) {
                Ok(entries) => {
                    out.extend(entries.into_iter().map(|(node, audience, body)| Effect {
                        envelope: Envelope {
                            sequence: 0,
                            at: now,
                            cause: Cause::World,
                            actor: act.actor,
                            audience,
                            node,
                        },
                        body,
                        events: None,
                        rest: Rest::new(),
                    }))
                }
                Err(r) => {
                    // A hand another of its effects empties may be free by then: its steps may do that one first.
                    let frees = r.name == "hands-full"
                        && act.effects.iter().any(|e| {
                            matches!(
                                e,
                                Bound::Put { .. } | Bound::Remove { .. } | Bound::RemoveHeld { .. }
                            )
                        });
                    if KNOWN.contains(&r.name) && !frees && !cx.changes_by_itself(e) {
                        found = Some((n, r));
                    }
                    break;
                }
            }
        }
        out.truncate(len);
        found
    }
}
