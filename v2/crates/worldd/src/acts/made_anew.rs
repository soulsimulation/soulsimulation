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
use replica::edit::{Op, Ref};
use replica::effects::{Actor, Body, Cause, Effect, Envelope, Rest, TimerRec};
use replica::encode::Name;
use replica::ids::Id;
use replica::pose::Vec3;
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{plain, show};
use std::collections::BTreeMap;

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
/// one spot (two kettles on a hob, a stack) each stands for one: in their order, one of its own kind first. That order is
/// of height, and in a slot, where no spot is sent and the world gives each the first free place, the one they are listed
/// in. Where not all come back, one at the very height goes before.
fn anew(tree: &Tree, ops: &[Op], gone: &[Id], was: Id) -> Option<u64> {
    let node = |id: Id| tree.node(tree.handle(id)?);
    let n = node(was)?;
    let parent = n.parent()?;
    let (into, beside) = match gone.contains(&was) {
        true => (Ref::Node(parent), gone.to_vec()),
        false => {
            let into = Ref::New(anew(tree, ops, gone, parent)?);
            let all = tree.children(tree.handle(parent)?)?.iter();
            (
                into,
                all.filter_map(|h| Some(tree.node(*h)?.id())).collect(),
            )
        }
    };
    // Whether something is where it was, and how high: in a slot they are all one.
    let (slot, at) = (n.slot(), n.place()?.position);
    let high = |its: Option<u64>, p: Vec3| match slot {
        None => (its.is_none() && [p.x, p.z] == [at.x, at.z]).then_some(p.y),
        slot => (its == slot).then_some(0),
    };
    let plain = |kind: &Name| plain(kind.as_str()).to_owned();
    let mut old: Vec<(i64, String, Id)> = (beside.into_iter())
        .filter_map(|id| {
            let o = node(id).filter(|o| o.parent() == Some(parent))?;
            Some((high(o.slot(), o.place()?.position)?, plain(o.kind()), id))
        })
        .collect();
    let mut new: Vec<(i64, String, u64)> = (ops.iter())
        .filter_map(|op| match op {
            Op::Place {
                name,
                kind,
                parent,
                at,
                ..
            } if *parent == into => Some((high(at.slot, at.position)?, plain(kind), *name)),
            _ => None,
        })
        .collect();
    old.sort_by_key(|(high, ..)| *high);
    new.sort_by_key(|(high, ..)| *high);
    let (mut stands, all) = (None, old.len() == new.len());
    for (height, kind) in [(true, true), (false, true), (false, false)] {
        if height && all {
            continue;
        }
        old.retain(|(h, k, id)| {
            let fits =
                |(nh, nk, _): &(i64, String, u64)| (!height || nh == h) && (!kind || nk == k);
            let Some(i) = new.iter().position(fits) else {
                return true;
            };
            let (.., name) = new.remove(i);
            if *id == was {
                stands = Some(name);
            }
            false
        });
    }
    stands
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
        let gone: Vec<Id> = gone.collect();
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
