//! Offset release and immediate retirement while a load is lowering.
use super::let_down::{Hung, LettingDown, leans};
use super::*;
use replica::kinds::sizes::Size;
use replica::pose::Quat;
use sim::activity::carry::{F_LEFT_IN_AIR, Quad};
use sim::controller::Stance;
use sim::edit::safety::Who;

/// The loads that hang in the air with nobody at them (#9493), read from their nodes at a start.
#[derive(Default)]
pub(super) struct LeftInAir {
    /// Whether this start has read them yet.
    read: bool,
    /// Each, since when, and when it is looked at again: its node says so from the next tick on.
    pub(super) loads: BTreeMap<Id, Hung>,
    /// What is under way to bring one down.
    pub(super) down: LettingDown,
}

/// Where and when `load`'s node says it was let go in the air ([`F_LEFT_IN_AIR`]).
pub(super) fn let_go_at(tree: &Tree, load: Id) -> Option<(Value, Micros)> {
    let n = tree.node(tree.handle(load)?)?;
    let Value::Array(said) = n.fields().get(&F_LEFT_IN_AIR)? else {
        return None;
    };
    match said.as_slice() {
        [at, Value::Uint(since)] => Some((at.clone(), Micros::try_from(*since).ok()?)),
        _ => None,
    }
}

/// Where `load` is now, as [`F_LEFT_IN_AIR`] holds it.
pub(super) fn pose_now(tree: &Tree, load: Id) -> Option<Value> {
    let n = tree.node(tree.handle(load)?)?;
    let at = n.place()?;
    let pose = replica::pose::Pose {
        frame: replica::pose::Frame {
            node: n.parent()?,
            slot: n.slot(),
        },
        position: at.position,
        orientation: at.orientation,
        support: at.support,
    };
    Some(pose.to_value())
}

/// The existing assignment expressed relative to its standing holder.
/// The heading is fixed for a release, so translating the node translates
/// both contact points by the same amount.
pub(super) struct OffsetHolder {
    hand: crate::assembly::Carrier,
    start: (Vec3, Quat),
    relative: [Vec3; 2],
}

impl Engine {
    /// #9493: `load`, just put on its ground in the air as its last carrier went, is one the world knows of: its node
    /// says where it was let go.
    pub(super) fn left_in_the_air(&mut self, tree: &mut Tree, load: Id, now: Micros) {
        let said = pose_now(tree, load)
            .ok_or_else(|| refusal("node-missing", show(load)))
            .and_then(|at| {
                let since = Value::Uint(u64::try_from(now).unwrap_or(0));
                let said = Value::Array(vec![at, since]);
                self.set_goal(tree, now, load, vec![(F_LEFT_IN_AIR, said)])
            });
        match said {
            Ok(()) => {
                self.in_air.loads.insert(load, Hung::new(now, now));
            }
            Err(r) => eprintln!("worldd: {} left in the air was not said: {r}", show(load)),
        }
    }

    /// #9493: which loads still hang where they were let go, at the start of the tick at `now`: read from every node once
    /// a start, then each compared with where it is. One that is anywhere else hangs no more, and its node no longer
    /// says so. Their number and how long the first of them has hung are in `health.json`.
    pub(super) fn count_in_the_air(&mut self, live: &Tree, tree: &mut Option<Tree>, now: Micros) {
        if !std::mem::replace(&mut self.in_air.read, true) && live.ever_held(F_LEFT_IN_AIR) {
            let mut stack = vec![live.root()];
            while let Some(h) = stack.pop() {
                stack.extend(live.children(h).into_iter().flatten());
                let Some(id) = live.node(h).map(|n| n.id()) else {
                    continue;
                };
                if let Some((_, since)) = let_go_at(live, id) {
                    self.in_air.loads.insert(id, Hung::new(since, now));
                }
            }
        }
        if !self.in_air.loads.is_empty() {
            let loads = std::mem::take(&mut self.in_air.loads);
            for (load, mut hung) in loads {
                let said = let_go_at(live, load);
                let hangs = match &said {
                    Some((at, _)) => Some(at) == pose_now(live, load).as_ref(),
                    // Just let go: what it says is not applied yet.
                    None => now < hung.since + replica::time::MICROS_PER_SECOND,
                };
                if hangs {
                    hung.leans = leans(live, load);
                    self.in_air.loads.insert(load, hung);
                } else if said.is_some() {
                    let tr = tree.get_or_insert_with(|| live.frozen());
                    let none = vec![(F_LEFT_IN_AIR, Value::Array(Vec::new()))];
                    if let Err(r) = self.set_goal(tr, now, load, none) {
                        eprintln!("worldd: {} hangs no more, not said: {r}", show(load));
                    }
                }
            }
        }
        let loads = &self.in_air.loads;
        let oldest = loads.values().map(|k| k.since).min();
        let leaning = loads.values().filter(|k| k.leans).count();
        let new = loads.values().filter(|k| !k.leans && k.looked.is_none());
        let [all, leaning, new] = [loads.len(), leaning, new.count()].map(|n| n as u64);
        crate::measures::loads_in_air(all, oldest.map_or(0, |since| now - since), leaning, new);
    }

    pub(super) fn offset_holder(
        &self,
        tree: &Tree,
        c: &Controller,
        carry: &Carry,
        h: &Holds,
        start: (Vec3, Quat),
    ) -> Option<OffsetHolder> {
        let body = h.holds.first()?.body;
        let activity = carry.activity;
        if !self
            .activities
            .everyone(activity)?
            .iter()
            .any(|m| m.body == body)
            || self.activities.holder(body) != Some(activity)
            || !sim::slots::hands::on_load(tree, body)
                .is_some_and(|b| b.load == carry.board && b.activity == activity)
            || !stands_to_hold(c, body)
        {
            return None;
        }
        let actual = c.build(body)?;
        let mut hand = self
            .contact_carriers(tree, carry.ground, activity, h, |_| {
                sim::slots::standing_reach(actual)
            })
            .pop()?
            .1;
        hand.feet = stands_on(tree, c, carry.ground, body).ok()?;
        hand.more = reach_more(c, body);
        let contacts = hand.hands.unwrap_or([hand.grip; 2]);
        // Apply the exact squared-distance test to default midpoints too.
        hand.hands = Some(contacts);
        crate::assembly::out_of_reach(&[hand], start).ok()?;
        let relative = |v| {
            start
                .0
                .plus(start.1.rotate(v).ok()?)
                .ok()?
                .minus(hand.feet)
                .ok()
        };
        Some(OffsetHolder {
            hand,
            start,
            relative: [relative(contacts[0])?, relative(contacts[1])?],
        })
    }
}

impl OffsetHolder {
    /// Fast rejection before the geometric and body queries.
    pub(super) fn reaches(&self, [x, z]: [i64; 2]) -> bool {
        let limit = self.hand.plan_reach();
        self.relative.iter().all(|p| {
            let dx = i128::from(p.x) + i128::from(x);
            let dz = i128::from(p.z) + i128::from(z);
            dx * dx + dz * dz <= i128::from(limit).pow(2)
        })
    }

    /// Linear interpolation is convex. Rounding truncates each component
    /// towards its starting value, so enclose that error all along the leg.
    pub(super) fn leg(&self, a: [i64; 2], b: [i64; 2]) -> bool {
        let limit = self.hand.plan_reach();
        self.relative.iter().all(|&p| leg_in_reach(limit, p, a, b))
    }

    pub(super) fn can_lower(&self, d: [i64; 2], y: i64) -> bool {
        let p = self.start.0;
        let goal = Vec3::new(p.x + d[0], y, p.z + d[1]);
        crate::assembly::out_of_reach(&[self.hand], (goal, self.start.1)).is_ok()
    }

    /// The forbidden positions of the load's centre are bounded by the
    /// person's square expanded by the load. Use its nearest outside corner.
    pub(super) fn corner(
        &self,
        p: [i64; 2],
        r: i64,
        d: [i64; 2],
        q: &sim::activity::carry::Quad,
        y: i64,
    ) -> Option<[i64; 2]> {
        // Allow one rounding margin for the sweep and one for each
        // rounded half-axis. This only proposes a corner. Both legs
        // still have to pass the full body and material checks.
        let r = r + 4 * carry_room::SWEEP_ROUNDING;
        let mut via = [0, 0];
        for i in 0..2 {
            let lo = p[i] - r - q.iter().map(|v| v[i]).max()?;
            let hi = p[i] + r - q.iter().map(|v| v[i]).min()?;
            via[i] = if lo > 0 {
                lo - 1
            } else if hi < 0 || d[i] > 0 {
                hi + 1
            } else {
                lo - 1
            };
        }
        sim::activity::carry::bend_times(via, d, self.start.0.y - y)?;
        (self.leg([0, 0], via) && self.leg(via, d)).then_some(via)
    }
}

