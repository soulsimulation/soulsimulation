//! Forms on the world's side (Engine v2 F1, #2766): an accepted form, bound into steps, is handed to the form runner
//! (`skills::form_runner`) on its body, and the runner is woken by events alone. No code here names a kind, a form or
//! a move.
//!
//! - **Woken, never stepped.** A run is woken through the host ([`crate::host::lend`]) when it starts, when its walk
//!   ends, when its move ends and when one of its own timers fires; between those it costs nothing. Timers are keyed
//!   by run: a timer's id finds its run, and a finished run's ids are gone, so an old timer wakes nothing.
//! - **What the runner asks for**, the world does through its one path for each: a walk is a skill run under a
//!   driver the controller gives (stepped by [`crate::host::step`] with every other skill, its inputs handed on to
//!   the controller); a move is started by B2's [`Moves::start`] toward the form's point, with its refusals by name;
//!   its timers go to K9's due list. A walk or move refused at its start is handed back to the runner, which ends the
//!   run with the refusal's name.
//! - **Ending.** The runner ends every run with a name ([`Ended`]); what the run started and has not ended (a walk, a
//!   move, a timer) the world ends with it, so no driver or timer outlives its run.
//!
//! - **The effect, once** (F2, #2767). A run carries its intent ([`Intent`]). When the runner says the effect's
//!   instant has come, each of the form's effects is written as one log entry ([`Forms::out`]): one generic set,
//!   caused by the intent, with a `souls:effect` event that holds its key (the effect's number, the intent's expiry and
//!   the digest of what it asked). The key is (intent id, effect number). An effect counts as applied only once the log
//!   holds it: the log's writer hands each entry back to [`Forms::logged`], and recovery after a restart is
//!   [`Forms::recover`] over the same entries, never a form run again. A key already written or waiting to be is
//!   never written again, so a resent intent, a doubled timer or a restart cannot apply an effect twice; a resend gets
//!   the first receipt ([`Asked::Applied`]), or the run in progress ([`Asked::Running`]). The same intent id with
//!   other contents is refused (`intent-key-reused`), and an intent past its expiry is refused (`intent-expired`):
//!   keys are kept until then ([`Forms::forget`]). The key is the intent, never the target the run chose.
//!
//! - **Reserved, and ended in one entry** (F3, #2768). Accepting a form writes one entry at commit, in arrival order:
//!   a `souls:form-started` event and, when the form is done at a thing, the reservation, a `souls:reserves` link from
//!   the body to the thing. A form done on the body itself or on ground marked [`Forms::shared`], or one that only
//!   walks to its thing and waits there ([`only_there`]: a warm by a fire, a bridge's cross) or hands on what its actor
//!   holds ([`hands_on_only`]), reserves nothing. One of
//!   walks, waits and moves that changes nothing ([`moves_there`], #11315: a push of a swing) reserves only the points
//!   it goes to ([`Spot`]); its link is a `souls:moves-at` one (#11327). A
//!   second Soul asking for a reserved thing is refused `thing-reserved`, naming the holder and one next act. A form
//!   that only takes seats (#4575, [`slots_taken`]: a bench's `sit`, a boat's `board`) holds those seats and not its
//!   whole thing, so two Souls sit on one bench at once; the second racing for the same seat is refused
//!   `place-taken`, and a form that holds the whole thing (a carry) and a seat's run refuse each other
//!   `thing-reserved` (but see below, while the seat's body is still walking). A seat's form that also sets a field of its thing (a ride's `under_way`) still holds only its
//!   seats, so four Souls board one balloon at once. A form that only links the actor to the thing holds it shared too
//!   ([`own_links_only`]), and is refused in time when the link has room for no more than those there and those on
//!   their way (`Forms::last_place`). While a body is still on its way to its place, another's act that takes no place is refused
//!   for it only when it could make the walk end wrong ([`touch`], #9214), and what the walker's act needs of the thing
//!   is asked again as it gets there ([`Forms::arrivals`]). What any act needs of the thing is asked once more as its
//!   effects land, when another has changed it since (`Forms::still_needed`): a slow act let in while a Soul walked
//!   there, or one a member left in the middle of, writes nothing on needs that no longer hold. So is a place of the
//!   thing the act needs empty and does not take itself, when somebody is in it by then (a chair pushed in). The log's
//!   reservation link is the same either way. However
//!   a run ends, one entry removes the reservation and names the ending (a `souls:form-ended` event with its name),
//!   and the world ends the run's walk, move and timers with it: no path frees one alone. Ending never undoes an
//!   effect.
//! - **Stopped three ways.** The Soul leaves ([`Forms::leave`]: taken at once, done at the next stable moment, the
//!   runner's rule); the thing or the body is removed ([`Forms::gone`]: the removal took the link with it, so the
//!   ending has no unlink); the process dies ([`Forms::recover`]: every run the log shows started and not ended is
//!   ended `restart` and its thing freed; nothing is resumed).
//! - **Every hold has a holder** ([`holders`]): the check the fault simulation (O5) runs, here after every stop.
//!
//! - **Who may** (F6, #2771). [`Forms::commit`] is a Soul's act's way in: it binds the form, checks who may at
//!   commit ([`may`]) whatever the client said, and starts the run. The test is R2's ([`replica::who_may`]), one code
//!   for the client and the world, read from the form's `who`: anyone, the holder, the world alone, or the ends of a
//!   link of a type the thing's kind declares (its owner, a member, the Soul whose turn it is). On the tree, a kind's
//!   link `t` is the type `<the kind's namespace>:t`, except its `owner`: that is `souls:owns`, the one owner relation
//!   the `owner` audience rule reads too (`replica::audience::link_type`, #3265). A body is its Soul by
//!   `souls:body-of`. A refusal, `not-permitted`, names who may: the rule, and the ends' names only when the asker is
//!   in the links' audience.
//!   Ownership changing mid-form changes nothing: it is checked once, at commit.
//!
//! - **Amounts, take and put, make and remove** (F4, #2769, [`amounts`]). At the effect's instant each effect is
//!   worked out against the tree and the entries already written this tick: an amount moved between two things as the
//!   source's and the target's sets, a take or a put as B4's transfer, a thing made into a hand or a slot, a thing the
//!   node contains or the body holds removed. One effect's entries are one part, the first carrying its key; what
//!   [`Forms::out`] holds at the tick's end is appended as one part. A refused effect writes nothing (none of the run's
//!   effects) and ends the run with the refusal's name. The amount fields come from the kinds ([`Forms::kinds`]) and
//!   the transfer's zone from its header ([`Forms::zone`]).
//!
//! - **A long form commits in stages** (F11, #2774). A form with `stages` (each its own `steps` and `effects`) names
//!   an `int` field of its kind as its stage field (`stage`), the number of stages done. When a stage's steps end, one
//!   entry writes that stage's effects and the stage field together, under one key (intent, stage number; F2), so
//!   every committed state is a legal place to stop: a stage ends only when its steps have (a move at its end, never
//!   half done). The last stage sets the field back to 0. A run is never resumed (F3): stopped any way, it keeps the
//!   stages it committed and holds nothing, and the next run, by anyone, starts at the stage the thing's own field
//!   names ([`Forms::start_stages`]).
//!
//! - **Links** (F15, #3385, `links`). A `link` effect writes a K5 link of the kind's type from the actor (its Soul or
//!   its body, as the kind's link is from) to the thing, owned by the thing and seen by everyone; an `unlink` takes
//!   down the thing's own links of that type, the actor's or every one (with none, it changes nothing). Written with the
//!   form's other effects at their instant, all or none: a run that fails before it, or whose other effect is
//!   refused, links nothing.
//!
//! - **Places and links** (C17, #3453). A `sit` (or `lie`) step takes the world's seat by B3's [`Slots`] and B2's sit
//!   or lie move, the gateway's own path: [`World::places`] lends the places table and the floors, a seat's timers fire
//!   through [`Slots::fire`] so its contact hands the body into the slot, and the move's end wakes the run. A walk's
//!   crossings are kept for the caller to carry ([`Forms::crossings`], `crate::host::carry`), so a form walks
//!   indoors across doors and stairs.
//! - **Standing slots** (C33, #3598). A form's hand-off into a standing slot (a phone box's inside, a pool table's
//!   side, a balloon's basket) takes the slot through the same [`Slots`] table, on the body's feet: B2's rise move,
//!   held in the standing stance. A full slot is refused `place-taken`, a slot the world has not placed
//!   `place-unknown`, and the body stays where it stood.
//!
//! - **A run's deadline** (C20, #3469). A run's longest time is its steps' own ([`span`]): each walk's, move's or
//!   sit's deadline as the runner sets it, each pause's length, and room for the tick that wakes each. A run is due
//!   by its start plus that ([`Forms::due`]), so the act it carries out is given the time its walk and its own
//!   duration take, from when it starts.
//!
//! - **Rise and settle** (C25, #3496). A `rise` stands a seated body up by B3's [`Slots::rise`] and the library's rise
//!   move (its end wakes the run), a settled one at once, and is done at once for a body standing. A `settle` claims
//!   the body's legs in a sitting or lying stance where it stands, with no slot; the claim outlives the run, and a
//!   rise or any later claim on the legs (a walk) ends it.
//!
//! Not here: accepting the intent (I4),
//! queueing for a reserved thing (B7), things for several users, a thing made or set down where there is no slot (E4).

pub mod ahead;
pub mod amounts;
mod chance;
mod commit;
mod either_way;
pub mod free_ground;
mod handle;
mod links;
mod open;
mod posture;
mod recount;
pub mod stock;
pub mod touch;
mod wake;

pub use links::{LeftLinks, Passed, leave_links};
pub use stock::{Stocked, Stocks};

use std::collections::{BTreeMap, BTreeSet};

use replica::audience;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Header, Refusal, Rest, Told,
    read_id,
};
use replica::encode::{Name, Value};
use replica::host::{F_SHORT, Progress, Skill};
use replica::ids::{Id, Minter};
use replica::intents::{NextStep, Said};
use replica::kinds::own_moves;
use replica::moves::Move;
use replica::pose::Vec3;
use replica::time::Micros;
use replica::tree::Tree;
use replica::who_may::{self, Answer, Who};
use replica::world_model::{Audience, End, plain, show};
use skills::form_runner::{self, Limits, Next, Runner, Step, Woke};

use crate::activity::offer::Within;
use crate::controller::{Controller, Driver, Part};
use crate::host::{Emit, Geometry, Run, Staged, WalkMarks, hand_on, lend, step};
use crate::moves::{Fired, Instance, Moves, Reach, named};
use crate::slots::{PlaceAt, Request, Slots, hands};
use crate::timers::{DueList, Timer};

/// A form's `create` with its kind as the zone's header pins it (`<kind>@<hash>`), the name every other entry gives
/// its kind: an entry naming a kind's plain name is refused (`name-not-pinned`). `None` for any other effect, a kind
/// already pinned, or one the header does not pin (its create is then refused by name, as before).
fn pin_made(header: Option<&Header>, e: &form_runner::Effect) -> Option<form_runner::Effect> {
    let form_runner::Effect::Make { kind, into, set } = e else {
        return None;
    };
    if kind.as_str().contains('@') {
        return None;
    }
    let pinned = header?
        .kinds
        .iter()
        .find(|n| plain(n.as_str()) == kind.as_str())?;
    Some(form_runner::Effect::Make {
        kind: pinned.clone(),
        into: *into,
        set: set.clone(),
    })
}

/// What a form's run reaches in the world: the tree as of the tick's start, the geometry's answers, the controller,
/// the due list, the moves in progress and the moves' library (data), and the seed of the tick's draws.
pub struct World<'a, G, R> {
    pub tree: &'a Tree,
    pub geometry: &'a G,
    pub reach: &'a R,
    pub controller: &'a mut Controller,
    pub due: &'a mut DueList,
    pub mint: &'a mut Minter,
    pub moves: &'a mut Moves,
    pub library: &'a [Move],
    pub seed: u64,
    /// The world's places and floors, for a `sit` step (C17); `None` where the world has none.
    pub places: Option<Places<'a>>,
}

/// The places a form's sit takes (B3's table, the gateway's own) and the floors a body is set back on.
pub struct Places<'a> {
    pub slots: &'a mut Slots,
    pub floors: &'a dyn crate::mover::Floors,
}

/// A seat's reach for one body, as the gateway's sit measures it (`worldd`'s bodies): a seat is taken from its stand
/// point and left there (B3), so its contacts are at the stand point ([`PlaceAt::stand`]), measured across x and z
/// from where the body stands (its seat's stand point while it is in one), when it stands on the seat's own floor;
/// from any other floor (the one below or above), and any other target, as `inner` measures it, height and all.
struct SeatReach<'b, R> {
    inner: &'b R,
    body: Id,
    from: Vec3,
    /// The floor the body stands on (its seat's while it is in one).
    on: Option<Id>,
    place: Option<(Id, Vec3, Id)>,
    /// How much further than a standard body this body reaches, µm (#6521): the stand point is reached from its edge.
    more: i64,
}

impl<R: Reach> Reach for SeatReach<'_, R> {
    fn distance(
        &self,
        body: Id,
        effector: &replica::moves::Effector,
        limb: Option<&Name>,
        target: Id,
        point: &Name,
    ) -> Option<i64> {
        let Some((_, to, _)) = self
            .place
            .filter(|p| p.0 == target && body == self.body && self.on == Some(p.2))
        else {
            return self.inner.distance(body, effector, limb, target, point);
        };
        if !matches!(point.as_str(), "souls:slot" | "souls:stand") {
            return self.inner.distance(body, effector, limb, target, point);
        }
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        i64::try_from((d(self.from.x, to.x) + d(self.from.z, to.z)).isqrt())
            .ok()
            .map(|d| d.saturating_sub(self.more).max(0))
    }

    fn tip(&self, body: Id, limb: &Name) -> Option<Name> {
        self.inner.tip(body, limb)
    }

    fn cut_off(&self, body: Id, target: Id, point: &Name) -> Option<i64> {
        self.inner.cut_off(body, target, point)
    }

    fn seen(&self, body: Id, thing: Id) -> bool {
        self.inner.seen(body, thing)
    }

    fn side(&self, body: Id, target: Id, point: &Name) -> Option<crate::moves::Side> {
        self.inner.side(body, target, point)
    }

    fn round(&self, body: Id, target: Id, point: &Name) -> Option<([i64; 2], i64)> {
        self.inner.round(body, target, point)
    }
    fn stand_within(&self, body: Id, target: Id, point: &Name, reach: i64) -> Option<[i64; 2]> {
        self.inner.stand_within(body, target, point, reach)
    }

    fn no_stand(
        &self,
        body: Id,
        target: Id,
        point: &Name,
        reach: i64,
    ) -> Option<crate::moves::NoStand> {
        self.inner.no_stand(body, target, point, reach)
    }

    fn on_plan(&self, body: Id, floor: Id, at: Vec3) -> Option<[i64; 2]> {
        self.inner.on_plan(body, floor, at)
    }
}

/// [`SeatReach`] for `body` and the seat `place` of `slots`, over `inner`.
fn seat_reach<'b, R: Reach>(
    inner: &'b R,
    c: &Controller,
    slots: &Slots,
    body: Id,
    place: Option<&PlaceAt>,
) -> SeatReach<'b, R> {
    // A body standing in its own place of a seat of several places is measured at that place (#5883), not the seat's
    // middle: its hand-off's contact and its rise.
    let mine = slots
        .spot_of(body)
        .zip(slots.held_stand(c, body))
        .map(|((thing, slot, _), to)| (thing, slot, to));
    let at = |p: &PlaceAt| match mine {
        Some((thing, slot, to)) if thing == p.thing && slot == p.place.slot => Some(to),
        _ => p.stand().ok(),
    };
    let (from, on) = c.body(body).map_or((Vec3::ZERO, None), |b| {
        match (b.pose.support, slots.held_place(body)) {
            (replica::pose::Support::Slot, Some(p)) => {
                (at(p).unwrap_or(b.pose.position), Some(p.floor))
            }
            // A body the world glides onto its seat is measured from where it stood (P4d).
            _ => (
                slots.sit_from(body).unwrap_or(b.pose.position),
                Some(crate::walk::node_of(b)),
            ),
        }
    });
    SeatReach {
        inner,
        body,
        from,
        on,
        place: place.and_then(|p| Some((p.thing, at(p)?, p.floor))),
        more: c
            .build(body)
            .map_or(0, |b| b.size.reach_more_mm().saturating_mul(1000)),
    }
}

/// A run's number, unique in [`Forms`].
pub type RunId = u64;

/// The intent a run carries out, as I4 accepted it: its id (the same for every resend), its expiry in world time, its
/// actor, and the digest of what it asked (its bytes' hash), which a resend must match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Intent {
    pub id: Id,
    pub expiry: Micros,
    pub actor: Actor,
    pub digest: [u8; 32],
}

/// The first receipt for an intent's effects: the log sequences that carried them, by effect number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub intent: Id,
    pub entries: Vec<u64>,
}

/// How [`Forms::start`] answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A new run.
    Started(RunId),
    /// The intent's run is in progress: a resend joins it.
    Running(RunId),
    /// Every effect of the intent is in the log: the first receipt, again.
    Applied(Receipt),
}

/// The name of the event that carries an effect's key.
const KEY: &str = "souls:effect";
/// A run's start and its end: fields 1 the run, 2 the body, and on the end 3 the ending's name.
const STARTED: &str = "souls:form-started";
const ENDED: &str = "souls:form-ended";
/// The event of the entry that records a run's move as it starts (B2's record, field 3): observed by viewers only.
const MOVED: &str = "souls:form-move";
/// The reservation's link type: from the body to the thing.
pub(crate) const RESERVES: &str = "souls:reserves";
/// The same link of a run that only moves at the thing ([`moves_there`], #11327): it takes no place of it, so a client
/// that counts who is on the way to one counts [`RESERVES`] alone.
pub(crate) const MOVES_AT: &str = "souls:moves-at";

/// Whether a link of type `ty` is a run's, from its body to the thing it is done at: while it stands, the thing is in
/// use. A body runs one form at a time, so it has at most one.
pub fn uses(ty: &str) -> bool {
    matches!(ty, RESERVES | MOVES_AT)
}

