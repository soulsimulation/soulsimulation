//! #11485: a joined build that gets nothing done with the part its crew holds finds its own way out.
//!
//! Each step that can be refused has its own way on, which starts from that refusal. This one is under all of them and
//! asks only whether anything gets done, whatever the build says meanwhile ([`Engine::holds_still`]). It is counted anew
//! for each lift of a part, and as anything gets done.
//!
//! - **After [`BACK`]** the crew sets its part down where it stands, if it came [`CAME`] with it and may. Otherwise
//!   it carries it, still held, back to where it lay, or else to the nearest bare level ground within [`FAR`] that the
//!   build does not need, and sets it down there ([`Engine::looks_aside`]). Most steps have a way on of their own
//!   after a minute ([`crate::assembly::STALLED_CLEARABLE`]). That one knows more and goes first: a part carried off
//!   sooner was one that had almost come to its place. The place is then passed over until something about it changes,
//!   longer each time.
//! - **With no such ground** the build says so, once, and its ordinary step goes on being asked each pass, so it goes on
//!   as soon as that is let. The ground is looked over again after a minute, then after two, four and so on.
//!
//! Not while it waits for somebody from outside or for more members: that is its answer. Nobody lets go of anything for
//! it but that part, once it lies, and nobody who holds something is sent anywhere. Each time it acts, the record says
//! which step had failed and what is done (`souls:member-waiting`, [`BACKS_OUT`]).
use super::carried_aside::{moved, over_by, stretches_apart};
use super::required_leave::Return;
use super::stands_back::InHand;
use super::*;
use crate::assembly::{Stated, minutes_after};

/// How long nothing gets done before the crew puts its part down, µs of world time: past the minute after which most
/// steps go another way by themselves ([`crate::assembly::STALLED_CLEARABLE`]).
const BACK: Micros = 90_000_000;
static L27: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub(super) fn l27_none() -> bool {
    match L27.load(std::sync::atomic::Ordering::Relaxed) {
        0 => std::env::var_os("L27_NONE").is_some(),
        n => n == 2,
    }
}
/// How far a crew came with its part, µm, for the part to go down where it is: nearer than that it would only be taken up
/// again from the same place.
const CAME: i64 = 1_000_000;
/// How far off ground to set it down on is looked for, µm, and how far apart the rings of places are.
const FAR: i64 = 10_000_000;
const RING: i64 = 500_000;
/// The most places looked at, and the most rests planned, in one look; one look a second.
const PLACES: usize = 128;
const PLANS: usize = 8;
/// How much higher than its carriers' floor a part on bare ground may rest, µm.
const BARE: i64 = 10_000;
/// The name it has in the record.
const BACKS_OUT: &str = "member.backs-out";

