//! #11485: one of a joined build's own members who has nothing to do and stands where its crew has to go with its part is
//! sent back by the build, as one who shuts a working place is (#11082, [`Engine::stand_back`]).
//!
//! Such a member joined once and was told to decide nothing, so nothing else moves it, and a crew that comes up against
//! it says so for ever. Whether the crew gets anywhere is asked of nothing it says: a build that holds one lift of a part
//! and gets nothing done ([`Still`]) for [`HELD_UP`] sends one back, and another after as long again.
//!
//! Whom the build names, because its put was refused for them (#9242), stands clear of the whole of that put's track, of
//! its part however turned, and of the walks beside it ([`put_ways`]).
//!
//! One who was sent back in a lift is not sent again in it. Nobody who holds something, sits, or may not know of the part
//! is sent ([`Engine::may_send`]), nobody from outside, and nobody while the build waits for somebody from outside or for
//! more to join it. The crew stands until the one sent is out of the way, [`STANDS`] at most: led on, it would come into
//! their way again.
use super::quiet::{At, Quiet, Still};
use super::*;
use sim::activity::Tested;

/// How long a crew gets nothing done with its part before one of the build's own is sent back for it, µs of world time.
const HELD_UP: Micros = 15_000_000;
/// How long the crew stands for them.
const STANDS: Micros = 20_000_000;
/// How far one is sent for it to count, µm.
const GOES: i64 = 500_000;

/// One lift of a part by the crew of a build.
pub(super) struct Lift {
    of: (Id, Micros),
    still: Still,
    /// The last pass over it.
    seen: Micros,
    /// Who was sent back in it, and who was last, when; and when somebody may be again.
    sent: BTreeSet<Id>,
    last: Option<(Id, Micros)>,
    again: Micros,
}

/// A crew with its part in hand, and for how long its build has got nothing done with it.
#[derive(Clone, Copy)]
pub(super) struct InHand {
    pub(super) crew: Id,
    pub(super) lift: (Id, Micros),
    pub(super) still: Micros,
    /// Nothing of it is being worked out or carried out, and nobody from outside is waited for: it goes on by itself in
    /// no way.
    pub(super) stopped: bool,
}

/// What a build says of `who`, whom it sends back.
pub(super) fn stands_back(who: &str) -> String {
    format!(" Next, {who} stands back.")
}

impl Engine {
    /// The part `build`'s `crew` holds, with `parts` in the assembly and the build seen `at` that, and since when nothing
    /// was done with it, less the time that one of them was at something of its `own`. None: it holds none.
    pub(super) fn holds_still(
        &mut self,
        tree: &Tree,
        c: &Controller,
        (build, crew): (Id, Option<Id>),
        (parts, at): (usize, &[At]),
        own: bool,
        now: Micros,
    ) -> Option<InHand> {
        let was = self.quiets.get_mut(&build).and_then(|q| q.lift.take());
        let crew = crew?;
        let of = self.lift_of(crew)?;
        let mut l = was.filter(|l| l.of == of).unwrap_or_else(|| Lift {
            of,
            still: Still::new(parts, now),
            seen: now,
            sent: BTreeSet::new(),
            last: None,
            again: 0,
        });
        let passed = now - std::mem::replace(&mut l.seen, now);
        if own {
            l.still.leaves_out(passed);
        }
        let holders = self.holders_at(tree, c, build);
        let still = (l.still).for_how_long(parts, at.iter().copied().chain(holders), now);
        let quiet = self.quiets.entry(build);
        quiet.or_insert_with(|| Quiet::new(parts, now)).lift = Some(l);
        // A part's place that is still being searched for room is something being done, and so is the judging of where a
        // part comes down whose carry was broken off; not that somebody stands there, or that no ground near takes it.
        let judged = (self.kept_from(crew)).is_some_and(|on| on.is_empty())
            && !self.no_ground.contains(&crew);
        let busy = own
            || self.working(c, crew, now)
            || self.room_checks.contains_key(&build)
            || judged
            || self.raise_parked(crew);
        Some(InHand {
            crew,
            lift: of,
            still,
            stopped: !busy && !self.waits_for_others(build),
        })
    }

    /// Whether one who holds the part of `build`'s `crew` is at something its own controller gave it, an act or a walk. Its
    /// walk to a place in the build is the build's, and so is the one after the part with the crew, an order of the
    /// crew's, which is not `busy`.
    pub(super) fn at_its_own(
        &self,
        b: &crate::bodies::Bodies,
        (build, crew): (Id, Id),
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) -> bool {
        let all = self.activities.everyone(crew).unwrap_or_default();
        all.iter().any(|m| {
            let comes = walking.contains(&(build, m.body));
            b.asking(m.body) || busy(crew, m.body) && !comes
        })
    }

