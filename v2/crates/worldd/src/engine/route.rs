//! #6034: how a build's crew walks its part to where it goes in, with room for the part on the way.
//!
//! A crew that stands with its part and is about to be sent on asks first whether its one walk there is clear, as each
//! step of it will be judged ([`room::walk_clear`]). When it is not, or when its load would meet something with its back
//! one a little behind, as it really goes ([`room::walk_clear_trailing`], #11678), the way thread searches one
//! ([`CrewAsk`]), once, while the crew stands and waits; nothing is asked again while it does. One in its way who holds
//! something and still moves their feet it waits for ([`Engine::shifts_in_the_way`]). Then:
//!
//! - **A way** is walked pose by pose, each pose one walk with its heading. Before each the walk is checked again as
//!   things are then, so a post that has come since or a crew that stopped short has it searched afresh, at most
//!   [`TRIES`] times a lift.
//! - **No way,** proven or not found within the search's tries, and nothing it read has changed: the crew sets its part
//!   down and the place is passed over ([`crate::assembly::Assembly::skip_no_way`]), its reason saying which of the two
//!   and what is in the way, so the build goes on with another.
//!
//! A body that may walk off is no part of the question: the walk waits for it. One that holds a part up stands still
//! and is ([`room::Standing`]). So is one who was asked aside and keeps its place (#11082), and one
//! asleep, whom nobody moves (#11441): the crew goes round it.
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use replica::effects::Refusal;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use sim::activity::Tested;
use sim::activity::carry::room::{self, Ask, Standing, Stop};
use sim::activity::carry::trail::trailing;
use sim::activity::carry::turn::Ends;
use sim::activity::carry::{Carry, Fixed, Quad};
use sim::controller::{Controller, Stance};

use crate::assembly::Stated;
use crate::bodies::ON_PLACE;

use super::{Engine, body_class, body_room, class_radius, holds_on};
use skills::route::AT_SPOT;

/// How often a crew's way is searched in one lift.
const TRIES: u32 = 3;
/// How far the back of a crew may be from its place at a pose for the crew to stand at it, µm.
const BACK_NEAR: i64 = 3 * AT_SPOT;
/// How far a crew may be from its last pose, its back from its place behind the front and its front from its point, before
/// it turns and goes there once more, µm: a part is set in from the very spot that was worked out for it.
const SQUARE: i64 = 10_000;
/// How far from what a crew builds those who lie there are read, µm: past where its parts lie, and always the same, so that
/// nobody who lies down at the other end of the ground costs a crew one of its searches.
const LIE_ABOUT: i64 = 50_000_000;

/// A crew's way to be searched off the clock: asked by crew `crew` as its `number`th question of the engine.
pub struct CrewAsk {
    pub crew: Id,
    number: u64,
    ask: Ask,
    fixed: Arc<Fixed>,
    search: room::Search,
}

/// The way found ([`room::room_way`]), or why there is none and what is in the way ([`room::stopped_by`]).
pub type CrewWay = Result<Vec<Ends>, (Refusal, Option<Stop>)>;

impl CrewAsk {
    /// A slice of its search ([`room::SLICE`]): the way or why there is none, once that is known.
    pub fn go_on(&mut self) -> Option<CrewWay> {
        let said = self.search.go(&self.ask, &self.fixed, room::SLICE)?;
        Some(said.map_err(|why| (why, room::stopped_by(&self.ask, &self.fixed))))
    }
}

/// What a crew's way was asked about: a part lifted once for one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Errand {
    pub part: Id,
    pub goal: (Id, u64),
    /// When its lift began.
    pub lifted: Micros,
}

enum State {
    /// The way thread has question `number`.
    Asked(u64),
    /// Walking the way: its poses, the next to go to, and what the crew has done there: to stand square at the last one
    /// turned, and gone onto its very point; and been sent to it from beside it ([`ON_PLACE`]).
    Walking(Vec<Ends>, usize, [bool; 3]),
    /// Proven that there is none, with what the search read.
    Blocked(Stated, Option<Vec3>, Read),
    /// Nothing asked: walked to its end, or the search gave up.
    Free,
}

/// What a search read of the world: the ground's geometry (as [`super::FixedRead`] tells it from another) and the
/// bodies that stood still.
type Read = (
    sim::ground::Versions,
    Vec<(Id, Micros)>,
    Vec<(Id, Standing)>,
);

/// A crew's way: see the module.
pub(super) struct Route {
    errand: Errand,
    state: State,
    read: Read,
    /// How often its way was searched, and how many of those searches found one.
    tries: u32,
    found: u32,
    /// The search for a way better than its one walk, clear by its carriers' places but not with its back trailing: one a
    /// lift, not counted among the others.
    better: Option<u64>,
}

/// What a crew's straight walk was last judged by, whether it was clear, and, once that was asked, with its back trailing
/// too: asked anew only once something of it has changed, however long the crew stands before it.
pub(super) type Judged = (Errand, (Vec3, Vec3), Ends, Read, (bool, Option<bool>));

/// What a crew that stands with its part does next.
pub(super) enum Next {
    /// As a crew with no way does: its part is put, or it is sent where the put would be admitted.
    Free,
    /// It stands: its way is being searched.
    Wait,
    /// One walk: its front to the point, the carry headed so.
    Go(Vec3, Quat),
    /// It turns where it stands, to that heading.
    Turn([i64; 2]),
    /// It has no way: its part is set down and the place passed over. Why, and where the body it names stands.
    Blocked(Stated, Option<Vec3>),
}

impl Engine {
    /// The crews' ways asked since the last call, to be searched off the clock.
    pub fn routes_asked(&mut self) -> Vec<CrewAsk> {
        std::mem::take(&mut self.routes_asked)
    }

    /// A crew's way come back. One its crew no longer waits for is dropped.
    pub fn route_back(&mut self, tree: &Tree, ask: &CrewAsk, way: CrewWay) {
        let way = way.map_err(|(mut refusal, stop)| {
            let at_rest = Tested::AtRest {
                thing: None,
                loose: false,
            };
            let (said, tested) = stop
                .and_then(|s| self.stopped(tree, ask, s))
                .unwrap_or((String::new(), at_rest));
            if !said.is_empty() {
                refusal.detail = format!("{said}: {}", refusal.detail);
            }
            let tested = Some(tested);
            Stated { refusal, tested }
        });
        let Some(r) = self.routes.get_mut(&ask.crew) else {
            return;
        };
        if !matches!(r.state, State::Asked(n) if n == ask.number) {
            return;
        }
        r.state = match way {
            Ok(poses) => {
                r.found += u32::from(r.better != Some(ask.number));
                State::Walking(poses, 1, [false; 3])
            }
            Err(why) => {
                let stood = match why.tested {
                    Some(Tested::Body(who)) => r.read.2.iter().find(|s| s.0 == who),
                    _ => None,
                };
                let stood = stood.map(|(_, s)| Vec3::new(s.at[0], 0, s.at[1]));
                State::Blocked(why, stood, r.read.clone())
            }
        };
    }

