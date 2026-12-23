//! What an activity's members are told of a wait (#9545), and who may be named to them ([`Engine::told_of`], which the
//! words on a kept or a missing hold go by too, #9552). `souls:member-waiting` goes to every member, wherever it
//! stands, so what it says is judged for all of them in one place, as it is written: a body in the way is named only
//! when each of them may see it, else it is `souls:somebody`, and the words hold no id that one of them may not see.
//! It says whose leaves wait too (field 9), so that a client can tell the one who asked.

use super::*;
use sim::activity::{Tested, WaitSaid};

/// What the words say in place of a body, and of anything else, that a member may not see.
const SOMEBODY: &str = "somebody";
const SOMETHING: &str = "something";

/// A wait as every member of its activity may read it ([`Engine::wait_told`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Told {
    pub(super) refusal: Refusal,
    pub(super) tested: Option<Tested>,
    /// A body is in the way, and one of the members may not see it.
    pub(super) somebody: bool,
}

impl Told {
    /// It waits no more.
    pub(super) fn over() -> Told {
        Told::plain(refusal("", ""))
    }

    /// `refusal` as it is: its words name nothing.
    pub(super) fn plain(refusal: Refusal) -> Told {
        Told {
            refusal,
            tested: None,
            somebody: false,
        }
    }
}

/// Why a kept leave last waited, as the world said it on its crew ([`Engine::say_leave_wait`]).
#[derive(Clone, Debug)]
pub(super) struct LeaveSaid {
    pub(super) crew: Id,
    pub(super) name: &'static str,
    /// Whose leaves it was said of: its own, and those of its crew nothing was said of by themselves.
    pub(super) bodies: BTreeSet<Id>,
}

/// Whether everyone told of what goes on at `at` may be told of `id`, a body or a thing: it and all it is in are open to
/// them, it is in no container of a kind in `closed` and, unless it is a `member` there, it is private to nobody. What
/// is not in the world is not told of.
pub(crate) fn told_of(
    tree: &Tree,
    closed: &BTreeSet<String>,
    at: Id,
    member: bool,
    id: Id,
) -> bool {
    use replica::world_model::Audience;
    let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
    let own = node(at).map(|n| n.audience());
    let mut up = Some(id);
    while let Some(n) = up {
        let Some(n) = node(n) else { return false };
        if n.audience() != Audience::Everyone && Some(n.audience()) != own {
            return false;
        }
        up = n.parent();
    }
    shown_as(tree, Some(closed), id) == id
        && (member || !matches!(replica::who_may::ownership(tree, id), Some((_, true, _))))
}

impl Engine {
    /// Whether every member of `activity` may be told of `id` ([`told_of`]). Private to one of them it is not told
    /// either: who stands near reads the wait too, a build's is on its node, and others join later
    /// ([`Engine::open_obstacle`]).
    pub(super) fn told_of(&self, tree: &Tree, activity: Id, id: Id) -> bool {
        told_of(tree, &self.closed, activity, self.member(activity, id), id)
    }

    /// `id` as a word on `activity` names it: None for one that not every member may be told of.
    pub(super) fn as_told(&self, tree: &Tree, activity: Id, id: Id) -> Option<Id> {
        self.told_of(tree, activity, id).then_some(id)
    }