/// An intent's keys in the log.
struct Kept {
    digest: [u8; 32],
    expiry: Micros,
    /// Effect number to the log sequence that holds it.
    entries: BTreeMap<u64, u64>,
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

fn read_int(v: Option<&Value>) -> Option<i64> {
    match v? {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

/// An effect entry's key, digest and expiry, when it is a form's effect: `((intent, number), digest, expiry)`.
fn key_of(e: &Effect) -> Option<((Id, u64), [u8; 32], Micros)> {
    let Cause::Intent(id) = e.envelope.cause else {
        return None;
    };
    let ev = e.events.as_ref()?.iter().find(|v| v.name.as_str() == KEY)?;
    let Some(Value::Uint(n)) = ev.fields.get(&1) else {
        return None;
    };
    let expiry = read_int(ev.fields.get(&2))?;
    let Some(Value::Bytes(d)) = ev.fields.get(&3) else {
        return None;
    };
    Some(((id, *n), d.as_slice().try_into().ok()?, expiry))
}

/// A run that ended, with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub run: RunId,
    pub body: Id,
    pub at: Micros,
    pub how: Name,
    /// The words of the refusal it ended by, when the world refused its step's move (`look: 31200 mm to 05:12, reach
    /// 20000 mm`), or, for a run done whose move was made from afar, that move's words (`look: from afar, ...`,
    /// #5063), for its act's answer.
    pub why: Option<String>,
    /// The step that refusal states beside its words (#9480), for its act's answer.
    pub next: Option<Box<NextStep>>,
    /// That refusal's words in their parts, for its act's answer.
    pub said: Option<Box<Said>>,
}

/// What a refusal states beside its words: its step, and its words in their parts.
pub type Stated = (Option<Box<NextStep>>, Option<Box<Said>>);

struct FormRun {
    body: Id,
    node: Id,
    intent: Intent,
    effects: Vec<form_runner::Effect>,
    runner: Runner,
    /// The walk's driver while the runner's walk runs.
    walk: Option<Driver>,
    /// The move in progress the runner asked for.
    mv: Option<Instance>,
    /// The words of its last move made from afar (#5063, [`crate::moves::Moves::afar`]), for its end.
    afar: Option<String>,
    /// The thing it reserves and the link's id, while the link stands.
    held: Option<(Id, Id)>,
    /// The seats it reserves in place of its whole thing ([`slots_taken`], #4575): each one's thing and slot. Empty
    /// for a run that reserves its whole thing, or nothing.
    slots_held: Vec<(Id, u64)>,
    /// Where it is done, for a run that holds only that of its thing ([`moves_there`], #11315).
    spots: BTreeSet<Spot>,
    /// When the run is due to have ended, world time: its start plus its steps' [`span`] (C20).
    due: Micros,
    /// A long form's stages, and the one in progress (F11).
    long: Option<Long>,
    /// What its entry says of it.
    noted: Noted,
    /// Its walk brought it there (#9214): what its act needs of the thing is asked again before its place is taken.
    walked: bool,
    /// The round of its move in progress and the move's reach (#7374), from the move's start until its contact starts
    /// the round's legs.
    round: Option<(replica::moves::Round, i64)>,
    /// Its move's round is going: `walk` is the move's own driver, which the move's end releases.
    rounding: bool,
    /// The thing its round holds (the move's target: its step's `on`, or the run's thing), never what blocks it.
    round_held: Option<Id>,
    /// The way its last walk turned its body as it ended.
    turned: Option<replica::pose::Quat>,
    /// The ground its body takes for the step it goes down in (#11864).
    goes: Option<free_ground::Goes>,
    /// The kinds of its thing and of the things its effects name, as it started ([`amounts::kinds_named`], #8632). One
    /// the world did not hold then is left out: a thing in here and not in the tree is gone since (#9680).
    kinds: BTreeMap<Id, Name>,
}

impl FormRun {
    /// Whether its body comes to rest where the walk in progress ends (#9248): its form's last step, in no long form,
    /// with nothing taken in hand or put down from there.
    fn rests(&self) -> bool {
        self.long.is_none()
            && self.runner.last_walk()
            && !self.effects.iter().any(|e| {
                matches!(
                    e,
                    form_runner::Effect::Take { .. } | form_runner::Effect::Put { .. }
                )
            })
    }
}

/// How a run whose last walk got there goes on ([`Forms::settle`], #9248).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settle {
    /// Its body stays where the walk ended.
    Here,
    /// The world is carrying its body to a place with room: it goes on there.
    Stepping,
    /// There is no such place: the run ends refused, and nothing of it is done.
    Full(Refusal),
}

/// Whether a put of loose `thing` is within `body`'s reach where it stands now (#7235), or the words of why not: the
/// measure, as far as its Soul may be told it ([`Geometry::reach_told`], #8799). `None` where it is not measured.
fn in_hand<G: Geometry>(geometry: &G, body: Id, thing: Id) -> Option<Result<(), String>> {
    let (gap, reach) = geometry.reach_gap(body, thing)?;
    Some(if gap <= reach {
        Ok(())
    } else {
        Err(geometry.reach_told(body, thing).map_or_else(
            || {
                format!(
                    "{} is not within reach of where the body stands",
                    replica::world_model::show(thing)
                )
            },
            |gap| form_runner::out_of_hand(thing, gap, true),
        ))
    })
}

/// Whether `body` rides now, by the one rule a rider is told by ([`crate::reach::rides`], #8971): held in a slot whose
/// seat runs about its thing, or of a thing that moves on its own course. Only that thing's forms take it out.
fn rides<G, R>(w: &World<'_, G, R>, body: Id) -> bool {
    w.controller.body(body).is_some_and(|m| {
        m.pose.support == replica::pose::Support::Slot && crate::reach::rides(w.tree, m.pose.frame)
    })
}

/// Whether `effects` tie their thing to another the act names (#9211).
fn ties(effects: &[form_runner::Effect]) -> bool {
    effects
        .iter()
        .any(|e| matches!(e, form_runner::Effect::Tie { .. }))
}

/// #8860: how `body` is held in a place of a thing now, as a run or a stage of one begins: the world measures its
/// arm by it while it is still there ([`replica::host::Held`]). One lookup of the body's place.
fn held_as<G, R>(w: &World<'_, G, R>, body: Id) -> replica::host::Held {
    use replica::host::Held;
    w.places
        .as_ref()
        .map_or_else(Held::default, |p| match p.slots.held_by(body) {
            Some(_) if rides(w, body) => Held::Riding,
            Some(_) if p.slots.stance(body) == Some(crate::controller::Stance::Stand) => {
                Held::Standing
            }
            _ => Held::Seated,
        })
}

/// #8300: the fields a run's effects set, by number, and the values they set them to.
pub fn sets_of(effects: &[form_runner::Effect]) -> Vec<(u64, replica::encode::Value)> {
    effects
        .iter()
        .filter_map(|e| match e {
            form_runner::Effect::Set { field, to } => Some((*field, to.clone())),
            _ => None,
        })
        .collect()
}

/// #8354: the sets run `fr` makes as its current stretch lands: its effects', and for a long form its current stage's.
fn landing_sets(fr: &FormRun) -> Vec<(u64, replica::encode::Value)> {
    let mut sets = sets_of(&fr.effects);
    if let Some(long) = &fr.long
        && let Some(stage) = long.stages.list.get(long.at)
    {
        sets.extend(sets_of(&stage.effects));
    }
    sets
}

/// #8300: the refusal of a move that would turn a part of `node` through a body (`in-the-swing`), the actor's own or
/// another's: what stands in the way and a step that works. None when no body stands where the part would sweep.
fn swing_refusal<G, R: Reach>(
    w: &World<'_, G, R>,
    body: Id,
    node: Id,
    sets: &[(u64, replica::encode::Value)],
) -> Option<Refusal> {
    if sets.is_empty() {
        return None;
    }
    let held = w.reach.in_swing(body, node, sets);
    let mm = |um: i64| (um + 500 * um.signum()) / 1000;
    let detail = if let Some((_, clear)) = held.iter().find(|(b, _)| *b == body) {
        format!(
            "{} would swing through {} where it stands; next: stand at ({}, {}) mm, clear of its swing",
            show(node),
            show(body),
            mm(clear[0]),
            mm(clear[1])
        )
    } else {
        let others: Vec<String> = held.iter().map(|(b, _)| show(*b)).collect();
        if others.is_empty() {
            return None;
        }
        format!(
            "{} would swing through {}, in its swing; next: wait until it stands clear, then ask again",
            show(node),
            others.join(", ")
        )
    };
    Some(Refusal {
        name: IN_THE_SWING,
        detail,
    })
}

/// #8300: a move's refusal while a body stands where the part it turns would sweep.
pub const IN_THE_SWING: &str = "in-the-swing";

/// One stage of a long form, bound (F11): its steps, and the effects written with its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    pub steps: Vec<Step>,
    pub effects: Vec<form_runner::Effect>,
}

/// A long form, bound (F11): its stage field (its number in the kind's `state`) and its stages, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stages {
    pub field: u64,
    pub list: Vec<Stage>,
}

/// A long form's run: its stages, the one in progress, and the deadlines each stage's runner gets.
struct Long {
    stages: Stages,
    at: usize,
    limits: Limits,
}

/// Whether form `form` of `entry` is a long form (F11): it has `stages`.
pub fn staged(entry: &replica::rules::json::Value, form: &str) -> bool {
    let f = entry.get("forms").and_then(|fs| fs.get(form));
    f.is_some_and(|f| f.get("stages").is_some())
}

/// Binds form `form` of `entry` as a long form (F11): `None` when it has no `stages`. Each stage binds as a form of its
/// own would ([`form_runner::bind`], [`form_runner::bind_effects`]), all or none. Refused: `form-unknown`,
/// `form-has-no-stages`, `stage-field-unknown` (the form's `stage` names no `int` field of the kind),
/// `effect-not-built` (a stage's effect that is not a set: F4's are not carried in stages), and the binders' refusals.
pub fn bind_stages(
    entry: &replica::rules::json::Value,
    form: &str,
) -> Result<Option<Stages>, Refusal> {
    bind_stages_with(entry, form, &form_runner::Args::new())
}

/// [`bind_stages`] with the act's arguments `args`, bound in each stage as in an act's own steps and effects (#11112).
pub fn bind_stages_with(
    entry: &replica::rules::json::Value,
    form: &str,
    args: &form_runner::Args,
) -> Result<Option<Stages>, Refusal> {
    use replica::rules::json::Value as J;
    let refuse = |name, detail: &str| {
        Err(Refusal {
            name,
            detail: detail.to_owned(),
        })
    };
    let Some(f) = entry.get("forms").and_then(|fs| fs.get(form)) else {
        return refuse("form-unknown", form);
    };
    let Some(list) = f.get("stages").and_then(J::arr) else {
        return Ok(None);
    };
    if list.is_empty() {
        return refuse("form-has-no-stages", form);
    }
    let named = f.get("stage").and_then(J::str).unwrap_or_default();
    let def = entry.get("state").and_then(|s| s.get(named));
    let field = match (
        def.and_then(|d| d.get("n")),
        def.and_then(|d| d.get("type")).and_then(J::str),
    ) {
        (Some(J::Int(n)), Some("int")) => u64::try_from(*n).ok(),
        _ => None,
    };
    let Some(field) = field else {
        return refuse("stage-field-unknown", named);
    };
    let part = |k: &str| entry.get(k).cloned().unwrap_or(J::Obj(Vec::new()));
    let list = list
        .iter()
        .map(|stage| {
            // The stage as a form of its own, with what the act takes and the kind's points and state.
            let mut own = stage.obj().unwrap_or(&[]).to_vec();
            own.extend(f.get("takes").map(|t| ("takes".to_owned(), t.clone())));
            let one = J::Obj(vec![
                ("points".into(), part("points")),
                ("state".into(), part("state")),
                ("forms".into(), J::Obj(vec![(form.to_owned(), J::Obj(own))])),
            ]);
            let effects = form_runner::bind_effects_args(&one, form, args)?;
            // A stage commits its sets with the stage field in one entry; F4's amounts, takes and puts are not
            // carried in stages.
            if let Some(e) = effects
                .iter()
                .find(|e| !matches!(e, form_runner::Effect::Set { .. }))
            {
                return Err(Refusal {
                    name: "effect-not-built",
                    detail: format!("a stage's effects are sets: {e:?}"),
                });
            }
            Ok(Stage {
                steps: form_runner::bind_with(&one, form, args)?,
                effects,
            })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    Ok(Some(Stages { field, list }))
}

/// A run as its entries name it: started, and (once it ends) ended.
struct Open {
    run: RunId,
    body: Id,
    node: Id,
    intent: Id,
    actor: Actor,
    /// The reservation's link, while it stands.
    link: Option<Id>,
}

/// A Soul's new act waiting for its own run's posture step to end (#4187), its run number given when it was taken.
struct Waiting {
    run: RunId,
    node: Id,
    intent: Intent,
    steps: Vec<Step>,
    effects: Vec<form_runner::Effect>,
    long: Option<Long>,
    limits: Limits,
    noted: Noted,
}

/// What an act's entry says of it that its bound steps and effects do not ([`Forms::note`]), kept with its run.
#[derive(Clone, Debug, Default)]
struct Noted {
    /// Its form needs a thing in the actor's hand (#5608): its moves use what that hand holds and are given no other.
    uses_held: bool,
    /// The kinds (plain names) its form needs in a hand, in its needs' order (#10386: a `hand` need that `holds` one).
    holds: Vec<String>,
    /// The things its form needs in a hand (`held_by_actor`), the one an argument names or its own, in its needs' order.
    held: Vec<Id>,
    /// What it needs and changes of its thing (#9214); none when that is not known.
    touch: Option<touch::Touch>,
    /// The form and its arguments, when it needs something of its thing's state: asked again as a walk ends, and as its
    /// effects land when what the needs read has changed (#9214).
    asked: Option<(String, form_runner::Args)>,
    /// What those needs read of the thing, as it was when they were last decided.
    seen: touch::Seen,
    /// The things its form needs to move by push: these alone of what is only pushed may go into its hand.
    pushes: BTreeSet<Id>,
    /// What its asker named, its own thing among it ([`Forms::named`]); none for an act the world starts.
    named: BTreeSet<Id>,
    /// It is a leave ([`amounts::lets_go`], #9728).
    leave: bool,
    /// It lets go of its own thing ([`lets_go`]), which is not asked again for whose it is.
    lets_go: bool,
    /// Its two walks go to the ends of a way, whichever comes first ([`either_way`], #11808).
    either_way: bool,
}

/// A body whose walk brought it to the place its act takes (#9214): the host decides whether what the act needs of the
/// thing still holds, as the thing is now, and answers with [`Forms::arrived`] in the same tick.
#[derive(Clone, Debug)]
pub struct Arrival {
    run: RunId,
    pub body: Id,
    pub node: Id,
    pub form: String,
    pub args: form_runner::Args,
    /// The places of the thing the act needs empty and does not take itself, by slot: asked again with the rest.
    pub empty: BTreeSet<u64>,
    /// The things it takes from somewhere that have been moved since it was asked ([`touch::Touch::moved`]).
    pub moved: BTreeSet<Id>,
    /// Its place: node, slot, lie and stand.
    sit: (Id, u64, bool, bool),
}

/// 0.135: the facing a run's body takes when its walk step is done, by [`crate::controller::facing_toward`] (the one
/// rule a walk to a thing keeps too): the way the step's stand point says (its `face`), for one that says none toward the
/// thing's origin (#11930). For a walk to no stand point, or one with another walk right after it (a lap's corner), toward
/// the walk's point, else (on the point) the origin. The node is read as the runner read it (the world's geometry, else
/// the tree), the point in its parent's frame; a body standing in another frame has it carried over through the tree.
/// None for a body in a slot, a node gone, or nothing to turn to. A walk right before a `sit` (not a `lie`, not a
/// standing slot) into a slot of the thing it walked to ends with the body's back to the seat (P4d D4): the way the
/// seat faces ([`crate::slots::PlaceAt::sat_facing`]), whatever its stand point says.
fn arrival<G: Geometry, R>(w: &World<'_, G, R>, fr: &FormRun) -> Option<replica::pose::Quat> {
    let Some(Step::WalkTo { at, on, face, .. }) = fr.runner.step() else {
        return None;
    };
    let on = *on;
    let b = w.controller.body(fr.body)?;
    if b.pose.frame.slot.is_some() {
        return None;
    }
    if let Some(Step::Sit {
        slot,
        lie: false,
        stand: false,
        on: place,
    }) = fr.runner.next_step()
        && *place == on
        && let Some(place_at) = w.places.as_ref().and_then(|p| {
            let on = place.unwrap_or(fr.node);
            let stands = p.slots.asks_by(w.controller, fr.body, on);
            p.slots.place_by(on, *slot, stands)
        })
    {
        return place_at.sat_facing().ok();
    }
    let here = |off: Vec3| off_thing(w, fr, on, off);
    let toward =
        |off: Vec3| here(off).and_then(|to| crate::controller::facing_toward(b.pose.position, to));
    match face {
        Some(form_runner::Facing::Way(f)) => {
            // the stand point's way, from wherever the walk ended (a body cannot stand there: the nearest place)
            let to = here(add(*at, *f))?;
            let from = here(*at)?;
            crate::controller::facing_toward(from, to)
        }
        Some(form_runner::Facing::Thing)
            if !matches!(fr.runner.next_step(), Some(Step::WalkTo { .. })) =>
        {
            toward(Vec3::ZERO).or_else(|| toward(*at))
        }
        Some(form_runner::Facing::Thing) | None => toward(*at).or_else(|| toward(Vec3::ZERO)),
    }
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.x.saturating_add(b.x),
        a.y.saturating_add(b.y),
        a.z.saturating_add(b.z),
    )
}

/// The point `off` from the origin of the thing run `fr`'s walk goes to (`on`, else the run's own), in the frame its
/// body stands in. The node is read as the runner read it (the world's geometry, else the tree).
fn off_thing<G: Geometry, R>(
    w: &World<'_, G, R>,
    fr: &FormRun,
    on: Option<Id>,
    off: Vec3,
) -> Option<Vec3> {
    point_off(w, fr.body, on.unwrap_or(fr.node), off)
}

/// The point `off` from the origin of `node`, in the frame `body` stands in ([`off_thing`]).
fn point_off<G: Geometry, R>(w: &World<'_, G, R>, body: Id, node: Id, off: Vec3) -> Option<Vec3> {
    let (parent, origin) = match w.geometry.read(node) {
        Some(s) => (s.parent?, s.position),
        None => {
            let n = w.tree.node(w.tree.handle(node)?)?;
            (n.parent()?, n.place().map_or(Vec3::ZERO, |p| p.position))
        }
    };
    let (p, frame) = (add(origin, off), w.controller.body(body)?.pose.frame.node);
    if parent == frame {
        Some(p)
    } else {
        replica::select::point_in(w.tree, parent, p, frame).ok()
    }
}

/// Whether run `fr`'s body stands on the point its walk step names (#9248): its entry's own, no approach to the thing.
fn on_named_point<G: Geometry, R>(w: &World<'_, G, R>, fr: &FormRun) -> bool {
    let Some(Step::WalkTo { point, at, on, .. }) = fr.runner.step() else {
        return false;
    };
    let stands = w.controller.body(fr.body).map(|b| b.pose.position);
    point.as_str() != form_runner::TO_THING
        && off_thing(w, fr, *on, *at)
            .zip(stands)
            .is_some_and(|(p, q)| crate::orders::apart(p, q) <= crate::orders::ARRIVED)
}

/// The seats a form done at `node` reserves in place of its whole thing (#4575), read from the form's entry as bound:
/// each `sit` or `lie` step's slot, and the standing slot a `reparent` of the actor hands it into, on the thing the
/// step names (E14) or `node`. A form reserves only those when taking them is all it does to the thing: every step a
/// walk, a seat taken or left, a wait, or, once the body is handed into a standing place, a move made where it stands
/// (no point, no thing: a dancer's turn on its spot, #5873), and every effect a link or unlink of the actor's own or a field of the thing
/// set to a value (a ride's `under_way`: riders who set it off together all set it so; a balloon's `ride` holds its
/// rider's place in the basket, never the basket), or (#10388) one taken from a count of the thing's and made into the actor's
/// own hand (a ticket with a place in a queue), with the timer that fills the count again unless one is pending, where the
/// form's own need keeps the count high enough ([`touch::Touch::keeps`]; without one nobody could be told). The count
/// is asked as the act is asked, as its walk ends and in the tick the effects land ([`Forms::still_needed`]), and moved in
/// that one entry: of two at the last one, one gets it and the other is told. Any other step or effect (a move or a hand at
/// the thing, a field added to, an amount, a take or put, a make elsewhere or removal, a timer that starts anew, an unlink of everyone's links) or a long
/// form's stages reserves the whole thing, as does a form that takes no seat: a carry takes it into a hand. Empty for
/// those.
fn slots_taken(
    node: Id,
    steps: &[Step],
    effects: &[form_runner::Effect],
    long: bool,
    touch: Option<&touch::Touch>,
) -> Vec<(Id, u64)> {
    use form_runner::Effect as E;
    // #5873: moves made where the body stands (no point, no thing), once it is handed into a standing place of the
    // thing, move nothing of the thing: a dancer's turn on its own spot holds that spot, so several dance at once.
    let placed = steps
        .iter()
        .position(|s| matches!(s, Step::Sit { stand: true, .. }));
    let only_seats = !long
        && steps.iter().enumerate().all(|(k, s)| {
            matches!(
                s,
                Step::WalkTo { .. } | Step::Sit { .. } | Step::Rise | Step::Wait(_)
            ) || matches!(s, Step::Move { at, on: None, .. } if form_runner::where_it_stands(at.as_ref()))
                && placed.is_some_and(|p| k > p)
        })
        && effects.iter().all(|e| match e {
            E::Add { field, by } => *by < 0 && touch.is_some_and(|t| t.keeps(*field)),
            _ => matches!(
                e,
                E::Link { next: None, .. }
                    | E::Unlink {
                        all: false,
                        to: None,
                        ..
                    }
                    | E::Set { .. }
                    | E::End { .. }
                    | E::Make {
                        into: form_runner::Place::Hand,
                        ..
                    }
                    | E::Timer { keep: true, .. }
            ),
        });
    let mut taken: Vec<(Id, u64)> = steps
        .iter()
        .filter_map(|s| match s {
            Step::Sit { slot, on, .. } => Some((on.unwrap_or(node), *slot)),
            _ => None,
        })
        .filter(|_| only_seats)
        .collect();
    taken.sort_unstable();
    taken.dedup();
    taken
}

/// The event an activity over tells each member (#6929), the one an activity ended without a member's leave tells
/// (`crate::activity::ENDED`): `{1: the thing, 2: why (the entry's words, by key), 3: the command each sends next,
/// 4: the role link types it ended}`. A body that links to one of those roles while a member told still holds one is
/// told too, as its link is written.
pub const OVER: &str = crate::activity::ENDED;
/// What each member of an activity that is over sends next: its own `leave` of the thing in field 1.
pub const LEAVE: &str = "souls:leave";

/// The entries that tell `members` of `thing`'s activity that it is over, `why` (#6929): one at each member's own
/// node, seen as that node is, in the order given; one at the thing when nobody holds a role, so the effect is still
/// written once. A member no longer in the tree is not told.
fn over(
    tree: &Tree,
    members: &[Id],
    thing: Id,
    why: &Name,
    roles: &[Name],
) -> Vec<(Id, replica::world_model::Audience, Option<Event>)> {
    let event = || Event {
        name: name(OVER),
        fields: BTreeMap::from([
            (1, thing.to_value()),
            (2, Value::Text(why.clone())),
            (3, Value::Text(name(LEAVE))),
            (
                4,
                Value::Array(roles.iter().cloned().map(Value::Text).collect()),
            ),
        ]),
        changes: Vec::new(),
        rest: Rest::new(),
    };
    let told: Vec<_> = members
        .iter()
        .filter_map(|m| {
            tree.handle(*m)
                .and_then(|h| tree.node(h))
                .map(|n| (*m, n.audience(), Some(event())))
        })
        .collect();
    if told.is_empty() {
        let audience = tree
            .handle(thing)
            .and_then(|h| tree.node(h))
            .map_or(replica::world_model::Audience::Everyone, |n| n.audience());
        return vec![(thing, audience, None)];
    }
    told
}

/// Whether a form with `steps` and `effects` only goes to its thing and stays there a while (a warm by a campfire, a
/// bridge's cross, a building's walk to a room): every step a walk or a wait, no effect and no long form's stages. It
/// moves, seats and changes nothing of the thing, so it reserves nothing there: several Souls warm at one fire at once,
/// and sit on its logs while others warm. Any move, seat, hand or change of the thing reserves as before.
fn only_there(steps: &[Step], effects: &[form_runner::Effect], long: bool) -> bool {
    !long
        && effects.is_empty()
        && steps
            .iter()
            .all(|s| matches!(s, Step::WalkTo { .. } | Step::Wait(_)))
}

/// Whether a form with `steps` and `effects` only hands on what its actor holds (#10932): every effect an offer, at least
/// one, every step a walk, a wait or a move, and no long form's stages. It changes nothing of the thing, so it reserves
/// nothing there: several hand on at one table at once, also while another works at it.
fn hands_on_only(steps: &[Step], effects: &[form_runner::Effect], long: bool) -> bool {
    !long
        && !effects.is_empty()
        && (effects.iter()).all(|e| matches!(e, form_runner::Effect::Offer { .. }))
        && (steps.iter())
            .all(|s| matches!(s, Step::WalkTo { .. } | Step::Wait(_) | Step::Move { .. }))
}

/// Whether a form with `steps` and `effects` only walks, waits and makes its moves at its thing (#11315: a push of a
/// swing, a game on one side of a net): no effect and no long form's stages. It changes nothing of the thing, so it holds
/// only where it is done ([`spots`]): others sit down there, use the thing and change it meanwhile. Two acts of others
/// wait for its end all the same: one that goes to a spot of its own, and one that spoils what it does there
/// ([`touch::Touch::rests_on`]: the thing taken away, the mat rolled up under who stretches on it). A form of walks and
/// waits alone holds not even its spots ([`only_there`]).
fn moves_there(steps: &[Step], effects: &[form_runner::Effect], long: bool) -> bool {
    !long
        && effects.is_empty()
        && steps
            .iter()
            .all(|s| matches!(s, Step::WalkTo { .. } | Step::Wait(_) | Step::Move { .. }))
}

/// Where at a thing an act is done (#11315): a point it walks to or reaches for, by its name, and where a walk to it
/// ends, in that thing's frame, for two names may stand for one place (a seat's, and its stand point's).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Spot {
    Named(Id, Name),
    At(Id, Vec3),
}

