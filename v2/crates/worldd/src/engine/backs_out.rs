//! #11485: a joined build that gets nothing done with the part its crew holds finds its own way out.
//!
//! Each step that can be refused has its own way on, which starts from that refusal. This one is under all of them and
//! asks only whether anything gets done ([`Still`]), whatever the build says meanwhile. It is counted anew for each lift
//! of a part, and as anything gets done.
//!
//! - **After [`OUT`]** the members with nothing in their hands who stand where the build works walk clear of it, by any way
//!   there is for them ([`Engine::stand_back`]). The crew stands meanwhile: led on, it would come into their way.
//! - **After [`BACK`]** the crew carries its part, still held, back to where it lay, or else to the nearest bare level
//!   ground within [`FAR`] that the build does not need, and sets it down there ([`Engine::looks_aside`]). Some steps' own
//!   way on begins after a minute only ([`crate::assembly::STALLED_CLEARABLE`]), for what may go by itself; whoever looks
//!   on sees people who stand and hold a part, so this one doesn't wait for it.
//!   The place is then passed over until something about it changes, longer each time.
//! - **With no such ground** the build says so, once, and its ordinary step goes on being asked each pass, so it goes on
//!   as soon as that is let. The ground is looked over again after a minute, then after two, four and so on.
//!
//! Not while it waits for somebody from outside or for more members: that is its answer. Nobody lets go of anything for
//! it but that part, once it lies, and nobody who holds something is sent anywhere. Each time it acts, the record says
//! which step had failed and what is done (`souls:member-waiting`, [`BACKS_OUT`]).
use super::carried_aside::{moved, over_by, stretches_apart};
use super::quiet::{At, Quiet, Still};
use super::required_leave::Return;
use super::*;
use crate::assembly::{Stated, minutes_after};
use sim::activity::Tested;

/// How long nothing gets done before those with nothing in their hands walk out, µs of world time.
const OUT: Micros = 15_000_000;
/// How long before the crew carries its part away.
const BACK: Micros = 30_000_000;
/// How far off ground to set it down on is looked for, µm, and how far apart the rings of places are.
const FAR: i64 = 10_000_000;
const RING: i64 = 500_000;
/// The most places looked at, and the most rests planned, in one look; one look a second.
const PLACES: usize = 128;
const PLANS: usize = 8;
/// How much higher than its carriers' floor a part on bare ground may rest, µm.
const BARE: i64 = 10_000;
/// How far one is led for it to count as walking out, µm; how often in one lift; and how long the crew stands for it.
const WALKS_OUT: i64 = 500_000;
const OUTS: u32 = 3;
const STANDS: Micros = 20_000_000;
/// The name it has in the record.
const BACKS_OUT: &str = "member.backs-out";

/// A build that gets nothing done with one lift of a part.
pub(super) struct Stuck {
    lift: (Id, Micros),
    still: Still,
    /// Who was sent out last in this lift, and when; how often any were; and whether they were since anything got done.
    out: (Vec<Id>, Micros),
    outs: u32,
    sent: bool,
    /// How often the ground was looked over in vain, and when it is again.
    rounds: u32,
    again: Micros,
    /// It is being looked over.
    looks: bool,
    /// What the build says once there was none, in place of the wait of this name.
    says: Option<(&'static str, String)>,
}

impl Stuck {
    fn new(lift: (Id, Micros), parts: usize, now: Micros) -> Stuck {
        Stuck {
            lift,
            still: Still::new(parts, now),
            out: (Vec::new(), now),
            outs: 0,
            sent: false,
            rounds: 0,
            again: 0,
            looks: false,
            says: None,
        }
    }
}

/// A debug build's switch, so that a test sees what a build does about any stop, whatever brings it: with
/// `WORLDD_TEST_STOPS=<place>:<times>` every ordinary step of a crew that holds the part of that place is refused, in
/// the first so many of its lifts. Place 0 is any that a part is taken out of.
#[cfg(debug_assertions)]
pub(in crate::engine) struct Stops {
    at: Option<(u64, usize)>,
    lifts: BTreeSet<(Id, Micros)>,
}

#[cfg(debug_assertions)]
impl Stops {
    pub(in crate::engine) fn asked() -> Stops {
        let at = std::env::var("WORLDD_TEST_STOPS").ok().and_then(|s| {
            let (place, times) = s.split_once(':')?;
            Some((place.parse().ok()?, times.parse().ok()?))
        });
        Stops {
            at,
            lifts: BTreeSet::new(),
        }
    }

