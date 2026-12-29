//! #9242: a crew of a joined build whose part can go neither on nor down, because somebody stands beneath it or it would
//! tip there, or whose carrier shuts somebody else's way while the crew itself waits, carries its part aside and sets it
//! down there.
//!
//! - **The place** is, for a part that would tip, where it lay ([`Engine::place_back`]); else the nearest that will do ([`Engine::place_aside`]): the whole crew moved over as it stands, in rings
//!   [`RING`] apart, sixteen ways round, out to [`FAR`]; away from the assembly first. Each holder's way there is ground it
//!   may stand on, nobody is in the way of the part or of its holders, nobody stands where it comes down, and it rests
//!   there by the ordinary set-down's own plan. First where it lies clear of the assembly's places, of the loose parts
//!   they take ([`Engine::loose_ways`]) and of where the next of them is laid down to be raised ([`Engine::lays`]), for
//!   it would shut their way there; then bare ground before a place on other things, where it lies too high to be
//!   stepped over and shuts off its own ends. One that would tip where it is laid down to be raised is set down clear of
//!   that ground too ([`Clear`]), or the next one brought there would tip on it. For the same reason none goes back to
//!   where it lay if a part still to come is laid down there: two parts, each on the other's ground, would go to and fro.
//! - **The way** is the one a leave carries a load back by ([`Engine::lead_there`]): the landing is judged first, off the
//!   clock, then the crew's ordinary walk is led, searched for room as a build's is, and stopped by whatever stops any.
//! - **When.** A crew stopped on its way goes aside once it has held its part there for [`GOES_BY`] more; at once where the
//!   build could not go on with the part left there ([`Engine::may_leave`]): too high for anybody to get to its ends again,
//!   or where another place is still to be filled from the ground. With no better place near, whatever its set-down is
//!   refused for, it looks farther off, and from close by again a second later, then after two, four, eight and sixteen.
//!   The part stays in hand until then; past [`WALKS`] ways only [`super::backs_out`] ends that.
//! - **Bounds.** One search in [`AGAIN`], [`PLANS`] rests planned in it, [`WALKS`] ways aside in one lift, for crews
//!   of two or more (#11082), at once where somebody beneath was asked aside and keeps that place. With no place, or past
//!   them, the crew holds, the build says who stands where, and the set-down is asked again each pass, as before.
//! - **A crew that gets no further** at all, whatever stopped it (#11485, [`super::backs_out`]), looks farther off, and
//!   for a way of any shape; also back to where it lay, whatever that ground is for, or nobody could ever let go of it.
//! - **After it** the part lies free and its place is passed over ([`Engine::passes_over`]) until what stopped it has
//!   moved: then the build takes the part up again by itself. With nothing else to go on with it does so for the time
//!   that passes too ([`Engine::tries_again`]): nobody else may be there to move what is waited for. Not where only
//!   something nobody can carry is in the way: that is looked at instead, and no part is lifted until it has changed.
//!
//! Nobody outside the build is moved or walked anywhere.
use super::required_leave::{Back, Return};
use super::*;
use crate::assembly::Stated;
use sim::activity::carry::Quad;

/// How far a crew carries its part aside at most, µm, and how far apart the rings of places are.
const FAR: i64 = 3_000_000;
const RING: i64 = 250_000;
/// The most rests planned in one search, and how long before the next, µs of world time.
const PLANS: usize = 8;
const AGAIN: Micros = 1_000_000;
/// The most ways aside one lift is led, so that nobody goes to and fro for good.
const WALKS: usize = 4;
/// How long a way aside may be held up before it is given up, µs of world time.
const STILL: Micros = 10_000_000;
/// How long a member of the build beneath the part has to step off by the build's own move first ([`Engine::send_off`]).
const STEPS_OFF: Micros = 5_000_000;
/// How long whoever or whatever stopped a crew on its way has to go first: with the half minute the way
/// was given ([`LED_GIVEN_UP`]) no longer than a refused put waits for a body, µs of world time.
const GOES_BY: Micros = crate::assembly::STALLED_CLEARABLE - LED_GIVEN_UP;
/// How much higher than its carriers' floor a part on bare ground may rest, µm.
const BARE: i64 = 10_000;
/// How long after their minute whoever was asked aside is taken to keep their place: one who is idle is led off first.
const KEEPS: Micros = 5_000_000;

/// How far apart the stretches `a` and `b` lie on the ground, µm: 0 where they cross.
pub(super) fn stretches_apart(a: [Vec3; 2], b: [Vec3; 2]) -> i64 {
    let side = |p: Vec3, [q, r]: [Vec3; 2]| {
        let d = |u: i64, v: i64| i128::from(u) - i128::from(v);
        (d(r.x, q.x) * d(p.z, q.z) - d(r.z, q.z) * d(p.x, q.x)).signum()
    };
    let split = |s: [Vec3; 2], by: [Vec3; 2]| side(s[0], by) * side(s[1], by) < 0;
    if split(a, b) && split(b, a) {
        return 0;
    }
    let ends = a.map(|p| off_way(p, b)).into_iter();
    ends.chain(b.map(|p| off_way(p, a))).min().unwrap_or(0)
}

/// One lift's ways aside.
pub(in crate::engine) struct Aside {
    /// The part and when its lift began: another lift starts anew.
    lift: (Id, Micros),
    /// What stopped the crew, and where the body it names stood: what its place is passed over with.
    why: (Stated, Option<Vec3>),
    /// What the build says while its crew is on its way.
    said: Refusal,
    way: Option<Return>,
    /// Where its front was led to so far.
    went: Vec<Vec3>,
    since: Micros,
    looked: Option<Micros>,
    /// Since when its crew is as near as it comes, with one of them not at rest.
    ends: Option<Micros>,
    /// How many ways aside it had, over the whole lift.
    ways: u64,
    /// It looks far off (#11485): where in that search the next look goes on. None once it was all looked through.
    far: Option<Option<usize>>,
    /// How often it looked through all of that in vain, its set-down refused.
    rounds: u32,
    /// Its crew gets no further with it at all ([`Because::Stuck`]).
    stuck: bool,
}

