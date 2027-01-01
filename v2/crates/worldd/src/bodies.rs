//! A committed move reaches the body (Engine v2 I4b, #3156): walk, sit, lie and rise from the gateway.
//!
//! [`crate::answers`] takes a move intent (a form's verb named `walk`, `sit`, `lie` or `rise`, as `eden:sit`; T10 rule 4
//! keeps `souls:` verbs for the engine's own) like any act: an id, a deadline and a place in the next tick. At that
//! tick it is committed here, and the body is driven only through what already moves bodies (`v2/docs/bodies.md`): a
//! walk is N7's walk skill run behind the host (`sim::host::Runner`, T9b/T9c), sent to a point (N9); a sit is B3's
//! reserved seat and B2's sit move (`sim::slots`, `sim::moves`); a lie is the same with B2's lie move and the stance
//! lie (C4, #3368); a rise is B3's rise. Each steps the one controller
//! (B1). Nothing here sets a pose or a position.
//!
//! - **Checked off the clock, committed on it** (K18b, #3175). A move's checks are its own: the controller's claims
//!   (T9 rule 4), the reach (B2), the seat free and in reach (B3), a route (N7). The route searches and the reach
//!   distances run on the world's planner thread (`sim::planner`), from the bodies as a tick left them, and come
//!   back for the next tick: a walk's place question goes in the tick it starts, with the bodies as that tick left
//!   them (#4974), so it gets its place and legs at the next tick; a sit or a rise is committed at
//!   the first tick after its reach is back, a tick later than asked. The clock commits: the claims, and the seat
//!   held or free and the distance against the move's reach, as B3 reserves a seat: one tick's sits are taken
//!   together, in B3's stable order. A move refused there ends by that name.
//! - **A thing with several seats** (C19, #3457). A sit names a thing; the world picks its free slot whose stand point
//!   is nearest the body (`Slots::free`, ties by slot), so three Souls share a sofa, each in its own slot, and a fourth
//!   is refused `place-taken`. A walk to a thing with no point goes to that slot's stand point. A restart hands each
//!   seated body back into the slot its logged pose names.

//! - **Ends by name.** A walk ends when its skill does: done, or failed by name. A sit or a rise ends when its move
//!   does: `done`, or cancelled by name (`claim-taken`, `out-of-reach`). A new move on a body whose walk is still
//!   going ends that walk `claim-taken`.
//! - **World time.** Bodies step in ticks of their own, of the world's tick length, caught up to the clock's world
//!   time at each tick: a late tick steps them more than once, never skips a step. Move phases are timers on K9's due
//!   list, fired against the same time.
//!
//! - **In the log** (K18, #3160). Each tick's part lists the bodies whose pose changed ([`Bodies::moved`]), a body in
//!   a seat with its stance ([`row`]); a restart builds each where the log last had it standing
//!   ([`Bodies::add_body_at`]) and hands each that sat back into its seat ([`Bodies::seat_placed`], K18c #3176), so
//!   the seat is held in the slots table again and a rise or another sit sees it. A body being carried across a link
//!   (a stair, a ladder) is written every tick it moves with the link and how far along it ([`row_on`], FOR-FABLE 8),
//!   but a restart reads no such row: its pose then lies on neither end's ground, so a restart stands it where its last
//!   row off the link has it (#4669: a kill mid-crossing once left every later restart refusing every move).
//!
//! - **Seen moving** (#3799). After each step the world writes each body's motion on its node, as T4's samples: at
//!   each hand-off (a start, a stop, a turn, a seat taken or left, a new floor) and every [`KEYFRAME_US`] while it
//!   moves; a change of frame is a leave and an arrive inside the zone first. So the tree, interest and the public
//!   stream follow the bodies ([`Bodies::motion`]).
//!
//! - **Who hears** (#3369). After each step of the controller the bodies call `sim::speech::heard`, which brings every
//!   body's interest set up to date and gives each utterance the step started its hearers as they are then; the world
//!   writes each as `sim::speech::entry` says ([`Bodies::heard`]).
//!
//! Not here: I7's accept-then-resolve (one answer, at the move's end), plans (I9).

mod bodies_added;
mod goals;
mod starts;
mod stepping;
mod wind;

pub use wind::*;

use sim::ground::Versions;
use sim::planner::{FormAnswer, FormKey, FormQuestion};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use replica::bodies::Family;
use replica::bodies::{Class, SkillShape, Want};
use replica::effects::Effect;
use replica::effects::{Actor, Refusal, fixture_bytes};
use replica::encode::{Name, Value, decode};
use replica::host::Progress;
use replica::ids::{Id, Minter, Scope};
use replica::intents::Intent;
use replica::kinds::sizes::{Build, Size};
use replica::move_check::{self, Seen, Verdict};
use replica::moves::{Effector, Move};
use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Vec3};
use replica::select::{self, Spot};
use replica::speech::Said;
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::Audience;
use sim::commit::bind::{Bound, Slot, bind};
use sim::commit::spot;
use sim::controller::Stance;
use sim::controller::{Driver, Part};
use sim::gaits::Paces;
use sim::host::Runner;
use sim::host::{Batches, Planned, ReachKey, ReachQuestion, Wants};
use sim::life::{Born, Life, Retired, Standing};
use sim::links::locks::DOOR_LOCKED;
use sim::mover::Body as Moved;
use sim::moves::{Fired, Instance, Moves, Reach};
use sim::planner::{Planner, Thread};
use sim::slots::{PlaceAt, Request, Slots};
use sim::speech::{self, Hearing};
use sim::spots::Target;
use sim::timers::DueList;
use sim::walk::town::Town;
use sim::walk::town::beside::Beside;
use skills::route::Route;
use skills::wind_down::{self, Do, Ground, Order, Phase, WindDown};

type R<T> = Result<T, Refusal>;

const SIT: &str = include_str!("../../replica/fixtures/moves/sit.diag");
const RISE: &str = include_str!("../../replica/fixtures/moves/rise.diag");
const LIE: &str = include_str!("../../replica/fixtures/moves/lie.diag");

/// A walk's speed, µm a second: `sim::gaits`' walk.
pub const WALK: i64 = sim::gaits::WALK.speed;

/// How far an away body lifted out of a standing slot walks back from it, µm (#5774): clear of the next Soul's way in.
pub const STEP_BACK: i64 = 1_000_000;

/// What an away body lifted out of a standing slot steps back from (#5774): the slot's floor, its thing's place on that
/// floor (else the slot's point), and the slot's facing as a unit vector (x, z), µm.
#[derive(Clone, Copy, Debug)]
struct StepBack {
    floor: Id,
    centre: Vec3,
    facing: [i64; 2],
}
/// #5254: how far from the point it was sent to a walk may end and be an arrival, mm (walks end within 0.3 m of their
/// goal), and how many times one that ends further off is sent again, while bodies move off its way, before it answers
/// `walk.stopped-short`.
pub const STOPPED_SHORT_MM: u64 = 400;
/// What held a walk off the point it was sent to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldOff {
    /// No way nearer: ground nobody stands on, or bodies on the way.
    Ground,
    /// The others at the point: it is done as near as they allow.
    Crowd,
    /// A wall between, or another room: no place on the point's own side could be walked to.
    Wall,
}
/// How far from a point in a doorway's or a stair's clearance a walk there may end and be done, mm: from the middle of a
/// passage some 4 m wide to a walker's room beside it (the test hall's double door, 2.4 m wide: 2.1 m).
pub const PASSAGE_MOST_MM: u64 = 4 * (sim::spots::CLEAR / 1_000).unsigned_abs();
/// Who is this near a thing is named to one who finds no place by it, µm.
const TAKEN_NEAR: i64 = 3 * sim::spots::PITCH;
/// How near a point another body has taken a walker must stand to be beside that body, mm: within a pace and a body's room
/// of the point. Its walk is done as near as the crowd allows there, though the never-stuck ladder gave it up (#7115) or
/// nobody can stand on the point itself (#10036).
pub const HELD_BESIDE_MM: u64 = 1_500;
pub const WALK_AGAIN: u8 = 6;
/// How near its point another body stands to be named as the one that held a walk off it (A2-4), µm: two rings of the
/// spot tables (`sim::spots::PITCH`).
pub const HELD_OFF_NEAR: i64 = 2 * sim::spots::PITCH;
/// How long after a walk stopped short it is sent again, µs: bodies in its way have time to move off (six times, three
/// seconds).
pub const WALK_AGAIN_AFTER: Micros = 500_000;
/// How many times in a row an activity's members off their places walk again with none of them brought onto its
/// place (#7081), each time after twice as long as the time before, from [`WALK_AGAIN_AFTER`] (0.5, 1, 2 and 4 s):
/// what keeps a place is given longer each time to move off, and the walks do not churn.
pub const PLACES_AGAIN: u8 = 4;

/// The last time an activity's members off their places walked again: how many they were, how many such times in a row
/// have brought nobody onto its place, when (world time), and when the first of these was.
type WalkedAgain = (usize, u8, Micros, Micros);

/// What an activity's members off their places do next ([`walk_again`]).
#[derive(Debug, PartialEq, Eq)]
enum Again {
    /// They stand a while longer.
    Wait,
    /// They walk again: how many such times in a row have brought nobody onto its place, and when the first was.
    Walk(u8, Micros),
    /// They stay where they stand, off their places.
    Leave,
}

/// Whether the `off` members of an activity still off their places walk again at `now`, by the `last` time they did
/// ([`Bodies::take_places`]), for no longer than `most` with nobody brought onto its place.
fn walk_again(last: Option<WalkedAgain>, off: usize, now: Micros, most: Option<Micros>) -> Again {
    let Some((were, idle, at, first)) = last else {
        return Again::Walk(0, now);
    };
    // The last walks brought a member onto its place: again at once.
    if off < were {
        return Again::Walk(0, now);
    }
    if idle >= PLACES_AGAIN || most.is_some_and(|most| now - first >= most) {
        return Again::Leave;
    }
    match now - at < WALK_AGAIN_AFTER << idle {
        true => Again::Wait,
        false => Again::Walk(idle + 1, first),
    }
}

/// How far from its place in an activity a member may stand and have taken it, µm (#7044): the farthest the spot
/// tables step a place off a co-member at rest ([`sim::spots::NUDGE`]) and a walk's arrival at the spot it was granted
/// ([`skills::route::AT_SPOT`]). A member farther off has not taken its place.
pub const ON_PLACE: i64 = sim::spots::NUDGE + skills::route::AT_SPOT;

/// Horizontal distance in µm for both taking and vacating a place.
fn place_gap(p: Vec3, q: Vec3) -> i128 {
    let x = u128::from(p.x.abs_diff(q.x));
    let z = u128::from(p.z.abs_diff(q.z));
    (x * x).saturating_add(z * z).isqrt() as i128
}

/// What [`Bodies::take_places`] found, by (activity, body): the members that have taken their places, and those
/// left off theirs where they stand, which no further walk would move.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    pub placed: Vec<(Id, Id)>,
    pub off: Vec<(Id, Id)>,
}

/// The engine's own speed of a walk at `gait` (0.135 G1): that gait's, or a walk's when it names none. How fast a body's
/// walk goes in its world is [`Bodies::pace`].
pub fn speed(gait: Option<&str>) -> i64 {
    gait.and_then(sim::gaits::Gait::named)
        .map_or(WALK, |g| g.speed)
}

pub use replica::move_check::Ask;

/// A move intent read: who moves, and what it asks, then its ranked fallbacks (moves of the same form on other
/// targets, C14 #3442).
#[derive(Clone, Debug)]
pub struct Asked {
    pub body: Id,
    pub actor: Actor,
    pub ask: Ask,
    pub fallbacks: Vec<Ask>,
}

/// Whether `v` is a form's arguments: a list of `[name, value]` pairs, a name as bytes.
fn form_args(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Array(a)) => a.first().is_some_and(
            |p| matches!(p, Value::Array(kv) if matches!(kv.first(), Some(Value::Bytes(_)))),
        ),
        _ => false,
    }
}

/// Reads a move intent (`replica::move_check::read`, the client's own reading): `None` when its verb is not a move,
/// else the ask and its fallbacks or the reason it is not one. A walk's point is parameter 1, `[x, y, z]` µm in its
/// target's frame.
pub fn read(intent: &Intent, body: Id) -> Option<Result<Asked, &'static str>> {
    // A sit or a lie naming a form's arguments (`[[name, value], ...]`, its seat) is the entry's own form, run by the
    // form runner with its walk (C17, #3453); a bare one is the move, unless its thing's entry declares that form's
    // walk to a free slot (`Acts::fixture_sit`).
    if matches!(intent.verb.as_str().split_once(':'), Some((ns, "sit" | "lie")) if ns != "souls")
        && form_args(intent.parameters.get(&1))
    {
        return None;
    }
    Some(move_check::read(intent)?.map(|mut asks| {
        let ask = asks.remove(0);
        Asked {
            body,
            actor: intent.actor,
            ask,
            fallbacks: asks,
        }
    }))
}

#[derive(Clone, Copy, Debug)]
enum Live {
    Walk,
    Place(Instance),
}

/// Only the exact slot and pending move's planner answer may supply a reach check.
struct Reached<'a> {
    cache: &'a BTreeMap<ReachKey, [i64; 2]>,
    order: Option<Id>,
    slot: Option<u64>,
    /// How much further than a standard body the body reaches, µm (#6521): a seat is reached from its edge.
    more: i64,
    /// The world's tree and its open ground, for a point on the plan (#8746).
    on: Option<(&'a Tree, Id)>,
}

/// How much further than a standard body `body` reaches, µm, by its admitted build's class (#6521).
fn reach_more(c: &sim::controller::Controller, body: Id) -> i64 {
    c.build(body)
        .map_or(0, |b| b.size.reach_more_mm().saturating_mul(1000))
}

impl Reach for Reached<'_> {
    fn distance(
        &self,
        body: Id,
        _effector: &Effector,
        _part: Option<&Name>,
        target: Id,
        point: &Name,
    ) -> Option<i64> {
        let [place, stand] = self.cache.get(&(body, target, self.slot?, self.order?))?;
        let edge = |d: i64| d.saturating_sub(self.more).max(0);
        match point.as_str() {
            "souls:slot" => Some(edge(*place)),
            "souls:stand" => Some(edge(*stand)),
            _ => None,
        }
    }

    fn on_plan(&self, _body: Id, floor: Id, at: Vec3) -> Option<[i64; 2]> {
        let (tree, ground) = self.on?;
        crate::acts::on_ground(tree, floor, ground, at).map(|p| [p.x, p.z])
    }
}

