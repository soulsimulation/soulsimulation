//! `part:raise` and `part:lower` (#5067): a crew of two tilts a lying part up about its foot until it stands, held, and
//! lays a standing one down again. The rule is `sim::activity::carry::raise` (the scripted build's `raise.ts`).
//!
//! - **Who does what.** The Soul who asks is the lifter; the other member is the footer. The lifter stands beside the
//!   part's top end (to raise) or beside its base (to lower), the footer beside the base on the other side; each must
//!   reach its hold there or the act is refused `part.grip-out-of-reach`, naming it, before anything is written.
//! - **A crew of more than two** (#9152): a part is raised by as many as its entry says (`state.raise_crew`), and by
//!   no more than it has grips and places for ([`Spec::places`]). One foots it: of the others, the one standing
//!   nearest the footer's place. The rest lift, the Soul who asks at its post's top, the next at the other post's top,
//!   a third on the asker's post at the grip nearest the part's middle; each has its own hold and its own line beside
//!   its post, and the world walks them all as the part turns. Every one of them is named in the part's holds on every
//!   tick, and any one out of reach of its hold turns the raise back, as with two.
//! - **The commit** is a take's (`Assembly::pivot`): the crew's node is set at the part's foot, turned as the part
//!   is, and the part rides its slot, so nothing moves. The intent is answered then.
//! - **The track.** The world walks the lifter beside the part at `raise::PACE`, over ground checked for its body
//!   before it starts, and the footer the step to its own place beside the base. Each tick the part is raised toward where the lifter has come ([`Raise::node`]), at most
//!   `raise::FOLLOW` and `raise::TURN` a tick: one motion sample of the crew's node, its position the foot (which never moves on the
//!   plan), its turn about the base line. A carrier who no longer reaches its hold turns a raise back: the lifter is
//!   walked back and the part laid down where it lay.
//! - **The end.** Standing, the part is put on the ground at its foot with its crew holding it (their node under it,
//!   `souls:held`): never free. That is a seating's commit, through the walkers' maps; refused there, the raise turns
//!   back. Lying, it is put where it lies and let go, as a carry sets its load down. A part that has not moved for
//!   [`STILL`] ticks goes on by itself, so a track always ends and its crew can leave.
//! - **Words.** `souls:carry-track` with `souls:raise` or `souls:lower` at the start (a raise turned back says
//!   `souls:lower` with why), `souls:raised` or `souls:lowered` at the end; `souls:carry-grips` in the phase
//!   `souls:raise` or `souls:lower`, then `souls:held` or `souls:released`.
//! - **A body in its arc** (#8500): before each sample the space the part turns through is judged by the sweep every
//!   held motion is judged by ([`carry_room::Sweep`]), against every body, its own crew's too. While one is in it the
//!   part does not move and its lifter stands with it. It is said ([`RAISE_WAITS`] why [`ARC_BLOCKED`], naming the body),
//!   and said again as it goes on. Still blocked after [`WAIT`] ticks, a raise turns back; a lowering stops held where
//!   it is, as a part given up over a body does (below): its crew asks `part:lower` again, refused while somebody would
//!   stop it at once, or `part:raise`, which stands it up again. A joined build asks both by itself: first the
//!   lowering, and while that is refused the raise, [`AGAIN`] times at most (#9242). A member's leave is kept meanwhile, never refused.
//!   A body in a place whose point is not known (#9097) is in nobody's way.
//! - **A raise given up** ([`RAISE_GIVEN_UP`], #9144): its ticks failed [`WAIT`] times in a row. It is said, and the
//!   part is lowered from where it is, as a restart lowers it: by itself, toward where it lay, said `souls:lower` why
//!   the raise was given up, then `souls:lowered` and let go. Where a body (not of its crew) stands on the ground it
//!   would lie on, it is not lowered: it stops held where it leans ([`RAISE_HELD`] why [`LOWER_BLOCKED`], naming that
//!   body), and its crew's next `part:lower` lays it down once the ground is clear, or is refused naming who is still
//!   there. A lowering whose own ticks fail stops held the same way. Its holds are let go only once it lies.
//! - **A restart part way.** A raise is not stored. A world started again finds a part riding its crew's slot unturned
//!   at its foot, the node turned off the upright ([`Raise::resume`]), and lowers it from where it is on the same
//!   track, by itself, until it lies; then it is put down and let go. It is never left leaning. A part at its foot
//!   upright (a raise on its last tick) is lowered the same way, toward its own front. A part carried standing (its
//!   crew's node at carrying height, not at the foot) is set down standing, as a carry's is.

use super::Refusal;
use crate::assembly::Stated;
use replica::effects::{Actor, Cause};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{plain, show};
use sim::activity::carry::Carry;
use sim::activity::carry::grips::{self, HAND_HALF, Hold, Holds};
use sim::activity::carry::raise::{PACE, Place, Raise, Spec};
use sim::controller::{Controller, Track};
use sim::ground::scene::xform_to;
use sim::slots::Slots;

use super::{
    Act, Engine, R, Verb, apart, body_room, carry_room, class_radius, face_holds, hands_free,
    param_id, param_point, refusal, regrip, stands, way_is_ground,
};
use crate::assembly::{Carrier, Ready, Step, out_of_reach};

/// #9142: where each of a crew that raises the lying part `part` starts, in `crew`'s order: the first lifts and asks,
/// the second foots it, the others lift at the places [`Spec::places`] gives as many (#9152).
pub(super) fn crew_places(
    geo: &Raise,
    grips: &[grips::Grip],
    part: Id,
    crew: &[(Id, replica::kinds::sizes::Size)],
) -> R<Vec<Vec3>> {
    let mut heights: Vec<i64> = grips.iter().map(|g| g.at.y).collect();
    heights.sort();
    let places = geo
        .spec
        .places(crew.len().saturating_sub(1), &heights)
        .ok_or_else(|| {
            refusal(
                "raise.crew-no-places",
                format!(
                    "{} takes {} to raise, and has no places for as many",
                    show(part),
                    crew.len()
                ),
            )
        })?;
    let mut places = places.into_iter();
    Ok(crew
        .iter()
        .enumerate()
        .filter_map(|(i, &(_, size))| match i {
            1 => Some(geo.footer_for(size)),
            _ => Some(geo.place_at(places.next()?, geo.spec.height, size)),
        })
        .collect())
}

/// Whether a body of class `size` standing at `place` beside the standing part reaches its post from there (#9152): how
/// far out its class stands and the step along, within a grip's reach.
fn files_reach(size: replica::kinds::sizes::Size, place: Place) -> bool {
    let (out, along) = (Raise::side_for(size), place.standing);
    let squared = i128::from(out).pow(2) + i128::from(along).pow(2);
    squared <= i128::from(sim::activity::carry::GRIP_REACH).pow(2)
}

/// #9142: who of `crew` stands where as the standing part `part`, its foot at `at` and turned `rot`, is laid down toward
/// `toward`: the one who asks first, the footer second, then the other lifters, each by its number in `crew` with its
/// point. Those are the places [`Engine::raise_act`] reads them at. Of all the ways to share them out it is the one with
/// the least to walk, and who holds the part already (`true`) is the last to give up where it stands. Of two with as
/// little it is the one where nobody goes far: in the other, one of a row would go past the next to the place beyond.
pub(super) fn down_stations(
    (spec, grips): (Spec, &[grips::Grip]),
    (part, at, rot): (Id, Vec3, Quat),
    toward: [i64; 2],
    crew: &[(replica::kinds::sizes::Size, Vec3, bool)],
) -> R<Vec<(usize, Vec3)>> {
    let mut heights: Vec<i64> = grips.iter().map(|g| g.at.y).collect();
    heights.sort();
    let places = spec.places(crew.len().saturating_sub(1), &heights);
    let places = places.ok_or_else(|| {
        refusal(
            "raise.crew-no-places",
            format!(
                "{} is laid down by {}, and has no places for as many",
                show(part),
                crew.len()
            ),
        )
    })?;
    let x = rot
        .rotate(Vec3::new(M, 0, 0))
        .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
    // The lead on the side the first of them stands on, then on the other.
    let first = crew.first().map_or(1, |(_, feet, _)| {
        let (dx, dz) = (i128::from(feet.x - at.x), i128::from(feet.z - at.z));
        match dx * i128::from(x.x) + dz * i128::from(x.z) < 0 {
            true => -1,
            false => 1,
        }
    });
    let mut best = None;
    for side in [first, -first] {
        let lead = Vec3::new(at.x + side * x.x, at.y, at.z + side * x.z);
        let geo = Raise::down(spec, at, rot, Some(toward), lead)?;
        // How far number `k` has to go for the `i`th of the places, and where that is for a body of its size.
        let goes = |i: usize, k: usize| {
            let (size, feet, holds) = crew[k];
            let to = match i {
                1 => {
                    let to = geo.footer_for(size);
                    // One too wide for the base line would stand where a lifter behind it does.
                    let on_line = geo.along_of(to).abs() <= 1_000;
                    if Raise::side_for(size) > sim::activity::carry::GRIP_REACH
                        || places.len() > 1 && !on_line
                    {
                        return None;
                    }
                    to
                }
                _ => {
                    let place = places[i.saturating_sub(1)];
                    if !files_reach(size, place) {
                        return None;
                    }
                    geo.place_at(place, 0, size)
                }
            };
            let to = Vec3::new(to.x, feet.y, to.z);
            Some((
                apart(feet, to).saturating_mul(if holds { 4 } else { 1 }),
                to,
            ))
        };
        share_out(crew.len(), &goes, (&mut Vec::new(), 0, 0), &mut best);
    }
    best.map(|(.., places)| places).ok_or_else(|| {
        refusal(
            "part.grip-out-of-reach",
            format!(
                "not all of the {} reach {} from beside it. Next, have another worker take a place.",
                crew.len(),
                show(part)
            ),
        )
    })
}

/// The best way found to share places out: how far everybody goes for it, how far one of them at most, and who goes where.
type Shared = Option<(i64, i64, Vec<(usize, Vec3)>)>;

/// Two ways to share places out are as short as each other when they differ by no more, µm: people never stand just so.
const AS_SHORT: i64 = 200_000;

/// Every way to give the places after those `taken` (`far` to go for them, `most` for one of them) to others of the `n`,
/// the nearest kept in `best`, the first of two as near.
fn share_out(
    n: usize,
    goes: &dyn Fn(usize, usize) -> Option<(i64, Vec3)>,
    (taken, far, most): (&mut Vec<(usize, Vec3)>, i64, i64),
    best: &mut Shared,
) {
    let least = best.as_ref().map(|b| (b.0, b.1));
    if least.is_some_and(|(least, _)| far > least.saturating_add(AS_SHORT)) {
        return;
    }
    if taken.len() == n {
        let nearer = least.is_none_or(|(least, one)| {
            let shorter = |a: i64, b: i64| a.saturating_add(AS_SHORT) < b;
            shorter(far, least) || shorter(most, one) || far < least && most <= one
        });
        if nearer {
            *best = Some((far, most, taken.clone()));
        }
        return;
    }
    for k in 0..n {
        if taken.iter().any(|(who, _)| *who == k) {
            continue;
        }
        if let Some((more, to)) = goes(taken.len(), k) {
            taken.push((k, to));
            let gone = (&mut *taken, far.saturating_add(more), most.max(more));
            share_out(n, goes, gone, best);
            taken.pop();
        }
    }
}

/// Check both sides before asking either worker to walk or taking the part.
pub(super) fn check_sides(crew: &[(Id, replica::kinds::sizes::Size)]) -> R<()> {
    for &(body, size) in crew {
        if Raise::side_for(size) > sim::activity::carry::GRIP_REACH {
            return Err(refusal(
                "part.grip-out-of-reach",
                format!(
                    "{} cannot reach from beside the post. Next, have another worker take this place.",
                    show(body)
                ),
            ));
        }
    }
    Ok(())
}

/// The grips' phase while a part is raised, and while it is lowered.
pub const RAISE: &str = "souls:raise";
pub const LOWER: &str = "souls:lower";
/// A raise whose end could not be committed for the world's seat wait (FOR-FABLE 15): it stops held where it stands,
/// its crew holding it (`souls:carry-track` in this phase, why [`BUSY_WORD`]); the Soul who asked is refused
/// [`MAP_BUSY`] and may ask again.
pub const RAISE_HELD: &str = "souls:raise-held";
pub const MAP_BUSY: &str = "raise.map-busy";
/// R107: a raise given up because its ticks failed in a row: said on the crew (`souls:carry-track` in this phase, why
/// [`TICKS_FAILED`]) before its holds are let go, the part where its last sample had it.
pub const RAISE_GIVEN_UP: &str = "souls:raise-given-up";
const TICKS_FAILED: &str = "souls:raise-ticks-failed";
/// #9144: why a part given up stops held where it leans: a body stands where it would lie (named in field 7), or its
/// lowering's own ticks fail too.
pub const LOWER_BLOCKED: &str = "souls:lower-blocked";
/// #9144: a lowering asked of a part given up that a body still stands under; and a raise asked of one (it is only
/// laid down).
pub const LOWER_BLOCKED_REFUSAL: &str = "raise.lower-blocked";
pub const GIVEN_UP_REFUSAL: &str = "raise.given-up";
const BUSY_WORD: &str = "souls:map-busy";
/// #8500: a part that waits on its way for a body in its arc (`souls:carry-track` in this phase, why [`ARC_BLOCKED`],
/// the body in field 7). As it goes on, its own phase is said again, why [`ARC_CLEAR`].
pub const RAISE_WAITS: &str = "souls:raise-waits";
pub const ARC_BLOCKED: &str = "souls:arc-blocked";
const ARC_CLEAR: &str = "souls:arc-clear";
/// #8500: what a crew that asks again, and a build, are told while its part waits.
pub const ARC_BLOCKED_REFUSAL: &str = "raise.arc-blocked";
/// How many ticks a body is in the arc before it is said: one that only passes, or a carrier the world is walking to
/// its place, is waited for without a word.
const SAID_AFTER: u32 = 20;
/// How near its end the lifter's walk has to come for the part to finish its turn, µm.
const NEAR: i64 = 60_000;
/// How many ticks a part may stay still on its way before it goes on without its lifter, for good.
const STILL: u32 = 100;
/// How many ticks a commit (the take's, or a part stood up) may be out before the world stops waiting for it: a take
/// is given up, a part stood up is laid down again. A track always ends, so its crew can always leave. The commit is
/// prepared off the clock thread, so the wait is counted from where the clock has got to when it starts (#8305,
/// [`Engine::opened`]): on time, these ticks; in a world catching up, these ticks and the world time it was behind
/// by, so the work has had the same time on the machine's clock either way. See [`Out`].
const WAIT: u32 = 200;

/// How often a build stands a part up again that a body stopped on its way down, in one raise (#9242).
const AGAIN: u32 = 3;
/// A wait for a commit that is out with the checker's thread (#8305), counted a tick at a time.
#[derive(Default)]
struct Out {
    /// For how many ticks in a row the commit has been out.
    ticks: u32,
    /// How far behind its clock the world was at the wait's first tick, µs of world time; none on time.
    owed: Micros,
    /// Once [`WAIT`] ticks have passed: the tick start from which the wait is over, that tick's and what was owed.
    over_at: Option<Micros>,
}

impl Out {
    /// The commit is back, or nothing is out: the next wait starts anew.
    fn clear(&mut self) {
        self.ticks = 0;
    }

    /// One more tick, starting at `now`, with the commit out; whether the wait is over. At the wait's first tick
    /// `clock` is asked where the clock has got to ([`Engine::opened`]): the wait is over after [`WAIT`] ticks, as on
    /// time, and never before a tick that starts that long past where the clock stood then.
    fn tick(&mut self, now: Micros, clock: impl FnOnce() -> Micros) -> bool {
        if self.ticks == 0 {
            self.owed = clock().saturating_sub(now).max(0);
            self.over_at = None;
        }
        self.ticks = self.ticks.saturating_add(1);
        self.ticks > WAIT && now >= *self.over_at.get_or_insert(now.saturating_add(self.owed))
    }
}

/// How near a free slot's place a part's foot must be to be raised into it, µm, and how near its turn, as the
/// thousandths of the cosine between them (15 degrees: 966).
const INTO_NEAR: i64 = 150_000;
const INTO_COS: i128 = 966;
/// µm in a metre.
const M: i64 = 1_000_000;

/// A hand contact pair along a part being raised, either side of `p`, clamped to its ends; all distances in µm.
pub fn contact_pair(p: Vec3, height: i64) -> [Vec3; 2] {
    [
        Vec3::new(p.x, (p.y - HAND_HALF).max(0), p.z),
        Vec3::new(p.x, (p.y + HAND_HALF).min(height), p.z),
    ]
}

/// The last part of a raise (#7757): its holders' hands slide along the part to where a standing part is held, while
/// it stays supported; it is held only once they are there.
pub(super) struct Finishing {
    from: Holds,
    start: Option<Micros>,
    /// The contacts it last wrote on its crew's node: while the node has others, it is not its own any more.
    last: Holds,
    /// For how many ticks in a row a holder has been out of reach of the next contacts.
    stalled: u32,
    /// When it last waited on a holder out of reach: the slide's clock stands still while it waits, so it goes on
    /// from where it stopped, never jumping ahead by the time it waited.
    paused: Option<Micros>,
}

impl Finishing {
    fn new(from: Holds, start: Option<Micros>) -> Finishing {
        Finishing {
            last: from.clone(),
            from,
            start,
            stalled: 0,
            paused: None,
        }
    }
}