fn leg_in_reach(limit: i64, p: Vec3, a: [i64; 2], b: [i64; 2]) -> bool {
    let limit = i128::from(limit).pow(2);
    // A rounded sample never leaves the rectangle spanned by the endpoints.
    // This includes an inward step from the exact radius.
    let extent = |u: i64, v: i64| i128::from(u.abs().max(v.abs())).pow(2);
    if extent(p.x + a[0], p.x + b[0]) + extent(p.z + a[1], p.z + b[1]) <= limit {
        return true;
    }
    let dx = (a[0] - b[0]).signum();
    let dz = (a[1] - b[1]).signum();
    [a, b]
        .iter()
        .all(|[x, z]| extent(p.x + x, p.x + x + dx) + extent(p.z + z, p.z + z + dz) <= limit)
}

#[test]
fn i9355_a_hand_exactly_at_the_limit_can_move_in_but_never_past_it() {
    let most = sim::activity::carry::GRIP_REACH;
    let p = Vec3::new(420_000, 0, 560_000);
    assert!(leg_in_reach(most, p, [0, 0], [-50_000, -50_000]));
    assert!(leg_in_reach(most, p, [-50_000, -50_000], [0, 0]));
    assert!(!leg_in_reach(most, p, [-50_000, -50_000], [1, 0]));
    assert!(!leg_in_reach(most, p, [0, 1], [-50_000, -50_000]));
}

/// Keep just the inputs used by the successful guard, never the
/// prepared maps. The world can change during the descent.
#[derive(Clone, Debug)]
pub(crate) struct LandingProof {
    pub(crate) basis: Arc<sim::ground::Versions>,
    pub(crate) judged: Vec<Who>,
    pub(crate) classes: BTreeMap<Id, Size>,
    pub(crate) unmapped: u64,
}

impl LandingProof {
    fn current(
        &self,
        basis: &Arc<sim::ground::Versions>,
        unmapped: u64,
        people: &[Who],
        classes: &BTreeMap<Id, Size>,
    ) -> bool {
        // The order is G2's. A walker can have both a current
        // pose and a next corner. Keep and compare both.
        Arc::ptr_eq(&self.basis, basis)
            && self.unmapped == unmapped
            && self.judged == people
            && people
                .iter()
                .all(|w| classes.get(&w.body) == self.classes.get(&w.body))
    }
}

/// A member can wait for a transfer. A forced removal cannot.
pub(super) enum Departure<'a> {
    Member,
    Forced(Option<Retirement<'a>>),
}

/// Whether one alone at a load must hold on to it ([`Engine::landing_owed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owed {
    /// It may let go.
    No,
    /// Where the load may come down is still being judged, or a restart still sets it down: soon known.
    Soon,
    /// No place near takes the load. It is asked again when its crew changes or the load is down
    /// ([`Engine::kept_changed`]); meanwhile the load itself is judged at a slowing pace ([`Slow`]).
    Nowhere,
}

/// Why the last carrier's load was given no rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoRest {
    /// Every place near was looked at, and none can take it.
    Nowhere,
    /// A place can take it, or the search found one, but nobody has judged yet what a load there would close.
    Unjudged,
}

impl NoRest {
    pub(super) fn rule(self) -> &'static str {
        match self {
            NoRest::Nowhere => "carry.no-clear-ground",
            NoRest::Unjudged => UNJUDGED,
        }
    }
}

const UNJUDGED: &str = "carry.landing-unjudged";

/// The shortest and the longest time between two judgings of a load that is asked slowly ([`Slow`], [`Again`]).
const SLOW_FROM: Micros = replica::time::MICROS_PER_SECOND;
const SLOW_MOST: Micros = 60 * replica::time::MICROS_PER_SECOND;

/// #10083: the longest for a load held by one whose client is there: what [`Again`] does not see change waits no longer.
const KEPT_MOST: Micros = 16 * replica::time::MICROS_PER_SECOND;
/// How many judgings look at every place near a load: at those on the rings, and with each of the later ones at the
/// next look between them.
const ROUND: u32 = SHIFTS + 1;
/// How far beyond the places near a load what stands there can still decide about them, µm: a body's room, and more.
const ABOUT: i64 = 1_000_000;

/// #9493: when a load that hangs with nobody at it, and that nothing takes, is looked at again.
pub(super) struct Slow {
    next: Micros,
    pace: Micros,
    /// Where each body stood that was in its way when it was judged last.
    near: BTreeMap<Id, Option<Vec3>>,
}

impl Slow {
    pub(super) fn new(now: Micros) -> Self {
        Slow {
            next: now,
            pace: SLOW_FROM,
            near: BTreeMap::new(),
        }
    }

    fn moved(&self, c: &Controller) -> bool {
        let at = |id: &Id| c.body(*id).map(|b| b.pose.position);
        self.near.iter().any(|(id, was)| at(id) != *was)
    }

    /// Whether its time has come, or one who was in its way has moved since.
    pub(super) fn due(&self, c: &Controller, now: Micros) -> bool {
        now >= self.next || self.moved(c)
    }

    pub(super) fn judged(&mut self, c: &Controller, near: &BTreeSet<Id>, now: Micros) {
        if self.moved(c) {
            self.pace = SLOW_FROM;
        }
        self.next = now + self.pace;
        self.pace = (self.pace * 2).min(SLOW_MOST);
        self.watch(c, near);
    }

    /// Those in its way are `near`, where they stand now.
    pub(super) fn watch(&mut self, c: &Controller, near: &BTreeSet<Id>) {
        let at = |id: &Id| c.body(*id).map(|b| b.pose.position);
        self.near = near.iter().map(|id| (*id, at(id))).collect();
    }
}

/// How one stands, as the search for a place reads it: where on the load's ground, and whether on its feet, to hold. A
/// load keeps clear of the whole length of one who lies or has a place.
type Stand = (Option<Vec3>, bool);

/// The outlines that stand about a load, with their heights.
type Things = Vec<(Quad, [i64; 2])>;

/// Who and what kept a crew's load from every place looked at in one judging ([`Engine::down_beside`]).
#[derive(Default)]
pub(super) struct Barred {
    pub(super) by: BTreeSet<Id>,
    /// Something else than those bodies and the things about it did, so that it can end unseen.
    pub(super) more: bool,
}

/// When a crew's load that no place near takes is judged again (#9493, #10083). Each place was barred by a body, by a
/// thing that stands there or by where its holder stands, so none can be free before one of those has changed. Until
/// then it is judged ever more seldom. From then on it is judged at every tick, until every place was looked at with
/// nothing changing meanwhile.
pub(super) struct Again {
    /// How many were in its crew: a change starts it anew.
    pub(super) crew: usize,
    /// Only one whose client is lost holds it ([`Engine::slow_down`]): the world may sleep over it.
    pub(super) lost: bool,
    /// How many judgings are still to come at once.
    at_once: u32,
    next: Micros,
    pace: Micros,
    /// The leave that waited for it when it was judged last.
    leave: Option<Id>,
    /// How each body stood that barred a place since the last change, and each of its crew.
    pub(super) near: BTreeMap<Id, Stand>,
    /// The things that stood about it, and the reading they are from.
    about: Option<(Fixed, Things)>,
    /// Something not watched kept it from a place at one of the looks since the last change ([`Barred::more`]).
    more: bool,
}

impl Again {
    fn new(crew: usize, now: Micros, at_once: u32) -> Self {
        Again {
            crew,
            lost: false,
            at_once,
            next: now,
            pace: SLOW_FROM,
            leave: None,
            near: BTreeMap::new(),
            about: None,
            more: false,
        }
    }

    /// Held by one whose client is lost, and nobody asks to leave: it is judged as seldom as #9493 has it.
    fn left_alone(&self) -> bool {
        self.lost && self.leave.is_none()
    }
}

/// The readings of the grounds one tick's loads are over, each made once ([`Engine::slow_due`]).
pub(super) type Grounds = std::cell::RefCell<BTreeMap<Id, Option<Fixed>>>;

/// How long somebody stops a load on its way down before another place is looked for, and the longest time between two
/// such looks, each twice as long after the last (#9665).
const ELSEWHERE_FROM: Micros = replica::time::MICROS_PER_SECOND;
const ELSEWHERE_MOST: Micros = 16 * replica::time::MICROS_PER_SECOND;

/// #9665: when another place is looked for, for a load that somebody stops on its way down.
pub(super) struct Elsewhere {
    /// The place it goes to, on the plan: another starts this anew.
    to: [i64; 2],
    next: Micros,
    pace: Micros,
    /// A place is being judged off the clock.
    judging: bool,
}

pub(super) struct Retirement<'a> {
    pub body: Id,
    pub live: &'a replica::apply::Replica,
    pub bodies: &'a crate::bodies::Bodies,
    pub unmapped: u64,
}

/// Whether a node may be on the same open ground as `ground`: also where either's is not known.
fn same_ground(tree: &Tree, ground: Id) -> impl Fn(Id) -> bool {
    let scene = |mut id: Id| loop {
        let n = tree.node(tree.handle(id)?)?;
        if replica::world_model::plain(n.kind().as_str()) == sim::ground::scene::GROUND {
            return Some(id);
        }
        id = n.parent()?;
    };
    let root = scene(ground);
    move |id| root.is_none() || scene(id).is_none_or(|v| Some(v) == root)
}

