//! Places passed over: why, for how long, and when they are asked again.

use super::*;

/// Why a crew that carries its part cannot go on (#8717): each cause is counted with its own length. A carrier that
/// never comes to its place is not counted here (#8776).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stall {
    /// Its put is refused for what is at rest and cannot be carried away (part 1b).
    AtRest,
    /// For a thing at rest that can be carried away (part 2): somebody may take it, so it is waited for longer.
    Loose,
    /// For a body in the way (part 2): it may walk off, so it is waited for longer.
    Body,
    /// A shorter wait carried over from a Follow applies to this blocker alone.
    PutBody(Id),
    /// For a reason that states neither. What would clear it is not known, so it is waited for as long as a body is.
    Unstated,
}

/// How long a crew's put may be refused for what is at rest and cannot be carried away before the world sets its
/// part down and passes the place over, µs of world time.
pub(crate) const STALLED_AT_REST: Micros = 10_000_000;

/// #8717 part 2: how long a crew's put may be refused for a body in the way, or a thing that can be carried away,
/// before the world sets its part down and passes the place over, µs of world time: long enough for the body to walk
/// off or a Soul to take the thing. A refusal that states no fact is given the same time ([`Stall::of`]).
pub(crate) const STALLED_CLEARABLE: Micros = 60_000_000;

/// How many points at which a carrier would be shut in are kept for one place (#11574): the oldest goes first.
const SHUT_IN_KEPT: usize = 8;

/// #8717: how long a place is passed over when its reason names nothing whose move would have it tried again, µs of
/// world time.
pub(super) const TRIED_AGAIN_AFTER: Micros = 60_000_000;

/// #9142: how long a place with no way to it is passed over once it has been tried again `rounds` times for the time
/// that had passed and nothing else, in minutes: twice as long each time, half an hour at the most.
pub(crate) fn minutes_after(rounds: u32) -> i64 {
    (1_i64 << rounds.min(5)).min(30)
}

impl Stall {
    /// The cause a put's refusal is counted under, with its length, from what it was tested against (#8717). Every
    /// refusal is counted, so no crew whose put is refused holds its part for good.
    pub(crate) fn of(tested: Option<Tested>) -> (Stall, Micros) {
        match tested {
            Some(Tested::AtRest { loose: false, .. }) => (Stall::AtRest, STALLED_AT_REST),
            Some(Tested::AtRest { loose: true, .. }) => (Stall::Loose, STALLED_CLEARABLE),
            Some(Tested::Body(body)) => (Stall::PutBody(body), STALLED_CLEARABLE),
            Some(Tested::Members { .. }) | None => (Stall::Unstated, STALLED_CLEARABLE),
        }
    }
}

/// A crew that cannot go on (#8717): why, since when (a tick's start), and how long that may last.
pub(super) struct Stalled {
    pub(super) cause: Stall,
    pub(super) since: Micros,
    pub(super) bound: Micros,
    /// Since when it is refused for whatever cause, its part no nearer its place: at most [`STALLED_CLEARABLE`].
    pub(super) refused: Micros,
    /// Its put was let begin after its time was up: the last one asked.
    pub(super) last: bool,
    /// Why that last put was turned back, and where the body it names stood then: it is not asked again.
    pub(super) given_up: Option<(Stated, Option<Vec3>)>,
}

impl Stalled {
    pub(super) fn new(cause: Stall, bound: Micros, now: Micros) -> Self {
        Self {
            cause,
            since: now,
            bound,
            refused: now,
            last: false,
            given_up: None,
        }
    }

    /// Whether its time is up: its cause's, or the one limit over all causes, so causes that take turns end too.
    pub(super) fn up(&self, now: Micros) -> bool {
        now - self.since >= self.bound || now - self.refused >= STALLED_CLEARABLE
    }
}

/// The crews that cannot go on, and the least distance each crew's part has been from its place since the crew took
/// it, µm on the plan: never reset while the crew is.
#[derive(Default)]
pub(super) struct Stalls {
    pub(super) stalled: BTreeMap<Id, Stalled>,
    pub(super) least: BTreeMap<Id, i64>,
}

impl Stalls {
    /// [`Assembly::stalls`].
    pub(super) fn refused(
        &mut self,
        activity: Id,
        now: Micros,
        cause: (Stall, Micros),
        distance: i64,
        nearer: i64,
    ) -> bool {
        let least = self.least.entry(activity).or_insert(i64::MAX);
        let came_nearer = *least != i64::MAX && distance < least.saturating_sub(nearer);
        *least = (*least).min(distance);
        if came_nearer {
            self.stalled.remove(&activity);
        }
        self.counted(activity, now, cause)
    }

    /// One refusal for `cause`, whether the put was refused as asked or turned back: another cause starts its own time
    /// again and never the limit over all of them. Whether the time is up.
    fn counted(&mut self, activity: Id, now: Micros, (cause, bound): (Stall, Micros)) -> bool {
        let s = self
            .stalled
            .entry(activity)
            .or_insert_with(|| Stalled::new(cause, bound, now));
        if s.cause != cause {
            (s.cause, s.since, s.bound) = (cause, now, bound);
        }
        s.up(now)
    }