/// How many ticks a finishing hold waits for a holder out of reach of its next contacts before it holds where its
/// contacts last were (#7757): a stalled finish always ends, held, never sliding on unchecked.
const FINISH_STALL: u32 = 100;

/// What a finishing hold does this tick (#7757).
#[derive(Debug, PartialEq)]
enum FinishStep {
    /// Not its own any more: another act wrote its crew's contacts (a lower, a put, a leave), or no holder is left.
    /// Dropped; nothing is written.
    Drop,
    /// The contacts to write, checked in reach; `true` when they are the standing hold's.
    Write(Holds, bool),
    /// A holder is out of reach of the next contacts: nothing is written; the reason is said on the first tick.
    Wait(Refusal, bool),
    /// It waited [`FINISH_STALL`] ticks: held ([`grips::HELD`]) at the contacts it last wrote, with why.
    Hold(Holds, Refusal),
}

/// This tick's step of finishing hold `motion` at `now`: `current` is its crew's contacts on the node, `members` its
/// crew's bodies now, `half` the part's half size, `reach` whether a hold's hands are in its holder's reach.
fn finish_step(
    motion: &mut Finishing,
    current: Option<&Holds>,
    members: &[Id],
    half: Vec3,
    reach: &dyn Fn(&Hold) -> R<()>,
    now: Micros,
) -> FinishStep {
    match current {
        Some(c) if *c == motion.last => {}
        // A leaver's hold dropped (`drop_grip`): the rest are still its own, and slide on.
        Some(c) if dropped_from(&motion.last, c) => {
            motion
                .from
                .holds
                .retain(|h| c.holds.iter().any(|x| x.body == h.body));
            motion.last = c.clone();
        }
        _ => return FinishStep::Drop,
    }
    motion.from.holds.retain(|h| members.contains(&h.body));
    if motion.from.holds.is_empty() {
        return FinishStep::Drop;
    }
    let mut start = *motion.start.get_or_insert(now);
    if let Some(at) = motion.paused.take() {
        start += now.saturating_sub(at);
        motion.start = Some(start);
    }
    let elapsed = now.saturating_sub(start);
    let mut next = settled_contacts(&motion.from, half, elapsed);
    next.until = Some(start + CONTACT_SETTLE);
    if let Err(r) = next.holds.iter().try_for_each(reach) {
        motion.stalled += 1;
        motion.paused = Some(now);
        if motion.stalled > FINISH_STALL {
            let mut held = motion.last.clone();
            held.holds.retain(|h| members.contains(&h.body));
            held.phase = grips::HELD.to_owned();
            held.since = now;
            held.until = None;
            return FinishStep::Hold(held, r);
        }
        return FinishStep::Wait(r, motion.stalled == 1);
    }
    motion.stalled = 0;
    FinishStep::Write(next, elapsed >= CONTACT_SETTLE)
}
const CONTACT_SETTLE: Micros = 1_000_000;

/// Whether `now` is `last` with only some holders' holds gone (a leave, `drop_grip`, which says them again from its
/// own time): the same load and phase, each hold left as it was.
fn dropped_from(last: &Holds, now: &Holds) -> bool {
    now.load == last.load
        && now.phase == last.phase
        && now.holds.len() < last.holds.len()
        && now.holds.iter().all(|h| last.holds.contains(h))
}

fn settled_contacts(from: &Holds, half: Vec3, elapsed: Micros) -> Holds {
    let mut next = from.clone();
    let to = grips::standing(&from.holds, half);
    let k = elapsed.clamp(0, CONTACT_SETTLE);
    for (hold, target) in next.holds.iter_mut().zip(to) {
        for (p, q) in hold.hands.iter_mut().zip(target.hands) {
            let blend = |a: i64, b: i64| {
                a + ((i128::from(b - a) * i128::from(k)) / i128::from(CONTACT_SETTLE)) as i64
            };
            *p = Vec3::new(blend(p.x, q.x), blend(p.y, q.y), blend(p.z, q.z));
        }
    }
    next
}

