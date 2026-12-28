//! #11082: a joined build in which nothing has got done for a while says so.
//!
//! A wait whose cause is known has words of its own, most of them after a few seconds. This is for every other one:
//! whatever holds a build up, nobody is left looking at people who stand there and say nothing. Each joined build
//! remembers when it last got something done: a part in its place or out of it, a part taken in hand, lifted, turned or
//! lowered, a hand more on it, or one of those at work somewhere they have not stood yet. To and fro over the same
//! ground is not that. Holds and places count anew once the number of parts in it changes or it had other words. After [`LONG`] with none of it and no other words, its members and its node say which part is
//! held and by whom, and what it is seen to wait for.
//!
//! It only speaks. What is done for a build that gets nothing done is [`super::stands_back`]'s and [`super::backs_out`]'s (#11485).
use super::*;

/// How long a build gets nothing done before it says so, µs of world time.
const LONG: Micros = 60_000_000;
/// How far apart two places are for one who works to have come somewhere else, µm.
const STRIDE: i64 = 500_000;
/// How long it keeps to the same words, µs of world time: what it is seen to wait for may change several times a second.
const RENEWS: Micros = 10_000_000;
/// The name of that wait.
pub(super) const NOTHING_DONE: &str = "member.nothing-done";

/// What a build is seen at.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum At {
    /// A part at work: how it is held, and by how many.
    Part(Id, How, usize),
    /// One of those at work, on this node, in this square.
    Stood(Id, Id, [i64; 3]),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum How {
    Named,
    Held,
    Lifted,
    Lowered,
    Turned,
}

/// Where `id` stands.
pub(super) fn stood_at(c: &Controller, id: Id) -> Option<At> {
    let at = c.body(id)?.pose;
    let p = at.position;
    let square = [p.x, p.y, p.z].map(|v| v.div_euclid(STRIDE));
    Some(At::Stood(id, at.frame.node, square))
}

/// When a build last got something done, and what it was at since.
pub(super) struct Still {
    since: Micros,
    /// How many parts are in the assembly.
    parts: usize,
    been: BTreeSet<At>,
}

impl Still {
    pub(super) fn new(parts: usize, now: Micros) -> Still {
        Still {
            since: now,
            parts,
            been: BTreeSet::new(),
        }
    }

    /// The `time` that has passed is not counted.
    pub(super) fn leaves_out(&mut self, time: Micros) {
        self.since += time;
    }

    /// For how long the build, seen `at` that with `parts` in the assembly, has got nothing done, µs of world time.
    pub(super) fn for_how_long(
        &mut self,
        parts: usize,
        at: impl IntoIterator<Item = At>,
        now: Micros,
    ) -> Micros {
        if parts != self.parts {
            *self = Still::new(parts, now);
        }
        for a in at {
            if self.been.insert(a) {
                self.since = now;
            }
        }
        now - self.since
    }
}

/// One build's quiet.
pub(in crate::engine) struct Quiet {
    still: Still,
    /// What it says of it, while it lasts, and since when.
    said: Option<(Micros, Refusal)>,
    /// The part its crew holds, whatever the build says of it.
    pub(super) lift: Option<super::stands_back::Lift>,
    /// What it does about a part that it gets no further with, whatever it says of it.
    pub(super) stuck: Option<super::backs_out::Stuck>,
}

impl Quiet {
    pub(super) fn new(parts: usize, now: Micros) -> Quiet {
        Quiet {
            still: Still::new(parts, now),
            said: None,
            lift: None,
            stuck: None,
        }
    }

    /// Whether the build, seen `at` that with `parts` in the assembly, has got nothing done for [`LONG`].
    fn long(&mut self, parts: usize, at: impl IntoIterator<Item = At>, now: Micros) -> bool {
        self.still.for_how_long(parts, at, now) >= LONG
    }

    /// What it says now that it has got nothing done for `long`, or that it has: `words`, worked out anew every [`RENEWS`]
    /// at most.
    fn says(
        &mut self,
        long: bool,
        now: Micros,
        words: impl FnOnce() -> Refusal,
    ) -> Option<Refusal> {
        let kept = self.said.take().filter(|(at, _)| now - at < RENEWS);
        self.said = long.then(|| kept.unwrap_or_else(|| (now, words())));
        self.said.as_ref().map(|(_, r)| r.clone())
    }
}