    /// [`Assembly::let_begin`].
    pub(super) fn let_begin(&mut self, activity: Id, now: Micros) {
        if let Some(s) = self.stalled.get_mut(&activity) {
            s.last = s.up(now);
        }
    }

    /// [`Assembly::turned_back`].
    pub(super) fn turned_back(
        &mut self,
        activity: Id,
        now: Micros,
        why: Stated,
        stood: Option<Vec3>,
    ) {
        let up = self.counted(activity, now, Stall::of(why.tested));
        if let Some(s) = self.stalled.get_mut(&activity) {
            if s.last && up {
                s.given_up = Some((why, stood));
            }
            s.last = false;
        }
    }

    /// [`Assembly::given_up`].
    pub(super) fn given_up(&self, activity: Id) -> Option<(Stated, Option<Vec3>)> {
        self.stalled.get(&activity)?.given_up.clone()
    }

    /// [`Assembly::ask_again`]: its time stays up, so the next put let begin is again the last one asked.
    pub(super) fn ask_again(&mut self, activity: Id) {
        if let Some(s) = self.stalled.get_mut(&activity) {
            s.given_up = None;
        }
    }

    pub(super) fn ended(&mut self, activity: Id) {
        self.stalled.remove(&activity);
        self.least.remove(&activity);
    }
}

impl Assembly {
    /// Crew `activity`, carrying its part `distance` µm on the plan from its place, was refused its put at `now` for
    /// `cause` with how long that may last. Whether its time is up (#8717): the cause's own, or a minute over all
    /// causes. The cause's time starts with it and starts again with another cause; both start again when the part is
    /// nearer its place than it has ever been in this crew's hands by more than `nearer`. Another refusal of the same
    /// cause starts neither again, and a pass on which no put is asked does not come here.
    pub(crate) fn stalls(
        &mut self,
        activity: Id,
        now: Micros,
        cause: (Stall, Micros),
        distance: i64,
        nearer: i64,
    ) -> bool {
        self.stalls.refused(activity, now, cause, distance, nearer)
    }

    /// Crew `activity`'s put was let begin at `now` (#8717): once its time is up, that is the last one asked. It ends no
    /// count: one turned back each time is never seated.
    pub(crate) fn let_begin(&mut self, activity: Id, now: Micros) {
        self.settled(activity);
        self.stalls.let_begin(activity, now);
    }

    /// Crew `activity`'s put was let begin and turned back at `now` (#8717), for `why`: on its way in, or as the map
    /// with the part in its place was made. Counted with the puts refused as asked ([`Assembly::stalls`]). `body_at`:
    /// where a body stands now.
    pub(crate) fn turned_back(
        &mut self,
        activity: Id,
        now: Micros,
        why: Refusal,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
    ) {
        let tested = self.tested(activity, &why);
        let stood = match tested {
            Some(Tested::Body(body)) => body_at(body),
            _ => None,
        };
        let why = Stated {
            refusal: why,
            tested,
        };
        self.stalls.turned_back(activity, now, why, stood);
    }

    /// The seating of crew `activity`'s part is refused at its commit for `body`, who stands at `at` and would have had
    /// no way out from there (#11574): the refusal that says so. For one of its own carriers the crew's next put ends
    /// nobody there. What it searched for ends too: that answer may be the same way.
    pub(crate) fn would_shut_in(
        &mut self,
        tree: &Tree,
        activity: Id,
        (body, at): (Id, Option<Vec3>),
        now: Micros,
    ) -> Option<Refusal> {
        let s = self.committing.get(&activity)?;
        let refusal = shuts_in(body, &show(s.part));
        let goal = s.target.to;
        if let (true, Some(at), Some(slot)) = (s.carries(body), at, goal.slot) {
            self.learn_shut_in(tree, activity, (goal.node, slot), (at, now));
        }
        let tested = Some(Tested::Body(body));
        Some(self.keep_stated(activity, Stated { refusal, tested }))
    }

    fn learn_shut_in(
        &mut self,
        tree: &Tree,
        activity: Id,
        (plan, slot): (Id, u64),
        (at, now): (Vec3, Micros),
    ) {
        let held = filled(tree, plan);
        // What no longer counts anywhere goes, so that nothing is kept of a plan that is done.
        self.shut_in
            .retain(|_, k| !shut_since(&k.1, now).is_empty());
        let known = self.shut_in.entry((plan, slot)).or_default();
        if known.0 != held {
            *known = (held, Vec::new());
        }
        known.1.retain(|(p, _)| *p != at);
        known.1.push((at, now));
        if known.1.len() > SHUT_IN_KEPT {
            known.1.remove(0);
        }
        self.searches.remove(&activity);
        self.feeds.remove(&activity);
        self.kept.remove(&activity);
    }

    /// Why crew `activity`'s last put was turned back, and where the body it names stood then, once its time is up: it
    /// is not asked again.
    pub(crate) fn given_up(&self, activity: Id) -> Option<(Stated, Option<Vec3>)> {
        self.stalls.given_up(activity)
    }

