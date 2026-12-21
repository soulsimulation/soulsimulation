//! Steps authorized by a current activity membership. The next step is read from the world and its entry;
//! a member's join remains the cause of each world-authored move until that member leaves.
use super::*;

/// How long a crew that holds its part may have a carrier still on its way to its place by it before its build says
/// so, µs of world time (#8717): the carrier goes on, and the build says why it waits.
const SETTLING_SAID: Micros = 5_000_000;
/// How long a crew whose put is refused for a member that only holds a seated part keeps its own part in its hands
/// while no member is free to take that hold over, µs of world time (#9230): then it sets its part down, and one of
/// its own takes the hold.
const HOLDER_IN_WAY: Micros = 5_000_000;
/// How long a hold stays asked to change hands after the last put refused for its holder, µs (#9230): a put that then
/// goes in by another way ends the ask.
const HOLD_ASKED_FOR: Micros = 1_000_000;
/// How far off a standing part's plane, beside its end, a member stands to take a hold over where the end's own
/// stance is taken, µm (#9230): within a grip's reach of the hands on that end.
const HOLD_BESIDE: i64 = 600_000;
/// How far from the length of a loose part the build takes next a member stands to take a hold over, µm, its own room
/// added (#9230): a body on a part holds its lift.
const HOLD_OFF_LOOSE: i64 = 600_000;
/// How long the leader of a crew that has lifted its part may come no nearer the place it walks to before its build
/// says so, µs of world time (#9201): the walk goes on, and the build says why it waits.
pub(super) const LED_SAID: Micros = 10_000_000;
/// How far past touching a body that held a crew's walk up stands from each of its carriers when the way counts as
/// clear of it and the walk is asked again, µm (#9201).
const HELD_CLEAR: i64 = 300_000;
/// How long before the world gives that walk up, sets the part down and passes its place over (#9201): two of a
/// walk's own limits without progress (15 s each), so a crowd that passes, or one body that steps aside when told,
/// has had a whole second try; the place walker's own retries would hold the part up for 90 s.
pub(super) const LED_GIVEN_UP: Micros = 30_000_000;
/// How far beyond the room a carried part's way takes a body may stand to be the one whose move has the place tried
/// again, µm.
const LED_NEAR: i64 = 1_000_000;
/// How much nearer its place a leader has to come for that to count as progress, µm.
const LED_NEARER: i64 = 100_000;

fn led_held_up(leader: Id, goal: Vec3, secs: Micros) -> Refusal {
    refusal(
        "member.crew-held-up",
        format!(
            "{} leads its crew's lifted part to ({}, {}) mm and has come no nearer for {secs} s",
            show(leader),
            goal.x / 1000,
            goal.z / 1000,
        ),
    )
}
/// #8774: how long a body on the part a crew is about to take, whom the build does not walk off, is given to go by
/// before the place is passed over, µs of world time.
const CROSSING: Micros = 5_000_000;
fn off_place(body: Id, node: Id, at: Vec3, by: Option<Id>, sent: bool) -> Refusal {
    let shut = by.map_or_else(String::new, |id| format!(", shut in by {}", show(id)));
    let next = match sent {
        true => "another member is sent there",
        false => "it is asked again when something near it moves, or another Soul joins this build",
    };
    refusal(
        "member.place-unreachable",
        format!(
            "{} could not reach the working place at ({}, {}) mm on {}{shut}; next: {next}",
            show(body),
            at.x / 1000,
            at.z / 1000,
            show(node)
        ),
    )
}

/// How far from a member that could not walk to its place, or from that place, a body counts as near it, µm (#9230):
/// when one of these moves, the member is asked again.
const SHUT_NEAR: i64 = 3_000_000;

/// #9230: a working place of a build that one member could not walk to. The place goes to another free member; this one
/// is asked again once something near it has moved, and then only when no other arrangement of the members serves.
pub(super) struct Unreached {
    join: Id,
    body: Id,
    node: Id,
    at: Vec3,
    /// What was near as the walk was given up, read on the build's next pass.
    near: Option<Near>,
    /// Something near it has moved since: it may be asked again.
    again: bool,
    /// What stands in its way, where that can be told.
    by: Option<Id>,
}

impl Unreached {
    /// Whether this is that place for the member of `join`. A place beside a part shifts a little with who else is to
    /// lift it, so one within a place's own slack is the same.
    fn is(&self, join: Id, node: Id, at: Vec3) -> bool {
        (self.join, self.node) == (join, node) && apart(self.at, at) <= crate::bodies::ON_PLACE
    }
}

/// The ground's version, and each body near a shut-in member, itself among them, with where it stood.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Near {
    version: u64,
    stood: Vec<(Id, Vec3)>,
}

impl Near {
    /// Whether something has moved since: the ground's things are others, or one of these bodies stands elsewhere.
    /// A body that only came by counts for nothing: it opens no way.
    fn moved(&self, version: u64, at: impl Fn(Id) -> Option<Vec3>) -> bool {
        self.version != version
            || self
                .stood
                .iter()
                .any(|(id, was)| at(*id).is_none_or(|p| apart(p, *was) > skills::route::AT_SPOT))
    }
}

/// How an arrangement of members over the places of a piece of work stands to the walks that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reach {
    /// No member of it is known to be unable to walk to its place.
    Open,
    /// One was, and something near it has moved since.
    Again,
    /// One could not, and nothing near it has moved.
    Shut,
}

/// The orders in which `n` members are asked to take the places, `marked` those with a walk that failed: as they are,
/// then the unmarked first, and every turn of that, so that each member stands once at each place.
fn orders(n: usize, marked: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut first: Vec<usize> = (0..n).collect();
    let mut all = vec![first.clone()];
    first.sort_by_key(|i| marked(*i));
    for turn in 0..n {
        let mut order = first.clone();
        order.rotate_left(turn);
        if !all.contains(&order) {
            all.push(order);
        }
    }
    all
}

/// Whether `effects` put a thing into a place of another, or take one out of the world or from where it was, or say
/// whose hands a load is on: what a body's hands hold, or are on, may be other after them (#9223).
pub(super) fn changes_hands(effects: &[Effect]) -> bool {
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
fn clear_place(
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
            // #9201: a step clear is its Soul's leave going on, not a step of the build's.
            if !self.join_current(activity, body, join) || self.step_clears.contains_key(&body) {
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
        self.entries
            .obj()?
            .iter()
            .find(|(k, _)| k == name)?
            .1
            .get("state")?
            .get("member_steps")?
            .get("default")?
            .str()
    }

    /// An activity whose members are given their moves starts once its joins fill it: existing admission decides
    /// whether the listed roles and their resources are ready, as for a start a member asks.
    pub(super) fn start_member_moves(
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

use replica::activity::Member;
use replica::pose::Quat;

/// The membership scope whose joins formed this crew. It grants no authority by itself.
pub const F_MEMBER_ACTIVITY: u64 = 158;

type Stations = Vec<(Id, Vec3, Quat)>;
type Work = (Option<(Id, u64)>, Stations);
type Carried<'a> = (&'a Carry, &'a [Member], (Id, u64));

type Place = (Id, Id, Id, Id, Vec3, Quat);

/// A pass's place walks so far, the join each goes under, and the members given work this pass.
type Walks<'a> = (
    &'a mut Vec<Place>,
    &'a mut BTreeMap<(Id, Id), Id>,
    &'a mut BTreeSet<Id>,
);

/// How far beyond the room a carried part's way takes a Soul that left its crew steps clear of it (#9201), µm.
const STEP_CLEAR_MORE: i64 = 300_000;
/// How far that Soul stands off a place of the build and off the length of a loose part a crew may take next, µm:
/// a carrier stands within a hold's reach of the part, and a body its own room from that carrier.
const STEP_CLEAR_WORK: i64 = sim::activity::carry::GRIP_REACH + 500_000;
/// The step of that search, µm, and how far out it looks at most.
const STEP_CLEAR_PITCH: i64 = 250_000;
const STEP_CLEAR_MOST: i64 = 8_000_000;

/// A led walk's stall after what is seen `now`: its goal, the nearest its leader has come to it and since when it has
/// come no nearer. A new goal, or [`LED_NEARER`] nearer than the nearest so far, starts the count again (#9201). A
/// goal within [`LED_NEARER`] of the first is the same goal: a walk asked again may be given a point a little off.
pub(super) fn led_seen(
    was: Option<(Vec3, i64, Micros)>,
    goal: Vec3,
    off: i64,
    now: Micros,
) -> (Vec3, i64, Micros) {
    match was {
        Some((g, best, since)) if apart(g, goal) < LED_NEARER && off + LED_NEARER > best => {
            (g, best, since)
        }
        _ => (goal, off, now),
    }
}

/// What a led walk that has come no nearer since `since` is owed `now` (#9201).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stalled {
    /// Nothing yet.
    Going,
    /// The build says so ([`LED_SAID`]).
    Said,
    /// The walk is given up and the part set down ([`LED_GIVEN_UP`]).
    GivenUp,
}

pub(super) fn led_stalled(since: Micros, now: Micros) -> Stalled {
    match now - since {
        t if t >= LED_GIVEN_UP => Stalled::GivenUp,
        t if t >= LED_SAID => Stalled::Said,
        _ => Stalled::Going,
    }
}

/// #9230: whether the mark of a crew whose held-up walk is to be given up ([`Engine::held_over`]) still stands: only
/// while the crew waits, held up, on a walk of `join`. Any other wait, or none, ends it, so that a later walk held up
/// is asked again before it is given up.
fn mark_stands(wait: Option<&BuildWait>, join: Id) -> bool {
    matches!(wait, Some(BuildWait::Held(j, ..)) if *j == join)
}

/// #9230: who held up each led carry, kept from one tick to the next: the entry of a carry that is over
/// (not `carried`) goes, and that of a crew whose leader walks again and is not held (`going`). Another crew's stays,
/// and so does the entry of one that stands still, which counts its [`LED_SAID`].
pub(super) fn keep_held_by(
    held_by: &mut BTreeMap<Id, (Id, Option<Micros>)>,
    carried: impl Fn(Id) -> bool,
    going: &[Id],
) {
    held_by.retain(|a, _| carried(*a) && !going.contains(a));
}

#[cfg(test)]
mod led_tests {
    use super::*;

    fn id(n: u64) -> Id {
        Id::new(replica::ids::Scope([7; 16]), n).unwrap()
    }

    #[test]
    fn i9230_the_mark_of_a_held_up_walk_ends_with_that_wait() {
        let (join, other, at) = (id(1), id(2), Vec3::ZERO);
        let why = || refusal("souls:carriers-apart", "held".to_owned());
        assert!(mark_stands(Some(&BuildWait::Held(join, at, why())), join));
        let off = BuildWait::Off {
            join,
            body: id(3),
            node: id(4),
            at,
        };
        for (said, wait) in [
            (
                "another join's walk",
                Some(BuildWait::Held(other, at, why())),
            ),
            ("a place not reached", Some(off)),
            ("a refused put", Some(BuildWait::Refused(why(), None))),
            ("no wait", None),
        ] {
            assert!(!mark_stands(wait.as_ref(), join), "{said} ends the mark");
        }
    }

    #[test]
    fn i9230_who_held_a_crew_is_forgotten_when_it_walks_again_and_kept_while_it_stands() {
        let (walks, stands, over, body) = (id(1), id(2), id(3), id(9));
        let since = Some(4_000_000);
        let mut held = BTreeMap::from([
            (walks, (body, since)),
            (stands, (body, since)),
            (over, (body, since)),
        ]);
        keep_held_by(&mut held, |a| a != over, &[walks]);
        assert_eq!(
            held,
            BTreeMap::from([(stands, (body, since))]),
            "one crew that walks on does not start another's count anew"
        );
    }

    /// #9201: a leader that shuffles within 100 mm for half a minute is said at 10 s and given up at 30 s; one that
    /// comes 100 mm nearer, or is sent to another goal, starts the count again.
    #[test]
    fn i9201_a_led_walk_that_comes_no_nearer_is_said_at_10_s_and_given_up_at_30_s() {
        let goal = Vec3::new(5_000_000, 0, 0);
        let sec = 1_000_000;
        let mut stall = None;
        let mut said = Vec::new();
        for t in 0..=31 {
            // 70 mm in the first second, then a shuffle of under 100 mm, as the stalled crew of the joined bay did.
            let off = 2_000_000 - 70_000 - (t % 2) * 20_000;
            let seen = led_seen(stall, goal, if t == 0 { 2_000_000 } else { off }, t * sec);
            stall = Some(seen);
            said.push(led_stalled(seen.2, t * sec));
        }
        assert_eq!(
            stall.unwrap().2,
            0,
            "a shuffle does not start the count again"
        );
        assert!(said[..10].iter().all(|s| *s == Stalled::Going));
        assert!(said[10..30].iter().all(|s| *s == Stalled::Said));
        assert_eq!(said[30], Stalled::GivenUp);
        let off = Vec3::new(goal.x + 60_000, 0, goal.z);
        assert_eq!(
            led_seen(stall, off, 1_930_000, 31 * sec).2,
            0,
            "a goal 60 mm off is the same goal"
        );
        let nearer = led_seen(stall, goal, 2_000_000 - LED_NEARER, 31 * sec);
        assert_eq!(nearer.2, 31 * sec, "100 mm nearer starts the count again");
        let other = led_seen(stall, Vec3::new(0, 0, 5_000_000), 2_000_000, 31 * sec);
        assert_eq!(other.2, 31 * sec, "another goal starts the count again");
    }
}

/// A stretch on the ground and how far a body stands clear of it, µm (#9201).
pub(super) type Way = ([Vec3; 2], i64);

/// #9201: a Soul that left a joined build's crew steps clear of the part it carried, as the last part of its leave:
/// off the part where it is and its way to its place, off the build's places and off the loose parts a crew of the
/// build may take next, by the shortest clear walk, under its join, its leave's answer saying where to and how far. The leave is answered before it and never waits
/// for it: with no clear point, or once its Soul asks its body anything else, the step is dropped. A rise steps clear
/// of its seat's stand point the same way (#8853).
pub(super) struct StepClear {
    /// The build it left: its walk is one of that build's place walks while it lasts.
    build: Id,
    soul: Id,
    /// Its join: the cause of the walk, as of every move the world gives a member.
    join: Id,
    /// Its leave: its answer says the walk ([`sim::activity::Engine::stepping_clear`]).
    leave: Id,
    pub(super) ground: Id,
    /// Where it steps to, chosen as the leave is carried out.
    pub(super) to: (Vec3, Quat),
    /// The walk is given, and said under its join.
    said: bool,
    /// When the leave was carried out: the step starts on a later pass, the leave's answer written.
    since: Micros,
}

impl StepClear {
    pub(super) fn new(
        build: Id,
        (soul, join, leave): (Id, Id, Id),
        ground: Id,
        to: (Vec3, Quat),
        since: Micros,
    ) -> Self {
        Self {
            build,
            soul,
            join,
            leave,
            ground,
            to,
            said: false,
            since,
        }
    }
}

/// #9201: where `id`, standing on `ground`, steps to clear of `ways`: the nearest point clear of them and of every
/// other body that it may walk to, straight away from the first way first, then to its other side, then along it
/// either way, within [`STEP_CLEAR_MOST`]. None when it stands clear already, or there is no such point.
pub(super) fn step_clear_to(
    c: &Controller,
    town: &sim::walk::town::Town,
    id: Id,
    ground: Id,
    ways: &[Way],
) -> Option<(Vec3, Quat)> {
    let body = c.body(id)?;
    if body.pose.frame.node != ground || body.pose.frame.slot.is_some() {
        return None;
    }
    let at = body.pose.position;
    let radius = class_radius(c, id);
    let more = radius * 1000 + STEP_CLEAR_MORE;
    let clear = |p: Vec3| ways.iter().all(|(way, by)| off_way(p, *way) >= by + more);
    if clear(at) {
        return None;
    }
    let &([a, z], _) = ways.first()?;
    let (dx, dz) = (z.x - a.x, z.z - a.z);
    let len = (((dx as i128).pow(2) + (dz as i128).pow(2)) as u128).isqrt() as i64;
    let along = if len == 0 {
        (1_000, 0)
    } else {
        (dx * 1_000 / len, dz * 1_000 / len)
    };
    let across = (-along.1, along.0);
    let side = (at.x - a.x) as i128 * across.0 as i128 + (at.z - a.z) as i128 * across.1 as i128;
    let own = if side < 0 {
        (-across.0, -across.1)
    } else {
        across
    };
    let back = (-own.0, -own.1);
    let mix = |p: (i64, i64), q: (i64, i64)| ((p.0 + q.0) * 707 / 1_000, (p.1 + q.1) * 707 / 1_000);
    let fore = (-along.0, -along.1);
    let dirs = [
        own,
        mix(own, fore),
        mix(own, along),
        fore,
        along,
        mix(back, fore),
        mix(back, along),
        back,
    ];
    let vacant = |p: Vec3| {
        c.bodies().all(|other| {
            other.id == id
                || other.pose.frame.node != ground
                || apart(other.pose.position, p) > (radius + class_radius(c, other.id)) * 1000
        })
    };
    (1..=STEP_CLEAR_MOST / STEP_CLEAR_PITCH)
        .flat_map(|k| dirs.map(|(wx, wz)| (k * STEP_CLEAR_PITCH, wx, wz)))
        .find_map(|(d, wx, wz)| {
            let p = Vec3::new(at.x + wx * d / 1_000, at.y, at.z + wz * d / 1_000);
            (clear(p) && vacant(p) && town.may_walk_to(body, p)).then(|| {
                (
                    p,
                    sim::controller::facing_toward(at, p).unwrap_or(Quat::IDENTITY),
                )
            })
        })
}

/// How far `p` is from the stretch `a` to `b`, on the ground plane, µm.
fn off_way(p: Vec3, [a, b]: [Vec3; 2]) -> i64 {
    let (dx, dz) = ((b.x - a.x) as i128, (b.z - a.z) as i128);
    let (px, pz) = ((p.x - a.x) as i128, (p.z - a.z) as i128);
    let len2 = dx * dx + dz * dz;
    let t = if len2 == 0 {
        0
    } else {
        (px * dx + pz * dz).clamp(0, len2)
    };
    // The nearest point of the stretch, scaled by `len2` to stay in whole numbers.
    let (nx, nz) = if len2 == 0 {
        (0, 0)
    } else {
        (dx * t / len2, dz * t / len2)
    };
    let (ex, ez) = (px - nx, pz - nz);
    ((ex * ex + ez * ez) as u128).isqrt() as i64
}

/// Retain a refusal for as long as it applies. Once the place walker gives up, the same join cannot
/// launch another round of retries to that same place on the next tick.
#[derive(PartialEq, Eq)]
pub(super) enum BuildWait {
    /// The refusal, and what it was tested against where it states that (#8717).
    Refused(Refusal, Option<sim::activity::Tested>),
    Held(Id, Vec3, Refusal),
    Off {
        join: Id,
        body: Id,
        node: Id,
        at: Vec3,
    },
}

pub(super) struct JoinedClearance {
    child: Id,
    walk: Option<ClearanceWalk>,
    rejected: BTreeMap<(Id, Id, Vec3), ClearanceRejection>,
}

impl JoinedClearance {
    fn full(&self, join: Id, ground: Id) -> bool {
        self.rejected
            .keys()
            .filter(|(j, g, _)| (*j, *g) == (join, ground))
            .count()
            >= sim::spots::RINGS as usize
    }

    fn retain(&mut self, ground: Id, present: impl Fn(Id) -> bool) {
        self.rejected
            .retain(|&(join, node, _), _| node == ground && present(join));
    }

    fn retry_points(&self, join: Id, ground: Id, version: u64) -> impl Iterator<Item = Vec3> + '_ {
        self.rejected
            .iter()
            .filter_map(move |(&(joined, node, point), r)| {
                (joined == join && node == ground && r.can_retry(version)).then_some(point)
            })
    }
}

struct ClearanceRejection {
    ground_version: u64,
    body_blocked: bool,
    tried_again: bool,
}

impl ClearanceRejection {
    /// Called only after the new chord passed the current static and body checks.
    fn can_retry(&self, ground_version: u64) -> bool {
        !self.tried_again && (self.ground_version != ground_version || self.body_blocked)
    }
}

struct ClearanceWalk {
    body: Id,
    join: Id,
    ground: Id,
    point: Vec3,
    face: Quat,
}

impl Engine {
    pub(crate) fn join_current(&self, a: Id, body: Id, id: Id) -> bool {
        self.activities
            .everyone(a)
            .is_some_and(|ms| ms.iter().any(|m| m.body == body && m.intent == id))
            || self
                .step_clears
                .get(&body)
                .is_some_and(|s| s.build == a && s.join == id)
    }

    /// #9201: what one who leaves crew `activity` of a joined build steps clear of ([`StepClear`]): the ground, and
    /// each stretch with how far from it. First what the crew carries: from the part's middle now to its place, by
    /// half the part's length. Then the build's places, and each loose thing on the ground that one of its places
    /// takes, along its length, each by [`STEP_CLEAR_WORK`]. None when the crew carries nothing or names no place.
    pub(super) fn carried_way(&self, tree: &Tree, activity: Id) -> Option<(Id, Vec<Way>)> {
        let parent = member_parent(tree, activity)?;
        self.build_parent(tree, parent)?;
        let carry = self.carries.get(&activity)?;
        let (f, b) = carry.ends().ok()??;
        let (plan, slot) = goal_of(tree, activity)?;
        let gh = tree.handle(carry.ground)?;
        let places = sim::ground::scene::slot_points(tree, tree.handle(plan)?, gh).ok()?;
        let to = places.iter().find(|(k, _)| *k == slot)?.1;
        let from = Vec3::new((f[0] + b[0]) / 2, to.y, (f[1] + b[1]) / 2);
        let half = (((f[0] - b[0]) as i128).pow(2) + ((f[1] - b[1]) as i128).pow(2)) as u128;
        let mut ways = vec![([from, to], half.isqrt() as i64 / 2)];
        ways.extend(self.work_ways(tree, plan, carry.ground)?);
        Some((carry.ground, ways))
    }

    /// #9230: what one who leaves crew `activity` of a joined build steps clear of when all the crew does is hold a
    /// seated part ([`Engine::kept_hold`]): the build's places and its loose parts, on the ground `body` stands on.
    pub(super) fn held_way(
        &self,
        tree: &Tree,
        c: &Controller,
        activity: Id,
        body: Id,
    ) -> Option<(Id, Vec<Way>)> {
        let parent = member_parent(tree, activity)?;
        let h = self.kept_hold(tree, parent, activity)?;
        let plan = tree.node(tree.handle(h.load)?)?.parent()?;
        let ground = c
            .body(body)
            .filter(|m| m.pose.frame.slot.is_none())?
            .pose
            .frame
            .node;
        Some((ground, self.work_ways(tree, plan, ground)?))
    }