/// The spots of a form with `steps` done at `node`. A move made where the body stands has none, nor has the walk to a
/// thing that ends anywhere about it ([`form_runner::TO_THING`]).
fn spots(node: Id, steps: &[Step]) -> BTreeSet<Spot> {
    let mut out = BTreeSet::new();
    for s in steps {
        match s {
            Step::WalkTo { point, at, on, .. } if point.as_str() != form_runner::TO_THING => {
                let thing = on.unwrap_or(node);
                out.insert(Spot::Named(thing, point.clone()));
                out.insert(Spot::At(thing, *at));
            }
            Step::Move {
                at: Some(point),
                on,
                ..
            } if !form_runner::where_it_stands(Some(point)) => {
                out.insert(Spot::Named(on.unwrap_or(node), point.clone()));
            }
            _ => {}
        }
    }
    out
}

/// Whether a form with `steps` and `effects` is moves alone (#8301): every step a move, at least one, no effect and no
/// long form's stages. Done by a body in a place of its thing, it changes nothing of the thing and reserves none of it:
/// it holds nothing against another run, and is not refused by another run holding the thing whole (a pick-up). The
/// rule is general, for every thing and form: a diner's `dine` at its bowl, and the `steer` of a boat or bicycle made
/// from its seat. A body in no place of the thing, or a form with an effect, still reserves the thing as before.
fn moves_only(steps: &[Step], effects: &[form_runner::Effect], long: bool) -> bool {
    !long
        && effects.is_empty()
        && !steps.is_empty()
        && steps.iter().all(|s| matches!(s, Step::Move { .. }))
}

/// Whether a form with `steps` and `effects` only rises the actor out of its slot and changes only the actor's own
/// links (#5873 review: a dancer's leave, a DJ's stop): every step a rise, at least one, and every effect a link or an
/// unlink of the actor's own, or the actor left where it stands (`here`). It holds at most the slot the body is in,
/// never the whole thing. An unlink that passes the actor's link on (`to`, #6485: a leaver's turn) counts: it writes
/// one link of the thing's to another member, and holding the whole thing for it would let a leave wait on another run.
/// So does a removal of what the actor itself holds of a kind (#8219: a hand of cards laid down as its player leaves),
/// and the amount it gives back to the thing first (#8854).
fn rise_out_only(steps: &[Step], effects: &[form_runner::Effect], long: bool) -> bool {
    !long
        && !steps.is_empty()
        && steps.iter().all(|s| matches!(s, Step::Rise))
        && own_ends_only(effects)
}

/// Whether `effects` change only what is the actor's own at the thing: its links, where it stands, and what it holds,
/// given back to the thing or removed.
fn own_ends_only(effects: &[form_runner::Effect]) -> bool {
    use form_runner::Effect as E;
    effects.iter().all(|e| {
        matches!(
            e,
            E::Link { next: None, .. }
                | E::Unlink { all: false, .. }
                | E::Here
                | E::RemoveHeld { .. }
                | E::TransferHeld { .. }
        )
    })
}

/// A leave's rise that waits because every exit spot of its standing place is taken (#7472): the leave is taken at once
/// (its role and link effects written, #7973), the body stays standing in its place and steps out once a spot clears.
/// The wait is bounded: a way still shut [`WAY_OUT_WAIT`] after it began, as one a solid shuts never clears, ends the
/// leave `done` with this reason as its words, the body standing in its place, never held open to its intent's expiry.
pub const WAY_OUT_BLOCKED: &str = "way-out-blocked";
/// The longest a leave waits on a way out of its standing place (#7973), µs: a minute, long enough for bodies standing
/// at its exit spots to move off, short enough that a Soul whose way stays shut hears so and may ask again.
pub const WAY_OUT_WAIT: Micros = 60_000_000;
/// A sit waits: a body stands still in its way (#8853). The sit is held and asked again each tick, as one a body
/// crosses is; the body in the way is told once ([`Forms::in_way`]), the one who waits once, with this reason
/// ([`Forms::waits`]). At most [`WAY_WAIT`] from the first tick the way was found so taken, whatever that body does
/// next: then the sit is refused `place-way-taken`, as it was at once before.
pub const WAY_WAITS: &str = "place-way-waits";
/// The longest a sit waits on a body standing still in its way (#8853), µs: the bound a leave waits on its way out
/// ([`WAY_OUT_WAIT`]), the one bounded wait of an accepted act.
pub const WAY_WAIT: Micros = WAY_OUT_WAIT;
/// A sit waits at the platform for its cabin (#11813): the seat goes round with a ride and is not there yet, or has just
/// left. The sit is held, named once with when the cabin comes, and begins by itself then
/// ([`crate::slots::Slots::cabin_comes`], [`crate::slots::PLATFORM_WAIT`]).
pub const CABIN_WAITS: &str = "cabin-waits";
/// How long a body the crowd kept from its place stands before it walks on to it (#10315), µs. It walks on until it has
/// its place, and is no longer sent on [`WAY_WAIT`] after the first time it was kept from it: this bounds the ways
/// planned in that time.
const WALK_ON_AFTER: Micros = 1_000_000;

/// The still body that held a walk to a place short of it: who and where, the point the walk goes to, and how far from
/// it the walker was left, µm.
#[derive(Clone, Copy)]
struct HeldWay {
    by: Id,
    at: Vec3,
    to: Vec3,
    left: i64,
}

impl Crowded {
    fn new(until: Micros, from: Micros, told: bool) -> Self {
        Self {
            until,
            from,
            told,
            last: None,
            around: false,
            tried: false,
        }
    }

    /// Its walk was held once more, by `held`.
    fn note(&mut self, held: Option<HeldWay>) {
        self.around = !self.tried
            && self.last.zip(held).is_some_and(|(a, b)| {
                a.by == b.by
                    && a.at == b.at
                    && a.to == b.to
                    && a.left - b.left < crate::walk::stall::GAIN
            });
        self.tried |= self.around;
        self.last = held;
    }
}

/// A run the crowd keeps from the place it walks to (#10315): it is not sent on again after `until`, and its next way
/// is planned no sooner than `from`.
struct Crowded {
    until: Micros,
    from: Micros,
    /// What held its last walk; whether the next goes round that, and whether one did: once a run.
    last: Option<HeldWay>,
    around: bool,
    tried: bool,
    /// Its Soul has heard that it is kept from its place.
    told: bool,
}

/// `until` as whole seconds from `now`, rounded up.
fn secs_to(until: Micros, now: Micros) -> i64 {
    (until.saturating_sub(now).max(0) + 999_999) / 1_000_000
}

/// What another Soul is told of one the crowd keeps from its place, on its way till `until` at least (#10315), and what
/// it can do next: `or`, words that end in "or ", or ask again. Past `until` its last walk or its wait at the place may
/// still go on.
fn kept_from(until: Micros, now: Micros, or: &str) -> String {
    let (what, when) = match secs_to(until, now) {
        0 => ("its last try is under way".to_owned(), "in a minute"),
        s => (format!("no new way to it is begun after {s} s"), "then"),
    };
    format!("kept from it by others in the way: {what}; next: {or}ask again {when}")
}

/// A sit's refusal at the end of its wait for its way (#10423): `r`, `place-way-taken` whoever is in the way by then, one
/// who crosses it too ([`crate::slots::WAY_CROSSING`], whose words say no next step).
pub fn way_waited(r: Refusal) -> Refusal {
    let detail = match r.name == crate::slots::WAY_CROSSING {
        true => format!("{}; next: ask again once it has passed", r.detail),
        false => r.detail,
    };
    Refusal {
        name: "place-way-taken",
        detail,
    }
}

/// Whether `emits` say that the walk of `body` ended short of its goal, as near as the crowd let it ([`F_SHORT`]).
fn ended_short(emits: &[Emit], body: Id) -> bool {
    emits.iter().any(|e| {
        e.body == body
            && e.changes
                .iter()
                .any(|c| matches!(c, Change::Set { node, field: F_SHORT, .. } if *node == body))
    })
}

/// A sit began to wait on a body standing still in its way (#8853): what the host writes for that body's Soul.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InWay {
    /// The body that waits, and its intent.
    pub waiter: Id,
    pub intent: Id,
    /// The body standing still in its way.
    pub by: Id,
    /// The thing whose place is waited for, and when the wait ends at the latest.
    pub thing: Id,
    pub until: Micros,
    /// Whether the wait begins with this, or only the body in its way changed (the one who waits is told again).
    pub first: bool,
    /// Whether the body in the way is told now: the first time this wait names it. Each body once per wait.
    pub tell: bool,
    /// When this was found, world time µs.
    pub at: Micros,
    /// Where the waiter's line ends (#8941, [`crate::slots::Slots::way_to`]): the floor the place is reached from and
    /// the place's point in that floor's frame, µm. Its Soul steps off that line. None when the place is not known.
    pub to: Option<(Id, Vec3)>,
}
/// A round's legs (#7374) that the world's mover stopped (`skills::round`): its refusal names what is in the way.
pub const ROUND_BLOCKED: &str = "round-blocked";

/// A leave of a place asked by a body that holds no place of the thing (#7485): it has nothing to leave.
pub const NOT_IN_PLACE: &str = "not-in-place";

/// About how many seconds run `fr`'s body still walks, at its walk's own pace along a straight line; none where the
/// distance is not known (another floor) or it is there.
fn time_left<G, R: Reach>(w: &World<'_, G, R>, fr: &FormRun) -> Option<i64> {
    let Some(Step::WalkTo { on, .. }) = fr.runner.step() else {
        return None;
    };
    let d = w.reach.distance(
        fr.body,
        &replica::moves::Effector::Body,
        None,
        on.unwrap_or(fr.node),
        &name(form_runner::TO_THING),
    )?;
    let speed = fr.runner.limits().speed.max(1);
    (d > 0).then(|| (d.saturating_add(speed - 1) / speed).max(1))
}

/// Whether run `fr`, which takes a place of a thing or a role at it, has not got there yet (#9214): the seat it takes is
/// still ahead or being taken, or its walk is.
fn on_its_way(fr: &FormRun) -> bool {
    let ahead = fr.runner.ahead();
    match fr.slots_held.is_empty() {
        true => ahead.iter().any(|s| matches!(s, Step::WalkTo { .. })),
        false => ahead.iter().any(|s| matches!(s, Step::Sit { .. })),
    }
}

/// Whether a form with `steps` and `effects` only takes or gives up links of the actor's own, after a walk at most
/// (#9214: a band's player that stays where it is with its instrument): it uses nothing of the thing, so it holds the
/// thing shared, as a seat's form does, and two take such a role at once. A body seated elsewhere stands up before that
/// walk (a drummer at drums across the town), which is nothing of the thing's either. How many may hold a link is asked
/// as it is written, and before the walk while others are on theirs ([`Forms::last_place`]). Whoever takes such a role
/// may also be given something of a count of the thing's, made into its own hand (#12207: a glass off a tray), with the
/// count and its timer kept true as where a place is taken ([`slots_taken`], #10388).
fn own_links_only(
    steps: &[Step],
    effects: &[form_runner::Effect],
    long: bool,
    touch: Option<&touch::Touch>,
) -> bool {
    use form_runner::Effect as E;
    let walks = steps.iter().any(|s| matches!(s, Step::WalkTo { .. }));
    let links = effects.iter().any(|e| matches!(e, E::Link { .. }));
    !long
        && !effects.is_empty()
        && steps.iter().all(|s| match s {
            Step::WalkTo { .. } | Step::Wait(_) => true,
            Step::Rise => walks,
            _ => false,
        })
        && effects.iter().all(|e| match e {
            E::Add { field, by } => links && *by < 0 && touch.is_some_and(|t| t.keeps(*field)),
            E::Make {
                into: form_runner::Place::Hand,
                ..
            }
            | E::Timer { keep: true, .. } => links,
            _ => matches!(
                e,
                E::Link { next: None, .. }
                    | E::Unlink {
                        all: false,
                        to: None,
                        ..
                    }
            ),
        })
}

/// The world as an act's needs are decided on it: the tree, what this tick wrote not in it yet.
fn judged(tree: &Tree) -> amounts::View<'_> {
    amounts::View { tree, out: &[] }
}

/// Who but `body` is in each of `places` of `node` now, by slot (#9214): a body as the seats hold it, from when it begins
/// to lower itself until it has left, and a thing as `view` leaves it.
fn others_in<G: Geometry, R: Reach>(
    w: &World<'_, G, R>,
    view: &amounts::View<'_>,
    places: &BTreeSet<u64>,
    node: Id,
    body: Id,
) -> BTreeMap<u64, Vec<Id>> {
    let slots = w.places.as_ref().map(|p| &*p.slots);
    let in_it = |slot: u64| {
        let mut all = slots.map_or_else(Vec::new, |s| s.holders_in(node, slot));
        let things = view.holders(node, slot).into_iter();
        all.extend(things.filter(|n| w.controller.body(*n).is_none()));
        all.retain(|n| *n != body);
        all
    };
    places.iter().map(|slot| (*slot, in_it(*slot))).collect()
}

/// Whether `step` changes the body's posture (a seat taken or left, a ground posture): a run in one is let finish it.
fn posture(step: &Step) -> bool {
    matches!(step, Step::Sit { .. } | Step::Rise | Step::Settle { .. })
}

/// A thing an act's step offered (#10932): what `giver` holds, to the bodies `asked`, by the act `intent` of `soul`, as
/// long as both are in their roles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub intent: Id,
    pub soul: Id,
    pub giver: Id,
    pub thing: Id,
    pub asked: BTreeSet<Id>,
    pub within: Within,
}

