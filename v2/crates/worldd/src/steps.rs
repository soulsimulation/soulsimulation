//! Steps authorized by a current activity membership. The next step is read from the world and its entry;
//! a member's join remains the cause of each world-authored move until that member leaves.

#[path = "steps/builds.rs"]
mod builds;
#[path = "steps/clearance.rs"]
mod clearance;
#[path = "steps/kept_off.rs"]
mod kept_off;
#[path = "steps/laying.rs"]
mod laying;
#[path = "steps/leaving.rs"]
mod leaving;
#[path = "steps/member_part.rs"]
mod member_part;
#[path = "steps/stations.rs"]
mod stations;
#[path = "steps/step_clear.rs"]
mod step_clear;
#[path = "steps/work.rs"]
mod work;

#[cfg(test)]
pub(crate) use kept_off::station_points;
use kept_off::{
    InTheWay, StandIn, Until, around_stations, behind, clear_place, in_turn, instead, laid,
    leads_to, off_given_up, off_place, on_build,
};
pub(crate) use kept_off::{KeptOff, comes_to, short_of_its_place};
pub(super) use kept_off::{StationOff, Turn, changes_hands};
#[cfg(test)]
use kept_off::{by_turn, stand_ins};
use leaving::{BRACING_MOST, BRACING_RESTS, UNSEAT_AGAIN};
pub use leaving::{PendingLeaveAnswer, append_member_leave_answers, pending_member_leave_answers};
#[cfg(test)]
use leaving::{leave_ids, parked_value, read_parked};
pub(super) use leaving::{leaves_kept_on, parked_leaves};
pub use step_clear::PutUp;
pub(super) use step_clear::{
    Choices, StepClear, Way, clear_of_way, loose_ways, off_way, own_outline, put_ways,
    step_clear_to, step_clear_where,
};
use step_clear::{
    Steps, beside_line, clear_of_lay, level_len, middle_of_lay, none_loose, stand_apart,
    stand_beside, upright_sides,
};

use super::*;

#[path = "engine/required_leave.rs"]
mod required_leave;
pub(super) use required_leave::Departures;
#[path = "engine/asks_aside.rs"]
mod asks_aside;
pub(super) use asks_aside::AskedAside;
#[path = "engine/carried_aside.rs"]
mod carried_aside;
use carried_aside::Because;
pub(super) use carried_aside::{Aside, Turns};
#[path = "engine/lies_there.rs"]
mod lies_there;
pub(super) use lies_there::{Lies, OwnWay};
#[path = "engine/quiet.rs"]
mod quiet;
pub(super) use quiet::Quiet;
#[path = "engine/forced.rs"]
mod forced;
pub(super) use forced::Pace;
pub(crate) use forced::{DONE as STEP_DONE, Shut};
#[path = "engine/backs_out.rs"]
mod backs_out;
#[path = "engine/stands_back.rs"]
mod stands_back;
#[cfg(debug_assertions)]
pub(super) use backs_out::Stops;
#[path = "engine/who_carries.rs"]
mod who_carries;
pub(super) use who_carries::Failed;
use who_carries::Whose;
#[path = "engine/lies_above.rs"]
pub(crate) mod lies_above;
use lies_above::lies_above;
#[path = "engine/site_free.rs"]
mod site_free;
pub(super) use site_free::Grounds;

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
pub(crate) const LED_GIVEN_UP: Micros = 30_000_000;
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
pub(super) fn stands_at(
    tree: &Tree,
    entries: &Json,
    c: &Controller,
    body: Id,
    now: Micros,
) -> Option<Vec3> {
    let (_, [x, z]) = feet_of(tree, entries, &c.body(body)?.pose, now);
    Some(Vec3::new(x, 0, z))
}

/// How an entry gives the members of its activity their steps, if it does.
fn mode_of(entry: &Json) -> Option<&str> {
    let steps = entry.get("state")?.get("member_steps")?;
    steps.get("default")?.str()
}

/// The activity kinds, by plain name, whose members the world gives their work on an assembly (`member_steps` is
/// `assembly`, [`Engine::member_mode`]).
pub(super) fn worked_kinds(entries: &Json) -> BTreeSet<String> {
    let all = entries.obj().unwrap_or(&[]).iter();
    all.filter(|(_, e)| mode_of(e) == Some("assembly"))
        .map(|(k, _)| format!("{k}_activity"))
        .collect()
}

use replica::activity::Member;
use replica::pose::Quat;

/// The membership scope whose joins formed this crew. It grants no authority by itself.
pub const F_MEMBER_ACTIVITY: u64 = 158;

/// Where one stands: the ground, the point on it and the way it faces.
pub(super) type Spot = (Id, Vec3, Quat);
pub(super) type Stations = Vec<Spot>;
type Work = (Option<(Id, u64)>, Stations);
/// The planned lying pose. A reverse approach carries the slot
/// position for checking the actual path again when the crew arrives.
/// The last names a reverse approach that would do if its ground were
/// clear, where the first has no rest (#6503).
type RaiseLay = ((Vec3, Quat), Option<Vec3>, Option<(Raise, Vec3)>);
type Carried<'a> = (&'a Carry, &'a [Member], (Id, u64));

type Place = (Id, Id, Id, Id, Vec3, Quat);

/// How far beyond the room a carried part's way takes a Soul that left its crew steps clear of it (#9201), µm.
pub(super) const STEP_CLEAR_MORE: i64 = 300_000;
/// How far that Soul stands off a place of the build and off the length of a loose part a crew may take next, µm:
/// a carrier stands within a hold's reach of the part, and a body its own room from that carrier.
pub(super) const STEP_CLEAR_WORK: i64 = sim::activity::carry::GRIP_REACH + 500_000;
/// The step of that search, µm, and how far out it looks at most.
pub(super) const STEP_CLEAR_PITCH: i64 = 250_000;
/// How far apart, middle to middle, the members of a build stand back from it, µm ([`Engine::stand_back`]).
const STAND_APART: i64 = 1_250_000;
pub(super) const STEP_CLEAR_MOST: i64 = 8_000_000;
/// How far one who only came to see is sent where nearer ground is taken (#9242), µm.
pub(super) const STEP_CLEAR_FAR: i64 = 2 * STEP_CLEAR_MOST;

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

/// One of several a build sends to their places at the same work.
struct Sent {
    feet: Vec3,
    to: Vec3,
    /// Its walk there has begun.
    under_way: bool,
    /// It is on a ladder on its way there.
    climbs: bool,
    /// The corners it still goes by, its place last: its place alone where it walks there straight. None while no such
    /// way is known: they are searched once it is under way.
    way: Option<Vec<Vec3>>,
}

/// How long one lets others pass, in all, on its way to one place. Then it goes on all the same: what is in its way is
/// said, and its walk given up, as for any walk.
const LETS_PASS: Micros = 10_000_000;

/// How long a member has let others pass on its way to the place `to`: kept until it stands there, is sent elsewhere or
/// leaves its build, so that no wait there begins anew.
#[derive(Clone, Copy)]
pub(crate) struct LetPass {
    to: Vec3,
    spent: Micros,
    /// The last pass it stood for, if that was the last one.
    last: Option<Micros>,
}

impl LetPass {
    fn new(to: Vec3) -> Self {
        Self {
            to,
            spent: 0,
            last: None,
        }
    }

    /// Whether it stands on the pass at `now`, where it `would` let somebody pass.
    fn stands(&mut self, would: bool, now: Micros) -> bool {
        if let Some(last) = self.last.take() {
            self.spent += now - last;
        }
        self.last = (would && self.spent < LETS_PASS).then_some(now);
        self.last.is_some()
    }
}

#[test]
fn i7794_one_lets_others_pass_for_ten_seconds_in_all_on_its_way_to_a_place() {
    let sec = 1_000_000;
    let stood = |would: &dyn Fn(i64) -> bool| {
        let mut pass = LetPass::new(Vec3::ZERO);
        (0..120).filter(|&t| pass.stands(would(t), t * sec)).count()
    };
    assert_eq!(stood(&|_| false), 0);
    assert_eq!(stood(&|_| true), 10);
    // On and off, for whoever it is: no more than that, the last pass of each stand counted to the next one.
    assert_eq!(stood(&|t| t % 2 == 0), 10);
    assert_eq!(stood(&|t| t % 40 < 5), 10);
}