/// A sit or a rise asked, waiting for its reach from the planner: its intent, its body, the place (none for a rise
/// from no place).
#[derive(Clone, Copy, Debug)]
struct Waiting {
    id: Id,
    actor: Actor,
    body: Id,
    place: Option<Id>,
    /// A sit's or a lie's stance; `None` for a rise.
    stance: Option<Stance>,
}

/// The skill that turns a body where it stands: it takes all its legs for the turn and gives them back.
fn face_skill() -> SkillShape {
    SkillShape {
        name: Name::new("souls:face").unwrap_or_else(|| unreachable!("a name")),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: Vec::new(),
    }
}

/// Turns `body` to `facing` where it stands, only when the turn takes its legs from nothing: a walk, a follow, a body
/// settled on the ground or any other driver of its legs keeps them, and the body keeps its facing (review of #4925:
/// the turn as two begin to talk ended the follow one of them was in). For a turn as an activity begins or a form
/// starts; a walk's end turns with [`Bodies::face`].
pub(crate) fn turn_free(c: &mut sim::controller::Controller, body: Id, facing: Quat) {
    let turn = face_skill();
    let free = c
        .claims(body)
        .and_then(|k| k.plan(Driver::MAX, &turn).ok())
        .is_some_and(|s| s.cancelled.is_empty());
    if free && let Ok(d) = c.claim(body, &turn) {
        let _ = c.set(body, d, Part::Facing(facing));
        let _ = c.release(body, d);
    }
}

/// What a restart did with a body ([`crate::unstick::restarted`]): the body, how, by name, the node it is on now, where
/// the log had it, where it is placed or lands, and the line of holds it comes down, if any (#7373).
type Restarted = (
    Id,
    &'static str,
    Id,
    Vec3,
    Vec3,
    Option<replica::moves::HoldLine>,
);

/// How a restart names a body it found on a line of holds and carries down them (#7373).
pub const RESUME_HOLDS: &str = "resume-holds";

/// How a restart names a body it handed back into a place it cannot rise from (an older build's hand-in, #8451) and let
/// out along a straight way out to its floor, carried there (#8470, `sim::slots::Slots::let_out_restored`).
pub const RESUME_LET_OUT: &str = "resume-let-out";

/// How a restart names a body it handed back into a place it cannot rise from and holds there, with no way out at all
/// (#8470): its entry carries the refusal (`sim::slots::NO_WAY_OUT`) in words.
pub const RESUME_BOXED_IN: &str = "resume-boxed-in";

/// #9074: the most presets a too-narrow answer's next step names.
const WEAR_NAMED: usize = 3;

/// #9074: a too-narrow answer's next step after "walk somewhere else" ([`sim::routes::WEAR_STEP`]'s place): wearing the
/// world's `presets` whose class `reaches` the goal (at most `most`, the largest class first, then by name), or, when
/// none does, that no body this world has fits the way.
pub fn wear_step(
    presets: &[(String, Size)],
    reaches: impl Fn(Size) -> bool,
    most: usize,
) -> String {
    let mut fit: Vec<_> = presets.iter().filter(|(_, size)| reaches(*size)).collect();
    fit.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    fit.dedup_by(|a, b| a.0 == b.0);
    if fit.is_empty() {
        return "; no body this world has fits it".to_owned();
    }
    let named: Vec<_> = fit
        .iter()
        .take(most)
        .map(|(n, _)| format!("wear {n}"))
        .collect();
    format!(", or wear a smaller body: {}", named.join(" or "))
}

/// What a walk's goal was moved off: the passage in whose clearance it lay (the thing it belongs to, and its kind), or, with
/// no kind, the thing that stands there (#11675).
pub type MovedOff = (Id, Option<sim::links::Kind>);

/// The world's bodies: a town, the runner of skills over it with the one controller, and the moves and seats.
pub struct Bodies {
    /// #9074: the world's body catalogue as a too-narrow answer names it, each preset's name and class (none: the world
    /// was not given one, and the answer keeps sim's own words).
    presets: Option<Vec<(String, Size)>>,
    /// Larger preset classes, so sending a walk never scans the catalogue.
    preset_classes: BTreeSet<Size>,
    /// #8354: the parts whose drawn turn is not over, as the forms last saw them ([`crate::swing::Turning`]): a walk is
    /// not sent to end in one.
    pub turning: Arc<Vec<(crate::swing::Swung, Micros)>>,
    pub runner: Runner,
    pub town: Town,
    pub slots: Slots,
    pub orders: sim::orders::Orders,
    moves: Moves,
    due: DueList,
    mint: Minter,
    sit: Move,
    lie: Move,
    rise: Move,
    /// The move each body is doing for an intent.
    live: BTreeMap<Id, (Id, Live)>,
    /// Intents ended between steps (a walk replaced): the intent and how.
    ended: Vec<(Id, Result<(), String>)>,
    /// The walks that ended `done` as near their goal as a crowd there allows (A2-4), until the answer is written.
    pub short: BTreeSet<Id>,
    /// #5254: each walk to a point that ended more than [`STOPPED_SHORT_MM`] from it, how far (mm) and what held it off,
    /// until its answer is written: it answers `walk.stopped-short`, never as an arrival, but for a crowd.
    pub stopped_short: BTreeMap<Id, (u64, HeldOff)>,
    /// #5254: each walk done at a place moved off the point it was sent to (that point in a passage's clearance or off
    /// its ground), how far, mm, and the passage it cleared (the thing it belongs to and its kind; none off the
    /// ground) or the thing that stands at that point (no kind, #11675), until its answer is written.
    pub goal_moved: BTreeMap<Id, (u64, Option<MovedOff>)>,
    /// Each walk refused every place it could be granted (`spot-none-near`, `spot-none-free`), and each sit, lie or rise
    /// refused at its contact: why, and what to do next, until its answer is written (#5582).
    pub no_spot: BTreeMap<Id, Refusal>,
    /// Each walk done as near as the crowd allows (A2-4): the other body nearest its point there, until its answer is
    /// written (its end's field 11).
    pub held_off_by: BTreeMap<Id, Id>,
    /// How many times each such walk was sent again while bodies moved round its goal ([`WALK_AGAIN`]).
    walked_again: BTreeMap<Id, u8>,
    /// #8513: each walk sent to a thing's own place, as the world had it when the walk was last sent: the node it was
    /// in and its point there. Read again when the walk ends; kept until then, however it ends.
    aimed: BTreeMap<Id, (Id, Vec3)>,
    /// #9242: the walks of the next [`Bodies::start_committed_in`] that end beside the thing they name: it, and where.
    beside: BTreeMap<Id, (Id, Target)>,
    /// #9242: the walks that were sent to end beside the thing they name, until they end.
    beside_it: BTreeSet<Id>,
    /// #8513: the closed kinds of the world's entries ([`crate::closed::Closed`]): a thing in a closed container is out
    /// of a walk's sight. Set by `answers::start` from the world's entries (#8919), never by its caller.
    pub(crate) closed: Arc<crate::closed::Closed>,
    /// #8513: each walk ended away from a thing whose place changed at every end of it ([`WALK_AGAIN`] sends), and
    /// how far from the thing the body stood then, mm (none in another frame), until its answer is written.
    pub thing_moved: BTreeMap<Id, Option<u64>>,
    /// The candidate each started intent took: its rank in the ranked list and its target (C14).
    took: BTreeMap<Id, (usize, Option<Id>)>,
    /// Each started walk's target, and the point on it when it was sent to one, kept to its end however it ends
    /// (0.133): how far from it a done walk ended is measured then.
    walked_to: BTreeMap<Id, (Id, Option<Vec3>)>,
    /// #11675: each walk sent beside what stands at the point it was sent to, or off a wall or an edge too near it
    /// (#11757; [`sim::walk::town::beside`]), until it ends however it ends.
    by_thing: BTreeMap<Id, Beside>,
    /// Each done walk's target and how far from it the walk ended, mm, until its end is written ([`Bodies::away`]).
    away_of: BTreeMap<Id, (Id, u64)>,
    /// Each body's pose as last written to the log ([`Bodies::moved`]).
    logged: BTreeMap<Id, Pose>,
    /// Where each body crossing a link was last written in a tick's record (FOR-FABLE 8): `logged` keeps where it
    /// last stood, for a restart.
    crossed: BTreeMap<Id, Pose>,
    /// The climb each body on a ladder is published with (#5563, [`crate::climbs`]).
    climbs: crate::climbs::Climbs,
    /// Each body's motion as the world last wrote it to its node ([`Bodies::motion`]); read from the tree when absent.
    shown: BTreeMap<Id, Shown>,
    /// Actual pre-step endpoints of rest-to-motion transitions not yet published. A catch-up may contain several.
    motion_starts: BTreeMap<Id, Vec<(Micros, Pose)>>,
    /// #11000: the bodies that moved by the drive of their own legs, or over a link they cross, since [`Bodies::stepped`].
    stepped: BTreeSet<Id>,
    /// The planner thread: route searches and reach distances, off the clock (K18b, #3175).
    planner: Thread,
    /// How long a tick waits for each of the planner's batches: `None` as long as it takes (lockstep, the default),
    /// else a bound (a free-running clock never stops for the planner; a late batch is read at a later tick).
    pub wait: Option<Duration>,
    /// A replay's record of the planner (K18b): at these body times, take only this many batches (each other body
    /// tick takes every batch out, waiting as long as it takes). Read from the recorder's `Planned` inputs.
    pub schedule: BTreeMap<Micros, u64>,
    /// Where a free-running clock took fewer batches than were out, for the recorder: body time and batches taken.
    late: Vec<(Micros, u64)>,
    /// The planner's answers for the next tick; a queue's approach reads them too (`crate::orders::step`, B7c).
    pub(crate) planned: Planned,
    /// Batches sent to the planner and taken back so far (S8): a request still out is not asked again.
    sent: u64,
    taken: u64,
    /// The lines queues asked of the planner still out (S8): the spot asked and the batch it went in (B7c).
    order_out: BTreeMap<Id, (Vec3, u64)>,
    /// Form questions out at the planner (S8): each cursor's generation and the batch it went in.
    forms_out: BTreeMap<FormKey, (u64, u64)>,
    pub(crate) form_map: Arc<Versions>,
    pub(crate) form_answers: BTreeMap<FormKey, FormAnswer>,
    pub(crate) form_questions: BTreeMap<FormKey, FormQuestion>,
    /// The reach distances last found, by body and seat.
    reached: BTreeMap<ReachKey, [i64; 2]>,
    /// Sits and rises waiting for their reach, in the order asked.
    waiting: Vec<Waiting>,
    /// Bare sits and lies out of their place's reach where the body stood, each walking to the place's stand point first
    /// (#7253: as a form's sit walks to its seat), by intent, as asked. Kept until the sit is
    /// answered: once its walk has ended it is asked once more, and answered however it goes.
    approach: BTreeMap<Id, Waiting>,
    /// Those walks sent since the world last asked its new walks' places, `(body, intent)`: their places are asked with
    /// the gateway's walks of the same tick (#4974).
    approach_sent: Vec<(Id, Id)>,
    /// Every body's interest set (B11, R4), kept as the bodies move.
    hearing: Hearing,
    /// The utterances started since the world last took them, each with its speaker, its record (hearers resolved
    /// when it started) and the world time it started: the world writes each.
    pub heard: Vec<(Id, Said, Micros)>,
    /// The wind-down (B16, #2751): the one rule by which the world moves a body its agent did not order.
    pub wind: WindDown,
    /// Its records since the world last took them, cause and actor the world; and the never-stuck ladder's (0.133 N1,
    /// [`crate::unstick`]), which the world writes the same way.
    pub wind_log: Vec<Effect>,
    /// #8853: bare sits that wait on a body standing still in their way, by intent: when the wait ends at the latest,
    /// and the body last named.
    still_sit: BTreeMap<Id, (Micros, Id)>,
    /// The bodies each such wait has told: each once per wait.
    sit_told: BTreeMap<Id, BTreeSet<Id>>,
    /// #8853: each such wait as it begins, or as the body in its way changes, for the answers to note in the act's
    /// receipt: the intent, the wait's end, the words.
    pub sit_waits: Vec<(Id, Micros, String)>,
    /// What a restart did with each body the log had where it may not stand (E11d, killed during a climb out), or
    /// could not place again where the log had it, by name: `climb-out` or `resume-nearest` (carried on along a clean
    /// way), `resume-seated` (back in the place it was climbing out of), `resume-seated-other` (that place taken:
    /// another free place of its thing), `resume-placed` (standing at its floor's nearest free legal point),
    /// `resume-stood` (logged seated, its seat taken or gone: standing), `resume-lifted` (logged more than 35 mm below
    /// its floor, its ground corrected since: standing on it, #5993), `resume-entry` (standing at the world's entry),
    /// [`RESUME_LET_OUT`] or [`RESUME_BOXED_IN`] (#8470: handed back into a place it cannot rise from, let out along a
    /// straight way out, or held there with none). Each is also an entry on the body ([`crate::unstick::restarted`]).
    pub resumed: Vec<(Id, &'static str)>,
    /// The restart's entries the next step writes: body, how, node, from and to ([`Bodies::restarted_as`]).
    restarts: Vec<Restarted>,
    /// Why a restart left a body as it did, in words its client can show, by body: the refusal of a way out for one it
    /// holds in a place it cannot rise from ([`RESUME_BOXED_IN`], `sim::slots::NO_WAY_OUT`). Written with its entry.
    restart_why: BTreeMap<Id, String>,
    /// The bodies a restart holds on a line of holds while its foot is taken or blocked (#7478), each brought down as
    /// soon as the foot is clear ([`Bodies::down_when_clear`]).
    pub on_holds: BTreeSet<Id>,
    /// The bodies found sunk after the last tick (#5916, [`sim::walk::town::BODY_SUNK`]): each named once when it
    /// becomes so, and counted in health ([`crate::measures::SUNK`]).
    sunk: BTreeSet<Id>,
    /// The bodies placed at their floor's nearest legal point with no clean way on, each with its floor, where the log
    /// had it and its build: [`Bodies::begin`] seats each again or leaves it standing there.
    held_off: Vec<(Id, Id, Vec3, Build)>,
    /// The never-stuck ladder over the bodies' walks (0.133 N1).
    pub unstuck: crate::unstick::Unstuck,
    /// The rule's own move going on each body, by its intent id.
    wind_moves: BTreeMap<Id, Id>,
    /// #11082: the walk off others' work the world has each such body take ([`Bodies::lead_off`]), by its id.
    led_off: BTreeMap<Id, Id>,
    /// #5774: each away body the world is lifting out of a standing slot ([`Bodies::stand_away`]), with what it then
    /// steps back from, so it does not stand where the next Soul takes the slot.
    step_back: BTreeMap<Id, StepBack>,
    /// Each member's walk to its place in an activity (0.135 G3), by (activity, body): the walk, and the place it
    /// goes to, whether the walk uses a membership join and the starting distance to that place (µm).
    place_moves: BTreeMap<(Id, Id), (Id, Vec3, bool, i128)>,
    /// Each member off its place after a walk there (#7044: it ended elsewhere, or could not start), by (activity,
    /// body), with that place: it waits where it stands until its activity's other place walks have ended, then walks
    /// again ([`Bodies::take_places`]).
    places_off: BTreeMap<(Id, Id), Vec3>,
    /// Per activity, the last time its members off their places walked again (#7044).
    places_again: BTreeMap<Id, WalkedAgain>,
    /// #7794: the members a build holds back on this pass so that another gets by, by (activity, body), and those of
    /// them that have not set out again. Such a stand is no sign of a way come free: it leaves `places_again` as it is.
    pub(crate) stand_by: BTreeSet<(Id, Id)>,
    stood_by: BTreeSet<(Id, Id)>,
    /// Each body the rule put to sleep on the ground: the driver holding it lying.
    sleeping: BTreeMap<Id, Driver>,
    /// Those the world walks out of a way in their sleep, each with where to ([`Bodies::sleepers_aside`], #11528).
    asides: BTreeMap<Id, Vec3>,
    /// The things with a seat in each room, by kind (#3178): under the floor each seat is on and each node above its
    /// thing, and under its plain kind and the entry it goes by. A sit by kind looks its room and kind up here
    /// ([`Bodies::seat_by_kind`]), never scans the tree.
    rooms: Rooms,
    /// #8641: how fast a walk, a jog and a run go in this world ([`Bodies::set_paces`]).
    paces: Paces,
    /// #11543: the world's own rule for how fast a Soul goes on a walk ([`Bodies::ask_pace`]), if it has one.
    pub(crate) pace_rule: Option<crate::addons::Own>,
    /// What that rule said for the acts under way.
    own_pace: crate::addons::pace::Said,
    /// #8641: the bodies that carry a load with their crew, as the engine last said ([`crate::engine::Engine::tell_laden`]).
    /// Said only in a world whose paces are its own; empty in every other.
    pub(crate) laden: BTreeSet<Id>,
}

/// [`Bodies::rooms`]: (room, kind) to the things with a seat there, and each of them to where it is filed, so taking one
/// out reads no other (#4932).
#[derive(Default)]
struct Rooms {
    of: BTreeMap<(Id, String), BTreeSet<Id>>,
    at: BTreeMap<Id, BTreeSet<(Id, String)>>,
}

impl Rooms {
    fn put(&mut self, room: Id, kind: &str, thing: Id) {
        let key = (room, kind.to_owned());
        self.at.entry(thing).or_default().insert(key.clone());
        self.of.entry(key).or_default().insert(thing);
    }
}

/// Files `thing`, its seat on `floor`, in `rooms` as `tree` holds it ([`Bodies::rooms`]).
fn file(rooms: &mut Rooms, tree: &Tree, thing: Id, floor: Id) {
    let node = |id: Id| tree.node(tree.handle(id)?);
    let Some(n) = node(thing) else {
        return;
    };
    let plain = replica::world_model::plain(n.kind().as_str()).to_owned();
    let entry = import_eden::entry_name(n.kind().as_str(), n.fields());
    let entry = entry.split('@').next().unwrap_or(entry).to_owned();
    let mut room = Some(floor);
    let mut up = n.parent();
    for _ in 0..64 {
        let Some(r) = room else { break };
        for k in [&plain, &entry] {
            rooms.put(r, k, thing);
        }
        room = up;
        up = up.and_then(|u| node(u)?.parent());
    }
}

/// Takes `things` out of every room of `rooms` they are filed in ([`Bodies::refile_seats`]); a room and kind left
/// with no thing is dropped.
fn unfile(rooms: &mut Rooms, things: &BTreeSet<Id>) {
    for thing in things {
        for key in rooms.at.remove(thing).unwrap_or_default() {
            let Some(filed) = rooms.of.get_mut(&key) else {
                continue;
            };
            filed.remove(thing);
            if filed.is_empty() {
                rooms.of.remove(&key);
            }
        }
    }
}

/// Where the log last had each body: its pose, and its stance when that pose is in a seat's slot (K18, #3160;
/// K18c, #3176). What a restart builds its bodies at.
pub type Placed = BTreeMap<Id, (Pose, Option<Stance>)>;

/// Where the log last had each body held in a seat's place away from that place's spot (#7265): moving over from it,
/// or gliding back to it. A restart hands it back to that place ([`Bodies::seat_placed`]).
pub type HeldFrom = BTreeMap<Id, u32>;

/// The bodies whose pose changed since the tick's record last read them, a seated one with its stance, one on a link
/// (a stair, a ladder) with the link and how far along it, in millionths (FOR-FABLE 8), one moving over to another
/// place of its thing, or a seated one away from its place's spot, with the place it is held in (#7265)
/// ([`Bodies::moved`]).
pub type MovedRows = Vec<(Id, Pose, Option<Stance>, Option<(Id, u32)>, Option<u32>)>;

/// About how often a moving body's motion is written while nothing else about it changes (#3799): 200 ms of world
/// time, counted in whole ticks.
pub const KEYFRAME_US: Micros = 200_000;

/// A body's motion as the world last wrote it on its node (#3799): its pose, its velocity and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    pose: Pose,
    linear: Vec3,
    at: Micros,
    audience: Audience,
}

