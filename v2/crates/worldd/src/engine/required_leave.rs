//! A voluntary leave does not turn a required hand into a bystander.
//! The parked request owns the wait. A lowering, once started, owns
//! its checks through transfer even if the requester cancels.
use super::*;

#[derive(Default)]
pub(in crate::engine) struct Departures {
    waiting: BTreeMap<Id, Waiting>,
    lowering: BTreeMap<Id, Descent>,
    /// The crews carrying their load back to where it lay, for a leave that waits ([`Return`]).
    returning: BTreeMap<Id, Return>,
    /// Why a crew that cannot rest its load where it stands is not walked back either, when that is known
    /// ([`NoBack`]): said with its leave's wait, and gone with it.
    no_back: BTreeMap<Id, NoBack>,
    /// The build's crews whose part has no rest where it is laid down to be raised ([`Unrested`]).
    unrested: BTreeMap<Id, Unrested>,
    /// When each kept leave is next told that it waits ([`Engine::departure_notices`]), by intent.
    told: BTreeMap<Id, Micros>,
}

/// Why there is no walk back for a crew, of the reasons a Soul can do something about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoBack {
    /// A body outside the crew stands where the load would come down there.
    Taken,
    /// The load would not rest there either: the set-down planned there is refused, by this name.
    NoRest(&'static str),
}

impl NoBack {
    /// What the leave's wait says: the rule's own name, why there is no walk and what would end it.
    fn said(self) -> Refusal {
        match self {
            NoBack::Taken => refusal(
                replica::edit::BURIES,
                "the crew cannot put its part down here, and it is not carried back to where it lay: somebody \
                 stands there. It is carried back and put down once that place is free",
            ),
            NoBack::NoRest(name) => refusal(
                name,
                "the crew cannot put its part down here, and it is not carried back to where it lay: it would \
                 not rest there either. Clear that place, or the ground below the part",
            ),
        }
    }
}

/// The most a crew's front walks to carry its load back to where it lay, µm: one number for every load. The crews
/// that could not rest a deck's frame where they stood were 4.11 m from it.
const BACK_MOST: i64 = 4_500_000;
/// How many walks of one way back a crew is led on before it is given up: each pose of a way found is one, and a walk
/// held up is led again.
const BACK_LEADS: u32 = 16;
/// How long a crew is on its way back before it is given up, µs of the world's time: many times what its longest way
/// takes at a carry's pace, its turns counted.
const BACK_LONGEST: Micros = 120_000_000;
/// A crew on its way back is under way while its front has moved this far, µm, within [`BACK_STILL`], µs of the
/// world's time: a walk that is held up is not said to carry the load back.
const BACK_STEP: i64 = 50_000;
const BACK_STILL: Micros = 3_000_000;

/// A crew's way back to where its load last lay, for a leave that waits on a load with no rest where the crew stands:
/// where its front and back stand there (µm, its floor's frame) and the load's heading, checked before the first step.
struct Return {
    part: Id,
    front: Vec3,
    back: Vec3,
    face: Quat,
    /// Since when it has been led, and how many different walks.
    since: Micros,
    leads: u32,
    /// The walk its front is on: sent again each pass while it lasts, as a build's place walks are.
    going: Option<(Vec3, Quat)>,
    /// Where its front last stood a step ([`BACK_STEP`]) on from before, and when.
    seen: (Vec3, Micros),
    /// Given up: the place is not what it was checked to be, no way was found, or the load could not rest there
    /// either. The crew holds, as with no such place.
    over: bool,
}

/// What lies in the way where a part is to be laid down to be raised, by id, each with whether it can be carried away,
/// and the part's own outline there.
pub(super) type Lies = (Vec<(Id, bool)>, Option<sim::activity::carry::Quad>);

/// A build's crew whose part has no rest where it is laid down to be raised, though none of them asks to leave
/// (#6503). Held so for [`LED_GIVEN_UP`], the part is carried back as for a leave ([`Return`]), or, where that is not
/// possible, to the nearest place beside the crew that is clear and bears it, and is put down there.
struct Unrested {
    part: Id,
    /// Since when its set-down is refused without a break, and when it last was.
    since: Micros,
    last: Micros,
    /// How many ways to another place ended with the part still in hand: the next one goes to the next place.
    tries: usize,
    /// What lies in the way where it is to be laid down, and when that was read.
    lies: Lies,
    read: Micros,
    /// The same in words, with what can be done about it.
    next: String,
}

/// A set-down not refused for this long is no longer refused without a break (a leave waited meanwhile, say).
const REFUSED_ANEW: Micros = 2_000_000;

/// How often what lies in a part's way is read anew while its set-down is refused.
const LIES_READ: Micros = 1_000_000;

/// What a crew whose load cannot rest where it stands does about it.
enum Back {
    /// Nothing: there is no checked place within reach, or it was given up.
    Hold,
    /// It holds while the place or the way to it is judged off the clock.
    Looking,
    /// It turns where it stands, as its way asks.
    Turning,
    /// Its front is led one walk on, by the join it works under; and whether it is under way ([`Return::under_way`]).
    Go(Place, Id, bool),
}

fn looking() -> Refusal {
    refusal(
        "member.leave-looking",
        "the crew cannot put its part down here. The world is checking the place where it lay, a few steps back",
    )
}

fn way_held() -> Refusal {
    refusal(
        "member.leave-way-held",
        "the crew cannot put its part down here. It is on its way back to where the part lay and stands still on \
         that way: it goes on once the way is free",
    )
}

fn carried_back() -> Refusal {
    refusal(
        "member.leave-carried-back",
        "the crew cannot put its part down here. It carries it back to where it lay and puts it down there",
    )
}

/// `v` on the plan, turned by the turn that takes `a` to `b` (both on the plan, neither zero).
fn turned_as(v: Vec3, a: [i128; 2], b: [i128; 2]) -> Option<Vec3> {
    let (c, s) = (a[0] * b[0] + a[1] * b[1], a[0] * b[1] - a[1] * b[0]);
    let n = ((a[0] * a[0] + a[1] * a[1]) * (b[0] * b[0] + b[1] * b[1])).isqrt();
    if n == 0 {
        return None;
    }
    let (x, z) = (i128::from(v.x), i128::from(v.z));
    Some(Vec3::new(
        i64::try_from((x * c - z * s) / n).ok()?,
        v.y,
        i64::try_from((x * s + z * c) / n).ok()?,
    ))
}

struct Waiting {
    body: Id,
    soul: Id,
    join: Id,
    crew: Id,
    load: Id,
    retry: Micros,
    asked: Option<Micros>,
    obstruction_said: bool,
}

impl Waiting {
    fn delayed_obstruction(&self, now: Micros, pending: bool, blocked: bool) -> bool {
        pending
            && blocked
            && !self.obstruction_said
            && self.asked.is_some_and(|start| now - start >= 10_000_000)
    }
}

struct Descent {
    transfer: Id,
    crew: Vec<Member>,
    assignment: Holds,
    stands: Vec<sim::activity::carry::clear::Stands>,
}

impl Return {
    /// Whether the crew is moving on its way: its front was seen a step on within [`BACK_STILL`].
    fn under_way(&self, now: Micros) -> bool {
        now.saturating_sub(self.seen.1) <= BACK_STILL
    }

    /// Whether its way back is over by its bounds: led too many times, too long, or from farther than a crew is led
    /// (`way`, where its front stands now from where it would stand there, when that is known).
    fn late(&self, now: Micros, way: Option<i64>) -> bool {
        self.leads >= BACK_LEADS
            || now.saturating_sub(self.since) > BACK_LONGEST
            || way.is_some_and(|w| w > BACK_MOST)
    }
}

impl Descent {
    /// A carrier moved after the descent began (a creator's edit, a ground that changed under it) leaves the feet
    /// recorded at its start unequal for good, and the descent waiting with no end. Once every carrier stands
    /// still again (`now` is Some), the descent is judged from where they stand: [`Engine::check_rest`] runs the
    /// same clearance and reach checks against these feet on every tick, never fewer. While one still moves, the
    /// record stays and the descent waits.
    fn settle(&mut self, now: Option<Vec<sim::activity::carry::clear::Stands>>) -> bool {
        match now {
            Some(stands) if stands != self.stands && stands.len() == self.stands.len() => {
                self.stands = stands;
                true
            }
            _ => false,
        }
    }
}

/// A landing's verdict, for a leave's checked rest: whether its set-down may be asked now. A verdict still out is
/// neither a start nor a refusal.
fn may_begin(verdict: Judged) -> R<bool> {
    match verdict {
        Judged::Clear => Ok(true),
        Judged::Pending => Ok(false),
        Judged::Refused(_) => Err(blocked()),
    }
}

fn blocked() -> Refusal {
    refusal(
        "member.leave-held",
        "the crew still needs its carriers. Clear the ground below and leave room for the part to come down",
    )
}