    fn is_body(&self, tree: &Tree, id: Id) -> bool {
        tree.handle(id)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.rules.kinds.get(n.kind().as_str()))
            .is_some_and(|k| k.owner == "family")
    }

    /// `why`, a wait of `activity`, as its members are told it, and the bodies outside it that its words name, each
    /// None when one of the members may not see it. An id in the words that is nothing known here is not told either.
    fn words_told(&self, tree: &Tree, activity: Id, why: &Refusal) -> (Refusal, Vec<Option<Id>>) {
        let all = self.activities.everyone(activity).unwrap_or_default();
        let root = tree.node(tree.root()).map(|n| n.id());
        // The words say an id by the first byte of its scope: the scopes of this world are its members' and its own.
        let scopes: BTreeSet<replica::ids::Scope> = all
            .iter()
            .flat_map(|m| [m.body, m.soul, m.intent])
            .chain([activity])
            .chain(root)
            .map(|id| id.scope())
            .collect();
        let mut outside = Vec::new();
        let words = crate::closed::said_as(&why.detail, &mut |scope, n| {
            let named: Vec<Id> = scopes
                .iter()
                .filter(|s| s.0.starts_with(scope))
                .filter_map(|s| Id::new(*s, n))
                .filter(|id| tree.handle(*id).is_some())
                .collect();
            let told =
                !named.is_empty() && named.iter().all(|id| self.told_of(tree, activity, *id));
            let body = named.iter().find(|id| self.is_body(tree, **id));
            if let Some(id) = body.filter(|id| !self.member(activity, **id)) {
                outside.push(told.then_some(*id));
            }
            match (told, body) {
                (true, _) => None,
                (false, Some(_)) => Some(SOMEBODY),
                (false, None) => Some(SOMETHING),
            }
        });
        (refusal(why.name, words), outside)
    }

    /// `why`, a wait of `activity` tested against `tested`, as every one of its members may read it.
    pub(super) fn wait_told(
        &self,
        tree: &Tree,
        activity: Id,
        why: &Refusal,
        tested: Option<Tested>,
    ) -> Told {
        let (refusal, _) = self.words_told(tree, activity, why);
        self.fact_told(tree, activity, refusal, tested)
    }

    fn fact_told(
        &self,
        tree: &Tree,
        activity: Id,
        refusal: Refusal,
        tested: Option<Tested>,
    ) -> Told {
        let told = |id: Id| self.told_of(tree, activity, id);
        let (tested, somebody) = match tested {
            Some(Tested::Body(b)) if !told(b) => (None, true),
            Some(Tested::AtRest {
                thing: Some(t),
                loose,
            }) if !told(t) => (Some(Tested::AtRest { thing: None, loose }), false),
            as_it_is => (as_it_is, false),
        };
        Told {
            refusal,
            tested,
            somebody,
        }
    }

    /// Why a leave of crew `crew` waits, as its members are told it. What the refusal was tested against is what the
    /// check that gave it states; where it states none, a body outside the crew that its words name is the one in the
    /// way: a leave's own step moves nobody else.
    pub(super) fn leave_told(&self, tree: &Tree, crew: Id, why: &Refusal) -> Told {
        let arc = self.raise_waits_for(tree, crew);
        let tested = arc
            .filter(|s| s.refusal == *why)
            .and_then(|s| s.tested)
            .or_else(|| self.asm.as_ref()?.tested(crew, why));
        let (refusal, outside) = self.words_told(tree, crew, why);
        if tested.is_some() || outside.is_empty() {
            return self.fact_told(tree, crew, refusal, tested);
        }
        let seen = outside.into_iter().flatten().next();
        Told {
            refusal,
            tested: seen.map(Tested::Body),
            somebody: seen.is_none(),
        }
    }

    /// Whose leaves of crew `crew` wait, by intent: the rows kept on it, and on the build it works for.
    pub(super) fn leavers(&self, tree: &Tree, crew: Id) -> BTreeMap<Id, Id> {
        [Some(crew), steps::member_parent(tree, crew)]
            .into_iter()
            .flatten()
            .flat_map(|on| steps::leaves_kept_on(tree, on))
            .filter(|a| self.member(crew, a.body))
            .map(|a| (a.id, a.body))
            .collect()
    }

    /// The bodies whose waits were said by a leave of their own, but for leave `intent`.
    pub(super) fn said_by_others(&self, intent: Id) -> BTreeSet<Id> {
        let others = self.leave_said.iter().filter(|(id, _)| **id != intent);
        others.flat_map(|(_, s)| s.bodies.iter().copied()).collect()
    }

    /// Says wait `told` on `activity` (`souls:member-waiting`), with whose leaves wait, `leaving`.
    pub(super) fn say_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        now: Micros,
        told: &Told,
        leaving: &BTreeSet<Id>,
        (kept, summary): (bool, Option<(u64, &str)>),
    ) -> R<()> {
        let leaving = leaving.iter().map(|b| self.as_told(tree, activity, *b));
        let leaving: Vec<_> = leaving.collect();
        self.activities.next = tree.next();
        self.activities.member_wait(
            tree,
            activity,
            now,
            (&told.refusal, told.tested),
            WaitSaid {
                kept,
                summary,
                somebody: told.somebody,
                leaving: &leaving,
            },
        )
    }

    /// Says that `body`, which has left build `activity`, is walked clear of its work ([`Activities::stepping_clear`]).
    pub(super) fn say_stepping_clear(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        body: Id,
        to: (Id, Vec3, i64),
        by: (Micros, Actor, Cause),
    ) -> R<()> {
        let who = self.as_told(tree, activity, body);
        self.activities.next = tree.next();
        self.activities.stepping_clear(tree, activity, who, to, by)
    }

    /// Kept leave `intent` has ended: its crew is told that what was said of it is over, when its member is still
    /// there to be told. Another leave its word was said of waits on, and keeps that word as its own.
    pub(super) fn leave_wait_ended(
        &mut self,
        tree: &mut Tree,
        intent: Id,
        body: Option<Id>,
        now: Micros,
    ) {
        let Some(said) = self.leave_said.remove(&intent) else {
            return;
        };
        for (id, other) in self.leavers(tree, said.crew) {
            if id != intent && said.bodies.contains(&other) && !self.leave_said.contains_key(&id) {
                let bodies = BTreeSet::from([other]);
                let own = LeaveSaid {
                    bodies,
                    ..said.clone()
                };
                self.leave_said.insert(id, own);
            }
        }
        let Some(body) = body.filter(|b| self.member(said.crew, *b)) else {
            return;
        };
        let of = BTreeSet::from([body]);
        if let Err(r) = self.say_wait(tree, said.crew, now, &Told::over(), &of, (false, None)) {
            eprintln!("worldd: that a leave waits no more was not said: {r}");
        }
    }
}