impl Shown {
    /// What the tree holds of `body`'s motion: its place in its parent's frame, and its last sample's velocity and time.
    fn of(tree: &Tree, body: Id) -> Option<Shown> {
        let n = tree.node(tree.handle(body)?)?;
        let place = n.place()?;
        let pose = Pose {
            frame: Frame {
                node: n.parent()?,
                slot: n.slot(),
            },
            position: place.position,
            orientation: place.orientation,
            support: place.support,
        };
        let (linear, at) = n
            .moved()
            .map_or((Vec3::ZERO, Micros::MIN), |m| (m.linear, m.at));
        Some(Shown {
            pose,
            linear,
            at,
            audience: n.audience(),
        })
    }
}

/// One body's motion to write this tick (#3799): T4's sample on its node, after a change of parent to `to` when its
/// frame changed (into a seat's slot, out of one, onto another floor).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    pub audience: Audience,
    pub to: Option<Pose>,
    pub handoff: HandOff,
}

/// Whether the walk turned or changed pace between two velocities: on the ground plane, more than about 7 degrees
/// of heading, or a speed outside three quarters to four thirds of the last.
fn turned(a: Vec3, b: Vec3) -> bool {
    let (ax, az, bx, bz) = (
        i128::from(a.x),
        i128::from(a.z),
        i128::from(b.x),
        i128::from(b.z),
    );
    let (dot, cross) = (ax * bx + az * bz, ax * bz - az * bx);
    let (a2, b2) = (ax * ax + az * az, bx * bx + bz * bz);
    dot <= 0 || cross * cross * 64 > dot * dot || b2 * 16 < a2 * 9 || b2 * 9 > a2 * 16
}

/// A body's row in a tick's part (K18's `answers::BODIES`): `[body, pose]`, or `[body, pose, stance]` in a seat
/// (1 sit, 2 lie, 3 stand in a standing slot, #3598), or `[body, pose, [link, along]]` while it is carried across a
/// link (FOR-FABLE 8: a stair, a ladder): its place on the link's line, the link, and how far along it, in millionths.
pub fn row(body: Id, pose: &Pose, stance: Option<Stance>) -> Value {
    let mut r = vec![body.to_value(), pose.to_value()];
    match stance {
        Some(Stance::Sit) => r.push(Value::Uint(1)),
        Some(Stance::Lie) => r.push(Value::Uint(2)),
        Some(Stance::Stand) => r.push(Value::Uint(3)),
        None => {}
    }
    Value::Array(r)
}

/// A body's row ([`row`]) moving over from place `from` of its seat's slot to another place (#7265): `[body, pose,
/// stance, from]`.
pub fn row_from(body: Id, pose: &Pose, stance: Option<Stance>, from: Option<u32>) -> Value {
    let mut r = row(body, pose, stance);
    if let (Value::Array(r), Some(_), Some(k)) = (&mut r, stance, from) {
        r.push(Value::Uint(u64::from(k)));
    }
    r
}

/// The place a row's body moves over from ([`row_from`]), if it names one.
pub fn read_from(v: &Value) -> Option<u32> {
    let Value::Array(p) = v else { return None };
    let [_, _, Value::Uint(1..=3), Value::Uint(k)] = p.as_slice() else {
        return None;
    };
    u32::try_from(*k).ok()
}

/// A body's row while it is carried across `link`, `along` millionths of the way ([`row`]).
pub fn row_on(body: Id, pose: &Pose, (link, along): (Id, u32)) -> Value {
    Value::Array(vec![
        body.to_value(),
        pose.to_value(),
        Value::Array(vec![link.to_value(), Value::Uint(u64::from(along))]),
    ])
}

/// Whether a row is a body's on a link ([`row_on`]): its third item is a list, read or not.
pub fn on_link(v: &Value) -> bool {
    matches!(v, Value::Array(p) if matches!(p.get(2), Some(Value::Array(_))))
}

/// The link and how far along it a row names, when it is a body's on a link ([`row_on`]).
pub fn read_link(v: &Value) -> Option<(Id, u32)> {
    let Value::Array(p) = v else { return None };
    let [_, _, Value::Array(on)] = p.as_slice() else {
        return None;
    };
    let [link, Value::Uint(along)] = on.as_slice() else {
        return None;
    };
    Some((
        replica::effects::read_id(link).ok()?,
        u32::try_from(*along).ok()?,
    ))
}

/// A row read back: the body, its pose and its stance in a seat.
pub fn read_row(v: &Value) -> Option<(Id, Pose, Option<Stance>)> {
    let Value::Array(p) = v else { return None };
    let (id, pose, rest) = match p.as_slice() {
        [id, pose, rest @ ..] => (id, pose, rest),
        _ => return None,
    };
    let stance = match rest {
        [Value::Uint(1)] | [Value::Uint(1), Value::Uint(_)] => Some(Stance::Sit),
        [Value::Uint(2)] | [Value::Uint(2), Value::Uint(_)] => Some(Stance::Lie),
        [Value::Uint(3)] | [Value::Uint(3), Value::Uint(_)] => Some(Stance::Stand),
        _ => None,
    };
    Some((
        replica::effects::read_id(id).ok()?,
        Pose::from_value(pose).ok()?,
        stance,
    ))
}

fn load(text: &str) -> R<Move> {
    let v = decode(&fixture_bytes(text)?)
        .map_err(|e| Refusal {
            name: "move-unread",
            detail: e.to_string(),
        })?
        .value;
    Move::from_value(&v)
}

impl Bodies {
    /// No bodies yet, over `town`, stepped in ticks of `tick` µs.
    pub fn new(town: Town, tick: Micros) -> R<Bodies> {
        let copy = town.copy().map_err(|e| Refusal {
            name: "planner-town",
            detail: e,
        })?;
        Bodies::with_planner(town, copy, tick)
    }

    /// No bodies yet, over `town`, with `copy` (built by [`Town::copy`]) the planner's town (K18b): a world builds the
    /// copy with its town, before its clock and watchdog start, as a large town takes a while to build.
    pub fn with_planner(mut town: Town, mut copy: Town, tick: Micros) -> R<Bodies> {
        // The spot tables' record is a test's: a served world keeps none (#2803).
        town.spots.forget_record();
        copy.spots.forget_record();
        let planner = Thread::spawn(Planner::new(copy)).map_err(|e| Refusal {
            name: "planner-thread",
            detail: e.to_string(),
        })?;
        Ok(Bodies {
            presets: None,
            preset_classes: BTreeSet::new(),
            turning: Arc::default(),
            planner,
            wait: None,
            schedule: BTreeMap::new(),
            late: Vec::new(),
            planned: Planned::default(),
            sent: 0,
            taken: 0,
            order_out: BTreeMap::new(),
            forms_out: BTreeMap::new(),
            reached: BTreeMap::new(),
            waiting: Vec::new(),
            approach: BTreeMap::new(),
            approach_sent: Vec::new(),
            // The controller's input log is a test's: a served world keeps its inputs in its own log (#2803).
            runner: {
                let mut runner = Runner::new(tick);
                runner.controller.forget_log();
                runner
            },
            form_map: Arc::new(town.versions.clone()),
            form_answers: BTreeMap::new(),
            form_questions: BTreeMap::new(),
            town,
            slots: Slots::new(),
            orders: sim::orders::Orders::new(),
            paces: Paces::default(),
            pace_rule: None,
            own_pace: Default::default(),
            laden: BTreeSet::new(),
            moves: Moves::new(),
            due: DueList::new(),
            mint: Minter::new(Scope([0xb4; 16])),
            sit: load(SIT)?,
            lie: load(LIE)?,
            rise: load(RISE)?,
            live: BTreeMap::new(),
            ended: Vec::new(),
            short: BTreeSet::new(),
            stopped_short: BTreeMap::new(),
            goal_moved: BTreeMap::new(),
            no_spot: BTreeMap::new(),
            held_off_by: BTreeMap::new(),
            walked_again: BTreeMap::new(),
            aimed: BTreeMap::new(),
            beside: BTreeMap::new(),
            beside_it: BTreeSet::new(),
            closed: Arc::default(),
            thing_moved: BTreeMap::new(),
            took: BTreeMap::new(),
            walked_to: BTreeMap::new(),
            by_thing: BTreeMap::new(),
            away_of: BTreeMap::new(),
            logged: BTreeMap::new(),
            crossed: BTreeMap::new(),
            climbs: Default::default(),
            shown: BTreeMap::new(),
            motion_starts: BTreeMap::new(),
            stepped: BTreeSet::new(),
            hearing: Hearing::new(),
            heard: Vec::new(),
            // A test world shortens the wind-down's clocks (seconds: wander, zombie, leg min, leg max, bound).
            wind: WindDown::new(
                std::env::var("WORLDD_WIND_DOWN")
                    .ok()
                    .and_then(|t| WindDown::knobs_from(&t))
                    .unwrap_or(wind_down::KNOBS),
            ),
            wind_log: Vec::new(),
            still_sit: BTreeMap::new(),
            sit_told: BTreeMap::new(),
            sit_waits: Vec::new(),
            resumed: Vec::new(),
            on_holds: BTreeSet::new(),
            restarts: Vec::new(),
            restart_why: BTreeMap::new(),
            sunk: BTreeSet::new(),
            held_off: Vec::new(),
            unstuck: crate::unstick::Unstuck::default(),
            wind_moves: BTreeMap::new(),
            led_off: BTreeMap::new(),
            step_back: BTreeMap::new(),
            place_moves: BTreeMap::new(),
            places_off: BTreeMap::new(),
            places_again: BTreeMap::new(),
            stand_by: BTreeSet::new(),
            stood_by: BTreeSet::new(),
            sleeping: BTreeMap::new(),
            asides: BTreeMap::new(),
            rooms: Rooms::default(),
        })
    }