    /// Crew `activity`'s set-down was refused, so it still holds its part: a put given up is asked again.
    pub(crate) fn ask_again(&mut self, activity: Id) {
        self.stalls.ask_again(activity);
    }

    /// Crew `activity` is counted no more: its carry is broken off, and that sets the part down.
    pub(crate) fn unstalled(&mut self, activity: Id) {
        self.stalls.stalled.remove(&activity);
    }

    /// Whether crew `activity` holds its part refused its place, and the body that it is refused for, when it is one.
    pub(crate) fn put_refused(&self, activity: Id) -> Option<Option<Id>> {
        let stalled = self.stalls.stalled.get(&activity)?;
        Some(match stalled.cause {
            Stall::PutBody(body) => Some(body),
            _ => None,
        })
    }

    /// A voluntary departure on the timeout tick must see the
    /// same decision as the build, without starting a second count.
    pub(crate) fn lift_due(&self, crew: Id, pickup: Micros, now: Micros) -> bool {
        self.stalls
            .stalled
            .get(&crew)
            .is_some_and(|s| s.refused >= pickup && s.up(now))
    }

    /// Place `slot` of `plan` is passed over (#8717 part 1b): `reason` was its crew's refusal when the world set its
    /// part down, `joins` the build's members then. What the build says of it from now on is returned: it names what
    /// would have it tried again.
    /// `stood`: where the body the reason names stood at that refusal (#8717 part 2), as the body controller has it.
    /// None for one of the build's own members: the world itself walks one with empty hands out of the way
    /// where it can, and nothing sends another anywhere, so its move is not waited for. With no thing it is tried
    /// again [`TRIED_AGAIN_AFTER`] `now` at the latest.
    pub(crate) fn skip(
        &mut self,
        tree: &Tree,
        place: (Id, u64),
        reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        stood: Option<Vec3>,
        now: Micros,
    ) -> Refusal {
        // A thing where the part goes stops every put there until it is moved. #11020: the build itself never is, so what
        // stands in it is looked at again a minute on: from elsewhere, or with others, there may be a way.
        let timed = match reason.tested {
            Some(Tested::AtRest { thing: Some(t), .. }) => t == place.0,
            _ => true,
        };
        let none = (&[][..], Vec::new());
        self.skip_until(tree, place, reason, joins, stood, (now, timed), none)
    }

    /// As [`Assembly::skip`], where all of `watch` lies in the way (#6503), each with where it lay when that was read:
    /// moving any one of them may do, also between then and now, so each is waited for. `named`: those the build says it
    /// waits for, one of them the one `reason` names; with none it is tried again after a minute too. `tried`: the
    /// part that was brought there, where another that would do for the place is among what lies in the way: the place
    /// stays open to that one, for nobody else may be there to take it away ([`Assembly::no_way`]).
    pub(crate) fn skip_lying(
        &mut self,
        tree: &Tree,
        place: (Id, u64),
        reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        (named, watch, tried): (&[Id], Watched, Option<Id>),
        now: Micros,
    ) -> Refusal {
        let when = (now, named.is_empty());
        // Those brought there before for the same count too: each is tried once, not in turns for good.
        let before = self.no_way(place.0, place.1).cloned().unwrap_or_default();
        let mut amid = (self.skipped.get(&place)).map_or_else(Vec::new, |s| s.amid.clone());
        amid.extend(tried.iter().flat_map(|p| watch.iter().map(|w| (*p, w.0))));
        let said = self.skip_until(tree, place, reason, joins, None, when, (named, watch));
        if let Some(part) = tried
            && let Some(s) = self.skipped.get_mut(&place)
        {
            s.no_way = before;
            s.no_way.insert(part);
            s.amid = amid;
        }
        said
    }