/// Which of the others the `i`th of `all` lets pass: one whose way leads so near the place the `i`th is to stand at that
/// both have no room there (`room` of the two), where the ground beside that place is not `free` to it on both sides (a
/// way along a wall, or round a build). It would find the `i`th in its way there, and may not come past. Of two in each other's way so, the one with less left to go waits. While another's way is not known yet, one
/// with less left that has not set out waits for that too: it could stand in it before it is. Everybody else sets out at
/// once, and nobody waits for one that is past, has arrived or has left, nor for one that is `waiting` itself: asked for
/// one after the other, somebody always goes. #9142: one on a ladder waits for nobody: it would hang there with no walk,
/// at no work of its build's, with the ladder shut to the others.
fn lets_pass(
    all: &[Sent],
    i: usize,
    waiting: &BTreeSet<usize>,
    room: impl Fn(usize, usize) -> i64,
    free: impl Fn(usize, Vec3) -> bool,
) -> Option<usize> {
    let left = |o: usize| apart(all[o].feet, all[o].to);
    // Whether the `o`th's way shuts at `at`, once the `n`th stands there.
    let shuts = |o: usize, n: usize, at: Vec3| {
        let Some(way) = all[o].way.as_ref() else {
            return false;
        };
        // Two places nearer each other than their room are no reason to wait.
        let room = room(o, n).min(apart(all[n].to, all[o].to));
        let from = std::iter::once(&all[o].feet).chain(way);
        from.zip(way).any(|(a, b)| {
            turning::near_chord(*a, *b, at, room)
                && beside(*a, *b, at, room).into_iter().any(|q| !free(o, q))
        })
    };
    if all[i].climbs || left(i) <= crate::bodies::ON_PLACE {
        return None;
    }
    (0..all.len()).find(|&o| {
        let further = (left(o), i) > (left(i), o);
        if o == i || waiting.contains(&o) || left(o) <= crate::bodies::ON_PLACE {
            return false;
        }
        if all[o].way.is_none() {
            return !all[i].under_way && (all[o].under_way || further);
        }
        shuts(o, i, all[i].to)
            // One that stands in that way already is no less in it for waiting.
            && !shuts(o, i, all[i].feet)
            && (further || !shuts(i, o, all[o].to))
    })
}

/// What is said of `who`, who lets `other` pass, once it has stood for that for [`SETTLING_SAID`].
fn lets_by(who: Id, other: Id) -> Refusal {
    refusal(
        "member.lets-pass",
        format!(
            "{} stands until {} is past on the way to its place, for {} s at most",
            show(who),
            show(other),
            LETS_PASS / 1_000_000,
        ),
    )
}

