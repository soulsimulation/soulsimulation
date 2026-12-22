//! Steps authorized by a current activity membership. The next step is read from the world and its entry;
//! a member's join remains the cause of each world-authored move until that member leaves.
use super::*;

/// How long a crew that holds its part may have a carrier still on its way to its place by it before its build says
/// so, µs of world time (#8717): the carrier goes on, and the build says why it waits.
const SETTLING_SAID: Micros = 5_000_000;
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
/// A first sample well before the settling notice. Renew it when the lead makes progress.
const LED_SAMPLE: Micros = 1_000_000;

/// Distance left to a carried place once the leader stops, using the offset
/// the accepted Follow ends at (including a turn or an extended span).
fn follow_gap(
    order: &sim::orders::What,
    front: Id,
    at: Vec3,
    here: Vec3,
    occupied: bool,
) -> Option<(i64, Vec3)> {
    let sim::orders::What::Follow {
        leader,
        at: Some(offset),
        turn,
        ..
    } = order
    else {
        return None;
    };
    if occupied || *leader != front {
        return None;
    }
    let [dx, dz] = turn.map_or(*offset, |(_, end)| end);
    let goal = at.plus(Vec3::new(dx, 0, dz)).ok()?;
    let gap = apart(here, goal);
    (gap > skills::close::THERE).then_some((gap, goal))
}

#[test]
fn i9242_only_a_follower_short_of_its_own_place_counts() {
    let front = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let order = sim::orders::What::Follow {
        leader: front,
        band: (0, 0),
        beside: None,
        at: Some([-500_000, 0]),
        turn: Some(([0, 0], [0, 500_000])),
    };
    let gap = |z, busy| follow_gap(&order, front, Vec3::ZERO, Vec3::new(0, 0, z), busy);
    assert_eq!(gap(500_000, false), None);
    assert_eq!(gap(500_000 - skills::close::THERE, false), None);
    assert_eq!(gap(0, true), None);
    assert_eq!(gap(0, false), Some((500_000, Vec3::new(0, 0, 500_000))));
}

/// `mover` carries its crew's part and has not come to its place by it, `waited` µs since.
fn unsettled(mover: Id, waited: Micros) -> Refusal {
    refusal(
        "member.crew-settling",
        format!(
            "{} holds its crew's part and has not come to its place by it for {} s",
            show(mover),
            waited / 1_000_000
        ),
    )
}

/// `r` with who stands beside the way it tells of, where somebody does (#9242): a fact, not a cause.
fn beside_its_way(mut r: Refusal, near: Option<Id>) -> Refusal {
    if let Some(id) = near {
        r.detail = format!("{}; {} stands beside its way", r.detail, show(id));
    }
    r
}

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
/// How long a working place a body kept a member off is left before it is tried again though that body has not moved,
/// µs of world time (#9185): only while its build has nothing else to do.
const STATION_AGAIN: Micros = 60_000_000;

/// Where `body` stands over the ground now, µm: one in a seat at that seat's point where the seat is, so a chair carried
/// off with its sitter takes the sitter along (#9185).
fn stands_at(tree: &Tree, entries: &Json, c: &Controller, body: Id, now: Micros) -> Option<Vec3> {
    let (_, [x, z]) = feet_of(tree, entries, &c.body(body)?.pose, now);
    Some(Vec3::new(x, 0, z))
}

/// What kept a member off its working place once the walk to it was given up (#9185), and when it is tried again: as
/// soon as the body it names has moved, and by [`Until`].
#[derive(Clone, PartialEq, Eq)]
pub(super) struct KeptOff {
    /// The body on the place, standing or in a seat there, else the one across the straight way to it. None when the
    /// world sees none, or only one in a closed container, which is never named.
    by: Option<InTheWay>,
    until: Until,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct InTheWay {
    body: Id,
    /// Where it stood or sat, over the ground ([`stands_at`]).
    stood: Vec3,
    /// A member of the build: the world walks it, and nobody is asked to.
    member: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Until {
    /// No walk leads there over the ground: something at rest is there, a seat as well as a wall. Tried again once the
    /// ground there has changed so that one does ([`leads_to`]); until then it is stated once, whatever else on that
    /// ground changes.
    Ground,
    /// A walk does lead there: tried again at this time at the latest.
    At(Micros),
    /// Only nearby ground is usable. Remember an occupant for movement
    /// independently of whether it can be named in a public wait.
    Near(Micros, Option<InTheWay>),
}

impl KeptOff {
    /// Whether what kept it has changed: the body it names has moved off or is gone, by the rule a passed-over place
    /// is tried again by ([`crate::assembly::moved_off`]), or the ground `leads` there now.
    fn changed(&self, leads: impl FnOnce() -> bool, body_at: impl Fn(Id) -> Option<Vec3>) -> bool {
        let moved = match self.until {
            Until::Near(_, kept) => kept,
            _ => self.by,
        }
        .is_some_and(|w| crate::assembly::moved_off(w.stood, body_at(w.body)));
        moved || (self.until == Until::Ground && leads())
    }

    /// Whether its time is up.
    fn due(&self, now: Micros) -> bool {
        matches!(self.until, Until::At(again) | Until::Near(again,_) if now >= again)
    }

    /// The body it names, as the fact a refusal was tested against.
    fn tested(&self) -> Option<sim::activity::Tested> {
        self.by.map(|w| sim::activity::Tested::Body(w.body))
    }
}

/// A working place of a build that a member was kept off (#9185): the build does what needs another place meanwhile. In
/// memory only: after a restart the place is simply tried. `body` was kept off it; `joins`: the build's members then,
/// of whom another may reach it.
pub(super) struct StationOff {
    body: Id,
    node: Id,
    at: Vec3,
    kept: KeptOff,
    joins: BTreeSet<Id>,
    said: Refusal,
}

/// Whether the ground leads `body` to `at` on `node` for its size, by the map as it is now: two lookups in it. Yes of a
/// body that is gone, for the next one to find out.
fn leads_to(b: &crate::bodies::Bodies, body: Id, node: Id, at: Vec3) -> bool {
    b.runner
        .controller
        .body(body)
        .is_none_or(|m| m.pose.frame.node == node && b.town.may_walk_to(m, at))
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

/// [`off_place`] for a crew whose walk with its part is given up (#9201): what kept its leader off, and the body that
/// names, with where it stood, as the fact stated beside it: both say the same one. A member of the build is
/// left anonymous, for nobody is asked to move it. When the place is tried again is said by what passes it over
/// ([`crate::assembly::Assembly::skip`]).
fn off_given_up(kept: &KeptOff, public: impl Fn(Id) -> bool) -> (Refusal, Option<(Id, Vec3)>) {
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
        (None, Until::At(_)) => format!("{place}, though the ground leads there"),
    };
    let named = kept.by.filter(|w| !w.member).map(|w| (w.body, w.stood));
    (refusal("member.place-unreachable", detail), named)
}

fn off_place(body: Id, node: Id, at: Vec3, kept: &KeptOff) -> Refusal {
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
                Until::Ground => "the ground there has changed",
                Until::At(_) | Until::Near(_, _) => "a minute on",
            };
            let next = match w.member {
                true => String::new(),
                false => format!(" Next, {by} moves away."),
            };
            format!("{place}: {by} is in the way. {WAIT} once {by} has moved, or {or}.{next}")
        }
        (None, Until::Ground) => format!(
            "{place}: no ground leads there for it. {WAIT} once the ground there has changed or a member joins or leaves. Next, clear the place, or let another worker join."
        ),
        (None, Until::Near(..)) => format!(
            "{place}, though there is standing room nearby on the map. {WAIT} within a minute."
        ),
        (None, Until::At(_)) => {
            format!("{place}, though the ground leads there. {WAIT} a minute on.")
        }
    };
    refusal("member.place-unreachable", detail)
}