    /// What keeps the crew of `ask` from its place, by name where it has one: a seated part and what holds it, a thing on
    /// the ground, or a body that holds something in place. Any other box is told by where it is.
    fn stopped(&self, tree: &Tree, ask: &CrewAsk, stop: Stop) -> Option<(String, Tested)> {
        use super::show;
        let members = self.activities.members(ask.crew)?;
        let carry = self.carries.get(&ask.crew)?;
        let ground = carry.ground;
        let (.., seated) = self.fixed.get(&ground)?;
        // A part placed live stands in the ground's boxes with its own as well (#6022), a rounding off this one.
        let same = |f: &Quad, q: &Quad| {
            let near = |p| f.iter().any(|c| sim::reach::flat(*c, p) <= 2_000);
            q.iter().all(|p| near(*p))
        };
        // The box as words, the thing it is of, and whether that can be carried away.
        let of = |q: &Quad, high: [i64; 2]| {
            let mut all = (seated.fixed.quads.iter())
                .zip(&seated.fixed.heights)
                .zip(&seated.parts);
            let met = all.find(|((f, h), _)| same(f, q) && h[0] < high[1] && h[1] > high[0]);
            if let Some((_, (part, holder, _))) = met {
                let said = format!("{}, seated in {}", show(*part), show(*holder));
                return (said, Some(*part), false);
            }
            let mid = |i: usize| q.iter().map(|p| p[i]).sum::<i64>() / 4_000;
            let at = format!("({}, {}) mm", mid(0), mid(1));
            match crate::assembly::met_at_rest(tree, ground, &|fixed| fixed.quads.contains(q)) {
                Some((thing, loose)) => (format!("{} at {at}", show(thing)), Some(thing), loose),
                None => (format!("the box at {at}"), None, false),
            }
        };
        match stop {
            Stop::Carrier(k, q) => {
                let who = show(members.get(k)?.body);
                let high = [sim::ground::BODY_LOW * 1000, *ask.ask.highs.get(k)?];
                let (into, thing, loose) = of(&q, high);
                let tested = Tested::AtRest { thing, loose };
                Some((format!("{who} would walk into {into}"), tested))
            }
            Stop::Load(q) => {
                let (into, thing, loose) = of(&q, carry.load.as_held().ok()?.1);
                let tested = Tested::AtRest { thing, loose };
                Some((format!("its load would meet {into}"), tested))
            }
            Stop::Standing(k) => {
                let (who, _) = *self.routes.get(&ask.crew)?.read.2.get(k)?;
                let on = self.activities.holder(who);
                let holds = on.and_then(|a| holds_on(tree, a)).is_some();
                let does = match (self.sleeps(who), holds) {
                    (true, _) => "sleeps there",
                    (_, true) => "stands there, holding",
                    _ => "is in its way",
                };
                let said = format!("{} {does}", super::steps::seen_as(tree, &self.closed, who));
                Some((said, Tested::Body(who)))
            }
        }
    }

    /// The way thread is gone: every crew that waits for its way goes on as before, and none asks again.
    pub fn routes_off(&mut self) {
        self.no_routes = true;
        self.routes_asked.clear();
        self.routes.clear();
    }

    /// The bodies on `ground` that hold something in place and stand still while they do, or that keep their place in the
    /// way of `crew`'s build after it asked them aside, or that lie or sleep, within [`LIE_ABOUT`] of what it
    /// builds, but those of `crew`. Of one in a place of a thing, where that is on the ground; none in a thing under way,
    /// whose place is another at every tick: each step of the crew stops for them.
    pub(super) fn standing(
        &self,
        tree: &Tree,
        c: &Controller,
        who: (Id, Micros),
        ground: Id,
    ) -> Vec<(Id, Standing)> {
        self.standing_or(tree, c, who, ground, false)
    }

    /// [`Engine::standing`], or, `shifting`, those who hold something so and still move their feet, where they are now.
    fn standing_or(
        &self,
        tree: &Tree,
        c: &Controller,
        (crew, now): (Id, Micros),
        ground: Id,
        shifting: bool,
    ) -> Vec<(Id, Standing)> {
        let mine = self.activities.members(crew).unwrap_or(&[]);
        let build = super::steps::member_parent(tree, crew);
        let keeps = |b: Id| build.is_some_and(|build| self.asked_aside.keeps_there(build, b, now));
        let moving = |a: &Id| {
            self.carries.contains_key(a)
                || self.carry_landings.contains_key(a)
                || self
                    .asm
                    .iter()
                    .flat_map(|asm| asm.fitting())
                    .any(|(k, _)| k == *a)
        };
        let holds = |b: Id| {
            self.activities
                .holder(b)
                .filter(|a| !moving(a))
                .and_then(|a| holds_on(tree, a))
                .is_some_and(|h| h.of(b).is_some())
        };
        let lies = |b: Id| c.input(b).is_some_and(|i| i.stance == Stance::Lie);
        let site = super::goal_of(tree, crew).and_then(|(plan, _)| {
            let n = tree.node(tree.handle(plan)?)?;
            n.place().filter(|_| n.parent() == Some(ground))
        });
        let points = self.slot_points();
        let stands = |b: &sim::mover::Body| {
            if (b.linear != Vec3::ZERO) != shifting || mine.iter().any(|m| m.body == b.id) {
                return None;
            }
            let stays = || keeps(b.id) || lies(b.id) || self.sleeps(b.id);
            if !(holds(b.id) || !shifting && stays()) {
                return None;
            }
            let (on, mut met) = sim::host::met(c, b)?;
            let at = met.next().filter(|_| on == ground)?;
            let near = |p: &replica::tree::Place| super::apart(p.position, at) <= LIE_ABOUT;
            let place = |thing, slot| points(tree, thing, slot);
            let rests = || sim::setdown::rests(tree, b.pose.frame, &place, now);
            if b.pose.frame.slot.is_some() && !rests()
                || !(keeps(b.id) || holds(b.id) || site.as_ref().is_none_or(near))
            {
                return None;
            }
            // As much room as each step of the crew keeps from them.
            let beyond = super::carry_room::beyond(c, b)?;
            let near = (mine.iter())
                .map(|m| body_class(c, m.body).apart_mm(body_class(c, b.id)) * 1000)
                .max();
            let room = Standing {
                at: [at.x, at.z],
                load: class_radius(c, b.id) * 1000 + beyond,
                carrier: near.unwrap_or(0) + beyond,
            };
            Some((b.id, room))
        };
        c.bodies().filter_map(stands).collect()
    }