/// Every form's run in progress, with the walks they started.
#[derive(Default)]
pub struct Forms {
    runs: BTreeMap<RunId, FormRun>,
    by_body: BTreeMap<Id, RunId>,
    by_timer: BTreeMap<Id, RunId>,
    by_intent: BTreeMap<Id, RunId>,
    walks: Vec<Run>,
    /// What the walks did to their bodies' marks since the caller last took them (#7273, [`Forms::take_marks`]).
    marks: Vec<WalkMarks>,
    planning: BTreeSet<RunId>,
    /// The host prepares maps off-clock before committing effects that move walk geometry.
    pub defer_solids: bool,
    committing: BTreeMap<RunId, Committing>,
    /// Whole effect groups for the host to commit with prepared maps. Run starts/ends stay in `out`.
    pub map_effects: Vec<(Id, Vec<Effect>)>,
    last: RunId,
    /// Runs that ended, in order; the caller drains it.
    pub ended: Vec<Ended>,
    /// Runs of acts that waited on a posture step (#4187), started since: the caller drains it and gives each its
    /// deadline and progress answer, as it does a run that starts when taken.
    pub late: Vec<RunId>,
    /// Effects written and not yet handed to the log, sequence 0: the log's writer numbers them, appends them and
    /// hands each back to [`Forms::logged`]. Until then they are not applied.
    pub out: Vec<Effect>,
    /// Keys written to [`Forms::out`] and not yet logged.
    pending: BTreeSet<(Id, u64)>,
    /// Those of them that move a count, with what they read, until they are written ([`recount`]).
    counts: BTreeMap<(Id, u64), recount::Counted>,
    /// Keys in the log, by intent, until the intent's expiry.
    applied: BTreeMap<Id, Kept>,
    expiring: BTreeSet<(Micros, Id)>,
    /// Reserved things, to the run that holds each.
    reserved: BTreeMap<Id, RunId>,
    /// Reserved seats, by thing and slot, to the runs that hold each (#4575): a slot of more than one place (E16) is
    /// reserved by as many runs as it has places.
    slot_runs: BTreeMap<(Id, u64), BTreeSet<RunId>>,
    /// Each seat run's own thing, to the seat runs done at it (#4575): held shared, so a whole-thing form, a removal
    /// and F4's in-use check see the run there, while another seat run is not kept from its own seat by it.
    sharing: BTreeMap<Id, BTreeSet<RunId>>,
    /// Things, to the runs that only walk and move there ([`moves_there`], #11315) and hold no more than their spots.
    movers: BTreeMap<Id, BTreeSet<RunId>>,
    /// Nodes a form reserves nothing at: kinds of ground (E21).
    shared: BTreeSet<Id>,
    /// The kinds' amount fields (F4).
    limits: amounts::Limits,
    /// Every kind's state fields, which a made thing's fields are read against (#4104).
    defs: amounts::Defs,
    /// The zone's header, for B4's transfer.
    header: Option<Header>,
    /// The crossings the walks asked for this tick (C17): the caller carries them (`crate::host::carry`) and clears
    /// the list.
    pub crossings: Vec<(Id, Driver, Id, i64)>,
    /// Bodies in a ground posture a `settle` took (C25), with the driver that holds it: a rise ends it, and so does
    /// any later claim on the body's legs (a walk), which stands it up.
    settled: BTreeMap<Id, Driver>,
    /// By body, a Soul's new act waiting for its run's posture step to end (#4187).
    waiting: BTreeMap<Id, Waiting>,
    /// The number of each kind's `posture` field, by the kind's full name: a seat a thing's form takes or leaves
    /// writes it on the body ([`Forms::seat_posture`]).
    postures: BTreeMap<String, u64>,
    /// The kinds as B4 reads what a held thing occupies, one hand or two (#5608): a move a form starts is given an
    /// empty hand ([`crate::slots::hands::free_hands`], [`Moves::start_with_empty`]).
    hand_rules: replica::tree::Rules,
    /// What each act's entry says of it ([`Forms::note`]), until its run opens.
    noted: BTreeMap<Id, Noted>,
    /// The host asks a walker's needs again as its walk ends ([`Forms::arrivals`], #9214).
    pub asks_arrivals: bool,
    /// Bodies whose walk ended at the place their act takes, for the host to answer ([`Forms::arrived`]).
    pub arrivals: Vec<Arrival>,
    /// Runs whose rise ended while the world still carries their body out of the seat (E11d, a climb out): each is
    /// woken by how its move ended once the body stands on the floor ([`Forms::tick`]).
    landing: BTreeMap<RunId, Name>,
    /// Whether the caller sees to the room a body stands with once its form's last walk got there (#9248): such a run is
    /// kept for [`Forms::take_rested`] until [`Forms::settle`] says. Off, each goes on in the tick its walk ends.
    pub apart: bool,
    /// Those runs since the caller last took them.
    rested: Vec<RunId>,
    /// The bodies whose run ended refused in the tick its walk got there, since the caller last took them.
    walk_ended: Vec<Id>,
    /// What the acts' steps offered since the caller last took them ([`Forms::take_offered`], #10932).
    offered: Vec<Offered>,
    /// Those stepped to a place with room ([`Settle::Stepping`]): each goes on once the world has carried its body there.
    settling: BTreeSet<RunId>,
    /// Runs whose sit a body moving across its way holds (P4e, `place-way-crossing`): node, slot, lie and stand, asked
    /// again each tick ([`Forms::tick`]) until it starts or is refused.
    seat_way: BTreeMap<RunId, (Id, u64, bool, bool)>,
    /// Runs whose rise a body moving across the stand point holds (P4e), or every exit spot of a standing place
    /// (#7472), asked again each tick.
    rise_way: BTreeSet<RunId>,
    /// Runs their Soul left (#8853): the rise such a run ends by gives its place up, whatever steps it had ahead.
    left: BTreeSet<RunId>,
    /// Runs whose sit waits on a body standing still in its way (#8853): when the wait ends, and the body last named.
    still_way: BTreeMap<RunId, (Micros, Id)>,
    /// Runs whose sit waits at the platform for its cabin (#11813): when it comes.
    cabins: BTreeMap<RunId, Micros>,
    /// The bodies each such wait has told: each is told once per wait, however often it is found in the way again.
    still_told: BTreeMap<RunId, BTreeSet<Id>>,
    /// Runs whose last walk the crowd ended short of its goal (#10315), until the step after it is taken or refused.
    ended_short: BTreeSet<RunId>,
    /// Runs the crowd keeps from the place they walk to (#10315, [`Forms::walks_on`]).
    crowded: BTreeMap<RunId, Crowded>,
    /// Each wait on a still body begun since the caller last took them (#8853), for the host to tell that body's Soul.
    pub in_way: Vec<InWay>,
    /// #8941: the body each sit refused at its wait's bound names (`place-way-taken`), for the host to say as "somebody"
    /// to one it is kept from ([`Forms::ended`] carries the words); taken with the ending.
    pub way_named: BTreeMap<RunId, Id>,
    /// Runs whose rise waits on a way out of a standing place (#7472), named once in [`Forms::waits`], each with when its
    /// wait ends (#7973, [`WAY_OUT_WAIT`]), the words it was named by, and whether its effects were written early.
    blocked: BTreeMap<RunId, (Micros, String, bool)>,
    /// Runs that began to wait on a way out (#7472) since the caller last took them, each with its reason: the caller
    /// writes it to the act's receipt and gives the act its new deadline, a tick after the wait's end ([`WAY_OUT_WAIT`]).
    pub waits: Vec<(RunId, Refusal)>,
    /// The slots each kind declares, by the full name its entry loads under: a slot argument on another thing names one of these
    /// (E14, [`other_slots`]).
    slots_of: BTreeMap<String, BTreeSet<u64>>,
    /// The world's stocked containers (#4837): a `create` of a stock's kind at one gives the made thing its carried
    /// fields ([`Forms::stocks`]).
    stocks: std::sync::Arc<Stocks>,
    /// Every kind's timed fields' defaults (#6371): a `create` sets each on the made thing at its tick
    /// ([`Forms::timed`]).
    timed: std::sync::Arc<crate::timed::Defaults>,
    /// While a run is woken by the world's refusal of its step ([`Forms::refused`]): the run, the refusal's name and
    /// its words and its step, which its end carries ([`Ended::why`]) when it ends by that name in the same wake.
    refusal: Option<(RunId, Name, String, Stated)>,
    /// Things whose activity a form said is over (#6929, [`OVER`]), as the log has it: why, the role link types it
    /// named, and the bodies told. A state change at the thing begins it anew ([`Forms::logged`]).
    over: BTreeMap<Id, Over>,
}

/// A hand boundary awaiting the host's atomic effect/map commit. Move endings can arrive while it waits.
struct Committing {
    /// Every existing node moved by this effect group, including arguments of a body-owned form.
    moved: BTreeSet<Id>,
    next: Next,
    wakes: Vec<Woke>,
}

/// An activity a form said is over (#6929), until a state change at its thing begins it anew.
#[derive(Clone, Debug, Default)]
struct Over {
    why: Option<Name>,
    roles: Vec<Name>,
    told: BTreeSet<Id>,
}

/// What an effect does with a thing it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    /// It is only moved: out of the hand, that lets go of it.
    Moved,
    /// Something is put into it.
    Into,
    /// It is removed, drawn from, or tied to.
    Used,
}

/// The things `effects` of an act at `node` use, whichever way the act names a thing, as its own or as an argument, each
/// with what is done with it. What a leave gives back of a kind the body holds (`TransferHeld`, `RemoveHeld`) names no
/// thing: it is only ever out of the actor's own hand.
fn used(effects: &[form_runner::Effect], node: Id) -> impl Iterator<Item = (Id, Use)> {
    use form_runner::{Effect, Of};
    let id = move |of: &Of| match of {
        Of::This => node,
        Of::Node(id) => *id,
    };
    let each = effects.iter().flat_map(move |e| match e {
        Effect::Transfer { from, into, .. } => {
            [Some((id(from), Use::Used)), Some((id(into), Use::Into))]
        }
        Effect::Remove { what } => [Some((id(what), Use::Used)), None],
        Effect::Tie { to, .. } => [Some((*to, Use::Used)), None],
        Effect::Take { what } => [Some((id(what), Use::Moved)), None],
        Effect::Put { what, on, .. } => [
            Some((id(what), Use::Moved)),
            Some((on.unwrap_or(node), Use::Into)),
        ],
        _ => [None, None],
    });
    each.flatten()
}

/// The first thing `effects` use ([`used`]) that is private to somebody else than the asker, and the words of whose it
/// is, for an act of `body` at `node`. Asked as the act starts and as its effects land; `own` is asked first: as they land
/// its own thing ([`may`] asks it at the start, before any other rule), but of one that lets go ([`lets_go`]), and as it
/// hands the body over the thing with the place too ([`Forms::sit_refused`]). What the body holds is its own
/// ([`replica::who_may::kept_from`]); a thing in its hand marked as another's it may put down or pass on, not use up. A
/// `leave` is not asked of what it gives back into the thing it leaves.
fn anothers(
    tree: &Tree,
    effects: &[form_runner::Effect],
    (node, body): (Id, Id),
    own: &[Id],
    leave: bool,
) -> Option<(Id, String)> {
    use replica::who_may::{in_hand, kept_from};
    let asker = soul_of(tree, body);
    (own.iter().map(|id| (*id, Use::Used)))
        .chain(used(effects, node))
        .filter(|(id, u)| !(*u == Use::Moved && in_hand(tree, *id, body)))
        .filter(|(id, u)| !(leave && *id == node && *u == Use::Into))
        .find_map(|(id, _)| Some((id, kept_from(tree, id, (asker, body))?)))
}

/// Whether form `form` of `entry`, the kind of `node`, lets go of `node`: it puts down or passes on what `body` holds, or
/// it is a leave ([`leaves`]). That is never refused for whose the thing or the place is. What else it uses is asked as of
/// any act ([`anothers`]).
pub fn lets_go(
    tree: &Tree,
    node: Id,
    body: Id,
    entry: &replica::rules::json::Value,
    form: &str,
) -> bool {
    use replica::rules::json::Value as J;
    if replica::who_may::in_hand(tree, node, body) {
        let f = entry.get("forms").and_then(|fs| fs.get(form));
        let effects = f.and_then(|f| f.get("effects")).and_then(J::arr);
        let moves = |e: &J| e.get("change").and_then(J::str) == Some("reparent");
        if effects.is_some_and(|all| !all.is_empty() && all.iter().all(moves)) {
            return true;
        }
    }
    leaves(tree, node, body, entry, form)
}

/// Whether form `form` of `entry`, the kind of `node`, is a leave ([`amounts::lets_go`]) of one who has a role there (`who`
/// asks which) or is in it.
pub fn leaves(
    tree: &Tree,
    node: Id,
    body: Id,
    entry: &replica::rules::json::Value,
    form: &str,
) -> bool {
    let f = entry.get("forms").and_then(|fs| fs.get(form));
    let role = f.and_then(|f| f.get("who")?.get("link")).is_some();
    // (a leave is given nothing: a form that takes an argument is none)
    let none = form_runner::Args::new();
    let bound = form_runner::bind_with(entry, form, &none)
        .and_then(|s| Ok((s, form_runner::bind_effects_args(entry, form, &none)?)));
    (role || within(tree, node, body))
        && bound.is_ok_and(|(steps, effects)| amounts::lets_go(entry, form, &steps, &effects))
}

/// Whether `body` is in `node`: in a place of it, or of something in it.
pub fn within(tree: &Tree, node: Id, body: Id) -> bool {
    let up = |n: &Id| tree.handle(*n).and_then(|h| tree.node(h)?.parent());
    let depth = replica::world_model::DEPTH_LIMIT as usize;
    (std::iter::successors(Some(body), up).skip(1).take(depth)).any(|n| n == node)
}

/// The refusal of an act that uses `thing`, whose marks say `words` ([`anothers`]). To an asker that may not see it by
/// then (`unseen`) nothing is said of it but that it is not there. A group's, the world's or nobody's has no one to ask.
fn anothers_refusal(tree: &Tree, (thing, words): (Id, String), unseen: bool) -> Refusal {
    if unseen {
        return Refusal {
            name: "thing-missing",
            detail: "the thing meant is no longer there; next: ask again".to_owned(),
        };
    }
    let owner = replica::who_may::ownership(tree, thing).and_then(|(owner, ..)| owner);
    let next = match owner {
        Some(replica::who_may::Owner::Soul(_)) => "ask its owner, or choose another",
        _ => "choose another",
    };
    Refusal {
        name: "object.private",
        detail: format!("who may: {}: {words}; next: {next}", show(thing)),
    }
}

/// The Soul whose body `body` is, or the body itself with none.
fn soul_of(tree: &Tree, body: Id) -> Id {
    (tree.links_at(body).iter())
        .find(|e| tree.ty(e).as_str() == BODY_OF)
        .map_or(body, |e| e.other)
}

/// Each slot argument on another thing (E14: a lecture's seat on a bench, a collage's patch on a board) is checked as
/// the form's own thing is, before anything starts: the form's entry takes that argument as a `slot` (`arg-type`
/// otherwise); the thing is no body (`slot-of-a-body`: a form never puts into, or seats in, another Soul); it is not
/// private to someone else (#3700's `object.private`, as a bare sit on it is refused); and its kind declares the slot
/// (`slot-unknown`), or the world holds it as a seat.
fn other_slots<G: Geometry, R: Reach>(
    w: &World<'_, G, R>,
    slots_of: &BTreeMap<String, BTreeSet<u64>>,
    body: Id,
    entry: &replica::rules::json::Value,
    form: &str,
    args: &form_runner::Args,
) -> Result<(), Refusal> {
    let refuse = |name, detail: String| Err(Refusal { name, detail });
    let takes = entry
        .get("forms")
        .and_then(|fs| fs.get(form))
        .and_then(|f| f.get("takes"));
    let asker = w
        .tree
        .links_at(body)
        .iter()
        .find(|e| w.tree.ty(e).as_str() == BODY_OF)
        .map_or(body, |e| e.other);
    for (key, arg) in args {
        let &form_runner::Arg::Slot(on, n) = arg else {
            continue;
        };
        let ty = takes
            .and_then(|t| t.get(key))
            .and_then(|t| t.get("type"))
            .and_then(replica::rules::json::Value::str);
        if ty != Some("slot") {
            return refuse(
                "arg-type",
                format!("{key}: the form takes no slot by this name"),
            );
        }
        let a_body = w.controller.body(on).is_some()
            || w.tree
                .links_at(on)
                .iter()
                .any(|e| w.tree.ty(e).as_str() == BODY_OF);
        if a_body {
            return refuse("slot-of-a-body", format!("{key}: {} is a body", show(on)));
        }
        if let Some(words) = replica::who_may::kept_from(w.tree, on, (asker, body)) {
            return refuse("object.private", format!("{key}: who may: {words}"));
        }
        let held = w
            .places
            .as_ref()
            .is_some_and(|p| p.slots.place_in(on, n).is_some());
        // #8745: by the kind it is, else the entry its map row borrows, each found as its amounts are: a world pins a kind
        // by another hash than its entry loads under, so the full name alone found none and refused every named place.
        let declares = |k: &str| amounts::of_kind(slots_of, k).is_some_and(|s| s.contains(&n));
        let declared = w
            .tree
            .handle(on)
            .and_then(|h| w.tree.node(h))
            .is_some_and(|t| {
                declares(t.kind().as_str())
                    || matches!(t.fields().get(&amounts::F_ENTRY),
                        Some(Value::Text(entry)) if declares(entry.as_str()))
            });
        if !held && !declared {
            return refuse("slot-unknown", format!("{key}: slot {n} of {}", show(on)));
        }
    }
    Ok(())
}

/// The state field a body's kind keeps its posture in (`stand`, `sit`, `lie`, ...), by name.
const POSTURE: &str = "posture";

/// The claim that holds a settled body's legs and its ground posture (C25, #3496): any later claim on its legs ends
/// it, and the body stands.
fn settled_shape() -> replica::bodies::SkillShape {
    use replica::bodies::{Class, SkillShape, Want};
    SkillShape {
        name: name("souls:settled"),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![Class::Locomotion],
    }
}

fn name(t: &str) -> Name {
    Name::new(t).unwrap_or_else(|| unreachable!("a refusal's name is a name"))
}

impl Forms {
    pub fn new() -> Forms {
        Forms::default()
    }

    /// Runs in progress.
    pub fn len(&self) -> usize {
        self.runs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Walks in progress, stepped each tick by [`Forms::tick`].
    pub fn walking(&self) -> usize {
        self.walks.len()
    }

    /// What the walks did to their bodies' marks since the last call, in order (#7273): the world sets them on the
    /// bodies as it sets a body's own walk's ([`crate::host::Runner::form_walk_marks`]).
    pub fn take_marks(&mut self) -> Vec<WalkMarks> {
        std::mem::take(&mut self.marks)
    }

    /// Lets go of `body`'s walk, if one runs: it is over, and its marks with it.
    fn drop_walk(walks: &mut Vec<Run>, marks: &mut Vec<WalkMarks>, body: Id) {
        let before = walks.len();
        walks.retain(|r| r.body != body);
        if walks.len() != before {
            marks.push(WalkMarks::Over(body));
        }
    }

    /// When run `run` is due to have ended, world time (C20): its start plus its steps' [`span`]. `None` once it
    /// ended.
    pub fn due(&self, run: RunId) -> Option<Micros> {
        self.runs.get(&run).map(|r| r.due)
    }

    /// The keys of a log, read back after a restart at `now`: every entry, in order, as [`Forms::logged`] reads it. No
    /// run is remade; a resent intent whose effects are here gets its first receipt. Every run the log shows started
    /// and not ended is ended `restart` now, in the order it started: its ending entry, which frees its thing, is in
    /// [`Forms::out`], and its end in [`Forms::ended`]. `gone` says whether the world, as the log leaves it, has a thing
    /// no more: a run on such a thing is ended at its body, with no link to take down (#9680), as [`Forms::finish`]
    /// ends it. Else the world refuses the ending, and each restart writes it again. With its body gone too, nothing is
    /// written.
    pub fn recover<'a>(
        log: impl IntoIterator<Item = &'a Effect>,
        now: Micros,
        gone: &dyn Fn(Id) -> bool,
    ) -> Forms {
        let mut f = Forms::new();
        let mut open: BTreeMap<RunId, Open> = BTreeMap::new();
        for e in log {
            f.logged(e);
            for c in e.changes() {
                if let Change::Remove { node } = c.change {
                    for o in open
                        .values_mut()
                        .filter(|o| o.body == node || o.node == node)
                    {
                        o.link = None;
                    }
                }
            }
            for ev in e.events.iter().flatten() {
                let Some(Value::Uint(run)) = ev.fields.get(&1) else {
                    continue;
                };
                match ev.name.as_str() {
                    STARTED => {
                        let (Some(Ok(body)), Cause::Intent(intent)) =
                            (ev.fields.get(&2).map(read_id), e.envelope.cause)
                        else {
                            continue;
                        };
                        let link = e.changes().iter().find_map(|c| match c.change {
                            Change::Link { link, .. } => Some(link),
                            _ => None,
                        });
                        f.last = f.last.max(*run);
                        open.insert(
                            *run,
                            Open {
                                run: *run,
                                body,
                                node: e.envelope.node,
                                intent,
                                actor: e.envelope.actor,
                                link,
                            },
                        );
                    }
                    ENDED => {
                        open.remove(run);
                    }
                    _ => {}
                }
            }
        }
        for mut o in open.into_values() {
            if gone(o.node) {
                (o.node, o.link) = (o.body, None);
            }
            // Its body gone too, no node is left to write the ending at: the world would refuse it at each restart.
            if !gone(o.node) {
                f.write_end(&o, now, name("restart"));
            }
            f.ended.push(Ended {
                run: o.run,
                body: o.body,
                at: now,
                how: name("restart"),
                why: None,
                next: None,
                said: None,
            });
        }
        f
    }