    /// What stops a crew in this `lift` of the part of `place`.
    fn stopped(&mut self, place: u64, lift: (Id, Micros)) -> Option<Refusal> {
        let (_, times) = self.at.filter(|(at, _)| *at == place)?;
        let new = !self.lifts.contains(&lift);
        if new && self.lifts.len() == times {
            return None;
        }
        self.lifts.insert(lift);
        Some(refusal("test.stopped", "no step of this lift is let"))
    }
}

impl Engine {
    /// What `build` says for its `wait`: that there is no way out of it, where all the ground was looked over.
    pub(super) fn no_way_out(&self, build: Id, wait: BuildWait) -> BuildWait {
        let stuck = self.quiets.get(&build).and_then(|q| q.stuck.as_ref());
        match (wait, stuck.and_then(|s| s.says.as_ref())) {
            (BuildWait::Refused(r, tested), Some((name, words))) if r.name == *name => {
                BuildWait::Refused(refusal(name, words.clone()), tested)
            }
            (wait, _) => wait,
        }
    }

    /// After a pass over `build` of `plan`, with `parts` in it and seen `at` that: what it does about a part that its
    /// `crew` gets no further with.
    pub(super) fn backs_out(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (build, plan, crew): (Id, Id, Option<Id>),
        members: &[Member],
        (parts, at): (usize, &[At]),
        now: Micros,
    ) {
        let was = self.quiets.get_mut(&build).and_then(|q| q.stuck.take());
        let Some((crew, lift)) = crew.and_then(|a| Some((a, self.lift_of(a)?))) else {
            return;
        };
        let was = was.filter(|s| s.lift == lift);
        let mut s = was.unwrap_or_else(|| Stuck::new(lift, parts, now));
        let holders = self.holders_at(tree, &b.runner.controller, build);
        let at = at.iter().copied().chain(holders);
        let still = s.still.for_how_long(parts, at, now);
        if still == 0 {
            (s.says, s.rounds, s.again) = (None, 0, 0);
            (s.looks, s.sent) = (false, false);
        }
        // A part's place that is still being searched for room is something being done.
        let holds = !self.working(&b.runner.controller, crew, now)
            && !self.room_checks.contains_key(&build)
            && !self.kept.contains_key(&crew)
            && !self.raise_parked(crew);
        if still >= OUT && holds && !self.waits_for_others(build) {
            let of = (build, plan, crew);
            if !s.sent && s.outs < OUTS && self.build_waits.contains_key(&build) {
                let out = self.walk_out(tree, b, of, (members, lift.0), (still, now));
                (s.sent, s.outs) = (true, s.outs + u32::from(!out.is_empty()));
                s.out = (out, now);
            }
            if still >= BACK {
                self.carries_away(tree, b, of, &mut s, (still, now));
            }
        }
        let quiet = self.quiets.entry(build);
        quiet.or_insert_with(|| Quiet::new(parts, now)).stuck = Some(s);
    }

    /// Whether `crew` takes a part out of its plan.
    pub(super) fn takes_out(&self, tree: &Tree, crew: Id) -> bool {
        let build = member_parent(tree, crew).and_then(|p| tree.node(tree.handle(p)?));
        build.is_some_and(|n| self.member_takes_apart(n.kind()))
    }

    /// What stops `crew` in this lift by a test's own switch ([`Stops`]).
    #[cfg(debug_assertions)]
    pub(super) fn stopped_in_test(&mut self, tree: &Tree, crew: Id) -> Option<Refusal> {
        self.stops.at?;
        let lift = self.lift_of(crew)?;
        let place = match self.takes_out(tree, crew) {
            true => 0,
            false => goal_of(tree, crew)?.1,
        };
        self.stops.stopped(place, lift)
    }

