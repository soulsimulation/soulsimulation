//! Seating a part by intents (0.135 A2; B19's seating, #3340, in a running world): a crew of two Souls takes a part,
//! carries it, seats it in a bay's slot with its joints made, and takes it out again. No code here names a kind:
//! which parts stand, which bear, which kinds are bays and which connectors mate is B18's reading of the world's
//! entries (`sim::structure`).
//!
//! - **Verbs** ([`crate::engine::Verb`]): `part:take` and `part:unseat` (target the crew's activity, 1 the part) and
//!   `part:put` (target the activity; 1 the node it goes in, 2 its slot there, or 3 a point `[x, y, z]` µm in that
//!   node's frame; 4 the parts it joins, ids, when not the bay's standing parts, or for a resting part its bearing
//!   ones).
//! - **Take** ([`Assembly::take`]): the part, within [`GRASP`] of the middle of its two carriers and each carrier
//!   within reach of the hold the carry's rule gives it ([`Crew`], below), goes into the crew's slot in one commit
//!   (B19's take: its joints undone, a holding crew's node moved off it), keeping the turn it had; one that lies is
//!   held by its middle between its carriers, one that stands by its foot. The commit moves nothing: the crew's node
//!   is set where the part is, and its carry then takes it into its carriers' hands on a track, one motion sample a
//!   tick, as a lift does (`sim::activity::carry::Carry::take_up`, said `souls:carry-track`).
//!   `part:unseat` is the same take for a part in a bay. The crew's carry (B9's samples) starts once it is committed.
//! - **Put** ([`Assembly::put`]): refused before anyone moves by B19's check (`crew.size`, `slot.occupied`,
//!   `reach.too-high`, B18's `support.none`), by `connectors-do-not-mate` for a join the kinds' connectors do not
//!   allow, and by the world's rules for the seating as it would be committed (a slot that does not admit the part,
//!   `child-not-admitted`). Then the crew's node goes on B19's straight set-in track to the slot, and when the track
//!   ends ([`Assembly::due`]) the part is seated: its change of parent, its joints, and the crew holding it (a standing
//!   part in a bay) or at rest, in one commit.
//! - **Through the walkers' maps.** A take and a seating change what walkers go round, so their entries are not
//!   written with the tick's others: they wait in [`Assembly::ready`] and the clock commits each through the walkers'
//!   prepared maps (`crate::answers`, as a set-down's), so the ground is rebuilt with the commit. There G2's rule
//!   (`sim::edit::safety::check_on`, as for a creator's edit) refuses a seating that would bury a Soul or leave it no
//!   way out (`edit.would-cut-off`, naming the Soul) before it commits; it is then stopped as below. The set-in track,
//!   which moves only the crew's node, is written as any engine act's entries are.
//!
//! - **Only a crew takes, only a part, only one nobody else has** ([`Assembly::take`]): the activity must be a kind
//!   a standing part admits as its holders (`part.not-a-crew`), the thing a part B18 reads (`part.not-a-part`), not in
//!   a body's hand (`part.in-a-hand`), not riding or held by another activity (`part.held-by-another`), within
//!   its carriers' standing reach (`reach.too-high`; #9142: at its end, those who hold it there, on whatever level
//!   they stand), and every carrier within reach of its own hold (`part.grip-out-of-reach`, naming the carrier).
//! - **Put from close by** (`part.out-of-reach` beyond [`PUT_REACH`] of where the part goes): the set-in track is
//!   short and straight.
//! - **A seating refused at its track's end or at its commit** stops where its track has it then, and goes back along
//!   a straight track to where its set-in started ([`Assembly::stop`]); there it is handed back to the crew's carry
//!   ([`Assembly::returned`]), and the crew may put again. The part never leaves its crew's slot. While a part is on its
//!   way in or back, or its seating waits for its commit, its crew is not left (`crew.setting-in`, `crate::engine`;
//!   one apart from it may leave a way in, #9274, and while the part would hang without it, it holds on until others
//!   have the part, #9142);
//!   otherwise a leave breaks the carry off and the part is set down where it is (C3), so no part goes with an
//!   activity that ends.
//!
//! - **Every carrier within reach of its hold (#5067).** A carrier's reach is measured to where it holds the part, the
//!   middle of its two hands as its hold is said (`sim::activity::carry::grips::assign`), from its feet: at most
//!   [`GRIP_REACH`] on the plan and its standing reach above them ([`Carrier`], [`out_of_reach`]).
//!   - **At the take** ([`Crew`]): every carrier, its front, its back and each side, must reach its hold as the crew
//!     will hold the part (in its slot, straight above where it rests when every carrier reaches it there, #6152;
//!     else, and for an unseat, between its front and its back), or the take is refused
//!     `part.grip-out-of-reach`, naming the carrier and how far it is, before anything is written. A frame that stands
//!     is held at its edges along the line its carriers stand on, so it is taken from beside its edges, not from its
//!     faces. The lift (`carry:lift`, `crate::engine`) checks the same holds, `carry-grip-out-of-reach`, with its load
//!     at their middle, where a lift holds it. A part taken straight up stays held there, up to [`GRASP`] off their
//!     middle; one its carriers do not all reach there is brought to their middle on the take's track, as before.
//!   - **At the put** ([`ways`]): every carrier must be within reach where the set-in track starts
//!     (`part.grip-out-of-reach`, naming it: one who stepped away walks back to its grip, an ordinary walk, and the crew
//!     puts again). On the track each carrier either stands or walks beside the part, keeping its place from it
//!     ([`Walk`]: the world carries its body along a straight line on its ground at the track's own pace, as it
//!     carries a body out of a seat, so it is where its hold is all the way). A set-in that moves the part less than
//!     [`WALK_LEAST`] on the plan moves nobody, but one a few centimetres out of reach where it ends, who steps toward
//!     its hold ([`step_in`], #5528, #7233), else is refused by name. Beyond that a side carrier walks with the part when the straight way
//!     beside it is ground it can stand on, else it stands; the front and the back stand when they reach their holds
//!     at both ends of the track (on a straight track a carrier who stands is farthest from its hold at one end or the
//!     other), else they walk with it. A carrier who can neither stand within reach nor walk beside the part refuses
//!     the put by name before anyone moves. No carrier is exempt: none is named as holding on a track while out of
//!     reach; one off its place in the crew but in reach from it is walked there by the world as the part is set in,
//!     and one that would stand where the part goes is walked to its place (#5528), or, when that will not do, stepped
//!     just clear of the part on the open ground ([`clear_out`], #5612). One whose place beside the part where the
//!     track ends is no ground it may walk (a body's room from a post beside the part's place, say) walks instead to the
//!     nearest place beyond it on its own line from its hold, within reach ([`step_beyond`], #7181), so the end places
//!     the world publishes for a part are good at its slot. A seating refused at its track's end or its
//!     commit takes its walkers back with the part.
//!   - **While a set-in runs**, a carrier who moves out of reach stops it by name: it goes back as a refused seating
//!     does, to where it started, which every carrier could reach; there its carry goes on, or breaks off when its
//!     carriers have gone (`crate::engine`).
//!
//! - **Fed over what it rests on (FOR-FABLE 6, [`Feed`]).** A long part that rests on others (a joist on two beams)
//!   cannot be set in from between its carriers once the bay is closed: they would stand on either side of it, and no
//!   way takes it there but through a frame or a beam. So when the straight set-in is not admitted, a put of a resting
//!   part tries the feed: the crew stands in line beside the bay, the part pointing at its slot; the set-in first
//!   raises it straight up to the slot's height, then slides it level to the slot along its track, over the top of
//!   what it will rest on. If that load sweep is blocked, one alternative first leg aligns the node's position and
//!   turn to the slot's lengthwise line at its current longitudinal position while raising it. An admitted original
//!   feed keeps its complete plan; no alternative is tried for a reach, support or carrier-walk refusal. A part that
//!   goes in lower than its carriers hold it takes the same two legs in the other order where every check of them
//!   passes so: slid at the height they carry it at, then lowered ([`lowered_last`]). Both legs are swept at the part's own height against the ground's fixed geometry and
//!   every other part seated in the bay, each by its kind's bounds (a beam, too low to be cut out of a walker's ground,
//!   is still met: `crate::engine`, `sim::activity::carry::node_way`; touching the top of a bearer is not meeting
//!   it), so a fed part passes through nothing. A carrier behind the part walks beside it as on any set-in. A carrier whose hold the slide takes out of
//!   its reach (the one nearest the bay: the part goes on over the beam, it cannot follow) **lets go there**, which is
//!   admitted only when from then on the part rests on a fixed part under it and another carrier holds it to the end:
//!   it is held, or borne and held, at every sample. Having let go it steps [`STEP_ASIDE`] off the part's line
//!   before a walker comes that near (E102), to a side it can walk to, else the put is refused `part.way-blocked`.
//!   Refused, the put says why and where it would be fed from
//!   ([`FED_FROM`]). A fed set-in that is stopped goes back the way it came, at the pace it came, and a carrier who
//!   let go takes its hold again where it left it if it still reaches it there (`crate::engine`). Any resting part
//!   is fed so, not only a joist: a sheet or a beam slid onto what bears it, from up to its length and a put's reach
//!   off in any direction, bounded by the sweep and the support rule, not by its kind.
//!
//! - **An assembly's facts** (#5374, E209): what its empty places wait on ([`sim::structure::F_WAITS`]), its braced
//!   places ([`sim::structure::F_BRACED`]) and what keeps each filled place filled ([`sim::structure::F_KEEPS`],
//!   #5453), one entry, written in the same part as each change to its places, a take,
//!   an unseat, a raise into or a lowering out of a place, a seating ([`Assembly::waits_written`]; `crate::engine` adds
//!   it to a lone holder's lay-down and a retiring holder's set-down), its value computed again at that part's commit
//!   from the world as it is then ([`waits_at_commit`]), so a part for the same assembly committed meanwhile never
//!   leaves it stale; and, for every assembly whose fields are absent or differ, at the start
//!   ([`Assembly::start_waits`]) and right after a creator's edit ([`Assembly::facts`]), each assembly's entry a part
//!   of its own.
//! - **A put's joins** (E209, [`default_joins`]): every joint its plan lists between the place and a filled one,
//!   whichever of the two lists it; joins named by hand (`--joins`) stay as named.
//!
//! Not here: the gathering walk (each Soul walks to its end), a procedure or blueprint; a straight set-in is not swept
//! (a sheet raised from under its joists passes through them: it waits for the hand-up).

mod admit;
mod feed;
pub(crate) mod over;
mod put_in;
mod returns;
pub(crate) mod search;
mod settling;
mod skips;
mod ways;
pub use admit::*;
pub use feed::*;
use over::on_legs;
pub(crate) use skips::*;
pub use ways::*;

use std::collections::BTreeMap;

use crate::engine::metres;
use replica::edit::CUTS_OFF;
use replica::effects::{Actor, Cause, Effect, Header, Refusal};
use replica::encode::Name;
use replica::ids::{Id, Minter};
use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Vec3};
use replica::time::Micros;
use replica::tree::{Rules, Tree};
use replica::world_model::{Audience, show};
use sim::activity::carry::grips::{self, Grip};
use sim::activity::carry::{
    Carry, Fixed, GRIP_REACH, HEIGHT, Holder, Load, NoLift, OffGrip, between, yaw_toward,
};
use sim::activity::seating::{Seating, Target};
use sim::activity::{Activities, Tested};
use sim::ground::scene::{Room, slot_points, xform_to};
use sim::structure::Structure;

type R<T> = Result<T, Refusal>;

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// How far the part may be from the middle of its two carriers, along the ground, µm: its middle when it lies, its
/// origin when it stands.
pub const GRASP: i64 = 1_500_000;
/// How far, along the ground, the crew's node may be from where the part goes when it is put: the set-in track is
/// short and straight, not a way to move a part across the world.
pub const PUT_REACH: i64 = 1_000_000;
/// How far on the plan a set-in must move its part before any carrier walks with it, µm: a tick's step. Under it the
/// part is set in between carriers who stand (a frame lowered into its slot, a cloth raised onto its rails), but one a
/// few centimetres out of reach where it ends, who steps toward its hold ([`step_in`]).
pub const WALK_LEAST: i64 = 50_000;
/// How long before its set-in track ends a carrier walking beside the part is where it stands at the end, µs: two
/// ticks, so the seating's commit finds every body at rest.
const WALK_EARLY: Micros = 100_000;
/// The set-in track's pace, µm a second, and its shortest time (#5067: a part set in, or unseated out of its slot, at
/// a crew's pace, never in a quarter of a second): `distance / 0.4 m/s`, at least 0.6 s, in whole ticks.
pub const SET_IN_PACE: i64 = 400_000;
pub const SET_IN_LEAST: Micros = 600_000;

/// How long a set-in (or an unseat's way out, or a set-in's way back) that moves its crew's node `far` µm takes, µs:
/// at [`SET_IN_PACE`], at least [`SET_IN_LEAST`], in whole ticks.
pub fn set_in_time(far: i64) -> Micros {
    let tick = i128::from(sim::activity::carry::HOIST_TICK);
    let us = (i128::from(far.max(0)) * 1_000_000 / i128::from(SET_IN_PACE))
        .max(i128::from(SET_IN_LEAST));
    i64::try_from((us + tick - 1) / tick * tick).unwrap_or(Micros::MAX)
}

/// How far apart two points are, µm.
fn dist(a: Vec3, b: Vec3) -> i64 {
    let d = |p: i64, q: i64| i128::from(p - q).pow(2);
    i64::try_from((d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)).isqrt()).unwrap_or(i64::MAX)
}

/// Which step a part of entries is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A generic carry lift, admitted through the same canonical and ground-map transaction.
    GenericLift,
    /// The final generic lower transfer; intermediate motion remains on its existing track.
    GenericLanding,
    /// A landing judged only, never written (#7353): the guard's verdict on a load set down at a place, asked before
    /// it goes down, so it never rests where its landing would be refused.
    Probe,
    /// Several crews' lifts of one tick, prepared and written as one part with one map (#7128).
    Together,
    Taken,
    Seated,
    /// A seating owned by one explicit request, even across checker retries.
    ExplicitPut,
    /// A lone holder's frame laid down beside its bay (0.135 A2's third review).
    Laid,
    /// A retiring last holder's structure set down, its kept hold's node removed (0.135 A2, after review nine).
    Retired,
    /// A load that hung in the air with nobody at it brought down (#9493): `activity` is the load itself.
    LetDown,
    /// The step of a joined build that stood still, done by the world: `activity` is the build.
    Forced,
}

impl Step {
    pub(crate) fn seating(self) -> bool {
        matches!(self, Self::Seated | Self::ExplicitPut)
    }

    /// Whether it ends what a crew or a load is in the middle of (#10418): the load comes to rest. Not one that begins it.
    pub(crate) fn ends(self) -> bool {
        !matches!(
            self,
            Self::GenericLift | Self::Together | Self::Taken | Self::Probe
        )
    }

    /// Whether it goes where that was chosen as it was asked for, whatever came to lie there since (#10418). A landing
    /// and a load let down are looked at again as they are written, and choose anew.
    pub(crate) fn keeps_its_place(self) -> bool {
        self.ends() && !matches!(self, Self::GenericLanding | Self::LetDown | Self::Forced)
    }
}

/// A take or a seating, to be committed through the walkers' maps: its intent and Soul, its crew, its entries.
#[derive(Clone, Debug)]
pub struct Ready {
    pub by: Option<(Id, Id)>,
    pub activity: Id,
    pub step: Step,
    pub effects: Vec<Effect>,
    /// The bodies holding the load of a lift or landing as it was prepared (#7128): its guard does not judge them,
    /// who stand where they hold and step out once it is down. None for a take or seating.
    pub holders: Vec<Id>,
}

impl Ready {
    /// The real request whose terminal answer follows this commit, if this is not autonomous recovery.
    pub fn answer_intent(&self) -> Option<Id> {
        self.by.map(|by| by.0)
    }