/// Check the whole approach before installing either track. A carrier with
/// no ground to step onto must reach the moving grips from where it stands.
/// The slot can also turn, even when its foot does not move.
fn slide_reaches(
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    steps: &[bool],
) -> R<bool> {
    let ticks = crate::assembly::SET_IN_LEAST / sim::activity::carry::HOIST_TICK;
    for k in 0..=ticks {
        let pose = sim::activity::carry::between(from, to, (0, ticks), k)?;
        for (&carrier, &walk) in carriers.iter().zip(steps) {
            // In the walker's frame the horizontal translation cancels.
            let at = if walk {
                Vec3::new(from.0.x, pose.0.y, from.0.z)
            } else {
                pose.0
            };
            if out_of_reach(&[carrier], (at, pose.1)).is_err() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// A part on its way up or down.
pub struct Raising {
    geo: Raise,
    part: Id,
    ground: Id,
    lifter: Id,
    footer: Id,
    /// Toward standing; else toward lying.
    up: bool,
    /// How far the part is raised: where its lifter is taken to be, µm from the base line ([`Raise::node`]).
    r: i64,
    /// The intent and the Soul that asked.
    by: (Id, Id),
    /// The crew's standing reach, µm.
    reach: i64,
    /// The node's writer, once the take is committed.
    carry: Option<Carry>,
    /// Whether the world has started the lifter's walk this way.
    walking: bool,
    /// Whether its end's commit is out, for how many ticks it has not moved, whether it goes on without its lifter,
    /// and for how many ticks it has waited for a commit.
    settling: bool,
    still: u32,
    driven: bool,
    waited: Out,
    /// For how many ticks in a row its tick could not be written: at [`WAIT`] it is given up (review of #5264), so a
    /// failing write never keeps its crew for ever.
    failed: u32,
    /// When its track began.
    since: Micros,
    /// The grip the lifter is said to hold: the kind's highest, its name and its point (the foot when it names none).
    grip: (String, Vec3),
    /// The bay and the slot it is raised into, and the slot's pose on the ground (#5067): stood up, it slides there
    /// and is seated in it, held. None: stood on the ground at its foot.
    into: Option<(Id, u64, (Vec3, Quat))>,
    /// Its slide into its slot once it stands: from, to, and its track's times.
    #[allow(clippy::type_complexity)]
    slide: Option<((Vec3, Quat), (Vec3, Quat), Micros, Micros)>,
    /// Stopped held, its end not committed in the world's seat wait (FOR-FABLE 15): it waits for its crew to ask again.
    parked: bool,
    /// #9144: given up (its ticks failed): it is only laid down from here, never raised.
    given_up: bool,
    /// #9242: how often its build stood it up again from where a body stopped it on its way down.
    again: u32,
    /// #8500: the body in its arc, while it waits for it.
    blocked: Option<Blocked>,
    /// #9152: the lead lifter's place, and each further lifter of a crew of more than two, in the order of
    /// [`Spec::places`].
    lead: Place,
    more: Vec<Lifter>,
}

/// #9152: a lifter beside the lead of a crew of more than two: its body, its place, and the grip it is said to hold
/// (the entry's grip nearest where it starts: its name and its point).
#[derive(Clone, Debug)]
struct Lifter {
    body: Id,
    place: Place,
    grip: (String, Vec3),
}

/// #8500: the body a part waits for, for how many ticks in a row it has waited, whether that body has been said.
#[derive(Clone, Copy)]
struct Blocked {
    body: Id,
    ticks: u32,
    said: bool,
    /// One of the crew, sent out of the arc.
    sent: bool,
}

/// #8500: the first body a part of `spec`, riding its crew's node unturned at its foot, would meet as that node goes
/// from `from` to `to` on `ground`, each body where it stands now: the sweep a carry's every step is judged by, of the
/// box the raise turns (its own entry's, so it is the same after a restart, when the crew's carry has no load yet). A
/// body in a place whose point is not known (`places_at`, #9097) is left out, as every room check leaves it out: one
/// such body never stops every raise in the world. `but` is left out too.
fn body_in_arc(
    tree: &Tree,
    c: &Controller,
    ground: Id,
    spec: &sim::activity::carry::raise::Spec,
    [from, to]: [(Vec3, Quat); 2],
    places_at: &carry_room::PlacesAt,
    but: &[Id],
) -> R<Option<Id>> {
    let load = sim::activity::carry::Load {
        half: Vec3::new(spec.half_width, spec.height / 2, spec.half_thick),
        middle: Vec3::new(0, spec.height / 2, 0),
        ..sim::activity::carry::Load::board()
    };
    let sweep = carry_room::Sweep::new(&load, (Vec3::ZERO, Quat::IDENTITY), [from, to])
        .ok_or_else(|| refusal("carry-pose", "the part's turn cannot be read"))?;
    let still = |b: Id| Some([*c.body(b)?; 2]);
    Ok(c.ids().find(|&id| {
        !but.contains(&id)
            && !carry_room::place_unknown(c, places_at, id)
            && !carry_room::body_path(tree, ground, c, &still, id, Some(places_at))
                .is_some_and(|path| sweep.clear(path))
    }))
}

/// A raise into a slot turned back after (or on) its slide (review of #5268): its geometry taken again from where the
/// part has slid to, standing there, laid down toward where it lay, the lifter on its own side: so the lowering starts
/// where the part is, with no step back across the slide.
fn unslide(ra: &mut Raising, now: Micros) {
    if let Some(g) = unslid(ra, now) {
        ra.geo = g;
        ra.r = 0;
    }
    ra.slide = None;
}

/// The geometry [`unslide`] gives a raise at `now`; none when it has not slid.
fn unslid(ra: &Raising, now: Micros) -> Option<Raise> {
    let (from, to, t0, t1) = ra.slide?;
    let (p, q) = sim::activity::carry::between(from, to, (t0, t1), now.min(t1)).ok()?;
    let base = ra.geo.lifter_at(0);
    let lifter = Vec3::new(
        base.x + p.x - ra.geo.foot.x,
        base.y,
        base.z + p.z - ra.geo.foot.z,
    );
    Raise::down(ra.geo.spec, p, q, Some(ra.geo.along), lifter)
        .inspect_err(|e| eprintln!("worldd: a slid raise's way down was not found: {e}"))
        .ok()
}

/// #9144: a body, not of the crew, standing on the part's ground where the part would lie once lowered (within its
/// lying outline on the plan, widened by the body's own radius): a part given up is not laid down onto it.
fn in_the_way(c: &Controller, ra: &Raising) -> Option<Id> {
    let (foot, lie) = ra.geo.node(ra.geo.spec.height).ok()?;
    let along = lie.rotate(Vec3::new(0, M, 0)).ok()?;
    let across = lie.rotate(Vec3::new(M, 0, 0)).ok()?;
    let on = |v: Vec3, d: (i64, i64)| {
        (i128::from(v.x) * i128::from(d.0) + i128::from(v.z) * i128::from(d.1)) / i128::from(M)
    };
    c.ids().filter(|b| !ra.bodies().contains(b)).find(|b| {
        let Ok((g, at)) = stands(c, *b) else {
            return false;
        };
        let d = (at.x - foot.x, at.z - foot.z);
        let r = i128::from(class_radius(c, *b)) * 1000;
        let (l, w) = (on(along, d), on(across, d));
        g == ra.ground
            && l >= -r
            && l <= i128::from(ra.geo.spec.height) + r
            && w.abs() <= i128::from(ra.geo.spec.half_width) + r
    })
}

/// #9144: the refusal of a lowering asked of a part stopped held that `body` still stands under, `body` stated as what
/// is in the way (#9563), or the closed container (of `closed`) it is in.
fn lower_blocked(
    tree: &Tree,
    closed: &std::collections::BTreeSet<String>,
    (ra, activity): (&Raising, Id),
    body: Id,
) -> Stated {
    crate::assembly::in_the_way(LOWER_BLOCKED_REFUSAL, tree, closed, body, |who| {
        format!(
            "{} is held where it is: laid down, it would come down on {who}; next: {who} moves clear, then part lower {} {}",
            show(ra.part),
            show(activity),
            show(ra.part)
        )
    })
}

impl Raising {
    fn goal(&self) -> i64 {
        if self.up { 0 } else { self.geo.spec.height }
    }

    /// Its crew's bodies: the lead lifter, the footer, then each further lifter (#9152).
    fn bodies(&self) -> Vec<Id> {
        [self.lifter, self.footer]
            .into_iter()
            .chain(self.more.iter().map(|l| l.body))
            .collect()
    }

    /// Where each of its crew holds the part now, in the part's own frame, in the order of [`Raising::bodies`]: the
    /// lead's post where it holds it, the footer's near the foot, each further lifter's at its own place (#9152).
    fn hold_points(&self) -> R<Vec<Vec3>> {
        let own = self.geo.holds(self.r)?;
        let mut all = vec![self.geo.hold_at(self.lead, self.r)?, own[1]];
        for l in &self.more {
            all.push(self.geo.hold_at(l.place, self.r)?);
        }
        Ok(all)
    }

    /// Its crew where they stand (`feet`, in the order of [`Raising::bodies`]), each with its hold now.
    fn carriers(&self, feet: &[Vec3]) -> R<Vec<Carrier>> {
        let height = self.geo.spec.height;
        Ok(self
            .bodies()
            .into_iter()
            .zip(self.hold_points()?)
            .zip(feet)
            .map(|((body, at), feet)| Carrier {
                hands: Some(contact_pair(at, height)),
                body,
                feet: *feet,
                more: 0,
                reach: self.reach,
                grip: at,
            })
            .collect())
    }

    /// Where each of its crew stands on its ground, in the order of [`Raising::bodies`]; none when one of them stands
    /// on another ground or nowhere.
    fn feet(&self, c: &Controller) -> Option<Vec<Vec3>> {
        self.bodies()
            .into_iter()
            .map(|b| {
                stands(c, b)
                    .ok()
                    .filter(|(g, _)| *g == self.ground)
                    .map(|(_, p)| p)
            })
            .collect()
    }

    /// Where each of its crew stands to hold the part as it is now, in the order of [`Raising::bodies`]: each
    /// lifter beside its post where its place has it, the footer beside the base (#9152).
    fn stations(&self, c: &Controller) -> Vec<Vec3> {
        let class = |b: Id| super::body_class(c, b);
        let mut all = vec![
            self.geo.place_at(self.lead, self.r, class(self.lifter)),
            self.geo.footer_for(class(self.footer)),
        ];
        for l in &self.more {
            all.push(self.geo.place_at(l.place, self.r, class(l.body)));
        }
        all
    }

    /// Each of its crew reaches its hold from where it stands (`feet`), the crew's node at `node`; else refused
    /// `part.grip-out-of-reach`, naming the first that does not, how far it is from its hold, and where it stands to
    /// reach it (#9152: a crew of more than two reads its stations here).
    fn reaches(&self, c: &Controller, feet: &[Vec3], node: (Vec3, Quat)) -> R<()> {
        let stations = self.stations(c);
        for (k, station) in self.carriers(feet)?.iter().zip(stations) {
            if let Err(e) = out_of_reach(std::slice::from_ref(k), node) {
                return Err(refusal(
                    e.name,
                    format!(
                        "{}; next: {} stands at ({}, {}) mm beside {}, then the crew asks again",
                        e.detail,
                        show(k.body),
                        station.x / 1000,
                        station.z / 1000,
                        show(self.part)
                    ),
                ));
            }
        }
        Ok(())
    }

    /// Two of the crew on one side of the part stand in the order their places have them along it (#9152): each walks
    /// its own line beside its post, and one behind another's place would have to walk through it. Else refused
    /// `raise.crew-out-of-order`, naming the one to move and where it stands. `feet` in the order of
    /// [`Raising::bodies`].
    fn check_order(&self, c: &Controller, feet: &[Vec3]) -> R<()> {
        let h = self.geo.spec.height;
        // Each one's side and how far along the part its place is now: the footer's on the base line.
        let mut places = vec![
            (self.lead.lead_side, self.lead.along(self.r, h)),
            (false, 0),
        ];
        places.extend(
            self.more
                .iter()
                .map(|l| (l.place.lead_side, l.place.along(self.r, h))),
        );
        let bodies = self.bodies();
        let stations = self.stations(c);
        for i in 0..places.len() {
            for j in 0..places.len() {
                if i == j || places[i].0 != places[j].0 || places[i].1 <= places[j].1 {
                    continue;
                }
                // `i`'s place is further along than `j`'s: so must it stand.
                if self.geo.along_of(feet[i]) <= self.geo.along_of(feet[j]) {
                    return Err(refusal(
                        "raise.crew-out-of-order",
                        format!(
                            "{} stands behind {} beside {}, and its place is ahead of it; next: {} stands at ({}, \
                             {}) mm, then the crew asks again",
                            show(bodies[i]),
                            show(bodies[j]),
                            show(self.part),
                            show(bodies[i]),
                            stations[i].x / 1000,
                            stations[i].z / 1000
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// A lifter that ends a file's step from the base line reaches its post from there (#9152): how far out its class
    /// stands and the step along, within a grip's reach; else refused `part.grip-out-of-reach`, naming it.
    fn check_files(&self, c: &Controller) -> R<()> {
        let places = std::iter::once((self.lifter, self.lead))
            .chain(self.more.iter().map(|l| (l.body, l.place)));
        for (body, place) in places {
            if !files_reach(super::body_class(c, body), place) {
                return Err(refusal(
                    "part.grip-out-of-reach",
                    format!(
                        "{} cannot reach its post from its place behind another of the crew. Next, have another \
                         worker take this place.",
                        show(body)
                    ),
                ));
            }
        }
        Ok(())
    }
}

impl Raising {
    /// Its carriers, each with the hands its hold of the part takes (#8800).
    fn hands(&self) -> Vec<(Id, usize)> {
        self.bodies().into_iter().map(|b| (b, 2)).collect()
    }
}

impl Engine {
    /// The part crew `activity` raises or lowers, and the hands that takes of each carrier (#8800).
    pub(super) fn raise_hands(&self, activity: Id) -> Option<(Id, Vec<(Id, usize)>)> {
        self.raising.get(&activity).map(|ra| (ra.part, ra.hands()))
    }

    /// The act `part:raise` (parameter 1 the part, lying on the crew's ground) or `part:lower` (the part the crew
    /// holds standing, or parameter 1; parameter 3 a direction on the plan to lay it toward, its own front when none),
    /// on `tree`. See the module's notes.
    pub(super) fn raise_act(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        slots: &Slots,
        town: &sim::walk::town::Town,
        a: &Act,
        now: Micros,
    ) -> R<()> {
        let up = a.verb == Verb::Raise;
        let activity = a
            .target
            .ok_or_else(|| refusal("part-needs-a-crew", "a target node"))?;
        if self.raising.get(&activity).is_some_and(|ra| ra.parked) {
            return self.raise_again(tree, c, a, activity, up, now);
        }
        // #8500: it waits for a body: its crew is told which.
        if let Some(s) = self.raise_waits_for(tree, activity) {
            return Err(s.refusal);
        }
        if self.carries.contains_key(&activity) || self.raising.contains_key(&activity) {
            return Err(refusal("part.held", show(activity)));
        }
        let members: Vec<Id> = self
            .activities
            .members(activity)
            .ok_or_else(|| refusal("activity-missing", show(activity)))?
            .iter()
            .map(|m| m.body)
            .collect();
        if !members.contains(&a.body) {
            return Err(refusal("not-a-member", show(a.body)));
        }
        let held = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        // A lowering with no part named lowers the one its crew holds: the standing part its node is under, else the one
        // in its slot.
        let holds = || {
            let under = held.filter(|p| {
                tree.handle(*p)
                    .and_then(|h| tree.node(h))
                    .is_some_and(|n| self.raise_specs.contains_key(plain(n.kind().as_str())))
            });
            let carried = || {
                tree.handle(activity)
                    .and_then(|h| tree.children(h))
                    .and_then(|c| c.first().copied())
                    .and_then(|h| tree.node(h))
                    .map(|n| n.id())
            };
            under.or_else(carried).ok_or_else(|| {
                refusal(
                    "raise-needs-a-part",
                    format!(
                        "{} holds no part; next: name the part (part lower <crew> <part>)",
                        show(activity)
                    ),
                )
            })
        };
        let part = match (a.params.contains_key(&1), up) {
            (true, _) => param_id(&a.params, 1, "raise-needs-a-part")?,
            (false, false) => holds()?,
            (false, true) => return Err(refusal("raise-needs-a-part", "parameter 1: a part")),
        };
        let node = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .ok_or_else(|| refusal("part-missing", show(part)))?;
        // #7136: a part whose entry does not read is not raised.
        self.readable(plain(node.kind().as_str()))?;
        let spec = self
            .raise_specs
            .get(plain(node.kind().as_str()))
            .copied()
            .ok_or_else(|| {
                refusal(
                    "raise.no-foot",
                    format!("{} names no foot to turn about", show(part)),
                )
            })?;
        let grip = self
            .grips
            .get(plain(node.kind().as_str()))
            .and_then(|g| g.iter().max_by_key(|g| g.at.y))
            .map_or(("foot".to_owned(), Vec3::ZERO), |g| (g.name.clone(), g.at));
        let n = members.len() as u64;
        // #9152: as many as its entry says raise it, and no more than it has grips and places for: one foots it, one
        // lifts at each post's top, a third at a grip about its middle.
        let grips_up: Vec<(String, Vec3)> = {
            let mut g: Vec<(String, Vec3)> = self
                .grips
                .get(plain(node.kind().as_str()))
                .map(|g| g.iter().map(|g| (g.name.clone(), g.at)).collect())
                .unwrap_or_default();
            g.sort_by_key(|g| g.1.y);
            g
        };
        let heights: Vec<i64> = grips_up.iter().map(|g| g.1.y).collect();
        let least = spec.crew.max(2);
        let most = ((1 + spec.most_lifters(&heights)) as u64)
            .min(heights.len() as u64)
            .max(2);
        if least > most {
            return Err(refusal(
                "raise.crew-no-places",
                format!(
                    "{} takes {least} to raise or lay down, and has grips and places for {most} only",
                    show(part)
                ),
            ));
        }
        if n < least {
            return Err(refusal(
                "raise.crew-too-small",
                format!(
                    "{n} at {}; it takes {least}; next: {} more join this crew, then ask again",
                    show(part),
                    least - n
                ),
            ));
        }
        if n > most {
            return Err(refusal(
                "raise.crew-too-large",
                match most {
                    2 => format!(
                        "{n} at {}; a footer and a lifter turn it, two in all",
                        show(part)
                    ),
                    _ => format!(
                        "{n} at {}; at most {most} turn it: one foots it, the others lift at its grips; next: {} \
                         of the crew leave, then ask again",
                        show(part),
                        n - most
                    ),
                },
            ));
        }
        let Some(places) = spec.places(members.len() - 1, &heights) else {
            return Err(refusal("raise.crew-too-large", show(part)));
        };
        let lifter = a.body;
        let (ground, lf) = stands(c, lifter)?;
        let mut others = Vec::new();
        for b in members.iter().copied().filter(|b| *b != lifter) {
            let (other, at) = stands(c, b)?;
            if other != ground {
                return Err(refusal(
                    "raise.crew-apart",
                    format!("{} and {} stand on two grounds", show(lifter), show(b)),
                ));
            }
            others.push((b, at));
        }
        if others.is_empty() {
            return Err(refusal("crew.size", show(activity)));
        }
        // On the crew's own ground: lying there to be raised, standing there (or in a slot of a bay on it) to be
        // lowered. A part lowered out of its slot is unseated by the take, refused by name when anything braces or rests
        // on it (`support.none`).
        let in_bay = !up
            && node.slot().is_some()
            && node
                .parent()
                .and_then(|b| tree.handle(b))
                .and_then(|h| tree.node(h))
                .is_some_and(|b| b.parent() == Some(ground));
        if node.parent() != Some(ground) && !in_bay {
            let (name, how) = match up {
                true => ("raise.not-lying", "lies"),
                false => ("raise.not-standing", "stands"),
            };
            return Err(refusal(
                name,
                format!("{} {how} on nothing its crew stands on", show(part)),
            ));
        }
        let at = tree
            .handle(part)
            .zip(tree.handle(ground))
            .ok_or_else(|| refusal("part-missing", show(part)))
            .and_then(|(p, g)| xform_to(tree, p, g).map_err(|e| refusal("part-pose", e)))?;
        let toward = param_point(&a.params, 3, "lower-toward")?.map(|v| [v.x, v.z]);
        let geo = match up {
            true => Raise::up(spec, at.pos, at.rot, lf)?,
            false => Raise::down(spec, at.pos, at.rot, toward, lf)?,
        };
        // #5067: raised into a bay's slot (parameters 4 and 5): its foot at the slot's place, within `INTO_NEAR`, turned
        // as the slot within `INTO_COS`; else refused by name before anything moves.
        let into = match (up, a.params.get(&4), a.params.get(&5)) {
            (true, Some(_), Some(Value::Uint(k))) => {
                let bay = param_id(&a.params, 4, "raise-into")?;
                Some(self.raise_slot(tree, ground, bay, *k, &geo, part)?)
            }
            (_, None, None) => None,
            _ => {
                return Err(refusal(
                    "raise-into",
                    "parameters 4 and 5: a bay and its slot",
                ));
            }
        };
        // #9152: who does what, by where each stands: the footer is the one nearest the footer's place; each further
        // lifter's place goes to the one of the rest nearest where it starts. In a crew of two the other is the footer.
        let r0 = if up { spec.height } else { 0 };
        let nearest = |others: &mut Vec<(Id, Vec3)>, to: &dyn Fn(Id) -> Vec3| {
            let k = (0..others.len())
                .min_by_key(|k| (apart(others[*k].1, to(others[*k].0)), *k))
                .expect("one of the crew is left");
            others.remove(k)
        };
        let class = |b: Id| super::body_class(c, b);
        let (footer, ff) = nearest(&mut others, &|b| geo.footer_for(class(b)));
        let mut feet = vec![lf, ff];
        let mut more = Vec::new();
        for place in &places[1..] {
            let (body, at) = nearest(&mut others, &|b| geo.place_at(*place, r0, class(b)));
            // The grip it is said to hold: the entry's nearest where it starts along the part.
            let grip = grips_up
                .iter()
                .min_by_key(|g| (g.1.y - place.lying).abs())
                .cloned()
                .unwrap_or(("foot".to_owned(), Vec3::ZERO));
            feet.push(at);
            more.push(Lifter {
                body,
                place: *place,
                grip,
            });
        }
        let crew: Vec<Id> = [lifter, footer]
            .into_iter()
            .chain(more.iter().map(|l| l.body))
            .collect();
        let ra = Raising {
            geo,
            part,
            ground,
            lifter,
            footer,
            up,
            r: r0,
            by: (a.id, a.soul),
            reach: slots.shared_reach(&crew),
            carry: None,
            walking: false,
            settling: false,
            still: 0,
            driven: false,
            waited: Out::default(),
            failed: 0,
            since: now,
            grip,
            into,
            slide: None,
            parked: false,
            given_up: false,
            again: 0,
            blocked: None,
            lead: places[0],
            more,
        };
        // Each reaches its hold from where it stands, or is named, with where it stands to reach it.
        ra.reaches(c, &feet, ra.geo.node(ra.r)?)?;
        ra.check_order(c, &feet)?;
        check_sides(&crew.iter().map(|b| (*b, class(*b))).collect::<Vec<_>>())?;
        ra.check_files(c)?;
        // #8800: both hands of each, to raise or to lower; a crew that holds the part already is asked for none, so
        // what it holds standing can always be laid down.
        hands_free(c, tree, &self.rules, part, ra.hands().into_iter())?;
        // Each lifter's walk beside the part, over ground its body stands on, all the way.
        let ends = std::iter::once((lifter, ra.lead, lf)).chain(
            ra.more
                .iter()
                .zip(&feet[2..])
                .map(|(l, at)| (l.body, l.place, *at)),
        );
        for (body, place, at) in ends {
            let end = ra.geo.place_at(place, ra.goal(), class(body));
            if c.carried(body) || !way_is_ground(c, town, ground, body, at, end) {
                return Err(refusal(
                    "raise.way-blocked",
                    format!(
                        "{} has no ground to walk beside {} to ({}, {}) mm",
                        show(body),
                        show(part),
                        end.x / 1000,
                        end.z / 1000
                    ),
                ));
            }
        }
        let asm = self
            .asm
            .as_mut()
            .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        asm.pivot(
            tree,
            &self.activities,
            &mut self.mint,
            now,
            ra.by,
            activity,
            part,
            ground,
        )?;
        // Contacts become true in the same commit that attaches the part to its crew, never a tick later.
        let phase = if ra.up { RAISE } else { LOWER };
        let hands = self.raise_holds(&ra, phase)?;
        let start = self.activities.stream.len();
        self.activities.next = tree.next();
        self.activities.carry_grips(
            tree,
            activity,
            &hands,
            (now, Actor::Soul(a.soul), Cause::Intent(a.id)),
        )?;
        let contacts = self.activities.stream.split_off(start);
        self.asm
            .as_mut()
            .expect("assembly above")
            .ready
            .last_mut()
            .expect("pivot ready")
            .effects
            .extend(contacts);
        self.raising.insert(activity, ra);
        Ok(())
    }

    /// Slot `k` of `bay` on `ground` for a part whose raise is `geo` (#5067): its pose on the ground (the slot's point,
    /// the bay's turn and the slot's own, FOR-FABLE 10), when the part's foot is within [`INTO_NEAR`] of it on the plan and the part stands turned as
    /// the slot within [`INTO_COS`]; refused `raise.not-at-slot` naming how far, or `slot.occupied`.
    pub(super) fn raise_slot(
        &self,
        tree: &Tree,
        ground: Id,
        bay: Id,
        k: u64,
        geo: &Raise,
        part: Id,
    ) -> R<(Id, u64, (Vec3, Quat))> {
        let (bh, gh) = tree
            .handle(bay)
            .zip(tree.handle(ground))
            .ok_or_else(|| refusal("part-nowhere", show(bay)))?;
        let at = sim::ground::scene::slot_points(tree, bh, gh)
            .map_err(|e| refusal("part-pose", e))?
            .into_iter()
            .find(|(n, _)| *n == k)
            .map(|(_, p)| p)
            .ok_or_else(|| refusal("slot.unknown", format!("{} has no slot {k}", show(bay))))?;
        // FOR-FABLE 10: the bay's turn, then its slot's own when it declares one.
        let kind = tree
            .node(bh)
            .map(|n| n.kind().as_str().to_owned())
            .unwrap_or_default();
        let turn_mdeg = self.asm.as_ref().map_or(0, |a| {
            a.slot_turns
                .get(&(plain(&kind).to_owned(), k))
                .copied()
                .unwrap_or(0)
        });
        let slot_turn =
            Quat::from_yaw_mdeg(turn_mdeg).map_err(|e| refusal("part-pose", format!("{e:?}")))?;
        let turn = xform_to(tree, bh, gh)
            .map_err(|e| refusal("part-pose", e))?
            .rot
            .then(slot_turn)
            .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
        if let Some(other) = tree
            .children(bh)
            .unwrap_or(&[])
            .iter()
            .filter_map(|h| tree.node(*h))
            .find(|n| n.slot() == Some(k))
        {
            return Err(refusal(
                "slot.occupied",
                format!("{} holds {} in slot {k}", show(bay), show(other.id())),
            ));
        }
        let off = apart(geo.foot, at);
        let pose = |e| refusal("part-pose", format!("{e:?}"));
        let x = |q: Quat| q.rotate(Vec3::new(M, 0, 0)).map_err(pose);
        let (a, b) = (x(geo.stand)?, x(turn)?);
        let mut cos = (i128::from(a.x) * i128::from(b.x) + i128::from(a.z) * i128::from(b.z))
            * 1000
            / (i128::from(M) * i128::from(M));
        // A part the same turned a half turn (`symmetry` `front_back`) is seated turned the nearer way (#5067).
        let mut turn = turn;
        if geo.spec.symmetric && cos < 0 {
            cos = -cos;
            turn = turn
                .then(Quat::from_yaw_mdeg(180_000).map_err(pose)?)
                .map_err(pose)?;
        }
        if off > INTO_NEAR || cos < INTO_COS {
            return Err(refusal(
                "raise.not-at-slot",
                not_at_slot(part, k, bay, off, cos, turn_mdeg),
            ));
        }
        Ok((bay, k, (at, turn)))
    }

    /// The holds of a part on its way, said in `phase`: the lifter's post where it holds it now, the footer's near the
    /// foot, each further lifter's at its own place (#9152), each with two hands a hand's width apart along the post.
    fn raise_holds(&self, ra: &Raising, phase: &str) -> R<Holds> {
        let own = ra.hold_points()?;
        let h = ra.geo.spec.height;
        let hold = |body: Id, name: &str, at: Vec3, p: Vec3| Hold {
            body,
            grip: name.to_owned(),
            at,
            hands: contact_pair(p, h),
        };
        Ok(Holds {
            load: ra.part,
            phase: phase.to_owned(),
            since: ra.since,
            until: None,
            holds: [
                hold(ra.lifter, &ra.grip.0, ra.grip.1, own[0]),
                hold(ra.footer, "foot", Vec3::ZERO, own[1]),
            ]
            .into_iter()
            .chain(
                ra.more
                    .iter()
                    .zip(&own[2..])
                    .map(|(l, at)| hold(l.body, &l.grip.0, l.grip.1, *at)),
            )
            .collect(),
        })
    }

    /// A raise's or a lowering's commit was written (`written`) or refused: its take starts its track; a part stood up
    /// is said raised and held; one refused there turns back.
    pub(super) fn raise_written(&mut self, r: &Ready, written: bool, now: Micros, live: &Tree) {
        let Some((intent, soul)) = r.by else {
            return;
        };
        if let Some(asm) = self.asm.as_mut() {
            asm.written(r.activity, r.step, written);
        }
        let Some(mut ra) = self.raising.remove(&r.activity) else {
            return;
        };
        let word = (now, Actor::Soul(soul), Cause::Intent(intent));
        match (r.step, written) {
            (Step::Taken, true) => {
                let Some(audience) = live
                    .handle(r.activity)
                    .and_then(|h| live.node(h))
                    .map(|n| n.audience())
                else {
                    return;
                };
                let mut carry = Carry::new(
                    r.activity,
                    ra.part,
                    ra.ground,
                    audience,
                    self.header.clone(),
                    self.rules.clone(),
                );
                if let Some(l) = self.held_load(live, ra.part, None) {
                    carry.load = l;
                }
                let mut tree = live.frozen();
                let phase = if ra.up { RAISE } else { LOWER };
                self.activities.next = tree.next();
                if let Err(e) = self.activities.carry_track(
                    &mut tree,
                    r.activity,
                    ra.part,
                    phase,
                    (now, now + ra.geo.time()),
                    None,
                    word,
                ) {
                    eprintln!("worldd: a raise's track was not said: {e}");
                }
                ra.carry = Some(carry);
                self.raising.insert(r.activity, ra);
                self.collect(Some((intent, soul)));
            }
            (Step::Seated, true) => {
                let mut tree = live.frozen();
                self.activities.next = tree.next();
                if let Err(e) = self.activities.carry_track(
                    &mut tree,
                    r.activity,
                    ra.part,
                    "souls:raised",
                    (ra.since, now),
                    None,
                    word,
                ) {
                    eprintln!("worldd: a raise's end was not said: {e}");
                }
                // HELD is true only after the actual contact samples have reached the settled hand positions.
                if let Some(mut from) = super::holds_on(&tree, r.activity) {
                    from.until = Some(now + CONTACT_SETTLE);
                    self.activities.next = tree.next();
                    if let Err(e) = self
                        .activities
                        .carry_grips(&mut tree, r.activity, &from, word)
                    {
                        eprintln!("worldd: the raise's final contacts were not started: {e}");
                    } else {
                        self.finishing_holds
                            .insert(r.activity, Finishing::new(from, Some(now)));
                    }
                }
                self.collect(Some((intent, soul)));
            }
            // #8305: its raise was turned back while this seating was out (the wait for it was given up): the
            // lowering said then goes on, and is not said again.
            (Step::Seated, false) if !ra.up => {
                ra.settling = false;
                self.raising.insert(r.activity, ra);
            }
            (Step::Seated, false) => {
                ra.settling = false;
                ra.up = false;
                ra.walking = false;
                unslide(&mut ra, now);
                let mut tree = live.frozen();
                self.turned_back(&mut tree, r.activity, &mut ra, "souls:raise-refused", now);
                self.collect(None);
                self.raising.insert(r.activity, ra);
            }
            // A take refused at its commit: nothing was taken.
            _ => {}
        }
    }

    /// A world started again found `load` riding crew `activity`'s slot, its node at `here` on `ground` (#5067):
    /// whether it is a raise part way, taken up again as a lowering that goes on by itself until the part lies. `carry`
    /// is the node's writer, given back when it is no raise.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn raise_resumed(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        load: Id,
        ground: Id,
        here: (Vec3, replica::pose::Quat),
        carry: Carry,
        c: &Controller,
        now: Micros,
    ) -> Option<Carry> {
        // As a raise's take holds it: at its foot, unturned in the slot.
        let (spec, at_foot) = match tree.handle(load).and_then(|h| tree.node(h)) {
            Some(n) => (
                self.raise_specs.get(plain(n.kind().as_str())).copied(),
                n.place().is_some_and(|p| {
                    p.position == Vec3::ZERO && p.orientation == replica::pose::Quat::IDENTITY
                }),
            ),
            None => (None, false),
        };
        // A raise's node is at the part's foot, on the ground (within its thickness); a part carried standing rides
        // its crew's slot at carrying height. Only the first is a raise part way (review of #5264).
        let floor = {
            let base = sim::ground::scene::Terrain::within(
                tree,
                ground,
                [here.0.x - 1, here.0.z - 1, here.0.x + 1, here.0.z + 1],
            )
            .ok()
            .flatten();
            sim::ground::scene::Terrain::ground(base.as_ref(), here.0.x, here.0.z, here.0.y)
        };
        let on_ground =
            |s: &sim::activity::carry::raise::Spec| here.0.y - floor <= s.half_thick + 50_000;
        let found = match spec.filter(|s| at_foot && on_ground(s)) {
            Some(spec) => Raise::resume(spec, here.0, here.1).ok().flatten(),
            None => None,
        };
        let Some((geo, r)) = found else {
            return Some(carry);
        };
        let members: Vec<Id> = self
            .activities
            .members(activity)
            .unwrap_or(&[])
            .iter()
            .map(|m| m.body)
            .collect();
        // #9152: who did what is in the holds the raise last said, its lifter first, its footer next, then each
        // further lifter ([`Engine::raise_holds`]); a crew that said none is read in its join order.
        let said = super::holds_on(tree, activity).filter(|h| {
            h.load == load
                && h.holds.len() == members.len()
                && h.holds.iter().all(|x| members.contains(&x.body))
        });
        let members: Vec<Id> = match &said {
            Some(h) => h.holds.iter().map(|x| x.body).collect(),
            None => members,
        };
        let mut ra = Raising {
            geo,
            part: load,
            ground,
            lifter: members.first().copied().unwrap_or(activity),
            footer: members.get(1).copied().unwrap_or(activity),
            up: false,
            r,
            by: (activity, activity),
            reach: 0,
            carry: Some(carry),
            // Nobody is walked: the part goes down by itself.
            walking: true,
            settling: false,
            still: 0,
            driven: true,
            waited: Out::default(),
            failed: 0,
            since: now,
            grip: ("foot".to_owned(), Vec3::ZERO),
            into: None,
            slide: None,
            parked: false,
            given_up: false,
            again: 0,
            blocked: None,
            lead: Place::lead(&geo.spec),
            more: Vec::new(),
        };
        // #9152: a crew of more than two keeps each further lifter's place, in its join order, so its holds go on
        // naming every one of them as the part is laid down.
        let heights: Vec<i64> = {
            let kind = tree
                .handle(load)
                .and_then(|h| tree.node(h))
                .map(|n| plain(n.kind().as_str()).to_owned())
                .unwrap_or_default();
            let mut g: Vec<i64> = self
                .grips
                .get(&kind)
                .map(|g| g.iter().map(|g| g.at.y).collect())
                .unwrap_or_default();
            g.sort();
            g
        };
        if members.len() > 2
            && let Some(places) = geo.spec.places(members.len() - 1, &heights)
        {
            ra.lead = places[0];
            ra.more = members[2..]
                .iter()
                .zip(&places[1..])
                .enumerate()
                .map(|(k, (body, place))| Lifter {
                    body: *body,
                    place: *place,
                    grip: said
                        .as_ref()
                        .and_then(|h| h.holds.get(k + 2))
                        .map_or(("foot".to_owned(), Vec3::ZERO), |x| (x.grip.clone(), x.at)),
                })
                .collect();
        }
        // #9144: never laid down onto a body. One standing where it would lie (a part stopped held over it before
        // the restart, or one that walked there since) keeps it held where it leans, its lowering its crew's to ask.
        if let Some(body) = in_the_way(c, &ra) {
            ra.given_up = true;
            ra.parked = true;
            self.held_over(tree, activity, &ra, body, now);
        } else {
            self.turned_back(tree, activity, &mut ra, "souls:world-restarted", now);
        }
        self.raising.insert(activity, ra);
        None
    }

    /// Says crew `activity`'s part stopped held where it leans because `body` stands where it would lie (#9144):
    /// [`RAISE_HELD`] why [`LOWER_BLOCKED`], naming the body.
    fn held_over(&mut self, tree: &mut Tree, activity: Id, ra: &Raising, body: Id, now: Micros) {
        let body = self.named(tree, body);
        eprintln!(
            "worldd: {} was not laid down: {} stands where it would lie",
            show(ra.part),
            show(body)
        );
        let word = self.member_recovery_word(tree, activity, ra.lifter, now);
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track_naming(
            tree,
            activity,
            ra.part,
            RAISE_HELD,
            (ra.since, now),
            (Some(LOWER_BLOCKED), Some(body)),
            word,
        ) {
            eprintln!("worldd: a part held over a body was not said: {e}");
        }
    }

    /// A raise stopped held (FOR-FABLE 15, [`MAP_BUSY`]) asked again by a member of its crew: `part:raise` seats it in
    /// its slot (or on the ground at its foot) as its end would have, answered when it is; `part:lower` lays it down
    /// from where it stands, toward where it lay. One stopped held part way down by a body (#8500) is stood up again by
    /// `part:raise`, from where it leans. Refused by name, and left stopped held, when another part
    /// (`part.held`) or another slot (`raise.not-at-slot`) is named, or a holder no longer reaches its hold
    /// (`part.grip-out-of-reach`). Every check is made before anything changes.
    fn raise_again(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        a: &Act,
        activity: Id,
        up: bool,
        now: Micros,
    ) -> R<()> {
        if !self
            .activities
            .members(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == a.body))
        {
            return Err(refusal("not-a-member", show(a.body)));
        }
        let Some(ra) = self.raising.get(&activity) else {
            return Err(refusal("part.held", show(activity)));
        };
        if a.params.contains_key(&1) && param_id(&a.params, 1, "raise-needs-a-part")? != ra.part {
            return Err(refusal("part.held", show(activity)));
        }
        check_sides(
            &ra.bodies()
                .into_iter()
                .map(|b| (b, super::body_class(c, b)))
                .collect::<Vec<_>>(),
        )?;
        // Where the part stands now: slid into its slot's place, or at its foot.
        let node = match (ra.into, ra.slide) {
            (Some(_), Some((_, to, _, _))) => to,
            _ => ra.geo.node(ra.r)?,
        };
        // #9144: a part given up is only laid down, and only onto clear ground: said before its crew's reach is judged.
        if ra.given_up {
            if up {
                return Err(refusal(
                    GIVEN_UP_REFUSAL,
                    format!(
                        "{} stopped held on its way and is only laid down now; next: part lower {} {}",
                        show(ra.part),
                        show(activity),
                        show(ra.part)
                    ),
                ));
            }
            if let Some(body) = in_the_way(c, ra) {
                let said = lower_blocked(tree, &self.closed, (ra, activity), body);
                return Err(self.stated(activity, said));
            }
        }
        // #8500: nor is a lowering begun that a body stops at once (one seated under it, or its footer): it would only
        // wait and stop held again, asked by a build for ever. A lifter in the arc is walked out first, as it begins.
        if !up {
            let (geo, r) = unslid(ra, now).map_or((ra.geo, ra.r), |g| (g, 0));
            let samples = [geo.node(r)?, geo.node(geo.spec.toward(r, geo.spec.height))?];
            let places = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
            let mut lifters = ra.bodies();
            lifters.retain(|b| *b != ra.footer);
            let met = body_in_arc(tree, c, ra.ground, &geo.spec, samples, &places, &lifters)?;
            if let Some(body) = met {
                let said = lower_blocked(tree, &self.closed, (ra, activity), body);
                return Err(self.stated(activity, said));
            }
        }
        if up {
            let named = match (a.params.get(&4), a.params.get(&5)) {
                (Some(_), Some(Value::Uint(k))) => {
                    Some((param_id(&a.params, 4, "raise-into")?, *k))
                }
                (None, None) => None,
                _ => {
                    return Err(refusal(
                        "raise-into",
                        "parameters 4 and 5: a bay and its slot",
                    ));
                }
            };
            if named.is_some() && named != ra.into.map(|(bay, k, _)| (bay, k)) {
                return Err(refusal(
                    "raise.not-at-slot",
                    format!(
                        "{} {}; next: part raise {} {} (that slot), or part lower",
                        show(ra.part),
                        if ra.r == 0 {
                            "stands held at the slot it was raised to"
                        } else {
                            "leans held on its way, and is stood up only where it came from"
                        },
                        show(activity),
                        show(ra.part)
                    ),
                ));
            }
            match ra.feet(c) {
                Some(feet) => out_of_reach(&ra.carriers(&feet)?, node)?,
                None => {
                    return Err(refusal(
                        "part.grip-out-of-reach",
                        format!("{}'s holders are not on its ground", show(ra.part)),
                    ));
                }
            }
        }
        let Some(mut ra) = self.raising.remove(&activity) else {
            return Err(refusal("part.held", show(activity)));
        };
        ra.parked = false;
        ra.waited.clear();
        ra.by = (a.id, a.soul);
        if !up {
            ra.up = false;
            ra.walking = false;
            unslide(&mut ra, now);
            self.turned_back(tree, activity, &mut ra, "souls:lower-asked", now);
            self.raising.insert(activity, ra);
            // No commit goes out for it (its take was written when it was raised): answered here, with the
            // lowering's first entries, or it would wait for an answer that never comes (#9144). A holder's kept
            // leave asks this lowering under its own intent ([`Engine::holder_leave_step`]): that one is answered
            // when the part lies and the leave goes through, not here. Nor is one a build asks under a member's join
            // ([`Engine::member_part`]): a join is not answered by its steps.
            let joined = self
                .activities
                .members(activity)
                .is_some_and(|ms| ms.iter().any(|m| m.intent == a.id));
            if !joined && !self.leave_waits.contains_key(&a.id) {
                self.answered.push(a.id);
            }
            self.collect(Some((a.id, a.soul)));
            return Ok(());
        }
        // #8500: stopped held part way: it goes up again from where it leans, answered here as a lowering is.
        if ra.r != 0 {
            ra.up = true;
            ra.walking = false;
            ra.still = 0;
            ra.since = now;
            self.say_arc(tree, activity, &ra, (RAISE, "souls:raise-asked", None), now);
            let word = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
            if let Err(e) = regrip(&mut self.activities, tree, activity, RAISE, None, word) {
                eprintln!("worldd: a raise's holds were not said as it went up again: {e}");
            }
            self.raising.insert(activity, ra);
            // A build's own step answers no join, as for the lowering above.
            let joined = self
                .activities
                .members(activity)
                .is_some_and(|ms| ms.iter().any(|m| m.intent == a.id));
            if !joined {
                self.answered.push(a.id);
            }
            self.collect(Some((a.id, a.soul)));
            return Ok(());
        }
        let put = match self.asm.as_mut() {
            None => Err(refusal("seating-off", "the world's kinds join no parts")),
            Some(asm) => match ra.into {
                Some((bay, k, _)) => asm.settle_into(
                    tree,
                    &self.activities,
                    &mut self.mint,
                    now,
                    ra.by,
                    activity,
                    ra.part,
                    (bay, k, node.0, node.1),
                    ra.ground,
                    (ra.geo.foot.y, ra.reach),
                    &|b| body_room(c, b),
                ),
                None => asm.settle(
                    tree,
                    &self.activities,
                    &mut self.mint,
                    now,
                    ra.by,
                    activity,
                    ra.part,
                    ra.ground,
                    node,
                    true,
                    (ra.geo.foot.y, ra.reach),
                    &|b| body_room(c, b),
                ),
            },
        };
        match put {
            Ok(()) => {
                ra.settling = true;
                self.raising.insert(activity, ra);
                Ok(())
            }
            Err(e) => {
                ra.parked = true;
                self.raising.insert(activity, ra);
                Err(e)
            }
        }
    }

    /// Whether crew `activity`'s part is on its way down: a raise turned back, or a lowering asked for.
    pub(super) fn raise_turned_back(&self, activity: Id) -> bool {
        self.raising.get(&activity).is_some_and(|ra| !ra.up)
    }

    /// Whether crew `activity` raises or lowers a part by the act `by`, an intent and its Soul (#10418).
    pub(super) fn raises_by(&self, activity: Id, by: Option<(Id, Id)>) -> bool {
        self.raising
            .get(&activity)
            .is_some_and(|ra| Some(ra.by) == by)
    }

    /// The part of crew `activity` stopped held where it leans, if it is one: its raise given up (#9144), or stopped by a
    /// body on its way down (#8500).
    pub(super) fn raise_given_up_held(&self, activity: Id) -> Option<Id> {
        self.raising
            .get(&activity)
            .filter(|ra| ra.parked && (ra.given_up || ra.r != 0))
            .map(|ra| ra.part)
    }

    /// #7794: the body that keeps crew `activity`'s part from coming down, in its arc or where it would lie, or in its arc
    /// on its way up (#11082): the part, its ground, that body, and the line it lies on, from its foot to its far end, with
    /// half its width.
    pub(super) fn lowering_held_by(
        &self,
        c: &Controller,
        activity: Id,
    ) -> Option<(Id, Id, Id, super::steps::Way)> {
        let ra = self.raising.get(&activity)?;
        let spec = &ra.geo.spec;
        let body = match ra.blocked {
            Some(b) => b.body,
            None if ra.up => return None,
            None => in_the_way(c, ra)?,
        };
        let (foot, lie) = ra.geo.node(spec.height).ok()?;
        let far = foot
            .plus(lie.rotate(Vec3::new(0, spec.height, 0)).ok()?)
            .ok()?;
        Some((ra.part, ra.ground, body, ([foot, far], spec.half_width)))
    }

    /// #9242: whether crew `activity`'s part, stopped by a body on its way down and leaning over it, is stood up again by
    /// its build: nobody in the space it turns through as it begins, and at most [`AGAIN`] times in one raise, so that
    /// it never goes up and down for good. Counted here.
    pub(super) fn rises_again(
        &mut self,
        tree: &Tree,
        c: &Controller,
        activity: Id,
        now: Micros,
    ) -> R<bool> {
        let Some(ra) = self.raising.get(&activity) else {
            return Ok(false);
        };
        if !ra.parked || ra.given_up || ra.r == 0 || ra.again >= AGAIN {
            return Ok(false);
        }
        let samples = [
            ra.geo.node(ra.r)?,
            ra.geo.node(ra.geo.spec.toward(ra.r, 0))?,
        ];
        let places = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
        let met = body_in_arc(tree, c, ra.ground, &ra.geo.spec, samples, &places, &[])?;
        if met.is_none()
            && let Some(ra) = self.raising.get_mut(&activity)
        {
            ra.again += 1;
            return Ok(true);
        }
        Ok(false)
    }

    /// Why crew `activity`'s part waits on its way (#8500): a refusal naming the body in its arc (or the closed
    /// container it is in), and that as what it was tested against, once it is said.
    pub(super) fn raise_waits_for(&self, tree: &Tree, activity: Id) -> Option<Stated> {
        let ra = self.raising.get(&activity)?;
        let body = ra.blocked.filter(|b| b.said)?.body;
        let words = |who: String| {
            format!(
                "{} waits on its way {}: {who} is where it turns through; next: {who} moves clear, and it goes on by itself",
                show(ra.part),
                if ra.up { "up" } else { "down" },
            )
        };
        let name = ARC_BLOCKED_REFUSAL;
        Some(crate::assembly::in_the_way(
            name,
            tree,
            &self.closed,
            body,
            words,
        ))
    }

    /// `body` as the world names it where it is in a part's way: itself, or the outermost closed container it is in
    /// (#8998).
    fn named(&self, tree: &Tree, body: Id) -> Id {
        super::shown_as(tree, Some(&self.closed), body)
    }

    /// #8500: a raise turned back for `body` in its arc is not asked again at once by the build it is for: the place is
    /// passed over ([`crate::assembly::Assembly::skip`], #8717) until that body has moved, or, for one of the build's
    /// own members, for a minute, and the build says why. Nothing for a crew no build has.
    fn pass_over(
        &mut self,
        tree: &Tree,
        c: &Controller,
        activity: Id,
        ra: &Raising,
        body: Id,
        now: Micros,
    ) {
        let (Some((plan, slot, _)), Some(parent)) =
            (ra.into, super::steps::member_parent(tree, activity))
        else {
            return;
        };
        let members = self.activities.members(parent).unwrap_or_default();
        let joins = members.iter().map(|m| m.intent).collect();
        let stood = match members.iter().any(|m| m.body == body) {
            true => None,
            // Read as it is read again to see whether they have moved: of one in a seat, where that seat is.
            false if crate::l21_mut("widepose") => c.body(body).map(|b| b.pose.position),
            false => super::steps::stands_at(tree, &self.entries, c, body, now),
        };
        let Some(asm) = self.asm.as_mut() else {
            return;
        };
        let reason =
            crate::assembly::in_the_way(ARC_BLOCKED_REFUSAL, tree, &self.closed, body, |who| {
                format!(
                    "{} is laid down again: {who} stands where it turns through on its way up",
                    show(ra.part)
                )
            });
        asm.skip(tree, (plan, slot), reason, joins, stood, now);
    }

    /// Whether the part of crew `activity` waits for a body in its arc this tick (#8500, the module's notes), said once
    /// a body has been in it for [`SAID_AFTER`] ticks. Its wait over, a raise is turned back and a lowering stopped held.
    fn arc_waits(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        activity: Id,
        ra: &mut Raising,
        now: Micros,
    ) -> R<bool> {
        let found = match ra.r == ra.goal() {
            false => {
                let next = ra.geo.spec.toward(ra.r, ra.goal());
                let samples = [ra.geo.node(ra.r)?, ra.geo.node(next)?];
                let places = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
                body_in_arc(tree, c, ra.ground, &ra.geo.spec, samples, &places, &[])?
            }
            true => None,
        };
        let Some(body) = found else {
            if ra.blocked.take().is_some_and(|b| b.said) {
                let phase = if ra.up { RAISE } else { LOWER };
                self.say_arc(tree, activity, ra, (phase, ARC_CLEAR, None), now);
            }
            return Ok(false);
        };
        let was = ra.blocked;
        let ticks = was.map_or(1, |b| b.ticks.saturating_add(1));
        let mut said = was.is_some_and(|b| b.said && b.body == body);
        if ticks >= SAID_AFTER && !said {
            said = true;
            let word = (RAISE_WAITS, ARC_BLOCKED, Some(body));
            self.say_arc(tree, activity, ra, word, now);
        }
        let sent = was.is_some_and(|b| b.sent && b.body == body);
        ra.blocked = Some(Blocked {
            body,
            ticks,
            said,
            sent,
        });
        // Its crew stands with it, or its lifter would walk out of reach of its hold. A carrier in the arc itself is
        // walked on: the world's walk is what takes it to its place beside the part. A part nobody walks has none.
        let crew = ra.bodies();
        let over = ticks > WAIT;
        if over || (ra.walking && !ra.driven && !crew.contains(&body)) {
            for carrier in crew {
                if !c.carried(carrier) {
                    continue;
                }
                let (_, at) = stands(c, carrier)?;
                let track = Track {
                    link: None,
                    line: vec![super::root_at(c, carrier, at)?],
                    speed: PACE,
                    to: ra.ground,
                    arrive: None,
                    hold: false,
                };
                c.carry_on(carrier, track)?;
            }
            ra.walking = ra.driven;
        }
        if over {
            ra.blocked = None;
            ra.still = 0;
            if ra.up {
                ra.up = false;
                ra.walking = false;
                self.turned_back(tree, activity, ra, ARC_BLOCKED, now);
                self.pass_over(tree, c, activity, ra, body, now);
            } else {
                // One that went on by itself (a world started again, a lifter that stopped) has no lifter to stand it up.
                ra.given_up |= ra.driven;
                ra.parked = true;
                self.held_over(tree, activity, ra, body, now);
            }
        }
        Ok(true)
    }

    /// The world's word of a part that waits for a body in its arc, or goes on (#8500).
    fn say_arc(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        ra: &Raising,
        (phase, why, body): (&'static str, &'static str, Option<Id>),
        now: Micros,
    ) {
        let body = body.map(|b| self.named(tree, b));
        let until = match body {
            Some(_) => now,
            None => now + ra.geo.time(),
        };
        let word = self.member_recovery_word(tree, activity, ra.lifter, now);
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track_naming(
            tree,
            activity,
            ra.part,
            phase,
            (ra.since, until),
            (Some(why), body),
            word,
        ) {
            eprintln!("worldd: a part's wait for a body was not said: {e}");
        }
    }

    /// Whether crew `activity` turns its part down.
    pub(super) fn raise_down(&self, activity: Id) -> bool {
        self.raising.get(&activity).is_some_and(|ra| !ra.up)
    }

    /// Whether crew `activity`'s raise stopped held (FOR-FABLE 15): it stands, and waits for its crew to ask again.
    pub(super) fn raise_parked(&self, activity: Id) -> bool {
        self.raising.get(&activity).is_some_and(|ra| ra.parked)
    }

    /// Crew `activity`'s raise, if it is one, ended its end's wait for a stale map past the world's seat wait
    /// (FOR-FABLE 15): stopped held where it stands, never turned back, its crew holding it. Said `souls:carry-track`
    /// [`RAISE_HELD`] why [`BUSY_WORD`] and `souls:carry-grips` `souls:held`, its crew's hands where a standing part is held; the intent that ended it, if still open, is
    /// refused [`MAP_BUSY`]. `false` when it is no raise.
    pub(super) fn raise_busy(&mut self, r: &Ready, now: Micros, live: &Tree) -> bool {
        let Some((intent, soul)) = r.by else {
            return false;
        };
        let Some(ra) = self.raising.get_mut(&r.activity) else {
            return false;
        };
        ra.settling = false;
        ra.parked = true;
        ra.waited.clear();
        let (part, since) = (ra.part, ra.since);
        let mut tree = live.frozen();
        let lifter = ra.lifter;
        let word = self.member_recovery_word(&tree, r.activity, lifter, now);
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track(
            &mut tree,
            r.activity,
            part,
            RAISE_HELD,
            (since, now),
            Some(BUSY_WORD),
            word,
        ) {
            eprintln!("worldd: a raise stopped held was not said: {e}");
        }
        // #7757: its crew's hands slide on from the raise's contacts to where a standing part is held, then it is
        // said held, as at a raise's end ([`Engine::finish_holds`]).
        // #7757: its crew's hands where a standing part is held ([`grips::standing`]), not the raise's last contacts. A
        // parked part's pose is not read (it is not in its slot yet), so its reach is not judged and they are not slid.
        let half = self.half_width(&tree, part);
        if let Err(e) =
            super::hold_standing(&mut self.activities, &mut tree, r.activity, half, word)
        {
            eprintln!("worldd: a raise stopped held's holds were not said: {e}");
        }
        if let Some(asm) = self.asm.as_mut() {
            asm.refused.push((
                intent,
                soul,
                refusal(
                    MAP_BUSY,
                    format!(
                        "{} stands held, not seated: the ground's map changed under it every time its seating was \
                         tried (bodies moving near it); next: ask again (part raise {} {})",
                        show(part),
                        show(r.activity),
                        show(part)
                    ),
                ),
            ));
        }
        self.collect(None);
        true
    }

    /// The crews whose raise is on its way: its part taken, and not yet put in its place, laid down again or stopped held.
    pub(crate) fn raises_on_their_way(&self) -> impl Iterator<Item = Id> + '_ {
        let on = |ra: &Raising| ra.carry.is_some() && !ra.parked;
        let all = self.raising.iter().filter(move |(_, ra)| on(ra));
        all.map(|(activity, _)| *activity)
    }

    /// Crew `activity`'s raise, if it is one, has its end's commit out again (FOR-FABLE 15: prepared again for a stale
    /// map): it has come back, so the wait for it starts again. Or its take or its end stands in the line for the
    /// checker (#10418): nothing of it is out yet.
    pub(crate) fn raise_waits(&mut self, activity: Id) {
        if let Some(ra) = self.raising.get_mut(&activity) {
            ra.waited.clear();
        }
    }

    /// Crew `activity`'s raise given up, its ticks failing (#9144, the module's notes): said [`RAISE_GIVEN_UP`]; then
    /// lowered by itself from where it is, as a restart lowers it, unless a body stands where it would lie or it was
    /// already on its way down: then it stops held where it is, its holds kept, said [`RAISE_HELD`] why
    /// [`LOWER_BLOCKED`] (naming the body).
    fn give_up(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        activity: Id,
        ra: &mut Raising,
        now: Micros,
    ) {
        // Its crew stops where it stands: the world's walk beside the part ends with the raise, so nobody is walked
        // on past a part that no longer follows, out of reach of the hold it is said to keep.
        for body in ra.bodies() {
            if !c.carried(body) {
                continue;
            }
            let stop = stands(c, body)
                .and_then(|(_, at)| super::root_at(c, body, at))
                .map(|at| Track {
                    link: None,
                    line: vec![at],
                    speed: PACE,
                    to: ra.ground,
                    arrive: None,
                    hold: false,
                });
            if let Err(e) = stop.and_then(|track| c.carry_on(body, track)) {
                eprintln!(
                    "worldd: {} was not stopped beside its given-up part: {e}",
                    show(body)
                );
            }
        }
        let word = self.member_recovery_word(tree, activity, ra.lifter, now);
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track(
            tree,
            activity,
            ra.part,
            RAISE_GIVEN_UP,
            (ra.since, now),
            Some(TICKS_FAILED),
            word,
        ) {
            eprintln!("worldd: a given-up raise was not said: {e}");
        }
        ra.failed = 0;
        let in_way = in_the_way(c, ra);
        if in_way.is_none() && !ra.given_up {
            ra.given_up = true;
            ra.up = false;
            ra.settling = false;
            // Nobody is walked: the part goes down by itself, as after a restart.
            ra.walking = true;
            ra.driven = true;
            ra.still = 0;
            unslide(ra, now);
            self.turned_back(tree, activity, ra, TICKS_FAILED, now);
            return;
        }
        // Held where it is: its crew's hands stay on it, and its next lowering is theirs to ask.
        ra.given_up = true;
        ra.parked = true;
        ra.waited.clear();
        if let Some(body) = in_way {
            eprintln!(
                "worldd: {} was not laid down: {} stands where it would lie",
                show(ra.part),
                show(body)
            );
        }
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track_naming(
            tree,
            activity,
            ra.part,
            RAISE_HELD,
            (ra.since, now),
            (Some(LOWER_BLOCKED), in_way),
            word,
        ) {
            eprintln!("worldd: a given-up raise held was not said: {e}");
        }
    }

    /// The world's word that a raise turned back, and why: `souls:carry-track` with `souls:lower`.
    fn turned_back(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        ra: &mut Raising,
        why: &'static str,
        now: Micros,
    ) {
        // All subsequent contact samples identify this lowering, never the earlier raise.
        ra.since = now;
        let word = self.member_recovery_word(tree, activity, ra.lifter, now);
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track(
            tree,
            activity,
            ra.part,
            LOWER,
            (now, now + ra.geo.time()),
            Some(why),
            word,
        ) {
            eprintln!("worldd: a raise turned back was not said: {e}");
        }
        if let Err(e) = regrip(&mut self.activities, tree, activity, LOWER, None, word) {
            eprintln!("worldd: a raise's holds were not said as it turned back: {e}");
        }
    }

    pub(super) fn restore_finishing(&mut self, live: &Tree) {
        for activity in self.activities.ids() {
            let Some(from) = super::holds_on(live, activity) else {
                continue;
            };
            if from.phase == RAISE
                && from.until.is_some()
                && live
                    .handle(activity)
                    .and_then(|h| live.node(h))
                    .and_then(|n| n.parent())
                    == Some(from.load)
            {
                self.finishing_holds
                    .insert(activity, Finishing::new(from, None));
            }
        }
    }

    /// One tick of each finishing hold (#7757, [`finish_step`]): its contacts slide on toward the standing hold, each
    /// hand checked in its holder's reach; a stalled one says why and, past its bound, holds where it last was; one
    /// whose crew's contacts another act wrote, or whose holders all left, is dropped.
    pub(super) fn finish_holds(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        slots: &Slots,
        now: Micros,
    ) {
        for activity in self.finishing_holds.keys().copied().collect::<Vec<_>>() {
            let Some(mut motion) = self.finishing_holds.remove(&activity) else {
                continue;
            };
            let members: Vec<(Id, Id, Id)> = self
                .activities
                .members(activity)
                .map(|ms| ms.iter().map(|m| (m.body, m.soul, m.intent)).collect())
                .unwrap_or_default();
            let bodies: Vec<Id> = members.iter().map(|m| m.0).collect();
            let Some(half) = self.half_width(tree, motion.from.load) else {
                continue;
            };
            let load = motion.from.load;
            let reach = |h: &Hold| -> R<()> {
                let (ground, feet) = stands(c, h.body)?;
                let (ph, gh) = tree
                    .handle(load)
                    .zip(tree.handle(ground))
                    .ok_or_else(|| refusal("part-nowhere", super::show(load)))?;
                let x = xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
                out_of_reach(
                    &[Carrier {
                        body: h.body,
                        feet,
                        more: super::reach_more(c, h.body),
                        reach: slots.reach_of(h.body),
                        grip: h.middle(),
                        hands: Some(h.hands),
                    }],
                    (x.pos, x.rot),
                )
            };
            let current = super::holds_on(tree, activity);
            let step = finish_step(&mut motion, current.as_ref(), &bodies, half, &reach, now);
            let Some(&(_, soul, intent)) = members.first() else {
                continue;
            };
            let word = (now, Actor::Soul(soul), Cause::Intent(intent));
            match step {
                FinishStep::Drop => {}
                FinishStep::Wait(r, first) => {
                    if first {
                        self.say_finish(tree, activity, load, r, now);
                    }
                    self.finishing_holds.insert(activity, motion);
                }
                FinishStep::Hold(held, r) => {
                    self.say_finish(tree, activity, load, r, now);
                    self.activities.next = tree.next();
                    if let Err(e) = self.activities.carry_grips(tree, activity, &held, word) {
                        eprintln!("worldd: a stalled raise's hold was not written: {e}");
                    }
                }
                FinishStep::Write(mut next, done) => {
                    self.activities.next = tree.next();
                    if done {
                        // Close the interpolation under its original phase/onset before changing phase. Both
                        // actual public field writes carry identical checked contacts at this same instant.
                        if let Err(r) = self.activities.carry_grips(tree, activity, &next, word) {
                            eprintln!("worldd: raise endpoint was not written: {r}");
                            self.finishing_holds.insert(activity, motion);
                            continue;
                        }
                        next.phase = grips::HELD.to_owned();
                        next.since = now;
                        next.until = None;
                    }
                    self.activities.next = tree.next();
                    match self.activities.carry_grips(tree, activity, &next, word) {
                        Ok(()) if done => {
                            self.stances.insert(activity);
                        }
                        Ok(()) => {
                            motion.last = next;
                            self.finishing_holds.insert(activity, motion);
                        }
                        Err(r) => {
                            eprintln!("worldd: raise completion was not written: {r}");
                            self.finishing_holds.insert(activity, motion);
                        }
                    }
                }
            }
        }
    }

    /// Says why a finishing hold of crew `activity` does not go on (#7757): `souls:carry-track` [`RAISE_HELD`] of its
    /// part `load`, why the refusal's name, on the world's own lines.
    fn say_finish(&mut self, tree: &mut Tree, activity: Id, load: Id, r: Refusal, now: Micros) {
        self.activities.next = tree.next();
        if let Err(e) = self.activities.carry_track(
            tree,
            activity,
            load,
            RAISE_HELD,
            (now, now),
            Some(r.name),
            (now, Actor::World, Cause::World),
        ) {
            eprintln!(
                "worldd: a stalled raise's hold was not said: {e} ({})",
                r.detail
            );
        }
    }

    /// One tick of every part on its way up or down, written on `tree`. See the module's notes.
    pub(super) fn raise_tick(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        town: &sim::walk::town::Town,
        now: Micros,
    ) {
        let crews: Vec<Id> = self.raising.keys().copied().collect();
        for activity in crews {
            let Some(mut ra) = self.raising.remove(&activity) else {
                continue;
            };
            let moving = ra.carry.is_some() && !ra.settling && !ra.parked;
            // Stopped held (FOR-FABLE 15), it waits for its crew: nothing is out for it.
            let over = if moving || ra.parked {
                ra.waited.clear();
                false
            } else {
                ra.waited.tick(now, || self.opened(now))
            };
            let done = match (moving, over) {
                (true, _) => match self.raise_step(tree, c, town, activity, &mut ra, now) {
                    Ok(done) => {
                        ra.failed = 0;
                        done
                    }
                    Err(e) => {
                        eprintln!("worldd: a raise's tick was not written: {e}");
                        ra.failed += 1;
                        // Given up after WAIT ticks in a row (#9144): said, and the part lowered from where it is
                        // as a restart lowers it; never left leaning with nobody holding it. The failure stays in the log.
                        if ra.failed > WAIT {
                            eprintln!(
                                "worldd: {}'s raise was given up: its ticks fail",
                                show(activity)
                            );
                            self.give_up(tree, c, activity, &mut ra, now);
                        }
                        false
                    }
                },
                // A take whose commit never came back: nothing was taken as far as the world knows; given up.
                (false, true) if ra.carry.is_none() => {
                    eprintln!(
                        "worldd: {}'s raise was given up: its take never came back",
                        show(activity)
                    );
                    if let Some(asm) = self.asm.as_mut() {
                        asm.ended(activity);
                    }
                    true
                }
                // A part stood up whose commit never came back: laid down again.
                (false, true) => {
                    ra.settling = false;
                    ra.up = false;
                    ra.walking = false;
                    ra.waited.clear();
                    unslide(&mut ra, now);
                    self.turned_back(tree, activity, &mut ra, "souls:raise-refused", now);
                    false
                }
                (false, false) => false,
            };
            if !done {
                self.raising.insert(activity, ra);
            }
        }
    }

    /// One tick of one part; whether it has been laid down and let go (its way is over).
    fn raise_step(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        town: &sim::walk::town::Town,
        activity: Id,
        ra: &mut Raising,
        now: Micros,
    ) -> R<bool> {
        #[cfg(debug_assertions)]
        if ra.up && ra.r < test_fails_below() {
            return Err(refusal(
                "test-raise-tick-fails",
                "WORLDD_TEST_RAISE_FAILS_BELOW_MM",
            ));
        }
        let ground = ra.ground;
        let on = |c: &Controller, b: Id| {
            stands(c, b)
                .ok()
                .filter(|(g, _)| *g == ground)
                .map(|(_, p)| p)
        };
        let (lf, ff) = (on(c, ra.lifter), on(c, ra.footer));
        // Every one of its crew where it stands (#9152), in the order of [`Raising::bodies`]; none when one is off its
        // ground.
        let feet = ra.feet(c);
        // A raise whose carrier no longer reaches its hold turns back: the part is laid down where it lay.
        let reaches = match &feet {
            Some(feet) => out_of_reach(&ra.carriers(feet)?, ra.geo.node(ra.r)?).is_ok(),
            None => false,
        };
        // On its slide into its slot (at most 0.15 m, its crew stepping with it) the raise's own geometry is not where the
        // part is: the reach is not judged against it.
        if ra.up && !reaches && ra.slide.is_none() {
            ra.up = false;
            ra.walking = false;
            ra.still = 0;
            self.turned_back(tree, activity, ra, "souls:carrier-out-of-reach", now);
        }
        // #8500: nothing turns through a body. The part waits, and goes on from here once its arc is clear.
        let waits = self.arc_waits(tree, c, activity, ra, now)?;
        if ra.parked {
            return Ok(false);
        }
        // One of its crew that stands in the arc before it is walked is sent out beside the part first, the rest where
        // they are: a lifter straight out to its own line, the footer to its place beside the base.
        if let Some(b) = ra.blocked.as_mut().filter(|b| !b.sent && !ra.walking)
            && let Some(at) = on(c, b.body)
        {
            let class = super::body_class(c, b.body);
            let place = match b.body == ra.lifter {
                true => Some(ra.lead),
                false => ra.more.iter().find(|l| l.body == b.body).map(|l| l.place),
            };
            let out = match place {
                Some(p) => Some(ra.geo.place_at(p, ra.geo.r_at(p, at), class)),
                None if b.body == ra.footer => Some(ra.geo.footer_for(class)),
                None => None,
            };
            if let Some(out) = out
                && way_is_ground(c, town, ra.ground, b.body, at, out)
            {
                // At its own feet's height: the place reads the part's foot's, which may still be off the ground.
                let out = Vec3 { y: at.y, ..out };
                let track = Track {
                    link: None,
                    line: vec![super::root_at(c, b.body, out)?],
                    speed: PACE,
                    to: ra.ground,
                    arrive: None,
                    hold: false,
                };
                c.carry_on(b.body, track)?;
                b.sent = true;
            }
        }
        let end = ra
            .geo
            .place_at(ra.lead, ra.goal(), super::body_class(c, ra.lifter));
        // The world walks the lifter beside the part, from where it is, over ground it stands on. Every walk of the crew
        // here is at the walker's own feet's height (level ground, as a rack stands on): the part's foot may still be
        // held above the ground it is to stand on, and one walked up to it stands on nothing when the part is seated.
        if !ra.walking
            && ra.blocked.is_none()
            && let Some(l) = lf
            && way_is_ground(c, town, ra.ground, ra.lifter, l, end)
        {
            // #9152: each lifter walks as much slower than [`PACE`] as its way beside the part is shorter than the
            // part is long, so every one of them is beside its own hold as the part turns at the pace it always did.
            let height = i128::from(ra.geo.spec.height.max(1));
            let pace = |place: Place| {
                let own = i128::from((place.lying - place.standing).abs());
                i64::try_from(i128::from(PACE) * own / height)
                    .unwrap_or(PACE)
                    .clamp(1, PACE)
            };
            let track = Track {
                link: None,
                line: vec![super::root_at(c, ra.lifter, Vec3 { y: l.y, ..end })?],
                speed: pace(ra.lead),
                to: ra.ground,
                arrive: None,
                hold: false,
            };
            match c.carry_on(ra.lifter, track) {
                Ok(()) => ra.walking = true,
                Err(e) => eprintln!(
                    "worldd: {} was not walked beside its part: {e}",
                    show(ra.lifter)
                ),
            }
            // And the footer the step to its own place beside the base, so that both stand clear of the ground the
            // part takes when it stands; one with no ground straight there stays where it is.
            let place = ra.geo.footer_for(super::body_class(c, ra.footer));
            if let Some(f) = ff
                && apart(f, place) > 0
                && way_is_ground(c, town, ra.ground, ra.footer, f, place)
            {
                let track = Track {
                    link: None,
                    line: vec![super::root_at(c, ra.footer, Vec3 { y: f.y, ..place })?],
                    speed: PACE,
                    to: ra.ground,
                    arrive: None,
                    hold: false,
                };
                if let Err(e) = c.carry_on(ra.footer, track) {
                    eprintln!(
                        "worldd: {} was not walked to the foot: {e}",
                        show(ra.footer)
                    );
                }
            }
            // #9152: and each further lifter beside its own post to where its place ends. One with no ground
            // straight there stays where it is, and the raise turns back when it no longer reaches.
            for l in ra.more.clone() {
                let to = ra
                    .geo
                    .place_at(l.place, ra.goal(), super::body_class(c, l.body));
                let Some(at) = on(c, l.body) else {
                    continue;
                };
                if apart(at, to) == 0 || !way_is_ground(c, town, ra.ground, l.body, at, to) {
                    continue;
                }
                let speed = pace(l.place);
                let track = Track {
                    link: None,
                    line: vec![super::root_at(c, l.body, Vec3 { y: at.y, ..to })?],
                    speed,
                    to: ra.ground,
                    arrive: None,
                    hold: false,
                };
                if let Err(e) = c.carry_on(l.body, track) {
                    eprintln!(
                        "worldd: {} was not walked beside its part: {e}",
                        show(l.body)
                    );
                }
            }
        }
        if waits {
            if let Some(feet) = &feet {
                face_holds(c, &ra.carriers(feet)?, ra.geo.node(ra.r)?);
            }
            return Ok(false);
        }
        // The part follows its lifter, only ever the way it is going, a step a tick at most. With no lifter on its
        // ground it goes on by itself: never left part way.
        ra.driven |= ra.still >= STILL;
        let want = match lf {
            Some(l) if apart(l, end) <= NEAR || ra.driven => ra.goal(),
            Some(l) => ra.geo.r_at(ra.lead, l),
            None => ra.goal(),
        };
        let want = if ra.up {
            want.min(ra.r)
        } else {
            want.max(ra.r)
        };
        let next = match want == ra.r {
            true => ra.r,
            false => ra.geo.spec.toward(ra.r, want),
        };
        let step = next - ra.r;
        ra.still = if step == 0 {
            ra.still.saturating_add(1)
        } else {
            0
        };
        if step != 0 {
            // Written first: a sample not written leaves the part where its last sample has it.
            let (p, q) = ra.geo.node(next)?;
            if let Some(carry) = ra.carry.as_mut() {
                carry.turn_to(tree, now, p, q)?;
                self.activities
                    .stream
                    .extend(carry.log.parts.drain(..).flatten());
            }
            ra.r = next;
            let phase = if ra.up { RAISE } else { LOWER };
            let hands = self.raise_holds(ra, phase)?;
            self.activities.next = tree.next();
            let word = if ra.by == (activity, activity) {
                self.member_recovery_word(tree, activity, ra.lifter, now)
            } else {
                (now, Actor::Soul(ra.by.1), Cause::Intent(ra.by.0))
            };
            self.activities.carry_grips(tree, activity, &hands, word)?;
        }
        // Each carrier faces its hold.
        if let Some(feet) = &feet {
            face_holds(c, &ra.carriers(feet)?, ra.geo.node(ra.r)?);
        }
        if ra.r != ra.goal() {
            return Ok(false);
        }
        let (p, q) = ra.geo.node(ra.r)?;
        if !ra.up {
            // Lying: put where it lies and let go, as a carry sets its load down.
            let transfer = self
                .mint
                .mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
            if let Some(carry) = ra.carry.as_mut() {
                carry.rest_at(tree, now, ra.ground, p, q, transfer)?;
                self.activities
                    .stream
                    .extend(carry.log.parts.drain(..).flatten());
            }
            let word = self.member_recovery_word(tree, activity, ra.lifter, now);
            // It is down: from here nothing keeps its crew. A word not said is said so on the world's own lines.
            self.activities.next = tree.next();
            if let Err(e) = self.activities.carry_track(
                tree,
                activity,
                ra.part,
                "souls:lowered",
                (ra.since, now),
                None,
                word,
            ) {
                eprintln!("worldd: a lowered part was not said lowered: {e}");
            }
            if let Err(e) = regrip(
                &mut self.activities,
                tree,
                activity,
                grips::RELEASED,
                None,
                word,
            ) {
                eprintln!("worldd: a lowered part's holds were not let go: {e}");
            }
            if let Some(asm) = self.asm.as_mut() {
                asm.ended(activity);
            }
            return Ok(true);
        }
        // Standing, raised into a slot: it slides there first, a sample a tick, at a set-in's pace (#5067).
        if let Some((bay, k, slot)) = ra.into {
            let starts = ra.slide.is_none();
            let (from, to, t0, t1) = ra.slide.unwrap_or_else(|| {
                let d = |a: i64, b: i64| i128::from(a - b).pow(2);
                let far = (d(p.x, slot.0.x) + d(p.y, slot.0.y) + d(p.z, slot.0.z)).isqrt();
                let span = crate::assembly::set_in_time(i64::try_from(far).unwrap_or(i64::MAX));
                ((p, q), slot, now, now + span)
            });
            // Its crew steps with it, as far as it slides, each over ground its body stands on: they stand where they
            // held it, beside its posts, when it is seated.
            if starts {
                let (dx, dz) = (to.0.x - from.0.x, to.0.z - from.0.z);
                let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
                let speed = i64::try_from(far * 1_000_000 / i128::from((t1 - t0).max(1)))
                    .unwrap_or(PACE)
                    .max(1);
                let Some(feet) = &feet else {
                    ra.up = false;
                    ra.walking = false;
                    self.turned_back(tree, activity, ra, "souls:carrier-out-of-reach", now);
                    return Ok(false);
                };
                let carriers = ra.carriers(feet)?;
                let goal = |at: Vec3| Vec3::new(at.x + dx, at.y, at.z + dz);
                let steps: Vec<bool> = carriers
                    .iter()
                    .map(|h| {
                        far > 0 && way_is_ground(c, town, ra.ground, h.body, h.feet, goal(h.feet))
                    })
                    .collect();
                if !slide_reaches(&carriers, from, to, &steps)?
                    || carriers
                        .iter()
                        .any(|h| c.carrying(h.body).is_some() || c.gliding_to(h.body).is_some())
                {
                    ra.up = false;
                    ra.walking = false;
                    self.turned_back(tree, activity, ra, "souls:carrier-out-of-reach", now);
                    return Ok(false);
                }
                let mut tracks = Vec::new();
                for (h, walk) in carriers.into_iter().zip(steps) {
                    if walk {
                        let track = Track {
                            link: None,
                            line: vec![super::root_at(c, h.body, goal(h.feet))?],
                            speed,
                            to: ra.ground,
                            arrive: None,
                            hold: false,
                        };
                        tracks.push((h.body, track));
                    }
                }
                for (body, track) in tracks {
                    c.carry_on(body, track)?;
                }
                ra.slide = Some((from, to, t0, t1));
            }
            // A slot can turn as well as translate. A carrier may also have
            // been unable to step with it. Judge both contacts at the real feet
            // before writing any sample, including the seating itself.
            let pose = if now < t1 {
                sim::activity::carry::between(from, to, (t0, t1), now)?
            } else {
                to
            };
            let reached = match &feet {
                Some(feet) => out_of_reach(&ra.carriers(feet)?, pose).is_ok(),
                None => false,
            };
            if !reached {
                let last = ra
                    .carry
                    .as_ref()
                    .and_then(|c| c.track.last())
                    .map_or(t0, |t| t.0.max(t0));
                ra.up = false;
                ra.walking = false;
                unslide(ra, last);
                self.turned_back(tree, activity, ra, "souls:carrier-out-of-reach", now);
                return Ok(false);
            }
            if let Some(carry) = ra.carry.as_mut() {
                carry.turn_to(tree, now, pose.0, pose.1)?;
                self.activities
                    .stream
                    .extend(carry.log.parts.drain(..).flatten());
            }
            if now < t1 {
                return Ok(false);
            }
            let asm = self
                .asm
                .as_mut()
                .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
            let put = asm.settle_into(
                tree,
                &self.activities,
                &mut self.mint,
                now,
                ra.by,
                activity,
                ra.part,
                (bay, k, to.0, to.1),
                ra.ground,
                (ra.geo.foot.y, ra.reach),
                &|b| body_room(c, b),
            );
            match put {
                Ok(()) => ra.settling = true,
                Err(e) => {
                    eprintln!("worldd: {} was not seated as it stood: {e}", show(ra.part));
                    ra.up = false;
                    ra.walking = false;
                    unslide(ra, now);
                    self.turned_back(tree, activity, ra, "souls:raise-refused", now);
                }
            }
            return Ok(false);
        }
        // Standing: put on the ground at its foot with its crew holding it.
        let asm = self
            .asm
            .as_mut()
            .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        let put = asm.settle(
            tree,
            &self.activities,
            &mut self.mint,
            now,
            ra.by,
            activity,
            ra.part,
            ra.ground,
            (p, q),
            ra.up,
            (ra.geo.foot.y, ra.reach),
            &|b| body_room(c, b),
        );
        match put {
            Ok(()) => ra.settling = true,
            Err(e) => {
                eprintln!("worldd: {} was not stood up: {e}", show(ra.part));
                ra.up = false;
                ra.walking = false;
                self.turned_back(tree, activity, ra, "souls:raise-refused", now);
            }
        }
        Ok(false)
    }
}

/// #9144: a debug build's failing raise, as the seat delay and the part barrier are a debug build's (`serve.rs`): with
/// `$WORLDD_TEST_RAISE_FAILS_BELOW_MM` set, every tick of a part on its way up fails, writing nothing, once its lifter is
/// nearer its base than that many mm, so a test can drive a raise given up part way. Unset, no tick fails.
#[cfg(debug_assertions)]
fn test_fails_below() -> i64 {
    static BELOW: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *BELOW.get_or_init(|| {
        std::env::var("WORLDD_TEST_RAISE_FAILS_BELOW_MM")
            .ok()
            .and_then(|s| s.parse::<i64>().ok())
            .map_or(i64::MIN, |mm| mm.saturating_mul(1000))
    })
}

/// `raise.not-at-slot`'s words for a part whose foot is `off` µm from slot `k` of `bay` and turned `cos` thousandths
/// from the slot's turn, `turn_mdeg` from the bay's frames: how far and how turned, then the step, which
/// `replica::intents::answer_detail` keeps whole when the words are cut (#9085).
fn not_at_slot(part: Id, k: u64, bay: Id, off: i64, cos: i128, turn_mdeg: i64) -> String {
    format!(
        "{}'s foot is {} mm from slot {k} of {} (at most {} mm), turned {cos} thousandths from its turn (at least \
         {INTO_COS}); next: lay it with its foot at the slot, {}",
        show(part),
        off / 1000,
        show(bay),
        INTO_NEAR / 1000,
        match turn_mdeg {
            0 => "its face as the bay's frames face".to_owned(),
            t =>
                format!("its face as the slot faces: turned {t} millidegrees from the bay's frames"),
        }
    )
}

#[cfg(test)]
mod not_at_slot_tests {
    use super::*;
    use replica::ids::Scope;

    /// #8500: a plain post (no rack's part) tilts about its foot past bodies on open ground. Raised and lowered with its
    /// two carriers at their places it meets nobody. A third body 1.5 m out along it is met before the post comes down to
    /// its head, and is named; one 1 m off its side is not met; a carrier that stands in its line is named too.
    #[test]
    fn i8500_a_post_is_stopped_above_a_body_in_its_arc() {
        use replica::bodies::{Class, Family, Resource};
        use replica::encode::Name;
        use replica::kinds::sizes::{Build, Size};
        use replica::pose::{Frame, Pose, Support};
        use sim::activity::carry::Load;

        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let (tree, ground) = (&imported.tree, imported.nodes["ground"]);
        let entry = replica::rules::json::parse(
            r#"{"geometry":{"bounds_mm":[100,3000,100]},"points":{"foot":{"role":"contact","at_mm":[0,0,0]},
                "low":{"role":"grip","at_mm":[0,600,0]},"high":{"role":"grip","at_mm":[0,2400,0]}}}"#,
        )
        .unwrap();
        let (load, spec) = (Load::of(&entry).unwrap(), Spec::of(&entry).unwrap());
        // The box judged is the one a carry of the same entry has.
        assert_eq!(
            (load.half, load.middle),
            (
                Vec3::new(spec.half_width, spec.height / 2, spec.half_thick),
                Vec3::new(0, spec.height / 2, 0)
            )
        );
        let square = vec![
            [-20_000, 0, -20_000],
            [20_000, 0, -20_000],
            [20_000, 0, 20_000],
            [-20_000, 0, 20_000],
        ];
        let floor = sim::mover::Surface::new(
            ground,
            vec![sim::ground::Piece {
                outline: vec![square.clone()],
                vertices: square,
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: sim::gaits::Ground::Dry,
            }],
        );
        let id = |n| Id::new(replica::ids::Scope([0x85; 16]), n).unwrap();
        // Standing at the origin, laid toward +z (its own front).
        let geo = Raise::down(spec, Vec3::ZERO, Quat::IDENTITY, None, Vec3::new(M, 0, 0)).unwrap();
        let bodies = |feet: &[Vec3]| {
            let mut c = Controller::new();
            for (k, at) in feet.iter().enumerate() {
                let pose = Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position: *at,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                };
                let placed = floor
                    .place_built(
                        id(k as u64 + 1),
                        pose.frame,
                        *at,
                        Quat::IDENTITY,
                        Build::STANDARD,
                    )
                    .unwrap();
                let leg = |s: &str| Resource {
                    name: Name::new(s).unwrap(),
                    class: Class::Locomotion,
                    slot: None,
                };
                let family = Family {
                    name: Name::new("souls:humanoid").unwrap(),
                    resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
                };
                c.add_built(family, placed, Build::STANDARD).unwrap();
            }
            c
        };
        // The part's way from `r` to `goal`, a sample at a time: how far it comes, and who stops it.
        let way = |feet: &[Vec3], mut r: i64, goal: i64| {
            let c = bodies(feet);
            let places = carry_room::PlacesAt::new();
            while r != goal {
                let next = spec.toward(r, goal);
                let samples = [geo.node(r).unwrap(), geo.node(next).unwrap()];
                if let Some(b) =
                    body_in_arc(tree, &c, ground, &spec, samples, &places, &[]).unwrap()
                {
                    return (r, Some(b));
                }
                r = next;
            }
            (r, None)
        };
        let (h, crew) = (
            spec.height,
            [geo.lifter_at(0), geo.footer_for(Size::Standard)],
        );
        assert_eq!(way(&crew, 0, h), (h, None), "its carriers beside its foot");
        assert_eq!(
            way(&[geo.lifter_at(h), crew[1]], h, 0),
            (0, None),
            "and on its way up"
        );
        let aside = Vec3::new(M, 0, 1_500_000);
        assert_eq!(
            way(&[crew[0], crew[1], aside], 0, h),
            (h, None),
            "a body off its side"
        );
        let ahead = Vec3::new(0, 0, 1_500_000);
        let (r, met) = way(&[crew[0], crew[1], ahead], 0, h);
        assert_eq!(met, Some(id(3)), "the body it would come down on");
        // The post's under side over the edge of that body nearest its foot, µm above the ground.
        let near = ahead.z - Build::STANDARD.size.radius_mm() * 1000;
        let [lean, rise] = spec.tilt(r).map(i128::from);
        let over = (i128::from(near) * rise - i128::from(spec.half_thick * M)) / lean.max(1);
        assert!(
            r > 0 && over >= i128::from(Build::STANDARD.height_mm * 1000),
            "it leans, stopped above that body's head: {over} µm at r {r}"
        );
        let (_, met) = way(&[Vec3::new(0, 0, 600_000), crew[1]], h, 0);
        assert_eq!(met, Some(id(1)), "a carrier in its line");
    }

    /// #8500: a part held where it leans, somebody seated under it: a lowering asked again is refused at once, naming
    /// that body, and nothing is said or moved, however often it is asked. Somebody in a place whose point is not known
    /// (#9097) stops nothing: the lowering begins.
    #[test]
    fn i8500_a_lowering_over_a_seated_body_is_refused_before_it_begins() {
        for known in [true, false] {
            let (mut e, mut tree, mut c, mut a) = super::super::turning::support_tests::fixture(
                Some(Vec3::new(8 * M, 0, 0)),
                400_000,
            );
            let activity = a.target.unwrap();
            let crew: Vec<Id> = e
                .activities
                .members(activity)
                .unwrap()
                .iter()
                .map(|m| m.body)
                .collect();
            let third = c.ids().find(|b| !crew.contains(b)).unwrap();
            let ground = c.body(third).unwrap().pose.frame.node;
            let part = e.carries[&activity].board;
            // A place its ground's entry gives a point for, 5 m off, 0.45 m up; and one nothing gives a point for.
            let on = tree.node(tree.handle(ground).unwrap()).unwrap();
            let kind = plain(on.kind().as_str()).to_owned();
            let entry = format!(
                r#"{{"{}":{{"points":{{"by":{{"at_mm":[5000,0,600]}}}},"slots":{{"by":{{"admits":"body",
                    "at_mm":[5000,450,0],"stand":"by"}}}}}}}}"#,
                kind
            );
            *e.seat_entries.write().unwrap() =
                std::sync::Arc::new(replica::rules::json::parse(&entry).unwrap());
            let node = ground;
            let slot = if known {
                (0..4)
                    .find(|n| (e.slot_points())(&tree, ground, *n).is_some())
                    .expect("its entry gives the point")
            } else {
                999
            };
            let legs = replica::bodies::SkillShape {
                name: replica::encode::Name::new("souls:sit").unwrap(),
                claims: vec![replica::bodies::Want::All(
                    replica::bodies::Class::Locomotion,
                )],
                blocks: Vec::new(),
                cancelled_by: Vec::new(),
            };
            let driver = c.claim(third, &legs).unwrap();
            let frame = replica::pose::Frame {
                node,
                slot: Some(slot),
            };
            c.slot_in(third, driver, frame, 0).unwrap();
            let places = carry_room::places_at(&tree, &c, Some(&*e.slot_points()), 0);
            assert_eq!(places[&(node, slot)].is_some(), known);
            // The part's foot 0.9 m short of that place, leaning low over it.
            let foot = Vec3::new(5 * M, 0, -900_000);
            let spec = Spec {
                height: 2_438_000,
                half_width: 500_000,
                half_thick: 40_000,
                crew: 2,
                symmetric: false,
            };
            let geo = Raise::down(
                spec,
                foot,
                Quat::IDENTITY,
                None,
                Vec3::new(foot.x + M, 0, foot.z),
            )
            .unwrap();
            // As far down as it comes before it meets that body, were its place known.
            let mut r = 0;
            if known {
                loop {
                    let next = spec.toward(r, spec.height);
                    let two = [geo.node(r).unwrap(), geo.node(next).unwrap()];
                    let met = body_in_arc(&tree, &c, ground, &spec, two, &places, &[]).unwrap();
                    if met == Some(third) {
                        break;
                    }
                    assert_ne!(next, spec.height, "it never comes down on the seated body");
                    r = next;
                }
            } else {
                r = spec.height / 2;
            }
            let town = super::super::turning::support_tests::town(&e, &tree, &a);
            let carry = e.carries.remove(&activity);
            e.raising.insert(
                activity,
                Raising {
                    geo,
                    part,
                    ground,
                    lifter: crew[0],
                    footer: crew[1],
                    up: false,
                    r,
                    by: (a.id, a.soul),
                    reach: 0,
                    carry,
                    walking: false,
                    settling: false,
                    still: 0,
                    driven: false,
                    waited: Out::default(),
                    failed: 0,
                    since: 0,
                    grip: ("foot".to_owned(), Vec3::ZERO),
                    into: None,
                    slide: None,
                    parked: true,
                    given_up: false,
                    again: 0,
                    blocked: None,
                    lead: Place::lead(&spec),
                    more: Vec::new(),
                },
            );
            a.verb = Verb::Lower;
            a.params.clear();
            e.activities.stream.clear();
            for _ in 0..3 {
                let asked = e.raise_act(&mut tree, &c, &Slots::default(), &town, &a, 0);
                if known {
                    let no = asked.expect_err("somebody sits under it");
                    assert_eq!(no.name, LOWER_BLOCKED_REFUSAL);
                    assert!(no.detail.contains(&show(third)), "{}", no.detail);
                    assert!(e.raise_parked(activity), "held as it was");
                    assert!(e.activities.stream.is_empty(), "nothing said");
                    continue;
                }
                asked.expect("nobody known to be in its way");
                assert!(!e.raise_parked(activity), "it goes down");
                break;
            }
            if !known {
                continue;
            }
            // Somebody in a closed container is never named (#8998): the container is, here the one the seat is on.
            e.closed.insert(kind);
            let names = |words: &str| (words.contains(&show(ground)), words.contains(&show(third)));
            let asked = e.raise_act(&mut tree, &c, &Slots::default(), &town, &a, 0);
            assert_eq!(names(&asked.unwrap_err().detail), (true, false));
            let mut ra = e.raising.remove(&activity).unwrap();
            ra.parked = false;
            ra.blocked = Some(Blocked {
                body: third,
                ticks: SAID_AFTER,
                said: true,
                sent: false,
            });
            let word = (RAISE_WAITS, ARC_BLOCKED, Some(third));
            e.say_arc(&mut tree, activity, &ra, word, 0);
            e.held_over(&mut tree, activity, &ra, third, 0);
            e.raising.insert(activity, ra);
            let waits = e.raise_waits_for(&tree, activity).unwrap();
            assert_eq!(names(&waits.refusal.detail), (true, false));
            let tested = sim::activity::Tested::AtRest {
                thing: Some(ground),
                loose: false,
            };
            assert_eq!(waits.tested, Some(tested));
            let said: Vec<_> = (e.activities.stream.iter())
                .flat_map(|e| e.events.iter().flatten())
                .filter_map(|v| v.fields.get(&7).cloned())
                .collect();
            assert_eq!(said, [ground.to_value(), ground.to_value()]);
        }
    }

    /// #9085: with six-digit ids, a negative turn and a five-digit distance, `raise.not-at-slot`'s words are over the
    /// 240 bytes an answer carries; the answer keeps the step, with the turn to lay the part at, whole.
    #[test]
    fn i9085_a_long_not_at_slot_keeps_its_turn() {
        let id = |n| Id::new(Scope([0xab; 16]), n).unwrap();
        let words = not_at_slot(id(123_456), 2, id(654_321), 12_345_000, -999, -135_000);
        assert!(words.len() > replica::intents::DETAIL_MOST, "{words}");
        let said = replica::intents::answer_detail(&words).unwrap();
        assert!(said.len() <= replica::intents::DETAIL_MOST, "{said}");
        assert!(
            said.ends_with(
                "…; next: lay it with its foot at the slot, its face as the slot faces: turned -135000 \
                 millidegrees from the bay's frames"
            ),
            "{said}"
        );
        assert!(
            said.starts_with("ab:123456's foot is 12345 mm from slot 2 of ab:654321"),
            "{said}"
        );
    }
}