    /// The step of `crew`, of build `parent`, on its way aside this pass. None when it has none.
    pub(super) fn walks_aside(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> Option<R<Option<ApproachWalk>>> {
        Some(match self.goes_aside(tree, b, crew, now, busy)? {
            carried_aside::Step::Walks((_, front, _, ground, point, face)) => {
                let hands = self.activities.members(crew).unwrap_or_default();
                let m = hands.iter().find(|m| m.body == front).cloned();
                let gone = || refusal("member.work-changed", show(crew));
                let leg = |m| Some(ApproachWalk::Leg(m, ground, point, face));
                m.map(leg).ok_or_else(gone)
            }
            carried_aside::Step::Waits(said) => Err(said),
            carried_aside::Step::Rests(why, stood) => {
                Err(self.rests_aside(tree, b, (parent, crew), (why, stood), now))
            }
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

    /// What `crew` waits for while members of its build walk out of its way, for up to [`STANDS`].
    pub(super) fn stands_for_them(&self, tree: &Tree, crew: Id, now: Micros) -> Option<Refusal> {
        let build = member_parent(tree, crew)?;
        let (out, since) = &self.quiets.get(&build)?.stuck.as_ref()?.out;
        let walks = |id: &&Id| self.step_clears.get(id).is_some_and(|s| s.build == build);
        let who = (out.iter().find(walks)).filter(|_| now - since < STANDS)?;
        let words = format!("{} walks clear of the work first", show(*who));
        Some(refusal("member.clearance-waiting", words))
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

    /// The step `build` gets no further with, as it says it.
    fn stopped_by(&self, build: Id) -> Stated {
        let said = self.build_waits.get(&build).map(BuildWait::said);
        let (refusal, tested) = said.unwrap_or_else(|| {
            let words = "no check says what is in the way";
            (refusal(quiet::NOTHING_DONE, words), None)
        });
        Stated { refusal, tested }
    }

    /// Those of `members` with nothing in their hands who stand where `build` works walk clear of it. Who does.
    fn walk_out(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (build, plan, _): (Id, Id, Id),
        (members, part): (&[Member], Id),
        (still, now): (Micros, Micros),
    ) -> Vec<Id> {
        let c = &b.runner.controller;
        let mut idle = self.idle(b, members, |id| self.step_clears.contains_key(&id), |_| false);
        idle.retain(|m| self.may_send(tree, c, (plan, part), m));
        let mut steps = self.stand_back(tree, b, (build, plan), &idle, now);
        steps.retain(|(id, step)| {
            let here = c.body(*id).map(|m| m.pose.position);
            here.is_some_and(|at| apart(at, step.to.0) >= WALKS_OUT)
        });
        let out: Vec<Id> = steps.iter().map(|(id, _)| *id).collect();
        if !out.is_empty() {
            let who: Vec<String> = out.iter().map(|id| show(*id)).collect();
            let walk = if who.len() == 1 { "walks" } else { "walk" };
            let does = format!("{} {walk} clear of the work", who.join(" and "));
            self.step_clears.extend(steps);
            self.say_backs_out(tree, build, still, &does, now);
        }
        out
    }

    /// `crew`'s part is carried back to where it lay or away to free ground, or the build says that there is none.
    fn carries_away(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (build, _, crew): (Id, Id, Id),
        s: &mut Stuck,
        (still, now): (Micros, Micros),
    ) {
        let goes = |e: &Self| e.asides.get(&crew).and_then(Aside::goes);
        if goes(self).is_some() || now < s.again {
            return;
        }
        let why = self.stopped_by(build);
        let cause = Because::Stuck(!s.looks);
        self.looks_aside(tree, b, (build, crew), (why.clone(), None), cause, now);
        s.looks = true;
        if let Some(said) = goes(self) {
            s.says = None;
            self.say_backs_out(tree, build, still, &said.detail, now);
        } else if self.asides.get(&crew).is_some_and(Aside::looked_through) {
            s.looks = false;
            s.again = now + minutes_after(s.rounds) * 60_000_000;
            s.rounds += 1;
            if s.says.is_none() {
                let does = format!(
                    "{} stays in its crew's hands: no free level ground to set it down on within {} m, nor where it lay. \
                     The build goes on by itself once this has changed",
                    show(s.lift.0),
                    FAR / 1_000_000
                );
                self.say_backs_out(tree, build, still, &does, now);
                let words = format!("{}; {does}", why.refusal.detail.trim_end_matches('.'));
                s.says = Some((why.refusal.name, words));
            }
        }
    }

    /// Says in the record that `build` got nothing done for `still`, with which step, and what it `does` about it.
    fn say_backs_out(
        &mut self,
        tree: &mut Tree,
        build: Id,
        still: Micros,
        does: &str,
        now: Micros,
    ) {
        let why = self.stopped_by(build).refusal;
        let words = format!(
            "{does}. For {} s nothing had got done, stopped by {}: {}",
            still / 1_000_000,
            why.name,
            why.detail
        );
        let told = self.wait_told(tree, build, &refusal(BACKS_OUT, words), None);
        match self.say_wait(tree, build, now, &told, &BTreeSet::new(), (false, None)) {
            Ok(()) => self.collect(None),
            Err(r) => eprintln!("worldd: a build's way out was not said: {r}"),
        }
    }

    /// `crew`'s part is on its way down where it was carried for want of any other step: its `place` is passed over until
    /// something about it has changed, for `why`.
    pub(super) fn over_until_changed(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, crew): (Id, Id),
        (m, place): (&Member, (Id, u64)),
        why: (Stated, Option<Vec3>),
        now: Micros,
    ) -> Refusal {
        let c = &b.runner.controller;
        let Ok(about) = self.about_way(tree, c, crew, (m.body, place.0), now) else {
            return self.passes_over(tree, (build, crew), place, why, now);
        };
        let ready = (self.asm.as_ref()).and_then(|a| a.structure().waits(tree, place.0));
        let awaited = ready.is_some_and(|ready| self.awaited(tree, place.0, &ready, place.1));
        let about = about.before(awaited).timed();
        let joins = self.build_joins(build);
        let (reason, stood) = why;
        let over = self.went_there(tree, c, (build, crew), place, reason, now, |asm, r| {
            asm.skip_no_way(tree, place, r, joins, stood, about)
        });
        over.unwrap_or_else(|r| r)
    }

    /// Bare level ground for `crew`'s part within [`FAR`], none of it near one of `went`, and how far off it is, µm: the
    /// whole crew moved over as it stands, to where each of them may walk. First clear of all that lies there and of all
    /// that is built, then near some of it, never on the spot of a part to come; the nearest first. `from`: where the look
    /// goes on, and None once it is through.
    pub(super) fn place_far(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        (went, from): (&[Vec3], &mut Option<usize>),
    ) -> Option<(Return, i64)> {
        let first = from.take()?;
        let c = &b.runner.controller;
        let k = self.carries.get(&crew)?;
        let plan = self.build_parent(tree, member_parent(tree, crew)?)?;
        let ((f, front), (_, back)) = self.ends_now(tree, c, crew)?;
        let all = self.bound_crew(tree, k)?.crew;
        let hands = all.iter();
        let hands = hands.map(|m| Some((m.body, stands_on(tree, c, k.ground, m.body).ok()?)));
        let hands: Vec<(Id, Vec3)> = hands.collect::<Option<_>>()?;
        let here = k.landing(front, back).ok()?;
        let (_, work, middle) = self.site_ways(tree, plan).filter(|s| s.0 == k.ground)?;
        let lays = self.lays(tree, k.ground, (plan, None));
        let open = tree.handle(plan).zip(tree.handle(k.ground));
        let open = open.and_then(|(p, g)| sim::ground::scene::slot_points(tree, p, g).ok())?;
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = Onto::with_places(k.ground, places);
        let level = (front.y + back.y) / 2;
        let radius = |id| class_radius(c, id) * 1000;
        let others: Vec<(Vec3, i64)> = (c.ids())
            .filter(|id| !all.iter().any(|m| m.body == *id))
            .filter_map(|id| {
                let [x, z] = beside_in(tree, c, (&on, level), id)?;
                Some((Vec3::new(x, 0, z), radius(id)))
            })
            .collect();
        let over = |p: Vec3, by: [i64; 2]| Vec3::new(p.x + by[0], p.y, p.z + by[1]);
        let mut ways = ROUND;
        ways.sort_by_key(|w| std::cmp::Reverse(apart(over(front, over_by(*w, RING)), middle)));
        let rings = usize::try_from(FAR / RING).ok()? * ways.len();
        let mut planned = 0;
        for n in first..2 * rings {
            if n == first + PLACES || planned == PLANS {
                *from = Some(n);
                return None;
            }
            let (near, i) = (n >= rings, n % rings);
            let by = over_by(ways[i % ways.len()], (i / ways.len() + 1) as i64 * RING);
            let (to, back_to) = (over(front, by), over(back, by));
            let lands = moved(&here, by);
            let close = |(w, off): &Way| stretches_apart([to, back_to], *w) < *off;
            if went.iter().any(|p| apart(*p, to) < RING)
                || work.iter().any(close) != near
                || lays.iter().any(|l| sim::activity::carry::overlap(&lands, l))
                || open.iter().any(|(_, p)| stands_in(&lands, [p.x, p.z], 0))
                || (others.iter()).any(|(p, r)| stands_in(&lands, [p.x, p.z], *r))
            {
                continue;
            }
            let may = |&(id, at): &(Id, Vec3)| {
                let at = over(at, by);
                let free = |(p, r): &(Vec3, i64)| off_way(*p, [at, at]) >= r + radius(id);
                others.iter().all(free) && leads_to(b, id, k.ground, at)
            };
            if !hands.iter().all(may) {
                continue;
            }
            planned += 1;
            let mut trial = k.planning_copy();
            let asked = Some((f.intent, f.soul));
            let rests = trial.set_down(tree, now, k.ground, to, back_to, asked, f.intent);
            let Some((node, rest, _)) = rests.ok().and(trial.hoist).map(|h| h.rest) else {
                continue;
            };
            if node == k.ground && rest.y - k.load.rest - (to.y + back_to.y) / 2 <= BARE {
                let way = Return::to(k.board, front, (to, back_to), now)?;
                return Some((way.from_far(), apart(front, to)));
            }
        }
        None
    }
}