    /// What crew `crew` asks, its ends at `from` (their feet) and sent to `to`; none while its ground is not read.
    fn crew_ask(
        &self,
        tree: &Tree,
        c: &Controller,
        (crew, now): (Id, Micros),
        from: (Vec3, Vec3),
        to: Ends,
    ) -> Option<(Ask, Cow<'_, Fixed>, Read)> {
        let carry: &Carry = self.carries.get(&crew)?;
        let (.., fixed, seated) = self.fixed.get(&carry.ground)?;
        let members = self.activities.members(crew)?;
        let read = self.read_now(tree, c, (crew, now))?;
        // Its ends, then its sides, as [`Ask::highs`] has them.
        let each = || {
            let ends = members.iter().take(2).map(|m| m.body);
            ends.chain(carry.sides.iter().map(|s| s.0))
        };
        let ask = Ask {
            load: carry.load,
            span: carry.span,
            held: carry.held,
            sides: carry.sides.iter().map(|s| s.1).collect(),
            radii: each().map(|b| class_radius(c, b) * 1000).collect(),
            highs: each().map(|b| body_room(c, b).high * 1000).collect(),
            from: ([from.0.x, from.0.z], [from.1.x, from.1.z]),
            to,
            began: carry.began_in.clone(),
            standing: read.2.iter().map(|s| s.1).collect(),
            // As the carriers' walk reads them ([`Engine::walking_into_seated`]).
            seated: (seated.fixed.quads.iter())
                .zip(&seated.fixed.heights)
                .filter(|(_, h)| {
                    h[0] < sim::ground::BODY_HIGH * 1000 && h[1] > sim::ground::BODY_LOW * 1000
                })
                .map(|(q, _)| *q)
                .collect(),
            ahead: super::CREW_PACE * super::SEATED_AHEAD / 1_000_000,
            pace: super::CREW_PACE,
        };
        // Read from its carriers' height, as its steps read it (#8784).
        let fixed = fixed.seen_from((from.0.y + from.1.y) / 2);
        Some((ask, fixed, read))
    }

    /// Whether `crew`'s one straight walk from `at` to `to` is clear; none while its ground is not read. Worked out once
    /// for as long as nothing it reads changes ([`Judged`]).
    fn way_clear(
        &mut self,
        tree: &Tree,
        c: &Controller,
        (crew, now): (Id, Micros),
        errand: Errand,
        at: (Vec3, Vec3),
        to: Ends,
    ) -> Option<bool> {
        let read = self.read_now(tree, c, (crew, now))?;
        if let Some((e, a, t, r, (clear, _))) = self.ways_judged.get(&crew)
            && (*e, *a, *t) == (errand, at, to)
            && *r == read
        {
            return Some(*clear);
        }
        let (ask, fixed, _) = self.crew_ask(tree, c, (crew, now), at, to)?;
        let clear = room::walk_clear(&ask, &fixed);
        self.ways_judged
            .insert(crew, (errand, at, to, read, (clear, None)));
        Some(clear)
    }

    /// Whether the walk that [`Engine::way_clear`] has just found clear is so with the crew's back trailing too, kept with
    /// that answer.
    fn way_clear_trailing(
        &mut self,
        tree: &Tree,
        c: &Controller,
        who: (Id, Micros),
        at: (Vec3, Vec3),
        to: Ends,
    ) -> Option<bool> {
        if let (.., (_, Some(clear))) = self.ways_judged.get(&who.0)? {
            return Some(*clear);
        }
        let (ask, fixed, _) = self.crew_ask(tree, c, who, at, to)?;
        let clear = room::walk_clear_trailing(&ask, &fixed);
        let (.., (_, kept)) = self.ways_judged.get_mut(&who.0)?;
        *kept = Some(clear);
        Some(clear)
    }

    /// Whether one who holds something and still moves their feet ([`Engine::standing_or`]) is in the way of the walk that
    /// [`Engine::way_clear`] has just found clear. Where they will stand is not known yet: the crew waits until they do,
    /// and its walk is judged with them there (#11678).
    fn shifts_in_the_way(
        &self,
        tree: &Tree,
        c: &Controller,
        who: (Id, Micros),
        at: (Vec3, Vec3),
        to: Ends,
    ) -> bool {
        let Some(ground) = self.carries.get(&who.0).map(|carry| carry.ground) else {
            return false;
        };
        let shifting = self.standing_or(tree, c, who, ground, true);
        if shifting.is_empty() {
            return false;
        }
        self.crew_ask(tree, c, who, at, to)
            .is_some_and(|(mut ask, fixed, _)| {
                ask.standing.extend(shifting.iter().map(|s| s.1));
                !room::walk_clear(&ask, &fixed)
            })
    }

    /// What a search for `crew` would read now.
    fn read_now(&self, tree: &Tree, c: &Controller, (crew, now): (Id, Micros)) -> Option<Read> {
        let ground = self.carries.get(&crew)?.ground;
        let (versions, carries, ..) = self.fixed.get(&ground)?;
        let standing = self.standing(tree, c, (crew, now), ground);
        Some((versions.clone(), carries.clone(), standing))
    }

    /// #9142: a walk of `crew`'s front to `off` ended off that point. Where that is the next pose of its way, what keeps a
    /// body from standing there (a ladder ends near it) need not keep the crew from the pose after: from where it stands it
    /// goes on to that one, if the walk there is clear. Else, and at the last pose, it waits as anyone off its place.
    pub(super) fn past_off(
        &mut self,
        tree: &Tree,
        c: &Controller,
        (crew, now): (Id, Micros),
        errand: Errand,
        at: (Vec3, Vec3),
        off: Vec3,
    ) {
        let walks = self.routes.get(&crew).filter(|r| r.errand == errand);
        let Some(State::Walking(poses, next, _)) = walks.map(|r| &r.state) else {
            return;
        };
        let Some((&to, &on)) = poses.get(*next).zip(poses.get(*next + 1)) else {
            return;
        };
        if [off.x, off.z] == to.0
            && self.way_clear(tree, c, (crew, now), errand, at, on) == Some(true)
            && let Some(State::Walking(_, next, done)) =
                self.routes.get_mut(&crew).map(|r| &mut r.state)
        {
            (*next, *done) = (*next + 1, [false; 3]);
        }
    }