impl Aside {
    /// Whether it looked everywhere it looks far off, or had all its ways, and has none now.
    pub(super) fn looked_through(&self) -> bool {
        self.way.is_none() && (self.far == Some(None) || self.went.len() >= WALKS)
    }

    /// Whether it may look for a place now.
    fn may_look(&self, now: Micros) -> bool {
        self.went.len() < WALKS && self.looked.is_none_or(|t| now - t >= self.waits())
    }

    /// Whether it looks far off.
    pub(super) fn is_far(&self) -> bool {
        self.far.is_some()
    }

    /// How long after one look the next is, µs of world time: once all was looked through, longer each time.
    fn waits(&self) -> Micros {
        match self.far {
            Some(None) => AGAIN << self.rounds.min(4),
            _ => AGAIN,
        }
    }

    /// It looks far off from the start, at the places it was led to before as well: something may have changed. Not
    /// `any`: as if there were none.
    fn looks_far(&mut self, any: bool) {
        self.went.clear();
        self.far = Some(any.then_some(0));
    }

    /// What the build says while its crew has a way aside.
    pub(super) fn goes(&self) -> Option<Refusal> {
        self.way.as_ref().map(|_| self.said.clone())
    }
}

/// Whose turn it is to look far off (#11485). One look in a tick, however many builds are stuck, as one takes up to a
/// quarter of it. Whoever asks first in a tick has it at once. The tick after goes to whoever of the others looked longest
/// ago, so each of them gets its turn.
#[derive(Default)]
pub(in crate::engine) struct Turns {
    /// The tick of the last look.
    looked: Option<Micros>,
    asked: BTreeSet<(Micros, Id)>,
    next: Option<Id>,
}

impl Turns {
    /// Whether it is the turn of `crew`, which goes by `a`: asked for, if not.
    fn comes(&mut self, crew: Id, a: &Aside, now: Micros) -> bool {
        let comes = self.looked != Some(now) && self.next.is_none_or(|next| next == crew);
        match comes {
            true => (self.looked, self.next) = (Some(now), None),
            false => _ = self.asked.insert((a.looked.unwrap_or(a.since), crew)),
        }
        comes
    }

    /// Everybody has asked: whose turn is next.
    pub(super) fn go_on(&mut self) {
        self.next = std::mem::take(&mut self.asked)
            .first()
            .map(|(_, crew)| *crew);
    }
}

/// Why a crew looks for a place aside.
#[derive(Clone, Copy)]
pub(super) enum Because {
    /// Its set-down is refused where it stands; whoever is beneath it has this long to walk on first, as has whatever
    /// lies there.
    Refused(Micros),
    /// This one cannot walk on past one of its carriers.
    Lets(Id),
    /// It lay where another part of its build is laid down to be raised (#11574).
    Lay,
    /// Its crew gets no further with it, whatever the reason (#11485): farther off, and `true` from the start.
    Stuck(bool),
}

/// Of which ground a place aside is clear where parts to come are laid down to be raised.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clear {
    /// Of that of the other places, while there is such a place.
    IfItCan,
    /// Of that of the other places, or it is none.
    OfOthers,
    /// The same, and of that of its own place too: it would tip there, and so would the next one on it.
    OfAll,
}

/// The refusal to leave a part where the build could not go on with it ([`Engine::may_leave`]).
const NOT_LEFT: &str = "member.part-not-left";

/// Whether a set-down refused as `no` says would be taken a little aside: somebody is beneath, the part would tip, or the
/// build could not go on with it there.
pub(super) fn rests_elsewhere(no: &Refusal) -> bool {
    let names = [
        replica::edit::BURIES,
        sim::activity::carry::UNBALANCED,
        NOT_LEFT,
    ];
    names.contains(&no.name)
}

/// How long a crew stopped on its way waits before it looks for a place aside, its set-down refused there as `no` says:
/// what stopped it may go on, but nothing makes a place fit to leave a part at.
pub(super) fn goes_by(no: &Refusal) -> Micros {
    if no.name == NOT_LEFT { 0 } else { GOES_BY }
}

/// Whether a part whose underside comes to rest `up` µm over its carriers' floor, with its outline at `lands`, shuts off
/// its own two ends: it is too high to be stepped over there, and those who would take it up again stand, at `ends` by
/// their radius, within what everybody walks round. On bare ground it lies as any part in stock does.
fn shuts_itself(up: i64, load: &Load, lands: &Quad, ends: [(Vec3, i64); 2]) -> bool {
    up > BARE
        && up + 2 * load.rest > sim::ground::scene::STRIDE
        && (ends.iter()).any(|(p, r)| sim::ground::cut_round(lands, [p.x, p.z], *r / 1000))
}

/// What a crew with a way aside does this pass.
pub(super) enum Step {
    Walks(Place),
    Waits(Refusal),
    Rests(Stated, Option<Vec3>),
}

/// The offset, up to `far` µm, of way round `(cos, sin)` in thousandths.
pub(super) fn over_by((cos, sin): (i64, i64), far: i64) -> [i64; 2] {
    [far * cos / 1000, far * sin / 1000]
}

pub(super) fn moved(q: &Quad, by: [i64; 2]) -> Quad {
    q.map(|p| [p[0] + by[0], p[1] + by[1]])
}