impl Engine {
    /// After a pass over the joined builds: whether each got something done, and what one that did not says.
    pub(super) fn quiet_builds(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) {
        let builds: Vec<(Id, Vec<Member>)> = (self.activities.memberships())
            .filter(|(_, kind, m)| !m.is_empty() && self.member_mode(kind) == Some("assembly"))
            .map(|(a, _, m)| (a, m.to_vec()))
            .collect();
        self.quiets
            .retain(|a, _| builds.iter().any(|(build, _)| build == a));
        for (build, members) in builds {
            let Some(plan) = self.build_parent(tree, build) else {
                continue;
            };
            let parts = (tree.handle(plan).and_then(|h| tree.children(h))).map_or(0, <[_]>::len);
            let crew = self.crew_at_work(tree, build);
            let c = &b.runner.controller;
            let at = self.seen_at(tree, c, (build, crew), &members, walking);
            let own = crew.is_some_and(|a| self.at_its_own(b, (build, a), busy, walking));
            let holds = self.holds_still(tree, c, (build, crew), (parts, &at[..]), own, now);
            if std::env::var_os("L27_DBG").is_some() {
                let k = crew.and_then(|a| self.carries.get(&a));
                eprintln!(
                    "DBG {} s crew {} own {own} still {:?} stopped {:?} judging {:?} working {:?} busy {:?} up {:?} down {:?} rooms {} kept {:?} says {:?}",
                    now / 1_000_000,
                    crew.is_some(),
                    holds.map(|h| h.still / 1_000_000),
                    holds.map(|h| h.stopped),
                    crew.map(|a| self.judging(a, now)),
                    crew.map(|a| self.working(c, a, now)),
                    crew.map(|a| self.crew_busy(a)),
                    k.map(|k| k.lifting()),
                    k.map(|k| k.lowering()),
                    self.room_checks.contains_key(&build),
                    crew.map(|a| self.kept.contains_key(&a)),
                    self.build_waits.get(&build).map(|w| w.said().0)
                );
            }
            if let Some(holds) = holds {
                self.sends_back(tree, b, (build, plan), &members, holds, now);
            }
            self.backs_out(tree, b, build, holds, now);
            // With words of its own it is not quiet, and with nothing begun it has nothing to get done.
            let other = (self.build_waits.get(&build)).is_some_and(|w| !w.quiet());
            if other || crew.is_none() && !self.unfinished.contains(&build) {
                let quiet = self.quiets.remove(&build);
                let (lift, stuck) = quiet.map_or((None, None), |q| (q.lift, q.stuck));
                let quiet = Quiet {
                    lift,
                    stuck,
                    ..Quiet::new(parts, now)
                };
                self.quiets.insert(build, quiet);
                continue;
            }
            let quiet = self.quiets.remove(&build);
            let mut quiet = quiet.unwrap_or_else(|| Quiet::new(parts, now));
            let long = quiet.long(parts, at, now);
            let said = quiet.says(long, now, || {
                self.nothing_done(tree, b, (build, crew), &members, busy, now)
            });
            self.quiets.insert(build, quiet);
            if said.is_some() || self.build_waits.get(&build).is_some_and(BuildWait::quiet) {
                self.build_wait(tree, build, said.map(BuildWait::Quiet), now);
            }
        }
        self.far_turns.go_on();
    }

    /// What `build` says of having got nothing done, while it lasts.
    pub(super) fn quiet_said(&self, build: Id) -> Option<BuildWait> {
        let (_, said) = self.quiets.get(&build)?.said.clone()?;
        Some(BuildWait::Quiet(said))
    }

    /// What the build is at now: the part its crew has, and where those of the crew, and those of `members` on their way
    /// for the build, stand.
    fn seen_at(
        &self,
        tree: &Tree,
        c: &Controller,
        (build, crew): (Id, Option<Id>),
        members: &[Member],
        walking: &BTreeSet<(Id, Id)>,
    ) -> Vec<At> {
        let hands = |a: Id| self.activities.everyone(a).unwrap_or_default();
        let part = crew.and_then(|a| {
            let carry = self.carries.get(&a);
            let part = carry.map(|k| k.board).or_else(|| named_load(tree, a))?;
            let how = match carry {
                None => How::Named,
                Some(k) if k.lifting() => How::Lifted,
                Some(k) if k.lowering() => How::Lowered,
                Some(_) if self.turning_crew(c, a) => How::Turned,
                Some(_) => How::Held,
            };
            Some(At::Part(part, how, hands(a).len()))
        });
        let of_crew = crew.map(hands).unwrap_or_default();
        let on_way = (members.iter()).filter(|m| walking.contains(&(build, m.body)));
        let at_work = of_crew.iter().map(|m| m.body);
        let stood = at_work.chain(on_way.map(|m| m.body));
        let stood = stood.filter_map(|id| stood_at(c, id));
        part.into_iter().chain(stood).collect()
    }

