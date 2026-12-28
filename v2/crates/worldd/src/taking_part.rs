//! What is done in a joint activity, read from the world's own parts, for the wind-down (#2751, B16): whoever takes part
//! in an activity is silent only from the last thing done in it ([`skills::wind_down::WindDown::took_part`]). Whoever
//! joined a group build, for one, decides nothing more, and may have nothing to do for an hour while the others carry.
//!
//! Done in it is: somebody joins or leaves it; what was taken up in it, or by an activity that is part of it (a crew of a
//! build), is set elsewhere than it lay; one who takes part acts on it, or on the thing it is played at; in a
//! conversation, one says something that another of them hears; the world does its step for it. An act anywhere else is the own act of whoever does it and
//! holds nobody else. A crew that forms and comes to nothing is no such thing, nor is a part lifted and laid back, nor a
//! wait, however often it is said again: who takes part in what has come to a stop is wound down like anybody else. A
//! build that carries one part to and fro, half a metre or more each time, does hold its members.
//!
//! The world reads each part once it is applied, and a restart each part of its log in the same way, so both know the same
//! moments, and no time the world slept or was down is taken for a move.
use std::collections::BTreeMap;

use replica::activity::{F_MEMBERS, MEMBER, Member, Node};
use replica::effects::{Actor, Body, Cause, Change, Effect, Event, Part, TransferRec, read_id};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Frame, Pose, Vec3};
use replica::speech::SAID;
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::plain;
use sim::activity::{CONVERSATION, carry};
use sim::speech::SAID_PRIVATELY;

use crate::engine::steps::STEP_DONE;

/// How far from where it lay a thing is set at least for that to be something done, µm.
const ELSEWHERE: i64 = 500_000;

/// Where a thing lies: on what or in which place of it, and where there.
type Lies = (Frame, Vec3);

/// What is in hand in the joint activities, and where what was in hand was set last.
#[derive(Default)]
pub(crate) struct TakingPart {
    /// The activity each thing in hand was taken up in, and who took part in it then: it may be over with its last thing
    /// set. After a restart from a checkpoint, only what was taken up since.
    in_hand: BTreeMap<Id, (Id, Vec<Id>)>,
    /// Unknown after a restart from a checkpoint, until it is set again or taken up from rest: then setting it counts.
    set: BTreeMap<Id, Lies>,
}

impl TakingPart {
    /// Who takes part in something in which `part`, applied to `tree` already, did something, and when.
    pub fn reads(&mut self, tree: &Tree, part: &Part) -> Vec<(Id, Micros)> {
        let mut silent_from = Vec::new();
        let mut gone = false;
        for e in &part.effects {
            if let Body::Changes(all) = &e.body {
                for c in all {
                    self.taken_from(&c.change);
                    gone |= matches!(c.change, Change::Remove { .. });
                }
            }
            let who = match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. }) => {
                    self.moves(tree, *node, pose)
                }
                Body::Changes(all) => all
                    .iter()
                    .find_map(|c| joins_or_leaves(tree, e, &c.change))
                    .or_else(|| says_in(tree, e))
                    .or_else(|| acts_in(tree, e))
                    .map(|a| bodies(tree, a)),
                _ => None,
            };
            let who = who.or_else(|| Some(bodies(tree, done_by_the_world(e)?)));
            let who = who.into_iter().flatten();
            silent_from.extend(who.map(|body| (body, e.envelope.at)));
        }
        if gone {
            let there = |thing: &Id| tree.handle(*thing).is_some();
            self.in_hand.retain(|thing, _| there(thing));
            self.set.retain(|thing, _| there(thing));
        }
        silent_from
    }

    /// Where a thing taken up from rest lay, as the entry of its taking up says (its origin, #5453). An origin written
    /// earlier says nothing of it: a part that stands in its place still has the pile it came from.
    fn taken_from(&mut self, change: &Change) {
        if let Change::Set {
            node,
            field: carry::F_ORIGIN,
            to: Value::Array(from),
            ..
        } = change
            && let [from] = &from[..]
            && let Ok(from) = Pose::from_value(from)
        {
            self.set.insert(*node, (from.frame, from.position));
        }
    }

    /// `thing` went to `to`: who takes part in the activity in which that is something done.
    fn moves(&mut self, tree: &Tree, thing: Id, to: &Pose) -> Option<Vec<Id>> {
        let on = to.frame.node;
        if to.frame.slot == Some(carry::SLOT) && !members(tree, on).is_empty() {
            let activity = whole(tree, on);
            self.in_hand
                .insert(thing, (activity, bodies(tree, activity)));
            return None;
        }
        let (activity, were) = self.in_hand.remove(&thing)?;
        let at = to.position;
        let lay = self.set.insert(thing, (to.frame, at));
        let laid_back = lay.is_some_and(|(was_in, was)| {
            let by = [at.x - was.x, at.y - was.y, at.z - was.z];
            was_in == to.frame && by.iter().all(|d| d.abs() < ELSEWHERE)
        });
        let are = bodies(tree, activity);
        (!laid_back).then_some(if are.is_empty() { were } else { are })
    }
}