    /// The same geometry the replica commits, including the crew that makes a load carried. Assembly fact sets
    /// do not change geometry; remove them individually so a mixed effect keeps its transfers and other changes.
    pub fn town_part(&self) -> Vec<Effect> {
        use replica::effects::{Body, Change};
        self.effects
            .iter()
            .filter_map(|effect| {
                let mut effect = effect.clone();
                if let Body::Changes(changes) = &mut effect.body {
                    changes.retain(
                        |c| !matches!(&c.change, Change::Set { field, .. } if is_fact(*field)),
                    );
                    if changes.is_empty() {
                        return None;
                    }
                }
                Some(effect)
            })
            .collect()
    }
}

/// A crew setting its part in: where it goes, when the track ends, whose intent asked, its crew's reach, and the
/// track its node is on and where that ends, to stop it there if the seating is refused.
#[derive(Clone, Debug)]
pub struct Setting {
    pub part: Id,
    // #8414: the last jointly admitted sample, including any controller catch-up steps.
    pub(crate) checked: (Micros, (Vec3, Quat)),
    /// The first refusal of a step of it, with what that was tested against (#8717).
    pub(crate) blocked: Option<Stated>,
    /// Whether its last step on the way back was refused: it stands until what is in its way leaves.
    pub(crate) halted: bool,
    pub(crate) explicit: bool,
    /// An explicit fit returning to its carriers. Only uninterrupted refusals count.
    pub(crate) refused_return: Option<(Micros, Stated)>,
    /// Only the optional landing retry is paced, never the return itself.
    pub(crate) retry_rest: Micros,
    /// Only these installations can be stopped if a direct rest becomes necessary.
    pub(crate) returning_walks: BTreeMap<Id, u64>,
    target: Target,
    due: Micros,
    pub by: (Id, Id),
    pub ground: Id,
    reach: i64,
    /// How high its crew's feet are on `ground` ([`feet_of`]): its seating is judged from there at the track's end.
    feet: i64,
    /// Where the set-in track started (the crew's node between its carriers) and when, and where it ends: the node's
    /// pose that has the part, in its slot as it is held, exactly where it is seated (#5067). Its samples go from one to
    /// the other a tick at a time, the position in a straight line and the turn blended (`carry::between`).
    pub start: (Vec3, Quat),
    t0: Micros,
    pub end: (Vec3, Quat),
    /// Between its carriers along the ground when the put was asked, µm: the carry's span when it starts again.
    pub span: i64,
    /// A fed set-in's turn ([`Feed`]): the node raised to here, at this time, before it slides to `end`. None for a
    /// straight set-in.
    pub via: Option<((Vec3, Quat), Micros)>,
    /// Whether a fed set-in slides first, to `via`, and is lowered from there to `end` ([`Fed::lowers`]).
    lowers: bool,
    /// The turns of the track before `via`, each with when the node is there: of a part's way out of its place, which
    /// runs this track backwards (#8511, [`Assembly::withdraw`]), and of a fed part's way up in steps (#9142,
    /// [`Fed::before`]).
    pub(crate) pre: Vec<((Vec3, Quat), Micros)>,
    /// The carriers a fed set-in's slide takes out of reach, and when each lets go (the part borne from then on).
    pub fed: Vec<(Id, Micros)>,
    /// #9131: the members apart from the crew who take hold on a fed set-in's way ([`Fed::takes`]): each one's grip
    /// in the node's frame, when it takes it and when it lets go again, if it does.
    pub taken: Vec<(Id, Vec3, Micros, Option<Micros>)>,
    /// #9142: how far over `feet` each of them who holds the part as its way ends reaches ([`reach_of`]).
    above: Vec<(Id, i64)>,
    /// Whether the walks beside a fed part's slide have been started ([`Assembly::slides`]), on the way back the walks
    /// back beside it ([`Assembly::slides_back`]).
    walked: bool,
    /// The steps off the part's line of those who let go ([`STEP_ASIDE`], [`Assembly::asides`]).
    asides: Vec<Aside>,
    /// A blocked return preserves the slide time and both interrupted walks.
    paused: Option<(Micros, Vec<Walk>)>,
    /// #7794: who stands in its carriers' way while it is paused, if a body does.
    paused_by: Option<Id>,
    /// Its carriers where its track started, every one within reach of its hold there (#5067): they stay within reach.
    /// Not those walked to their places (#5528): the world carries each there, into reach, along its walk.
    pub holding: Vec<Id>,
    /// Its carriers who walk beside the part on the track, each from where it stood to where it stands at the end.
    pub walks: Vec<Walk>,
}

impl Setting {
    /// Whether `body` is one of its carriers: one who stands, walks beside the part or steps off its line.
    fn carries(&self, body: Id) -> bool {
        let walks = self.asides.iter().map(|a| &a.walk).chain(&self.walks);
        self.holding.contains(&body) || walks.into_iter().any(|w| w.body == body)
    }
}

/// A carrier of a fed part stepping off its line where it let go ([`STEP_ASIDE`]): its walk, when it sets off and when
/// it is there (µs, the world's clock on the way in), whether it has set off, and whether it has turned back (the
/// set-in stopped: it steps back onto the line as the way back passes the time it stepped off, so it is there to take
/// its hold again when its part comes back within its reach).
#[derive(Clone, Debug)]
struct Aside {
    walk: Walk,
    at: Micros,
    there: Micros,
    out: bool,
    back: bool,
}

/// The steps of `asides` due by `now` on the way in, each once ([`Assembly::asides`]).
fn steps_out(asides: &mut [Aside], now: Micros) -> Vec<Walk> {
    let mut out = Vec::new();
    for a in asides.iter_mut().filter(|a| !a.out && a.at <= now) {
        a.out = true;
        out.push(a.walk);
    }
    out
}

/// The steps back onto the line of `asides` due on a way back that is now where the way in was at `replay`: each step
/// taken, once, as `replay` passes the time it was there, at its own pace, so it is back by the time it set off. A step
/// never taken is never taken back.
fn steps_back(asides: &mut [Aside], replay: Micros) -> Vec<Walk> {
    let mut out = Vec::new();
    for a in asides
        .iter_mut()
        .filter(|a| a.out && !a.back && replay <= a.there)
    {
        a.back = true;
        out.push(Walk {
            body: a.walk.body,
            from: a.walk.to,
            to: a.walk.from,
            speed: a.walk.speed,
        });
    }
    out
}

/// Kinds that request the held geometry whose movement is not admitted yet (#5521).
/// Presence closes the gate even for malformed custom data; no library kind is special.
pub fn held_box_kinds(entries: &replica::rules::json::Value) -> std::collections::BTreeSet<String> {
    entries
        .obj()
        .unwrap_or(&[])
        .iter()
        .filter_map(|(_, e)| {
            e.get("geometry")?.get("held_mm")?;
            Some(e.get("kind")?.str()?.to_owned())
        })
        .collect()
}

/// The kinds that are closed containers ([`crate::closed::Closed::closes`]): what is in one is kept from the public,
/// so a refusal never names it (#8717).
pub fn closed_kinds(entries: &replica::rules::json::Value) -> std::collections::BTreeSet<String> {
    let entries = entries.obj().unwrap_or(&[]);
    let kind = |e: &replica::rules::json::Value| Some(e.get("kind")?.str()?.to_owned());
    let has = |k: &str| entries.iter().any(|(_, e)| kind(e).as_deref() == Some(k));
    entries
        .iter()
        .filter(|(_, e)| crate::closed::Closed::closes(e))
        .filter_map(|(_, e)| kind(e))
        .chain(crate::closed::kept::closed(has))
        .collect()
}

/// A stored box closes movement independently of the kind's current entry, including malformed values.
pub fn stored_held_box(tree: &Tree, part: Id) -> bool {
    tree.handle(part)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.fields().contains_key(&replica::kinds::solid::F_HELD_BOX))
}

/// A refused new held-box track must leave an executable way to release its crew.
pub fn held_way_unproven(activity: Id, held: bool, standing: Option<Id>) -> Refusal {
    let next = if held {
        "carry:set-down"
    } else {
        "activity:leave"
    };
    let next = match standing {
        Some(part) => format!("part:unseat {} {}", show(activity), show(part)),
        None => format!("{next} {}", show(activity)),
    };
    refusal(
        "part.way-unproven",
        format!("held-box motion is not admitted; next: {next}"),
    )
}

/// Stored geometry on an existing standing hold has no proved release yet. Keep that limitation visible;
/// Leave cannot be advertised when it would remove the part's support.
pub fn held_part_unproven(
    tree: &Tree,
    activity: Id,
    part: Id,
    held: bool,
    standing: Option<Id>,
) -> Refusal {
    if stored_held_box(tree, part)
        && tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| n.parent() == Some(part))
    {
        return refusal(
            "part.way-unproven",
            "held-box motion is not admitted; the standing part remains supported, but its stored held geometry has no proved release",
        );
    }
    held_way_unproven(activity, held, standing)
}

/// The crews' seating in a running world.
pub struct Assembly {
    /// Kinds whose held-box tracks stay closed until every reader and sweep is proved.
    pub held_boxes: std::collections::BTreeSet<String>,
    /// The kinds that are closed containers ([`closed_kinds`]).
    pub closed: std::collections::BTreeSet<String>,
    seating: Seating,
    /// The kinds a slot seats turned either way ([`symmetric_kinds`]).
    pub symmetric: std::collections::BTreeSet<String>,
    /// The turn each slot that declares one seats its part at ([`slot_turns`]).
    pub slot_turns: BTreeMap<(String, u64), i64>,
    /// The part each crew holds in its slot, taken and committed (or waiting to be).
    pub held: BTreeMap<Id, Id>,
    pub(crate) approaches: BTreeMap<Id, Admitted>,
    /// What each crew's last refused put was tested against, with that refusal (#8717, [`Assembly::state`]).
    stated: BTreeMap<Id, Stated>,
    /// Each crew's search for where its set-in would be admitted (#9186, [`Assembly::look`]), and whose turn it is.
    searches: BTreeMap<Id, Search>,
    /// The same for where a crew the world brings there feeds its part from (#6034).
    feeds: BTreeMap<Id, Search>,
    /// Where each crew stood when its part could not go in from there (#9142).
    not_from: BTreeMap<Id, NotFrom>,
    turns: Turns,
    /// The crew whose last put searched, and the answers kept ([`Assembly::kept_put`]).
    searched: Option<Id>,
    kept: BTreeMap<Id, Kept>,
    /// The crews that cannot go on (#8717 part 1b, [`Assembly::stalls`]).
    stalls: Stalls,
    /// The places passed over, by plan and place ([`Assembly::skip`]).
    skipped: BTreeMap<(Id, u64), Skipped>,
    /// How often each place with no way to it was tried again for the time that had passed, and nothing else, since
    /// something last changed for it (#9142, [`minutes_after`]). In memory only.
    rounds: BTreeMap<(Id, u64), u32>,
    /// How often a part was lifted for each empty place and set down again by the world itself before any fit began
    /// (#9202, [`Assembly::fell_short`]). In memory only.
    set_downs: BTreeMap<(Id, u64), u32>,
    /// Each crew whose carriers have not all come to their places by its part (#8717, [`Assembly::settling`]).
    sent: BTreeMap<Id, Settling>,
    setting: BTreeMap<Id, Setting>,
    /// Seatings written at their track's end and waiting for their commit.
    committing: BTreeMap<Id, Setting>,
    /// Takes and seatings waiting for their commit, in order.
    pub ready: Vec<Ready>,
    /// Seatings refused when their track ended: the intent, its Soul and why.
    pub refused: Vec<(Id, Id, Refusal)>,
    /// Seatings refused at their track's end or at their commit, by crew: to be stopped ([`Assembly::stop`]).
    pub stopped: Vec<(Id, Setting)>,
    /// Entries written at a track's end (the node at rest at the slot), by intent and Soul, for the engine to send.
    pub moved: Vec<((Id, Id), Vec<Effect>)>,
    /// Crews' nodes going back to where their set-in started: the setting, when each gets there, and where and when
    /// its way back began.
    returning: BTreeMap<Id, (Setting, Micros, (Vec3, Quat), Micros)>,
    /// Whether the start's pass over the bays' waits ran ([`Assembly::start_waits`]).
    waits_started: bool,
    /// Where a carrier ended that a part seated in a place would have shut in (#11574), by plan and place, with how many
    /// parts the plan held then and when that was: no crew ends there, or where one walks straight to from there, while
    /// it holds as many, for [`TRIED_AGAIN_AFTER`]: what else shut it in may have been moved by then. Learned when the
    /// world refuses the seating ([`Assembly::would_shut_in`]). In memory only.
    shut_in: BTreeMap<(Id, u64), (usize, Vec<ShutIn>)>,
}

/// What slot `slot` of `node` holds on `tree`, if anything (#5373).
pub fn in_slot(tree: &Tree, node: Id, slot: u64) -> Option<Id> {
    let h = tree.handle(node)?;
    tree.children(h)?
        .iter()
        .filter_map(|c| tree.node(*c))
        .find(|n| n.slot() == Some(slot))
        .map(|n| n.id())
}

fn kind_of(tree: &Tree, id: Id) -> R<Name> {
    tree.handle(id)
        .and_then(|h| tree.node(h))
        .map(|n| n.kind().clone())
        .ok_or_else(|| refusal("part-missing", show(id)))
}

/// `reach.too-high` when a part `above` µm over its carriers' feet is beyond their standing `reach`.
fn within_reach(above: i64, reach: i64) -> R<()> {
    if above > reach {
        return Err(refusal(
            "reach.too-high",
            format!("{above} µm above its carriers' feet, standing reach {reach} µm"),
        ));
    }
    Ok(())
}

/// #9142: how far over its crew's feet a part may be seated, µm: as high as the crew reaches (`crew`), or as the
/// highest of those apart from it who hold the part there (`above`, each its own). Nobody above holds it: the crew's.
pub(crate) fn reach_of(crew: i64, above: &[(Id, i64)]) -> i64 {
    above.iter().map(|a| a.1).fold(crew, i64::max)
}

/// How high a crew stands on its ground, µm (#9963): the middle of its two `ends`' feet among `carriers`, as a take
/// counts it. The height of a place is counted from there, on a floor upstairs, a hill or between two levels alike;
/// that each carrier reaches its own hold from its own feet is [`out_of_reach`]'s.
fn feet_of(carriers: &[Carrier], ends: [Id; 2]) -> i64 {
    let of = |b: Id| carriers.iter().find(|c| c.body == b).map(|c| c.feet.y);
    match ends.map(of) {
        [Some(front), Some(back)] => (front + back) / 2,
        [Some(one), None] | [None, Some(one)] => one,
        [None, None] => 0,
    }
}

/// A carrier holding a crew's part, for the reach of its grip (#5067 item 3): its body, where its feet are on the crew's
/// ground, its standing reach, and where it holds the part in the crew's node's frame (µm).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carrier {
    pub body: Id,
    pub feet: Vec3,
    pub reach: i64,
    /// How much farther than [`GRIP_REACH`] it reaches on the plan, being wider than most (#6521), µm.
    pub more: i64,
    pub grip: Vec3,
    /// Both contact points in the same frame, when its grip's entry authors them ([`authored_hands`]). Admission
    /// checks each, not just their middle.
    pub hands: Option<[Vec3; 2]>,
}

impl Carrier {
    /// How far from its feet it reaches a hold on the plan, µm: from its edge as far as any (#6521), so a wider one from
    /// farther off.
    pub(crate) fn plan_reach(&self) -> i64 {
        GRIP_REACH + self.more
    }

    /// The hands its grip takes (#8800), as the hold it is said to have does ([`grips::Hold::needs`]).
    pub fn needs(&self) -> usize {
        self.hands.map_or(2, grips::hands_of)
    }
}