    /// Whether intent `intent` is one the forms hold: its run in progress, or its effects applied.
    pub fn known(&self, intent: Id) -> bool {
        self.by_intent.contains_key(&intent) || self.applied.contains_key(&intent)
    }

    /// Marks `node` as ground: a form done there reserves nothing (E21).
    pub fn shared(&mut self, node: Id) {
        self.shared.insert(node);
    }

    /// The body whose run holds thing `thing`, if one does: the whole thing, else shared as a seat run's own thing,
    /// else one of its seats (#4575), else the spots it moves at (#11315).
    pub fn holder(&self, thing: Id) -> Option<Id> {
        let run = self
            .reserved
            .get(&thing)
            .or_else(|| self.pending_holder(thing))
            .or_else(|| self.sharing.get(&thing).and_then(|runs| runs.first()))
            .or_else(|| {
                self.slot_runs
                    .range((thing, 0)..=(thing, u64::MAX))
                    .find_map(|(_, runs)| runs.first())
            })
            .or_else(|| self.movers.get(&thing).and_then(|runs| runs.first()))?;
        self.runs.get(run).map(|fr| fr.body)
    }

    /// A map boundary reserves every moved argument, even when the form belongs to the body itself.
    fn pending_holder(&self, thing: Id) -> Option<&RunId> {
        self.committing
            .iter()
            .find_map(|(run, held)| held.moved.contains(&thing).then_some(run))
    }

    /// The bodies whose runs hold the seat of `thing` in `slot` (#4575), by run.
    pub fn seat_holders(&self, thing: Id, slot: u64) -> Vec<Id> {
        self.slot_runs
            .get(&(thing, slot))
            .into_iter()
            .flatten()
            .filter_map(|r| self.runs.get(r).map(|fr| fr.body))
            .collect()
    }

    /// Until when a new way is begun for `body`, which the crowd keeps from the place it walks to (#10315); none for any
    /// other.
    fn kept(&self, body: Id) -> Option<Micros> {
        let run = self.by_body.get(&body)?;
        self.crowded.get(run).map(|c| c.until)
    }

    /// The still body that held `body` off its place twice in a row with nothing gained between, and where it stands:
    /// its next walk, being planned, goes round it where there is a way.
    pub fn walk_around(&self, body: Id) -> Option<(Id, Vec3)> {
        let run = self.by_body.get(&body)?;
        let c = self.crowded.get(run)?;
        let last = c.last?;
        (c.around && self.planning.contains(run)).then_some((last.by, last.at))
    }

