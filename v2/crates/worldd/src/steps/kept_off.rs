//! Places kept off: who stands in the way of a part or a station, and until when.

use super::*;

/// What kept a member off its working place once the walk to it was given up (#9185), and when it is tried again: as
/// soon as the body it names has moved, and by [`Until`].
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct KeptOff {
    /// The body on the place, standing or in a seat there, else the one across the straight way to it. None when the
    /// world sees none, or only one in a closed container, which is never named.
    pub(super) by: Option<InTheWay>,
    pub(super) until: Until,
    /// How often it was tried again with the same one there, who keeps its place (#11082).
    pub(super) rounds: u32,
    /// Whether the one it names, a member with nothing to do, stands back for it now (#11082).
    pub(super) back: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct InTheWay {
    pub(super) body: Id,
    /// Where it stood or sat, over the ground ([`stands_at`]).
    pub(super) stood: Vec3,
    /// A member of the build: the world walks it, and nobody is asked to.
    pub(super) member: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Until {
    /// No walk leads there over the ground: something at rest is there, a seat as well as a wall. Tried again once the
    /// ground there has changed so that one does ([`leads_to`]); until then it is stated once, whatever else on that
    /// ground changes.
    Ground,
    /// A walk does lead there: tried again at this time at the latest.
    At(Micros),
    /// The ground leads there, but something hangs too low for this one's head (#8145): at the place itself (true), or
    /// about where its walk ended, so that whoever stood still beside that shut its way. Others go there meanwhile. It is
    /// tried again once the place is clear, at this time at the latest.
    Low(Micros, bool),
    /// Only nearby ground is usable. Remember an occupant for movement
    /// independently of whether it can be named in a public wait.
    Near(Micros, Option<InTheWay>),
}

impl KeptOff {
    /// Whether what kept it has changed: the body it names has moved off or is gone, by the rule a passed-over place
    /// is tried again by ([`crate::assembly::moved_off`]), or the ground `leads` there now.
    pub(super) fn changed(
        &self,
        leads: impl FnOnce() -> bool,
        body_at: impl Fn(Id) -> Option<Vec3>,
    ) -> bool {
        let moved = match self.until {
            Until::Near(_, kept) => kept,
            _ => self.by,
        }
        .is_some_and(|w| crate::assembly::moved_off(w.stood, body_at(w.body)));
        moved || (matches!(self.until, Until::Ground | Until::Low(_, true)) && leads())
    }

    /// Whether its time is up.
    pub(crate) fn due(&self, now: Micros) -> bool {
        matches!(self.until, Until::At(again) | Until::Low(again, _) | Until::Near(again, _) if now >= again)
    }

    /// #11082: kept again, now, as `was` has it, by the same one, who keeps its place: each such wait is longer than the
    /// last ([`crate::assembly::minutes_after`]).
    pub(super) fn again(&mut self, was: &KeptOff, now: Micros) {
        if self.by.is_some() && self.by == was.by && matches!(self.until, Until::At(_)) {
            self.rounds = was.rounds + 1;
            self.until = Until::At(now + self.minutes() * STATION_AGAIN);
        }
    }

    pub(super) fn minutes(&self) -> i64 {
        crate::assembly::minutes_after(self.rounds)
    }

    /// The body it names, as the fact a refusal was tested against.
    pub(super) fn tested(&self) -> Option<sim::activity::Tested> {
        self.by.map(|w| sim::activity::Tested::Body(w.body))
    }
}

/// A working place of a build that a member was kept off (#9185): the build does what needs another place meanwhile. In
/// memory only: after a restart the place is simply tried. `body` was kept off it; `joins`: the build's members then,
/// of whom another may reach it.
pub(in crate::engine) struct StationOff {
    pub(super) body: Id,
    pub(super) node: Id,
    pub(super) at: Vec3,
    pub(super) kept: KeptOff,
    pub(super) joins: BTreeSet<Id>,
    pub(super) said: Refusal,
}

impl StationOff {
    /// Whether it is off for its body's head alone (#8145).
    pub(super) fn low(&self) -> bool {
        matches!(self.kept.until, Until::Low(..))
    }

    /// Whether it is the place at `at` on `node` that `who` was kept off, though the ground leads there and nobody but its
    /// build's own members is in the way (#9142): another of them may go there in its stead.
    pub(super) fn lets_another(&self, who: Id, node: Id, at: Vec3) -> bool {
        (self.body, self.node, self.at) == (who, node, at)
            && self.kept.by.is_none_or(|w| w.member)
            && matches!(self.kept.until, Until::At(_) | Until::Low(..))
    }

    /// Whether it is off for `who`: what is too low for one's head is no reason for another.
    pub(super) fn shuts(&self, who: Option<Id>) -> bool {
        !self.low() || who.is_none_or(|w| w == self.body)
    }
}

/// Whether the ground leads `body` to `at` on `node` for its size, by the map as it is now: two lookups in it. Yes of a
/// body that is gone, for the next one to find out.
pub(super) fn leads_to(b: &crate::bodies::Bodies, body: Id, node: Id, at: Vec3) -> bool {
    b.runner
        .controller
        .body(body)
        .is_none_or(|m| match m.pose.frame.node == node {
            true => b.town.may_walk_to(m, at),
            // #9142: up a ladder onto a floor of the build, and down again.
            false => (b.town.walk_spot(m, node, at))
                .is_some_and(|p| apart(p, at) <= crate::bodies::ON_PLACE),
        })
}

/// Nearby fine points on the worker's own connected walking map, if any.
/// Require a map start explicitly. The walker's general spot lookup also
/// serves people getting up from a seat, who can start off the map.
pub(crate) fn station_points(
    b: &crate::bodies::Bodies,
    body: Id,
    node: Id,
    at: Vec3,
) -> Option<Vec<Vec3>> {
    let c = &b.runner.controller;
    let m = c.body(body)?;
    if node != b.town.ground
        || m.pose.frame.node != node
        || m.pose.frame.slot.is_some()
        || c.carried(body)
        || b.town.in_passage_by(m, node, at, 0)
        || !b.town.may_walk_to(m, m.pose.position)
    {
        return None;
    }
    let points: Vec<_> = sim::spots::fine_places(at, crate::bodies::ON_PLACE)
        .filter_map(|p| b.town.walk_spot(m, node, p))
        .filter(|p| apart(*p, at) <= crate::bodies::ON_PLACE)
        .collect();
    (!points.is_empty()).then_some(points)
}

/// The turn a part lies at to be raised into a place it stands in at `stands`, from the side `yaw` (mdeg) away from the
/// place's own.
pub(super) fn laid(stands: Quat, yaw: i64) -> Result<Quat, replica::pose::PoseRefusal> {
    stands
        .then(Quat::from_yaw_mdeg(yaw)?)?
        .then(Quat::new(759_250_125, -759_250_125, 0, 0)?)
}

/// Whether `p` lies on the ground behind one who looks from `at` along `toward`, less than `far` µm away.
pub(super) fn behind((at, toward): (Vec3, Vec3), p: Vec3, far: i64) -> bool {
    let (x, z) = (
        i128::from(p.x) - i128::from(at.x),
        i128::from(p.z) - i128::from(at.z),
    );
    x * i128::from(toward.x) + z * i128::from(toward.z) < 0
        && x * x + z * z < i128::from(far).pow(2)
}

/// Whether `node` is a floor of a part that stands in a place of `plan` (#9142).
pub(super) fn on_build(tree: &Tree, plan: Id, node: Id) -> bool {
    let of = |id: Id| tree.node(tree.handle(id)?);
    let part = of(node).and_then(|n| of(n.parent()?));
    part.is_some_and(|n| n.parent() == Some(plan) && n.slot().is_some())
}

/// Whether the ground leads `body` to the working place `at` or to a point near enough to it to work from.
pub(crate) fn comes_to(b: &crate::bodies::Bodies, body: Id, node: Id, at: Vec3) -> bool {
    leads_to(b, body, node, at) || station_points(b, body, node, at).is_some()
}

/// [`off_place`] for a crew whose walk with its part is given up (#9201): what kept its leader off, and the body that
/// names, with where it stood, as the fact stated beside it: both say the same one. A member of the build is
/// left anonymous, for nobody is asked to move it. When the place is tried again is said by what passes it over
/// ([`crate::assembly::Assembly::skip`]).
pub(super) fn off_given_up(
    kept: &KeptOff,
    public: impl Fn(Id) -> bool,
) -> (Refusal, Option<(Id, Vec3)>) {
    if kept.by.is_some_and(|w| !public(w.body)) {
        return (
            refusal(
                "member.place-unreachable",
                "a carrier could not reach its working place",
            ),
            None,
        );
    }
    let place = "a carrier could not reach its working place";
    let detail = match (kept.by, kept.until) {
        (Some(w), _) if w.member => format!("{place}: a member is in the way"),
        (Some(w), _) => format!("{place}: {} is in the way", show(w.body)),
        (None, Until::Ground) => format!("{place}: no ground leads there for it"),
        (None, Until::Near(..)) => {
            format!("{place}, though there is standing room nearby on the map")
        }
        (None, Until::Low(_, there)) => format!("{place}: {}", too_low(there)),
        (None, Until::At(_)) => format!("{place}, though the ground leads there"),
    };
    let named = kept.by.filter(|w| !w.member).map(|w| (w.body, w.stood));
    (refusal("member.place-unreachable", detail), named)
}

/// An order to ask a build's free members in, by index, and the two who changed places in it, if it is only those two.
pub(super) type StandIn = (Option<(usize, usize)>, Vec<usize>);

/// How far whoever stands in for another is from their own place in the work, -1 with none there; then how high their head
/// is, µm (#8145).
pub(super) type Best = (i64, i64);

/// The orders to ask a build's free members in, by index, where some were kept off a place for their head alone (`kept`,
/// #8145): each of those changed with each of the others, by whom (the pair), and with several of them at last all of them
/// behind the others, for one change leaves another of them in front.
pub(super) fn stand_ins(kept: &[bool]) -> Vec<StandIn> {
    let of = |is: bool| (0..kept.len()).filter(move |&k| kept[k] == is);
    let mut orders: Vec<_> = of(true)
        .flat_map(|i| of(false).map(move |j| (i, j)))
        .map(|(i, j)| {
            let mut order: Vec<usize> = (0..kept.len()).collect();
            order.swap(i, j);
            (Some((i, j)), order)
        })
        .collect();
    if of(true).nth(1).is_some() && !orders.is_empty() {
        orders.push((None, of(false).chain(of(true)).collect()));
    }
    orders
}

/// Who goes, of a build's free members, where all that is left needs a place that some were kept off for their head alone
/// (#8145). `once`: who was, however long ago; `still`: whose time is not up; `late`: whether anybody's is. `ask` gives an
/// order's work and what is to be least for it ([`Best`]); `fresh`: only work that sends nobody to where it was too low
/// for them once. Those whose time is up are asked again only after that: they would relieve each other there for good,
/// and somebody else would never be asked.
pub(super) fn instead<W>(
    (once, still): (&[bool], &[bool]),
    late: bool,
    mut ask: impl FnMut(&StandIn, bool) -> Option<(Best, W)>,
) -> Option<W> {
    let mut best = |kept: &[bool], fresh: bool| {
        let orders = stand_ins(kept);
        let asked = orders.iter().filter_map(|o| ask(o, fresh));
        asked.min_by_key(|w| w.0)
    };
    best(once, true)
        .or_else(|| late.then(|| best(still, false)).flatten())
        .map(|w| w.1)
}

/// Why the follow of a carrier ends who has not come to their place: no way there, a place not kept, or the rule a follow
/// starts by (#3915).
const UNREACHED: [&str; 3] = [
    skills::close::NO_WAY,
    skills::close::LOST_PLACE,
    sim::orders::TARGET_GONE,
];

/// Whether follow `order` is the one that `ended` with its carrier short of their place (#8776).
pub(crate) fn short_of_its_place(ended: Option<(Id, &str)>, order: Id) -> bool {
    ended.is_some_and(|(of, why)| of == order && UNREACHED.contains(&why))
}

/// Where something hangs too low for one's head ([`Until::Low`]): over the place, or beside where it stood when its walk
/// ended. The ground leads there all the same then, so this says no more than that it had little room.
fn too_low(there: bool) -> &'static str {
    match there {
        true => "something hangs too low there for its head",
        false => "it has little room beside something too low for its head",
    }
}

pub(super) fn off_place(body: Id, node: Id, at: Vec3, kept: &KeptOff) -> Refusal {
    let place = format!(
        "{} could not reach the working place at ({}, {}) mm on {}",
        show(body),
        at.x / 1000,
        at.z / 1000,
        show(node)
    );
    const WAIT: &str = "The builders have nothing to do for this: the place is tried again";
    let detail = match (kept.by, kept.until) {
        (Some(w), until) => {
            let by = show(w.body);
            let or = match until {
                Until::Ground => "the ground there has changed".to_owned(),
                Until::At(_) if kept.rounds > 0 => {
                    format!("{} minutes have passed", kept.minutes())
                }
                Until::At(_) | Until::Low(..) | Until::Near(_, _) => "a minute on".to_owned(),
            };
            let next = match (w.member, kept.back) {
                (true, true) => stands_back::stands_back(&by),
                (true, false) => " Next, both wait.".to_owned(),
                (false, _) => format!(" Next, {by} moves away."),
            };
            format!("{place}: {by} is in the way. {WAIT} once {by} has moved, or {or}.{next}")
        }
        (None, Until::Ground) => format!(
            "{place}: no ground leads there for it. {WAIT} once the ground there has changed or a member joins or leaves. Next, clear the place, or let another worker join."
        ),
        (None, Until::Near(..)) => format!(
            "{place}, though there is standing room nearby on the map. {WAIT} within a minute."
        ),
        (None, Until::Low(_, there)) => {
            let next = match there {
                true => format!(
                    " Next, one of no more than {} mm joins.",
                    sim::ground::BODY_HIGH
                ),
                false => String::new(),
            };
            let low = too_low(there);
            format!("{place}: {low}. {WAIT} by another member, or a minute on.{next}")
        }
        (None, Until::At(_)) => {
            format!("{place}, though the ground leads there. {WAIT} a minute on.")
        }
    };
    refusal("member.place-unreachable", detail)
}

/// A joined build's member's turn at its work ([`by_turn`]).
#[derive(Clone, Copy, Default)]
pub(in crate::engine) struct Turn {
    /// The part its crew has, or had last and has not brought into its place: laid down to be taken up again, it is
    /// still this turn's.
    pub(super) part: Option<Id>,
    /// When its last turn ended: a part of its crew's came into its place, and it let go of it.
    pub(super) ended: Option<Micros>,
    /// It has not worked since, nor been sent back from the build ([`Engine::stand_back`]).
    pub(super) stays: bool,
    /// #11082: the part, and its place, that it was sent onto its very working place for, from beside it.
    pub(super) onto: Option<(Id, u64)>,
}

/// Puts first, of a build's `free` members in the order they joined, the `crew` whose turn it is: whose last turns
/// ended longest ago, one who has had none before all of them, equals as they joined. Turns are taken only while enough
/// have nothing in hand for two whole crews, those of the build who are `stepping` back from it among them, and a crew
/// stays in the order it joined.
pub(super) fn by_turn(
    free: &mut [&Member],
    crew: usize,
    stepping: usize,
    turns: &BTreeMap<Id, Turn>,
) {
    if free.len() < crew || free.len() + stepping < 2 * crew {
        return;
    }
    let mut waited = free.to_vec();
    waited.sort_by_key(|m| turns.get(&m.body).and_then(|t| t.ended));
    free.sort_by_key(|m| !waited[..crew].iter().any(|w| w.body == m.body));
}

/// A build's `free` members with those whose turn it is first ([`by_turn`]) and what `ask` gives for them, where that is
/// another order than theirs. #8145: `ask` is told to send nobody by their turn to where it was too low for them once,
/// however long ago: turns stay as they are until a part is in its place, so it would send them there for good.
pub(super) fn in_turn<'a, W>(
    free: &[&'a Member],
    crew: usize,
    stepping: usize,
    turns: &BTreeMap<Id, Turn>,
    ask: impl FnOnce(&[&'a Member], bool) -> Option<W>,
) -> Option<(Vec<&'a Member>, W)> {
    let mut turn = free.to_vec();
    by_turn(&mut turn, crew, stepping, turns);
    let other = turn.iter().zip(free).any(|(a, b)| a.body != b.body);
    let work = other.then(|| ask(&turn, true)).flatten()?;
    Some((turn, work))
}

/// The work `choose` gives without the working places in `off` (#9185): one that needs such a place is passed over
/// for the next, a part and its place at a time (what `choose` is told to avoid). With nothing else to do, a place
/// whose time is up is tried again; else the first such place's reason is the build's. The work's places are for `who`,
/// in that order ([`StationOff::shuts`]). `passed` is told of each place in `off` that work is passed over for.
pub(super) fn around_stations<E: Into<crate::assembly::Stated>>(
    off: &[StationOff],
    who: &[Id],
    now: Micros,
    choose: impl Fn(&BTreeSet<(u64, Id)>) -> Result<Work, E>,
    crossing: impl Fn(&Work) -> Option<crate::assembly::Stated>,
    passed: impl Fn(&StationOff, u64),
) -> Result<Work, crate::assembly::Stated> {
    let without = |late: bool| {
        let (mut avoid, mut said) = (BTreeSet::new(), None);
        loop {
            let work = match choose(&avoid) {
                Ok(work) => work,
                Err(r) => return Err(said.unwrap_or_else(|| r.into())),
            };
            if let Some((part, slot)) = work.0
                && let Some(r) = crossing(&work)
            {
                if !avoid.insert((slot, part)) {
                    return Err(r);
                }
                said.get_or_insert(r);
                continue;
            }
            let kept = off.iter().find(|s| {
                !(late && s.kept.due(now))
                    && work.1.iter().enumerate().any(|(k, (n, p, _))| {
                        (*n, *p) == (s.node, s.at) && s.shuts(who.get(k).copied())
                    })
            });
            match (kept, work.0) {
                (Some(s), Some((part, slot))) if avoid.insert((slot, part)) => {
                    passed(s, slot);
                    said.get_or_insert_with(|| s.said.clone().into());
                }
                _ => return Ok(work),
            }
        }
    };
    without(false).or_else(|r| {
        if off.iter().any(|s| s.kept.due(now)) {
            without(true)
        } else {
            Err(r)
        }
    })
}

/// Whether `effects` put a thing into a place of another, or take one out of the world or from where it was, or say
/// whose hands a load is on: what a body's hands hold, or are on, may be other after them (#9223).
pub(in crate::engine) fn changes_hands(effects: &[Effect]) -> bool {
    use replica::effects::{Body, Change, TransferRec};
    use sim::activity::carry::grips::F_GRIPS;
    effects.iter().any(|e| match &e.body {
        Body::Transfer(TransferRec::Leave { .. }) => true,
        Body::Changes(changes) => changes.iter().any(|c| match &c.change {
            Change::Create { pose, .. } => pose.frame.slot.is_some(),
            Change::Reparent { .. } | Change::Remove { .. } => true,
            Change::Set { field, .. } => *field == F_GRIPS,
            _ => false,
        }),
        _ => false,
    })
}

/// The nearest place on `ground` beside body `id` that it may walk to and that `cut` does not take, no other body within
/// its room there, and the way it faces as it goes (#9197). None where there is none within the rings searched.
pub(super) fn clear_place(
    b: &crate::bodies::Bodies,
    ground: Id,
    id: Id,
    cut: impl Fn(Vec3) -> R<bool>,
) -> R<Option<(Id, Vec3, Quat)>> {
    let c = &b.runner.controller;
    let Some(body) = c.body(id).filter(|m| m.pose.frame.node == ground) else {
        return Ok(None);
    };
    let (at, radius) = (body.pose.position, class_radius(c, id));
    let vacant = |p| {
        c.bodies().all(|other| {
            other.id == id
                || other.pose.frame.node != ground
                || apart(other.pose.position, p) > (radius + class_radius(c, other.id)) * 1000
        })
    };
    for d in (1..=sim::spots::RINGS).map(|k| k * sim::spots::PITCH) {
        for (dx, dz) in [(d, 0), (-d, 0), (0, d), (0, -d)] {
            let p = at
                .plus(Vec3::new(dx, 0, dz))
                .map_err(|_| invalid_station())?;
            if check_delta(at, p).is_ok() && !cut(p)? && vacant(p) && b.town.may_walk_to(body, p) {
                let face = sim::controller::facing_toward(at, p).unwrap_or(Quat::IDENTITY);
                return Ok(Some((ground, p, face)));
            }
        }
    }
    Ok(None)
}

impl Engine {
    /// What kept `body`, a member of `build`, off its place `at` on `node` as its walk there was given up (#9185), read
    /// once then: whether the ground leads there for its size, then the bodies over that ground: the nearest on the place
    /// within the room the two keep, else, where the ground leads there, the nearest within that room of the straight way.
    /// Where no walk leads to the exact point, check the seat there first. For a station with
    /// nearby usable points, name a standing bystander only if it keeps all of those points.
    pub(crate) fn kept_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, body): (Id, Id),
        (node, at): (Id, Vec3),
        now: Micros,
        station: bool,
    ) -> KeptOff {
        let c = &b.runner.controller;
        let from = c
            .body(body)
            .filter(|_| leads_to(b, body, node, at))
            // In `node`'s frame, also from another floor: the way from there is compared with who stands by it.
            .map(|m| feet_on(tree, node, m).unwrap_or(m.pose.position));
        let low = c.body(body).is_some_and(|m| b.town.low_at(m, node, at));
        let size = body_class(c, body);
        let members = self.activities.members(build).unwrap_or_default();
        // One in a seat too, which [`Controller::bodies`] leaves out. #11082: and one on another floor level with this one,
        // each floor of a build has its own: where it is seen from here, and where it stands on its own.
        let over: Vec<(Id, Vec3, i64, Vec3)> = c
            .ids()
            .filter_map(|id| c.body(id))
            .filter(|o| o.id != body && (from.is_some() || o.pose.frame.slot.is_some()))
            .filter_map(|o| {
                let (floor, [x, z]) = feet_of(tree, &self.entries, &o.pose, now);
                let room = size.apart_mm(body_class(c, o.id)) * 1000;
                let stood = Vec3::new(x, 0, z);
                if floor == node {
                    return Some((o.id, stood, room, stood));
                }
                let here = feet_on(tree, node, o)?;
                ((here.y - at.y).abs() < skills::route::LEVEL).then_some((
                    o.id,
                    Vec3::new(here.x, 0, here.z),
                    room,
                    stood,
                ))
            })
            .collect();
        let nearest = |to: Vec3, met: &dyn Fn(Vec3, i64) -> bool| {
            over.iter()
                .filter(|(id, p, room, _)| {
                    met(*p, *room) && shown_as(tree, Some(&self.closed), *id) == *id
                })
                .min_by_key(|(id, p, ..)| (apart(*p, to), *id))
                .map(|&(id, _, _, stood)| InTheWay {
                    body: id,
                    stood,
                    member: members.iter().any(|m| m.body == id),
                })
        };
        let on_it = nearest(at, &|p, room| apart(p, at) < room);
        // Only an ordinary station can use the nearby places. Once per
        // refusal, at most two fine rings. These lookups grant no walk.
        // #9142: too low for its head, it is another's to go to, whatever room there is beside it.
        if station
            && !low
            && from.is_none()
            && on_it.is_none()
            && let Some(points) = station_points(b, body, node, at)
        {
            let by = c
                .ids()
                .filter_map(|id| {
                    let o = c.body(id)?;
                    if id == body
                        || o.pose.frame.node != node
                        || o.pose.frame.slot.is_some()
                        || c.carried(id)
                        || b.moving(id).is_some()
                        || members.iter().any(|m| m.body == id)
                    {
                        return None;
                    }
                    // Any one fine point outside the other body's room
                    // rules it out. Leave a mm on each axis for map rounding.
                    let other = body_class(c, id);
                    let room = sim::spots::still_room(size, other, true) + 1_000;
                    if (o.pose.position.x - points[0].x).abs() > room
                        || (o.pose.position.z - points[0].z).abs() > room
                        || o.linear != Vec3::ZERO
                    {
                        return None;
                    }
                    let p = b.town.walk_spot(o, node, o.pose.position)?;
                    points
                        .iter()
                        .all(|&q| sim::spots::kept_by_standing(size, q, true, other, p))
                        .then_some(InTheWay {
                            body: id,
                            stood: Vec3::new(o.pose.position.x, 0, o.pose.position.z),
                            member: false,
                        })
                })
                .min_by_key(|w| (apart(w.stood, at), w.body));
            return KeptOff {
                by: by.filter(|w| self.visible_beside(tree, build, w.body)),
                until: Until::Near(now + STATION_AGAIN, by),
                rounds: 0,
                back: false,
            };
        }
        // #11082: or whoever the walkers' own rule found across the way it took, as it came no nearer.
        let across = || {
            let shut = b.unstuck.ladder.shut.get(&body)?;
            shut.iter().find_map(|id| {
                let (.., stood) = over.iter().find(|(o, ..)| o == id)?;
                (shown_as(tree, Some(&self.closed), *id) == *id).then_some(InTheWay {
                    body: *id,
                    stood: *stood,
                    member: members.iter().any(|m| m.body == *id),
                })
            })
        };
        let by = on_it
            .or_else(|| {
                let from = from?;
                nearest(from, &|p, room| turning::near_chord(from, at, p, room))
            })
            .or_else(across);
        // #8145: one that stands beside what hangs too low for its head has less room to get by the others of its build
        // than they have: one of them may go there in its stead.
        // Not for one who carries the build's part: nobody takes a carrier's place.
        let shut_in = station
            && from.is_some()
            && by.is_none_or(|w| w.member)
            && (c.body(body)).is_some_and(|m| b.town.low_near(m, skills::route::RANGE));
        KeptOff {
            by: by.filter(|_| !shut_in),
            until: match from {
                Some(_) if shut_in => Until::Low(now + STATION_AGAIN, false),
                Some(_) => Until::At(now + STATION_AGAIN),
                None if low => Until::Low(now + STATION_AGAIN, true),
                None => Until::Ground,
            },
            rounds: 0,
            back: false,
        }
    }

    /// Read this tick's already written effects as well as the committed world, without a second world state: the
    /// forms' first, as they are written ([`Engine::forms_wrote`]).
    pub(crate) fn member_tree(&self, live: &Tree) -> R<Tree> {
        let mut tree = live.frozen();
        if !self.forms_out.is_empty() && self.applied_to(&mut tree, self.forms_out.clone()).is_err()
        {
            // One the world would refuse is written by its own intent's part (`Clock::write_forms`), and so is it read
            // here: it stands in no other act's way.
            let mut groups: Vec<(Cause, Vec<Effect>)> = Vec::new();
            for e in &self.forms_out {
                match groups.iter_mut().find(|(c, _)| *c == e.envelope.cause) {
                    Some((_, g)) => g.push(e.clone()),
                    None => groups.push((e.envelope.cause, vec![e.clone()])),
                }
            }
            for (_, group) in groups {
                let _ = self.applied_to(&mut tree, group);
            }
        }
        for e in &self.out {
            self.applied_to(&mut tree, vec![e.clone()])?;
        }
        Ok(tree)
    }

    /// `effects` applied to `tree` as one part, numbered from its next sequence; refused, nothing changes.
    fn applied_to(&self, tree: &mut Tree, mut effects: Vec<Effect>) -> R<()> {
        for (e, n) in effects.iter_mut().zip(tree.next()..) {
            e.envelope.sequence = n;
        }
        let part = replica::effects::Part::of_effects(self.header.hash().to_bytes(), effects)?;
        tree.apply(&self.header, &part)
    }

    /// The place walk `key` (activity, body) started, published as that member's step (`souls:member-step`) with
    /// its join as the cause: published only once the walk is under way.
    fn member_walk_said(
        &mut self,
        live: &Tree,
        (activity, body): (Id, Id),
        (soul, join): (Id, Id),
        (node, point): (Id, Vec3),
        now: Micros,
    ) -> R<()> {
        let mut tree = self.member_tree(live)?;
        self.activities.next = tree.next();
        self.activities.member_step(
            &mut tree,
            Ask {
                soul,
                intent: join,
                at: now,
            },
            activity,
            body,
            "souls:walk",
            node,
            Some(point),
        )?;
        self.collect(None);
        Ok(())
    }

    /// The activities whose entry gives their members their places and moves (`member_steps` is `moves`).
    pub(crate) fn member_activities(&self) -> BTreeSet<Id> {
        self.activities
            .memberships()
            .filter(|(_, kind, _)| self.member_mode(kind) == Some("moves"))
            .map(|(id, _, _)| id)
            .collect()
    }

    /// The joins of the members of [`Engine::member_activities`] among `places` ([`Engine::pending_places`]), by
    /// (activity, body): each such member walks to its place under its own join (`Bodies::take_places_by`), as every
    /// member walks to its place: the same arrival, the same bounded walks again, the same members left off theirs.
    pub(crate) fn member_joins(
        &self,
        places: &[(Id, Id, Id, Id, Vec3, replica::pose::Quat)],
    ) -> BTreeMap<(Id, Id), Id> {
        let owned = self.member_activities();
        if owned.is_empty() {
            return BTreeMap::new();
        }
        places
            .iter()
            .filter(|p| owned.contains(&p.0))
            .filter_map(|&(activity, body, ..)| {
                let m = self.activities.everyone(activity)?;
                Some(((activity, body), m.iter().find(|m| m.body == body)?.intent))
            })
            .collect()
    }

    /// Each place walk of such a member that `walked` names as just started, published as its step.
    pub(crate) fn member_steps_said(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        places: &[(Id, Id, Id, Id, Vec3, replica::pose::Quat)],
        walked: &[(Id, Id)],
        joins: &BTreeMap<(Id, Id), Id>,
        now: Micros,
    ) {
        for &(activity, body, soul, node, point, face) in places {
            let key = (activity, body);
            let Some(&join) = joins.get(&key).filter(|_| walked.contains(&key)) else {
                continue;
            };
            // #9201: a step clear is its Soul's leave going on, not a step of the build's; nor is that of one who stands
            // back from the build and has left it by now.
            let gone = !self.member(activity, body);
            let left = |s: &StepClear| gone || matches!(s.why, Steps::Left(_));
            if !self.join_current(activity, body, join)
                || self.step_clears.get(&body).is_some_and(left)
            {
                continue;
            }
            if self.carries.contains_key(&activity) && member_parent(live, activity).is_some() {
                let heading = face
                    .rotate(Vec3::new(1_000_000, 0, 0))
                    .ok()
                    .map(|v| [v.x, v.z]);
                self.mark_walk(
                    join,
                    body,
                    &BTreeMap::from([(CREW_WALK, activity.to_value())]),
                );
                self.walked(live, c, body, join, now, true, Some((node, point)), heading);
            }
            if let Err(r) = self.member_walk_said(live, key, (soul, join), (node, point), now) {
                eprintln!("worldd: a member's step was not written: {r}");
            }
        }
    }

    /// The opt-in belongs to the hashed entry's state, never to an engine kind or role name.
    pub(crate) fn member_mode(&self, kind: &Name) -> Option<&str> {
        let name = plain(kind.as_str()).strip_suffix("_activity")?;
        let entries = self.entries.obj()?;
        mode_of(&entries.iter().find(|(k, _)| k == name)?.1)
    }

    /// #7793: whether the joined activity `kind` takes its plan apart: its entry's state says which way its parts go
    /// (`member_parts`, "out"), as it says that its members are given their moves. No kind is named here.
    pub(crate) fn member_takes_apart(&self, kind: &Name) -> bool {
        self.member_entry(kind)
            .and_then(|e| e.get("state")?.get("member_parts")?.get("default")?.str())
            == Some("out")
    }

    fn member_entry(&self, kind: &Name) -> Option<&Json> {
        let name = plain(kind.as_str()).strip_suffix("_activity")?;
        Some(&self.entries.obj()?.iter().find(|(k, _)| k == name)?.1)
    }

    /// #7793: the kind of the crews a joined activity of `kind` forms on the ground: the first child its entry lists,
    /// else its own kind, as a build's crews are.
    pub(super) fn member_crew_kind(&self, kind: &Name) -> Name {
        self.member_entry(kind)
            .and_then(|e| e.get("children")?.obj()?.first()?.1.get("kind")?.str())
            .and_then(|child| {
                self.kinds
                    .iter()
                    .find(|k| plain(k.name.as_str()) == child)
                    .map(|k| k.name.clone())
            })
            .unwrap_or_else(|| kind.clone())
    }

    /// Whether `part` is of a kind that stands in its assembly, as the structure's own facts say.
    pub(super) fn part_stands(&self, tree: &Tree, part: Id) -> bool {
        tree.handle(part)
            .and_then(|h| tree.node(h))
            .zip(self.asm.as_ref())
            .is_some_and(|(n, asm)| asm.structure().stands(n.kind().as_str()))
    }

    /// How many hold a standing part of kind `kind` (its entry's `hold_crew`), two when it says nothing.
    pub(super) fn hold_count(&self, kind: &str) -> usize {
        self.entries
            .obj()
            .and_then(|o| o.iter().find(|(k, _)| k == plain(kind)))
            .and_then(
                |(_, e)| match e.get("state")?.get("hold_crew")?.get("default")? {
                    Json::Int(n) => usize::try_from(*n).ok(),
                    _ => None,
                },
            )
            .unwrap_or(2)
    }

    /// #7793: how many hands of take-apart `activity`'s crews are on `part` now, and whether one of its crews is
    /// formed on it.
    pub(super) fn member_holders(&self, tree: &Tree, activity: Id, part: Id) -> (usize, bool) {
        let mut found = (0, false);
        for a in self.activities.ids() {
            let on = tree
                .handle(a)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent());
            if member_parent(tree, a) == Some(activity) && on == Some(part) {
                let held = holds_on(tree, a)
                    .filter(|h| h.load == part && h.phase == grips::HELD)
                    .map_or(0, |h| h.holds.len());
                found = (found.0 + held, true);
            }
        }
        found
    }

    /// An activity whose members are given their moves starts once its joins fill it: existing admission decides
    /// whether the listed roles and their resources are ready, as for a start a member asks.
    pub(in crate::engine) fn start_member_moves(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        now: Micros,
        tree: &mut Option<Tree>,
    ) {
        let ready: Vec<_> = self
            .activities
            .memberships()
            .filter(|(id, kind, _)| {
                !self.activities.started(*id) && self.member_mode(kind) == Some("moves")
            })
            .filter_map(|(id, _, members)| members.first().map(|m| (id, m.soul, m.intent)))
            .collect();
        for (activity, soul, intent) in ready {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            let _ = self.activities.start(
                tr,
                c,
                Ask {
                    soul,
                    intent,
                    at: now,
                },
                activity,
            );
        }
    }
}