/// The name of a refusal for a way that is not clear. Written here and nowhere else in the engine's source but where
/// [`tests::a_blocked_way_is_named_in_one_place`] lists it (#8717).
pub const WAY_BLOCKED: &str = "part.way-blocked";
/// Whether a part with no clear track into or out of its place is refused (#8511): on where the world is served
/// with `WORLDD_WAY_REFUSES=1`, else off. A part that has a clear track always takes it (straight; up, across and
/// down; held off its carriers' middle; fed). One that has none is refused `part.way-blocked` when this is on, naming
/// what is in the way, and stays where it is; when it is off it moves straight, as before #8511, and the world says
/// so each time ([`way_unclear`]). It goes on for good once a part can be fed out of its place, and one as wide as
/// its supports are apart fed in, with its crew walking beside it.
pub fn way_refuses() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WORLDD_WAY_REFUSES").is_some_and(|v| v == "1"))
}

/// The world's line for a part moved with no clear track ([`way_refuses`] off): which way (`in` or `out`), the part,
/// and what it passes through. Never silent: a served test holds the list of these.
pub fn way_unclear(dir: &str, part: Id, words: &str) {
    eprintln!("worldd: no clear way {dir}: {} {words}", show(part));
}

/// A refusal with what it was tested against, stated where it is made (#8717): the fact is never read back from the
/// refusal's name or words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stated {
    pub refusal: Refusal,
    pub tested: Option<Tested>,
}

/// A refusal whose check says nothing of what it was tested against (#8717): it states no fact.
impl From<Refusal> for Stated {
    fn from(refusal: Refusal) -> Self {
        Stated {
            refusal,
            tested: None,
        }
    }
}

/// The name of a refusal for a place somebody stands in (#8717).
pub(crate) const OCCUPIED: &str = "site.occupied";

/// A refusal `name` for `body` being in the way (#8717): `words` say it of the body's id. A body in a closed container
/// is never named: the outermost such container (of a kind in `closed`) is, as a thing at rest.
pub(crate) fn in_the_way(
    name: &'static str,
    tree: &Tree,
    closed: &std::collections::BTreeSet<String>,
    body: Id,
    words: impl FnOnce(String) -> String,
) -> Stated {
    let shown = crate::engine::shown_as(tree, Some(closed), body);
    let tested = if shown == body {
        Tested::Body(body)
    } else {
        Tested::AtRest {
            thing: Some(shown),
            loose: false,
        }
    };
    Stated {
        refusal: refusal(name, words(show(shown))),
        tested: Some(tested),
    }
}

/// Where a thing was when a place was passed over for it: its parent, its slot and its pose there.
pub(crate) type Rested = (Option<Id>, Option<u64>, Vec3, Quat);

/// Things that lie in the way of something, each with where it lay as that was read.
pub(crate) type Watched = Vec<(Id, Option<Rested>)>;

/// The boxes a thing stands in the way with, in its own frame: its corners on the plan and its height span each.
type Shape = Vec<([[i64; 2]; 4], i64, i64)>;

fn shape(tree: &Tree, thing: Id) -> Option<Shape> {
    let h = tree.handle(thing)?;
    let boxes = sim::ground::scene::solids_under(tree, h, h).ok()?;
    Some(boxes.iter().map(|b| (b.ring, b.y0, b.y1)).collect())
}

/// #9242: what nobody can carry and a place is passed over for, each with its [`Shape`] then. Nothing says that the way
/// past it is free but a change of it: one that is moved or gone is seen on each pass, and for one that stands there
/// changed (a wall made lower, a gate opened) somebody looks every minute. Nobody lifts a part to find out.
struct Stands {
    shapes: Vec<(Id, Option<Shape>)>,
    /// When it is looked at next, and from when on a part is lifted for a change that was seen.
    look: Micros,
    from: Micros,
    changed: bool,
}

impl Stands {
    /// What is so at a place passed over at `now`, tried again `rounds` times for a change of this kind: with each, a part
    /// is lifted later, for something may go on changing its shape for good.
    fn new(tree: &Tree, things: impl IntoIterator<Item = Id>, rounds: u32, now: Micros) -> Self {
        Self {
            shapes: things.into_iter().map(|t| (t, shape(tree, t))).collect(),
            look: now + TRIED_AGAIN_AFTER,
            from: now + minutes_after(rounds) * TRIED_AGAIN_AFTER,
            changed: false,
        }
    }

    /// Whether one of them had another shape at the last look, and a part may be lifted for it.
    fn changed(&mut self, tree: &Tree, now: Micros) -> bool {
        if now >= self.look {
            self.look = now + TRIED_AGAIN_AFTER;
            self.changed = (self.shapes.iter()).any(|(t, was)| shape(tree, *t) != *was);
        }
        self.changed && now >= self.from
    }
}

/// Whether what `tested` says is in the way is known, and is nothing anybody could carry off. Where it could name
/// nothing, somebody may be able to.
fn stands_fixed(tested: Option<Tested>) -> bool {
    matches!(
        tested,
        Some(Tested::AtRest {
            thing: Some(_),
            loose: false
        })
    )
}

/// Whether `thing` is of a kind that is carried, whatever is in it or lies on it (#9242).
pub(crate) fn can_be_carried(tree: &Tree, thing: Id) -> bool {
    let node = tree.handle(thing).and_then(|h| tree.node(h));
    node.is_some_and(|n| replica::kinds::defined::carried_of(tree, n.kind().as_str(), n.fields()))
}

/// Whether somebody may carry `thing` out of the way of what is built in `plan`: nobody carries off what is in its place
/// there already (#9242).
pub(crate) fn may_go(tree: &Tree, plan: Id, thing: Id) -> bool {
    can_be_carried(tree, thing) && !is_of(tree, thing, plan)
}

/// `tested`, where a thing that nobody can carry reads as loose for what is in it or lies on it: an assembly that stands, a
/// table with something on it. It stands fixed, and so does what is in its place in `plan` (#9242).
pub(crate) fn as_it_stands(tree: &Tree, plan: Id, tested: Option<Tested>) -> Option<Tested> {
    // (a world always knows which of its kinds are carried)
    let kinds = !tree.carried_kinds().is_empty();
    let for_others = |thing: Id| kinds && !can_be_carried(tree, thing);
    match tested {
        Some(Tested::AtRest { thing, loose }) => Some(Tested::AtRest {
            thing,
            loose: loose && !thing.is_some_and(|t| is_of(tree, t, plan) || for_others(t)),
        }),
        other => other,
    }
}

/// `thing`, then what it is in a place of, and what that is in a place of, and so on.
fn holders(tree: &Tree, thing: Id) -> impl Iterator<Item = Id> {
    std::iter::successors(Some(thing), move |id| {
        let node = tree.node(tree.handle(*id)?)?;
        node.parent().filter(|_| node.slot().is_some())
    })
}

/// Whether `thing` is `plan` or a part in its places, or in theirs.
pub(crate) fn is_of(tree: &Tree, thing: Id, plan: Id) -> bool {
    holders(tree, thing).any(|id| id == plan)
}

/// `tested`, as those who build `plan` are told it (#9242): a part in its place there is nothing for anybody to move, nor
/// is what they build, so neither is named. What is in a place elsewhere and is not carried by itself is out of the way
/// only with all that it stands in: that is named.
pub(crate) fn to_move(tree: &Tree, plan: Id, tested: Option<Tested>) -> Option<Tested> {
    let Some(Tested::AtRest {
        thing: Some(t),
        loose,
    }) = tested
    else {
        return tested;
    };
    let ours = is_of(tree, t, plan);
    let whole = match can_be_carried(tree, t) {
        true => t,
        false => holders(tree, t).last().unwrap_or(t),
    };
    Some(Tested::AtRest {
        thing: (!ours).then_some(whole),
        loose: loose && !ours && (whole == t || can_be_carried(tree, whole)),
    })
}

/// Who can do something about what nobody can carry.
pub(crate) const CREATOR_CAN: &str = "what nobody can carry, the world's creator can move";

/// A place passed over (#8717 part 1b): what the build says of it, the thing its fact names with where that was at the
/// refusing pass, and the joins of the build's members then. Kept in memory only.
struct Skipped {
    /// Only a witnessed foot on loose stock. Kept for the build that tried to
    /// lift it, never a reservation, never a reason to defer its next try.
    floor: Option<(Id, Id, Rested)>,
    said: Stated,
    thing: Option<(Id, Option<Rested>)>,
    /// #6503: all that lay in the way, where each lay as that was read: the place is tried again once any one of them is
    /// not there.
    also: Watched,
    joins: std::collections::BTreeSet<Id>,
    /// #8717 part 2: the body in the way, with where it stood on the pass the part's lowering began, as the body
    /// controller has it.
    stood: Option<(Id, Vec3)>,
    /// #8717: when it is tried again whatever has changed, where nothing's move is waited for.
    again: Option<Micros>,
    /// #6034: where its crew had no way there with its part, how many parts the plan held then: it is tried again once
    /// another place is filled or emptied, never on what its own set-down moved.
    filled: Option<usize>,
    /// #6034: what stood or lay about its way then.
    about: Option<About>,
    /// #9142: whether a crew of its own build has had the thing named in its hands since.
    lifted: bool,
    /// #9142: whether what was named or lay about is gone from there now by its own crew's doing alone.
    stepped: bool,
    /// #9142: the parts its crews had no way there with. Another like them may lie where there is one: empty where it is
    /// passed over for any part.
    no_way: std::collections::BTreeSet<Id>,
    /// #11082: each of those with what lay in its way: once that is in a place of the plan, it is brought there again.
    amid: Vec<(Id, Id)>,
    /// #11082: whether the body named said that it stays there: with nothing changed, it is tried again more and more seldom.
    stays: bool,
    /// #9242: whether it is tried again for the time that passes only because its build had nothing else to go on with
    /// ([`Assembly::goes_by_time`]): as seldom as one like that.
    alone: bool,
    /// #9242: what lay in the way and a crew of its own build has had in its hands since. Put back where it lay, it has not
    /// moved ([`put_back`]).
    had: std::collections::BTreeSet<Id>,
    /// #9242: what stands there that nobody can carry, where only that is in the way and no time is waited for.
    stands: Option<Stands>,
    /// #9242: where what is being built is in the way itself, how many parts it held then: once it holds more or fewer the
    /// place is tried again.
    own: Option<usize>,
}

impl Skipped {
    /// It says that it is for `minutes` of them, where it says a minute or another number of them.
    fn says_minutes(&mut self, minutes: i64) {
        let said = &mut self.said.refusal.detail;
        let waits = format!("{minutes} minutes have passed");
        if let Some((before, after)) = said.split_once(" minutes have passed") {
            let before = before.trim_end_matches(|c: char| c.is_ascii_digit());
            *said = format!("{before}{waits}{after}");
        } else {
            *said = said.replacen("a minute has passed", &waits, 1);
        }
    }
}

/// What may have shut a crew's way round (#6034), as it was when its place was passed over: the search names only what is
/// in the straight way. The place is tried again once one of these has moved.
#[derive(Debug)]
pub(crate) struct About {
    /// The things at rest near the way, where each lay.
    things: BTreeMap<Id, Option<Rested>>,
    /// The bodies that stood holding something, where each stood.
    bodies: Vec<(Id, Vec3)>,
    /// The parts the build's own crews hold or are putting down, its own first: none of their moves counts, and each is
    /// one of the things again once it lies on the ground.
    ours: std::collections::BTreeSet<Id>,
    /// The build's own members then, each body with its join (#9142).
    members: BTreeMap<Id, Id>,
    /// Whether other places of the plan wait for this one (#9142).
    awaited: bool,
    /// Whether it is tried again for the time that has passed, whatever the reason was tested against (#11485).
    timed: bool,
    moved: bool,
    /// When the place was passed over.
    since: Micros,
}

impl About {
    /// `part`, just asked down, and what lies or stands about its way `now`.
    pub(crate) fn new(
        tree: &Tree,
        part: Id,
        things: impl IntoIterator<Item = Id>,
        bodies: Vec<(Id, Vec3)>,
        now: Micros,
    ) -> Self {
        let things = things.into_iter().filter(|t| *t != part);
        Self {
            things: things.map(|t| (t, rested(tree, t))).collect(),
            bodies,
            ours: [part].into(),
            members: BTreeMap::new(),
            awaited: false,
            timed: false,
            moved: false,
            since: now,
        }
    }

    /// It, for a build with these `members`, each body with its join.
    pub(crate) fn of(self, members: BTreeMap<Id, Id>) -> Self {
        Self { members, ..self }
    }

    /// It, for a place that is tried again after a while too, also where nothing about it has moved.
    pub(crate) fn timed(self) -> Self {
        Self {
            timed: true,
            ..self
        }
    }

    /// It, for a place others of the plan wait for if so `awaited`.
    pub(crate) fn before(self, awaited: bool) -> Self {
        Self { awaited, ..self }
    }

    /// Whether nothing about the way can move: there are things, nobody can carry any of them, and no body stands there
    /// holding something (#9242).
    fn stands_fixed(&self, tree: &Tree) -> bool {
        // (a world always knows which of its kinds are carried)
        let known = !tree.carried_kinds().is_empty() && !self.things.is_empty();
        known && self.bodies.is_empty() && !self.things.keys().any(|t| can_be_carried(tree, *t))
    }

    /// Whether `body` was a member of the build then and is one still, by the `joins` it has now.
    fn member(&self, body: Id, joins: &std::collections::BTreeSet<Id>) -> bool {
        self.members.get(&body).is_some_and(|j| joins.contains(j))
    }

    /// Whether one of its own members who stood holding something stands elsewhere.
    fn stepped(
        &self,
        joins: &std::collections::BTreeSet<Id>,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
    ) -> bool {
        (self.bodies.iter()).any(|&(b, was)| self.member(b, joins) && moved_off(was, body_at(b)))
    }

    #[cfg(test)]
    pub(crate) fn watched(&self) -> Vec<Id> {
        self.things.keys().copied().collect()
    }

    /// A crew of the build has `part` in its hands, or is about to: its move of it does not count, however short it is.
    fn lifted(&mut self, part: Id) {
        if self.things.remove(&part).is_some() {
            self.ours.insert(part);
        }
    }

    /// Whether one of them has moved since, but by the crews of `plan`, and but for its members, by its `joins` now.
    fn moved(
        &mut self,
        tree: &Tree,
        plan: Id,
        joins: &std::collections::BTreeSet<Id>,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
    ) -> bool {
        let holder = |t: Id| tree.node(tree.handle(t)?)?.parent();
        let ground = tree
            .handle(plan)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        let down: Vec<Id> = (self.ours.iter().copied())
            .filter(|t| holder(*t).is_some() && holder(*t) == ground)
            .collect();
        for t in down {
            self.ours.remove(&t);
            self.things.insert(t, rested(tree, t));
        }
        let mut taken = Vec::new();
        for (t, was) in &self.things {
            if rested(tree, *t) != *was {
                match holder(*t).and_then(|a| crate::engine::goal_of(tree, a)) {
                    Some((p, _)) if p == plan => taken.push(*t),
                    _ => self.moved = true,
                }
            }
        }
        for t in taken {
            self.things.remove(&t);
            self.ours.insert(t);
        }
        let left = (self.bodies.iter())
            .any(|&(b, was)| !self.member(b, joins) && moved_off(was, body_at(b)));
        self.moved |= left;
        self.moved
    }
}

/// How long after a place is passed over for want of a way something that has moved about it may have it tried again,
/// at the soonest, µs (#6034).
const TRIED_AFTER_A_MOVE: Micros = 3_000_000;

/// How many of `plan`'s places hold a part.
pub(crate) fn filled(tree: &Tree, plan: Id) -> usize {
    let held = tree.handle(plan).and_then(|h| tree.children(h));
    let placed = |c: &&replica::tree::Handle| tree.node(**c).is_some_and(|n| n.slot().is_some());
    held.into_iter().flatten().filter(placed).count()
}

/// #8717 part 2: how far the body in the way of a passed-over place walks before the place is tried again, µm.
pub(crate) const MOVED_OFF: i64 = 100_000;

/// Whether a body that stood in the way at `was` is out of it now, at `now` or gone: the one rule for trying again what
/// it kept a build from (#8717 part 2, #9185).
pub(crate) fn moved_off(was: Vec3, now: Option<Vec3>) -> bool {
    now.is_none_or(|now| sim::reach::flat([now.x, now.z], [was.x, was.z]) >= MOVED_OFF)
}