    /// Where those of `build` stand who hold a part that stands: each new stand of theirs is something done.
    fn holders_at(&self, tree: &Tree, c: &Controller, build: Id) -> Vec<At> {
        let crews = self.activities.ids().into_iter();
        let crews = crews.filter(|a| member_parent(tree, *a) == Some(build));
        let held = crews.filter_map(|a| holds_on(tree, a));
        let stands = held.flat_map(|h| h.holds).map(|h| h.body);
        stands.filter_map(|id| quiet::stood_at(c, id)).collect()
    }

    /// Whether `build` waits for somebody who is not in it, or for more to join it: it has said so, and they are asked.
    fn waits_for_others(&self, build: Id) -> bool {
        let Some((why, tested)) = self.build_waits.get(&build).map(BuildWait::said) else {
            return false;
        };
        let all = self.activities.everyone(build).unwrap_or_default();
        match tested {
            Some(Tested::Body(who)) => !all.iter().any(|m| m.body == who),
            Some(Tested::Members { .. }) => true,
            _ => why.name == "member.crew-missing",
        }
    }

    /// One of `members` with nothing to do is sent back from where `build` of `plan` works, for the crew that `holds` its
    /// part there and gets no further with it: whom the build names, or who is nearest to the part's way to its place.
    pub(super) fn sends_back(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, plan): (Id, Id),
        members: &[Member],
        holds: InHand,
        now: Micros,
    ) {
        if holds.still < HELD_UP || !holds.stopped {
            return;
        }
        let lift = self.quiets.get_mut(&build).and_then(|q| q.lift.take());
        let Some(mut l) = lift else {
            return;
        };
        if now >= l.again {
            l.again = now + HELD_UP;
            let c = &b.runner.controller;
            let named = match self.build_waits.get(&build).map(BuildWait::said) {
                Some((_, Some(Tested::Body(id)))) => Some(id),
                _ => None,
            };
            // The ground they are sent back on: a part carried on a floor of the build shuts no way there.
            let ground = (tree.handle(plan)).and_then(|h| tree.node(h)?.parent());
            let on = self.carries.get(&holds.crew).map(|k| k.ground);
            let way = (self.part_way(tree, holds.crew)).filter(|_| on == ground);
            let mut idle = self.idle(
                b,
                members,
                |id| self.step_clears.contains_key(&id),
                |_| false,
            );
            idle.retain(|m| {
                !l.sent.contains(&m.body) && self.may_send(tree, c, (plan, holds.lift.0), m)
            });
            // Each where it is over that ground, somebody up on the build as well.
            let mut near: Vec<_> = (idle.into_iter())
                .filter_map(|m| {
                    let at = stands_on(tree, c, ground?, m.body).ok()?;
                    let off = way.map_or(0, |(way, _)| off_way(at, way));
                    Some(((named != Some(m.body), off, m.body), at, m))
                })
                .collect();
            near.sort_by_key(|(k, ..)| *k);
            let goes = near.into_iter().find_map(|(_, at, m)| {
                // Whom the part's put was refused for stands clear of all that put needs, not only of the straight way.
                let needs = self.put_needs.get(&holds.crew);
                let needs = needs.filter(|(id, _)| *id == m.body && named == Some(*id));
                let needs = needs.map_or(&[][..], |(_, ways)| ways);
                let over: Vec<Way> = way.into_iter().chain(needs.iter().copied()).collect();
                let clear = |over: &[Way]| {
                    let step = self.stand_back_off(tree, b, (build, plan), (&[m], over), now);
                    let step = step.into_iter().next()?;
                    (apart(at, step.1.to.0) >= GOES).then_some(step)
                };
                // With no such ground, off the straight way at least.
                clear(&over).or_else(|| clear(way.as_slice()))
            });
            if let Some((id, step)) = goes {
                self.step_clears.insert(id, step);
                l.sent.insert(id);
                l.last = Some((id, now));
                // The next one once this one is out of the way, or the crew has stood long enough for it.
                l.again = now + STANDS;
            }
        }
        if let Some(q) = self.quiets.get_mut(&build) {
            q.lift = Some(l);
        }
    }

    /// The way of `crew`'s part to its place, from its middle and with room for all of it; for one with no place to go
    /// to, along the part.
    fn part_way(&self, tree: &Tree, crew: Id) -> Option<Way> {
        if let Some((_, ways)) = self.carried_way(tree, crew) {
            return ways.first().copied();
        }
        let (f, b) = self.carries.get(&crew)?.ends().ok()??;
        let along = [f, b].map(|p| Vec3::new(p[0], 0, p[1]));
        Some((along, STEP_CLEAR_WORK))
    }

    /// What `crew` waits for while a member of its build stands back for it.
    pub(super) fn lets_them_back(&self, tree: &Tree, crew: Id, now: Micros) -> Option<Refusal> {
        let build = member_parent(tree, crew)?;
        let (who, since) = self.quiets.get(&build)?.lift.as_ref()?.last?;
        let walks = (self.step_clears.get(&who)).is_some_and(|s| s.build == build);
        let who = (walks && now - since < STANDS).then(|| show(who))?;
        let words = format!("{who} stands where the build works.{}", stands_back(&who));
        Some(refusal("member.clearance-waiting", words))
    }
}