    /// The places of `plan` on `ground`, and each loose thing on that ground that one of its places takes, along its
    /// length, each by [`STEP_CLEAR_WORK`] (#9201).
    fn work_ways(&self, tree: &Tree, plan: Id, ground: Id) -> Option<Vec<Way>> {
        let gh = tree.handle(ground)?;
        let site = tree.node(tree.handle(plan)?)?;
        let places = sim::ground::scene::slot_points(tree, tree.handle(plan)?, gh).ok()?;
        let mut ways: Vec<Way> = places
            .iter()
            .map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK))
            .collect();
        let takes = self.rules.kinds.get(site.kind().as_str())?;
        for h in tree.children(gh).unwrap_or(&[]) {
            let Some(n) = tree.node(*h).filter(|n| n.slot().is_none()) else {
                continue;
            };
            let kind = plain(n.kind().as_str());
            if !takes.slots.values().any(|allowed| allowed.contains(kind)) {
                continue;
            }
            let (Some(load), Some(place)) = (self.loads.get(kind), n.place()) else {
                continue;
            };
            let end = |sign: i64| {
                let off = Vec3::new(
                    load.middle.x + sign * load.long.x,
                    load.middle.y + sign * load.long.y,
                    load.middle.z + sign * load.long.z,
                );
                place
                    .orientation
                    .rotate(off)
                    .ok()?
                    .plus(place.position)
                    .ok()
            };
            if let (Some(a), Some(z)) = (end(-1), end(1)) {
                ways.push(([a, z], STEP_CLEAR_WORK));
            }
        }
        Some(ways)
    }

    /// #9201: the places of the Souls stepping clear ([`StepClear`]), added to the build's place walks, each under
    /// its join. One whose Soul's body does anything else is dropped.
    fn step_clear_places(
        &mut self,
        live: &Tree,
        queued: &[Act],
        b: &crate::bodies::Bodies,
        now: Micros,
        todo: &mut Vec<Place>,
        joins: &mut BTreeMap<(Id, Id), Id>,
    ) {
        let c = &b.runner.controller;
        let mut steps = std::mem::take(&mut self.step_clears);
        steps.retain(|&id, s| {
            let Some(body) = c.body(id) else {
                return false;
            };
            let frame = body.pose.frame;
            if frame.node != s.ground
                || frame.slot.is_some()
                || c.carried(id)
                || self.activities.holder(id).is_some()
                || b.asking(id)
                || b.moving(id).is_some_and(|m| m != s.join)
                || queued.iter().any(|q| q.body == id && q.id != s.leave)
            {
                return false;
            }
            if now <= s.since {
                return true;
            }
            let (to, face) = s.to;
            // The move itself names its join as the cause, as every move the world gives a member does: said once, as
            // the walk is given.
            if !s.said {
                s.said = true;
                let far = apart(body.pose.position, to);
                let by = (now, Actor::Soul(s.soul), Cause::Intent(s.join));
                match self.member_tree(live) {
                    Ok(mut tree) => {
                        self.activities.next = tree.next();
                        let at = (s.ground, to, far);
                        match self
                            .activities
                            .stepping_clear(&mut tree, s.build, id, at, by)
                        {
                            Ok(()) => self.collect(None),
                            Err(r) => eprintln!("worldd: a step clear was not said: {r}"),
                        }
                    }
                    Err(r) => eprintln!("worldd: a step clear was not said: {r}"),
                }
            }
            todo.push((s.build, id, s.soul, s.ground, to, face));
            joins.insert((s.build, id), s.join);
            true
        });
        self.step_clears = steps;
    }

    /// The plan is the actual parent. An activity of the same kind on open ground is an ordinary crew.
    fn build_parent(&self, tree: &Tree, activity: Id) -> Option<Id> {
        let plan = tree.node(tree.handle(activity)?)?.parent()?;
        let parent = tree.node(tree.handle(plan)?)?;
        self.asm
            .as_ref()?
            .structure()
            .is_assembly(parent.kind().as_str())
            .then_some(plan)
    }

    /// Start the parent under the opening member's join and append only the places that still need a walk.
    /// A regular start owns its roles and never becomes a membership scope.
    #[allow(clippy::too_many_arguments)]
    pub fn member_builds(
        &mut self,
        live: &Tree,
        queued: &[Act],
        b: &mut crate::bodies::Bodies,
        now: Micros,
        todo: &mut Vec<Place>,
        joins: &mut BTreeMap<(Id, Id), Id>,
        busy: impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) {
        self.step_clear_places(live, queued, b, now, todo, joins);
        let candidates: Vec<_> = self
            .activities
            .memberships()
            .filter(|(_, kind, m)| !m.is_empty() && self.member_mode(kind) == Some("assembly"))
            .map(|(a, k, m)| (a, k.clone(), m.to_vec()))
            .collect();
        let active = |a: &Id| candidates.iter().any(|(id, _, _)| id == a);
        // #8717: a build its last member left waits no more; its wait is taken back on its node, not only forgotten.
        let left: Vec<Id> = self
            .build_waits
            .keys()
            .copied()
            .filter(|a| !active(a))
            .collect();
        if !left.is_empty()
            && let Ok(mut tree) = self.member_tree(live)
        {
            for a in left {
                self.build_wait(&mut tree, a, None, now);
            }
        }
        self.build_waits.retain(|a, _| active(a));
        self.unreached.retain(|a, _| active(a));
        self.joined_clearances.retain(|a, _| active(a));
        if candidates.is_empty() {
            return;
        }
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let mut assigned = BTreeSet::new();
        for (activity, kind, members) in candidates {
            let Some(plan) = self.build_parent(&tree, activity) else {
                continue;
            };
            if !self.activities.started(activity) {
                let first = &members[0];
                self.activities.next = tree.next();
                let ask = Ask {
                    soul: first.soul,
                    intent: first.intent,
                    at: now,
                };
                if self
                    .activities
                    .start_members(&mut tree, &mut b.runner.controller, ask, activity)
                    .is_err()
                {
                    continue;
                }
                self.collect(None);
            }
            if tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&sim::activity::F_MEMBER_SCOPE))
                != Some(&Value::Uint(1))
            {
                continue;
            }

            // #9230: a holder that asked to leave hands its hold to a free member first.
            self.hand_overs(
                &mut tree,
                b,
                (activity, plan),
                (&kind, &members),
                now,
                &busy,
                (todo, joins, &mut assigned),
            );
            // A retained support may have no remaining placement goal. Its departure
            // still owns the scope until the physical checkpoint and leave have committed.
            let explicit = |act: &Act| {
                let owner = self
                    .activities
                    .holder(act.body)
                    .and_then(|a| member_parent(&tree, a));
                (act.target == Some(activity) || owner == Some(activity))
                    && self.member(activity, act.body)
            };
            if self.scope_leaving(&tree, activity)
                || queued.iter().any(explicit)
                || (members.len() > 1 && self.release_workers(&mut tree, b, activity, now, queued))
            {
                continue;
            }
            let c = &b.runner.controller;
            let mut free: Vec<_> = members
                .iter()
                .filter(|m| {
                    self.activities.holder(m.body).is_none()
                        && !c.carried(m.body)
                        && c.body(m.body).is_some_and(|b| b.pose.frame.slot.is_none())
                        && !b.asking(m.body)
                        && b.moving(m.body).is_none_or(|id| id == m.intent)
                        && !assigned.contains(&m.body)
                        && !busy(activity, m.body)
                        && !todo.iter().any(|t| t.1 == m.body)
                })
                .collect();
            let child = self.activities.ids().into_iter().find(|&child| {
                member_parent(&tree, child) == Some(activity)
                    && (goal_of(&tree, child).is_some() || self.carries.contains_key(&child))
            });
            // #8500: a part that waits on its way for a body in its arc is still its crew's work, and the build's wait
            // while it lasts, naming the body.
            let arc = child.and_then(|a| self.raise_waits_for(&tree, a));
            if arc.is_some() || self.waits_for_arc(activity) {
                let wait = arc.map(|s| BuildWait::Refused(s.refusal, s.tested));
                self.build_wait(&mut tree, activity, wait, now);
            }
            let c = &b.runner.controller;
            if child.is_some_and(|a| self.working(c, a, now)) {
                // #9201: a begun lift a body holds is said on the build too, past [`SETTLING_SAID`]; no fact stated,
                // the carry's own word says the same (`souls:lift-waiting`).
                if let Some(a) = child
                    && self
                        .lift_held_for(a, now)
                        .is_some_and(|t| t >= SETTLING_SAID)
                {
                    let part = self.carries.get(&a).map_or(a, |k| k.board);
                    let held = refusal(
                        "member.lift-held",
                        format!(
                            "{}'s lift of {} waits for a body to stand clear of it",
                            show(a),
                            show(part)
                        ),
                    );
                    self.build_wait(
                        &mut tree,
                        activity,
                        Some(BuildWait::Refused(held, None)),
                        now,
                    );
                }
                continue;
            }
            self.unreached_seen(&tree, b, (activity, &members), walking);
            let c = &b.runner.controller;
            // #8717 part 1b: a passed-over place is tried again when what was in its way has moved or a member has joined,
            // or a minute on where its reason names nothing.
            if let Some(asm) = self.asm.as_mut() {
                let joins = members.iter().map(|m| m.intent).collect();
                // #9230: a holder released since the place was passed over for it counts as moved.
                let released = std::mem::take(&mut self.holds_released);
                let body_at = |id| {
                    c.body(id)
                        .filter(|_| !released.contains(&id))
                        .map(|m| m.pose.position)
                };
                asm.retry_skipped(&tree, plan, &joins, &body_at, now);
            }
            let mut sent = None;
            let work = match child {
                Some(a) => self
                    .member_landing_clearance(&tree, b, a, &mut free, now)
                    .and_then(|p| match p.is_empty() {
                        true => self.member_stock_clearance(
                            &mut tree,
                            b,
                            (activity, plan, a),
                            &mut free,
                            walking,
                            now,
                        ),
                        false => Ok(p),
                    })
                    .and_then(|p| {
                        if !p.is_empty() {
                            return Ok((None, p));
                        }
                        // The first clear sample during a walk does not end the
                        // worker's order. Keep its existing grant through arrival
                        // or refusal before a new placement can start.
                        if self
                            .joined_clearances
                            .get(&activity)
                            .is_some_and(|r| r.child == a && r.walk.is_some())
                            && let Some(place) = self.joined_approach_clearance(
                                &tree,
                                b,
                                (activity, a),
                                ClearancePath::Continue,
                                &mut free,
                                walking,
                                now,
                            )?
                        {
                            return Ok((None, vec![place]));
                        }
                        let next = self.member_part(&tree, b, a, now, &busy, walking);
                        tree = self.member_tree(live)?;
                        let next = match next {
                            Ok(next) => next,
                            Err(r) => {
                                let off =
                                    self.member_under_clearance(&tree, b, (a, now), r, &mut free)?;
                                return Ok((None, off));
                            }
                        };
                        if let Some(next) = next {
                            let path = match &next {
                                ApproachWalk::Lead(m, ground, at, _) => {
                                    ClearancePath::Travel(m.body, *ground, *at)
                                }
                                ApproachWalk::Passage(w, _) => ClearancePath::Passage(*w),
                            };
                            let request = self.joined_approach_clearance(
                                &tree,
                                b,
                                (activity, a),
                                path,
                                &mut free,
                                walking,
                                now,
                            )?;
                            if let Some(place) = request {
                                return Ok((None, vec![place]));
                            }
                            let (m, ground, at, face) = match next {
                                ApproachWalk::Lead(m, g, p, q) => (m, g, p, q),
                                ApproachWalk::Passage(_, r) => return Err(r),
                            };
                            todo.push((a, m.body, m.soul, ground, at, face));
                            joins.insert((a, m.body), m.intent);
                        }
                        Ok((None, p))
                    }),
                None => {
                    self.joined_clearances.remove(&activity);
                    let work = self.build_stations(&tree, (c, now), plan, &kind, &members, &free);
                    // #9230: a place one of them could not walk to goes to another.
                    match self.reach_of(activity, &free, &work) {
                        Reach::Open => work,
                        first => {
                            let (work, said) = self.other_hands(
                                (activity, first),
                                &mut free,
                                work,
                                |e: &Self, order: &[&Member]| {
                                    e.build_stations(&tree, (c, now), plan, &kind, &members, order)
                                },
                            );
                            sent = said;
                            work
                        }
                    }
                }
            };
            let c = &b.runner.controller;
            let (job, places) = match work {
                Ok(v) => v,
                Err(r) => {
                    let wait = self.refused_wait(&tree, activity, r);
                    self.build_wait(&mut tree, activity, Some(wait), now);
                    continue;
                }
            };
            // A member at its station is still working for this scope, even without a pending walk.
            assigned.extend(free.iter().take(places.len()).map(|m| m.body));
            if let Some(BuildWait::Off { join, node, at, .. }) = self.build_waits.get(&activity)
                && free
                    .iter()
                    .zip(&places)
                    .any(|(m, (n, p, _))| m.intent == *join && n == node && p == at)
                && !self.asked_again(activity, *join, *node, *at)
            {
                continue;
            }
            if let Some((stock, slot)) = job
                && free.iter().zip(&places).all(|(m, (_, point, _))| {
                    !walking.contains(&(activity, m.body))
                        && b.moving(m.body).is_none()
                        && c.body(m.body).is_some_and(|body| {
                            body.linear == Vec3::ZERO
                                && apart(body.pose.position, *point) <= crate::bodies::ON_PLACE
                        })
                })
            {
                let result = self.start_work(
                    &mut tree,
                    &mut b.runner.controller,
                    &kind,
                    (activity, places[0].0, plan, slot, stock),
                    &free[..places.len()],
                    now,
                );
                self.build_wait(
                    &mut tree,
                    activity,
                    result.err().map(|r| BuildWait::Refused(r, None)),
                    now,
                );
                continue;
            }
            // #8717: a crew with a carrier still on its way to its place by the part says so while it goes on.
            // #9201: a crew whose leader has come no nearer its place for [`LED_SAID`] says so too, no fact stated.
            let led = child.and_then(|a| {
                let (goal, _, since) = *self.led_stalls.get(&a)?;
                let front = self.activities.members(a)?.first()?.body;
                (led_stalled(since, now) >= Stalled::Said)
                    .then(|| led_held_up(front, goal, LED_SAID / 1_000_000))
            });
            let short = child
                .and_then(|a| self.asm.as_ref()?.short(a))
                .map(|s| BuildWait::Refused(s.refusal.clone(), s.tested))
                .or(led.or(sent).map(|r| BuildWait::Refused(r, None)));
            self.build_wait(&mut tree, activity, short, now);
            for (m, (node, point, facing)) in free.iter().zip(places) {
                let key = (activity, m.body);
                if !walking.contains(&key)
                    && c.body(m.body)
                        .is_some_and(|b| apart(b.pose.position, point) <= crate::bodies::ON_PLACE)
                {
                    continue;
                }
                todo.push((activity, m.body, m.soul, node, point, facing));
                joins.insert(key, m.intent);
            }
        }
    }

    /// The same final cut as Put, for each idle worker's own size. Only a destination
    /// is proposed here. The ordinary place walker still owns the route and every step.
    fn member_landing_clearance(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        child: Id,
        free: &mut [&Member],
        now: Micros,
    ) -> R<Stations> {
        use sim::ground::scene::{cut_at, xform_to};
        let c = &b.runner.controller;
        let Some((load, hands, (plan, slot))) = self.working_part(tree, c, child, now) else {
            return Ok(vec![]);
        };
        if free.is_empty()
            || hands
                .iter()
                .any(|m| c.body(m.body).is_none_or(|b| b.linear != Vec3::ZERO))
        {
            return Ok(vec![]);
        }
        let (part, ground) = (load.board, load.ground);
        let invalid = || refusal("member.clearance-unread", show(part));
        let handle = |a| tree.handle(a).ok_or_else(invalid);
        let site = handle(plan)?;
        let target = xform_to(tree, site, handle(ground)?).map_err(|_| invalid())?;
        let material = tree.node(handle(part)?).ok_or_else(invalid)?;
        let held = material.place().ok_or_else(invalid)?;
        let current = load
            .track
            .last()
            .ok_or_else(invalid)?
            .2
            .then(held.orientation)
            .map_err(|_| invalid())?;
        let turn = self.asm.as_ref().ok_or_else(invalid)?.seating_turn(
            material.kind().as_str(),
            tree.node(site).ok_or_else(invalid)?.kind().as_str(),
            Some(slot),
            current,
            target.rot,
        )?;
        let frame = replica::pose::Frame {
            node: plan,
            slot: Some(slot),
        };
        for i in 0..free.len() {
            let id = free[i].body;
            let Some(body) = c.body(id).filter(|b| b.pose.frame.node == ground) else {
                continue;
            };
            let at = body.pose.position;
            let radius = class_radius(c, id);
            let inside = |p| {
                cut_at(tree, ground, part, frame, Vec3::ZERO, turn, radius, p)
                    .map_err(|_| invalid())
            };
            if !inside(at)? {
                continue;
            }
            if let Some(place) = clear_place(b, ground, id, inside)? {
                free.swap(i, 0);
                return Ok(vec![place]);
            }
            return Err(refusal("member.clearance-waiting", show(id)));
        }
        Ok(vec![])
    }

    /// #8774: a part a crew of this build is about to take is not taken from under anyone (`part.stood-on`). A member
    /// of the build who stands on it idle, having joined once and been told to decide nothing, is given the nearest
    /// clear place beside it to walk to, as for a landing. Anybody else, a member at other work or asleep among them, is
    /// given [`CROSSING`] to go by. Then the place is passed over, naming who is on the part, and its crew let go, so
    /// the build works on its other places until a stranger has moved, or for a minute where it is a member's.
    fn member_stock_clearance(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (parent, plan, crew): (Id, Id, Id),
        free: &mut [&Member],
        walking: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> R<Stations> {
        use crate::assembly::{STALLED_CLEARABLE, Stall};
        use sim::activity::{Tested, carry};
        use sim::ground::scene::{floors_held, on_floor_of, stood_on};
        let c = &b.runner.controller;
        let (Some(stock), Some((_, slot))) = (named_load(tree, crew), goal_of(tree, crew)) else {
            return Ok(vec![]);
        };
        let lies = tree.handle(stock).and_then(|h| tree.node(h));
        let Some(ground) = lies
            .filter(|n| n.slot().is_none())
            .and_then(|n| n.parent())
            .filter(|_| !self.carries.contains_key(&crew))
        else {
            return Ok(vec![]);
        };
        let floors = floors_held(tree, stock, ground);
        let passed = |a: &crate::assembly::Assembly| a.skipped(plan, slot).is_some();
        if floors.is_empty() || self.asm.as_ref().is_none_or(passed) {
            return Ok(vec![]);
        }
        let mut clear = None;
        for (i, member) in free.iter().enumerate() {
            let id = member.body;
            let radius = class_radius(c, id);
            // One already on its way off goes on until its whole body is clear.
            let room = match walking.contains(&(parent, id)) {
                true => radius * 1000,
                false => 0,
            };
            let Some(body) = c.body(id).filter(|m| m.pose.frame.node == ground) else {
                continue;
            };
            let at = body.pose.position;
            // One who sits or sleeps there is not got up.
            let upright = c
                .input(id)
                .is_some_and(|v| v.stance == sim::controller::Stance::Stand);
            if !stood_on(&floors, at, room) || !upright {
                continue;
            }
            let on = |p| Ok(stood_on(&floors, p, radius * 1000));
            clear = clear_place(b, ground, id, on)?.map(|place| (i, id, place));
            if clear.is_some() {
                break;
            }
        }
        let bodies = |ms: Option<&[Member]>| {
            let members = ms.unwrap_or_default();
            members.iter().map(|m| m.body).collect::<Vec<_>>()
        };
        // The crew's hands, and every member of the build (#5434: those apart from a crew too).
        let (hands, members) = (
            bodies(self.activities.members(crew)),
            bodies(self.activities.everyone(parent)),
        );
        let others = c.ids().filter(|id| !hands.contains(id));
        let feet = others.filter_map(|id| stands(c, id).ok().map(|(node, at)| (id, node, at)));
        let on = clear
            .map(|(_, id, _)| id)
            .or_else(|| on_floor_of(tree, stock, feet));
        let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
        let Some(on) = on else {
            // Its hands are empty until the take, so nothing else is counted of this crew yet.
            asm.unstalled(crew);
            return Ok(vec![]);
        };
        // Counted from when it was first found there: a walk off that never gets there ends too. The part is not in
        // hand, so it has no distance from its place.
        let cause = match clear {
            Some(_) => (Stall::Unstated, STALLED_CLEARABLE),
            None => (Stall::Body, CROSSING),
        };
        let up = asm.stalls(crew, now, cause, i64::MAX, 0);
        if let Some((i, _, place)) = clear.filter(|_| !up) {
            free.swap(i, 0);
            return Ok(vec![place]);
        }
        let refusal = sim::structure::on_part(tree, stock, on, false);
        if !up {
            return Err(refusal);
        }
        // One not everyone may see is not named: its place is tried again a minute on.
        let seen = tree
            .handle(on)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone);
        let reason = crate::assembly::Stated {
            refusal,
            tested: seen.then_some(Tested::Body(on)),
        };
        let joins = self.activities.everyone(parent).unwrap_or_default();
        let joins = joins.iter().map(|m| m.intent).collect();
        // Nothing sends a member off it, so its move is not waited for.
        let stood = c
            .body(on)
            .filter(|_| !members.contains(&on))
            .map(|m| m.pose.position);
        let empty = Value::Array(vec![]);
        let clear = vec![(carry::F_GOAL, empty.clone()), (carry::F_LOAD, empty)];
        self.set_goal(tree, now, crew, clear)?;
        self.collect(None);
        let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
        asm.unstalled(crew);
        Err(asm.skip(tree, (plan, slot), reason, joins, stood, now))
    }

    /// #9197: crew `crew`'s set-down was refused `why`. Where that is for a body the part would come down on, and the body
    /// is a member of the build who stands there idle, nothing else sends it off: it joined once and was told to decide
    /// nothing. It is given the nearest place clear of the part to walk to, and the set-down is asked again on the next
    /// pass. For anybody else there, a member at other work, asleep or holding something among them, or with no clear
    /// place, `why` stands.
    fn member_under_clearance(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (crew, now): (Id, Micros),
        why: Refusal,
        free: &mut [&Member],
    ) -> R<Stations> {
        let c = &b.runner.controller;
        let hands = self.activities.members(crew).unwrap_or_default();
        let (true, Some(k), [f, h, ..], Some((plan, _))) = (
            why.name == replica::edit::BURIES,
            self.carries.get(&crew),
            hands,
            goal_of(tree, crew),
        ) else {
            return Err(why);
        };
        let f = stands_on(tree, c, k.ground, f.body)?;
        let h = stands_on(tree, c, k.ground, h.body)?;
        let outline = k.landing(f, h)?;
        let holders: Vec<Id> = hands.iter().map(|m| m.body).collect();
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (k.ground, (f.y + h.y) / 2);
        let there = under(c, tree, on, &outline, &holders, places);
        for i in 0..free.len() {
            let m = free[i];
            let idle = there.contains(&m.body)
                && !private(tree, plan, k.board, m.soul)
                && c.input(m.body)
                    .is_some_and(|v| v.stance == sim::controller::Stance::Stand)
                && c.claims(m.body)
                    .is_some_and(|held| clearance_hands_free(tree, &self.rules, m.body, held));
            if !idle {
                continue;
            }
            let r = class_radius(c, m.body) * 1000;
            let cut = |p: Vec3| {
                let feet = [[-r, -r], [r, -r], [r, r], [-r, r]].map(|[x, z]| [p.x + x, p.z + z]);
                Ok(sim::activity::carry::overlap(&outline, &feet))
            };
            if let Some(place) = clear_place(b, k.ground, m.body, cut)? {
                free.swap(i, 0);
                return Ok(vec![place]);
            }
        }
        Err(why)
    }

    /// Let a joined idle member clear a suspended part's translation before it walks.
    /// The actual walk and the resumed carry still go through ordinary admission.
    #[allow(clippy::too_many_arguments)]
    fn joined_approach_clearance(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, child): (Id, Id),
        path: ClearancePath,
        free: &mut [&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> R<Option<(Id, Vec3, Quat)>> {
        let mut clearance = self
            .joined_clearances
            .remove(&parent)
            .filter(|p| p.child == child)
            .unwrap_or_else(|| JoinedClearance {
                child,
                walk: None,
                rejected: BTreeMap::new(),
            });
        let next =
            self.joined_clearance_place(tree, b, parent, path, free, walks, now, &mut clearance);
        if clearance.walk.is_some() || !clearance.rejected.is_empty() {
            self.joined_clearances.insert(parent, clearance);
        }
        next
    }

    #[allow(clippy::too_many_arguments)]
    fn joined_clearance_place(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        parent: Id,
        path: ClearancePath,
        free: &mut [&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
        clearance: &mut JoinedClearance,
    ) -> R<Option<(Id, Vec3, Quat)>> {
        let c = &b.runner.controller;
        let Some((carry, hands, (plan, _))) = self.working_part(tree, c, clearance.child, now)
        else {
            clearance.walk = None;
            return Ok(None);
        };
        let (ground, passage) = match path {
            ClearancePath::Continue => (carry.ground, None),
            ClearancePath::Travel(_, g, _) => (g, None),
            ClearancePath::Passage(w) => (carry.ground, Some(w)),
        };
        let eligible = |m: &Member| {
            !private(tree, plan, carry.board, m.soul)
                && c.claims(m.body)
                    .is_some_and(|claims| clearance_hands_free(tree, &self.rules, m.body, claims))
        };
        let ground_version = b.town.versions.of(ground);
        let body_blocks = |m, at, point| {
            let Some(build) = c.build(m) else { return true };
            c.bodies().any(|other| {
                let frame = other.pose.frame;
                other.id != m
                    && frame.node == ground
                    && frame.slot.is_none()
                    && c.build(other.id).is_none_or(|other_build| {
                        turning::near_chord(
                            at,
                            point,
                            other.pose.position,
                            build.size.apart_mm(other_build.size) * 1000,
                        )
                    })
            })
        };
        let members = self.activities.everyone(parent).unwrap_or_default();
        let present = |join| members.iter().any(|m| m.intent == join);
        clearance.retain(ground, present);
        if let Some(old) = clearance.walk.take()
            && old.ground == ground
            && present(old.join)
        {
            if matches!(self.build_waits.get(&parent), Some(BuildWait::Off { join, body, node, at })
                if (*join, *body, *node, *at) == (old.join, old.body, old.ground, old.point))
            {
                let key = (old.join, old.ground, old.point);
                clearance
                    .rejected
                    .entry(key)
                    .or_insert_with(|| ClearanceRejection {
                        ground_version,
                        body_blocked: c.body(old.body).is_some_and(|body| {
                            body_blocks(old.body, body.pose.position, old.point)
                        }),
                        tried_again: false,
                    });
            } else if (walks.contains(&(parent, old.body))
                || b.retrying_place(parent, old.body, old.point))
                && let Some(i) = free
                    .iter()
                    .position(|m| (m.body, m.intent) == (old.body, old.join) && eligible(m))
            {
                let place = (ground, old.point, old.face);
                free.swap(0, i);
                clearance.walk = Some(old);
                return Ok(Some(place));
            }
        }
        if free.is_empty() {
            return Ok(None);
        }
        // A routed turn or changing support has no single translating approach to predict.
        if !carry.way.is_empty()
            || carry.ground != ground
            || hands.len() < 2
            || matches!(path,ClearancePath::Travel(leader,_,_) if hands[0].body != leader)
        {
            return Ok(None);
        }
        let position = |id| {
            let q = c.body(id)?;
            (q.pose.frame.node == ground && q.pose.frame.slot.is_none()).then_some(q.pose.position)
        };
        let Some(crew) = hands
            .iter()
            .map(|m| Some((m.body, position(m.body)?)))
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        let front = crew[0].1;
        let back = crew[1].1;
        let delta = match path {
            ClearancePath::Travel(_, _, goal) => {
                goal.minus(front).map_err(|_| invalid_station())?
            }
            ClearancePath::Passage(w) if crew.contains(&(w.body, w.from)) => Vec3::ZERO,
            ClearancePath::Passage(_) | ClearancePath::Continue => return Ok(None),
        };
        if delta.y != 0 || (passage.is_none() && delta == Vec3::ZERO) {
            return Ok(None);
        }
        let (centre, face) = carry.node_at(front, back)?;
        let goal_centre = centre.plus(delta).map_err(|_| invalid_station())?;
        let samples = carry.step_samples(now, (goal_centre, face))?;
        let from = samples[0];
        let translated = |id, feet| {
            carry_room::walk_clearance(tree, c, carry, samples, &crew, delta, (id, feet))
        };
        let current = |id, feet| {
            carry_room::walk_clearance(tree, c, carry, [from; 2], &crew, Vec3::ZERO, (id, feet))
        };
        let mut waiting = None;
        for i in 0..free.len() {
            let m = free[i];
            if !eligible(m) {
                continue;
            }
            let Some(body) = c.body(m.body).filter(|q| {
                q.linear == Vec3::ZERO
                    && b.moving(m.body).is_none()
                    && c.input(m.body).is_some_and(|input| {
                        input.velocity == Vec3::ZERO
                            && input.stance == sim::controller::Stance::Stand
                    })
            }) else {
                continue;
            };
            let Some(at) = position(m.body) else { continue };
            let Some(build) = c.build(m.body) else {
                continue;
            };
            // A worker waiting through the ensuing Put also leaves room for the
            // crew to approach its holds and retreat after release.
            let room_to_fit = |point| {
                crew.iter().all(|&(id, feet)| {
                    feet.plus(delta).is_ok_and(|end| {
                        c.build(id).is_some_and(|carrier| {
                            apart(end, point)
                                >= crate::assembly::PUT_REACH
                                    + build.size.apart_mm(carrier.size) * 1000
                        })
                    })
                })
            };
            let rejected = clearance
                .rejected
                .keys()
                .any(|(join, node, _)| (*join, *node) == (m.intent, ground));
            // After a displaced grant, clearing the translation alone may still
            // leave the worker in the way of the final fit.
            let clears_passage = |point| {
                passage.is_none_or(|w| {
                    let apart = crate::assembly::passing_room(
                        class_radius(c, w.body),
                        class_radius(c, m.body),
                    );
                    crate::assembly::pass_clear(w.from, w.to, point, apart)
                })
            };
            if passage.is_some() {
                if clears_passage(at) {
                    continue;
                }
            } else if translated(m.body, [at; 2]) != Some(false) && (!rejected || room_to_fit(at)) {
                continue;
            }
            // The very first search can already be boxed in.
            waiting.get_or_insert(m.body);
            let Some(surface) = b.town.surfaces_for(build.size).and_then(|m| m.get(&ground)) else {
                continue;
            };
            let retry_points: Vec<_> = clearance
                .retry_points(m.intent, ground, ground_version)
                .collect();
            let search = (1..=sim::spots::RINGS).flat_map(|ring| {
                let d = ring * sim::spots::PITCH;
                [(d, 0), (-d, 0), (0, d), (0, -d)]
            });
            let candidates = search.filter_map(|(dx, dz)| at.plus(Vec3::new(dx, 0, dz)).ok());
            for point in candidates.chain(retry_points) {
                check_delta(at, point)?;
                let at_capacity = clearance.full(m.intent, ground);
                let rejection = clearance.rejected.get_mut(&(m.intent, ground, point));
                if at_capacity && rejection.is_none() {
                    continue;
                }
                if rejection
                    .as_ref()
                    .is_some_and(|r| !r.can_retry(ground_version))
                {
                    continue;
                }
                if !clears_passage(point)
                    || !room_to_fit(point)
                    || translated(m.body, [point; 2]) != Some(true)
                    || current(m.body, [at, point]) != Some(true)
                    || surface.check_level_chord(body, point).is_err()
                    || body_blocks(m.body, at, point)
                {
                    continue;
                }
                if let Some(rejection) = rejection {
                    rejection.tried_again = true;
                }
                let face = sim::controller::facing_toward(at, point).unwrap_or(Quat::IDENTITY);
                clearance.walk = Some(ClearanceWalk {
                    body: m.body,
                    join: m.intent,
                    ground,
                    point,
                    face,
                });
                free.swap(i, 0);
                return Ok(Some((ground, point, face)));
            }
        }
        if let Some(body) = waiting {
            return Err(refusal("member.clearance-waiting", show(body)));
        }
        Ok(None)
    }

    /// Prepare on a disposable tree. Until start succeeds there are no claims, and on
    /// refusal neither a partial crew nor its proposal can be seen by the next build.
    fn start_work(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        kind: &Name,
        (parent, ground, plan, slot, part): (Id, Id, Id, u64, Id),
        hands: &[&Member],
        now: Micros,
    ) -> R<()> {
        use sim::activity::carry::{F_GOAL, F_LOAD};
        let revision = self
            .kinds
            .iter()
            .find(|k| &k.name == kind)
            .ok_or_else(|| refusal("activity-kind-unknown", kind.as_str()))?
            .revision;
        let ask = |m: &Member| Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        for a in self.activities.ids() {
            if member_parent(tree, a).is_some()
                && (named_load(tree, a) == Some(part) || goal_of(tree, a) == Some((plan, slot)))
            {
                return Err(refusal("member.part-assigned", show(part)));
            }
        }
        let first = ask(hands[0]);
        let mut tr = tree.frozen();
        let start = self.activities.stream.len();
        self.activities.next = tr.next();
        let child = self
            .activities
            .propose(&mut tr, &mut self.mint, first, kind, ground)?;
        let result = (|| {
            let mark = self.activities.stream.len();
            let fields = vec![
                (F_MEMBER_ACTIVITY, parent.to_value()),
                (
                    F_GOAL,
                    Value::Array(vec![plan.to_value(), Value::Uint(slot)]),
                ),
                (F_LOAD, Value::Array(vec![part.to_value()])),
            ];
            self.set_goal(&mut tr, now, child, fields)?;
            for e in &mut self.activities.stream[mark..] {
                e.envelope.cause = Cause::Intent(first.intent);
                e.envelope.actor = Actor::Soul(first.soul);
            }
            let any = Name::new(replica::activity::ANY).expect("any role");
            let e = &mut self.activities;
            let mint = &mut self.mint;
            for m in hands {
                e.join(&mut tr, mint, c, ask(m), m.body, child, &any, revision)?;
            }
            self.activities.start(&mut tr, c, first, child)
        })();
        if let Err(r) = result {
            self.activities.forgotten(child);
            self.activities.stream.truncate(start);
            self.activities.next = tree.next();
            return Err(r);
        }
        *tree = tr;
        self.goals.insert(child, false);
        self.collect(None);
        Ok(())
    }

    /// The ordinary placement pass advances roles. A build only learns that a walk ended off its place.
    pub(crate) fn build_places_taken(
        &mut self,
        live: &Tree,
        places: &[Place],
        joins: &BTreeMap<(Id, Id), Id>,
        taken: &mut crate::bodies::Taken,
        now: Micros,
    ) {
        if places.is_empty() {
            return;
        }
        // #9201: a step clear ends with its walk, on its point or off it; it is no place of the build's work.
        for key in taken.placed.iter().chain(&taken.off) {
            if self
                .step_clears
                .get(&key.1)
                .is_some_and(|s| s.build == key.0)
            {
                self.step_clears.remove(&key.1);
            }
        }
        let stepping = |key: &(Id, Id)| {
            places.iter().any(|p| (p.0, p.1) == *key)
                && !self
                    .activities
                    .members(key.0)
                    .is_some_and(|ms| ms.iter().any(|m| m.body == key.1))
        };
        taken.placed.retain(|key| !stepping(key));
        taken.off.retain(|key| !stepping(key));
        let owns = |&(a, b): &(Id, Id)| places.iter().find(|p| p.0 == a && p.1 == b);
        taken.placed.retain(|key| owns(key).is_none());
        taken.off.retain(|key| {
            let Some(&(_, _, _, node, at, _)) = owns(key) else {
                return true;
            };
            // #9230: a place of a build, not of one of its crews, is noted as one this member could not walk to. With no
            // crew at work it is a place to take a part up from, which another member may reach: the build says it only
            // once nobody does.
            let mut said = true;
            if let Ok(tree) = self.member_tree(live)
                && member_parent(&tree, key.0).is_none()
            {
                let marks = self.unreached.entry(key.0).or_default();
                marks.retain(|u| !u.is(joins[key], node, at));
                marks.push(Unreached {
                    join: joins[key],
                    body: key.1,
                    node,
                    at,
                    near: None,
                    again: false,
                    by: None,
                });
                said = self.activities.ids().into_iter().any(|a| {
                    member_parent(&tree, a) == Some(key.0)
                        && (goal_of(&tree, a).is_some() || self.carries.contains_key(&a))
                });
            }
            if said && let Ok(mut tree) = self.member_tree(live) {
                self.build_wait(
                    &mut tree,
                    key.0,
                    Some(BuildWait::Off {
                        join: joins[key],
                        body: key.1,
                        node,
                        at,
                    }),
                    now,
                );
            }
            false
        });
    }

    /// #9230: what stood near each member that could not walk to a place of build `activity`, read once, and whether
    /// something there has moved since. The build's other members with nothing in hand are not among it: the build
    /// itself walks them, and their walks would have the same member asked again without end. A mark goes with its join, and once its member has walked elsewhere; not while
    /// a walk of the build is on, so that no crew is put together anew on its way.
    fn unreached_seen(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, members): (Id, &[Member]),
        walking: &BTreeSet<(Id, Id)>,
    ) {
        let Some(mut marks) = self.unreached.remove(&activity) else {
            return;
        };
        let c = &b.runner.controller;
        let at = |id: Id| c.body(id).map(|m| m.pose.position);
        let idle = !walking.iter().any(|w| w.0 == activity);
        marks.retain(|u| {
            members
                .iter()
                .any(|m| (m.intent, m.body) == (u.join, u.body))
        });
        for u in &mut marks {
            let version = b.town.versions.of(u.node);
            match &u.near {
                Some(near) => u.again |= idle && near.moved(version, at),
                None => {
                    let Some(feet) = at(u.body) else { continue };
                    let stood = c
                        .bodies()
                        .filter(|o| o.pose.frame.node == u.node && o.pose.frame.slot.is_none())
                        .filter(|o| {
                            o.id == u.body
                                || self.activities.holder(o.id).is_some()
                                || !members.iter().any(|m| m.body == o.id)
                        })
                        .map(|o| (o.id, o.pose.position))
                        .filter(|(_, p)| apart(*p, feet).min(apart(*p, u.at)) <= SHUT_NEAR)
                        .collect();
                    u.near = Some(Near { version, stood });
                    u.by = self.shuts_in(tree, c, u, feet);
                }
            }
        }
        marks.retain(|u| {
            !idle
                || u.near.as_ref().is_none_or(|n| {
                    let was = n.stood.iter().find(|(id, _)| *id == u.body);
                    was.zip(at(u.body))
                        .is_none_or(|((_, was), p)| apart(p, *was) <= crate::bodies::ON_PLACE)
                })
        });
        if !marks.is_empty() {
            self.unreached.insert(activity, marks);
        }
    }

    /// What `u`'s member, standing at `feet`, meets first on the straight way to its place: a thing on that ground, else
    /// a body, as the public is told of it.
    fn shuts_in(&self, tree: &Tree, c: &Controller, u: &Unreached, feet: Vec3) -> Option<Id> {
        const STEP: i64 = 250_000;
        let others: Vec<(Id, [i64; 2])> = c
            .bodies()
            .filter(|o| {
                o.id != u.body && o.pose.frame.node == u.node && o.pose.frame.slot.is_none()
            })
            .map(|o| {
                let p = o.pose.position;
                (shown_as(tree, Some(&self.closed), o.id), [p.x, p.z])
            })
            .collect();
        let far = apart(feet, u.at);
        (0..far / STEP + 1).find_map(|k| {
            let part = |a: i64, b: i64| {
                a + (i128::from(b - a) * i128::from(k * STEP) / i128::from(far.max(1))) as i64
            };
            let p = Vec3::new(part(feet.x, u.at.x), feet.y, part(feet.z, u.at.z));
            in_the_way(tree, u.node, u.body, p, u.at, &others)
        })
    }

    /// Whether the member of `join` that could not walk to `at` may be asked again (#9230).
    fn asked_again(&self, activity: Id, join: Id, node: Id, at: Vec3) -> bool {
        self.unreached
            .get(&activity)
            .is_some_and(|marks| marks.iter().any(|u| u.is(join, node, at) && u.again))
    }

    /// How `work`, its places taken by `order` one by one, stands to the walks of build `activity` that failed.
    fn reach_of(&self, activity: Id, order: &[&Member], work: &R<Work>) -> Reach {
        let (Some(marks), Ok((_, places))) = (self.unreached.get(&activity), work) else {
            return Reach::Open;
        };
        order
            .iter()
            .zip(places)
            .filter_map(|(m, (node, at, _))| marks.iter().find(|u| u.is(m.intent, *node, *at)))
            .map(|u| if u.again { Reach::Again } else { Reach::Shut })
            .max()
            .unwrap_or(Reach::Open)
    }

    /// #9230: the work of build `activity` with its places given to other members than the first order gives them,
    /// because one could not walk to its place: the first arrangement nobody of whom is known to be shut out of its
    /// place, else the first in which each such member may be asked again. `free` is left in that order. With neither,
    /// the build's reason is the first order's, naming who cannot come where and what shuts it in. Beside work that
    /// goes on, what the build says meanwhile.
    fn other_hands<'a>(
        &self,
        (activity, first): (Id, Reach),
        free: &mut Vec<&'a Member>,
        work: R<Work>,
        ask: impl Fn(&Self, &[&'a Member]) -> R<Work>,
    ) -> (R<Work>, Option<Refusal>) {
        let marks = self.unreached.get(&activity).map_or(&[][..], Vec::as_slice);
        let who = work.as_ref().ok().and_then(|(_, places)| {
            free.iter()
                .zip(places)
                .find_map(|(m, (node, at, _))| marks.iter().find(|u| u.is(m.intent, *node, *at)))
        });
        let shut = |sent| who.map(|u| off_place(u.body, u.node, u.at, u.by, sent));
        let marked = |i: usize| marks.iter().any(|u| u.join == free[i].intent);
        let mut best = (first, free.clone(), work);
        for order in orders(free.len(), marked).into_iter().skip(1) {
            let order: Vec<&Member> = order.into_iter().map(|i| free[i]).collect();
            let Ok(work) = ask(self, &order) else {
                continue;
            };
            let work = Ok(work);
            let reach = self.reach_of(activity, &order, &work);
            if reach < best.0 {
                best = (reach, order, work);
            }
            if best.0 == Reach::Open {
                break;
            }
        }
        let (reach, order, work) = best;
        if reach == Reach::Shut
            && let Some(r) = shut(false)
        {
            return (Err(r), None);
        }
        *free = order;
        (work, shut(true))
    }

    /// A refused step of build `activity` as its wait (#8717): with what it was tested against, when one of the
    /// build's crews was given exactly this refusal with that fact ([`crate::assembly::Assembly::tested`]).
    fn refused_wait(&self, tree: &Tree, activity: Id, r: Refusal) -> BuildWait {
        let tested = self.asm.as_ref().and_then(|asm| {
            self.activities
                .ids()
                .into_iter()
                .filter(|&a| a == activity || member_parent(tree, a) == Some(activity))
                .find_map(|a| asm.tested(a, &r))
                .or_else(|| asm.skipped_fact(&r))
        });
        BuildWait::Refused(r, tested)
    }

    /// Whether what build `activity` says it waits for is a body in the arc of its part on its way (#8500). A place
    /// passed over for such a body has the same reason, and that one stands: only its own pass takes it back.
    fn waits_for_arc(&self, activity: Id) -> bool {
        matches!(self.build_waits.get(&activity),
            Some(BuildWait::Refused(r, _)) if r.name == super::raise::ARC_BLOCKED_REFUSAL
                && self.asm.as_ref().is_none_or(|asm| asm.skipped_fact(r).is_none()))
    }

    fn build_wait(&mut self, tree: &mut Tree, activity: Id, next: Option<BuildWait>, now: Micros) {
        // #9230: while a holder that asked to leave has nobody to take its hold, that is the build's reason whenever
        // it has no other.
        let next = next.or_else(|| {
            self.holders_wanted
                .get(&activity)
                .map(|r| BuildWait::Refused(r.clone(), None))
        });
        // A wait written before a restart is on the node and not in memory (#8717): work that goes on empties it.
        let kept = || {
            let node = tree.handle(activity).and_then(|h| tree.node(h));
            node.and_then(|n| n.fields().get(&sim::activity::F_MEMBER_WAIT))
                .is_some_and(|v| !matches!(v, Value::Map(m) if m.is_empty()))
        };
        if self.build_waits.get(&activity) == next.as_ref() && (next.is_some() || !kept()) {
            return;
        }
        let (reason, tested) = match &next {
            Some(BuildWait::Refused(r, tested)) => (r.clone(), *tested),
            Some(BuildWait::Held(_, _, r)) => (r.clone(), None),
            Some(BuildWait::Off { body, node, at, .. }) => {
                (off_place(*body, *node, *at, None, false), None)
            }
            None => (refusal("", ""), None),
        };
        self.activities.next = tree.next();
        if self
            .activities
            .member_wait(tree, activity, now, &reason, tested, true)
            .is_ok()
        {
            if let Some(wait) = next {
                self.build_waits.insert(activity, wait);
            } else {
                self.build_waits.remove(&activity);
            }
            self.collect(None);
        }
    }

    /// A joined worker has already received the join receipt. Publish late
    /// physical refusals on the worker's current construction scope.
    pub(crate) fn member_refused(
        &mut self,
        live: &Tree,
        id: Id,
        r: &Refusal,
        now: Micros,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
    ) {
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let work = self.activities.memberships().find_map(|(a, _, ms)| {
            let m = ms.first()?;
            if m.intent != id || self.follower_join(&tree, m.body, m.soul) != Some((a, id)) {
                return None;
            }
            Some((a, member_parent(&tree, a)?))
        });
        if let Some((crew, parent)) = work {
            // #8717: a crew that still holds its part (its carry is not kept while the part is on its way in) had its
            // put turned back.
            if let Some(asm) = self.asm.as_mut()
                && asm.held.contains_key(&crew)
            {
                asm.turned_back(crew, now, r.clone(), body_at);
            }
            let wait = self.refused_wait(&tree, parent, r.clone());
            self.build_wait(&mut tree, parent, Some(wait), now);
        }
    }

    /// Pick stock for the first ready place that can be served. Within that place prefer the nearest
    /// loose admitted part on the members' ground that nobody else stands over (#8143): one a body stands
    /// over cannot be lifted now, so the next is taken, and with no other the place waits, naming the body. One
    /// somebody stands on, on a floor it holds, is taken when there is no other: they are walked off it, or named
    /// ([`Engine::member_stock_clearance`]).
    /// Re-read the plan and the stock on every pass.
    fn build_stations(
        &self,
        tree: &Tree,
        (c, now): (&Controller, Micros),
        plan: Id,
        kind: &Name,
        members: &[Member],
        free: &[&Member],
    ) -> R<Work> {
        let missing = || refusal("member.crew-missing", "waiting for the required members");
        let roles = &self
            .kinds
            .iter()
            .find(|k| &k.name == kind)
            .ok_or_else(missing)?
            .roles;
        // A standing holder still fills their parent role. Only the unoccupied
        // workers may join the fresh child, whose roles are checked at start_work.
        if roles
            .iter()
            .any(|r| members.iter().filter(|m| m.role == r.name).count() < r.least)
        {
            return Err(missing());
        }
        let (ground, origin) = stands(c, free.first().ok_or_else(missing)?.body)?;
        let Some(gh) = tree.handle(ground) else {
            return Err(missing());
        };
        let Some(parent) = tree.handle(plan).and_then(|h| tree.node(h)) else {
            return Err(missing());
        };
        if parent.parent() != Some(ground) {
            return Err(refusal(
                "member.ground",
                "members and plan need the same ground",
            ));
        }
        let asm = self
            .asm
            .as_ref()
            .ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let ready = asm
            .structure()
            .waits(tree, plan)
            .ok_or_else(|| refusal("member.plan-unread", show(plan)))?;
        let claims: BTreeSet<_> = self
            .activities
            .ids()
            .into_iter()
            .filter(|&a| member_parent(tree, a).is_some())
            .filter_map(|a| named_load(tree, a))
            .collect();
        // Who stands where each loose part would rise from where it lies, asked once a pass for the parts that come to
        // be chosen: the check its lift is held by, over the bodies near it. Those that are to lift it leave, and one
        // walking goes by. A member with nothing in hand counts as anybody does, but for one on a floor the part itself
        // holds (true): it is walked off, and anybody else there named, once a crew has the part (#8774).
        let in_way = |part: Id, pose: (Vec3, Quat), load: &Load| -> Option<(Id, bool)> {
            let from = load.lying(pose).ok()?;
            let up = (
                Vec3::new(from.0.x, origin.y + load.carried, from.0.z),
                from.1,
            );
            let lifters = free.get(..load.crew as usize).unwrap_or(free);
            let near: Vec<Id> = lift_room::near_rise(tree, c, ground, load, from.0)
                .into_iter()
                .filter(|id| {
                    !lifters.iter().any(|m| m.body == *id)
                        && c.body(*id).is_some_and(|b| b.linear == Vec3::ZERO)
                })
                .collect();
            if near.is_empty() {
                return None;
            }
            let on_it = |id: &Id| {
                let feet = stands(c, *id).ok().map(|(node, at)| (*id, node, at));
                sim::ground::scene::on_floor_of(tree, part, feet.into_iter()).is_some()
            };
            let (on, near): (Vec<Id>, Vec<Id>) = near.into_iter().partition(on_it);
            let points = self.slot_points();
            let places_at =
                carry_room::places_of(tree, c, near.iter().copied(), Some(&*points), now);
            lift_room::body_in_rise(
                tree,
                c,
                ground,
                load,
                [from, up],
                &places_at,
                near.into_iter(),
            )
            .ok()?
            .map(|who| (who, false))
            .or_else(|| Some((*on.first()?, true)))
        };
        let mut over: BTreeMap<Id, Option<(Id, bool)>> = BTreeMap::new();
        Self::select_candidate(&ready, |slot| {
            // #8717 part 1b: a place passed over is not served; its reason is the build's when no other place is.
            if let Some(said) = asm.skipped(plan, slot) {
                return Err(said.refusal.clone());
            }
            let allowed = self
                .rules
                .kinds
                .get(parent.kind().as_str())
                .and_then(|k| k.slots.get(&slot))
                .ok_or_else(|| refusal("slot.unknown", slot.to_string()))?;
            let mut absent = refusal("member.part-missing", format!("place {slot}"));
            let mut stock: Vec<_> = tree
                .children(gh)
                .unwrap_or(&[])
                .iter()
                .filter_map(|h| {
                    let n = tree.node(*h)?;
                    let k = plain(n.kind().as_str());
                    if n.slot().is_some() || !allowed.contains(k) || claims.contains(&n.id()) {
                        return None;
                    }
                    let load = self.loads.get(k)?;
                    if free
                        .iter()
                        .take(load.crew as usize)
                        .any(|h| private(tree, plan, n.id(), h.soul))
                    {
                        absent = refusal("object.private", "");
                        return None;
                    }
                    let pos = n.place()?.position;
                    let distance = (i128::from(origin.x) - i128::from(pos.x))
                        .unsigned_abs()
                        .pow(2)
                        .saturating_add(
                            (i128::from(origin.z) - i128::from(pos.z))
                                .unsigned_abs()
                                .pow(2),
                        );
                    // After a lay the carry's ordinary goal is over. Prefer stock already
                    // admitted for this raise over a second pickup.
                    let ready = self
                        .raise_here(tree, ground, (plan, slot), n.id(), origin)
                        .is_ok_and(|v| v.is_some());
                    Some(((!ready, distance), n.id(), *h, load))
                })
                .collect();
            stock.sort_unstable_by_key(|(d, id, _, _)| (*d, *id));
            let (mut picked, mut stood_on, mut blocked) = (None, None, None);
            for one in stock {
                let ((carried, _), part, h, load) = one;
                let who = tree
                    .node(h)
                    .and_then(|n| n.place())
                    .filter(|_| carried)
                    .and_then(|p| {
                        *over
                            .entry(part)
                            .or_insert_with(|| in_way(part, (p.position, p.orientation), load))
                    });
                match who {
                    None => {
                        picked = Some(one);
                        break;
                    }
                    Some((_, true)) => {
                        stood_on.get_or_insert(one);
                    }
                    Some((who, false)) => {
                        blocked.get_or_insert_with(|| part_blocked(tree, &self.closed, who, part));
                    }
                }
            }
            let picked = picked.or(stood_on);
            let (_, part, h, load) = picked.ok_or(blocked.unwrap_or(absent))?;
            let hands = free.get(..load.crew as usize).ok_or_else(missing)?;
            asm.goal_admits(tree, &self.rules, plan, slot, Some(part))?;
            let n = tree
                .node(h)
                .ok_or_else(|| refusal("part-nowhere", show(part)))?;
            let pose = n
                .place()
                .ok_or_else(|| refusal("part-nowhere", show(part)))?;
            let k = plain(n.kind().as_str());
            let grips = self.grips.get(k).map_or(&[][..], Vec::as_slice);
            let bodies: Vec<_> = hands
                .iter()
                .map(|m| (m.body, body_class(c, m.body)))
                .collect();
            let center = pose
                .orientation
                .rotate(load.middle)
                .and_then(|v| pose.position.plus(v))
                .map_err(|_| invalid_station())?;
            let stations = stations(
                load,
                grips,
                (pose.position, pose.orientation),
                &self.entries,
                n.kind(),
                &bodies,
                |across, ends| {
                    let ph = tree.handle(plan)?;
                    let turn = asm
                        .seating_turn(
                            n.kind().as_str(),
                            parent.kind().as_str(),
                            Some(slot),
                            pose.orientation,
                            parent.place()?.orientation,
                        )
                        .ok()?;
                    let at = sim::ground::scene::slot_point(tree, ph, slot)?;
                    let center = at.plus(turn.rotate(load.middle).ok()?).ok()?;
                    let axis = load.lies_along(turn).ok()??;
                    if center.y.checked_sub(load.half.y)? >= sim::ground::BODY_HIGH * 1000
                        || center.y.checked_add(load.half.y)? <= sim::ground::BODY_LOW * 1000
                    {
                        return None;
                    }
                    let solids = sim::ground::scene::solids_under(tree, ph, ph).ok()?;
                    let preferred =
                        open_side(center, axis, load.half_length, across, ends, &solids);
                    let classes = [bodies[0].1, bodies[1].1];
                    if classes.iter().all(|s| s.reach_more_mm() == 0) {
                        return preferred;
                    }
                    let Some(contacts) = end_contacts(load) else {
                        return preferred;
                    };
                    let Ok(world) = sim::ground::scene::xform_to(tree, ph, gh) else {
                        return preferred;
                    };
                    let to = replica::pose::Frame {
                        node: plan,
                        slot: Some(slot),
                    };
                    let clear = |i: usize, side: i64| {
                        let [dx, dz] = Load::stand_at([0, 0], axis, [ends[1 - i], side]);
                        let Ok(p) = Vec3::new(center.x, 0, center.z).plus(Vec3::new(dx, 0, dz))
                        else {
                            return false;
                        };
                        if check_delta(center, p).is_err() {
                            return false;
                        }
                        let radius = classes[i].radius_mm();
                        if sim::ground::scene::cut_at(
                            tree,
                            plan,
                            part,
                            to,
                            Vec3::ZERO,
                            turn,
                            radius,
                            p,
                        )
                        .unwrap_or(true)
                            || solids.iter().any(|s| {
                                s.y1 > sim::ground::BODY_LOW * 1000
                                    && s.y0 < sim::ground::BODY_HIGH * 1000
                                    && sim::ground::cut_round(&s.ring, [p.x, p.z], radius)
                            })
                        {
                            return false;
                        }
                        let Ok(at) = world.point(p) else {
                            return false;
                        };
                        members
                            .iter()
                            .filter(|m| self.activities.holder(m.body).is_some())
                            .all(|m| {
                                stands(c, m.body).is_ok_and(|(g, feet)| {
                                    g != ground
                                        || (check_delta(feet, at).is_ok()
                                            && apart(feet, at)
                                                >= classes[i].apart_mm(body_class(c, m.body))
                                                    * 1000)
                                })
                            })
                    };
                    working_side(contacts, ends, classes, across, preferred, clear)
                },
            )?;
            let stations = match self.raise_here(tree, ground, (plan, slot), part, origin)? {
                Some(geo) => {
                    raise::check_sides(&bodies)?;
                    vec![
                        geo.lifter_for(geo.spec.height, bodies[0].1),
                        geo.footer_for(bodies[1].1),
                    ]
                }
                None => stations,
            };
            let places = hands
                .iter()
                .zip(stations)
                .map(|(m, point)| {
                    let (floor, feet) = stands(c, m.body)?;
                    if floor != ground {
                        return Err(missing());
                    }
                    check_delta(feet, point)?;
                    check_delta(center, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    Ok((ground, point, face))
                })
                .collect::<R<_>>()?;
            Ok((Some((part, slot)), places))
        })
    }

    /// A rejected candidate does not hide a later supported placement. Keep the first refusal if none work.
    fn select_candidate(
        ready: &BTreeMap<u64, Vec<u64>>,
        mut consider: impl FnMut(u64) -> R<Work>,
    ) -> R<Work> {
        let mut waiting = None;
        for (&slot, needs) in ready {
            if needs.is_empty() {
                match consider(slot) {
                    Ok(job) => return Ok(job),
                    Err(r) => {
                        waiting.get_or_insert(r);
                    }
                }
            }
        }
        match waiting {
            Some(r) => Err(r),
            None => match ready.first_key_value() {
                Some((slot, needs)) => Err(refusal(
                    "member.support-missing",
                    format!("place {slot} waits for {needs:?}"),
                )),
                None => Ok((None, vec![])),
            },
        }
    }
}

#[test]
fn placement_selection_rechecks_prerequisites_and_preserves_the_first_refusal() {
    let mut ready = BTreeMap::from([(1, vec![2]), (2, vec![]), (3, vec![])]);
    let none = |n: u64| Err(refusal("member.part-missing", n.to_string()));
    let first = |ready: &_| Engine::select_candidate(ready, none).unwrap_err().detail;
    assert_eq!(first(&ready), "2");
    let mut visits = Vec::new();
    let value = Engine::select_candidate(&ready, |n| {
        visits.push(n);
        if n == 3 { Ok((None, vec![])) } else { none(n) }
    });
    assert!(value.is_ok());
    assert_eq!(visits, [2, 3]);
    ready.get_mut(&1).unwrap().clear();
    assert_eq!(first(&ready), "1");
    assert_eq!(
        Engine::select_candidate(&BTreeMap::new(), none).unwrap(),
        (None, vec![])
    );
}

/// A construction walk ends on the native supported point, excluding the raw passage fallback.
pub fn arrived_at(
    c: &Controller,
    town: &mut sim::walk::town::Town,
    leader: Id,
    ground: Id,
    target: Vec3,
    goal: Option<Vec3>,
) -> bool {
    let Some(body) = c.body(leader) else {
        return false;
    };
    body.pose.frame.node == ground
        && body.pose.frame.slot.is_none()
        && !c.carried(leader)
        && body.linear == Vec3::ZERO
        && c.input(leader).is_some_and(|i| i.velocity == Vec3::ZERO)
        && town.passage_at(town.ground, target).is_none()
        && town
            .view_for(leader)
            .ok()
            .and_then(|v| v.level_under(body, target))
            .is_some_and(|(node, at)| {
                node == ground
                    && super::feet(body) == Some(at)
                    && (goal == Some(at) || goal == Some(target))
            })
}

pub(super) fn own_leave_row(e: &Effect) -> bool {
    use replica::effects::{Body, Change};
    let Body::Changes(c) = &e.body else {
        return false;
    };
    matches!(e.envelope.cause, Cause::Intent(_))
        && c.len() == 1
        && matches!(
            c[0].change,
            Change::Set {
                field: F_PARKED_LEAVES,
                ..
            }
        )
}

fn clearance_hands_free(
    tree: &Tree,
    rules: &Rules,
    body: Id,
    claims: &replica::bodies::Body,
) -> bool {
    use sim::slots::hands::{free_hands, hands};
    let slots = hands(claims.family());
    slots
        .iter()
        .all(|hand| claims.holder(&hand.resource).is_none())
        && free_hands(tree, rules, body, &slots).len() == slots.len()
}

fn private(tree: &Tree, plan: Id, part: Id, soul: Id) -> bool {
    [plan, part]
        .into_iter()
        .any(|id| replica::who_may::private_to(tree, id, soul).is_some())
}

fn same_join(p: &Member, m: &Member) -> bool {
    (p.soul, p.body, p.intent) == (m.soul, m.body, m.intent)
}

pub(crate) fn member_parent(tree: &Tree, child: Id) -> Option<Id> {
    read_id(
        tree.node(tree.handle(child)?)?
            .fields()
            .get(&F_MEMBER_ACTIVITY)?,
    )
    .ok()
}

fn invalid_station() -> Refusal {
    refusal(
        "member.stance-invalid",
        "a working place or its displacement is not representable",
    )
}

/// `who` stands where `part` would be lifted from: named as it may be shown ([`super::shown_as`], never a body in a
/// closed container), and only when everyone may see it.
fn part_blocked(tree: &Tree, closed: &BTreeSet<String>, who: Id, part: Id) -> Refusal {
    let who = shown_as(tree, Some(closed), who);
    let seen = tree
        .handle(who)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone);
    let who = if seen { show(who) } else { "a body".into() };
    let part = show(part);
    refusal(
        "member.part-blocked",
        format!(
            "{who} stands where {part} would be lifted from. Next, {who} moves away, or another such part is brought."
        ),
    )
}

fn check_delta(from: Vec3, to: Vec3) -> R<()> {
    // Map cells are signed 32-bit indices. Leave room for the entire spot search and mm rounding.
    let limit = i64::from(i32::MAX) * sim::ground::SQUARE * 1000
        - sim::spots::PITCH * sim::spots::RINGS
        - 500;
    if [to.x, to.z].iter().any(|v| v.unsigned_abs() > limit as u64) {
        return Err(invalid_station());
    }
    let x = from.x.checked_sub(to.x).ok_or_else(invalid_station)?;
    let z = from.z.checked_sub(to.z).ok_or_else(invalid_station)?;
    i128::from(x)
        .pow(2)
        .checked_add(i128::from(z).pow(2))
        .ok_or_else(invalid_station)?;
    Ok(())
}

fn station_distance(entry: Option<&Json>, field: &str) -> R<Option<i64>> {
    let Some(f) = entry
        .and_then(|e| e.get("state"))
        .and_then(|s| s.get(field))
    else {
        return Ok(None);
    };
    let bad = || {
        refusal(
            "member.stance-invalid",
            format!("{field} needs a representable integer default in mm"),
        )
    };
    if f.get("type").and_then(Json::str) != Some("int")
        || f.get("unit").and_then(Json::str) != Some("mm")
    {
        return Err(bad());
    }
    let Some(Json::Int(n)) = f.get("default") else {
        return Err(bad());
    };
    let d = i64::try_from(*n)
        .ok()
        .and_then(|n| n.checked_mul(1000))
        .ok_or_else(bad)?;
    Ok(Some(d))
}

/// Prefer the open side of a low slot when the opposite working strip ends at
/// solids in both directions and has less than a body's width to step away.
/// A preference only. The ordinary walks, grip checks and landing guard still decide.
fn open_side(
    center: Vec3,
    axis: [i64; 2],
    half: i64,
    across: i64,
    ends: [i64; 2],
    solids: &[sim::ground::scene::Solid],
) -> Option<i64> {
    use sim::ground::{BODY_HIGH, BODY_LOW, HUMAN_RADIUS, cut_round};
    let blocked = |along, side| {
        let a = Load::stand_at([0, 0], axis, [along, 0]);
        let b = Load::stand_at([0, 0], axis, [0, side]);
        let Ok(point) = center
            .plus(Vec3::new(a[0], 0, a[1]))
            .and_then(|v| v.plus(Vec3::new(b[0], 0, b[1])))
        else {
            return true;
        };
        if check_delta(center, point).is_err() {
            return true;
        }
        solids.iter().any(|s| {
            s.y1 > BODY_LOW * 1000
                && s.y0 < BODY_HIGH * 1000
                && cut_round(&s.ring, [point.x, point.z], HUMAN_RADIUS)
        })
    };
    for side in [across, -across] {
        let beyond = side.checked_add(side.signum() * 2 * HUMAN_RADIUS * 1000)?;
        if blocked(-half, side)
            && blocked(half, side)
            && blocked(0, beyond)
            && !blocked(-half, -side)
            && !blocked(half, -side)
            && !blocked(0, -beyond)
            && ends.into_iter().all(|along| !blocked(along, -side))
        {
            return Some(-side);
        }
    }
    None
}

/// The auxiliary reach estimate must not evaluate a hand beyond representable
/// bounds. Within half the integer range both offsets and their sum fit.
fn end_contacts(load: &Load) -> Option<[i64; 2]> {
    if !(0..=i64::MAX / 2).contains(&load.half_length)
        || load
            .grips
            .iter()
            .any(|g| g.unsigned_abs() > load.half_length as u64)
    {
        return None;
    }
    Some(load.grips.map(|g| load.hold_along(g)))
}

/// Keep the authored pair when both workers fit beside the seated part.
/// A larger pair can stand together on a free side, leaving the extra room
/// their classes need up to the limiting grip's reach. This
/// only chooses the pickup. Every carry and fit still checks the actual poses.
fn working_side(
    grips: [i64; 2],
    ends: [i64; 2],
    classes: [replica::kinds::sizes::Size; 2],
    across: i64,
    preferred: Option<i64>,
    clear: impl Fn(usize, i64) -> bool,
) -> Option<i64> {
    let extra = classes.into_iter().map(|s| s.reach_more_mm()).max()? * 1000;
    let along = ends[0].abs_diff(grips[0]).max(ends[1].abs_diff(grips[1]));
    let reach = sim::activity::carry::GRIP_REACH as u64;
    if extra == 0
        || along >= reach
        || across.unsigned_abs() > reach
        || ends[1].abs_diff(ends[0]) < classes[0].room_mm(classes[1]) as u64 * 1000
        || (clear(0, preferred.unwrap_or(across)) && clear(1, preferred.unwrap_or(-across)))
    {
        return preferred;
    }
    let limit = (reach * reach - along * along).isqrt() as i64;
    let width = limit.min(across.abs().saturating_add(extra));
    if width < across.abs() {
        return preferred;
    }
    let side = width * preferred.unwrap_or(across).signum();
    [side, -side]
        .into_iter()
        .find(|&s| clear(0, s) && clear(1, s))
        .or(preferred)
}

/// What a load's entry says of where its crew stands (its `crew` section, #9006): none when it says nothing, refused
/// `member.stance-invalid` when it does not read. The world's build reads it as a Soul's client does (#9070): its
/// carriers as far along the part; across its line they differ by design (see [`stations`]).
fn crew_of(entry: Option<&Json>) -> R<Option<replica::kinds::crew::Crew>> {
    entry
        .map(replica::kinds::crew::Crew::read)
        .transpose()
        .map(Option::flatten)
        .map_err(|e| refusal("member.stance-invalid", e))
}

/// End stations follow the lying load's own axis: its back and front carriers as far along it as its entry's
/// `crew.carry_mm` says (along its own long axis from its middle, as a Soul's client reads it), each `crew.put_off_mm`
/// off its line on opposite sides, the front on its left (else across as `carry_mm` says), unless one side of the place
/// it goes into is open ([`open_side`]); with no `carry_mm`, [`Load::places`] on its line. Across the line this differs
/// from a client by design: a client stands them on it while the part is not seated. The build keeps a carry's places
/// from its take to its seating, so its carriers stand off the line as they will at the place (#9070). Standing
/// carriers approach the existing grips: a holder where `crew.hold_mm` says, else [`grips::stance_for`].
fn stations(
    load: &Load,
    grips: &[Grip],
    (origin, turn): (Vec3, Quat),
    entries: &Json,
    kind: &Name,
    bodies: &[(Id, replica::kinds::sizes::Size)],
    same_side: impl FnOnce(i64, [i64; 2]) -> Option<i64>,
) -> R<Vec<Vec3>> {
    if bodies.len() < 2 || bodies.len() > load.most() {
        return Err(refusal("crew.size", "the load needs a grip per carrier"));
    }
    let entry = entries.get(plain(kind.as_str()));
    station_distance(entry, "member_raise_foot_mm")?;
    let crew = crew_of(entry)?;
    let um = |mm: i64| mm.checked_mul(1000).ok_or_else(invalid_station);
    let world = |p| {
        turn.rotate(p)
            .and_then(|v| origin.plus(v))
            .map_err(|_| invalid_station())
    };
    let sides: Vec<_> = bodies[2..]
        .iter()
        .map(|&(id, _)| id)
        .zip(load.side_places())
        .collect();
    if let Some(axis) = load.lies_along(turn)? {
        let center = world(load.middle)?;
        let off = crew
            .as_ref()
            .and_then(|c| c.put_off_mm)
            .map(um)
            .transpose()?;
        // A place in the load's own frame as the carry has it (#9070): along its own long axis from its middle, its +
        // end ahead (the client's `p[axis] - middle`), and across it on the plan as the load is turned to be carried
        // (`Load::turn`: its length along +x, across +z; a load held the other way round turned back by a half turn).
        let round = load.turn.rotate(load.long).is_ok_and(|v| v.x < 0);
        let carried = |p: [i64; 3]| -> R<[i64; 2]> {
            let v = Vec3::new(um(p[0])?, um(p[1])?, um(p[2])?)
                .minus(load.middle)
                .and_then(|v| load.turn.rotate(v))
                .map_err(|_| invalid_station())?;
            Ok(if round { [-v.x, -v.z] } else { [v.x, v.z] })
        };
        let ([back, front], [back_x, front_x]) = match crew.as_ref().and_then(|c| c.carry_mm) {
            Some([b, f]) => {
                let ([b, bx], [f, fx]) = (carried(b)?, carried(f)?);
                ([b, f], [bx, fx])
            }
            None => (load.places(), [0, 0]),
        };
        let (front_x, back_x) = match off {
            Some(off) => (off, -off),
            None => (front_x, back_x),
        };
        let across = front_x;
        let side = if bodies.len() == 2
            && across != 0
            && back_x == -across
            && across.unsigned_abs() <= load.half_length as u64
        {
            same_side(across, [back, front])
        } else {
            None
        };
        return [
            [front, side.unwrap_or(front_x)],
            [back, side.unwrap_or(back_x)],
        ]
        .into_iter()
        .chain(sides.iter().map(|(_, p)| *p))
        .map(|[along, cross]| {
            let a = Load::stand_at([0, 0], axis, [along, 0]);
            let b = Load::stand_at([0, 0], axis, [0, cross]);
            Vec3::new(a[0], 0, a[1])
                .plus(Vec3::new(b[0], 0, b[1]))
                .and_then(|d| d.plus(Vec3::new(center.x, 0, center.z)))
                .map_err(|_| invalid_station())
        })
        .collect();
    }
    let holds = grips::assign(
        grips,
        load,
        (Vec3::ZERO, Quat::IDENTITY),
        bodies[0].0,
        bodies[1].0,
        &sides,
    )?;
    let missing = || refusal("member.grip-missing", "the part has no hold for a carrier");
    let ends = grips::standing(holds.get(..2).ok_or_else(missing)?, load.half);
    bodies
        .iter()
        .enumerate()
        .map(|(i, &(body, size))| {
            if i < 2 {
                let beyond = || {
                    refusal(
                        "part.grip-out-of-reach",
                        format!(
                            "{} cannot stand clear and reach this end. Next, take another place.",
                            show(body)
                        ),
                    )
                };
                // #9070: where the entry stands its holders, the one at its - end at `hold_mm`'s left, the other at its
                // right ([`grips::stance_said`], the rule the holding stance reads too, #9091). A part taken from the
                // ground is seated in nothing, so its holders stand on the side of its plane `hold_mm`'s z says.
                if let Some([left, right]) = crew.as_ref().and_then(|c| c.hold_mm) {
                    let p = if ends[i].hands[0].x < 0 { left } else { right };
                    let said = Vec3::new(um(p[0])?, 0, um(p[2])?);
                    let (point, _) =
                        grips::stance_said(&ends[i], size, said, said.z).ok_or_else(beyond)?;
                    return world(point);
                }
                let (point, _) = grips::stance_for(&ends[i], size).ok_or_else(beyond)?;
                return world(point);
            }
            let p = holds
                .iter()
                .find(|h| h.body == body)
                .ok_or_else(missing)?
                .middle();
            let off = sides[i - 2].1[1].signum() * sim::activity::carry::SIDE_REACH;
            world(Vec3::new(p.x, 0, p.z + off))
        })
        .collect()
}

#[cfg(test)]
mod station_tests {
    use super::*;
    use replica::rules::json::parse;

    #[test]
    fn joined_clearance_does_not_take_a_claimed_empty_hand() {
        use replica::bodies::{Body, Class, Family, Resource, SkillShape, Want};
        let name = |n: &str| Name::new(n).unwrap();
        let body = Id::new(Scope([7; 16]), 1).unwrap();
        let tree = Tree::start(body, name("test:body"));
        let rules = Rules::default();
        let hand = name("test:hand");
        let legs = name("test:legs");
        let mut claims = Body::new(Family {
            name: name("test:body"),
            resources: vec![
                Resource {
                    name: hand.clone(),
                    class: Class::Manipulator,
                    slot: Some(1),
                },
                Resource {
                    name: legs.clone(),
                    class: Class::Locomotion,
                    slot: None,
                },
            ],
        });
        let skill = |r| SkillShape {
            name: name("test:skill"),
            claims: vec![Want::Named(r)],
            blocks: vec![],
            cancelled_by: vec![],
        };
        assert!(clearance_hands_free(&tree, &rules, body, &claims));
        claims.start(1, &skill(legs)).unwrap();
        assert!(clearance_hands_free(&tree, &rules, body, &claims));
        claims.start(2, &skill(hand)).unwrap();
        assert!(sim::slots::hands::in_slot(&tree, body, 1).is_none());
        assert!(!clearance_hands_free(&tree, &rules, body, &claims));
        claims.end(2);
        assert!(clearance_hands_free(&tree, &rules, body, &claims));
    }

    #[test]
    fn joined_clearance_does_not_charge_a_replacement_for_failed_places() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let (join, ground, next) = (id(1), id(2), id(3));
        let mut c = JoinedClearance {
            child: id(4),
            walk: None,
            rejected: BTreeMap::new(),
        };
        for i in 0..sim::spots::RINGS {
            c.rejected.insert(
                (join, ground, Vec3::new(i, 0, 0)),
                ClearanceRejection {
                    ground_version: 4,
                    body_blocked: false,
                    tried_again: false,
                },
            );
        }
        assert!(c.full(join, ground));
        assert!(!c.full(next, ground));
        assert!(!c.full(join, id(5)));
        c.retain(ground, |j| j == next);
        assert!(c.rejected.is_empty());
        assert!(!c.full(next, ground));
    }

    #[test]
    fn joined_clearance_reopens_the_exact_rejected_point_once_under_the_same_join() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let join = id(2);
        let ground = id(1);
        let original = Vec3::new(66_020_000, 0, -26_950_000);
        let key = (join, ground, original);
        let mut clearance = JoinedClearance {
            child: id(4),
            walk: None,
            rejected: BTreeMap::from([(
                key,
                ClearanceRejection {
                    ground_version: 4,
                    body_blocked: false,
                    tried_again: false,
                },
            )]),
        };
        assert!(clearance.retry_points(join, ground, 4).next().is_none());
        assert!(clearance.retry_points(id(3), ground, 5).next().is_none());
        assert_eq!(
            clearance.retry_points(join, ground, 5).collect::<Vec<_>>(),
            [original]
        );
        clearance.rejected.get_mut(&key).unwrap().body_blocked = true;
        // The proposed recovery chord still has to pass the live body and terrain checks.
        assert_eq!(
            clearance.retry_points(join, ground, 4).collect::<Vec<_>>(),
            [original]
        );
        clearance.rejected.get_mut(&key).unwrap().tried_again = true;
        assert!(clearance.retry_points(join, ground, 6).next().is_none());
    }

    #[test]
    fn blocked_place_names_the_worker_what_shuts_it_in_and_what_it_waits_for() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let r = off_place(id(6), id(1), at, Some(id(9)), false);
        assert_eq!(r.name, "member.place-unreachable");
        assert_eq!(
            r.detail,
            "07:6 could not reach the working place at (67000, -26081) mm on 07:1, shut in by 07:9; next: it is asked again when something near it moves, or another Soul joins this build"
        );
        let sent = off_place(id(6), id(1), at, None, true).detail;
        assert!(!sent.contains("shut in") && sent.ends_with("another member is sent there"));
    }

    #[test]
    fn i9230_every_member_is_asked_for_every_place_the_unmarked_first() {
        assert_eq!(orders(1, |_| true), [[0]]);
        let four = orders(4, |i| i == 0 || i == 2);
        assert_eq!(four[..2], [vec![0, 1, 2, 3], vec![1, 3, 0, 2]]);
        for place in 0..4 {
            let who: BTreeSet<usize> = four.iter().map(|o| o[place]).collect();
            assert_eq!(
                who.len(),
                4,
                "each of the four stands once at place {place}"
            );
        }
    }

    #[test]
    fn i9230_a_shut_in_member_is_asked_again_only_when_something_near_it_moved() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let there = Vec3::new(1_000_000, 0, 0);
        let near = Near {
            version: 4,
            stood: vec![(id(1), Vec3::ZERO), (id(2), there)],
        };
        let still = |who: Id| Some(if who == id(1) { Vec3::ZERO } else { there });
        assert!(!near.moved(4, still));
        assert!(near.moved(5, still), "a thing on the ground is elsewhere");
        let gone = |who: Id| (who == id(1)).then_some(Vec3::ZERO);
        assert!(near.moved(4, gone), "a body near it is gone");
        let off = Vec3::new(1_500_000, 0, 0);
        let walked = |who: Id| Some(if who == id(1) { Vec3::ZERO } else { off });
        assert!(near.moved(4, walked), "a body near it stands elsewhere");
    }

    /// #9070 (R88): for each shipped part with `crew.carry_mm`, laid as it is carried, the world's build stands its
    /// back and front carriers as far along it as a Soul's client does. The client's formula (soul
    /// `src/carry/carry.mjs`, `loadOf` and `gripSpot`), restated: along = `p[axis] - middle` for the entry's back and
    /// front places `p` (mm, its own frame; `axis` its long axis, `middle` half its height when that is y, else 0),
    /// from the load's middle on the plan along its + end. Across, the two differ by design: the world stands them
    /// `put_off_mm` off the line on opposite sides (the front on its left), the client on the line while unseated.
    #[test]
    fn i9070_each_parts_carriers_stand_as_far_along_it_as_the_client_says() {
        for (file, off) in [
            ("construction/deck_beam.json", 450_000),
            ("construction/rack_beam.json", 450_000),
            ("carpentry/timber_rail.json", 450_000),
            ("construction/plywood_sheet.json", 0),
            ("construction/two_by_four.json", 0),
            ("construction/stair_flight.json", 0),
            ("construction/rack_upright_12ft.json", 0),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../content/kinds")
                .join(file);
            let bytes = std::fs::read_to_string(path).unwrap();
            let entry = parse(&bytes).unwrap();
            let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
            let text = replica::kinds::entry::entry_to_kind(&bytes).unwrap();
            let mut kinds = replica::kinds::Kinds::default();
            let full = kinds.load(&[(&k, &text)])[0].clone();
            let carry = replica::kinds::crew::Crew::read(&entry)
                .unwrap()
                .and_then(|c| c.carry_mm)
                .unwrap();
            let bounds: Vec<i64> = entry
                .get("geometry")
                .and_then(|g| g.get("bounds_mm"))
                .and_then(Json::arr)
                .unwrap()
                .iter()
                .map(|v| match v {
                    Json::Int(n) => i64::try_from(*n).unwrap(),
                    _ => panic!("a bound"),
                })
                .collect();
            let entries = Json::Obj(vec![(k.clone(), entry)]);
            let stated = Stated::read(&entries);
            let load = &stated.loads[&k];
            // Laid as it is carried, at the origin.
            let pose = load.turn;
            let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
            let got = stations(
                load,
                &stated.grips[&k],
                (Vec3::ZERO, pose),
                &entries,
                &full,
                &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
                |_, _| None,
            )
            .unwrap();
            // The client's: its long axis and middle, and its line on the plan, its + end ahead.
            let axis = [load.long.x, load.long.y, load.long.z]
                .iter()
                .position(|&c| c != 0)
                .unwrap();
            let middle = if axis == 1 { bounds[1] / 2 } else { 0 };
            let along = carry.map(|p| (p[axis] - middle) * 1_000);
            let mid = pose.rotate(load.middle).unwrap();
            let line = pose.rotate(load.long).unwrap();
            let l = (line.x as f64).hypot(line.z as f64);
            let (ux, uz) = (line.x as f64 / l, line.z as f64 / l);
            // The front first, then the back.
            for (p, (a, across)) in got.iter().zip([(along[1], -off), (along[0], off)]) {
                let (dx, dz) = ((p.x - mid.x) as f64, (p.z - mid.z) as f64);
                let (said_along, said_across) = (dx * ux + dz * uz, uz * dx - ux * dz);
                assert!(
                    (said_along - a as f64).abs() <= 1.0,
                    "{file}: along {said_along} vs the client's {a}"
                );
                assert!(
                    (said_across - across as f64).abs() <= 1.0,
                    "{file}: across {said_across} vs {across}"
                );
            }
        }
    }

    #[test]
    fn lying_end_stations_use_the_part_fields_from_the_served_catalogue() {
        let bytes = include_str!("../../../../content/kinds/construction/deck_beam.json");
        let entry = parse(bytes).unwrap();
        let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
        let text = replica::kinds::entry::entry_to_kind(bytes).unwrap();
        let mut kinds = replica::kinds::Kinds::default();
        let names = kinds.load(&[(&k, &text)]);
        let full = &names[0];
        let entries = Json::Obj(vec![(k.clone(), entry)]);
        let stated = Stated::read(&entries);
        let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
        let positions = |origin| {
            stations(
                &stated.loads[&k],
                &stated.grips[&k],
                (origin, Quat::IDENTITY),
                &entries,
                full,
                &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
                |_, _| None,
            )
        };
        // #9070: as far along it as its entry's `crew.carry_mm` says, `crew.put_off_mm` off its line, the front on
        // its left (-x, its length along +z).
        let crew = replica::kinds::crew::Crew::read(&entries.get(&k).unwrap().clone())
            .unwrap()
            .unwrap();
        let [back, front] = crew.carry_mm.unwrap();
        let off = crew.put_off_mm.unwrap() * 1_000;
        let points = positions(Vec3::ZERO).unwrap();
        assert_eq!(
            points,
            [
                Vec3::new(-off, 0, front[2] * 1_000),
                Vec3::new(off, 0, back[2] * 1_000)
            ]
        );
        assert_eq!(
            points,
            [
                Vec3::new(-450_000, 0, 760_000),
                Vec3::new(450_000, 0, -760_000)
            ]
        );
        assert_eq!(
            positions(Vec3::new(0, 0, i64::MAX)).unwrap_err().name,
            "member.stance-invalid"
        );
    }

    /// #9070: the build stands a crew where the part's entry says (`crew`), the source a Soul's client reads too: a
    /// standing frame's holders at `hold_mm`, refused when that is beyond a grip's reach of their hands; a
    /// lying part's carriers at `carry_mm`, `put_off_mm` off its line; with no section, its own places on its line; a
    /// section that does not read refused `member.stance-invalid`.
    #[test]
    fn i9070_stations_stand_a_crew_where_the_entry_says() {
        let at = |file: &str, edit: &dyn Fn(&mut Json)| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../content/kinds")
                .join(file);
            let bytes = std::fs::read_to_string(path).unwrap();
            let mut entry = parse(&bytes).unwrap();
            edit(&mut entry);
            let k = entry.get("kind").and_then(Json::str).unwrap().to_owned();
            let text = replica::kinds::entry::entry_to_kind(&bytes).unwrap();
            let mut kinds = replica::kinds::Kinds::default();
            let full = kinds.load(&[(&k, &text)])[0].clone();
            let entries = Json::Obj(vec![(k.clone(), entry)]);
            let stated = Stated::read(&entries);
            let bodies = [1, 2].map(|n| Id::new(Scope([7; 16]), n).unwrap());
            // A frame stands as its entry has it (unturned: its plane its x and y); a lying part lies along +z.
            stations(
                &stated.loads[&k],
                &stated.grips[&k],
                (Vec3::ZERO, Quat::IDENTITY),
                &entries,
                &full,
                &bodies.map(|id| (id, replica::kinds::sizes::Size::Standard)),
                |_, _| None,
            )
        };
        let crew = |e: &mut Json, v: &str| {
            if let Json::Obj(o) = e {
                o.retain(|(k, _)| k != "crew");
                o.push(("crew".into(), parse(v).unwrap()));
            }
        };
        let frame = "construction/rack_upright.json";
        let mut sides: Vec<_> = at(frame, &|_| {})
            .unwrap()
            .into_iter()
            .map(|p| (p.x, p.z))
            .collect();
        sides.sort();
        assert_eq!(
            sides,
            [(-960_000, 0), (960_000, 0)],
            "the frame's holders at hold_mm"
        );
        let held = at(frame, &|e| {
            crew(e, r#"{"hold_mm": [[-1200, 0, 300], [1200, 0, 300]]}"#)
        })
        .unwrap();
        assert!(
            held.iter()
                .all(|p| p.x.abs() == 1_200_000 && p.z == 300_000),
            "{held:?}"
        );
        // The rack-bay playtest's old holders' places, 1.6 m out and 0.5 m off the frame: 1.1 m from the hands at its edge.
        let beyond = at(frame, &|e| {
            crew(e, r#"{"hold_mm": [[-1600, 0, 500], [1600, 0, 500]]}"#)
        });
        assert_eq!(beyond.unwrap_err().name, "part.grip-out-of-reach");
        let rail = "carpentry/timber_rail.json";
        assert_eq!(
            at(rail, &|_| {}).unwrap(),
            [
                Vec3::new(-450_000, 0, 963_000),
                Vec3::new(450_000, 0, -963_000)
            ],
            "the rail's carriers at carry_mm, put_off_mm off its line"
        );
        let own = at(rail, &|e| {
            if let Json::Obj(o) = e {
                o.retain(|(k, _)| k != "crew");
            }
        })
        .unwrap();
        let entry = parse(
            &std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../content/kinds")
                    .join(rail),
            )
            .unwrap(),
        )
        .unwrap();
        let [back, front] = Load::of(&entry).unwrap().places();
        assert_eq!(
            own,
            [Vec3::new(0, 0, front), Vec3::new(0, 0, back)],
            "no crew: its own places"
        );
        let bad = at(rail, &|e| crew(e, r#"{"put_off_mm": 0}"#));
        assert_eq!(bad.unwrap_err().name, "member.stance-invalid");
    }

    #[test]
    fn extreme_stations_do_not_reach_clearance_geometry() {
        use replica::kinds::sizes::Size::Medium;
        let far = i64::MAX / 1000 * 1000;
        for (ends, across) in [([-far, far], 450_000), ([-850_000, 850_000], far)] {
            assert_eq!(
                working_side(
                    [-1_197_000, 1_197_000],
                    ends,
                    [Medium; 2],
                    across,
                    None,
                    |_, _| panic!("unbounded clearance probe")
                ),
                None
            );
        }
        let mut load = Load::board();
        assert!(end_contacts(&load).is_some());
        load.grips = [-far, far];
        assert_eq!(end_contacts(&load), None);
        load.half_length = i64::MAX;
        assert_eq!(end_contacts(&load), None);
    }

    #[test]
    fn side_by_side_places_need_room_for_both_workers() {
        use replica::kinds::sizes::Size::{Large, Medium, Standard};
        let grips = [-1_197_000, 1_197_000];
        let ends = [-850_000, 850_000];
        let choose = |classes, preferred, clear: fn(usize, i64) -> bool| {
            working_side(grips, ends, classes, 450_000, preferred, clear)
        };
        // A wide pair fits together inside the end posts but not beside
        // the holders on the opposite side. Keep both end grips in reach.
        let inner = |_: usize, s: i64| s <= -478_000;
        assert_eq!(choose([Medium; 2], None, inner), Some(-560_000));
        assert_eq!(choose([Medium; 2], Some(450_000), inner), Some(-560_000));
        assert_eq!(
            choose([Medium; 2], None, |_, s| s >= 478_000),
            Some(560_000)
        );
        assert_eq!(choose([Medium; 2], None, |_, _| true), None);
        assert_eq!(choose([Medium; 2], None, |_, _| false), None);
        // A space clear at just one end is not a working side.
        assert_eq!(choose([Medium; 2], None, |i, _| i == 0), None);
        assert_eq!(
            choose([Medium; 2], Some(-450_000), |_, _| false),
            Some(-450_000)
        );
        assert_eq!(choose([Standard; 2], None, inner), None);
        assert_eq!(choose([Standard; 2], Some(450_000), inner), Some(450_000));
        let width = choose([Medium, Large], None, |_, s| s > 588_000).unwrap();
        let reach = sim::activity::carry::GRIP_REACH;
        assert!(width.pow(2) + (grips[0] - ends[0]).pow(2) <= reach.pow(2));
        assert_eq!(
            working_side(
                [-550_000, 550_000],
                [-350_000, 350_000],
                [Medium; 2],
                450_000,
                None,
                inner
            ),
            None
        );
    }

    // Three sides of a low planter. Reversing its last board reverses the
    // sign of the working offset, but the outside stays on the same side.
    #[test]
    fn working_side_follows_the_solid_faces_of_an_assembly() {
        use sim::ground::scene::Solid;
        let wall = |x0, x1, z0, z1| Solid {
            ring: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
            y0: 0,
            y1: 600_000,
            loose: false,
        };
        let mut pieces = vec![
            wall(-1_600_000, -1_500_000, 0, 1_100_000),
            wall(1_500_000, 1_600_000, 0, 1_100_000),
        ];
        let side = |axis, pieces: &[Solid]| {
            open_side(
                Vec3::ZERO,
                [axis, 0],
                1_500_000,
                500_000,
                [-800_000, 800_000],
                pieces,
            )
        };
        assert_eq!(side(1_500_000, &pieces), None);
        pieces.push(wall(-1_500_000, 1_500_000, 1_100_000, 1_200_000));
        assert_eq!(side(1_500_000, &pieces), Some(-500_000));
        assert_eq!(side(-1_500_000, &pieces), Some(500_000));
        pieces.push(wall(770_000, 830_000, -550_000, -450_000));
        assert_eq!(side(1_500_000, &pieces), None);
        pieces[3].y0 = sim::ground::BODY_HIGH * 1000;
        pieces[3].y1 = pieces[3].y0 + 100_000;
        assert_eq!(side(1_500_000, &pieces), Some(-500_000));
        pieces[0].y1 = sim::ground::BODY_LOW * 1000;
        assert_eq!(side(1_500_000, &pieces), None);
    }

    #[test]
    fn absent_defaults_and_invalid_stations_are_distinct() {
        // #9070: where a crew stands is the entry's `crew` ([`crew_of`]); the raise's foot is the one such field left.
        for key in ["member_raise_foot_mm"] {
            assert_eq!(station_distance(None, key), Ok(None));
            let distance = |field: &str| {
                let entry = Json::object([("state", Json::object([(key, parse(field).unwrap())]))]);
                station_distance(Some(&entry), key)
            };
            for bad in [
                r#"{"type":"int","unit":"mm"}"#,
                r#"{"type":"int","unit":"cm","default":5}"#,
                r#"{"type":"bool","unit":"mm","default":5}"#,
                r#"{"type":"int","unit":"mm","default":"5"}"#,
                r#"{"type":"int","unit":"mm","default":9223372036854776}"#,
            ] {
                let r = distance(bad).unwrap_err();
                assert_eq!(r.name, "member.stance-invalid");
                assert!(r.detail.contains(key));
            }
            let negative = distance(r#"{"type":"int","unit":"mm","default":-5}"#);
            assert_eq!(negative, Ok(Some(-5000)));
        }
        assert!(check_delta(Vec3::new(i64::MIN, 0, i64::MIN), Vec3::ZERO).is_err());
        assert!(check_delta(Vec3::ZERO, Vec3::new(i64::MIN, 0, 0)).is_err());
    }

    #[test]
    fn station_grid_rejects_wrapping_cells_and_extreme_search_rings() {
        for mm in [34_359_738_368_000_i64, 9_223_372_036_854_775] {
            for sign in [1, -1] {
                let n = sign * 1000 * mm;
                for target in [Vec3::new(n, 0, 0), Vec3::new(0, 0, n)] {
                    assert_eq!(
                        check_delta(Vec3::new(sign * 1_000_000, 0, sign * 1_000_000), target)
                            .unwrap_err()
                            .name,
                        "member.stance-invalid"
                    );
                }
            }
        }
    }
}

/// The leaves kept waiting for a safe moment (the fifth order: a leave is always accepted, and while what its member
/// holds still needs it, it waits for the next safe checkpoint), on the activity's node: `[1, [[[intent, Soul, body,
/// activity], answer], ...]]`, ordered by intent, each answer the accepted request's identity ([`PendingLeaveAnswer`]).
/// The engine writes a new one with an empty answer; its commit fills it ([`append_member_leave_answers`]). So the
/// leave outlives a restart, and its request is answered once.
pub const F_PARKED_LEAVES: u64 = 157;

/// What answers an accepted leave across a restart: its intent, its body, its actor's key and its request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingLeaveAnswer {
    pub intent: Id,
    pub body: Id,
    pub key: Vec<u8>,
    pub request: replica::intents::Intent,
}

fn leave_answer_refusal() -> Refusal {
    refusal(
        "member.leave-answer-context",
        "a pending leave lacks its matching accepted answer context",
    )
}

/// Whether `answer` is the accepted request of the leave `ids` names: the same intent, body and activity, a leave, and
/// asked by the actor its act was made for (a Soul's own; a creator driving the body, whose act names the body as its
/// Soul).
fn leave_answer_matches(answer: &PendingLeaveAnswer, ids: &[Value]) -> bool {
    let [intent, soul, body, target] = ids else {
        return false;
    };
    let id = |v: &Value| read_id(v).ok();
    let actor = match answer.request.actor {
        Actor::Soul(s) => id(soul) == Some(s),
        _ => id(soul).is_some() && id(soul) == id(body),
    };
    id(intent) == Some(answer.intent)
        && id(body) == Some(answer.body)
        && actor
        && id(target)
            .is_some_and(|t| answer.request.target == Some(replica::intents::Target::Node(t)))
        && answer.request.verb.as_str() == "activity:leave"
        && !answer.key.is_empty()
}

impl PendingLeaveAnswer {
    fn value(&self) -> Value {
        Value::Array(vec![
            self.intent.to_value(),
            self.body.to_value(),
            Value::Bytes(self.key.clone()),
            self.request.to_value(),
        ])
    }

    fn read(value: &Value) -> R<Self> {
        let Value::Array(values) = value else {
            return Err(leave_answer_refusal());
        };
        let [intent, body, Value::Bytes(key), request] = values.as_slice() else {
            return Err(leave_answer_refusal());
        };
        let bytes = replica::encode::encode(request).map_err(|_| leave_answer_refusal())?;
        Ok(Self {
            intent: read_id(intent)?,
            body: read_id(body)?,
            key: key.clone(),
            request: replica::intents::Intent::read(&bytes)?,
        })
    }
}

fn leave_ids(act: &Act) -> Vec<Value> {
    vec![
        act.id.to_value(),
        act.soul.to_value(),
        act.body.to_value(),
        act.target.unwrap_or(act.body).to_value(),
    ]
}

fn leave_from_ids(ids: &[Value]) -> R<Act> {
    let [intent, soul, body, target] = ids else {
        return Err(leave_answer_refusal());
    };
    Ok(Act {
        id: read_id(intent)?,
        soul: read_id(soul)?,
        body: read_id(body)?,
        target: Some(read_id(target)?),
        verb: Verb::Leave,
        params: BTreeMap::new(),
    })
}

fn parked_value(records: &[(Act, Value)]) -> Value {
    let rows = records
        .iter()
        .map(|(act, answer)| Value::Array(vec![Value::Array(leave_ids(act)), answer.clone()]))
        .collect();
    Value::Array(vec![Value::Uint(1), Value::Array(rows)])
}

/// The rows of [`F_PARKED_LEAVES`], their answers unchecked: only the commit fills an empty one.
fn read_parked_shape(value: &Value) -> R<Vec<(Act, Value)>> {
    let Value::Array(top) = value else {
        return Err(leave_answer_refusal());
    };
    let [Value::Uint(1), Value::Array(records)] = top.as_slice() else {
        return Err(leave_answer_refusal());
    };
    let mut out: Vec<(Act, Value)> = Vec::new();
    for record in records {
        let Value::Array(pair) = record else {
            return Err(leave_answer_refusal());
        };
        let [Value::Array(ids), answer] = pair.as_slice() else {
            return Err(leave_answer_refusal());
        };
        let act = leave_from_ids(ids)?;
        if out.last().is_some_and(|(last, _)| last.id >= act.id) {
            return Err(leave_answer_refusal());
        }
        out.push((act, answer.clone()));
    }
    Ok(out)
}

/// The rows of [`F_PARKED_LEAVES`], each answer checked against its leave: a restart trusts nothing else.
fn read_parked(value: &Value) -> R<Vec<(Act, PendingLeaveAnswer)>> {
    read_parked_shape(value)?
        .into_iter()
        .map(|(act, context)| {
            let answer = PendingLeaveAnswer::read(&context)?;
            if !leave_answer_matches(&answer, &leave_ids(&act)) {
                return Err(leave_answer_refusal());
            }
            Ok((act, answer))
        })
        .collect()
}

/// The leaves kept waiting on `activity`'s node, in intent order.
pub(super) fn parked_leaves(tree: &Tree, activity: Id) -> R<Vec<Act>> {
    let Some(value) = tree
        .handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
    else {
        return Ok(Vec::new());
    };
    Ok(read_parked(value)?
        .into_iter()
        .map(|(act, _)| act)
        .collect())
}

/// Fills each new leave's answer in `effects` from `lookup` (the open request of that intent), as part of the same
/// commit that keeps it: a whole batch is checked before any of it changes.
pub fn append_member_leave_answers(
    effects: &mut [Effect],
    mut lookup: impl FnMut(Id) -> Option<PendingLeaveAnswer>,
) -> R<()> {
    let mut filled = Vec::new();
    for (index, effect) in effects.iter().enumerate() {
        let replica::effects::Body::Changes(changes) = &effect.body else {
            continue;
        };
        for (at, change) in changes.iter().enumerate() {
            let replica::effects::Change::Set {
                field: F_PARKED_LEAVES,
                to,
                ..
            } = &change.change
            else {
                continue;
            };
            let mut records = read_parked_shape(to)?;
            for (act, context) in &mut records {
                let answer = if *context == Value::Array(Vec::new()) {
                    lookup(act.id).ok_or_else(leave_answer_refusal)?
                } else {
                    PendingLeaveAnswer::read(context)?
                };
                if !leave_answer_matches(&answer, &leave_ids(act)) {
                    return Err(leave_answer_refusal());
                }
                *context = answer.value();
            }
            filled.push((index, at, parked_value(&records)));
        }
    }
    for (index, at, value) in filled {
        if let replica::effects::Body::Changes(changes) = &mut effects[index].body
            && let replica::effects::Change::Set { to, .. } = &mut changes[at].change
        {
            *to = value;
        }
    }
    Ok(())
}

/// The answers of every leave kept waiting in `tree` (a restart's), each checked against its leave. A row that does
/// not read is named and set aside: its activity keeps what it holds, and the world starts.
pub fn pending_member_leave_answers(tree: &Tree) -> Vec<PendingLeaveAnswer> {
    let mut answers = Vec::new();
    let mut todo = vec![tree.root()];
    while let Some(handle) = todo.pop() {
        if let Some(children) = tree.children(handle) {
            todo.extend_from_slice(children);
        }
        let Some(value) = tree
            .node(handle)
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        else {
            continue;
        };
        match read_parked(value) {
            Ok(found) => answers.extend(found.into_iter().map(|(_, answer)| answer)),
            Err(error) => eprintln!("worldd: {}: {}", error.name, error.detail),
        }
    }
    answers
}

impl Engine {
    /// A current construction scope, distinct from the ordinary crew that owns the grips.
    fn scope(&self, tree: &Tree, parent: Id) -> Option<(Id, &[Member])> {
        let (_, kind, members) = self.activities.memberships().find(|x| x.0 == parent)?;
        let n = tree.node(tree.handle(parent)?)?;
        if self.activities.started(parent)
            && self.member_mode(kind) == Some("assembly")
            && n.fields().get(&sim::activity::F_MEMBER_SCOPE) == Some(&Value::Uint(1))
        {
            Some((self.build_parent(tree, parent)?, members))
        } else {
            None
        }
    }

    /// Whether a leave of build `parent`, or of one of its crews, waits for work to reach its safe moment, so that the
    /// build starts nothing new. #9230: the leave of a member that only holds a seated part does not count: the build
    /// goes on with everything that does not need it, and sends a free member to its hold ([`Engine::hand_overs`]).
    fn scope_leaving(&self, tree: &Tree, parent: Id) -> bool {
        let holds_only = |body: Id| {
            self.activities.holder(body).is_some_and(|a| {
                self.kept_hold(tree, parent, a)
                    .is_some_and(|h| h.holds.iter().any(|g| g.body == body))
            })
        };
        let pending = |a| {
            self.held.get(&a).is_some_and(|acts| {
                acts.iter()
                    .any(|act| act.verb == Verb::Leave && !holds_only(act.body))
            }) || !parked_leaves(tree, a).is_ok_and(|v| v.iter().all(|l| holds_only(l.body)))
        };
        pending(parent)
            || self
                .activities
                .ids()
                .into_iter()
                .any(|a| member_parent(tree, a) == Some(parent) && pending(a))
    }

    /// The follower moves under their own join even when the front asked for the walk.
    /// A pending departure prevents new work, but a Follow already in flight
    /// still belongs to the same member while both memberships stand.
    pub fn follower_join(&self, tree: &Tree, body: Id, soul: Id) -> Option<(Id, Id)> {
        let crew = self.activities.holder(body)?;
        let parent = member_parent(tree, crew)?;
        let (_, parents) = self.scope(tree, parent)?;
        let m = self
            .activities
            .everyone(crew)?
            .iter()
            .find(|m| m.body == body && m.soul == soul)?;
        (self.activities.started(crew) && parents.iter().any(|p| same_join(p, m)))
            .then_some((crew, m.intent))
    }

    /// A joined place walk has no open receipt. Cancel the matching live walk only,
    /// never a subsequent move that now owns that body's legs.
    pub fn stop_member_walk(
        &mut self,
        live: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        walk: Id,
        why: Refusal,
        now: Micros,
    ) {
        let Some((a, body)) = b.place_walks().into_iter().find(|&(a, body)| {
            crew == a && b.moving(body) == Some(walk) && self.join_current(a, body, walk)
        }) else {
            return;
        };
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        if member_parent(&tree, a).is_none() {
            return;
        };
        b.retain_place_walks(|id, worker, joined| (id, worker, joined) != (a, body, Some(walk)));
        if b.moving(body) == Some(walk) {
            return;
        }
        let mut reason = BuildWait::Refused(why.clone(), None);
        if self
            .led
            .get(&a)
            .is_some_and(|led| led.walk == walk && led.front == body)
            && let Some(goal) = self.led.remove(&a).and_then(|l| l.goal)
        {
            reason = BuildWait::Held(walk, goal, why);
        }
        self.build_wait(&mut tree, a, Some(reason), now);
    }

    /// Working authority follows the current grips and the part in the carry slot.
    /// The optional stock name is cleared at pickup.
    fn working_part(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<Carried<'_>> {
        self.carried_part(tree, c, crew, self.working(c, crew, now))
    }

    /// [`Self::working_part`], with `busy` saying whether the crew is at other work now.
    fn carried_part(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        busy: bool,
    ) -> Option<Carried<'_>> {
        let parent = member_parent(tree, crew)?;
        let (plan, parents) = self.scope(tree, parent)?;
        let members = self.activities.members(crew)?;
        let carry = self.carries.get(&crew)?;
        let goal = goal_of(tree, crew)?;
        let holds = holds_on(tree, crew)?;
        if goal.0 != plan
            || busy
            || !self.activities.started(crew)
            || self.kept.contains_key(&crew)
            || self.scope_leaving(tree, parent)
            || holds.phase != grips::CARRY
            || holds.load != carry.board
            || crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT) != Some(carry.board)
            || named_load(tree, crew).is_some_and(|p| p != carry.board)
            || holds.holds.len() != members.len()
            || members.iter().any(|m| {
                private(tree, plan, carry.board, m.soul)
                    || c.carried(m.body)
                    || self.activities.holder(m.body) != Some(crew)
                    || !parents.iter().any(|p| same_join(p, m))
                    || !holds.holds.iter().any(|h| h.body == m.body)
                    || c.body(m.body).is_none_or(|b| {
                        b.pose.frame.node != carry.ground || b.pose.frame.slot.is_some()
                    })
            })
        {
            return None;
        }
        self.asm
            .as_ref()?
            .goal_admits(tree, &self.rules, plan, goal.1, Some(carry.board))
            .ok()?;
        Some((carry, members, goal))
    }

    pub fn member_follow_arrival(
        &self,
        tree: &Tree,
        c: &Controller,
        town: &mut sim::walk::town::Town,
        k: &Keeps,
        _now: Micros,
    ) -> bool {
        let Some(admit) = self
            .asm
            .as_ref()
            .and_then(|a| a.approaches.get(&k.activity))
        else {
            return false;
        };
        // #8717 part 1b: a landing being judged moves nothing, so it does not change where a carrier is to stand. The
        // verdict is kept for the very pose that was judged ([`Engine::judge_landing`]). Were the carrier's order
        // changed while the judging lasts and changed back after it, the carrier would step to its place anew, the
        // load would turn with it by a little, and the verdict would never be for the pose the set-down is asked at.
        let busy = self.moving_work(c, k.activity);
        let Some((carry, members, goal)) = self.carried_part(tree, c, k.activity, busy) else {
            return false;
        };
        self.led.get(&k.activity) == Some(&k.led)
            && admit.goal == goal
            && admit.part == carry.board
            && members
                .first()
                .is_some_and(|m| m.body == k.front && m.intent == k.led.walk)
            && members
                .iter()
                .any(|m| m.body == k.walker && m.soul == k.soul)
            && members
                .iter()
                .map(|m| m.intent)
                .eq(admit.joins.iter().copied())
            // A feed hint guides only the walk. Settling Follow on this supported goal
            // never admits the subsequent load sweep or placement.
            && match admit.approach {
                crate::assembly::Approach::Passage(_)=>false,
                crate::assembly::Approach::Straight(p) => arrived_at(c,town,k.front,carry.ground,p,k.led.goal),
                crate::assembly::Approach::Feed(p,q) => guide(carry,p,q).is_ok_and(|(at,_)|arrived_at(c,town,k.front,carry.ground,at,k.led.goal)),
            }
    }

    pub(super) fn leave_child(&self, tree: &Tree, a: &Act) -> Option<Id> {
        let parent = a.target?;
        let child = self.activities.holder(a.body)?;
        if member_parent(tree, child)? != parent {
            return None;
        }
        let (_, parents) = self.scope(tree, parent)?;
        self.activities
            .everyone(child)?
            .iter()
            .any(|m| {
                m.body == a.body && m.soul == a.soul && parents.iter().any(|p| same_join(p, m))
            })
            .then_some(child)
    }

    pub(super) fn working(&self, c: &Controller, child: Id, now: Micros) -> bool {
        self.judging(child, now) || self.moving_work(c, child)
    }

    /// [`Self::working`] but for a landing being judged, which is work that moves neither the crew nor its load.
    fn moving_work(&self, c: &Controller, child: Id) -> bool {
        self.crew_busy(child)
            || self.finishing_holds.contains_key(&child)
            || self.carry_commits.contains_key(&child)
            || self.carry_landings.contains_key(&child)
            || self.riding.iter().any(|(a, _)| *a == child)
            || self
                .carries
                .get(&child)
                .is_some_and(|k| k.lifting() || k.lowering() || self.turning_crew(c, child))
    }

    pub(super) fn turning_crew(&self, c: &Controller, crew: Id) -> bool {
        self.activities
            .members(crew)
            .is_some_and(|ms| ms.iter().any(|m| c.on_activity_track(m.body, crew)))
    }

    /// Read before the last member's leave removes the scope. A different target (including
    /// the working crew) cannot satisfy a departure, even for the same body.
    fn departures(&self, tree: &Tree, target: Id, body: Id, soul: Id) -> Vec<Act> {
        if member_parent(tree, target).is_none() && self.scope(tree, target).is_none() {
            return vec![];
        }
        if !self
            .activities
            .everyone(target)
            .is_some_and(|ms| ms.iter().any(|m| (m.body, m.soul) == (body, soul)))
        {
            return vec![];
        }
        tree.handle(target)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
            .and_then(|v| read_parked_shape(v).ok())
            .unwrap_or_default()
            .into_iter()
            .map(|(a, _)| a)
            .filter(|a| a.target == Some(target) && (a.body, a.soul) == (body, soul))
            .collect()
    }

    /// Clear each request under its own cause before the last leave can remove the
    /// scope. A restart at a checkpoint may have no earlier entries for its receipt.
    pub(super) fn leave_member(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        parent: Id,
    ) -> R<Micros> {
        let requests = self.departures(tree, parent, body, ask.soul);
        let saved = (!requests.is_empty()).then(|| (tree.frozen(), self.activities.stream.len()));
        for a in &requests {
            let start = self.activities.stream.len();
            self.clear_parked_leave(tree, parent, a, ask.at);
            for e in &mut self.activities.stream[start..] {
                e.envelope.cause = Cause::Intent(a.id);
                e.envelope.actor = Actor::Soul(a.soul);
            }
        }
        self.activities.next = tree.next();
        let (moves, due, mint) = (&mut self.moves, &mut self.due, &mut self.mint);
        let left = self
            .activities
            .leave(tree, c, moves, due, mint, ask, body, parent);
        if left.is_err() {
            if let Some((old, start)) = saved {
                *tree = old;
                self.activities.next = tree.next();
                self.activities.stream.truncate(start);
            }
            return left;
        }
        for a in requests {
            self.leave_waits.remove(&a.id);
            if let Some(acts) = self.held.get_mut(&parent) {
                acts.retain(|x| x.id != a.id);
            }
            self.rerun.retain(|x| x.id != a.id);
            self.answered.push(a.id);
        }
        left
    }

    /// Keeps member `a`'s leave of `activity` waiting for its safe moment: written on the activity's node under the
    /// leave's own cause (once), and held until what it waits for ends ([`Engine::hold`]). Only the row's own entries
    /// go out with it; refused, nothing of it is kept.
    pub(super) fn keep_parked_leave(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) -> R<()> {
        let mut records = match tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
        {
            Some(value) => read_parked_shape(value)?,
            None => Vec::new(),
        };
        // Written once: the rows already there keep their answers; the new row's is filled at its commit.
        if !records.iter().any(|(old, _)| old.id == a.id) {
            records.push((a.clone(), Value::Array(Vec::new())));
            records.sort_by_key(|(act, _)| act.id);
            let start = self.activities.stream.len();
            if let Err(r) = self.set_goal(
                tree,
                now,
                activity,
                vec![(F_PARKED_LEAVES, parked_value(&records))],
            ) {
                self.activities.stream.truncate(start);
                return Err(r);
            }
            let row: Vec<Effect> = self.activities.stream.drain(start..).collect();
            self.push(row, Some((a.id, a.soul)));
        }
        if !self
            .held
            .get(&activity)
            .is_some_and(|acts| acts.iter().any(|h| h.id == a.id))
        {
            self.hold(activity, a);
        }
        self.kept_leaves.insert(a.id);
        Ok(())
    }

    /// Member `a`'s leave of `activity` has gone through: its waiting row, if any, is cleared from the node. A row that
    /// cannot be cleared here is named and left: the leave's answer clears it ([`Engine::kept_leave_ended`]).
    pub(super) fn clear_parked_leave(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        a: &Act,
        now: Micros,
    ) {
        let start = self.activities.stream.len();
        let cleared = (|| -> R<()> {
            let Some(value) = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
            else {
                return Ok(());
            };
            let mut records = read_parked_shape(value)?;
            let count = records.len();
            records.retain(|(act, _)| act.id != a.id);
            if records.len() != count {
                self.set_goal(
                    tree,
                    now,
                    activity,
                    vec![(F_PARKED_LEAVES, parked_value(&records))],
                )?;
            }
            Ok(())
        })();
        if let Err(r) = cleared {
            self.activities.stream.truncate(start);
            eprintln!(
                "worldd: a kept leave's row on {} was not cleared: {r}",
                show(activity)
            );
        }
    }

    /// Whether crew `activity`'s part is on its way (taken, set in, turning) or a step of it waits for its commit.
    pub(super) fn crew_busy(&self, activity: Id) -> bool {
        self.taking.contains_key(&activity)
            || (self.raising.contains_key(&activity) && !self.raise_parked(activity))
            || self
                .asm
                .as_ref()
                .is_some_and(|s| s.busy(activity) || s.ready.iter().any(|r| r.activity == activity))
    }

    /// The fifth order for a holder: member `a`'s leave of crew `activity`, whose part would stand held by too few
    /// (B18) or is turning, is accepted and kept ([`Engine::keep_parked_leave`]), the member holding on meanwhile
    /// (no holder is invented), and asked again each tick. Its safe step, if any, is taken under the leave: `step` on
    /// the crew's part, as its holder would ask it (an unseat: a lone holder lays the part down beside its place, a crew
    /// takes it out; a lower: a part stopped held standing turns down). Its commit is not the leave's answer: the
    /// leave goes through once the part rests, and is answered then. A step refused is said once by the world on the
    /// crew (`souls:member-waiting`) and tried again at the next ask, so a leave stalled by what is in the way goes
    /// through once it clears; its Soul may cancel it, and then it stays a member, holding.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn holder_leave_step(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        activity: Id,
        a: &Act,
        step: Option<Verb>,
        now: Micros,
    ) -> R<()> {
        let mut tree = live.frozen();
        let request = a.target.unwrap_or(activity);
        self.keep_parked_leave(&mut tree, request, a, now)?;
        self.leave_waits.insert(a.id, request);
        let Some(verb) = step else {
            return Ok(());
        };
        // The part it holds: what its crew's grips name (a turning part), else the part its node is under.
        let part = holds_on(live, activity).map(|h| h.load).or_else(|| {
            live.handle(activity)
                .and_then(|h| live.node(h))
                .and_then(|n| n.parent())
        });
        let Some(part) = part else {
            let why = Refusal {
                name: "part.missing",
                detail: format!("no part found that {} holds", show(activity)),
            };
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
            self.collect(None);
            return Ok(());
        };
        let act = Act {
            id: a.id,
            soul: a.soul,
            body: a.body,
            verb,
            target: Some(activity),
            params: BTreeMap::from([(1, part.to_value())]),
        };
        // Prepared, its step is not yet done: what was said stands until its commit ([`Engine::kept_step_done`]).
        if let Err(why) = self.act(live, c, slots, town, &act, now) {
            self.say_leave_wait(&mut tree, activity, a.id, Some(&why), now);
            self.collect(None);
        }
        Ok(())
    }

    /// Says on crew `activity` why kept leave `intent`'s step waits (`souls:member-waiting`), once per reason, into
    /// the activities' stream; `why` None, after a reason was said, says it waits no more (an empty reason).
    fn say_leave_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        intent: Id,
        why: Option<&Refusal>,
        now: Micros,
    ) {
        let again = match why {
            Some(r) => self.leave_said.insert(intent, r.name) == Some(r.name),
            None => self.leave_said.remove(&intent).is_none(),
        };
        if again {
            return;
        }
        let none = Refusal {
            name: "",
            detail: String::new(),
        };
        self.activities.next = tree.next();
        if let Err(r) =
            self.activities
                .member_wait(tree, activity, now, why.unwrap_or(&none), None, false)
        {
            eprintln!("worldd: why a leave waits was not said: {r}");
        }
        // #9201: a joined build stands still while one of its members' leaves waits: the build says that reason too,
        // and takes it back with it.
        if let Some(parent) =
            member_parent(tree, activity).filter(|p| self.build_parent(tree, *p).is_some())
        {
            let wait = why.map(|r| BuildWait::Refused(r.clone(), None));
            self.build_wait(tree, parent, wait, now);
        }
    }

    /// The commit of kept leave `intent`'s own safe step: written (`why` None) or refused for `why`, at its commit or
    /// its track's end. It is not the leave's answer: a refusal is said on its crew once, as a refused preparation is
    /// ([`Engine::holder_leave_step`]), and its step is tried again at the next ask; once written, a reason said is
    /// taken back. None when `intent` is no kept leave waiting (the caller answers it as usual); else the entries to
    /// write.
    pub fn kept_step_done(
        &mut self,
        live: &Tree,
        intent: Id,
        why: Option<&Refusal>,
        now: Micros,
    ) -> Option<Vec<Effect>> {
        // Kept on its crew still (its commit may already have let it run again).
        let activity = *self.leave_waits.get(&intent)?;
        if !parked_leaves(live, activity).is_ok_and(|ls| ls.iter().any(|l| l.id == intent)) {
            return None;
        }
        let start = self.activities.stream.len();
        let mut tree = live.frozen();
        self.say_leave_wait(&mut tree, activity, intent, why, now);
        Some(self.activities.stream.drain(start..).collect())
    }

    /// Whether leave `intent` was kept on an activity's node: however its request ends, its row goes with its answer.
    pub fn leave_kept(&self, intent: Id) -> bool {
        self.kept_leaves.contains(&intent)
    }

    /// Kept leave `intent`'s request has ended (answered, refused, cancelled, or its Soul withdrawn): it is held no
    /// more, and its row, where a node in `live` still has it, is cleared under its own cause. The entries to write in
    /// the same part as its answer.
    pub fn kept_leave_ended(&mut self, live: &Tree, intent: Id, now: Micros) -> Vec<Effect> {
        self.kept_leaves.remove(&intent);
        self.leave_said.remove(&intent);
        for acts in self.held.values_mut() {
            acts.retain(|a| a.id != intent);
        }
        self.held.retain(|_, acts| !acts.is_empty());
        self.rerun.retain(|a| a.id != intent);
        self.leave_waits.remove(&intent);
        let mut tree = live.frozen();
        let mut out = Vec::new();
        for activity in self.activities.ids() {
            // Read by shape only: a row whose answer does not read is cleared too.
            let row = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_PARKED_LEAVES))
                .and_then(|v| read_parked_shape(v).ok());
            let Some(a) =
                row.and_then(|rows| rows.into_iter().map(|(a, _)| a).find(|l| l.id == intent))
            else {
                continue;
            };
            let start = self.activities.stream.len();
            self.clear_parked_leave(&mut tree, activity, &a, now);
            out.extend(self.activities.stream.drain(start..).map(|mut e| {
                e.envelope.cause = Cause::Intent(a.id);
                e.envelope.actor = Actor::Soul(a.soul);
                e
            }));
        }
        out
    }

    /// Whether leave `intent` is kept waiting on some activity: its request stays open past the act's deadline.
    pub fn member_leave_pending(&self, tree: &Tree, intent: Id) -> bool {
        self.held.iter().any(|(activity, acts)| {
            acts.iter().any(|a| a.id == intent && a.verb == Verb::Leave)
                && parked_leaves(tree, *activity).is_ok_and(|ls| ls.iter().any(|l| l.id == intent))
        })
    }

    /// After a restart, each leave kept waiting is held again and asked again each tick ([`Engine::reruns`]) against
    /// the world as it is now, once any load its crew still carried has been set down by the restart. Each row is
    /// known as kept, a member's or not, so its request's end clears it.
    pub(super) fn restore_member_leaves(&mut self, tree: &Tree) {
        for activity in self.activities.ids() {
            let leaves = match parked_leaves(tree, activity) {
                Ok(leaves) => leaves,
                Err(error) => {
                    eprintln!("worldd: {}: {}", error.name, error.detail);
                    continue;
                }
            };
            for a in leaves {
                self.kept_leaves.insert(a.id);
                let member = self
                    .activities
                    .everyone(activity)
                    .is_some_and(|m| m.iter().any(|m| m.body == a.body && m.soul == a.soul));
                if member && a.target == Some(activity) {
                    self.hold(activity, &a);
                    self.leave_waits.insert(a.id, activity);
                }
            }
        }
    }
}