/// Whether `thing` is in a place of another: a part that is where it belongs.
fn rides_slot(tree: &Tree, thing: Option<Id>) -> bool {
    let node = thing.and_then(|t| tree.node(tree.handle(t)?));
    node.is_some_and(|n| n.slot().is_some())
}

pub(crate) fn rested(tree: &Tree, thing: Id) -> Option<Rested> {
    let n = tree.node(tree.handle(thing)?)?;
    let p = n.place()?;
    Some((n.parent(), n.slot(), p.position, p.orientation))
}

/// #9242: whether a thing that lay at `was` lies there again `now`, as near as a crew puts it back.
fn put_back(now: Option<Rested>, was: Option<Rested>) -> bool {
    now.zip(was).is_some_and(|(now, was)| {
        let off = sim::reach::flat([now.2.x, now.2.z], [was.2.x, was.2.z]);
        (now.0, now.1) == (was.0, was.1) && off <= sim::activity::carry::ORIGIN_NEAR
    })
}

/// A crew that holds its part and has a carrier still on its way to its place by it (#8717): since when, and what the
/// build says of that once it says it.
#[derive(Default)]
struct Settling {
    // One count per follower. A carrier who arrives or takes its own act drops out.
    gaps: BTreeMap<Id, (i64, Micros)>,
    orders: BTreeMap<Id, (Id, Vec3)>,
    // A failed order is checked once, even if nobody was in its way.
    failures: BTreeMap<Id, Option<(Id, Vec3)>>,
    said: Option<SettlingWait>,
}

struct SettlingWait {
    mover: Id,
    since: Micros,
    near: Option<(Id, Vec3)>,
    statement: Stated,
}

impl Settling {
    fn observe(&mut self, gaps: &[(Id, i64)], nearer: i64, now: Micros) -> Option<(Id, Micros)> {
        self.gaps
            .retain(|body, _| gaps.iter().any(|(id, _)| id == body));
        for &(id, gap) in gaps {
            let best = self.gaps.entry(id).or_insert((gap, now));
            if gap <= best.0 - nearer {
                *best = (gap, now);
            }
        }
        let first = self.gaps.iter().map(|(&id, &(_, since))| (since, id)).min();
        if self
            .said
            .as_ref()
            .is_some_and(|w| Some((w.since, w.mover)) != first)
        {
            self.said = None;
        }
        first.map(|(since, id)| (id, now - since))
    }
}

/// The one place a way that is not clear is refused ([`WAY_BLOCKED`], #8717), with what it was tested against
/// (`tested`: None where the check cannot say). `words` name a body only where a body is the cause.
pub fn way_blocked(tested: Option<Tested>, words: impl Into<String>) -> Stated {
    Stated {
        refusal: refusal(WAY_BLOCKED, words),
        tested,
    }
}

/// What a pass that is not clear states (#8717), where both facts are in hand. `fixed`: the ground, fixed geometry or
/// a thing at rest stops it, `met` the thing where one child of the ground does. `read`: the bodies round it were
/// read; `body`: the one in the way, with the closed container it is in, if any. A thing at rest is stated first, and
/// "no body" is said only when the bodies were read and none is in the way. A body in a closed container is never
/// named: the container is, as a thing in the way. The walker is the one that moves and is never the cause.
pub(crate) fn pass_stated(
    walker: Id,
    fixed: bool,
    met: Option<(Id, bool)>,
    read: bool,
    body: Option<(Id, Option<Id>)>,
) -> Stated {
    let walker = show(walker);
    match (fixed, body) {
        (true, _) => {
            let what = match met {
                Some((thing, true)) => {
                    format!("{} is in its way and can be carried away", show(thing))
                }
                Some((thing, false)) => format!("{} is in its way", show(thing)),
                None => "the ground or a thing at rest is in its way".to_owned(),
            };
            let none = if read && body.is_none() {
                ", no body"
            } else {
                ""
            };
            way_blocked(
                Some(Tested::AtRest {
                    thing: met.map(|m| m.0),
                    loose: met.is_some_and(|m| m.1),
                }),
                format!("{walker} needs room to pass: {what}{none}"),
            )
        }
        (false, Some((_, Some(container)))) => way_blocked(
            Some(Tested::AtRest {
                thing: Some(container),
                loose: false,
            }),
            format!(
                "{walker} needs room to pass: {} is in its way",
                show(container)
            ),
        ),
        (false, Some((body, None))) => way_blocked(
            Some(Tested::Body(body)),
            format!("{walker} needs room to pass {}", show(body)),
        ),
        // The bodies round it could not be read: no fact is stated.
        (false, None) => way_blocked(None, format!("{walker} needs room to pass")),
    }
}

/// The thing at rest on `ground` that a move meets, and whether its kind can be carried away (#8717). `meets`: whether
/// the move meets one of the boxes given, as its own check has it (a body's straight walk, [`walk_clear`]; a part's
/// way, [`Feed::meets`]). Of the ground's children, each read as the ground's own scene reads it
/// ([`sim::ground::scene::Scene::of_child`], a box over the ground under it as [`Fixed::of`] has it), the one with the
/// lowest id. None where no one child's boxes stop the move (the ground itself, a building's floor, a part seated in a
/// slot): the refusal then names no thing. It names; it admits nothing.
pub(crate) fn met_at_rest(
    tree: &Tree,
    ground: Id,
    meets: &dyn Fn(&Fixed) -> bool,
) -> Option<(Id, bool)> {
    met_among(&at_rest(tree, ground), meets)
}

/// As [`met_at_rest`], every such thing, by id (#6503).
pub(crate) fn all_met_at_rest(
    tree: &Tree,
    ground: Id,
    meets: &dyn Fn(&Fixed) -> bool,
) -> Vec<(Id, bool)> {
    let things = at_rest(tree, ground);
    let met = things.iter().filter(|t| meets(&t.boxes));
    let mut met: Vec<_> = met.map(|t| (t.id, t.loose)).collect();
    met.sort_unstable();
    met
}

/// A thing at rest on a ground: its boxes, and whether it can be carried away.
struct AtRest {
    id: Id,
    loose: bool,
    boxes: Fixed,
}

/// Those `meets` meets one of: the least by id, and whether it can be carried away.
fn met_among(things: &[AtRest], meets: &dyn Fn(&Fixed) -> bool) -> Option<(Id, bool)> {
    let met = things.iter().filter(|t| meets(&t.boxes));
    met.min_by_key(|t| t.id).map(|t| (t.id, t.loose))
}

/// What stands in a carrier's way beside a feed. A build's own frame reads as loose
/// by the parts seated in it, but it cannot be carried away.
#[derive(Debug, PartialEq, Eq)]
enum FeedBlock {
    Free,
    Fixed,
}

fn feed_block(
    tree: &Tree,
    plan: Id,
    things: &[AtRest],
    meets: &dyn Fn(&Fixed) -> bool,
) -> Option<FeedBlock> {
    let mut block = None;
    for t in things.iter().filter(|t| meets(&t.boxes)) {
        if t.id == plan || filled(tree, t.id) != 0 {
            return None;
        }
        let next = if t.loose {
            FeedBlock::Free
        } else {
            FeedBlock::Fixed
        };
        if block.as_ref().is_some_and(|was| *was != next) {
            return None;
        }
        block = Some(next);
    }
    block
}

/// All that is at rest on `ground` and takes up room there, each by itself.
fn at_rest(tree: &Tree, ground: Id) -> Vec<AtRest> {
    use sim::ground::scene::{Scene, Terrain, carried};
    let Some(gh) = tree.handle(ground) else {
        return Vec::new();
    };
    let (Ok(terrain), Some(children)) = (Terrain::of(tree, ground), tree.children(gh)) else {
        return Vec::new();
    };
    let t = terrain.as_ref();
    let one = |c: replica::tree::Handle| {
        if carried(tree, c) {
            return None;
        }
        let scene = Scene::of_child(tree, gh, c, t).ok()?;
        let (mut quads, mut heights) = (Vec::new(), Vec::new());
        for s in &scene.solids {
            let m = s
                .ring
                .iter()
                .fold([0, 0], |a, p| [a[0] + p[0] / 4, a[1] + p[1] / 4]);
            let g = Terrain::ground(t, m[0], m[1], s.y0);
            if s.y1 > g {
                quads.push(s.ring);
                heights.push([s.y0 - g, s.y1 - g]);
            }
        }
        (!quads.is_empty()).then_some(())?;
        Some(AtRest {
            id: tree.node(c)?.id(),
            loose: scene.solids.iter().any(|s| s.loose),
            boxes: Fixed::with_heights(quads, heights),
        })
    };
    children.iter().filter_map(|c| one(*c)).collect()
}

/// Whether a body of `radius` (mm, its size class's: #7230) goes straight from `a` to `b` through none of `fixed`'s
/// boxes at a body's height (`BODY_LOW` to `BODY_HIGH` above the floor) (#5612). Read every [`BOX_STEP`] with half of
/// it added to the radius, so nothing between two points is missed.
pub fn walk_clear(fixed: &Fixed, a: Vec3, b: Vec3, radius: i64) -> bool {
    let band = [sim::ground::BODY_LOW * 1000, sim::ground::BODY_HIGH * 1000];
    let r = radius * 1000 + BOX_STEP / 2 + 1;
    along(a, b, BOX_STEP).iter().all(|p| {
        fixed.quads.iter().zip(&fixed.heights).all(|(q, [lo, hi])| {
            let meets = *lo < band[1] && *hi > band[0];
            !(meets && sim::ground::scene::within(q, [p.x, p.z], r))
        })
    })
}

/// Whether two carriers walking at once, each from its first point to its second in the same time, keep their room
/// (#5612): never nearer than two bodies' radii, or than they start when they start nearer, and at least two radii
/// apart where they end. Their way past each other is a straight line, so its nearest point is every moment's.
fn keep_apart(a: (Vec3, Vec3), b: (Vec3, Vec3), room: i128) -> bool {
    let past = |p: Vec3, q: Vec3| Vec3::new(p.x - q.x, 0, p.z - q.z);
    let (start, end) = (past(a.0, b.0), past(a.1, b.1));
    off_segment(Vec3::ZERO, start, end) >= room.min(on_plan(start, Vec3::ZERO))
        && on_plan(end, Vec3::ZERO) >= room
}

/// Another body on the ground, as a new point is judged against it (#5612): where it is, on the ground's plan, and how
/// far from there it reaches, µm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Other {
    id: Id,
    /// The outermost closed container it is in, if any: the public sees that and never the body (#8717).
    within: Option<Id>,
    at: Vec3,
    reaches: i64,
}

/// Every body on `ground` but `crew`, at `now` ([`Other`]), on whatever floor or thing on it and at whatever height: a
/// body left out for its height could be stepped onto, as a carrier's own height changes along its walk and the crew's
/// carriers can stand at different ones. A moving one is where its last sample has carried it since. One that lies, or
/// is in a slot (seated, lying or riding), reaches its whole height and its radius from its node, whichever way it lies
/// and wherever along it its node is; any other its radius. A seated one is where [`sim::setdown::body_on`] has it
/// (#8844: its slot's point from the thing or, where the thing lists none, from its entry); one on a thing away on its
/// own course (a balloon aloft) is far from any put and left out, and so is one in a place nothing gives a point for
/// (#9097: where it is is not known, so it is in nobody's way; never guessed at its thing's origin). None only when the
/// tree cannot be read (the ground, a node or a frame on the way to it) or the controller holds no such body.
fn others(
    tree: &Tree,
    ground: Id,
    crew: &[Id],
    now: Micros,
    is_body: &dyn Fn(&str) -> bool,
    closed: &dyn Fn(&str) -> bool,
    around: &Around,
) -> Option<Vec<Other>> {
    let g = tree.handle(ground)?;
    let (mut out, mut stack) = (Vec::new(), vec![(g, None)]);
    while let Some((h, within)) = stack.pop() {
        let n = tree.node(h)?;
        let inside = within
            .or_else(|| closed(replica::world_model::plain(n.kind().as_str())).then_some(n.id()));
        stack.extend(tree.children(h)?.iter().map(|c| (*c, inside)));
        if h == g || !is_body(n.kind().as_str()) || crew.contains(&n.id()) {
            continue;
        }
        let place = n.place()?;
        let seated = n.slot().is_some();
        let at = match (seated, n.moved()) {
            (true, _) => {
                let thing = n.parent()?;
                let frame = Frame {
                    node: thing,
                    slot: n.slot(),
                };
                // On a thing away on its own course (a balloon aloft): nowhere near the put, never where the tree
                // placed the thing. Or in a place neither the thing nor its entry gives a point for (#9097): where
                // it is not known. Either is left out, so one such body stops no crew.
                if sim::setdown::carried_away(tree, frame, now) {
                    continue;
                }
                let points = |t: Id, k: u64| (around.points)(tree, t, k);
                let Ok(local) = sim::setdown::body_on(tree, frame, place.position, &points, now)
                else {
                    continue;
                };
                xform_to(tree, tree.handle(thing)?, g)
                    .ok()?
                    .point(local)
                    .ok()?
            }
            (false, Some(m)) => {
                // A moving body writes a sample at least every 0.2 s of world time.
                let since = i128::from((now - m.at).clamp(0, 1_000_000));
                let on = |p: i64, v: i64| p + (i128::from(v) * since / 1_000_000) as i64;
                let q = place.position;
                let q = Vec3::new(on(q.x, m.linear.x), q.y, on(q.z, m.linear.z));
                let p = n.parent().and_then(|p| tree.handle(p))?;
                xform_to(tree, p, g).ok()?.point(q).ok()?
            }
            _ => xform_to(tree, h, g).ok()?.pos,
        };
        let (lies, build) = (around.body)(n.id())?;
        let radius = build.size.radius_mm() * 1000;
        let long = match lies || seated {
            true => build.height_mm * 1000,
            false => 0,
        };
        out.push(Other {
            id: n.id(),
            within,
            at,
            reaches: radius + long,
        });
    }
    Some(out)
}

/// The bodies round a crew's move, read when the first point of it is tried and never again ([`StepRule`]).
#[derive(Default)]
pub(crate) struct Seen(std::cell::OnceCell<Option<Vec<Other>>>);

/// One move of a crew's part, as a step of a carrier just clear of it ([`clear_out`]) is judged in it ([`may_step`],
/// #5612): the same for every carrier who steps in it.
pub(crate) struct StepRule<'a> {
    /// The crew's carriers, and which of them must reach their hold at every tick of the part's track.
    pub(crate) carriers: &'a [Carrier],
    pub(crate) holds: &'a dyn Fn(Id) -> bool,
    /// The crew's node where its track starts and where it ends, and how long the track takes, µs: every walk sets off
    /// as it starts, and ends [`WALK_EARLY`] before it does ([`pace`]).
    pub(crate) from: (Vec3, Quat),
    pub(crate) to: (Vec3, Quat),
    pub(crate) track: Micros,
    pub(crate) tree: &'a Tree,
    pub(crate) ground: Id,
    pub(crate) now: Micros,
    /// Whether a kind is a body's, and the bodies left out: the crew's own.
    pub(crate) is_body: &'a dyn Fn(&str) -> bool,
    pub(crate) crew: &'a [Id],
    pub(crate) walkable: &'a dyn Fn(Id, Vec3, Vec3) -> bool,
    pub(crate) around: &'a Around<'a>,
    pub(crate) seen: Seen,
}

/// A build's put as it was last refused, kept while its crew is where it was (#9186).
#[derive(Debug)]
struct Kept {
    asked: Asked,
    until: Micros,
    stated: Stated,
    approach: Option<Admitted>,
}

/// What a build asks a put with: the part and its place, where the part is held, and each member of the crew with its
/// join and where it stands.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    pub part: Id,
    pub goal: (Id, u64),
    pub held: Vec3,
    pub crew: Vec<(Id, Id, Option<Vec3>)>,
}