impl Departures {
    /// Whether crew `a`'s load goes down to the rest its leave asked for.
    pub(in crate::engine) fn rests_for(&self, a: Id) -> bool {
        self.lowering.contains_key(&a)
    }

    pub(in crate::engine) fn obstruction_said(&mut self, id: Id) {
        if let Some(w) = self.waiting.get_mut(&id) {
            w.obstruction_said = true;
        }
    }

    pub(in crate::engine) fn forget(&mut self, id: Id) {
        self.waiting.remove(&id);
        self.back_ended();
    }

    /// A crew's way back ends with the leave it was made for: once none of its members' leaves waits, its record goes,
    /// given up or not. A leave asked again starts anew. One that a build's crew goes on with by itself stays
    /// ([`Unrested`]).
    fn back_ended(&mut self) {
        let (waiting, unrested) = (&self.waiting, &self.unrested);
        self.returning.retain(|crew, r| {
            waiting.values().any(|w| w.crew == *crew) || !r.over && unrested.contains_key(crew)
        });
        self.no_back
            .retain(|crew, _| waiting.values().any(|w| w.crew == *crew));
    }

    /// What `crew` does on its way back, kept: a hold there gives the way up, so that the rest where the crew stands
    /// is asked again from the next pass on. Never a crew with a way back and neither a walk nor a rest asked.
    fn back_said(&mut self, crew: Id, does: Back) -> Back {
        if let (Back::Hold, Some(r)) = (&does, self.returning.get_mut(&crew)) {
            r.over = true;
        }
        does
    }

    /// Crew `crew`'s part is laid down to be raised after all.
    pub(super) fn rested(&mut self, crew: Id) {
        if self.unrested.remove(&crew).is_some() {
            self.back_ended();
        }
    }

    /// Whether what lies in the way of `crew`'s part is to be read (again).
    pub(super) fn lies_unread(&self, crew: Id, now: Micros) -> bool {
        self.unrested
            .get(&crew)
            .is_none_or(|u| now - u.read >= LIES_READ || now - u.last > REFUSED_ANEW)
    }

    /// Another place for `crew`'s part came to nothing: its set-down is asked again, and refused still it goes to the
    /// next place. Where there was none to go to, or all were tried, that is after as long again.
    fn next_place(&mut self, crew: Id, now: Micros) {
        let none = self.returning.remove(&crew).is_none();
        if let Some(u) = self.unrested.get_mut(&crew) {
            (u.last, u.tries) = (now, u.tries + 1);
            if none || u.tries.is_multiple_of(PROBE_PLACES + 1) {
                u.since = now;
            }
        }
    }

    /// What the build says while `crew` carries its part to another place.
    pub(super) fn put_elsewhere_said(&self, crew: Id) -> Option<Refusal> {
        let u = self.unrested.get(&crew)?;
        self.returning.contains_key(&crew).then(|| {
            refusal(
                sim::activity::carry::UNBALANCED,
                format!(
                    "the load would tip where it is laid down to be raised. The crew carries it to a clear place and \
                     puts it down there.{}",
                    u.next
                ),
            )
        })
    }

    pub(in crate::engine) fn lost(&mut self, crew: Id, body: Id) {
        if self
            .lowering
            .get(&crew)
            .is_some_and(|d| d.crew.iter().any(|m| m.body == body))
        {
            self.lowering.remove(&crew);
        }
    }
}

impl Engine {
    pub(in crate::engine) fn say_obstructed_leave(
        &mut self,
        tree: &mut Tree,
        crew: Id,
        asker: Id,
        now: Micros,
    ) -> R<()> {
        let mut leaving: BTreeSet<Id> = self.leavers(tree, crew).into_values().collect();
        leaving.insert(asker);
        let why = refusal(
            "member.leave-held",
            "someone is under the load. Clear the ground below so the crew can put it down",
        );
        let told = wait_told::Told::plain(why);
        self.say_wait(tree, crew, now, &told, &leaving, (false, None))
    }

    // A side carrier who can safely leave immediately keeps C5.
    pub(in crate::engine) fn required_leave(&self, tree: &Tree, crew: Id, a: &Act) -> bool {
        let Some(parent) = member_parent(tree, crew) else {
            return false;
        };
        (a.target == Some(parent) || a.target == Some(crew))
            && self
                .follower_join(tree, a.body, a.soul)
                .is_some_and(|(child, _)| child == crew)
            && self
                .carries
                .get(&crew)
                .is_some_and(|k| side_goes_on(k, a.body).is_none())
    }