    pub fn classes(&self) -> BTreeMap<Id, Size> {
        self.runner
            .controller
            .ids()
            .filter_map(|id| {
                let size = self.runner.controller.build(id)?.size;
                (size != Size::Standard).then_some((id, size))
            })
            .collect()
    }

    /// The newest intent of its Soul's that `body` is at (#8136): a walk or a seat it takes or waits for, and its standing
    /// order.
    pub(crate) fn own_order(&self, body: Id) -> Option<Id> {
        let waits = self.waiting.iter().chain(self.approach.values());
        let waits = waits.filter(|w| w.body == body).map(|w| w.id);
        let live = self.live.get(&body).map(|(id, _)| *id);
        let order = self.orders.open(body).map(|o| o.intent);
        waits.chain(live).chain(order).max()
    }

    pub(crate) fn wear_basis(&self, body: Id) -> R<sim::controller::BuildBasis> {
        let basis = self
            .runner
            .controller
            .build_basis(body)
            .ok_or_else(|| refusal("body-unknown", body))?;
        self.runner.controller.check_build(&basis)?;
        if self.runner.running(body)
            || self.live.contains_key(&body)
            || self.orders.open(body).is_some()
            || self.slots.held_by(body).is_some()
        {
            return Err(refusal("body-change-in-use", body));
        }
        Ok(basis)
    }
    pub(crate) fn commit_wear<T>(
        &mut self,
        basis: &sim::controller::BuildBasis,
        build: Build,
        moved: Moved,
        commit: impl FnOnce() -> R<T>,
    ) -> R<T> {
        self.wear_basis(basis.moved.id)?;
        let value = self
            .runner
            .controller
            .commit_build(basis, moved, build, commit)?;
        self.town.set_class(basis.moved.id, build.size);
        self.slots.admit(basis.moved.id, build);
        self.form_map = Arc::new(self.town.versions.clone());
        self.planned.keep_map(&self.form_map);
        // The reach answers already back stay (#6557): each is a straight distance between a body's spot and a
        // place's stand point, which a wear moves for no one, and the wearer's class is read at contact. Dropping
        // them cancelled another body's sit `out-of-reach` at its contact whenever a wear landed during it.
        self.form_answers.clear();
        Ok(value)
    }

    /// Confirms the exact authoritative preparation basis before any replica write.
    pub(crate) fn check_map(
        &self,
        maps: &mut crate::buildsafe::PreparedMaps,
    ) -> Result<(), replica::edit::Refused> {
        match self.check_map_or_walked(maps)? {
            None => Ok(()),
            Some(_) => {
                // One of them is in the world no more (#8744), else one walked on, came or went.
                let gone = |t: &sim::controller::PreparedRebind| {
                    let body = t.before.moved.id;
                    self.runner.controller.build_basis(body).is_none()
                };
                let said = match maps.rebinds.iter().any(gone) {
                    true => sim::controller::BODY_LEFT,
                    false => sim::controller::BODY_MOVED,
                };
                Err(replica::edit::Refused {
                    op: None,
                    name: "edit.body-stale",
                    detail: said.into(),
                })
            }
        }
    }

    /// As `check_map`, but when the map holds and only the bodies about the change differ, the current bases of those it
    /// concerns now, for a reprepare off the clock: one walked out of its prepared triangle (B12b), or came onto the
    /// changed ground, went from it, or began or ended something there (#10418).
    ///
    /// First they are placed here, as they stand now, on the ground kept with the map ([`PreparedMaps::placed_here`]). A
    /// tick moves the bodies before it writes, so in a crowd somebody has always walked on since the map was prepared, and
    /// a map made again for that would meet the same at the next tick. Every guard is asked again after it. One who has no
    /// place there, as where the thing comes to stand, is left to the reprepare.
    ///
    /// [`PreparedMaps::placed_here`]: crate::buildsafe::PreparedMaps::placed_here
    pub(crate) fn check_map_or_walked(
        &self,
        maps: &mut crate::buildsafe::PreparedMaps,
    ) -> Result<Option<Vec<sim::controller::BuildBasis>>, replica::edit::Refused> {
        let Some(current) = self.walked_on(maps)? else {
            return Ok(None);
        };
        let Some(here) = maps.placed_here(&current) else {
            return Ok(Some(current));
        };
        let was = std::mem::replace(&mut maps.rebinds, here);
        if matches!(self.walked_on(maps), Ok(None)) {
            maps.here += 1;
            return Ok(None);
        }
        maps.rebinds = was;
        Ok(Some(current))
    }

    /// Whether the map holds with the bodies it was prepared for, or else those it concerns now
    /// ([`Self::check_map_or_walked`]).
    fn walked_on(
        &self,
        maps: &crate::buildsafe::PreparedMaps,
    ) -> Result<Option<Vec<sim::controller::BuildBasis>>, replica::edit::Refused> {
        if !Arc::ptr_eq(&maps.before, &self.form_map) {
            return Err(replica::edit::Refused {
                op: None,
                name: "edit.stale",
                detail: "the prepared map changed".into(),
            });
        }
        let live = maps.live()?;
        let current: Vec<_> = self
            .runner
            .controller
            .bodies()
            .filter_map(|body| self.runner.controller.build_basis(body.id))
            .filter(|b| live.affects(b, self.town.ground))
            .collect();
        let now: BTreeSet<_> = current.iter().map(|b| b.moved.id).collect();
        let prepared: BTreeSet<_> = maps
            .rebinds
            .iter()
            .map(|target| target.before.moved.id)
            .collect();
        if now != prepared {
            return Ok(Some(current));
        }
        let certified = match self.runner.controller.certify_or_walked(&maps.rebinds) {
            Ok(certified) => certified,
            Err(r) if r.name == "edit.body-stale" && r.detail == sim::controller::BODY_MOVED => {
                return Ok(Some(current));
            }
            Err(r) => {
                return Err(replica::edit::Refused {
                    op: None,
                    name: r.name,
                    detail: r.detail,
                });
            }
        };
        self.town
            .check_install(live)
            .and_then(|()| self.town.check_landings(live, &self.runner.controller))
            .map_err(|r| replica::edit::Refused {
                op: None,
                name: r.name,
                detail: r.detail,
            })?;
        match certified {
            sim::controller::Certified::Ready(_) => Ok(None),
            sim::controller::Certified::WalkedOn => Ok(Some(current)),
        }
    }

    /// #8271: [`Self::commit_map`] for a check-only edit: the map basis, the rebinds it would certify and the walkers'
    /// town's own transaction on the prepared map and part, with `check` (the live write's guards, writing nothing)
    /// where the commit's write would be; the town's transaction is then rolled back, whatever `check` answered.
    pub(crate) fn check_commit_map(
        &mut self,
        maps: &mut crate::buildsafe::PreparedMaps,
        check: impl FnOnce() -> Result<(), replica::edit::Refused>,
    ) -> Result<(), replica::edit::Refused> {
        self.check_map(maps)?;
        self.runner
            .controller
            .certify_rebinds(&maps.rebinds)
            .map_err(|r| replica::edit::Refused {
                op: None,
                name: r.name,
                detail: r.detail,
            })?;
        // The transaction's own refusal, or the check's answer: the town is rolled back on either (`install_then`).
        let mut judged = None;
        let rolled = self.town.install_then(&mut maps.live, &maps.part, || {
            judged = Some(check());
            Err::<(), _>(Refusal {
                name: "edit.check-only",
                detail: String::new(),
            })
        });
        match (judged, rolled) {
            (Some(j), _) => j,
            (None, Err(r)) => Err(replica::edit::Refused {
                op: None,
                name: r.name,
                detail: r.detail,
            }),
            (None, Ok(_)) => unreachable!("the check's transaction always rolls back"),
        }
    }

    /// Pairs the town transaction with the existing live edit write. Every input refusal leaves both unchanged, and the
    /// prepared ground in `maps`.
    pub(crate) fn commit_map(
        &mut self,
        maps: &mut crate::buildsafe::PreparedMaps,
        commit: impl FnOnce() -> Result<sim::edit::Committed, replica::edit::Refused>,
    ) -> Result<sim::edit::Committed, replica::edit::Refused> {
        self.check_map(maps)?;
        let rebinds = self
            .runner
            .controller
            .certify_rebinds(&maps.rebinds)
            .map_err(|r| replica::edit::Refused {
                op: None,
                name: r.name,
                detail: r.detail,
            })?;
        let mut refused = None;
        let town = &mut self.town;
        let (done, left) = self
            .runner
            .controller
            .commit_rebinds(&rebinds, || {
                town.install_then(&mut maps.live, &maps.part, || {
                    commit().map_err(|r| {
                        let error = Refusal {
                            name: r.name,
                            detail: r.detail.clone(),
                        };
                        refused = Some(r);
                        error
                    })
                })
            })
            .map_err(|r| {
                refused.unwrap_or(replica::edit::Refused {
                    op: None,
                    name: r.name,
                    detail: r.detail,
                })
            })?;
        let Some(worker) = maps.worker.take() else {
            unreachable!("taken with the live town's")
        };
        self.planner.install(
            Arc::clone(&maps.before),
            worker,
            Arc::clone(&done.part),
            left,
        );
        self.runner.prepared_ground(&rebinds, &self.town);
        self.runner.controller.renumber_moving(&maps.rebinds);
        self.form_map = Arc::clone(&maps.after);
        self.planned.keep_map(&self.form_map);
        self.reached.clear();
        self.form_answers.clear();
        Ok(done)
    }