    /// What `crew`, standing with its part for `errand` and its ends at `at`, does before anything else is asked of it.
    pub(super) fn on_route(
        &mut self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        errand: Errand,
        at: (Vec3, Vec3),
        now: Micros,
    ) -> Next {
        let Some(r) = self.routes.get_mut(&crew) else {
            return Next::Free;
        };
        if r.errand != errand {
            // Another lift.
            self.routes.remove(&crew);
            return Next::Free;
        }
        let ends: Ends = ([at.0.x, at.0.z], [at.1.x, at.1.z]);
        let near = |a, b, by| sim::reach::flat(a, b) <= by;
        // By its heading: where the back stands from the front.
        let square = |a: &Ends, b: &Ends| {
            let back = |e: &Ends| [e.1[0] - e.0[0], e.1[1] - e.0[1]];
            near(back(a), back(b), SQUARE)
        };
        let (mut to, after) = match &mut r.state {
            State::Asked(_) => return Next::Wait,
            State::Free => return Next::Free,
            State::Blocked(why, stood, read) => {
                let (why, stood, read) = (why.clone(), *stood, read.clone());
                // Proven of what was read: where that has changed since, it is asked again as any other.
                let same = self
                    .read_now(tree, c, (crew, now))
                    .is_some_and(|new| new == read);
                if same {
                    return Next::Blocked(why, stood);
                }
                self.route_over(crew);
                return Next::Free;
            }
            State::Walking(poses, next, done) => {
                while let Some(e) = poses.get(*next) {
                    let [turned, gone, _] = *done;
                    let last = *next + 1 == poses.len();
                    let (askew, beside) = (!square(e, &ends), !near(e.0, ends.0, SQUARE));
                    if !near(e.0, ends.0, AT_SPOT)
                        || !near(e.1, ends.1, BACK_NEAR)
                        || last && (askew && !turned || beside && !gone)
                    {
                        break;
                    }
                    (*next, *done) = (*next + 1, [false; 3]);
                }
                match poses.get(*next) {
                    Some(e) => (*e, poses.get(*next + 1).copied()),
                    None => {
                        r.state = State::Free;
                        return Next::Free;
                    }
                }
            }
        };
        // #9142: where nobody may stand at a pose (a ladder ends there), its walk ends beside it, and one sent again ends
        // there too. From there the crew goes on to the next pose where that is clear; else its way is searched anew.
        let beside = !near(to.0, ends.0, AT_SPOT) && near(to.0, ends.0, ON_PLACE);
        let sent = matches!(
            self.routes.get(&crew).map(|r| &r.state),
            Some(State::Walking(.., [_, _, true]))
        );
        if beside && sent {
            let on = after
                .filter(|on| self.way_clear(tree, c, (crew, now), errand, at, *on) == Some(true));
            match (on, self.routes.get_mut(&crew).map(|r| &mut r.state)) {
                (Some(on), Some(State::Walking(_, next, done))) => {
                    (*next, *done) = (*next + 1, [false; 3]);
                    to = on;
                }
                _ => {
                    self.route_over(crew);
                    return Next::Free;
                }
            }
        }
        // A walk of the way that was held up (`souls:crew-held-up`) is not sent again: its way is searched from here, or,
        // where a body that may go by held it up, the crew holds and gives up as on a straight walk (#9201).
        let held = matches!(self.build_waits.get(&crew), Some(super::steps::BuildWait::Held(_, p, _)) if [p.x, p.z] == to.0);
        let clear = self.way_clear(tree, c, (crew, now), errand, at, to) == Some(true);
        if held && clear && matches!(self.held_by.get(&crew), Some(super::HeldBy::Body(..))) {
            self.held_again(crew, now);
            return Next::Wait;
        }
        if clear && self.shifts_in_the_way(tree, c, (crew, now), at, to) {
            return Next::Wait;
        }
        let h = [to.0[0] - to.1[0], to.0[1] - to.1[1]];
        let Ok(face) = sim::activity::carry::yaw_toward(h) else {
            self.route_over(crew);
            return Next::Free;
        };
        let go = Next::Go(Vec3::new(to.0[0], at.0.y, to.0[1]), face);
        let done = match self.routes.get_mut(&crew).map(|r| &mut r.state) {
            Some(State::Walking(.., done)) if clear && !held => done,
            _ => {
                self.route_over(crew);
                return Next::Free;
            }
        };
        if !near(to.0, ends.0, AT_SPOT) {
            done[2] = near(to.0, ends.0, ON_PLACE);
            return go;
        }
        // It is there: it turns once, then goes onto the very point once.
        match done {
            [false, ..] if !square(&to, &ends) => {
                done[0] = true;
                Next::Turn(h)
            }
            [_, false, _] => {
                done[1] = true;
                go
            }
            _ => {
                self.route_over(crew);
                Next::Free
            }
        }
    }

    /// Whether a way for `crew` with its part is being searched.
    pub(super) fn way_searched(&self, crew: Id) -> bool {
        let route = self.routes.get(&crew);
        route.is_some_and(|r| matches!(r.state, State::Asked(_)))
    }

    /// `crew`'s way is walked no further: what it does next is worked out afresh from where it stands.
    pub(super) fn route_over(&mut self, crew: Id) {
        if let Some(r) = self.routes.get_mut(&crew) {
            r.state = State::Free;
        }
    }

    /// Before `crew`, standing with its part for `errand` and its ends at `at`, is sent to `point`, headed `face`:
    /// whether it goes, or stands while its way there is searched. Refused where it was sent once with no way found.
    pub(super) fn way_there(
        &mut self,
        tree: &Tree,
        c: &Controller,
        (crew, now): (Id, Micros),
        errand: Errand,
        at: (Vec3, Vec3),
        (point, face): (Vec3, Quat),
    ) -> Next {
        let go = Next::Go(point, face);
        if self.no_routes {
            return go;
        }
        let Some((x, z)) = face
            .rotate(Vec3::new(1 << 20, 0, 0))
            .ok()
            .map(|v| (i128::from(v.x), i128::from(v.z)))
        else {
            return go;
        };
        let n = (x * x + z * z).isqrt().max(1);
        let span = i128::from(super::apart(at.0, at.1));
        let front = [point.x, point.z];
        let back = [
            front[0] - (x * span / n) as i64,
            front[1] - (z * span / n) as i64,
        ];
        let was = self.routes.get(&crew).filter(|r| r.errand == errand);
        let (tries, found, better) = was.map_or((0, 0, None), |r| (r.tries, r.found, r.better));
        // Its back trails: where the load would meet something so, a better way is searched for, once.
        let clear = self.way_clear(tree, c, (crew, now), errand, at, (front, back));
        let goes = match clear {
            None => true,
            Some(true) if better.is_some() => true,
            Some(true) => {
                self.way_clear_trailing(tree, c, (crew, now), at, (front, back)) != Some(false)
            }
            Some(false) => false,
        };
        if goes {
            return match self.shifts_in_the_way(tree, c, (crew, now), at, (front, back)) {
                true => Next::Wait,
                false => go,
            };
        }
        let clear = clear == Some(true);
        if tries >= TRIES && !clear {
            // Each way found was held up before its end, or what a search read has changed since.
            let held = match self.build_waits.get(&crew) {
                Some(super::steps::BuildWait::Held(_, _, why)) => format!(": {}", why.detail),
                _ => String::new(),
            };
            let refusal = super::refusal(
                "carry-unproven",
                format!(
                    "its way was searched {tries} times: {found} ways with room for the load were found and none was walked to its end{held}"
                ),
            );
            return Next::Blocked(
                Stated {
                    refusal,
                    tested: None,
                },
                None,
            );
        }
        let Some((ask, fixed, read)) = self.crew_ask(tree, c, (crew, now), at, (front, back))
        else {
            return go;
        };
        let fixed = Arc::new(fixed.into_owned());
        self.route_number += 1;
        self.routes.insert(
            crew,
            Route {
                errand,
                state: State::Asked(self.route_number),
                read,
                tries: tries + u32::from(!clear),
                found,
                better: if clear {
                    Some(self.route_number)
                } else {
                    better
                },
            },
        );
        self.routes_asked.push(CrewAsk {
            crew,
            number: self.route_number,
            ask,
            fixed,
            search: room::Search::new(room::BUDGET),
        });
        Next::Wait
    }