    /// The bodies on their way to a place of `thing` their runs hold (#10182): the walk or the sitting down is ahead.
    pub fn comers(&self, thing: Id) -> impl Iterator<Item = Id> + '_ {
        self.slot_runs
            .range((thing, 0)..=(thing, u64::MAX))
            .flat_map(|(_, runs)| runs)
            .filter_map(|r| self.runs.get(r))
            .filter(|fr| on_its_way(fr))
            .map(|fr| fr.body)
    }

    /// The first of them.
    pub fn coming(&self, thing: Id) -> Option<Id> {
        self.comers(thing).next()
    }

    /// Whether every place of the seat of `thing` in `slot` is held or reserved by someone other than `body`: a body
    /// in it, or another run on its way to it (#4575). A pick of a free seat skips such a seat.
    pub fn seat_taken(&self, slots: &Slots, thing: Id, slot: u64, body: Id) -> bool {
        let most = slots
            .place_in(thing, slot)
            .map_or(1, |p| usize::try_from(p.most()).unwrap_or(usize::MAX));
        let mut taken: BTreeSet<Id> = slots.holders_in(thing, slot).into_iter().collect();
        taken.extend(self.seat_holders(thing, slot));
        taken.remove(&body);
        taken.len() >= most
    }

    /// The run of a body other than `body` that keeps an act at `thing` waiting, if one does: it holds a seat of
    /// `thing`, or `thing` is the run's own (shared, E14's lecture whose `attend` seats on a bench). One still on its
    /// way to its place keeps only an act that could make its walk end wrong (#9214, [`touch`]); `act` is what the act
    /// asked changes, none when that is not known. A run already in its place comes first, then one on its way (`true`).
    /// One the crowd keeps from its place (#10315) keeps that place, and no act but one that takes it, or the thing it is
    /// a place of: what its own act needs is asked again as it gets there, so one stuck guest never stops the party.
    fn other_seat_run(
        &self,
        thing: Id,
        body: Id,
        act: Option<&touch::Touch>,
        full: &BTreeSet<Name>,
    ) -> Option<(&FormRun, bool)> {
        let runs = || {
            self.slot_runs
                .range((thing, 0)..=(thing, u64::MAX))
                .flat_map(|(_, runs)| runs)
                .chain(self.sharing.get(&thing).into_iter().flatten())
                .filter_map(|r| self.runs.get(r))
                .filter(|fr| fr.body != body)
        };
        let spoilt = |fr: &&FormRun| match (act, &fr.noted.touch) {
            (Some(act), Some(walker)) if self.kept(fr.body).is_some() => {
                act.takes_from(thing, walker, fr.node, &fr.slots_held, full)
            }
            (Some(act), Some(walker)) => act.spoils(thing, walker, fr.node, &fr.slots_held, full),
            _ => true,
        };
        runs()
            .find(|fr| !on_its_way(fr))
            .map(|fr| (fr, false))
            .or_else(|| {
                // (of several kept from their places, the one that tries longest: the thing itself is free after it)
                let longest = |fr: &&FormRun| std::cmp::Reverse(self.kept(fr.body));
                Some((runs().filter(spoilt).min_by_key(longest)?, true))
            })
    }

    /// The links `act` of `body` at `thing` adds its actor to that have no room for it (#9214): those who hold one as
    /// `view` leaves it, those whose own act there adds one and is let in and not done yet (walking, or waiting for its
    /// body to stand), and this one are more than the entry's `most`. Each is counted once.
    fn full(
        &self,
        view: &amounts::View<'_>,
        thing: Id,
        (body, actor): (Id, Actor),
        act: Option<&touch::Touch>,
    ) -> BTreeSet<Name> {
        let end = |soul: bool, body: Id, actor: Actor| match actor {
            Actor::Soul(s) if soul => s,
            _ => body,
        };
        let let_in = || {
            let runs = self.sharing.get(&thing).into_iter().flatten();
            let runs = runs.chain(self.reserved.get(&thing));
            let runs = runs.filter_map(|r| self.runs.get(r));
            let runs = runs.map(|fr| (fr.body, fr.intent.actor, &fr.noted.touch));
            let waits = self.waiting.iter().filter(|(_, w)| w.node == thing);
            runs.chain(waits.map(|(b, w)| (*b, w.intent.actor, &w.noted.touch)))
        };
        let adds = act.into_iter().flat_map(|t| t.adds());
        adds.filter(|&(ty, &(soul, most))| {
            let Some(most) = most else { return false };
            let there = links::holders(view, thing, std::slice::from_ref(ty));
            let mut ends: BTreeSet<Id> = there.into_iter().collect();
            ends.extend(let_in().filter_map(|(b, a, touch)| {
                let (soul, _) = touch.as_ref()?.adds().get(ty)?;
                Some(end(*soul, b, a))
            }));
            ends.insert(end(soul, body, actor));
            ends.len() as u64 > most
        })
        .map(|(ty, _)| ty.clone())
        .collect()
    }

    /// The run of a body other than `body` on its way to `thing` to be added to one of the links `full` ([`Forms::full`]):
    /// the one an act that only adds its own actor there is refused for before it walks.
    fn last_place(&self, thing: Id, body: Id, full: &BTreeSet<Name>) -> Option<&FormRun> {
        let runs = self.sharing.get(&thing).into_iter().flatten();
        runs.filter_map(|r| self.runs.get(r))
            .filter(|fr| {
                let touch = fr.noted.touch.as_ref();
                fr.body != body
                    && on_its_way(fr)
                    && touch.is_some_and(|t| t.adds().keys().any(|ty| full.contains(ty)))
            })
            // (of several kept from it, the first to give up: then there is room)
            .min_by_key(|fr| self.kept(fr.body).unwrap_or(Micros::MAX))
    }

    /// The body other than `body` that only moves at `thing` ([`moves_there`], #11315) and keeps an act waiting, if one
    /// does: the act goes to one of its spots, `goes_to` (`true`), or `spoils` what it does there.
    fn mover_there(
        &self,
        thing: Id,
        body: Id,
        goes_to: &BTreeSet<Spot>,
        spoils: &dyn Fn(&touch::Touch) -> bool,
    ) -> Option<(Id, bool)> {
        let others: Vec<&FormRun> = (self.movers.get(&thing)?.iter())
            .filter_map(|r| self.runs.get(r))
            .filter(|fr| fr.body != body)
            .collect();
        let same = others.iter().find(|fr| !fr.spots.is_disjoint(goes_to));
        let spoilt = |fr: &&&FormRun| {
            let rests_on = fr.noted.touch.as_ref().map(touch::Touch::rests_on);
            spoils(&rests_on.unwrap_or_default())
        };
        same.map(|fr| (fr.body, true))
            .or_else(|| others.iter().find(spoilt).map(|fr| (fr.body, false)))
    }

    /// Of `bodies`, the one kept from its place (#10315) that gives up first, and when.
    fn first_to_give_up(&self, bodies: &BTreeSet<Id>) -> Option<(Id, Micros)> {
        let kept = |b: &Id| self.kept(*b).map(|until| (*b, until));
        bodies
            .iter()
            .filter_map(kept)
            .min_by_key(|(_, until)| *until)
    }

    /// Frees run `run`'s reservations: its whole thing's, its own thing's shared hold, its spots' and its seats'.
    fn unreserve(&mut self, run: RunId, held: Option<(Id, Id)>, taken: &[(Id, u64)]) {
        if let Some((thing, _)) = held
            && self.reserved.get(&thing) == Some(&run)
        {
            self.reserved.remove(&thing);
        }
        for runs_at in [&mut self.sharing, &mut self.movers] {
            if let Some((thing, _)) = held
                && let Some(runs) = runs_at.get_mut(&thing)
            {
                runs.remove(&run);
                if runs.is_empty() {
                    runs_at.remove(&thing);
                }
            }
        }
        for key in taken {
            if let Some(runs) = self.slot_runs.get_mut(key) {
                runs.remove(&run);
                if runs.is_empty() {
                    self.slot_runs.remove(key);
                }
            }
        }
    }

    /// Current form identity for off-clock questions: intent, stage and step (the step past the last while a run
    /// waits for the places of what it makes, #6520).
    pub fn planning_context(&self) -> BTreeMap<Id, (Id, usize, usize)> {
        self.runs
            .values()
            .filter_map(|fr| {
                Some((
                    fr.body,
                    (
                        fr.intent.id,
                        fr.long.as_ref().map_or(0, |l| l.at),
                        fr.runner.at().or(fr.runner.placing())?,
                    ),
                ))
            })
            .collect()
    }

    /// Each body's run whose step in progress is a walk to a named point (C34, #3599): the step's number, the node the
    /// point is the node's own (the run's, or a thing argument's) and the point's name, so the world can resolve a
    /// building's named area onto its own room and floor before the walk is planned.
    pub fn walks(&self) -> BTreeMap<Id, (usize, Id, Name)> {
        self.runs
            .values()
            .filter_map(|fr| match fr.runner.step()? {
                Step::WalkTo { point, on, .. } => Some((
                    fr.body,
                    (fr.runner.at()?, on.unwrap_or(fr.node), point.clone()),
                )),
                _ => None,
            })
            .collect()
    }

    /// The bodies whose step in progress is a walk that is to be there, not to act from there: no `move`, `sit` or
    /// `lie` comes next. The world may end such a walk to an area anywhere within reach of the area's circle.
    pub fn goal_walks(&self) -> BTreeSet<Id> {
        self.runs
            .values()
            .filter(|fr| {
                matches!(fr.runner.step(), Some(Step::WalkTo { .. }))
                    && !matches!(
                        fr.runner.next_step(),
                        Some(Step::Move { .. } | Step::Sit { .. })
                    )
            })
            .map(|fr| fr.body)
            .collect()
    }

    /// The bodies that go out at the far end of a way they cross ([`either_way`], #11970): the last walk of the act.
    pub fn walks_over(&self) -> BTreeSet<Id> {
        let over = |fr: &&FormRun| {
            fr.noted.either_way
                && matches!(fr.runner.step(), Some(Step::WalkTo { .. }))
                && fr.runner.next_step().is_none()
        };
        self.runs.values().filter(over).map(|fr| fr.body).collect()
    }

    /// Each body whose step in progress is a walk right before a `move`: the move's name, the thing it is made at and
    /// the point of it, if it names one, so the world can end the walk within that move's own reach of the thing
    /// (#4072: a `touch` on a long bench).
    pub fn walk_moves(&self) -> BTreeMap<Id, (Name, Id, Option<Name>)> {
        self.runs
            .values()
            .filter_map(|fr| match (fr.runner.step()?, fr.runner.next_step()?) {
                (Step::WalkTo { .. }, Step::Move { name, at, on, .. }) => {
                    Some((fr.body, (name.clone(), on.unwrap_or(fr.node), at.clone())))
                }
                _ => None,
            })
            .collect()
    }

    /// #8300: each body whose run's step in progress is an approach walk, with the run's thing and the fields its
    /// effects set ([`sets_of`]), so the world aims that walk clear of what a part of the thing would sweep.
    pub fn approach_sets(&self) -> BTreeMap<Id, (Id, Vec<(u64, replica::encode::Value)>)> {
        self.runs
            .values()
            .filter(|fr| matches!(fr.runner.step(), Some(Step::WalkTo { approach: true, .. })))
            .map(|fr| (fr.body, (fr.node, sets_of(&fr.effects))))
            .filter(|(_, (_, sets))| !sets.is_empty())
            .collect()
    }

    /// The bodies whose run's step in progress is an approach walk, the walk the binding adds before a form's first
    /// move at a point (#3688), so the world can aim it at clear ground on the body's side of that point.
    pub fn approaches(&self) -> std::collections::BTreeSet<Id> {
        self.runs
            .values()
            .filter(|fr| matches!(fr.runner.step(), Some(Step::WalkTo { approach: true, .. })))
            .map(|fr| fr.body)
            .collect()
    }

    /// Each body's run whose step in progress is a walk to its node's own point right before a `sit` or `lie` into a
    /// slot of that node, or a walk to another thing right before a `sit` or `lie` into that thing's slot (E14): the
    /// step's number, the seat's thing, the slot and whether the body is handed into it standing (a standing slot,
    /// C33). The world aims that walk at the seat's own stand point, as its places hold it (moved clear when the entry's
    /// point is blocked), not the entry's point; at a standing slot of several places, at the walker's own place
    /// (#5883).
    pub fn seat_walks(&self) -> BTreeMap<Id, (usize, Id, u64, bool)> {
        self.runs
            .values()
            .filter_map(|fr| match (fr.runner.step()?, fr.runner.next_step()?) {
                (
                    Step::WalkTo { on, .. },
                    Step::Sit {
                        slot,
                        on: place,
                        stand,
                        ..
                    },
                ) if on == place => Some((
                    fr.body,
                    (fr.runner.at()?, place.unwrap_or(fr.node), *slot, *stand),
                )),
                _ => None,
            })
            .collect()
    }

    /// Whether `body`'s run has a place still to take (#10315).
    pub fn to_a_place(&self, body: Id) -> bool {
        let run = self.by_body.get(&body).and_then(|r| self.runs.get(r));
        run.is_some_and(|fr| (fr.runner.ahead().iter()).any(|s| matches!(s, Step::Sit { .. })))
    }

    /// Whether `body` has a run open, or an act waiting for one (#4187).
    pub fn running(&self, body: Id) -> bool {
        self.by_body.contains_key(&body) || self.waiting.contains_key(&body)
    }

    /// Whether an act on `node` that is going on sets its field `field` when it is done (#11383).
    pub fn will_set(&self, node: Id, field: u64) -> bool {
        let sets = |r: &FormRun| sets_of(&r.effects).iter().any(|(k, _)| *k == field);
        self.runs.values().any(|r| r.node == node && sets(r))
    }

    /// The newest intent of `body`'s acts: its run in progress, and the one that waits for that run's posture to end.
    pub fn newest_intent(&self, body: Id) -> Option<Id> {
        let waits = self.waiting.get(&body).map(|w| w.intent.id);
        self.run_intent(body).max(waits)
    }

    /// The intent of `body`'s run in progress, if it has one (#6482: whether the run is still the one an intent
    /// started).
    pub fn run_intent(&self, body: Id) -> Option<Id> {
        let run = self.by_body.get(&body)?;
        self.runs.get(run).map(|fr| fr.intent.id)
    }

    /// Whether form `form` of `node`'s kind `entry` is for those its `who` link names (`who: {link: t}`), takes down
    /// the actor's own link of that type, and `body`'s own run in progress is on `node` and links it so: a swing
    /// walked to and not yet sat in, whose `get_off` is the swinger's. Who may lets that body through ([`Forms::may_or_linking`]): its new act ends the run as any new act
    /// does, so asking to get off on the way stops the swing instead of being refused while it goes on.
    pub fn linking(
        &self,
        body: Id,
        node: Id,
        entry: &replica::rules::json::Value,
        form: &str,
    ) -> bool {
        let f = entry.get("forms").and_then(|fs| fs.get(form));
        let (Some(Who::Link(t)), Some(kind)) = (
            f.and_then(Who::read),
            entry.get("kind").and_then(|k| k.str()),
        ) else {
            return false;
        };
        // Only a way off: a form that takes down the actor's own link of that type (get_off, get_up, leave). Any
        // other form of those the link names (a see-saw's push, a board's page) stays theirs alone.
        let unlinks = f
            .and_then(|f| f.get("effects"))
            .and_then(|e| e.arr())
            .is_some_and(|es| {
                es.iter().any(|e| {
                    e.get("change").and_then(|c| c.str()) == Some("unlink")
                        && e.get("link").and_then(|l| l.str()) == Some(t.as_str())
                        && e.get("from").and_then(|a| a.str()) == Some("actor")
                })
            });
        if !unlinks {
            return false;
        }
        let ty = audience::link_type(kind, &t);
        self.by_body
            .get(&body)
            .and_then(|run| self.runs.get(run))
            .is_some_and(|fr| {
                fr.node == node
                    && fr.effects.iter().any(|e| {
                        matches!(e, form_runner::Effect::Link { ty: l, next: None, .. } if l.as_str() == ty)
                    })
            })
    }

    /// [`may`], or yes for a body whose own run on `node` links it as the form's `who` asks ([`Forms::linking`]).
    #[allow(clippy::too_many_arguments)]
    pub fn may_or_linking(
        &self,
        tree: &Tree,
        audiences: &BTreeMap<Id, BTreeSet<Id>>,
        names: &dyn Fn(Id) -> Option<String>,
        body: Id,
        node: Id,
        entry: &replica::rules::json::Value,
        form: &str,
    ) -> Result<(), Refusal> {
        may(tree, audiences, names, body, node, entry, form).or_else(|r| {
            if r.name == "not-permitted" && self.linking(body, node, entry, form) {
                Ok(())
            } else {
                Err(r)
            }
        })
    }

    /// The run `body`'s form is on, if any: with [`Forms::at`], which walk of it is under way.
    pub fn run_of(&self, body: Id) -> Option<RunId> {
        self.by_body.get(&body).copied()
    }

    /// The number of the step in progress of `body`'s run.
    pub fn at(&self, body: Id) -> Option<usize> {
        let run = self.by_body.get(&body)?;
        self.runs.get(run)?.runner.at()
    }

    /// Whether `body`'s run is in its approach: walking, with only a rise or another walk before it (#8276).
    pub fn approaching(&self, body: Id) -> bool {
        self.by_body
            .get(&body)
            .and_then(|run| self.runs.get(run))
            .is_some_and(|fr| !fr.rounding && fr.runner.approaching())
    }

    /// The node `body`'s run in progress acts on, while a step of it is in progress ([`Forms::at`]).
    pub fn at_node(&self, body: Id) -> Option<Id> {
        let fr = self.runs.get(self.by_body.get(&body)?)?;
        fr.runner.at().map(|_| fr.node)
    }

    /// Whether `body`'s run is in a hand step (a `move`, `take`, `put` or `hand` step): one a walk of its own Soul does
    /// not end by its claim on the legs, so the world leaves it (intents rule 10, 0.134 I4).
    pub fn in_hand_move(&self, body: Id) -> bool {
        self.by_body
            .get(&body)
            .and_then(|run| self.runs.get(run))
            .and_then(|fr| fr.runner.step())
            .is_some_and(|s| matches!(s, Step::Move { .. } | Step::Hand))
    }

    /// Whether `body`'s run is in a repeated move (a dance for a while, or held until the Soul's next act).
    pub fn in_repeat(&self, body: Id) -> bool {
        self.by_body
            .get(&body)
            .and_then(|run| self.runs.get(run))
            .and_then(|fr| fr.runner.step())
            .is_some_and(|s| {
                matches!(
                    s,
                    Step::Move {
                        repeat: Some(_),
                        ..
                    }
                )
            })
    }

    /// Whether `run` is in a move that its act repeats for a while and that claims no leg.
    fn works_on<G: Geometry, R: Reach>(&self, w: &World<'_, G, R>, run: RunId) -> bool {
        use replica::bodies::{Class, Want};
        let Some(Step::Move {
            name,
            repeat: Some(_),
            ..
        }) = self.runs.get(&run).and_then(|fr| fr.runner.step())
        else {
            return false;
        };
        named(w.library, w.tree, name).is_some_and(|m| {
            !m.claims.iter().any(|c| {
                matches!(
                    c,
                    Want::All(Class::Locomotion) | Want::One(Class::Locomotion)
                )
            })
        })
    }

    /// The Soul on `body` leaves its run: taken at once (`form-not-running` when there is none), and the run ends
    /// `left` at the next stable moment (the runner's rule). When `intent` names the act waiting on that run (#4187),
    /// only the waiting act is left: it ends `left` now and never starts, and the run goes on.
    pub fn leave<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        body: Id,
        intent: Option<Id>,
        now: Micros,
    ) -> Result<(), Refusal> {
        if let Some(p) = self.waiting.get(&body)
            && Some(p.intent.id) == intent
        {
            let run = p.run;
            self.waiting.remove(&body);
            self.ended.push(Ended {
                run,
                body,
                at: now,
                how: name("left"),
                why: None,
                next: None,
                said: None,
            });
            return Ok(());
        }
        let Some(&run) = self.by_body.get(&body) else {
            return Err(Refusal {
                name: "form-not-running",
                detail: show(body),
            });
        };
        // A sit held while a body crosses its way (P4e) has no move to finish: it ends `left` now, never seated later.
        if self.seat_way.contains_key(&run)
            || self.rise_way.contains(&run)
            || self.committing.contains_key(&run)
        {
            self.finish(w, run, name("left"), now);
            return Ok(());
        }
        // A round (#7374) is safe to stop at any tick: the body stands where it is and lets go. So is a move the act
        // makes again and again for a while, when it takes no leg (work at a bench): no round of it is one to finish.
        if self.runs.get(&run).is_some_and(|fr| fr.rounding) || self.works_on(w, run) {
            self.finish(w, run, name("left"), now);
            return Ok(());
        }
        // A run that is left acts no more on its thing: a rise it is in, or ends by, gives the place up (#8853).
        self.left.insert(run);
        if let Some(p) = w.places.as_mut() {
            p.slots.rise_stays(body, false);
        }
        self.wake(w, run, Woke::Leave, now);
        Ok(())
    }

    /// The world ends the walk of `body`'s run as `how` (C21, #3484: a walk that stalled, `walk.blocked`): the walk
    /// stops and its driver is released now, and the run ends by the runner's own rule for a walk's ending, in this
    /// tick. Whether the body's run had a walk in progress.
    pub fn stall<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        body: Id,
        how: &str,
        now: Micros,
    ) -> bool {
        let Some(&run) = self.by_body.get(&body) else {
            return false;
        };
        // A round's legs (#7374) are its move's driver: the run ends by the stall's name, the move with it.
        if self.runs.get(&run).is_some_and(|fr| fr.rounding) {
            self.finish(w, run, name(how), now);
            return true;
        }
        let Some(d) = self.runs.get_mut(&run).and_then(|fr| fr.walk.take()) else {
            return false;
        };
        Self::drop_walk(&mut self.walks, &mut self.marks, body);
        let _ = w.controller.release(body, d);
        self.wake(w, run, Woke::Walked(Progress::Failed(name(how))), now);
        true
    }

    /// Node `node` was removed (its removal is logged, with every link that ends in it), or is about to be by the caller,
    /// in this tick and before what is written here (a Soul that leaves the world for good): a run on it as a body ends
    /// `body-gone`, wherever in it the body is, and an act of its that waits never begins; a run that reserves it ends
    /// `thing-gone`. The removal takes the reservation with it, so the ending entry has no unlink. A Soul's leave of its
    /// act ([`Forms::leave`]) waits for the step it is in to end, with its thing and its seat held till then, and that
    /// ending's unlink is refused once the body and its links are gone.
    ///
    /// Returned: what the ending of a run on `node` as a body writes, for the caller to write before it removes the
    /// node, with its own part of the leave; before it, in their order, the beginnings and endings of runs
    /// on `node` that still wait in [`Forms::out`] (an act stopped in this tick, and one that then began). Those of
    /// others' runs are there, as ever.
    pub fn gone<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        node: Id,
        now: Micros,
    ) -> Vec<Effect> {
        let of = Some(node.to_value());
        let (mut its, others): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.out).into_iter().partition(|e| {
                let mut told = e.events.iter().flatten();
                told.any(|ev| {
                    [STARTED, ENDED].contains(&ev.name.as_str()) && ev.fields.get(&2) == of.as_ref()
                })
            });
        self.out = others;
        if let Some(p) = self.waiting.remove(&node) {
            self.ended.push(Ended {
                run: p.run,
                body: node,
                at: now,
                how: name("body-gone"),
                why: None,
                next: None,
                said: None,
            });
        }
        // A run that holds a seat of the thing, or holds it shared as its own (#4575), or moves at it (#11315), ends with
        // it, as one that holds the whole thing does.
        let seated: BTreeSet<RunId> = self
            .slot_runs
            .range((node, 0)..=(node, u64::MAX))
            .flat_map(|(_, runs)| runs.iter().copied())
            .chain(self.sharing.get(&node).into_iter().flatten().copied())
            .chain(self.movers.get(&node).into_iter().flatten().copied())
            .collect();
        let runs = [
            self.by_body.get(&node).map(|r| (*r, "body-gone")),
            self.reserved.get(&node).map(|r| (*r, "thing-gone")),
        ]
        .into_iter()
        .flatten()
        .chain(seated.into_iter().map(|r| (r, "thing-gone")));
        for (run, how) in runs.collect::<Vec<_>>() {
            if let Some(fr) = self.runs.get_mut(&run) {
                // The thing is gone, so the body writes the ending; a seat of another thing (E14) gone leaves the
                // form's own thing and its link standing, so that ending unlinks it as any other does.
                if how == "thing-gone" && fr.node == node {
                    fr.node = fr.body;
                }
                if how == "body-gone" || fr.node == fr.body {
                    let held = fr.held.take();
                    let taken = std::mem::take(&mut fr.slots_held);
                    self.unreserve(run, held, &taken);
                }
            }
            let written = self.out.len();
            self.finish(w, run, name(how), now);
            if how == "body-gone" {
                its.extend(self.out.split_off(written));
            }
        }
        its
    }

    /// Writes the entry that ends run `o`: its reservation removed (when its link still stands) and its ending named,
    /// in the `souls` namespace when it has none (an entry's text is a namespaced name, or the entry is not read).
    fn write_end(&mut self, o: &Open, at: Micros, how: Name) {
        let how = match how.as_str().contains(':') {
            true => how,
            false => name(&format!("souls:{}", how.as_str())),
        };
        let changes = o
            .link
            .map(|link| ChangeRec {
                change: Change::Unlink { link },
                rest: Rest::new(),
            })
            .into_iter()
            .collect();
        let fields = BTreeMap::from([
            (1, Value::Uint(o.run)),
            (2, o.body.to_value()),
            (3, Value::Bytes(how.as_str().as_bytes().to_vec())),
        ]);
        self.out.push(entry(o, at, changes, name(ENDED), fields));
    }

    /// The log holds entry `e` (numbered): a form's effect is applied from now on, and its sequence is its receipt.
    /// Any other entry changes nothing here.
    pub fn logged(&mut self, e: &Effect) {
        self.over_logged(e);
        let Some(((id, n), digest, expiry)) = key_of(e) else {
            return;
        };
        self.pending.remove(&(id, n));
        let kept = self.applied.entry(id).or_insert_with(|| Kept {
            digest,
            expiry,
            entries: BTreeMap::new(),
        });
        kept.entries.entry(n).or_insert(e.envelope.sequence);
        self.expiring.insert((expiry, id));
    }

    /// #6929: what the log says of activities over, entry by entry, so a restart reads the same: a state change at a
    /// thing begins its activity anew (the stop's own `set` comes before its telling), and each [`OVER`] marks its
    /// thing over, with the roles it names and the body it was told at.
    fn over_logged(&mut self, e: &Effect) {
        for c in e.changes() {
            if let Change::Set { node, .. } | Change::Rows { node, .. } = c.change {
                self.over.remove(&node);
            }
        }
        for ev in e
            .events
            .iter()
            .flatten()
            .filter(|ev| ev.name.as_str() == OVER)
        {
            let (Some(Ok(thing)), Some(Value::Text(why))) =
                (ev.fields.get(&1).map(read_id), ev.fields.get(&2))
            else {
                continue;
            };
            let roles: Vec<Name> = match ev.fields.get(&4) {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|v| match v {
                        Value::Text(t) => Some(t.clone()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let o = self.over.entry(thing).or_default();
            o.why = Some(why.clone());
            o.roles = roles;
            if e.envelope.node != thing {
                o.told.insert(e.envelope.node);
            }
        }
    }

    /// #6929: why `body`'s new role link of type `ty` at `thing` joins an activity already over, if it does: the thing's
    /// activity is over, `ty` is one of its roles, `body` was not told, and a member told it was over still holds a
    /// role there (once every told member has left, a new link begins a new activity and is told nothing).
    fn joins_over(&self, tree: &Tree, thing: Id, body: Id, ty: &Name) -> Option<Name> {
        let o = self.over.get(&thing)?;
        let told_now = |b: Id| {
            self.out.iter().any(|x| {
                x.envelope.node == b
                    && x.events.iter().flatten().any(|ev| {
                        ev.name.as_str() == OVER && ev.fields.get(&1) == Some(&thing.to_value())
                    })
            })
        };
        if !o.roles.contains(ty) || o.told.contains(&body) || told_now(body) {
            return None;
        }
        let view = amounts::View {
            tree,
            out: &self.out,
        };
        links::holders(&view, thing, &o.roles)
            .iter()
            .any(|h| o.told.contains(h) || told_now(*h))
            .then(|| o.why.clone())
            .flatten()
    }

    /// Forgets the keys of intents whose expiry passed before `now`; a resend of one is refused `intent-expired`.
    pub fn forget(&mut self, now: Micros) {
        while let Some(&(at, id)) = self.expiring.first()
            && at < now
        {
            self.expiring.pop_first();
            if self.applied.get(&id).is_some_and(|k| k.expiry == at) {
                self.applied.remove(&id);
            }
        }
    }

    /// Keeps what the asker of run `run` named, its own thing among it, as the run starts, whichever way it was started:
    /// asked again as each later walk, move and sit of it begins, as a sit hands the body over and as its effects land
    /// ([`Reach::out_of_sight`], #3915). What the world picked for the act is not among it. An act that waits for its
    /// body to sit down or stand up keeps it too, and is asked as it starts.
    pub fn named(&mut self, run: RunId, named: BTreeSet<Id>) {
        let noted = match self.runs.get_mut(&run) {
            Some(fr) => Some(&mut fr.noted),
            None => (self.waiting.values_mut())
                .find(|p| p.run == run)
                .map(|p| &mut p.noted),
        };
        if let Some(noted) = noted {
            noted.named = named;
        }
    }

    /// Why run `run` may not go on: something its asker named is gone, or out of the asker's sight, since. Never of a
    /// leave, which is always taken, nor of a long form, whose earlier stages may have put it there.
    fn lost_sight<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        run: RunId,
    ) -> Option<Refusal> {
        let fr = self.runs.get(&run)?;
        self.lost_to(w, fr.body, &fr.noted, fr.long.is_some())
    }

    /// The refusal of an act of `body` that uses `theirs` ([`anothers`]), as the asker may see that thing now.
    fn theirs<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        body: Id,
        theirs: (Id, String),
    ) -> Refusal {
        let it = BTreeSet::from([theirs.0]);
        let unseen = w.reach.out_of_sight(&self.out, body, &it).is_some();
        anothers_refusal(w.tree, theirs, unseen)
    }

    /// [`Forms::lost_sight`] of an act of `body` by what is `noted` of it, begun or not; `long`: a long form's.
    fn lost_to<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        body: Id,
        noted: &Noted,
        long: bool,
    ) -> Option<Refusal> {
        let leaves = noted.leave || noted.touch.as_ref().is_some_and(touch::Touch::gives_up);
        if noted.named.is_empty() || leaves || long {
            return None;
        }
        w.reach.out_of_sight(&self.out, body, &noted.named)
    }

    /// The answer to `arrival` (#9214): the body takes its place now, or its run ends by `still`'s refusal with nothing
    /// of the act done, the body standing where it walked to.
    pub fn arrived<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        arrival: Arrival,
        still: Result<(), Told>,
        now: Micros,
    ) {
        if !self.runs.contains_key(&arrival.run) {
            return;
        }
        let (node, slot, lie, stand) = arrival.sit;
        let sit = Next::Sit {
            node,
            slot,
            lie,
            stand,
        };
        match still {
            Ok(()) => {
                if let Some(fr) = self.runs.get_mut(&arrival.run)
                    && let Some(t) = &fr.noted.touch
                {
                    fr.noted.seen = t.seen(&judged(w.tree), fr.node);
                }
                self.handle(w, arrival.run, sit, now);
            }
            Err(r) => self.end_refused(w, arrival.run, r, now),
        }
    }

    /// [`other_slots`] for a caller that binds the arguments itself and starts with [`Forms::start`] (worldd's acts,
    /// E14b): each slot argument on another thing is refused by name as [`Forms::commit`] refuses it.
    pub fn other_slots<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        body: Id,
        entry: &replica::rules::json::Value,
        form: &str,
        args: &form_runner::Args,
    ) -> Result<(), Refusal> {
        other_slots(w, &self.slots_of, body, entry, form, args)
    }

    /// #8809: every kind loaded and what each slot takes ([`Forms::kinds`]): the one rule a put asks, before the walk
    /// and in its run ([`amounts::place_takes`]).
    pub fn rules(&self) -> &replica::tree::Rules {
        &self.hand_rules
    }

    /// The amount fields of every kind loaded ([`Forms::kinds`]), which a leave the world writes for a Soul reads
    /// ([`leave_links`], #8854).
    pub fn amounts(&self) -> &amounts::Limits {
        &self.limits
    }

    /// The amount fields of `kinds` (K3's, with their least and capacity), which F4's transfers read, and every
    /// state field, which a made thing's fields are read against (#4104). Called after [`Forms::new`] or
    /// [`Forms::recover`], and again when kinds load.
    pub fn kinds(&mut self, kinds: &replica::kinds::Kinds) {
        self.limits = amounts::limits(kinds);
        self.defs = amounts::defs(kinds);
        self.hand_rules = replica::tree::Rules::of_kinds(kinds.admits());
        self.postures = kinds
            .admits()
            .keys()
            .filter_map(|k| kinds.get(k))
            .filter_map(|def| {
                let (n, _) = def.state.iter().find(|(_, f)| f.name.as_str() == POSTURE)?;
                Some((def.name.as_str().to_owned(), *n))
            })
            .collect();
        self.slots_of = kinds
            .admits()
            .keys()
            .filter_map(|k| kinds.get(k))
            .map(|def| {
                (
                    def.name.as_str().to_owned(),
                    def.slots.keys().copied().collect(),
                )
            })
            .collect();
    }

    /// How large each of the world's `entries` is and what its places have room for, which a put is asked
    /// ([`amounts::place_takes`]). Called after [`Forms::kinds`], which knows none.
    pub fn sizes(&mut self, entries: &replica::rules::json::Value) {
        self.hand_rules.sizes = replica::tree::Sizes::all(entries);
    }

    /// A seat a thing's form took or left (its sit or lie, or its rise, ended `done`) is written on the body's
    /// `posture` field, when its kind has one: the slot's `sit` or `lie`, or `stand`. A body's own form writes its
    /// posture in its own effects, so nothing is written for it here.
    fn seat_posture(&mut self, tree: &Tree, run: RunId, at: Micros) {
        let Some(fr) = self.runs.get(&run) else {
            return;
        };
        if fr.node == fr.body {
            return;
        }
        let to = match fr.runner.step() {
            Some(Step::Sit {
                lie, stand: false, ..
            }) => {
                if *lie {
                    "lie"
                } else {
                    "sit"
                }
            }
            Some(Step::Rise) => "stand",
            _ => return,
        };
        let kind = tree
            .handle(fr.body)
            .and_then(|h| tree.node(h))
            .map(|n| n.kind().as_str().to_owned());
        let Some(&field) = kind.as_deref().and_then(|k| self.postures.get(k)) else {
            return;
        };
        self.out.push(Effect {
            envelope: Envelope {
                sequence: 0,
                at,
                cause: Cause::Intent(fr.intent.id),
                actor: fr.intent.actor,
                audience: Audience::Everyone,
                node: fr.body,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: fr.body,
                    field,
                    to: Value::Text(name(to)),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        });
    }

    /// The zone's header, which B4's transfer (a take or a put) writes under.
    pub fn zone(&mut self, header: Header) {
        self.header = Some(header);
    }

    /// The world's stocked containers (#4837, [`stock`]): a `create` of a stock's kind at one of them gives the made
    /// thing the fields of the row at the top of its pile. Called after [`Forms::new`] or [`Forms::recover`].
    pub fn stocks(&mut self, stocks: std::sync::Arc<Stocks>) {
        self.stocks = stocks;
    }

    /// Every kind's timed fields' defaults (#6371, [`crate::timed::defaults_of`]): a `create` sets each on the made
    /// thing at its tick, so none counts from world time zero. Called after [`Forms::new`] or [`Forms::recover`].
    pub fn timed(&mut self, timed: std::sync::Arc<crate::timed::Defaults>) {
        self.timed = timed;
    }

    /// #8297: every thing a run has in use, for what the world itself writes (no run is its own).
    pub fn in_use(&self) -> Vec<Id> {
        self.in_use_but(&|_| false)
    }

    /// Every thing another run has in use as `run` writes its effects. One a body only walks to a place of is not, when
    /// what `run` does could not make that walk end wrong (#9214, [`touch`]), nor one whose body the crowd keeps from its
    /// place, but when `run` takes that place (#10315), nor one a body only moves at, when `run` moves no thing (#11315):
    /// as it was decided when `run` began.
    fn in_use_against(&self, tree: &Tree, run: RunId) -> Vec<Id> {
        let own = self.runs.get(&run);
        let view = amounts::View {
            tree,
            out: &self.out,
        };
        let full = own.map_or_else(BTreeSet::new, |fr| {
            let who = (fr.body, fr.intent.actor);
            self.full(&view, fr.node, who, fr.noted.touch.as_ref())
        });
        let clear = |r: RunId| {
            r == run
                || own.zip(self.runs.get(&r)).is_some_and(|(own, other)| {
                    let mover = self.movers.get(&other.node).is_some_and(|m| m.contains(&r));
                    if mover {
                        let act = own.noted.touch.as_ref();
                        return act.is_some_and(|act| !act.moves_things());
                    }
                    on_its_way(other)
                        && own
                            .noted
                            .touch
                            .as_ref()
                            .zip(other.noted.touch.as_ref())
                            .is_some_and(|(act, walker)| {
                                // (a thing moved takes along what stands on it, a seat among them)
                                let (at, on) = (own.node, other.node);
                                let held = &other.slots_held;
                                !act.moves_things()
                                    && match self.crowded.contains_key(&r) {
                                        true => !act.takes_from(at, walker, on, held, &full),
                                        false => !act.spoils(at, walker, on, held, &full),
                                    }
                            })
                })
        };
        self.in_use_but(&clear)
    }

    /// Every thing a run has in use, but those runs `clear` leaves out. A thing a run holds a seat of, or holds shared as
    /// its seat run's own (#4575), or moves at (#11315), is in use as one it holds whole is.
    fn in_use_but(&self, clear: &dyn Fn(RunId) -> bool) -> Vec<Id> {
        self.reserved
            .iter()
            .filter(|(_, r)| !clear(**r))
            .map(|(t, _)| *t)
            .chain(
                self.slot_runs
                    .iter()
                    .filter(|(_, rs)| rs.iter().any(|r| !clear(*r)))
                    .map(|((t, _), _)| *t),
            )
            .chain(
                self.sharing
                    .iter()
                    .chain(&self.movers)
                    .filter(|(_, rs)| rs.iter().any(|r| !clear(*r)))
                    .map(|(t, _)| *t),
            )
            .chain(
                self.committing
                    .iter()
                    .filter(|(r, _)| !clear(**r))
                    .flat_map(|(_, held)| held.moved.iter().copied()),
            )
            .collect()
    }

    /// What the acts' steps offered since the last call, in order (#10932): the caller makes each the give of the Soul
    /// whose act it was. Its accept asks again of everything a give asks, so nothing here moves the thing.
    pub fn take_offered(&mut self) -> Vec<Offered> {
        std::mem::take(&mut self.offered)
    }

    /// #9477: whether act `intent`'s run has put its body where it says, or is past stopping: a sit or a lie it began has
    /// handed the body into its place and the body is in it still, by the tree, or its rise or its settling is under
    /// way as the last it does. True when only the rest of that move is left, and its run ends with it; false for a body
    /// it seated with more to do. `None`: neither.
    pub fn posture(&self, tree: &Tree, intent: Id) -> Option<bool> {
        let fr = self.runs.get(self.by_intent.get(&intent)?)?;
        let last = fr.runner.next_step().is_none();
        if let Some(Step::Rise | Step::Settle { .. }) = fr.runner.step() {
            return (last && fr.mv.is_some()).then_some(true);
        }
        let n = tree.node(tree.handle(fr.body)?)?;
        let place = (n.parent()?, n.slot()?);
        let sat = |s: &Step| matches!(s, Step::Sit { slot, on, .. } if (on.unwrap_or(fr.node), *slot) == place);
        let begun = fr.runner.begun();
        begun
            .iter()
            .any(sat)
            .then(|| last && begun.last().is_some_and(sat))
    }

    /// The body whose act `intent` is, while it goes on: for a timer's, its thing.
    pub fn asker(&self, intent: Id) -> Option<Id> {
        let run = self.by_intent.get(&intent)?;
        self.runs.get(run).map(|fr| fr.body)
    }

    /// The tick's part for forms: the walks runs started are stepped with the host, their inputs handed on to the
    /// controller, and a walk that ended wakes its run. With no walk in progress it does nothing.
    pub fn tick<G: Geometry, R: Reach>(&mut self, w: &mut World<'_, G, R>, now: Micros) {
        self.forget(now);
        for run in std::mem::take(&mut self.planning) {
            let cancelled = self.runs.get(&run).is_some_and(|fr| {
                fr.walk.is_some_and(|driver| {
                    !w.controller
                        .claims(fr.body)
                        .is_some_and(|c| c.running().contains_key(&driver))
                })
            });
            if cancelled {
                self.finish(w, run, name("claim-taken"), now);
                continue;
            }
            if self.crowded.get(&run).is_some_and(|c| now < c.from) {
                self.planning.insert(run);
                continue;
            }
            self.wake(w, run, Woke::Planning, now);
        }
        let landed: Vec<RunId> = self
            .landing
            .keys()
            .filter(|run| {
                self.runs
                    .get(run)
                    .is_none_or(|fr| !w.controller.carried(fr.body))
            })
            .copied()
            .collect();
        for run in landed {
            if let Some(how) = self.landing.remove(&run)
                && self.runs.contains_key(&run)
            {
                self.wake(w, run, Woke::Moved(how), now);
            }
        }
        let settled: Vec<RunId> = self
            .settling
            .iter()
            .filter(|run| {
                self.runs
                    .get(run)
                    .is_none_or(|fr| !w.controller.carried(fr.body))
            })
            .copied()
            .collect();
        for run in settled {
            self.settling.remove(&run);
            // It turns to its thing again from where it stands now (#9248).
            if let Some(fr) = self.runs.get_mut(&run)
                && let Some(q) = arrival(w, fr)
                && let Ok(d) = w
                    .controller
                    .claim(fr.body, &skills::route::Route::sent(0, 0).shape())
            {
                fr.turned = Some(q);
                let _ = w.controller.set(fr.body, d, Part::Facing(q));
                let _ = w.controller.release(fr.body, d);
            }
            self.wake(w, run, Woke::Walked(Progress::Done), now);
        }
        for (run, (node, slot, lie, stand)) in std::mem::take(&mut self.seat_way) {
            if self.runs.contains_key(&run) {
                let sit = Next::Sit {
                    node,
                    slot,
                    lie,
                    stand,
                };
                self.handle(w, run, sit, now);
            }
        }
        for run in std::mem::take(&mut self.rise_way) {
            if self.runs.contains_key(&run) {
                self.handle(w, run, Next::Rise, now);
            }
        }
        // A run whose walk is running (an entry in the walks) and lost its claim on the legs (its Soul's own walk took
        // them, intents rule 10) ends `claim-taken`, as one waiting for its plan does (S11): its walk's inputs went
        // nowhere, it asked no way, so C21's watch never saw it, and the run stood at its walk step, its act never
        // answered. A run in any other step holds no route claim (`handle` gives it back), so a move in progress is
        // left at its phase end instead.
        let walking: BTreeSet<Id> = self.walks.iter().map(|r| r.body).collect();
        let lost: Vec<RunId> = self
            .runs
            .iter()
            .filter(|(run, fr)| {
                !self.planning.contains(run)
                    && walking.contains(&fr.body)
                    && fr.walk.is_some_and(|driver| {
                        !w.controller
                            .claims(fr.body)
                            .is_some_and(|c| c.running().contains_key(&driver))
                    })
            })
            .map(|(run, _)| *run)
            .collect();
        for run in lost {
            self.finish(w, run, name("claim-taken"), now);
        }
        if self.walks.is_empty() {
            return;
        }
        for fr in self.runs.values_mut().filter(|fr| fr.walk.is_some()) {
            if either_way::in_by_the_other(w, fr) {
                fr.runner.last_is_this();
            }
        }
        let staged = step(w.tree, w.geometry, now, w.seed, w.mint, &mut self.walks);
        // #7273: each walk's own entries (its marks) and its end go to its body as a body's own walk's do.
        self.marks
            .extend(staged.emits.iter().cloned().map(WalkMarks::Set));
        self.marks
            .extend(staged.ended.iter().map(|(b, _)| WalkMarks::Over(*b)));
        let _ = hand_on(&staged, w.controller);
        self.crossings.extend(staged.crossings.iter().copied());
        let _ = w.due.apply(&staged);
        for (body, p) in staged.ended {
            let Some(&run) = self.by_body.get(&body) else {
                continue;
            };
            // A round's legs (#7374) ended: its move ends with them, `done` once round, else by what stopped them, and
            // the move's end gives the legs and the hand back.
            if let Some(fr) = self.runs.get_mut(&run)
                && fr.rounding
            {
                fr.rounding = false;
                fr.walk = None;
                let how = match p {
                    Progress::Failed(n) => n,
                    _ => name("done"),
                };
                if let Some(n) = fr.mv.take() {
                    w.moves.cancel(w.controller, w.due, n, now, how.clone());
                }
                // Blocked (#7569): its words name what is in the way and where, as a stalled walk's do (the thing it
                // holds is never that), so the act's answer says what to move from or round.
                if how.as_str() == ROUND_BLOCKED {
                    let held = fr.round_held.take().unwrap_or(fr.node);
                    let words = w.controller.body(body).map(|b| {
                        let here = [b.pose.position.x, b.pose.position.z];
                        let what = crate::walk::stall::blocker_but(
                            w.tree,
                            crate::walk::node_of(b),
                            here,
                            &[held],
                        );
                        // (the edge's words already say where)
                        if what.starts_with("the edge") {
                            format!("in the way: {what}")
                        } else {
                            format!(
                                "in the way: {what}; stopped at {}",
                                crate::walk::stall::at(here)
                            )
                        }
                    });
                    if let Some(detail) = words {
                        self.refused(
                            w,
                            run,
                            Refusal {
                                name: ROUND_BLOCKED,
                                detail,
                            },
                            now,
                        );
                        continue;
                    }
                }
                self.wake(w, run, Woke::Moved(how), now);
                continue;
            }
            if let Some(fr) = self.runs.get_mut(&run)
                && let Some(d) = fr.walk.take()
            {
                // 0.135: there, it turns the way its stand point says (or to the point, or the thing), by the walk's
                // own driver of its legs, before it lets them go
                if p == Progress::Done
                    && let Some(q) = arrival(w, fr)
                {
                    fr.turned = Some(q);
                    let _ = w.controller.set(body, d, Part::Facing(q));
                }
                let _ = w.controller.release(body, d);
            }
            if let Some(fr) = self.runs.get_mut(&run)
                && p == Progress::Done
            {
                fr.walked = true;
                if ended_short(&staged.emits, body) {
                    self.ended_short.insert(run);
                } else {
                    self.ended_short.remove(&run);
                }
            }
            // #9248: there, and nothing more to do with its body: the caller sees that it stands apart first.
            let there = self.apart && p == Progress::Done;
            if there && self.runs.get(&run).is_some_and(FormRun::rests) {
                self.rested.push(run);
                continue;
            }
            let kept = there && self.runs.get(&run).is_some_and(|fr| on_named_point(w, fr));
            self.wake(w, run, Woke::Walked(p), now);
            let refused = |e: &Ended| e.run == run && e.how.as_str() != "done";
            if there && !kept && self.ended.iter().rev().any(refused) {
                self.walk_ended.push(body);
            }
        }
    }

    /// The bodies whose run ended refused in the tick its walk got there since the last call ([`Forms::apart`], #9248):
    /// what was to follow was not done, so each stays where the walk left it. None that stands on a point its entry
    /// names.
    pub fn take_walk_ended(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.walk_ended)
    }

    /// The runs whose last walk got there since the last call ([`Forms::apart`]), each with its body and its thing. The
    /// caller settles every one in the same tick ([`Forms::settle`]).
    pub fn take_rested(&mut self) -> Vec<(RunId, Id, Id)> {
        std::mem::take(&mut self.rested)
            .into_iter()
            .filter_map(|run| self.runs.get(&run).map(|fr| (run, fr.body, fr.node)))
            .collect()
    }

    /// The types of the links run `run` gives its body to its thing (a role joined): none once it has ended.
    pub fn links_made(&self, run: RunId) -> Vec<Name> {
        self.runs
            .get(&run)
            .into_iter()
            .flat_map(|fr| &fr.effects)
            .filter_map(|e| match e {
                form_runner::Effect::Link {
                    ty,
                    soul: false,
                    next: None,
                    ..
                } => Some(ty.clone()),
                _ => None,
            })
            .collect()
    }

    /// Run `run`, one of [`Forms::take_rested`]'s, goes on as `how` says.
    pub fn settle<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        how: Settle,
        now: Micros,
    ) {
        match how {
            Settle::Here => self.wake(w, run, Woke::Walked(Progress::Done), now),
            Settle::Stepping => {
                self.settling.insert(run);
            }
            Settle::Full(r) => self.end_refused(w, run, r, now),
        }
    }

    /// Why the sit whose move timer `t` runs is not begun to its end, with its run: its seat is given back and the body
    /// stands where it walked to, nothing of the act done.
    ///
    /// - What its asker named is gone or out of its sight by then (#3915); asked until the body is in its place.
    /// - Its act lands as it hands the body over, and what the act needs no longer holds (#9214), or what it uses, the
    ///   thing with the place among it, has been made private to somebody else: asked here, for once the body is in its
    ///   place a refusal leaves it there.
    fn sit_refused<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        t: &Timer,
    ) -> Option<(RunId, Told)> {
        let &run = self.by_body.get(&t.node)?;
        let fr = self.runs.get(&run)?;
        let Some(Step::Sit { slot, on, .. }) = fr.runner.step() else {
            return None;
        };
        if fr.mv.is_none() || fr.mv != w.moves.instance_of(t) {
            return None;
        }
        let to = (on.unwrap_or(fr.node), Some(*slot));
        let there = |b: &crate::mover::Body| (b.pose.frame.node, b.pose.frame.slot) == to;
        let lost = match w.controller.body(t.node).is_some_and(there) {
            true => None,
            false => self.lost_sight(w, run).map(Told::from),
        };
        let lands = fr.runner.lands_at_contact();
        let whose = || {
            let own: Vec<Id> = [fr.node, to.0]
                .into_iter()
                .filter(|id| !(fr.noted.lets_go && *id == fr.node))
                .collect();
            let act = (fr.node, fr.body);
            let theirs = anothers(w.tree, &fr.effects, act, &own, fr.noted.leave)?;
            Some(Told::from(self.theirs(w, fr.body, theirs)))
        };
        let refused = match lands {
            true => lost.or_else(whose).or_else(|| self.still_needed(w, run)),
            false => lost,
        };
        refused.map(|r| (run, r))
    }

    /// Runs a timer the due list handed back, at its due time: a move's phase timer (B2's [`Moves::fire`]; a move's
    /// end wakes its run) or a run's own timer. Returns whether it was either; any other timer is the caller's.
    pub fn fire<G: Geometry, R: Reach>(&mut self, w: &mut World<'_, G, R>, t: &Timer) -> bool {
        if let Some((run, r)) = self.sit_refused(w, t) {
            self.end_refused(w, run, r, t.due);
            return true;
        }
        // A seat's move fires through the places (C17): its contact hands the body into the slot, a rise's out.
        let fired = match w.places.as_mut() {
            Some(s) if s.slots.held_by(t.node).is_some() => {
                let geo = seat_reach(
                    w.reach,
                    w.controller,
                    s.slots,
                    t.node,
                    s.slots.held_from(w.controller, t.node),
                );
                s.slots
                    .fire(w.controller, w.due, w.mint, w.moves, &geo, s.floors, t)
                    .map(|(f, h)| (f, h.and_then(Result::err)))
            }
            _ => w
                .moves
                .fire(w.controller, w.due, w.mint, w.reach, t)
                .map(|f| (f, None)),
        };
        if let Some((f, refused)) = fired {
            match f {
                Fired::Done(rec) | Fired::Cancelled(rec) => {
                    if let Some(&run) = self.by_body.get(&rec.body)
                        && let Some(fr) = self.runs.get_mut(&run)
                        && fr.mv.take().is_some()
                    {
                        let how = rec.ended.map_or_else(|| name("done"), |e| e.how);
                        if how.as_str() == "done" {
                            self.seat_posture(w.tree, run, t.due);
                        }
                        if how.as_str() == "done" && w.controller.carried(rec.body) {
                            // A rise that climbs out (E11d): its run goes on once the body stands on the floor.
                            self.landing.insert(run, how);
                        } else {
                            self.wake(w, run, Woke::Moved(how), t.due);
                        }
                    }
                }
                // Phase 1 begins at the contact instant (B2). A hand-off the places refused there (a rise with no
                // floor to stand on, a sit the slot would not take) cancelled the move: its run ends now by the
                // refusal's name (E11c), not at its deadline waiting on a move that is gone.
                Fired::Phase { instance, phase: 1 } => {
                    if let Some(&run) = self.by_body.get(&t.node)
                        && let Some(fr) = self.runs.get_mut(&run)
                        && fr.mv == Some(instance)
                    {
                        match refused {
                            Some(r) => {
                                fr.mv = None;
                                self.refused(w, run, r, t.due);
                            }
                            None => {
                                // A step off the seat is written again with its landing (#6951).
                                if let Some(r) =
                                    w.moves.record(instance).filter(|r| r.land.is_some())
                                {
                                    self.out.push(seat_move(run, fr, t.node, r, t.due));
                                }
                                if let Some((round, reach)) = fr.round.take()
                                    && let Err(how) = self.go_round(w, run, instance, round, reach)
                                {
                                    if let Some(fr) = self.runs.get_mut(&run) {
                                        fr.mv = None;
                                    }
                                    w.moves.cancel(
                                        w.controller,
                                        w.due,
                                        instance,
                                        t.due,
                                        how.clone(),
                                    );
                                    self.wake(w, run, Woke::Moved(how), t.due);
                                    return true;
                                }
                                self.wake(w, run, Woke::Contact, t.due);
                            }
                        }
                    }
                }
                Fired::Phase { .. } => {}
            }
            return true;
        }
        let Some(run) = self.by_timer.remove(&t.id) else {
            return false;
        };
        // A leave waiting on a way out (#7472) is not past its step's deadline: the step has not begun. Its timer is
        // set again, a step's length on, until the rise starts ([`Forms::handle`] gives it a whole step then), or its
        // wait's bound passes (#7973): then it ends by name, the body standing in its place.
        if self.blocked.contains_key(&run)
            && let Some(fr) = self.runs.get(&run)
        {
            if t.due >= fr.due {
                self.way_out_waited(w, run, t.due);
                return true;
            }
            let again = crate::timers::Timer {
                due: t
                    .due
                    .saturating_add(fr.runner.limits().step_move)
                    .min(fr.due),
                ..t.clone()
            };
            if w.due.set(again).is_ok() {
                self.by_timer.insert(t.id, run);
                return true;
            }
        }
        // #10423: a sit held all its step by who crosses its way is refused for that, naming who; any other step past
        // its time says which it was.
        if let Some(r) = self.way_crossed(w, run) {
            self.end_refused(w, run, r, t.due);
            return true;
        }
        self.refusal = self.past_deadline(run);
        self.wake(w, run, Woke::Timer(t.id), t.due);
        self.refusal = None;
        true
    }

    /// Who is in the way of the sit run `run` is held at still, its step's time over (#10423).
    fn way_crossed<G: Geometry, R: Reach>(
        &mut self,
        w: &World<'_, G, R>,
        run: RunId,
    ) -> Option<Refusal> {
        let &(node, slot, ..) = self.seat_way.get(&run)?;
        let body = self.runs.get(&run)?.body;
        let slots = &w.places.as_ref()?.slots;
        let (by, _) = slots.way_body(w.controller, body, node, slot)?;
        self.way_named.insert(run, by);
        Some(way_waited(Refusal {
            name: crate::slots::WAY_CROSSING,
            detail: format!("{}: {} crosses the way", show(node), show(by)),
        }))
    }

    /// The words of run `run` should its step's deadline end it now (#10423): which step was not over in its time.
    fn past_deadline(&self, run: RunId) -> Option<(RunId, Name, String, Stated)> {
        let fr = self.runs.get(&run)?;
        let limits = fr.runner.limits();
        let (what, time) = match fr.runner.step() {
            None => ("no place was found for what it makes", limits.step_move),
            Some(Step::WalkTo { .. }) => ("its walk was not over", limits.walk),
            Some(Step::Sit { .. }) => ("it was not in its place", limits.step_move),
            Some(Step::Rise) => ("it could not get up", limits.step_move),
            Some(Step::Settle { .. }) => ("its move was not over", limits.step_move),
            Some(_) => ("its move was not over", limits.of_move()),
        };
        let words = format!("{what} within {} s; next: ask again", time / 1_000_000);
        Some((run, name("deadline-passed"), words, Stated::default()))
    }
}