/// A build that gets nothing done with one lift of a part.
pub(super) struct Stuck {
    lift: (Id, Micros),
    /// How often the ground was looked over in vain, and when it is again.
    rounds: u32,
    again: Micros,
    /// It is being looked over.
    looks: bool,
    /// What the build says once there was none, after its own words for the wait of this name.
    says: Option<(&'static str, String)>,
}

impl Stuck {
    fn new(lift: (Id, Micros)) -> Stuck {
        Stuck {
            lift,
            rounds: 0,
            again: 0,
            looks: false,
            says: None,
        }
    }
}

/// A wait's own words, `detail`, and after them, once, what the build `does` about it.
fn and_does(detail: &str, does: &str) -> String {
    match detail.ends_with(does) {
        true => detail.to_owned(),
        false => format!("{}; {does}", detail.trim_end_matches('.')),
    }
}

/// `detail` without what the build `does` about it ([`and_does`]).
fn own_words<'a>(detail: &'a str, does: &str) -> &'a str {
    let own = detail.strip_suffix(does).and_then(|d| d.strip_suffix("; "));
    own.unwrap_or(detail)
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
            (BuildWait::Refused(r, tested), Some((name, does))) if r.name == *name => {
                BuildWait::Refused(refusal(name, and_does(&r.detail, does)), tested)
            }
            (wait, _) => wait,
        }
    }

    /// What `build` does about the part it `holds` and gets no further with, after a pass over it.
    pub(super) fn backs_out(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        build: Id,
        holds: Option<InHand>,
        now: Micros,
    ) {
        let was = self.quiets.get_mut(&build).and_then(|q| q.stuck.take());
        let Some(holds) = holds else {
            return;
        };
        let was = was.filter(|s| s.lift == holds.lift && holds.still > 0);
        let mut s = was.unwrap_or_else(|| Stuck::new(holds.lift));
        if holds.still >= BACK && holds.stopped {
            self.carries_away(tree, b, (build, holds.crew), &mut s, (holds.still, now));
        }
        if let Some(quiet) = self.quiets.get_mut(&build) {
            quiet.stuck = Some(s);
        }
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
        let from = std::time::Instant::now();
        let far = self.asides.get(&crew).is_some_and(Aside::is_far);
        let goes = self.goes_aside(tree, b, crew, now, busy);
        if goes.is_some() && far {
            eprintln!("COST way {} bodies: {} us", b.runner.controller.ids().count(), from.elapsed().as_micros());
        }
        Some(match goes? {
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

    /// The step `build` gets no further with, as it says it.
    fn stopped_by(&self, build: Id) -> Stated {
        let said = self.build_waits.get(&build).map(BuildWait::said);
        let (refusal, tested) = said.unwrap_or_else(|| {
            let words = "no check says what is in the way";
            (refusal(quiet::NOTHING_DONE, words), None)
        });
        Stated { refusal, tested }
    }

    /// `crew`'s part is carried back to where it lay or away to free ground, or the build says that there is none.
    fn carries_away(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (build, crew): (Id, Id),
        s: &mut Stuck,
        (still, now): (Micros, Micros),
    ) {
        let goes = |e: &Self| e.asides.get(&crew).and_then(Aside::goes);
        if goes(self).is_some() || now < s.again || !self.walks_on(crew) {
            return;
        }
        let mut why = self.stopped_by(build);
        if let Some((_, does)) = &s.says {
            why.refusal.detail = own_words(&why.refusal.detail, does).to_owned();
        }
        let cause = Because::Stuck(!s.looks);
        self.looks_aside(tree, b, (build, crew), (why.clone(), None), cause, now);
        s.looks = true;
        if let Some(said) = goes(self) {
            s.says = None;
            let then = match self.takes_out(tree, crew) {
                true => "The build goes on with the rest",
                false => "The build takes another step first and comes back to this one later",
            };
            let does = format!("{}. {then}", said.detail);
            self.say_backs_out(tree, build, &why.refusal, &does, (still, now));
            self.held_as_before(crew);
            // The walk it got no further with is over: a carrier who walks on the spot for it would never be at rest.
            self.led.remove(&crew);
        } else if self.asides.get(&crew).is_some_and(Aside::looked_through) {
            s.looks = false;
            s.again = now + minutes_after(s.rounds) * 60_000_000;
            s.rounds += 1;
            if s.says.is_none() {
                let does = format!(
                    "{} stays in its crew's hands: no place was found within {} m where it can be set down, nor where it \
                     lay. The build goes on by itself once this has changed",
                    show(s.lift.0),
                    FAR / 1_000_000
                );
                self.say_backs_out(tree, build, &why.refusal, &does, (still, now));
                s.says = Some((why.refusal.name, does));
            }
        }
    }

    /// Whether `crew` can walk on with its part: also with one whose walk was broken off and which is kept in its hands,
    /// as somebody stands where it would come down or no ground near takes it ([`Engine::kept_from`]). Not with one on
    /// its way up or down, or that a restart holds.
    fn walks_on(&self, crew: Id) -> bool {
        self.kept.get(&crew).is_none_or(|(why, _)| {
            *why != RESTARTED
                && !self.owed.contains(&crew)
                && !self.probe_out(crew)
                && (self.carries.get(&crew)).is_some_and(|k| k.hoist.is_none() && k.span != 0)
        })
    }

    /// `crew` has its part as it had it on its walk, if it was kept in its hands since that was broken off.
    fn held_as_before(&mut self, crew: Id) {
        if self.kept.remove(&crew).is_some() {
            self.waiting_said.remove(&crew);
            self.load_said.remove(&crew);
            self.between.remove(&crew);
            self.no_ground.remove(&crew);
            self.no_break_off(crew);
        }
    }

    /// Says in the record that `build` got nothing done for `still`, `why`, and what it `does` about it.
    fn say_backs_out(
        &mut self,
        tree: &mut Tree,
        build: Id,
        why: &Refusal,
        does: &str,
        (still, now): (Micros, Micros),
    ) {
        // What that step tells a crew to do next is what the build does instead: nobody has to act on it.
        let what = why.detail.split("next: ").next().unwrap_or_default();
        let words = format!(
            "{does}. For {} s nothing had got done, stopped by {}: {}",
            still / 1_000_000,
            why.name,
            what.trim_end_matches([' ', ';', '.'])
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

    /// Where `crew` stands, if it came [`CAME`] with its part and it would come down there on bare level ground, on nobody
    /// and not on the spot of a part to come.
    pub(super) fn place_here(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
    ) -> Option<Return> {
        let c = &b.runner.controller;
        let k = self.carries.get(&crew)?;
        if apart(k.track.first()?.1, k.track.last()?.1) < CAME {
            return None;
        }
        let ((f, front), (_, back)) = self.ends_now(tree, c, crew)?;
        let lands = k.landing(front, back).ok()?;
        let plan = self.build_parent(tree, member_parent(tree, crew)?)?;
        let to_come = (self.open_points(tree, plan, k.ground)?.iter())
            .any(|(_, p)| stands_in(&lands, [p.x, p.z], 0));
        let rests = !to_come
            && self.beneath(tree, c, crew, now).is_empty()
            && self.rests_bare(tree, k, &f, (front, back), now);
        let way = rests.then(|| Return::to(k.board, front, (front, back), now))?;
        way.map(Return::led_farther)
    }

    pub(crate) fn l27_crew(&self) -> Option<Id> {
        (self.asides.iter()).find(|(_, a)| a.is_far()).map(|(c, _)| *c)
    }

    /// Trial: one search after another from this very state, each timed as `looks_aside` makes it.
    pub(crate) fn l27_direct(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        what: &str,
    ) {
        for (mode, how) in [(1u8, "as it is"), (2, "nothing found"), (3, "found far off")] {
            L27.store(mode, std::sync::atomic::Ordering::Relaxed);
            let (mut us, mut from, mut rounds, mut found) = (Vec::new(), None, 0, 0);
            while us.len() < 400 {
                let first = from.is_none();
                let mut far: Option<usize> = Some(from.unwrap_or(0));
                let t = std::time::Instant::now();
                std::hint::black_box(self.beneath(tree, &b.runner.controller, crew, now));
                let mut near = false;
                if first {
                    near = std::hint::black_box(self.place_here(tree, b, crew, now)).is_some();
                    if !near || mode != 1 {
                        let back = self.place_back_within(tree, b, (crew, true), now, &mut None);
                        near |= std::hint::black_box(back).is_some();
                    }
                    near &= mode == 1;
                }
                let got = near || self.place_far(tree, b, crew, now, (&[], &mut far)).is_some();
                us.push(t.elapsed().as_micros());
                found += usize::from(got);
                from = if got { None } else { far };
                rounds += usize::from(from.is_none());
            }
            us.sort_unstable();
            let (n, all) = (us.len(), us.iter().sum::<u128>());
            eprintln!(
                "COST direct {what}, {how}: {n} searches in {rounds} rounds, {found} found, longest {} us, 99 of 100 under {} us, middle {} us, mean {} us",
                us[n - 1], us[n * 99 / 100], us[n / 2], all / n as u128
            );
        }
        L27.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    /// Where on `ground` parts of `plan` are still to come.
    fn open_points(&self, tree: &Tree, plan: Id, ground: Id) -> Option<Vec<(u64, Vec3)>> {
        let (p, g) = tree.handle(plan).zip(tree.handle(ground))?;
        sim::ground::scene::slot_points(tree, p, g).ok()
    }

    /// Whether the load of `k`, set down by `f` with its ends at `to`, would rest level on the ground its crew stands on.
    fn rests_bare(
        &self,
        tree: &Tree,
        k: &Carry,
        f: &Member,
        (to, back_to): (Vec3, Vec3),
        now: Micros,
    ) -> bool {
        let mut trial = k.planning_copy();
        let asked = Some((f.intent, f.soul));
        let down = trial.set_down(tree, now, k.ground, to, back_to, asked, f.intent);
        let rest = down.ok().and(trial.hoist).map(|h| h.rest);
        rest.is_some_and(|(node, rest, _)| {
            node == k.ground && rest.y - k.load.rest - (to.y + back_to.y) / 2 <= BARE
        })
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
        let open = self.open_points(tree, plan, k.ground)?;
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
                || lays
                    .iter()
                    .any(|l| sim::activity::carry::overlap(&lands, l))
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
            if self.rests_bare(tree, k, &f, (to, back_to), now) && !l27_none() {
                let way = Return::to(k.board, front, (to, back_to), now)?;
                return Some((way.led_farther(), apart(front, to)));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{and_does, own_words};

    /// What a build does about a wait follows the words the wait has now, once, and comes off them again.
    #[test]
    fn i11485_what_a_build_does_follows_the_words_of_now() {
        let does = "ab:7 stays in its crew's hands. The build goes on by itself";
        for own in ["ab:3 stands in the way", "ab:4 stands in the way"] {
            let said = and_does(own, does);
            assert_eq!(said, format!("{own}; {does}"));
            assert_eq!(and_does(&said, does), said, "once");
            assert_eq!(own_words(&said, does), own);
        }
        assert_eq!(and_does("it would tip.", does), format!("it would tip; {does}"));
        assert_eq!(own_words("it would tip.", does), "it would tip.");
    }
}