impl Engine {
    /// A body left out of the controller at restart can still
    /// appear on the tree. It has no build for checking a new path.
    /// A current successful judgment at the same place covers it.
    pub(super) fn retirement_checks(
        &self,
        tree: &Tree,
        c: &Controller,
        carry: &Carry,
        retiring: Option<Retirement<'_>>,
    ) -> (bool, bool, bool) {
        let affected = same_ground(tree, carry.ground);
        let Some(r) = retiring else {
            let missing = self.body_missing(tree, c, carry.ground);
            let others = missing
                || c.ids()
                    .any(|id| c.body(id).is_none_or(|b| affected(b.pose.frame.node)));
            return (others, missing, false);
        };
        let tree_only = crate::buildsafe::souls(r.live, &self.rules.kinds);
        let mut people = crate::buildsafe::judged(tree_only, &crate::buildsafe::moving(r.bodies));
        people.retain(|w| w.body != r.body);
        let others = people.iter().any(|w| affected(w.pose.frame.node));
        let missing = people
            .iter()
            .any(|w| affected(w.pose.frame.node) && c.body(w.body).is_none());
        let prior = self.probes.get(&carry.activity).is_some_and(|p| {
            p.iter().any(|x| {
                x.fit.is_none()
                    && x.board == carry.board
                    && carry.hoist.is_some_and(|h| x.rest == h.rest)
                    && x.proof.as_ref().is_some_and(|proof| {
                        proof.current(&r.bodies.form_map, r.unmapped, &people, &r.bodies.classes())
                    })
            })
        });
        (others, missing, prior)
    }

    /// Whether a body that may matter to a landing on `ground` is not in the controller. Gone and withdrawn leave the
    /// body in the world. Include it at its controlled position. No prior judgment is available for any affected body
    /// missing from the controller. It goes over every node of the world: a look at many places asks it once.
    pub(super) fn body_missing(&self, tree: &Tree, c: &Controller, ground: Id) -> bool {
        let affected = same_ground(tree, ground);
        crate::buildsafe::souls_in(tree, &self.rules.kinds)
            .iter()
            .any(|w| c.body(w.body).is_none() && affected(w.pose.frame.node))
    }