#[cfg(test)]
mod out_tests {
    use super::*;

    const TICK: Micros = 50_000;

    /// The tick (counted from the wait's first, 0) at which a wait that starts at world time `start` is over, the
    /// clock standing at `clock` then.
    fn over_at(start: Micros, clock: Micros) -> i64 {
        let mut out = Out::default();
        let mut asked = 0;
        let n = (0..100_000)
            .find(|n| {
                out.tick(start + n * TICK, || {
                    asked += 1;
                    clock
                })
            })
            .expect("a wait always ends");
        assert_eq!(asked, 1, "the clock is read once, at the wait's first tick");
        n
    }

    /// #8305: on time a commit is waited for [`WAIT`] ticks, as it always was: over at the tick after them.
    #[test]
    fn i8305_on_time_a_commit_is_waited_for_its_ticks() {
        assert_eq!(over_at(1_000_000, 1_000_000), i64::from(WAIT));
        // A clock that reads behind the tick (never so on a served world) counts as on time.
        assert_eq!(over_at(1_000_000, 0), i64::from(WAIT));
    }

    /// #8305: in a world behind its clock the wait is over at the first tick that starts as long past where the clock
    /// stood as the wait's ticks last: here 30 s behind, 600 ticks more. A replay given the same reading (the
    /// recorder's `Late` input) ends it at the same tick; one without it ends it where a world on time would, 600
    /// ticks earlier: the input decides the tick.
    #[test]
    fn i8305_behind_its_clock_a_commit_is_waited_for_from_where_the_clock_stood() {
        let (start, behind) = (1_000_000, 30_000_000);
        let live = over_at(start, start + behind);
        assert_eq!(live, i64::from(WAIT) + behind / TICK);
        assert_eq!(over_at(start, start + behind), live, "replayed with it");
        assert_eq!(over_at(start, start), i64::from(WAIT), "replayed without");
        // The work had ten seconds of the clock: the tick it is given up at starts that long past it.
        assert_eq!(start + live * TICK, start + behind + i64::from(WAIT) * TICK);
    }