    /// The ways of crews that are no more are forgotten.
    pub(super) fn routes_kept(&mut self) {
        let live = &self.activities;
        self.routes.retain(|crew, _| live.members(*crew).is_some());
        self.asides.retain(|crew, _| live.members(*crew).is_some());
        self.lies.retain(|crew, _| live.members(*crew).is_some());
        self.ways_judged
            .retain(|crew, _| live.members(*crew).is_some());
    }
}

/// How many ticks of a crew's walk are one piece of it for the members about it: 0.2 m of its front's way.
const LEG_TICKS: usize = 3;

/// One walk of a crew's way ([`Next::Go`]) in straight pieces: `crew` from where each stands, its front and back first,
/// to its front at `goal`, the carry headed `face`. None where that is no walk ([`room::led`]).
pub(super) fn pieces(
    carry: &Carry,
    crew: &[(Id, Vec3)],
    goal: Vec3,
    face: Quat,
) -> Option<Vec<super::carry_room::Piece>> {
    let [(_, front), (_, back), ..] = *crew else {
        return None;
    };
    let from: Ends = ([front.x, front.z], [back.x, back.z]);
    let span = super::apart(front, back);
    let axis = face.rotate(Vec3::new(span, 0, 0)).ok()?;
    let to: Ends = ([goal.x, goal.z], [goal.x - axis.x, goal.z - axis.z]);
    // Where its back really is on the way, as the walk is judged before it sets off ([`room::walk_clear`]).
    let walked = trailing(from, to, super::CREW_PACE);
    let poses: Vec<Ends> = std::iter::once(from)
        .chain(walked.into_iter().step_by(LEG_TICKS))
        .chain([to])
        .collect();
    let turned = |e: &Ends| {
        let y = front.y;
        let (f, b) = (Vec3::new(e.0[0], y, e.0[1]), Vec3::new(e.1[0], y, e.1[1]));
        // A side carrier keeps its place in the frame of the two.
        let place = |at: Vec3| {
            let off = room::place(from, [at.x, at.z]);
            let p = room::at_place(*e, off);
            Vec3::new(p[0], y, p[1])
        };
        let feet = (crew.iter().enumerate())
            .map(|(k, &(_, at))| match k {
                0 => f,
                1 => b,
                _ => place(at),
            })
            .collect::<Vec<_>>();
        Some((feet, carry.node_at(f, b).ok()?))
    };
    let at = poses.iter().map(turned).collect::<Option<Vec<_>>>()?;
    let piece = |w: &[(Vec<Vec3>, (Vec3, Quat))]| {
        let feet = w[0].0.iter().zip(&w[1].0).map(|(a, b)| [*a, *b]);
        let ways = crew.iter().map(|c| c.0).zip(feet).collect();
        (ways, [w[0].1, w[1].1])
    };
    Some(at.windows(2).map(piece).collect())
}

/// Each crew's way ([`Route`]), by crew.
pub(super) type Routes = BTreeMap<Id, Route>;

#[cfg(test)]
mod tests {
    use super::super::Seated;
    use super::super::turning::support_tests::{crews_fixture, fixture};
    use super::*;

    const M: i64 = 1_000_000;

    /// A post: a body's own square, floor to ceiling.
    fn square([x, z]: [i64; 2]) -> Quad {
        let r = 100_000;
        [
            [x - r, z - r],
            [x + r, z - r],
            [x + r, z + r],
            [x - r, z + r],
        ]
    }

    /// A crew of two that holds a board between them along x at the origin, on ground with `posts` ([`square`]), and its
    /// errand.
    fn crew(posts: &[[i64; 2]]) -> (Engine, Tree, Controller, Id, Errand) {
        let (mut e, tree, c, act) = fixture(None, 400_000);
        let crew = act.target.expect("a crew");
        let errand = on_ground(&mut e, crew, posts);
        (e, tree, c, crew, errand)
    }

    /// The ground of `crew` read, with `posts` on it, and its errand there.
    fn on_ground(e: &mut Engine, crew: Id, posts: &[[i64; 2]]) -> Errand {
        let carry = &e.carries[&crew];
        let (ground, part) = (carry.ground, carry.board);
        let fixed = Fixed::new(posts.iter().copied().map(square).collect());
        let seated = Seated {
            fixed: Fixed::new(Vec::new()),
            parts: Vec::new(),
        };
        let read = (Default::default(), vec![(crew, 0)], fixed, seated);
        e.fixed.insert(ground, read);
        Errand {
            part,
            goal: (ground, 1),
            lifted: 0,
        }
    }

    const AT: (Vec3, Vec3) = {
        const fn end(x: i64) -> Vec3 {
            Vec3 { x, y: 0, z: 0 }
        }
        (end(1_500_000), end(-1_500_000))
    };

    fn sent(e: &mut Engine, tree: &Tree, c: &Controller, crew: Id, errand: Errand) -> Next {
        let to = (Vec3::new(1_500_000, 0, 5 * M), Quat::IDENTITY);
        e.way_there(tree, c, (crew, 0), errand, AT, to)
    }

    /// The whole search, slice by slice.
    fn found(ask: &mut CrewAsk) -> CrewWay {
        loop {
            if let Some(way) = ask.go_on() {
                return way;
            }
        }
    }

    fn blocked(name: &'static str) -> CrewWay {
        Err((super::super::refusal(name, "no way"), None))
    }

    #[test]
    fn a_clear_way_is_walked_as_before_and_nothing_is_searched() {
        let (mut e, tree, c, crew, errand) = crew(&[[0, 3_500_000 + 3 * M]]);
        let Next::Go(p, _) = sent(&mut e, &tree, &c, crew, errand) else {
            panic!("sent on");
        };
        assert_eq!(p, Vec3::new(1_500_000, 0, 5 * M));
        assert!(e.routes_asked().is_empty() && e.routes.is_empty());
    }