    /// Which part of `build` is held and by whom, and what it is seen to wait for.
    fn nothing_done(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, crew): (Id, Option<Id>),
        members: &[Member],
        busy: &impl Fn(Id, Id) -> bool,
        now: Micros,
    ) -> Refusal {
        let c = &b.runner.controller;
        let carry = crew.and_then(|a| self.carries.get(&a));
        let part = carry.map(|k| k.board).or_else(|| named_load(tree, crew?));
        let hands = crew.and_then(|a| self.activities.members(a)).unwrap_or(&[]);
        let who: Vec<String> = hands.iter().map(|m| show(m.body)).collect();
        let who = who.join(" and ");
        let at = match (part, carry.is_some()) {
            (Some(part), true) => format!("{who} hold {}", show(part)),
            (Some(part), false) => format!("{who} are to take {}", show(part)),
            (None, _) => "nobody holds a part".to_owned(),
        };
        let of = if hands.is_empty() { members } else { hands };
        let own = |m: &&Member| busy(crew.unwrap_or(build), m.body) || b.asking(m.body);
        let moves = |m: &&Member| {
            c.body(m.body).is_some_and(|p| p.linear != Vec3::ZERO)
                || c.input(m.body).is_some_and(|v| v.velocity != Vec3::ZERO)
        };
        let waits = if let Some(m) = of.iter().find(own) {
            format!("{} to be done with something of its own", show(m.body))
        } else if let Some(m) = hands.iter().find(moves) {
            format!("{} to stand still at its place by it", show(m.body))
        } else if crew.is_some_and(|a| self.judging(a, now)) {
            "the answer whether the part can rest where it would come down".to_owned()
        } else if crew.is_some_and(|a| self.way_searched(a)) {
            "a way there with room for the part".to_owned()
        } else {
            "a next step, and no check says what is in its way".to_owned()
        };
        let long = LONG / 1_000_000;
        refusal(
            NOTHING_DONE,
            format!(
                "nothing has got done here for {long} s: {at}, and the build waits for {waits}"
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i11082_to_and_fro_over_the_same_ground_gets_nothing_done() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let stood = |x: i64| At::Stood(id(1), id(9), [x, 0, 0]);
        let held = At::Part(id(2), How::Held, 2);
        let s = |n: i64| n * 1_000_000;
        let mut q = Quiet::new(3, 0);
        assert!(!q.long(3, [held, stood(0)], s(1)));
        // Somewhere it has not been: that is a way made.
        assert!(!q.long(3, [held, stood(1)], s(50)));
        for t in 51..110 {
            assert!(!q.long(3, [held, stood(t % 2)], s(t)), "{t}");
        }
        assert!(q.long(3, [held, stood(0)], s(110)));
        // Lowered is something done, and so is a part more in the assembly: then all of it counts anew.
        assert!(!q.long(3, [At::Part(id(2), How::Lowered, 2)], s(111)));
        assert!(q.long(3, [held], s(171)));
        assert!(!q.long(4, [held, stood(0)], s(172)));
        assert!(!q.long(4, [held, stood(0)], s(231)));
        assert!(q.long(4, [held, stood(0)], s(232)));
    }

    /// Whoever steps on the spot is seen to move in one pass and to stand in the next. The words are a record and go to
    /// everybody in the build, so they change every ten seconds at most, and are gone as soon as something gets done.
    #[test]
    fn i11082_its_words_change_every_ten_seconds_at_most() {
        let mut q = Quiet::new(3, 0);
        let words = |pass: i64| refusal(NOTHING_DONE, format!("seen in pass {pass}"));
        let passes = 0..1200_i64;
        let mut said: Vec<Refusal> = passes
            .filter_map(|n| q.says(true, n * 50_000, || words(n)))
            .collect();
        assert_eq!(said.len(), 1200, "it always says something");
        said.dedup_by(|a, b| a.detail == b.detail);
        assert_eq!(said.len(), 6, "in a minute");
        assert!(q.says(false, 60_000_000, || words(0)).is_none());
        let anew = q.says(true, 60_050_000, || words(1));
        assert_eq!(anew.map(|r| r.detail), Some(words(1).detail));
    }
}