/// #7725, #8910: every field an activity's node carries, the node's own, those the runners in `sim` add and the
/// world's own here ([`F_PARKED_LEAVES`], [`F_MEMBER_ACTIVITY`]), takes its own number: a field on a number its node's
/// reader takes for another reads as a malformed node, and the activity is lost at a restart.
#[cfg(test)]
#[test]
fn an_activity_nodes_fields_each_take_their_own_number_with_the_worlds_own() {
    use sim::activity::carry;
    let mut all: Vec<u64> = replica::activity::NODE_FIELDS.to_vec();
    all.extend([
        carry::grips::F_GRIPS,
        carry::F_GOAL,
        carry::F_LOAD,
        carry::F_SET_DOWN,
        carry::F_HELD,
        carry::F_FLOOR,
        sim::activity::F_MEMBER_SCOPE,
        sim::activity::F_MEMBER_WAIT,
        F_PARKED_LEAVES,
        F_MEMBER_ACTIVITY,
    ]);
    let mut seen = std::collections::BTreeSet::new();
    let twice: Vec<u64> = all.iter().copied().filter(|f| !seen.insert(*f)).collect();
    assert_eq!(twice, Vec::<u64>::new(), "{all:?}");
}

#[cfg(test)]
mod kept_leave_tests {
    use super::*;
    use replica::effects::{Body, Change, ChangeRec, Envelope, Rest};
    use replica::ids::{Scope, Version};
    use replica::intents::{Intent, Target};

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    fn leave_request(actor: Actor, body: Option<Id>, crew: Id) -> Intent {
        let scope = Scope([7; 16]);
        Intent {
            actor,
            verb: Name::new("activity:leave").unwrap(),
            target: Some(Target::Node(crew)),
            parameters: BTreeMap::new(),
            sequence: 4,
            basis: Version {
                lineage: scope,
                zone: Id::new(scope, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: 1_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body,
            reflex: false,
        }
    }

    /// A hold site's new row for `act` on `crew`, its answer empty, as the engine writes it.
    fn kept_row(act: &Act, crew: Id) -> Vec<Effect> {
        vec![Effect {
            envelope: Envelope {
                sequence: 1,
                at: 0,
                cause: Cause::Intent(act.id),
                actor: Actor::Soul(act.soul),
                audience: replica::world_model::Audience::Everyone,
                node: crew,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: crew,
                    field: F_PARKED_LEAVES,
                    to: parked_value(&[(act.clone(), Value::Array(Vec::new()))]),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        }]
    }

    fn filled(effects: &[Effect]) -> Value {
        let Body::Changes(cs) = &effects[0].body else {
            panic!("changes")
        };
        let Change::Set { to, .. } = &cs[0].change else {
            panic!("a set")
        };
        to.clone()
    }

    /// A creator driving a body asks its leave (`answers` makes its act's Soul the body). At a hold site its row's
    /// answer is filled at the commit and read back as a Soul's own is: the leave is kept, never refused for its
    /// answer. One whose answer names another body is still refused.
    #[test]
    fn a_creator_driven_bodys_kept_leave_is_answered_as_a_souls_is() {
        let (intent, body, crew, creator) = (id(1), id(2), id(3), id(9));
        let act = Act {
            id: intent,
            soul: body,
            body,
            verb: Verb::Leave,
            target: Some(crew),
            params: BTreeMap::new(),
        };
        let answer = PendingLeaveAnswer {
            intent,
            body,
            key: vec![1],
            request: leave_request(Actor::Creator(creator), Some(body), crew),
        };
        let mut effects = kept_row(&act, crew);
        append_member_leave_answers(&mut effects, |i| (i == intent).then(|| answer.clone()))
            .expect("a creator-driven leave is kept with its answer");
        let rows =
            read_parked(&filled(&effects)).expect("the row reads back as a restart reads it");
        assert_eq!(rows.len(), 1);
        assert_eq!(leave_ids(&rows[0].0), leave_ids(&act));
        assert_eq!(rows[0].1, answer);
        // A Soul's own leave, as before.
        let soul = id(5);
        let own = Act {
            soul,
            ..act.clone()
        };
        let mut effects = kept_row(&own, crew);
        let answer_own = PendingLeaveAnswer {
            request: leave_request(Actor::Soul(soul), None, crew),
            ..answer.clone()
        };
        append_member_leave_answers(&mut effects, |_| Some(answer_own.clone())).unwrap();
        // Another body's request never answers this leave.
        let mut effects = kept_row(&act, crew);
        let other = PendingLeaveAnswer {
            body: id(6),
            ..answer
        };
        assert!(append_member_leave_answers(&mut effects, |_| Some(other.clone())).is_err());
    }
}

use sim::activity::carry::raise::{Raise, Spec};

enum ApproachWalk {
    Lead(Member, Id, Vec3, Quat),
    Passage(crate::assembly::Walk, Refusal),
}

enum ClearancePath {
    Continue,
    Travel(Id, Id, Vec3),
    Passage(crate::assembly::Walk),
}

fn up(spec: Spec, (at, q): (Vec3, Quat), feet: Vec3) -> R<Raise> {
    check_delta(feet, at)?;
    at.y.checked_sub(spec.half_thick)
        .ok_or_else(invalid_station)?;
    Raise::up(spec, at, q, feet)
}

fn at_member(m: &Member, crew: Id, verb: Verb, params: BTreeMap<u64, Value>) -> Act {
    Act {
        id: m.intent,
        soul: m.soul,
        body: m.body,
        target: Some(crew),
        verb,
        params,
    }
}

fn guide(carry: &Carry, center: Vec3, turn: Quat) -> R<(Vec3, Quat)> {
    let end = |d| {
        turn.rotate(carry.place_from_node([d, 0])?)
            .map_err(|_| invalid_station())
    };
    let front = end(carry.span / 2)?;
    let back = end(-carry.span / 2)?;
    let at = Vec3::new(center.x, 0, center.z)
        .plus(front)
        .map_err(|_| invalid_station())?;
    let axis = front.minus(back).map_err(|_| invalid_station())?;
    Ok((at, sim::activity::carry::yaw_toward([axis.x, axis.z])?))
}

impl Engine {
    pub(super) fn member_recovery_word(
        &self,
        tree: &Tree,
        crew: Id,
        body: Id,
        now: Micros,
    ) -> (Micros, Actor, Cause) {
        let current = || {
            let parent = member_parent(tree, crew)?;
            let ms = self.activities.everyone(crew)?;
            let soul = ms.iter().find(|m| m.body == body)?.soul;
            let (_, join) = self
                .follower_join(tree, body, soul)
                .filter(|x| x.0 == crew)?;
            let leave = [parent, crew]
                .into_iter()
                .find_map(|a| self.departures(tree, a, body, soul).first().map(|x| x.id));
            Some((soul, leave.unwrap_or(join)))
        };
        current().map_or((now, Actor::World, Cause::World), |(soul, id)| {
            (now, Actor::Soul(soul), Cause::Intent(id))
        })
    }

    /// #9230: crew `a` of build `parent`, when all it does is hold a seated part of the build's plan: its carry and
    /// its raise ended, no goal, its holds [`grips::HELD`] on the part. Its holds.
    fn kept_hold(&self, tree: &Tree, parent: Id, a: Id) -> Option<grips::Holds> {
        if member_parent(tree, a) != Some(parent)
            || goal_of(tree, a).is_some()
            || self.carries.contains_key(&a)
            || self.raising.contains_key(&a)
        {
            return None;
        }
        let h = holds_on(tree, a).filter(|h| h.phase == grips::HELD)?;
        let load = tree.handle(h.load).and_then(|n| tree.node(n))?;
        (load.slot().is_some() && load.parent() == self.build_parent(tree, parent)).then_some(h)
    }

    /// #9230: a member of build `parent` that holds a seated part and has asked to leave hands its hold to a free
    /// member. The build joins the free member nearest the part's other end to the holder's crew and walks it there
    /// under its own join; standing within a grip's reach with its hands free, its hold is written beside the
    /// leaver's. From then on the part is held by the two, and the leaver's leave, asked again as every kept leave
    /// is, goes through by the ordinary rule. No hold is let go before the other is written, so the part is never
    /// unheld. With nobody free, the build says so as its reason while it has no other
    /// (`member.holder-wanted`), and goes on with the work that does not need the leaver.
    #[allow(clippy::too_many_arguments)]
    fn hand_overs(
        &mut self,
        tree: &mut Tree,
        b: &mut crate::bodies::Bodies,
        (parent, plan): (Id, Id),
        (kind, members): (&Name, &[Member]),
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
        (todo, joins, assigned): Walks<'_>,
    ) {
        self.holders_in_way
            .retain(|crew, _| self.carries.contains_key(crew));
        let leaving = |e: &Self, tree: &Tree, m: &Member| {
            parked_leaves(tree, parent)
                .is_ok_and(|v| v.iter().any(|l| (l.body, l.soul) == (m.body, m.soul)))
                || e.held.get(&parent).is_some_and(|acts| {
                    acts.iter()
                        .any(|x| x.verb == Verb::Leave && (x.body, x.soul) == (m.body, m.soul))
                })
        };
        let mut wanted = None;
        for a in self.activities.ids() {
            let Some(h) = self.kept_hold(tree, parent, a) else {
                self.hand_overs.remove(&a);
                continue;
            };
            let crew: Vec<Member> = self
                .activities
                .members(a)
                .map(<[Member]>::to_vec)
                .unwrap_or_default();
            let holder = |body: Id| h.holds.iter().any(|g| g.body == body);
            // Whose hold is asked for by a put refused for it: while that is said again, or once its crew has set
            // its part down for it.
            if self
                .holds_asked
                .get(&a)
                .is_some_and(|(body, last, sticky)| {
                    !holder(*body) || (!sticky && now - last > HOLD_ASKED_FOR)
                })
            {
                self.holds_asked.remove(&a);
            }
            let asked = self.holds_asked.get(&a).map(|x| x.0);
            let Some(from) = crew
                .iter()
                .find(|m| holder(m.body) && (leaving(self, tree, m) || asked == Some(m.body)))
                .cloned()
            else {
                self.hand_overs.remove(&a);
                continue;
            };
            let goes = leaving(self, tree, &from);
            // Somebody else who stays holds it already. A leave goes through by itself. A holder in the way lets go
            // now, as a holder no longer needed does.
            if crew
                .iter()
                .any(|m| m.body != from.body && holder(m.body) && !leaving(self, tree, m))
            {
                self.hand_overs.remove(&a);
                if !goes {
                    let ask = Ask {
                        soul: from.soul,
                        intent: from.intent,
                        at: now,
                    };
                    let mut tr = tree.frozen();
                    let start = self.activities.stream.len();
                    let left =
                        self.leave_member(&mut tr, &mut b.runner.controller, ask, from.body, a);
                    if left.is_ok() {
                        let by = (now, Actor::Soul(from.soul), Cause::Intent(from.intent));
                        self.drop_grip(&mut tr, a, from.body, now, by);
                        self.collect(None);
                        *tree = tr;
                        self.holds_asked.remove(&a);
                        // It holds nothing now and is an idle member: the place passed over for it is tried again
                        // at once, and the build walks an idle member out of a part's way as it always does.
                        self.holds_released.insert(from.body);
                    } else {
                        self.activities.stream.truncate(start);
                        self.activities.next = tree.next();
                    }
                }
                continue;
            }
            let c = &b.runner.controller;
            let Some(ground) = c.body(from.body).map(|m| m.pose.frame.node) else {
                continue;
            };
            let (Some(half), Some(x)) = (
                self.half_width(tree, h.load),
                holding_stance::part_pose(tree, h.load, ground),
            ) else {
                continue;
            };
            // Where one stands to take the hold over, and on which end of the part its hands go. First the other end
            // from the holder's: where the part's entry stands a holder, else a hold's own stance. Then beside either
            // end, off the part's plane, within a grip's reach of the hands there. A place is taken only when no other
            // body stands in it, it is clear of the loose parts the build takes next, and the body may walk to it.
            let own = match h.holds.iter().find(|g| g.body == from.body) {
                Some(g) if g.hands[0].x + g.hands[1].x < 0 => -1,
                _ => 1,
            };
            let hands_at = |side: i64| grips::HOLD_HANDS.map(|y| Vec3::new(side * half.x, y, 0));
            let said = self.hold_said(tree, h.load, ground).ok().flatten();
            let loose: Vec<Way> = self
                .work_ways(tree, plan, ground)
                .unwrap_or_default()
                .into_iter()
                .filter(|([a, z], _)| a != z)
                .collect();
            let stance = |c: &Controller, body: Id| -> Option<(i64, Vec3)> {
                let size = body_class(c, body);
                let radius = size.radius_mm() * 1000;
                let hold = |side: i64| grips::Hold {
                    body,
                    grip: String::new(),
                    at: hands_at(side)[0],
                    hands: hands_at(side),
                };
                let mut places = Vec::new();
                if let Some(([l, r], across)) = said {
                    let s = if own > 0 { l } else { r };
                    let across = match across {
                        0 if s.z < 0 => -1,
                        0 => 1,
                        n => n,
                    };
                    places.extend(
                        grips::stance_said(&hold(-own), size, s, across).map(|(at, _)| (-own, at)),
                    );
                }
                places.extend(grips::stance_for(&hold(-own), size).map(|(at, _)| (-own, at)));
                for side in [-own, own] {
                    for z in [-1, 1] {
                        places.push((side, Vec3::new(side * half.x, 0, z * HOLD_BESIDE)));
                    }
                }
                let me = c.body(body)?;
                places.into_iter().find_map(|(side, at)| {
                    let p = x.point(at).ok()?;
                    let vacant = c.bodies().all(|o| {
                        o.id == body
                            || o.pose.frame.node != ground
                            || apart(o.pose.position, p) > radius + class_radius(c, o.id) * 1000
                    });
                    let off_loose = loose
                        .iter()
                        .all(|(way, _)| off_way(p, *way) >= radius + HOLD_OFF_LOOSE);
                    (vacant && off_loose && b.town.may_walk_to(me, p)).then_some((side, p))
                })
            };
            // Who takes it over: the one already sent, else the free member that stays nearest that place.
            let sent = self.hand_overs.get(&a).and_then(|(to, side, at)| {
                crew.iter()
                    .find(|m| m.body == *to && !leaving(self, tree, m))
                    .map(|m| (m.clone(), *side, *at))
            });
            let (to, side, stand) = match sent {
                Some(m) => m,
                None => {
                    self.hand_overs.remove(&a);
                    let free = members
                        .iter()
                        .filter(|m| {
                            !leaving(self, tree, m)
                                && self.activities.holder(m.body).is_none()
                                && !c.carried(m.body)
                                && c.body(m.body).is_some_and(|p| {
                                    p.pose.frame.slot.is_none() && p.pose.frame.node == ground
                                })
                                && !b.asking(m.body)
                                && b.moving(m.body).is_none_or(|id| id == m.intent)
                                && !assigned.contains(&m.body)
                                && !busy(parent, m.body)
                                && !todo.iter().any(|t| t.1 == m.body)
                                && hands_free(
                                    c,
                                    tree,
                                    &self.rules,
                                    h.load,
                                    std::iter::once((m.body, 2)),
                                )
                                .is_ok()
                        })
                        .filter_map(|m| {
                            let (side, at) = stance(c, m.body)?;
                            Some((apart(c.body(m.body)?.pose.position, at), m, side, at))
                        })
                        .min_by_key(|(d, m, _, _)| (*d, m.intent))
                        .map(|(_, m, side, at)| (m.clone(), side, at));
                    let Some((m, side, at)) = free else {
                        // A holder in the way has its reason said already: the put refused for it names it.
                        if !goes {
                            continue;
                        }
                        wanted.get_or_insert_with(|| {
                            refusal(
                                "member.holder-wanted",
                                format!(
                                    "{} holds {} and has asked to leave; no member is free to take its hold; next: a \
                                     member that ends its work takes it, or another Soul joins this build",
                                    show(from.body),
                                    show(h.load)
                                ),
                            )
                        });
                        continue;
                    };
                    let Some(revision) = self
                        .kinds
                        .iter()
                        .find(|k| &k.name == kind)
                        .map(|k| k.revision)
                    else {
                        continue;
                    };
                    let ask = Ask {
                        soul: m.soul,
                        intent: m.intent,
                        at: now,
                    };
                    let mut tr = tree.frozen();
                    let start = self.activities.stream.len();
                    self.activities.next = tr.next();
                    let any = Name::new(replica::activity::ANY).expect("any role");
                    let joined = self.activities.join(
                        &mut tr,
                        &mut self.mint,
                        &mut b.runner.controller,
                        ask,
                        m.body,
                        a,
                        &any,
                        revision,
                    );
                    if let Err(r) = joined {
                        self.activities.stream.truncate(start);
                        self.activities.next = tree.next();
                        wanted.get_or_insert(r);
                        continue;
                    }
                    *tree = tr;
                    self.collect(None);
                    self.hand_overs.insert(a, (m.body, side, at));
                    (m, side, at)
                }
            };
            let hands = hands_at(side);
            assigned.insert(to.body);
            let c = &b.runner.controller;
            let Some(feet) = c.body(to.body).map(|m| m.pose.position) else {
                continue;
            };
            let at = hands.map(|p| x.point(p).ok());
            let (Some(lo), Some(hi)) = (at[0], at[1]) else {
                continue;
            };
            let still = b.moving(to.body).is_none()
                && c.body(to.body).is_some_and(|p| p.linear == Vec3::ZERO);
            if stance_reaches(feet, &[], [lo, hi])
                && still
                && hands_free(c, tree, &self.rules, h.load, std::iter::once((to.body, 2))).is_ok()
            {
                // Its hold, beside the leaver's.
                let mut holds = h.clone();
                holds.holds.push(grips::Hold {
                    body: to.body,
                    grip: "hold".to_owned(),
                    at: hands[0],
                    hands,
                });
                self.activities.next = tree.next();
                let by = (now, Actor::Soul(to.soul), Cause::Intent(to.intent));
                match self.activities.carry_grips(tree, a, &holds, by) {
                    Ok(()) => self.collect(None),
                    Err(r) => eprintln!("worldd: a hold taken over was not written: {r}"),
                }
                continue;
            }
            if !todo.iter().any(|t| t.1 == to.body) {
                let q = sim::controller::facing_toward(stand, lo).unwrap_or(Quat::IDENTITY);
                todo.push((a, to.body, to.soul, ground, stand, q));
                joins.insert((a, to.body), to.intent);
            }
        }
        match wanted {
            Some(r) => {
                if self.holders_wanted.get(&parent) != Some(&r) {
                    self.holders_wanted.insert(parent, r);
                }
            }
            None => {
                if self.holders_wanted.remove(&parent).is_some()
                    && matches!(self.build_waits.get(&parent), Some(BuildWait::Refused(r, None)) if r.name == "member.holder-wanted")
                {
                    self.build_waits.remove(&parent);
                    self.build_wait(tree, parent, None, now);
                }
            }
        }
    }

    /// The membership rule itself decides how many grips are still needed.
    /// Try a single departure on a disposable tree. A needed holder stays, with no unseat request.
    fn release_workers(
        &mut self,
        tree: &mut Tree,
        b: &mut crate::bodies::Bodies,
        parent: Id,
        now: Micros,
        queued: &[Act],
    ) -> bool {
        for a in self.activities.ids() {
            // Leave a completed child in place for a direct request addressed to it this tick.
            if member_parent(tree, a) != Some(parent)
                || queued.iter().any(|act| act.target == Some(a))
                || goal_of(tree, a).is_some()
                || self.working(&b.runner.controller, a, now)
                || self.carries.contains_key(&a)
                || self.raising.contains_key(&a)
            {
                continue;
            }
            // #9230: a crew whose hold changes hands lets nobody go here: the one who hands it over leaves by its own
            // leave, and the one who takes it over is needed.
            if self.hand_overs.contains_key(&a) {
                continue;
            }
            let Some(m) = self.activities.members(a).and_then(|ms| ms.last()).cloned() else {
                continue;
            };
            let holds = holds_on(tree, a);
            if self.follower_join(tree, m.body, m.soul) != Some((a, m.intent))
                || self.kept.contains_key(&a)
                || holds
                    .as_ref()
                    .is_some_and(|h| !matches!(h.phase.as_str(), grips::HELD | grips::RELEASED))
            {
                continue;
            }
            if let Some(h) = holds.filter(|h| h.phase == grips::HELD)
                && let Some(load) = tree.handle(h.load).and_then(|n| tree.node(n))
                && load.slot().is_some()
                && load.parent() == self.build_parent(tree, parent)
            {
                // A seated part may still need its holder. Leave the hold and
                // its physical footprint alone, even if departure below fails.
                for hand in h.holds {
                    if let Some(worker) = self
                        .activities
                        .everyone(a)
                        .and_then(|ms| ms.iter().find(|w| w.body == hand.body))
                        && self.follower_join(tree, worker.body, worker.soul)
                            == Some((a, worker.intent))
                    {
                        b.release_vacated_pickup(parent, worker.body, worker.intent);
                    }
                }
            }
            let mut tr = tree.frozen();
            let from = self.activities.stream.len();
            let ask = Ask {
                soul: m.soul,
                intent: m.intent,
                at: now,
            };
            if self
                .leave_member(&mut tr, &mut b.runner.controller, ask, m.body, a)
                .is_ok()
            {
                let by = (now, Actor::Soul(m.soul), Cause::Intent(m.intent));
                self.drop_grip(&mut tr, a, m.body, now, by);
                self.collect(None);
                *tree = tr;
                return true;
            }
            self.activities.stream.truncate(from);
            self.activities.next = tree.next();
        }
        false
    }

    /// Use the very same foot and orientation admission as the actual raise.
    fn raise_here(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        part: Id,
        feet: Vec3,
    ) -> R<Option<Raise>> {
        let node = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .ok_or_else(|| refusal("part-missing", show(part)))?;
        let kind = plain(node.kind().as_str());
        let Some(&spec) = self.raise_specs.get(kind) else {
            return Ok(None);
        };
        let pose = node.place().ok_or_else(invalid_station)?;
        if self
            .loads
            .get(kind)
            .ok_or_else(invalid_station)?
            .lies_along(pose.orientation)?
            .is_none()
        {
            return Ok(None);
        }
        let geo = up(spec, (pose.position, pose.orientation), feet)?;
        match self.raise_slot(tree, ground, plan, slot, &geo, part) {
            Ok(_) => Ok(Some(geo)),
            Err(r) if r.name == "raise.not-at-slot" => Ok(None),
            Err(r) => Err(r),
        }
    }

    fn member_raise_lay(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        kind: &str,
        spec: Spec,
    ) -> R<(Vec3, Quat)> {
        let (ph, gh) = tree
            .handle(plan)
            .zip(tree.handle(ground))
            .ok_or_else(invalid_station)?;
        let node = tree.node(ph).ok_or_else(invalid_station)?;
        let pk = node.kind().as_str();
        let entry = self
            .entries
            .get(plain(pk))
            .and_then(|e| e.get("slots"))
            .and_then(Json::obj)
            .and_then(|s| s.get(usize::try_from(slot.checked_sub(1)?).ok()?))
            .ok_or_else(|| refusal("slot.unknown", slot.to_string()))?;
        let yaw = match entry.1.get("approach_mdeg") {
            None | Some(Json::Int(0)) => 0,
            Some(Json::Int(180_000)) if spec.symmetric => 180_000,
            _ => return Err(refusal("raise.approach", "a reverse lay needs symmetry")),
        };
        let world =
            sim::ground::scene::xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        let rot = crate::assembly::slot_turn(
            &self.asm.as_ref().ok_or_else(invalid_station)?.slot_turns,
            pk,
            slot,
        )?;
        let at = sim::ground::scene::slot_points(tree, ph, gh)
            .map_err(|e| refusal("part-pose", e))?
            .into_iter()
            .find(|x| x.0 == slot)
            .ok_or_else(invalid_station)?
            .1;
        let lie = world
            .rot
            .then(rot)
            .and_then(|q| q.then(Quat::from_yaw_mdeg(yaw)?))
            .and_then(|q| q.then(Quat::new(759_250_125, -759_250_125, 0, 0)?))
            .map_err(|_| invalid_station())?;
        let foot = station_distance(self.entries.get(kind), "member_raise_foot_mm")?.unwrap_or(0);
        let off = lie
            .rotate(Vec3::new(0, foot, 0))
            .map_err(|_| invalid_station())?;
        let p = at
            .plus(Vec3::new(off.x, spec.half_thick, off.z))
            .map_err(|_| invalid_station())?;
        check_delta(at, p)?;
        Ok((p, lie))
    }

    fn member_part(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) -> R<Option<ApproachWalk>> {
        let c = &b.runner.controller;
        let stale = || refusal("member.work-changed", show(crew));
        let parent = member_parent(tree, crew).ok_or_else(stale)?;
        // #9144: a part whose raise was given up and stopped held where it leans (a body stood where it would lie) is
        // laid down by the build, since no joined Soul asks it: asked on each pass as its first member would. Refused
        // while the body still stands there (`raise.lower-blocked`), that is the build's wait.
        if let Some(part) = self.raise_given_up_held(crew) {
            let m = self
                .activities
                .members(crew)
                .and_then(|ms| ms.first().cloned())
                .ok_or_else(stale)?;
            let a = at_member(
                &m,
                crew,
                Verb::Lower,
                BTreeMap::from([(1, part.to_value())]),
            );
            self.act(
                tree,
                &mut b.runner.controller,
                &mut b.slots,
                &b.town,
                &a,
                now,
            )?;
            return Ok(None);
        }
        if self.working(c, crew, now) || self.raise_parked(crew) || self.kept.contains_key(&crew) {
            // #8717: nothing is asked of this crew on this pass, so nothing is said of its settling either. A crew
            // whose carry is broken off and kept is not counted either: that break-off sets the part down (part 1b).
            let broken_off = self.kept.contains_key(&crew);
            if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
                if broken_off {
                    asm.unstalled(crew);
                }
            }
            return Ok(None);
        }
        let (plan, _) = self.scope(tree, parent).ok_or_else(stale)?;
        let hands = self.activities.members(crew).ok_or_else(stale)?;
        let (goal, slot) = goal_of(tree, crew).ok_or_else(stale)?;
        // #8717 part 1b: the world has asked this crew's part set down and its place is passed over. Nothing more is
        // asked of the crew for that place while it is: no put, no second set-down as the part goes down, and the part
        // is not taken up again. The build says why.
        if let Some(said) = self.asm.as_ref().and_then(|a| a.skipped(plan, slot)) {
            return Err(said.refusal.clone());
        }
        let m = hands.first().ok_or_else(stale)?.clone();
        let (ground, front) = stands(c, m.body)?;
        let carry = self.carries.get(&crew);
        let stock = carry
            .map(|k| k.board)
            .or_else(|| named_load(tree, crew))
            .ok_or_else(stale)?;
        if hands.iter().any(|h| private(tree, plan, stock, h.soul)) {
            return Err(refusal("object.private", ""));
        }
        let node = |id| tree.node(tree.handle(id)?);
        let n = node(stock).ok_or_else(stale)?;
        let kind = plain(n.kind().as_str());
        let load = self.loads.get(kind).ok_or_else(stale)?;
        let asm = self.asm.as_ref().ok_or_else(stale)?;
        if plan != goal
            || hands.len() != load.crew as usize
            || node(plan).and_then(|n| n.parent()) != Some(ground)
            || hands.iter().any(|h| {
                self.follower_join(tree, h.body, h.soul) != Some((crew, h.intent))
                    || c.carried(h.body)
                    || c.body(h.body).is_none_or(|body| {
                        body.pose.frame.node != ground || body.pose.frame.slot.is_some()
                    })
            })
        {
            return Err(stale());
        }
        asm.goal_admits(tree, &self.rules, plan, slot, Some(stock))?;
        let waits = asm.structure().waits(tree, plan).ok_or_else(stale)?;
        if !waits.get(&slot).is_some_and(Vec::is_empty) {
            return Err(refusal("member.support-missing", show(stock)));
        }
        if carry.is_some() && self.working_part(tree, c, crew, now).is_none() {
            return Err(stale());
        }
        // #9201: the leader's walk with the part lifted, counted while it comes no nearer its place. Given up (by this
        // count, by the place walker, or held up), nothing more walks: the world asks the ordinary set-down below.
        let led_goal = self
            .led
            .get(&crew)
            .filter(|l| l.walk == m.intent && l.front == m.body)
            .and_then(|l| l.goal);
        let mut given_up = None;
        if carry.is_some() {
            // The count starts only while the walk is going or waits to be tried again: a leader that has arrived, or
            // whose crew waits on a refused put (#8717 counts that), is not stalled on its way. Once the build has said
            // it, the count runs on through the pause between a walk given up and the next.
            let said = self
                .led_stalls
                .get(&crew)
                .is_some_and(|l| led_stalled(l.2, now) > Stalled::Going);
            match led_goal.filter(|g| {
                apart(front, *g) > skills::route::AT_SPOT
                    && (said
                        || walking.contains(&(crew, m.body))
                        || b.retrying_place(crew, m.body, *g))
            }) {
                Some(goal) => {
                    let seen = led_seen(
                        self.led_stalls.get(&crew).copied(),
                        goal,
                        apart(front, goal),
                        now,
                    );
                    self.led_stalls.insert(crew, seen);
                }
                None => {
                    self.led_stalls.remove(&crew);
                }
            }
            let wait = self.build_waits.get(&crew);
            if !mark_stands(wait, m.intent) {
                self.held_over.remove(&crew);
            }
            match wait {
                Some(BuildWait::Held(join, at, r)) if *join == m.intent => {
                    // Held up by a body that is not of the crew, the crew holds: such a body may go by. The way clear
                    // of it, the walk is asked again; after [`LED_SAID`] it is given up as any other. Held up by what
                    // does not leave by itself (a seated part, the ground, one of the crew), it is given up at once.
                    let by = self.held_by.get(&crew).copied().and_then(|(id, since)| {
                        Some((id, c.body(id)?.pose.position, since.unwrap_or(now)))
                    });
                    let clear = |(id, at): (Id, Vec3)| {
                        hands.iter().all(|h| {
                            c.body(h.body).is_none_or(|p| {
                                apart(p.pose.position, at)
                                    > (class_radius(c, h.body) + class_radius(c, id)) * 1000
                                        + HELD_CLEAR
                            })
                        })
                    };
                    // Given up only once the walk asked again from where the crew stands is the same walk (below):
                    // another approach from here is walked first.
                    match by {
                        Some((id, p, _)) if clear((id, p)) => {
                            self.held_by.remove(&crew);
                            self.held_over.remove(&crew);
                            self.build_waits.remove(&crew);
                        }
                        _ if self.held_over.remove(&crew) => {
                            self.held_by.remove(&crew);
                            given_up = Some((*at, r.clone()));
                        }
                        _ => {}
                    }
                }
                Some(BuildWait::Off {
                    join,
                    body,
                    node,
                    at,
                }) if *join == m.intent => {
                    given_up = Some((*at, off_place(*body, *node, *at, None, false)));
                }
                _ => {}
            }
            if given_up.is_none()
                && let Some(&(goal, _, since)) = self.led_stalls.get(&crew)
                && led_stalled(since, now) == Stalled::GivenUp
            {
                given_up = Some((goal, led_held_up(m.body, goal, LED_GIVEN_UP / 1_000_000)));
            }
        } else {
            self.led_stalls.remove(&crew);
            self.led_near.remove(&crew);
            self.held_over.remove(&crew);
        }
        // Who stood nearest the part's way as the walk was given up, of those that are no members of the build: no
        // cause is claimed, the place is tried again once that body has moved.
        if given_up.is_some() && !self.led_near.contains_key(&crew) {
            let near = self.carried_way(tree, crew).and_then(|(ground, ways)| {
                let (way, half) = *ways.first()?;
                let members = self.activities.members(parent).unwrap_or_default();
                c.bodies()
                    .filter(|o| o.pose.frame.node == ground && o.pose.frame.slot.is_none())
                    .filter(|o| !members.iter().any(|m| m.body == o.id))
                    .map(|o| (off_way(o.pose.position, way), o.id, o.pose.position))
                    .filter(|(off, id, _)| *off <= half + class_radius(c, *id) * 1000 + LED_NEAR)
                    .min_by_key(|(off, id, _)| (*off, *id))
                    .map(|(_, id, at)| (id, at))
            });
            self.led_near.insert(crew, near);
        } else if given_up.is_none() {
            self.led_near.remove(&crew);
        }
        if given_up.is_none()
            && walking.contains(&(crew, m.body))
            && let Some(led) = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
            && let Some(goal) = led.goal
        {
            let (_, axis) = led.turn.ok_or_else(stale)?;
            let face = sim::activity::carry::yaw_toward(axis)?;
            // The child actually started this lead under the current join.
            // Its followers move with the part, leaving the pickup behind.
            // A failed start or a holder of another support keeps its spot.
            for h in hands.iter().skip(1) {
                b.release_pickup(parent, h.body, h.intent);
            }
            if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
            }
            return Ok(Some(ApproachWalk::Lead(m, ground, goal, face)));
        }
        if given_up.is_none()
            && hands.iter().any(|h| {
                busy(crew, h.body)
                    || b.asking(h.body)
                    || b.moving(h.body).is_some()
                    || c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                    || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
            })
        {
            // #8717: the crew holds its part, its leader's walk is over, and a carrier is still on its way to its
            // place by the part. Past [`SETTLING_SAID`] the build says so, the reason alone. The carrier goes on all
            // the same: saying is not giving up. Whenever that is not so, nothing is kept of it.
            let still = |id: Id| c.body(id).filter(|p| p.linear != Vec3::ZERO);
            if carry.is_some()
                && !walking.contains(&(crew, m.body))
                && let Some(mover) = hands.iter().find_map(|h| still(h.body))
                && let Some(asm) = self.asm.as_mut()
            {
                let waited = asm.settling(crew, now);
                if waited >= SETTLING_SAID && asm.short(crew).is_none() {
                    // No fact is stated: what keeps the carrier from its place is not tested here.
                    let refusal = refusal(
                        "member.crew-settling",
                        format!(
                            "{} holds its crew's part and has not come to its place by it for {} s",
                            show(mover.id),
                            waited / 1_000_000
                        ),
                    );
                    let tested = None;
                    asm.say_short(crew, crate::assembly::Stated { refusal, tested });
                }
            } else if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
            }
            return Ok(None);
        }
        if let Some(asm) = self.asm.as_mut() {
            asm.settled(crew);
        }
        let back = stands(&b.runner.controller, hands.get(1).ok_or_else(stale)?.body)?.1;
        let c = &mut b.runner.controller;
        let standing = hands
            .iter()
            .map(|h| (h.body, h.intent, stands(c, h.body).ok().map(|s| s.1)))
            .collect();
        let mut act = |e: &mut Self, verb, params| {
            let a = at_member(&m, crew, verb, params);
            e.act(tree, c, &mut b.slots, &b.town, &a, now)
        };
        // #9201: the walk given up, the part is set down where it is and its place passed over, as a stalled put's is
        // (#8717 part 1b). A set-down refused (a body where the part would rest) leaves the crew holding: that refusal
        // is the build's wait, asked again each pass.
        if let Some((_, why)) = given_up {
            act(self, Verb::SetDown, BTreeMap::new())?;
            if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                return Err(why);
            }
            self.led_stalls.remove(&crew);
            self.led.remove(&crew);
            let near = self.led_near.remove(&crew).flatten();
            let joins = self
                .activities
                .members(parent)
                .map(|ms| ms.iter().map(|m| m.intent).collect())
                .unwrap_or_default();
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            let reason = crate::assembly::Stated {
                refusal: why,
                tested: near.map(|(body, _)| sim::activity::Tested::Body(body)),
            };
            return Err(asm.skip(
                tree,
                (plan, slot),
                reason,
                joins,
                near.map(|(_, at)| at),
                now,
            ));
        }
        let Some(carry) = carry else {
            if n.parent() != Some(ground) || n.slot().is_some() {
                return Err(stale());
            }
            let mut params = BTreeMap::from([(1, stock.to_value())]);
            let verb = if self
                .raise_here(tree, ground, (plan, slot), stock, front)?
                .is_some()
            {
                params.extend([(4, plan.to_value()), (5, Value::Uint(slot))]);
                Verb::Raise
            } else {
                Verb::Take
            };
            act(self, verb, params)?;
            return Ok(None);
        };
        let (center, turn) = carry.node_at(front, back)?;
        let load = &carry.load;
        let orientation = turn.then(load.turn).map_err(|_| invalid_station())?;
        let pos = center
            .minus(Vec3::new(0, load.carried, 0))
            .and_then(|p| p.plus(Vec3::new(0, load.rest, 0)))
            .and_then(|p| p.minus(orientation.rotate(load.middle)?))
            .map_err(|_| invalid_station())?;
        let actual = (pos, orientation);
        let (point, face) = if let Some(&spec) = self.raise_specs.get(kind)
            && load.lies_along(actual.1)?.is_some()
        {
            let lay = self.member_raise_lay(tree, ground, (plan, slot), kind, spec)?;
            let proposed = up(spec, lay, front)?;
            self.raise_slot(tree, ground, plan, slot, &proposed, stock)?;
            lay.1
                .rotate(load.middle)
                .and_then(|v| lay.0.plus(v))
                .map_err(|_| invalid_station())?;
            let (center, turn) = load.lying(lay)?;
            let (at, face) = guide(carry, center, turn)?;
            let geo = up(spec, actual, front)?;
            let admitted = self.raise_slot(tree, ground, plan, slot, &geo, stock);
            if apart(actual.0, lay.0) <= skills::route::AT_SPOT
                && actual.0.y == lay.0.y
                && admitted.is_ok()
            {
                act(self, Verb::SetDown, BTreeMap::new())?;
                return Ok(None);
            }
            if apart(front, at) <= skills::route::AT_SPOT {
                let axis = face
                    .rotate(Vec3::new(1_000_000, 0, 0))
                    .map_err(|_| invalid_station())?;
                let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                act(self, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
                if !self.turning_crew(c, crew) {
                    return Err(admitted
                        .err()
                        .unwrap_or_else(|| refusal("raise.not-at-slot", show(stock))));
                }
                return Ok(None);
            }
            (at, face)
        } else {
            let asked = crate::assembly::Asked {
                part: stock,
                goal: (plan, slot),
                held: actual.0,
                crew: standing,
            };
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            asm.approaches.remove(&crew);
            // #8717: a put let begin and turned back each time is not asked for ever.
            let given_up = asm.given_up(crew);
            let r = if let Some((why, _)) = &given_up {
                why.refusal.clone()
            } else {
                asm.unstate(crew);
                // #9186: a put refused after a search is asked again once a second while its crew is where it was, and
                // while that search goes on the build says what the last one ended with. A first search that goes on
                // says nothing yet, and nothing is counted for it.
                if let Some(r) = asm.kept_put(crew, &asked, now, false) {
                    r
                } else {
                    let put = BTreeMap::from([(1, plan.to_value()), (2, Value::Uint(slot))]);
                    let r = act(self, Verb::Put, put);
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    match r {
                        Ok(()) => {
                            asm.let_begin(crew, now);
                            return Ok(None);
                        }
                        Err(r) if r.name == crate::assembly::SEARCHING => {
                            match asm.kept_put(crew, &asked, now, true) {
                                Some(r) => r,
                                None => return Ok(None),
                            }
                        }
                        Err(r) => {
                            asm.keep_put(crew, asked, &r, now);
                            r
                        }
                    }
                }
            };
            // #8717 part 1b: a put refused for what is at rest and cannot be carried away is counted from its first
            // refusal, and again only when the part is nearer its place than it has been. When its time is up the
            // world asks the ordinary set-down, and the place is passed over once the part is on its way down. A
            // set-down that is refused leaves the crew holding: that refusal is then the build's wait, asked again
            // each pass.
            let off = tree
                .handle(plan)
                .zip(tree.handle(ground))
                .and_then(|(th, gh)| sim::ground::scene::slot_points(tree, th, gh).ok())
                .and_then(|v| v.into_iter().find(|(k, _)| *k == slot))
                .map_or(i64::MAX, |(_, p)| apart(actual.0, p));
            // #8717 part 2: a body in the way, or a thing that can be carried away, is counted the same way for a
            // minute ([`crate::assembly::STALLED_CLEARABLE`]): the body may walk off or a Soul take the thing. So is a
            // refusal that states no fact: what would clear it is not known, and no crew holds its part for good.
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            let tested = match &given_up {
                Some((why, _)) => why.tested,
                None => asm.tested(crew, &r),
            };
            let cause = crate::assembly::Stall::of(tested);
            // #9230: the body in the way is a member that only holds a seated part of this build. It will not walk
            // off by itself, so its hold is asked to change hands ([`Engine::hand_overs`]): a free member takes it at
            // once; with none free for [`HOLDER_IN_WAY`], this crew sets its part down, and one of its two does.
            let in_way = match tested {
                Some(sim::activity::Tested::Body(body)) => self
                    .activities
                    .holder(body)
                    .filter(|a| {
                        self.kept_hold(tree, parent, *a)
                            .is_some_and(|h| h.holds.iter().any(|g| g.body == body))
                    })
                    .map(|a| (a, body)),
                _ => None,
            };
            let held_up = match in_way {
                Some((a, body)) => {
                    let sticky = self.holds_asked.get(&a).is_some_and(|x| x.0 == body && x.2);
                    self.holds_asked.insert(a, (body, now, sticky));
                    let since = self.holders_in_way.entry(crew).or_insert((body, now));
                    if since.0 != body {
                        *since = (body, now);
                    }
                    now - since.1 >= HOLDER_IN_WAY
                }
                None => {
                    self.holders_in_way.remove(&crew);
                    false
                }
            };
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            if given_up.is_some()
                || held_up
                || asm.stalls(crew, now, cause, off, skills::route::AT_SPOT)
            {
                // Refused where it is, the crew holds on: a put given up may have its way clear by now, so it is asked
                // again. Not while its landing is still being judged, which is no refusal.
                if let Err(why) = act(self, Verb::SetDown, BTreeMap::new()) {
                    if let Some(asm) = self.asm.as_mut() {
                        asm.ask_again(crew);
                    }
                    return Err(why);
                }
                // Taken is not yet going down: where the part would rest is judged off the clock first, and a member's
                // join is no open request, so nothing runs that set-down again but this pass, which asks it again.
                if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                    return Err(r);
                }
                let members = self.activities.everyone(parent).unwrap_or_default();
                let joins = members.iter().map(|m| m.intent).collect();
                // Where the body in the way stood at that refusal, when the reason names one (#8717 part 2). One of the
                // build's own members, in this crew or not, is not waited for: the world itself walks
                // one with empty hands out of the way where it can, and nothing sends another anywhere.
                // #9230: but a member that only holds is: its hold changes hands and it steps clear, and the place is
                // tried again once it has.
                if let Some((a, body)) = in_way {
                    self.holds_asked.insert(a, (body, now, true));
                }
                self.holders_in_way.remove(&crew);
                let stood = match (tested, given_up) {
                    (Some(sim::activity::Tested::Body(body)), _)
                        if members.iter().any(|m| m.body == body) && in_way.is_none() =>
                    {
                        None
                    }
                    (_, Some((_, stood))) => stood,
                    (Some(sim::activity::Tested::Body(body)), None) => {
                        b.runner.controller.body(body).map(|m| m.pose.position)
                    }
                    _ => None,
                };
                let asm = self.asm.as_mut().ok_or_else(stale)?;
                let reason = crate::assembly::Stated { refusal: r, tested };
                return Err(asm.skip(tree, (plan, slot), reason, joins, stood, now));
            }
            let Some(hint) = self
                .asm
                .as_ref()
                .and_then(|a| a.approaches.get(&crew))
                .filter(|h| h.part == stock && h.goal == (plan, slot))
            else {
                return Err(r);
            };
            let (at, face) = match hint.approach {
                crate::assembly::Approach::Passage(w) => {
                    return Ok(Some(ApproachWalk::Passage(w, r)));
                }
                crate::assembly::Approach::Straight(at) => {
                    let d = front.minus(back).map_err(|_| invalid_station())?;
                    (at, sim::activity::carry::yaw_toward([d.x, d.z])?)
                }
                crate::assembly::Approach::Feed(at, q) => {
                    guide(self.carries.get(&crew).ok_or_else(stale)?, at, q)?
                }
            };
            if apart(front, at) <= skills::route::AT_SPOT {
                return Err(r);
            }
            (at, face)
        };
        match self.build_waits.get(&crew) {
            Some(BuildWait::Off { join, node, at, .. })
                if (*join, *node, *at) == (m.intent, ground, point) =>
            {
                return Ok(None);
            }
            Some(BuildWait::Held(join, at, _)) if (*join, *at) == (m.intent, point) => {
                // #9201: the same walk again would be held up again. For a body that may go by the crew holds up to
                // [`LED_SAID`]; else, and after that, the walk is given up on the next pass.
                match self.held_by.get(&crew).copied() {
                    Some((id, since)) if now - since.unwrap_or(now) < LED_SAID => {
                        self.held_by.insert(crew, (id, Some(since.unwrap_or(now))));
                    }
                    _ => {
                        self.held_over.insert(crew);
                    }
                }
                return Ok(None);
            }
            _ => {}
        }
        check_delta(front, point)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        Ok(Some(ApproachWalk::Lead(m, ground, point, face)))
    }
}