    /// With a post on the straight way the crew stands, its way asked once however many passes it stands for; each
    /// pose found is one walk, and at the last the crew goes on as before.
    #[test]
    fn a_way_is_searched_once_and_walked_pose_by_pose() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        assert!(matches!(sent(&mut e, &tree, &c, crew, errand), Next::Wait));
        let mut asked = e.routes_asked();
        assert_eq!(asked.len(), 1);
        for _ in 0..200 {
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT, 0),
                Next::Wait
            ));
        }
        assert!(e.routes_asked().is_empty(), "asked once");
        let way = found(&mut asked[0]);
        let poses = way.clone().expect("a way round one post");
        assert!(poses.len() > 2);
        e.route_back(&tree, &asked[0], way);
        let mut at = AT;
        for pose in &poses[1..] {
            let Next::Go(p, face) = e.on_route(&tree, &c, crew, errand, at, 0) else {
                panic!("one walk to {pose:?}");
            };
            assert_eq!([p.x, p.z], pose.0);
            let h = [pose.0[0] - pose.1[0], pose.0[1] - pose.1[1]];
            assert_eq!(face, sim::activity::carry::yaw_toward(h).unwrap());
            // It ends 30 mm short of the pose, and the next walk is checked from there.
            at = (
                Vec3::new(pose.0[0], 0, pose.0[1] - 30_000),
                Vec3::new(pose.1[0], 0, pose.1[1] - 30_000),
            );
        }
        // At the last it goes onto the very point, once.
        let end = poses[poses.len() - 1].0;
        let Next::Go(p, _) = e.on_route(&tree, &c, crew, errand, at, 0) else {
            panic!("30 mm short");
        };
        assert_eq!([p.x, p.z], end);
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, at, 0),
            Next::Free
        ));
        assert!(e.routes_asked().is_empty());
    }

    /// #11678: a post that the board meets only with the one behind late on a turn: a better way is searched, once a lift.
    /// Held up on it, the crew goes its one walk, and no search it needs later is spent.
    #[test]
    fn a_better_way_is_searched_once_and_counts_for_none() {
        let (e, tree, c, id, _) = crew(&[]);
        let face = sim::activity::carry::yaw_toward([M, M]).unwrap();
        let point = Vec3::new(2 * M, 0, 2 * M);
        let axis = face.rotate(Vec3::new(3 * M, 0, 0)).unwrap();
        let to = ([point.x, point.z], [point.x - axis.x, point.z - axis.z]);
        let (ask, ..) = e.crew_ask(&tree, &c, (id, 0), AT, to).unwrap();
        let met = |p: &[i64; 2]| {
            let post = Fixed::new(vec![square(*p)]);
            room::walk_clear(&ask, &post) && !room::walk_clear_trailing(&ask, &post)
        };
        let mut posts = (-60..60).flat_map(|x| (-60..60).map(move |z| [x * 50_000, z * 50_000]));
        let post = posts.find(met).expect("a post met only with the back late");
        let (mut e, tree, c, id, errand) = crew(&[post]);
        let sent = |e: &mut Engine| e.way_there(&tree, &c, (id, 0), errand, AT, (point, face));
        assert!(matches!(sent(&mut e), Next::Wait), "{post:?}");
        let mut asked = e.routes_asked();
        let way = found(&mut asked[0]);
        assert!(way.is_ok(), "{way:?}");
        e.route_back(&tree, &asked[0], way);
        let r = &e.routes[&id];
        assert_eq!((r.tries, r.found), (0, 0));
        e.route_over(id);
        assert!(matches!(sent(&mut e), Next::Go(p, _) if p == point));
        assert!(e.routes_asked().is_empty(), "asked once");
    }

    /// #11678: somebody in the crew's way holds something. While they still move their feet the crew waits and asks for no
    /// way; once they stand, a way round them is searched. Before, its walk was clear until they stood, and it went into it.
    #[test]
    fn a_crew_waits_until_a_holder_in_its_way_stands() {
        use sim::activity::carry::grips::{HELD, Hold, Holds};
        let zs = [0, 3 * M];
        let (mut e, mut tree, mut c, acts) =
            crews_fixture(None, 400_000, 0, &zs, false, false, None, None);
        let [crew, other] = [0, 1].map(|k| acts[k].target.unwrap());
        let ask = sim::activity::Ask {
            soul: acts[1].soul,
            intent: acts[1].id,
            at: 5_000_000,
        };
        e.activities.next = tree.next();
        e.activities.start(&mut tree, &mut c, ask, other).unwrap();
        let load = e.carries.remove(&other).unwrap().board;
        let who = e.activities.members(other).unwrap()[0].body;
        let hold = Hold {
            body: who,
            grip: "end".to_owned(),
            at: Vec3::ZERO,
            hands: [Vec3::ZERO; 2],
        };
        let holds = Holds {
            load,
            phase: HELD.to_owned(),
            since: 5_000_000,
            until: None,
            holds: vec![hold],
        };
        let by = (
            5_000_000,
            replica::effects::Actor::World,
            replica::effects::Cause::World,
        );
        e.activities.next = tree.next();
        e.activities
            .carry_grips(&mut tree, other, &holds, by)
            .unwrap();
        let errand = on_ground(&mut e, crew, &[]);
        let at_pace = |v: i64| {
            let mut to = Controller::new();
            for b in c.bodies() {
                let mut b = *b;
                if b.id == who {
                    b.linear = Vec3::new(v, 0, 0);
                }
                let family = replica::bodies::Family {
                    name: replica::encode::Name::new("souls:humanoid").unwrap(),
                    resources: vec![],
                };
                to.add_built(family, b, replica::kinds::sizes::Build::STANDARD)
                    .unwrap();
            }
            to
        };
        for _ in 0..3 {
            let next = sent(&mut e, &tree, &at_pace(400_000), crew, errand);
            assert!(matches!(next, Next::Wait), "they still move");
            assert!(e.routes_asked().is_empty() && e.routes.is_empty());
        }
        let next = sent(&mut e, &tree, &at_pace(0), crew, errand);
        assert!(matches!(next, Next::Wait), "they stand in the way");
        assert_eq!(e.routes_asked().len(), 1, "a way round them");
    }

    /// Every thing at rest about the way of a crew that has none is watched, one that is no load as well: not a body, not
    /// an activity, not the plan itself, and not the part the crew holds.
    #[test]
    fn whatever_lies_about_a_closed_way_is_watched() {
        let (e, tree, c, crew, errand) = crew(&[]);
        let ground = errand.goal.0;
        let front = e.activities.members(crew).unwrap()[0].body;
        let watched = |plan| {
            let about = e.about_way(&tree, &c, crew, (front, plan), 0);
            about.unwrap().watched()
        };
        let on_ground = tree.children(tree.handle(ground).unwrap()).unwrap();
        let of_kind = |kind: &str| {
            (on_ground.iter())
                .filter_map(|h| tree.node(*h))
                .find(|n| n.kind().as_str().starts_with(kind))
                .unwrap()
                .id()
        };
        assert!(e.loads.is_empty(), "nothing here is a load");
        // The crew stands 1.5 m from the middle of the ground: a square lies there, a hall stands 62 m off.
        let near = watched(ground);
        assert!(near.contains(&of_kind("testworld:square")));
        assert!(!near.contains(&of_kind("testworld:hall")), "far off");
        assert!(!near.contains(&crew) && !near.contains(&errand.part));
        assert!(near.iter().all(|t| c.body(*t).is_none()), "no body");
        let plan = of_kind("mars:frame_stand");
        let far = watched(plan);
        assert!(far.contains(&of_kind("mars:rack_beam")) && !far.contains(&plan));
    }

    /// #9201: a walk of the way that a body holds up is neither sent again nor searched again: the crew holds, and the
    /// walk is given up once it has held for as long as on a straight walk. The body gone by, it is sent again.
    #[test]
    fn a_way_held_up_by_a_body_is_held_and_then_given_up() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let mut asked = e.routes_asked();
        let way = found(&mut asked[0]);
        e.route_back(&tree, &asked[0], way);
        let Next::Go(p, _) = e.on_route(&tree, &c, crew, errand, AT, 0) else {
            panic!("sent on its way");
        };
        let why = super::super::refusal("souls:crew-held-up", "a body");
        let held = super::super::steps::BuildWait::Held(errand.part, p, why);
        e.build_waits.insert(crew, held);
        e.held_by
            .insert(crew, super::super::HeldBy::Body(errand.part, None));
        let at = |e: &mut Engine, now| e.on_route(&tree, &c, crew, errand, AT, now);
        for now in [M, 5 * M, super::super::steps::LED_SAID] {
            assert!(matches!(at(&mut e, now), Next::Wait));
            assert!(!e.held_over.contains(&crew), "held on at {now}");
        }
        assert!(matches!(
            at(&mut e, M + super::super::steps::LED_SAID),
            Next::Wait
        ));
        assert!(e.held_over.contains(&crew), "given up on the next pass");
        for t in [11 * M + 50_000, 11 * M + 100_000] {
            assert!(e.held_over.remove(&crew));
            assert!(
                !e.seated_stop(&tree, crew),
                "a landing retry while a body is in the way"
            );
            assert!(matches!(at(&mut e, t), Next::Wait));
        }
        assert!(e.routes_asked().is_empty(), "searched once");
        e.build_waits.remove(&crew);
        assert!(matches!(at(&mut e, 12 * M), Next::Go(q, _) if q == p));
    }

    /// A crew that stands at the last pose askew turns there once and goes onto the point its turn left, before its part
    /// is put.
    #[test]
    fn a_crew_askew_at_the_end_of_its_way_turns_once() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let asked = e.routes_asked();
        let end = asked[0].ask.to;
        e.route_back(&tree, &asked[0], Ok(vec![asked[0].ask.from, end]));
        let at = |front: i64, back: i64| {
            (
                Vec3::new(end.0[0], 0, end.0[1] + front),
                Vec3::new(end.1[0], 0, end.1[1] + back),
            )
        };
        let Next::Turn(h) = e.on_route(&tree, &c, crew, errand, at(0, 80_000), 0) else {
            panic!("askew");
        };
        assert_eq!(h, [end.0[0] - end.1[0], end.0[1] - end.1[1]]);
        let Next::Go(p, _) = e.on_route(&tree, &c, crew, errand, at(20_000, 40_000), 0) else {
            panic!("beside its point");
        };
        assert_eq!([p.x, p.z], end.0);
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, at(0, 20_000), 0),
            Next::Free
        ));
    }

    /// #9142: a walk to a pose where nobody may stand ends 99 mm beside it, however often it is sent. Sent once more from
    /// there, the crew goes on to the next pose; where a post bars that, its way is searched anew. Before, it was sent to
    /// the same pose for good, and nothing said so.
    #[test]
    fn a_way_goes_on_from_beside_a_pose_where_nobody_may_stand() {
        let pose = |z: i64| -> Ends { ([1_500_000, z], [-1_500_000, z]) };
        for (first, goes_on) in [(3 * M, true), (M, false)] {
            let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
            let _ = sent(&mut e, &tree, &c, crew, errand);
            let asked = e.routes_asked();
            let poses = vec![asked[0].ask.from, pose(first), pose(5 * M)];
            e.route_back(&tree, &asked[0], Ok(poses));
            let at = (
                Vec3::new(1_500_000, 0, first - 99_000),
                Vec3::new(-1_500_000, 0, first - 99_000),
            );
            let mut next = || e.on_route(&tree, &c, crew, errand, at, 0);
            assert!(matches!(next(), Next::Go(p, _) if [p.x, p.z] == pose(first).0));
            match next() {
                Next::Go(p, _) => assert!(goes_on && [p.x, p.z] == pose(5 * M).0, "{p:?}"),
                Next::Free => assert!(!goes_on, "searched anew"),
                _ => panic!("neither on nor anew"),
            }
        }
    }

    /// #9142: a walk to a pose near a ladder's end ends 400 mm beside it, farther than one is off its place. Known to have
    /// ended there, the crew goes on to the next pose. While the walk still goes, where a post bars the next one, and at
    /// the last pose, it is sent where it was: it waits there as before.
    #[test]
    fn i9142_a_way_goes_on_from_where_its_walk_ended_off_a_pose() {
        let pose = |z: i64| -> Ends { ([1_500_000, z], [-1_500_000, z]) };
        for (first, more, off, goes_on) in [
            (3_500_000, true, true, true),
            (3_500_000, true, false, false),
            (M, true, true, false),
            (3_500_000, false, true, false),
        ] {
            let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
            let _ = sent(&mut e, &tree, &c, crew, errand);
            let asked = e.routes_asked();
            let mut poses = vec![asked[0].ask.from, pose(first)];
            poses.extend(more.then(|| pose(5 * M)));
            e.route_back(&tree, &asked[0], Ok(poses));
            let at = (
                Vec3::new(1_500_000, 0, first - 400_000),
                Vec3::new(-1_500_000, 0, first - 400_000),
            );
            if off {
                let to = Vec3::new(1_500_000, 0, first);
                e.past_off(&tree, &c, (crew, 0), errand, at, to);
            }
            let Next::Go(p, _) = e.on_route(&tree, &c, crew, errand, at, 0) else {
                panic!("{first}, {more}, {off}: not sent on");
            };
            let to = if goes_on { pose(5 * M) } else { pose(first) };
            assert_eq!([p.x, p.z], to.0, "{first}, {more}, {off}");
        }
    }

    /// A post put on the way since it was found: the crew is not sent into it, and its way is asked again, three times a
    /// lift at the most.
    #[test]
    fn a_way_that_is_no_longer_clear_is_searched_again() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        for _ in 0..TRIES {
            assert!(matches!(sent(&mut e, &tree, &c, crew, errand), Next::Wait));
            let asked = e.routes_asked();
            // An answer to an earlier question is not taken for this one's.
            let stale = CrewAsk {
                crew,
                number: asked[0].number - 1,
                ask: asked[0].ask.clone(),
                fixed: asked[0].fixed.clone(),
                search: room::Search::new(room::BUDGET),
            };
            e.route_back(&tree, &stale, blocked("carry-load-blocked"));
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT, 0),
                Next::Wait
            ));
            // The way found goes through the post, as if it had been put there since.
            let there: Ends = ([1_500_000, 5 * M], [-1_500_000, 5 * M]);
            e.route_back(&tree, &asked[0], Ok(vec![asked[0].ask.from, there]));
            assert!(matches!(
                e.on_route(&tree, &c, crew, errand, AT, 0),
                Next::Free
            ));
        }
        let Next::Blocked(why, _) = sent(&mut e, &tree, &c, crew, errand) else {
            panic!("no fourth search in one lift");
        };
        assert!(
            why.refusal
                .detail
                .starts_with("its way was searched 3 times: 3 ways"),
            "{why:?}"
        );
        assert!(e.routes_asked().is_empty());
    }

    /// A leg is judged for a member who stands on it in pieces that end at its goal, each body's from where the last ends.
    #[test]
    fn a_leg_is_cut_into_pieces_from_the_crew_to_its_goal() {
        let (e, _tree, _c, crew, _) = crew(&[]);
        let carry = &e.carries[&crew];
        let ids: Vec<Id> = (1..=3)
            .map(|n| Id::new(crew.scope(), 900 + n).unwrap())
            .collect();
        let side = Vec3::new(0, 0, 700_000);
        let bodies = [(ids[0], AT.0), (ids[1], AT.1), (ids[2], side)];
        let goal = Vec3::new(2 * M, 0, 3 * M);
        let face = sim::activity::carry::yaw_toward([1, 1]).unwrap();
        let all = pieces(carry, &bodies, goal, face).unwrap();
        assert!(all.len() > 5, "{}", all.len());
        for w in all.windows(2) {
            for (a, b) in w[0].0.iter().zip(&w[1].0) {
                assert_eq!((a.0, a.1[1]), (b.0, b.1[0]));
            }
            assert_eq!(w[0].1[1], w[1].1[0]);
        }
        let (start, end) = (&all[0].0, &all[all.len() - 1].0);
        for (k, (_, at)) in bodies.iter().enumerate() {
            let d = super::super::apart(start[k].1[0], *at);
            assert!(d <= 10, "it starts where it stands: {d}");
        }
        assert!(super::super::apart(end[0].1[1], goal) <= 10);
        // The back 3 m behind the front and the side 0.7 m to its left, along the new heading.
        let r = |v: f64| v as i64;
        let back = Vec3::new(
            goal.x - r(3e6 / 2f64.sqrt()),
            0,
            goal.z - r(3e6 / 2f64.sqrt()),
        );
        assert!(super::super::apart(end[1].1[1], back) <= 2_000);
        let d = super::super::apart(end[2].1[1], end[0].1[1]);
        assert!(
            (d - (1_500_000f64.hypot(700_000f64)) as i64).abs() <= 2_000,
            "{d}"
        );
    }

    /// A walk of the way that was held up is not sent again: the way is searched from where the crew stands.
    #[test]
    fn a_walk_held_up_is_not_sent_again() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let mut asked = e.routes_asked();
        let way = found(&mut asked[0]);
        e.route_back(&tree, &asked[0], way);
        let Next::Go(p, _) = e.on_route(&tree, &c, crew, errand, AT, 0) else {
            panic!("on its way");
        };
        let why = super::super::refusal("souls:crew-held-up", "held");
        let held = super::super::steps::BuildWait::Held(errand.part, p, why);
        e.build_waits.insert(crew, held);
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, AT, 0),
            Next::Free
        ));
        assert!(matches!(sent(&mut e, &tree, &c, crew, errand), Next::Wait));
        assert_eq!(e.routes_asked().len(), 1);
    }

    /// Where the search proves that there is none, the part is set down, asked on each pass until it is on its way down;
    /// unless what it read has changed since.
    #[test]
    fn no_way_is_told_while_what_it_read_stands() {
        let (mut e, tree, c, crew, errand) = crew(&[[0, 5 * M]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let mut asked = e.routes_asked();
        let way = found(&mut asked[0]);
        assert_eq!(way.as_ref().unwrap_err().0.name, "carry-load-blocked");
        e.route_back(&tree, &asked[0], way);
        for _ in 0..3 {
            let Next::Blocked(why, _) = e.on_route(&tree, &c, crew, errand, AT, 0) else {
                panic!("no way");
            };
            let said = &why.refusal.detail;
            assert!(said.contains("meets the box at"), "{said}");
        }
        for f in e.fixed.values_mut() {
            f.1.push((errand.part, 1));
        }
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, AT, 0),
            Next::Free
        ));
    }

    /// A search that gave up is told as one, not sent off all the same: the part is set down, and a lift of another place
    /// asks afresh.
    #[test]
    fn a_search_that_gave_up_says_so() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        let asked = e.routes_asked();
        e.route_back(&tree, &asked[0], blocked("carry-unproven"));
        for _ in 0..3 {
            let Next::Blocked(why, _) = e.on_route(&tree, &c, crew, errand, AT, 0) else {
                panic!("not sent");
            };
            assert_eq!(why.refusal.name, "carry-unproven");
        }
        let other = Errand {
            goal: (errand.goal.0, 2),
            lifted: 9,
            ..errand
        };
        assert!(matches!(
            e.on_route(&tree, &c, crew, other, AT, 0),
            Next::Free
        ));
        assert!(matches!(sent(&mut e, &tree, &c, crew, other), Next::Wait));
    }

    /// With no thread to search them, crews go as they did before there were ways.
    #[test]
    fn with_nobody_to_search_a_crew_goes_as_before() {
        let (mut e, tree, c, crew, errand) = crew(&[[600_000, 2_500_000]]);
        let _ = sent(&mut e, &tree, &c, crew, errand);
        e.routes_off();
        assert!(matches!(
            e.on_route(&tree, &c, crew, errand, AT, 0),
            Next::Free
        ));
        assert!(matches!(
            sent(&mut e, &tree, &c, crew, errand),
            Next::Go(..)
        ));
    }
}