/// Where one whose way goes from `a` to `b` passes `at` with `room` between them, on either side.
fn beside(a: Vec3, b: Vec3, at: Vec3, room: i64) -> [Vec3; 2] {
    let (dx, dz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let long = (dx * dx + dz * dz).isqrt().max(1);
    let to = |d: i128| (d * i128::from(room) / long) as i64;
    [1, -1].map(|k| Vec3::new(at.x - k * to(dz), at.y, at.z + k * to(dx)))
}

#[test]
fn i7794_one_waits_only_where_the_others_way_has_no_room_beside_its_place() {
    let p = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
    let (east, west) = (p(1_254, 607), p(-1_254, 607));
    let sent = |feet, to, way: Option<&[Vec3]>| Sent {
        feet,
        to,
        under_way: way.is_some(),
        climbs: false,
        way: way.filter(|w| !w.is_empty()).map(<[Vec3]>::to_vec),
    };
    // A build 1.8 m by 3.8 m between the two places, nobody's ground.
    let build = |_: usize, q: Vec3| q.x.abs() > 900_000 || q.z.abs() > 1_900_000;
    let open = |_: usize, _: Vec3| true;
    // One after the other, as the build asks.
    let waits_on = |all: &[Sent], free: &dyn Fn(usize, Vec3) -> bool| {
        let mut waiting = BTreeSet::new();
        let one = |i| {
            let before = lets_pass(all, i, &waiting, |_, _| 560_000, free);
            waiting.extend(before.map(|_| i));
            before
        };
        (0..all.len()).map(one).collect::<Vec<_>>()
    };
    let waits = |all: &[Sent]| waits_on(all, &build);
    let round = [p(-938, 2_000), p(938, 2_000), east];
    let by = [p(-938, -500), round[0], round[1], round[2]];
    let near = |way| sent(p(-3_000, 1_400), west, way);
    let straight = [west];
    // Its way not known yet, the one with less to go waits, unless it is under way. Then along the build and past the
    // other's place: the other waits, under way itself or not, but not once the first is past or has arrived.
    let first = |way| sent(p(-2_000, -900), east, way);
    assert_eq!(waits(&[first(None), near(None)]), [None, Some(0)]);
    assert_eq!(waits(&[first(Some(&[])), near(None)]), [None, Some(0)]);
    assert_eq!(
        waits(&[first(Some(&[])), near(Some(&straight))]),
        [None, None]
    );
    assert_eq!(
        waits(&[first(Some(&by)), near(Some(&straight))]),
        [None, Some(0)]
    );
    assert_eq!(waits(&[first(Some(&by)), near(None)]), [None, Some(0)]);
    let past = sent(p(-900, 1_950), east, Some(&round[1..]));
    assert_eq!(waits(&[past, near(None)]), [None, None]);
    assert_eq!(waits(&[sent(east, east, None), near(None)]), [None, None]);
    // So too when its way goes by on the open side: walking round the other, it may get between it and the build.
    let out = [p(-938, 1_982), p(938, 1_982), east];
    let first_out = sent(p(-3_000, -1_200), east, Some(&out));
    let near_out = sent(p(-3_000, -400), west, None);
    assert_eq!(waits(&[first_out, near_out]), [None, Some(0)]);
    // The same two on open ground: the first goes round the other on either side, and nobody waits.
    let all = [first(Some(&by)), near(Some(&straight))];
    assert_eq!(waits_on(&all, &open), [None, None]);
    // One who stands in that way already goes on to its place.
    let there = sent(p(-1_100, 1_300), west, Some(&straight));
    assert_eq!(waits(&[first(Some(&by)), there]), [None, None]);
    // Each in the other's way: the one with less to go waits, never both.
    let on = [p(-938, 2_000), p(938, 2_000), p(938, 607), east];
    let back = [p(938, 2_000), p(-938, 2_000), p(-938, 607), west];
    let all = [
        sent(p(-938, -1_800), east, Some(&on)),
        sent(p(938, -900), west, Some(&back)),
    ];
    assert_eq!(waits(&all), [None, Some(0)]);
    // One walks straight along the build past the place of another, whose longer way there is not known yet: one of
    // them goes, whichever is asked first.
    let (far, short) = (p(-1_254, 1_200), p(-1_254, -1_200));
    let along = || Sent {
        under_way: false,
        ..sent(p(-1_500, -1_950), far, Some(&[far]))
    };
    let round_it = || sent(p(2_000, 0), short, None);
    assert_eq!(waits(&[along(), round_it()]), [Some(1), None]);
    assert_eq!(waits(&[round_it(), along()]), [Some(1), None]);
    // #9142: one on a ladder never stands for another, and the other then does, as for anybody whose way is not known.
    let climbing = Sent {
        climbs: true,
        ..round_it()
    };
    assert_eq!(waits(&[climbing, along()]), [None, Some(0)]);
    // Three, the place of each in the way of the next: two of them stand, and the third goes.
    let corners = [p(-1_254, -2_254), p(1_254, -2_254), p(1_254, 2_254)];
    let ring = [0, 1, 2].map(|k: usize| {
        let (at, by, to) = (corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]);
        // From beside its own corner, past the next one to the one after that.
        let from = Vec3::new(at.x + (by.x - at.x) / 3, 0, at.z + (by.z - at.z) / 3);
        sent(from, to, Some(&[by, to]))
    });
    let wall = |_: usize, _: Vec3| false;
    let ring = waits_on(&ring, &wall);
    assert_eq!(ring.iter().filter(|w| w.is_none()).count(), 1, "{ring:?}");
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

/// Whether a leader `off` from where it leads its crew's part is counted as on its way there: its walk goes, or waits to
/// be tried again (`walks`), or it ended where a member counts as on its place and the part does not (#9142): its walk is
/// sent again and ends there again, for as long as nobody counts.
fn led_on(off: i64, walks: bool) -> bool {
    off > skills::route::AT_SPOT && (walks || off <= crate::bodies::ON_PLACE)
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
#[path = "steps/led_tests.rs"]
mod led_tests;

/// Retain a refusal for as long as it applies. Once the place walker gives up, the same join cannot
/// launch another round of retries to that same place on the next tick.
#[derive(PartialEq, Eq)]
pub(super) enum BuildWait {
    /// The refusal, and what it was tested against where it states that (#8717).
    Refused(Refusal, Option<sim::activity::Tested>),
    /// No answer yet. Carries no fact about what stands in the way.
    CheckingRoom,
    /// Nothing has got done for long, and no other words say why (#11082, [`quiet`]).
    Quiet(Refusal),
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

/// How often a build that too few have joined to begin is asked again how many more it needs (#10180), µs of world time.
const COUNTED_AGAIN: Micros = 1_000_000;

/// A first search, how long nothing got done and interrupted delivery counts live in memory only.
/// On recovery, remember the old wait just long enough to take it back.
pub(super) fn clear_after_restart(value: Option<&Value>) -> bool {
    let Some(Value::Map(fields)) = value else {
        return false;
    };
    let Some(Value::Bytes(name)) = fields.get(&2) else {
        return false;
    };
    [CHECKING_ROOM, quiet::NOTHING_DONE]
        .iter()
        .any(|n| name == n.as_bytes())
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
    /// Whether it says only that nothing got done: any other words go before it.
    pub(super) fn quiet(&self) -> bool {
        matches!(self, BuildWait::Quiet(_))
    }

    /// What the build says of it, and what that was tested against where it says so.
    fn said(&self) -> (Refusal, Option<sim::activity::Tested>) {
        match self {
            BuildWait::Quiet(r) => (r.clone(), None),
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

/// How long what a take-apart's next part is judged against in its crew's hands is kept before it is read again.
const TAKE_ROUND_KEPT: Micros = 5_000_000;

/// How far beside where it lay a part taken down is laid, in mm across its line, tried in this order.
const LAY_BESIDE: [i64; 7] = [0, 250, -250, 500, -500, 750, -750];
/// #7794: the same farther off, once none of those was free for a minute and the part cannot be set down where its crew
/// stands either.
const LAY_FARTHER: [i64; 8] = [1000, -1000, 1500, -1500, 2000, -2000, 2500, -2500];

/// The places a crew tries now to lay its part at.
fn lay_places(tries: &crate::engine::LayTries) -> &'static [i64] {
    if tries.kept_down.is_some() {
        &LAY_FARTHER
    } else {
        &LAY_BESIDE
    }
}

/// Whether what lies turned `q` in its ground's frame is turned as that ground is, within a degree.
fn turned_as_its_ground(q: Quat) -> bool {
    [Vec3::new(1_000_000, 0, 0), Vec3::new(0, 1_000_000, 0)]
        .into_iter()
        .all(|v| {
            let off = |r: Vec3| [r.x - v.x, r.y - v.y, r.z - v.z].map(i64::abs);
            q.rotate(v)
                .is_ok_and(|r| off(r).into_iter().all(|d| d <= 17_500))
        })
}

/// #9142: whether a crew whose first two stand at `feet` comes the other way round to `ends`, where they would stand to
/// lay their part as it lay. It is laid the other way round then: nobody swings a long part half round, between what
/// lies there, to cover the same ground.
fn the_other_way(feet: [Vec3; 2], ends: [Vec3; 2]) -> bool {
    let line = |[a, b]: [Vec3; 2]| [a.x - b.x, a.z - b.z].map(i128::from);
    let ([x, z], [u, v]) = (line(feet), line(ends));
    x * u + z * v < 0
}

/// A long part laid down with its first carrier at the south end, for a pile where that one stood at the north end.
#[test]
fn i9142_a_part_is_laid_the_way_its_crew_comes() {
    let p = |x: i64, z: i64| Vec3::new(x * 1000, 0, z * 1000);
    let pile = [p(2_900, 340), p(2_900, -6_436)];
    assert!(the_other_way([p(0, -9_332), p(0, -2_556)], pile));
    assert!(!the_other_way([p(0, -2_556), p(0, -9_332)], pile));
    // As it lay where that is the nearer way, up to a quarter turn off.
    for x in [3_000, -3_000] {
        assert!(!the_other_way([p(x, -5_000), p(0, -6_000)], pile));
        assert!(the_other_way([p(x, -7_000), p(0, -6_000)], pile));
        assert!(!the_other_way([p(x, -6_000), p(0, -6_000)], pile));
    }
}

/// Set down on the way and taken up again, a part is laid as its crew holds it then.
#[test]
fn i9142_a_part_taken_up_again_is_not_laid_by_how_it_was_held_before() {
    let mut tries = crate::engine::LayTries {
        other_way_round: Some(true),
        stood: Some((Vec3::ZERO, 0)),
        ..Default::default()
    };
    tries.took_up_again();
    assert_eq!((tries.taken_on, tries.other_way_round), (1, None));
    assert_eq!(tries.stood, None);
}

/// Whether a part `half` as long comes down between two of `radius` who carry it by its ends, `span` apart (all µm).
fn comes_down_past(span: i64, half: i64, radius: i64) -> bool {
    span / 2 >= half + radius
}

/// A part 1.829 m long: as two take it up off the ground, and as they stand with it in their hands from a floor above.
#[test]
fn i9142_a_part_is_put_down_only_where_its_own_carriers_leave_it_room() {
    let down = |each: i64| comes_down_past(2 * each * 1_000, 914_500, 280_000);
    assert!(down(1_254) && !down(1_082));
}

#[test]
fn i7794_a_part_on_its_side_is_not_turned_as_its_ground() {
    // A quarter turn onto its side.
    let side = Quat::new(759_250_125, 759_250_125, 0, 0).unwrap();
    assert!(turned_as_its_ground(Quat::IDENTITY));
    for yaw in [500, -500] {
        assert!(turned_as_its_ground(Quat::from_yaw_mdeg(yaw).unwrap()));
    }
    for yaw in [2_000, 90_000, 180_000] {
        assert!(!turned_as_its_ground(Quat::from_yaw_mdeg(yaw).unwrap()));
    }
    assert!(!turned_as_its_ground(side));
}

/// How often a take-apart's crew takes up again a part that lies on the way back to where it lay: laid down out of its
/// place first, or set down on the way. After that it stays where it is.
pub(super) const TAKEN_ON: u8 = 3;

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
    pub(super) fn visible_beside(&self, tree: &Tree, parent: Id, id: Id) -> bool {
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
        self.loose_ways(tree, plan, carry.ground, None, &mut ways)?;
        Some((carry.ground, ways))
    }

    /// #7794: the same for one who leaves a standing part of a plan being taken apart, whose hold others take over:
    /// where that part comes down, to either side, when its kind is turned; along the part, where they take hold of it;
    /// from it to where it lay; where each held part of the plan would be laid down by one alone
    /// ([`Engine::lay_place`]), to either side; then the plan's places and what lies loose for them. None when it holds
    /// no such part.
    pub(super) fn stood_way(&self, tree: &Tree, activity: Id, body: Id) -> Option<(Id, Vec<Way>)> {
        let parent = member_parent(tree, activity)?;
        let (plan, _) = self.scope(tree, parent)?;
        if !self.member_takes_apart(tree.node(tree.handle(parent)?)?.kind()) {
            return None;
        }
        let held = holds_on(tree, activity).filter(|h| h.phase == grips::HELD)?;
        held.of(body)?;
        let ph = tree.handle(held.load)?;
        let part = tree.node(ph).filter(|n| n.parent() == Some(plan))?;
        let ground = tree.node(tree.handle(plan)?)?.parent()?;
        let gh = tree.handle(ground)?;
        let x = sim::ground::scene::xform_to(tree, ph, gh).ok()?;
        let kind = plain(part.kind().as_str());
        let load = self.loads.get(kind)?;
        let at = x.point(load.middle).ok()?;
        let [thin, wide, up] = upright_sides(load, x.rot)?;
        let along = |v: Vec3| -> [Vec3; 2] {
            [-1, 1].map(|s| Vec3::new(at.x + s * v.x, at.y, at.z + s * v.z))
        };
        let mut ways: Vec<Way> = Vec::new();
        if self.raise_specs.contains_key(kind) {
            // As far out as it is high, on the side it is turned to.
            let (len, far) = (level_len(thin).max(1), 2 * up.y.abs());
            let out = |v: i64| (i128::from(v) * i128::from(far) / i128::from(len)) as i64;
            let to = Vec3::new(out(thin.x), 0, out(thin.z));
            ways.push((along(to), level_len(wide)));
        }
        ways.push((along(wide), STEP_CLEAR_WORK));
        if let Some(home) = sim::activity::carry::origin(tree, held.load)
            .filter(|o| o.frame.node == ground && o.frame.slot.is_none())
        {
            ways.push(([at, home.position], load.half_length));
        }
        let alone = |id: Id| -> Option<Way> {
            let h = tree.handle(id)?;
            let n = tree.node(h).filter(|n| n.parent() == Some(plan))?;
            let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let at = x.point(load.middle).ok()?;
            let [_, wide, _] = upright_sides(load, x.rot)?;
            let len = i128::from(level_len(wide).max(1));
            let by = |v: i64| (i128::from(v) * i128::from(load.half_length) / len) as i64;
            let ends =
                [-1, 1].map(|s| Vec3::new(at.x + s * by(wide.x), at.y, at.z + s * by(wide.z)));
            Some((ends, LAY_OUT + load.half_width))
        };
        let held = (self.activities.ids().into_iter())
            .filter(|&a| member_parent(tree, a) == Some(parent))
            .filter_map(|a| holds_on(tree, a).filter(|h| h.phase == grips::HELD));
        ways.extend(held.filter_map(|h| alone(h.load)));
        let places = sim::ground::scene::slot_points(tree, tree.handle(plan)?, gh).ok()?;
        ways.extend(places.iter().map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK)));
        self.loose_ways(tree, plan, ground, None, &mut ways)?;
        Some((ground, ways))
    }

    /// #7794: whether nobody of the take-apart that crew `crew` is of can take over what a leaving member holds
    /// standing: each leave that waits there was refused the laying down of it, and the others are too few, or got
    /// nowhere for a minute ([`Engine::decide_bracing`]). Then what else lies near is read by its own outline
    /// ([`Engine::lay_place`]): it is the one way out that is left.
    pub(super) fn nobody_takes_over(&self, tree: &Tree, crew: Id) -> bool {
        let Some(parent) = member_parent(tree, crew) else {
            return false;
        };
        let out = (self.activities.memberships())
            .any(|(a, kind, _)| a == parent && self.member_takes_apart(kind));
        let crews: Vec<Id> = (self.activities.ids().into_iter())
            .filter(|&a| member_parent(tree, a) == Some(parent))
            .collect();
        out && self.bracing.contains_key(&parent)
            && self.goes_on_with(parent).is_none()
            && self.refused_leavers(tree, parent, &crews).is_some()
    }

    fn loose_ways(
        &self,
        tree: &Tree,
        plan: Id,
        ground: Id,
        first: Option<Id>,
        ways: &mut Vec<Way>,
    ) -> Option<()> {
        loose_ways((&self.rules, &self.loads), tree, plan, ground, first, ways)
    }

    /// What whoever only comes to see `site` stands clear of (#9242): its places and their loose parts
    /// ([`WorkSite::ways`]), and the ground on which a part is laid down to be raised at a place still open, where it then
    /// turns up through the air.
    fn work_ways(&self, tree: &Tree, site: &WorkSite) -> Option<Vec<Way>> {
        let mut ways = site.ways((&self.rules, &self.loads), tree)?;
        let lays = self.lays(tree, site.floor, (site.id, None));
        ways.extend(lays.iter().map(clear_of_lay));
        Some(ways)
    }

    /// `thing` as whoever comes to see it is kept clear of it, while it is an assembly with an open place (#9242): read
    /// once for all who are sent to it in a step ([`Engine::beside_work`]). None for any other thing, and once every place
    /// is filled.
    pub fn put_up(
        &self,
        tree: &Tree,
        town: &sim::walk::town::Town,
        thing: Id,
    ) -> Option<PutUp<'_>> {
        let site = self.unfinished(tree, town, thing)?;
        let node = |id: Id| tree.node(tree.handle(id)?);
        let works = |a: &Id| {
            node(*a).and_then(|n| n.parent()) == Some(thing) || self.carries.contains_key(a)
        };
        let ids = self.activities.ids().into_iter().filter(works);
        let workers = ids.flat_map(|a| self.activities.everyone(a).unwrap_or_default());
        Some(PutUp {
            takes: &self.rules.kinds.get(node(thing)?.kind().as_str())?.slots,
            workers: workers.map(|m| m.body).collect(),
            ways: self.work_ways(tree, &site)?,
            near: self.near_by(tree, town, &site),
            site,
        })
    }

    /// Where a walk of `body` to the assembly `up` ends (#9242): beside it ([`WorkSite::aside`]), so that nobody who comes
    /// to see it is sent to where its crews work. Clear of `taken` too, where others are sent now. None, and the walk ends
    /// as one to any other thing, for whoever goes there to work: one who takes part in a build on it or in a carry, or
    /// with a thing in hand that a place of it takes.
    pub fn beside_work(
        &self,
        tree: &Tree,
        (c, town): (&Controller, &sim::walk::town::Town),
        body: Id,
        up: &PutUp<'_>,
        taken: &[(Id, [i64; 2])],
    ) -> Option<(Id, Vec3)> {
        let brings = || {
            (tree
                .handle(body)
                .and_then(|h| tree.children(h))
                .into_iter()
                .flatten())
            .filter_map(|h| tree.node(*h))
            .any(|n| (up.takes.values()).any(|kinds| kinds.contains(plain(n.kind().as_str()))))
        };
        if up.workers.contains(&body) || brings() {
            return None;
        }
        let to = up.stand(town, c, body, taken)?;
        Some((up.site.floor, to))
    }

    /// The places of the other assemblies being put up on the floor of `site`, and where their parts are laid down to be
    /// raised, near enough for one who stands beside it to stand in them (#9242).
    fn near_by(&self, tree: &Tree, town: &sim::walk::town::Town, site: &WorkSite) -> Vec<Way> {
        self.others_within(tree, town, site, STEP_CLEAR_FAR + STEP_CLEAR_MOST)
    }

    /// The same of those that stand within `most` µm of a place of `site`.
    fn others_within(
        &self,
        tree: &Tree,
        town: &sim::walk::town::Town,
        site: &WorkSite,
        most: i64,
    ) -> Vec<Way> {
        let Some(asm) = self.asm.as_ref() else {
            return Vec::new();
        };
        let others = (tree.handle(site.floor))
            .and_then(|h| tree.children(h))
            .unwrap_or_default();
        (others.iter())
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.id() != site.id && asm.is_assembly(n.kind().as_str()))
            .filter(|n| {
                let at = n.place().map(|p| [p.position.x, p.position.z]);
                at.and_then(|p| site.nearest(p)).is_some_and(|(gap, _)| {
                    // (its own places lie round where it is)
                    gap <= i128::from(most)
                })
            })
            .filter_map(|n| self.unfinished(tree, town, n.id()))
            .filter(|other| other.floor == site.floor)
            .flat_map(|other| {
                let lays = self.lays(tree, other.floor, (other.id, None));
                let places = other.places.into_iter().map(|p| ([p, p], STEP_CLEAR_WORK));
                places.chain(lays.iter().map(clear_of_lay).collect::<Vec<_>>())
            })
            .collect()
    }

    /// Assembly `thing` as a place of work, while one of its places is open (#9242).
    fn unfinished(&self, tree: &Tree, town: &sim::walk::town::Town, thing: Id) -> Option<WorkSite> {
        WorkSite::at(tree, self.asm.as_ref(), town, thing)
            .filter(|site| crate::assembly::filled(tree, thing) < site.places.len())
    }

    /// #9242: the assembly build `activity` works on and where `body` may stand beside it, for one who stands where its
    /// crews work. None for one who stands clear of that already, and where nobody works any more.
    pub(super) fn out_of_work(
        &self,
        tree: &Tree,
        (c, town): (&Controller, &sim::walk::town::Town),
        body: Id,
        activity: Id,
    ) -> Option<(Id, Id, Vec3)> {
        let thing = tree.node(tree.handle(activity)?)?.parent()?;
        let site = self.unfinished(tree, town, thing)?;
        let ways = self.work_ways(tree, &site)?;
        let own = class_radius(c, body) * 1000 + STEP_CLEAR_MORE;
        let (on, [x, z]) = sim::index::place_of(c.body(body)?);
        let here = Vec3::new(x, 0, z);
        if on != site.floor || (ways.iter()).all(|(w, by)| off_way(here, *w) >= by + own) {
            return None;
        }
        let near = self.near_by(tree, town, &site);
        let to = stand_beside(&site, (&ways, &near), town, c, body, &[])?;
        Some((thing, site.floor, to))
    }

    /// The ground of `plan`, what is to be kept clear there by whoever has no more to do on it (every part of the assembly
    /// and loose stock, by [`STEP_CLEAR_WORK`]), and the middle of what is built.
    fn site_ways(&self, tree: &Tree, plan: Id) -> Option<(Id, Vec<Way>, Vec3)> {
        let h = tree.handle(plan)?;
        let ground = tree.node(h)?.parent()?;
        let gh = tree.handle(ground)?;
        let places = sim::ground::scene::slot_points(tree, h, gh).ok()?;
        let mut ways: Vec<Way> = places
            .iter()
            .map(|(_, p)| ([*p, *p], STEP_CLEAR_WORK))
            .collect();
        for part in tree.children(h).unwrap_or(&[]) {
            let node = tree.node(*part)?;
            let Some(load) = self.loads.get(plain(node.kind().as_str())) else {
                continue;
            };
            let on = sim::ground::scene::xform_to(tree, *part, gh).ok()?;
            let a = on.point(load.middle.minus(load.long).ok()?).ok()?;
            let z = on.point(load.middle.plus(load.long).ok()?).ok()?;
            ways.push(([a, z], STEP_CLEAR_WORK));
        }
        self.loose_ways(tree, plan, ground, None, &mut ways)?;
        let n = i64::try_from(places.len()).ok().filter(|n| *n > 0)?;
        let sum = |of: fn(&Vec3) -> i64| places.iter().map(|(_, p)| of(p)).sum::<i64>() / n;
        let middle = Vec3::new(sum(|p| p.x), sum(|p| p.y), sum(|p| p.z));
        Some((ground, ways, middle))
    }

    /// #6499: the steps back of `who`, members of build `activity` with no more to do on `plan` for now: each to the
    /// nearest point it may walk to that is clear of every part of the assembly and of loose stock
    /// ([`STEP_CLEAR_WORK`]) and [`STAND_APART`] from the others, turned to the middle of what was built. One that
    /// stands clear already stays where it is, as does one with no such point, and only turns. #9142: one up on the build
    /// comes down for it, or stays there with no such point.
    fn stand_back(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan): (Id, Id),
        who: &[&Member],
        now: Micros,
    ) -> Vec<(Id, StepClear)> {
        self.stand_back_off(tree, b, (activity, plan), (who, &[]), now)
    }

    /// The same, clear of `over` as well: where a crew has to go with its part (#11485).
    fn stand_back_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan): (Id, Id),
        (who, over): (&[&Member], &[Way]),
        now: Micros,
    ) -> Vec<(Id, StepClear)> {
        let (c, town) = (&b.runner.controller, &b.town);
        let Some((ground, mut ways, middle)) = self.site_ways(tree, plan) else {
            return Vec::new();
        };
        ways.extend(over);
        let level = (tree.handle(plan))
            .and_then(|h| tree.node(h)?.place())
            .map(|p| p.position.y);
        let from = |m: &&Member| -> Option<(Id, Vec3)> {
            let (on, at) = stands(c, m.body).ok()?;
            if on == ground {
                return Some((m.body, at));
            }
            let at = (stands_on(tree, c, ground, m.body).ok()).filter(|_| on_build(tree, plan, on));
            Some((m.body, Vec3::new(at?.x, level?, at?.z)))
        };
        let bodies: Vec<(Id, Vec3)> = who.iter().filter_map(from).collect();
        let to = stand_apart(c, town, ground, ways, &bodies);
        who.iter()
            .filter_map(|m| {
                let at = (ground, *to.get(&m.body)?);
                let mut step = StepClear::back(activity, m, at, middle, now);
                step.down = stands(c, m.body).is_ok_and(|(on, _)| on != ground);
                Some((m.body, step))
            })
            .collect()
    }
}