/// Those who take part in `activity`; nobody where it is none.
fn members(tree: &Tree, activity: Id) -> Vec<Member> {
    let node = tree.handle(activity).and_then(|h| tree.node(h));
    node.and_then(|n| Node::from_fields(n.fields()).ok())
        .map(|n| n.members)
        .unwrap_or_default()
}

/// Their bodies.
fn bodies(tree: &Tree, activity: Id) -> Vec<Id> {
    members(tree, activity).iter().map(|m| m.body).collect()
}

/// The activity that `activity` is part of, or itself.
fn whole(tree: &Tree, activity: Id) -> Id {
    crate::engine::steps::member_parent(tree, activity).unwrap_or(activity)
}

/// The build whose step `e` says that the world did.
fn done_by_the_world(e: &Effect) -> Option<Id> {
    let mut events = e.events.iter().flatten();
    let done = events.find(|v| v.name.as_str() == STEP_DONE)?;
    read_id(done.fields.get(&1)?).ok()
}

/// The activity that a Soul joins or leaves by `change`. One of a crew of a build does not join the build by that.
fn joins_or_leaves(tree: &Tree, e: &Effect, change: &Change) -> Option<Id> {
    let Change::Set { node, field, .. } = change else {
        return None;
    };
    let own = *field == F_MEMBERS && matches!(e.envelope.actor, Actor::Soul(_));
    (own && whole(tree, *node) == *node).then_some(*node)
}

/// The activities `body` takes part in that are part of no other.
fn takes_part_in(tree: &Tree, body: Id) -> impl Iterator<Item = Id> + '_ {
    let links = tree.links_at(body).iter();
    links
        .filter(move |l| tree.ty(l).as_str() == MEMBER)
        .map(|l| l.other)
        .filter(move |a| whole(tree, *a) == *a)
}

/// The activity a Soul acts in by an act of its own: one written at it, or at the thing that gives those who take part
/// their roles. What the world has a member do in it is caused by its join, and is no act of its own.
fn acts_in(tree: &Tree, e: &Effect) -> Option<Id> {
    let (Actor::Soul(soul), Cause::Intent(act)) = (e.envelope.actor, e.envelope.cause) else {
        return None;
    };
    let at = e.envelope.node;
    let in_it = |a: &Id| {
        let all = members(tree, *a);
        let me = all.iter().find(|m| m.soul == soul);
        let gives_role = |m: &Member| {
            let mut links = tree.links_at(at).iter();
            links.any(|l| (l.other == m.body || l.other == m.soul) && tree.ty(l).as_str() != MEMBER)
        };
        let node = tree.handle(*a).and_then(|h| tree.node(h));
        let under = node.and_then(|n| n.parent()) == Some(at);
        let there = *a == at || (under && me.is_some_and(gives_role));
        me.is_some() && there && all.iter().all(|m| m.intent != act)
    };
    let me = tree.links_at(soul).iter().map(|l| l.other);
    let mine = std::iter::once(soul).chain(me);
    mine.flat_map(|b| takes_part_in(tree, b)).find(in_it)
}