impl Asked {
    /// Whether `o` asks the same with the crew where it was ([`unshifted`]).
    pub(crate) fn same(&self, o: &Asked) -> bool {
        (self.part, self.goal) == (o.part, o.goal)
            && unshifted(self.held, o.held)
            && self.crew.len() == o.crew.len()
            && self.crew.iter().zip(&o.crew).all(|(a, b)| {
                (a.0, a.1) == (b.0, b.1) && a.2.zip(b.2).is_some_and(|(a, b)| unshifted(a, b))
            })
    }
}

/// What [`Assembly::withdraw`] runs: the part and the place it leaves (`from`), the crew's node where the part was
/// seated (`place`), its planned track from there into its carriers' hands (`legs`), who asked, the crew's ground,
/// reach and span, and its carriers, held to their reach on the way.
#[derive(Clone, Debug)]
pub struct Withdrawal {
    pub part: Id,
    pub from: Frame,
    pub place: (Vec3, Quat),
    pub legs: Vec<(Vec3, Quat)>,
    pub by: (Id, Id),
    pub ground: Id,
    pub reach: i64,
    pub span: i64,
    pub holding: Vec<Id>,
    /// #9169: the feed this way out is, run backwards ([`fed`], admitted from where the way out ends): `legs` is
    /// then its one pose there, the crew's node over its carriers' hands.
    pub fed: Option<Fed>,
}

/// A take, written (#5067): the crew's node's pose where the part was taken (`from`: the part did not move), its pose
/// between its carriers at carrying height (`to`: where its carry's track takes it), where the part lay on the crew's
/// ground (`lay`), and each carrier with its hold in the node's frame.
#[derive(Clone, Debug)]
pub struct Taken {
    pub from: (Vec3, Quat),
    pub to: (Vec3, Quat),
    pub lay: (Vec3, Quat),
    pub carriers: Vec<Carrier>,
    /// Whether the part rested on the crew's ground itself (not in a bay's slot or a stand's): where a take broken off
    /// on its track may set it back.
    pub rested: bool,
    /// Whether the take lifts the part straight up and holds it there, off its carriers' middle (#6152): every carrier
    /// reaches its grip there. Else (and for an unseat) it brings the part to their middle, at `to`.
    pub held: bool,
}

/// A carrier where it stands (#5067): its body, its feet on the crew's ground (µm) and its standing reach (µm).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stood {
    pub body: Id,
    pub feet: Vec3,
    pub reach: i64,
    /// How much farther than most it reaches ([`Carrier::more`]), µm.
    pub more: i64,
}

/// A crew at a load it would take or lift, for each carrier's reach of its own hold (#5067): the load's grips and the
/// load as its entry states them, its front, its back and its side carriers in join order, each where it stands.
#[derive(Clone, Copy, Debug)]
pub struct Crew<'a> {
    pub grips: &'a [Grip],
    pub load: &'a Load,
    pub front: Stood,
    pub back: Stood,
    pub sides: &'a [Stood],
}

impl Crew<'_> {
    /// Each carrier with the hold the carry's rule gives it ([`grips::assign`], exactly as it will be said), the load
    /// held at `held` in the crew's slot (its position and turn in the crew's node's frame, µm): where it holds the load
    /// (the middle of its hands) in that frame.
    pub fn carriers(&self, held: (Vec3, Quat)) -> R<Vec<Carrier>> {
        let (f, k) = (self.front.feet, self.back.feet);
        let places: Vec<(Id, [i64; 2])> = self
            .sides
            .iter()
            .map(|s| (s.body, Carry::place_of(f, k, s.feet)))
            .collect();
        let holds = grips::assign(
            self.grips,
            self.load,
            held,
            self.front.body,
            self.back.body,
            &places,
        )?;
        let pose = |e| refusal("part-pose", format!("{e:?}"));
        let ends = [self.front, self.back];
        let mut out = Vec::new();
        for h in &holds {
            let Some(s) = ends.iter().chain(self.sides).find(|s| s.body == h.body) else {
                continue;
            };
            let g = held.1.rotate(h.middle()).map_err(pose)?;
            let contact = |p| {
                held.1
                    .rotate(p)
                    .map(|p| Vec3::new(held.0.x + p.x, held.0.y + p.y, held.0.z + p.z))
                    .map_err(pose)
            };
            let hands = match authored_hands(self.grips, h) {
                true => Some([contact(h.hands[0])?, contact(h.hands[1])?]),
                false => None,
            };
            out.push(Carrier {
                hands,
                body: s.body,
                feet: s.feet,
                more: s.more,
                reach: s.reach,
                grip: Vec3::new(held.0.x + g.x, held.0.y + g.y, held.0.z + g.z),
            });
        }
        Ok(out)
    }
}

impl Setting {
    /// A track as it is when it starts, straight from `start` to `end`, each a pose of the crew's node and when it is
    /// there: nothing of it refused, stopped or paused, nobody walking. Whoever makes one writes only what differs, so
    /// a field added here is in all of them.
    #[allow(clippy::too_many_arguments)]
    fn new(
        part: Id,
        target: Target,
        by: (Id, Id),
        ground: Id,
        reach: i64,
        (start, t0): ((Vec3, Quat), Micros),
        (end, due): ((Vec3, Quat), Micros),
        span: i64,
        holding: Vec<Id>,
    ) -> Setting {
        Setting {
            part,
            checked: (t0, start),
            blocked: None,
            halted: false,
            explicit: false,
            refused_return: None,
            retry_rest: 0,
            returning_walks: BTreeMap::new(),
            target,
            due,
            by,
            ground,
            reach,
            feet: 0,
            start,
            t0,
            end,
            span,
            via: None,
            lowers: false,
            pre: Vec::new(),
            fed: Vec::new(),
            taken: Vec::new(),
            above: Vec::new(),
            walked: true,
            asides: Vec::new(),
            paused: None,
            paused_by: None,
            holding,
            walks: Vec::new(),
        }
    }

    /// The way in that `w` runs backwards, as it stands at its end: the part in its place at `due`.
    fn out(
        w: &Withdrawal,
        hands: ((Vec3, Quat), Micros),
        due: Micros,
        holding: Vec<Id>,
    ) -> Setting {
        let target = Target {
            to: w.from,
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            at: w.place.0,
            joins: Vec::new(),
            hold: false,
        };
        let end = (w.place, due);
        Setting {
            checked: (due, w.place),
            ..Setting::new(
                w.part, target, w.by, w.ground, w.reach, hands, end, w.span, holding,
            )
        }
    }

    /// Whether its way back is stopped, waiting for what is in the way to leave: its own step refused, or its carriers'
    /// walks interrupted ([`Assembly::pause_return`]).
    pub(crate) fn stopped(&self) -> bool {
        self.halted || self.paused.is_some()
    }

    pub(crate) fn to_surface(&self) -> bool {
        self.target.to.slot.is_none()
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = Walk> + '_ {
        self.walks
            .iter()
            .copied()
            .chain(self.asides.iter().map(|a| a.walk))
    }

    pub(crate) fn workers(&self) -> Vec<Id> {
        let mut ids = self.holding.clone();
        for w in self.paths() {
            if !ids.contains(&w.body) {
                ids.push(w.body);
            }
        }
        ids
    }

    pub(crate) fn legs(&self) -> impl Iterator<Item = (Vec3, Quat)> {
        self.turns().map(|v| v.0)
    }

    /// The turns of its way in after its start, its end the last, each with when its node is there.
    fn turns(&self) -> impl Iterator<Item = ((Vec3, Quat), Micros)> {
        let before = self.pre.iter().copied().chain(self.via);
        before.chain([(self.end, self.due)])
    }

    /// Where its node is on its way in at `at`: on the straight track, or on a leg of a fed part's.
    fn on(&self, at: Micros) -> (Vec3, Quat) {
        let turns: Vec<_> = self.turns().collect();
        on_legs((self.start, self.t0), &turns, at).unwrap_or(self.end)
    }

    /// The carriers of a fed part who have let go by `at` on its way in.
    fn let_go(&self, at: Micros) -> Vec<Id> {
        self.fed
            .iter()
            .filter(|(_, t)| *t <= at)
            .map(|(b, _)| *b)
            .collect()
    }

    /// #9274: the times its way in is judged at from `now` on: `now`, each tick of the track after it, and its end.
    fn ticks_from(&self, now: Micros) -> impl Iterator<Item = Micros> {
        let tick = sim::activity::carry::HOIST_TICK;
        let (t0, due) = (self.t0, self.due);
        let next = ((now - t0).max(-1)).div_euclid(tick) + 1;
        std::iter::once(now)
            .chain((next..).map(move |k| t0 + k * tick))
            .take_while(move |t| *t < due)
            .chain([due])
    }

    /// #9274: `gone`, apart from the crew, holds the part no more on its way in: its reach counts no more either.
    fn drop_hold(&mut self, gone: Id) {
        self.taken.retain(|t| t.0 != gone);
        self.above.retain(|a| a.0 != gone);
    }

    /// Whether members apart from its crew take hold of its part on the way (#9131).
    pub(crate) fn handed(&self) -> bool {
        !self.taken.is_empty()
    }

    /// Who holds its part on the way in, and when: its crew `carriers` and those apart ([`Setting::taken`]).
    fn dues(&self, carriers: &[Id]) -> Vec<crate::held_way::Due> {
        let let_go = |b: &Id| self.fed.iter().find(|l| l.0 == *b).map(|l| l.1);
        let own = carriers.iter().map(|b| crate::held_way::Due {
            body: *b,
            from: self.t0,
            until: let_go(b),
        });
        let apart = self.taken.iter().map(|t| crate::held_way::Due {
            body: t.0,
            from: t.2,
            until: t.3,
        });
        own.chain(apart).collect()
    }

    /// How far over its crew's feet its part may be seated ([`reach_of`]): by those who hold it to the end now.
    fn reach_at_end(&self) -> i64 {
        reach_of(self.reach, &self.above)
    }

    /// #9131: the members apart from the crew who hold the part at `at` on its way in ([`Setting::taken`]).
    fn takes(&self, at: Micros) -> Vec<Id> {
        self.taken
            .iter()
            .filter(|(_, _, from, until)| *from <= at && until.is_none_or(|u| at < u))
            .map(|t| t.0)
            .collect()
    }
}

impl Crew<'_> {
    /// [`out_of_reach`] for the crew's carriers ([`Crew::carriers`]), the load held at `held` with the crew's node at
    /// `node`, its refusal in E103 D3's words (E202, #5424): the carrier by its role, its grip by its point name, how far
    /// it stands from its hold, and `; next: stand at (x, z) mm` on the ground's plan: an end carrier at its place
    /// beyond its grip ([`Load::places`]; for a load that stands, [`sim::activity::carry::REACH`] beyond its edge on the
    /// carriers' line), a side beside its grip, [`sim::activity::carry::SIDE_REACH`] off the load's side it stands on.
    /// The carrier named is the one farthest from its place when one stands more than [`PLACED`] off it (the crew's
    /// hold is between its front and its back, so one end too far off takes the other's hold out of its reach as
    /// well), else the first out of reach. One out of reach only above its standing reach is refused as
    /// [`out_of_reach`] says, with no place: walking does not reach it. The load's middle on the plan at `middle`, its
    /// long axis there `axis` (none when it stands).
    pub fn reach(
        &self,
        held: (Vec3, Quat),
        node: (Vec3, Quat),
        middle: [i64; 2],
        axis: Option<[i64; 2]>,
    ) -> R<()> {
        self.reach_told(held, node, middle, axis)
            .map_err(NoLift::said)
    }

    /// [`Crew::reach`], the place its refusal names told as a value beside its words ([`OffGrip`], #8833).
    pub fn reach_told(
        &self,
        held: (Vec3, Quat),
        node: (Vec3, Quat),
        middle: [i64; 2],
        axis: Option<[i64; 2]>,
    ) -> Result<(), NoLift> {
        use sim::activity::carry::{REACH, SIDE_REACH};
        let carriers = self.carriers(held)?;
        let Err(r) = out_of_reach(&carriers, node) else {
            return Ok(());
        };
        let (f, k) = (self.front.feet, self.back.feet);
        let line = [f.x - k.x, f.z - k.z];
        let dot = |a: [i64; 2], b: [i64; 2]| {
            i128::from(a[0]) * i128::from(b[0]) + i128::from(a[1]) * i128::from(b[1])
        };
        // The load as the carry will hold it: turned round when the front stands at its own − end, as the lift has it.
        let (load, a) = match axis {
            Some(v) if dot(v, line) < 0 => (self.load.reversed()?, [-v[0], -v[1]]),
            Some(v) => (*self.load, v),
            None => (*self.load, line),
        };
        let holds = grips::assign(
            self.grips,
            self.load,
            held,
            self.front.body,
            self.back.body,
            &self
                .sides
                .iter()
                .map(|s| (s.body, Carry::place_of(f, k, s.feet)))
                .collect::<Vec<_>>(),
        )?;
        let end = |front: bool| -> R<i64> {
            Ok(match axis {
                Some(_) => load.places()[usize::from(front)],
                None => {
                    let e = load.held_at(held.0, held.1)?.held_half()?.x + REACH;
                    if front { e } else { -e }
                }
            })
        };
        let plan = |p: [i64; 2], q: [i64; 2]| {
            (i128::from(p[0] - q[0]).pow(2) + i128::from(p[1] - q[1]).pow(2)).isqrt()
        };
        // Each carrier with its role, its grip's name and its place.
        let mut placed = Vec::new();
        for c in &carriers {
            let name = holds
                .iter()
                .find(|h| h.body == c.body)
                .map_or("its grip".to_owned(), |h| h.grip.clone());
            let (role, place) = if c.body == self.front.body {
                ("the front".to_owned(), [end(true)?, 0])
            } else if c.body == self.back.body {
                ("the back".to_owned(), [end(false)?, 0])
            } else {
                // Its grip between the ends, by its own order (the kind's grips: its ends first and last).
                let k = self.grips[1..]
                    .iter()
                    .position(|g| g.name == name)
                    .unwrap_or(0);
                let along = load.inner_own().get(k).copied().unwrap_or(0);
                let d = [c.feet.x - middle[0], c.feet.z - middle[1]];
                let plus =
                    i128::from(a[0]) * i128::from(d[1]) - i128::from(a[1]) * i128::from(d[0]) > 0;
                let off = load.half_width + SIDE_REACH;
                (
                    format!("the side carrier {}", show(c.body)),
                    [along, if plus { off } else { -off }],
                )
            };
            let to = Load::stand_at(middle, a, place);
            placed.push((c, role, name, to, plan([c.feet.x, c.feet.z], to)));
        }
        let farthest = placed
            .iter()
            .max_by_key(|p| p.4)
            .filter(|p| p.4 > i128::from(PLACED));
        let first = placed.iter().find(|p| out_of_reach(&[*p.0], node).is_err());
        let Some((c, role, name, to, _)) = farthest.or(first) else {
            return Err(r.into());
        };
        // Where it holds the load, on the plan, with the crew's node at `node`: an authored pair's farther hand (#7755).
        let mut held_at = Vec::new();
        for h in c.hands.unwrap_or([c.grip; 2]) {
            let g = node
                .1
                .rotate(h)
                .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
            let p = [node.0.x + g.x, node.0.z + g.z];
            held_at.push((plan([c.feet.x, c.feet.z], p), p));
        }
        let (off, grip) = held_at.into_iter().max().expect("two hands");
        if off <= i128::from(c.plan_reach()) && farthest.is_none() {
            // Out of reach above it, not on the plan: no place on the ground reaches it.
            return Err(r.into());
        }
        let between = if role.starts_with("the side") {
            ", its grip between its ends in order along the load,"
        } else {
            ""
        };
        let who = if c.body == self.front.body {
            Holder::Front
        } else if c.body == self.back.body {
            Holder::Back
        } else {
            Holder::Side(c.body)
        };
        Err(NoLift::OffGrip(OffGrip {
            name: r.name,
            words: format!(
                "{role} stands {} mm from {name}{between} at ({}, {}) mm; at most {} mm",
                off / 1000,
                grip[0] / 1000,
                grip[1] / 1000,
                c.plan_reach() / 1000,
            ),
            who,
            to: *to,
        }))
    }
}