    pub(super) fn note_required(&mut self, tree: &Tree, a: &Act, asked: Option<Micros>) {
        let Some((crew, join)) = self.follower_join(tree, a.body, a.soul) else {
            return;
        };
        if a.target != Some(crew) && a.target != member_parent(tree, crew) {
            return;
        }
        let Some(load) = crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT) else {
            return;
        };
        self.departures.waiting.entry(a.id).or_insert(Waiting {
            body: a.body,
            soul: a.soul,
            join,
            crew,
            load,
            retry: 0,
            asked,
            obstruction_said: false,
        });
    }

    // Clock::end can run before member steps while the tree still has
    // the parked row. A cancelled or expired intent cannot start a step.
    pub(crate) fn keep_open_departures(&mut self, open: impl Fn(Id, Id, Id) -> bool) {
        self.departures
            .waiting
            .retain(|&id, w| open(id, w.body, w.soul));
        self.departures.back_ended();
    }

    /// Every leave the world keeps, a plain crew's as a joined build's (#9559): one whose own expiry passes ends by it.
    pub(crate) fn pending_departures(&self) -> impl Iterator<Item = Id> + '_ {
        self.kept_leaves.iter().copied()
    }

    /// Whether `body` or its `soul` is in `activity`, or in a crew joined to it.
    pub(crate) fn still_in(&self, t: &Tree, activity: Id, (body, soul): (Id, Id)) -> bool {
        let among = |a: Id| {
            self.activities
                .everyone(a)
                .is_some_and(|ms| ms.iter().any(|m| m.body == body || m.soul == soul))
        };
        among(activity)
            || self
                .activities
                .holder(body)
                .is_some_and(|crew| steps::member_parent(t, crew) == Some(activity) && among(crew))
    }

    /// What a required carrier is told when its request to leave runs
    /// out while it waits: only what the tree shows at that moment. It is
    /// a refusal, never a departure. None leaves the plain expiry.
    pub(crate) fn departure_expired(&self, t: &Tree, id: Id) -> Option<Refusal> {
        let ran_out = || {
            refusal(
                "intent.expired",
                "you are still in the crew: your request to leave ran out before it was done. Ask to leave again",
            )
        };
        let Some(w) = self.departures.waiting.get(&id) else {
            // #9559: a plain crew's.
            let mut asked = self.held.values().flatten().chain(&self.rerun);
            let a = asked.find(|a| a.id == id)?;
            let members = self.activities.everyone(a.target?)?;
            return members
                .iter()
                .any(|m| m.body == a.body && m.soul == a.soul)
                .then(ran_out);
        };
        if self.follower_join(t, w.body, w.soul) != Some((w.crew, w.join)) {
            return None;
        }
        let holds = sim::slots::hands::on_load(t, w.body)
            .is_some_and(|on| (on.activity, on.load) == (w.crew, w.load));
        // One leave of a crew is tried at a time: the reason said for it is every waiting carrier's.
        let why = self.leave_said.get(&id).or_else(|| {
            self.departures
                .waiting
                .iter()
                .filter(|(_, o)| o.crew == w.crew)
                .find_map(|(other, _)| self.leave_said.get(other))
        });
        let why = why.map(|said| said.name);
        let detail = match (holds, why) {
            (true, Some(why)) => format!(
                "you are still in the crew and still hold its part: it could not be put down in time ({why}). Nothing was let go. Ask to leave again to keep waiting"
            ),
            (true, None) => "you are still in the crew and still hold its part: it was not put down in time. Nothing was let go. Ask to leave again to keep waiting".to_owned(),
            (false, _) => return Some(ran_out()),
        };
        Some(refusal("intent.expired", detail))
    }

    /// The kept leaves to be told now that they wait: each as it is kept, then every `interval`. All of them (#9559): a
    /// leave the world keeps without a word is given up by the gateway, which refuses it `act.timed-out` while it still
    /// stands here and goes through later. One the engine neither holds nor runs again is not said to wait.
    pub(crate) fn departure_notices(&mut self, now: Micros, interval: Micros) -> Vec<Id> {
        let waiting: BTreeSet<Id> = self
            .held
            .values()
            .flatten()
            .chain(&self.rerun)
            .map(|a| a.id)
            .filter(|id| self.kept_leaves.contains(id))
            .collect();
        let told = &mut self.departures.told;
        told.retain(|id, _| waiting.contains(id));
        waiting
            .into_iter()
            .filter(|id| {
                let due = told.get(id).is_none_or(|next| now >= *next);
                if due {
                    told.insert(*id, now.saturating_add(interval));
                }
                due
            })
            .collect()
    }

    // A pending leave is a reason to stop work. It is never proof
    // of membership, ability to carry, or ownership of another load.
    fn bound_crew(&self, t: &Tree, k: &Carry) -> Option<Descent> {
        let a = k.activity;
        let parent = member_parent(t, a)?;
        let (plan, _) = self.scope(t, parent)?;
        let crew = self.activities.members(a)?;
        let h = holds_on(t, a)?;
        if h.phase != grips::CARRY
            || h.load != k.board
            || h.holds.len() != crew.len()
            || crew.len() < 2
            || (crew.len() as u64) < k.load.crew
            || crate::assembly::in_slot(t, a, sim::activity::carry::SLOT) != Some(k.board)
            || named_load(t, a).is_some_and(|l| l != k.board)
            || goal_of(t, a).is_some_and(|g| g.0 != plan)
        {
            return None;
        }
        for m in crew {
            let grip = h.of(m.body)?;
            let on = sim::slots::hands::on_load(t, m.body)?;
            if self.follower_join(t, m.body, m.soul) != Some((a, m.intent))
                || (on.activity, on.load, on.hands) != (a, k.board, grip.needs())
            {
                return None;
            }
        }
        Some(Descent {
            transfer: a,
            crew: crew.to_vec(),
            assignment: h,
            stands: Vec::new(),
        })
    }

    // No sideways motion or rotation. The height of each contact
    // lies between its two endpoints. Check both the carrier node and
    // the part's own final pose, including any changed support height.
    fn check_rest(
        &self,
        tree: &Tree,
        k: &Carry,
        d: &Descent,
        c: &Controller,
        slots: &Slots,
        shift: i64,
    ) -> R<()> {
        let h = k.hoist.ok_or_else(blocked)?;
        if h.rest.0 != k.ground || h.at.1 != h.to.1 || h.at.0.x != h.to.0.x || h.at.0.z != h.to.0.z
        {
            return Err(blocked());
        }
        k.check_box_current(tree)?;
        let carriers = self.reaches_of(tree, c, slots, k.activity, &d.assignment);
        if carriers.len() != d.crew.len() {
            return Err(blocked());
        }
        let mut end = h.to;
        end.0.y += shift;
        let mut rest = h.rest.1;
        rest.y += shift;
        let feet: Vec<_> = carriers.iter().map(|h| (h.body, h.feet)).collect();
        let stands = holders_stand(c, feet.iter());
        if d.stands != stands {
            return Err(blocked());
        }
        // The held box follows the actual slot transform. The final
        // transfer may use a different offset, so check that leg too.
        // Check each adjacent segment independently: leaving contact
        // earlier in the descent never buys permission to enter again.
        let slot = tree
            .handle(k.board)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.place())
            .ok_or_else(blocked)?;
        let centered = |p: Vec3, q: Quat| -> R<_> {
            let middle = q.rotate(k.load.middle).map_err(|_| blocked())?;
            Ok((p.plus(middle).map_err(|_| blocked())?, q))
        };
        let on = |(p, q): (Vec3, Quat)| -> R<_> {
            let delta = q.rotate(slot.position).map_err(|_| blocked())?;
            centered(
                p.plus(delta).map_err(|_| blocked())?,
                q.then(slot.orientation).map_err(|_| blocked())?,
            )
        };
        let box_at_middle = Load {
            middle: Vec3::ZERO,
            turn: Quat::IDENTITY,
            ..k.load
        };
        let track = [on(h.from)?, on(h.at)?, on(end)?, centered(rest, h.rest.2)?];
        for leg in track.windows(2) {
            if leg[0] != leg[1]
                && sim::activity::carry::clear::meets(&box_at_middle, leg, &stands)?.is_some()
            {
                return Err(blocked());
            }
        }
        for mut contact in carriers {
            let g = d.assignment.of(contact.body).ok_or_else(blocked)?;
            if !stands_to_hold(c, contact.body) {
                return Err(blocked());
            }
            crate::assembly::out_of_reach(&[contact], h.at)?;
            crate::assembly::out_of_reach(&[contact], end)?;
            contact.grip = g.middle();
            contact.hands = contact.hands.map(|_| g.hands);
            crate::assembly::out_of_reach(&[contact], (rest, h.rest.2))?;
        }
        Ok(())
    }

    pub(in crate::engine) fn check_departure(
        &self,
        t: &Tree,
        k: &Carry,
        shift: i64,
        bodies: Option<(&Controller, &Slots)>,
    ) -> R<()> {
        let Some(d) = self.departures.lowering.get(&k.activity) else {
            return Ok(());
        };
        if k.hoist.and_then(|h| h.transfer) != Some(d.transfer) {
            return Err(blocked());
        }
        let now = self.bound_crew(t, k).ok_or_else(blocked)?;
        if now.crew != d.crew || now.assignment != d.assignment {
            return Err(blocked());
        }
        let (c, slots) = bodies.ok_or_else(blocked)?;
        self.check_rest(t, k, d, c, slots, shift)
    }

    /// Each tick, for a descent that waits: see [`Descent::settle`].
    pub(in crate::engine) fn settle_departures(&mut self, t: &Tree, c: &Controller) {
        for (a, d) in &mut self.departures.lowering {
            let Some(k) = self.carries.get(a).filter(|k| k.descent_waiting()) else {
                continue;
            };
            let feet: Option<Vec<(Id, Vec3)>> = d
                .assignment
                .holds
                .iter()
                .map(|g| {
                    let still = stands_to_hold(c, g.body)
                        && c.body(g.body).is_some_and(|m| m.linear == Vec3::ZERO);
                    let at = stands_on(t, c, k.ground, g.body).ok()?;
                    still.then_some((g.body, at))
                })
                .collect();
            let stands = feet.map(|f| holders_stand(c, f.iter()));
            d.settle(stands);
        }
    }

    pub(in crate::engine) fn retain_departures(&mut self) {
        self.departures.lowering.retain(|a, d| {
            self.carries
                .get(a)
                .or_else(|| self.carry_landings.get(a).map(|p| &p.0))
                .and_then(|k| k.hoist)
                .and_then(|h| h.transfer)
                == Some(d.transfer)
        });
        let carries = &self.carries;
        let before = self.departures.unrested.len();
        self.departures
            .unrested
            .retain(|a, u| carries.get(a).is_some_and(|k| k.board == u.part));
        if self.departures.unrested.len() < before {
            self.departures.back_ended();
        }
    }

    /// Crew `crew` of a build holds its part `part` where it is to be laid down to be raised, and that set-down is
    /// refused, `why`: it would tip there. Counted ([`Unrested`]), and what the build says of it: what lies there
    /// (`lies`, where it was read anew) and what can be done about it.
    pub(super) fn no_rest_said(
        &mut self,
        tree: &Tree,
        (crew, part): (Id, Id),
        lies: Option<Lies>,
        why: Refusal,
        now: Micros,
    ) -> Refusal {
        let next = lies.as_ref().map(|l| self.in_the_way_said(tree, &l.0));
        let hands = self.activities.members(crew).map_or(0, <[Member]>::len);
        let held = self.departures.unrested.remove(&crew);
        let mut u = held.filter(|u| u.part == part).unwrap_or(Unrested {
            part,
            since: now,
            last: now,
            tries: 0,
            lies: Lies::default(),
            read: now,
            next: String::new(),
        });
        if now - u.last > REFUSED_ANEW {
            u.since = now;
        }
        u.last = now;
        if let Some((lies, next)) = lies.zip(next) {
            (u.lies, u.next, u.read) = (lies, next, now);
        }
        let mut detail = format!("{}{}", why.detail, u.next);
        if hands > 2 {
            detail.push_str(&format!(
                ". A crew of {hands} is not led to another place with its part: it holds it until the ground is clear"
            ));
        } else if u.tries > 0 {
            detail.push_str(&format!(
                ". The crew has found no other place to put it down yet and looks again every {} s",
                LED_GIVEN_UP / 1_000_000
            ));
        }
        self.departures.unrested.insert(crew, u);
        refusal(why.name, detail)
    }

    /// The things `lies` that are in a part's way, in words, with who can take them out of it. Empty for none.
    fn in_the_way_said(&self, tree: &Tree, lies: &[(Id, bool)]) -> String {
        let crew = |id: Id| {
            let node = tree.handle(id).and_then(|h| tree.node(h))?;
            let kind = node.kind();
            Some(self.loads.get(plain(kind.as_str()))?.crew)
        };
        let each: Vec<String> = lies
            .iter()
            .map(|(id, loose)| match crew(*id).filter(|_| *loose) {
                Some(1) => format!("{} (one can carry it)", show(*id)),
                Some(n) => format!("{} (it takes {n} to carry it)", show(*id)),
                None => show(*id),
            })
            .collect();
        match each.is_empty() {
            true => String::new(),
            false => format!(
                " In the way: {}. Whoever may move it can take it aside: the build then goes on here by itself",
                each.join(", ")
            ),
        }
    }

    /// One pass of a build's crew whose part has no rest where it is laid down to be raised ([`Unrested`]), for its
    /// place `place`: None while its set-down is asked again where it stands, else what the pass comes to. The way and
    /// the walk are a waiting leave's ([`Engine::walk_back`]); there, the ordinary set-down is asked. Once the part is
    /// on its way down the place is passed over: until one of the things that lie in the way is moved, or for a minute
    /// where none can be named.
    pub(super) fn put_elsewhere(
        &mut self,
        t: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        place: (Id, u64),
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> R<Option<Option<ApproachWalk>>> {
        let Some(u) = self.departures.unrested.get(&crew) else {
            return Ok(None);
        };
        let under_way = self.departures.returning.get(&crew);
        if under_way.is_none() && (now - u.since < LED_GIVEN_UP || now - u.last > REFUSED_ANEW) {
            return Ok(None);
        }
        let c = &b.runner.controller;
        let hands = self.activities.members(crew).unwrap_or_default().to_vec();
        let still = hands.iter().all(|m| {
            !busy(crew, m.body)
                && !b.asking(m.body)
                && b.moving(m.body).is_none()
                && c.body(m.body).is_some_and(|v| v.linear == Vec3::ZERO)
        });
        if still && under_way.is_some_and(|r| !r.over && self.back_there(t, c, crew, r)) {
            let Some(m) = hands.first() else {
                return Ok(None);
            };
            let ask = at_member(m, crew, Verb::SetDown, BTreeMap::new());
            let c = &mut b.runner.controller;
            if self.act(t, c, &mut b.slots, &b.town, &ask, now).is_err() {
                self.departures.next_place(crew, now);
                return Ok(None);
            }
            // Where it would rest may still be judged off the clock: the next pass asks it again.
            if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                return Ok(Some(None));
            }
            let u = self.departures.unrested.remove(&crew);
            self.departures.back_ended();
            let (lies, next) = u.map(|u| (u.lies.0, u.next)).unwrap_or_default();
            let reason = crate::assembly::Stated {
                refusal: refusal(
                    sim::activity::carry::UNBALANCED,
                    format!(
                        "its part would tip where it is laid down to be raised, and its crew has put it down again.{next}"
                    ),
                ),
                tested: lies
                    .first()
                    .map(|&(thing, loose)| sim::activity::Tested::AtRest {
                        thing: Some(thing),
                        loose,
                    }),
            };
            let joins = self.build_joins(parent);
            let asm = self
                .asm
                .as_mut()
                .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
            let lie: Vec<Id> = lies.iter().map(|t| t.0).collect();
            return Err(asm.skip_lying(t, place, reason, joins, &lie, now));
        }
        // Nothing counts its walk there as one to its place.
        self.led_stalls.remove(&crew);
        self.led_near.remove(&crew);
        let does = self.walk_back(t, b, crew, now, busy);
        // Its front stood that long on its way: somebody is in it.
        let held = |r: &Return| now - r.seen.1 >= LED_GIVEN_UP;
        match does {
            Back::Go(..) if self.departures.returning.get(&crew).is_some_and(held) => {
                self.departures.next_place(crew, now);
                Ok(None)
            }
            Back::Hold => {
                self.departures.next_place(crew, now);
                Ok(None)
            }
            Back::Looking | Back::Turning => Ok(Some(None)),
            Back::Go((_, body, _, ground, point, face), ..) => {
                let m = hands.into_iter().find(|m| m.body == body);
                Ok(m.map(|m| Some(ApproachWalk::Leg(m, ground, point, face))))
            }
        }
    }

    pub(super) fn rest_before_leave(
        &mut self,
        t: &mut Tree,
        b: &mut crate::bodies::Bodies,
        parent: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> Option<(Place, Id)> {
        // #9464: a restart sets down what it found held one load a tick first. A load it leaves held is kept, and its
        // leave has it tried beside the clock ([`Engine::trials`]).
        if self.restart_owes() {
            return None;
        }
        let carries = &self.carries;
        self.departures
            .returning
            .retain(|a, r| carries.get(a).is_some_and(|k| k.board == r.part));
        let (id, crew, body) = self.departures.waiting.iter().find_map(|(&id, w)| {
            let a = w.crew;
            if member_parent(t, a) != Some(parent)
                || !self.kept_leaves.contains(&id)
                || self.carries.get(&a)?.board != w.load
            {
                return None;
            }
            [parent, a].into_iter().find_map(|at| {
                let ask = parked_leaves(t, at)
                    .ok()?
                    .into_iter()
                    .find(|r| r.id == id)?;
                if ask.body != w.body
                    || ask.soul != w.soul
                    || self.follower_join(t, w.body, w.soul) != Some((a, w.join))
                {
                    return None;
                }
                self.required_leave(t, a, &ask).then_some((id, a, ask.body))
            })
        })?;
        let c = &b.runner.controller;
        if self.kept.contains_key(&crew) {
            return None;
        }
        let work = self.work.clone();
        let _on = work.on(crew, self.departures.waiting[&id].load);
        let since = *self
            .departures
            .waiting
            .get_mut(&id)
            .unwrap()
            .asked
            .get_or_insert(now);
        let blocked_now = !self.leave_lands_on(c, t, crew, body, now).is_empty();
        // A probe parks the leave before the ordinary bystander check.
        // Report a late arrival without naming it or retaining a new reason.
        let pending = self.probe_out(crew);
        if self.departures.waiting[&id].delayed_obstruction(now, pending, blocked_now)
            && self.lift_held_for(crew, now).is_none()
            && !self.leave_said.contains_key(&id)
            && !self.build_waits.contains_key(&parent)
        {
            match self.say_obstructed_leave(t, crew, body, now) {
                Ok(()) => {
                    self.departures.obstruction_said(id);
                    self.collect(None);
                }
                Err(r) => eprintln!("worldd: why a leave waits was not said: {r}"),
            }
        }
        if blocked_now {
            return None;
        }
        let lift = self.lift_held_for(crew, now).is_some();
        let resting = !(lift
            || pending
            || self.working(c, crew, now)
            || self.departures.waiting[&id].retry > now);
        // On its way back to where its load lay, the rest is not asked where the crew stands: only there.
        let on_its_way = self
            .departures
            .returning
            .get(&crew)
            .is_some_and(|r| !r.over && !self.back_there(t, c, crew, r));
        let mut tried =
            (resting && !on_its_way).then(|| self.start_departure(t, b, crew, now, busy));
        let mut walk = None;
        if on_its_way || matches!(tried, Some(Err(_))) {
            let why = match self.walk_back(t, b, crew, now, busy) {
                Back::Hold => None,
                Back::Looking | Back::Turning => Some(looking()),
                Back::Go(place, join, under_way) => {
                    walk = Some((place, join));
                    Some(if under_way {
                        carried_back()
                    } else {
                        way_held()
                    })
                }
            };
            if let Some(why) = why {
                self.say_leave_wait(t, crew, id, Some(&why), now);
                self.collect(None);
                return walk;
            }
            // Given up on its way: the rest where it stands is asked again from the next pass on, as with no place.
            if on_its_way {
                tried = None;
            }
        }
        let began = tried.is_some();
        let tried = tried.map(|r| {
            r.map_err(|r| match self.departures.no_back.get(&crew) {
                Some(why) => why.said(),
                None => refusal(r.name, blocked().detail),
            })
        });
        if self.leave_wait_said(t, (crew, parent), id, (since, now), (lift, pending), tried)
            || began
        {
            self.collect(None);
        }
        None
    }

    /// Whether `crew` stands where its way back ends.
    fn back_there(&self, t: &Tree, c: &Controller, crew: Id, r: &Return) -> bool {
        let Some((front, back)) = self.ends_now(t, c, crew) else {
            return false;
        };
        apart(front.1, r.front) <= skills::route::AT_SPOT
            && apart(back.1, r.back) <= 3 * skills::route::AT_SPOT
    }

    /// `crew`'s front and back as its holds order them, and where each stands on the floor it carries on.
    fn ends_now(
        &self,
        t: &Tree,
        c: &Controller,
        crew: Id,
    ) -> Option<((Member, Vec3), (Member, Vec3))> {
        let k = self.carries.get(&crew)?;
        let d = self.bound_crew(t, k)?;
        let order = by_holders(t, crew, &d.crew);
        let (f, b) = (order.first()?.clone(), order.get(1)?.clone());
        let front = stands_on(t, c, k.ground, f.body).ok()?;
        let back = stands_on(t, c, k.ground, b.body).ok()?;
        Some(((f, front), (b, back)))
    }

    /// Where `crew` would stand to have its load where it last lay (its origin, on the floor the crew carries on), when
    /// that is within the walk-back's bound and the load can be set down there as things are: its front, its back and
    /// the load's heading there. The crew's ends, and every other holder, are carried there by the one turn and shift on
    /// the plan that takes the load from where it is held to where it lay; each one's straight way there must be ground
    /// it may stand on. None otherwise; nothing is searched.
    fn place_back(
        &self,
        t: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        why: &mut Option<NoBack>,
    ) -> Option<Return> {
        let k = self.carries.get(&crew)?;
        let ground = k.ground;
        let origin = sim::activity::carry::origin(t, k.board)?;
        if origin.frame.node != ground || origin.frame.slot.is_some() {
            return None;
        }
        let (_, p, q) = *k.track.last()?;
        let slot = t.handle(k.board).and_then(|h| t.node(h))?.place()?;
        let held_at = p.plus(q.rotate(slot.position).ok()?).ok()?;
        let held_turn = q.then(slot.orientation).ok()?;
        // The same axis of the load, as it is held and as it lay: one that lies along the plan in both.
        let on_plan = |turn: Quat, axis: Vec3| {
            let v = turn.rotate(axis).ok()?;
            let (x, z) = (i128::from(v.x), i128::from(v.z));
            (x * x + z * z >= (1i128 << 38)).then_some([x, z])
        };
        let (a, to) = [Vec3::new(1 << 20, 0, 0), Vec3::new(0, 0, 1 << 20)]
            .into_iter()
            .find_map(|axis| {
                Some((
                    on_plan(held_turn, axis)?,
                    on_plan(origin.orientation, axis)?,
                ))
            })?;
        let there = |at: Vec3| {
            let off = turned_as(at.minus(held_at).ok()?, a, to)?;
            Some(Vec3::new(
                origin.position.x + off.x,
                at.y,
                origin.position.z + off.z,
            ))
        };
        self.place_at(t, b, (crew, now), (&there, origin.position), why)
    }

    /// The nearest places beside `crew` where its load would rest, clear and borne, as it is held: found as a load
    /// whose carry breaks off finds its place ([`sim::activity::carry::Carry::clear_asides`]), then checked as the place
    /// where it lay is ([`Engine::place_at`]). Off where it was to be laid down to be raised ([`Unrested`]), or it
    /// would be in the way there itself; only with no such place, on it.
    fn places_beside(
        &self,
        t: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
    ) -> Option<Vec<Return>> {
        let c = &b.runner.controller;
        let k = self.carries.get(&crew)?;
        let ((_, front), (_, back)) = self.ends_now(t, c, crew)?;
        let slot = t.handle(k.board).and_then(|h| t.node(h))?.place()?;
        let (_, p, q) = *k.track.last()?;
        let held_at = p.plus(q.rotate(slot.position).ok()?).ok()?;
        let fixed = sim::activity::carry::Fixed::of(t, k.ground).ok()?;
        let hands = self.activities.members(crew)?;
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (k.ground, (front.y + back.y) / 2);
        let bodies = |q: &sim::activity::carry::Quad| under(c, t, on, q, &[], places);
        // Its carriers go with it.
        let rests = |q: &sim::activity::carry::Quad, band: [i64; 2]| {
            crate::setdown::landing_blockers(t, (&self.entries, now), c, k.ground, q, band)
                .is_ok_and(|v| v.iter().all(|id| hands.iter().any(|m| m.body == *id)))
        };
        let lay = self.departures.unrested.get(&crew).and_then(|u| u.lies.1);
        let at = |d: [i64; 2]| {
            let by = move |p: Vec3| Some(Vec3::new(p.x + d[0], p.y, p.z + d[1]));
            self.place_at(t, b, (crew, now), (&by, by(held_at)?), &mut None)
        };
        let find = |off: Option<sim::activity::carry::Quad>| -> Option<Vec<Return>> {
            let rests = |q: &sim::activity::carry::Quad, band| {
                off.is_none_or(|lay| !sim::activity::carry::overlap(&lay, q)) && rests(q, band)
            };
            let beside = k.clear_asides(None, &fixed, bodies, rests, PROBE_PLACES);
            Some(beside.ok()?.into_iter().filter_map(at).collect())
        };
        find(lay).filter(|v| !v.is_empty()).or_else(|| find(None))
    }

    /// `crew`'s way to where it has its load at `rests`, its carriers standing where `there` takes each from where it
    /// stands: within the walk-back's bound, each one's straight way there ground it may stand on, the load's set-down
    /// there as things are planned on a copy, and nobody else where it would come down. None otherwise.
    fn place_at(
        &self,
        t: &Tree,
        b: &crate::bodies::Bodies,
        (crew, now): (Id, Micros),
        (there, rests): (&dyn Fn(Vec3) -> Option<Vec3>, Vec3),
        why: &mut Option<NoBack>,
    ) -> Option<Return> {
        let c = &b.runner.controller;
        let k = self.carries.get(&crew)?;
        let ground = k.ground;
        let ((f, front), (_, back)) = self.ends_now(t, c, crew)?;
        let (front_there, back_there) = (there(front)?, there(back)?);
        let way = apart(front, front_there);
        if way <= skills::route::AT_SPOT || way > BACK_MOST {
            return None;
        }
        // Every holder's standing place there, and its straight way to it.
        let d = self.bound_crew(t, k)?;
        for m in &d.crew {
            let feet = stands_on(t, c, ground, m.body).ok()?;
            if !way_is_ground(c, &b.town, ground, m.body, feet, there(feet)?) {
                return None;
            }
        }
        // The whole of it at rest there: the set-down itself, planned on a copy, and that it lies where it should.
        let mut trial = k.planning_copy();
        let planned = trial.set_down(
            t,
            now,
            ground,
            front_there,
            back_there,
            Some((f.intent, f.soul)),
            f.intent,
        );
        if let Err(r) = planned {
            *why = Some(NoBack::NoRest(r.name));
            return None;
        }
        let rest = trial.hoist?.rest;
        if rest.0 != ground || apart(rest.1, rests) > sim::activity::carry::ORIGIN_NEAR {
            return None;
        }
        // Nobody outside the crew stands where it would come down.
        if !self.back_free(t, c, crew, (front_there, back_there), now) {
            *why = Some(NoBack::Taken);
            return None;
        }
        let d = front_there.minus(back_there).ok()?;
        Some(Return {
            part: k.board,
            front: front_there,
            back: back_there,
            face: sim::activity::carry::yaw_toward([d.x, d.z]).ok()?,
            since: now,
            leads: 0,
            going: None,
            seen: (front, now),
            over: false,
        })
    }

    /// Whether no body outside `crew` stands where its load would come down with its ends at `ends`, each by its own
    /// class's radius, as an asked set-down is judged ([`under`]).
    fn back_free(
        &self,
        t: &Tree,
        c: &Controller,
        crew: Id,
        ends: (Vec3, Vec3),
        now: Micros,
    ) -> bool {
        let Some(k) = self.carries.get(&crew) else {
            return false;
        };
        let Ok(outline) = k.landing(ends.0, ends.1) else {
            return false;
        };
        let holders: Vec<Id> = self
            .activities
            .members(crew)
            .map(|m| m.iter().map(|m| m.body).collect())
            .unwrap_or_default();
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (k.ground, (ends.0.y + ends.1.y) / 2);
        under(c, t, on, &outline, &holders, places).is_empty()
    }

    /// One pass of a crew whose load cannot rest where it stands, for a leave that waits: see [`Back`]. The place is
    /// worked out once a lift ([`Engine::place_back`]); its landing is judged off the clock as any set-down's is, and
    /// the way there is searched off the clock as a build's crew's is ([`Engine::way_there`]), before the first step.
    /// The walk is the crew's ordinary one, led by its front under its own join. Nothing here sets anything down.
    fn walk_back(
        &mut self,
        t: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> Back {
        // Why there is none is read anew each pass: it is said only while it is so.
        self.departures.no_back.remove(&crew);
        let does = self.walk_back_now(t, b, crew, now, busy);
        self.departures.back_said(crew, does)
    }

    fn walk_back_now(
        &mut self,
        t: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> Back {
        if !self.judges || self.departures.returning.get(&crew).is_some_and(|r| r.over) {
            return Back::Hold;
        }
        let c = &b.runner.controller;
        let Some(k) = self.carries.get(&crew) else {
            return Back::Hold;
        };
        // A carry found again at a restart keeps no distance between its carriers (its span is 0): a walk would read
        // them as apart and break the load off. Such a crew is not led; it holds, as with no place.
        if k.hoist.is_some() || k.span == 0 {
            return Back::Hold;
        }
        let (ground, part) = (k.ground, k.board);
        let lifted = k.track.first().map_or(0, |s| s.0);
        let Some(d) = self.bound_crew(t, k) else {
            return Back::Hold;
        };
        // A crew of two only, for now: with side holders nothing run shows that each ends on the place worked out
        // for it, and where the crew stands there is read from its front and back alone. A larger crew holds.
        if d.crew.len() != 2 {
            return Back::Hold;
        }
        // Whether it is under way: where its front stands is read each pass.
        let front_now = self.ends_now(t, c, crew).map(|e| e.0.1);
        if let (Some(r), Some(at)) = (self.departures.returning.get_mut(&crew), front_now)
            && apart(at, r.seen.0) >= BACK_STEP
        {
            r.seen = (at, now);
        }
        // Standing still, each of them: a crew on a walk is left to it, and its walk back is the same one, sent again.
        if d.crew.iter().any(|m| {
            busy(crew, m.body)
                || b.asking(m.body)
                || b.moving(m.body).is_some()
                || c.carried(m.body)
                || c.body(m.body).is_none_or(|v| v.linear != Vec3::ZERO)
        }) {
            // Its bounds hold while it walks too: a walk that never settles is not sent again past them.
            let r = self.departures.returning.get(&crew);
            if r.is_some_and(|r| r.late(now, None)) {
                return Back::Hold;
            }
            let on = r.and_then(|r| r.going);
            return match (on, by_holders(t, crew, &d.crew).first()) {
                (Some((point, face)), Some(f)) => Back::Go(
                    (crew, f.body, f.soul, ground, point, face),
                    f.intent,
                    r.is_some_and(|r| r.under_way(now)),
                ),
                _ => Back::Looking,
            };
        }
        if !self.departures.returning.contains_key(&crew) {
            let mut why = None;
            let mut found: Vec<_> = self
                .place_back(t, b, crew, now, &mut why)
                .into_iter()
                .collect();
            // A build's crew that nobody leaves is led to the next place each time (#6503).
            let leaves = self.departures.waiting.values().any(|w| w.crew == crew);
            if !leaves && let Some(u) = self.departures.unrested.get(&crew) {
                let beside = self.places_beside(t, b, crew, now).unwrap_or_default();
                found.extend(beside);
                let next = u.tries % found.len().max(1);
                found.drain(..next);
            }
            let Some(r) = found.into_iter().next() else {
                if let Some(why) = why {
                    self.departures.no_back.insert(crew, why);
                }
                return Back::Hold;
            };
            self.departures.returning.insert(crew, r);
        }
        let c = &b.runner.controller;
        let Some(((f, front), (_, back))) = self.ends_now(t, c, crew) else {
            return Back::Hold;
        };
        let r = &self.departures.returning[&crew];
        let (to, back_to, face) = (r.front, r.back, r.face);
        // Never from farther than the place was checked from: a crew that has since been walked elsewhere is not led.
        let late = r.late(now, Some(apart(front, to)));
        // There, and still no rest: nothing more is tried.
        let there = self.back_there(t, c, crew, r);
        let give_up = |e: &mut Self| {
            if let Some(r) = e.departures.returning.get_mut(&crew) {
                r.over = true;
            }
            Back::Hold
        };
        if late || there || !self.back_free(t, c, crew, (to, back_to), now) {
            return give_up(self);
        }
        // Where it would rest there, judged off the clock before the first step and again before each walk on.
        let plan = self.carries[&crew].planning_copy();
        let verdict = self.judge_landing(t, &plan, now, |p, tree| {
            p.set_down(
                tree,
                now,
                ground,
                to,
                back_to,
                Some((f.intent, f.soul)),
                f.intent,
            )
            .map(|_| ())
        });
        match verdict.and_then(may_begin) {
            Ok(true) => {}
            Ok(false) => return Back::Looking,
            Err(_) => return give_up(self),
        }
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if self
            .bound(t, f.body, "carry:walk", Some(ground), &params)
            .is_some()
        {
            return Back::Looking;
        }
        let errand = Errand {
            part,
            goal: (ground, 0),
            lifted,
        };
        let c = &b.runner.controller;
        let next = match self.on_route(t, c, crew, errand, (front, back), now) {
            Next::Free => self.way_there(t, c, crew, errand, (front, back), (to, face)),
            next => next,
        };
        let (point, face) = match next {
            Next::Wait => return Back::Looking,
            Next::Blocked(..) => return give_up(self),
            Next::Turn(h) => {
                let v = [h[0], 0, h[1]].map(replica::sky::int).to_vec();
                let turn = at_member(&f, crew, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]));
                let turned = self.act(
                    t,
                    &mut b.runner.controller,
                    &mut b.slots,
                    &b.town,
                    &turn,
                    now,
                );
                return match turned {
                    Ok(()) => Back::Turning,
                    Err(_) => give_up(self),
                };
            }
            Next::Free => (to, face),
            Next::Go(point, face) => (point, face),
        };
        let mut under_way = true;
        if let Some(r) = self.departures.returning.get_mut(&crew) {
            if r.going != Some((point, face)) {
                r.leads += 1;
                // A new walk is under way from its first step.
                r.seen.1 = now;
            }
            r.going = Some((point, face));
            under_way = r.under_way(now);
        }
        Back::Go(
            (crew, f.body, f.soul, ground, point, face),
            f.intent,
            under_way,
        )
    }

    /// What a waiting leave's crew says after one pass, and whether anything was to be said. `lift`: its lift is held;
    /// `pending`: its landing's verdict is out; `tried`: what asking for the checked rest came to, when it was asked
    /// ([`may_begin`]). One wait stays one wait: a verdict still out says nothing and takes nothing back, a refusal
    /// said again writes nothing, and the wait is said to be over only when the set-down has been asked.
    fn leave_wait_said(
        &mut self,
        t: &mut Tree,
        (crew, parent): (Id, Id),
        id: Id,
        (since, now): (Micros, Micros),
        (lift, pending): (bool, bool),
        tried: Option<R<bool>>,
    ) -> bool {
        let why = if lift {
            Some(refusal(
                "member.lift-held",
                "stand clear so the crew can finish lifting and put its part down",
            ))
        } else if pending {
            // Count from the request, not the first tick after launch.
            // A previous bystander notice can outlive its obstruction.
            if now - since < 10_000_000
                || self.leave_said.contains_key(&id)
                || self.build_waits.contains_key(&parent)
            {
                return false;
            }
            Some(refusal(
                CHECKING_ROOM,
                "The crew is checking that everyone can walk out after the part comes down.",
            ))
        } else {
            match tried {
                None | Some(Ok(false)) => return false,
                Some(Ok(true)) => None,
                Some(Err(r)) => {
                    if let Some(w) = self.departures.waiting.get_mut(&id) {
                        w.retry = now.saturating_add(1_000_000);
                    }
                    Some(r)
                }
            }
        };
        self.say_leave_wait(t, crew, id, why.as_ref(), now);
        true
    }

    fn start_departure(
        &mut self,
        t: &Tree,
        b: &mut crate::bodies::Bodies,
        a: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
    ) -> R<bool> {
        let c = &b.runner.controller;
        let k = &self.carries[&a];
        let mut d = self.bound_crew(t, k).ok_or_else(blocked)?;
        if !self.judges
            || k.sides.len() + 2 != d.crew.len()
            || k.sides.iter().zip(&d.crew[2..]).any(|(s, m)| s.0 != m.body)
            || d.crew.iter().any(|m| {
                busy(a, m.body)
                    || b.asking(m.body)
                    || b.moving(m.body).is_some()
                    || c.carried(m.body)
                    || c.body(m.body).is_none_or(|v| v.linear != Vec3::ZERO)
            })
        {
            return Err(blocked());
        }
        let order = by_holders(t, a, &d.crew);
        let m = &order[0];
        let ground = k.ground;
        let front = stands_on(t, c, ground, m.body)?;
        let back = stands_on(t, c, ground, order[1].body)?;
        let mut trial = k.planning_copy();
        trial.set_down(
            t,
            now,
            ground,
            front,
            back,
            Some((m.intent, m.soul)),
            m.intent,
        )?;
        let feet = d
            .assignment
            .holds
            .iter()
            .map(|g| Ok((g.body, stands_on(t, c, ground, g.body)?)))
            .collect::<R<Vec<_>>>()?;
        d.stands = holders_stand(c, feet.iter());
        self.check_rest(t, &trial, &d, c, &b.slots, 0)?;
        // The ordinary set-down reuses this verdict. While a checker
        // works, retry only the leave, never a detached second order.
        let plan = k.planning_copy();
        let verdict = self.judge_landing(t, &plan, now, |p, tree| {
            p.set_down(
                tree,
                now,
                ground,
                front,
                back,
                Some((m.intent, m.soul)),
                m.intent,
            )
            .map(|_| ())
        })?;
        if !may_begin(verdict)? {
            return Ok(false);
        }
        let action = at_member(m, a, Verb::SetDown, BTreeMap::new());
        let result = self.act(
            t,
            &mut b.runner.controller,
            &mut b.slots,
            &b.town,
            &action,
            now,
        );
        if let Some(transfer) = self
            .carries
            .get(&a)
            .and_then(|k| k.hoist)
            .and_then(|h| h.transfer)
        {
            d.transfer = transfer;
            self.departures.lowering.insert(a, d);
        }
        result.map(|()| true)
    }
}