/// The conversation in which `e` is said: one who takes part speaks, and another hears it.
fn says_in(tree: &Tree, e: &Effect) -> Option<Id> {
    let said = |v: &&Event| [SAID, SAID_PRIVATELY].contains(&v.name.as_str());
    let hearers: Vec<Id> = match e.events.iter().flatten().find(said)?.fields.get(&3) {
        Some(Value::Array(all)) => all.iter().filter_map(|h| read_id(h).ok()).collect(),
        _ => Vec::new(),
    };
    let speaker = e.envelope.node;
    let talk = |a: &Id| {
        let node = tree.handle(*a).and_then(|h| tree.node(h));
        node.is_some_and(|n| plain(n.kind().as_str()) == CONVERSATION)
    };
    takes_part_in(tree, speaker).filter(talk).find(|a| {
        let all = members(tree, *a).into_iter().map(|m| m.body);
        all.filter(|b| *b != speaker).any(|b| hearers.contains(&b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::activity::{F_EXPIRES, F_REVISION, F_STATE};
    use replica::effects::{ChangeRec, Envelope, FIXTURE_HEADER, Header, Rest, fixture_bytes};
    use replica::encode::Name;
    use replica::ids::Scope;
    use replica::pose::{Quat, Support};
    use replica::world_model::Audience;

    const AT: Micros = 7_000_000;
    const NOBODY: [(Id, Micros); 0] = [];

    fn id(n: u64) -> Id {
        Id::new(Scope([0x51; 16]), n).unwrap()
    }

    fn header() -> Header {
        Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
    }

    /// In place `slot` of `node`, or on it `x` metres along.
    fn pose(node: Id, slot: Option<u64>, x: i64) -> Pose {
        Pose {
            frame: Frame { node, slot },
            position: Vec3::new(x * 1_000_000, 0, 0),
            orientation: Quat::IDENTITY,
            support: match slot {
                Some(_) => Support::Slot,
                None => Support::Surface {
                    surface: node,
                    height: 0,
                },
            },
        }
    }

    fn entry(node: Id, body: Body) -> Effect {
        Effect {
            envelope: Envelope {
                sequence: 0,
                at: AT,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        }
    }

    fn part(h: &Header, bodies: Vec<(Id, Body)>) -> Part {
        let mut effects: Vec<Effect> = bodies.into_iter().map(|(n, b)| entry(n, b)).collect();
        for (n, e) in (0..).zip(&mut effects) {
            e.envelope.sequence = n;
        }
        Part::of_effects(h.hash().to_bytes(), effects).unwrap()
    }

    fn changes(all: Vec<Change>) -> Body {
        let rec = |change| ChangeRec {
            change,
            rest: Rest::new(),
        };
        Body::Changes(all.into_iter().map(rec).collect())
    }

    fn origin(thing: Id, from: Pose) -> Change {
        Change::Set {
            node: thing,
            field: carry::F_ORIGIN,
            to: Value::Array(vec![from.to_value()]),
            by: None,
        }
    }

    /// Who takes part in [`DOING`], by their bodies; only the first is in its crew.
    const TWO: [u64; 2] = [30, 40];
    /// The joint activity, and the crew that is part of it.
    const DOING: u64 = 1;
    const CREW: u64 = 7;

    /// Both were silent until now.
    fn both() -> [(Id, Micros); 2] {
        TWO.map(|n| (id(n), AT))
    }

    /// Those of `bodies` as an activity's members.
    fn taking(bodies: &[u64]) -> Value {
        let one = |n: &u64| {
            let mut m = vec![Value::Text(Name::new("eden:one").unwrap())];
            m.extend((*n..*n + 4).map(|n| id(n).to_value()));
            Value::Array(m)
        };
        Value::Array(bodies.iter().map(one).collect())
    }

    /// A joint activity of two with a crew of one of them, and a thing that came from 2 m along the ground: the crew and
    /// the thing.
    fn world(h: &Header) -> (Tree, Id, Id) {
        let (doing, crew, thing) = (id(DOING), id(CREW), id(2));
        let activity = |members| {
            BTreeMap::from([
                (F_REVISION, Value::Uint(1)),
                (F_STATE, Value::Uint(2)),
                (F_EXPIRES, Value::Uint(0)),
                (F_MEMBERS, taking(members)),
            ])
        };
        let mut part_of = activity(&TWO[..1]);
        part_of.insert(crate::engine::steps::F_MEMBER_ACTIVITY, doing.to_value());
        let from = pose(h.zone, None, 2).to_value();
        let came = BTreeMap::from([(carry::F_ORIGIN, Value::Array(vec![from]))]);
        let make = |node, fields| Change::Create {
            node,
            kind: h.kinds[0].clone(),
            pose: pose(h.zone, None, 0),
            audience: Audience::Everyone,
            fields,
        };
        let whole = make(doing, activity(&TWO));
        let made = [whole, make(crew, part_of), make(thing, came)];
        let made = made.map(|c| (h.zone, changes(vec![c])));
        let mut tree = Tree::start(h.zone, h.kinds[0].clone());
        tree.apply(h, &part(h, made.into())).unwrap();
        assert_eq!(bodies(&tree, doing), TWO.map(id));
        assert_eq!(bodies(&tree, crew), [id(TWO[0])]);
        (tree, crew, thing)
    }

    /// `thing` goes to `to`, after what `first` changes.
    fn goes(h: &Header, thing: Id, to: Pose, first: Vec<Change>) -> Part {
        let leave = TransferRec::Leave {
            transfer: id(9),
            node: thing,
            lineage: h.lineage,
            zone: h.zone,
            pose: to,
        };
        let mut all = vec![(thing, Body::Transfer(leave))];
        if !first.is_empty() {
            all.insert(0, (thing, changes(first)));
        }
        part(h, all)
    }

    /// A thing taken up from rest and laid back is nothing done; set elsewhere, or in another place of the same plan, is.
    #[test]
    fn a_thing_laid_back_is_nothing_done_and_one_set_elsewhere_is() {
        let h = header();
        let (tree, crew, thing) = world(&h);
        let mut t = TakingPart::default();
        let hand = pose(crew, Some(carry::SLOT), 0);
        let mut trip = |first, to| {
            assert_eq!(t.reads(&tree, &goes(&h, thing, hand, first)), NOBODY);
            t.reads(&tree, &goes(&h, thing, to, Vec::new()))
        };
        let lay = pose(h.zone, None, 5);
        let done = both();
        assert_eq!(trip(vec![origin(thing, lay)], lay), NOBODY, "laid back");
        assert_eq!(trip(Vec::new(), lay), NOBODY, "and again");
        assert_eq!(trip(Vec::new(), pose(h.zone, None, 7)), done);
        let place = |n| pose(id(8), Some(n), 0);
        assert_eq!(trip(Vec::new(), place(3)), done);
        assert_eq!(trip(Vec::new(), place(3)), NOBODY, "in its place again");
        assert_eq!(trip(Vec::new(), place(4)), done, "in another place");
    }

    /// A crew of a build forms, however often: nothing is done in the build by that. Somebody joins the build itself:
    /// that is something done.
    /// Shown here only: in a served world the crew was made when its members stood at the part, and had it in hand at once.
    #[test]
    fn a_crew_that_forms_is_nothing_done_and_one_who_joins_is() {
        let h = header();
        let (tree, crew, _) = world(&h);
        let mut t = TakingPart::default();
        let mut joins = |activity, bodies| {
            let set = Change::Set {
                node: activity,
                field: F_MEMBERS,
                to: taking(bodies),
                by: None,
            };
            let mut e = entry(activity, changes(vec![set]));
            e.envelope.actor = Actor::Soul(id(31));
            let part = Part::of_effects(h.hash().to_bytes(), vec![e]).unwrap();
            t.reads(&tree, &part)
        };
        for _ in 0..3 {
            assert_eq!(joins(crew, &TWO[..1]), NOBODY);
        }
        assert_eq!(joins(id(DOING), &TWO), both());
    }

    /// After a start from a checkpoint a part is taken out of its place and laid at the pile it once came from, which it
    /// still names: that is something done, though the start knows nothing of where it stood.
    #[test]
    fn a_part_taken_down_to_its_pile_after_a_restart_is_something_done() {
        let h = header();
        let (tree, crew, thing) = world(&h);
        let pile = pose(h.zone, None, 2);
        assert_eq!(carry::origin(&tree, thing), Some(pile));
        let mut t = TakingPart::default();
        let hand = pose(crew, Some(carry::SLOT), 0);
        assert_eq!(t.reads(&tree, &goes(&h, thing, hand, Vec::new())), NOBODY);
        let done = t.reads(&tree, &goes(&h, thing, pile, Vec::new()));
        assert_eq!(done, both());
        // Once it is gone from the world, nothing is kept of it.
        assert_eq!(t.set.len(), 1);
        let without = Tree::start(h.zone, h.kinds[0].clone());
        let gone = changes(vec![Change::Remove { node: thing }]);
        assert_eq!(t.reads(&without, &part(&h, vec![(h.zone, gone)])), NOBODY);
        assert!(t.set.is_empty());
    }
}
