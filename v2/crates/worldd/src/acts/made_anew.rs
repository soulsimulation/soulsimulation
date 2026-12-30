//! #12143. What goes on in a thing that an edit makes anew. A creator who mends a thing's kind takes the thing out and puts
//! the mended one in its place in the same edit (`define --instead`). It has a new id, and with the old one its timers went:
//! a whale out on its round for 45 s never came home again, and nothing said so.
//!
//! No operation says what stands for what, so it is read off them ([`anew`]): a thing placed in the parent that one was
//! taken out of, at its very spot across the ground, stands for it, and so does what is placed in that one for what was
//! in the old one. A timer of the old one's forms then runs on in the new one, due when it was, where its kind has a form
//! of that name. The receipt names one that has nowhere to run on, with the time it had left ([`ENDED`]).
//!
//! It is one rule for every kind. The sky's timers and those of loose things name no form of their node: they are not a
//! thing's own, and are left to their lists.
use super::Acts;
use replica::edit::{Op, Ref, Spot};
use replica::effects::{Actor, Body, Cause, Effect, Envelope, Rest, TimerRec};
use replica::ids::Id;
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{plain, show};
use std::collections::{BTreeMap, BTreeSet};

/// What an edit's receipt names, beside its words, when a timer ended with the thing it ran on.
pub const ENDED: &str = "souls:timer-ended";
/// The most such timers that its words name; the rest are counted.
const SAID: usize = 3;

/// A timer that runs on a thing an edit takes out, with another put in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    /// The one in its place, by its name in the edit.
    anew: u64,
    /// The form that the timer starts, as the kind's entry names it.
    form: String,
    due: Micros,
}

/// What `ops` put in the place of `was`, by its name in the edit, when it is one of `gone` or in one of them. Of several at
/// one spot (a stack), one of its own kind, and of those the nearest in height.
fn anew(tree: &Tree, ops: &[Op], gone: &BTreeSet<Id>, was: Id) -> Option<u64> {
    let n = tree.node(tree.handle(was)?)?;
    let parent = n.parent()?;
    let into = match gone.contains(&was) {
        true => Ref::Node(parent),
        false => Ref::New(anew(tree, ops, gone, parent)?),
    };
    let (kind, at) = (plain(n.kind().as_str()), n.place()?.position);
    let same = |s: &Spot| match s.slot {
        None => n.slot().is_none() && [s.position.x, s.position.z] == [at.x, at.z],
        slot => slot == n.slot(),
    };
    let there = ops.iter().filter_map(|op| match op {
        Op::Place {
            name,
            kind: k,
            parent,
            at: s,
            ..
        } if *parent == into && same(s) => {
            let higher = s.position.y.abs_diff(at.y);
            Some((plain(k.as_str()) != kind, higher, *name))
        }
        _ => None,
    });
    there.min().map(|(.., name)| name)
}

/// `us` as a person says it.
fn long(us: Micros) -> String {
    match us.max(0) / 1_000_000 {
        s @ 0..120 => format!("{s} s"),
        s @ 120..7_200 => format!("{} min", s / 60),
        s => format!("{} h", s / 3_600),
    }
}

impl Acts {
    /// The timers that run on what `ops`, an edit about to be written, take out of `tree` and put another in the place of.
    pub fn running(&self, tree: &Tree, ops: &[Op]) -> Vec<Running> {
        let gone = ops.iter().filter_map(|op| match op {
            Op::Remove {
                node: Ref::Node(id),
            } => Some(*id),
            _ => None,
        });
        let gone: BTreeSet<Id> = gone.collect();
        if gone.is_empty() || !ops.iter().any(|op| matches!(op, Op::Place { .. })) {
            return Vec::new();
        }
        let timers = tree.timers().values().filter_map(|t| {
            let (_, form) = t.name.as_str().split_once(':')?;
            let anew = anew(tree, ops, &gone, t.node)?;
            // The sky's and a loose thing's name no form of it.
            (self.timer_named(tree, t.node, form)? == t.name).then(|| Running {
                anew,
                form: form.to_owned(),
                due: t.due,
            })
        });
        timers.collect()
    }

    /// Once that edit is written, its things under `names`: `running` again on what stands in their place, for the world to
    /// write and to hand back to [`Acts::effect_timers`], and what the receipt says of those that ended.
    pub fn runs_on(
        &mut self,
        tree: &Tree,
        running: Vec<Running>,
        names: &BTreeMap<u64, Id>,
        now: Micros,
    ) -> (Vec<Effect>, Option<(&'static str, String)>) {
        let (mut on, mut ended) = (Vec::new(), Vec::new());
        for r in running {
            let node = names.get(&r.anew).and_then(|id| tree.handle(*id));
            let Some(n) = node.and_then(|h| tree.node(h)) else {
                continue;
            };
            let name = self.timer_named(tree, n.id(), &r.form);
            let Some((name, timer)) = name.and_then(|n| Some((n, self.mint.mint().ok()?))) else {
                ended.push(format!(
                    "`{}` of the {} {}, {} before it was due",
                    r.form,
                    crate::edit_places::kind_in_words(n.kind().as_str()),
                    show(n.id()),
                    long(r.due.saturating_sub(now))
                ));
                continue;
            };
            on.push(Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: n.audience(),
                    node: n.id(),
                },
                body: Body::Timers(vec![TimerRec::Set {
                    timer,
                    due: r.due,
                    name,
                }]),
                events: None,
                rest: Rest::new(),
            });
        }
        let more = ended.len().saturating_sub(SAID);
        if more > 0 {
            ended.truncate(SAID);
            ended.push(format!("{more} more"));
        }
        let said = (!ended.is_empty()).then(|| {
            let words = format!(
                "a timer that ran on what stood there before has ended, for the new one's kind has no form of its name: {}; \
                 next: set by hand what it would have changed",
                ended.join(", ")
            );
            (ENDED, words)
        });
        (on, said)
    }
}