/// What a step is given past the length of the movement of a creator's kind it makes.
const OWN_MARGIN: Micros = 1_000_000;

/// `limits` for a run of `steps`: a step that makes a movement of a creator's kind is given that movement's whole length
/// and [`OWN_MARGIN`], when that is more than any move is given (#10933).
fn for_own_moves<'a, G: Geometry, R: Reach>(
    w: &World<'_, G, R>,
    steps: impl IntoIterator<Item = &'a Step>,
    limits: Limits,
) -> Limits {
    let longest = (steps.into_iter())
        .filter_map(|s| match s {
            Step::Move { name: mv, .. } if own_moves::parts(mv.as_str()).is_some() => {
                named(w.library, w.tree, mv)
            }
            _ => None,
        })
        .map(|m| m.phases.iter().map(|p| p.length).sum::<Micros>())
        .max();
    Limits {
        own_move: longest.map_or(0, |l| l.saturating_add(OWN_MARGIN)),
        ..limits
    }
}

/// The longest a run of `steps` takes under `limits`, µs (C20, #3469): each step's own deadline as the runner sets it
/// (a walk's [`Limits::walk`], a move's [`Limits::of_move`], a sit's [`Limits::step_move`]), each pause's length, and two ticks for each
/// step and the run's end, for the wakes that end them. A run the runner leaves running ends by its own name before
/// then (`deadline-passed`, or its walk's or move's ending).
pub fn span(steps: &[Step], limits: &Limits) -> Micros {
    let wakes = i64::try_from(steps.len())
        .unwrap_or(i64::MAX)
        .saturating_add(1)
        .saturating_mul(limits.tick.saturating_mul(2));
    steps
        .iter()
        .map(|s| match s {
            Step::WalkTo { .. } => limits.walk,
            // A repeated move (a dance for a minute) runs its length and its last move past it.
            Step::Move {
                repeat: Some(r), ..
            } => r.saturating_add(limits.of_move()),
            Step::Move { .. } => limits.of_move(),
            Step::Sit { .. } | Step::Rise | Step::Settle { .. } => limits.step_move,
            Step::Wait(us) => *us,
            Step::Hand | Step::UseHeld => 0,
        })
        .fold(wakes, i64::saturating_add)
}