    /// A wait that ended (its commit back) and starts again reads the clock again.
    #[test]
    fn i8305_a_new_wait_reads_the_clock_again() {
        let mut out = Out::default();
        assert!(!out.tick(0, || 30_000_000));
        out.clear();
        let n = (1..100_000)
            .find(|n| out.tick(n * TICK, || n * TICK))
            .unwrap();
        assert_eq!(n, 1 + i64::from(WAIT), "on time now: its ticks and no more");
    }
}

#[cfg(test)]
mod take_tests {
    use super::*;
    use replica::ids::Scope;

    /// #10418: a take that is tried again for another map uses up nothing of the wait for it, however many tries it
    /// needs. Once its raise is given up it is not written: nothing would go on with the part, and its crew would hold it
    /// for ever. Nor does its refusal end what its crew asked for since.
    #[test]
    fn i10418_a_take_keeps_its_raise_between_tries_and_is_not_written_without_it() {
        let place = Some(Vec3::new(8 * M, 0, 0));
        let (mut e, tree, _, a) = super::super::turning::support_tests::fixture(place, 400_000);
        let activity = a.target.unwrap();
        let part = e.carries.remove(&activity).unwrap().board;
        let crew: Vec<Id> = e.holders(activity);
        let spec = Spec {
            height: 2_438_000,
            half_width: 500_000,
            half_thick: 40_000,
            crew: 2,
            symmetric: false,
        };
        let toward = Vec3::new(M, 0, 0);
        let geo = Raise::down(spec, Vec3::ZERO, Quat::IDENTITY, None, toward).unwrap();
        let ra = Raising {
            geo,
            part,
            ground: activity,
            lifter: crew[0],
            footer: crew[1],
            up: true,
            r: 0,
            by: (a.id, a.soul),
            reach: 0,
            carry: None,
            walking: false,
            settling: false,
            still: 0,
            driven: false,
            waited: Out::default(),
            failed: 0,
            since: 0,
            grip: ("foot".to_owned(), Vec3::ZERO),
            into: None,
            slide: None,
            parked: false,
            given_up: false,
            again: 0,
            blocked: None,
            lead: Place::lead(&spec),
            more: Vec::new(),
        };
        e.raising.insert(activity, ra);
        let take = |act: Id| Ready {
            by: Some((act, a.soul)),
            activity,
            step: Step::Taken,
            effects: Vec::new(),
            holders: Vec::new(),
        };
        for _ in 0..3 {
            e.raising.get_mut(&activity).unwrap().waited.ticks = WAIT;
            e.retry(take(a.id), 0, &tree);
            assert_eq!(e.raising[&activity].waited.ticks, 0, "it came back");
        }
        assert!(e.ready_current(&take(a.id)).is_ok(), "its raise waits");
        // One of an act before this one, whose raise was given up.
        let before = take(Id::new(Scope([0x18; 16]), 1).unwrap());
        assert_eq!(
            e.ready_current(&before).unwrap_err().name,
            "part.turned-back"
        );
        e.part_committed(&before, false, 0, &tree, None);
        assert!(e.raising.contains_key(&activity), "this one goes on");
        e.raising.remove(&activity);
        assert_eq!(
            e.ready_current(&take(a.id)).unwrap_err().name,
            "part.turned-back"
        );
    }
}