    /// A timed pass expires after one minute even if its named obstacle remains. Where that is what is being built, each such
    /// wait that changed nothing is longer than the last ([`minutes_after`], #9242), and another part in it ends it.
    #[allow(clippy::too_many_arguments)]
    fn skip_until(
        &mut self,
        tree: &Tree,
        (plan, slot): (Id, u64),
        mut reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        stood: Option<Vec3>,
        (now, timed): (Micros, bool),
        (named, also): (&[Id], Watched),
    ) -> Refusal {
        reason.tested = as_it_stands(tree, plan, reason.tested);
        let thing = match reason.tested {
            Some(Tested::AtRest { thing: Some(t), .. }) => {
                let read = also.iter().find(|w| w.0 == t);
                Some((t, read.map_or_else(|| rested(tree, t), |w| w.1)))
            }
            _ => None,
        };
        // #8717 part 2: a body in the way is kept with where it stood: the place is tried again once it has moved.
        let stood = match reason.tested {
            Some(Tested::Body(body)) => stood.map(|at| (body, at)),
            _ => None,
        };
        // Moving any one of the things there may do: with one among them that is carried, somebody may carry it off.
        let known = stands_fixed(reason.tested) && !also.iter().any(|w| may_go(tree, plan, w.0));
        let fixed = known && !rides_slot(tree, thing.map(|t| t.0));
        let own = (thing.filter(|t| is_of(tree, t.0, plan))).map(|_| filled(tree, plan));
        let rounds = self.rounds.get(&(plan, slot)).copied().unwrap_or(0);
        let wait = own.map_or(1, |_| minutes_after(rounds));
        let until = match (thing, stood) {
            // Nobody is asked to move a part that is in its place there.
            (Some(_), _) if !timed && own.is_some() && also.is_empty() => {
                "another place is filled or emptied or a member joins".to_owned()
            }
            // The assembly itself is not waited for to be moved: it is what is being built.
            (Some((t, _)), _) if timed && t != plan => format!(
                "{} is moved, a minute has passed or a member joins",
                show(t)
            ),
            (Some(_), _) if !timed && named.len() > 1 => {
                let all: Vec<_> = named.iter().map(|t| show(*t)).collect();
                format!("one of {} is moved or a member joins", all.join(", "))
            }
            // (what lies in the way says itself who can do what about it)
            (Some((t, _)), _) if !timed && fixed && also.is_empty() => {
                format!("{} is moved ({CREATOR_CAN}) or a member joins", show(t))
            }
            (Some((t, _)), _) if !timed => format!("{} is moved or a member joins", show(t)),
            (None, Some((body, _))) => format!(
                "{} has moved, a minute has passed or a member joins",
                show(body)
            ),
            _ if wait > 1 => format!("{wait} minutes have passed or a member joins"),
            _ => "a minute has passed or a member joins".to_owned(),
        };
        // A minute says that the place is worth another try, whether or not a body named has moved (#9185): it may
        // sleep where it stands.
        let again = timed.then(|| now + wait * TRIED_AGAIN_AFTER);
        let stands = (!timed && known).then(|| {
            let all = also.iter().map(|w| w.0).chain(thing.map(|t| t.0));
            let all: std::collections::BTreeSet<Id> = all.collect();
            Stands::new(tree, all, rounds, now)
        });
        let said = Stated {
            refusal: Refusal {
                name: reason.refusal.name,
                detail: format!(
                    "place {slot} is passed over until {until}: {}",
                    reason.refusal.detail
                ),
            },
            tested: reason.tested,
        };
        let refusal = said.refusal.clone();
        self.skipped.insert(
            (plan, slot),
            Skipped {
                floor: None,
                said,
                thing,
                also,
                joins,
                stood,
                again,
                filled: None,
                about: None,
                lifted: false,
                stepped: false,
                no_way: std::collections::BTreeSet::new(),
                amid: Vec::new(),
                stays: false,
                alone: false,
                had: std::collections::BTreeSet::new(),
                stands,
                own,
            },
        );
        refusal
    }

    /// Place `slot` of `plan` is passed over as [`Assembly::skip`] does it, its crew having no way there with its part
    /// (#6034), `reason` saying why. It is tried again once the thing named is moved, the body named (one that stands
    /// holding something, at `stood`) has moved, something else `about` its way has, another place of the plan is filled
    /// or emptied, or a member has joined; not for the time that has passed, so nobody lifts the part again for a way that
    /// is as closed as it was. A reason tested against nothing (ways were found, and walks of them held up) is no proof
    /// that the way is closed: its place is tried again a minute on too. So is one that other places wait for (#9142):
    /// no other is filled meanwhile, and the build would stand for good; and one that is passed over because its crew got
    /// no further, whatever it was ([`About::timed`]). With nothing changed since, each such wait is longer than the last
    /// ([`minutes_after`]). #9242: none of these goes by the time where all that is in the way is known and nobody can carry
    /// it: that is looked at ([`Stands`]), and no part is lifted against it again. It is known too where nothing is named,
    /// but the search tried all there is to try and nothing about the way can move ([`About::stands_fixed`]).
    pub(crate) fn skip_no_way(
        &mut self,
        tree: &Tree,
        (plan, slot): (Id, u64),
        mut reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        stood: Option<Vec3>,
        about: About,
    ) -> Refusal {
        reason.tested = as_it_stands(tree, plan, reason.tested);
        let (thing, stood) = match reason.tested {
            Some(Tested::AtRest { thing, .. }) => (thing.map(|t| (t, rested(tree, t))), None),
            Some(Tested::Body(body)) => (None, stood.map(|at| (body, at))),
            Some(Tested::Members { .. }) | None => (None, None),
        };
        // A place that waits for more members (`Tested::Members`, #10180) is refused as it is chosen and is not passed
        // over, so it is not met here; if one were, a join would have it tried again.
        // What is being built may be passed from elsewhere, or with others (#11020).
        let named = stands_fixed(reason.tested) && thing.is_none_or(|t| t.0 != plan);
        let unnamed = Tested::AtRest {
            thing: None,
            loose: false,
        };
        // (a search that was cut short says `carry-unproven`)
        let all_tried =
            reason.tested == Some(unnamed) && reason.refusal.name == "carry-load-blocked";
        let fixed = named || (all_tried && about.stands_fixed(tree));
        let timed = !fixed && (reason.tested.is_none() || about.awaited || about.timed);
        let wait = minutes_after(self.rounds.get(&(plan, slot)).copied().unwrap_or(0));
        let again = timed.then_some(about.since + wait * TRIED_AGAIN_AFTER);
        let mut until = match (thing, stood) {
            // Nobody is asked to move what is being built, or a part that is in its place there.
            (Some((t, _)), _) if is_of(tree, t, plan) => String::new(),
            (Some((t, _)), _) if fixed && !rides_slot(tree, Some(t)) => {
                format!("{} is moved ({CREATOR_CAN}), ", show(t))
            }
            (Some((t, _)), _) => format!("{} is moved, ", show(t)),
            (None, Some((body, _))) => format!("{} has moved, ", show(body)),
            (None, None) => String::new(),
        };
        if timed && wait == 1 {
            until.push_str("a minute has passed, ");
        } else if timed {
            until.push_str(&format!("{wait} minutes have passed, "));
        }
        let others = match about.awaited {
            true => "; other places wait for it",
            false => "",
        };
        let stands = fixed.then(|| {
            let all = about.things.keys().copied().chain(thing.map(|t| t.0));
            let all: std::collections::BTreeSet<Id> = all.collect();
            let rounds = self.rounds.get(&(plan, slot)).copied().unwrap_or(0);
            Stands::new(tree, all, rounds, about.since)
        });
        let refusal = Refusal {
            name: reason.refusal.name,
            detail: format!(
                "place {slot} is passed over until {until}something about its way has moved, another place is filled or emptied, or a member joins{others}: {}",
                reason.refusal.detail
            ),
        };
        let said = Stated {
            refusal: refusal.clone(),
            tested: reason.tested,
        };
        let skipped = Skipped {
            floor: None,
            said,
            thing,
            also: Vec::new(),
            joins,
            stood,
            again,
            filled: Some(filled(tree, plan)),
            no_way: (self.no_way(plan, slot).into_iter().flatten())
                .chain(&about.ours)
                .copied()
                .collect(),
            amid: Vec::new(),
            about: Some(about),
            lifted: false,
            stepped: false,
            stays: false,
            alone: false,
            had: std::collections::BTreeSet::new(),
            stands,
            own: None,
        };
        self.skipped.insert((plan, slot), skipped);
        refusal
    }