impl Engine {
    fn departure_matches(&self, t: &Tree, crew: Id, ask: &Act, load: Id) -> Option<()> {
        let parent = member_parent(t, crew)?;
        let target = ask.target?;
        let w = self.departures.waiting.get(&ask.id)?;
        if (target != parent && target != crew)
            || (w.crew, w.load) != (crew, load)
            || !self.kept_leaves.contains(&ask.id)
            || (ask.body, ask.soul) != (w.body, w.soul)
            || self.follower_join(t, ask.body, ask.soul)? != (crew, w.join)
            || !parked_leaves(t, target).ok()?.iter().any(|a| {
                (a.id, a.body, a.soul, a.target) == (ask.id, ask.body, ask.soul, ask.target)
            })
        {
            return None;
        }
        Some(())
    }

    // After release the walking corridor is gone. Use only the actual
    // loose material, on the same floor and under the original request.
    pub(in crate::engine) fn released_way(
        &self,
        t: &Tree,
        crew: Id,
        ask: &Act,
    ) -> Option<(Id, Vec<Way>)> {
        let (plan, _) = self.scope(t, member_parent(t, crew)?)?;
        let h = holds_on(t, crew)?;
        if h.phase != grips::RELEASED || h.of(ask.body).is_none() {
            return None;
        }
        self.departure_matches(t, crew, ask, h.load)?;
        let ground = t.node(t.handle(crew)?)?.parent()?;
        let part = t.node(t.handle(h.load)?)?;
        if part.parent() != Some(ground)
            || part.slot().is_some()
            || t.node(t.handle(plan)?)?.parent() != Some(ground)
        {
            return None;
        }
        let places = sim::ground::scene::slot_points(t, t.handle(plan)?, t.handle(ground)?).ok()?;
        let mut ways = places
            .into_iter()
            .map(|(_, p)| ([p, p], STEP_CLEAR_WORK))
            .collect();
        self.loose_ways(t, plan, ground, Some(h.load), &mut ways)?;
        Some((ground, ways))
    }