/// Whether a part with its outline at `here` and its holders at `ends`, each with its radius, meets the body of radius
/// `r` at `p` on its straight way over by `by` (all µm). One already beneath it is met unless the part moves off it.
fn meets(here: &Quad, ends: [(Vec3, i64); 2], (p, r): ([i64; 2], i64), by: [i64; 2]) -> bool {
    let at = Vec3::new(p[0], 0, p[1]);
    let flat = |v: Vec3| Vec3::new(v.x, 0, v.z);
    let toward = |way: [Vec3; 2]| {
        let [x, z] = beside_line(at, way);
        x * i128::from(by[0]) + z * i128::from(by[1]) > 0
    };
    let [a, b] = ends.map(|(v, _)| flat(v));
    let part = if stands_in(here, p, r) {
        toward([a, b]) || beside_line(at, [a, b]) == [0, 0]
    } else {
        let n = (by[0].abs().max(by[1].abs()) / RING).max(1);
        (1..=n).any(|k| stands_in(&moved(here, by.map(|v| v * k / n)), p, r))
    };
    part || ends.iter().any(|end| holder_meets(*end, (p, r), by))
}

/// The same for one holder alone, who stands at `v` with its radius.
fn holder_meets((v, own): (Vec3, i64), (p, r): ([i64; 2], i64), by: [i64; 2]) -> bool {
    let (at, v) = (Vec3::new(p[0], 0, p[1]), Vec3::new(v.x, 0, v.z));
    let to = Vec3::new(v.x + by[0], 0, v.z + by[1]);
    let [x, z] = beside_line(at, [v, v]);
    off_way(at, [v, to]) < own + r && x * i128::from(by[0]) + z * i128::from(by[1]) > 0
}

impl Engine {
    /// The lift `crew` holds its part by.
    pub(super) fn lift_of(&self, crew: Id) -> Option<(Id, Micros)> {
        let k = self.carries.get(&crew)?;
        Some((k.board, k.track.first()?.0))
    }