#[cfg(test)]
pub(super) mod contact_tests {
    use super::*;
    use replica::ids::Scope;

    fn id(n: u64) -> Id {
        Id::new(Scope([1; 16]), n).unwrap()
    }

    /// The finishing hold of a part `half` its size in its own frame and `height` tall, raised with its lifter's hands
    /// near its top and its footer's near its foot: each hand slides along the part to where a standing part is held,
    /// never jumping in a tick, and a restart part way resumes from the published contacts and ends at the same holds.
    fn finishing_settles(half: Vec3, height: i64) {
        let from = Holds {
            load: id(1),
            phase: RAISE.to_owned(),
            since: 100,
            until: Some(100 + CONTACT_SETTLE),
            holds: vec![
                Hold {
                    body: id(2),
                    grip: "top".into(),
                    at: Vec3::ZERO,
                    hands: contact_pair(Vec3::new(half.x, 1_900_000, 0), height),
                },
                Hold {
                    body: id(3),
                    grip: "foot".into(),
                    at: Vec3::ZERO,
                    hands: contact_pair(Vec3::new(-half.x, 400_000, 0), height),
                },
            ],
        };
        assert_eq!(settled_contacts(&from, half, 0), from);
        let mut previous = from.clone();
        for elapsed in (50_000..=CONTACT_SETTLE).step_by(50_000) {
            let next = settled_contacts(&from, half, elapsed);
            for (a, b) in previous.holds.iter().zip(&next.holds) {
                for (p, q) in a.hands.iter().zip(b.hands) {
                    assert_eq!(
                        (p.x, p.z),
                        (q.x, q.z),
                        "hands stay on their side of the part"
                    );
                    assert!((p.y - q.y).abs() <= 50_000, "no contact jump in one tick");
                }
            }
            previous = next;
        }
        for hold in &previous.holds {
            assert_eq!(hold.hands.map(|p| p.y), grips::HOLD_HANDS);
        }
        let mid = settled_contacts(&from, half, 450_000);
        let restored = Holds::read(&Value::Map(mid.fields(id(4)).unwrap())).unwrap();
        assert_eq!(
            settled_contacts(&restored, half, 0),
            mid,
            "restart begins at the published contacts"
        );
        let finished = settled_contacts(&restored, half, CONTACT_SETTLE);
        assert_eq!(
            finished.holds, previous.holds,
            "restart reaches the same holds"
        );
    }