    /// No holder survives this tick (#7270). Check the current track
    /// first. If its rest is no longer legal, search from the actual
    /// occupied pose, never the carrying height or the preview's end.
    pub(super) fn retirement_rest(
        &self,
        c: &Controller,
        tree: &Tree,
        carry: &mut Carry,
        now: Micros,
        retiring: Option<Retirement<'_>>,
        was_lowering: bool,
    ) -> Result<([i64; 2], &'static str), NoRest> {
        let ground = carry.ground;
        let nowhere = || NoRest::Nowhere;
        carry.check_box_current(tree).map_err(|_| nowhere())?;
        let here = carry.lowering_here().ok_or_else(nowhere)?;
        let (at, Some(level)) = here else {
            return Err(NoRest::Nowhere);
        };
        let (fixed, _) = fixed_seated(tree, &self.loads, ground).map_err(|_| nowhere())?;
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let bodies =
            |q: &sim::activity::carry::Quad| under(c, tree, (ground, level), q, &[], places);
        let clear = |q: &sim::activity::carry::Quad, band: [i64; 2]| {
            crate::setdown::landing_blockers(tree, (&self.entries, now), c, ground, q, band)
                .is_ok_and(|v| v.is_empty())
        };
        let h = carry.hoist.ok_or_else(nowhere)?;
        self.return_room(tree, Some(c), carry, h.t1)
            .map_err(|_| nowhere())?;
        let (_, high) = carry.lowering_outline(at, 0).map_err(|_| nowhere())?;
        let valid = |plan: &mut Carry, check_routes: bool| -> Result<(), &'static str> {
            if plan.descent_change(&fixed).map_err(|r| r.name)? != 0 {
                return Err("carry.support-changed");
            }
            if plan.unverified_tilted_rest() {
                return Err(sim::activity::carry::UNBALANCED);
            }
            let target = plan.hoist.ok_or("carry.landing-state")?.to;
            let (q, band) = plan.lowering_outline(target, 0).map_err(|r| r.name)?;
            if !clear(&q, [band[0], high[1].max(band[1])]) {
                return Err(replica::edit::BURIES);
            }
            // An unjudged replacement can be made with other people
            // nearby only if it takes no walking ground away. Reject
            // obviously tall candidates before doing a full preview.
            if check_routes && sim::ground::blocks(band[0], band[1], true, level) {
                return Err(UNJUDGED);
            }
            plan.hoist.as_mut().expect("checked lowering").t1 = now;
            self.direct_landing_clear(tree, plan, now, check_routes)
                .map_err(|r| r.name)
        };
        // An unfinished step across must be judged again from here:
        // a body may have arrived along its way.
        let (check_routes, missing, prior) = self.retirement_checks(tree, c, carry, retiring);
        let reason = if h.at.0.x == h.to.0.x && h.at.0.z == h.to.0.z {
            // A simultaneous retirement before lowering starts keeps
            // #7353's immediate release. A track already underway may
            // rely on its probe only while the same judgment holds.
            let fresh = prior && !h.clock.changed_rest;
            if missing && !fresh {
                return Err(NoRest::Unjudged);
            }
            match valid(
                carry,
                check_routes && (h.clock.changed_rest || (was_lowering && !prior)),
            ) {
                Ok(()) => return Ok(([0, 0], "")),
                Err(rule) => rule,
            }
        } else {
            "carry-load-blocked"
        };
        if missing {
            return Err(NoRest::Unjudged);
        }
        // Whether a place failed only for want of a judgment, the one under it first.
        let unjudged = std::cell::Cell::new(reason == UNJUDGED);
        let none = || match unjudged.get() {
            true => NoRest::Unjudged,
            false => NoRest::Nowhere,
        };
        let up = Vec3::new(0, 1_000_000, 0);
        if at.1.rotate(up).map_err(|_| none())? != up {
            return Err(none());
        }
        let mut plan = carry.planning_copy();
        plan.track.clear();
        plan.hoist = None;
        let straight = plan.release_borne(&fixed, Some(here));
        let try_place = |plan: &mut Carry, d: [i64; 2]| {
            plan.hoist = None;
            plan.bend = None;
            plan.aside = Some(d);
            plan.release(tree, now, ground, Some(here), "souls:partner-left")
                .is_ok()
                && match valid(plan, check_routes) {
                    Ok(()) => true,
                    Err(rule) => {
                        unjudged.set(unjudged.get() || rule == UNJUDGED);
                        false
                    }
                }
        };
        let d = if straight && try_place(&mut plan, [0, 0]) {
            [0, 0]
        } else {
            plan.hoist = None;
            plan.planning_copy()
                .accepted_asides(
                    Some(here),
                    &fixed,
                    bodies,
                    |d, q, band| {
                        if !clear(q, band) {
                            return false;
                        }
                        if check_routes && sim::ground::blocks(band[0], band[1], true, level) {
                            unjudged.set(true);
                            return false;
                        }
                        try_place(&mut plan, d)
                    },
                    1,
                )
                .ok()
                .and_then(|v| v.first().copied())
                .ok_or_else(none)?
        };
        let mut end = plan.hoist.ok_or_else(none)?;
        end.transfer = h.transfer;
        end.by = h.by;
        end.t0 = h.t0;
        carry.hoist = Some(end);
        Ok((d, reason))
    }

    /// #9493: whether `body`, the last carrier of `activity`, must not let go yet: where its load may come down is not
    /// judged, so letting go now would leave it in the air. Its hold stays as it is (it gets no order and is not moved),
    /// and the load goes on down as with any carrier left holding. A load not on its way down yet is asked for from now
    /// on. False when the answer is known: then the release is today's. One whose body stays (`retiring` none: its client
    /// is lost) holds on where no place near can take the load, too: the load is looked at again, and somebody may join it.
    /// Not only a question: a load whose landing is owed is put among those judged each tick, and a walk with it stops.
    pub(super) fn landing_owed(
        &mut self,
        c: &Controller,
        tree: &Tree,
        activity: Id,
        body: Id,
        retiring: Option<Retirement<'_>>,
        now: Micros,
    ) -> Owed {
        let last = match self.supported_return(tree, activity) {
            Some(h) => h.holds.len() == 1 && h.of(body).is_some(),
            None => {
                self
                .activities
                .everyone(activity)
                .is_some_and(|m| m.len() == 1 && m[0].body == body)
                // One in the crew whose hands are not on the load holds nothing, and is never made a holder.
                && super::holds_on(tree, activity).is_none_or(|h| h.of(body).is_some())
            }
        };
        let landing = self.carry_landings.get(&activity).map(|(k, _)| k);
        let Some(carry) = self.carries.get(&activity).or(landing).filter(|_| last) else {
            return Owed::No;
        };
        let nowhere = match retiring {
            None => Owed::Nowhere,
            Some(_) => Owed::No,
        };
        // #9464: working it out has ended the world before, so it is not done here, and nobody else judges it unasked:
        // one who leaves the world is let go at once and the load stays, one whose body stays holds on.
        if self.left_out(&activity) {
            return nowhere;
        }
        // #9464: a restart still sets it down, in its turn.
        if self.owed.contains(&activity) {
            return Owed::Soon;
        }
        let work = self.work.clone();
        let _on = work.on(activity, carry.board);
        let mut plan = carry.planning_copy();
        let was_lowering = carry.lowering();
        let here = self.kept.get(&activity).and_then(|k| k.1);
        if !was_lowering {
            if !self.judges {
                return Owed::No;
            }
            // Every place near has been judged and refused. One who leaves the world waits for no look between the rings
            // (#9719): once those have none it goes; whoever stays holds on until the last look.
            if self.no_ground.contains(&activity) || retiring.is_some() && self.looks_on(activity) {
                return nowhere;
            }
            // Straight down where nobody refused it, else the places beside are still being judged.
            let straight = !self.landing_refused(activity)
                && Fixed::of(tree, carry.ground).is_ok_and(|f| carry.release_borne(&f, here))
                && self
                    .release_onto(c, tree, carry, here.map(|h| h.0), now)
                    .is_empty();
            let ground = plan.ground;
            if !straight {
                self.bring_down(activity);
                return Owed::Soon;
            }
            match plan.release(tree, now, ground, here, "souls:partner-left") {
                Ok(Some(_)) => {}
                Ok(None) | Err(_) => return Owed::No,
            }
        }
        let owed = match self.retirement_rest(c, tree, &mut plan, now, retiring, was_lowering) {
            Ok(_) => Owed::No,
            Err(NoRest::Unjudged) => Owed::Soon,
            Err(NoRest::Nowhere) => nowhere,
        };
        if owed != Owed::No && !was_lowering {
            self.bring_down(activity);
        }
        owed
    }

    /// What tells a waiting leave of `body` that its load may be down or judged by now, without judging it: the crew
    /// whose load it alone holds, whether that is on its way down, and when its landing was last judged. None: no load.
    pub fn alone_holding(&self, body: Id) -> Option<(Id, bool, Option<Micros>)> {
        let alone = |a: &Id| {
            let all = self.activities.everyone(*a);
            all.is_some_and(|m| m.len() == 1 && m[0].body == body)
        };
        let mut held = self.carries.keys().chain(self.carry_landings.keys());
        let a = *held.find(|a| alone(a))?;
        let answers = self.probes.get(&a).into_iter().flatten();
        let judged = answers
            .filter_map(|p| p.answer.as_ref().map(|(t, _)| *t))
            .max();
        let down = self.carry_landings.contains_key(&a)
            || self.carries.get(&a).is_some_and(Carry::lowering);
        Some((a, down, judged))
    }

    /// #9493: crew `activity`'s load is held only by one whose client is lost, and no place takes it yet: from now on it
    /// is judged again at a slowing pace ([`Again`]), until its crew changes or it lies.
    pub(super) fn slow_down(&mut self, activity: Id, now: Micros) {
        let crew = self.crew_of(activity);
        let new = || Again::new(crew, now, 1);
        let slow = self.slow.entry(activity).or_insert_with(new);
        if slow.crew != crew {
            *slow = new();
        }
        slow.lost = true;
    }

    fn crew_of(&self, activity: Id) -> usize {
        self.activities.everyone(activity).map_or(0, <[_]>::len)
    }

    /// Whether crew `activity`'s kept load is judged again at `now`: always, but for one that no place near takes
    /// ([`Again`]), whose time has not come while all about it is as it was.
    pub(super) fn slow_due(
        &self,
        tree: &Tree,
        c: &Controller,
        activity: Id,
        now: Micros,
        grounds: &Grounds,
    ) -> bool {
        self.slow.get(&activity).is_none_or(|s| {
            s.at_once > 0
                || now >= s.next
                || self.looks_on(activity)
                || self.stirred(s, tree, c, activity, now, grounds)
        })
    }

    /// Whether anything changed since crew `activity`'s load was judged as `s` has it: its crew, how one stands who
    /// barred a place, or a thing about it. One who asks to leave is not kept waiting for it either.
    fn stirred(
        &self,
        s: &Again,
        tree: &Tree,
        c: &Controller,
        activity: Id,
        now: Micros,
        grounds: &Grounds,
    ) -> bool {
        let Some(carry) = self.carries.get(&activity) else {
            return true;
        };
        let leave = self.waiting_leave(activity);
        if s.crew != self.crew_of(activity)
            || leave.is_some() && leave != s.leave
            || self.stands(tree, c, carry.ground, now, s.near.keys().copied()) != s.near
        {
            return true;
        }
        let Some((read, about)) = &s.about else {
            return false;
        };
        let mut grounds = grounds.borrow_mut();
        let fixed = grounds
            .entry(carry.ground)
            .or_insert_with(|| Fixed::of(tree, carry.ground).ok());
        fixed
            .as_ref()
            .is_none_or(|f| !f.same_reading(read) && self.things_about(activity, f) != *about)
    }

    /// How each of `bodies` stands on `ground`.
    fn stands(
        &self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        now: Micros,
        bodies: impl Iterator<Item = Id>,
    ) -> BTreeMap<Id, Stand> {
        let points = self.slot_points();
        let points = &*points;
        let on = Onto::with_places(ground, carry_room::PlacesNow { points, now });
        let stand = |id| {
            let body = c.body(id);
            let lies = c.input(id).is_some_and(|i| i.stance == Stance::Lie);
            let stands = stands_to_hold(c, id) && !lies;
            (body.and_then(|m| feet_in(tree, &on, m)), stands)
        };
        bodies.map(|id| (id, stand(id))).collect()
    }

    /// What stands about crew `activity`'s load, as far as the places beside it reach.
    fn things_about(&self, activity: Id, fixed: &Fixed) -> Things {
        let here = self.kept.get(&activity).and_then(|k| k.1);
        let at = (self.carries.get(&activity)).and_then(|carry| {
            let q = carry.release_landing(here.map(|h| h.0)).ok()??;
            let half = carry.load.half;
            Some((q, 2 * half.x.max(half.y).max(half.z) + ABOUT))
        });
        at.map_or_else(Things::new, |(q, far)| fixed.about(&q, far))
    }

    /// Crew `activity`'s kept load was judged at `now` and still has nowhere to go: the next time comes later. `barred`:
    /// who and what barred the places near, if they were looked at; only then does a load begin to be asked slowly.
    pub(super) fn slow_judged(
        &mut self,
        tree: &Tree,
        c: &Controller,
        activity: Id,
        barred: Option<Barred>,
        now: Micros,
    ) {
        let crew = self.crew_of(activity);
        if barred.is_some() {
            let new = || Again::new(crew, now, ROUND);
            self.slow.entry(activity).or_insert_with(new);
        }
        let ground = self.carries.get(&activity).map(|k| k.ground);
        let (Some(s), Some(ground)) = (self.slow.get(&activity), ground) else {
            return;
        };
        let grounds = Grounds::default();
        let changed = self.stirred(s, tree, c, activity, now, &grounds);
        // Judged with no look at the places near: what refused it is not known here.
        let unseen = barred.is_none();
        let Barred { mut by, more } = barred.unwrap_or_default();
        by.extend(self.waiting_said.get(&activity).into_iter().flatten());
        let members = self.activities.everyone(activity).into_iter().flatten();
        by.extend(members.map(|m| m.body));
        let near = self.stands(tree, c, ground, now, by.into_iter());
        let fixed = grounds.into_inner().remove(&ground);
        let fixed = fixed.unwrap_or_else(|| Fixed::of(tree, ground).ok());
        let about = fixed.map(|f| (f.clone(), self.things_about(activity, &f)));
        let more = more || unseen || about.is_none();
        let (leave, looks_on) = (self.waiting_leave(activity), self.looks_on(activity));
        let Some(s) = self.slow.get_mut(&activity) else {
            return;
        };
        if changed {
            (s.at_once, s.pace, s.more) = (ROUND, SLOW_FROM, false);
            s.near.clear();
        }
        s.more |= more;
        (s.crew, s.leave, s.about) = (crew, leave, about);
        s.near.extend(near);
        s.at_once = s.at_once.saturating_sub(1);
        if s.at_once > 0 || looks_on {
            return;
        }
        let alone = s.left_alone();
        if s.more && !alone {
            s.pace = SLOW_FROM;
        }
        s.next = now + s.pace;
        s.pace = (s.pace * 2).min(if alone { SLOW_MOST } else { KEPT_MOST });
    }

    /// Crew `activity`'s load is judged and brought down from the next tick on, as when a carrier has left the others
    /// holding ([`Engine::gone_down`]); a walk it is on stops.
    fn bring_down(&mut self, activity: Id) {
        if self.kept.contains_key(&activity) {
            return;
        }
        let why = "souls:partner-left";
        self.kept.insert(activity, (why, None));
        if self.led.contains_key(&activity) {
            self.broke.insert(activity, why);
        }
    }

    /// #9493: whether the Soul of `body` cannot leave the world yet, holding alone a load that must first come down
    /// ([`Engine::landing_owed`]): the crew's node says so once. One found held at a restart is not down either.
    pub fn retire_owed(
        &mut self,
        live: &replica::apply::Replica,
        bodies: &crate::bodies::Bodies,
        unmapped: u64,
        body: Id,
        now: Micros,
    ) -> bool {
        let c = &bodies.runner.controller;
        let owed = self.activities.ids().into_iter().find(|&activity| {
            let retiring = Some(Retirement {
                body,
                live,
                bodies,
                unmapped,
            });
            let alone = |m: &[replica::activity::Member]| m.len() == 1 && m[0].body == body;
            self.riding.iter().any(|(a, _)| *a == activity)
                && self.activities.everyone(activity).is_some_and(alone)
                || self.landing_owed(c, live.tree(), activity, body, retiring, now) != Owed::No
        });
        if let Some(activity) = owed {
            self.say_owed(&mut live.tree().frozen(), activity, now);
            self.collect(None);
        }
        owed.is_some()
    }

    /// #9665: whether another place is to be looked for now for crew `a`'s load, which somebody stops on its way down:
    /// after a second of that, then ever more seldom. Only for a break-off's load, level, that one person still holds or
    /// that is out of everybody's hands (#9142): two who hold it, or the one who asked for it to be put here, can act
    /// themselves. One load begins to look at a tick and one goes on, its last place judged: another that is due looks at
    /// the next tick.
    pub(super) fn elsewhere_due(&mut self, tree: &Tree, a: Id, now: Micros) -> bool {
        use sim::activity::carry::Phase;
        let Some(carry) = self.carries.get(&a) else {
            return false;
        };
        let Some(h) = carry.hoist.filter(|h| {
            matches!(h.phase, Phase::Release(why) if why != LIFT_RETURN && why != fit_return::HELD)
                && !h.clock.undoes_lift
                && h.from.1 == h.to.1
                && matches!(h.at.1.parts(), [_, 0, _, 0])
        }) else {
            return false;
        };
        let one = super::holds_on(tree, a).is_some_and(|x| {
            x.load == carry.board
                && (x.phase == grips::RELEASED || x.phase == grips::CARRY && x.holds.len() == 1)
        });
        if !one || self.departures.rests_for(a) {
            return false;
        }
        let out = self.probe_out(a);
        let to = [h.to.0.x, h.to.0.z];
        let anew = || Elsewhere {
            to,
            next: now + ELSEWHERE_FROM,
            pace: ELSEWHERE_FROM,
            judging: false,
        };
        let e = self.elsewhere.entry(a).or_insert_with(anew);
        if e.to != to {
            *e = anew();
        }
        let due = if e.judging { !out } else { now >= e.next };
        due && self.looked_elsewhere[usize::from(e.judging)] != Some(now)
    }

    /// #9665: whether crew `a`'s load, on its way down, is looking for another place and has places left to be judged.
    pub(super) fn goes_through_places(&self, a: Id) -> bool {
        self.elsewhere.get(&a).is_some_and(|e| e.judging)
            && self.carries.get(&a).is_some_and(Carry::lowering)
    }

    /// #9665: looks for another place for crew `a`'s load from where it hangs, as `in_way` keep it from the one it goes
    /// to: judged as the first was ([`Engine::place_beside`]), within the reach of the one who holds it unless they let
    /// go of it as it sets off ([`Engine::out_of_hands`]). Whether it goes there from now on. If not, it still goes to the place it had, as soon as that is clear.
    pub(super) fn look_elsewhere(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        a: Id,
        now: Micros,
        in_way: BTreeSet<Id>,
    ) -> bool {
        use sim::activity::carry::Phase;
        let Some(carry) = self.carries.get(&a) else {
            return false;
        };
        let (Some(Phase::Release(why)), Some(here)) =
            (carry.hoist.map(|h| h.phase), carry.lowering_here())
        else {
            return false;
        };
        let mut plan = carry.planning_copy();
        plan.hoist = None;
        plan.track.clear();
        plan.aside = None;
        plan.bend = None;
        let (load, ground) = (carry.board, carry.ground);
        let world = (now, Actor::World, Cause::World);
        let mut judging = false;
        let found = match in_way.is_empty() {
            true => None,
            false => {
                let goes_on = self.elsewhere.get(&a).is_some_and(|e| e.judging);
                self.looked_elsewhere[usize::from(goes_on)] = Some(now);
                let still: &Tree = tree;
                let beside = Fixed::at_one_time(still, || {
                    let fixed = (Fixed::of(still, ground).ok(), false);
                    self.place_beside(c, still, plan, Some(here), why, world, fixed)
                });
                match beside {
                    Beside::Goes(plan) => Some(plan),
                    Beside::Judging(_) => {
                        judging = true;
                        None
                    }
                    Beside::Failed(_) | Beside::Nowhere(..) => None,
                }
            }
        };
        let begun = found.and_then(|mut plan| {
            let aside = plan.aside;
            match plan.release(tree, now, ground, Some(here), why) {
                Ok(Some(times)) => Some((plan, aside, times)),
                _ => None,
            }
        });
        let Some((mut plan, aside, times)) = begun else {
            if let Some(e) = self.elsewhere.get_mut(&a) {
                if !judging {
                    e.next = now + e.pace;
                    e.pace = (e.pace * 2).min(ELSEWHERE_MOST);
                }
                e.judging = judging;
            }
            return false;
        };
        let written = plan.log.parts.drain(..).flatten();
        self.activities.stream.extend(written);
        let gone = self.out_of_hands(c, tree, &plan, None);
        self.carries.insert(a, plan);
        self.elsewhere.remove(&a);
        self.landing_waits.remove(&a);
        // What its first landing could not do says nothing of this one: it is written with the walkers' maps again.
        self.landings_unmapped.remove(&a);
        let rule = (replica::edit::BURIES, why);
        self.say_waiting(tree, (a, load), rule, (None, aside), in_way, world);
        self.activities.next = tree.next();
        if let Err(e) =
            (self.activities).carry_track(tree, a, load, "souls:set-down", times, Some(why), world)
        {
            eprintln!("worldd: the way to another place was not said: {e}");
        }
        if gone {
            super::let_go(&mut self.activities, tree, a, world);
        }
        true
    }

    /// Says on crew `activity` that its load is still held as where it may land is not judged yet, once.
    pub(super) fn say_owed(&mut self, tree: &mut Tree, activity: Id, now: Micros) {
        let landing = self.carry_landings.get(&activity).map(|(k, _)| k);
        let carry = self.carries.get(&activity).or(landing);
        let Some(load) = carry.map(|k| k.board) else {
            return;
        };
        if self.no_ground.contains(&activity) || self.waiting_said.contains_key(&activity) {
            return;
        }
        self.say_waiting(
            tree,
            (activity, load),
            (UNJUDGED, "souls:partner-left"),
            (None, None),
            BTreeSet::new(),
            (now, Actor::World, Cause::World),
        );
    }

    /// A final retirement can succeed without fulfilling the explicit
    /// request already on the way down. Check the actual transfer in
    /// the original rest frame. A change of support height alone is OK.
    pub(super) fn retirement_reply(
        &mut self,
        tree: &Tree,
        carry: &Carry,
        requested: Option<sim::activity::carry::Hoist>,
        supported: bool,
    ) {
        let Some(h) = requested else { return };
        let Some((id, soul)) = h.by else { return };
        if self.answering.get(&carry.activity) != Some(&id) {
            return;
        }
        let (ground, at, turn) = h.rest;
        if supported
            && tree
                .handle(carry.board)
                .and_then(|b| tree.node(b))
                .is_some_and(|n| {
                    n.parent() == Some(ground)
                        && n.slot().is_none()
                        && n.place().is_some_and(|p| {
                            p.position.x == at.x && p.position.z == at.z && p.orientation == turn
                        })
                })
        {
            return;
        }
        let detail = if supported {
            "The last carrier left. The load had to rest at another place. Inspect its position before continuing."
        } else {
            "The last carrier left without a safe rest. The load remains unsupported at its last position."
        };
        self.answering.remove(&carry.activity);
        self.interrupted_landings
            .push((id, soul, refusal("act.interrupted", detail)));
    }

    /// A sufficient test for a new emergency rest, never a replacement
    /// for the normal off-clock guard. A loose load on open ground adds
    /// no walkable top. Its boxes must all be low enough to step over
    /// even at the lowest terrain under each (as in ground preparation).
    /// A floor may connect to other levels: no such shortcut there.
    fn leaves_walks_open(tree: &Tree, carry: &Carry) -> bool {
        use sim::ground::scene::{self, Terrain};
        let (Some(ground), Some(load)) = (tree.handle(carry.ground), tree.handle(carry.board))
        else {
            return false;
        };
        if tree
            .node(ground)
            .is_none_or(|n| replica::world_model::plain(n.kind().as_str()) != scene::GROUND)
        {
            return false;
        }
        let Ok(terrain) = Terrain::of(tree, carry.ground) else {
            return false;
        };
        let Ok(solids) = scene::solids_under(tree, load, ground) else {
            return false;
        };
        !solids.is_empty()
            && solids.iter().all(|s| {
                let height = scene::box_over_ground(terrain.as_ref(), s);
                let top = scene::box_over_lowest(terrain.as_ref(), s);
                let bottom = height - (s.y1 - s.y0);
                top <= sim::ground::BODY_LOW * 1000 && !sim::ground::blocks(bottom, top, true, 0)
            })
    }

    /// Preview the last step after a veto, for a direct fallback or
    /// at retirement. Only needed with another lowering present or when
    /// an unjudged emergency rest must leave routes intact. A driven
    /// thing's ground (#4932) is asked of the load's outline and its
    /// boxes, with no preview.
    pub(super) fn direct_landing_clear(
        &self,
        live: &Tree,
        carry: &Carry,
        now: Micros,
        check_routes: bool,
    ) -> R<()> {
        let mut others = self
            .lowering_poses()
            .filter(|c| c.activity != carry.activity)
            .peekable();
        self.leaves_driven_room(live, carry, now)?;
        if !check_routes && others.peek().is_none() {
            return Ok(());
        }
        let mut copy = carry.planning_copy();
        let mut tree = live.frozen();
        let mut mint = self.mint.clone();
        if !copy.lower(&mut tree, now, || {
            mint.mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
        })? {
            return Err(refusal(
                "carry.landing-state",
                "the landing has not reached its rest",
            ));
        }
        if check_routes && !Self::leaves_walks_open(&tree, carry) {
            return Err(refusal(
                "carry.landing-unjudged",
                "the new rest could close a route",
            ));
        }
        for other in others {
            clear_of_lowering(other, &tree, &[carry.board])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept_reads_tests::far_boxes;
    use super::super::turning::support_tests::{fixture, town};
    use super::*;

    const NOW: Micros = 6_000_000;

    /// How far beside where it is held each load of [`on_their_way`] goes down, along z.
    const BESIDE: i64 = 450_000;

    /// A crew's load held at each of `zs`, on its way down since [`NOW`] to [`BESIDE`] it, where one of no crew stands:
    /// each crew and that one.
    fn on_their_way(
        zs: &[i64],
    ) -> (
        Engine,
        Tree,
        Controller,
        sim::walk::town::Town,
        Vec<(Id, Id)>,
    ) {
        use super::super::turning::support_tests::crews_fixture;
        use replica::pose::Quat;
        let under = Some(Vec3::new(0, 0, zs[0] + BESIDE));
        let (mut e, mut tree, mut c, acts) =
            crews_fixture(under, 400_000, 0, zs, false, false, None, None);
        let town = town(&e, &tree, &acts[0]);
        let mut crews = Vec::new();
        for (act, z) in acts.iter().zip(zs) {
            let a = act.target.unwrap();
            // Started, so that who holds the load can lower it beside.
            let ask = sim::activity::Ask {
                soul: act.soul,
                intent: act.id,
                at: 5_000_000,
            };
            e.activities.next = tree.next();
            e.activities.start(&mut tree, &mut c, ask, a).unwrap();
            let at = Vec3::new(0, 0, z + BESIDE);
            let stands = |b: &Id| c.body(*b).unwrap().pose.position == at;
            let who = c.ids().find(stands).expect("SETUP: a third");
            assert!(!e.member(a, who), "SETUP: of no crew");
            let mut carry = e.carries.remove(&a).unwrap();
            let ground = carry.ground;
            // As thick as in `a_lowering_that_waits_for_somebody_under_it_says_who`; without that one's longer box, which
            // leaves no room to either side between the two who hold it.
            carry.load.middle.y = 20_000;
            carry.load.half.y = 20_000;
            carry.held = Some((Vec3::ZERO, Quat::IDENTITY));
            carry.load = carry.load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
            carry.aside = Some([0, BESIDE]);
            carry
                .release(&tree, NOW, ground, None, "souls:partner-left")
                .unwrap();
            let h = carry.hoist.unwrap();
            assert_eq!([h.to.0.x, h.to.0.z], [0, z + BESIDE], "SETUP: beside");
            e.carries.insert(a, carry);
            crews.push((a, who));
        }
        (e, tree, c, town, crews)
    }

    /// #9665: a load whose first landing could not be prepared, and that another place is found for, is landed there
    /// through the walkers' maps as any other, not on the clock.
    #[test]
    fn i9665_a_load_that_goes_elsewhere_is_landed_through_the_maps_again() {
        let (mut e, mut tree, c, _, crews) = on_their_way(&[0]);
        let (a, who) = crews[0];
        e.landing_unmapped(a);
        assert!(e.landings_unmapped.contains(&a));
        let found = e.look_elsewhere(&c, &mut tree, a, NOW, BTreeSet::from([who]));
        assert!(found, "SETUP: another place is found");
        assert!(!e.landings_unmapped.contains(&a));
    }

    /// Of those who hold crew `a`'s load, only the first still does.
    fn one_holds(e: &mut Engine, tree: &mut Tree, a: Id) {
        let mut held = super::super::holds_on(tree, a).unwrap();
        held.holds.truncate(1);
        e.activities.next = tree.next();
        let world = (NOW, Actor::World, Cause::World);
        (e.activities.carry_grips(tree, a, &held, world)).unwrap();
    }

    /// The answer that a load may not rest somewhere, for `who`.
    fn cuts_off(who: Id, node: Id) -> replica::edit::Unsafe {
        replica::edit::Unsafe {
            name: replica::edit::CUTS_OFF,
            soul: who,
            node,
            at: Vec3::ZERO,
            thing: None,
            slot: None,
            place_unknown: false,
        }
    }

    /// How often one `look` for a place, at which three are refused already and a fourth is asked about, goes over each
    /// of the ground's things that it has nothing to do with: it is made with and without 1,000 of them far off.
    /// Readings of the ground's fixed things ([`Fixed::of`]) and passes over the world for its bodies
    /// ([`Engine::body_missing`]) count alike, one node a thing.
    fn readings(look: impl Fn(&mut Engine, &mut Tree, &Controller, (Id, Id))) -> f64 {
        let [few, many] = [0, 1_000].map(|more| {
            let (mut e, mut tree, c, town, crews) = on_their_way(&[0]);
            let (a, who) = crews[0];
            far_boxes(&e, &mut tree, &e.carries[&a], more);
            one_holds(&mut e, &mut tree, a);
            let mut e = e.with_judges(true);
            let whole = |tree: &Tree| {
                tree.reset_reads();
                drop(Fixed::of(tree, town.ground).unwrap());
                tree.reads().0
            };
            let mut by_look = 0;
            for refused in 0..4 {
                whole(&tree);
                tree.reset_reads();
                look(&mut e, &mut tree, &c, crews[0]);
                by_look = tree.reads().0;
                let ready = e.assembled().0.into_iter();
                let asked: Vec<_> = ready
                    .filter(|r| r.step == crate::assembly::Step::Probe)
                    .collect();
                assert_eq!(asked.len(), 1, "SETUP: place {refused} is asked about");
                let no = Err(vec![cuts_off(who, town.ground)]);
                e.probe_answered(&asked[0], Some(no), None, NOW);
            }
            [by_look, whole(&tree)]
        });
        (many[0] - few[0]) as f64 / (many[1] - few[1]) as f64
    }

    /// #10083: however many places a look tries, it reads the ground's fixed things once ([`Fixed::at_one_time`]) and
    /// goes over the world for its bodies once.
    #[test]
    fn i10083_a_look_for_another_place_goes_over_the_ground_twice() {
        let times = readings(|e, tree, c, (a, who)| {
            let found = e.look_elsewhere(c, tree, a, NOW, BTreeSet::from([who]));
            assert!(!found, "SETUP: its place is judged first");
        });
        println!("K10083 elsewhere: over the ground {times} times");
        assert!(times <= 2.0, "{times}");
    }

    /// #10083: so does the look for a place beside a load whose carry ends, after the one reading that says whether the
    /// load can go straight down.
    #[test]
    fn i10083_a_look_for_a_place_beside_goes_over_the_ground_three_times() {
        let times = readings(|e, tree, c, (a, _)| {
            let mut carry = e.carries.remove(&a).unwrap();
            let here = carry.lowering_here().or_else(|| e.kept.get(&a)?.1);
            assert!(here.is_some(), "SETUP: it hangs");
            (carry.hoist, carry.aside) = (None, None);
            carry.track.clear();
            let by = (NOW, Actor::World, Cause::World);
            let down = e.gone_down(c, tree, carry, here, "souls:partner-left", by, true);
            assert!(down.is_none(), "SETUP: its place is judged first");
        });
        println!("K10083 beside: over the ground {times} times");
        assert!(times <= 3.0, "{times}");
    }

    /// What [`down`] saw: when the last load was down, in ticks since [`NOW`], and each question whether a load may rest
    /// at a place: when, whose, and which of its places that is in the order they were first asked about.
    struct Seen {
        down: Option<Micros>,
        asked: Vec<(Micros, Id, usize)>,
        /// When each load set off for another place than the one somebody stands at.
        off: BTreeMap<Id, Micros>,
    }

    /// Runs the clock, one holding each load of `crews`, until all are down or `most` ticks have passed. The answer to
    /// each question comes `after` ticks later: yes at the places `free` says, else no.
    fn down(zs: &[i64], (after, most): (Micros, Micros), free: impl Fn(usize) -> bool) -> Seen {
        use sim::activity::carry::HOIST_TICK;
        let (mut e, mut tree, mut c, town, crews) = on_their_way(zs);
        for (a, _) in &crews {
            one_holds(&mut e, &mut tree, *a);
        }
        e.activities.next = tree.next();
        e.activities.stream.clear();
        let mut e = e.with_judges(true);
        let mut slots = sim::slots::Slots::new();
        let mut places: BTreeMap<Id, Vec<Vec3>> = BTreeMap::new();
        let mut out: Vec<(Micros, crate::assembly::Ready, bool)> = Vec::new();
        let mut seen = Seen {
            down: None,
            asked: Vec::new(),
            off: BTreeMap::new(),
        };
        for n in 1..=most {
            let now = NOW + n * HOIST_TICK;
            for (_, asked, yes) in out.extract_if(.., |x| x.0 <= n) {
                let who = crews.iter().find(|x| x.0 == asked.activity).unwrap().1;
                let no = || vec![cuts_off(who, town.ground)];
                let answer = if yes { Ok(()) } else { Err(no()) };
                e.probe_answered(&asked, Some(answer), None, now);
            }
            e.tick(&tree, &mut c, &mut slots, &town, now);
            for r in e.assembled().0 {
                if r.step != crate::assembly::Step::Probe {
                    continue;
                }
                let probes = &e.probes[&r.activity];
                let rest = probes.iter().find(|p| p.answer.is_none()).unwrap().rest.1;
                let known = places.entry(r.activity).or_default();
                let k = known.iter().position(|at| *at == rest).unwrap_or_else(|| {
                    known.push(rest);
                    known.len() - 1
                });
                seen.asked.push((n, r.activity, k));
                out.push((n + after, r, free(k)));
            }
            for ((a, _), z) in crews.iter().zip(zs) {
                match e.carries.get(a).and_then(|k| k.hoist) {
                    Some(h) if [h.to.0.x, h.to.0.z] == [0, z + BESIDE] => {}
                    Some(_) => {
                        seen.off.entry(*a).or_insert(n);
                    }
                    None => assert!(seen.off.contains_key(a), "it came down on somebody"),
                }
            }
            if e.carries.is_empty() {
                seen.down = Some(n);
                break;
            }
        }
        seen
    }

    /// #9665: a stopped load whose first two places are refused goes to its third: what was refused stands until all its
    /// places are through, however long that takes.
    #[test]
    fn i9665_a_stopped_load_whose_first_two_places_are_refused_comes_down_at_its_third() {
        let all = [1, 12, 25].map(|after| {
            let seen = down(&[0], (after, 400), |k| k == 2);
            println!(
                "K9665 third place, answers after {after}: down {:?}, asked {:?}",
                seen.down, seen.asked
            );
            seen
        });
        for seen in all {
            let which: Vec<_> = seen.asked.iter().map(|x| x.2).collect();
            assert_eq!(which, [0, 1, 2], "each is asked about once");
            assert!(seen.down.is_some(), "it comes down");
        }
    }

    /// #9665: of six loads stopped together, each with a place that is free, one begins to look at a tick and one goes
    /// off at a tick, and none waits longer than for those before it: the last is off five ticks after the first.
    #[test]
    fn i9665_six_loads_stopped_together_look_one_at_a_tick_and_none_is_late() {
        let all = [1, 3, 12].map(|after| {
            let zs = [0, 5, -5, 10, -10, 15].map(|z| z * 1_000_000);
            let seen = down(&zs, (after, 400), |_| true);
            println!(
                "K9665 six loads, answers after {after}: down {:?}, asked {:?}, off {:?}",
                seen.down, seen.asked, seen.off
            );
            (after, seen)
        });
        for (after, seen) in all {
            assert_eq!((seen.asked.len(), seen.off.len()), (6, 6), "one each");
            assert!(seen.down.is_some(), "all come down");
            let mut asked: Vec<_> = seen.asked.iter().map(|x| x.0).collect();
            let mut off: Vec<_> = seen.off.values().copied().collect();
            off.sort_unstable();
            assert!(off[5] - asked[0] <= after + 5, "the last is off");
            asked.dedup();
            off.dedup();
            assert_eq!((asked.len(), off.len()), (6, 6), "one at a tick");
        }
    }

    #[test]
    fn i9397_a_return_probe_cannot_release_a_later_ordinary_order() {
        let (mut e, tree, _, act) = fixture(None, 400_000);
        e = e.with_judges(true);
        let key = act.target.unwrap();
        let carry = e.carries.remove(&key).unwrap();
        let fit = Some((act.id, 4_000_000));
        let ask = |e: &mut Engine, when, owner| {
            e.judge_rest(&tree, &carry, when, owner, |_, p, t| {
                p.release(t, when, carry.ground, None, "souls:partner-left")
                    .map(|_| ())
            })
            .unwrap()
        };
        e.unjudged.insert(key, PROBE_TRIES);
        // Even a checker repeatedly late on this crew cannot grant the trial.
        assert!(matches!(ask(&mut e, 6_000_000, fit), Judged::Pending));
        let old = e.assembled().0.pop().unwrap();
        e.probe_answered(&old, None, None, 6_050_000);
        assert_eq!(e.unjudged.remove(&key), Some(PROBE_TRIES));
        assert!(matches!(ask(&mut e, 6_100_000, fit), Judged::Pending));
        let late = e.assembled().0.pop().unwrap();
        assert!(matches!(ask(&mut e, 6_150_000, None), Judged::Pending));
        assert!(e.assembled().0.is_empty(), "one pending check per crew");
        e.probe_answered(&late, Some(Ok(())), None, 6_200_000);
        assert!(matches!(ask(&mut e, 6_250_000, None), Judged::Pending));
        let ordinary = e.assembled().0.pop().unwrap();
        // No active return and no prior notice. Discard the trial alone.
        e.expire_return_probes();
        assert_eq!(e.probes[&key].len(), 1);
        e.held.insert(key, vec![act]);
        e.probe_answered(&late, Some(Err(vec![])), None, 6_300_000);
        assert!(e.held.contains_key(&key));
        assert!(e.probe_out(key));
        assert!(!e.landing_refused(key));
        e.probe_answered(&ordinary, Some(Err(vec![])), None, 6_350_000);
        assert!(e.landing_refused(key));
        assert!(!e.held.contains_key(&key));
    }

    /// #10427: a load whose place could not be worked out is as with no ground near, only until it can be.
    #[test]
    fn i10427_a_place_worked_out_after_all_is_ground_again() {
        let (mut e, mut tree, c, act) = fixture(None, 400_000);
        e = e.with_judges(true);
        let key = act.target.unwrap();
        e.activities.next = tree.next();
        let mut keep = |e: &mut Engine, now| {
            let carry = e.carries.remove(&key).unwrap();
            let by = (now, Actor::World, Cause::World);
            e.kept_over(&c, &mut tree, carry, None, "souls:partner-left", by)
        };
        assert!(keep(&mut e, 6_000_000).is_none());
        let first = e.assembled().0.pop().unwrap();
        e.probe_answered(&first, Some(Err(Vec::new())), None, 6_050_000);
        assert!(!e.no_ground.contains(&key), "not said yet");
        assert!(keep(&mut e, 6_100_000).is_none());
        assert!(e.no_ground.contains(&key), "its last holder may let go");
        assert!(e.barred.is_some(), "asked ever more seldom");
        let later = 6_100_000 + 2 * PROBE_KEPT;
        assert!(keep(&mut e, later).is_none());
        let again = e.assembled().0.pop().unwrap();
        e.probe_answered(&again, Some(Ok(())), None, later + 50_000);
        assert!(!e.no_ground.contains(&key), "it is known again");
        assert!(keep(&mut e, later + 100_000).is_some(), "and comes down");
    }

    #[test]
    fn i9357_only_the_current_probe_can_answer_or_release_its_order() {
        let (mut e, tree, _, act) = fixture(None, 400_000);
        e = e.with_judges(true);
        let key = act.target.unwrap();
        let carry = e.carries.remove(&key).unwrap();
        let ask = |e: &mut Engine, now| {
            let judged = e
                .judge_landing(&tree, &carry, now, |p, t| {
                    p.release(t, now, carry.ground, None, "souls:partner-left")
                        .map(|_| ())
                })
                .unwrap();
            assert!(matches!(judged, Judged::Pending));
            e.assembled().0.pop().unwrap()
        };
        let old = ask(&mut e, 6_000_000);
        e.probes.remove(&key);
        let new = ask(&mut e, 6_050_000);
        assert_ne!(new.effects, old.effects);
        e.held.insert(key, vec![act]);
        let mut wrong_hands = new.clone();
        wrong_hands.holders.pop().unwrap();
        for late in [&old, &wrong_hands] {
            for answer in [Some(Err(Vec::new())), Some(Ok(())), None] {
                e.probe_answered(late, answer, None, 6_100_000);
                assert!(e.probe_out(key));
                assert!(!e.landing_refused(key));
                assert!(!e.unjudged.contains_key(&key));
                assert!(e.held.contains_key(&key));
            }
        }
        e.probe_answered(&new, Some(Err(Vec::new())), None, 6_150_000);
        assert!(!e.probe_out(key));
        assert!(e.landing_refused(key));
        assert!(!e.held.contains_key(&key));
        e.probe_answered(&old, Some(Ok(())), None, 6_200_000);
        assert!(e.landing_refused(key));
    }

    /// One leaving the world with a load that is left held waits for nothing: nobody judges it unasked.
    #[test]
    fn i9493_a_load_left_held_owes_one_who_leaves_the_world_no_landing() {
        use crate::stalled::{Left, Tried};
        for tried in [Tried::No, Tried::Asked, Tried::Fits, Tried::Ended] {
            let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
            let key = act.target.unwrap();
            let all = e.activities.everyone(key).unwrap().to_vec();
            let mut b = crate::bodies::Bodies::new(town(&e, &tree, &act), 50_000).unwrap();
            e.activities.next = tree.next();
            assert!(e.gone_one(&mut tree, &mut c, all[0].soul, 5_000_000, 6_000_000));
            b.runner.controller = c;
            let left = Left {
                load: Some(e.carries[&key].board),
                build: String::new(),
                tried,
                at: 1,
            };
            e.left.insert(key, left);
            // Seen quick beside the clock, it is set down in its turn.
            let turn = tried == Tried::Fits;
            if turn {
                e.owed.insert(key);
            }
            let kept = e.kept.clone();
            let live = replica::apply::Replica::restored(e.header.clone(), tree, 0);
            let (body, c) = (all[1].body, &b.runner.controller);
            let leaving = Some(Retirement {
                body,
                live: &live,
                bodies: &b,
                unmapped: 0,
            });
            let owed = e.landing_owed(c, live.tree(), key, body, leaving, 6_050_000);
            assert_eq!(owed, if turn { Owed::Soon } else { Owed::No }, "{tried:?}");
            let owed = e.landing_owed(c, live.tree(), key, body, None, 6_050_000);
            assert_eq!(owed, if turn { Owed::Soon } else { Owed::Nowhere });
            assert!(e.kept == kept, "nor is it put among those judged");
        }
    }

    /// #9719: once the rings have no place for its load, one who leaves the world waits for no look between them; one
    /// whose body stays holds on until the last of them. While the rings are still being judged, both wait.
    #[test]
    fn i9719_one_who_leaves_the_world_waits_for_no_look_between_the_rings() {
        let (e, mut tree, mut c, act) = fixture(None, 400_000);
        let mut e = e.with_judges(true);
        let key = act.target.unwrap();
        let all = e.activities.everyone(key).unwrap().to_vec();
        let mut b = crate::bodies::Bodies::new(town(&e, &tree, &act), 50_000).unwrap();
        e.activities.next = tree.next();
        e.gone_one(&mut tree, &mut c, all[0].soul, 5_000_000, 6_000_000);
        assert_eq!(e.activities.everyone(key).unwrap().len(), 1);
        assert!(e.kept.contains_key(&key) && !e.carries[&key].lowering());
        b.runner.controller = c;
        // Straight down was refused, so only a place beside can take it.
        e.refused.insert(key);
        let live = replica::apply::Replica::restored(e.header.clone(), tree, 0);
        let (body, c) = (all[1].body, &b.runner.controller);
        let asked = |e: &mut Engine, leaves: bool| {
            let retiring = leaves.then_some(Retirement {
                body,
                live: &live,
                bodies: &b,
                unmapped: 0,
            });
            e.landing_owed(c, live.tree(), key, body, retiring, 6_050_000)
        };
        assert_eq!([true, false].map(|l| asked(&mut e, l)), [Owed::Soon; 2]);
        for looked in [0, SHIFTS - 1] {
            e.between.insert(key, looked);
            let said = [true, false].map(|l| asked(&mut e, l));
            assert_eq!(said, [Owed::No, Owed::Soon], "after {looked} looks");
        }
        e.between.insert(key, SHIFTS);
        e.no_ground.insert(key);
        let said = [true, false].map(|l| asked(&mut e, l));
        assert_eq!(said, [Owed::No, Owed::Nowhere]);
    }

    #[test]
    fn i9351_a_tree_only_soul_and_both_walking_poses_need_their_own_judgment() {
        let (mut e, tree, c, act) = fixture(Some(Vec3::new(0, 0, 4_000_000)), 400_000);
        let key = act.target.unwrap();
        let mut b = crate::bodies::Bodies::new(town(&e, &tree, &act), 50_000).unwrap();
        b.runner.controller = c;
        let who = b
            .runner
            .controller
            .ids()
            .find(|&id| b.runner.controller.body(id).unwrap().pose.position.z == 4_000_000)
            .unwrap();
        let leaving_carry = e.carries.get(&key).unwrap();
        assert!(b.runner.controller.body(act.body).is_some());
        assert_eq!(
            e.retirement_checks(&tree, &b.runner.controller, leaving_carry, None),
            (true, false, false)
        );
        b.runner.controller.remove(who);
        let live = replica::apply::Replica::restored(e.header.clone(), tree, 0);
        let mut carry = e.carries.remove(&key).unwrap();
        carry
            .release(
                live.tree(),
                6_000_000,
                carry.ground,
                None,
                "souls:partner-left",
            )
            .unwrap()
            .unwrap();
        let leaving = || {
            Some(Retirement {
                body: act.body,
                live: &live,
                bodies: &b,
                unmapped: 0,
            })
        };
        let c = &b.runner.controller;
        assert_eq!(
            e.retirement_checks(live.tree(), c, &carry, None),
            (true, true, false)
        );
        assert!(
            e.retirement_rest(c, live.tree(), &mut carry, 6_050_000, None, true)
                .is_err_and(|r| r == NoRest::Unjudged)
        );
        assert_eq!(
            e.retirement_checks(live.tree(), c, &carry, leaving()),
            (true, true, false)
        );
        assert!(
            e.retirement_rest(c, live.tree(), &mut carry, 6_050_000, leaving(), true)
                .is_err_and(|r| r == NoRest::Unjudged)
        );

        let mut judged = crate::buildsafe::judged(
            crate::buildsafe::souls(&live, &e.rules.kinds),
            &crate::buildsafe::moving(&b),
        );
        judged.retain(|w| w.body != act.body);
        assert!(judged.iter().any(|w| w.body == who));
        let proof = LandingProof {
            basis: Arc::clone(&b.form_map),
            judged,
            classes: b.classes(),
            unmapped: 0,
        };
        assert!(!proof.current(&b.form_map, 1, &proof.judged, &proof.classes));
        assert!(!proof.current(
            &Arc::new((*b.form_map).clone()),
            0,
            &proof.judged,
            &proof.classes
        ));
        let mut walking = proof.clone();
        let mut next = walking.judged.last().unwrap().clone();
        next.pose.position.x += 10_000;
        walking.judged.push(next);
        let check = |p: &[Who]| walking.current(&b.form_map, 0, p, &walking.classes);
        assert!(check(&walking.judged));
        assert!(!check(&proof.judged));
        let mut changed = walking.judged.clone();
        changed[proof.judged.len() - 1].pose.position.x += 100;
        assert!(!check(&changed));
        let h = carry.hoist.unwrap();
        e.probes.insert(
            key,
            vec![Probe {
                fit: None,
                ordinary_waiting: false,
                pending: None,
                board: carry.board,
                rest: h.rest,
                answer: Some((6_000_000, Ok(()))),
                proof: Some(proof),
            }],
        );
        assert_eq!(
            e.retirement_checks(live.tree(), c, &carry, leaving()),
            (true, true, true)
        );
        // A late fit verdict, even at the same rest, is never a
        // retirement proof until the exact matching proposal is used.
        let fit = (act.id, 5_000_000);
        let probes = e.probes.get_mut(&key).unwrap();
        probes[0].fit = Some(fit);
        let mut old = probes[0].clone();
        old.fit = Some((act.id, 4_000_000));
        probes.push(old);
        assert_eq!(
            e.retirement_checks(live.tree(), c, &carry, leaving()),
            (true, true, false)
        );
        e.promote_return(&carry, fit);
        assert_eq!(
            e.retirement_checks(live.tree(), c, &carry, leaving()),
            (true, true, true)
        );
        assert!(e.probes[&key][1].proof.is_none());
        e.probes.get_mut(&key).unwrap()[0].board = who;
        assert_eq!(
            e.retirement_checks(live.tree(), c, &carry, leaving()),
            (true, true, false)
        );
    }
}