/// The work `choose` gives without the working places in `off` (#9185): one that needs such a place is passed over
/// for the next, a part and its place at a time (what `choose` is told to avoid). With nothing else to do, a place
/// whose time is up is tried again; else the first such place's reason is the build's.
fn around_stations(
    off: &[StationOff],
    now: Micros,
    choose: impl Fn(&BTreeSet<(u64, Id)>) -> R<Work>,
    crossing: impl Fn(&Work) -> Option<crate::assembly::Stated>,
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
                    && work.1.iter().any(|(n, p, _)| (*n, *p) == (s.node, s.at))
            });
            match (kept, work.0) {
                (Some(s), Some((part, slot))) if avoid.insert((slot, part)) => {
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
    /// What kept `body`, a member of `build`, off its place `at` on `node` as its walk there was given up (#9185), read
    /// once then: whether the ground leads there for its size, then the bodies over that ground: the nearest on the place
    /// within the room the two keep, else, where the ground leads there, the nearest within that room of the straight way.
    /// Where no walk leads to the exact point, check the seat there first. For a station with
    /// nearby usable points, name a standing bystander only if it keeps all of those points.
    fn kept_off(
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
            .map(|m| m.pose.position);
        let size = body_class(c, body);
        let members = self.activities.members(build).unwrap_or_default();
        // One in a seat too, which [`Controller::bodies`] leaves out.
        let over: Vec<(Id, Vec3, i64)> = c
            .ids()
            .filter_map(|id| c.body(id))
            .filter(|o| o.id != body && (from.is_some() || o.pose.frame.slot.is_some()))
            .filter_map(|o| {
                let (floor, [x, z]) = feet_of(tree, &self.entries, &o.pose, now);
                let room = size.apart_mm(body_class(c, o.id)) * 1000;
                (floor == node).then_some((o.id, Vec3::new(x, 0, z), room))
            })
            .collect();
        let nearest = |to: Vec3, met: &dyn Fn(Vec3, i64) -> bool| {
            over.iter()
                .filter(|(id, p, room)| {
                    met(*p, *room) && shown_as(tree, Some(&self.closed), *id) == *id
                })
                .min_by_key(|(id, p, _)| (apart(*p, to), *id))
                .map(|&(id, stood, _)| InTheWay {
                    body: id,
                    stood,
                    member: members.iter().any(|m| m.body == id),
                })
        };
        let on_it = nearest(at, &|p, room| apart(p, at) < room);
        // Only an ordinary station can use the nearby places. Once per
        // refusal, at most two fine rings. These lookups grant no walk.
        if station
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
            };
        }
        KeptOff {
            by: on_it.or_else(|| {
                let from = from?;
                nearest(from, &|p, room| turning::near_chord(from, at, p, room))
            }),
            until: match from {
                Some(_) => Until::At(now + STATION_AGAIN),
                None => Until::Ground,
            },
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
        b: &mut crate::bodies::Bodies,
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
                self.walked(
                    live,
                    &mut b.runner.controller,
                    body,
                    join,
                    now,
                    true,
                    Some((node, point)),
                    heading,
                );
                if let Some(w) = self.leave_walks.get(&activity)
                    && w.waypoint == Some(point)
                    && w.owner.2 == join
                    && let Some(leg) = self.led.get_mut(&activity)
                    && (leg.front, leg.walk, leg.goal) == (body, join, Some(point))
                {
                    leg.departure = Some(w.intent);
                    b.departure_started(key, join, point, w.intent);
                }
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
    fn member_crew_kind(&self, kind: &Name) -> Name {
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
    fn part_stands(&self, tree: &Tree, part: Id) -> bool {
        tree.handle(part)
            .and_then(|h| tree.node(h))
            .zip(self.asm.as_ref())
            .is_some_and(|(n, asm)| asm.structure().stands(n.kind().as_str()))
    }

    /// How many hold a standing part of kind `kind` (its entry's `hold_crew`), two when it says nothing.
    fn hold_count(&self, kind: &str) -> usize {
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
    fn member_holders(&self, tree: &Tree, activity: Id, part: Id) -> (usize, bool) {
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

/// Where one stands: the ground, the point on it and the way it faces.
type Spot = (Id, Vec3, Quat);
type Stations = Vec<Spot>;
type Work = (Option<(Id, u64)>, Stations);
/// The planned lying pose. A reverse approach carries the slot
/// position for checking the actual path again when the crew arrives.
type RaiseLay = ((Vec3, Quat), Option<Vec3>);
type Carried<'a> = (&'a Carry, &'a [Member], (Id, u64));

type Place = (Id, Id, Id, Id, Vec3, Quat);

impl LayWay {
    /// Follow each checked pose on a joined approach to a rest before leaving.
    fn toward(&mut self, front: Vec3, at: Vec3, face: Quat) -> R<(Vec3, Quat)> {
        let Some(Ok(Some(way))) = &self.way else {
            return Ok((at, face));
        };
        let on = |(f, _): &([i64; 2], [i64; 2])| Vec3::new(f[0], front.y, f[1]);
        while way
            .get(self.next)
            .is_some_and(|p| apart(front, on(p)) <= crate::bodies::ON_PLACE)
        {
            self.next += 1;
        }
        Ok(match way.get(self.next) {
            Some(p) => {
                let axis = [p.0[0] - p.1[0], p.0[1] - p.1[1]];
                (on(p), sim::activity::carry::yaw_toward(axis)?)
            }
            None => (at, face),
        })
    }
}

/// A single short approach under the original joins. The parked leave,
/// never a cached destination, is what authorizes it.
pub(super) struct LeaveWalk {
    pub(super) intent: Id,
    owner: (Id, Id, Id, Id),
    task: (Id, Id, Option<(Id, u64)>),
    waypoint: Option<Vec3>,
    pub(super) goal: Option<(Vec3, Vec3)>,
    next: usize,
    pub(super) since: Micros,
    grips: Vec<crate::assembly::Carrier>,
}

impl LeaveWalk {
    fn same_hands(&self, grips: &[crate::assembly::Carrier]) -> bool {
        self.grips.len() == grips.len()
            && self.grips.iter().zip(grips).all(|(old, now)| {
                crate::assembly::Carrier {
                    feet: now.feet,
                    ..*old
                } == *now
            })
    }

    fn owns(&self, leg: super::Led, now: Micros) -> bool {
        self.goal.is_some()
            && self.waypoint.is_some()
            && leg.goal == self.waypoint
            && leg.departure == Some(self.intent)
            && leg.walk == self.owner.2
            && now - self.since < LED_SAID
    }

    pub(super) fn reached(
        &self,
        carry: &Carry,
        f: Vec3,
        k: Vec3,
        stands: impl Fn(Id) -> Option<Vec3>,
    ) -> bool {
        let Ok(node) = carry.node_at(f, k) else {
            return false;
        };
        self.grips.len() == 2
            && carry.sides.is_empty()
            && self.grips.iter().all(|grip| {
                let Some(feet) = stands(grip.body) else {
                    return false;
                };
                crate::assembly::out_of_reach(&[crate::assembly::Carrier { feet, ..*grip }], node)
                    .is_ok()
            })
    }
}

#[test]
fn i9340_a_lost_or_cancelled_leave_route_cannot_authorize_an_unchecked_walk() {
    let (mut e, tree, c, act) =
        super::turning::support_tests::board_fixture(None, 400_000, 0, 0, true, false);
    let crew = act.target.unwrap();
    let carry = &e.carries[&crew];
    let ground = carry.ground;
    let owner = (carry.board, ground, act.id, act.id);
    let from = (Vec3::new(1_500_000, 0, 0), Vec3::new(-1_500_000, 0, 0));
    let to = (
        Vec3::new(1_500_000, 0, 500_000),
        Vec3::new(-1_500_000, 0, 500_000),
    );
    let ask = |e: &mut Engine| {
        e.kept_leaves.insert(act.id);
        e.leave_walks.insert(
            crew,
            LeaveWalk {
                intent: act.id,
                owner,
                task: (crew, ground, None),
                waypoint: None,
                goal: Some(to),
                since: 0,
                next: 0,
                grips: Vec::new(),
            },
        );
        e.ask_lay_way(&tree, &c, crew, from, to, Some(act.id))
            .unwrap();
        e.ways_asked().pop().unwrap()
    };
    let lost = ask(&mut e);
    let approach = e.leave_walks.get_mut(&crew).unwrap();
    approach.waypoint = Some(to.0);
    let leg = super::Led {
        departure: Some(act.id),
        front: act.body,
        walk: act.id,
        goal: Some(to.0),
        turn: None,
        from: 0,
        out: 0,
        out_from: 0,
    };
    assert!(approach.owns(leg, 1));
    assert!(!approach.owns(leg, LED_SAID));
    assert!(!approach.owns(
        super::Led {
            departure: None,
            ..leg
        },
        1
    ));
    assert!(!approach.owns(
        super::Led {
            departure: Some(ground),
            ..leg
        },
        1
    ));
    assert!(!approach.owns(
        super::Led {
            walk: ground,
            ..leg
        },
        1
    ));
    assert!(!approach.owns(
        super::Led {
            goal: Some(from.0),
            ..leg
        },
        1
    ));
    approach.goal = None;
    assert!(!approach.owns(leg, 1));
    e.lay_ways_gone();
    assert!(e.lay_way_back(&lost, Ok(None)));
    assert_eq!(
        e.lay_ways[&crew]
            .way
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap_err()
            .name,
        "carry-way-off"
    );
    let cancelled = ask(&mut e);
    // Completing an unrelated request cannot release this one.
    assert_ne!(act.id, ground);
    e.departure_notice.insert(act.id, Micros::MIN);
    assert!(e.departures_due(1, 10, |_| false).is_empty());
    assert_eq!(e.departures_due(2, 10, |_| true), vec![act.id]);
    e.kept_leaves.insert(ground);
    e.kept_leave_ended(&tree, ground, 9_000_000);
    assert!(e.leave_kept(act.id));
    assert!(e.departures_due(11, 10, |_| true).is_empty());
    assert_eq!(e.departures_due(12, 10, |_| true), vec![act.id]);
    assert!(e.lay_ways.contains_key(&crew));
    assert_eq!(e.leave_walks[&crew].intent, act.id);
    e.kept_leave_ended(&tree, act.id, 10_000_000);
    assert!(!e.lay_ways.contains_key(&crew));
    assert!(!e.leave_walks.contains_key(&crew));
    assert!(e.departures_due(22, 10, |_| true).is_empty());
    // Same carrier, same destination and same crew. The cancelled
    // departure must never satisfy an ordinary pile search or vice versa.
    e.ask_lay_way(&tree, &c, crew, from, to, None).unwrap();
    let ordinary = e.ways_asked().pop().unwrap();
    assert_eq!(ordinary.to, cancelled.to);
    assert_eq!(ordinary.back_to, cancelled.back_to);
    assert!(e.lay_way_back(&cancelled, Ok(None)));
    assert!(e.lay_ways[&crew].way.is_none());
    assert_eq!(e.lay_ways[&crew].departure, None);
    let fresh = ask(&mut e);
    assert!(e.lay_way_back(&ordinary, Ok(None)));
    assert!(e.lay_ways[&crew].way.is_none());
    assert!(e.lay_way_back(&cancelled, Ok(None)));
    assert!(e.lay_ways[&crew].way.is_none());
    let stops = vec![(fresh.to, fresh.back_to.unwrap())];
    assert!(e.lay_way_back(&fresh, Ok(Some(stops.clone()))));
    e.lay_ways_gone();
    assert_eq!(
        e.lay_ways[&crew].way.as_ref().unwrap().as_ref().unwrap(),
        &Some(stops)
    );

    // The answer found the path above, but a post now stands 30 mm
    // beyond the load's side. The first 50 mm step may not be taken.
    use sim::controller::Joint;
    let town = super::turning::support_tests::town(&e, &tree, &act);
    let grips = e.reaches(&tree, &c, &sim::slots::Slots::new(), crew);
    assert_eq!(grips.len(), 2);
    e.leave_walks.get_mut(&crew).unwrap().grips = grips;
    let post = [
        [-100_000, 180_000],
        [100_000, 180_000],
        [100_000, 240_000],
        [-100_000, 240_000],
    ];
    let step = |id| {
        let here = *c.body(id)?;
        let mut next = here;
        next.pose.position.z += 50_000;
        Some([here, next])
    };
    for (time, posts, clear) in [(10_050_000, vec![post], false), (10_100_000, vec![], true)] {
        let mut joint = e.joint(&tree, &town.versions);
        joint.e.fixed.get_mut(&ground).unwrap().2 = Fixed::new(posts);
        assert!(joint.crews(time).iter().any(|(id, _)| *id == crew));
        assert_eq!(joint.admit(crew, time, &c, &step), clear);
        assert_eq!(e.carries[&crew].staged.is_some(), clear);
        assert_eq!(e.joint_held.contains_key(&crew), !clear);
    }
}

/// How far beyond the room a carried part's way takes a Soul that left its crew steps clear of it (#9201), µm.
const STEP_CLEAR_MORE: i64 = 300_000;
/// How far that Soul stands off a place of the build and off the length of a loose part a crew may take next, µm:
/// a carrier stands within a hold's reach of the part, and a body its own room from that carrier.
const STEP_CLEAR_WORK: i64 = sim::activity::carry::GRIP_REACH + 500_000;
/// The step of that search, µm, and how far out it looks at most.
const STEP_CLEAR_PITCH: i64 = 250_000;
const STEP_CLEAR_MOST: i64 = 8_000_000;

/// On a fresh assignment the first worker stays when a part needs just one holder.
/// Keep that worker at the same end of the slot if an interchangeable part was
/// seated the other way round. Compare in the plan's frame, allowing one mm at a metre.
fn holder_ends(interchangeable: bool, slot: Quat, part: Quat) -> [i64; 2] {
    let axis = Vec3::new(1_000_000, 0, 0);
    if interchangeable
        && let (Ok(left), Ok(right)) = (slot.rotate(Vec3::new(-axis.x, 0, 0)), part.rotate(axis))
        && apart(left, right) <= 1000
        && (left.y - right.y).abs() <= 1000
    {
        [1, -1]
    } else {
        [-1, 1]
    }
}

#[test]
fn i7793_a_free_standing_screen_keeps_its_first_holder_at_the_same_end_of_a_turned_slot() {
    let yaw = |m| Quat::from_yaw_mdeg(m).unwrap();
    let slot = yaw(37_000);
    let other = yaw(-143_000);
    assert_eq!(holder_ends(true, slot, slot), [-1, 1]);
    assert_eq!(holder_ends(true, slot, other), [1, -1]);
    assert_eq!(holder_ends(false, slot, other), [-1, 1]);
    assert_eq!(holder_ends(true, slot, yaw(-120_000)), [-1, 1]);
    let end = |q: Quat| {
        let side = holder_ends(true, slot, q)[0];
        q.rotate(Vec3::new(side * 700_000, 0, 0)).unwrap()
    };
    assert!(apart(end(slot), end(other)) <= 1);
}

/// Two holders going to opposite ends of a standing part. If exactly one new stance would close
/// the other's direct approach, let the other pass first. Never move a holder already in place.
fn holder_to_wait(feet: [Vec3; 2], to: [Vec3; 2], room: i64) -> Option<usize> {
    let closes = |i: usize| {
        apart(feet[i], to[i]) > crate::bodies::ON_PLACE
            && apart(feet[1 - i], to[1 - i]) > crate::bodies::ON_PLACE
            && turning::near_chord(feet[1 - i], to[1 - i], to[i], room)
    };
    match (closes(0), closes(1)) {
        (true, false) => Some(0),
        (false, true) => Some(1),
        _ => None,
    }
}

#[test]
fn i7793_two_holders_approaching_a_screen_leave_one_another_room() {
    let p = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
    let ends = [p(0, -700), p(0, 700)];
    let wait = |a, b| holder_to_wait([a, b], ends, 560_000);
    assert_eq!(wait(p(-500, -2100), p(400, -2000)), Some(0));
    assert_eq!(wait(p(400, 2000), p(-500, 2100)), Some(1));
    assert_eq!(wait(p(0, -2000), p(0, 2000)), None);
    assert_eq!(wait(p(-500, -2100), p(1800, -2000)), None);
    assert_eq!(wait(ends[0], p(400, -2000)), None);
}

/// The public settling observation and the obstruction at the first
/// set-down are distinct. A body need not be named for its move to matter.
#[derive(Clone, Copy, Default)]
pub(super) struct Beside {
    named: Option<(Id, Vec3)>,
    obstruction: Option<(Id, Vec3)>,
    gave_up: bool,
}

impl Beside {
    fn give_up(&mut self, observe: impl FnOnce() -> Option<(Id, Vec3)>) {
        if !self.gave_up {
            self.obstruction = observe();
            self.gave_up = true;
        }
    }
}

#[test]
fn i9306_a_late_unnamed_bystander_is_watched_from_the_first_set_down() {
    let body = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
    let mut seen = Beside::default();
    seen.give_up(|| Some((body, Vec3::ZERO)));
    seen.give_up(|| panic!("one sample while stationary"));
    assert!(seen.named.is_none());
    let (id, at) = seen.obstruction.unwrap();
    assert_eq!(id, body);
    assert!(!retry_after_clearance(at, Some(at), || panic!(
        "still there"
    )));
    assert!(retry_after_clearance(at, None, || true));
}

/// Moving a little within the blocked route does not open it.
fn retry_after_clearance(was: Vec3, now: Option<Vec3>, clear: impl FnOnce() -> bool) -> bool {
    now.is_none_or(|at| apart(was, at) >= HELD_CLEAR) && clear()
}

#[test]
fn i9306_retry_a_walk_only_after_its_obstruction_has_cleared() {
    let was = Vec3::ZERO;
    let moved = Some(Vec3::new(HELD_CLEAR * 2, 0, 0));
    assert!(!retry_after_clearance(was, Some(was), || true));
    assert!(!retry_after_clearance(was, moved, || false));
    assert!(!retry_after_clearance(was, None, || false));
    assert!(retry_after_clearance(was, moved, || true));
    assert!(retry_after_clearance(was, None, || true));
}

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

#[cfg(test)]
mod led_tests {
    use super::*;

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

    /// A place is passed over with the joins of everyone in the build, one in a role apart from its crew too: were that
    /// one left out, it would count as a member that has joined since, and the place be tried again on every pass.
    #[test]
    fn i9201_a_member_apart_from_the_crew_is_no_new_join() {
        let (mut e, _, _, act) = super::super::turning::support_tests::fixture(None, 400_000);
        let act = act.target.unwrap();
        let all = e.activities.everyone(act).unwrap().to_vec();
        assert!(all.len() > 1);
        e.activities
            .set_apart([all[1].role.clone()].into_iter().collect());
        assert!(e.activities.members(act).unwrap().len() < all.len());
        assert_eq!(
            e.build_joins(act),
            all.iter().map(|m| m.intent).collect::<BTreeSet<_>>()
        );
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
    /// No answer yet. Carries no fact about what stands in the way.
    CheckingRoom,
    Held(Id, Vec3, Refusal),
    Off {
        join: Id,
        body: Id,
        node: Id,
        at: Vec3,
        kept: KeptOff,
    },
}

const CHECKING_ROOM: &str = "member.checking-room";

/// A first search and interrupted delivery counts live in memory only.
/// On recovery, remember the old wait just long enough to take it back.
pub(super) fn clear_after_restart(value: Option<&Value>) -> bool {
    let Some(Value::Map(fields)) = value else {
        return false;
    };
    let Some(Value::Bytes(name)) = fields.get(&2) else {
        return false;
    };
    name == CHECKING_ROOM.as_bytes()
        || (matches!(fields.get(&8), Some(Value::Uint(_)))
            && matches!(
                name.as_slice(),
                b"souls:carry-blocked" | b"souls:carriers-apart" | b"member.place-unreachable"
            ))
}

#[test]
fn i9202_only_a_delivery_with_a_place_is_retracted_on_restart() {
    let why = refusal("member.place-unreachable", "the walk stopped");
    let mut fields = sim::activity::wait_record(&why, None);
    assert!(!clear_after_restart(Some(&Value::Map(fields.clone()))));
    fields.insert(8, Value::Uint(3));
    assert!(clear_after_restart(Some(&Value::Map(fields))));
}

impl BuildWait {
    /// What the build says of it, and what that was tested against where it says so.
    fn said(&self) -> (Refusal, Option<sim::activity::Tested>) {
        match self {
            BuildWait::Refused(r, tested) => (r.clone(), *tested),
            BuildWait::CheckingRoom => (
                refusal(
                    CHECKING_ROOM,
                    "The crew is checking where it can stand to fit the part.",
                ),
                None,
            ),
            BuildWait::Held(_, _, r) => (r.clone(), None),
            BuildWait::Off {
                body,
                node,
                at,
                kept,
                ..
            } => (off_place(*body, *node, *at, kept), kept.tested()),
        }
    }
}

/// Time spent on the first unanswered put, including ticks spent waiting for another crew's turn.
/// Seven seconds leaves room under the ten-second silence limit for the crew to stop walking.
pub(super) struct RoomCheck {
    crew: Id,
    asked: crate::assembly::Asked,
    since: Micros,
    last: Micros,
}

impl RoomCheck {
    fn waiting(&self, now: Micros) -> bool {
        self.last == now && now - self.since >= 7_000_000
    }

    fn observe(
        checks: &mut BTreeMap<Id, Self>,
        parent: Id,
        crew: Id,
        asked: crate::assembly::Asked,
        now: Micros,
    ) {
        if let Some(check) = checks.get_mut(&parent)
            && check.crew == crew
            && check.last + skills::close::TICK == now
            && check.asked.same(&asked)
        {
            check.last = now;
        } else {
            checks.insert(
                parent,
                Self {
                    crew,
                    asked,
                    since: now,
                    last: now,
                },
            );
        }
    }
}

#[test]
fn i9331_only_the_same_unanswered_put_is_announced() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let (parent, crew) = (id(1), id(2));
    let asked = crate::assembly::Asked {
        part: id(3),
        goal: (id(4), 1),
        held: Vec3::ZERO,
        crew: vec![(id(5), id(6), Some(Vec3::ZERO))],
    };
    let mut checks = BTreeMap::new();
    let tick = skills::close::TICK;
    for i in 0..=141 {
        let now = i * tick;
        RoomCheck::observe(&mut checks, parent, crew, asked.clone(), now);
        assert_eq!(checks[&parent].waiting(now), i >= 140);
    }
    let (notice, tested) = BuildWait::CheckingRoom.said();
    assert_eq!(notice.name, "member.checking-room");
    assert_eq!(
        notice.detail,
        "The crew is checking where it can stand to fit the part."
    );
    assert!(tested.is_none());
    // A break in the requests, a different goal, a changed join or another crew
    // has no claim on time spent in the previous search.
    let mut now = 143 * tick;
    let mut fresh = |child, request: crate::assembly::Asked| {
        for i in 0..=140 {
            RoomCheck::observe(&mut checks, parent, child, request.clone(), now);
            assert_eq!(checks[&parent].waiting(now), i == 140);
            now += tick;
        }
    };
    fresh(crew, asked.clone());
    let mut next = asked;
    next.goal.1 = 2;
    fresh(crew, next.clone());
    next.crew[0].1 = id(7);
    fresh(crew, next.clone());
    fresh(id(8), next);
}

/// A rejected waypoint belongs to just one reciprocal passage.
#[derive(PartialEq)]
struct Crossing {
    plan: Id,
    other: Id,
    child: Id,
    pose: (Vec3, Quat),
    members: Vec<Id>,
    walk: crate::assembly::Walk,
    until: Micros,
    slot: u64,
    ground: Id,
    stock: Id,
    join: Id,
    load: Id,
    goal: (Id, u64),
    joins: Vec<Id>,
}

pub(super) struct JoinedClearance {
    crossing: Option<Box<Crossing>>,
    child: Id,
    walk: Option<ClearanceWalk>,
    rejected: BTreeMap<(Id, Id, Vec3), ClearanceRejection>,
    /// The member with nowhere to stand clear, what that was read of, and when: not worked out again for a while (#6034).
    boxed: Option<(Id, Boxed, Micros)>,
}

/// What a member's want of a place clear of its crew's walk was read of: the ground, the walk, and where everyone of the
/// build stood.
#[derive(PartialEq)]
struct Boxed {
    ground_version: u64,
    walk: [Vec3; 2],
    face: Option<Quat>,
    stood: Vec<(Id, Option<Vec3>)>,
}

/// How long that holds with nothing of it changed, µs of world time: a body of no member may have made room.
const BOXED_AGAIN: Micros = 1_000_000;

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

/// How long a take-apart's crew is walked to a place it was told before the build says it is not getting there.
const TOLD_WALK_WAIT: Micros = 10_000_000;

/// How far beside where it lay a part taken down is laid, in mm across its line, tried in this order.
const LAY_BESIDE: [i64; 7] = [0, 250, -250, 500, -500, 750, -750];
/// #7793: how far round where a part lay counts as beside it, µm: the farthest place tried, half a long part and a
/// thing's own size.
const LAY_NEAR: i64 = 4_000_000;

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
    /// Only the leader on this walk with its grip on the very load the crew carries.
    pub(crate) fn leads_held_walk(&self, tree: &Tree, crew: Id, body: Id, join: Id) -> bool {
        self.led
            .get(&crew)
            .is_some_and(|led| led.front == body && led.walk == join)
            && self.join_current(crew, body, join)
            && self.carries.get(&crew).is_some_and(|carry| {
                !carry.lowering()
                    && crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT)
                        == Some(carry.board)
                    && super::holds_on(tree, crew).is_some_and(|h| {
                        h.load == carry.board
                            && h.phase == sim::activity::carry::grips::CARRY
                            && h.holds.iter().any(|k| k.body == body)
                    })
            })
    }

    pub(crate) fn join_current(&self, a: Id, body: Id, id: Id) -> bool {
        self.activities
            .everyone(a)
            .is_some_and(|ms| ms.iter().any(|m| m.body == body && m.intent == id))
            || self
                .step_clears
                .get(&body)
                .is_some_and(|s| s.build == a && s.join == id)
    }

    /// A wait belongs to the parent. Check everyone who could read it, again
    /// when the place is passed over, even for an earlier observation.
    fn visible_beside(&self, tree: &Tree, parent: Id, id: Id) -> bool {
        Self::visible_to_build(tree, &self.closed, self.activities.everyone(parent), id)
    }

    fn visible_to_build(
        tree: &Tree,
        closed: &BTreeSet<String>,
        everyone: Option<&[Member]>,
        id: Id,
    ) -> bool {
        shown_as(tree, Some(closed), id) == id
            && everyone.is_some_and(|ms| {
                ms.iter().all(|m| {
                    m.body != id && replica::who_may::private_to(tree, id, m.soul).is_none()
                })
            })
    }

    /// The body of no member of build `parent` that stands nearest the way of crew `crew`'s part to its place, within
    /// [`LED_NEAR`] of the room the part takes, and where (#9201).
    fn beside_way(
        &self,
        tree: &Tree,
        c: &sim::controller::Controller,
        crew: Id,
        parent: Id,
    ) -> Option<(Id, Vec3)> {
        let (ground, ways) = self.carried_way(tree, crew)?;
        let (way, half) = *ways.first()?;
        let members = self.activities.everyone(parent).unwrap_or_default();
        c.bodies()
            .filter(|o| o.pose.frame.node == ground && o.pose.frame.slot.is_none())
            .filter(|o| !members.iter().any(|m| m.body == o.id))
            .map(|o| (off_way(o.pose.position, way), o.id, o.pose.position))
            .filter(|(off, id, _)| *off <= half + class_radius(c, *id) * 1000 + LED_NEAR)
            .min_by_key(|(off, id, _)| (*off, *id))
            .map(|(_, id, at)| (id, at))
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
        ways.extend(places.iter().map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK)));
        self.stock_ways(tree, plan, carry.ground, &mut ways, None)?;
        Some((carry.ground, ways))
    }

    /// #9356. The resting part is now on the floor, and its old goal
    /// may already be gone. Keep the original join's step clear only for
    /// the carrier whose accepted departure waited for this release.
    pub(super) fn released_way(&self, tree: &Tree, crew: Id, ask: &Act) -> Option<(Id, Vec<Way>)> {
        let parent = member_parent(tree, crew)?;
        let (plan, _) = self.scope(tree, parent)?;
        if ask.target != Some(parent)
            || !self.kept_leaves.contains(&ask.id)
            || !parked_leaves(tree, parent).ok()?.iter().any(|a| {
                a.id == ask.id && a.soul == ask.soul && a.body == ask.body && a.target == ask.target
            })
            || self.follower_join(tree, ask.body, ask.soul)?.0 != crew
        {
            return None;
        }
        let held = holds_on(tree, crew)?;
        if held.phase != grips::RELEASED || held.of(ask.body).is_none() {
            return None;
        }
        let part = tree.node(tree.handle(held.load)?)?;
        let ground = part.parent()?;
        if part.slot().is_some()
            || tree.node(tree.handle(plan)?)?.parent() != Some(ground)
            || tree.node(tree.handle(crew)?)?.parent() != Some(ground)
        {
            return None;
        }
        let places =
            sim::ground::scene::slot_points(tree, tree.handle(plan)?, tree.handle(ground)?).ok()?;
        let mut ways: Vec<_> = places
            .iter()
            .map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK))
            .collect();
        self.stock_ways(tree, plan, ground, &mut ways, Some(held.load))?;
        Some((ground, ways))
    }

    /// Add the usable loose stock. When a crew just released its load,
    /// its actual segment must still be here and sets the first direction.
    fn stock_ways(
        &self,
        tree: &Tree,
        plan: Id,
        ground: Id,
        ways: &mut Vec<Way>,
        mut released: Option<Id>,
    ) -> Option<()> {
        let gh = tree.handle(ground)?;
        let site = tree.node(tree.handle(plan)?)?;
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
                if released == Some(n.id()) {
                    ways.insert(0, ([a, z], STEP_CLEAR_WORK));
                    released = None;
                } else {
                    ways.push(([a, z], STEP_CLEAR_WORK));
                }
            }
        }
        released.is_none().then_some(())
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

    /// The joins of everyone in build `parent`, one in a role apart from its crew too (#5434): what a place is passed
    /// over with. It is tried again once the build has a join that is not among these, and that reading is of everyone.
    fn build_joins(&self, parent: Id) -> BTreeSet<Id> {
        let all = self.activities.everyone(parent).unwrap_or_default();
        all.iter().map(|m| m.intent).collect()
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
            .filter(|a| {
                !active(a)
                    || (!self.room_checks.contains_key(a)
                        && matches!(self.build_waits.get(a), Some(BuildWait::CheckingRoom)))
            })
            .collect();
        if !left.is_empty()
            && let Ok(mut tree) = self.member_tree(live)
        {
            for a in left {
                self.build_wait(&mut tree, a, None, now);
            }
        }
        self.build_waits.retain(|a, _| active(a));
        self.told_walks.retain(|a, _| self.activities.started(*a));
        self.take_sides
            .retain(|a, _| self.activities.started(*a) && !self.carries.contains_key(a));
        self.lay_tries.retain(|a, _| self.activities.started(*a));

        self.room_checks.retain(|a, _| active(a));
        self.leave_walks
            .retain(|a, w| self.kept_leaves.contains(&w.intent) && self.carries.contains_key(a));
        self.lay_ways.retain(|a, route| {
            self.activities.started(*a)
                && route
                    .departure
                    .is_none_or(|id| self.leave_walks.get(a).is_some_and(|w| w.intent == id))
        });
        self.joined_clearances.retain(|a, _| active(a));
        self.stations_off.retain(|a, _| active(a));
        self.routes_kept();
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
            if queued.iter().any(explicit) {
                continue;
            }
            if self.scope_leaving(&tree, activity) {
                let pending = self.carries.keys().copied().find_map(|crew| {
                    if member_parent(&tree, crew) != Some(activity) {
                        return None;
                    }
                    [activity, crew].into_iter().find_map(|where_kept| {
                        parked_leaves(&tree, where_kept)
                            .ok()?
                            .into_iter()
                            .find(|ask| {
                                self.kept_leaves.contains(&ask.id)
                                    && self.joined_leave(&tree, crew, ask)
                            })
                            .map(|ask| (crew, ask))
                    })
                });
                if let Some((crew, ask)) = pending {
                    let leave = ask.id;
                    let c = &b.runner.controller;
                    // #7250: the accepted request already names the body
                    // below this load. Do not route around that wait.
                    if !self
                        .leave_lands_on(c, &tree, crew, ask.body, now)
                        .is_empty()
                    {
                        continue;
                    }
                    // A pickup returned to its source can land on the body
                    // now blocking its lift. Keep the original track paused
                    // until the lift can finish, then check a fresh rest.
                    if self.lift_held_for(crew, now).is_some() {
                        let why = refusal(
                            "member.lift-held",
                            "stand clear of the lift so the crew can finish lifting and set its part down",
                        );
                        self.say_leave_wait(&mut tree, crew, leave, Some(&why), now);
                        self.collect(None);
                        continue;
                    }
                    if self.leave_said.get(&leave) == Some(&"member.lift-held") {
                        self.say_leave_wait(&mut tree, crew, leave, None, now);
                        self.collect(None);
                    }
                    match self.joined_rest(&tree, b, crew, leave, now, &busy, walking) {
                        Ok(Some((m, ground, at, face))) => {
                            todo.push((crew, m.body, m.soul, ground, at, face));
                            joins.insert((crew, m.body), m.intent);
                        }
                        Ok(None) => (),
                        Err(r) => {
                            // Also seen by the whole build. Never relay an
                            // unreviewed detail naming a private obstruction.
                            let why = match r.name {
                                "member.leave-held" | "carry-way-off" => r,
                                _ => refusal(
                                    r.name,
                                    "the part cannot rest here yet. Clear room for it and its carriers or cancel the leave",
                                ),
                            };
                            self.say_leave_wait(&mut tree, crew, leave, Some(&why), now);
                            self.collect(None);
                        }
                    }
                }
                continue;
            }
            if members.len() > 1 && self.release_workers(&mut tree, b, activity, now, queued) {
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
                    && (goal_of(&tree, child).is_some()
                        || self.carries.contains_key(&child)
                        || named_load(&tree, child).is_some())
            });
            // #8500: a part that waits on its way for a body in its arc is still its crew's work, and the build's wait
            // while it lasts, naming the body.
            let arc = child.and_then(|a| self.raise_waits_for(&tree, a));
            if arc.is_some() || self.waits_for_arc(activity, plan) {
                let wait = arc.map(|s| BuildWait::Refused(s.refusal, s.tested));
                self.build_wait(&mut tree, activity, wait, now);
            }
            let c = &b.runner.controller;
            let out = self.member_takes_apart(&kind);
            // #7793: a crew whose part is out of its place and out of its hands has done its work: its part's name
            // is taken off it, and it is released as a build's crew is.
            if out
                && let Some(a) = child
                && !self.carries.contains_key(&a)
                && !self.working(c, a, now)
                && let Some(part) = named_load(&tree, a)
                && tree
                    .handle(part)
                    .and_then(|h| tree.node(h))
                    .is_none_or(|n| n.parent() != Some(plan))
            {
                let empty = Value::Array(vec![]);
                if let Err(r) = self.set_goal(
                    &mut tree,
                    now,
                    a,
                    vec![(sim::activity::carry::F_LOAD, empty)],
                ) {
                    eprintln!("worldd: a part taken down was not taken off its crew: {r}");
                }
                self.lay_tries.remove(&a);
                self.lay_ways.remove(&a);
                self.told_walks.remove(&a);
                self.collect(None);
                continue;
            }
            if child.is_some_and(|a| self.working(c, a, now)) {
                // #7793: a part held where it is on its way out is the build's wait, by its own reason.
                if let Some(why) = child
                    .and_then(|a| self.asm.as_ref()?.return_held(a))
                    .cloned()
                {
                    let wait = BuildWait::Refused(why, None);
                    self.build_wait(&mut tree, activity, Some(wait), now);
                }
                if let Some(a) = child {
                    self.lift_waits(&mut tree, c, (activity, a), now);
                }
                continue;
            }
            // #8717 part 1b: a passed-over place is tried again when what was in its way has moved or a member has joined,
            // or a minute on where its reason names nothing.
            if let Some(asm) = self.asm.as_mut() {
                let joins = members.iter().map(|m| m.intent).collect();
                let body_at = |id| stands_at(&tree, &self.entries, c, id, now);
                asm.retry_skipped(&tree, plan, &joins, &body_at, now);
            }
            // #9185: a working place a member was kept off is worth a try again once what kept it has changed, or a
            // member has joined or left.
            if let Some(off) = self.stations_off.get_mut(&activity) {
                let joins: BTreeSet<Id> = members.iter().map(|m| m.intent).collect();
                off.retain(|s| {
                    let leads = || leads_to(b, s.body, s.node, s.at);
                    let at = |id| stands_at(&tree, &self.entries, c, id, now);
                    joins == s.joins
                        && !s.kept.changed(leads, at)
                        && !(matches!(s.kept.until, Until::Near(..))
                            && s.kept.by.is_some_and(|w| {
                                !Self::visible_to_build(
                                    &tree,
                                    &self.closed,
                                    self.activities.everyone(activity),
                                    w.body,
                                )
                            }))
                });
            }
            // A grant or rejection is evidence about one particular pair of
            // jobs. Discard it before choosing work or continuing a walk
            // whenever either scope or its visibility has changed.
            if let Some(need) = self
                .joined_clearances
                .get(&activity)
                .and_then(|r| r.crossing.as_deref())
                && (child.is_some()
                    || self
                        .crossing_current(&tree, c, (activity, plan), &free, need, now)
                        .is_none())
            {
                self.joined_clearances.remove(&activity);
            }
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
                        let next = match out {
                            true => self.member_takes(&tree, b, a, now, &busy, walking),
                            false => self.member_part(&tree, b, a, now, &busy, walking),
                        };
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
                                ApproachWalk::Leg(m, ground, at, q) => {
                                    ClearancePath::Leg(m.body, *ground, *at, *q)
                                }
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
                                ApproachWalk::Leg(m, g, p, q) => (m, g, p, q),
                                ApproachWalk::Passage(_, r) => return Err(r),
                            };
                            todo.push((a, m.body, m.soul, ground, at, face));
                            joins.insert((a, m.body), m.intent);
                        }
                        Ok((None, p))
                    })
                    .map_err(crate::assembly::Stated::from),
                None => {
                    self.joined_clearances.remove(&activity);
                    if out {
                        self.take_stations(&tree, c, (activity, plan), &kind, &members, &free)
                            .map_err(crate::assembly::Stated::from)
                    } else {
                        let off = self.stations_off.get(&activity);
                        around_stations(
                            off.map_or(&[][..], Vec::as_slice),
                            now,
                            |avoid| {
                                self.build_stations(
                                    &tree,
                                    (c, now),
                                    plan,
                                    &kind,
                                    (&members, &free),
                                    avoid,
                                )
                            },
                            |work| self.crossing_station(c, activity, &free, work),
                        )
                    }
                }
            };
            let c = &b.runner.controller;
            if child.is_none() && work.is_ok() {
                self.joined_clearances.remove(&activity);
            }
            let (job, places) = match work {
                Ok(v) => v,
                Err(r) => {
                    if child.is_none()
                        && let Some((index, (node, point, face))) =
                            self.clear_crossing(&tree, b, (activity, plan), &free, walking, now)
                    {
                        let m = free[index];
                        assigned.insert(m.body);
                        todo.push((activity, m.body, m.soul, node, point, face));
                        joins.insert((activity, m.body), m.intent);
                    }
                    let wait = match r.tested {
                        Some(body) => BuildWait::Refused(r.refusal, Some(body)),
                        None => self.refused_wait(&tree, activity, r.refusal),
                    };
                    self.build_wait(&mut tree, activity, Some(wait), now);
                    continue;
                }
            };
            // A member at its station is still working for this scope, even without a pending walk.
            assigned.extend(free.iter().take(places.len()).map(|m| m.body));
            if let Some(BuildWait::Off {
                join,
                body,
                node,
                at,
                kept,
            }) = self.build_waits.get(&activity)
                // A build with nothing in its hands goes by the places it was kept off, which a join opens again too.
                && match child {
                    Some(_) => {
                        let leads = || leads_to(b, *body, *node, *at);
                        let stands = |id| stands_at(&tree, &self.entries, c, id, now);
                        !kept.changed(leads, stands) && !kept.due(now)
                    }
                    None => self.stations_off.get(&activity).is_some_and(|off| {
                        off.iter()
                            .any(|s| (s.node, s.at) == (*node, *at) && !s.kept.due(now))
                    }),
                }
                && free
                    .iter()
                    .zip(&places)
                    .any(|(m, (n, p, _))| m.intent == *join && n == node && p == at)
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
                let crews = self.member_crew_kind(&kind);
                // #7793: a take-apart's crew on a part that stands holds it where it stands: it is formed on the part.
                let holds = out && self.part_stands(&tree, stock);
                let on = if holds { stock } else { places[0].0 };
                let result = self.start_work(
                    &mut tree,
                    &mut b.runner.controller,
                    &crews,
                    (activity, on, plan, (!out).then_some(slot), stock),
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
                if out {
                    return (led_stalled(since, now) >= Stalled::Said)
                        .then(|| led_held_up(front, goal, LED_SAID / 1_000_000));
                }
                let stalled = now - since;
                if stalled < LED_SAMPLE {
                    return None;
                }
                // A stopped lead settles like a stopped follower if the same
                // bystander stays beside the way. A passing body or an empty
                // sample must not mask a later arrival at the ordinary notice.
                let stationary = |e: &Self, id, at| {
                    c.body(id).is_some_and(|p| {
                        p.linear == Vec3::ZERO && apart(at, p.pose.position) < LED_NEARER
                    }) && e.visible_beside(&tree, activity, id)
                };
                if !(SETTLING_SAID..LED_SAID).contains(&stalled) && !self.led_near.contains_key(&a)
                {
                    let near = self
                        .beside_way(&tree, c, a, activity)
                        .filter(|&(id, at)| stationary(self, id, at));
                    self.led_near.insert(
                        a,
                        Beside {
                            named: near,
                            ..Beside::default()
                        },
                    );
                }
                let near = self
                    .led_near
                    .get(&a)
                    .and_then(|s| s.named)
                    .filter(|&(id, at)| stationary(self, id, at));
                let why = if stalled >= LED_SAID {
                    led_held_up(front, goal, LED_SAID / 1_000_000)
                } else if stalled >= SETTLING_SAID {
                    if near.is_none() {
                        self.led_near.remove(&a);
                        return None;
                    }
                    unsettled(front, SETTLING_SAID)
                } else {
                    return None;
                };
                Some(beside_its_way(why, near.map(|p| p.0)))
            });
            // A change of route can restart the count for a goal while the carrier has stood still throughout.
            // Keep the parent informed across those searches, without interrupting the walker or guessing a cause.
            let stood = child.filter(|_| out).and_then(|a| {
                let part = self.carries.get(&a)?.board;
                let first = self.activities.members(a)?.first()?.body;
                let feet = c.body(first)?.pose.position;
                let tries = self.lay_tries.entry(a).or_default();
                let (at, since) = tries.stood.get_or_insert((feet, now));
                if apart(*at, feet) >= LED_NEARER {
                    *at = feet;
                    *since = now;
                }
                (now - *since >= LED_SAID).then(|| {
                    refusal(
                        "member.crew-held-up",
                        format!(
                            "{} leads its crew carrying {} back to its pile and has stood within {} mm of the same place for {} s",
                            show(first), show(part), LED_NEARER / 1000, LED_SAID / 1_000_000,
                        ),
                    )
                })
            });
            // The route search can reject a place before any walker is sent. If the crew
            // has to try beside the pile, say who occupies its original positions while
            // that is still true. This reports the obstruction without delaying a detour.
            let held_up = led.or(stood);
            let occupied = child.filter(|_| out).and_then(|a| {
                let tries = self.lay_tries.get(&a)?;
                if tries.tried == 0 && held_up.is_none() {
                    return None;
                }
                let positions = tries.pile?;
                let carry = self.carries.get(&a)?;
                let hands = self.activities.members(a)?;
                let who = c
                    .ids()
                    .filter_map(|id| {
                        let body = c.body(id)?;
                        if hands.iter().any(|h| h.body == id) {
                            return None;
                        }
                        let (g, [x, z]) = feet_of(&tree, &self.entries, &body.pose, now);
                        if g != carry.ground {
                            return None;
                        }
                        let p = Vec3::new(x, 0, z);
                        let h = hands
                            .iter()
                            .zip(positions)
                            .find(|(h, at)| {
                                apart(*at, p)
                                    < body_class(c, h.body).apart_mm(body_class(c, id)) * 1000
                            })?
                            .0;
                        (shown_as(&tree, Some(&self.closed), id) == id
                            && !members
                                .iter()
                                .any(|m| replica::who_may::private_to(&tree, id, m.soul).is_some()))
                        .then_some((id, h.body))
                    })
                    .min()?;
                Some((who.0, who.1, carry.board))
            });
            let stopped = match (held_up, occupied) {
                (why, Some((who, hand, part))) => {
                    let mut r = why
                        .unwrap_or_else(|| refusal("member.lay-beside", "trying beside the pile"));
                    r.detail += &format!(
                        "; {} stands where {} needs to stand to lay {} at its pile",
                        show(who),
                        show(hand),
                        show(part)
                    );
                    Some(BuildWait::Refused(
                        r,
                        Some(sim::activity::Tested::Body(who)),
                    ))
                }
                (why, None) => why.map(|r| BuildWait::Refused(r, None)),
            };
            let short = child
                .and_then(|a| self.asm.as_ref()?.short(a))
                .map(|s| BuildWait::Refused(s.refusal.clone(), s.tested))
                .or(stopped)
                .or_else(|| self.kept_lift(&tree, (activity, child?)).flatten())
                .or_else(|| {
                    self.room_checks
                        .get(&activity)?
                        .waiting(now)
                        .then_some(BuildWait::CheckingRoom)
                });
            self.build_wait(&mut tree, activity, short, now);
            // A take-down may bring both holders from the same side. Only the near holder waits, only
            // while its stance cuts the other's approach, for at most ten seconds for this pair of places.
            let wait = if out
                && job.is_some_and(|(part, _)| self.part_stands(&tree, part))
                && let ([a, b, ..], [(_, left, _), (_, right, _)]) =
                    (free.as_slice(), places.as_slice())
                && let (Some(f), Some(g)) = (c.body(a.body), c.body(b.body))
            {
                let room = body_class(c, a.body).apart_mm(body_class(c, b.body)) * 1000;
                holder_to_wait([f.pose.position, g.pose.position], [*left, *right], room)
                    .filter(|_| !self.takes_held_up(activity, *left, *right, now))
                    .map(|i| free[i].body)
            } else {
                self.told_walks.remove(&activity);
                None
            };
            for (m, (node, point, facing)) in free.iter().zip(places) {
                let key = (activity, m.body);
                if wait == Some(m.body) && !walking.contains(&key) {
                    continue;
                }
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
        // A leave or another step can bypass the usual update above. Withdraw only this
        // provisional notice, never a reason the new step has supplied in its place.
        let ended: Vec<_> = self
            .room_checks
            .iter()
            .filter_map(|(&a, check)| (check.last != now).then_some(a))
            .collect();
        for a in ended {
            self.room_checks.remove(&a);
            if matches!(self.build_waits.get(&a), Some(BuildWait::CheckingRoom)) {
                self.build_wait(&mut tree, a, None, now);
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

    /// Whether the build itself sends its member `m` out of the way of `part`: it stands with nothing in hand, and its
    /// Soul may know of the part. It joined once and was told to decide nothing, so nothing else sends it anywhere.
    fn may_send(&self, tree: &Tree, c: &Controller, (plan, part): (Id, Id), m: &Member) -> bool {
        // One who sits or sleeps there is not got up.
        c.input(m.body)
            .is_some_and(|v| v.stance == sim::controller::Stance::Stand)
            && c.claims(m.body)
                .is_some_and(|held| clearance_hands_free(tree, &self.rules, m.body, held))
            && !private(tree, plan, part, m.soul)
    }

    /// The first of `free` who is `there`, in the way of `part`, whom the build sends off itself ([`Engine::may_send`])
    /// and who has a place to walk to that `cut` does not take: brought to the front of `free`, with the nearest such
    /// place. Where none of them has one, the first of them alone. The one step for a part about to be lifted (#9257, #8774: a floor among them) and one set down (#9197).
    fn send_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (ground, plan, part): (Id, Id, Id),
        free: &mut [&Member],
        there: impl Fn(Id) -> bool,
        cut: impl Fn(Id, Vec3) -> R<bool>,
    ) -> R<Option<(Id, Option<Spot>)>> {
        let c = &b.runner.controller;
        let mut stuck = None;
        for i in 0..free.len() {
            let m = free[i];
            if !there(m.body) || !self.may_send(tree, c, (plan, part), m) {
                continue;
            }
            if let Some(place) = clear_place(b, ground, m.body, |p| cut(m.body, p))? {
                free.swap(i, 0);
                return Ok(Some((m.body, Some(place))));
            }
            stuck.get_or_insert((m.body, None));
        }
        Ok(stuck)
    }

    /// A part a crew of this build is about to take, with an idle member of the build on it (#8774) or where it would
    /// rise (#9257): the member is sent off ([`Engine::send_off`]) and the part taken once it is clear. A part with a
    /// floor is taken from under nobody (`part.stood-on`): anybody else on it, a member at other work or asleep among
    /// them, is given [`CROSSING`] to go by, and so is an idle one with nowhere to walk to. A walk off that never gets
    /// there ends too. Then the place is passed over,
    /// naming who is there, and its crew let go, so the build works on its other places until a stranger has moved, or
    /// for a minute where it is a member. Anybody else where a part without a floor would rise is named by the lift.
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
            // (its crew has it: in a carry, or in a raise, one stopped on its way among them)
            .filter(|_| !self.carries.contains_key(&crew) && !self.raising.contains_key(&crew))
        else {
            return Ok(vec![]);
        };
        let floors = floors_held(tree, stock, ground);
        let passed = |a: &crate::assembly::Assembly| a.skipped(plan, slot).is_some();
        if self.asm.as_ref().is_none_or(passed) {
            return Ok(vec![]);
        }
        // Where the part passes as it is lifted: none where that is not known, as on another floor than its crew's.
        let front = self.activities.members(crew).and_then(|m| m.first());
        let rise = || {
            let n = tree.node(tree.handle(stock)?)?;
            let at = n.place()?;
            let (on, feet) = stands(c, front?.body).ok()?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let way = lift_room::rise(load, (at.position, at.orientation), feet.y)?;
            let way = carry_room::Sweep::new(load, load.held().ok()?, way)?;
            (on == ground).then_some(way)
        };
        let rise = rise();
        // (nobody free is in a place)
        let places_at = carry_room::PlacesAt::new();
        let met = |id, at| {
            rise.as_ref()
                .is_some_and(|way| !lift_room::clear_at(tree, c, ground, way, &places_at, id, at))
        };
        let there = |id: Id| {
            let Some(m) = c.body(id).filter(|m| m.pose.frame.node == ground) else {
                return false;
            };
            // One already on its way off goes on until its whole body is clear; any other who walks goes by.
            let sent = walking.contains(&(parent, id));
            let room = if sent { class_radius(c, id) * 1000 } else { 0 };
            stood_on(&floors, m.pose.position, room)
                || (sent || m.linear == Vec3::ZERO) && met(id, None)
        };
        let cut = |id, p| Ok(stood_on(&floors, p, class_radius(c, id) * 1000) || met(id, Some(p)));
        let sent = self.send_off(tree, b, (ground, plan, stock), free, there, cut)?;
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
        let foot = |id| stands(c, id).ok().map(|(node, at)| (id, node, at));
        let on = sent
            .map(|(id, _)| id)
            .or_else(|| on_floor_of(tree, stock, others.filter_map(foot)));
        let clear = sent.and_then(|(_, place)| place);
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
        if let Some(place) = clear.filter(|_| !up) {
            return Ok(vec![place]);
        }
        let on_stock = on_floor_of(tree, stock, foot(on).into_iter());
        let refusal = match on_stock {
            Some(_) => sim::structure::on_part(tree, stock, on, false),
            None => part_blocked(tree, &self.closed, on, stock),
        };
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
        let joins = self.build_joins(parent);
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
        let refusal = asm.skip(tree, (plan, slot), reason, joins, stood, now);
        if on_stock.is_some() && seen && stood.is_some() {
            asm.keep_floor(tree, (plan, slot), parent, stock);
        }
        Err(refusal)
    }

    /// #9197: crew `crew`'s set-down was refused `why`. Where that is for a body the part would come down on, and the body
    /// is a member of the build who stands there idle, it is sent off ([`Engine::send_off`]), and the set-down is asked
    /// again on the next pass. For anybody else there, a member at other work, asleep or holding something among them, or
    /// with no clear place, `why` stands.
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
        let cut = |id, p: Vec3| {
            let r = class_radius(c, id) * 1000;
            let feet = [[-r, -r], [r, -r], [r, r], [-r, r]].map(|[x, z]| [p.x + x, p.z + z]);
            Ok(sim::activity::carry::overlap(&outline, &feet))
        };
        let there = |id| there.contains(&id);
        match self.send_off(tree, b, (k.ground, plan, k.board), free, there, cut)? {
            Some((_, Some(place))) => Ok(vec![place]),
            _ => Err(why),
        }
    }

    /// Recheck the authority behind the request, even when only retaining
    /// a walk already underway. No step or station wait may disclose a hidden job.
    fn crossing_current(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, plan): (Id, Id),
        free: &[&Member],
        need: &Crossing,
        now: Micros,
    ) -> Option<()> {
        let child = need.child;
        let (other_plan, others) = self.scope(tree, need.other)?;
        let members = self.activities.everyone(parent)?;
        let hands = self.activities.members(child)?;
        let m = free.iter().find(|m| m.intent == need.join)?;
        let stock = tree.node(tree.handle(need.stock)?)?;
        let at = stock.place()?;
        let public = |id| {
            tree.handle(id).and_then(|h| tree.node(h)).is_some_and(|n| {
                n.audience() == replica::world_model::Audience::Everyone
                    && shown_as(tree, Some(&self.closed), id) == id
                    && !matches!(replica::who_may::ownership(tree, id), Some((_, true, _)))
            })
        };
        let visible = [
            parent, need.other, child, plan, other_plan, need.stock, need.load,
        ]
        .into_iter()
        .chain(members.iter().chain(others).map(|m| m.body))
        .all(public);
        let asm = self.asm.as_ref()?;
        (visible
            && now < need.until
            && plan == need.plan
            && other_plan == need.goal.0
            && member_parent(tree, child) == Some(need.other)
            && !self.scope_leaving(tree, need.other)
            && goal_of(tree, child) == Some(need.goal)
            && crate::assembly::in_slot(tree, child, sim::activity::carry::SLOT) == Some(need.load)
            && self.activities.holder(need.walk.body) == Some(child)
            && members
                .iter()
                .map(|m| m.intent)
                .eq(need.members.iter().copied())
            && hands
                .iter()
                .map(|m| m.intent)
                .eq(need.joins.iter().copied())
            && hands.iter().all(|h| others.iter().any(|m| same_join(h, m)))
            && stock.parent() == Some(need.ground)
            && stock.slot().is_none()
            && (at.position, at.orientation) == need.pose
            && self.may_send(tree, c, (plan, need.stock), m)
            && c.body(m.body)
                .is_some_and(|p| p.pose.frame.node == need.ground)
            && asm
                .goal_admits(tree, &self.rules, plan, need.slot, Some(need.stock))
                .is_ok()
            && asm
                .goal_admits(tree, &self.rules, other_plan, need.goal.1, Some(need.load))
                .is_ok()
            && !self
                .activities
                .ids()
                .into_iter()
                .any(|a| named_load(tree, a) == Some(need.stock)))
        .then_some(())
    }

    /// A worker cannot lift a floor while a carrier stands on it, and that
    /// carrier needs to walk past this worker. Only the worker's own build
    /// considers moving them, after exhausting its ordinary assignments.
    fn crossed_passage(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, plan): (Id, Id),
        free: &[&Member],
        now: Micros,
    ) -> Option<(usize, Id, Crossing)> {
        use sim::{activity::Tested, ground::scene::on_floor_of};
        if free.is_empty() {
            return None;
        }
        let asm = self.asm.as_ref()?;
        let members = self.activities.everyone(parent)?;
        asm.occupied_floors(tree, parent, plan, members)
            .find_map(|(slot, stock, foot, until)| {
                let child = self.activities.holder(foot)?;
                let other = member_parent(tree, child)?;
                if other == parent {
                    return None;
                }
                let (carry, _, goal) = self.working_part(tree, c, child, now)?;
                let hint = asm.approaches.get(&child)?;
                let crate::assembly::Approach::Passage(walk) = hint.approach else {
                    return None;
                };
                let BuildWait::Refused(r, Some(Tested::Body(id))) = self.build_waits.get(&other)?
                else {
                    return None;
                };
                let index = free.iter().position(|m| m.body == *id)?;
                let m = free[index];
                let ground = carry.ground;
                let current = stands(c, foot).ok()?;
                if walk.body != foot
                    || current != (ground, walk.from)
                    || hint.part != carry.board
                    || hint.goal != goal
                    || asm.tested(child, r) != Some(Tested::Body(m.body))
                    || on_floor_of(tree, stock, [(foot, ground, walk.from)].into_iter())
                        != Some(foot)
                {
                    return None;
                }
                let at = tree.node(tree.handle(stock)?)?.place()?;
                let need = Crossing {
                    plan,
                    other,
                    child,
                    pose: (at.position, at.orientation),
                    members: members.iter().map(|m| m.intent).collect(),
                    walk,
                    until,
                    slot,
                    ground,
                    stock,
                    join: m.intent,
                    load: carry.board,
                    goal,
                    joins: hint.joins.clone(),
                };
                self.crossing_current(tree, c, (parent, plan), free, &need, now)?;
                Some((index, child, need))
            })
    }

    /// The first 100 mm of an admitted carrier walk can already trigger
    /// the ordinary stock retry. Try it, but do not send the worker back
    /// onto the rest of that passage. Other stations remain candidates.
    fn crossing_station(
        &self,
        c: &Controller,
        parent: Id,
        free: &[&Member],
        work: &Work,
    ) -> Option<crate::assembly::Stated> {
        let record = self.joined_clearances.get(&parent)?;
        let need = record.crossing.as_ref()?;
        record.walk.as_ref()?;
        let carrier = need.walk.body;
        if work.0 != Some((need.stock, need.slot))
            || !self
                .asm
                .as_ref()?
                .passing(record.child, need.load, need.ground, need.walk)
        {
            return None;
        }
        let (m, (ground, point, _)) = free
            .iter()
            .zip(&work.1)
            .find(|(m, _)| m.intent == need.join)?;
        let (on, at) = stands(c, carrier).ok()?;
        let room = crate::assembly::passing_room(class_radius(c, carrier), class_radius(c, m.body));
        if *ground != need.ground
            || on != *ground
            || at == need.walk.to
            || crate::assembly::pass_clear(at, need.walk.to, *point, room)
        {
            return None;
        }
        Some(crate::assembly::way_blocked(
            Some(sim::activity::Tested::Body(carrier)),
            format!("{} is passing the pickup place", show(carrier)),
        ))
    }

    fn clear_crossing(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        scope: (Id, Id),
        free: &[&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> Option<(usize, Spot)> {
        let parent = scope.0;
        let c = &b.runner.controller;
        let old = self.joined_clearances.remove(&parent);
        // Reaching the edge of the passage can already let the carrier
        // through. Keep only a walk still in progress under this same join.
        // A displaced grant or a second attempt needs new evidence below.
        if let Some(record) = old.as_ref()
            && let (Some(need), Some(walk)) = (&record.crossing, &record.walk)
            && walks.contains(&(parent, walk.body))
            && b.moving(walk.body) == Some(walk.join)
            && let Some(index) = free
                .iter()
                .position(|m| (m.body, m.intent) == (walk.body, walk.join))
            && c.body(walk.body)
                .is_some_and(|p| p.pose.frame.node == walk.ground)
            && self.may_send(tree, c, (scope.1, need.stock), free[index])
        {
            let spot = (walk.ground, walk.point, walk.face);
            self.joined_clearances.insert(parent, old?);
            return Some((index, spot));
        }
        if let Some(r) = old.as_ref()
            && let Some(need) = &r.crossing
            && now < need.until
            && free.iter().any(|m| m.intent == need.join)
            && self
                .asm
                .as_ref()?
                .passing(r.child, need.load, need.ground, need.walk)
        {
            self.joined_clearances.insert(parent, old?);
            return None;
        }
        let (index, child, need) =
            self.crossed_passage(tree, &b.runner.controller, scope, free, now)?;
        let path = ClearancePath::Passage(need.walk);
        let mut record = old
            .filter(|p| p.child == child && p.crossing.as_deref() == Some(&need))
            .unwrap_or_else(|| JoinedClearance {
                child,
                crossing: Some(Box::new(need)),
                walk: None,
                boxed: None,
                rejected: BTreeMap::new(),
            });
        let place = self.joined_clearance_place(
            tree,
            b,
            parent,
            path,
            &mut [free[index]],
            walks,
            now,
            &mut record,
        );
        self.joined_clearances.insert(parent, record);
        place.ok().flatten().map(|p| (index, p))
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
            .filter(|p| p.child == child && p.crossing.is_none())
            .unwrap_or_else(|| JoinedClearance {
                crossing: None,
                child,
                walk: None,
                boxed: None,
                rejected: BTreeMap::new(),
            });
        let next =
            self.joined_clearance_place(tree, b, parent, path, free, walks, now, &mut clearance);
        if clearance.walk.is_some() || !clearance.rejected.is_empty() || clearance.boxed.is_some() {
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
            ClearancePath::Travel(_, g, _) | ClearancePath::Leg(_, g, ..) => (g, None),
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
            if matches!(self.build_waits.get(&parent), Some(BuildWait::Off { join, body, node, at, .. })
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
            || matches!(path, ClearancePath::Travel(leader, ..) | ClearancePath::Leg(leader, ..) if hands[0].body != leader)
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
        let boxed = Boxed {
            ground_version,
            walk: match path {
                ClearancePath::Travel(_, _, at) | ClearancePath::Leg(_, _, at, _) => [at; 2],
                ClearancePath::Passage(w) => [w.from, w.to],
                ClearancePath::Continue => [front; 2],
            },
            face: match path {
                ClearancePath::Leg(.., q) => Some(q),
                _ => None,
            },
            stood: (crew.iter().map(|&(id, at)| (id, Some(at))))
                .chain(free.iter().map(|m| (m.body, position(m.body))))
                .collect(),
        };
        if let Some((body, was, at)) = &clearance.boxed
            && *was == boxed
            && now - at < BOXED_AGAIN
        {
            return Err(refusal("member.clearance-waiting", show(*body)));
        }
        clearance.boxed = None;
        // The crew's walk in straight pieces, one where its heading stays.
        let pieces = match path {
            ClearancePath::Travel(_, _, goal) => {
                let delta = goal.minus(front).map_err(|_| invalid_station())?;
                if delta.y != 0 || delta == Vec3::ZERO {
                    return Ok(None);
                }
                let (centre, face) = carry.node_at(front, back)?;
                let goal_centre = centre.plus(delta).map_err(|_| invalid_station())?;
                let samples = carry.step_samples(now, (goal_centre, face))?;
                let moved = |&(id, at): &(Id, Vec3)| Some((id, [at, at.plus(delta).ok()?]));
                let crew = crew.iter().map(moved).collect::<Option<Vec<_>>>();
                vec![(crew.ok_or_else(invalid_station)?, samples)]
            }
            ClearancePath::Leg(_, _, goal, face) => {
                super::route::pieces(carry, &crew, goal, face).ok_or_else(invalid_station)?
            }
            ClearancePath::Passage(w) if crew.contains(&(w.body, w.from)) => {
                let samples = carry.step_samples(now, carry.node_at(front, back)?)?;
                vec![(
                    crew.iter().map(|&(id, at)| (id, [at; 2])).collect(),
                    samples,
                )]
            }
            ClearancePath::Passage(_) | ClearancePath::Continue => return Ok(None),
        };
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
            return Ok(None);
        };
        let still: carry_room::Piece = (
            crew.iter().map(|&(id, at)| (id, [at; 2])).collect(),
            [first.1[0]; 2],
        );
        let still = carry_room::swept(tree, carry, still);
        let ends = last.0.clone();
        let pieces: Vec<_> = (pieces.into_iter())
            .map(|p| carry_room::swept(tree, carry, p))
            .collect();
        // Whether every piece leaves the worker room, read up to the first that does not or that is not known.
        let passed = |id, feet| {
            (pieces.iter())
                .map(|piece| carry_room::walk_clearance(c, carry, piece, (id, feet)))
                .find(|clear| *clear != Some(true))
                .unwrap_or(Some(true))
        };
        let current = |id, feet| carry_room::walk_clearance(c, carry, &still, (id, feet));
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
                ends.iter().all(|&(id, [_, end])| {
                    c.build(id).is_some_and(|carrier| {
                        apart(end, point)
                            >= crate::assembly::PUT_REACH + build.size.apart_mm(carrier.size) * 1000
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
            } else if passed(m.body, [at; 2]) != Some(false) && (!rejected || room_to_fit(at)) {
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
                    || surface.check_level_chord(body, point).is_err()
                    || body_blocks(m.body, at, point)
                    || current(m.body, [at, point]) != Some(true)
                    || passed(m.body, [point; 2]) != Some(true)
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
            clearance.boxed = Some((body, boxed, now));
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
        (parent, ground, plan, slot, part): (Id, Id, Id, Option<u64>, Id),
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
                && (named_load(tree, a) == Some(part)
                    || slot.is_some_and(|slot| goal_of(tree, a) == Some((plan, slot))))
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
            // #7793: a crew that takes a part out names its part and no place: a goal is a place to fill. A crew formed
            // on the part itself holds it and names nothing.
            let mut fields = vec![(F_MEMBER_ACTIVITY, parent.to_value())];
            if ground != part {
                fields.push((F_LOAD, Value::Array(vec![part.to_value()])));
            }
            if let Some(slot) = slot {
                let goal = Value::Array(vec![plan.to_value(), Value::Uint(slot)]);
                fields.insert(1, (F_GOAL, goal));
            }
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
            self.activities.start(&mut tr, c, first, child)?;
            if ground == part {
                let by = (now, Actor::Soul(first.soul), Cause::Intent(first.intent));
                self.hold_on_part(&mut tr, c, child, &[], true, by)?;
            }
            Ok(())
        })();
        if let Err(r) = result {
            self.activities.forgotten(child);
            self.activities.stream.truncate(start);
            self.activities.next = tree.next();
            return Err(r);
        }
        *tree = tr;
        if slot.is_some() {
            self.goals.insert(child, false);
        }
        self.collect(None);
        Ok(())
    }

    /// The ordinary placement pass advances roles. A build only learns that a walk ended off its place.
    pub(crate) fn build_places_taken(
        &mut self,
        live: &Tree,
        b: &crate::bodies::Bodies,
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
            if let Ok(mut tree) = self.member_tree(live) {
                let parent = member_parent(&tree, key.0);
                let build = parent.unwrap_or(key.0);
                let kept =
                    self.kept_off(&tree, b, (build, key.1), (node, at), now, parent.is_none());
                // #9185: a build does what needs another place meanwhile. A crew with its part has no other.
                if parent.is_none() {
                    let members = self.activities.members(build).unwrap_or_default();
                    let joins = members.iter().map(|m| m.intent).collect();
                    let off = self.stations_off.entry(key.0).or_default();
                    off.retain(|s| (s.node, s.at) != (node, at));
                    off.push(StationOff {
                        body: key.1,
                        node,
                        at,
                        joins,
                        said: off_place(key.1, node, at, &kept),
                        kept: kept.clone(),
                    });
                }
                self.build_wait(
                    &mut tree,
                    key.0,
                    Some(BuildWait::Off {
                        join: joins[key],
                        body: key.1,
                        node,
                        at,
                        kept,
                    }),
                    now,
                );
            }
            false
        });
    }

    /// Crew `crew` of build `parent` lifts its part, or its part goes down. A lift a body holds is said on the build past
    /// [`SETTLING_SAID`], naming the body (#9201), and is counted as a put refused for one is, in the same count (#9219,
    /// [`crate::assembly::Assembly::stalls`]): held for that long, the world ends it, the part goes down where it was
    /// taken up and its place is passed over until that body has moved. A lift that goes on ends the count, so one held
    /// by whoever only goes by costs nothing. An ordinary carry is never ended here: it is no build's.
    fn lift_waits(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        (parent, crew): (Id, Id),
        now: Micros,
    ) {
        use crate::assembly::{STALLED_CLEARABLE, Stall};
        // A lift ended already whose part cannot go down yet: its carry is still on the lift's track.
        if let Some(kept) = self.kept_lift(tree, (parent, crew)) {
            if kept.is_some() {
                self.build_wait(tree, parent, kept, now);
            }
            return;
        }
        let Some(held) = self.lift_held_for(crew, now) else {
            if self.carries.get(&crew).is_some_and(Carry::lifting)
                && let Some(asm) = self.asm.as_mut()
            {
                asm.unstalled(crew);
            }
            return;
        };
        let part = self.carries.get(&crew).map_or(crew, |k| k.board);
        let by = self.lift_held_by(crew);
        let members = self.activities.members(parent).unwrap_or_default();
        let member = members.iter().any(|m| Some(m.body) == by);
        let joins = members.iter().map(|m| m.intent).collect();
        let why = |words: &dyn Fn(String) -> String| {
            let name = "member.lift-held";
            match by {
                Some(by) => crate::assembly::in_the_way(name, tree, &self.closed, by, words),
                None => refusal(name, words("something".to_owned())).into(),
            }
        };
        let (crew_id, part) = (show(crew), show(part));
        let ended = why(&|who| {
            let s = held / 1_000_000;
            format!("{crew_id}'s lift of {part} was held by {who} for {s} s and is set down again")
        });
        let waits = why(&|who| {
            let next = match by {
                Some(_) if !member => format!(" Next, {who} moves away."),
                _ => String::new(),
            };
            format!("{crew_id}'s lift of {part} waits for {who} to stand clear of it.{next}")
        });
        let cause = match by {
            Some(_) => Stall::Body,
            None => Stall::Unstated,
        };
        let goal = goal_of(tree, crew);
        let Some(asm) = self.asm.as_mut() else { return };
        // The part has not left where it lay, so it has no distance from its place.
        let up = asm.stalls(crew, now, (cause, STALLED_CLEARABLE), i64::MAX, 0);
        if up && let Some(place) = goal {
            // As for a put (#8717 part 2): one of the build's own members is not waited for.
            let stood = by
                .filter(|_| !member)
                .and_then(|id| c.body(id))
                .map(|m| m.pose.position);
            let tested = ended.tested;
            asm.unstalled(crew);
            let said = asm.skip(tree, place, ended, joins, stood, now);
            self.end_lift(c, tree, crew, now);
            self.build_wait(tree, parent, Some(BuildWait::Refused(said, tested)), now);
        } else if held >= SETTLING_SAID {
            let wait = BuildWait::Refused(waits.refusal, waits.tested);
            self.build_wait(tree, parent, Some(wait), now);
        }
    }

    /// What build `parent` says while its crew `crew`, its carry broken off, still holds its part (#9219): who stands
    /// where the part would come down. None when the crew is not kept so; nothing to say while its landing is judged.
    fn kept_lift(&self, tree: &Tree, (parent, crew): (Id, Id)) -> Option<Option<BuildWait>> {
        let on = self.kept_from(crew)?.first().copied();
        let part = self.carries.get(&crew).map_or(crew, |k| k.board);
        let members = self.activities.members(parent).unwrap_or_default();
        Some(on.map(|on| {
            let name = replica::edit::BURIES;
            let said = crate::assembly::in_the_way(name, tree, &self.closed, on, |who| {
                let next = match members.iter().any(|m| m.body == on) {
                    true => String::new(),
                    false => format!(" Next, {who} moves away."),
                };
                format!(
                    "{} still holds {}: set down here, it would come to rest on {who} or shut {who} in.{next}",
                    show(crew),
                    show(part)
                )
            });
            BuildWait::Refused(said.refusal, said.tested)
        }))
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
                .or_else(|| asm.skipped_fact(self.build_parent(tree, activity)?, &r))
        });
        let tested = tested.or_else(|| {
            let off = self.stations_off.get(&activity)?;
            off.iter().find(|s| s.said == r)?.kept.tested()
        });
        BuildWait::Refused(r, tested)
    }

    /// Whether what build `activity` says it waits for is a body in the arc of its part on its way (#8500). A place
    /// passed over for such a body has the same reason, and that one stands: only its own pass takes it back.
    fn waits_for_arc(&self, activity: Id, plan: Id) -> bool {
        matches!(self.build_waits.get(&activity),
            Some(BuildWait::Refused(r, _)) if r.name == super::raise::ARC_BLOCKED_REFUSAL
                && self.asm.as_ref().is_none_or(|asm| asm.skipped_fact(plan,r).is_none()))
    }

    /// Find a delivery on this plan, including a child awaiting its landing verdict.
    /// A refusal of the same name on another build or an ordinary station has no say.
    fn delivery_summary(
        &self,
        tree: &Tree,
        activity: Id,
        reason: &Refusal,
    ) -> Option<(u64, Refusal)> {
        let cause = match reason.name {
            "souls:carry-blocked" => "the load was blocked on the way",
            "souls:carriers-apart" => "the carriers moved too far apart",
            "member.place-unreachable" => "a carrier could not reach its working place",
            _ => return None,
        };
        let plan = self.build_parent(tree, activity)?;
        let asm = self.asm.as_ref()?;
        if let Some((slot, _)) = asm.skipped_for(plan, reason) {
            return Some((
                slot,
                refusal(
                    reason.name,
                    format!(
                        "place {slot} is passed over: {cause}. The wait lasts at most a minute and can end earlier when the way changes or a member joins."
                    ),
                ),
            ));
        }
        self.activities.everyone(activity)?.iter().find_map(|m| {
            let crew = self.activities.holder(m.body)?;
            let (site, slot) = goal_of(tree, crew)?;
            (plan == site
                && member_parent(tree, crew) == Some(activity)
                && asm.stated_by(crew, reason))
            .then(|| (slot, refusal(reason.name, cause)))
        })
    }

    /// #9202. A passed-over place may be reported again after other work.
    /// Recheck access even when the obstacle has not moved. The durable
    /// account must still be safe after a later edit or a cold restart.
    fn write_build_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        now: Micros,
        reason: &Refusal,
        tested: Option<sim::activity::Tested>,
        keep: bool,
    ) -> R<()> {
        use sim::activity::Tested;
        self.activities.next = tree.next();
        let Some((slot, summary)) = self.delivery_summary(tree, activity, reason) else {
            return self
                .activities
                .member_wait(tree, activity, now, reason, tested, keep);
        };
        let visible = match tested {
            Some(Tested::AtRest {
                thing: Some(id), ..
            }) => self.open_obstacle(tree, id),
            Some(Tested::Body(id)) => {
                self.open_obstacle(tree, id) && self.visible_beside(tree, activity, id)
            }
            _ => false,
        };
        let event = if visible {
            (reason, tested)
        } else {
            (&summary, None)
        };
        self.activities.member_wait_as(
            tree,
            activity,
            now,
            event,
            keep,
            Some((slot, &summary.detail)),
        )
    }

    fn build_wait(&mut self, tree: &mut Tree, activity: Id, next: Option<BuildWait>, now: Micros) {
        // A wait written before a restart is on the node and not in memory (#8717): work that goes on empties it.
        let kept = || {
            let node = tree.handle(activity).and_then(|h| tree.node(h));
            node.and_then(|n| n.fields().get(&sim::activity::F_MEMBER_WAIT))
                .is_some_and(|v| !matches!(v, Value::Map(m) if m.is_empty()))
        };
        if self.build_waits.get(&activity) == next.as_ref() && (next.is_some() || !kept()) {
            return;
        }
        let said = next.as_ref().map(BuildWait::said);
        // The same words over the same fact are not said twice, whatever holds them.
        if said.is_some() && self.build_waits.get(&activity).map(BuildWait::said) == said {
            self.build_waits.extend(next.map(|wait| (activity, wait)));
            return;
        }
        let (reason, tested) = said.unwrap_or_else(|| (refusal("", ""), None));
        if self
            .write_build_wait(tree, activity, now, &reason, tested, true)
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

    /// A self-ended carry has no pending order to answer. Record its second failure on
    /// the original build before it takes other work. Do not replace a different wait.
    pub(super) fn count_set_down(
        &mut self,
        tree: &mut Tree,
        parent: Id,
        place: (Id, u64),
        why: (&'static str, Option<Id>),
        now: Micros,
    ) {
        if self
            .scope(tree, parent)
            .is_none_or(|(plan, _)| plan != place.0)
            || self.scope_leaving(tree, parent)
            || crate::assembly::in_slot(tree, place.0, place.1).is_some()
        {
            return;
        }
        let joins = self.build_joins(parent);
        let Some(said) = self
            .asm
            .as_mut()
            .and_then(|a| a.fell_short(tree, place, why, joins, now))
        else {
            return;
        };
        // The enclosing break-off collects these events alongside the set-down.
        let keep = !self.build_waits.contains_key(&parent);
        if self
            .write_build_wait(tree, parent, now, &said.refusal, said.tested, keep)
            .is_ok()
            && keep
        {
            self.build_waits
                .insert(parent, BuildWait::Refused(said.refusal, said.tested));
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
        c: Option<&Controller>,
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
                let at = |body| stands_at(&tree, &self.entries, c?, body, now);
                asm.turned_back(crew, now, r.clone(), &at);
            }
            // A checked ground put was refused after its track ended. Its old place
            // is occupied. Try the next one once the same crew has its load back.
            if r.name == sim::edit::safety::OVERLAPS
                && let Some(tries) = self.lay_tries.get(&crew)
                && tries.tried < LAY_BESIDE.len()
            {
                self.next_lay_place(crew, tries.tried, Some(r.clone()));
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
        (members, free): (&[Member], &[&Member]),
        avoid: &BTreeSet<(u64, Id)>,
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
        // walking goes by. Whom the build itself sends off ([`Self::may_send`], #9257), and anybody on a floor the part
        // itself holds (#8774), is seen to once a crew has the part (true).
        let in_way = |part: Id, pose: (Vec3, Quat), load: &Load| -> Option<(Id, bool)> {
            let way = lift_room::rise(load, pose, origin.y)?;
            let lifters = free.get(..load.crew as usize).unwrap_or(free);
            let near: Vec<Id> = lift_room::near_rise(tree, c, ground, load, way[0].0)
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
            let (idle, near): (Vec<Id>, Vec<Id>) = near.into_iter().partition(|id| {
                let mut idle = free.iter().skip(lifters.len());
                idle.any(|m| m.body == *id && self.may_send(tree, c, (plan, part), m))
            });
            let met = |ids: Vec<Id>| {
                lift_room::body_in_rise(tree, c, ground, load, way, &places_at, ids.into_iter())
            };
            let (other, idle) = (met(near).ok()?, met(idle).ok()?);
            let sent = idle.or_else(|| on.first().copied()).map(|who| (who, true));
            other.map(|who| (who, false)).or(sent)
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
                    // #9185: no part whose crew's place for it is kept off, while another part will do.
                    if avoid.contains(&(slot, n.id())) {
                        return None;
                    }
                    let load = self.loads.get(k)?;
                    // A part already laid at this place needs its raising crew. Check
                    // privacy for everyone we would send, before naming any stock.
                    let raise = self.raise_here(tree, ground, (plan, slot), n.id(), origin);
                    let geo = raise.as_ref().ok().and_then(Option::as_ref);
                    let takes = step_crew(load, geo);
                    if free
                        .iter()
                        .take(takes as usize)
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
                    Some(((geo.is_none(), distance), n.id(), *h, load, takes, raise))
                })
                .collect();
            stock.sort_unstable_by_key(|(d, id, ..)| (*d, *id));
            let (mut picked, mut stood_on, mut blocked) = (None, None, None);
            for one in stock {
                let ((carried, _), part, h, load, ..) = one;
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
            let (_, part, h, load, takes, raise) = picked.ok_or(blocked.unwrap_or(absent))?;
            let Some(hands) = free.get(..takes as usize) else {
                // Keep the same wait as when nobody was free. A changing count of
                // busy workers does not mean the build needs another member.
                if takes <= members.len() as u64 {
                    return Err(missing());
                }
                if members.iter().any(|m| private(tree, plan, part, m.soul)) {
                    return Err(refusal("object.private", ""));
                }
                return Err(crew_short(part, takes, members.len()));
            };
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
            let carry_stations = || {
                stations(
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
                )
            };
            let stations = match raise? {
                Some(geo) => {
                    raise::check_sides(&bodies)?;
                    raise::crew_places(&geo, grips, part, &bodies)?
                }
                None => carry_stations()?,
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

    /// #7793, a take-apart's next part and where its crew stands to take it: the last filled place that keeps no
    /// other filled ([`sim::structure::Structure::keeps`]), whose part lies along a line, is carried by two, is no
    /// other crew's and has an origin on this ground. Its two stand at its ends on its own line, as a crew that asks
    /// the unseat itself does. A place passed over does not hide an earlier one; the first reason is kept.
    fn take_stations(
        &self,
        tree: &Tree,
        c: &Controller,
        (activity, plan): (Id, Id),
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
        if roles
            .iter()
            .any(|r| members.iter().filter(|m| m.role == r.name).count() < r.least)
        {
            return Err(missing());
        }
        let (ground, _) = stands(c, free.first().ok_or_else(missing)?.body)?;
        // The wait is read on the parent. Check everyone who could read it before naming
        // the plan or a part, including the case where a standing part needs holders.
        let visible = |part| {
            if members
                .iter()
                .any(|m| replica::who_may::private_to(tree, part, m.soul).is_some())
            {
                Err(refusal("object.private", ""))
            } else {
                Ok(())
            }
        };
        visible(plan)?;
        let unread = || refusal("member.plan-unread", show(plan));
        let gh = tree.handle(ground).ok_or_else(missing)?;
        let asm = self
            .asm
            .as_ref()
            .ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let keeps = asm.structure().keeps(tree, plan).ok_or_else(unread)?;
        let claims: BTreeSet<_> = self
            .activities
            .ids()
            .into_iter()
            .filter(|&a| member_parent(tree, a).is_some())
            .filter_map(|a| named_load(tree, a))
            .collect();
        let consider = |slot: u64| -> R<Work> {
            let part = crate::assembly::in_slot(tree, plan, slot).ok_or_else(unread)?;
            visible(part)?;
            let ph = tree.handle(part).ok_or_else(unread)?;
            let n = tree.node(ph).ok_or_else(unread)?;
            if claims.contains(&part) {
                return Err(refusal("member.part-assigned", show(part)));
            }
            let load = self
                .loads
                .get(plain(n.kind().as_str()))
                .ok_or_else(|| refusal("member.part-not-carried", show(part)))?;
            let hands = free.get(..load.crew as usize).ok_or_else(missing)?;
            if hands.len() != 2 {
                return Err(refusal(
                    "member.part-by-more",
                    format!(
                        "{} is carried by {}: not taken down yet",
                        show(part),
                        hands.len()
                    ),
                ));
            }
            if !sim::activity::carry::origin(tree, part)
                .is_some_and(|o| o.frame.node == ground && o.frame.slot.is_none())
            {
                return Err(refusal(
                    "member.origin-missing",
                    format!("{} has no place on this ground it lay at", show(part)),
                ));
            }
            let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
            let center = world.point(load.middle).map_err(|_| invalid_station())?;
            if asm.structure().stands(n.kind().as_str()) {
                return Err(refusal(
                    "member.part-stands",
                    format!("{} stands: it is laid down first", show(part)),
                ));
            }
            let Some(axis) = load.lies_along(world.rot)? else {
                return Err(invalid_station());
            };
            let [back, front] = load.places();
            let places = hands
                .iter()
                .zip([(front, load.grips[1]), (back, load.grips[0])])
                .map(|(m, (along, grip))| {
                    let (floor, feet) = stands(c, m.body)?;
                    if floor != ground {
                        return Err(missing());
                    }
                    // At its end on the part's own line; where a member that holds a part stands too near that
                    // place to stand there, the nearest place across the line that is clear of it, within a step.
                    let size = body_class(c, m.body);
                    let clear = |p: Vec3| {
                        members
                            .iter()
                            .filter(|o| self.activities.holder(o.body).is_some())
                            .all(|o| {
                                stands(c, o.body).is_ok_and(|(g, at)| {
                                    g != ground
                                        || apart(at, p)
                                            >= size.apart_mm(body_class(c, o.body)) * 1000
                                })
                            })
                    };
                    let at = |across: i64| {
                        let [x, z] = Load::stand_at([center.x, center.z], axis, [along, across]);
                        Vec3::new(x, feet.y, z)
                    };
                    // Never beyond a grip's reach of its own grip on the plan, as a take asks.
                    let [gx, gz] = Load::stand_at([center.x, center.z], axis, [grip, 0]);
                    let reaches = |p: &Vec3| {
                        apart(Vec3::new(gx, p.y, gz), *p) <= sim::activity::carry::GRIP_REACH
                    };
                    let point = (1..=5)
                        .flat_map(|k| [k * 100_000, -k * 100_000])
                        .map(at)
                        .find(|p| !clear(at(0)) && clear(*p) && reaches(p))
                        .unwrap_or(at(0));
                    check_delta(feet, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    Ok((ground, point, face))
                })
                .collect::<R<_>>()?;
            Ok((Some((part, slot)), places))
        };
        let mut waiting = None;
        for (&slot, kept) in keeps.iter().rev() {
            if kept.is_empty() {
                match consider(slot) {
                    Ok(job) => return Ok(job),
                    Err(r) => {
                        waiting.get_or_insert(r);
                    }
                }
            }
        }
        let (slot, kept) = match (waiting, keeps.iter().next_back()) {
            (Some(r), _) => return Err(r),
            (None, None) => return Ok((None, vec![])),
            (None, Some(last)) => last,
        };
        // Every filled place keeps another up: a part that stands and is held by fewer than hold it gets its holders,
        // two of the free members beside it, one at each end of it. Held, it no longer needs the parts that brace it.
        let kept_up = || {
            refusal(
                "member.part-kept",
                format!("place {slot} keeps {kept:?} up"),
            )
        };
        for &slot in keeps.keys().rev() {
            let Some(part) = crate::assembly::in_slot(tree, plan, slot) else {
                continue;
            };
            let Some((ph, n)) = tree.handle(part).and_then(|h| Some((h, tree.node(h)?))) else {
                continue;
            };
            let k = n.kind().as_str();
            if !asm.structure().stands(k) {
                continue;
            }
            visible(part)?;
            let (held, formed) = self.member_holders(tree, activity, part);
            if held >= self.hold_count(k) {
                continue;
            }
            if formed {
                return Err(refusal(
                    "member.holder-missing",
                    format!("{} is held by {held}", show(part)),
                ));
            }
            let hands = free.get(..2).ok_or_else(missing)?;
            let half = self.loads.get(plain(k)).ok_or_else(kept_up)?.half;
            let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
            let plan_h = tree.handle(plan).ok_or_else(unread)?;
            let plan_node = tree.node(plan_h).ok_or_else(unread)?;
            let pk = plan_node.kind().as_str();
            let interchangeable = self.hold_count(k) == 1
                && asm.symmetric.contains(plain(k))
                && self
                    .entries
                    .get(plain(k))
                    .is_some_and(|e| e.get("crew").and_then(|c| c.get("hold_mm")).is_none())
                && self
                    .entries
                    .get(plain(pk))
                    .and_then(|e| e.get("slots"))
                    .and_then(Json::obj)
                    .and_then(|s| s.get(usize::try_from(slot.checked_sub(1)?).ok()?))
                    .is_some_and(|(_, entry)| entry.get("approach_mdeg").is_none());
            let ends = if interchangeable {
                let turn = crate::assembly::slot_turn(&asm.slot_turns, pk, slot)?;
                let part = sim::ground::scene::xform_to(tree, ph, plan_h).map_err(|_| unread())?;
                holder_ends(interchangeable, turn, part.rot)
            } else {
                [-1, 1]
            };
            let places = hands
                .iter()
                .zip(ends)
                .map(|(m, side)| {
                    let (floor, feet) = stands(c, m.body)?;
                    if floor != ground {
                        return Err(missing());
                    }
                    let hands = grips::HOLD_HANDS.map(|y| Vec3::new(side * half.x, y, 0));
                    let hold = grips::Hold {
                        body: m.body,
                        grip: String::new(),
                        at: hands[0],
                        hands,
                    };
                    let p = grips::stance_for(&hold, body_class(c, m.body))
                        .and_then(|(at, _)| world.point(at).ok())
                        .ok_or_else(invalid_station)?;
                    let point = Vec3::new(p.x, feet.y, p.z);
                    check_delta(feet, point)?;
                    let face = sim::activity::carry::yaw_toward([
                        world.pos.x - point.x,
                        world.pos.z - point.z,
                    ])?;
                    Ok((ground, point, face))
                })
                .collect::<R<_>>()?;
            return Ok((Some((part, slot)), places));
        }
        Err(kept_up())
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

/// #7793: a refused feed-out is worked out once while its crew stands where it stood, and again a second on, when one of
/// it stands elsewhere, or for another part.
#[test]
fn a_refused_feed_out_is_worked_out_once_while_its_crew_stands_still() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let at = |x| Vec3::new(x, 0, 0);
    let (mut kept, asked) = (BTreeMap::new(), std::cell::Cell::new(0));
    let mut ask = |part, x, now| {
        let r = kept_feed(
            &mut kept,
            id(1),
            (part, [(id(2), at(x)), (id(3), at(5))], now),
            || {
                asked.set(asked.get() + 1);
                Err((None, format!("no {}", asked.get()), 0))
            },
        );
        (asked.get(), r.err().map(|e| e.1))
    };
    let said = |n: usize| (n, Some(format!("no {n}")));
    assert_eq!(ask(id(9), 0, 0), said(1));
    assert_eq!(ask(id(9), 0, FEED_KEPT - 1), said(1), "kept");
    assert_eq!(ask(id(9), 0, FEED_KEPT), said(2), "a second on");
    assert_eq!(ask(id(9), 1, FEED_KEPT), said(3), "one stands elsewhere");
    assert_eq!(ask(id(8), 1, FEED_KEPT), said(4), "another part");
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

/// A part at its foot needs its raising crew. While carried, it keeps its
/// carrying crew until the lay is complete and a new crew can form (#9142).
fn step_crew(load: &Load, raise: Option<&Raise>) -> u64 {
    raise.map_or(load.crew, |geo| geo.spec.crew.max(2))
}

fn crew_short(part: Id, takes: u64, members: usize) -> Refusal {
    let more = takes - members as u64;
    refusal(
        "member.crew-missing",
        format!(
            "{} takes {takes} together; this build has {members}; next: {more} more join this build",
            show(part)
        ),
    )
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

    /// #9202: a crew's walk given up for a body names it in its words and as its fact, one and the same; a member, whom
    /// nobody is asked to move, and the ground are in the words alone. When it is tried again is not said here.
    #[test]
    fn a_walk_given_up_names_one_body_in_its_words_and_its_fact() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let stood = Vec3::new(67_100_000, 0, -26_081_000);
        let there = |member| {
            Some(InTheWay {
                body: id(9),
                stood,
                member,
            })
        };
        let place = "a carrier could not reach its working place";
        for (by, until, said, named) in [
            (
                there(false),
                Until::Ground,
                ": 07:9 is in the way",
                Some((id(9), stood)),
            ),
            (
                there(false),
                Until::At(0),
                ": 07:9 is in the way",
                Some((id(9), stood)),
            ),
            (there(true), Until::At(0), ": a member is in the way", None),
            (None, Until::Ground, ": no ground leads there for it", None),
            (None, Until::At(0), ", though the ground leads there", None),
        ] {
            let kept = KeptOff { by, until };
            if by.is_some() {
                let (hidden, fact) = off_given_up(&kept, |_| false);
                assert_eq!(fact, None);
                assert!(!hidden.detail.contains("07:9"));
                assert!(
                    kept.changed(|| false, |_| None),
                    "internal movement still observed"
                );
            }
            let (r, fact) = off_given_up(&kept, |_| true);
            assert_eq!(
                (r.name, r.detail, fact),
                ("member.place-unreachable", format!("{place}{said}"), named)
            );
        }
    }

    #[test]
    fn i9379_side_places_expire_on_either_join_the_seat_or_the_map() {
        // The turning fixture supplies a real slotted part, ground, two
        // joins and controller positions. An approach remembers all four.
        let (e, mut tree, c, mut a) = super::super::turning::support_tests::fixture(None, 400_000);
        let crew = a.target.unwrap();
        let k = &e.carries[&crew];
        let mut hands = e.activities.members(crew).unwrap().to_vec();
        let h = tree.handle(k.board).unwrap();
        let g = tree.handle(k.ground).unwrap();
        // The plain carry fixture has no installed plan's slot points.
        // Give this slot an origin just as the scene records one for a plan.
        let row = [sim::activity::carry::SLOT, 0, 0, 0].map(Value::Uint);
        let point = crate::carrier::set(
            crew,
            sim::ground::scene::F_SLOTS,
            Value::Array(vec![Value::Array(row.to_vec())]),
        );
        let mut effect = crate::carrier::entry(
            &tree,
            crew,
            vec![point],
            5_000_000,
            Cause::World,
            Actor::World,
        )
        .unwrap();
        effect.envelope.sequence = tree.next();
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(e.header.hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ]));
        let part = replica::effects::Part::read(&replica::encode::encode(&v).unwrap()).unwrap();
        tree.apply(&e.header, &part).unwrap();
        let w = sim::ground::scene::xform_to(&tree, h, g).unwrap();
        let joins = [0, 1].map(|i| (hands[i].body, hands[i].intent));
        let mut feet = joins.map(|(b, _)| (b, stands(&c, b).unwrap().1));
        let mut side = TakeSide {
            plan: crew,
            part: k.board,
            ground: k.ground,
            pose: (w.pos, w.rot),
            slot: tree.node(h).unwrap().slot().unwrap(),
            version: 6,
            joins,
            goals: feet.map(|(_, p)| p),
        };
        assert!(side.matches(&tree, k.board, k.ground, &hands, 6));
        assert!(!side.arrived(&a, feet));
        a.id = hands[0].intent;
        assert!(side.arrived(&a, feet));
        feet[1].1.z += skills::route::ON_SPOT + 1;
        assert!(!side.arrived(&a, feet));
        assert!(!side.matches(&tree, k.board, k.ground, &hands, 7));
        for i in 0..2 {
            hands[i].intent = crew;
            assert!(!side.matches(&tree, k.board, k.ground, &hands, 6));
            hands[i].intent = joins[i].1;
        }
        side.slot += 1;
        assert!(!side.matches(&tree, k.board, k.ground, &hands, 6));
        side.slot -= 1;
        side.pose.0.y += 1;
        assert!(!side.matches(&tree, k.board, k.ground, &hands, 6));
    }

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
            crossing: None,
            child: id(4),
            walk: None,
            boxed: None,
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
            crossing: None,
            child: id(4),
            walk: None,
            boxed: None,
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
    fn blocked_place_names_the_worker_and_that_the_ground_must_change() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let kept = KeptOff {
            by: None,
            until: Until::Ground,
        };
        let r = off_place(id(6), id(1), at, &kept);
        assert_eq!(r.name, "member.place-unreachable");
        assert_eq!(
            r.detail,
            "07:6 could not reach the working place at (67000, -26081) mm on 07:1: no ground leads there for it. The builders have nothing to do for this: the place is tried again once the ground there has changed or a member joins or leaves. Next, clear the place, or let another worker join."
        );
    }

    /// #9185: a place a body stands in the way of says who, that the builders have nothing to do, and asks nobody to
    /// join again.
    #[test]
    fn a_place_a_body_stands_in_the_way_of_names_that_body_and_asks_no_builder_for_anything() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let kept = |by, until| KeptOff { by, until };
        let there = |member| {
            Some(InTheWay {
                body: id(9),
                stood: at,
                member,
            })
        };
        let place = "07:6 could not reach the working place at (67000, -26081) mm on 07:1";
        let wait = "The builders have nothing to do for this: the place is tried again";
        for (kept, said) in [
            (
                kept(there(false), Until::At(0)),
                format!(
                    "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on. Next, 07:9 moves away."
                ),
            ),
            (
                kept(there(true), Until::At(0)),
                format!("{place}: 07:9 is in the way. {wait} once 07:9 has moved, or a minute on."),
            ),
            (
                kept(there(false), Until::Ground),
                format!(
                    "{place}: 07:9 is in the way. {wait} once 07:9 has moved, or the ground there has changed. Next, 07:9 moves away."
                ),
            ),
            (
                kept(None, Until::At(0)),
                format!("{place}, though the ground leads there. {wait} a minute on."),
            ),
        ] {
            let r = off_place(id(6), id(1), at, &kept);
            assert_eq!((r.name, r.detail), ("member.place-unreachable", said));
        }
    }

    #[test]
    fn i9380_a_hidden_occupant_can_move_without_being_named() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let who = id(9);
        let at = Vec3::new(67_000_000, 0, -26_081_000);
        let old = InTheWay {
            body: who,
            stood: at,
            member: false,
        };
        let kept = KeptOff {
            by: None,
            until: Until::Near(STATION_AGAIN, Some(old)),
        };
        let said = off_place(id(6), id(1), at, &kept);
        assert!(!said.detail.contains(&show(who)));
        assert!(!said.detail.contains("no ground"));
        assert!(kept.tested().is_none());
        let untouched = || panic!("a near wait must not rescan ground");
        // One direct body lookup at each clock sample. A second
        // enumeration, even for a hidden occupant, would panic here.
        for now in (0..STATION_AGAIN).step_by(50_000) {
            let reads = std::cell::Cell::new(0);
            assert!(!kept.due(now));
            assert!(!kept.changed(untouched, |id| {
                reads.set(reads.get() + 1);
                assert_eq!(id, who);
                Some(at)
            }));
            assert_eq!(reads.get(), 1);
        }
        assert!(kept.changed(untouched, |_| None));
        assert!(kept.changed(untouched, |_| Some(Vec3::ZERO)));
        assert!(!kept.due(STATION_AGAIN - 1));
        assert!(kept.due(STATION_AGAIN));
    }

    #[test]
    fn i9380_a_person_must_keep_every_available_fine_place() {
        use replica::kinds::sizes::Size::{Giant, Standard};
        let points =
            sim::spots::fine_places(Vec3::ZERO, crate::bodies::ON_PLACE).collect::<Vec<_>>();
        assert_eq!(points.len(), 24);
        let kept = |x, y, size| {
            points
                .iter()
                .all(|&p| sim::spots::kept_by_standing(Standard, p, true, size, Vec3::new(x, y, 0)))
        };
        assert!(kept(499_999, 0, Standard));
        assert!(!kept(500_000, 0, Standard));
        assert!(kept(500_000, 0, Giant));
        assert!(!kept(0, 5_000_000, Giant));
    }

    /// #9185: a place nothing leads to is tried again once the ground leads there, never by the clock; one a body is in
    /// the way of once that body is [`crate::assembly::moved_off`] or gone, and at its time.
    #[test]
    fn a_kept_off_station_is_tried_again_once_the_ground_or_the_body_has_changed() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let at = Vec3::new(1_000_000, 0, 0);
        let wall = KeptOff {
            by: None,
            until: Until::Ground,
        };
        assert!(!wall.changed(|| false, |_| None) && !wall.due(Micros::MAX));
        assert!(wall.changed(|| true, |_| None));
        let by = Some(InTheWay {
            body: id(9),
            stood: at,
            member: false,
        });
        for until in [Until::Ground, Until::At(60)] {
            let sat = KeptOff { by, until };
            assert!(!sat.changed(|| false, |_| Some(at)));
            assert!(sat.changed(|| false, |_| Some(Vec3::new(1_200_000, 0, 0))));
            assert!(sat.changed(|| false, |_| None));
        }
        let stands = KeptOff {
            by,
            until: Until::At(60),
        };
        assert!(!stands.changed(|| true, |_| Some(at)));
        assert!(!stands.due(59) && stands.due(60));
    }

    /// #9185: work that needs a kept-off place gives way to the next part, then to the next place; with nothing else to
    /// do its reason is the build's, and once its time is up it is tried again. A place whose time is up never comes
    /// before other work.
    #[test]
    fn a_kept_off_station_gives_way_to_other_work_and_is_tried_again_when_its_time_is_up() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let ground = id(1);
        let v = |x: i64| Vec3::new(x, 0, 0);
        let off = |x: i64, again: Micros| StationOff {
            body: id(3),
            node: ground,
            at: v(x),
            kept: KeptOff {
                by: None,
                until: Until::At(again),
            },
            joins: BTreeSet::new(),
            said: refusal("member.place-unreachable", x.to_string()),
        };
        // Parts 11 and 12, for places 1 and 2, in that order; a part's station is at its own number.
        let choose = |avoid: &BTreeSet<(u64, Id)>| {
            [(1, 11), (1, 12), (2, 11), (2, 12)]
                .into_iter()
                .find(|&(slot, part)| !avoid.contains(&(slot, id(part))))
                .map(|(slot, part)| {
                    let at = i64::try_from(part).unwrap();
                    (
                        Some((id(part), slot)),
                        vec![(ground, v(at), Quat::IDENTITY)],
                    )
                })
                .ok_or_else(|| refusal("member.part-missing", ""))
        };
        let job =
            |off: &[StationOff], now| around_stations(off, now, choose, |_| None).map(|w| w.0);
        assert_eq!(job(&[], 0).unwrap(), Some((id(11), 1)));
        assert_eq!(job(&[off(11, 60)], 0).unwrap(), Some((id(12), 1)));
        assert_eq!(job(&[off(11, 60)], 60).unwrap(), Some((id(12), 1)));
        let both = [off(11, 60), off(12, 90)];
        let said = job(&both, 59).unwrap_err().refusal;
        assert_eq!(
            (said.name, said.detail.as_str()),
            ("member.place-unreachable", "11")
        );
        assert_eq!(job(&both, 60).unwrap(), Some((id(11), 1)));
        // #9363: do not reclaim a crossing station even when its ordinary
        // timer has expired. Another piece or another place can be used now.
        let across = |w: &Work| {
            (w.0 == Some((id(11), 1))).then(|| {
                crate::assembly::way_blocked(Some(sim::activity::Tested::Body(id(8))), "crossing")
            })
        };
        assert_eq!(
            around_stations(&[], 0, |_| choose(&BTreeSet::new()), across)
                .unwrap_err()
                .tested,
            Some(sim::activity::Tested::Body(id(8)))
        );
        assert_eq!(
            around_stations(&[], 0, choose, across).unwrap().0,
            Some((id(12), 1))
        );
        assert_eq!(
            around_stations(&both, 60, choose, across).unwrap().0,
            Some((id(11), 2))
        );
        assert_eq!(job(&[], 0).unwrap(), Some((id(11), 1)));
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
            lying: false,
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

    /// #9356. A pending departure can use only the original active crew.
    /// A clearance may have no placement goal. Its load in the actual
    /// slot, current hands and both memberships are still required.
    fn joined_hands(&self, tree: &Tree, carry: &Carry, members: &[Member], phase: &str) -> bool {
        let crew = carry.activity;
        let Some(parent) = member_parent(tree, crew) else {
            return false;
        };
        let Some((plan, _)) = self.scope(tree, parent) else {
            return false;
        };
        let Some(holds) = holds_on(tree, crew) else {
            return false;
        };
        holds.phase == phase
            && holds.load == carry.board
            && holds.holds.len() == members.len()
            && members.len() >= 2
            && members.len() as u64 >= carry.load.crew
            && crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT) == Some(carry.board)
            && named_load(tree, crew).is_none_or(|p| p == carry.board)
            && goal_of(tree, crew).is_none_or(|(p, _)| p == plan)
            && members.iter().all(|m| {
                self.follower_join(tree, m.body, m.soul) == Some((crew, m.intent))
                    && holds.of(m.body).is_some_and(|h| {
                        sim::slots::hands::on_load(tree, m.body).is_some_and(|v| {
                            v.activity == crew && v.load == carry.board && v.hands == h.needs()
                        })
                    })
            })
    }

    /// Restore only recorded hands on a joined crew that had
    /// accepted a departure. Never infer a holder from the pending order.
    pub(super) fn resume_joined_leave(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        carry: &mut Carry,
        (here, floor): ((Vec3, Quat), i64),
        now: Micros,
    ) -> bool {
        let crew = carry.activity;
        let Some(parent) = member_parent(tree, crew) else {
            return false;
        };
        let Some(members) = self.activities.members(crew) else {
            return false;
        };
        let [front, back, sides @ ..] = members else {
            return false;
        };
        if !self.joined_hands(tree, carry, members, grips::CARRY)
            || ![parent, crew].into_iter().any(|at| {
                parked_leaves(tree, at).is_ok_and(|acts| {
                    acts.iter().any(|a| {
                        a.target == Some(at)
                            && self.kept_leaves.contains(&a.id)
                            && members.iter().any(|m| a.body == m.body && a.soul == m.soul)
                    })
                })
            })
        {
            return false;
        }
        if !tree
            .handle(carry.board)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| {
                n.parent() == Some(crew)
                    && n.slot() == Some(sim::activity::carry::SLOT)
                    && n.place().is_some_and(|p| {
                        self.loads
                            .for_kind(n.kind().as_str())
                            .is_some_and(|l| l.held_at(p.position, p.orientation).is_ok())
                    })
            })
            || !tree
                .handle(crew)
                .and_then(|h| tree.node(h))
                .is_some_and(|n| {
                    n.parent() == Some(carry.ground)
                        || sim::activity::carry::node_frame(tree, crew, carry.ground).is_some()
                })
        {
            return false;
        }
        let hands = self.reaches(tree, c, slots, crew);
        if hands.len() != members.len()
            || crate::assembly::out_of_reach(&hands, here).is_err()
            || !members
                .iter()
                .all(|m| hands.iter().any(|g| g.body == m.body))
        {
            return false;
        }
        let foot = |m: &Member| {
            let body = c.body(m.body)?;
            (body.pose.frame.node == carry.ground
                && body.pose.frame.slot.is_none()
                && matches!(body.pose.support, replica::pose::Support::Surface { .. }))
            .then(|| feet(body))
            .flatten()
            .filter(|p| p.y == floor)
        };
        let (Some(f), Some(k)) = (foot(front), foot(back)) else {
            return false;
        };
        let Some(beside) = sides
            .iter()
            .map(|m| Some((m.body, Carry::place_of(f, k, foot(m)?))))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        let Ok(pose) = carry.node_at(f, k) else {
            return false;
        };
        if pose != here && carry.hold_at(pose, here).is_err() {
            return false;
        }
        carry.sides = beside;
        carry.span = apart(f, k);
        carry.track.push((now, here.0, here.1));
        true
    }

    /// A genuine member asking about this child or the build it joined.
    /// Spare side carriers keep the ordinary transfer to the remaining crew.
    pub(super) fn joined_leave(&self, tree: &Tree, crew: Id, ask: &Act) -> bool {
        let Some(parent) = member_parent(tree, crew) else {
            return false;
        };
        (ask.target == Some(parent) || ask.target == Some(crew))
            && self
                .carries
                .get(&crew)
                .is_some_and(|k| side_goes_on(k, ask.body).is_none())
            && self.activities.members(crew).is_some_and(|ms| {
                ms.iter().any(|m| {
                    (m.body, m.soul) == (ask.body, ask.soul)
                        && self.follower_join(tree, m.body, m.soul) == Some((crew, m.intent))
                })
            })
    }

    /// The original request authorizes just this approach. Even a successful
    /// route check cannot keep a replaced leg or an expired request alive.
    fn departure_current(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        leg: super::Led,
        now: Micros,
    ) -> bool {
        let Some(w) = self.leave_walks.get(&crew) else {
            return false;
        };
        let Some(carry) = self.carries.get(&crew) else {
            return false;
        };
        let Some(ms @ [front, back]) = self.activities.members(crew) else {
            return false;
        };
        let (parent, plan, slot) = w.task;
        if !w.owns(leg, now)
            || !self.kept_leaves.contains(&w.intent)
            || (carry.board, carry.ground, front.intent, back.intent) != w.owner
            || front.body != leg.front
            || !carry.sides.is_empty()
            || member_parent(tree, crew) != Some(parent)
            || self.scope(tree, parent).map(|v| v.0) != Some(plan)
            || goal_of(tree, crew) != slot
            || !self.joined_hands(tree, carry, ms, grips::CARRY)
            || [front, back]
                .iter()
                .any(|m| private(tree, plan, carry.board, m.soul))
            || self
                .bound(
                    tree,
                    front.body,
                    "carry:walk",
                    Some(carry.ground),
                    &BTreeMap::from([(CREW_WALK, crew.to_value())]),
                )
                .is_some()
            || ![crew, parent].into_iter().any(|a| {
                parked_leaves(tree, a).is_ok_and(|ls| {
                    ls.iter()
                        .any(|q| q.id == w.intent && self.joined_leave(tree, crew, q))
                })
            })
        {
            return false;
        }
        let grips = self.reaches(tree, &b.runner.controller, &b.slots, crew);
        w.same_hands(&grips)
    }

    pub(crate) fn stop_stale_departures(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        now: Micros,
        open: impl Fn(Id) -> bool,
    ) {
        let stale: Vec<_> = self
            .led
            .iter()
            .filter_map(|(&crew, &leg)| {
                let leave = leg.departure?;
                let exact = leg
                    .goal
                    .is_some_and(|p| b.walking_for((crew, leg.front), leg.walk, p, leave));
                (!exact || !open(leave) || !self.departure_current(tree, b, crew, leg, now))
                    .then_some(crew)
            })
            .collect();
        for crew in stale {
            self.led.remove(&crew);
        }
        // Even when a landing already removed its leader, the old place
        // walk must end before motion. A new walk starts with no such tag.
        b.retain_departures(|a, body, join, goal, leave| {
            self.led.get(&a).is_some_and(|leg| {
                (leg.front, leg.walk, leg.goal, leg.departure)
                    == (body, join, Some(goal), Some(leave))
            })
        });
    }

    pub(crate) fn still_leading(&self, crew: Id, leg: super::Led) -> bool {
        self.led.get(&crew) == Some(&leg)
    }

    /// #9340: try the ordinary straight set-down first. If that rest would
    /// tip, find a nearby supported place and have the carriers walk there.
    /// Nothing here releases a grip or completes the pending leave.
    #[allow(clippy::too_many_arguments)]
    fn joined_rest(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        leave: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) -> R<Option<(Member, Id, Vec3, Quat)>> {
        let c = &b.runner.controller;
        if self.working(c, crew, now) || self.kept.contains_key(&crew) {
            return Ok(None);
        }
        let wait = || {
            refusal(
                "member.leave-held",
                "the crew holds its part until it can reach a supported rest; next: clear the way and the ground below",
            )
        };
        let members = self.activities.members(crew).ok_or_else(wait)?;
        let m = members.first().ok_or_else(wait)?.clone();
        let k = members.get(1).ok_or_else(wait)?;
        let carry = &self.carries[&crew];
        if !self.joined_hands(tree, carry, members, grips::CARRY)
            || carry.sides.len() + 2 != members.len()
            || carry
                .sides
                .iter()
                .zip(members.iter().skip(2))
                .any(|((body, _), m)| *body != m.body)
        {
            self.leave_walks.remove(&crew);
            self.lay_ways.remove(&crew);
            return Err(wait());
        }
        if members
            .iter()
            .any(|h| c.carried(h.body) || busy(crew, h.body))
        {
            return Err(wait());
        }
        let (ground, front) = stands(c, m.body)?;
        if ground != self.carries[&crew].ground {
            return Err(wait());
        }
        let back = stands_on(tree, c, ground, k.body)?;
        let grips = self.reaches(tree, c, &b.slots, crew);
        if !members
            .iter()
            .all(|m| grips.iter().any(|g| g.body == m.body))
            || grips.len() != members.len()
        {
            return Err(wait());
        }
        if members.len() > 2
            && self
                .leave_walks
                .get(&crew)
                .is_some_and(|w| w.goal.is_some())
        {
            self.lay_ways.remove(&crew);
            self.leave_walks.remove(&crew);
        }
        let paired = members.len() == 2;
        let owner = (self.carries[&crew].board, ground, m.intent, k.intent);
        let parent = member_parent(tree, crew).ok_or_else(wait)?;
        let (plan, _) = self.scope(tree, parent).ok_or_else(wait)?;
        let task = (parent, plan, goal_of(tree, crew));
        let state = self.leave_walks.entry(crew).or_insert_with(|| LeaveWalk {
            intent: leave,
            task,
            waypoint: None,
            owner,
            goal: None,
            since: 0,
            next: 0,
            grips: Vec::new(),
        });
        // An approach survives the normal change in where feet stand,
        // never a different hand assignment or a change in reach.
        let same_grips = state.same_hands(&grips);
        if state.intent != leave || state.owner != owner || state.task != task || !same_grips {
            state.task = task;
            state.intent = leave;
            state.owner = owner;
            self.lay_ways.remove(&crew);
            state.goal = None;
            state.since = 0;
            state.next = 0;
        }
        state.grips = grips;
        state.waypoint = None;
        let in_flight = walking.contains(&(crew, m.body));
        if let Some((to, behind)) = state.goal {
            let way = self.lay_ways.get_mut(&crew).filter(|l| {
                l.departure == Some(leave) && l.to == ([to.x, to.z], [behind.x, behind.z])
            });
            if apart(front, to) <= skills::route::AT_SPOT {
                state.goal = None;
                state.since = 0;
                self.lay_ways.remove(&crew);
                if in_flight {
                    return Ok(None);
                }
            } else if now - state.since >= LED_SAID
                || way.as_ref().is_none_or(|w| matches!(w.way, Some(Err(_))))
            {
                let lost = way
                    .and_then(|w| w.way.as_ref()?.as_ref().err())
                    .filter(|r| r.name == "carry-way-off")
                    .cloned();
                state.goal = None;
                state.since = now;
                if let Some(why) = lost {
                    // The worker cannot come back on this clock. Retain
                    // the refusal while the direct rest is retried.
                    return Err(why);
                }
                self.lay_ways.remove(&crew);
                return Err(wait());
            } else if let Some(way) = way.filter(|w| w.way.is_some()) {
                let axis = [to.x - behind.x, to.z - behind.z];
                let (to, face) = way.toward(front, to, sim::activity::carry::yaw_toward(axis)?)?;
                check_delta(front, to)?;
                // take_places_facing retains this exact grant when the
                // todo is repeated. Never replace a different order.
                if in_flight {
                    if !self.led.get(&crew).is_some_and(|led| {
                        led.departure == Some(leave)
                            && led.walk == m.intent
                            && led.front == m.body
                            && led.goal == Some(to)
                    }) {
                        return Err(wait());
                    }
                } else if members
                    .iter()
                    .any(|h| b.asking(h.body) || b.moving(h.body).is_some())
                {
                    return Err(wait());
                }
                if members.iter().any(|h| private(tree, plan, owner.0, h.soul)) {
                    return Err(wait());
                }
                let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
                if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
                    return Err(r);
                }
                self.leave_walks.get_mut(&crew).unwrap().waypoint = Some(to);
                return Ok(Some((m, ground, to, face)));
            } else {
                return Ok(None);
            }
        }
        if in_flight
            || members.iter().any(|h| {
                b.asking(h.body)
                    || b.moving(h.body).is_some()
                    || c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
            })
        {
            return Err(wait());
        }
        if state.since != 0 && now - state.since < 1_000_000 {
            return Ok(None);
        }
        let next = state.next;
        state.since = now;
        let act = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
        let refused = match self.act(
            tree,
            &mut b.runner.controller,
            &mut b.slots,
            &b.town,
            &act,
            now,
        ) {
            Ok(()) => {
                self.leave_walks.remove(&crew);
                self.lay_ways.remove(&crew);
                return Ok(None);
            }
            Err(r)
                if matches!(
                    r.name,
                    sim::activity::carry::UNBALANCED | replica::edit::BURIES
                ) =>
            {
                r
            }
            Err(r) => return Err(r),
        };
        // The shared offset approach is proved only for its two ends.
        // A larger crew keeps every hand and retries the direct rest.
        if !paired {
            return Err(refused);
        }
        if let Some(Err(why)) = self.lay_ways.get(&crew).and_then(|w| w.way.as_ref())
            && why.name == "carry-way-off"
        {
            return Err(why.clone());
        }
        let carry = self.carries.get(&crew).ok_or_else(wait)?;
        let c = &b.runner.controller;
        let fixed = Fixed::of(tree, ground).map_err(|_| wait())?;
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let bodies = |q: &sim::activity::carry::Quad| {
            under(c, tree, (ground, level_of(carry, None)), q, &[], places)
        };
        let rests = |q: &sim::activity::carry::Quad, band: [i64; 2]| {
            crate::setdown::landing_blockers(tree, (&self.entries, now), c, ground, q, band)
                .is_ok_and(|v| v.is_empty())
        };
        let options = carry.clear_asides(None, &fixed, bodies, rests, PROBE_PLACES)?;
        let Some([dx, dz]) = options.get(next).copied() else {
            self.leave_walks.get_mut(&crew).unwrap().next = 0;
            return Err(refused);
        };
        let offset = Vec3::new(dx, 0, dz);
        let to = front.plus(offset).map_err(|_| wait())?;
        let behind = back.plus(offset).map_err(|_| wait())?;
        self.ask_lay_way(tree, c, crew, (front, back), (to, behind), Some(leave))?;
        let state = self.leave_walks.get_mut(&crew).unwrap();
        state.goal = Some((to, behind));
        state.next = next + 1;
        Err(wait())
    }

    fn scope_leaving(&self, tree: &Tree, parent: Id) -> bool {
        let pending = |a| {
            self.held
                .get(&a)
                .is_some_and(|acts| acts.iter().any(|act| act.verb == Verb::Leave))
                || !parked_leaves(tree, a).is_ok_and(|v| v.is_empty())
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
        if self.kept_leaves.insert(a.id) {
            self.note_departure(tree, a);
        }
        Ok(())
    }

    fn returning_withdrawal(&self, tree: &Tree, crew: Id, a: &Act) -> bool {
        let slot = crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT);
        let parent = member_parent(tree, crew)
            .and_then(|p| tree.handle(p))
            .and_then(|h| tree.node(h))
            .is_some_and(|n| self.member_takes_apart(n.kind()));
        let returning = self.asm.as_ref().is_some_and(|s| {
            s.returning(crew) && s.fitting().any(|(c, f)| c == crew && Some(f.part) == slot)
        });
        let grip = holds_on(tree, crew);
        eprintln!(
            "CHECK returning parent={parent} slot={slot:?} held={} return={returning} phase={:?} ask={:?} acting={:?}",
            self.set_held.contains_key(&crew),
            grip.as_ref()
                .map(|h| (&h.phase, h.load, h.of(a.body).is_some())),
            a.id,
            a.body
        );
        parent
            && returning
            && self.set_held.contains_key(&crew)
            && grip.is_some_and(|h| {
                h.phase == grips::RETURN && Some(h.load) == slot && h.of(a.body).is_some()
            })
    }

    /// A joined carrier can wait beyond the ordinary act deadline.
    /// Standing holders and independent carries retain their own rules.
    fn note_departure(&mut self, tree: &Tree, a: &Act) {
        if let Some((crew, _)) = self.follower_join(tree, a.body, a.soul)
            && (a.target == Some(crew) || a.target == member_parent(tree, crew))
            && (self.carries.contains_key(&crew)
                || self.carry_landings.contains_key(&crew)
                || self.riding.iter().any(|(r, _)| *r == crew)
                || self.returning_withdrawal(tree, crew, a))
        {
            self.departure_notice.insert(a.id, Micros::MIN);
        }
    }

    /// Only an outstanding joined carrier's leave. A committed leave
    /// may still be collecting its receipt, but its parked row is gone.
    pub(crate) fn expired_departures(&self, tree: &Tree, expired: impl Fn(Id) -> bool) -> Vec<Id> {
        self.departure_notice
            .keys()
            .copied()
            .filter(|id| {
                expired(*id)
                    && (self.member_leave_pending(tree, *id)
                        || self.rerun.iter().any(|a| {
                            a.id == *id
                                && a.verb == Verb::Leave
                                && a.target.is_some_and(|t| {
                                    parked_leaves(tree, t)
                                        .is_ok_and(|ls| ls.iter().any(|l| l.id == *id))
                                })
                        }))
            })
            .collect()
    }

    /// Time the progress replies separately from the intent and its expiry.
    pub(crate) fn departures_due(
        &mut self,
        now: Micros,
        interval: Micros,
        listening: impl Fn(Id) -> bool,
    ) -> Vec<Id> {
        self.departure_notice
            .iter_mut()
            .filter_map(|(&id, due)| {
                if *due > now || !listening(id) {
                    return None;
                }
                *due = now.saturating_add(interval);
                Some(id)
            })
            .collect()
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
        self.departure_notice.remove(&intent);
        // A second request, even by the same crew, must plan from its
        // current pose. A result still in flight has no way to complete.
        self.leave_walks.retain(|a, w| {
            if w.intent != intent {
                return true;
            }
            self.lay_ways.remove(a);
            false
        });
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
                    self.note_departure(tree, &a);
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
mod kept_lift_tests {
    use super::*;
    use replica::ids::Scope;

    /// #9219: a crew whose held lift was ended and whose part cannot go down says on its build who stands where the part
    /// would rest, not whose body held the lift; nothing while that landing is being judged; a crew not kept says
    /// neither.
    #[test]
    fn a_crew_that_cannot_put_its_part_down_says_who_stands_where_it_would_rest() {
        let id = |n| Id::new(Scope([7; 16]), n).unwrap();
        let (parent, crew, under, holder) = (id(2), id(3), id(4), id(5));
        let tree = Tree::start(id(1), Name::new("souls:place").unwrap());
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = replica::tree::Rules {
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let header = replica::effects::Header::read(&fixture).unwrap();
        let mut e = Engine::new(header, rules, Vec::new(), Scope([8; 16]));
        e.lift_holds.insert(crew, (0, 1, Some(holder)));
        assert!(
            e.kept_lift(&tree, (parent, crew)).is_none(),
            "its lift waits"
        );
        e.kept.insert(crew, ("souls:lift-held", None));
        assert!(
            matches!(e.kept_lift(&tree, (parent, crew)), Some(None)),
            "its landing is judged"
        );
        e.waiting_said.insert(crew, BTreeSet::from([under]));
        let Some(Some(BuildWait::Refused(r, tested))) = e.kept_lift(&tree, (parent, crew)) else {
            panic!("it says so")
        };
        assert_eq!(tested, Some(sim::activity::Tested::Body(under)));
        assert_eq!(
            r.detail,
            "07:3 still holds 07:3: set down here, it would come to rest on 07:4 or shut 07:4 in. Next, 07:4 moves away."
        );
    }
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

use super::route::{Errand, Next};
use sim::activity::carry::raise::{Raise, Spec};

/// #9379. The two places refer to one seated pose and the original pair
/// of joins. They are a walk request only. No checked sweep is cached.
pub(super) struct TakeSide {
    plan: Id,
    part: Id,
    ground: Id,
    pose: (Vec3, Quat),
    slot: u64,
    version: u64,
    joins: [(Id, Id); 2],
    goals: [Vec3; 2],
}

impl TakeSide {
    pub(super) fn arrived(&self, a: &Act, feet: [(Id, Vec3); 2]) -> bool {
        self.joins.contains(&(a.body, a.id))
            && self
                .joins
                .iter()
                .zip(feet)
                .zip(self.goals)
                .all(|((&(id, _), (body, p)), goal)| {
                    id == body && apart(p, goal) <= skills::route::ON_SPOT
                })
    }

    pub(super) fn current(
        &self,
        tree: &Tree,
        c: &Controller,
        town: &sim::walk::town::Town,
        stock: Id,
        ground: Id,
        hands: &[Member],
    ) -> bool {
        self.matches(tree, stock, ground, hands, town.versions.of(ground))
            && self.joins.iter().zip(self.goals).all(|(&(id, _), p)| {
                c.body(id).is_some_and(|m| {
                    m.pose.frame.node == ground
                        && m.pose.frame.slot.is_none()
                        && town.walk_spot(m, ground, p) == Some(p)
                })
            })
    }

    fn matches(&self, tree: &Tree, stock: Id, ground: Id, hands: &[Member], version: u64) -> bool {
        if stock != self.part
            || ground != self.ground
            || version != self.version
            || !hands.iter().map(|m| (m.body, m.intent)).eq(self.joins)
        {
            return false;
        }
        let (Some(h), Some(g)) = (tree.handle(stock), tree.handle(ground)) else {
            return false;
        };
        tree.node(h)
            .is_some_and(|n| n.parent() == Some(self.plan) && n.slot() == Some(self.slot))
            && sim::ground::scene::xform_to(tree, h, g).is_ok_and(|w| (w.pos, w.rot) == self.pose)
    }
}

enum ApproachWalk {
    Lead(Member, Id, Vec3, Quat),
    /// One walk of a crew's way with room for its part ([`super::route`]): it turns the crew, or goes round something.
    Leg(Member, Id, Vec3, Quat),
    Passage(crate::assembly::Walk, Refusal),
}

/// How much further from its plan than a crew a thing may lie and still shut its way round, µm.
const ABOUT_WAY: i64 = 5_000_000;

enum ClearancePath {
    Continue,
    Travel(Id, Id, Vec3),
    /// One walk of a crew's way ([`ApproachWalk::Leg`]): its leader to the point, the carry headed so there.
    Leg(Id, Id, Vec3, Quat),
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

/// Where a crew's front and its back stand with the crew's node at `center`, turned `turn`.
fn ends_at(carry: &Carry, center: Vec3, turn: Quat) -> R<(Vec3, Vec3)> {
    let end = |d| {
        turn.rotate(carry.place_from_node([d, 0])?)
            .map_err(|_| invalid_station())
    };
    let on = |d| {
        Vec3::new(center.x, 0, center.z)
            .plus(end(d)?)
            .map_err(|_| invalid_station())
    };
    Ok((on(carry.span / 2)?, on(-carry.span / 2)?))
}

fn guide(carry: &Carry, center: Vec3, turn: Quat) -> R<(Vec3, Quat)> {
    let (front, back) = ends_at(carry, center, turn)?;
    let axis = front.minus(back).map_err(|_| invalid_station())?;
    Ok((front, sim::activity::carry::yaw_toward([axis.x, axis.z])?))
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
                || named_load(tree, a).is_some()
                || self.working(&b.runner.controller, a, now)
                || self.carries.contains_key(&a)
                || self.raising.contains_key(&a)
            {
                continue;
            }
            let Some(m) = self.activities.members(a).and_then(|ms| ms.last()).cloned() else {
                continue;
            };
            let holds = holds_on(tree, a);
            // #7793: a take-apart keeps as many on a part that stands as hold it: its braces are about to leave.
            let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
            if let Some(h) = holds.as_ref().filter(|h| h.phase == grips::HELD)
                && node(a).and_then(|n| n.parent()) == Some(h.load)
                && node(parent).is_some_and(|n| self.member_takes_apart(n.kind()))
                && let Some(part) = node(h.load)
                && h.holds.len() <= self.hold_count(part.kind().as_str())
            {
                continue;
            }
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
        load: &Load,
    ) -> R<RaiseLay> {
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
        let normal = ((p, lie), None);
        // A symmetric part can stand either way. Keep a declared approach
        // and any balanced lay unchanged. Otherwise try its opposite on
        // clear floor before asking the crew to walk and turn (#9306).
        if !spec.symmetric || entry.1.get("approach_mdeg").is_some() {
            return Ok(normal);
        }
        // This is a proposed walk only. The joint carry already reads the
        // current walls and seated parts. Check afresh at set-down below.
        let read;
        let fixed = if let Some((_, _, fixed, _)) = self.fixed.get(&ground) {
            fixed
        } else {
            read = fixed_seated(tree, &self.loads, ground)
                .map_err(|_| invalid_station())?
                .0;
            &read
        };
        let at_lay = load.lying((p, lie))?;
        let here = fixed.seen_from(at.y);
        let top = sim::activity::carry::rest_top(&here, load, at_lay, &[])?;
        if top == 0
            || sim::activity::carry::borne_at_top(
                &here,
                top,
                sim::activity::carry::resting_outline(load, at_lay)?,
            )
        {
            return Ok(normal);
        }
        let other = at
            .plus(Vec3::new(-off.x, spec.half_thick, -off.z))
            .map_err(|_| invalid_station())?;
        let reverse = Quat::from_yaw_mdeg(180_000)
            .and_then(|q| q.then(lie))
            .map_err(|_| invalid_station())?;
        let geo = up(spec, (other, reverse), at)?;
        if !geo.clear_to(&here, at) {
            return Ok(normal);
        }
        Ok(((other, reverse), Some(at)))
    }

    /// Whether take-apart crew `crew`, bound for `point` with its first member at `feet`, has been bound there from
    /// the same place for more than [`TOLD_WALK_WAIT`]. Another place or another point starts the count again.
    fn takes_held_up(&mut self, crew: Id, point: Vec3, feet: Vec3, now: Micros) -> bool {
        let (_, _, since) = *self
            .told_walks
            .entry(crew)
            .and_modify(|t| {
                if t.0 != point || apart(t.1, feet) > crate::bodies::ON_PLACE {
                    *t = (point, feet, now);
                }
            })
            .or_insert((point, feet, now));
        now - since > TOLD_WALK_WAIT
    }

    /// #7793: take-apart crew `crew`'s walk to where its part is laid is given up, for `why`: the way there is searched
    /// once more from where it stands, then the place is given up.
    fn lay_way_over(&mut self, crew: Id, why: Option<Refusal>) {
        let kept = self.lay_tries.entry(crew).or_default();
        let (tried, again) = (kept.tried, !std::mem::replace(&mut kept.again, true));
        if again {
            kept.why = why.or_else(|| kept.why.take());
            self.told_walks.remove(&crew);
            self.lay_ways.remove(&crew);
            self.led_stalls.remove(&crew);
        } else {
            self.next_lay_place(crew, tried, why);
        }
    }

    /// #7793: take-apart crew `crew` gives up the place it was to lay its part at, the `tried`th, for `why`.
    fn next_lay_place(&mut self, crew: Id, tried: usize, why: Option<Refusal>) {
        let kept = self.lay_tries.entry(crew).or_default();
        kept.tried = tried + 1;
        kept.again = false;
        kept.why = why.or_else(|| kept.why.take());
        self.told_walks.remove(&crew);
        self.lay_ways.remove(&crew);
        self.led_stalls.remove(&crew);
    }

    /// #7793: what stands or lies on `ground` within [`LAY_NEAR`] of `at`, each where it is: things on it, and bodies
    /// other than the crew `hands`.
    fn lies_round(
        &self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        at: Vec3,
        hands: &[Member],
    ) -> Vec<(Id, Vec3)> {
        let things = tree.handle(ground).and_then(|g| tree.children(g));
        let things = things.unwrap_or(&[]).iter().filter_map(|h| {
            let n = tree.node(*h)?;
            let body = c.body(n.id()).is_some();
            let still = !body && n.slot().is_none() && self.activities.everyone(n.id()).is_none();
            still.then_some((n.id(), n.place()?.position))
        });
        let bodies = c
            .bodies()
            .filter(|m| m.pose.frame.node == ground && hands.iter().all(|h| h.body != m.id))
            .map(|m| (m.id, m.pose.position));
        things
            .chain(bodies)
            .filter(|(_, p)| apart(*p, at) <= LAY_NEAR)
            .collect()
    }

    /// #9379. When a straight withdrawal would cross installed material, try
    /// both ends together across the part's line. These are working places,
    /// never a grant. The crew still walks there and asks again at its real feet.
    fn across_for_take(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        stock: Id,
        ground: Id,
        hands: &[Member],
        now: Micros,
    ) -> Option<TakeSide> {
        let [front, back] = hands else { return None };
        let asm = self.asm.as_ref()?;
        let c = &b.runner.controller;
        let h = tree.handle(stock)?;
        let node = tree.node(h)?;
        let kind = plain(node.kind().as_str());
        let load = for_ends(*self.loads.get(kind)?, c, front.body, back.body).ok()?;
        let grips = self.grips.get(kind)?;
        let world = sim::ground::scene::xform_to(tree, h, tree.handle(ground)?).ok()?;
        let axis = load.lies_along(world.rot).ok()??;
        let mid = world.point(load.middle).ok()?;
        let [lo, hi] = load.places();
        let stood = |body: Id, along: i64, side: i64| {
            let [x, z] = Load::stand_at([mid.x, mid.z], axis, [along, side]);
            let m = c.body(body)?;
            let p = b
                .town
                .walk_spot(m, ground, Vec3::new(x, m.pose.position.y, z))?;
            Some(crate::assembly::Stood {
                body,
                feet: p,
                reach: b.slots.reach_of(body),
            })
        };
        // If no two feet can stand here, there is no load sweep to judge.
        // Otherwise share this one scene across the candidate legs.
        let scene = std::cell::OnceCell::new();
        let check = |side| {
            let pair = crate::assembly::Crew {
                front: stood(front.body, hi, side)?,
                back: stood(back.body, lo, side)?,
                load: &load,
                grips,
                sides: &[],
            };
            let feet = (pair.front.feet, pair.back.feet);
            let (t, slot) = asm
                .take_check(
                    tree,
                    &self.activities,
                    crew,
                    stock,
                    feet,
                    ground,
                    true,
                    b.slots.shared_reach(&[front.body, back.body]),
                    Some(&pair),
                )
                .ok()?;
            let held = load.held_at(slot.0, slot.1).ok()?;
            let floor = t.to.0.y - held.carried;
            let (fx, _) = scene
                .get_or_init(|| installed(tree, &self.loads, ground, stock))
                .as_ref()?;
            let fixed = fx.seen_from(floor);
            let ends = [(front.body, feet.0), (back.body, feet.1)];
            let way = sim::assembly::out(&sim::assembly::Ask {
                fixed: &fixed,
                load: &held,
                floor,
                place: t.from,
                hands: t.to,
                held: None,
                reach: &|pose| crate::assembly::out_of_reach(&t.carriers, pose),
            })
            .ok()?;
            if !clear_take_legs(tree, c, &self.entries, ground, &held, &t, &way, ends, now) {
                return None;
            }
            Some(TakeSide {
                plan: node.parent()?,
                part: stock,
                ground,
                pose: (world.pos, world.rot),
                slot: node.slot()?,
                version: b.town.versions.of(ground),
                joins: [(front.body, front.intent), (back.body, back.intent)],
                goals: [feet.0, feet.1],
            })
        };
        // Same 100 mm steps up to 500 mm each way as take_stations.
        // Inside ON_PLACE the old pickup could count as a new arrival.
        (1..=5)
            .flat_map(|k| [k * 100_000, -k * 100_000])
            .filter(|n: &i64| n.abs() > crate::bodies::ON_PLACE)
            .find_map(check)
    }

    /// #7793, a take-apart crew's next step, asked as its members would ask it. Its part still seated: the unseat,
    /// asked as each member in turn; one told where to stand walks there, and the refusal is the build's wait
    /// otherwise. Its part in hand: the crew walks to where the part lay ([`sim::activity::carry::origin`]) and
    /// puts it on the ground there. The withdrawal and the put are the engine's own, judged as any crew's.
    fn member_takes(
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
        if self.working(c, crew, now) || self.kept.contains_key(&crew) {
            return Ok(None);
        }
        let parent = member_parent(tree, crew).ok_or_else(stale)?;
        let (plan, _) = self.scope(tree, parent).ok_or_else(stale)?;
        let hands = self.activities.members(crew).ok_or_else(stale)?.to_vec();
        let m = hands.first().ok_or_else(stale)?.clone();
        let (ground, front) = stands(c, m.body)?;
        let stock = self
            .carries
            .get(&crew)
            .map(|k| k.board)
            .or_else(|| named_load(tree, crew))
            .ok_or_else(stale)?;
        if self
            .activities
            .members(parent)
            .ok_or_else(stale)?
            .iter()
            .any(|h| private(tree, plan, stock, h.soul))
        {
            return Err(refusal("object.private", ""));
        }
        if hands.iter().any(|h| {
            self.follower_join(tree, h.body, h.soul) != Some((crew, h.intent)) || c.carried(h.body)
        }) {
            return Err(stale());
        }
        // #9201's count, for a walk with the part in hand: its leader no nearer for [`LED_SAID`] is said, and for
        // [`LED_GIVEN_UP`] the walk is given up, as it is once the place walker gives it up or it is held up.
        let mut over = None;
        if self.carries.contains_key(&crew) {
            let goal = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
                .and_then(|l| l.goal)
                .filter(|g| apart(front, *g) > skills::route::AT_SPOT);
            match goal {
                Some(goal) => {
                    let was = self.led_stalls.get(&crew).copied();
                    let seen = led_seen(was, goal, apart(front, goal), now);
                    self.led_stalls.insert(crew, seen);
                    if led_stalled(seen.2, now) == Stalled::GivenUp {
                        over = Some(led_held_up(m.body, goal, LED_GIVEN_UP / 1_000_000));
                    }
                }
                None => {
                    self.led_stalls.remove(&crew);
                }
            }
            if let Some(wait @ (BuildWait::Held(join, ..) | BuildWait::Off { join, .. })) =
                self.build_waits.get(&crew)
                && *join == m.intent
            {
                over = Some(wait.said().0);
            }
        } else {
            self.led_stalls.remove(&crew);
        }
        if let Some(r) = over {
            let mut tr = tree.frozen();
            self.build_wait(&mut tr, crew, None, now);
            self.lay_way_over(crew, Some(r.clone()));
            return Err(r);
        }
        if walking.contains(&(crew, m.body))
            && let Some(led) = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
            && let Some(goal) = led.goal
        {
            let (_, axis) = led.turn.ok_or_else(stale)?;
            let face = sim::activity::carry::yaw_toward(axis)?;
            for h in hands.iter().skip(1) {
                b.release_pickup(parent, h.body, h.intent);
            }
            return Ok(Some(ApproachWalk::Lead(m, ground, goal, face)));
        }
        if let Some(side) = self.take_sides.get(&crew) {
            if side.plan != plan || !side.current(tree, c, &b.town, stock, ground, &hands) {
                self.take_sides.remove(&crew);
                self.told_walks.remove(&crew);
            } else {
                // The previous walk's first live tick must keep its grant.
                // A different order cannot stand in for this member's join.
                let center = side.pose.0;
                let goals = side.goals;
                for (h, point) in hands.iter().zip(goals) {
                    let (_, feet) = stands(c, h.body)?;
                    let live = b.walking_to_pickup(crew, h.body, h.intent, point);
                    if !live && apart(feet, point) <= skills::route::ON_SPOT {
                        continue;
                    }
                    if !live
                        && (busy(crew, h.body) || b.asking(h.body) || b.moving(h.body).is_some())
                    {
                        return Ok(None);
                    }
                    if self.takes_held_up(crew, point, feet, now) {
                        self.take_sides.remove(&crew);
                        return Err(crate::assembly::way_blocked(
                            None,
                            format!(
                                "the crew cannot reach both working places beside {}. Next: carry leave {}",
                                show(stock),
                                show(crew)
                            ),
                        )
                        .refusal);
                    }
                    check_delta(feet, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    return Ok(Some(ApproachWalk::Lead(h.clone(), ground, point, face)));
                }
            }
        }
        let asked = hands
            .iter()
            .any(|h| busy(crew, h.body) || b.asking(h.body) || b.moving(h.body).is_some());
        if asked
            || hands.iter().any(|h| {
                c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                    || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
            })
        {
            // Its part in hand, no walk of it under way, and its first member no nearer anything for ten seconds
            // (one of it is kept from its place in the carry): the crew sets the part down where it is. The engine
            // judges where it lands as for any crew, and a refusal is the build's wait. Never a crew standing with
            // a part in hand and no word.
            if !asked
                && self.carries.contains_key(&crew)
                && self.takes_held_up(crew, Vec3::ZERO, front, now)
            {
                let a = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
                let c = &mut b.runner.controller;
                self.act(tree, c, &mut b.slots, &b.town, &a, now)?;
                self.told_walks.remove(&crew);
            }
            return Ok(None);
        }
        let n = tree
            .handle(stock)
            .and_then(|h| tree.node(h))
            .ok_or_else(stale)?;
        let Some(carry) = self.carries.get(&crew) else {
            if n.parent() != Some(plan) || n.slot().is_none() {
                return Err(stale());
            }
            let gh = tree.handle(ground).ok_or_else(stale)?;
            let middle = tree
                .handle(stock)
                .and_then(|h| sim::ground::scene::xform_to(tree, h, gh).ok())
                .map(|x| x.pos)
                .ok_or_else(stale)?;
            let mut first = None;
            for h in &hands {
                let a = at_member(
                    h,
                    crew,
                    Verb::Unseat,
                    BTreeMap::from([(1, stock.to_value())]),
                );
                let c = &mut b.runner.controller;
                let told = match self.act_told(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => return Ok(None),
                    Err(told) => told,
                };
                let feet = stands(&b.runner.controller, h.body)?.1;
                if let Some(place) = &told.place
                    && place.stand.on == ground
                    && !place.stand.carried
                {
                    let [x, y, z] = place.stand.at;
                    let point = Vec3::new(x, y, z);
                    if apart(feet, point) > crate::bodies::ON_PLACE {
                        check_delta(feet, point)?;
                        // Told the same place for ten seconds and no nearer it: the build says so, by the refusal
                        // that names who stands where. Never a walk asked over and over with no word.
                        if self.takes_held_up(crew, point, feet, now) {
                            return Err(told.refusal);
                        }
                        let face = sim::activity::carry::yaw_toward([middle.x - x, middle.z - z])?;
                        return Ok(Some(ApproachWalk::Lead(h.clone(), ground, point, face)));
                    }
                }
                first.get_or_insert(told.refusal);
            }
            if first
                .as_ref()
                .is_some_and(|r| r.name == crate::assembly::WAY_BLOCKED)
                && let Some(side) = self.across_for_take(tree, b, crew, stock, ground, &hands, now)
                && self
                    .take_sides
                    .get(&crew)
                    .is_none_or(|old| old.goals != side.goals)
            {
                self.take_sides.insert(crew, side);
                return Ok(None);
            }
            self.take_sides.remove(&crew);
            return Err(first.unwrap_or_else(stale));
        };
        let lay = sim::activity::carry::origin(tree, stock)
            .filter(|o| o.frame.node == ground && o.frame.slot.is_none())
            .ok_or_else(|| {
                refusal(
                    "member.origin-missing",
                    format!("{} has no place on this ground it lay at", show(stock)),
                )
            })?;
        let (center, turn) = carry.load.lying((lay.position, lay.orientation))?;
        let (at, face) = guide(carry, center, turn)?;
        let (_, behind) = ends_at(carry, center, turn)?;
        // Where it lay, or beside it: a place the crew is not getting to in ten seconds (another part lies there
        // now, or beside it) is given up for the next one across the part's line, 250 mm further each side in turn.
        // All given up, the first is tried again once something that was there has moved or gone, or a minute on.
        let tries = self.lay_tries.entry(crew).or_default();
        tries.pile = Some([at, behind]);
        let tried = tries.tried;
        let Some(off) = LAY_BESIDE.get(tried).copied() else {
            let c = &b.runner.controller;
            let round = self.lies_round(tree, c, ground, lay.position, &hands);
            let kept = self.lay_tries.entry(crew).or_default();
            let (since, was) = kept.blocked.get_or_insert_with(|| (now, round.clone()));
            let there = |(id, p): &(Id, Vec3)| {
                let same =
                    |(o, q): &(Id, Vec3)| o == id && apart(*q, *p) < crate::assembly::MOVED_OFF;
                round.iter().any(same)
            };
            if now - *since >= crate::assembly::STALLED_CLEARABLE || !was.iter().all(there) {
                self.lay_tries.remove(&crew);
                self.told_walks.remove(&crew);
                self.lay_ways.remove(&crew);
            }
            let why = match self.lay_tries.get(&crew).and_then(|t| t.why.as_ref()) {
                Some(r) => format!(" ({}: {})", r.name, r.detail),
                None => String::new(),
            };
            return Err(refusal(
                "member.lay-blocked",
                format!(
                    "{} cannot be laid where it lay, nor up to {} mm beside it: its crew holds it, and tries again once \
                     something there has moved, or a minute on{why}",
                    show(stock),
                    LAY_BESIDE.iter().copied().max().unwrap_or(0)
                ),
            ));
        };
        let along = [at.x - center.x, at.z - center.z];
        let long = (i128::from(along[0]).pow(2) + i128::from(along[1]).pow(2))
            .isqrt()
            .max(1);
        let across = |d: i64| (i128::from(d) * i128::from(off) * 1000 / long) as i64;
        let shift = [across(-along[1]), across(along[0])];
        let at = Vec3::new(at.x + shift[0], front.y, at.z + shift[1]);
        let behind = Vec3::new(behind.x + shift[0], front.y, behind.z + shift[1]);
        if apart(front, at) <= skills::route::AT_SPOT {
            let point = [
                lay.position.x + shift[0],
                front.y,
                lay.position.z + shift[1],
            ]
            .map(replica::sky::int);
            let put = BTreeMap::from([(1, ground.to_value()), (3, Value::Array(point.to_vec()))]);
            let a = at_member(&m, crew, Verb::Put, put);
            let c = &mut b.runner.controller;
            if let Err(r) = self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                if self.takes_held_up(crew, at, front, now) {
                    self.next_lay_place(crew, tried, Some(r.clone()));
                }
                return Err(r);
            }
            return Ok(None);
        }
        // The way there with the part in hand: straight, or pose by pose round what stands between, searched off the
        // clock. Searched anew for another place, and after a walk that came no nearer.
        let there = ([at.x, at.z], [behind.x, behind.z]);
        if self
            .lay_ways
            .get(&crew)
            .is_none_or(|l| l.departure.is_some() || l.to != there)
        {
            let c = &b.runner.controller;
            let back = stands(c, hands.get(1).ok_or_else(stale)?.body)?.1;
            self.ask_lay_way(tree, c, crew, (front, back), (at, behind), None)?;
            return Ok(None);
        }
        let Some(l) = self.lay_ways.get_mut(&crew) else {
            return Err(stale());
        };
        let (at, face) = match &l.way {
            None => return Ok(None),
            Some(Err(r)) => {
                let r = r.clone();
                self.next_lay_place(crew, tried, Some(r));
                return Ok(None);
            }
            Some(Ok(_)) => l.toward(front, at, face)?,
        };
        check_delta(front, at)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        if self.takes_held_up(crew, at, front, now) {
            self.lay_way_over(crew, None);
            return Ok(None);
        }

        Ok(Some(ApproachWalk::Lead(m, ground, at, face)))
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
        let raise = if carry.is_none() {
            self.raise_here(tree, ground, (plan, slot), stock, front)?
        } else {
            None
        };
        let takes = step_crew(load, raise.as_ref());
        if plan != goal
            || hands.len() as u64 != takes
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
        // A failed station walk records the person on that walk. None inside Some means that
        // no outside body may be named. Neither case can fall back to a nearer bystander.
        let mut off_walk = None;
        let mut fixed_stop = false;
        // #9242: given up while a carrier still tries to come to its place, not on the leader's walk.
        let mut unsettles = false;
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
            match self.build_waits.get(&crew) {
                Some(BuildWait::Held(join, at, r)) if *join == m.intent => {
                    // Held up by a body that is not of the crew, the crew holds: such a body may go by. The way clear
                    // of it, the walk is asked again; after [`LED_SAID`] it is given up as any other. Held up by what
                    // does not leave by itself (a seated part, the ground, one of the crew), it is given up at once.
                    let by = self.held_by.get(&crew).copied();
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
                        Some(HeldBy::Body(id, _))
                            if c.body(id).is_none_or(|p| clear((id, p.pose.position))) =>
                        {
                            self.held_by.remove(&crew);
                            self.held_over.remove(&crew);
                            self.build_waits.remove(&crew);
                        }
                        _ if self.held_over.remove(&crew) => {
                            // Keep the original cause across a refused or pending
                            // landing. A passing body never becomes a fixed stop.
                            fixed_stop = self.seated_stop(tree, crew);
                            given_up = Some((*at, r.clone()));
                        }
                        _ => {}
                    }
                }
                Some(BuildWait::Off { join, at, kept, .. }) if *join == m.intent => {
                    let (why, named) = off_given_up(kept, |id| {
                        self.open_obstacle(tree, id) && self.visible_beside(tree, parent, id)
                    });
                    off_walk = Some(named);
                    given_up = Some((*at, why));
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
        }
        if self
            .led_stalls
            .get(&crew)
            .is_none_or(|l| now - l.2 < LED_SAMPLE)
            && given_up.is_none()
        {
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
        let failed = |body, order| {
            b.orders.ended(body).is_some_and(|(ended, why)| {
                order == ended && matches!(why, skills::close::NO_WAY | skills::close::LOST_PLACE)
            })
        };
        if let Some(asm) = self.asm.as_mut() {
            asm.failed_follow(crew, failed, |body, goal| {
                let from = c.body(body)?.pose.position;
                let radius = class_radius(c, body);
                let members = self.activities.everyone(parent).unwrap_or_default();
                c.bodies()
                    .filter(|o| o.pose.frame.node == ground && o.pose.frame.slot.is_none())
                    .filter(|o| !members.iter().any(|m| m.body == o.id))
                    .map(|o| {
                        (
                            off_way(o.pose.position, [from, goal]),
                            o.id,
                            o.pose.position,
                        )
                    })
                    .filter(|(off, id, _)| *off <= (radius + class_radius(c, *id)) * 1000)
                    .min_by_key(|(off, id, _)| (*off, *id))
                    .map(|(_, id, at)| (id, at))
            });
        }
        let occupied = |body| busy(crew, body) || b.asking(body) || b.moving(body).is_some();
        let waiting = hands.iter().any(|h| {
            occupied(h.body)
                || c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
        });
        if given_up.is_none() && waiting {
            // Only the crew's own Follow names a place to wait for. A carrier at its
            // offset, or busy with an act of its own, cannot hold up this count.
            let mut gaps = Vec::new();
            if carry.is_some() && !walking.contains(&(crew, m.body)) {
                for h in hands.iter().skip(1) {
                    if let Some(order) = b.orders.open(h.body)
                        && let Some((gap, goal)) = follow_gap(
                            &order.what,
                            m.body,
                            front,
                            c.body(h.body).ok_or_else(stale)?.pose.position,
                            occupied(h.body),
                        )
                    {
                        gaps.push((h.body, order.intent, gap, goal));
                    } else if !occupied(h.body)
                        && b.orders.open(h.body).is_none()
                        && let Some((order, gap, goal)) =
                            self.asm.as_ref().and_then(|a| a.last_follow(crew, h.body))
                        && failed(h.body, order)
                    {
                        gaps.push((h.body, order, gap, goal));
                    }
                }
            }
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            if let Some((mover, waited)) = asm.settling(crew, &gaps, LED_NEARER, now) {
                if waited >= SETTLING_SAID && asm.short(crew).is_none() {
                    let near = self
                        .beside_way(tree, c, crew, parent)
                        .filter(|&(id, _)| self.visible_beside(tree, parent, id));
                    let refusal = beside_its_way(unsettled(mover, waited), near.map(|p| p.0));
                    self.asm.as_mut().ok_or_else(stale)?.say_short(
                        crew,
                        mover,
                        near,
                        crate::assembly::Stated {
                            refusal,
                            tested: None,
                        },
                    );
                }
                if waited >= LED_GIVEN_UP {
                    given_up = Some((front, unsettled(mover, waited)));
                    unsettles = true;
                }
            }
            if given_up.is_none() {
                return Ok(None);
            }
        }
        if given_up.is_some() {
            let mut seen = self.led_near.get(&crew).copied().unwrap_or_default();
            seen.give_up(|| self.beside_way(tree, c, crew, parent));
            self.led_near.insert(crew, seen);
        }
        let back = stands(&b.runner.controller, hands.get(1).ok_or_else(stale)?.body)?.1;
        let c = &mut b.runner.controller;
        let standing = hands
            .iter()
            .map(|h| (h.body, h.intent, stands(c, h.body).ok().map(|s| s.1)))
            .collect();
        let mut act = |e: &mut Self, c: &mut Controller, verb, params| {
            let a = at_member(&m, crew, verb, params);
            e.act_at(tree, c, &mut b.slots, &b.town, (&a,fixed_stop), now).map_err(Told::words_only).map_err(|r| {
                // A joiner issues no carry commands. This build retries the same spot
                // while holding, just as when a body is in the way (#9306).
                if r.name == sim::activity::carry::UNBALANCED {
                    refusal(r.name, "the load would tip here. The crew is holding it and will try again when the ground below is clear.")
                } else {
                    r
                }
            })
        };
        // #9201: the walk given up, the part is set down where it is and its place passed over, as a stalled put's is
        // (#8717 part 1b). A set-down refused (a body where the part would rest) leaves the crew holding: that refusal
        // is the build's wait, asked again each pass.
        if let Some((_, why)) = given_up {
            if let Err(r) = act(self, c, Verb::SetDown, BTreeMap::new()) {
                // An upright stalled over a single edge still needs its hands.
                // Once the recorded obstruction really clears, retry the walk
                // from here under all the ordinary checks, with those same hands.
                if r.name == sim::activity::carry::UNBALANCED
                    && !unsettles
                    && self.raise_specs.contains_key(kind)
                    && self.led_stalls.contains_key(&crew)
                    && let Some((id, was)) = self.led_near.get(&crew).and_then(|s| s.obstruction)
                    && retry_after_clearance(was, c.body(id).map(|p| p.pose.position), || {
                        // If the way is still occupied, watch that position.
                        // Only another move triggers another route scan.
                        let next = self.beside_way(tree, c, crew, parent);
                        self.led_near.entry(crew).or_default().obstruction = next;
                        next.is_none()
                    })
                {
                    self.led_stalls.remove(&crew);
                    self.led_near.remove(&crew);
                    self.led.remove(&crew);
                }
                return Err(r);
            }
            if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                // Its landing is judged for the very pose it was asked at ([`Engine::judge_landing`]). A carrier that
                // walks on the spot moves the part a little each tick, and no verdict would ever fit (#9242): it stops.
                if unsettles {
                    self.led.remove(&crew);
                }
                if let Some(named) = off_walk {
                    let tested = named.map(|(body, _)| sim::activity::Tested::Body(body));
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    return Err(asm.keep_stated(
                        crew,
                        crate::assembly::Stated {
                            refusal: why,
                            tested,
                        },
                    ));
                }
                return Err(why);
            }
            self.led_stalls.remove(&crew);
            self.led.remove(&crew);
            let old = self.led_near.remove(&crew).and_then(|s| s.named);
            // The settling sample may no longer be the person beside the crew.
            // Read the way once at the actual set-down. Keep a recorded
            // position for immediate retry when that person has already gone.
            let mut why = why;
            let near = if let Some(named) = off_walk {
                named
            } else {
                let current = self.beside_way(tree, c, crew, parent);
                match current {
                    Some((id, at))
                        if self.visible_beside(tree, parent, id)
                            && c.body(id).is_some_and(|p| p.linear == Vec3::ZERO) =>
                    {
                        why = beside_its_way(why, Some(id));
                        Some((id, at))
                    }
                    // The same body can start walking away between the request
                    // and the landing verdict. Keep where it stood for the retry,
                    // never the moving position or a different person's name.
                    _ => old
                        .filter(|&(id, at)| {
                            current.is_none_or(|(now, _)| now == id)
                                && self.visible_beside(tree, parent, id)
                                && c.body(id).is_some_and(|p| {
                                    p.linear != Vec3::ZERO
                                        || apart(at, p.pose.position) >= LED_NEARER
                                })
                        })
                        .inspect(|(id, _)| {
                            why.detail.push_str(&format!(
                                "; {} stood beside its way while the crew waited",
                                show(*id)
                            ));
                        }),
                }
            };
            let joins = self.build_joins(parent);
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            asm.settled(crew);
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
            let verb = if raise.is_some() {
                params.extend([(4, plan.to_value()), (5, Value::Uint(slot))]);
                Verb::Raise
            } else {
                Verb::Take
            };
            act(self, c, verb, params)?;
            return Ok(None);
        };
        let errand = Errand {
            part: stock,
            goal: (plan, slot),
            lifted: carry.track.first().map_or(0, |s| s.0),
        };
        match self.on_route(tree, &b.runner.controller, crew, errand, (front, back), now) {
            Next::Free => {}
            Next::Wait => return Ok(None),
            Next::Go(point, face) => return Ok(Some(ApproachWalk::Leg(m, ground, point, face))),
            Next::Turn(h) => {
                let v = [h[0], 0, h[1]].map(replica::sky::int).to_vec();
                let turn = BTreeMap::from([(3, Value::Array(v))]);
                let a = at_member(&m, crew, Verb::Turn, turn);
                let c = &mut b.runner.controller;
                let turned = self.act(tree, c, &mut b.slots, &b.town, &a, now);
                if turned.is_err() || !self.turning_crew(&b.runner.controller, crew) {
                    self.route_over(crew);
                }
                return Ok(None);
            }
            Next::Blocked(reason, stood) => {
                return Err(self.no_way_there(
                    tree,
                    b,
                    (parent, crew),
                    &m,
                    (plan, slot),
                    reason,
                    stood,
                    now,
                )?);
            }
        }
        let c = &mut b.runner.controller;
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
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
            let (lay, opposite) =
                self.member_raise_lay(tree, ground, (plan, slot), kind, spec, load)?;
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
                && (opposite.is_none() || geo.same_approach(&proposed))
            {
                if let Some(slot) = opposite
                    && !fixed_seated(tree, &self.loads, ground)
                        .is_ok_and(|(fixed, _)| geo.clear_to(&fixed.seen_from(geo.foot.y), slot))
                {
                    return Err(refusal(
                        "raise.way-blocked",
                        "the opposite approach needs clear ground through the turn",
                    ));
                }
                act(self, c, Verb::SetDown, BTreeMap::new())?;
                return Ok(None);
            }
            if apart(front, at) <= skills::route::AT_SPOT {
                let axis = face
                    .rotate(Vec3::new(1_000_000, 0, 0))
                    .map_err(|_| invalid_station())?;
                let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                act(self, c, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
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
                // reports progress separately, without counting a refusal or starting a stall.
                if let Some(r) = asm.kept_put(crew, &asked, now, false) {
                    r
                } else {
                    let put = BTreeMap::from([(1, plan.to_value()), (2, Value::Uint(slot))]);
                    let r = act(self, c, Verb::Put, put);
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    match r {
                        Ok(()) => {
                            asm.let_begin(crew, now);
                            return Ok(None);
                        }
                        Err(r) if r.name == crate::assembly::SEARCHING => {
                            match asm.kept_put(crew, &asked, now, true) {
                                Some(r) => r,
                                None => {
                                    RoomCheck::observe(
                                        &mut self.room_checks,
                                        parent,
                                        crew,
                                        asked,
                                        now,
                                    );
                                    return Ok(None);
                                }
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
            let up = asm.stalls(crew, now, cause, off, skills::route::AT_SPOT);
            let continued = asm.after_follow(
                crew,
                tested,
                |id| c.body(id).map(|p| p.pose.position),
                LED_GIVEN_UP,
                now,
            );
            if given_up.is_some() || up || continued {
                // Refused where it is, the crew holds on: a put given up may have its way clear by now, so it is asked
                // again. Not while its landing is still being judged, which is no refusal.
                if let Err(why) = act(self, c, Verb::SetDown, BTreeMap::new()) {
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
                let stood = match (tested, given_up) {
                    (Some(sim::activity::Tested::Body(body)), _)
                        if members.iter().any(|m| m.body == body) =>
                    {
                        None
                    }
                    (_, Some((_, stood))) => stood,
                    (Some(sim::activity::Tested::Body(body)), None) => {
                        stands_at(tree, &self.entries, &b.runner.controller, body, now)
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
            let (hint, mut across) = (hint.approach.clone(), false);
            let (at, face) = match hint {
                crate::assembly::Approach::Passage(w) => {
                    return Ok(Some(ApproachWalk::Passage(w, r)));
                }
                crate::assembly::Approach::Straight(at) => {
                    let d = front.minus(back).map_err(|_| invalid_station())?;
                    (at, sim::activity::carry::yaw_toward([d.x, d.z])?)
                }
                crate::assembly::Approach::Feed(at, q) => {
                    across = !crate::assembly::turned_as_seated(turn, q)?;
                    guide(self.carries.get(&crew).ok_or_else(stale)?, at, q)?
                }
            };
            if apart(front, at) <= skills::route::AT_SPOT {
                // #9172: a crew's walk turns its load a quarter turn at most ([`Engine::turn_of`]), so a crew that set
                // out facing the other way arrives with it still across. It turns the load where it stands, and is
                // led on from there.
                if across {
                    let axis = face
                        .rotate(Vec3::new(1_000_000, 0, 0))
                        .map_err(|_| invalid_station())?;
                    let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                    act(self, c, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
                    if self.turning_crew(&b.runner.controller, crew) {
                        return Ok(None);
                    }
                }
                return Err(r);
            }
            (at, face)
        };
        match self.build_waits.get(&crew) {
            // #9185: tried again once what stood in the way has moved, and a minute on while it has not.
            Some(BuildWait::Off {
                join,
                node,
                at,
                kept,
                ..
            }) if (*join, *node, *at) == (m.intent, ground, point)
                && !(kept.changed(
                    || leads_to(b, m.body, ground, point),
                    |id| stands_at(tree, &self.entries, &b.runner.controller, id, now),
                ) || kept.due(now)) =>
            {
                return Ok(None);
            }
            Some(BuildWait::Held(join, at, _)) if (*join, *at) == (m.intent, point) => {
                self.held_again(crew, now);
                return Ok(None);
            }
            _ => {}
        }
        check_delta(front, point)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        match self.way_there(
            tree,
            &b.runner.controller,
            crew,
            errand,
            (front, back),
            (point, face),
        ) {
            Next::Blocked(reason, stood) => Err(self.no_way_there(
                tree,
                b,
                (parent, crew),
                &m,
                (plan, slot),
                reason,
                stood,
                now,
            )?),
            Next::Wait => {
                // What keeps it standing is no longer what refused its put.
                if let Some(asm) = self.asm.as_mut() {
                    asm.unstalled(crew);
                }
                Ok(None)
            }
            _ => Ok(Some(ApproachWalk::Lead(m, ground, point, face))),
        }
    }

    pub(super) fn seated_stop(&self, tree: &Tree, crew: Id) -> bool {
        matches!(self.held_by.get(&crew), Some(HeldBy::Seated(part,site))
            if tree.handle(*part).and_then(|h|tree.node(h))
                .is_some_and(|n|n.parent()==Some(*site) && n.slot().is_some()))
    }

    /// #9201: the walk `crew` was held up on, asked again, would be held up again. For a body that may go by the crew
    /// holds up to [`LED_SAID`]; else, and after that, the walk is given up on the next pass.
    pub(super) fn held_again(&mut self, crew: Id, now: Micros) {
        match self.held_by.get_mut(&crew) {
            Some(HeldBy::Body(_, since)) if now - since.unwrap_or(now) < LED_SAID => {
                since.get_or_insert(now);
            }
            _ => {
                self.held_over.insert(crew);
            }
        }
    }

    /// The world sets `crew`'s part down and passes its place over, there being no way to it (#6034): what the build says
    /// of it from now on. The `reason` itself while the set-down is asked and not yet begun: where the part would rest is
    /// judged off the clock first, and a member's join is no open request, so nothing runs that set-down again but the
    /// next pass.
    #[allow(clippy::too_many_arguments)]
    fn no_way_there(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        m: &Member,
        place: (Id, u64),
        reason: crate::assembly::Stated,
        stood: Option<Vec3>,
        now: Micros,
    ) -> R<Refusal> {
        let a = at_member(m, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        let fixed = matches!(
            reason.tested,
            Some(sim::activity::Tested::AtRest { loose: false, .. })
        );
        self.act_at(tree, c, &mut b.slots, &b.town, (&a, fixed), now)
            .map_err(Told::words_only)?;
        if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
            return Ok(reason.refusal);
        }
        let joins = self.build_joins(parent);
        let about = self.about_way(tree, &b.runner.controller, crew, (m.body, place.0), now)?;
        let asm = self
            .asm
            .as_mut()
            .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        Ok(asm.skip_no_way(tree, place, reason, joins, stood, about))
    }

    /// What may shut the ways between `crew`, its leader's body `front`, and `plan`: every thing at rest on their ground as
    /// near the plan as the crew is, or up to [`ABOUT_WAY`] further, whatever its kind (a table that one body carries off
    /// shuts a way as a crate does), and the bodies there that stand holding something.
    pub(super) fn about_way(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        (front, plan): (Id, Id),
        now: Micros,
    ) -> R<crate::assembly::About> {
        let stale = || refusal("member.work-changed", show(crew));
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let (ground, part) = (carry.ground, carry.board);
        let place = |id| Some(tree.node(tree.handle(id)?)?.place()?.position);
        let site = place(plan).ok_or_else(stale)?;
        let far = apart(stands(c, front)?.1, site) + ABOUT_WAY;
        let gh = tree.handle(ground).ok_or_else(stale)?;
        let things = (tree.children(gh).unwrap_or(&[]).iter())
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.slot().is_none() && n.id() != plan)
            .filter(|n| c.body(n.id()).is_none() && self.activities.everyone(n.id()).is_none())
            .filter(|n| n.place().is_some_and(|p| apart(p.position, site) <= far))
            .map(|n| n.id());
        let bodies = (self.standing(tree, c, crew, ground).into_iter())
            .map(|(id, s)| (id, Vec3::new(s.at[0], 0, s.at[1])))
            .collect();
        Ok(crate::assembly::About::new(tree, part, things, bodies, now))
    }
}