    /// #9202. Count the world's set-down on the way by empty place, across crews. Other stock or a
    /// different approach may work, so try again in a minute even if the obstruction stays put. Not if
    /// nobody can carry that (#9242): then its next lift waits for a change of it, as everywhere else.
    pub(crate) fn fell_short(
        &mut self,
        tree: &Tree,
        place: (Id, u64),
        (why, met): (&'static str, Option<Id>),
        joins: std::collections::BTreeSet<Id>,
        now: Micros,
    ) -> Option<Stated> {
        let times = self.set_downs.entry(place).or_default();
        *times = times.saturating_add(1);
        if *times < 2 {
            return None;
        }
        let words = met.map_or_else(String::new, |t| format!(": it met {}", show(t)));
        let detail =
            format!("a part was lifted for it {times} times and set down on the way{words}");
        let boxes = met.and_then(|t| {
            sim::ground::scene::solids_under(tree, tree.handle(t)?, tree.root()).ok()
        });
        let boxes = boxes.unwrap_or_default();
        let loose = boxes.iter().any(|s| s.loose);
        let reason = Stated {
            refusal: refusal(why, detail),
            tested: met.map(|t| Tested::AtRest {
                thing: Some(t),
                loose,
            }),
        };
        // What is being built may be passed from elsewhere, or with others (#11020).
        let known = !boxes.is_empty() && stands_fixed(as_it_stands(tree, place.0, reason.tested));
        let timed = !known || met == Some(place.0);
        let none = (&[][..], Vec::new());
        self.skip_until(tree, place, reason, joins, None, (now, timed), none);
        self.skipped(place.0, place.1).cloned()
    }

    /// `place`, just passed over for a time ([`Assembly::skip`]), is for `minutes` of them (#9142): what the build says
    /// then. None where it is one minute, or no time is waited for, or that is counted otherwise.
    pub(crate) fn passed_for(
        &mut self,
        place: (Id, u64),
        minutes: i64,
        now: Micros,
    ) -> Option<Refusal> {
        let s = (self.skipped.get_mut(&place)).filter(|s| minutes > 1 && s.filled.is_none())?;
        let (again, later) = (s.again.as_mut()?, now + minutes * TRIED_AGAIN_AFTER);
        if *again >= later {
            return None;
        }
        *again = later;
        s.says_minutes(minutes);
        Some(s.said.refusal.clone())
    }

    /// #11082: `body` said that it stays where it stands. Each place of `plan` that is passed over for it is still tried
    /// again on the clock, for there may be another way in, but with nothing changed since each such wait is longer than the
    /// last ([`minutes_after`]): nobody lifts the same part every minute for as long as somebody stands there.
    pub(crate) fn passed_for_one_who_stays(&mut self, plan: Id, body: Id) {
        let rounds = &self.rounds;
        let of = self.skipped.range_mut((plan, 0)..=(plan, u64::MAX));
        for (place, s) in of.filter(|(_, s)| !s.stays && s.stood.is_some_and(|(b, _)| b == body)) {
            s.stays = true;
            let minutes = minutes_after(rounds.get(place).copied().unwrap_or(0));
            if let Some(at) = s
                .again
                .as_mut()
                .filter(|_| minutes > 1 && s.filled.is_none())
            {
                *at += (minutes - 1) * TRIED_AGAIN_AFTER;
                s.says_minutes(minutes);
            }
        }
    }

    /// #9242: whether a place of `plan` is passed over with no time after which it is tried again, and none is for want of
    /// anything else to go on with. One that only something nobody can carry is in the way of has none ([`Stands`]).
    pub(crate) fn has_untimed(&self, plan: Id) -> bool {
        let mut of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        of.clone().all(|(_, s)| !s.alone)
            && of.any(|(_, s)| s.again.is_none() && s.stands.is_none())
    }

    /// #9242: a build of `plan` has nothing to go on with but `open` places. Where it passes some of them over until
    /// something changes and none of those is on this clock yet, one is from `now` on, the one that was so the fewest
    /// times: a minute on, and each time that changed nothing longer ([`minutes_after`]). Nobody else may ever be there to
    /// move what is waited for. Not one that only something nobody can carry is in the way of: the same part would be
    /// lifted against the same wall every few minutes. What that place says then.
    pub(crate) fn goes_by_time(
        &mut self,
        plan: Id,
        open: &std::collections::BTreeSet<u64>,
        now: Micros,
    ) -> Option<Refusal> {
        let of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        // One that is timed for a reason of its own, somebody who stands there, says nothing of the others.
        if of.clone().any(|(_, s)| s.alone) {
            return None;
        }
        let untimed = |s: &Skipped| s.again.is_none() && s.stands.is_none();
        let of = of.filter(|((_, slot), s)| open.contains(slot) && untimed(s));
        let round = |place: &(Id, u64)| self.rounds.get(place).copied().unwrap_or(0);
        let (rounds, place) = of.map(|(place, _)| (round(place), *place)).min()?;
        let minutes = minutes_after(rounds);
        let s = self.skipped.get_mut(&place)?;
        s.again = Some(now + minutes * TRIED_AGAIN_AFTER);
        s.alone = true;
        let said = &mut s.said.refusal.detail;
        *said = said.replacen(
            "a member joins",
            "a member joins, or a minute has passed",
            1,
        );
        if minutes > 1 {
            s.says_minutes(minutes);
        }
        Some(s.said.refusal.clone())
    }

    /// For which body place `slot` of `plan` is passed over, where it is for one.
    pub(crate) fn passed_over_for(&self, plan: Id, slot: u64) -> Option<Id> {
        self.skipped.get(&(plan, slot))?.stood.map(|(body, _)| body)
    }

    /// Place `slot` of `plan` is passed over no more: others than those who had no way there go now (#9142). Whether it
    /// was.
    pub(crate) fn others_go(&mut self, plan: Id, slot: u64) -> bool {
        self.skipped.remove(&(plan, slot)).is_some()
    }

    /// What the build says of place `slot` of `plan` while it is passed over.
    pub(crate) fn skipped(&self, plan: Id, slot: u64) -> Option<&Stated> {
        self.skipped.get(&(plan, slot)).map(|s| &s.said)
    }

    /// [`Assembly::skipped`] for a crew whose part is `part`: a place passed over because there was no way to it with
    /// others is open to this one (#9142).
    pub(crate) fn skipped_with(&self, plan: Id, slot: u64, part: Id) -> Option<&Stated> {
        self.skipped(plan, slot)
            .filter(|_| self.no_way(plan, slot).is_none_or(|n| n.contains(&part)))
    }

    /// The parts there was no way with to place `slot` of `plan`, while it is passed over for that.
    pub(crate) fn no_way(&self, plan: Id, slot: u64) -> Option<&std::collections::BTreeSet<Id>> {
        let skipped = self.skipped.get(&(plan, slot))?;
        Some(&skipped.no_way).filter(|n| !n.is_empty())
    }

    /// #9242: whether place `slot` of `plan` is passed over for want of a way there, and what shuts it is nothing that is
    /// known to walk off or be carried off: from another side, with another part like it, there may be a way.
    pub(crate) fn stays_shut(&self, plan: Id, slot: u64) -> bool {
        (self.skipped.get(&(plan, slot))).is_some_and(|s| {
            s.filled.is_some() && matches!(s.said.tested, Some(Tested::AtRest { loose: false, .. }))
        })
    }

    /// Whether what kept a crew from place `slot` of `plan` is gone from there now, by the build's own doing alone
    /// (#9142): the place stays passed over while another is open, and is tried again when none is.
    pub(crate) fn stepped(&self, plan: Id, slot: u64) -> bool {
        (self.skipped.get(&(plan, slot))).is_some_and(|s| s.stepped)
    }

    /// A crew is on its way to `part` for place `slot` of `plan`: one tried again for want of another is passed over no
    /// more. One still open to that part alone is kept, with the parts there was no way with, until that one is tried: its
    /// minute begins anew `now`.
    pub(crate) fn taken_up(&mut self, plan: Id, slot: u64, part: Id, now: Micros) {
        if self.skipped_with(plan, slot, part).is_none() {
            if let Some(s) = self.skipped.get_mut(&(plan, slot)) {
                s.again = s.again.map(|at| at.max(now + TRIED_AGAIN_AFTER));
            }
        } else if self.stepped(plan, slot) {
            self.skipped.remove(&(plan, slot));
            eprintln!(
                "worldd: member.place-tried-again: place {slot} of {} is passed over no more: no other place is open",
                show(plan)
            );
        }
    }

    /// Pair the current pass with the stock the worker actually stood on.
    pub(crate) fn keep_floor(&mut self, tree: &Tree, place: (Id, u64), parent: Id, stock: Id) {
        if let Some(skip) = self.skipped.get_mut(&place) {
            skip.floor = rested(tree, stock).map(|pose| (parent, stock, pose));
        }
    }

    /// A changed load, build or set of joins does not transfer this observation.
    pub(crate) fn occupied_floors<'a>(
        &'a self,
        tree: &'a Tree,
        parent: Id,
        plan: Id,
        members: &'a [replica::activity::Member],
    ) -> impl Iterator<Item = (u64, Id, Id, Micros)> + 'a {
        self.skipped
            .range((plan, 0)..=(plan, u64::MAX))
            .filter_map(move |(&(_, slot), skip)| {
                let (build, stock, pose) = skip.floor?;
                let (body, _) = skip.stood?;
                (build == parent
                    && skip.joins.len() == members.len()
                    && members.iter().all(|m| skip.joins.contains(&m.intent))
                    && rested(tree, stock) == Some(pose))
                .then_some((slot, stock, body, skip.again?))
            })
    }

    /// What a passed-over place's reason was tested against, read with exactly the refusal the build says of it.
    pub(crate) fn skipped_for(&self, plan: Id, refusal: &Refusal) -> Option<(u64, &Stated)> {
        self.skipped
            .range((plan, 0)..=(plan, u64::MAX))
            .find(|(_, s)| &s.said.refusal == refusal)
            .map(|(&(_, slot), s)| (slot, &s.said))
    }

    /// Whether `said` is why a place of `plan` is passed over, with a fact, whatever the build adds to it of whom it asked.
    pub(crate) fn skipped_says(&self, plan: Id, said: &Refusal) -> bool {
        let so = |s: &Skipped| {
            let why = &s.said.refusal;
            why.name == said.name && said.detail.starts_with(&why.detail) && s.said.tested.is_some()
        };
        let mut of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        of.any(|(_, s)| so(s))
    }

    /// Whether a place of `plan` is passed over for `body` standing in the way.
    pub(crate) fn skipped_for_body(&self, plan: Id, body: Id) -> bool {
        let mut of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        of.any(|(_, s)| s.said.tested == Some(Tested::Body(body)))
    }

    pub(crate) fn skipped_fact(&self, plan: Id, refusal: &Refusal) -> Option<Tested> {
        self.skipped_for(plan, refusal)?.1.tested
    }

    /// The count belongs to one uninterrupted vacancy. Check at commit, including
    /// when an edit fills a place and another empties it before any crew looks again.
    pub(crate) fn reset_filled(&mut self, tree: &Tree) {
        self.set_downs.retain(|&(p, slot), _| {
            if tree.handle(p).is_none() || in_slot(tree, p, slot).is_some() {
                self.skipped.remove(&(p, slot));
                false
            } else {
                true
            }
        });
    }

    /// A crew of a build of `plan` has `part` in its hands, or is about to (#9142): that it moves is no sign that the way
    /// to a place it is named for, or lay about, is open.
    pub(crate) fn lifted(&mut self, plan: Id, part: Id) {
        for (_, s) in self.skipped.range_mut((plan, 0)..=(plan, u64::MAX)) {
            if s.also.iter().any(|(t, _)| *t == part) {
                s.had.insert(part);
            }
            if let Some(about) = &mut s.about {
                about.lifted(part);
                s.lifted |= s.thing.is_some_and(|(t, _)| t == part);
            }
        }
    }

    /// The places of `plan` to be tried again (#8717 part 1b) are passed over no more: one whose named thing is gone
    /// or is not where it was (its parent, slot or pose; #6503: any of those in its way, but in the hands of a crew of
    /// `plan`), one whose body in the way (part 2) is gone or stands
    /// [`MOVED_OFF`] or more from where it stood (`body_at`: where a body stands now), and any when a member has joined
    /// since (`joins`: the build's members now). Ordinary waits naming no thing at rest expire after a minute.
    /// A closed way is tried again when something at rest nearby moves outside the crew's work, or another
    /// place is filled or emptied; where its own crew has laid the thing named elsewhere, or a member who stood there has
    /// stepped aside, a minute on, or before with no other place open ([`Assembly::stepped`], #9142). A plan that is gone
    /// keeps nothing.
    pub(crate) fn retry_skipped(
        &mut self,
        tree: &Tree,
        plan: Id,
        joins: &std::collections::BTreeSet<Id>,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
        now: Micros,
    ) {
        self.rounds.retain(|(p, _), _| tree.handle(*p).is_some());
        let rounds = &mut self.rounds;
        self.skipped.retain(|(p, slot), s| {
            if tree.handle(*p).is_none() {
                return false;
            }
            if *p != plan {
                return true;
            }
            let lies = s.thing.map(|(t, was)| (rested(tree, t), was));
            let thing = lies.is_some_and(|(now, was)| now != was);
            let off = s.stood.filter(|&(body, was)| moved_off(was, body_at(body)));
            // #9142: what its own crews do is no sign that a way is open. Of two like parts each may be named for the
            // other, and a member who holds something there steps aside for a crew and back: were that to open the place,
            // the same parts would be lifted over and over while other places wait. It is worth a try a minute on, or
            // with no other place open.
            let member = |(b, _): (Id, Vec3)| (s.about.as_ref()).is_some_and(|a| a.member(b, joins));
            let crew = |r: Rested| r.0.and_then(|p| crate::engine::goal_of(tree, p));
            // Gone from the world, whoever had it in their hands: nobody lays it there again.
            let gone = s.thing.is_some_and(|(t, _)| tree.handle(t).is_none());
            let laid = lies.and_then(|(now, _)| now).is_some_and(|r| crew(r).is_none());
            let stepped = thing && s.lifted && laid
                || off.is_some_and(member)
                || (s.about.as_ref()).is_some_and(|a| {
                    now >= a.since + TRIED_AFTER_A_MOVE && a.stepped(joins, body_at)
                });
            // #6503: each of the things a part would tip over there counts by itself. One that a crew of this build has in
            // its hands does not: the place is open to that one ([`Assembly::skipped_with`]), and were it opened to all,
            // two parts each in the other's way would be carried there in turns for good. Nor does one they put back.
            let ours = |now: Option<Rested>| now.and_then(crew).is_some_and(|(p, _)| p == plan);
            let also = (s.also.iter()).any(|(t, was)| {
                let now = rested(tree, *t);
                now != *was && !ours(now) && !(s.had.contains(t) && put_back(now, *was))
            });
            // What is named is one of them there, and counts as they do.
            let named = thing && !s.lifted && s.also.is_empty();
            // #11082: of two like parts, each in the other's way, one went into another place: the other goes in here.
            let in_place = |t: Id| rested(tree, t).is_some_and(|r| r.0 == Some(plan) && r.1.is_some());
            let free = s.amid.iter().filter(|(_, t)| in_place(*t));
            let free: std::collections::BTreeSet<Id> = free.map(|(part, _)| *part).collect();
            s.no_way.retain(|p| !free.contains(p));
            s.amid.retain(|(p, _)| !free.contains(p));
            let free = !free.is_empty() && s.no_way.is_empty();
            let moved = gone || also || named || free || off.is_some_and(|b| !member(b));
            s.stepped = stepped;
            if stepped {
                s.again.get_or_insert(now + TRIED_AGAIN_AFTER);
            }
            let about = s
                .about
                .as_mut()
                .is_some_and(|a| {
                    a.moved(tree, plan, joins, body_at) && now >= a.since + TRIED_AFTER_A_MOVE
                });
            let moved = moved || about;
            let changed = (s.stands.as_mut()).is_some_and(|f| f.changed(tree, now));
            let refilled = s.filled.or(s.own).is_some_and(|was| filled(tree, plan) != was);
            let joined = !joins.is_subset(&s.joins);
            let due = s.again.is_some_and(|at| now >= at);
            if moved || refilled || joined {
                rounds.remove(&(*p, *slot));
            } else if changed || due && (s.filled.or(s.own).is_some() || s.stays || s.alone) {
                let n = rounds.entry((*p, *slot)).or_default();
                *n = n.saturating_add(1);
            }
            if moved || refilled || joined || due || changed {
                eprintln!(
                    "worldd: member.place-tried-again: place {slot} of {} is passed over no more: {}",
                    show(*p),
                    if refilled {
                        "another place was filled or emptied"
                    } else if moved {
                        "something in or about its way is not where it was"
                    } else if changed {
                        "something in or about its way has another shape"
                    } else if joined {
                        "a member has joined"
                    } else {
                        "its time has passed"
                    }
                );
            }
            !moved && !refilled && !joined && !due && !changed
        });
    }

    pub fn ended(&mut self, activity: Id) {
        self.stalls.ended(activity);
        self.sent.remove(&activity);
        self.stated.remove(&activity);
        self.approaches.remove(&activity);
        self.searches.remove(&activity);
        self.feeds.remove(&activity);
        self.not_from.remove(&activity);
        self.kept.remove(&activity);
        self.turns.answered(activity);
        self.held.remove(&activity);
        self.setting.remove(&activity);
        self.committing.remove(&activity);
        self.returning.remove(&activity);
    }
}