    #[test]
    fn finishing_contacts_stay_on_the_part_and_resume_without_a_jump() {
        finishing_settles(Vec3::new(609_500, 1_828_800, 38_000), 3_657_600);
    }

    /// #7757, racks first, never racks only: a deck beam (not a rack's part) raised by two, stood on its foot, from its
    /// own entry's size and raise: its finishing hold settles the same way.
    #[test]
    fn a_deck_beams_finishing_hold_settles_the_same_way() {
        let entry = replica::rules::json::parse(
            r#"{"format": "souls-entry/1", "kind": "test:deck_beam", "owner": "thing",
                "state": {"raise_crew": {"n": 29, "type": "int", "unit": "count", "default": 2,
                                         "audience": {"rule": "everyone"}}},
                "points": {"foot": {"at_mm": [0, 0, 0]}},
                "geometry": {"bounds_mm": [90, 3600, 140]}}"#,
        )
        .unwrap();
        let spec = Spec::of(&entry).expect("a raise");
        let half = Vec3::new(spec.half_width, spec.height / 2, spec.half_thick);
        finishing_settles(half, spec.height);
    }

    /// A finishing hold of two holders (ids 2 and 3) of part 1, its contacts as they are when the raise ends.
    fn finishing() -> (Finishing, Vec3) {
        let half = Vec3::new(609_500, 1_828_800, 38_000);
        let hold = |body: u64, x: i64, y: i64| Hold {
            body: id(body),
            grip: "g".into(),
            at: Vec3::ZERO,
            hands: contact_pair(Vec3::new(x, y, 0), 3_657_600),
        };
        let from = Holds {
            load: id(1),
            phase: RAISE.to_owned(),
            since: 100,
            until: Some(100 + CONTACT_SETTLE),
            holds: vec![hold(2, half.x, 1_900_000), hold(3, -half.x, 400_000)],
        };
        (Finishing::new(from, Some(100)), half)
    }

    /// #7757: a finishing hold goes on only while its crew's contacts are the ones it last wrote and a holder is left.
    /// Another act's contacts (a lower, a put, a leave) or every holder gone drops it, writing nothing; one holder gone,
    /// it goes on for the other.
    #[test]
    fn a_finishing_hold_is_dropped_once_its_contacts_are_not_its_own() {
        let ok = |_: &Hold| Ok(());
        let both = [id(2), id(3)];
        let (mut f, half) = finishing();
        let mut lowered = f.last.clone();
        lowered.phase = LOWER.to_owned();
        assert_eq!(
            finish_step(&mut f, Some(&lowered), &both, half, &ok, 200),
            FinishStep::Drop
        );
        let (mut f, half) = finishing();
        assert_eq!(
            finish_step(&mut f, None, &both, half, &ok, 200),
            FinishStep::Drop
        );
        let (mut f, half) = finishing();
        let last = f.last.clone();
        assert_eq!(
            finish_step(&mut f, Some(&last), &[], half, &ok, 200),
            FinishStep::Drop
        );
        let (mut f, half) = finishing();
        let last = f.last.clone();
        let FinishStep::Write(next, false) =
            finish_step(&mut f, Some(&last), &[id(2)], half, &ok, 200)
        else {
            panic!("one holder left goes on");
        };
        assert_eq!(
            next.holds.iter().map(|h| h.body).collect::<Vec<_>>(),
            [id(2)]
        );
        // A leaver's hold dropped from the node (as a leave does): the other's slides on from where it was.
        let (mut f, half) = finishing();
        let mut left = f.last.clone();
        left.holds.retain(|h| h.body == id(2));
        left.since = 150;
        left.until = None;
        let FinishStep::Write(next, false) =
            finish_step(&mut f, Some(&left), &[id(2)], half, &ok, 200)
        else {
            panic!("the one left slides on");
        };
        assert_eq!(next.holds.len(), 1);
        assert_eq!(next.holds[0].body, id(2));
        assert_ne!(next.holds[0].hands, left.holds[0].hands, "it moved on");
        // The same holds otherwise changed (moved, not dropped) are not its own.
        let (mut f, half) = finishing();
        let mut moved = f.last.clone();
        moved.holds.retain(|h| h.body == id(2));
        moved.holds[0].hands[0].y += 1;
        assert_eq!(
            finish_step(&mut f, Some(&moved), &[id(2)], half, &ok, 200),
            FinishStep::Drop
        );
    }

    /// #7757: a holder out of reach of the next contacts stops the slide: nothing is written, the reason is said on the
    /// first tick, and once in reach again it goes on. Past [`FINISH_STALL`] ticks it is held at the contacts it last
    /// wrote, with why: a stalled finish always ends, safe.
    #[test]
    fn a_stalled_finish_says_why_and_ends_held_where_it_was() {
        let out = |h: &Hold| {
            if h.body == id(3) {
                Err(refusal("part.grip-out-of-reach", "too far"))
            } else {
                Ok(())
            }
        };
        let both = [id(2), id(3)];
        let (mut f, half) = finishing();
        let last = f.last.clone();
        assert!(matches!(
            finish_step(&mut f, Some(&last), &both, half, &out, 200),
            FinishStep::Wait(r, true) if r.name == "part.grip-out-of-reach"
        ));
        assert!(matches!(
            finish_step(&mut f, Some(&last), &both, half, &out, 250),
            FinishStep::Wait(_, false)
        ));
        let ok = |_: &Hold| Ok(());
        // It goes on from where it stopped (100 µs into its slide at 200), its clock stood still while it waited.
        let FinishStep::Write(resumed, false) =
            finish_step(&mut f, Some(&last), &both, half, &ok, 300)
        else {
            panic!("in reach again, it goes on");
        };
        assert_eq!(f.stalled, 0, "in reach again, it goes on");
        assert_eq!(
            resumed.holds,
            settled_contacts(&last, half, 100).holds,
            "no jump by the time it waited"
        );
        assert_eq!(
            resumed.until,
            Some(200 + CONTACT_SETTLE),
            "its end moved on by the wait"
        );
        let mut step = FinishStep::Drop;
        for k in 0..=FINISH_STALL {
            step = finish_step(&mut f, Some(&last), &both, half, &out, 400 + i64::from(k));
        }
        let FinishStep::Hold(held, r) = step else {
            panic!("held past the bound: {step:?}");
        };
        assert_eq!(r.name, "part.grip-out-of-reach");
        assert_eq!(held.phase, grips::HELD);
        assert_eq!(held.until, None);
        assert_eq!(held.holds, last.holds, "held where its contacts last were");
    }

    #[test]
    fn neither_worker_is_sent_beyond_reach_to_clear_the_post() {
        use replica::kinds::sizes::Size::{Giant, Large};
        let pair = [(id(1), Large), (id(2), Large)];
        check_sides(&pair).unwrap();
        for i in [0, 1] {
            let mut crew = pair;
            crew[i].1 = Giant;
            let r = check_sides(&crew).unwrap_err();
            assert_eq!(r.name, "part.grip-out-of-reach");
            assert!(r.detail.starts_with(&show(pair[i].0)));
            assert!(r.detail.contains("another worker"));
        }
    }

    /// #9142: four take a 6 m part down: who holds it at its ends stays there, the other two go beside them, half a
    /// metre toward where it is laid, each on the side it comes from. Whoever is missing, the place left open is
    /// filled, and one too wide to reach from there is given another place.
    #[test]
    fn i9142_those_who_come_to_take_a_part_down_stand_beside_those_who_hold_it() {
        use replica::kinds::sizes::Size::{self, Giant, Large, Standard};
        use sim::activity::carry::raise::{FILE, SIDE};
        let spec = Spec {
            height: 6_096_000,
            half_width: 609_500,
            half_thick: 38_000,
            crew: 4,
            symmetric: true,
        };
        let grips: Vec<grips::Grip> = [300_000, 2_498_000, 3_598_000, 5_965_000]
            .iter()
            .map(|y| grips::Grip {
                name: format!("grip_{y}"),
                at: Vec3::new(0, *y, 0),
                along: *y,
                hand_offsets: None,
            })
            .collect();
        let end = spec.half_width + SIDE;
        let held = spec.half_width + grips::HOLD_STAND;
        let share = |toward: i64, crew: &[(Size, Vec3, bool)]| {
            let at = (id(1), Vec3::ZERO, Quat::IDENTITY);
            let mut to = down_stations((spec, &grips), at, [0, toward], crew)?;
            to.sort_by_key(|(k, _)| *k);
            Ok::<_, Refusal>(to.iter().map(|(_, p)| [p.x, p.z]).collect::<Vec<_>>())
        };
        let near = |got: &[[i64; 2]], want: &[[i64; 2]]| {
            assert_eq!(got.len(), want.len());
            for (g, w) in got.iter().zip(want) {
                let off = [g[0] - w[0], g[1] - w[1]].map(i64::abs);
                assert!(off.iter().all(|d| *d <= 10), "{got:?}, not {want:?}");
            }
        };
        let at = |x: i64, z: i64| Vec3::new(x, 0, z);
        let (minus, plus) = (
            (Standard, at(-held, 0), true),
            (Standard, at(held, 0), true),
        );
        for toward in [M, -M] {
            let step = FILE * toward.signum();
            for far in [[3 * M, 4 * M], [-3 * M, 4 * M], [5 * M, -4 * M]] {
                let crew = [
                    minus,
                    plus,
                    (Standard, at(far[0], far[1]), false),
                    (Standard, at(far[0] - 2 * M, far[1]), false),
                ];
                let got = share(toward, &crew).unwrap();
                near(&got[..2], &[[-end, 0], [end, 0]]);
                near(&got[2..], &[[end, step], [-end, step]]);
            }
            // One who held an end has left: the one who comes takes its place, and nobody else moves.
            let three = [
                minus,
                (Standard, at(-end, step), true),
                (Standard, at(end, step), true),
                (Standard, at(-4 * M, -3 * M), false),
            ];
            let got = share(toward, &three).unwrap();
            near(&got, &[[-end, 0], [-end, step], [end, step], [end, 0]]);
        }
        // A large one does not reach from the step aside: it holds an end, and who held that one steps aside for it.
        let wide = [
            minus,
            plus,
            (Large, at(3 * M, M), false),
            (Standard, at(-3 * M, M), false),
        ];
        let out = spec.half_width + Raise::side_for(Large);
        near(
            &share(M, &wide).unwrap(),
            &[[-end, 0], [end, FILE], [out, 0], [-end, FILE]],
        );
        // Two of a row move up by one: neither goes past the other to the place beyond it.
        let row = [
            (Standard, at(-end, 0), false),
            (Standard, at(-end, FILE), false),
            (Standard, at(end, 0), false),
            (Standard, at(end, -700_000), false),
        ];
        near(
            &share(M, &row).unwrap(),
            &[[-end, 0], [-end, FILE], [end, FILE], [end, 0]],
        );
        // One that reaches from none of the places has none.
        let giant = [
            minus,
            plus,
            (Standard, at(M, M), false),
            (Giant, at(0, M), false),
        ];
        assert_eq!(share(M, &giant).unwrap_err().name, "part.grip-out-of-reach");
        // Two are placed as they always were, five have no places.
        near(&share(M, &[minus, plus]).unwrap(), &[[-end, 0], [end, 0]]);
        let five = [minus, plus, minus, plus, minus];
        assert_eq!(share(M, &five).unwrap_err().name, "raise.crew-no-places");
    }

    #[test]
    fn both_ends_of_a_raise_keep_their_body_clear_and_both_hands_in_reach() {
        use replica::kinds::sizes::Size::{Large, Medium, Standard};
        for height in [2_438_000, 3_658_000] {
            let spec = Spec {
                height,
                half_width: 609_500,
                half_thick: 38_000,
                crew: 2,
                symmetric: true,
            };
            let lie = Quat::new(759_250_125, 759_250_125, 0, 0).unwrap();
            for side in [1, -1] {
                let geo = Raise::up(
                    spec,
                    Vec3::new(0, spec.half_thick, 0),
                    lie,
                    Vec3::new(side * M, 0, height),
                )
                .unwrap();
                for (lifter, footer) in [
                    (Standard, Standard),
                    (Medium, Medium),
                    (Large, Medium),
                    (Medium, Large),
                ] {
                    for (mut r, end) in [(height, 0), (0, height)] {
                        let mut walk = r;
                        for _ in 0..400 {
                            let feet = [geo.lifter_for(walk, lifter), geo.footer_for(footer)];
                            let want = if (end - walk).abs() <= NEAR {
                                end
                            } else {
                                walk
                            };
                            let next = spec.toward(r, want);
                            for sample in [r, next] {
                                let grips = geo.holds(sample).unwrap();
                                for (j, size) in [lifter, footer].into_iter().enumerate() {
                                    let distance = feet[j].x.abs() - spec.half_width;
                                    assert!(
                                        distance
                                            > (size.radius_mm() + sim::ground::CUT_ROOM + 1) * 1000
                                    );
                                    assert_eq!(
                                        feet[j].x.signum(),
                                        if j == 0 { side } else { -side }
                                    );
                                    let carrier = Carrier {
                                        body: id(j as u64 + 2),
                                        feet: feet[j],
                                        more: 0,
                                        reach: 1_950_000,
                                        grip: grips[j],
                                        hands: Some(contact_pair(grips[j], height)),
                                    };
                                    out_of_reach(&[carrier], geo.node(sample).unwrap()).unwrap();
                                }
                            }
                            if next == end {
                                r = next;
                                break;
                            }
                            r = next;
                            let step = PACE * sim::activity::carry::HOIST_TICK / M;
                            walk += (end - walk).clamp(-step, step);
                        }
                        assert_eq!(r, end);
                    }
                }
            }
        }
    }

    #[test]
    fn a_slot_turn_can_put_the_footer_out_of_reach_even_without_translation() {
        let grip = Vec3::new(-609_500, 400_000, 0);
        let foot = |x| Carrier {
            body: id(3),
            feet: Vec3::new(x, 0, 250_000),
            grip,
            more: 0,
            reach: 1_950_000,
            hands: Some(contact_pair(grip, 3_658_000)),
        };
        let origin = (Vec3::ZERO, Quat::IDENTITY);
        let reaches = |x, angle| {
            slide_reaches(
                &[foot(x)],
                origin,
                (Vec3::ZERO, Quat::from_yaw_mdeg(angle).unwrap()),
                &[false],
            )
            .unwrap()
        };
        let shifted = (Vec3::new(150_000, 0, 0), Quat::IDENTITY);
        assert!(slide_reaches(&[foot(-1_189_500)], origin, shifted, &[true]).unwrap());
        assert!(!slide_reaches(&[foot(-1_189_500)], origin, shifted, &[false]).unwrap());
        assert!(reaches(-1_249_500, 0));
        for side in [-1, 1] {
            assert!(reaches(-1_189_500, side * 5000));
        }
        // The old wider stance fails already at five degrees. Even a closer
        // stance must refuse the larger turn before anyone takes a step.
        for (x, angle) in [(-1_249_500, 5000), (-1_189_500, 14_000)] {
            assert_ne!(reaches(x, angle), reaches(x, -angle));
        }
    }

    #[test]
    fn raise_contact_pair_checks_the_upper_hand_before_accepting() {
        let p = Vec3::new(0, 1_900_000, 0);
        let carrier = Carrier {
            body: id(2),
            feet: Vec3::new(420_000, 0, 0),
            more: 0,
            reach: 1_950_000,
            grip: p,
            hands: Some(contact_pair(p, 3_657_600)),
        };
        assert_eq!(
            out_of_reach(&[carrier], (Vec3::ZERO, Quat::IDENTITY))
                .unwrap_err()
                .name,
            "part.grip-out-of-reach"
        );
    }
}