/// #6499: two pairs take turns, each in the order it joined, and all go as they joined after a restart. With one of the
/// four busy there is no second pair, so nobody takes turns.
#[test]
fn i6499_the_crew_that_has_gone_longest_without_work_goes_next() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let all: Vec<Member> = (1..=4)
        .map(|n| Member {
            role: Name::new(replica::activity::ANY).unwrap(),
            body: id(n),
            soul: id(10 + n),
            link: id(20 + n),
            intent: id(30 + n),
        })
        .collect();
    let next = |busy: Option<u64>, stepping, turns: &BTreeMap<Id, Turn>| {
        let free = all.iter().filter(|m| busy.is_none_or(|n| m.body != id(n)));
        let mut free: Vec<&Member> = free.collect();
        by_turn(&mut free, 2, stepping, turns);
        [free[0].body, free[1].body]
    };
    let ended = |at: Micros| Turn {
        ended: Some(at),
        ..Turn::default()
    };
    let mut turns = BTreeMap::new();
    let (first, second) = ([id(1), id(2)], [id(3), id(4)]);
    for (k, pair) in [first, second, first, second, first]
        .into_iter()
        .enumerate()
    {
        assert_eq!(next(None, 0, &turns), pair);
        // The second of the pair lets go first.
        let at = (k as Micros + 1) * 1_000_000;
        turns.insert(pair[0], ended(at));
        turns.insert(pair[1], ended(at - 1));
    }
    assert_eq!(next(Some(1), 0, &turns), [id(2), id(3)]);
    assert_eq!(next(Some(3), 0, &turns), first);
    // One of the first pair still steps back from its last part: it is the second pair's turn all the same.
    assert_eq!(next(Some(1), 1, &turns), second);
    assert_eq!(next(None, 0, &BTreeMap::new()), first);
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
    let none = |n: u64, _: &mut bool| {
        let r = refusal("member.part-missing", n.to_string());
        Err(crate::assembly::Stated::from(r))
    };
    let said = |r: Result<Work, crate::assembly::Stated>| r.unwrap_err().refusal.detail;
    let first = |ready: &_| said(Engine::select_candidate(ready, none));
    assert_eq!(first(&ready), "2");
    let mut visits = Vec::new();
    let value = Engine::select_candidate(&ready, |n, yields| {
        visits.push(n);
        if n == 3 {
            Ok((None, vec![]))
        } else {
            none(n, yields)
        }
    });
    assert!(value.is_ok());
    assert_eq!(visits, [2, 3]);
    ready.get_mut(&1).unwrap().clear();
    assert_eq!(first(&ready), "1");
    // #10180: of the places that wait for more members, the one that needs fewest says how many, in either order.
    let fewest = |of: [u64; 2]| {
        let place = Engine::select_candidate(&ready, |n, yields| {
            *yields = n == 1;
            Err(too_few(n.to_string(), of[usize::from(n != 1)], (0, 0)))
        });
        place.unwrap_err().tested
    };
    let more = |more| Some(sim::activity::Tested::Members { more });
    assert_eq!((fewest([2, 1]), fewest([1, 2])), (more(1), more(1)));
    // One whose crew is in the build and at other work needs nobody more, whichever comes first.
    let busy_at = |busy: u64| {
        let place = Engine::select_candidate(&ready, |n, yields| {
            *yields = n == 1;
            Err(match n == busy {
                true => refusal(CREW_MISSING, n.to_string()).into(),
                false => too_few(n.to_string(), 1, (0, 0)),
            })
        });
        place.unwrap_err()
    };
    for busy in [1, 2] {
        let said = busy_at(busy);
        assert_eq!((said.refusal.detail, said.tested), (busy.to_string(), None));
    }
    // Of three, two hold what is not braced yet: whatever takes two needs one more.
    let short = crew_short(Id::new(replica::ids::Scope([7; 16]), 1).unwrap(), 2, (3, 2));
    assert_eq!(short.tested, more(1));
    let words = "together; this build has 3, 2 of them holding what is not braced yet; next: 1 more join this build";
    assert!(
        short.refusal.detail.ends_with(words),
        "{}",
        short.refusal.detail
    );
    // A place nobody reaches, or that waits for another, gives way to one that waits for hands (#9142).
    for why in [NOBODY_REACHES, WAITS_FOR] {
        let reached = Engine::select_candidate(&ready, |n, _| {
            Err(match n {
                1 => refusal(why, n.to_string()).into(),
                _ => too_few(n.to_string(), 1, (0, 0)),
            })
        });
        assert!(said(reached).starts_with("2 "), "{why}");
    }
    // One passed over since its part was out of reach keeps its reason before one with no part.
    let over = Engine::select_candidate(&ready, |n, yields| match n {
        1 => Err(refusal("part.out-of-reach", "place 1 is passed over".to_owned()).into()),
        _ => none(n, yields),
    });
    assert_eq!(said(over), "place 1 is passed over");
    // Too few to go on from place 1: said while the others wait for hands too, not over what else keeps one waiting.
    let short = |others: &'static str| {
        said(Engine::select_candidate(&ready, |n, yields| {
            *yields = n == 1;
            let name = if n == 1 {
                "member.crew-missing"
            } else {
                others
            };
            Err(refusal(name, n.to_string()).into())
        }))
    };
    assert_eq!(short("member.crew-missing"), "1");
    assert_eq!(short("member.part-blocked"), "2");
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