    /// The earliest due time of the bodies (O2): a move's phase timers and the wind-down's next step.
    pub fn next_due(&self) -> Option<Micros> {
        [self.due.next_due(), self.wind.next()]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn placed(&self) -> Placed {
        self.every()
    }

    /// The bodies whose pose changed since the last call, in id order, a body in a seat's slot with its stance: what
    /// the tick's record keeps of them (K18), so a restart stands each where it last stood or seats it again.
    /// Each body moving over from one place of its thing to another and the place it moves from (#7265), as a
    /// checkpoint keeps them beside [`Bodies::placed`].
    pub fn held_from(&self) -> HeldFrom {
        let c = &self.runner.controller;
        c.ids()
            .filter_map(|id| Some((id, self.slots.held_off_spot(id, c.body(id)?.pose.position)?)))
            .collect()
    }

    pub fn moved(&mut self) -> MovedRows {
        self.moved_and_poses().0
    }

    /// [`Bodies::moved`] and [`Bodies::poses`] from one pass over the bodies: the tick's record reads both. The poses
    /// are those `poses` gives after `moved` (a carried body's is where it was last logged, which `moved` keeps).
    pub fn moved_and_poses(&mut self) -> (MovedRows, Vec<(Id, Pose)>) {
        let every = self.every();
        let mut out = Vec::new();
        let mut poses = Vec::with_capacity(every.len());
        let c = &self.runner.controller;
        for (id, (pose, stance)) in every {
            poses.push((id, pose));
            if !matches!(pose.support, Support::Surface { .. } | Support::Slot) {
                continue;
            }
            // FOR-FABLE 8: a body carried across a link (a stair, a ladder) writes its place on the link's line every
            // tick it moves, with the link and how far along it, as a walk writes its own; `logged` keeps where it
            // last stood, so a restart (which reads no row on a link) stands it there.
            if let Some(on) = c.crossing(id)
                && let Some(now) = c.body(id).map(|b| b.pose)
            {
                if self.crossed.get(&id) != Some(&now) {
                    self.crossed.insert(id, now);
                    out.push((id, now, None, Some(on), None));
                }
                continue;
            }
            if self.crossed.remove(&id).is_some() || self.logged.get(&id) != Some(&pose) {
                self.logged.insert(id, pose);
                out.push((
                    id,
                    pose,
                    stance,
                    None,
                    self.slots.held_off_spot(id, pose.position),
                ));
            }
        }
        (out, poses)
    }

    /// The bodies' motion to write on their nodes at this tick's end (#3799), in id order: a sample at each hand-off
    /// (a start, a stop, a turn or change of pace, a change of frame or support, a still body set somewhere new), and
    /// one at least every [`KEYFRAME_US`] of world time, in whole ticks, while a body moves. A still or seated body
    /// writes nothing. Each is compared with what its node last had from here, read from `tree` when not kept (a
    /// first tick, a restart), so a restart decides as the run it continues. A sample the world could not write is
    /// still kept as written, so it is not tried again each tick. Pose and velocity only: no intent, target
    /// or route. A body with no node in `tree` is left out.
    pub fn motion(&mut self, tree: &Tree) -> Vec<Sample> {
        let (at, tick) = (self.runner.now, self.runner.tick.max(1));
        let every = (KEYFRAME_US + tick - 1) / tick * tick;
        let c = &self.runner.controller;
        let mut starts = std::mem::take(&mut self.motion_starts);
        let mut ids: Vec<Id> = c.ids().collect();
        ids.sort_unstable();
        let mut out = Vec::new();
        for id in ids {
            let Some(b) = c.body(id) else { continue };
            let in_slot = b.pose.support == Support::Slot;
            if !in_slot && !matches!(b.pose.support, Support::Surface { .. }) {
                continue;
            }
            let of_tree = Shown::of(tree, id);
            let shown = self.shown.get(&id).copied();
            // A body the tree has in another body's hand, where the controller never put it, is written back to where it
            // stands: what was last written here doesn't say it was taken. One the world could not write back is tried
            // again at the next keyframe's time, not each tick.
            let held = |t: &Shown| {
                c.body(t.pose.frame.node).is_some()
                    && shown.is_none_or(|s| at.saturating_sub(s.at) >= every)
            };
            let Some(was) = of_tree.filter(held).or(shown).or(of_tree) else {
                continue;
            };
            let linear = if in_slot { Vec3::ZERO } else { b.linear };
            let (moving, moved) = (linear != Vec3::ZERO, was.linear != Vec3::ZERO);
            let frame = b.pose.frame != was.pose.frame;
            let handoff = frame
                || b.pose.support != was.pose.support
                || moving != moved
                || (moving && turned(was.linear, linear))
                || (!moving && b.pose != was.pose);
            let keyframe = moving && at.saturating_sub(was.at) >= every;
            let starts: Vec<_> = starts
                .remove(&id)
                .unwrap_or_default()
                .into_iter()
                .filter(|(t, p)| {
                    *t > was.at
                        && *t < at
                        && p.frame == was.pose.frame
                        && p.frame == b.pose.frame
                        && p.support == was.pose.support
                        && p.support == b.pose.support
                })
                .collect();
            if !(handoff || keyframe || !starts.is_empty()) {
                continue;
            }
            let owner = |s: Support| {
                if s == Support::Slot {
                    Owner::Slot
                } else {
                    Owner::Mover
                }
            };
            // The resting endpoint precedes the advanced pose, using its own observed clock. It is not a
            // keyframe and does not change the cadence measured from the final sample below.
            for (at, pose) in starts {
                out.push(Sample {
                    audience: was.audience,
                    to: None,
                    handoff: HandOff {
                        node: id,
                        at,
                        from: Owner::Mover,
                        to: Owner::Mover,
                        pose,
                        linear: Vec3::ZERO,
                        angular: Vec3::ZERO,
                    },
                });
            }
            self.shown.insert(
                id,
                Shown {
                    pose: b.pose,
                    linear,
                    at,
                    audience: was.audience,
                },
            );
            out.push(Sample {
                audience: was.audience,
                to: frame.then_some(b.pose),
                handoff: HandOff {
                    node: id,
                    at,
                    from: owner(was.pose.support),
                    to: owner(b.pose.support),
                    pose: b.pose,
                    linear,
                    angular: Vec3::ZERO,
                },
            });
        }
        out
    }

    /// Every body's pose as the controller holds it, in id order, a seated one's included (K18c), one crossing a link
    /// where it last stood ([`Bodies::placed`]): part of the zone's state hash, so a restart's state equals the last
    /// record's.
    pub fn poses(&self) -> Vec<(Id, Pose)> {
        self.every()
            .into_iter()
            .map(|(id, (p, _))| (id, p))
            .collect()
    }

    /// Body time starts at world time `now`.
    pub fn begin(&mut self, now: Micros) {
        self.runner.now = now;
        self.reseat_held(now);
        self.down_the_holds(now);
    }

    /// Restart (#7373), with world time `now`: each body the restart carries on from where the log had it that is on a
    /// place's line of holds (killed part-way up or down it) is carried down the holds below it to the foot instead,
    /// never straight down through the thing, and its restart entry carries the line and each limb's contact on the
    /// way (`resume-holds`), so the page draws it on the holds. Here, not as each body is added, since a start adds
    /// the places and their lines after the bodies.
    fn down_the_holds(&mut self, now: Micros) {
        for r in &mut self.restarts {
            let (body, how, node, _, to, holds) = r;
            if !self.runner.controller.carried(*body) {
                continue;
            }
            let named = match self.slots.resume_on_holds(
                &mut self.runner.controller,
                &self.town,
                *body,
                now,
            ) {
                Some(Ok(sim::slots::OnHolds::Down(line, land))) => {
                    *node = land.on;
                    *to = land.position;
                    *holds = Some(line);
                    RESUME_HOLDS
                }
                // #7478: its foot taken or blocked: held on the lowest hold, by name, until it is clear.
                Some(Ok(sim::slots::OnHolds::Waits(line, on, why))) => {
                    *to = on;
                    *holds = Some(line);
                    self.on_holds.insert(*body);
                    why
                }
                Some(Err(e)) => {
                    eprintln!(
                        "worldd: restart: {} on a line of holds, carried on as it was: {}",
                        replica::world_model::show(*body),
                        e.name
                    );
                    continue;
                }
                None => continue,
            };
            eprintln!(
                "worldd: restart: {} is on a line of holds: {named}",
                replica::world_model::show(*body)
            );
            *how = named;
            if let Some(said) = self.resumed.iter_mut().rev().find(|(b, _)| b == body) {
                said.1 = named;
            }
        }
    }

    /// Each body a restart holds on a line of holds (#7478) whose foot is clear at `now` is carried down the holds to
    /// it, and says so with the line and its contacts (`resume-holds`, written with the next step's entries).
    fn down_when_clear(&mut self, now: Micros) {
        for body in self.on_holds.clone() {
            let c = &self.runner.controller;
            // Gone, or moved off the hold some other way since: no longer the restart's to bring down.
            if c.body(body).is_none() || !self.slots.held_on_line(c, body) {
                self.on_holds.remove(&body);
                continue;
            }
            if !self.slots.foot_clear(c, &self.town, body) {
                continue;
            }
            let Some(from) = c.body(body).map(|b| b.pose.position) else {
                continue;
            };
            self.on_holds.remove(&body);
            match self
                .slots
                .resume_on_holds(&mut self.runner.controller, &self.town, body, now)
            {
                Some(Ok(sim::slots::OnHolds::Down(line, land))) => {
                    self.restarts.push((
                        body,
                        RESUME_HOLDS,
                        land.on,
                        from,
                        land.position,
                        Some(line),
                    ));
                }
                Some(Ok(sim::slots::OnHolds::Waits(..))) => {
                    self.on_holds.insert(body);
                }
                Some(Err(e)) => eprintln!(
                    "worldd: {} held on a line of holds, not brought down: {}",
                    replica::world_model::show(body),
                    e.name
                ),
                None => {}
            }
        }
    }

    /// Ask each candidate slot with its own identity. Both contacts use the stand point across x/z (C17/C19),
    /// never seat height or another slot's geometry. Availability remains authoritative at commit.
    fn reach_of(&self, pairs: Vec<(Id, Id, Id)>) -> Vec<ReachQuestion> {
        let c = &self.runner.controller;
        let mut questions = Vec::new();
        for (body, thing, order) in pairs {
            let Some(p) = c.body(body).map(|b| b.pose) else {
                continue;
            };
            let at = match (p.support, self.slots.held_place(body)) {
                (Support::Slot, Some(s)) => match s.stand() {
                    Ok(p) => p,
                    Err(_) => continue,
                },
                // A body the world glides onto its seat is measured from where it stood (P4d).
                _ => self.slots.sit_from(body).unwrap_or(p.position),
            };
            let from = self.slots.asks_by(c, body, thing);
            for s in self.slots.places_of(thing) {
                // (of one that moves with its cabin, at the stop the body is by: #12107)
                let s = self.slots.place_by(thing, s.place.slot, from).unwrap_or(s);
                let Ok(stand) = s.stand() else { continue };
                let stand = Vec3::new(stand.x, 0, stand.z);
                questions.push(ReachQuestion {
                    body,
                    at: Vec3::new(at.x, 0, at.z),
                    thing,
                    slot: s.place.slot,
                    order,
                    points: [stand, stand],
                });
            }
        }
        questions
    }

    /// The candidate of `a`'s ranked list that is taken, and its rank (C14): a sit's or a lie's through I5's
    /// selector (`sim::commit::bind`, named slots: the first free one binds), a walk's the first with somewhere to go.
    fn bind(&mut self, world: Option<&World<'_>>, a: &Asked) -> R<(usize, Ask)> {
        if a.fallbacks.is_empty() {
            return Ok((0, a.ask.clone()));
        }
        let list: Vec<&Ask> = std::iter::once(&a.ask).chain(&a.fallbacks).collect();
        match a.ask {
            Ask::Sit { .. } | Ask::Lie { .. } => {
                let slots: Vec<Slot> = list
                    .iter()
                    .filter_map(|k| k.target().map(Slot::Named))
                    .collect();
                let may = |t: Id| self.no_rest_on(world, a.actor, a.body, t).is_none();
                let free = |t: Id| {
                    self.slots
                        .free(&self.runner.controller, a.body, t)
                        .is_some()
                        && may(t)
                };
                match bind(&slots, free, 0, true) {
                    Bound::Slot { rank, .. } => Ok((rank, list[rank].clone())),
                    Bound::Ended(n) => {
                        // #8794: one nobody can stand at is said so, not taken for held. Asked only of those the
                        // body may rest on (#3915).
                        let mut named = list.iter().filter_map(|k| k.target()).filter(|t| may(*t));
                        let ground = named.find_map(|t| self.slots.ground_refused(a.body, t, None));
                        Err(ground.unwrap_or_else(|| Refusal {
                            name: n,
                            detail: format!("none of the {} free", slots.len()),
                        }))
                    }
                    Bound::Recheck { .. } => Err(refusal("place-taken", a.body)),
                }
            }
            Ask::Walk { .. } => {
                let mut last = None;
                for (rank, k) in list.iter().enumerate() {
                    if let Ask::Walk { node, point, .. } = k {
                        match self.goal(world, a.body, *node, *point) {
                            Ok(_) => return Ok((rank, (*k).clone())),
                            Err(r) => last = Some(r),
                        }
                    }
                }
                Err(last.unwrap_or_else(|| refusal("move.no-point", a.body)))
            }
            Ask::Rise => Ok((0, Ask::Rise)),
        }
    }

    /// How far from its target done walk `id` ended, mm, once (0.133): taken when its end is written.
    pub fn away(&mut self, id: Id) -> Option<u64> {
        self.away_of.remove(&id).map(|(_, mm)| mm)
    }

    /// [`Bodies::away`] for the walk's end as everybody reads it: none where its target is not one everyone may see now,
    /// as `tree` has it ([`crate::closed::Closed::hidden_from_all`], #8812).
    pub fn away_public(&mut self, tree: &Tree, id: Id) -> Option<u64> {
        let (target, mm) = self.away_of.remove(&id)?;
        (!self.closed.hidden_from_all(tree, target)).then_some(mm)
    }

    /// [`Bodies::took`] for the move's start as everybody reads it: its target only where everyone may see it now, as
    /// `tree` has it ([`crate::closed::Closed::hidden_from_all`], #8812).
    pub fn took_public(&mut self, tree: &Tree, id: Id) -> Option<(usize, Option<Id>)> {
        let (rank, target) = self.took(id)?;
        Some((
            rank,
            target.filter(|t| !self.closed.hidden_from_all(tree, *t)),
        ))
    }

    /// The walks whose target or end distance is still kept: none once every walk has ended and been written.
    pub fn walks_kept(&self) -> usize {
        self.walked_to.len()
            + self.away_of.len()
            + self.walked_again.len()
            + self.aimed.len()
            + self.beside_it.len()
            + self.by_thing.len()
            + self.thing_moved.len()
            + self.held_off_by.len()
            + self.approach.len()
    }

    /// Who has taken point `p` of node `node` (µm) from `body`'s walk to it (#5619): another body whose granted place,
    /// for a target on that node, lies within the room the two bodies keep from each other, even while it is still on
    /// its way there; or another body at rest (no skill runs on it) standing that near the point. The room is the one
    /// the spot tables keep between a place and a holder (`sim::spots`): both bodies' radii, and 140 mm more unless
    /// both are standard. A body only walking past, or holding or standing on a place farther off (a ring out), has not
    /// taken it. One that is down on the floor has taken every point that near the line it takes, whatever it does
    /// there (#11884, #11992). The nearest such body; the smaller id of two as
    /// near.
    fn taken_by(&self, body: Id, node: Id, p: Vec3) -> Option<Id> {
        (self.takers(body, node).into_iter())
            .filter_map(|(b, [from, to], room)| {
                let d = sim::spots::to_segment(p, from, to);
                (d < room).then_some((d, b))
            })
            .min()
            .map(|(_, b)| b)
    }

    /// Everybody but `body` that takes ground of node `node` from it ([`Self::taken_by`]'s rule): who, where its granted
    /// place is or it stands at rest (a point twice, or the line of one that is down on the floor), and the room `body`
    /// keeps from there, µm.
    fn takers(&self, body: Id, node: Id) -> Vec<(Id, [Vec3; 2], i64)> {
        let size = |b: Id| {
            self.runner
                .controller
                .build(b)
                .map_or(Size::Standard, |x| x.size)
        };
        let mine = size(body);
        let room = |other: Size| {
            let both = mine.radius_mm() + other.radius_mm();
            let extra = if mine == Size::Standard && other == Size::Standard {
                0
            } else {
                140
            };
            (both + extra) * 1000
        };
        let moving = self.runner.running_bodies();
        let holders = self
            .runner
            .granted
            .iter()
            .filter(|(b, _)| {
                **b != body
                    && !self.runner.overflow.contains(*b)
                    && self
                        .runner
                        .asks
                        .get(*b)
                        .is_some_and(|(t, _)| t.node == node)
                    // A holder that has arrived counts only where it stands: an overflow's place is in its own frame.
                    && (moving.contains(*b)
                        || self
                            .runner
                            .controller
                            .body(**b)
                            .is_some_and(|m| m.pose.frame.node == node))
            })
            .map(|(b, g)| (*b, *g));
        let still = self
            .runner
            .controller
            .bodies()
            .filter(|m| {
                m.id != body
                    && m.pose.frame.node == node
                    && !moving.contains(&m.id)
                    && !self.runner.controller.carried(m.id)
            })
            .map(|m| (m.id, m.pose.position));
        let controller = &self.runner.controller;
        let down = controller
            .bodies()
            .filter(|m| m.id != body && m.pose.frame.node == node && !controller.carried(m.id))
            .filter_map(|m| {
                let along = sim::host::down_at(controller, m)?;
                Some((m.id, along, room(size(m.id))))
            });
        holders
            .chain(still)
            .map(|(b, q)| (b, [q, q], room(size(b))))
            .chain(down)
            .collect()
    }

    /// Whether `body` stands beside the one that has taken point `p` of node `node` (µm, [`Self::taken_by`]: at rest there,
    /// or granted a place there): within [`HELD_BESIDE_MM`] of the point, on ground from which its walk may reach where
    /// that one stands (`View::stand_reached`). Asked of where that one stands and not of the point: by a counter or a
    /// wall nobody can stand on the point itself, and whoever was sent there stands a little off it.
    fn beside_taken(&mut self, body: Id, node: Id, p: Vec3) -> bool {
        if let Some(holder) = self.taken_by(body, node, p)
            && self
                .gap_to(body, node, p)
                .is_some_and(|mm| mm <= HELD_BESIDE_MM)
            && let Some(from) = self.pose(body)
            && let Some((on, there)) = self.pose(holder)
        {
            on == node
                && self
                    .town
                    .view_for(body)
                    .is_ok_and(|v| v.stand_reached(on, there, from).is_some())
        } else {
            false
        }
    }

    /// The other body standing nearest point `p` of node `node` (µm), within [`HELD_OFF_NEAR`] of it on the plan: the
    /// smaller id of two as near. Named only for a walk a body at rest held off short of its place (field 49), when
    /// nobody has taken the point ([`Self::taken_by`]).
    fn nearest_other(&self, body: Id, node: Id, p: Vec3) -> Option<Id> {
        self.runner
            .controller
            .bodies()
            .filter(|m| m.id != body && m.pose.frame.node == node)
            .map(|m| {
                let (dx, dz) = (m.pose.position.x - p.x, m.pose.position.z - p.z);
                (
                    (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt(),
                    m.id,
                )
            })
            .filter(|(d, _)| *d <= i128::from(HELD_OFF_NEAR))
            .min()
            .map(|(_, b)| b)
    }

    /// #9074: the world's body catalogue, each preset's name and class, for a too-narrow answer's next step
    /// ([`wear_step`]). An earlier revision (`<preset>@<k>`) is left out: its preset's own name is the one worn.
    pub fn set_presets(&mut self, presets: impl IntoIterator<Item = (String, Size)>) {
        let current: Vec<_> = presets
            .into_iter()
            .filter(|(name, _)| !name.contains('@'))
            .collect();
        self.preset_classes = current
            .iter()
            .map(|(_, size)| *size)
            .filter(|&size| size > Size::Standard)
            .collect();
        self.presets = Some(current);
    }

    /// What walk `id` of `body`, refused a place to stand by `name`, answers (#5582): what keeps it from one, and what
    /// to do next. `None` for a refusal by any other name.
    fn no_spot_said(
        &mut self,
        world: Option<&World<'_>>,
        id: Id,
        body: Id,
        planned: &Planned,
        name: &str,
    ) -> Option<Refusal> {
        // #11442: which door is locked and what to do, as the search or the door itself told.
        if name == DOOR_LOCKED {
            let said = planned.said.get(&body).filter(|(order, _)| *order == id);
            let detail = said
                .map(|(_, words)| words.clone())
                .or_else(|| self.town.turned_away(body))?;
            return Some(Refusal {
                name: DOOR_LOCKED,
                detail,
            });
        }
        let (name, detail) = match name {
            "spot-none-near" => (
                "spot-none-near",
                "there is no ground to stand on within 15 m of it; next: look, then walk to something else it lists",
            ),
            "spot-none-free" => {
                let (t, point) = *self.walked_to.get(&id)?;
                let to = self.goal(world, body, t, point).ok()?;
                let from = self.pose(body)?;
                // #9337: use only this refusal's evidence, never search for an explanation on the clock.
                if planned
                    .map
                    .as_ref()
                    .is_some_and(|m| Arc::ptr_eq(m, &self.form_map))
                    && let Some(proof) = planned.narrow.get(&body)
                    && proof.matches(&self.town, self.runner.controller.body(body)?, id, to)
                {
                    let words = &proof.words;
                    let detail = self
                        .presets
                        .as_deref()
                        .and_then(|p| {
                            (1..=WEAR_NAMED).rev().find_map(|most| {
                                let step = wear_step(p, |s| proof.reach.contains(&s), most);
                                let said = words.replacen(sim::routes::WEAR_STEP, &step, 1);
                                (said.len() <= replica::intents::DETAIL_MOST).then_some(said)
                            })
                        })
                        .unwrap_or_else(|| words.clone());
                    return Some(Refusal {
                        name: "spot-none-free",
                        detail,
                    });
                }
                let view = self.town.view_for(body).ok()?;
                let why = view.why_none_free(from, (to.node, to.point()));
                if why == sim::walk::town::HELD_OR_NO_WAY
                    && let Some(detail) = self.who_is_by(world, body, to)
                {
                    return Some(Refusal {
                        name: "spot-none-free",
                        detail,
                    });
                }
                ("spot-none-free", why)
            }
            _ => return None,
        };
        Some(Refusal {
            name,
            detail: detail.to_owned(),
        })
    }

    /// What a walk of `body` refused every place by `to` says when others are there: who, the nearest first, as the
    /// body's Soul may be told of them. None when nobody is within [`TAKEN_NEAR`] of it.
    fn who_is_by(&self, world: Option<&World<'_>>, body: Id, to: Target) -> Option<String> {
        let mut there: Vec<(i64, Id)> = (self.runner.controller.bodies())
            .filter(|b| b.id != body && sim::walk::node_of(b) == to.node)
            .map(|b| (sim::spots::flat(b.pose.position, to.point()), b.id))
            .filter(|&(far, _)| far <= TAKEN_NEAR)
            .collect();
        if there.is_empty() {
            return None;
        }
        there.sort_unstable();
        let told = |id: Id| world.is_none_or(|w| w.closed.tells_of(w.tree, id, Some(body)));
        let ids: Vec<Option<Id>> = there
            .iter()
            .map(|&(_, id)| told(id).then_some(id))
            .collect();
        Some(format!(
            "no place by it is free: {} {} there; next: ask for room, or walk to it again once somebody has left",
            crate::acts::named(&ids),
            if ids.len() == 1 { "is" } else { "are" }
        ))
    }

    /// How far `body` stands from point `p` (µm, the frame of node `node`) on the level, mm; `None` when it stands in
    /// another frame.
    fn gap_to(&self, body: Id, node: Id, p: Vec3) -> Option<u64> {
        let (frame, at) = self.pose(body)?;
        (frame == node)
            .then(|| (i128::from(p.x - at.x).pow(2) + i128::from(p.z - at.z).pow(2)).isqrt() / 1000)
            .and_then(|mm| u64::try_from(mm).ok())
    }

    /// The gap from where `body` stands to `target`'s shape (0 inside its area, or on the floor it names), or to a body
    /// it walked to, mm; none when the two are in different frames and `target` is a body.
    ///
    /// #8513: a thing's shape is where the world has it now (`world`), so the distance told is the distance there is;
    /// one in a hand is as far as its holder; one out of sight has no distance.
    fn gap_of(&self, world: Option<&World<'_>>, target: Id, body: Id) -> Option<u64> {
        let (frame, at) = self.pose(body)?;
        if world.is_some_and(|w| w.hides(target, body)) {
            return None;
        }
        let level = |p: Vec3| {
            ((i128::from(p.x - at.x).pow(2) + i128::from(p.z - at.z).pow(2)).isqrt()) as i64
        };
        let gap = match self.pose(target) {
            Some((f, p)) if f == frame => level(p),
            Some(_) => return None,
            None => {
                let tree = world.map_or(&self.town.tree, |w| w.tree);
                match self.holder_of(tree, target) {
                    Some(holder) if holder == body => 0,
                    Some(holder) => match self.pose(holder) {
                        Some((f, p)) if f == frame => level(p),
                        _ => return None,
                    },
                    None => select::gap(tree, target, frame, at).ok()?,
                }
            }
        };
        u64::try_from(gap / 1000).ok()
    }

    /// 0.135: a body whose walk to `target` is done turns to face it, as a person does on arriving: toward a thing's
    /// origin or another Soul's body (the thing it sits in, when seated), on the level. A walk to a place it ends in
    /// (the ground, a floor, a room, a building's main room, a point on one) turns it to what is there instead: the
    /// nearest thing standing within [`NOTABLE_NEAR`] of it ([`notable_near`]), its facing kept when there is none. A
    /// walk to a place on the ground that ends outside it (at a range's or a sea's edge) turns it to the nearest point
    /// of that place's shape, or its middle when it stands right at it. One ending within
    /// [`sim::controller::FACE_NEAR`] of what it faces keeps its facing ([`sim::controller::facing_toward`], the one
    /// rule a form's walk keeps too). One who leads another by the hand to a point on the ground or in a room keeps the
    /// way it went (#11335): the other stands at its side, and a turn to what is there would leave them back to front;
    /// it still ends a walk to a thing facing the thing. The turn is its legs' facing input, set by a driver of them,
    /// as a place's facing is ([`Self::take_places`]).
    fn face(&mut self, world: Option<&World<'_>>, body: Id, target: Id) {
        use sim::ground::scene::{GROUND, PLACE, ROOM};
        let Some((frame, at)) = self.pose(body) else {
            return;
        };
        let tree = &self.town.tree;
        let place = tree.handle(target).is_some_and(|h| {
            h == tree.root()
                || tree.node(h).is_some_and(|n| {
                    let kind = n.kind().as_str().split('@').next().unwrap_or_default();
                    [GROUND, PLACE, ROOM].contains(&kind)
                })
        });
        if target == body {
            return;
        }
        // A place it walked to from outside (a range, a sea): its edge, the nearest point of it, else its middle when
        // it stands on that edge.
        let edge = place_half_width(tree, target)
            .filter(|(half, _)| select::gap(tree, target, frame, at).is_ok_and(|g| g > *half))
            .and_then(|_| select::nearest_in(tree, target, frame, at).ok());
        let to = if let Some((near, middle)) = edge {
            let d = i128::from(near.x - at.x).pow(2) + i128::from(near.z - at.z).pow(2);
            Some(if d > i128::from(sim::controller::FACE_NEAR).pow(2) {
                near
            } else {
                middle
            })
        } else if place || frame == target || main_room(tree, target).is_some() {
            let c = &self.runner.controller;
            // #8812: what stands there now, from the world; the map does not hear of every thing put down.
            let now = world.map_or(tree, |w| w.tree);
            // #11335: who leads another by the hand keeps the way it went.
            (!self.runner.holds_another(body))
                .then(|| notable_near(now, frame, at, &|id| c.body(id).is_some()))
                .flatten()
        } else {
            // #8513: toward where the world has the thing now; its holder, in a hand; nowhere, out of sight.
            match world {
                Some(w) if w.hides(target, body) => None,
                Some(w) => match self.holder_of(w.tree, target) {
                    Some(holder) if holder == body => None,
                    Some(holder) => self.toward(w.tree, holder, frame, at),
                    None => self.toward(w.tree, target, frame, at),
                },
                None => self.toward(&self.town.tree, target, frame, at),
            }
        };
        self.turn_to(body, at, to);
    }

    /// `body`, standing, turns to face `target` (another Soul's body, or a thing of `live`, the tree it acts in) as a
    /// walk's end turns it ([`Self::face`]): a form's move made toward it (`bow_to toward=<Soul>`) begins facing it. A
    /// seated or lying body keeps its facing, and so does one within [`sim::controller::FACE_NEAR`] of it or one whose
    /// legs something else drives ([`turn_free`]).
    pub(crate) fn face_to(&mut self, live: &replica::tree::Tree, body: Id, target: Id) {
        let standing = self
            .runner
            .controller
            .body(body)
            .is_some_and(|m| m.pose.frame.slot.is_none());
        let Some((frame, at)) = self.pose(body).filter(|_| standing && target != body) else {
            return;
        };
        let to = match self.pose(target) {
            Some((f, p)) if f == frame => Some(p),
            // #8513: where the world has it, never where the walking map's tree last had it.
            _ => self.toward(live, target, frame, at),
        };
        if let Some(facing) = to.and_then(|to| sim::controller::facing_toward(at, to)) {
            turn_free(&mut self.runner.controller, body, facing);
        }
    }

    /// Where `target`, a thing or another Soul's body, is in `frame`'s axes, on the level: its origin, or the thing it
    /// sits in when it is seated or lying ([`Bodies::face`]); a floor's nearest point to `at`, never its record, and
    /// nothing for the one `at` is on. `tree` is the tree the thing is read in: the world's (#8513).
    fn toward(&self, tree: &Tree, target: Id, frame: Id, at: Vec3) -> Option<Vec3> {
        match self.pose(target) {
            Some((f, p)) if f == frame => Some(p),
            // seated or lying: the thing it is in
            Some(_) => self
                .slots
                .held_by(target)
                .and_then(|t| select::origin_in(tree, t, frame).ok()),
            None if target == frame => None,
            None if target != self.town.ground && self.town.map.is_floor(target) => {
                let near = select::nearest_in(tree, target, frame, at).ok();
                near.map(|(near, _)| near)
            }
            None => select::origin_in(tree, target, frame).ok(),
        }
    }

    /// The only way is blocked (0.132 A2-3, Gene's decision: no Soul is left stuck): walker `walker`'s walk stalled,
    /// and each still body on its line to the corner it aims at, within [`sim::unstick::NEAR`] of it, is stepped aside
    /// by the world: the ladder's one make-way (`sim::unstick::Ladder::make_way_for`, #6188), its steps guarded as a
    /// gateway walk's are. Returns each body stepped aside, from where to where; none when nothing could be.
    pub fn make_way(&mut self, walker: Id) -> Vec<(Id, Vec3, Vec3)> {
        let Some(me) = self.runner.controller.body(walker).copied() else {
            return Vec::new();
        };
        let node = sim::walk::node_of(&me);
        let Some((_, aim, _)) = self
            .town
            .next_corner_toward(walker)
            .filter(|(n, _, _)| *n == node)
        else {
            return Vec::new();
        };
        let here = me.pose.position;
        let line = (here, Vec3::new(aim[0], here.y, aim[1]));
        self.keep_in_place();
        self.unstuck
            .ladder
            .make_way_for(&mut self.runner, &self.town, walker, line)
    }

    /// #7637: `body`, whose form's walk toward `goal` (its leg's end, `body`'s frame) the world just ended
    /// `walk.blocked` (C21), steps back out of every body's room it stopped in, as a walk refused `goal-unreachable` or
    /// timed out does ([`sim::unstick::Ladder::step_back`], #5711): at its walking speed in a straight line on legal
    /// ground, at most `BACK_MAX`, never nearer another body on the way; it stays where it is when it has that room
    /// already or no such point is found. With no straight way out it goes back the way it came (`way`, the points it walked
    /// through in its node's frame, oldest first, [`sim::unstick::Ladder::step_back_along`], #9248). Two bodies whose walks to neighbouring places block each other so never
    /// rest inside each other's room. A body others hold where it is ([`sim::host::Runner::held_to_others`])
    /// is never stepped. The step is recorded on the ladder as a step aside, which
    /// the world writes as the ladder's other rungs. Returns where it stood and where it is carried to.
    pub fn step_out_blocked(&mut self, body: Id, goal: Vec3, way: &[Vec3]) -> Option<(Vec3, Vec3)> {
        if self.runner.held_to_others(body) {
            return None;
        }
        let from = self.runner.controller.body(body)?.pose.position;
        let ladder = &mut self.unstuck.ladder;
        let to = ladder
            .step_back(&mut self.runner, &self.town, body, body, WALK, goal, None)
            .or_else(|| {
                ladder.step_back_along(&mut self.runner, &self.town, (body, body, WALK), goal, way)
            });
        // No way out for it: whoever it stands inside of and can steps out instead.
        if to.is_none() {
            ladder.ask_others(&self.runner, (body, body, WALK), None);
        }
        Some((from, to?))
    }

    /// #12038: `body`, whose walk `id` just ended as `how`, steps back out of every body's room it stopped in when the
    /// world refused it by a name (every place full, no ground, no way), as one refused `goal-unreachable` does, which the
    /// ladder has stepped back already ([`Bodies::step_out_blocked`]): away from where it was going, one straight step,
    /// and there it stands. A walk something else took the legs of (`claim-taken`) leaves it where it is (#5774).
    fn steps_out_refused(
        &mut self,
        world: Option<&World<'_>>,
        id: Id,
        body: Id,
        how: &Result<(), String>,
    ) {
        if !matches!(how, Err(n) if n != "claim-taken" && n != "goal-unreachable") {
            return;
        }
        // Where it was going may take a search: asked only for one who has to step.
        if !self.unstuck.ladder.in_a_room(&self.runner, body) {
            return;
        }
        let Some((on, at)) = self.pose(body) else {
            return;
        };
        let to = self.walked_to.get(&id).copied();
        let to = to.and_then(|(t, p)| self.goal(world, body, t, p).ok());
        let goal = to.filter(|t| t.node == on).map_or(at, |t| t.point());
        let _ = self.step_out_blocked(body, goal, &[]);
    }

    /// #9248: `body`, whose form's last walk got there, comes to rest with both bodies' room from every other, near
    /// `about` (a point in its node's frame, and how far from it): where it stands, or stepped to the nearest such place
    /// ([`sim::unstick::Ladder::stand_apart`]). A body others hold where it is stays there.
    pub fn stand_apart(&mut self, body: Id, about: Option<(Vec3, i64)>) -> sim::unstick::Rest {
        if self.runner.held_to_others(body) {
            return sim::unstick::Rest::Room;
        }
        self.unstuck
            .ladder
            .stand_apart(&mut self.runner, &self.town, (body, body, WALK), about)
    }

    /// #9248: who fills the ground within `within` of a point in `body`'s node's frame, if no place there is free to it
    /// ([`sim::unstick::Ladder::full_about`]).
    pub fn full_about(&self, body: Id, about: (Vec3, i64)) -> Option<Vec<Id>> {
        self.unstuck
            .ladder
            .full_about(&self.runner, &self.town, body, about)
    }

    /// Tells the runner which bodies a make-way never steps aside: each in a move of its own (a walk, a sit, a lie, a
    /// rise) or holding a seat (#6188).
    fn keep_in_place(&mut self) {
        let keep = &mut self.runner.in_place;
        keep.clear();
        keep.extend(self.live.keys().copied());
        keep.extend(self.slots.holding_bodies());
    }

    /// The move `body` is making of its own (a walk, or a walk to its place), by its intent, if any.
    pub fn moving(&self, body: Id) -> Option<Id> {
        self.live.get(&body).map(|(id, _)| *id)
    }

    /// Intent `id` ended (its Soul stopped it, its way was blocked, or its agent took control): its walk stops where
    /// the body is, now ([`Cut::Stopped`]). A sit, a lie or a rise is short and runs to its end, so a seat is never
    /// left half taken ([`Cut::Finishing`]): the world ends the act when its move ends. `None`: no move is going for it.
    pub fn cancel(&mut self, id: Id) -> Option<Cut> {
        self.end_move(id, false)
    }

    /// Who closes the way of `body`'s walk (#9344, [`sim::unstick::Ladder::closers`]), as its Soul may be told it
    /// ([`crate::acts::way_closed`]): none without a walk that stands still on its line, or with nobody on it.
    pub fn way_closed(&self, tree: &Tree, body: Id) -> Option<String> {
        let ladder = &self.unstuck.ladder;
        let by = ladder.closers(&self.runner, &self.town, body)?;
        let placed = ladder.placed_closers(&self.runner, &self.town, body)?;
        self.closed_said(&self.closed, tree, body, by, placed)
    }

    /// [`crate::acts::way_closed`], or, when all who close the way sleep, that they do (#11528).
    fn closed_said(
        &self,
        closed: &crate::closed::Closed,
        tree: &Tree,
        body: Id,
        by: sim::walk::stall::OnLine,
        placed: sim::walk::stall::OnLine,
    ) -> Option<String> {
        if !by.is_empty() && by.iter().all(|b| self.sleeping.contains_key(&b.0)) {
            return Some(crate::acts::way_slept(closed, tree, body, &by));
        }
        crate::acts::way_closed(closed, tree, body, by, placed)
    }

    /// Intent `id`'s deadline passed (`act.timed-out`): as [`Bodies::cancel`], and a walk it stops is then stepped
    /// back out of any body's room it stopped in, as a walk refused `goal-unreachable` is (#5711, #6040). Only the
    /// deadline does this: a stop its Soul or its agent asked for leaves the body where it is (#5774).
    pub fn time_out(&mut self, id: Id) -> Option<Cut> {
        self.end_move(id, true)
    }

    fn end_move(&mut self, id: Id, step_back: bool) -> Option<Cut> {
        self.waiting.retain(|w| w.id != id);
        self.approach.remove(&id);
        self.still_sit.remove(&id);
        self.sit_told.remove(&id);
        let (&body, &(_, live)) = self.live.iter().find(|(_, (i, _))| *i == id)?;
        if !matches!(live, Live::Walk) {
            return Some(Cut::Finishing);
        }
        // #6040: read before the ending drops its ask and its place.
        let thing = self.runner.thing_of(body);
        let goal = self
            .runner
            .granted
            .get(&body)
            .copied()
            .or_else(|| self.walked_to.get(&id).and_then(|(_, p)| *p))
            .filter(|_| step_back);
        self.runner.end_order(body);
        if let Some(goal) = goal {
            let _ = self.unstuck.ladder.step_back(
                &mut self.runner,
                &self.town,
                body,
                id,
                WALK,
                goal,
                thing,
            );
        }
        self.live.remove(&body);
        self.walked_to.remove(&id);
        Some(Cut::Stopped)
    }

    /// Births into this world's controller (K10, C3 #3367): the births `life` takes at world time `now`, each body
    /// posed at a standing place of `standing` the town's ground holds.
    pub fn births(
        &mut self,
        life: &mut Life,
        now: Micros,
        standing: &impl Standing,
        family: &Family,
    ) -> Vec<Born> {
        let born = life.tick(now, &mut self.runner, &self.town.surfaces, standing, family);
        for b in &born {
            self.wind.add(b.body, now);
        }
        born
    }

    pub fn births_built(
        &mut self,
        life: &mut Life,
        now: Micros,
        standing: &impl Standing,
        family: &Family,
        build_of: &impl Fn(Id) -> Build,
    ) -> Vec<Born> {
        let born = life.tick_built(
            now,
            &mut self.runner,
            &self.town,
            standing,
            family,
            build_of,
        );
        for b in &born {
            self.town.set_class(b.body, build_of(b.soul).size);
            self.slots.admit(b.body, build_of(b.soul));
            // #5886: as `births` and `add_body` do; without it a body whose agent never acted after joining never wound down.
            self.wind.add(b.body, now);
        }
        born
    }

    /// Retires `soul`'s body by K10's one path at world time `at` ([`Life::retire`]): its seat freed, its timers and
    /// its run ended, the body out of the controller; and the intent it was moving for, if any, which then ends.
    pub fn retire(&mut self, life: &mut Life, soul: Id, at: Micros) -> R<(Retired, Option<Id>)> {
        let r = life.retire(
            soul,
            at,
            &mut self.runner,
            &mut self.slots,
            &mut self.moves,
            &mut self.due,
        )?;
        let open = self.live.remove(&r.body).map(|(intent, _)| intent);
        if let Some(i) = open {
            self.walked_to.remove(&i);
            self.away_of.remove(&i);
            self.approach.remove(&i);
        }
        for w in self.waiting.iter().filter(|w| w.body == r.body) {
            self.approach.remove(&w.id);
        }
        self.slots.forget_build(r.body);
        self.logged.remove(&r.body);
        self.crossed.remove(&r.body);
        self.shown.remove(&r.body);
        self.motion_starts.remove(&r.body);
        self.wind.remove(r.body);
        self.wind_moves.remove(&r.body);
        self.led_off.remove(&r.body);
        self.sleeping.remove(&r.body);
        self.aside_over(r.body);
        self.place_moves.retain(|(_, b), _| *b != r.body);
        self.places_off.retain(|(_, b), _| *b != r.body);
        Ok((r, open))
    }
}

/// What ending an intent did to its move ([`Bodies::cancel`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Its walk stopped where the body stands.
    Stopped,
    /// Its sit, lie or rise runs to its end, a few seconds at most.
    Finishing,
}

/// A bare sit, lie or rise of `body`, or its climb of a ladder link (#5563), as a record for viewers (P4d D6): the `souls:form-move` event a form's move
/// writes, with the body (2) and the move's record `r` (3), its target the seat's thing; the world's, to everyone.
fn seat_move(at: Micros, body: Id, r: &replica::moves::MoveRecord) -> Effect {
    use replica::effects::{Body, Cause, Envelope, Event, Rest};
    Effect {
        envelope: Envelope {
            sequence: 0,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: body,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![Event {
            name: Name::new("souls:form-move").unwrap_or_else(|| unreachable!("a name")),
            fields: BTreeMap::from([
                (2, body.to_value()),
                (3, sim::forms::as_bytes(r.to_value())),
            ]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

/// #8513: the world beside the walking map, for a walk that names a thing: the tree every take, set-down, move and
/// create is written in, and the kinds whose contents stay out of sight. Where a thing is, how far it is and which way
/// a body turns to it are read here; what can be stood on and walked through is read from the walking map alone.
struct World<'a> {
    tree: &'a Tree,
    closed: &'a crate::closed::Closed,
}

impl World<'_> {
    /// Whether `node` is kept from `body`'s Soul, in a closed container at any depth or shown to somebody else alone
    /// ([`crate::closed::Closed::sight`], #8812, #3915): for a walk, a node the asker's copy does not have. The one who
    /// put it in a container is told so too (that is known only to the sync thread). What the body itself holds is
    /// there for it, wherever the body hides.
    fn hides(&self, node: Id, body: Id) -> bool {
        self.closed.hidden_from(self.tree, node, body)
    }
}

/// Where a thing is now ([`Bodies::thing_now`]).
enum ThingAt {
    /// In the hand of this body, at any depth (in a bag it holds).
    Held(Id),
    /// The middle of its shape, in the node a body beside it stands in.
    At(Target),
}

/// The refusal of a walk to a node out of the asker's sight: the name and words a node that is not in the world gets
/// (`replica::select`), so nothing tells the two apart.
fn out_of_copy(node: Id) -> Refusal {
    refusal("node-missing", node)
}

fn refusal(name: &'static str, node: Id) -> Refusal {
    Refusal {
        name,
        detail: replica::world_model::show(node),
    }
}

/// The form questions to send in batch `next` (S8): one question per cursor out at the planner at a time. While one
/// is out (sent in a batch at or after `taken`), the cursor's question is not sent, whatever its generation: a body
/// nudged while it waits asks a new generation every tick, and each would be a full search. Once that batch has been
/// taken, the cursor's current question goes (its form queues it each tick until answered); a stale generation's
/// answer is refused where it is read (`Planning::receive`). A question whose answer of the same generation has come
/// back and waits in `answered` for its form to read it (later in the tick: the form's queue is last tick's) is not
/// sent again either.
pub(crate) fn fresh_forms(
    out: &mut BTreeMap<FormKey, (u64, u64)>,
    questions: BTreeMap<FormKey, FormQuestion>,
    answered: &BTreeMap<FormKey, FormAnswer>,
    taken: u64,
    next: u64,
) -> Vec<FormQuestion> {
    out.retain(|_, (_, sent)| *sent >= taken);
    questions
        .into_values()
        .filter(|q| {
            if out.contains_key(&q.key)
                || answered
                    .get(&q.key)
                    .is_some_and(|a| a.generation == q.generation)
            {
                return false;
            }
            out.insert(q.key, (q.generation, next));
            true
        })
        .collect()
}

#[cfg(test)]
mod map_tests;

/// The most measures of a low thing's shape a walk to it takes to find the point beside it ([`Bodies::off_low`]).
const OFF_LOW_STEPS: usize = 64;

/// The nearest point `room` off the shape of `node` from its middle `t`, on the side toward `from` (the walker; as
/// [`beside`]) turned by `side` eighths of a turn ([`Bodies::off_low`]). `None` when [`OFF_LOW_STEPS`] do not find it.
fn off_side(
    tree: &Tree,
    node: Id,
    t: Target,
    from: Option<Vec3>,
    room: i64,
    side: i64,
) -> Option<Vec3> {
    let at = t.point();
    let turn = Quat::from_yaw_mdeg(side * 45_000).ok()?;
    let mut off = room;
    for _ in 0..OFF_LOW_STEPS {
        let p = beside(at, from, off);
        let d = turn.rotate(Vec3::new(p.x - at.x, 0, p.z - at.z)).ok()?;
        let p = Vec3::new(at.x + d.x, at.y, at.z + d.z);
        let gap = select::gap(tree, node, t.node, p).ok()?;
        if gap >= room {
            return Some(p);
        }
        // No nearer way out than what is missing; a millimetre more, so the measure ends.
        off += room - gap + 1_000;
    }
    None
}

/// How far from the standing point of a taken place a walk to it looks for a point beside whoever is in it, µm (#11914):
/// as far as a move's walk looks past somebody who rests on its stand point.
const OFF_SITTER: i64 = sim::spots::TAKEN_MOST;
/// Of how many of those points it measures the short walk to the standing point, at most.
const OFF_SITTER_TRIES: usize = 24;

/// The square of the distance between two points on the level, µm².
fn flat2(p: [i64; 2], q: [i64; 2]) -> i128 {
    i128::from(p[0] - q[0]).pow(2) + i128::from(p[1] - q[1]).pow(2)
}

/// How far from another Soul a walk to its body ends, µm (0.133 Q2): near enough to talk, out of its space.
const SPEAKING: i64 = 1_200_000;

/// The point `d` from `at` toward `from` (the walker), on the level; along +z when the walker is elsewhere or on it.
fn beside(at: Vec3, from: Option<Vec3>, d: i64) -> Vec3 {
    let (dx, dz) = from.map_or((0, 0), |f| (f.x - at.x, f.z - at.z));
    let len = (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt() as i64;
    if len < 1_000 {
        return Vec3::new(at.x, at.y, at.z + d);
    }
    Vec3::new(at.x + dx * d / len, at.y, at.z + dz * d / len)
}

/// How near its own point a floor is looked for, mm (#11905): as far as a walk's own places lie round its target.
const FLOOR_NEAR: i64 = 7_000;

/// How far around a body a walk to a place looks for what to face, µm ([`notable_near`]): a few steps, so a Soul faces
/// what is beside it, never a thing across the square.
const NOTABLE_NEAR: i64 = 6_000_000;

/// What a body standing at `at` in `frame` (its floor) faces after a walk to a place (0.136): the nearest thing standing
/// there, by its origin on the level within [`NOTABLE_NEAR`] and farther than [`sim::controller::FACE_NEAR`], the
/// lower id on a tie. A thing standing there is one on the floor itself or in a room on it, with solids of its own (a
/// fountain, a bench, a tree, a table; not ground cover, a path or a lawn), that holds no room (not a building, whose
/// wall is not what a Soul came to look at) and is not a body (`body`). One pass over the floor's things and its rooms'
/// things, so the same tree gives the same answer. None when nothing stands near: the body keeps its facing.
fn notable_near(tree: &Tree, frame: Id, at: Vec3, body: &dyn Fn(Id) -> bool) -> Option<Vec3> {
    use sim::ground::scene::{DOORWAY, F_SOLIDS, FLOOR, GROUND, PLACE, ROOM, WINDOW};
    let near = i128::from(NOTABLE_NEAR).pow(2);
    let off = i128::from(sim::controller::FACE_NEAR).pow(2);
    let h = tree.handle(frame)?;
    let mut todo: Vec<(replica::tree::Handle, bool)> = vec![(h, true)];
    let mut best: Option<(i128, Id, Vec3)> = None;
    while let Some((h, top)) = todo.pop() {
        for c in tree.children(h).unwrap_or_default() {
            let Some(n) = tree.node(*c) else { continue };
            let full = n.kind().as_str();
            let kind = full.split_once('@').map_or(full, |(k, _)| k);
            if kind == ROOM && top {
                todo.push((*c, false));
                continue;
            }
            if [GROUND, PLACE, ROOM, FLOOR, WINDOW, DOORWAY].contains(&kind) || body(n.id()) {
                continue;
            }
            if !matches!(n.fields().get(&F_SOLIDS), Some(Value::Array(s)) if !s.is_empty()) {
                continue;
            }
            let Ok(p) = select::origin_in(tree, n.id(), frame) else {
                continue;
            };
            let d = i128::from(p.x - at.x).pow(2) + i128::from(p.z - at.z).pow(2);
            if d <= off || d > near || best.is_some_and(|(b, id, _)| (b, id) <= (d, n.id())) {
                continue;
            }
            if main_room(tree, n.id()).is_some() {
                continue;
            }
            best = Some((d, n.id(), p));
        }
    }
    best.map(|(_, _, p)| p)
}

/// Whether `node` is a place on the open ground of its own (a landform, a water, an area, a path: a child of the ground
/// with an outline or a line and no solids, seats or floors, nor rooms within it), which a walk goes to the edge of
/// (`Bodies::goal`) and faces (`Bodies::face`): how far its edge lies from its shape, µm (0 for an outline, half a
/// line's width when the walkers' tree keeps it, else 0), and whether it is an area (an outline) rather than a line.
fn place_half_width(tree: &Tree, node: Id) -> Option<(i64, bool)> {
    use sim::ground::scene::{F_LINE_WIDTH, GROUND};
    let n = tree.node(tree.handle(node)?)?;
    let on_ground = n
        .parent()
        .and_then(|p| tree.node(tree.handle(p)?))
        .is_some_and(|g| g.kind().as_str().split('@').next() == Some(GROUND));
    let f = n.fields();
    let built = [select::F_SOLIDS, select::F_SLOTS, select::F_SURFACES]
        .iter()
        .any(|k| f.contains_key(k));
    if !on_ground || built || main_room(tree, node).is_some() {
        return None;
    }
    if f.contains_key(&select::F_OUTLINE) {
        return Some((0, true));
    }
    f.contains_key(&select::F_LINE).then(|| {
        let mm = match f.get(&F_LINE_WIDTH) {
            Some(Value::Uint(w)) => i64::try_from(*w).unwrap_or(0),
            _ => 0,
        };
        (mm.saturating_mul(500), false)
    })
}

/// How far from the point of a place's edge nearest the walker an area within it may lie and still be walked into in
/// its stead ([`inner_ground`]), µm: the harbour's boardwalk lies 9.5 m in from the edge a walker from the park comes
/// to; the west river's stone bridge, 200 m along the river from a walker by the fishing hamlet, is not where a walk to
/// the river ends.
const INNER_REACH: i64 = 20_000_000;

/// How far round a point of a place (a walker on a floor within it, its edge nearest the walker) [`ground_within`] looks
/// for the place's ground, µm: across the largest building's floor to its walls.
const OFF_FLOOR: i64 = 30_000_000;

/// The ground of a place that [`ground_within`] looks on, for a walk from `from`: the points of `ground` within `half`
/// (µm) of `node`.
struct GroundOf {
    node: Id,
    ground: Id,
    half: i64,
    from: (Id, Vec3),
}

/// What stands at the points of a place that a walk looked for ground at, in vain ([`ground_within`]).
struct Covered {
    /// Whether something stands at each of them. Not at one that is no ground, nor at ground the walk cannot reach.
    all: bool,
    /// The children of the ground each of which stands at every one of them.
    whole: Vec<Id>,
}

/// #7123: where a walker on a floor within a place (a building or a deck standing on the place's ground) steps onto that
/// ground, and where one walks to whose place is taken at `here`: of the points on rings [`sim::spots::PITCH`] apart
/// round `here` (µm, the ground's frame), out to [`OFF_FLOOR`] or the place's end, the first, ring by ring, on the
/// place `on` where a body may stand that the walk may reach (`View::stand_reached`, map lookups only, no route
/// search). `None` with none; what stands at the points it tried goes into `covered`.
fn ground_within(
    town: &mut Town,
    body: Id,
    on: &GroundOf,
    here: Vec3,
    mut covered: Option<&mut Covered>,
) -> R<Option<Vec3>> {
    let (node, ground, half) = (on.node, on.ground, on.half);
    let end = select::farthest(&town.tree, node, ground, here)?.unwrap_or(OFF_FLOOR);
    let out = end.saturating_add(half).min(OFF_FLOOR);
    let built = match &covered {
        Some(_) => Some(built_near(town, body, here, out)?),
        None => None,
    };
    // Ring by ring: its points within the place (the tree's question), then the first where a body may stand that the
    // walk may reach (the view's), the spot it snaps to still within the place.
    for k in 1..=out / sim::spots::PITCH {
        let ring = ring_within(&town.tree, on, here, k)?;
        if ring.is_empty() {
            continue;
        }
        let view = town.view_for(body)?;
        let stood: Vec<Vec3> = (ring.iter())
            .filter_map(|p| view.stand_reached(ground, *p, on.from))
            .collect();
        if let (Some(c), Some(built)) = (&mut covered, &built)
            && c.all
        {
            c.all = ring.iter().all(|p| view.built_over(*p, built));
            for p in &ring {
                if c.whole.is_empty() {
                    break;
                }
                c.whole.retain(|w| built.at([p.x, p.z]).any(|k| k == *w));
            }
        }
        let within = select::points_within(&town.tree, node, ground, &stood, half)?;
        if let Some((p, _)) = stood.into_iter().zip(within).find(|(_, w)| *w) {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

/// The points of the `k`th ring round `here` ([`ground_within`]) that lie on the place `on`.
fn ring_within(tree: &Tree, on: &GroundOf, here: Vec3, k: i64) -> R<Vec<Vec3>> {
    let n = (6_283 * k / 1_000).max(6);
    let ring: Vec<Vec3> = (0..n)
        .filter_map(|j| {
            let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                .and_then(|q| q.rotate(Vec3::new(0, 0, k * sim::spots::PITCH)))
                .ok()?;
            Some(Vec3::new(here.x + off.x, 0, here.z + off.z))
        })
        .collect();
    let within = select::points_within(tree, on.node, on.ground, &ring, on.half)?;
    let on_it = ring.into_iter().zip(within).filter(|(_, w)| *w);
    Ok(on_it.map(|(p, _)| p).collect())
}

/// What stands on the open ground within `out` (µm) of `at`, with the room `body` keeps from it, for
/// `View::built_over`.
fn built_near(town: &mut Town, body: Id, at: Vec3, out: i64) -> R<sim::ground::open::Built> {
    let room = (town.size_of(body).radius_mm() + sim::ground::MARGIN) * 1000;
    let bb = [at.x - out, at.z - out, at.x + out, at.z + out];
    Ok(town.view_for(body)?.built_near(bb, room))
}

/// The children of the ground that stand at `at` of it, where `body` has no ground to stand on for them. `None` of a
/// point where nothing stands, or that is ground to stand on, or water.
fn built_over(town: &mut Town, body: Id, at: Vec3) -> R<Option<Vec<Id>>> {
    let built = built_near(town, body, at, 0)?;
    let over = town.view_for(body)?.built_over(at, &built);
    Ok(over.then(|| built.at([at.x, at.z]).collect()))
}

/// The area within area `node` (a child of `ground` too, [`place_half_width`]) whose middle the walker at `from` may
/// stand on and reach, within [`INNER_REACH`] of `edge` (the point of `node`'s edge nearest the walker), nearest the
/// walker's point `here` (both `ground`'s frame), the first by id on a tie; none when no such area lies within it.
/// Read off the tree first, then checked on the walker's map.
fn inner_ground(
    town: &mut Town,
    body: Id,
    node: Id,
    ground: Id,
    here: Vec3,
    edge: Vec3,
    from: (Id, Vec3),
) -> R<Option<Id>> {
    let tree = &town.tree;
    let within: Vec<(i64, Id, Vec3)> = tree
        .handle(ground)
        .and_then(|g| tree.children(g))
        .unwrap_or_default()
        .iter()
        .filter_map(|c| tree.node(*c).map(|n| n.id()))
        .filter(|c| *c != node && place_half_width(tree, *c) == Some((0, true)))
        .filter(|c| select::gap(tree, *c, ground, edge).is_ok_and(|g| g <= INNER_REACH))
        .filter(|c| select::within(tree, *c, node).unwrap_or(false))
        .filter_map(|c| {
            let (_, middle) = select::nearest_in(tree, c, ground, here).ok()?;
            Some((select::gap(tree, c, ground, here).ok()?, c, middle))
        })
        .collect();
    if within.is_empty() {
        return Ok(None);
    }
    let view = town.view_for(body)?;
    Ok(within
        .into_iter()
        .filter(|(.., middle)| view.stand_reached(ground, *middle, from).is_some())
        .min_by_key(|(gap, c, _)| (*gap, *c))
        .map(|(_, c, _)| c))
}

/// A building's main room (0.133 Q2): of the rooms within it (a room's kind, at most three levels down), the one with
/// the largest outline, the first by id on a tie; none when `node` holds no room, or is one, or is the ground or a named
/// place (they hold buildings: a walk to them ends on them, never in a building's room).
fn main_room(tree: &Tree, node: Id) -> Option<Id> {
    use sim::ground::scene::{GROUND, PLACE, ROOM};
    let is = |n: &replica::tree::NodeRef<'_>, kind: &str| {
        n.kind().as_str().split('@').next() == Some(kind)
    };
    let room = |n: &replica::tree::NodeRef<'_>| is(n, ROOM);
    let h = tree.handle(node)?;
    let n = tree.node(h)?;
    if room(&n) || is(&n, GROUND) || is(&n, PLACE) {
        return None;
    }
    let mut todo: Vec<(replica::tree::Handle, u8)> = vec![(h, 0)];
    let mut best: Option<(i128, Id)> = None;
    while let Some((h, depth)) = todo.pop() {
        for c in tree.children(h).unwrap_or_default() {
            let Some(n) = tree.node(*c) else { continue };
            if room(&n) {
                let a = select::area2(tree, n.id()).unwrap_or(0);
                if best.is_none_or(|(b, id)| a > b || a == b && n.id() < id) {
                    best = Some((a, n.id()));
                }
            } else if depth < 2 {
                todo.push((*c, depth + 1));
            }
        }
    }
    best.map(|(_, id)| id)
}

#[cfg(test)]
mod wear_step_tests;

#[cfg(test)]
mod refile_tests;

#[cfg(test)]
mod beside_tests;

#[cfg(test)]
mod taken_tests;

#[cfg(test)]
#[path = "bodies_thing_tests.rs"]
mod thing_tests;