/// The type of a body's link to its Soul (contract T2).
const BODY_OF: &str = "souls:body-of";
/// A Soul's body's kind (plain): a thing whose parent is one is in its hand.
const BODY: &str = "souls:body";

/// Who may, on the world's side (F6): whether `body` may do form `form` of `entry` at `node`, as the tree stands. The
/// test is [`who_may::test`], the client's own. The actor's Soul is the far end of the body's `souls:body-of` link,
/// and the asker is that Soul (or the body, with none). The thing's links of the rule's type are read whatever their
/// audience; the refusal names their ends only when the asker is a member of every one's audience (`audiences`, as
/// resolved when written), and otherwise names the group alone. A refusal never holds an account id: ends are Soul or
/// body ids, named by `names` (the directory's names), else shown as ids. Refused: `form-unknown`, `who-unknown` (a
/// `who` outside the closed list), `object.private` (a private thing not the asker's, #3700), `not-permitted` with the
/// sentence. For `who: holder`, the holder is a body with the thing in a hand, or a body seated in a vehicle's drive
/// seat ([`drives`]) while no body carries it: a rider steers, a passenger does not, and there is never a second holder.
pub fn may(
    tree: &Tree,
    audiences: &BTreeMap<Id, BTreeSet<Id>>,
    names: &dyn Fn(Id) -> Option<String>,
    body: Id,
    node: Id,
    entry: &replica::rules::json::Value,
    form: &str,
) -> Result<(), Refusal> {
    let refuse = |name, detail: String| Err(Refusal { name, detail });
    let Some(f) = entry.get("forms").and_then(|fs| fs.get(form)) else {
        return refuse("form-unknown", form.to_owned());
    };
    let Some(who) = Who::read(f) else {
        return refuse("who-unknown", form.to_owned());
    };
    let soul = tree
        .links_at(body)
        .iter()
        .find(|e| tree.ty(e).as_str() == BODY_OF)
        .map(|e| e.other);
    let asker = soul.unwrap_or(body);
    // #3700: a private thing (its own mark, or its nearest marked ancestor's) is its owner's alone, whatever its form.
    // The asker's own body and what it holds are the asker's, whoever's the place is; and letting go of a thing is
    // nobody's to forbid.
    if let Some(words) = replica::who_may::kept_from(tree, node, (asker, body))
        && !lets_go(tree, node, body, entry, form)
    {
        return refuse("object.private", format!("who may: {words}"));
    }
    let thing = tree.handle(node).and_then(|h| tree.node(h));
    // One holder (E10b): a thing whose parent is a body is in that body's hand and is its alone, so a body seated in
    // its drive seat while someone carries it does not hold it too, and the carrier can always put it down.
    let parent = thing.as_ref().and_then(|n| n.parent());
    let carried = parent
        .and_then(|p| tree.handle(p))
        .and_then(|h| tree.node(h))
        .is_some_and(|p| plain(p.kind().as_str()) == BODY);
    let holds = parent == Some(body) || (!carried && drives(tree, body, node, entry));
    let (ends, seen) = match &who {
        Who::Link(t) => part_of(tree, audiences, node, entry, t, asker),
        _ => (Vec::new(), false),
    };
    match who_may::test(&who, &body, soul.as_ref(), holds, Some(&ends)) {
        Answer::Yes => Ok(()),
        Answer::No | Answer::Unknown => {
            let named: Vec<String> = ends
                .iter()
                .map(|e| names(*e).unwrap_or_else(|| show(*e)))
                .collect();
            // #8186: a vehicle's holder is also whoever sits in its drive slot ([`drives`]): named by that slot, so
            // the way to hold it is plain (a sit there), never only "whoever holds it".
            let drive = entry
                .get("vehicle")
                .and_then(|v| v.get("drive"))
                .and_then(replica::rules::json::Value::str);
            let words = match (&who, drive) {
                (Who::Holder, Some(s)) => {
                    format!("whoever sits in its {s}, where it is driven from, or has it in hand")
                }
                _ => who_may::sentence(&who, seen.then_some(named.as_slice())),
            };
            // #9480: a form by which one gives up its own part, on a thing where nobody has that part: no act of the
            // asker's leads to it, and the words say so.
            let none = match &who {
                Who::Link(t) if seen && ends.is_empty() && gives_up(f, t) => {
                    "; there is nothing to give up; next: choose another act"
                }
                _ => "",
            };
            refuse("not-permitted", format!("who may: {words}{none}"))
        }
    }
}

/// Who has part `link` of the thing `node` (the far ends of its links of that type, as the entry names them; its `owner`,
/// whoever its marks name, [`who_may::owner_by_mark`]), and whether `asker` may be told so: a member of every one's audience.
pub fn part_of(
    tree: &Tree,
    audiences: &BTreeMap<Id, BTreeSet<Id>>,
    node: Id,
    entry: &replica::rules::json::Value,
    link: &str,
    asker: Id,
) -> (Vec<Id>, bool) {
    let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
        return (Vec::new(), false);
    };
    // Named by the entry's kind, as its link effect names it: a thing that borrows an entry (#7333) holds the links that
    // entry's forms made.
    let kind = entry
        .get("kind")
        .and_then(replica::rules::json::Value::str)
        .unwrap_or(n.kind().as_str());
    let ty = audience::link_type(kind, link);
    // #11537: whoever god mode's `own` gave it to. A mark is told to everyone, as a private thing's refusal tells it.
    if let Some(owner) = who_may::owner_by_mark(tree, node, entry, &ty) {
        return (owner, true);
    }
    let links: Vec<_> = tree
        .links_at(node)
        .iter()
        .filter(|e| tree.ty(e).as_str() == ty)
        .collect();
    let seen = links.iter().all(|e| match e.audience {
        Audience::Everyone => true,
        Audience::Of(a) => a == asker || audiences.get(&a).is_some_and(|m| m.contains(&asker)),
    });
    (links.iter().map(|e| e.other).collect(), seen)
}

/// Whether form `f` takes down the actor's own link `t` and makes no new one: a card played hands the turn on, and is
/// for more than giving it up.
pub fn gives_up(f: &replica::rules::json::Value, t: &str) -> bool {
    use replica::rules::json::Value as J;
    let is = |e: &J, k: &str, v: &str| e.get(k).and_then(J::str) == Some(v);
    let effects = f.get("effects").and_then(J::arr).unwrap_or(&[]);
    let mut of = effects.iter().filter(|e| is(e, "link", t));
    let gives = |e: &J| is(e, "change", "unlink") && is(e, "from", "actor");
    of.clone().any(gives) && !of.any(|e| is(e, "change", "link"))
}

/// `body` sits in `node`'s drive seat (SA-F14, E10): its entry's `vehicle.drive` names one body slot, and a body held
/// there is the vehicle's holder for `who: holder`, as a thing in a hand is held. Every other body slot is a
/// passenger's and does not count. Slots are numbered from 1 in the entry's order, as their places are registered
/// (`import_eden::body_slots_of`), and a seated body is the thing's child in that slot.
fn drives(tree: &Tree, body: Id, node: Id, entry: &replica::rules::json::Value) -> bool {
    use replica::rules::json::Value as J;
    let Some(drive) = entry
        .get("vehicle")
        .and_then(|v| v.get("drive"))
        .and_then(J::str)
    else {
        return false;
    };
    let slots = entry.get("slots").and_then(J::obj).unwrap_or(&[]);
    let Some(slot) = (1u64..)
        .zip(slots)
        .find(|(_, (s, _))| s == drive)
        .map(|(n, _)| n)
    else {
        return false;
    };
    tree.handle(body)
        .and_then(|h| tree.node(h))
        .is_some_and(|b| b.parent() == Some(node) && b.slot() == Some(slot))
}

/// `v` with every text as bytes: a move record's names (a contact point such as `grip`) need not be namespaced, and an
/// entry's texts must be (rule 10), so the record goes out as `souls:act-ended`'s how does (#3741).
pub fn as_bytes(v: Value) -> Value {
    match v {
        Value::Text(t) => Value::Bytes(t.as_str().as_bytes().to_vec()),
        Value::Array(a) => Value::Array(a.into_iter().map(as_bytes).collect()),
        Value::Map(m) => Value::Map(m.into_iter().map(|(k, v)| (k, as_bytes(v))).collect()),
        v => v,
    }
}

/// A sit, lie or rise of run `run` as a record for viewers (P4d D6): the `souls:form-move` entry a move writes, with
/// the run, the body and the move's record `r`, its target the seat's thing.
fn seat_move(
    run: RunId,
    fr: &FormRun,
    body: Id,
    r: &replica::moves::MoveRecord,
    now: Micros,
) -> Effect {
    let o = Open {
        run,
        body,
        node: fr.node,
        intent: fr.intent.id,
        actor: fr.intent.actor,
        link: None,
    };
    let fields = BTreeMap::from([
        (1, Value::Uint(run)),
        (2, body.to_value()),
        (3, as_bytes(r.to_value())),
    ]);
    entry(&o, now, Vec::new(), name(MOVED), fields)
}

/// One entry of run `o` at `at`: `changes`, and one event, `event`, that names them all.
fn entry(
    o: &Open,
    at: Micros,
    changes: Vec<ChangeRec>,
    event: Name,
    fields: BTreeMap<u64, Value>,
) -> Effect {
    let named = (0..changes.len() as u64).collect();
    Effect {
        envelope: Envelope {
            sequence: 0,
            at,
            cause: Cause::Intent(o.intent),
            actor: o.actor,
            audience: Audience::Everyone,
            node: o.node,
        },
        body: Body::Changes(changes),
        events: Some(vec![Event {
            name: event,
            fields,
            changes: named,
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

/// The reservations that stand in `tree`, each as its thing and its link. No run outlives a restart, so at a start none
/// has a run any more: [`Forms::recover`] ends the ones whose beginning it is given, and a start from a checkpoint reads
/// only the log after it. The others are taken down by [`freed`].
pub fn reserved(tree: &Tree) -> Vec<(Id, Id)> {
    let mut out = Vec::new();
    let mut below = vec![tree.root()];
    while let Some(h) = below.pop() {
        below.extend(tree.children(h).unwrap_or_default());
        let (Some(n), Some(links)) = (tree.node(h), tree.links_of(h)) else {
            continue;
        };
        for e in links.iter().filter(|e| uses(tree.ty(e).as_str())) {
            // A link is listed at both its ends: taken at the thing's, which owns it.
            if (tree.link(e.link)).is_some_and(|(_, [_, thing], ..)| thing == n.id()) {
                out.push((n.id(), e.link));
            }
        }
    }
    out
}

/// The world's entries that take down at `now` those of `left` ([`reserved`]) that still stand in `tree`, one each.
pub fn freed(tree: &Tree, left: &[(Id, Id)], now: Micros) -> Vec<Effect> {
    let still = left.iter().filter(|(_, link)| tree.link(*link).is_some());
    still
        .map(|&(thing, link)| Effect {
            envelope: Envelope {
                sequence: 0,
                at: now,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: thing,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Unlink { link },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        })
        .collect()
}

/// A hold with no holder, as [`holders`] finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Orphan {
    /// A reservation the log leaves standing whose run is not in progress.
    Reservation { link: Id, body: Id, thing: Id },
    /// A run in progress whose reservation the log does not hold.
    Run { run: RunId, body: Id },
    /// A driver on a body that no run in progress holds, as its walk or through its move.
    Driver { body: Id, driver: Driver },
}

/// The reservations a log leaves standing, link to `[body, thing]`: every run's link ([`uses`]), less those unlinked
/// and those with an end removed. (A removed node's subtree is the tree's to know; the forms remove things one by one.)
pub fn reservations<'a>(log: impl IntoIterator<Item = &'a Effect>) -> BTreeMap<Id, [Id; 2]> {
    let mut held = BTreeMap::new();
    for e in log {
        for c in e.changes() {
            match &c.change {
                Change::Link { link, ty, ends, .. } if uses(ty.as_str()) => {
                    held.insert(*link, *ends);
                }
                Change::Unlink { link } => {
                    held.remove(link);
                }
                Change::Remove { node } => held.retain(|_, ends| !ends.contains(node)),
                _ => {}
            }
        }
    }
    held
}

/// Every hold has a holder: each reservation `log` leaves standing belongs to the run in progress that reserves that
/// thing from that body, each such run's reservation is in the log, and each driver on a body is held by the body's
/// run in progress (its walk, or the move it started). Run it once the tick's entries are logged; it returns what has
/// no holder. It reads every body the controller has, so in a world where other skills drive bodies too it speaks for
/// the forms' bodies only.
pub fn holders<'a>(
    forms: &Forms,
    controller: &Controller,
    moves: &Moves,
    log: impl IntoIterator<Item = &'a Effect>,
) -> Vec<Orphan> {
    let mut out = Vec::new();
    let held = reservations(log);
    // A run holds its link's thing whole, or shared with the seats it reserves (#4575), or its spots there (#11315).
    let holds = |fr: &FormRun, run: RunId, thing: Id| match fr.slots_held.is_empty() {
        true => {
            forms.reserved.get(&thing) == Some(&run)
                || [&forms.sharing, &forms.movers]
                    .iter()
                    .any(|at| at.get(&thing).is_some_and(|rs| rs.contains(&run)))
        }
        false => {
            forms
                .sharing
                .get(&thing)
                .is_some_and(|rs| rs.contains(&run))
                && fr
                    .slots_held
                    .iter()
                    .all(|k| forms.slot_runs.get(k).is_some_and(|rs| rs.contains(&run)))
        }
    };
    let by_link: BTreeMap<Id, RunId> = forms
        .runs
        .iter()
        .filter_map(|(r, fr)| fr.held.map(|(_, l)| (l, *r)))
        .collect();
    for (&link, &[body, thing]) in &held {
        let ok = by_link.get(&link).is_some_and(|r| {
            forms.runs.get(r).is_some_and(|fr| {
                fr.held == Some((thing, link)) && fr.body == body && holds(fr, *r, thing)
            })
        });
        if !ok {
            out.push(Orphan::Reservation { link, body, thing });
        }
    }
    for (&run, fr) in &forms.runs {
        if fr.held.is_some_and(|(_, l)| !held.contains_key(&l)) {
            out.push(Orphan::Run { run, body: fr.body });
        }
    }
    for b in controller.bodies() {
        let Some(claims) = controller.claims(b.id) else {
            continue;
        };
        let fr = forms.by_body.get(&b.id).and_then(|r| forms.runs.get(r));
        let moving = fr
            .and_then(|fr| fr.mv)
            .is_some_and(|n| moves.record(n).is_some());
        for &driver in claims.running().keys() {
            if !(moving || fr.is_some_and(|fr| fr.walk == Some(driver))) {
                out.push(Orphan::Driver { body: b.id, driver });
            }
        }
    }
    out
}

#[cfg(test)]
mod amounts_tests;
#[cfg(test)]
mod links_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod who_tests;

/// Whether a running skill of `body` holds one of its hands (#7973): a load it carries with others, a thing it is
/// handing. A thing simply in its hand is not a hold here: it stays in hand as the body stays in its
/// place. The legs a place holds it standing on are not a hold either.
fn hand_held(controller: &Controller, body: Id) -> bool {
    controller.claims(body).is_some_and(|cl| {
        let hands: Vec<Name> = hands(cl.family()).into_iter().map(|h| h.resource).collect();
        cl.running()
            .values()
            .any(|i| i.holds.iter().any(|r| hands.contains(r)))
    })
}