/// The name of a refusal for want of free members.
const CREW_MISSING: &str = "member.crew-missing";
/// Somebody stands on what is to be taken: the name that the part rule gives it.
const STOOD_ON: &str = "part.stood-on";

/// #11082: a part that its crew was refused stays in its place for now.
pub(crate) struct TakeLeft {
    until: Micros,
    why: Refusal,
    /// Who was up on the build then, and where, when the world did not take it because they come down by it: it stays
    /// while they stand there.
    up: Option<(Id, Vec3)>,
}
/// Somebody stands where what is to be taken comes down.
const STOOD_UNDER: &str = "part.stood-under";
/// Nobody of a build reaches a part into its place, nor takes it over on the way (#9142).
const NOBODY_REACHES: &str = "member.nobody-reaches";
/// Whether somebody at `other` bars the way from `at` to `to` for one who keeps `room` from it, µm. One who stands
/// nearer than that already may go straight away from it, to where there is room: any other way comes nearer still.
fn bars(at: Vec3, to: Vec3, other: Vec3, room: i64) -> bool {
    if !turning::near_chord(at, at, other, room) {
        return turning::near_chord(at, to, other, room);
    }
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let along = [(to.x, other.x, at.x), (to.z, other.z, at.z)].map(|(t, o, a)| d(t, a) * d(o, a));
    along[0] + along[1] > 0 || turning::near_chord(to, to, other, room)
}

/// Who is to take a part out has no place on the ground by its own end of it (#11082).
const NO_PLACE_BESIDE: &str = "member.no-place-beside";
/// A place waits until another is filled.
const WAITS_FOR: &str = "member.support-missing";

