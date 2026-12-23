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

/// What is in the way of a wait, as its activity's members are told it: what the refusal was tested against, and
/// whether that is a body one of them may not see.
type Way = (Option<Tested>, bool);

/// Why a kept leave last waited, as the world said it on its crew ([`Engine::say_leave_wait`]). One word may say it of
/// several leaves of a crew: each has it as its own, so the end of one's wait is no end of another's (#9563).
#[derive(Clone, Debug)]
pub(super) struct LeaveSaid {
    pub(super) crew: Id,
    pub(super) name: &'static str,
    way: Way,
    /// Each reason it was told so far, by name.
    told: BTreeSet<&'static str>,
    /// Why its own step was last refused. None when it was only told with another's.
    refused: Option<(&'static str, Way)>,
    /// What it waits for instead, not said yet, and since when.
    since: Option<((&'static str, Way), Micros)>,
    /// Another leave of its crew waits no more: its next refusal is said, whatever it is ([`Engine::one_is_over`]).
    again: bool,
}

/// How long a leave waits for something else before that is said (#9563), µs of world time, unless it is a reason it was
/// not told before: who only walks through is gone by then, and two reasons that come and go in turn are not said in
/// turn. So a leave is told each reason once as it comes, and beside that at most one word in this time.
const SAID_AGAIN_AFTER: Micros = 3_000_000;

impl LeaveSaid {
    fn why(&self) -> (&'static str, Way) {
        (self.name, self.way)
    }

    /// Whether its wait, now for `why`, is due to be said.
    fn due(&mut self, why: (&'static str, Way), now: Micros) -> bool {
        if self.why() == why {
            self.since = None;
            return self.again;
        }
        let since = match self.since {
            Some((other, since)) if other == why => since,
            _ => now,
        };
        self.since = Some((why, since));
        self.again || !self.told.contains(why.0) || now - since >= SAID_AGAIN_AFTER
    }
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

    /// `why`, a wait of `activity`, as its members are told it. An id in the words that is nothing known here is not
    /// told either.
    fn words_told(&self, tree: &Tree, activity: Id, why: &Refusal) -> Refusal {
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
        let words = crate::closed::said_as(&why.detail, &mut |scope, n| {
            let named: Vec<Id> = scopes
                .iter()
                .filter(|s| s.0.starts_with(scope))
                .filter_map(|s| Id::new(*s, n))
                .filter(|id| tree.handle(*id).is_some())
                .collect();
            let told =
                !named.is_empty() && named.iter().all(|id| self.told_of(tree, activity, *id));
            match (told, named.iter().any(|id| self.is_body(tree, *id))) {
                (true, _) => None,
                (false, true) => Some(SOMEBODY),
                (false, false) => Some(SOMETHING),
            }
        });
        refusal(why.name, words)
    }

    /// `why`, a wait of `activity` tested against `tested`, as every one of its members may read it.
    pub(super) fn wait_told(
        &self,
        tree: &Tree,
        activity: Id,
        why: &Refusal,
        tested: Option<Tested>,
    ) -> Told {
        let (tested, somebody) = self.way_told(tree, activity, tested);
        Told {
            refusal: self.words_told(tree, activity, why),
            tested,
            somebody,
        }
    }

    /// What a wait of `activity` was tested against, as every one of its members may be told it.
    fn way_told(&self, tree: &Tree, activity: Id, tested: Option<Tested>) -> Way {
        let told = |id: Id| self.told_of(tree, activity, id);
        match tested {
            Some(Tested::Body(b)) if !told(b) => (None, true),
            Some(Tested::AtRest {
                thing: Some(t),
                loose,
            }) if !told(t) => (Some(Tested::AtRest { thing: None, loose }), false),
            as_it_is => (as_it_is, false),
        }
    }

    /// What `why`, for which a leave of crew `crew` waits, was tested against: what the check that gave it states
    /// ([`Engine::stated`]), never what its words name (#9563).
    pub(super) fn leave_tested(&self, tree: &Tree, crew: Id, why: &Refusal) -> Option<Tested> {
        let arc = self.raise_waits_for(tree, crew);
        arc.filter(|s| s.refusal == *why)
            .and_then(|s| s.tested)
            .or_else(|| self.asm.as_ref()?.tested(crew, why))
    }

    /// The refusal of a step of crew `crew`, with what it was tested against kept beside it for whoever says it.
    pub(super) fn stated(&mut self, crew: Id, why: crate::assembly::Stated) -> Refusal {
        match self.asm.as_mut() {
            Some(asm) => asm.keep_stated(crew, why),
            None => why.refusal,
        }
    }

    /// Whose leaves crew `crew` is now told wait as leave `intent` does, refused `name` over `tested`: its own, those
    /// nothing was said of yet, those told the same as it whose own step was refused for nothing else, and every one it
    /// is tried for ([`Engine::tried_for`]). None while what was said stands ([`LeaveSaid::due`]).
    pub(super) fn leaves_to_tell(
        &mut self,
        tree: &Tree,
        (crew, intent): (Id, Id),
        (name, tested): (&'static str, Option<Tested>),
        now: Micros,
    ) -> Option<BTreeSet<Id>> {
        let way = self.way_told(tree, crew, tested);
        let why = (name, way);
        let mut leavers = self.leavers(tree, crew);
        let tried = self.tried_for(tree, crew, intent);
        let asked_since = leavers.keys().any(|id| !self.leave_said.contains_key(id));
        let mut was = None;
        if let Some(own) = self.leave_said.get_mut(&intent) {
            own.refused = Some(why);
            if !own.due(why, now) && !asked_since {
                return None;
            }
            was = Some(own.why());
        }
        leavers.retain(|id, _| match self.leave_said.get(id) {
            Some(its) if !tried.contains(id) => {
                let so_far = its.refused.is_none_or(|r| r == why);
                its.crew == crew && (its.why() == why || Some(its.why()) == was && so_far)
            }
            _ => true,
        });
        for id in leavers.keys().copied().chain([intent]) {
            let own = self.leave_said.entry(id).or_insert_with(|| LeaveSaid {
                crew,
                name,
                way,
                told: BTreeSet::new(),
                refused: None,
                since: None,
                again: false,
            });
            (own.crew, own.name, own.way) = (crew, name, way);
            (own.since, own.again) = (None, false);
            own.told.insert(name);
            if tried.contains(&id) {
                own.refused = Some(why);
            }
        }
        Some(leavers.into_values().collect())
    }

    /// Leave `intent` of crew `crew` waits no more, its step gone through: whose wait that ends, its own body's and
    /// those of the leaves it was tried for ([`Engine::tried_for`]). None when nothing was said of it. What the others
    /// were told with it stands until their own step is tried.
    pub(super) fn leave_goes_on(
        &mut self,
        tree: &Tree,
        crew: Id,
        intent: Id,
    ) -> Option<BTreeSet<Id>> {
        self.leave_said.get(&intent)?;
        let tried = self.tried_for(tree, crew, intent);
        let mut over = self.leavers(tree, crew);
        over.retain(|id, _| tried.contains(id) && self.leave_said.contains_key(id));
        self.leave_said.retain(|id, _| !tried.contains(id));
        self.one_is_over(crew);
        Some(over.into_values().collect())
    }

    /// It is said that a leave of crew `crew` waits no more. A client that keeps one wait for a crew drops it then, so
    /// the next refusal of each other leave of the crew is said, though it was told that before.
    fn one_is_over(&mut self, crew: Id) {
        for its in self.leave_said.values_mut().filter(|s| s.crew == crew) {
            its.again = true;
        }
    }

    /// The leaves of crew `crew`'s members that wait: the rows kept on it, and on the build it works for.
    fn leaves_kept(&self, tree: &Tree, crew: Id) -> impl Iterator<Item = Act> {
        [Some(crew), steps::member_parent(tree, crew)]
            .into_iter()
            .flatten()
            .flat_map(|on| steps::leaves_kept_on(tree, on))
            .filter(move |a| self.member(crew, a.body))
    }

    /// Whose leaves of crew `crew` wait, by intent.
    pub(super) fn leavers(&self, tree: &Tree, crew: Id) -> BTreeMap<Id, Id> {
        self.leaves_kept(tree, crew)
            .map(|a| (a.id, a.body))
            .collect()
    }

    /// The leaves that leave `intent` of crew `crew` is tried for. Of those that wait on the load the crew carries for
    /// a joined build one is tried for all ([`Engine::rest_before_leave`]); any other is tried for itself alone.
    fn tried_for(&self, tree: &Tree, crew: Id, intent: Id) -> BTreeSet<Id> {
        let of_all: BTreeSet<Id> = self
            .leaves_kept(tree, crew)
            .filter(|a| self.required_leave(tree, crew, a))
            .map(|a| a.id)
            .collect();
        if of_all.contains(&intent) {
            of_all
        } else {
            BTreeSet::from([intent])
        }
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
    /// there to be told. Another leave its word was said of too waits on, and is told so ([`Engine::one_is_over`]).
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
        let Some(body) = body.filter(|b| self.member(said.crew, *b)) else {
            return;
        };
        let of = BTreeSet::from([body]);
        if let Err(r) = self.say_wait(tree, said.crew, now, &Told::over(), &of, (false, None)) {
            eprintln!("worldd: that a leave waits no more was not said: {r}");
        }
        self.one_is_over(said.crew);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> Id {
        Id::new(replica::ids::Scope([7; 16]), n).unwrap()
    }

    /// Why a leave waits: refused `name`, body `n` in the way.
    fn why(name: &'static str, n: u64) -> (&'static str, Way) {
        (name, (Some(Tested::Body(id(n))), false))
    }

    /// The tenths of a second out of `of` at which `said` is due, said each time it is.
    fn said_at(
        said: &mut LeaveSaid,
        of: std::ops::Range<i64>,
        at: impl Fn(i64) -> (&'static str, Way),
    ) -> Vec<i64> {
        let due = |t: &i64| {
            let now = at(*t);
            let due = said.due(now, t * 100_000);
            if due {
                ((said.name, said.way), said.since) = (now, None);
                said.told.insert(now.0);
            }
            due
        };
        of.filter(due).collect()
    }

    /// #9563: a body the words of a refusal name is in the way only when the check that gave it says so.
    #[test]
    fn a_body_named_in_the_words_is_not_taken_for_the_one_in_the_way() {
        let (e, tree, c, act) = super::super::turning::support_tests::fixture(None, 400_000);
        let crew = act.target.unwrap();
        let mut others = c.ids().filter(|b| !e.member(crew, *b));
        let other = others.next().expect("SETUP: one outside the crew");
        let why = refusal("a.blocked", format!("next: ask {}", show(other)));
        let tested = e.leave_tested(&tree, crew, &why);
        let told = e.wait_told(&tree, crew, &why, tested);
        assert_eq!(told, Told::plain(why), "it is named, and nothing more");
    }

    /// #9563: a leave's wait is said again for another body that stays in the way, not for those who walk through, and
    /// two reasons that come and go in turn are not said in turn.
    #[test]
    fn a_leaves_wait_is_said_again_for_one_who_stays_and_not_for_a_crowd_passing_by() {
        let mut said = LeaveSaid {
            crew: id(1),
            name: "a.blocked",
            way: why("", 2).1,
            told: BTreeSet::from(["a.blocked"]),
            refused: None,
            since: None,
            again: false,
        };
        let none: Vec<i64> = Vec::new();
        // One after another for ten minutes, each two seconds in the way, the first one still there between them.
        let crowd = |t: i64| why("a.blocked", if t % 40 < 20 { 2 } else { 3 + t as u64 / 40 });
        assert_eq!(said_at(&mut said, 0..6_000, crowd), none, "a crowd");
        let closer = |t: i64| why("a.blocked", 3 + t as u64 / 20);
        assert_eq!(said_at(&mut said, 6_000..6_100, closer), none, "no gap");
        let stays = said_at(&mut said, 6_100..6_300, |_| why("a.blocked", 9));
        assert_eq!(stays, [6_130], "one that stays, once");
        // Another reason at once, the first time; then the two in turn, for ten minutes.
        let turns = |t: i64| why(["a.blocked", "b.blocked"][t as usize % 2], 9);
        assert_eq!(said_at(&mut said, 6_301..12_300, turns), [6_301], "in turn");
        let back = said_at(&mut said, 12_300..12_400, |_| why("a.blocked", 9));
        assert_eq!(back, [12_330], "back to the first, once it stands");
    }
}