/// How far a carrier may stand off the place a refusal gives it and still count as standing there, µm (E202): a
/// walk ends within a body's width of where it was sent.
pub const PLACED: i64 = 150_000;

pub use over::UNHELD_FROM;

/// The kinds (plain names) whose entries say they are the same turned a half turn about their upright
/// (`state.symmetry`'s default `front_back`, #5067): seated in a slot turned either way, the nearer.
pub fn symmetric_kinds(
    entries: &replica::rules::json::Value,
) -> std::collections::BTreeSet<String> {
    use replica::rules::json::Value as Json;
    entries
        .obj()
        .unwrap_or(&[])
        .iter()
        .filter_map(|(_, e)| {
            let sym = e
                .get("state")
                .and_then(|s| s.get("symmetry"))
                .and_then(|f| f.get("default"))
                .and_then(Json::str);
            (sym == Some("front_back"))
                .then(|| e.get("kind").and_then(Json::str).map(str::to_owned))?
        })
        .collect()
}

/// Each slot whose entry declares `turn_mdeg` (FOR-FABLE 10), by its kind's plain name and its number (1, 2, ... in
/// the entry's order, as the import numbers them): the turn about the vertical a part is seated at in it, from the
/// thing's own axes, millidegrees. A slot that declares none seats its part unturned, as before.
pub fn slot_turns(entries: &replica::rules::json::Value) -> BTreeMap<(String, u64), i64> {
    use replica::rules::json::Value as Json;
    let mut out = BTreeMap::new();
    for (_, e) in entries.obj().unwrap_or(&[]) {
        let (Some(kind), Some(slots)) = (
            e.get("kind").and_then(Json::str),
            e.get("slots").and_then(Json::obj),
        ) else {
            continue;
        };
        for (n, (_, s)) in (1u64..).zip(slots) {
            if let Some(Json::Int(t)) = s.get("turn_mdeg")
                && let Ok(t) = i64::try_from(*t)
            {
                out.insert((kind.to_owned(), n), t);
            }
        }
    }
    out
}

/// The turn slot `slot` of a thing of kind `kind` seats its part at (`turns`, [`slot_turns`]): unturned when it declares
/// none.
pub fn slot_turn(turns: &BTreeMap<(String, u64), i64>, kind: &str, slot: u64) -> R<Quat> {
    let mdeg = turns
        .get(&(replica::world_model::plain(kind).to_owned(), slot))
        .copied()
        .unwrap_or(0);
    Quat::from_yaw_mdeg(mdeg).map_err(|e| refusal("part-pose", format!("{e:?}")))
}

/// A creator's place into a slot that declares a turn ([`slot_turns`], FOR-FABLE 10) seats the thing at it, by the
/// put's rule: a kind the same either way ([`symmetric_kinds`]) at the turn or the half turn from it, whichever is
/// nearer the turn the place gives; any other at the turn. Its parent a node of `tree` or one placed earlier in the
/// batch. A slot that declares none keeps the place's own turn.
pub fn turned_into_slots(
    edit: &mut replica::edit::Edit,
    entries: &replica::rules::json::Value,
    tree: &Tree,
) {
    use replica::edit::{Op, Ref};
    let turns = slot_turns(entries);
    if turns.is_empty() {
        return;
    }
    let symmetric = symmetric_kinds(entries);
    let mut named: BTreeMap<u64, String> = BTreeMap::new();
    for op in &mut edit.ops {
        let Op::Place {
            name,
            kind,
            parent,
            at,
            ..
        } = op
        else {
            continue;
        };
        named.insert(*name, kind.as_str().to_owned());
        let Some(k) = at.slot else { continue };
        let of = match parent {
            Ref::Node(id) => tree
                .handle(*id)
                .and_then(|h| tree.node(h))
                .map(|n| n.kind().as_str().to_owned()),
            Ref::New(n) => named.get(n).cloned(),
        };
        let Some(of) =
            of.filter(|of| turns.contains_key(&(replica::world_model::plain(of).to_owned(), k)))
        else {
            continue;
        };
        let Ok(turn) = slot_turn(&turns, &of, k) else {
            continue;
        };
        let ax = |q: Quat| q.rotate(Vec3::new(1 << 20, 0, 0)).ok();
        let back = symmetric.contains(replica::world_model::plain(kind.as_str()))
            && ax(at.orientation).zip(ax(turn)).is_some_and(|(a, b)| {
                i128::from(a.x) * i128::from(b.x) + i128::from(a.z) * i128::from(b.z) < 0
            });
        let half = Quat::from_yaw_mdeg(180_000).and_then(|h| turn.then(h));
        at.orientation = match (back, half) {
            (true, Ok(h)) => h,
            _ => turn,
        };
    }
}

/// A creator's place or move into a place that its holder's entry (of `entries`) gives a point and the holder, which
/// stands in `tree`, lists none for, is refused `slot-unknown`, as a Soul's put is ([`sim::forms::amounts::no_point`]):
/// it would stand at the holder's own origin. One moved within the place it is in already is not asked.
pub fn places_there(
    edit: &replica::edit::Edit,
    entries: &replica::rules::json::Value,
    tree: &Tree,
) -> Result<(), replica::edit::Refused> {
    use replica::edit::{Op, Ref};
    use replica::world_model::plain;
    // Each holder's kind, and the entry it goes by, is read once: an edit may fill many places of many things.
    let mut read: BTreeMap<(String, String), Option<replica::tree::Sizes>> = BTreeMap::new();
    for (i, op) in edit.ops.iter().enumerate() {
        let (into, slot) = match op {
            Op::Place {
                parent: Ref::Node(into),
                at,
                ..
            } => (Some(*into), at.slot),
            Op::Move {
                node: Ref::Node(node),
                at,
            } => {
                let moved = tree.handle(*node).and_then(|h| tree.node(h));
                let other = moved.filter(|n| n.slot() != at.slot);
                (other.and_then(|n| n.parent()), at.slot)
            }
            _ => continue,
        };
        let (Some(into), Some(slot)) = (into, slot) else {
            continue;
        };
        let Some(holder) = tree.handle(into).and_then(|h| tree.node(h)) else {
            continue;
        };
        let (kind, fields) = (holder.kind().as_str(), holder.fields());
        let name = import_eden::entry_name(kind, fields);
        let borrows = name != plain(kind);
        let key = (kind.to_owned(), name.to_owned());
        let sizes = read.entry(key).or_insert_with(|| {
            // One of a creator's kind goes by the definition it was made with, whatever the kind's newest says.
            let own = (!borrows).then(|| replica::kinds::defined::entry_named(tree, kind));
            let own = own.flatten().map(|e| replica::tree::Sizes::of(&e));
            own.or_else(|| entries.get(name).map(replica::tree::Sizes::of))
        });
        let listed = fields.get(&sim::ground::scene::F_SLOTS);
        let why = sizes
            .as_ref()
            .and_then(|s| sim::forms::amounts::no_point(s, listed, slot));
        if let Some(why) = why {
            return Err(replica::edit::Refused {
                op: Some(i),
                name: "slot-unknown",
                detail: format!("slot {slot} of {}: {why}", replica::world_model::show(into)),
            });
        }
    }
    Ok(())
}

/// #7748: a creator's place into a slot its holder gives a point stands at the slot's first free place, turned as the
/// slot hangs what it holds: the world's one choice ([`sim::ground::scene::slot_spot`]), as a Soul's put and a seeded
/// holder take it. A place that states its own spot in the slot keeps it. The places taken are those of the slot's
/// holders in `tree` and of things placed into it earlier in the batch; the holder's slots field is the tree's, or the
/// one its own place in the batch carries. Of a slot that names more places than are looked at
/// ([`sim::ground::scene::slot_spots`]), with those taken, it is refused `slot-occupied`, as a Soul's put is.
pub fn placed_in_slots(
    edit: &mut replica::edit::Edit,
    tree: &Tree,
) -> Result<(), replica::edit::Refused> {
    use replica::edit::{Op, Ref, Refused};
    use sim::ground::scene::{F_SLOTS, slot_holders, slot_places, slot_spot, slot_spots};
    let mut rows: BTreeMap<u64, replica::encode::Value> = BTreeMap::new();
    let mut taken: BTreeMap<(Ref, u64), Vec<Vec3>> = BTreeMap::new();
    for (i, op) in edit.ops.iter_mut().enumerate() {
        let Op::Place {
            name,
            parent,
            at,
            fields,
            ..
        } = op
        else {
            continue;
        };
        let k = at.slot;
        if let Some(v) = fields.get(&F_SLOTS) {
            rows.insert(*name, v.clone());
        }
        let Some(k) = k else { continue };
        if at.position != Vec3::ZERO {
            continue;
        }
        let slots = match parent {
            Ref::Node(id) => tree
                .handle(*id)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&F_SLOTS).cloned()),
            Ref::New(n) => rows.get(n).cloned(),
        };
        let Some(slots) = slots else { continue };
        let used = taken.entry((*parent, k)).or_insert_with(|| match parent {
            Ref::Node(id) => tree
                .handle(*id)
                .map(|h| slot_holders(tree, h, k))
                .unwrap_or_default(),
            Ref::New(_) => Vec::new(),
        });
        let Some((spot, turn)) = slot_spot(&slots, k, used) else {
            let looked = slot_spots(&slots, k).map_or(0, |(s, _)| s.len());
            if slot_places(&slots, k) > looked {
                return Err(Refused {
                    op: Some(i),
                    name: "slot-occupied",
                    detail: format!(
                        "slot {k} holds {looked} things, all that go into one slot; next: place it in another slot, or \
                         on a surface"
                    ),
                });
            }
            continue;
        };
        used.push(spot);
        at.position = spot;
        if let Ok(q) = at.orientation.then(turn) {
            at.orientation = q;
        }
    }
    Ok(())
}

/// The changes that set `assembly`'s facts to what they are as `tree` has it (#5374, E209): what its empty places
/// wait on ([`sim::structure::F_WAITS`], each judged with the joins its plan lists, [`Structure::waits`]), its
/// braced places ([`sim::structure::F_BRACED`], [`Structure::braced`]) and what keeps each filled place filled
/// ([`sim::structure::F_KEEPS`], [`Structure::keeps`], #5453), those the fields do not hold already; empty when all
/// hold them, None when `assembly` is not one.
pub fn waits_set(
    tree: &Tree,
    s: &Structure,
    assembly: Id,
) -> Option<Vec<replica::effects::Change>> {
    let (sets, held) = waits_change(tree, s, assembly)?;
    Some(
        sets.into_iter()
            .zip(held)
            .filter(|(_, h)| !h)
            .map(|(c, _)| c)
            .collect(),
    )
}

/// The changes that set `assembly`'s [`sim::structure::F_WAITS`], [`sim::structure::F_BRACED`] and
/// [`sim::structure::F_KEEPS`] as `tree` has it, in that order, and whether each field holds it already; None when
/// `assembly` is not one.
fn waits_change(
    tree: &Tree,
    s: &Structure,
    assembly: Id,
) -> Option<(Vec<replica::effects::Change>, [bool; 3])> {
    let th = tree.handle(assembly)?;
    let braced = replica::encode::Value::Array(
        s.braced(tree, assembly)?
            .into_iter()
            .map(replica::encode::Value::Uint)
            .collect(),
    );
    let to = [
        (
            sim::structure::F_WAITS,
            Structure::waits_value(&s.waits(tree, assembly)?),
        ),
        (sim::structure::F_BRACED, braced),
        (
            sim::structure::F_KEEPS,
            Structure::keeps_value(&s.keeps(tree, assembly)?),
        ),
    ];
    let fields = tree.node(th)?.fields();
    let held = to.clone().map(|(f, v)| fields.get(&f) == Some(&v));
    let sets = to
        .into_iter()
        .map(|(field, to)| replica::effects::Change::Set {
            node: assembly,
            field,
            to,
            by: None,
        })
        .collect();
    Some((sets, held))
}

/// Whether `field` is one of an assembly's facts the world writes after each change to its places (E209).
fn is_fact(field: u64) -> bool {
    field == sim::structure::F_WAITS
        || field == sim::structure::F_BRACED
        || field == sim::structure::F_KEEPS
}

/// The assembly an entry sets the facts of ([`is_fact`]), when that is all it does.
fn waits_entry(e: &Effect) -> Option<Id> {
    use replica::effects::{Body, Change};
    let Body::Changes(cs) = &e.body else {
        return None;
    };
    let mut nodes = cs.iter().map(|c| match c.change {
        Change::Set { node, field, .. } if is_fact(field) => Some(node),
        _ => None,
    });
    let first = nodes.next()??;
    nodes.all(|n| n == Some(first)).then_some(first)
}

/// A crew's part (`effects`, [`Ready::effects`]) at its commit on `live` (#5374 review): each bay's
/// [`sim::structure::F_WAITS`] entry in it computed again from `live` as the rest of the part leaves it, so what the
/// field says is true at the commit that writes it, whatever other parts for the same bay were committed since this one
/// was prepared; an entry the field holds already is left out. The rest of the part as it was; the part is refused as a
/// whole by the write when it would not apply.
pub fn waits_at_commit(
    live: &replica::apply::Replica,
    s: &Structure,
    effects: Vec<Effect>,
) -> Vec<Effect> {
    use replica::encode::{Value, encode};
    let (waits, mut rest): (Vec<Effect>, Vec<Effect>) =
        effects.into_iter().partition(|e| waits_entry(e).is_some());
    if waits.is_empty() {
        return rest;
    }
    for (k, e) in rest.iter_mut().enumerate() {
        e.envelope.sequence = live.version() + k as u64;
    }
    let part = Value::Map(BTreeMap::from([
        (1, Value::Bytes(live.header().hash().to_bytes())),
        (2, Value::Array(rest.iter().map(Effect::to_value).collect())),
    ]));
    let applied;
    let after: &Tree = match rest.is_empty() {
        true => live.tree(),
        false => {
            let t = encode(&part)
                .ok()
                .and_then(|b| replica::effects::Part::read(&b).ok())
                .and_then(|p| {
                    let mut t = live.tree().frozen();
                    t.apply(live.header(), &p).ok().map(|()| t)
                });
            let Some(t) = t else {
                return rest;
            };
            applied = t;
            &applied
        }
    };
    for mut w in waits {
        let sets = match waits_entry(&w).and_then(|b| waits_set(after, s, b)) {
            Some(sets) if !sets.is_empty() => sets,
            _ => continue,
        };
        w.body = replica::effects::Body::Changes(
            sets.into_iter()
                .map(|change| replica::effects::ChangeRec {
                    change,
                    rest: replica::effects::Rest::new(),
                })
                .collect(),
        );
        rest.push(w);
    }
    rest
}

/// Only the straight approach has been admitted, for the crew turned as it is. Feed names a geometric possibility only:
/// where the crew's node comes, and turned how.
#[derive(Clone, Debug)]
pub(crate) enum Approach {
    Straight(Vec3),
    Feed(Vec3, Quat),
    /// A supported carrier path stopped by another body. Never a walk grant.
    Passage(Walk),
}

#[derive(Clone, Debug)]
pub(crate) struct Admitted {
    pub part: Id,
    pub goal: (Id, u64),
    pub joins: Vec<Id>,
    pub approach: Approach,
}