    /// What `crew` does this pass in place of its ordinary step. None: its ordinary step is asked.
    pub(super) fn goes_aside(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> Option<Step> {
        if let Some(said) = self.lets_them_back(tree, crew, now) {
            return Some(Step::Waits(said));
        }
        let step = self.on_way_aside(tree, b, crew, now, busy);
        #[cfg(debug_assertions)]
        let step = step.or_else(|| Some(Step::Waits(self.stopped_in_test(tree, crew)?)));
        step
    }

    /// One pass of `crew` on its way aside. None when it has none.
    fn on_way_aside(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> Option<Step> {
        let mut a = self.asides.remove(&crew)?;
        if self.lift_of(crew) != Some(a.lift) {
            return None;
        }
        if a.way.is_none() {
            self.asides.insert(crew, a);
            return None;
        }
        let up = a.went.len() <= self.asides_up;
        let still = |w: &&mut Return| up || w.still_for(now) > STILL;
        let step = match self.lead_there(tree, b, (crew, now), busy, &mut a.way, |_, _| None) {
            Back::Go(place, ..) => match a.way.as_mut().filter(still) {
                Some(way) => {
                    way.give_up();
                    Step::Waits(a.said.clone())
                }
                None => Step::Walks(place),
            },
            Back::Looking | Back::Turning => Step::Waits(a.said.clone()),
            Back::Hold => {
                // #11082: one who cannot come to its place by the part walks on the spot, and would never be at rest.
                let late = now - *a.ends.get_or_insert(now) > STILL;
                if late {
                    self.led.remove(&crew);
                }
                let c = &b.runner.controller;
                let crew = self.activities.members(crew).unwrap_or_default();
                let still = |m: &Member| {
                    b.moving(m.body).is_none()
                        && c.body(m.body).is_some_and(|v| v.linear == Vec3::ZERO)
                };
                match late || crew.iter().all(still) {
                    true => Step::Rests(a.why.0.clone(), a.why.1),
                    false => Step::Waits(a.said.clone()),
                }
            }
        };
        self.asides.insert(crew, a);
        Some(step)
    }

    /// `crew`, held where it stands by `why` (the body it names stood at `why.1`), looks for a place aside, for `cause`.
    pub(super) fn looks_aside(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        why: (Stated, Option<Vec3>),
        cause: Because,
        now: Micros,
    ) {
        let ordinary = !matches!(cause, Because::Stuck(..));
        let Some(lift) = (self.lift_of(crew)).filter(|_| !(self.no_asides && ordinary)) else {
            return;
        };
        let was = self.asides.remove(&crew).filter(|a| a.lift == lift);
        let mut a = was.unwrap_or_else(|| Aside {
            lift,
            said: why.0.refusal.clone(),
            why: why.clone(),
            way: None,
            went: Vec::new(),
            since: now,
            looked: None,
            ends: None,
            ways: 0,
            far: None,
            rounds: 0,
            stuck: false,
        });
        a.stuck |= !ordinary;
        match cause {
            Because::Stuck(true) => {
                a.why = why;
                a.looks_far(!self.no_asides);
            }
            // (its refused set-down began again from close by meanwhile)
            Because::Stuck(false) if a.far.is_none() => a.far = Some(Some(0)),
            _ => {}
        }
        // A way it was on is over, or this would not be asked: with no other, the crew goes on with its ordinary part.
        a.way = None;
        if a.may_look(now) && (!a.is_far() || self.far_turns.comes(crew, &a, now)) {
            a.looked = Some(now);
            let below = self.beneath(tree, &b.runner.controller, crew, now);
            let members = self.activities.everyone(parent).unwrap_or_default();
            let ours = |id: &Id| members.iter().any(|m| m.body == *id);
            // #11082: who was asked to go and keeps that place is not waited for, by however many hold the part.
            let keeps = |id: &Id| self.asked_aside.keeps_there(parent, *id, now - KEEPS);
            let kept = below.iter().any(keeps);
            let first = match cause {
                Because::Refused(_) if kept => 0,
                Because::Refused(most) if below.iter().any(ours) => most.max(STEPS_OFF),
                Because::Refused(most) => most,
                Because::Lets(_) | Because::Lay | Because::Stuck(..) => 0,
            };
            if now - a.since < first {
                self.asides.insert(crew, a);
                return;
            }
            let refused = matches!(cause, Because::Refused(_));
            if refused && a.far == Some(None) {
                (a.far, a.rounds) = (None, a.rounds + 1);
            }
            // #6503: a part that would tip goes back to where it lay, while it can.
            let tips = a.why.0.refusal.name == sim::activity::carry::UNBALANCED;
            let first = a.far == Some(Some(0));
            let new = |w: &Return| !a.went.iter().any(|p| apart(*p, w.front) < RING);
            let here = (first.then(|| self.place_here(tree, b, crew, now)).flatten()).filter(new);
            let stays = here.is_some();
            let tips_there = tips && refused && !a.stuck;
            // Not where another part would only tip on it in turn, while its crew gets on at all.
            let goes_back =
                (tips_there || first) && (a.stuck || !self.lay_where_one_goes(tree, crew));
            let back = || {
                goes_back
                    .then(|| self.place_back_within(tree, b, (crew, first), now, &mut None))
                    .flatten()
                    .filter(new)
            };
            let way = match here.or_else(back) {
                Some(way) => Some((way, None)),
                None => match &mut a.far {
                    Some(from) => self.place_far(tree, b, crew, now, (&a.went, from)),
                    None => {
                        let clear = match cause {
                            Because::Lay => Clear::OfOthers,
                            _ if tips_there => Clear::OfAll,
                            _ => Clear::IfItCan,
                        };
                        self.place_aside(tree, b, crew, now, (&a.went, clear))
                    }
                }
                .map(|(w, far)| (w, Some(far))),
            };
            // #9242: with no place near, whatever refuses its set-down, the next look is farther off, on bare ground.
            if way.is_none() && refused && a.far.is_none() {
                a.far = Some(Some(0));
            }
            if let Some((mut way, far)) = way {
                way.aside = true;
                a.ways += 1;
                way.nth = a.ways;
                if stays {
                    way.give_up();
                }
                // Looked for from where it stands: from elsewhere, all of it anew.
                (a.far, a.rounds) = (a.far.map(|_| Some(0)), 0);
                let who = |ids: &BTreeSet<Id>| {
                    let seen = ids.iter().all(|id| self.open_obstacle(tree, *id));
                    match seen {
                        true => named(tree, ids),
                        false => "somebody".to_owned(),
                    }
                };
                let part = show(lift.0);
                let cause = match cause {
                    Because::Lets(id) => {
                        format!("{} cannot walk on past its carriers", who(&[id].into()))
                    }
                    Because::Lay => super::lies_there::LAY.to_owned(),
                    Because::Stuck(..) => "its crew gets no further with it".to_owned(),
                    _ if below.is_empty() => {
                        match self.may_leave(tree, &b.runner.controller, crew, now) {
                            Err(no) => no.detail,
                            Ok(()) => "it would tip where it is held".to_owned(),
                        }
                    }
                    _ => format!("{} where it would rest", who(&below)),
                };
                let lies = self.lies.get(&crew).filter(|_| tips);
                let lies = lies.map_or("", |l| l.said());
                let to = far.map_or("back to where it lay".to_owned(), |far| {
                    format!("{} mm aside", far / 1000)
                });
                let does = match stays {
                    true => "sets it down where it is".to_owned(),
                    false => format!("carries it {to} and sets it down there"),
                };
                a.said = refusal(
                    a.why.0.refusal.name,
                    format!("{part}: {cause}. Its crew {does}{lies}"),
                );
                a.went.push(way.front);
                (a.way, a.ends) = (Some(way), None);
            }
        }
        self.asides.insert(crew, a);
    }

    /// A crew back on its feet beside, or as near as it came: its part is set down there, and its place passed over with
    /// what had stopped it. Refused there too, another way is looked for, within the lift's own count.
    pub(super) fn rests_aside(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        why: (Stated, Option<Vec3>),
        now: Micros,
    ) -> Refusal {
        let first = self.activities.members(crew).and_then(|m| m.first());
        let Some(m) = first.cloned() else {
            return why.0.refusal;
        };
        let a = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        // One that found no way aside at all sets its part down again where it lay.
        let led = (self.asides.get(&crew)).is_some_and(|a| !a.went.is_empty());
        let left = match led {
            true => self.may_leave(tree, c, crew, now),
            false => Ok(()),
        };
        if let Err(no) = left.and_then(|()| self.act(tree, c, &mut b.slots, &b.town, &a, now)) {
            self.looks_aside(tree, b, (parent, crew), why, Because::Refused(0), now);
            return no;
        }
        // Taken is not yet going down: where it would rest is judged off the clock first, and asked again meanwhile. A part
        // taken out of a plan has no place that waits for it.
        let lowers = self.carries.get(&crew).is_some_and(|k| k.lowering());
        let place = goal_of(tree, crew).filter(|_| lowers && !self.takes_out(tree, crew));
        let Some(place) = place else {
            let said = self.asides.get(&crew).map(|a| a.said.clone());
            return said.unwrap_or(why.0.refusal);
        };
        // One that would tip at its place waits for what lies there, wherever it was carried ([`Engine::passes_over`]).
        let tips = why.0.refusal.name == sim::activity::carry::UNBALANCED;
        let by_way = |a: &Aside| a.is_far() && (a.stuck || !tips);
        if self.asides.get(&crew).is_some_and(by_way) {
            return self.over_until_changed(tree, b, (parent, crew), (&m, place), why, now);
        }
        self.passes_over(tree, (parent, crew), place, why, now)
    }

    /// #9242: somebody of no crew of build `parent` who walks and has come no nearer for some seconds because a carrier of
    /// `crew` stands on their line, while the crew itself waits: `crew` looks for a place aside to let them by.
    pub(super) fn lets_by(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        now: Micros,
    ) {
        // Asked once in a while, not each tick: who is stopped has been for some seconds.
        if now.rem_euclid(AGAIN) >= skills::close::TICK {
            return;
        }
        // A crew that has nothing refused to it goes on by itself.
        let waits = matches!(
            self.build_waits.get(&parent),
            Some(BuildWait::Refused(..) | BuildWait::Held(..) | BuildWait::Off { .. })
        );
        if !waits || self.lift_of(crew).is_none() {
            return;
        }
        let c = &b.runner.controller;
        let holds = |id| {
            let crew = self.activities.members(crew).unwrap_or_default();
            crew.iter().any(|m| m.body == id)
        };
        let ours = self.activities.everyone(parent).unwrap_or_default();
        let stopped = (b.runner.running_bodies().into_iter())
            .filter(|id| !ours.iter().any(|m| m.body == *id))
            .find(|id| {
                let by = b.unstuck.ladder.closers(&b.runner, &b.town, *id);
                by.is_some_and(|by| by.iter().any(|(on, ..)| holds(*on)))
            });
        let Some(who) = stopped else {
            return;
        };
        let seen = self.visible_beside(tree, parent, who);
        let at = c.body(who).filter(|_| seen).map(|m| m.pose.position);
        let why = Stated {
            refusal: refusal(
                "member.way-given",
                format!(
                    "{} was carried aside so that {} could walk on",
                    show(self.lift_of(crew).map_or(crew, |l| l.0)),
                    if seen {
                        show(who)
                    } else {
                        "somebody".to_owned()
                    }
                ),
            ),
            tested: seen.then_some(sim::activity::Tested::Body(who)),
        };
        self.looks_aside(tree, b, (parent, crew), (why, at), Because::Lets(who), now);
    }

    /// #9242: `build`, with nobody of it at work, waits. Where each of the places it could go on at is passed over until
    /// something is moved, one of them is tried again after a while as well ([`crate::assembly::Assembly::goes_by_time`]),
    /// but for those that only something nobody can carry is in the way of.
    pub(super) fn tries_again(&mut self, tree: &Tree, build: Id, now: Micros) {
        let waits = matches!(self.build_waits.get(&build), Some(BuildWait::Refused(..)));
        let plan = self.build_parent(tree, build).filter(|_| waits);
        // (asked first: what is open is read from the whole plan)
        let untimed = |p: &Id| self.asm.as_ref().is_some_and(|a| a.has_untimed(*p));
        let Some(plan) = plan.filter(untimed) else {
            return;
        };
        if self.crew_at_work(tree, build).is_some() {
            return;
        }
        let Some(asm) = self.asm.as_mut() else {
            return;
        };
        let open = asm.structure().waits(tree, plan).unwrap_or_default();
        let open = open.into_iter().filter(|(_, needs)| needs.is_empty());
        asm.goes_by_time(plan, &open.map(|(slot, _)| slot).collect(), now);
    }

    /// #9242: whether `crew` may leave its part where it holds it, short of its place: where somebody can take it up again,
    /// and not where another place of the plan is still to be filled from the ground. The build would have shut itself in,
    /// for good. Where the part was taken up is always such a place. Asked before every set-down short of the place, but not
    /// before one that ends a hold.
    pub(super) fn may_leave(&self, tree: &Tree, c: &Controller, crew: Id, now: Micros) -> R<()> {
        let read = || {
            let k = self.carries.get(&crew)?;
            let (plan, own) = goal_of(tree, crew).filter(|_| !self.takes_out(tree, crew))?;
            let ((f, front), (h, back)) = self.ends_now(tree, c, crew)?;
            let lands = k.landing(front, back).ok()?;
            let mut trial = k.planning_copy();
            let asked = Some((f.intent, f.soul));
            let down = trial.set_down(tree, now, k.ground, front, back, asked, f.intent);
            let (_, rest, _) = down.ok().and(trial.hoist)?.rest;
            // Where it was taken up somebody did get to it: on the pile it goes back to, too.
            let lay = sim::activity::carry::origin(tree, k.board)?;
            let near = apart(lay.position, rest) <= sim::activity::carry::ORIGIN_NEAR;
            if lay.frame.node == k.ground && near && (lay.position.y - rest.y).abs() <= BARE {
                return None;
            }
            let part = show(k.board);
            let raised = self.raised(tree, k.ground, (plan, own));
            let over = |(_, p): &&(u64, Vec3)| stands_in(&lands, [p.x, p.z], 0);
            if let Some((slot, _)) = raised.iter().find(over) {
                return Some(format!(
                    "{part} would lie where place {slot} is still to be filled"
                ));
            }
            let up = rest.y - k.load.rest - (front.y + back.y) / 2;
            let ends =
                [(front, f.body), (back, h.body)].map(|(p, id)| (p, class_radius(c, id) * 1000));
            shuts_itself(up, &k.load, &lands, ends).then(|| {
                format!("{part} would lie too high here for anybody to get to its ends again")
            })
        };
        match read() {
            Some(why) => Err(refusal(NOT_LEFT, why)),
            None => Ok(()),
        }
    }

    /// The open places of `plan`, but for `own`, whose parts are raised from `ground`.
    fn raised(&self, tree: &Tree, ground: Id, (plan, own): (Id, u64)) -> Vec<(u64, Vec3)> {
        let read = || {
            let (ph, gh) = tree.handle(plan).zip(tree.handle(ground))?;
            let slots = &self.rules.kinds.get(tree.node(ph)?.kind().as_str())?.slots;
            let mut open = sim::ground::scene::slot_points(tree, ph, gh).ok()?;
            open.retain(|(slot, _)| {
                let kinds = slots.get(slot).filter(|_| *slot != own);
                kinds.is_some_and(|k| k.iter().any(|k| self.raise_specs.contains_key(k)))
            });
            Some(open)
        };
        read().unwrap_or_default()
    }

    /// Who stands where `crew`'s part would come down now, of those who do not hold it.
    pub(super) fn beneath(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> BTreeSet<Id> {
        let read = || {
            let k = self.carries.get(&crew)?;
            let ((_, front), (_, back)) = self.ends_now(tree, c, crew)?;
            let outline = k.landing(front, back).ok()?;
            let members = self.activities.members(crew)?;
            let holders: Vec<Id> = members.iter().map(|m| m.body).collect();
            let points = self.slot_points();
            let places = carry_room::PlacesNow {
                points: &*points,
                now,
            };
            let on = (k.ground, (front.y + back.y) / 2);
            Some(under(c, tree, on, &outline, &holders, places))
        };
        read().unwrap_or_default()
    }

    /// Where the parts that are raised at the open places of `plan`, `but` for one of them, are laid down for it now: their
    /// outlines.
    pub(in crate::engine) fn lays(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, but): (Id, Option<u64>),
    ) -> Vec<Quad> {
        let of = || {
            let ph = tree.handle(plan)?;
            let node = tree.node(ph)?;
            let slots = &self.rules.kinds.get(node.kind().as_str())?.slots;
            let filled: BTreeSet<u64> = (tree.children(ph).unwrap_or(&[]).iter())
                .filter_map(|h| tree.node(*h)?.slot())
                .collect();
            let open = slots
                .iter()
                .filter(|(k, _)| Some(**k) != but && !filled.contains(k));
            let lays = open.flat_map(|(k, kinds)| kinds.iter().map(move |kind| (*k, kind)));
            let lay = |(k, kind): (u64, &String)| self.lay_at(tree, ground, (plan, k), kind);
            Some(lays.filter_map(lay).collect())
        };
        of().unwrap_or_default()
    }

    /// Where a part of `kind` is laid down to be raised at `place`: its outline. None for one that is not raised.
    fn lay_at(&self, tree: &Tree, ground: Id, place: (Id, u64), kind: &str) -> Option<Quad> {
        let (spec, load) = (*self.raise_specs.get(kind)?, self.loads.get(kind)?);
        let at = (self.member_raise_lay(tree, ground, place, kind, spec, load)).ok()?;
        sim::activity::carry::resting_outline(load, load.lying(at.0).ok()?).ok()
    }

    /// Whether `crew` took its part up from ground where a part is laid down to be raised at an open place, its own too.
    fn lay_where_one_goes(&self, tree: &Tree, crew: Id) -> bool {
        let read = || {
            let k = self.carries.get(&crew)?;
            let (plan, _) = goal_of(tree, crew)?;
            let from =
                sim::activity::carry::origin(tree, k.board).filter(|o| o.frame.node == k.ground)?;
            let lay = k.load.lying((from.position, from.orientation)).ok()?;
            let lay = sim::activity::carry::resting_outline(&k.load, lay).ok()?;
            let mut goes = self.lays(tree, k.ground, (plan, None)).into_iter();
            Some(goes.any(|l| sim::activity::carry::overlap(&lay, &l)))
        };
        read().unwrap_or(false)
    }

    /// The outlines of the things that lie loose on the ground of the carry `k` about `at`, `about` µm off or a little
    /// more, but for its own part.
    fn lie_there(&self, tree: &Tree, k: &Carry, at: Vec3, about: i64) -> Vec<Quad> {
        let Some(g) = tree.handle(k.ground) else {
            return Vec::new();
        };
        let near = tree.children(g).unwrap_or(&[]).iter().filter(|h| {
            let n = tree.node(**h).filter(|n| n.id() != k.board);
            let place = n.and_then(|n| n.place());
            place.is_some_and(|p| apart(p.position, at) <= 2 * about)
        });
        let boxes = near.filter_map(|h| sim::ground::scene::solids_under(tree, *h, g).ok());
        let lying = boxes.flatten().filter(|s| s.lying);
        lying.map(|s| s.ring).collect()
    }

    /// The nearest place aside for `crew` and its part (the module's notes), none of them near one of `went`, and how
    /// far off it is, µm. `clear`: of which ground where parts to come are laid down.
    fn place_aside(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        (went, clear): (&[Vec3], Clear),
    ) -> Option<(Return, i64)> {
        if self.test_no_ground.is_some() {
            return None;
        }
        let c = &b.runner.controller;
        let k = self.carries.get(&crew)?;
        let all = self.bound_crew(tree, k)?.crew;
        let ((f, front), (h, back)) = self.ends_now(tree, c, crew)?;
        let beside = all.iter().filter(|m| ![f.body, h.body].contains(&m.body));
        let beside: Option<Vec<(Id, Vec3)>> = beside
            .map(|m| Some((m.body, stands_on(tree, c, k.ground, m.body).ok()?)))
            .collect();
        let beside = beside?;
        let here = k.landing(front, back).ok()?;
        let radius = |id| class_radius(c, id) * 1000;
        let ends = [(front, radius(f.body)), (back, radius(h.body))];
        let half = k.load.half;
        let about = FAR + 2 * half.x.max(half.y).max(half.z);
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let level = (front.y + back.y) / 2;
        let on = Onto::with_places(k.ground, places);
        let bodies: Vec<([i64; 2], i64)> = (c.ids())
            .filter(|id| !all.iter().any(|m| m.body == *id))
            .filter_map(|id| Some((beside_in(tree, c, (&on, level), id)?, radius(id))))
            .filter(|(p, r)| off_way(Vec3::new(p[0], 0, p[1]), [front, back]) <= about + r)
            .collect();
        // Away from the assembly first, and never over a place of it while there is another.
        let plan = goal_of(tree, crew).and_then(|g| tree.handle(g.0));
        let open: Vec<Vec3> = plan
            .zip(tree.handle(k.ground))
            .and_then(|(p, g)| sim::ground::scene::slot_points(tree, p, g).ok())
            .map(|v| v.into_iter().map(|(_, p)| p).collect())
            .unwrap_or_default();
        let n = i64::try_from(open.len()).ok()?.max(1);
        let middle = open.iter().fold(Vec3::ZERO, |m, p| {
            Vec3::new(m.x + p.x / n, 0, m.z + p.z / n)
        });
        let over = |p: Vec3, by: [i64; 2]| Vec3::new(p.x + by[0], p.y, p.z + by[1]);
        let mut work: Vec<Way> = (open.iter()).map(|p| ([*p, *p], STEP_CLEAR_WORK)).collect();
        if let Some((plan, _)) = goal_of(tree, crew)
            && (self.loose_ways(tree, plan, k.ground, Some(k.board), &mut work)).is_some()
        {
            // The part itself, put first, is on its way with them.
            work.remove(0);
        }
        let but = |own: u64| (clear != Clear::OfAll).then_some(own);
        let lays = goal_of(tree, crew).map(|(p, own)| self.lays(tree, k.ground, (p, but(own))));
        let lays = lays.unwrap_or_default();
        // 0 where the part shuts nobody's way to go on with the assembly, 1 where it only lies near one, 2 where it lies
        // on the spot of a part to come.
        let shuts = |by: [i64; 2]| {
            let (lands, part) = (moved(&here, by), [over(front, by), over(back, by)]);
            if (lays.iter()).any(|l| sim::activity::carry::overlap(&lands, l)) {
                return 2;
            }
            let near = |(w, off): &Way| stretches_apart(part, *w) < *off;
            usize::from(work.iter().any(near))
        };
        let mut ways = ROUND;
        ways.sort_by_key(|w| std::cmp::Reverse(apart(over(front, over_by(*w, RING)), middle)));
        let rings = (1..=FAR / RING).flat_map(|ring| ways.map(|w| over_by(w, ring * RING)));
        // Whether the part would come down on another: it lies high there, and nobody gets to its ends to take it up again.
        let others = self.lie_there(tree, k, front, about);
        let on_another = |by: [i64; 2]| {
            let lands = moved(&here, by);
            (others.iter()).any(|o| sim::activity::carry::overlap(&lands, o))
        };
        let mut rings: Vec<_> = rings.map(|by| (shuts(by), on_another(by), by)).collect();
        rings.sort_by_key(|r| (r.0 == 2, r.1, r.0));
        rings.retain(|r| clear == Clear::IfItCan || r.0 < 2);
        let raised = goal_of(tree, crew).map(|goal| self.raised(tree, k.ground, goal));
        let raised = raised.unwrap_or_default();
        // Not all plans go to the first of them, so that some are left for the nearest of the others.
        let (mut planned, mut other) = (0, None);
        for (shut, _, by) in rings {
            let (to, back_to) = (over(front, by), over(back, by));
            let lands = moved(&here, by);
            let barred = |(id, at): &(Id, Vec3)| {
                let meets =
                    |&(p, r): &([i64; 2], i64)| holder_meets((*at, radius(*id)), (p, r), by);
                bodies.iter().any(meets)
                    || !way_is_ground(c, &b.town, k.ground, *id, *at, over(*at, by))
            };
            if went.iter().any(|p| apart(*p, to) < RING)
                || beside.iter().any(barred)
                || (bodies.iter())
                    .any(|&(p, r)| stands_in(&lands, p, r) || meets(&here, ends, (p, r), by))
                || !way_is_ground(c, &b.town, k.ground, f.body, front, to)
                || !way_is_ground(c, &b.town, k.ground, h.body, back, back_to)
            {
                continue;
            }
            let to_fill = |(_, p): &(u64, Vec3)| stands_in(&lands, [p.x, p.z], 0);
            if planned >= PLANS * (shut + 1) / 3 || raised.iter().any(to_fill) {
                continue;
            }
            planned += 1;
            let mut trial = k.planning_copy();
            let asked = Some((f.intent, f.soul));
            if trial
                .set_down(tree, now, k.ground, to, back_to, asked, f.intent)
                .is_err()
            {
                continue;
            }
            let Some((node, rest, _)) = trial.hoist.map(|h| h.rest) else {
                continue;
            };
            if node != k.ground {
                continue;
            }
            let up = rest.y - k.load.rest - (to.y + back_to.y) / 2;
            // #9242: nor one where nobody would get to its ends to take it up again.
            if shuts_itself(up, &k.load, &lands, ends.map(|(p, r)| (over(p, by), r))) {
                continue;
            }
            let far = apart(front, to);
            let way = Return::to(k.board, front, (to, back_to), now).map(|w| (w, far));
            if up <= BARE && !open.iter().any(|p| stands_in(&lands, [p.x, p.z], 0)) {
                return way;
            }
            other = other.or(way);
        }
        other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part 2 m long along x, 0.2 m wide, its holders 1.2 m off its middle, and a body beside it.
    fn part() -> (Quad, [(Vec3, i64); 2]) {
        let m = 1_000_000;
        let outline = [[-m, -m / 10], [m, -m / 10], [m, m / 10], [-m, m / 10]];
        let ends = [1_200_000, -1_200_000].map(|x| (Vec3::new(x, 0, 0), 280_000));
        (outline, ends)
    }

    /// #9242: how far a part would lie from a loose one: nothing where they cross, else from the nearest end.
    #[test]
    fn i9242_two_stretches_that_cross_are_not_apart() {
        let at = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
        let part = [at(-1_000, 0), at(1_000, 0)];
        assert_eq!(stretches_apart(part, [at(0, -500), at(0, 2_000)]), 0);
        assert_eq!(stretches_apart(part, [at(0, 700), at(0, 2_000)]), 700_000);
        assert_eq!(stretches_apart(part, [at(4_000, 400); 2]), 3_026_549);
        assert_eq!(stretches_apart(part, [at(200, 900); 2]), 900_000);
    }

    /// Which of `crews` builds, all stopped in the same tick, look far off in which of `ticks`, each asking as it may.
    fn looks_of(crews: u64, ticks: u64) -> Vec<(u64, u64)> {
        let id = |k| Id::new(replica::ids::Scope([7; 16]), k).unwrap();
        let stopped = refusal("test.stopped", "no step of this lift is let");
        let aside = |k| Aside {
            lift: (id(100 + k), 0),
            why: (
                Stated {
                    refusal: stopped.clone(),
                    tested: None,
                },
                None,
            ),
            said: stopped.clone(),
            way: None,
            went: Vec::new(),
            since: 0,
            looked: None,
            ends: None,
            ways: 0,
            far: Some(Some(0)),
            rounds: 0,
            stuck: true,
        };
        let mut all: Vec<(u64, Aside)> = (1..=crews).map(|k| (k, aside(k))).collect();
        let (mut turns, mut looks) = (Turns::default(), Vec::new());
        for tick in 0..ticks {
            let now = tick as Micros * 50_000;
            for (k, a) in &mut all {
                if a.may_look(now) && turns.comes(id(*k), a, now) {
                    a.looked = Some(now);
                    looks.push((tick, *k));
                }
            }
            turns.go_on();
        }
        looks
    }

    /// #11485: one stuck build looks in the tick it asks in, once a second. Of two, the second looks a tick later.
    #[test]
    fn i11485_one_stuck_crew_looks_at_once_and_a_second_one_a_tick_later() {
        assert_eq!(looks_of(1, 50), [(0, 1), (20, 1), (40, 1)]);
        assert_eq!(looks_of(2, 30), [(0, 1), (1, 2), (20, 1), (21, 2)]);
    }

    /// #11485: thirty builds that stop in the same tick are more than the ticks between two looks of one. One looks in a
    /// tick, each gets its turn, and none waits longer than one round of all; the same when the same happens again.
    #[test]
    fn i11485_thirty_stuck_crews_look_one_in_a_tick_and_each_in_its_turn() {
        let looks = looks_of(30, 600);
        assert_eq!(looks, looks_of(30, 600));
        assert!(looks.windows(2).all(|w| w[0].0 < w[1].0), "one in a tick");
        for crew in 1..=30 {
            let own = looks.iter().filter(|(_, k)| *k == crew);
            let own: Vec<u64> = own.map(|(tick, _)| *tick).collect();
            assert!(own[0] <= 30 && (19..=21).contains(&own.len()), "{own:?}");
            assert!(own.windows(2).all(|w| w[1] - w[0] <= 30), "{own:?}");
        }
    }

    /// #9242: with no ground near or far the next look is a second on, then two, and never more than sixteen.
    #[test]
    fn i9242_a_crew_with_no_ground_anywhere_looks_again_ever_more_seldom() {
        let mut a = Aside {
            lift: (Id::new(replica::ids::Scope([7; 16]), 1).unwrap(), 0),
            why: (
                Stated {
                    refusal: refusal(NOT_LEFT, ""),
                    tested: None,
                },
                None,
            ),
            said: refusal(NOT_LEFT, ""),
            way: None,
            went: Vec::new(),
            since: 0,
            looked: None,
            ends: None,
            ways: 0,
            far: Some(Some(128)),
            rounds: 3,
            stuck: false,
        };
        assert_eq!(a.waits(), AGAIN);
        a.far = Some(None);
        let waits = [0, 1, 2, 3, 4, 9].map(|n| {
            a.rounds = n;
            a.waits() / AGAIN
        });
        assert_eq!(waits, [1, 2, 4, 8, 16, 16]);
        assert!(a.looked_through());
    }

    /// #9242: a part that rests on others shuts off its own ends where its top is over what a walker steps over and its
    /// holders stand right beyond them; not on bare ground, however high it is, nor where they stand well off.
    #[test]
    fn i9242_a_part_shuts_off_its_own_ends_where_it_lies_high_on_others() {
        let (here, _) = part();
        let load = Load {
            rest: 38_000,
            ..Load::board()
        };
        let ends = |off: i64| [1, -1].map(|k| (Vec3::new(k * (1_000_000 + off), 0, 0), 280_000));
        let shuts = |up: i64, off: i64| shuts_itself(up * 1000, &load, &here, ends(off));
        assert!(shuts(102, 31_000));
        assert!(!shuts(0, 31_000));
        assert!(!shuts(30, 31_000));
        assert!(!shuts(102, 600_000));
        let high = Load {
            rest: 400_000,
            ..Load::board()
        };
        assert!(!shuts_itself(0, &high, &here, ends(31_000)));
    }

    /// #9242: a part moves off somebody beneath it, never on over them, and past nobody who stands on its way.
    #[test]
    fn i9242_a_part_is_carried_off_whoever_is_beneath_it_and_over_nobody() {
        let (here, ends) = part();
        let met = |p: [i64; 2], by: [i64; 2]| meets(&here, ends, (p, 280_000), by);
        // Beneath its near edge: away from them is free, on over them is not.
        assert!(stands_in(&here, [0, 250_000], 280_000));
        assert!(!met([0, 250_000], [0, -500_000]));
        assert!(met([0, 250_000], [0, 500_000]));
        // Right beneath its middle there is no side to move off to.
        assert!(met([0, 0], [0, -500_000]));
        // Somebody clear of it on its way, and the same body on the other side of it.
        assert!(!stands_in(&here, [0, 900_000], 280_000));
        assert!(met([0, 900_000], [0, 1_000_000]));
        assert!(!met([0, 900_000], [0, -1_000_000]));
        // Somebody in a holder's way, clear of the part's own.
        assert!(met([2_000_000, 0], [1_000_000, 0]));
        assert!(!met([2_000_000, 0], [-1_000_000, 0]));
    }
}