/// `part` waits for `takes` who have their hands free together, and only `free` have.
fn too_few_free(part: Id, takes: u64, free: usize) -> Refusal {
    let part = show(part);
    let more = takes.saturating_sub(free as u64);
    refusal(
        CREW_MISSING,
        format!(
            "{part} is taken out by {takes} together, {free} with free hands; next: {more} more join"
        ),
    )
}

/// `part` takes `takes` at once. Of the `members`, `held` hold up what the work has to brace first (#10180).
fn crew_short(part: Id, takes: u64, (members, held): (usize, usize)) -> crate::assembly::Stated {
    too_few(
        format!("{} takes {takes}", show(part)),
        takes,
        (members, held),
    )
}

/// #9142: `part` is held `high` over the ground in its place, by `carry` together, and only `reach` of the build reach it
/// there, of whom `held` hold up what the work has to brace first.
fn over_reach(
    part: Id,
    (high, carry): (i64, usize),
    (reach, held): (usize, usize),
) -> crate::assembly::Stated {
    let most = replica::kinds::sizes::Build::STANDARD;
    // How tall one is who reaches it.
    let tall = i128::from(high) * i128::from(most.height_mm);
    let by = i128::from(sim::slots::standing_reach(most)).max(1);
    let tall = tall.div_euclid(by) + i128::from(tall.rem_euclid(by) > 0);
    let more = (carry + held).saturating_sub(reach) as u64;
    let has = match held {
        0 => format!("{reach} of this build do"),
        _ => format!("{reach} of this build do, {held} of them holding what is not braced yet"),
    };
    let words = format!(
        "{} takes {carry} together who reach it in its place, {} mm over the ground; {has}; next: {more} more join, \
         at least {tall} mm tall",
        show(part),
        high / 1000
    );
    crate::assembly::Stated {
        refusal: refusal(NOBODY_REACHES, words),
        tested: Some(sim::activity::Tested::Members { more }),
    }
}

/// #6499: `part` would stand held by some of the members, with too few left to bring what braces it.
fn brace_short(part: Id, needs: u64, members: usize) -> crate::assembly::Stated {
    let what = format!(
        "{} is held until it is braced, which takes {needs}",
        show(part)
    );
    too_few(what, needs, (members, 0))
}

/// How many more have to join is stated as a fact (#10180), beside the words.
fn too_few(what: String, needs: u64, (members, held): (usize, usize)) -> crate::assembly::Stated {
    let more = needs - (members - held) as u64;
    let has = match held {
        0 => members.to_string(),
        _ => format!("{members}, {held} of them holding what is not braced yet"),
    };
    let words = format!("{what} together; this build has {has}; next: {more} more join this build");
    crate::assembly::Stated {
        refusal: refusal(CREW_MISSING, words),
        tested: Some(sim::activity::Tested::Members { more }),
    }
}

fn invalid_station() -> Refusal {
    refusal(
        "member.stance-invalid",
        "a working place or its displacement is not representable",
    )
}

/// Body `who` as a reason names it: as it may be shown ([`super::shown_as`]), and only when everyone may see it.
pub(super) fn seen_as(tree: &Tree, closed: &BTreeSet<String>, who: Id) -> String {
    let who = shown_as(tree, Some(closed), who);
    let seen = tree
        .handle(who)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone);
    if seen { show(who) } else { "a body".into() }
}