    // Only a level carry with a real, still parked leave and every
    // original hand accounted for may resume this wait. The next tick
    // must establish a fresh checked rest. A partway lift or descent
    // stays with world recovery and can never restart as a walking leg.
    pub(in crate::engine) fn restore_departure(
        &self,
        t: &Tree,
        c: &Controller,
        slots: &Slots,
        k: &mut Carry,
        here: (Vec3, Quat),
        now: Micros,
    ) -> Option<()> {
        let a = k.activity;
        let parent = member_parent(t, a)?;
        if ![parent, a].into_iter().any(|at| {
            parked_leaves(t, at).is_ok_and(|ls| {
                ls.iter()
                    .any(|ask| self.departure_matches(t, a, ask, k.board).is_some())
            })
        }) {
            return None;
        }
        let d = self.bound_crew(t, k)?;
        let reach = |body| slots.reach_of(body);
        self.held_as_lifted(t, c, reach, k, (&d.crew, &d.assignment), here, now)
    }

    /// The rest of [`Engine::restore_departure`], and #9719: carry `k`, found at a restart held level at `here`, by all
    /// of `crew` with the holds `h`, is held again as after its lift: its carriers' distance and places, the load where
    /// it is off their middle, and that as its last sample. A walk may then carry it on. None, and nothing of it is
    /// changed, when one of them does not hold it as they would there.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::engine) fn held_as_lifted(
        &self,
        t: &Tree,
        c: &Controller,
        reach: impl Fn(Id) -> i64,
        k: &mut Carry,
        (crew, h): (&[replica::activity::Member], &Holds),
        here: (Vec3, Quat),
        now: Micros,
    ) -> Option<()> {
        let a = k.activity;
        let carriers = self.contact_carriers(t, k.ground, a, h, reach);
        if carriers.len() != crew.len() {
            return None;
        }
        for (_, mut hand) in carriers {
            if !stands_to_hold(c, hand.body) {
                return None;
            }
            hand.feet = stands_on(t, c, k.ground, hand.body).ok()?;
            crate::assembly::out_of_reach(&[hand], here).ok()?;
        }
        let order = by_holders(t, a, crew);
        let [front, back, sides @ ..] = order.as_slice() else {
            return None;
        };
        let part = t.node(t.handle(k.board)?)?;
        let held = part.place()?;
        let load = *self.loads.for_kind(part.kind().as_str())?;
        let normal = for_ends(load, c, front.body, back.body)
            .ok()?
            .held_at(held.position, held.orientation)
            .ok()?;
        if normal.carried != k.load.carried {
            return None;
        }
        let f = stands_on(t, c, k.ground, front.body).ok()?;
        let b = stands_on(t, c, k.ground, back.body).ok()?;
        let side_places = sides
            .iter()
            .map(|s| {
                Some((
                    s.body,
                    Carry::place_of(f, b, stands_on(t, c, k.ground, s.body).ok()?),
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        let pose = Carry::pose_at(f, b, k.load.carried).ok()?;
        k.hold_at(pose, here).ok()?;
        k.span = apart(f, b);
        k.sides = side_places;
        k.track.push((now, here.0, here.1));
        Some(())
    }
}

#[test]
fn i9356_a_descent_whose_carrier_was_moved_is_judged_again_once_all_stand_still() {
    use sim::activity::carry::clear::Stands;
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let at = |n, x| Stands {
        body: id(n),
        feet: Vec3::new(x, 0, 0),
        radius: 250_000,
        height: 1_750_000,
    };
    let mut d = Descent {
        transfer: id(9),
        crew: Vec::new(),
        assignment: Holds {
            load: id(5),
            phase: grips::CARRY.to_owned(),
            since: 0,
            until: None,
            holds: Vec::new(),
        },
        stands: vec![at(1, 0), at(2, 2_000_000)],
    };
    let moved = vec![at(1, 40_000), at(2, 2_000_000)];
    // One carrier still moves: the record stays, and the exact comparison keeps the descent waiting.
    assert!(!d.settle(None));
    assert_eq!(d.stands[0].feet.x, 0);
    // A carrier gone from the list changes nothing either.
    assert!(!d.settle(Some(vec![at(2, 2_000_000)])));
    // All stand still, one 40 mm off: judged from there from now on, once.
    assert!(d.settle(Some(moved.clone())));
    assert_eq!(d.stands, moved);
    assert!(!d.settle(Some(moved)));
}

/// #9356: a carrier is moved while its crew's descent has begun, on a crew of two holding a board, through the
/// engine's own checks ([`Engine::check_rest`], [`Engine::settle_departures`]) and the mover's own step. While the
/// carrier is off where the descent began, the descent may not go on; while it still moves, nothing is judged anew;
/// once every carrier stands still, the descent is judged from where they stand, and may go on. Not a served run.
#[test]
fn i9356_a_carrier_moved_during_a_descent_holds_it_until_all_stand_still() {
    use super::turning::support_tests::{fixture, town};
    use replica::bodies::{Class, SkillShape, Want};
    use replica::pose::Mode;
    use sim::controller::Part as Control;
    let (mut e, tree, mut c, act) = fixture(None, 400_000);
    let a = act.target.unwrap();
    let town = town(&e, &tree, &act);
    let slots = Slots::new();
    let assignment = holds_on(&tree, a).expect("the crew's holds");
    let crew = e.activities.members(a).expect("its members").to_vec();
    // The set-down begins where the crew stands, as a leave's checked rest asks it.
    let t0: Micros = 6_020_000;
    let (front, back) = (Vec3::new(1_500_000, 0, 0), Vec3::new(-1_500_000, 0, 0));
    let k = e.carries.get_mut(&a).unwrap();
    let ground = k.ground;
    k.set_down(&tree, t0, ground, front, back, None, act.id)
        .unwrap();
    let transfer = k.hoist.unwrap().transfer.expect("the set-down's transfer");
    let stands = |c: &Controller| {
        let feet: Vec<(Id, Vec3)> = assignment
            .holds
            .iter()
            .map(|g| (g.body, c.body(g.body).unwrap().pose.position))
            .collect();
        holders_stand(c, feet.iter())
    };
    let began = stands(&c);
    e.departures.lowering.insert(
        a,
        Descent {
            transfer,
            crew,
            assignment: assignment.clone(),
            stands: began.clone(),
        },
    );
    let rest = |e: &Engine, c: &Controller| {
        e.check_rest(
            &tree,
            &e.carries[&a],
            &e.departures.lowering[&a],
            c,
            &slots,
            0,
        )
    };
    rest(&e, &c).expect("the descent goes on while its carriers stand where it began");

    // One carrier is moved 30 mm aside, by a step of the mover.
    let who = assignment.holds[0].body;
    let walk = SkillShape {
        name: Name::new("souls:walk").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let driver = c.claim(who, &walk).unwrap();
    let aside = Vec3::new(0, 0, 600_000);
    c.set(who, driver, Control::Velocity(aside, Mode::Surface))
        .unwrap();
    let _ = c.step(&town.surfaces, 50_000, t0 + 50_000);
    let moved = c.body(who).unwrap();
    assert_ne!(moved.pose.position, began[0].feet, "the carrier was moved");
    assert_ne!(moved.linear, Vec3::ZERO, "and still moves");
    // Off where the descent began: it may not go on, and it waits.
    assert_eq!(rest(&e, &c).unwrap_err().name, blocked().name);
    let held = e.carries.get_mut(&a).unwrap();
    assert!(!held.adjust_descent(t0 + 50_000, Err(blocked())));
    assert!(e.carries[&a].descent_waiting(), "the descent waits");
    // While the carrier still moves the record stays, and the descent stays held.
    e.settle_departures(&tree, &c);
    assert_eq!(e.departures.lowering[&a].stands, began);
    assert!(rest(&e, &c).is_err());
    // It stands still again: judged from where they stand, once, and the descent may go on from there.
    c.set(who, driver, Control::Velocity(Vec3::ZERO, Mode::Surface))
        .unwrap();
    for n in 2..8 {
        let _ = c.step(&town.surfaces, 50_000, t0 + n * 50_000);
    }
    assert_eq!(c.body(who).unwrap().linear, Vec3::ZERO, "it stands still");
    e.settle_departures(&tree, &c);
    let now = stands(&c);
    assert_ne!(now, began);
    assert_eq!(e.departures.lowering[&a].stands, now);
    rest(&e, &c).expect("judged from where the carriers stand now");
}

/// #9356: a crew's way back is kept for the leave it was made for, and has bounds that do not wait for the crew to
/// stand still. On the record itself: it goes when the crew's last waiting leave ends, given up or not, and stays
/// while another member of the crew still waits; a hold on the way gives it up, anything else does not; and it is
/// late by its count of walks, by its time, or by its distance, each alone.
#[test]
fn i9356_a_way_back_ends_with_its_leave_and_by_its_bounds() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let waits = |crew| Waiting {
        body: id(1),
        soul: id(2),
        join: id(3),
        crew,
        load: id(5),
        retry: 0,
        asked: Some(0),
        obstruction_said: false,
    };
    let back = |over| Return {
        part: id(5),
        front: Vec3::ZERO,
        back: Vec3::ZERO,
        face: Quat::IDENTITY,
        since: 1_000_000,
        leads: 0,
        going: None,
        seen: (Vec3::ZERO, 1_000_000),
        over,
    };
    let mut d = Departures::default();
    d.waiting.insert(id(8), waits(id(4)));
    d.waiting.insert(id(9), waits(id(4)));
    d.waiting.insert(id(10), waits(id(6)));
    d.returning.insert(id(4), back(true));
    d.returning.insert(id(6), back(false));
    // One of the crew's two leaves ends: the other still waits, and the record stays.
    d.forget(id(8));
    assert!(d.returning.contains_key(&id(4)));
    // The last one ends: the record goes though it was given up, and the other crew's stays.
    d.forget(id(9));
    assert!(!d.returning.contains_key(&id(4)));
    assert!(d.returning.contains_key(&id(6)));
    // A hold on the way gives it up; looking, turning or walking does not.
    assert!(matches!(d.back_said(id(6), Back::Looking), Back::Looking));
    assert!(matches!(d.back_said(id(6), Back::Turning), Back::Turning));
    assert!(!d.returning[&id(6)].over);
    assert!(matches!(d.back_said(id(6), Back::Hold), Back::Hold));
    assert!(d.returning[&id(6)].over);
    // A hold with no way back changes nothing.
    assert!(matches!(d.back_said(id(4), Back::Hold), Back::Hold));
    assert!(!d.returning.contains_key(&id(4)));
    // The bounds, each alone; the time and the count are read with no distance known, as while the crew walks.
    let r = back(false);
    assert!(!r.late(1_000_000 + BACK_LONGEST, None));
    // Under way while its front was seen a step on lately, and not after; why there is no walk goes with its leave.
    assert!(r.under_way(1_000_000 + BACK_STILL));
    assert!(!r.under_way(1_000_001 + BACK_STILL));
    assert_eq!(NoBack::Taken.said().name, replica::edit::BURIES);
    assert_eq!(
        NoBack::NoRest("carry.unbalanced").said().name,
        "carry.unbalanced"
    );
    assert!(r.late(1_000_001 + BACK_LONGEST, None));
    assert!(!r.late(1_000_000, Some(BACK_MOST)));
    assert!(r.late(1_000_000, Some(BACK_MOST + 1)));
    let led = Return {
        leads: BACK_LEADS,
        ..back(false)
    };
    assert!(led.late(1_000_000, None));
}

#[test]
fn i9356_a_late_bystander_during_a_slow_check_is_explained_once_per_request() {
    let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
    let mut d = Departures::default();
    let start = 3_000_000;
    for intent in [id(8), id(9)] {
        d.waiting.insert(
            intent,
            Waiting {
                body: id(1),
                soul: id(2),
                join: id(3),
                crew: id(4),
                load: id(5),
                retry: 0,
                asked: Some(start),
                obstruction_said: false,
            },
        );
    }
    let due = start + 10_000_000;
    let w = &d.waiting[&id(8)];
    assert!(!w.delayed_obstruction(due - 1, true, true));
    assert!(!w.delayed_obstruction(due, true, false));
    assert!(!w.delayed_obstruction(due, false, true));
    assert!(w.delayed_obstruction(due, true, true));
    d.obstruction_said(id(8));
    assert!(!d.waiting[&id(8)].delayed_obstruction(due + 50_000, true, true));
    assert!(d.waiting[&id(9)].delayed_obstruction(due + 50_000, true, true));
    d.forget(id(8));
    assert!(!d.waiting.contains_key(&id(8)));
}

/// #9356: a landing the checker refuses again and again while a leave waits. The verdict is supplied at its real
/// callback ([`Engine::probe_answered`]), about once a second for 30 s, on a crew of two holding a board. The crew
/// says why the leave waits once; nothing says the wait is over, and nothing is written again. Before, each new
/// verdict still out wrote "waits no more" and each refusal wrote the reason again.
#[test]
fn i9356_a_landing_refused_again_and_again_is_one_wait_said_once() {
    use super::turning::support_tests::fixture;
    let (mut e, mut tree, mut c, act) = fixture(Some(Vec3::new(0, 0, 4_000_000)), 400_000);
    e = e.with_judges(true);
    let a = act.target.unwrap();
    e.activities.next = tree.next();
    e.activities
        .start(
            &mut tree,
            &mut c,
            sim::activity::Ask {
                soul: act.soul,
                intent: act.id,
                at: 5_000_000,
            },
            a,
        )
        .unwrap();
    let carry = e.carries.remove(&a).unwrap();
    let id = act.id;
    let asked: Micros = 60_000_000;
    e.departures.waiting.insert(
        id,
        Waiting {
            body: act.body,
            soul: act.soul,
            join: act.id,
            crew: a,
            load: carry.board,
            retry: 0,
            asked: Some(asked),
            obstruction_said: false,
        },
    );
    let cut_off = || replica::edit::Unsafe {
        name: replica::edit::CUTS_OFF,
        soul: act.soul,
        node: carry.ground,
        at: Vec3::new(0, 0, 4_000_000),
        thing: None,
        slot: None,
        place_unknown: false,
    };
    let start = e.activities.stream.len();
    let (mut sent, mut refused) = (0, 0);
    let mut out: Option<(crate::assembly::Ready, Micros)> = None;
    for tick in 0..600 {
        let now = asked + tick * 50_000;
        if out.as_ref().is_some_and(|(_, at)| now >= *at) {
            let (request, _) = out.take().unwrap();
            e.probe_answered(&request, Some(Err(vec![cut_off()])), None, now);
            refused += 1;
        }
        let pending = e.probe_out(a);
        let tried = if pending || e.departures.waiting[&id].retry > now {
            None
        } else {
            Some(
                e.judge_landing(&tree, &carry, now, |p, live| {
                    p.release(live, now, carry.ground, None, "souls:way-back-held")
                        .map(|_| ())
                })
                .and_then(may_begin),
            )
        };
        if let Some(request) = e.assembled().0.pop() {
            out = Some((request, now + 100_000));
            sent += 1;
        }
        e.leave_wait_said(&mut tree, (a, a), id, (asked, now), (false, pending), tried);
    }
    let text = |v: Option<&replica::encode::Value>| match v {
        Some(replica::encode::Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
        _ => String::new(),
    };
    let said: Vec<(String, String)> = e.activities.stream[start..]
        .iter()
        .flat_map(|x| x.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:member-waiting")
        .map(|ev| (text(ev.fields.get(&2)), text(ev.fields.get(&3))))
        .collect();
    assert!(
        sent >= 20 && refused >= 20,
        "the landing was asked and refused about once a second: {sent} asked, {refused} refused"
    );
    assert_eq!(
        said,
        vec![("member.leave-held".to_owned(), blocked().detail)],
        "said once, and never taken back, in 30 s of refusals"
    );
    assert_eq!(
        e.activities.stream.len(),
        start + 1,
        "one entry on the crew for one wait"
    );
}