impl Assembly {
    /// The same permitted final orientation for Put and its pre-seating body-cut query.
    pub(crate) fn seating_turn(
        &self,
        part_kind: &str,
        target_kind: &str,
        slot: Option<u64>,
        current: Quat,
        target: Quat,
    ) -> R<Quat> {
        let pose = |e| refusal("part-pose", format!("{e:?}"));
        let turned = match slot {
            Some(k) => slot_turn(&self.slot_turns, target_kind, k)?,
            None => Quat::IDENTITY,
        };
        if slot.is_some()
            && self
                .symmetric
                .contains(replica::world_model::plain(part_kind))
        {
            let ax = |q: Quat| q.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose);
            let (a, b) = (ax(current)?, ax(target.then(turned).map_err(pose)?)?);
            if i128::from(a.x) * i128::from(b.x) + i128::from(a.z) * i128::from(b.z) < 0 {
                return turned
                    .then(Quat::from_yaw_mdeg(180_000).map_err(pose)?)
                    .map_err(pose);
            }
        }
        Ok(turned)
    }

    /// Keep the active tracks, holds and pending commits when the world's definitions change.
    pub(crate) fn refresh(&mut self, rules: &Rules, structure: Structure) {
        self.seating.rules = rules.clone();
        self.seating.structure = structure;
    }

    pub fn new(header: Header, rules: Rules, structure: Structure) -> Assembly {
        Assembly {
            held_boxes: std::collections::BTreeSet::new(),
            closed: std::collections::BTreeSet::new(),
            symmetric: std::collections::BTreeSet::new(),
            slot_turns: BTreeMap::new(),
            // The ground and audience are each crew's own, set as it acts ([`Assembly::aim`]).
            seating: Seating::new(
                header.clone(),
                rules,
                structure,
                header.zone,
                Audience::Everyone,
            ),
            held: BTreeMap::new(),
            approaches: BTreeMap::new(),
            searches: BTreeMap::new(),
            feeds: BTreeMap::new(),
            not_from: BTreeMap::new(),
            turns: Turns::default(),
            searched: None,
            kept: BTreeMap::new(),
            stated: BTreeMap::new(),
            stalls: Stalls::default(),
            skipped: BTreeMap::new(),
            rounds: BTreeMap::new(),
            set_downs: BTreeMap::new(),
            sent: BTreeMap::new(),
            setting: BTreeMap::new(),
            committing: BTreeMap::new(),
            ready: Vec::new(),
            waits_started: false,
            shut_in: BTreeMap::new(),
            refused: Vec::new(),
            stopped: Vec::new(),
            moved: Vec::new(),
            returning: BTreeMap::new(),
        }
    }

    /// A crew already supporting a level standing part in a bay must retain its existing unseat release.
    /// This admits no held-box geometry: the unchanged release uses the part's current level representation.
    pub fn standing_release(&self, tree: &Tree, activity: Id, part: Id) -> bool {
        let node = |id| tree.handle(id).and_then(|h| tree.node(h));
        let Some(p) = node(part) else { return false };
        !stored_held_box(tree, part)
            && node(activity).is_some_and(|a| a.parent() == Some(part))
            && self.seating.structure.stands(p.kind().as_str())
            && p.parent()
                .and_then(node)
                .is_some_and(|b| self.is_bay(b.kind().as_str()))
            && tree
                .handle(part)
                .and_then(|h| xform_to(tree, h, tree.root()).ok())
                .and_then(|x| replica::kinds::solid::tilted(x.rot).ok())
                == Some(false)
    }

    /// Whether `kind` is a part B18 reads.
    pub fn is_part(&self, kind: &str) -> bool {
        self.seating.structure.is_part(kind)
    }

    /// Whether `kind` is a bay (B18's reading).
    pub fn is_bay(&self, kind: &str) -> bool {
        self.seating.structure.is_bay(kind)
    }

    /// Whether `kind` is an assembly's ([`sim::structure::Structure::is_assembly`]).
    pub fn is_assembly(&self, kind: &str) -> bool {
        self.seating.structure.is_assembly(kind)
    }

    /// Whether slot `slot` of `bay` on `tree` takes `load` as a crew's goal (#5373, T3 of #5269): refused
    /// `goal.not-a-bay` for a node B18 reads as no bay, `slot.unknown` for a slot its kind has not, `slot.occupied`
    /// naming what the slot holds, and `child-not-admitted` when the slot's kind does not admit the load's, as the
    /// seating's own commit would refuse it ([`Assembly::put`]); with no `load` known, only a filled slot.
    pub fn goal_admits(
        &self,
        tree: &Tree,
        rules: &Rules,
        bay: Id,
        slot: u64,
        load: Option<Id>,
    ) -> R<()> {
        let bk = kind_of(tree, bay)?;
        if !self.is_bay(bk.as_str()) {
            return Err(refusal("goal.not-a-bay", show(bay)));
        }
        let list = rules
            .kinds
            .get(bk.as_str())
            .and_then(|k| k.slots.get(&slot))
            .ok_or_else(|| refusal("slot.unknown", format!("{} has no slot {slot}", show(bay))))?;
        if let Some(other) = in_slot(tree, bay, slot) {
            return Err(refusal(
                "slot.occupied",
                format!("slot {slot} of {} holds {}", show(bay), show(other)),
            ));
        }
        // A load not known yet (a crew on the open ground before its lift): only a filled slot is refused.
        let Some(load) = load else {
            return Ok(());
        };
        let lk = kind_of(tree, load)?;
        let plain = replica::world_model::plain(lk.as_str());
        let owner = rules.kinds.get(lk.as_str()).map(|k| k.owner.as_str());
        if list.contains(plain) || (owner == Some("thing") && list.contains("thing")) {
            return Ok(());
        }
        Err(refusal(
            "child-not-admitted",
            format!(
                "slot {slot} of {} does not admit {plain} ({})",
                show(bay),
                show(load)
            ),
        ))
    }

    /// Who may see the parts that crews seat.
    pub(crate) fn audience(&self) -> replica::world_model::Audience {
        self.seating.audience
    }

    /// The joined-part rule (B18) the crews' seating is checked by.
    pub fn structure(&self) -> &Structure {
        &self.seating.structure
    }

    /// Whether the world's kinds join parts at all.
    pub fn any(&self) -> bool {
        !self.seating.structure.kinds().0.is_empty()
    }

    fn aim(&mut self, tree: &Tree, activity: Id, ground: Id) -> R<()> {
        self.seating.ground = ground;
        self.seating.audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        Ok(())
    }

    /// The seating's entries as a part waiting for its commit; with them, when `bay` is a bay whose slots it changed
    /// (#5374), what the bay's empty slots wait on now ([`sim::structure::F_WAITS`]), written on `tree` where it differs.
    #[allow(clippy::too_many_arguments)]
    fn drain(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        step: Step,
        bay: Option<Id>,
    ) {
        let waits = self.waits_written(tree, now, bay);
        self.seating.parts.push(waits);
        let effects: Vec<Effect> = self
            .seating
            .parts
            .drain(..)
            .flatten()
            .map(|mut e| {
                e.envelope.cause = Cause::Intent(by.0);
                e.envelope.actor = Actor::Soul(by.1);
                e
            })
            .collect();
        self.ready.push(Ready {
            by: Some(by),
            activity,
            step,
            effects,
            holders: Vec::new(),
        });
    }

    /// What bay `bay`'s empty slots wait on as `tree` has it now ([`sim::structure::F_WAITS`], #5374), written on
    /// `tree`, its entry returned to go in the same part as the change to the bay's slots (a seating, a take, a frame
    /// laid down, a retiring holder's set-down), even when the field holds it already: the entry names the bay, and its
    /// value is computed again at the part's commit ([`waits_at_commit`]), which leaves it out where the field holds it.
    /// Nothing for a node not a bay; a write refused is said and left out.
    pub fn waits_written(&self, tree: &mut Tree, now: Micros, bay: Option<Id>) -> Vec<Effect> {
        let Some((bay, (sets, _))) =
            bay.and_then(|b| Some((b, waits_change(tree, &self.seating.structure, b)?)))
        else {
            return Vec::new();
        };
        let Some(audience) = tree
            .handle(bay)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
        else {
            return Vec::new();
        };
        let body = replica::effects::Body::Changes(
            sets.into_iter()
                .map(|change| replica::effects::ChangeRec {
                    change,
                    rest: replica::effects::Rest::new(),
                })
                .collect(),
        );
        let mut log = sim::slots::hands::Log::new(
            self.seating.header.clone(),
            self.seating.rules.clone(),
            tree.next(),
        );
        match log.write(tree, now, vec![(bay, audience, body)]) {
            Ok(()) => log.parts.into_iter().flatten().collect(),
            Err(r) => {
                eprintln!("worldd: {}'s waits are not written: {r}", show(bay));
                Vec::new()
            }
        }
    }

    /// At the world's start (#5374, E209): every assembly whose facts ([`sim::structure::F_WAITS`],
    /// [`sim::structure::F_BRACED`]) are absent or not what they are now ([`Assembly::facts`]): a seeded or imported
    /// one, or one a creator's edit changed before a restart. Once; a restart with nothing changed writes nothing.
    pub fn start_waits(&mut self, tree: &Tree, now: Micros) -> Vec<Effect> {
        if std::mem::replace(&mut self.waits_started, true) {
            return Vec::new();
        }
        self.facts(tree, now)
    }

    /// Every assembly in `tree` whose facts ([`sim::structure::F_WAITS`], [`sim::structure::F_BRACED`]) are absent or
    /// not what they are now, its entry as the world's own: at the start ([`Assembly::start_waits`]) and right after a
    /// creator's edit (E209: one that placed an assembly or changed what fills one; the fields of the others hold
    /// already). Each is written in a part of its own (`crate::answers`), its value computed again there
    /// ([`waits_at_commit`]), so an assembly the rule refuses as it stands takes nothing else of the tick with it.
    pub fn facts(&self, tree: &Tree, now: Micros) -> Vec<Effect> {
        if !self.any() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            let Some(n) = tree.node(h) else { continue };
            todo.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            if !self.seating.structure.is_assembly(n.kind().as_str()) {
                continue;
            }
            let sets = match waits_set(tree, &self.seating.structure, n.id()) {
                Some(sets) if !sets.is_empty() => sets,
                _ => continue,
            };
            match crate::carrier::entry(tree, n.id(), sets, now, Cause::World, Actor::World) {
                Ok(e) => out.push(e),
                Err(r) => eprintln!("worldd: {}'s waits are not written: {r}", show(n.id())),
            }
        }
        out
    }

    /// `part:take` (`unseat` false) or `part:unseat` (true) by crew `activity`, whose carriers stand at `front` and
    /// `back` on `ground` (µm in its frame): the part into the crew's slot, written on `tree` and waiting in
    /// [`Assembly::ready`]. `crew`, for a part that is a load with grips: every carrier where it stands, each refused
    /// `part.grip-out-of-reach` by name when it does not reach its hold as the crew will hold the part (#5067), before
    /// anything is written. The crew's node is written where the part is ([`Taken`]); its carry takes it from there.
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &mut Minter,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        part: Id,
        (front, back): (Vec3, Vec3),
        ground: Id,
        unseat: bool,
        reach: i64,
        crew: Option<&Crew>,
    ) -> R<Taken> {
        let (taken, held) = self.take_check(
            tree,
            acts,
            activity,
            part,
            (front, back),
            ground,
            unseat,
            reach,
            crew,
        )?;
        let was = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        self.aim(tree, activity, ground)?;
        self.seating
            .take(tree, acts, mint, now, activity, part, taken.from, held)?;
        self.drain(tree, now, by, activity, Step::Taken, was);
        self.approaches.remove(&activity);
        self.held.insert(activity, part);
        Ok(taken)
    }

    /// An unseat's end carriers' walks to where [`unseat_place`] would have them (#7310), each judged as a put's step
    /// of its own carrier is ([`may_step`]): against the crew's other carriers and the walks already taken, every other
    /// body on the ground, and every box at a body's height (`around`), on the open ground only. An end whose walk is
    /// not clear stays where it stands. `wanted` is each end and where it would go, in order: front, then back.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn unseat_steps(
        &self,
        tree: &Tree,
        ground: Id,
        now: Micros,
        crew: &[Id],
        carriers: &[Carrier],
        node: (Vec3, Quat),
        wanted: &[(Carrier, Vec3)],
        walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
        around: &Around,
    ) -> R<Vec<Walk>> {
        let is_body = |k: &str| {
            let kinds = &self.seating.rules.kinds;
            kinds.get(k).is_some_and(|d| d.owner == "family")
        };
        let rule = StepRule {
            carriers,
            holds: &|_| false,
            from: node,
            to: node,
            track: 0,
            tree,
            ground,
            now,
            is_body: &is_body,
            crew,
            walkable,
            around,
            seen: Seen::default(),
        };
        let mut walks = Vec::new();
        for (c, to) in wanted {
            if *to != c.feet && may_step(&rule, c, &walks, *to)? {
                walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: *to,
                    speed: SET_IN_PACE,
                });
            }
        }
        Ok(walks)
    }

    /// [`Assembly::take`]'s checks, written nothing (#5412: a crew's `ready` is judged by them): the take as it would
    /// be written and the part's pose in the crew's slot, or the refusal the take would get.
    #[allow(clippy::too_many_arguments)]
    pub fn take_check(
        &self,
        tree: &Tree,
        acts: &Activities,
        activity: Id,
        part: Id,
        (front, back): (Vec3, Vec3),
        ground: Id,
        unseat: bool,
        reach: i64,
        crew: Option<&Crew>,
    ) -> R<(Taken, (Vec3, Quat))> {
        self.take_check_told(
            tree,
            acts,
            activity,
            part,
            (front, back),
            ground,
            unseat,
            reach,
            crew,
        )
        .map_err(NoLift::said)
    }

    /// [`Assembly::take_check`], the place a carrier out of reach of its grip is told to stand at as a value beside
    /// the refusal's words ([`OffGrip`], #8833), for the one who answers the take's Soul.
    #[allow(clippy::too_many_arguments)]
    pub fn take_check_told(
        &self,
        tree: &Tree,
        acts: &Activities,
        activity: Id,
        part: Id,
        (front, back): (Vec3, Vec3),
        ground: Id,
        unseat: bool,
        reach: i64,
        crew: Option<&Crew>,
    ) -> Result<(Taken, (Vec3, Quat)), NoLift> {
        // Every refusal made below is this function's own kind: the module's makers under their own names.
        fn refusal(name: &'static str, detail: impl Into<String>) -> NoLift {
            NoLift::Refused(self::refusal(name, detail))
        }
        let held_part_unproven =
            |tree: &Tree, activity: Id, part: Id, held: bool, standing: Option<Id>| {
                NoLift::from(held_part_unproven(tree, activity, part, held, standing))
            };
        if self.held.contains_key(&activity) {
            return Err(refusal("part.held", show(activity)));
        }
        let s = &self.seating.structure;
        if !s.is_crew(kind_of(tree, activity)?.as_str()) {
            return Err(refusal("part.not-a-crew", show(activity)));
        }
        if !s.is_part(kind_of(tree, part)?.as_str()) {
            return Err(refusal("part.not-a-part", show(part)));
        }
        if (stored_held_box(tree, part)
            || self
                .held_boxes
                .contains(replica::world_model::plain(kind_of(tree, part)?.as_str())))
            && !(unseat && self.standing_release(tree, activity, part))
        {
            return Err(held_part_unproven(
                tree,
                activity,
                part,
                false,
                self.standing_release(tree, activity, part).then_some(part),
            ));
        }
        let ph = tree
            .handle(part)
            .ok_or_else(|| refusal("part-missing", show(part)))?;
        let owner = |id: Id| {
            kind_of(tree, id).ok().and_then(|k| {
                self.seating
                    .rules
                    .kinds
                    .get(k.as_str())
                    .map(|d| d.owner.clone())
            })
        };
        if let Some(p) = tree.node(ph).and_then(|n| n.parent()) {
            match owner(p).as_deref() {
                Some("family") => return Err(refusal("part.in-a-hand", show(p))),
                Some("activity") if p != activity => {
                    return Err(refusal("part.held-by-another", show(p)));
                }
                _ => {}
            }
        }
        if let Some(other) = tree
            .children(ph)
            .unwrap_or(&[])
            .iter()
            .filter_map(|h| tree.node(*h))
            .map(|n| n.id())
            // A hold of fewer than two may be taken over: its holder cannot carry the part out alone.
            .find(|c| {
                *c != activity
                    && owner(*c).as_deref() == Some("activity")
                    && acts.members(*c).map_or(0, <[_]>::len) >= 2
            })
        {
            return Err(refusal("part.held-by-another", show(other)));
        }
        let gh = tree
            .handle(ground)
            .ok_or_else(|| refusal("part-missing", show(ground)))?;
        let in_bay = tree
            .node(ph)
            .and_then(|n| n.parent())
            .map(|p| kind_of(tree, p))
            .transpose()?
            .is_some_and(|k| self.seating.structure.is_bay(k.as_str()));
        // #9142: a crew of a build takes a loose part off one of its floors as a seated one is taken out.
        let on_floor = || {
            use crate::engine::steps::{lies_above::lies_above, member_parent};
            let build = member_parent(tree, activity).unwrap_or(activity);
            let plan = tree.node(tree.handle(build)?)?.parent()?;
            lies_above(tree, part, (plan, ground)).then_some(())
        };
        match (unseat, in_bay) {
            (true, false) if on_floor().is_some() => {}
            (true, false) => return Err(refusal("part.not-seated", show(part))),
            (false, true) => return Err(refusal("part.seated", show(part))),
            _ => {}
        }
        let at = xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        let rested = tree.node(ph).and_then(|n| n.parent()) == Some(ground);
        let middle = Vec3::new(
            (front.x + back.x) / 2,
            (front.y + back.y) / 2,
            (front.z + back.z) / 2,
        );
        within_reach(at.pos.y - middle.y, reach)?;
        // A part that lies is measured, and held, by its middle (a laid frame's origin is its foot, 1.2 m from it), as
        // the lift measures it; one that stands, or one of no entry, by its origin.
        let pose = |e| refusal("part-pose", format!("{e:?}"));
        let lies = match crew {
            Some(c) => c.load.lies_along(at.rot)?.is_some(),
            None => false,
        };
        let off = match crew {
            Some(c) if lies => at.rot.rotate(c.load.middle).map_err(pose)?,
            _ => Vec3::ZERO,
        };
        let (dx, dz) = (
            i128::from(at.pos.x + off.x - middle.x),
            i128::from(at.pos.z + off.z - middle.z),
        );
        if dx * dx + dz * dz > i128::from(GRASP).pow(2) {
            return Err(refusal(
                "part.out-of-reach",
                format!(
                    "{} is {} mm from the middle of its carriers",
                    show(part),
                    (dx * dx + dz * dz).isqrt() / 1000
                ),
            ));
        }
        let turn = yaw_toward([front.x - back.x, front.z - back.z])?;
        let inside = conj(turn)?
            .then(at.rot)
            .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
        // A part that lies (a frame laid flat, whose origin is its foot) is held by its middle between its carriers, as a
        // lift holds it: its origin at their middle would put both its grips on one side of them, out of one's reach.
        // One that stands, or whose origin is over its middle already (a beam), is held where its origin is.
        let slot = match crew {
            Some(c) if lies => {
                let m = inside.rotate(c.load.middle).map_err(pose)?;
                Vec3::new(-m.x, 0, -m.z)
            }
            _ => Vec3::ZERO,
        };
        // #5067: the carry's own height: a part that stands as it is held is lifted clear of the ground, any other
        // carried where a standing body holds it (`Load::held_at`).
        let height = match crew {
            Some(c) => c.load.held_at(slot, inside)?.carried,
            None => HEIGHT,
        };
        let frame = Vec3::new(middle.x, middle.y + height, middle.z);
        // The crew's node is set where the part is, so its change of parent moves nothing (#5067): from there the
        // crew's carry takes it into its carriers' hands on a track (`Carry::take_up`), never in one step.
        let slid = turn.rotate(slot).map_err(pose)?;
        let from = Vec3::new(at.pos.x - slid.x, at.pos.y - slid.y, at.pos.z - slid.z);
        // #5067: every carrier reaches the hold the carry's rule gives it, as the crew will hold the part (the node
        // where the take holds it, the part in its slot turned as it is).
        let carriers = match crew {
            Some(crew) => crew.carriers((slot, inside))?,
            None => Vec::new(),
        };
        // #6152: one rule, chosen here and kept by the carry. A take lifts its part straight up and the carry holds it
        // there, off its carriers' middle, when every carrier reaches its grip there; otherwise (and for an unseat)
        // it brings the part to their middle on its track, and reach is judged there (`Carry::take_up`).
        let up = Carry::straight_up((from, turn), (frame, turn)).0;
        let held = !unseat && out_of_reach(&carriers, (up, turn)).is_ok();
        let held_at = if held { up } else { frame };
        // E202: refused naming the grip and where to stand for it.
        if let Some(c) = crew {
            let axis = c.load.lies_along(at.rot)?;
            let m = [at.pos.x + off.x, at.pos.z + off.z];
            c.reach_told((slot, inside), (held_at, turn), m, axis)?;
        }
        out_of_reach(&carriers, (held_at, turn))?;
        Ok((
            Taken {
                from: (from, turn),
                to: (frame, turn),
                lay: (at.pos, at.rot),
                carriers,
                rested,
                held,
            },
            (slot, inside),
        ))
    }

    /// The take of `part:raise` and `part:lower` (#5067): `part`, lying or standing on `ground`, into crew `activity`'s
    /// slot with the crew's node set where the part is, turned as it is, so the part rides it unturned at its origin
    /// (its foot) and nothing moves. Written on `tree` and waiting in [`Assembly::ready`] as a take. Returns where the
    /// part is on `ground`.
    #[allow(clippy::too_many_arguments)]
    pub fn pivot(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &mut Minter,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        part: Id,
        ground: Id,
    ) -> R<(Vec3, Quat)> {
        if self.held.contains_key(&activity) {
            return Err(refusal("part.held", show(activity)));
        }
        let s = &self.seating.structure;
        if !s.is_crew(kind_of(tree, activity)?.as_str()) {
            return Err(refusal("part.not-a-crew", show(activity)));
        }
        if !s.is_part(kind_of(tree, part)?.as_str()) {
            return Err(refusal("part.not-a-part", show(part)));
        }
        let (ph, gh) = match (tree.handle(part), tree.handle(ground)) {
            (Some(p), Some(g)) => (p, g),
            _ => return Err(refusal("part-missing", show(part))),
        };
        let owner = |id: Id| {
            kind_of(tree, id).ok().and_then(|k| {
                self.seating
                    .rules
                    .kinds
                    .get(k.as_str())
                    .map(|d| d.owner.clone())
            })
        };
        // Another crew of two or more on the part holds it: theirs to raise or lower.
        if let Some(other) = tree
            .children(ph)
            .unwrap_or(&[])
            .iter()
            .filter_map(|h| tree.node(*h))
            .map(|n| n.id())
            .find(|c| {
                *c != activity
                    && owner(*c).as_deref() == Some("activity")
                    && acts.members(*c).map_or(0, <[_]>::len) >= 2
            })
        {
            return Err(refusal("part.held-by-another", show(other)));
        }
        let at = xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        let was = tree.node(ph).and_then(|n| n.parent());
        self.aim(tree, activity, ground)?;
        self.seating.take(
            tree,
            acts,
            mint,
            now,
            activity,
            part,
            (at.pos, at.rot),
            (Vec3::ZERO, Quat::IDENTITY),
        )?;
        self.drain(tree, now, by, activity, Step::Taken, was);
        self.approaches.remove(&activity);
        self.held.insert(activity, part);
        Ok((at.pos, at.rot))
    }

    /// The end of a raise or a lowering (#5067): crew `activity`'s `part` out of its slot onto `ground` at `at` (its
    /// position and turn there), its crew holding it on (`hold`: a part stood up, their node under it) or their node at
    /// rest (one laid down). No track: the part is there already. Checked as a seating is (`site.occupied` when a body
    /// stands where it would be, each body judged by its own `radius`, mm, its size class's: #7584), its crew's feet at
    /// height `feet` on `ground`, then written on `tree` and waiting in [`Assembly::ready`] as a seating.
    #[allow(clippy::too_many_arguments)]
    pub fn settle(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &mut Minter,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        part: Id,
        ground: Id,
        at: (Vec3, Quat),
        hold: bool,
        (feet, reach): (i64, i64),
        room: &dyn Fn(Id) -> Room,
    ) -> R<()> {
        let target = Target {
            to: Frame {
                node: ground,
                slot: None,
            },
            place: at.0,
            turn: at.1,
            at: at.0,
            joins: Vec::new(),
            hold,
        };
        self.aim(tree, activity, ground)?;
        let done = self
            .seating
            .check_by(
                tree,
                acts,
                &mut mint.clone(),
                activity,
                part,
                &target,
                (feet, reach),
                &[],
                room,
            )
            .and_then(|()| {
                self.seating
                    .put(tree, acts, mint, now, activity, part, &target)
            });
        if let Err(r) = done {
            self.seating.parts.clear();
            return Err(r);
        }
        self.drain(tree, now, by, activity, Step::Seated, None);
        Ok(())
    }

    /// The end of a raise into a holder's slot (#5067): crew `activity`'s `part`, standing at `at` (the slot's point on
    /// the crew's ground, the part slid there), seated in slot `k` of `holder` with its crew holding it, their node
    /// under it. Checked as a seating is (`slot.occupied`, `site.occupied`, the holder's rules), then written on `tree`
    /// and waiting in [`Assembly::ready`] as a seating. A standing part in a holder is joined to nothing by default, as
    /// a put's is. Each body where the part goes is judged by its own `radius` (mm, its size class's: #7584), and its
    /// height from its crew's `feet`, as [`Assembly::settle`] judges them.
    #[allow(clippy::too_many_arguments)]
    pub fn settle_into(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &mut Minter,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        part: Id,
        (holder, k, at, turned): (Id, u64, Vec3, Quat),
        ground: Id,
        (feet, reach): (i64, i64),
        room: &dyn Fn(Id) -> Room,
    ) -> R<()> {
        self.aim(tree, activity, ground)?;
        // Turned as the slot, or a half turn from it for a part the same either way (`turned`: its pose on the ground).
        let turn = {
            let (bh, gh) = tree
                .handle(holder)
                .zip(tree.handle(ground))
                .ok_or_else(|| refusal("part-nowhere", show(holder)))?;
            let x = xform_to(tree, bh, gh).map_err(|e| refusal("part-pose", e))?;
            conj(x.rot)?
                .then(turned)
                .map_err(|e| refusal("part-pose", format!("{e:?}")))?
        };
        let target = Target {
            to: Frame {
                node: holder,
                slot: Some(k),
            },
            place: Vec3::ZERO,
            turn,
            at,
            joins: Vec::new(),
            hold: true,
        };
        let done = self
            .seating
            .check_by(
                tree,
                acts,
                &mut mint.clone(),
                activity,
                part,
                &target,
                (feet, reach),
                &[],
                room,
            )
            .and_then(|()| {
                self.seating
                    .put(tree, acts, mint, now, activity, part, &target)
            });
        if let Err(r) = done {
            self.seating.parts.clear();
            return Err(r);
        }
        self.drain(tree, now, by, activity, Step::Seated, Some(holder));
        Ok(())
    }

    /// `part:put` by crew `activity`, its node now at `from` on `ground` and its members reaching `reach` µm: the
    /// part to `to`'s slot `slot` (or to `point` in `to`'s frame), joined to `joins` (by default, a bearing part to the
    /// bay's standing parts, a resting part to its bearing ones). `carriers`: everyone holding the part, each within
    /// reach of its hold where the set-in track starts, and to its end standing within reach or walking beside the part
    /// ([`ways`], `walkable` as there), or the put is refused `part.grip-out-of-reach` (#5067). `places`: each
    /// carrier's place from the crew's node, in its frame (µm), where one that would stand where the part goes, or
    /// one off its place and out of reach, is walked to (#5528). One who still would is stepped to the first point
    /// clear of the part on its line, else on that line turned up to 90° either way ([`clear_out`], #7187), at most
    /// [`STEP_OUT`] beyond its place or where it would stand, that passes [`may_step`] against all that is `around`
    /// (#5612); when one has none, the put is refused naming the first such.
    /// Refused before anyone moves; else the set-in track is written on `tree`, the seating waits for its end
    /// ([`Assembly::due`]), and the walks returned are the caller's to start.
    #[allow(clippy::too_many_arguments)]
    pub fn put(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &Minter,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        (to, slot, point): (Id, Option<u64>, Option<Vec3>),
        joins: Option<Vec<Id>>,
        reach: i64,
        from: (Vec3, Quat),
        ground: Id,
        apart: i64,
        carriers: &[Carrier],
        places: &[(Id, Vec3)],
        walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
        feed: Option<&Feed<Tree>>,
        around: &Around,
    ) -> R<(Vec<Effect>, Vec<Walk>)> {
        self.put_in(
            tree,
            acts,
            mint,
            now,
            by,
            activity,
            (to, slot, point),
            joins,
            reach,
            from,
            ground,
            apart,
            carriers,
            places,
            walkable,
            feed,
            around,
            None,
        )
    }

    /// What the check of a place ([`sim::activity::seating::Seating::check_by`]) refused crew `at.0`'s part `at.1` for
    /// (#8717): for a body standing where the part goes, that body, found by the check's own test, and the next step
    /// ([`next_put`]). Any other refusal is given back as it is and states no fact.
    fn place_refused(
        &self,
        tree: &Tree,
        (activity, part): (Id, Id),
        target: &Target,
        room: &dyn Fn(Id) -> Room,
        walking: &[Id],
        r: Refusal,
    ) -> Stated {
        let kinds = &self.seating.rules.kinds;
        let body = |k: &str| kinds.get(k).is_some_and(|d| d.owner == "family");
        let (to, place, turn) = (target.to, target.place, target.turn);
        let who = || {
            let ground = self.seating.ground;
            sim::ground::scene::stands_in_but(
                tree, ground, part, to, place, turn, room, &body, walking,
            )
            .ok()
            .flatten()
        };
        let mut stated = match (r.name == OCCUPIED).then(who).flatten() {
            Some(who) => in_the_way(OCCUPIED, tree, &self.closed, who, |who| {
                format!("{who} stands where {} would be", show(part))
            }),
            None => r.into(),
        };
        stated.refusal = next_put(stated.refusal, activity, target);
        stated
    }

    /// `check` of crew `key`'s set-in, given the kinds of closed container; refused, the set-in is dropped and what the
    /// refusal was tested against is kept (#8717).
    pub(crate) fn check_fit(
        &mut self,
        key: Id,
        check: impl FnOnce(&Setting, &std::collections::BTreeSet<String>) -> Result<(), Stated>,
    ) -> R<()> {
        if let Some(s) = self.setting.get(&key)
            && let Err(stated) = check(s, &self.closed)
        {
            self.setting.remove(&key);
            return Err(Self::state(&mut self.stated, key, stated));
        }
        Ok(())
    }

    /// Only the forward step actually admitted for this part. In particular,
    /// neither the return nor an interrupted attempt owns a passage.
    pub(crate) fn passing(&self, crew: Id, part: Id, ground: Id, walk: Walk) -> bool {
        self.setting.get(&crew).is_some_and(|s| {
            s.part == part
                && s.ground == ground
                && s.blocked.is_none()
                && !s.halted
                && s.paused.is_none()
                && (s.walks.contains(&walk) || s.asides.iter().any(|a| a.walk == walk && !a.back))
        })
    }

    pub(crate) fn fitting(&self) -> impl Iterator<Item = (Id, &Setting)> {
        self.setting
            .iter()
            .map(|(&k, s)| (k, s))
            // A prepared seat still lives in the crew slot until its write.
            // Keep the last checked pose occupied, with no further fit steps.
            .chain(self.committing.iter().map(|(&k, s)| (k, s)))
            .chain(self.returning.iter().map(|(&k, (s, ..))| (k, s)))
    }

    pub(crate) fn fit_step(
        &mut self,
        key: Id,
        at: Micros,
    ) -> Option<(&mut Setting, (Vec3, Quat), bool)> {
        if let Some(s) = self.setting.get_mut(&key) {
            let node = s.on(at);
            return Some((s, node, false));
        }
        let (s, end, from, start) = self.returning.get_mut(&key)?;
        if s.paused.is_some() {
            return None;
        }
        let node = match s.via {
            Some(_) => s.on(s.t0 + (*end - at).max(0)),
            None => between(*from, s.start, (*start, *end), at).unwrap_or(s.start),
        };
        Some((s, node, true))
    }
}

#[cfg(test)]
mod tests;