/// `who` stands where `part` would be lifted from, or taken over from those who raise it (`what`): named as it may be
/// shown ([`super::shown_as`], never a body in a closed container), and only when everyone may see it.
fn part_blocked(tree: &Tree, closed: &BTreeSet<String>, who: Id, part: Id, what: &str) -> Refusal {
    let who = seen_as(tree, closed, who);
    let part = show(part);
    refusal(
        "member.part-blocked",
        format!(
            "{who} stands where {part} would be {what} from. Next, {who} moves away, or another such part is brought."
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
/// `heads`: how far along the part each carrier stands, and how high its head is, mm. What a usual body walks out under
/// closes the strip to a taller one (#8145), and a strip closed to either is not theirs; at its own place each is judged
/// by its own head. A preference only. The ordinary walks, grip checks and landing guard still decide.
fn open_side(
    center: Vec3,
    axis: [i64; 2],
    half: i64,
    across: i64,
    heads: [(i64, i64); 2],
    solids: &[sim::ground::scene::Solid],
) -> Option<i64> {
    use sim::ground::{BODY_LOW, HUMAN_RADIUS, cut_round};
    let blocked = |along, side, high: i64| {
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
                && s.y0 < high * 1000
                && cut_round(&s.ring, [point.x, point.z], HUMAN_RADIUS)
        })
    };
    for side in [across, -across] {
        let beyond = side.checked_add(side.signum() * 2 * HUMAN_RADIUS * 1000)?;
        // The ways off the strip are both of theirs.
        let shut = |(_, high)| {
            blocked(-half, side, high) && blocked(half, side, high) && blocked(0, beyond, high)
        };
        let open = |(along, high)| {
            !blocked(-half, -side, high)
                && !blocked(half, -side, high)
                && !blocked(0, -beyond, high)
                && !blocked(along, -side, high)
        };
        if heads.into_iter().any(shut) && heads.into_iter().all(open) {
            return Some(-side);
        }
    }
    None
}

/// The auxiliary reach estimate must not evaluate a hand beyond representable
/// bounds. Within half the integer range both offsets and their sum fit.
pub(super) fn end_contacts(load: &Load) -> Option<[i64; 2]> {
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

/// Where a carrier of class `size` may stand beside a lying part, along it and off its line, µm, the first choice
/// first (#8145). The usual body where the entry says (`said`). A wider one as far off as it needs to be clear of the
/// part where that goes in ([`CUT_ROOM`] beside its class's radius), and a walk's end more ([`ARRIVED`]) or half of
/// what its hands' reach leaves it when that is less: at `said` along the part, or nearer to its `hold` by as many
/// steps as leave it that much both ways. One who walks beside the part is some centimetres ahead of it on the way.
/// Empty where no such place reaches the hold.
///
/// [`CUT_ROOM`]: sim::ground::CUT_ROOM
/// [`ARRIVED`]: sim::orders::ARRIVED
fn stand_offs(
    load: &Load,
    size: replica::kinds::sizes::Size,
    said: [i64; 2],
    hold: i64,
) -> Vec<[i64; 2]> {
    let (reach, step) = (sim::activity::carry::GRIP_REACH, sim::orders::ARRIVED);
    if size.reach_more_mm() == 0 {
        return vec![said];
    }
    if said[0].abs_diff(hold) >= reach as u64 {
        return Vec::new();
    }
    let (way, side) = (hold - said[0], sim::ground::CUT_ROOM + size.radius_mm());
    let clear = (side * 1000).saturating_add(load.half_width);
    let mut places: Vec<_> = (0..=way.abs() / step)
        .filter_map(|k| {
            let along = said[0] + way.signum() * k * step;
            let far = (reach.pow(2) - (hold - along).pow(2)).isqrt();
            let spare = far - clear;
            let off = said[1].max(clear.saturating_add(step.min(spare / 2)));
            (spare >= 0 && off <= far).then_some((spare, [along, off]))
        })
        .collect();
    // Those with room enough both ways as they come, then the roomiest.
    places.sort_by_key(|&(spare, _)| (spare < 2 * step).then_some(-spare));
    places.into_iter().map(|(_, place)| place).collect()
}

/// Where the front and the back of a pair stand, along the part and across its line (+ is its left), by whether each
/// is `clear` beside the seated part there: as the entry says, at their `ends`, `across` on opposite sides, or both on
/// the `preferred` one. Where a wider body would be in the part's way so, each at a clear place of its `own`
/// ([`stand_offs`], #8145), the first two with room for both between them: on opposite sides, else together on a free
/// one. None leaves the entry's. The pair is given by its grips, its ends and its classes. This only chooses the
/// pickup. Every carry and fit still checks the actual poses.
fn working_side(
    (grips, ends, classes): ([i64; 2], [i64; 2], [replica::kinds::sizes::Size; 2]),
    (across, own): (i64, [Vec<[i64; 2]>; 2]),
    preferred: Option<i64>,
    clear: impl Fn(usize, [i64; 2]) -> bool,
) -> Option<[[i64; 2]; 2]> {
    let entry = |front: i64, back: i64| [[ends[1], front], [ends[0], back]];
    let kept = preferred.map(|s| entry(s, s));
    let along = ends[0].abs_diff(grips[0]).max(ends[1].abs_diff(grips[1]));
    let reach = sim::activity::carry::GRIP_REACH as u64;
    let room = classes[0].room_mm(classes[1]) as u64 * 1000;
    if classes.iter().all(|s| s.reach_more_mm() == 0)
        || along >= reach
        || across.unsigned_abs() > reach
        || ends[1].abs_diff(ends[0]) < room
    {
        return kept;
    }
    let said = kept.unwrap_or(entry(across, -across));
    if clear(0, said[0]) && clear(1, said[1]) {
        return Some(said);
    }
    let places = |i: usize, side: i64| -> Vec<[i64; 2]> {
        let own = own[i].iter().map(|&[along, off]| [along, side * off]);
        own.filter(|&p| clear(i, p)).collect()
    };
    // Nearer to their holds can be nearer to each other.
    let roomy = |a: [i64; 2], b: [i64; 2]| {
        let square = |k: usize| u128::from(a[k].abs_diff(b[k])).pow(2);
        square(0) + square(1) >= u128::from(room).pow(2)
    };
    let pair = |front: i64, back: i64| {
        let (fronts, backs) = (places(0, front), places(1, back));
        let with = |f: [i64; 2]| backs.iter().find(|&&b| roomy(f, b)).map(|&b| [f, b]);
        fronts.into_iter().find_map(with)
    };
    let first = preferred.unwrap_or(across).signum();
    let other = if preferred.is_some() { first } else { -first };
    pair(first, other)
        .or_else(|| pair(first, first))
        .or_else(|| pair(-first, -first))
        .or(kept)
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

/// Where the back and the front carrier of `load` stand by its entry's `crew.carry_mm`, else by [`Load::places`]: along
/// it from its middle and across it, µm. A place in the load's own frame as the carry has it (#9070): along its own long
/// axis, its + end ahead (the client's `p[axis] - middle`), and across it on the plan as the load is turned to be
/// carried (`Load::turn`: its length along +x, across +z; a load held the other way round turned back by a half turn).
fn carry_places(load: &Load, crew: Option<&replica::kinds::crew::Crew>) -> R<[[i64; 2]; 2]> {
    let um = |mm: i64| mm.checked_mul(1000).ok_or_else(invalid_station);
    let round = load.turn.rotate(load.long).is_ok_and(|v| v.x < 0);
    let carried = |p: [i64; 3]| -> R<[i64; 2]> {
        let v = Vec3::new(um(p[0])?, um(p[1])?, um(p[2])?)
            .minus(load.middle)
            .and_then(|v| load.turn.rotate(v))
            .map_err(|_| invalid_station())?;
        Ok(if round { [-v.x, -v.z] } else { [v.x, v.z] })
    };
    Ok(match crew.and_then(|c| c.carry_mm) {
        Some([b, f]) => [carried(b)?, carried(f)?],
        None => load.places().map(|along| [along, 0]),
    })
}

/// Where on the plan (µm) the two stand who take `load` up by its ends, its middle at `middle` and its long axis along
/// `axis`: on its line, or where its `entry` stands them off it, on either side of it; one `handed` on is taken on its
/// line alone (#9142, [`stations`]). Each a whole answer.
pub(crate) fn takers(
    load: &Load,
    entry: Option<&Json>,
    (middle, axis): ([i64; 2], [i64; 2]),
    handed: bool,
) -> R<Vec<[[i64; 2]; 2]>> {
    let crew = crew_of(entry)?;
    let [back, front] = carry_places(load, crew.as_ref())?;
    let off = crew.and_then(|c| c.put_off_mm);
    let two = match off {
        _ if handed => vec![[[back[0], 0], [front[0], 0]]],
        None => vec![[back, front]],
        Some(mm) => {
            let off = mm.checked_mul(1000).ok_or_else(invalid_station)?;
            let on = |s: i64| [[back[0], -s], [front[0], s]];
            vec![on(off), on(-off)]
        }
    };
    let at = |p: [i64; 2]| Load::stand_at(middle, axis, p);
    Ok(two.into_iter().map(|ends| ends.map(at)).collect())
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
    beside: impl FnOnce(i64, [i64; 2], [Vec<[i64; 2]>; 2]) -> Option<[[i64; 2]; 2]>,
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
        let [[back, back_x], [front, front_x]] = carry_places(load, crew.as_ref())?;
        let (front_x, back_x) = match off {
            Some(off) => (off, -off),
            None => (front_x, back_x),
        };
        let across = front_x;
        let holds = end_contacts(load);
        // Its hold: the front's is the one ahead.
        let own = |i: usize, along: i64| {
            holds.map_or(vec![], |h| {
                stand_offs(load, bodies[i].1, [along, across.abs()], h[1 - i])
            })
        };
        let chosen = if bodies.len() == 2
            && across != 0
            && back_x == -across
            && across.unsigned_abs() <= load.half_length as u64
        {
            beside(across, [back, front], [own(0, front), own(1, back)])
        } else {
            None
        };
        return chosen
            .unwrap_or([[front, front_x], [back, back_x]])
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
#[path = "steps/station_tests.rs"]
mod station_tests;

/// The leaves kept waiting for a safe moment (the fifth order: a leave is always accepted, and while what its member
/// holds still needs it, it waits for the next safe checkpoint), on the activity's node: `[1, [[[intent, Soul, body,
/// activity], answer], ...]]`, ordered by intent, each answer the accepted request's identity ([`PendingLeaveAnswer`]).
/// The engine writes a new one with an empty answer; its commit fills it ([`append_member_leave_answers`]). So the
/// leave outlives a restart, and its request is answered once.
pub const F_PARKED_LEAVES: u64 = 157;

/// A build in which what a leaving member holds could not be laid down ([`Engine::braced_instead`]). In memory only: after
/// a restart laying it down is asked again first.
pub(super) struct Bracing {
    /// The leaves for which that was refused.
    refused: BTreeSet<Id>,
    /// How long, since a part was last brought into its place, it could have gone on and had nothing in hand.
    idle: Micros,
    /// When it was last read.
    read: Micros,
    /// How many of the plan's places are filled.
    filled: usize,
    /// Whether a crew had a part in hand.
    in_hand: bool,
    /// The places it goes on to fill; none while it stands still.
    places: BTreeSet<u64>,
}

impl Bracing {
    fn new(now: Micros) -> Bracing {
        Bracing {
            refused: BTreeSet::new(),
            idle: 0,
            read: now,
            filled: 0,
            in_hand: false,
            places: BTreeSet::new(),
        }
    }

    /// The build as it is at `now`: the `places` it can fill to let the leaves go, if it can; whether a crew has a part
    /// `in_hand`; how many places are `filled`. Its minute stands still on a part's way in, however long that is, and
    /// starts again only with a part in its place: one taken up and set down short again and again keeps nobody. Once it
    /// is over the time runs on with a part in hand too, for the build stands still with it.
    fn read(&mut self, places: Option<BTreeSet<u64>>, in_hand: bool, filled: usize, now: Micros) {
        if filled != self.filled || self.idle > BRACING_MOST + BRACING_RESTS {
            self.idle = 0;
        } else if places.is_some() && (!in_hand || self.idle > BRACING_MOST) {
            self.idle += now - self.read;
        }
        (self.read, self.filled, self.in_hand) = (now, filled, in_hand);
        let goes_on = self.idle <= BRACING_MOST;
        self.places = places.filter(|_| goes_on).unwrap_or_default();
    }
}

/// Whether each place gets a part of its own out of `loose`, by the kinds it takes. They are dealt out in turn: where
/// places take different kinds it may say no though there is a way, and the leave is then met as if nothing could brace.
fn each_has_its_own<'a>(
    mut places: impl Iterator<Item = &'a BTreeSet<String>>,
    loose: &[(Id, &str, u64)],
) -> bool {
    let mut left: Vec<&str> = loose.iter().map(|(_, k, _)| *k).collect();
    places.all(|kinds| {
        let one = left.iter().position(|k| kinds.contains(*k));
        one.map(|i| left.swap_remove(i)).is_some()
    })
}

/// #9983: one part that lies ready serves one place, not each that takes its kind.
#[cfg(test)]
#[test]
fn i9983_each_place_needs_a_part_of_its_own() {
    let kinds = |k: &[&str]| -> BTreeSet<String> { k.iter().map(|k| k.to_string()).collect() };
    let (a, ab) = (kinds(&["a"]), kinds(&["a", "b"]));
    let id = Id::new(replica::ids::Scope([1; 16]), 1).unwrap();
    let lie = |k: &[&'static str]| -> Vec<_> { k.iter().map(|k| (id, *k, 2)).collect() };
    assert!(!each_has_its_own([&a, &a].into_iter(), &lie(&["a"])));
    assert!(each_has_its_own([&a, &a].into_iter(), &lie(&["a", "a"])));
    assert!(!each_has_its_own([&a, &a].into_iter(), &lie(&["a", "b"])));
    assert!(each_has_its_own([&a, &ab].into_iter(), &lie(&["a", "b"])));
    assert!(each_has_its_own([].into_iter(), &lie(&[])));
}

/// #9983: a build goes on for a holder's leave as long as it gets on: for a minute with nothing in anybody's hands
/// between two parts brought in, not counting a part's time on its way.
#[cfg(test)]
#[test]
fn i9983_the_minute_stands_still_on_a_parts_way_and_starts_again_with_one_in_its_place() {
    let goes_on = |steps: &[(i64, bool, bool, usize)]| -> Vec<bool> {
        let mut b = Bracing::new(0);
        b.filled = 2;
        // From one step to the next it is as the later one says.
        let pass = |&(at, can, in_hand, filled): &(i64, bool, bool, usize)| {
            for t in b.read / 1_000_000 + 1..=at {
                let places = can.then(|| BTreeSet::from([3]));
                b.read(places, in_hand, filled, t * 1_000_000);
            }
            !b.places.is_empty()
        };
        steps.iter().map(pass).collect()
    };
    let nothing_done = [(60, true, false, 2), (61, true, false, 2)];
    assert_eq!(goes_on(&nothing_done), [true, false]);
    let long_way = [
        (50, true, false, 2),
        (300, true, true, 2),
        (310, true, false, 2),
        (311, true, false, 2),
    ];
    assert_eq!(goes_on(&long_way), [true, true, true, false]);
    let one_in_its_place = [
        (50, true, true, 2),
        (51, true, false, 3),
        (111, true, false, 3),
        (112, true, false, 3),
    ];
    assert_eq!(goes_on(&one_in_its_place), [true, true, true, false]);
    // Taken up and set down short, passed over for most of a minute, and the same again.
    let again_and_again = [
        (30, true, true, 2),
        (85, true, false, 2),
        (115, true, true, 2),
        (120, true, false, 2),
        (121, true, false, 2),
    ];
    assert_eq!(goes_on(&again_and_again), [true, true, true, true, false]);
    let too_few = [(500, false, false, 2), (501, true, false, 2)];
    assert_eq!(goes_on(&too_few), [false, true], "enough joined");
    // The part did not come down in the time for it: there was no room, and the build tries again.
    let rests = [
        (61, true, false, 2),
        (71, true, false, 2),
        (72, true, false, 2),
    ];
    assert_eq!(goes_on(&rests), [false, false, true]);
    let taken_up_too_late = [
        (61, true, false, 2),
        (71, true, true, 2),
        (72, true, true, 2),
    ];
    assert_eq!(goes_on(&taken_up_too_late), [false, false, true]);
}

impl Engine {}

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

/// #9142: the inner places of a row that parts are handed up to wait for its outer ones, so an outer one that was passed
/// over is one that others wait for, and is tried again in time. Where nothing is handed up, nobody waits for it.
#[test]
fn i9142_an_outer_place_of_an_upper_row_is_waited_for() {
    use super::turning::support_tests::{fixture, part};
    use replica::effects::{Body, Change, ChangeRec, Envelope, Rest};
    let (mut e, mut tree, c, _) = fixture(None, 400_000);
    let first = c.ids().next().and_then(|b| c.body(b));
    let ground = first.unwrap().pose.frame.node;
    let kind = tree.handle(ground).and_then(|h| tree.node(h));
    let kind = plain(kind.unwrap().kind().as_str()).to_owned();
    // Five in a row that rest on the same part, and one beyond them that rests on another.
    let place = |n: u64, z: i64, to: &str| {
        format!(r#""p{n}":{{"admits":"a:part","at_mm":[0,2000,{z}],"joins":[{{"to":"{to}"}}]}}"#)
    };
    let row = (1..).zip([-800, -400, 0, 400, 800]);
    let mut places: Vec<String> = row.map(|(n, z)| place(n, z, "side")).collect();
    places.push(place(6, 1_600, "other"));
    let entries = format!(r#"{{"{kind}":{{"slots":{{{}}}}}}}"#, places.join(","));
    let entries = replica::rules::json::parse(&entries).unwrap();
    let rows = replica::kinds::defined::slots_of(entries.get(&kind).unwrap()).unwrap();
    e.entries = std::sync::Arc::new(entries);
    let slots = (1..=6).map(|n| (n, BTreeSet::from(["a:part".to_owned()])));
    let rule = e.rules.kinds.iter_mut().find(|(k, _)| plain(k) == kind);
    rule.unwrap().1.slots = slots.collect();
    let set = Effect {
        envelope: Envelope {
            sequence: tree.next(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node: ground,
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Set {
                node: ground,
                field: sim::ground::scene::F_SLOTS,
                to: rows,
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let set = part(&e.header, &[set]);
    tree.commit(&e.header, &set, &e.rules).unwrap();
    let mut ready: BTreeMap<u64, Vec<u64>> = (1..=6).map(|n| (n, Vec::new())).collect();
    let outer = |e: &Engine, n| e.outer_of(&tree, ground, &ready, n);
    assert_eq!(outer(&e, 3), [1, 5, 2, 4], "the outermost first");
    assert_eq!(outer(&e, 2), [1, 5]);
    assert_eq!(outer(&e, 6), [0; 0], "no other rests on that part");
    let awaited = |e: &Engine, ready: &_| -> Vec<u64> {
        let all = 1..=6;
        all.filter(|n| e.awaited(&tree, ground, ready, *n))
            .collect()
    };
    assert_eq!(awaited(&e, &ready), [0; 0], "nothing is handed up");
    for n in 1..=6 {
        e.hand_up_plans.next_pass();
        assert!(e.hand_up_plans.made((ground, n), (&[1], 0)));
    }
    assert_eq!(awaited(&e, &ready), [1, 2, 4, 5]);
    ready.remove(&3);
    assert_eq!(awaited(&e, &ready), [1, 5], "the middle one is in");
}

#[cfg(test)]
#[path = "steps/kept_lift_tests.rs"]
mod kept_lift_tests;

#[cfg(test)]
#[path = "steps/kept_leave_tests.rs"]
mod kept_leave_tests;

use super::route::{Errand, Next};
use sim::activity::carry::raise::{Raise, Spec};

enum ApproachWalk {
    Lead(Member, Id, Vec3, Quat),
    /// One walk of a crew's way with room for its part ([`super::route`]): it turns the crew, or goes round something.
    Leg(Member, Id, Vec3, Quat),
    Passage(crate::assembly::Walk, Refusal),
}

/// #9142: where each of a crew holds the standing part at `world` from, for its place among `places` as the part is laid
/// down, by its number and its class (`size`): in the part's own frame, and on the ground. No farther out than a holder
/// stands, and the second at a side as far along from the first as both their bodies need: nearer it would never come, and
/// from farther out it would not reach the part past the other.
fn held_from(
    world: sim::ground::scene::Xform,
    spec: &Spec,
    places: &[(usize, Vec3)],
    size: impl Fn(usize) -> replica::kinds::sizes::Size,
) -> Option<Vec<(usize, Vec3, Vec3)>> {
    let own = |(k, p): &(usize, Vec3)| Some((*k, super::holding_stance::inverse(world, *p)?));
    let own: Vec<(usize, Vec3)> = places.iter().map(own).collect::<Option<_>>()?;
    let held = |&(k, p): &(usize, Vec3)| {
        let first = own
            .iter()
            .filter(|(o, q)| *o != k && q.x.signum() == p.x.signum() && q.z.abs() < p.z.abs());
        let past = first
            .map(|(o, q)| q.z.abs() + size(k).apart_mm(size(*o)) * 1000 + sim::spots::WAY_SLACK);
        let along = past.fold(p.z.abs(), i64::max);
        let out = spec.half_width + grips::HOLD_STAND + size(k).reach_more_mm() * 1000;
        let at = Vec3::new(p.x.signum() * out, 0, p.z.signum() * along);
        Some((k, at, world.point(at).ok()?))
    };
    own.iter().map(held).collect()
}

/// #9142: who takes a standing part down together, each with whether its hands are on it: those who hold it, then the
/// others of its crew, then `hands`, who come to it now.
fn who_takes(holds: &[grips::Hold], crew: &[Member], hands: &[&Member]) -> Vec<(Id, bool)> {
    let held = |b: Id| holds.iter().any(|h| h.body == b);
    (holds.iter().map(|h| (h.body, true)))
        .chain((crew.iter().filter(|m| !held(m.body))).map(|m| (m.body, false)))
        .chain(hands.iter().map(|m| (m.body, false)))
        .collect()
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

/// A joiner issues no carry commands. Its build retries the same spot while holding, just as when a body is in the way
/// (#9306): what it says of a load that would tip.
fn would_tip(r: Refusal) -> Refusal {
    if r.name != sim::activity::carry::UNBALANCED {
        return r;
    }
    let says = "the load would tip here. The crew is holding it and will try again when the ground below is clear.";
    refusal(r.name, says)
}

/// A part that is raised at its place, carried lying: how it is raised, how it lies now, and where its leader stands.
struct Laid {
    spec: Spec,
    actual: (Vec3, Quat),
    front: Vec3,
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

impl Engine {}

#[cfg(test)]
#[path = "steps/stand_back_tests.rs"]
mod stand_back_tests;
