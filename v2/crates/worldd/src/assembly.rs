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

pub(crate) mod over;
pub(crate) mod search;
use over::on_legs;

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

/// Whether hold `h`'s two hands are its grip's authored pair (`hand_offsets_mm`, #7755). Only an authored pair is
/// judged hand by hand ([`Carrier::hands`]); default contacts, 0.1 m either side along the load, are judged at their
/// middle, as the load's own places are made (`Load::reach`, `Load::hold_along`), so a crew at them is not refused.
pub fn authored_hands(grips: &[Grip], h: &grips::Hold) -> bool {
    let Some([a, b]) = grips
        .iter()
        .find(|g| g.name == h.grip)
        .and_then(|g| g.hand_offsets)
    else {
        return false;
    };
    let [p, q] = h.hands;
    let (d, o) = (
        [q.x - p.x, q.y - p.y, q.z - p.z],
        [b.x - a.x, b.y - a.y, b.z - a.z],
    );
    d == o || d == o.map(|v| -v)
}

/// How far below its feet a member reaches a hold, µm (#5434): one standing on a level above the load (a deck, a
/// loft) bends to it this far and no farther.
pub const HOLD_BELOW: i64 = 500_000;

/// The reach of a member whose standing reach is `reach` (#5434): its own while it stands on a floor; none at all
/// (every hold is out of reach, [`out_of_reach`]) while it does not: seated, lying, on a ladder or a stair's run.
pub fn reach_standing(stands: bool, reach: i64) -> i64 {
    if stands { reach } else { i64::MIN }
}

/// `part.grip-out-of-reach`, naming the first of `carriers` that would not reach where it holds the part with the crew's
/// node at `node` (on the crew's ground, µm): more than its reach from it on the plan ([`Carrier::plan_reach`]), or it more than the
/// carrier's standing reach above its feet, or (#5434) [`HOLD_BELOW`] or more below them. A carrier's feet are given
/// in the crew's ground's frame, height included, whatever level it stands on.
pub fn out_of_reach(carriers: &[Carrier], node: (Vec3, Quat)) -> R<()> {
    for c in carriers {
        for grip in c.hands.unwrap_or([c.grip; 2]) {
            let (squared, up, beyond) = stretch(c, grip, node)?;
            if !beyond {
                continue;
            }
            let off = squared.isqrt();
            if c.reach == i64::MIN {
                return Err(refusal(
                    "part.grip-out-of-reach",
                    format!(
                        "{} does not stand on a floor (seated, lying or on a ladder), so it reaches no hold; next: \
                         stand first",
                        show(c.body)
                    ),
                ));
            }
            if up <= -HOLD_BELOW {
                return Err(refusal(
                    "part.grip-out-of-reach",
                    format!(
                        "{} would stand {} mm from its grip, {} mm above it; a hold is less than {} mm below the feet",
                        show(c.body),
                        off / 1000,
                        -up / 1000,
                        HOLD_BELOW / 1000
                    ),
                ));
            }
            return Err(refusal(
                "part.grip-out-of-reach",
                format!(
                    "{} would stand {} mm from its grip, {} mm below it; at most {} mm and {} mm",
                    show(c.body),
                    off / 1000,
                    up / 1000,
                    c.plan_reach() / 1000,
                    c.reach / 1000
                ),
            ));
        }
    }
    Ok(())
}

/// How far `c`'s hand at `grip` is from its feet with the crew's node at `node`: on the plan (squared, µm) and up, and
/// whether that is out of its reach, by the rule of [`out_of_reach`].
fn stretch(c: &Carrier, grip: Vec3, node: (Vec3, Quat)) -> R<(i128, i64, bool)> {
    let g = node
        .1
        .rotate(grip)
        .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
    let at = Vec3::new(node.0.x + g.x, node.0.y + g.y, node.0.z + g.z);
    let (dx, dz) = (i128::from(at.x - c.feet.x), i128::from(at.z - c.feet.z));
    let squared = dx * dx + dz * dz;
    let up = at.y - c.feet.y;
    // Each hand of an authored pair to the last µm; the one hold of the others to the whole µm.
    let least = match c.hands {
        Some(_) => i128::from(c.plan_reach()).pow(2) + 1,
        None => i128::from(c.plan_reach() + 1).pow(2),
    };
    let beyond = c.reach == i64::MIN || up <= -HOLD_BELOW || squared >= least || up > c.reach;
    Ok((squared, up, beyond))
}

/// Whether `c` reaches its hold with the crew's node at `node`: [`out_of_reach`], with nothing said of why not.
pub(crate) fn reaches(c: &Carrier, node: (Vec3, Quat)) -> bool {
    let hands = c.hands.unwrap_or([c.grip; 2]);
    let other = c.hands.is_some();
    let near = |grip| stretch(c, grip, node).is_ok_and(|s| !s.2);
    near(hands[0]) && (!other || near(hands[1]))
}

/// A carrier's walk beside its crew's part on a set-in track or its way back (#5067): its body, where it stands when
/// the track starts and when it ends, on the crew's ground (µm), and its pace, µm a second. The world carries its
/// body along that straight line (`sim::controller::Track`), never a jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walk {
    pub body: Id,
    pub from: Vec3,
    pub to: Vec3,
    pub speed: i64,
}

/// #7794: a part on its way with its crew walking beside it, held where it is ([`Assembly::paused_pass`]).
pub(crate) struct PausedPass {
    pub part: Id,
    pub ground: Id,
    pub by: Id,
    pub walks: [Walk; 2],
}

/// #9142: a part held on its way for a body in its own way or in a carrier's ([`Assembly::held_up`]): where its crew's
/// node is on the ground, and the walks of those who carry it.
pub(crate) struct HeldUp {
    pub part: Id,
    pub ground: Id,
    pub by: Id,
    pub node: (Vec3, Quat),
    pub walks: Vec<Walk>,
}

impl Walk {
    /// The same walk the other way, in `span` µs: the way back of a seating refused.
    pub fn back(&self, span: Micros) -> Walk {
        Walk {
            body: self.body,
            from: self.to,
            to: self.from,
            speed: pace(self.from, self.to, span),
        }
    }
}

/// The pace, µm a second, that takes a body from `a` to `b` on the plan [`WALK_EARLY`] before `span` µs are over.
pub(crate) fn pace(a: Vec3, b: Vec3, span: Micros) -> i64 {
    let far = (i128::from(b.x - a.x).pow(2) + i128::from(b.z - a.z).pow(2)).isqrt();
    let time = i128::from((span - WALK_EARLY).max(WALK_EARLY));
    // Rounded up: never a step late.
    i64::try_from((far * 1_000_000 + time - 1) / time)
        .unwrap_or(i64::MAX)
        .max(1)
}

/// Who stands and who walks on a set-in track from `from` to `to` (the crew's node's position at each end, its turn
/// `turn` all the way), of `carriers`, the crew's `ends` its front and its back (#5067, see the module's notes).
/// `walkable(body, a, b)`: whether `body` may walk the straight way from `a` to `b` on its ground now. Each walk from
/// where the carrier stands to the same place from the part at the track's end; its pace is set by the track's time
/// ([`Walk::back`], [`Assembly::put`]). `part.grip-out-of-reach`, naming the carrier, when one is out of reach where
/// the track starts, or could neither stand within reach to its end nor walk beside the part.
pub fn ways(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: Vec3,
    to: Vec3,
    turn: Quat,
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
) -> R<Vec<Walk>> {
    ways_turning(carriers, ends, from, to, (turn, turn), walkable)
}

/// [`ways`] for a set-in whose node turns from `turns.0` where it starts to `turns.1` where it ends (#5067: the part
/// seated turned as its slot is): each carrier's reach at the end is judged with the end's turn.
pub fn ways_turning(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: Vec3,
    to: Vec3,
    (turn, end_turn): (Quat, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
) -> R<Vec<Walk>> {
    out_of_reach(carriers, (from, turn))?;
    let (held_turn, turn) = (turn, end_turn);
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    if far <= i128::from(WALK_LEAST) {
        // A set-in this short walks nobody beside the part; one a few centimetres out of reach where it ends steps toward
        // its hold, as on a longer track (#5528, [`step_in`]): a set-down where its crew stands moves the part off its
        // carriers by as much as that (#7233: a free set-down left a carrier 711 mm from its hold where it ended).
        let mut walks = Vec::new();
        for c in carriers {
            let Err(r) = out_of_reach(&[*c], (to, turn)) else {
                continue;
            };
            match step_in(c, (to, turn)).filter(|p| walkable(c.body, c.feet, *p)) {
                Some(p) => walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: p,
                    speed: 0,
                }),
                None => return Err(r),
            }
        }
        return Ok(walks);
    }
    let mut walks = Vec::new();
    for c in carriers {
        let beside = Vec3::new(c.feet.x + dx, c.feet.y, c.feet.z + dz);
        let stands = out_of_reach(&[*c], (to, turn));
        let walks_it = match (ends.contains(&c.body), &stands) {
            // The front and the back stand when they can.
            (true, Ok(())) => false,
            // #7755: one whose hold's middle is in reach where the track ends but not one hand steps toward that hand
            // (below, #5528), as it would stand, rather than walk the track beside the part.
            (true, Err(_))
                if out_of_reach(&[Carrier { hands: None, ..*c }], (to, turn)).is_ok()
                    && step_in(c, (to, turn)).is_some_and(|p| walkable(c.body, c.feet, p)) =>
            {
                false
            }
            // One walks beside the part only where it reaches its hold from there (#9131): a walk beside a part that
            // ends above its walker's reach is no way of holding it. One that does not is judged as one who stands.
            // Where the set-in itself tilts the part (stood on its end, say), only its rise is asked, with the turn it
            // is held at: what the tilt adds to one end's height is not judged here, as before.
            _ => {
                let there = Carrier { feet: beside, ..*c };
                let reaches = |q| out_of_reach(&[there], (to, q)).is_ok();
                walkable(c.body, c.feet, beside)
                    && (reaches(turn) || tilted(c.grip, held_turn, turn)? && reaches(held_turn))
            }
        };
        if walks_it {
            walks.push(Walk {
                body: c.body,
                from: c.feet,
                to: beside,
                speed: 0,
            });
        } else if let Err(r) = stands {
            // #5528: one a few centimetres out of reach where the track ends (its walk ended that far off its mark)
            // steps toward its hold, there, until it is [`STEP_MARGIN`] inside its reach, over ground it can walk.
            if let Some(p) = step_in(c, (to, turn))
                && walkable(c.body, c.feet, p)
            {
                walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: p,
                    speed: 0,
                });
                continue;
            }
            // #7181: its place beside the part where the track ends is no ground it can walk (a body's room from a
            // post beside the place the part goes, say): it walks instead to the nearest place beyond it on its own
            // line from its hold, still within reach at every tick.
            if let Some(p) = step_beyond(c, (to, turn), beside, &|p| walkable(c.body, c.feet, p)) {
                walks.push(Walk {
                    body: c.body,
                    from: c.feet,
                    to: p,
                    speed: 0,
                });
                continue;
            }
            return Err(refusal(
                r.name,
                format!(
                    "{}; and the way beside the part, to ({}, {}) mm, is not ground it can walk",
                    r.detail,
                    beside.x / 1000,
                    beside.z / 1000
                ),
            ));
        }
    }
    Ok(walks)
}

/// Who of `carriers` a part goes into on its way through `track`, its node's poses ([`Feed::into`]): one who stands still
/// for it. Those in `walkers` go with it.
fn goes_into<T>(
    carriers: &[Carrier],
    walkers: &[Id],
    track: &[(Vec3, Quat)],
    feed: &Feed<T>,
) -> Option<Id> {
    let into = |c: &&Carrier| track.windows(2).any(|leg| (feed.into)(c, leg[0], leg[1]));
    let mut stand = carriers.iter().filter(|c| !walkers.contains(&c.body));
    stand.find(into).map(|c| c.body)
}

/// Whether turning the node from `a` to `b` moves hold `grip` (the node's frame) up or down by more than
/// [`WALK_LEAST`]: the set-in tilts the part, it does not only bring it to another height.
fn tilted(grip: Vec3, a: Quat, b: Quat) -> R<bool> {
    let up = |q: Quat| {
        let g = q
            .rotate(grip)
            .map_err(|e| refusal("part-pose", format!("{e:?}")))?;
        Ok(g.y)
    };
    Ok((up(b)? - up(a)?).abs() > WALK_LEAST)
}

/// The farthest a carrier steps toward its hold where a set-in ends, µm (#5528): a crew walk ends within 0.3 m of its
/// goal; one farther off is refused as before.
const STEP_IN: i64 = 300_000;
/// How far inside its reach a carrier stepping toward its hold stops, µm (#5528): its step is no longer than it
/// needs; the world carries it there exactly.
const STEP_MARGIN: i64 = 10_000;

/// Where carrier `c`, out of reach of its hold with the crew's node at `node`, stands [`STEP_MARGIN`] inside its reach
/// on the straight way from its feet toward the hold on the plan (#5528); none when that is more than [`STEP_IN`] away
/// or the hold is above its standing reach. The hold is its hand contact farthest from its feet (#7755: both reach).
fn step_in(c: &Carrier, node: (Vec3, Quat)) -> Option<Vec3> {
    let off = |a: &Vec3| i128::from(c.feet.x - a.x).pow(2) + i128::from(c.feet.z - a.z).pow(2);
    let at = c
        .hands
        .unwrap_or([c.grip; 2])
        .into_iter()
        .map(|h| {
            let g = node.1.rotate(h).ok()?;
            Some(Vec3::new(node.0.x + g.x, node.0.y + g.y, node.0.z + g.z))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max_by_key(off)?;
    if at.y - c.feet.y > c.reach {
        return None;
    }
    let (dx, dz) = (c.feet.x - at.x, c.feet.z - at.z);
    let off = i64::try_from((i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt()).ok()?;
    let want = c.plan_reach() - STEP_MARGIN;
    if off <= want || off - want > STEP_IN {
        return None;
    }
    let p = Vec3::new(at.x + dx * want / off, c.feet.y, at.z + dz * want / off);
    out_of_reach(&[Carrier { feet: p, ..*c }], node)
        .is_ok()
        .then_some(p)
}

/// How far a part's hold moves on a set-in while a carrier who walks beside it has arrived and stands, µm: the track's
/// pace over [`WALK_EARLY`] (#7181).
const STEP_LEAD: i64 = SET_IN_PACE * WALK_EARLY / 1_000_000;

/// Where carrier `c` walks on a set-in when its place `beside` the part where the track ends (its place from the part
/// kept, the crew's node at `node`) is no ground it may walk to (#7181): the first point beyond `beside` on the line
/// from its hold through it, every [`STEP_OUT_BY`] up to [`STEP_IN`] farther, that it may walk to straight from its
/// feet (`walked`) and from which it still reaches its hold ([`STEP_MARGIN`] and [`STEP_LEAD`] inside its reach). The
/// line from its hold is the line it already stands on from the part (an end carrier's along the part, a side
/// carrier's across it), so it keeps its hold and its side, and stands only farther from what it may not walk on.
/// None when there is no such point, or its hold is above its standing reach.
///
/// In reach at every tick of the set-in: it starts in reach (the put checks every carrier where the track starts),
/// its walk and its hold's track are both straight, so how far apart they are is largest at an end of the walk; it
/// arrives [`WALK_EARLY`] before the track ends, and its hold comes at most [`STEP_LEAD`] nearer in that time, which
/// its place keeps in hand.
pub(crate) fn step_beyond(
    c: &Carrier,
    node: (Vec3, Quat),
    beside: Vec3,
    walked: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let g = node.1.rotate(c.grip).ok()?;
    let at = Vec3::new(node.0.x + g.x, node.0.y + g.y, node.0.z + g.z);
    if at.y - beside.y > c.reach {
        return None;
    }
    let (dx, dz) = (
        i128::from(beside.x) - i128::from(at.x),
        i128::from(beside.z) - i128::from(at.z),
    );
    let off = (dx * dx + dz * dz).isqrt();
    if off == 0 {
        return None;
    }
    let most = i128::from(c.plan_reach() - STEP_MARGIN - STEP_LEAD).min(off + i128::from(STEP_IN));
    let mut r = off + i128::from(STEP_OUT_BY);
    while r <= most {
        let p = Vec3::new(
            at.x + i64::try_from(dx * r / off).ok()?,
            beside.y,
            at.z + i64::try_from(dz * r / off).ok()?,
        );
        if out_of_reach(&[Carrier { feet: p, ..*c }], node).is_ok() && walked(p) {
            return Some(p);
        }
        r += i128::from(STEP_OUT_BY);
    }
    None
}

/// Where an unseat's end standing at `feet` stands squared onto its part's line (#7310), on the plan at its height:
/// on the part's long `axis` through its `middle`, on its hold's (`hold`) side, as far from the middle as it stands, but
/// never nearer than its own place (its hold put on that line, pushed out by the load's reach of that end, `reach`:
/// the load's [`Load::reach`], the back's for the axis' minus side, the front's for its plus side). A walk to its place
/// ends some centimetres off it, and where the place is no ground (a rack beam's, by an upright) beyond it.
pub(crate) fn end_place(
    hold: Vec3,
    middle: Vec3,
    axis: [i64; 2],
    reach: [i64; 2],
    feet: Vec3,
) -> Option<Vec3> {
    let n = (i128::from(axis[0]).pow(2) + i128::from(axis[1]).pow(2)).isqrt();
    if n == 0 {
        return None;
    }
    let along = |p: Vec3| {
        (i128::from(p.x - middle.x) * i128::from(axis[0])
            + i128::from(p.z - middle.z) * i128::from(axis[1]))
            / n
    };
    let (h, stands) = (along(hold), along(feet));
    let out = match h < 0 {
        true => (h - i128::from(reach[0])).min(stands),
        false => (h + i128::from(reach[1])).max(stands),
    };
    let at = |m: i64, a: i64| m + i64::try_from(out * i128::from(a) / n).unwrap_or(0);
    Some(Vec3::new(
        at(middle.x, axis[0]),
        feet.y,
        at(middle.z, axis[1]),
    ))
}

/// Where an unseat's end carrier `c` stands to take its part out (#7310), the crew's node holding the part at `node`:
/// none when it may stay where it stands. An end off its own `place` on the part's line (a walk to it ends within
/// some centimetres) walks to it when the way there is `ground`: the crew holds the part along its carriers' line,
/// and ends standing crooked would turn the part as it is carried, deeper into what it was seated between. Then, its
/// way `across` the part's line not ground (each way from its place as far as `across` says, the part's half width and
/// a side carrier's reach beside it: where its crew's sides stand to carry it, the way the crew turns or sidesteps
/// out), the first point beyond its place on its line from its hold whose way across is ground and from which it
/// reaches its hold ([`step_beyond`], as a set-in's end is stepped where it ends, #7181), its straight way there
/// `ground` too: an end gripped at its place between what stands at the part's ends (posts, uprights) is walked out
/// past their room as the part comes out, so the crew leaves square. With no such point in reach it stays at its
/// place, as before.
pub(crate) fn unseat_place(
    c: &Carrier,
    node: (Vec3, Quat),
    place: Option<Vec3>,
    across: [i64; 2],
    ground: &dyn Fn(Vec3, Vec3) -> bool,
) -> Option<Vec3> {
    let clear = |p: Vec3| {
        [1, -1]
            .into_iter()
            .all(|s| ground(p, Vec3::new(p.x + s * across[0], p.y, p.z + s * across[1])))
    };
    let near = |p: &Vec3| on_plan(c.feet, *p) <= i128::from(STEP_IN);
    let reaches = |p: &Vec3| out_of_reach(&[Carrier { feet: *p, ..*c }], node).is_ok();
    let base = place
        .filter(|p| *p != c.feet && near(p) && reaches(p) && ground(c.feet, *p))
        .unwrap_or(c.feet);
    let moved = (base != c.feet).then_some(base);
    if clear(base) {
        return moved;
    }
    let at = Carrier { feet: base, ..*c };
    step_beyond(&at, node, base, &|p| ground(c.feet, p) && clear(p)).or(moved)
}

/// Where an unseat's two ends (`old`: front, back) take their part from (#7310): where `walks` (some of the ends', from
/// [`Assembly::unseat_steps`]) take them, when neither end is `busy` (already carried on a track, mid-walk: a second
/// track would replace it) and the take is `admitted` from there; else where they stand, with no walk. An unseat the
/// world takes from where its ends stand is never refused for where they would go.
pub(crate) fn unseat_ends(
    old: [(Id, Vec3); 2],
    walks: Vec<Walk>,
    busy: bool,
    admitted: &mut dyn FnMut([Vec3; 2]) -> bool,
) -> ([Vec3; 2], Vec<Walk>) {
    let at = |(b, p): (Id, Vec3)| walks.iter().find(|w| w.body == b).map_or(p, |w| w.to);
    let new = [at(old[0]), at(old[1])];
    match busy || walks.is_empty() || !admitted(new) {
        true => ([old[0].1, old[1].1], Vec::new()),
        false => (new, walks),
    }
}

/// The farthest beyond its base point a carrier is stepped to be clear of the ground its crew's part will cut, µm
/// (#5612): the world moves a body to a place its Soul did not name no farther than this.
pub(crate) const STEP_OUT: i64 = 100_000;
/// How far apart the points [`clear_out`] tries are, µm.
const STEP_OUT_BY: i64 = 10_000;

/// The turns from a base's own line out of a cut that [`clear_out`] tries next, as cosine and sine in millionths: 15°
/// to 90° each way (#7187). A carrier beside the end of a long, thin part stands almost on the part's long line from
/// its middle, so that line runs along the part's side, not away from it: a body 0.34 m beside a bent's post was still
/// inside its cut 100 mm out along it, while 80 mm out along it turned 15° away from the bent is clear.
const TURNS: [(i128, i128); 6] = [
    (965_926, 258_819),
    (866_025, 500_000),
    (707_107, 707_107),
    (500_000, 866_025),
    (258_819, 965_926),
    (0, 1_000_000),
];

/// The first point clear of the ground a crew's part will cut for a carrier whose own places are inside it (#5612):
/// for each of `bases` in order (its place in the crew, else where it would stand) that is itself `inside` the cut,
/// every [`STEP_OUT_BY`] out from it along the plan's line from the crew's `middle` through it, at most [`STEP_OUT`]
/// beyond it; when no base has such a point on its own line, the same along that line turned each way by each of
/// [`TURNS`] in turn (#7187). A point is taken when it is not `inside`, the carrier `reaches` its hold from it (asked
/// only when there is a hold to reach) and it may be `walked` to. The base itself is never taken: it is what the
/// caller tried first. A base on the middle has no line out. None when there is no such point: nothing is moved here.
pub(crate) fn clear_out(
    middle: Vec3,
    bases: &[Vec3],
    inside: &dyn Fn(Vec3) -> R<bool>,
    reaches: Option<&dyn Fn(Vec3) -> bool>,
    walked: &dyn Fn(Vec3) -> R<bool>,
) -> R<Option<Vec3>> {
    let mut lines = Vec::new();
    for base in bases {
        let (dx, dz) = (
            i128::from(base.x) - i128::from(middle.x),
            i128::from(base.z) - i128::from(middle.z),
        );
        if dx == 0 && dz == 0 || !inside(*base)? {
            continue;
        }
        lines.push((*base, dx, dz));
    }
    let turned = TURNS.iter().flat_map(|&(c, s)| [(c, s), (c, -s)]);
    for (c, s) in [(1_000_000, 0)].into_iter().chain(turned) {
        for &(base, dx, dz) in &lines {
            let (tx, tz) = ((dx * c - dz * s) / 1_000_000, (dx * s + dz * c) / 1_000_000);
            let len = (tx * tx + tz * tz).isqrt();
            if len == 0 {
                continue;
            }
            for k in 1..=STEP_OUT / STEP_OUT_BY {
                // Rounded toward the base: never beyond the cap.
                let out = |d: i128| (d * i128::from(k * STEP_OUT_BY) / len) as i64;
                let p = Vec3::new(base.x + out(tx), base.y, base.z + out(tz));
                if !inside(p)? && reaches.is_none_or(|r| r(p)) && walked(p)? {
                    return Ok(Some(p));
                }
            }
        }
    }
    Ok(None)
}

/// How far along its own line [`retake_point`] looks from a carrier's base, either way, µm.
const RETAKE_MOST: i64 = 1_000_000;

/// #7579: where a carrier whose place where its part goes will not do (inside its own class's cut of the part there
/// with no step within the cap, or ground it cannot walk to or a place out of its reach) could stand instead, for a
/// take again. Points on its own line from the crew's `middle` through `base` (its place, else where it would stand),
/// nearest first, either way, up to [`RETAKE_MOST`]: a take keeps each carrier where it stood from the part, and a part
/// taken lying and put standing keeps only that line's share of where it stood (#7566's panel). A point is taken when
/// it is not `inside` the cut, the carrier `reaches` its hold from it, and it is `walkable` from where it stands; then
/// [`sim::orders::ARRIVED`] further out when that is too, so a walk that ends that short of it still ends clear. None
/// when there is no such point.
fn retake_point(
    middle: Vec3,
    base: Vec3,
    inside: &dyn Fn(Vec3) -> R<bool>,
    reaches: &dyn Fn(Vec3) -> bool,
    walkable: &dyn Fn(Vec3) -> bool,
) -> R<Option<Vec3>> {
    let (dx, dz) = (
        i128::from(base.x) - i128::from(middle.x),
        i128::from(base.z) - i128::from(middle.z),
    );
    let len = (dx * dx + dz * dz).isqrt();
    if len == 0 {
        return Ok(None);
    }
    let at = |d: i64| {
        let out = |v: i128| (v * i128::from(d) / len) as i64;
        Vec3::new(base.x + out(dx), base.y, base.z + out(dz))
    };
    let fits = |p: Vec3| -> R<bool> { Ok(!inside(p)? && reaches(p) && walkable(p)) };
    for k in 0..=RETAKE_MOST / STEP_OUT_BY {
        for d in [k * STEP_OUT_BY, -k * STEP_OUT_BY] {
            if !fits(at(d))? {
                continue;
            }
            let more = at(d + d.signum() * sim::orders::ARRIVED);
            return Ok(Some(if d != 0 && fits(more)? { more } else { at(d) }));
        }
    }
    Ok(None)
}

/// #7579: what a crew whose put is refused for its own carriers does next, never the same put again. `stuck`: each
/// such carrier, its body, the point where it could stand for a take again where the part is now ([`retake_point`],
/// carried back from where the part would go), else the largest smaller class that would fit, or none. Set down
/// (straight down), each walks to its point (`walk to x,z`, metres) and the crew takes the part again: a take keeps
/// each where it stood from the part, and so does the same put after it. Kept short: a refusal's detail is cut at
/// [`replica::intents::DETAIL_MOST`] bytes. A carrier no point fits names the class that would; where none would, the
/// part goes to another place.
fn retake_words(
    activity: Id,
    part: Id,
    again: &str,
    stuck: &[(Id, Result<Vec3, Option<replica::kinds::sizes::Size>>)],
) -> String {
    let crew = show(activity);
    let mut walks = Vec::new();
    for (body, way) in stuck {
        match way {
            Ok(p) => walks.push(format!(
                "{} walk to {},{}",
                show(*body),
                metres(p.x),
                metres(p.z)
            )),
            Err(Some(class)) => {
                return format!(
                    "next: carry set-down {crew}; {} cannot stand clear of it there: a {} body would, in its place",
                    show(*body),
                    class.name()
                );
            }
            Err(None) => {
                return format!(
                    "next: carry {crew} to another place, then part put there: no body of any class can stand clear \
                     of it at {again}"
                );
            }
        }
    }
    format!(
        "next: carry set-down {crew}, then {}, then part take {crew} {}, then the same put",
        walks.join(", "),
        show(part)
    )
}

/// What is round a crew whose put tries a point of [`clear_out`] (#5612), read only then.
pub struct Around<'a> {
    /// An admitted pass needs exact footing everywhere it could stop.
    pub level: &'a dyn Fn(&Walk) -> bool,
    /// A body as the world's controller has it: whether it lies, and its build; none when it has no such body.
    pub body: &'a dyn Fn(Id) -> Option<(bool, replica::kinds::sizes::Build)>,
    /// Whether a body of the given radius (mm, its size class's) may go straight from one point to the other, on the
    /// crew's ground, through no box at a body's height ([`walk_clear`] of the ground's fixed geometry with every part
    /// seated on it, in whatever holds it).
    pub clear: &'a dyn Fn(&Tree, Vec3, Vec3, i64) -> bool,
    /// #8844: a slot's point as its thing's entry gives it (`edit_places::point_of`), for a body seated in a place its
    /// thing lists no point for; [`sim::setdown::body_on`] reads it.
    pub points: &'a dyn Fn(&Tree, Id, u64) -> Option<sim::setdown::Given>,
}

/// The radius of `body`'s size class, mm, as the world's controller has its build (#7230): a step is judged by the
/// carrier's own class, as the walkers' map cuts round it; standard for a body it has no build for.
fn radius_of(around: &Around, body: Id) -> i64 {
    (around.body)(body)
        .map_or(replica::kinds::sizes::Size::Standard, |(_, b)| b.size)
        .radius_mm()
}

/// The room `body` takes where it stands ([`radius_of`], and to its own head: #8145).
fn room_of(around: &Around, body: Id) -> Room {
    (around.body)(body).map_or(sim::ground::HUMAN_RADIUS.into(), |(_, b)| Room::of(&b))
}

/// How far apart the points of a walk to a new point are asked of the ground, µm (#5612): what the ground leaves out
/// between two of them would be a sliver this wide.
const GROUND_STEP: i64 = 5_000;
/// How far apart the points of a walk [`walk_clear`] reads are, µm.
const BOX_STEP: i64 = 25_000;

/// How far apart two points are on the plan, µm.
fn on_plan(a: Vec3, b: Vec3) -> i128 {
    let d = |p: i64, q: i64| (i128::from(p) - i128::from(q)).pow(2);
    (d(a.x, b.x) + d(a.z, b.z)).isqrt()
}

/// The points a crew stood at, its part turned as it is seated, when the part could not go in from there, for one part
/// and place and with those apart where they stood then (#9142). A search judges a point as if the crew stood on it to
/// the hair. One it named and that was no good once they came is not named again, or they would stand there for ever.
#[derive(Debug, Default)]
struct NotFrom {
    of: Option<(Id, (Id, Option<u64>))>,
    apart: Vec<(Id, Vec3)>,
    at: Vec<Vec3>,
}

impl NotFrom {
    /// Refused from `here` as well: every point so far.
    fn add(
        &mut self,
        of: (Id, (Id, Option<u64>)),
        apart: &[crate::held_way::Stands],
        here: Vec3,
    ) -> Vec<Vec3> {
        let apart: Vec<_> = apart.iter().map(|a| (a.body, a.feet)).collect();
        if self.of != Some(of) || self.apart != apart {
            *self = Self {
                of: Some(of),
                apart,
                at: Vec::new(),
            };
        }
        if !Self::has(&self.at, here) {
            self.at.push(here);
        }
        self.at.clone()
    }

    /// Whether a walk to `p` ends at one of `at`.
    fn has(at: &[Vec3], p: Vec3) -> bool {
        let near = i128::from(skills::route::AT_SPOT);
        at.iter().any(|q| on_plan(*q, p) <= near)
    }
}

/// #9142: a point the part could not go in from is left out until those apart stand elsewhere, or it is another part or
/// place.
#[test]
fn i9142_a_place_it_was_refused_at_is_not_named_again() {
    let id = |n| Id::new(replica::ids::Scope([1; 16]), n).unwrap();
    let at = |x: i64, z: i64| Vec3::new(x * 1_000, 0, z * 1_000);
    let above = |z| {
        [crate::held_way::Stands {
            body: id(7),
            feet: at(0, z),
            reach: 0,
            more: 0,
            spare: 2,
        }]
    };
    let (one, other) = ((id(1), (id(2), Some(3))), (id(1), (id(2), Some(4))));
    let mut n = NotFrom::default();
    assert_eq!(n.add(one, &above(0), at(1_322, 0)), [at(1_322, 0)]);
    assert_eq!(n.add(one, &above(0), at(1_323, 0)).len(), 1, "the same one");
    let both = n.add(one, &above(0), at(1_072, 250));
    assert!(NotFrom::has(&both, at(1_300, 0)) && NotFrom::has(&both, at(1_072, 250)));
    assert!(!NotFrom::has(&both, at(1_322, 250)));
    assert_eq!(n.add(one, &above(9), at(1_072, 250)), [at(1_072, 250)]);
    assert_eq!(n.add(other, &above(9), at(0, 0)), [at(0, 0)]);
}

/// The points from `a` to `b` in `n` equal steps on the plan, both ends included.
fn along(a: Vec3, b: Vec3, step: i64) -> Vec<Vec3> {
    let n = on_plan(a, b) / i128::from(step) + 1;
    let at = |u: i64, v: i64, k: i128| u + ((i128::from(v) - i128::from(u)) * k / n) as i64;
    (0..=n)
        .map(|k| Vec3::new(at(a.x, b.x, k), a.y, at(a.z, b.z, k)))
        .collect()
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

/// Why a crew that carries its part cannot go on (#8717): each cause is counted with its own length. A carrier that
/// never comes to its place is not counted here (#8776).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stall {
    /// Its put is refused for what is at rest and cannot be carried away (part 1b).
    AtRest,
    /// For a thing at rest that can be carried away (part 2): somebody may take it, so it is waited for longer.
    Loose,
    /// For a body in the way (part 2): it may walk off, so it is waited for longer.
    Body,
    /// A shorter wait carried over from a Follow applies to this blocker alone.
    PutBody(Id),
    /// For a reason that states neither. What would clear it is not known, so it is waited for as long as a body is.
    Unstated,
}

/// How long a crew's put may be refused for what is at rest and cannot be carried away before the world sets its
/// part down and passes the place over, µs of world time.
pub(crate) const STALLED_AT_REST: Micros = 10_000_000;

/// #8717 part 2: how long a crew's put may be refused for a body in the way, or a thing that can be carried away,
/// before the world sets its part down and passes the place over, µs of world time: long enough for the body to walk
/// off or a Soul to take the thing. A refusal that states no fact is given the same time ([`Stall::of`]).
pub(crate) const STALLED_CLEARABLE: Micros = 60_000_000;

/// How many points at which a carrier would be shut in are kept for one place (#11574): the oldest goes first.
const SHUT_IN_KEPT: usize = 8;

/// #8717: how long a place is passed over when its reason names nothing whose move would have it tried again, µs of
/// world time.
const TRIED_AGAIN_AFTER: Micros = 60_000_000;

/// #9142: how long a place with no way to it is passed over once it has been tried again `rounds` times for the time
/// that had passed and nothing else, in minutes: twice as long each time, half an hour at the most.
pub(crate) fn minutes_after(rounds: u32) -> i64 {
    (1_i64 << rounds.min(5)).min(30)
}

impl Stall {
    /// The cause a put's refusal is counted under, with its length, from what it was tested against (#8717). Every
    /// refusal is counted, so no crew whose put is refused holds its part for good.
    pub(crate) fn of(tested: Option<Tested>) -> (Stall, Micros) {
        match tested {
            Some(Tested::AtRest { loose: false, .. }) => (Stall::AtRest, STALLED_AT_REST),
            Some(Tested::AtRest { loose: true, .. }) => (Stall::Loose, STALLED_CLEARABLE),
            Some(Tested::Body(body)) => (Stall::PutBody(body), STALLED_CLEARABLE),
            Some(Tested::Members { .. }) | None => (Stall::Unstated, STALLED_CLEARABLE),
        }
    }
}

/// A crew that cannot go on (#8717): why, since when (a tick's start), and how long that may last.
struct Stalled {
    cause: Stall,
    since: Micros,
    bound: Micros,
    /// Since when it is refused for whatever cause, its part no nearer its place: at most [`STALLED_CLEARABLE`].
    refused: Micros,
    /// Its put was let begin after its time was up: the last one asked.
    last: bool,
    /// Why that last put was turned back, and where the body it names stood then: it is not asked again.
    given_up: Option<(Stated, Option<Vec3>)>,
}

impl Stalled {
    fn new(cause: Stall, bound: Micros, now: Micros) -> Self {
        Self {
            cause,
            since: now,
            bound,
            refused: now,
            last: false,
            given_up: None,
        }
    }

    /// Whether its time is up: its cause's, or the one limit over all causes, so causes that take turns end too.
    fn up(&self, now: Micros) -> bool {
        now - self.since >= self.bound || now - self.refused >= STALLED_CLEARABLE
    }
}

/// The crews that cannot go on, and the least distance each crew's part has been from its place since the crew took
/// it, µm on the plan: never reset while the crew is.
#[derive(Default)]
struct Stalls {
    stalled: BTreeMap<Id, Stalled>,
    least: BTreeMap<Id, i64>,
}

impl Stalls {
    /// [`Assembly::stalls`].
    fn refused(
        &mut self,
        activity: Id,
        now: Micros,
        cause: (Stall, Micros),
        distance: i64,
        nearer: i64,
    ) -> bool {
        let least = self.least.entry(activity).or_insert(i64::MAX);
        let came_nearer = *least != i64::MAX && distance < least.saturating_sub(nearer);
        *least = (*least).min(distance);
        if came_nearer {
            self.stalled.remove(&activity);
        }
        self.counted(activity, now, cause)
    }

    /// One refusal for `cause`, whether the put was refused as asked or turned back: another cause starts its own time
    /// again and never the limit over all of them. Whether the time is up.
    fn counted(&mut self, activity: Id, now: Micros, (cause, bound): (Stall, Micros)) -> bool {
        let s = self
            .stalled
            .entry(activity)
            .or_insert_with(|| Stalled::new(cause, bound, now));
        if s.cause != cause {
            (s.cause, s.since, s.bound) = (cause, now, bound);
        }
        s.up(now)
    }

    /// [`Assembly::let_begin`].
    fn let_begin(&mut self, activity: Id, now: Micros) {
        if let Some(s) = self.stalled.get_mut(&activity) {
            s.last = s.up(now);
        }
    }

    /// [`Assembly::turned_back`].
    fn turned_back(&mut self, activity: Id, now: Micros, why: Stated, stood: Option<Vec3>) {
        let up = self.counted(activity, now, Stall::of(why.tested));
        if let Some(s) = self.stalled.get_mut(&activity) {
            if s.last && up {
                s.given_up = Some((why, stood));
            }
            s.last = false;
        }
    }

    /// [`Assembly::given_up`].
    fn given_up(&self, activity: Id) -> Option<(Stated, Option<Vec3>)> {
        self.stalled.get(&activity)?.given_up.clone()
    }

    /// [`Assembly::ask_again`]: its time stays up, so the next put let begin is again the last one asked.
    fn ask_again(&mut self, activity: Id) {
        if let Some(s) = self.stalled.get_mut(&activity) {
            s.given_up = None;
        }
    }

    fn ended(&mut self, activity: Id) {
        self.stalled.remove(&activity);
        self.least.remove(&activity);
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

/// Whether carrier `c` may be stepped to `to` in the move `rule`, the crew's other carriers walking `walks` (each who
/// has none stands). Only on the open ground, where every other body in the world is on it or on something on it, and
/// so counted; on any other ground (a building's floor, a deck, a part's) one just off its edge would not be, and no
/// step is taken. There: its whole walk from its feet, at every moment of it, judged against the crew's other carriers
/// ([`keep_apart`]), its own hold, the ground ([`GROUND_STEP`]), every other body ([`others`]) and every box at a body's
/// height ([`Around`]), in that order.
pub(crate) fn may_step(rule: &StepRule, c: &Carrier, walks: &[Walk], to: Vec3) -> R<bool> {
    let open = |k: Name| replica::world_model::plain(k.as_str()) == sim::ground::scene::GROUND;
    if !kind_of(rule.tree, rule.ground).is_ok_and(open) {
        return Ok(false);
    }
    let moved = |feet: Vec3| Carrier { feet, ..*c };
    let stepping = Walk {
        body: c.body,
        from: c.feet,
        to,
        speed: 0,
    };
    // Each tick of the track, as the world checks a holder then.
    let holds_on_the_way = || -> R<bool> {
        if !(rule.holds)(c.body) {
            return Ok(true);
        }
        let tick = sim::activity::carry::HOIST_TICK;
        for k in 0..=rule.track / tick {
            let feet = walked_to(&stepping, rule.track, k * tick);
            let node = between(rule.from, rule.to, (0, rule.track), k * tick)?;
            if out_of_reach(&[moved(feet)], node).is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // #7230: judged by the carrier's own size class, as the walkers' map cuts round it.
    let radius = radius_of(rule.around, c.body);
    let room = |other: i64| i128::from(radius * 1000 + other);
    let crew = rule.carriers.iter().filter(|o| o.body != c.body).all(|o| {
        let w = walks.iter().find(|w| w.body == o.body);
        let theirs = w.map_or((o.feet, o.feet), |w| (w.from, w.to));
        keep_apart(
            (c.feet, to),
            theirs,
            room(radius_of(rule.around, o.body) * 1000),
        )
    });
    if !crew
        || !holds_on_the_way()?
        || !along(c.feet, to, GROUND_STEP)
            .windows(2)
            .all(|w| (rule.walkable)(c.body, w[0], w[1]))
    {
        return Ok(false);
    }
    let seen = rule.seen.0.get_or_init(|| {
        let (tree, ground, now) = (rule.tree, rule.ground, rule.now);
        others(
            tree,
            ground,
            rule.crew,
            now,
            rule.is_body,
            &|_| false,
            rule.around,
        )
    });
    let clear = seen.as_ref().is_some_and(|seen| {
        seen.iter()
            .all(|o| off_segment(o.at, c.feet, to) >= room(o.reaches).min(on_plan(o.at, c.feet)))
    });
    Ok(clear && (rule.around.clear)(rule.tree, c.feet, to, radius))
}

/// The parts a part put into assembly `th`'s place `k` joins by default, a Soul's `part:put` and a creator's place
/// alike (E209): every part filling a place its plan lists a join with `k`, whichever of the two lists it
/// ([`Structure::plan_joins`]), that `seated` keeps. So the finished assembly is joined the same whatever order it is
/// filled in: a beam joins the two frames its place names, a frame put after its beams joins them, a joist the two
/// beams under it, a sheet the joists its place names. None for a place the plan lists no join with.
pub fn default_joins(
    tree: &Tree,
    s: &Structure,
    th: replica::tree::Handle,
    k: u64,
    seated: &dyn Fn(Id) -> bool,
) -> Vec<Id> {
    let Some(plan) = tree.node(th).map(|n| n.kind().clone()) else {
        return Vec::new();
    };
    let at: BTreeMap<u64, Id> = tree
        .children(th)
        .unwrap_or(&[])
        .iter()
        .filter_map(|h| tree.node(*h))
        .filter_map(|n| Some((n.slot()?, n.id())))
        .collect();
    s.plan_joins(plan.as_str(), k)
        .into_iter()
        .filter_map(|p| at.get(&p).copied())
        .filter(|id| seated(*id))
        .collect()
}

/// What a Soul's client sends after `part put` (or `carry to`) to put crew `activity`'s part in `to` again (#5528, a
/// refusal's next step): `<crew> <bay> <slot>`, or `<crew> x,z` (m, `at` on the crew's ground) for a point.
fn put_words(activity: Id, to: Frame, at: Vec3) -> String {
    match to.slot {
        Some(k) => format!("{} {} {k}", show(activity), show(to.node)),
        None => format!("{} {},{}", show(activity), metres(at.x), metres(at.z)),
    }
}

/// A put's refusal `r` with its next step (#5528): a body not of the crew standing where the part goes
/// (`site.occupied`) is waited out, and the same put asked again.
fn next_put(mut r: Refusal, activity: Id, target: &Target) -> Refusal {
    if r.name == OCCUPIED && !r.detail.contains("next: ") {
        r.detail = format!(
            "{}; next: part put {} when it has stepped out",
            r.detail,
            put_words(activity, target.to, target.at)
        );
    }
    r
}

/// The words a put's `part.grip-out-of-reach` ends with, then `x=<mm> z=<mm> mm`, when the put would be admitted with
/// the crew's node there on its ground (#5067): a contract, read by the client's `part put`.
pub const ADMITTED_AT: &str = "admitted with the crew's node at";
/// The step and the extent of [`admitted_from`]'s search about where the part goes, µm.
const ADMIT_STEP: i64 = 50_000;
/// How far inside a carrier's reach the place [`admitted_from`] names leaves each one who stands, µm.
const ADMIT_MARGIN: i64 = 50_000;

/// Where, nearest `from` on the plan, crew `carriers` (ends `ends`) whose node goes from there to `to` on a set-in
/// would be admitted (#5067): the whole crew moved together, each carrier the same way as its node, and [`ways`] asked
/// of it there, within [`PUT_REACH`] of `to`. None when nowhere within it is.
pub fn admitted_from(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    (to, end_turn): (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
) -> Option<Vec3> {
    admitted_from_with_way(carriers, ends, from, (to, end_turn), walkable, &|_| true)
}

/// Existing admission candidates whose incoming carried-load path is also clear.
pub fn admitted_from_with_way(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
    incoming: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    admitted_clear_from(carriers, ends, from, to, walkable, &|_, _| true, incoming)
}

/// The same search when the final part also cuts the ground beneath its own carriers. In one go: a put carries it over
/// ticks instead ([`Assembly::look`]), over the same places in the same order.
pub(crate) fn admitted_clear_from(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
    clear: &dyn Fn(Id, Vec3) -> bool,
    incoming: &dyn Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let refused = std::cell::Cell::new(0);
    admission_spots(carriers, from, to.0)
        .into_iter()
        .find_map(|p| {
            let way = (&|_| Some(from.0) as Option<Vec3>, &|_, at| incoming(at));
            admitted_at(
                carriers,
                ends,
                from,
                to,
                walkable,
                clear,
                (&way.0, &way.1),
                p,
                &refused,
            )
        })
}

/// The places [`admitted_clear_from`] tries (x and z, µm), nearest `from` first.
fn admission_spots(carriers: &[Carrier], from: (Vec3, Quat), to: Vec3) -> Vec<[i64; 2]> {
    // Moving the whole crew keeps every carrier's reach where the set-in starts: one out of reach there is not helped.
    if out_of_reach(carriers, from).is_err() {
        return Vec::new();
    }
    // Leave the same existing admission margin for a crew arriving beside its named point.
    let distance = PUT_REACH - ADMIT_MARGIN;
    let n = distance / ADMIT_STEP;
    let mut spots: Vec<(i128, i64, i64)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |k| (i * ADMIT_STEP, k * ADMIT_STEP)))
        .filter(|(dx, dz)| {
            i128::from(*dx).pow(2) + i128::from(*dz).pow(2) <= i128::from(distance).pow(2)
        })
        .map(|(dx, dz)| {
            let (x, z) = (to.x + dx, to.z + dz);
            (
                i128::from(x - from.0.x).pow(2) + i128::from(z - from.0.z).pow(2),
                x,
                z,
            )
        })
        .collect();
    spots.sort_unstable();
    spots.into_iter().map(|(_, x, z)| [x, z]).collect()
}

/// How far behind a place a crew that comes round to it goes on straight from, µm (#9202).
const ROUND_BACK: i64 = 1_000_000;

/// Where a crew that comes round (#9202) goes on straight from to its place `at`: [`ROUND_BACK`] behind it on the line
/// from the part's own place `to`. With something between the two there is no straight way from where it is. The crew is
/// sent there first, in the open, and from there the place has a straight way like any other. How it gets there is its
/// walk's to find.
fn round_from(to: Vec3, at: Vec3) -> Option<Vec3> {
    let (dx, dz) = (at.x - to.x, at.z - to.z);
    let l = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    let k = |v: i64| (i128::from(v) * i128::from(ROUND_BACK) / l) as i64;
    (l > 0).then(|| Vec3::new(at.x + k(dx), at.y, at.z + k(dz)))
}

/// Where a crew comes to a place straight from, and whether its part's way from there is clear.
type Coming<'a> = (
    &'a dyn Fn(Vec3) -> Option<Vec3>,
    &'a dyn Fn(Vec3, Vec3) -> bool,
);

/// Whether the set-in would be admitted with the crew's node at `[x, z]`, come to from where `start` says, and that
/// place. Every check only refuses, so their order changes no answer (#9186): the one that refused the place before
/// (`refused`) is asked first, as places beside each other are mostly refused for the same thing.
#[allow(clippy::too_many_arguments)]
fn admitted_at(
    carriers: &[Carrier],
    ends: [Id; 2],
    from: (Vec3, Quat),
    (to, end_turn): (Vec3, Quat),
    walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
    clear: &dyn Fn(Id, Vec3) -> bool,
    (start, way): Coming,
    [x, z]: [i64; 2],
    refused: &std::cell::Cell<usize>,
) -> Option<Vec3> {
    let at = Vec3::new(x, from.0.y, z);
    let begins = start(at)?;
    let stood = |p: Vec3| -> Vec<Carrier> {
        let (dx, dz) = (p.x - from.0.x, p.z - from.0.z);
        let feet = |c: &Carrier| Vec3::new(c.feet.x + dx, c.feet.y, c.feet.z + dz);
        let moved = carriers.iter().map(|c| Carrier {
            feet: feet(c),
            ..*c
        });
        moved.collect()
    };
    let (before, moved) = (stood(begins), stood(at));
    // This advice translates the existing crew to the candidate before the set-in.
    // Each real carrier must be able to make that incoming movement too.
    let arrives = || {
        let mut crew = before.iter().zip(&moved);
        crew.all(|(before, after)| walkable(before.body, before.feet, after.feet))
    };
    let set_in = || {
        // With a margin: every carrier who stands to the end (walks for no one) is [`ADMIT_MARGIN`] inside its reach
        // there, judged with its feet that much further off its grip, so a walk that ends a few centimetres off still
        // reaches.
        let Ok(walks) = ways_turning(&moved, ends, at, to, (from.1, end_turn), walkable) else {
            return false;
        };
        let walk = |c: &Carrier| walks.iter().find(|w| w.body == c.body);
        if moved
            .iter()
            .any(|c| !clear(c.body, walk(c).map_or(c.feet, |w| w.to)))
        {
            return false;
        }
        let standing: Vec<Carrier> = moved
            .iter()
            .filter(|c| walk(c).is_none())
            .map(|c| {
                let g = end_turn.rotate(c.grip).unwrap_or(c.grip);
                let grip = [to.x + g.x, to.z + g.z];
                let (dx, dz) = (
                    i128::from(c.feet.x - grip[0]),
                    i128::from(c.feet.z - grip[1]),
                );
                let d = (dx * dx + dz * dz).isqrt().max(1);
                let k = |v: i128| (v * (d + i128::from(ADMIT_MARGIN)) / d) as i64;
                Carrier {
                    feet: Vec3::new(grip[0] + k(dx), c.feet.y, grip[1] + k(dz)),
                    ..*c
                }
            })
            .collect();
        out_of_reach(&standing, (to, end_turn)).is_ok()
    };
    let comes = || way(begins, at);
    let checks: [&dyn Fn() -> bool; 3] = [&arrives, &set_in, &comes];
    let first = refused.get();
    for k in std::iter::once(first).chain((0..checks.len()).filter(|k| *k != first)) {
        if !checks[k]() {
            refused.set(k);
            return None;
        }
    }
    Some(at)
}

/// How many places the search for a set-in tries in one tick, in the whole world (#9186): counted, never timed, so a
/// replay tries the same.
pub(crate) const TRIES: usize = 24;
/// How many more of [`TRIES`] a place to feed a part from counts for once its whole feed is judged there (#6034): that
/// includes both load sweeps and each carrier's walk. Leave room for the rest of the tick even with two builds.
const FEED_JUDGED: usize = TRIES / 3 - 1;

/// How many of them in the tick a search begins in (#9239): listing the places and reading what stands about them costs
/// as much as the other half.
const TRIES_BEGUN: usize = TRIES / 2;
/// A put whose search goes on next tick: no answer, never told to a Soul and never a build's wait. The caller asks the
/// same put again at the next tick.
pub(crate) const SEARCHING: &str = "part.search-goes-on";
/// How long the build keeps the answer of a put refused after a search, its crew where it was, before it asks that put
/// again.
pub(crate) const ASKED_AGAIN: Micros = 1_000_000;

/// What a search reads of the world besides its crew and its place (#9186): the boxes the part's way meets, the walkers'
/// ground, and each carrier's size class and whether the world carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reads {
    pub fixed: Option<Fixed>,
    pub ground: u64,
    pub carriers: Vec<(replica::kinds::sizes::Size, bool)>,
}

/// How far a crew may shift, µm on each axis, and still stand where it was (#9186): a carrier that has arrived is still
/// brought to its place by a few micrometres at a time. Far less than [`ADMIT_MARGIN`], which a place found allows for.
const SHIFTED: i64 = 1_000;

/// Whether `b` is where `a` was, to [`SHIFTED`].
fn unshifted(a: Vec3, b: Vec3) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.z, b.z)]
        .iter()
        .all(|(a, b)| (a - b).abs() <= SHIFTED)
}

/// Whether `b` is turned as `a` was: a point a metre off on either axis of the ground is [`unshifted`].
fn unturned(a: Quat, b: Quat) -> bool {
    let axes = [Vec3::new(1_000_000, 0, 0), Vec3::new(0, 0, 1_000_000)];
    axes.iter().all(|v| {
        a.rotate(*v)
            .ok()
            .zip(b.rotate(*v).ok())
            .is_some_and(|(a, b)| unshifted(a, b))
    })
}

/// Whether `b` are the carriers `a` were, each where it was.
fn same_carriers(a: &[Carrier], b: &[Carrier]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| Carrier { feet: b.feet, ..*a } == *b && unshifted(a.feet, b.feet))
}

/// The places a straight set-in is tried from.
fn near_spots(s: &Sought) -> Vec<[i64; 2]> {
    admission_spots(&s.carriers, s.from, s.end.0)
}

/// What a search is for: another crew's place, pose or carriers is another search.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sought {
    part: Id,
    goal: (Id, Option<u64>),
    from: (Vec3, Quat),
    end: (Vec3, Quat),
    ends: [Id; 2],
    /// Its carriers as the search has them, each walked to its place by the part, and as they stood when it was last
    /// asked.
    carriers: Vec<Carrier>,
    stood: Vec<Carrier>,
}

impl Sought {
    /// Whether `o` is for the same place, turned as it was, with the crew where it was. How the part itself is turned
    /// follows from where its carriers stand.
    fn same(&self, o: &Sought) -> bool {
        (self.part, self.goal, self.ends) == (o.part, o.goal, o.ends)
            && unshifted(self.from.0, o.from.0)
            && unshifted(self.end.0, o.end.0)
            && unturned(self.end.1, o.end.1)
            && same_carriers(&self.carriers, &o.carriers)
    }
}

/// What a search tries: its places in order; whether its crew comes round to them once none has a straight way to it
/// (#9202); and how many of the tick's tries it leaves to another search of the same crew, in every tick but the one it
/// begins in.
struct Tries<'a, 'env, 'w> {
    /// Minimum available before judging the first place or rereading it.
    first_cost: usize,
    /// The same crew has already reached a movable obstruction once without
    /// enough tries left for the opposite end.
    pair_waiting: bool,
    current: Option<&'a search::Current<'env, 'w>>,
    spots: &'a dyn Fn(&Sought) -> Vec<[i64; 2]>,
    rounds: &'a dyn Fn() -> bool,
    leave: usize,
}

/// What a try of a search says of itself: the check that refused it ([`admitted_at`]), and how many more tries than one
/// it counts for.
#[derive(Debug, Default)]
struct Tried {
    refused: std::cell::Cell<usize>,
    /// Available before this try. An opposite feed has the same price as the first.
    budget: std::cell::Cell<Option<usize>>,
    /// The first feed was a movable obstruction with no budget for its opposite.
    deferred: std::cell::Cell<bool>,
    more: std::cell::Cell<usize>,
    /// A clear load path where a freestanding obstacle stops the final carrier walk. Used
    /// only when no feed works, so the ordinary put can name what must move (#8717). Of a part handed up, a place it is
    /// held from only when the crew ends its walk right there: used only when none leaves room for a walk's end (#9142).
    blocked_walk: std::cell::Cell<Option<Vec3>>,
}

impl Tried {
    /// An already reached, movable obstruction is still useful to name. Look
    /// at just the opposite start before returning it. Repeat the same source
    /// on a fresh turn when short of tries. A changing straight search that
    /// leaves too few twice gets the ordinary answer, never a perpetual delay.
    fn opposite(&self, here: Vec3, clear: impl FnOnce() -> Option<Vec3>) -> Vec3 {
        let price = FEED_JUDGED + 1;
        let Some(budget) = self.budget.get() else {
            return here;
        };
        if budget < 2 * price {
            self.deferred.set(true);
            return here;
        }
        self.more.set(self.more.get() + price);
        clear().unwrap_or(here)
    }
}

/// One try of a search: a place, and whether the crew comes round to it.
type TryAt<'a> = dyn Fn([i64; 2], bool, &Tried) -> Option<Vec3> + 'a;

/// A put's search, carried over ticks (#9186). In memory alone: after a restart it begins again and ends the same.
#[derive(Debug)]
struct Search {
    evidence: search::Evidence,
    /// A deferred reread is still a pending put, including for the caller's deadline.
    checking: bool,
    sought: Sought,
    /// What it read as it began.
    reads: Option<Reads>,
    spots: Vec<[i64; 2]>,
    /// The next place to try, and what the last one said. Past the last place each is tried once more, the crew coming
    /// round to it ([`round_from`]).
    next: usize,
    tried: Tried,
    /// Whether its crew comes round, asked once no place has a straight way to it.
    round: Option<bool>,
    /// Its answer, once it has one.
    found: Option<Option<Vec3>>,
    /// The part has no place to be fed from either, as it was first asked while this search went on (#9239).
    unfed: bool,
}

/// For how many ticks a crew that asked for its turn is waited for (#9186): one that asks only every other tick keeps
/// its place, and one that asks no more holds up nobody for long.
const WAITED_FOR: u64 = 4;

/// Whose search goes on this tick (#9186): one crew's in the whole world, each once a round, so ten that search cost a
/// tick what one does. A put that needs no search takes no turn.
#[derive(Debug, Default)]
struct Turns {
    now: Option<Micros>,
    tick: u64,
    /// Those whose search goes on, by the tick each last asked at.
    waits: BTreeMap<Id, u64>,
    /// Those who had their turn this round.
    had: std::collections::BTreeSet<Id>,
    /// Whose turn this tick is, and the tries left of it.
    whose: Option<Id>,
    left: usize,
}

impl Turns {
    /// Whether crew `crew`'s search goes on at `now`: the first to ask in a tick that had no turn this round. A round
    /// ends when everyone who waits had one.
    fn take(&mut self, crew: Id, now: Micros) -> bool {
        if self.now != Some(now) {
            self.now = Some(now);
            self.tick += 1;
            (self.whose, self.left) = (None, TRIES);
            let since = self.tick.saturating_sub(WAITED_FOR);
            self.waits.retain(|_, asked| *asked >= since);
        }
        self.waits.insert(crew, self.tick);
        if self.whose.is_none() {
            if self.waits.keys().all(|c| self.had.contains(c)) {
                self.had.clear();
            }
            if self.had.insert(crew) {
                self.whose = Some(crew);
            }
        }
        self.whose == Some(crew)
    }

    /// Crew `crew`'s put has its answer: it waits no more. It had its turn this round all the same.
    fn answered(&mut self, crew: Id) {
        self.waits.remove(&crew);
    }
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

/// A crew's node on its set-in track or its way back (#5067 item 3, [`Assembly::tracks`]): its crew, where the node is
/// on its ground (µm), when the track ends, whether it is the way back, and its carriers, held to their reach on it.
#[derive(Clone, Debug)]
pub struct OnTrack<'a> {
    pub activity: Id,
    pub node: (Vec3, Quat),
    pub until: Micros,
    pub back: bool,
    pub holding: &'a [Id],
    /// The intent and the Soul that asked the put.
    pub by: (Id, Id),
    /// The carriers of a fed set-in who have let go where the node is now ([`Setting::fed`]): not held to their reach,
    /// their holds not said.
    pub let_go: Vec<Id>,
    /// #9131: the members apart from the crew who hold the part where the node is now ([`Setting::taken`]): held to
    /// their reach as its carriers are, their holds said.
    pub taken: Vec<Id>,
}

/// The words a put's refusal starts with, then `x=<mm> z=<mm> mm` and which of its crew is toward the slot, when the
/// part would be admitted fed from there ([`Feed`]).
pub const FED_FROM: &str = "it would be fed with the crew's node at";
pub use over::UNHELD_FROM;

/// What a put needs to feed its part over what it rests on (FOR-FABLE 6; the engine's, from the crew's carry and its
/// ground's fixed geometry). Each check is given `T`, what it reads (the engine's tree as the put has it, so no copy
/// of it is made for a put that is set in straight).
#[allow(clippy::type_complexity)]
pub struct Feed<'a, T> {
    /// The held load for an inbound feed. Its long axis may differ from the line through its carriers.
    pub load: Option<&'a Load>,
    /// How far on the plan a feed may slide its part, µm: its own length and a put's reach.
    pub most: i64,
    /// Half the part's length and how far beyond its middle its leading carrier stands, µm: for where it would be fed
    /// from.
    pub half_length: i64,
    pub place: i64,
    /// Whether the part's node may go from one pose to another without meeting anything (`part.way-blocked`).
    pub clear: &'a dyn Fn(&T, (Vec3, Quat), (Vec3, Quat)) -> R<()>,
    /// Whether the part's node may go straight from its carriers' hands (first) into its place (second), #8511: the
    /// way out of the place judged the other way round (`sim::assembly::straight`), so what the part is seated in
    /// there is not in its way (`part.way-blocked`).
    pub straight: &'a dyn Fn(&T, (Vec3, Quat), (Vec3, Quat)) -> R<()>,
    /// The planned track from the hands (first) into the place (second) when the straight way is blocked
    /// (`sim::assembly::into`: a rise, across, a lowering), the poses after the hands, the last one the place; the
    /// reach test is asked at each turn. None when no such track is clear.
    pub planned: &'a PlannedWay<'a, T>,
    /// Whether that way meets a box of these alone (#8717): it names what [`Feed::clear`] refused and admits nothing.
    pub meets: &'a dyn Fn(&Fixed, (Vec3, Quat), (Vec3, Quat)) -> bool,
    /// Whether the part, its node there, rests on a fixed part under it.
    pub bears: &'a dyn Fn(&T, (Vec3, Quat)) -> bool,
    /// Whether a carrier may walk the straight way beside the part: ground it stands on, through no part of the
    /// holder.
    pub walk: &'a dyn Fn(&T, Id, Vec3, Vec3) -> bool,
    /// A body's radius, mm: its size class's (#7584), so a step aside keeps the room of the two bodies it passes.
    pub radius: &'a dyn Fn(Id) -> i64,
    /// #9131: the members of the part's activity apart from its crew, each where it stands, and the part's grips: one
    /// apart takes a grip nobody holds once it reaches one ([`crate::held_way`]).
    pub apart: &'a [crate::held_way::Stands],
    pub grips: &'a [crate::held_way::Grip],
    /// #9142: how high the part's node, held at that turn, is at least where the part is over the head of every one of
    /// those carriers, µm in their ground's frame. None: it is carried over no head.
    pub over: &'a dyn Fn(&[Carrier], Quat) -> Option<i64>,
    /// #9142: whether the part, its node going straight from one pose to another, goes into the body of this carrier, who
    /// stands still.
    pub into: &'a dyn Fn(&Carrier, (Vec3, Quat), (Vec3, Quat)) -> bool,
    /// What a search for another place to set the part in from reads of the world (#9186).
    pub reads: &'a dyn Fn(&T) -> Reads,
}

impl<'a> Feed<'a, Tree> {
    /// A seated part's feed the other way, out of its place (#9169), which only slides: it has no straight or planned
    /// way of its own, names nothing it met, and searches for no place, so it reads nothing for a search.
    #[allow(clippy::type_complexity)]
    pub fn out(
        load: &sim::activity::carry::Load,
        clear: &'a dyn Fn(&Tree, (Vec3, Quat), (Vec3, Quat)) -> R<()>,
        bears: &'a dyn Fn(&Tree, (Vec3, Quat)) -> bool,
        walk: &'a dyn Fn(&Tree, Id, Vec3, Vec3) -> bool,
        radius: &'a dyn Fn(Id) -> i64,
    ) -> Self {
        Feed {
            load: None,
            most: 2 * load.half_length + PUT_REACH,
            half_length: load.half_length,
            place: load.places()[1],
            clear,
            straight: &|_, _, _| Ok(()),
            planned: &|_, _, _, _| None,
            meets: &|_, _, _| false,
            bears,
            walk,
            radius,
            apart: &[],
            grips: &[],
            over: &|_, _| None,
            into: &|_, _, _| false,
            reads: &|_| Reads {
                fixed: None,
                ground: 0,
                carriers: Vec::new(),
            },
        }
    }
}

/// [`Feed::planned`]: what it reads, the hands' pose, the place's, and the reach test of a turn.
pub type PlannedWay<'a, T> = dyn Fn(&T, (Vec3, Quat), (Vec3, Quat), &dyn Fn((Vec3, Quat)) -> R<()>) -> Option<Vec<(Vec3, Quat)>>
    + 'a;

/// A fed set-in, admitted: its turn (the node raised, and how long that takes), how long its slide takes, who walks
/// beside the slide and who lets go when (µs after the slide starts).
#[derive(Clone, Debug)]
pub struct Fed {
    /// #9142: the turns before `via` of a way up in steps, each with when the node is there, µs after it sets off
    /// ([`over`]). Empty for every other: the first leg goes straight to `via`.
    pub before: Vec<((Vec3, Quat), Micros)>,
    pub via: (Vec3, Quat),
    pub rise: Micros,
    pub slide: Micros,
    /// Whether the slide comes first, to `via`, and `rise` is the lowering after it ([`lowered_last`]).
    pub lowers: bool,
    pub walks: Vec<Walk>,
    pub lets: Vec<(Id, Micros)>,
    /// #9131: each member apart from the crew who takes hold on the way: the grip it takes (the node's frame, µm),
    /// when, and when it lets go again if it does (µs after the slide starts; before it, on the first leg).
    pub takes: Vec<(Id, Vec3, Micros, Option<Micros>)>,
    /// Each carrier who lets go steps off the part's line from where it lets go, and when (µs after the slide starts),
    /// before a walker comes near ([`STEP_ASIDE`]).
    pub asides: Vec<(Walk, Micros)>,
}

/// The usual distance off a fed part's line a carrier who let go steps, µm, before a carrier walked in beside the part comes
/// that near the place it let go from (E102, found on #5386: else the two end in one place). More than a standard
/// body's width (two of `replica::kinds::sizes::Size::Standard`'s 280 mm radius).
pub const STEP_ASIDE: i64 = 600_000;
/// The fastest a carrier who let go steps aside, µm a second: a walk's pace.
pub const STEP_MOST_PACE: i64 = 1_400_000;

/// How far `p` is from the segment from `a` to `b` on the plan, µm.
fn off_segment(p: Vec3, a: Vec3, b: Vec3) -> i128 {
    let (ux, uz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    let (px, pz) = (i128::from(p.x - a.x), i128::from(p.z - a.z));
    let len = ux * ux + uz * uz;
    let (x, z) = match len {
        0 => (px, pz),
        _ => {
            let k = (px * ux + pz * uz).clamp(0, len);
            (px - ux * k / len, pz - uz * k / len)
        }
    };
    (x * x + z * z).isqrt()
}

/// How far beyond the seated part's end its leading carrier stands where [`fed_from`] names a place, µm.
const FEED_CLEAR: i64 = 200_000;
/// How near the turn a fed part is held at must be to the one it is seated at, as the thousandths of the cosine
/// between them (15 degrees): it is slid, not swung.
const FEED_COS: i128 = 966;

/// Whether a part's node held at the turn `held` is near enough ([`FEED_COS`]) to the turn `seated` it goes in at to be
/// fed from there.
pub fn turned_as_seated(held: Quat, seated: Quat) -> R<bool> {
    let ax = |q: Quat| {
        q.rotate(Vec3::new(1 << 20, 0, 0))
            .map_err(|e| refusal("part-pose", format!("{e:?}")))
    };
    let (a, b) = (ax(held)?, ax(seated)?);
    let dot = i128::from(a.x) * i128::from(b.x) + i128::from(a.z) * i128::from(b.z);
    Ok(dot * 1000 >= FEED_COS << 40)
}

/// Whether a crew that holds its part at the turn `held` has to come round, about the upright, before it sets it in at
/// the turn `seated` ([`turned_as_seated`]).
fn comes_round(held: Quat, seated: Quat) -> R<bool> {
    let up = |q: Quat| {
        q.rotate(Vec3::new(0, 1_000_000, 0))
            .map_err(|e| refusal("part-pose", format!("{e:?}")))
    };
    Ok(unshifted(up(held)?, up(seated)?) && !turned_as_seated(held, seated)?)
}

/// The feed of a part from its crew's node at `from` to `to` (see the module's notes): raised straight up to `to`'s
/// height, then slid level; else, handed to members apart, up in steps ([`over`]). A blocked load sweep may instead
/// align position and turn to the target's lengthwise line during the first leg. An admitted original feed retains its
/// complete plan. Each leg is swept by `feed.clear`; every carrier reaches its hold through the timed first leg (each
/// hand of an authored pair); on the slide each stands within reach, or walks beside the part (`feed.walk`), or lets go
/// where its reach ends, the part borne from then on (`feed.bears`) and another carrier holding it to the end. Else
/// refused by name, saying why.
pub fn fed<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
) -> R<Fed> {
    fed_stating(t, carriers, from, to, feed, NOBODY_UNDER, &mut None)
}

/// What at rest a feed was refused for (#8717). The thing met there is the caller's to name.
enum Unfed {
    /// A carrier neither walks beside the part nor may let it go: that carrier and the straight way it was not given
    /// (`feed.walk`: the walkers' ground, cut round what rests on it, never round a body).
    Walk(Id, Vec3, Vec3),
    /// The part itself meets fixed geometry on its way from one pose of its crew's node to another (`feed.clear`).
    Load([(Vec3, Quat); 2]),
}

/// Why a body with its feet at a point can't stay there with the part seated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unfit {
    /// The part would be too low over its head there, though it is over a usual one (#8145).
    Low,
    /// It would have no way out from there ([`Assembly::shut_in`], #11574).
    Shut,
}

impl Unfit {
    /// The refusal of a put that would end with carrier `body` there.
    fn refusal(self, body: Id) -> Refusal {
        match self {
            Unfit::Low => {
                let why = "would stand under it, its head too high for that";
                refusal(OCCUPIED, format!("{} {why}", show(body)))
            }
            Unfit::Shut => shuts_in(body, "it"),
        }
    }
}

/// Where a carrier was that would have been shut in, and when that was found.
type ShutIn = (Vec3, Micros);

/// The points of `known` that still count at `now`.
fn shut_since(known: &[ShutIn], now: Micros) -> Vec<Vec3> {
    let fresh = known.iter().filter(|(_, t)| now - t < TRIED_AGAIN_AFTER);
    fresh.map(|(p, _)| *p).collect()
}

/// #11574: where one was shut in counts for a while only: what shut it in may have been a thing that lay there.
#[test]
fn i11574_where_one_was_shut_in_counts_for_a_while() {
    let at = |x: i64| Vec3::new(x * 1_000, 0, 0);
    let known = [(at(1), 0), (at(2), 5)];
    assert_eq!(shut_since(&known, 6), [at(1), at(2)]);
    assert_eq!(shut_since(&known, TRIED_AGAIN_AFTER), [at(2)]);
    assert!(shut_since(&known, TRIED_AGAIN_AFTER + 5).is_empty());
}

/// The refusal of a seating that would leave `body` no way out (#11574), `part` the part in words.
fn shuts_in(body: Id, part: &str) -> Refusal {
    let body = show(body);
    let why = format!("{body} would have no way out from where it stands with {part} in its place");
    refusal(CUTS_OFF, why)
}

type Under<'a> = &'a dyn Fn(Id, Vec3) -> Option<Unfit>;
const NOBODY_UNDER: Under<'static> = &|_, _| None;
/// How much sooner each end is that is tried for a carrier who would end `under` the part, µm.
const SHORT_STEP: i64 = 50_000;

/// [`fed`], and in `unfed` what at rest it was refused for, where that is what refused it (#8717). #9142: a part that too
/// few would hold on that way, or that its carriers do not reach on it, goes up in steps where members apart take it over
/// ([`over::up_in_steps`]).
fn fed_stating<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
    unfed: &mut Option<Unfed>,
) -> R<Fed> {
    let why = match fed_up(t, carriers, from, to, feed, under, unfed) {
        Err(r) if over::may_help(&r, feed) => r,
        done => return done,
    };
    match over::up_in_steps(t, carriers, from, to, feed) {
        Ok(legs) => {
            let stepped = fed_by(t, carriers, (from, &legs, to), feed, under, &mut None);
            if stepped.is_ok() {
                *unfed = None;
                return stepped;
            }
        }
        // It would get there, but for what is in the way of its last leg.
        Err(Some((blocked, leg))) => {
            *unfed = Some(Unfed::Load(leg));
            return Err(blocked);
        }
        Err(None) => {}
    }
    Err(why)
}

/// Whether a member apart from the crew reaches a grip of the part with its node at `at` (#9131).
fn taken_over<T>(feed: &Feed<T>, at: (Vec3, Quat)) -> bool {
    feed.apart.iter().any(|a| {
        feed.grips.iter().any(|g| {
            let c = Carrier {
                body: a.body,
                feet: a.feet,
                more: a.more,
                reach: a.reach,
                grip: g.at,
                hands: g.hands,
            };
            out_of_reach(&[c], at).is_ok()
        })
    })
}

/// [`fed_stating`] straight up to the place's height, then level into it. A carrier who would be `under` the part once
/// it is in walks beside it as far as it has its head clear and its hold in reach (#8145).
fn fed_up<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
    unfed: &mut Option<Unfed>,
) -> R<Fed> {
    let (dx, dz) = (to.0.x - from.0.x, to.0.z - from.0.z);
    let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    if far > i128::from(feed.most) {
        return Err(refusal(
            "part.out-of-reach",
            format!(
                "{} mm from where it would go; a feed slides it at most {} mm",
                far / 1000,
                feed.most / 1000
            ),
        ));
    }
    let pose = |e| refusal("part-pose", format!("{e:?}"));
    let b = to.1.rotate(Vec3::new(1 << 20, 0, 0)).map_err(pose)?;
    if !turned_as_seated(from.1, to.1)? {
        return Err(refusal(
            "part.feed-turned",
            "the part is not held as it is seated: a feed slides it without turning it",
        ));
    }
    let mut via = (Vec3::new(from.0.x, to.0.y, from.0.z), from.1);
    out_of_reach(carriers, from)?;
    // A carrier out of reach where the first leg ends is said before what is in the part's way, unless one apart
    // reaches a grip there (#9131): then who holds it is judged tick by tick, below.
    let reached = |at| match out_of_reach(carriers, at) {
        Err(r) if !taken_over(feed, at) => Err(r),
        _ => Ok(()),
    };
    reached(via)?;
    let mut rise = match (via.0.y - from.0.y).abs() {
        0 => 0,
        up => set_in_time(up),
    };
    // Preserve the whole original plan whenever its two load sweeps pass. Failures
    // later in admission (reach, bearing, walking or stepping aside) never select a
    // different path, even if they share the collision refusal's name.
    if let Err(blocked) = (feed.clear)(t, from, via).and_then(|()| (feed.clear)(t, via, to)) {
        if blocked.name != WAY_BLOCKED {
            return Err(blocked);
        }
        // One deterministic existing waypoint: project the current node onto the
        // target's lengthwise line, preserving its longitudinal position there.
        let (x, z) = (i128::from(from.0.x - to.0.x), i128::from(from.0.z - to.0.z));
        let along = x * i128::from(b.x) + z * i128::from(b.z);
        let norm = i128::from(b.x).pow(2) + i128::from(b.z).pow(2);
        if norm == 0 {
            *unfed = Some(Unfed::Load([from, to]));
            return Err(blocked);
        }
        let project = |axis: i64| {
            i64::try_from(along * i128::from(axis) / norm)
                .map_err(|e| refusal("part-pose", format!("{e:?}")))
        };
        via = (
            to.0.plus(Vec3::new(project(b.x)?, 0, project(b.z)?))
                .map_err(pose)?,
            to.1,
        );
        reached(via)?;
        for leg in [[from, via], [via, to]] {
            if let Err(blocked) = (feed.clear)(t, leg[0], leg[1]) {
                *unfed = (blocked.name == WAY_BLOCKED).then_some(Unfed::Load(leg));
                return Err(blocked);
            }
        }
        // Translation uses its full 3D displacement. Rotation alone still takes
        // the existing minimum set-in time; it cannot become an instantaneous turn.
        rise = if from == via {
            0
        } else {
            set_in_time(dist(from.0, via.0))
        };
    }
    fed_by(t, carriers, (from, &[(via, rise)], to), feed, under, unfed)
}

/// The feed of a part along `legs` from its crew's node at `from`, each leg's end with when the node is there, and level
/// from the last one's end into its place `to`. The legs are swept already: here its carriers' walks and steps are
/// found, and who holds the part is judged at every tick.
fn fed_by<T>(
    t: &T,
    carriers: &[Carrier],
    (from, legs, to): (over::Pose, &[over::Leg], over::Pose),
    feed: &Feed<T>,
    under: Under,
    unfed: &mut Option<Unfed>,
) -> R<Fed> {
    let walkable = |body, a, b| (feed.walk)(t, body, a, b);
    let Some((&(via, rise), before)) = legs.split_last() else {
        return Err(refusal("part-pose", "a feed with no first leg"));
    };
    let tick = sim::activity::carry::HOIST_TICK;
    let (dx, dz) = (to.0.x - via.0.x, to.0.z - via.0.z);
    let slide_far = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt();
    let slide = set_in_time(i64::try_from(slide_far).unwrap_or(i64::MAX));
    let n = slide / tick;
    let at = |k: i64| between(via, to, (0, slide), k * tick);
    // #9131: the way's ticks, judged whole ([`crate::held_way`]): the samples of the legs before the slide (the
    // carriers stand, each hand of an authored pair judged at every one, the endpoints and the turn included), then the
    // slide's.
    let up = rise / tick;
    let node = |k: i64| match k <= up {
        true => on_legs((from, 0), legs, k * tick),
        false => at(k - up - 1),
    };
    // A carrier who holds through the first leg and whose reach ends on the slide walks beside the part where it
    // may: where its feet are at each tick of the slide.
    let mut walks = Vec::new();
    let mut walked: Vec<(Id, Vec<Vec3>)> = Vec::new();
    let mut stuck = None;
    // #8145: the walk of `c` toward `beside` to the furthest point it is not under the part at, its hold in reach at
    // every tick.
    let out_from_under = |c: &Carrier, beside: Vec3| {
        let far = i64::try_from(on_plan(c.feet, beside)).unwrap_or(0);
        let short = |left: i64| {
            let k = |a: i64, b: i64| {
                a + (i128::from(b - a) * i128::from(left) / i128::from(far)) as i64
            };
            Vec3::new(k(c.feet.x, beside.x), c.feet.y, k(c.feet.z, beside.z))
        };
        let ends = (1..=far).rev().step_by(SHORT_STEP as usize).map(short);
        ends.filter(|p| under(c.body, *p).is_none() && walkable(c.body, c.feet, *p))
            .find_map(|to| {
                let walk = Walk {
                    body: c.body,
                    from: c.feet,
                    to,
                    speed: pace(c.feet, to, slide),
                };
                let feet = steps_of(&walk, n).ok()?;
                (0..=n)
                    .zip(&feet)
                    .all(|(j, feet)| {
                        at(j).is_ok_and(|p| {
                            out_of_reach(&[Carrier { feet: *feet, ..*c }], p).is_ok()
                        })
                    })
                    .then_some((walk, feet))
            })
    };
    for c in carriers {
        let mut out = false;
        for k in 0..=up + 1 + n {
            if out_of_reach(&[*c], node(k)?).is_err() {
                out = k > up;
                break;
            }
        }
        let beside = Vec3::new(c.feet.x + dx, c.feet.y, c.feet.z + dz);
        if under(c.body, if out { beside } else { c.feet }).is_some()
            && let Some((walk, feet)) = out_from_under(c, beside)
        {
            walks.push(walk);
            walked.push((c.body, feet));
            continue;
        }
        if !out {
            continue;
        }
        if !walkable(c.body, c.feet, beside) {
            stuck.get_or_insert((c.body, c.feet, beside));
            continue;
        }
        let walk = Walk {
            body: c.body,
            from: c.feet,
            to: beside,
            speed: pace(c.feet, beside, slide),
        };
        // A clear line alone does not keep a hand on the load: the walker arrives
        // early while the slide may also turn. Judge the exact controller steps
        // before admitting either leg, including the ticks after arrival.
        let feet = steps_of(&walk, n)?;
        for (j, feet) in (0..=n).zip(&feet).skip(1) {
            out_of_reach(&[Carrier { feet: *feet, ..*c }], at(j)?)?;
        }
        walks.push(walk);
        walked.push((c.body, feet));
    }
    let members: Vec<crate::held_way::Member> = carriers
        .iter()
        .map(|c| crate::held_way::Member {
            body: c.body,
            more: c.more,
            reach: c.reach,
            grip: Some(c.grip),
            hands: c.hands,
            spare: 0,
        })
        .chain(feed.apart.iter().map(|a| crate::held_way::Member {
            body: a.body,
            more: a.more,
            reach: a.reach,
            grip: None,
            hands: None,
            spare: a.spare,
        }))
        .collect();
    let feet = |body: Id, k: usize| {
        let on = usize::try_from(k as i64 - up - 1).unwrap_or(0);
        if let Some((_, line)) = walked.iter().find(|w| w.0 == body) {
            return line[on.min(line.len() - 1)];
        }
        let stands = carriers.iter().find(|c| c.body == body).map(|c| c.feet);
        let apart = || feed.apart.iter().find(|a| a.body == body).map(|a| a.feet);
        stands.or_else(apart).unwrap_or(Vec3::ZERO)
    };
    let holds = crate::held_way::held(
        &members,
        &crate::held_way::Way {
            last: usize::try_from(up + 1 + n).unwrap_or(0),
            crew: carriers.len(),
            grips: feed.grips,
            node: &|k| node(k as i64),
            feet: &feet,
            bears: &|k| node(k as i64).is_ok_and(|p| (feed.bears)(t, p)),
        },
    )
    .inspect_err(|_| *unfed = stuck.map(|(body, a, b)| Unfed::Walk(body, a, b)))?;
    // When each change of hold falls, µs after the slide starts (before it: on the first leg).
    let when = |k: usize| match k as i64 <= up {
        true => k as i64 * tick - rise,
        false => (k as i64 - up - 1) * tick,
    };
    let carries = |b: Id| carriers.iter().any(|c| c.body == b);
    let lets: Vec<(Id, Micros)> = holds
        .iter()
        .filter(|h| carries(h.body))
        .filter_map(|h| Some((h.body, when(h.until?))))
        .collect();
    let takes = holds
        .iter()
        .filter(|h| !carries(h.body))
        .map(|h| (h.body, h.grip, when(h.from), h.until.map(when)))
        .collect();
    // One who lets go on the first leg stands where it is: nobody is walked in beside a part that has not slid yet.
    let sliding: Vec<(Id, Micros)> = lets.iter().copied().filter(|l| l.1 >= 0).collect();
    let asides = step_asides(t, carriers, (dx, dz), slide, &walks, &sliding, feed)?;
    let ends = |c: &&Carrier| {
        let mut all = asides.iter().map(|(w, _)| w).chain(&walks);
        all.find(|w| w.body == c.body).map_or(c.feet, |w| w.to)
    };
    let unfit = |c: &Carrier| Some(under(c.body, ends(&c))?.refusal(c.body));
    if let Some(r) = carriers.iter().find_map(unfit) {
        return Err(r);
    }
    Ok(Fed {
        before: before.to_vec(),
        via,
        rise,
        slide,
        lowers: false,
        walks,
        lets,
        takes,
        asides,
    })
}

/// Where the controller's own steps have walk `w`'s body as it sets off and at each of the `n` ticks after.
fn steps_of(w: &Walk, n: i64) -> R<Vec<Vec3>> {
    let mut track = sim::controller::Track {
        link: None,
        line: vec![w.to],
        speed: w.speed,
        to: w.body, // Position preview never uses the landing surface.
        arrive: None,
        hold: false,
    };
    let mut feet = vec![w.from];
    for _ in 0..n {
        let next = track.step_position(feet[feet.len() - 1], sim::activity::carry::HOIST_TICK)?;
        feet.push(next);
    }
    Ok(feet)
}

/// An admitted feed's other order, for a part that goes in lower than its carriers hold it: slid level at the height
/// they carry it at, then lowered straight down into its place, so nobody walks bent over a part held low. The same
/// ways, walks and checks as [`fed`]: each leg is swept (`feed.clear`) and each carrier, where it stands or walked
/// beside the part (`feed.walk`), reaches its hold at every tick of both legs. Refused where one does not, nobody
/// letting go on this order, or would end where it can't stay (`under`: the other order may have had it step short of
/// there): the part then goes in as it was admitted, lowered first.
fn lowered_last<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
) -> R<Fed> {
    let via = (Vec3::new(to.0.x, from.0.y, to.0.z), to.1);
    (feed.clear)(t, from, via)?;
    (feed.clear)(t, via, to)?;
    let tick = sim::activity::carry::HOIST_TICK;
    let slide = set_in_time(dist(from.0, via.0));
    let lower = set_in_time(dist(via.0, to.0));
    let (n, last) = (slide / tick, (slide + lower) / tick);
    let node = |k: i64| match k <= n {
        true => between(from, via, (0, slide), k * tick),
        false => between(via, to, (0, lower), (k - n) * tick),
    };
    let holds = |c: &Carrier, feet: &[Vec3]| -> R<()> {
        for k in 0..=last {
            let feet = feet[usize::try_from(k).unwrap_or(0).min(feet.len() - 1)];
            out_of_reach(&[Carrier { feet, ..*c }], node(k)?)?;
        }
        Ok(())
    };
    let mut walks = Vec::new();
    for c in carriers {
        if holds(c, &[c.feet]).is_ok() {
            continue;
        }
        let by = Vec3::new(via.0.x - from.0.x, 0, via.0.z - from.0.z);
        let beside = Vec3::new(c.feet.x + by.x, c.feet.y, c.feet.z + by.z);
        if !(feed.walk)(t, c.body, c.feet, beside) {
            let why = format!("{} cannot walk beside it at that height", show(c.body));
            return Err(way_blocked(None, why).refusal);
        }
        let walk = Walk {
            body: c.body,
            from: c.feet,
            to: beside,
            speed: pace(c.feet, beside, slide),
        };
        holds(c, &steps_of(&walk, n)?)?;
        walks.push(walk);
    }
    let ends = |c: &Carrier| {
        let walk = walks.iter().find(|w| w.body == c.body);
        walk.map_or(c.feet, |w| w.to)
    };
    let unfit = |c: &Carrier| Some(under(c.body, ends(c))?.refusal(c.body));
    if let Some(r) = carriers.iter().find_map(unfit) {
        return Err(r);
    }
    Ok(Fed {
        before: Vec::new(),
        via,
        rise: lower,
        slide,
        lowers: true,
        walks,
        lets: Vec::new(),
        takes: Vec::new(),
        asides: Vec::new(),
    })
}

/// Where walk `w`, set off as a slide of `slide` µs starts, has its body `at` µs into the slide (its pace brings it
/// there [`WALK_EARLY`] before the slide ends: [`pace`]).
fn walked_to(w: &Walk, slide: Micros, at: Micros) -> Vec3 {
    let whole = i128::from((slide - WALK_EARLY).max(WALK_EARLY));
    let done = i128::from(at.clamp(0, slide)).min(whole);
    let k = |a: i64, b: i64| a + i64::try_from(i128::from(b - a) * done / whole).unwrap_or(0);
    Vec3::new(k(w.from.x, w.to.x), w.from.y, k(w.from.z, w.to.z))
}

pub(crate) fn passing_room(a: i64, b: i64) -> i64 {
    a.max(sim::ground::HUMAN_RADIUS) + b.max(sim::ground::HUMAN_RADIUS)
}

pub(crate) fn pass_clear(from: Vec3, to: Vec3, at: Vec3, room_mm: i64) -> bool {
    off_segment(at, from, to) >= i128::from(room_mm) * 1000
}

fn passing_pair_clear(w: &Walk, step: &Walk, start: Micros, slide: Micros, room: i128) -> R<bool> {
    let track = |walk: &Walk| sim::controller::Track {
        link: None,
        line: vec![walk.to],
        speed: walk.speed,
        to: walk.body,
        arrive: None,
        hold: false,
    };
    let (mut along, mut aside) = (track(w), track(step));
    let (mut a, mut b) = (w.from, step.from);
    let tick = sim::activity::carry::HOIST_TICK;
    for k in 0..slide / tick {
        let next = along.step_position(a, tick)?;
        let side = if k * tick >= start {
            aside.step_position(b, tick)?
        } else {
            b
        };
        if on_plan(a, b) < room || !keep_apart((a, next), (b, side), room) {
            return Ok(false);
        }
        (a, b) = (next, side);
    }
    Ok((a, b) == (w.to, step.to))
}

/// For each carrier of `lets` (who lets go when, µs into a slide of `slide` µs along `(dx, dz)` on the plan), its
/// step at least [`STEP_ASIDE`] off the part's line, to whichever side it may walk (`feed.walk`), from when it lets go: at a
/// set-in's pace, or faster where a walker of `walks` would otherwise come within [`STEP_ASIDE`] of it first. Refused
/// `part.way-blocked`, naming it, when it can step to neither side, or a walker would be that near before it lets go.
fn step_asides<T>(
    t: &T,
    carriers: &[Carrier],
    (dx, dz): (i64, i64),
    slide: Micros,
    walks: &[Walk],
    lets: &[(Id, Micros)],
    feed: &Feed<T>,
) -> R<Vec<(Walk, Micros)>> {
    let far = (i128::from(dx).pow(2) + i128::from(dz).pow(2))
        .isqrt()
        .max(1);
    let tick = sim::activity::carry::HOIST_TICK;
    let mut out = Vec::new();
    for (body, at) in lets {
        let Some(c) = carriers.iter().find(|c| c.body == *body) else {
            continue;
        };
        // #8717: judged against the ground and the crew's own walks, never a body outside it. Its caller folds this
        // refusal into the put's own ([`Assembly::put`], "not fed from here"), which states its own.
        let rest = Tested::AtRest {
            thing: None,
            loose: false,
        };
        let blocked =
            |why: String| way_blocked(Some(rest), format!("{} {why}", show(c.body))).refusal;
        // Review of the step (#5386, 2): each side's end is judged by how near it comes to the lines of the walkers,
        // the feet of the crew who stand, and the ends of steps already taken; the side farther from them first, and
        // only one clear of all of them by more than the two bodies' radii (#7584: each of its own size class).
        let mine = (feed.radius)(c.body);
        let clearance = |to: Vec3| {
            let lines = walks.iter().map(|w| (w.body, w.from, w.to));
            let points = carriers
                .iter()
                .filter(|o| o.body != c.body && !walks.iter().any(|w| w.body == o.body))
                .map(|o| (o.body, o.feet, o.feet))
                .chain(
                    out.iter()
                        .map(|(w, _): &(Walk, Micros)| (w.body, w.to, w.to)),
                );
            lines
                .chain(points)
                .map(|(o, a, b)| {
                    off_segment(to, a, b) - i128::from((mine + (feed.radius)(o)) * 1000)
                })
                .min()
                .unwrap_or(i128::MAX)
        };
        let choose = |distance: i64| {
            let off =
                |v: i64| i64::try_from(i128::from(v) * i128::from(distance) / far).unwrap_or(0);
            let mut sides = [(-dz, dx), (dz, -dx)].map(|(x, z)| {
                let to = Vec3::new(c.feet.x + off(x), c.feet.y, c.feet.z + off(z));
                (clearance(to), to)
            });
            sides.sort_by_key(|(d, _)| std::cmp::Reverse(*d));
            sides
                .into_iter()
                .find(|(d, to)| *d > 0 && (feed.walk)(t, c.body, c.feet, *to))
                .map(|(_, to)| (to, distance))
        };
        // Keep a working step. With one walker passing one released carrier, try
        // the same margin beyond their combined radii as for two standard bodies.
        let side = choose(STEP_ASIDE).or_else(|| {
            let [walker] = walks else { return None };
            if carriers.len() != 2 || lets.len() != 1 || walker.body == c.body {
                return None;
            }
            // Size::apart_mm counts each body as at least standard at rest.
            let extra =
                passing_room(mine, (feed.radius)(walker.body)) - 2 * sim::ground::HUMAN_RADIUS;
            if extra <= 0 {
                return None;
            }
            choose(STEP_ASIDE + extra * 1000)
        });
        let (side, distance) = side.ok_or_else(|| {
            blocked(
                "could not step off the part's line where it lets go, clear of the crew".to_owned(),
            )
        })?;
        // The first tick a walker comes within the chosen distance of where it lets go from.
        let near = |w: &Walk, k: i64| {
            let p = walked_to(w, slide, k * tick);
            let (x, z) = (i128::from(p.x - c.feet.x), i128::from(p.z - c.feet.z));
            (x * x + z * z).isqrt() < i128::from(distance)
        };
        let comes = (0..=slide / tick)
            .find(|k| walks.iter().any(|w| near(w, *k)))
            .map(|k| k * tick);
        let speed = match comes {
            Some(k) if k <= *at => {
                return Err(blocked(
                    "would have a carrier walked in beside the part on it before it lets go"
                        .to_owned(),
                ));
            }
            Some(k) => pace(c.feet, side, k - at).max(SET_IN_PACE),
            None => SET_IN_PACE,
        };
        // Review of the step (#5386, 4): never faster than a walk; with less time than that, refused.
        if speed > STEP_MOST_PACE {
            return Err(blocked(format!(
                "would have to step {} mm off the part's line faster than a walk before a carrier walked in beside it \
                 comes near",
                distance / 1000
            )));
        }
        if distance > STEP_ASIDE {
            let w = &walks[0];
            // A wider step is new ground. Check both actual tracks, including
            // the interval before release and the final partial step.
            let room = i128::from(passing_room(mine, (feed.radius)(w.body)) * 1000);
            let step = Walk {
                body: c.body,
                from: c.feet,
                to: side,
                speed,
            };
            if !passing_pair_clear(w, &step, *at, slide, room)? {
                return Err(blocked(
                    "would pass too close to the other carrier".to_owned(),
                ));
            }
        }
        out.push((
            Walk {
                body: c.body,
                from: c.feet,
                to: side,
                speed,
            },
            *at,
        ));
    }
    Ok(out)
}

/// On each side the shortest clear slide leaves the leading carrier clear of the slot. Pick the nearer of those
/// two starts to the crew. The flag says whether its front is toward the slot there.
pub fn fed_from<T>(t: &T, to: (Vec3, Quat), from: Vec3, feed: &Feed<T>) -> Option<(Vec3, bool)> {
    let least = feed.half_length + feed.place + FEED_CLEAR;
    starts_along(from, to, feed).find_map(|(p, side, d)| {
        let p = Vec3::new(p.x, from.y, p.z);
        if legs_clear(t, p, to, feed) {
            return Some((p, front_toward(p, to)));
        }
        // At most once per side: a small skew at pickup can send the shortest slide
        // through the neighbouring part. Check the seated axis at the same distance.
        if d != least {
            return None;
        }
        let axis = feed_axis(to.1, Some(feed.load?))?;
        let exact = spot_in(Vec3::new(to.0.x, from.y, to.0.z), axis, side, d)?;
        (exact != p && legs_clear(t, exact, to, feed)).then(|| (exact, front_toward(exact, to)))
    })
}

/// Joined crews walk to the feed and can stop a little short. Keep their starts
/// on the line of the carriers, where their approach and both sweeps are judged.
fn spots_along<T>(from: Vec3, to: (Vec3, Quat), feed: &Feed<T>) -> impl Iterator<Item = [i64; 2]> {
    starts_along(from, to, feed).map(|(p, _, _)| [p.x, p.z])
}

/// Try each side from the slot outwards. A longer slide may lose its last hold before the part rests on anything.
/// Compare the next untried start on each side. The crew's +x side still wins ties.
fn starts_along<T>(
    from: Vec3,
    to: (Vec3, Quat),
    feed: &Feed<T>,
) -> impl Iterator<Item = (Vec3, i64, i64)> {
    let least = feed.half_length + feed.place + FEED_CLEAR;
    let axis = feed_axis(to.1, None);
    let side = |s| {
        (least..=feed.most)
            .step_by(ADMIT_STEP as usize)
            .filter_map(move |d| Some((spot_in(to.0, axis?, s, d)?, s, d)))
            .peekable()
    };
    let (mut front, mut back) = (side(1), side(-1));
    let distance = move |p: Vec3| {
        (i128::from(p.x) - i128::from(from.x)).pow(2)
            + (i128::from(p.z) - i128::from(from.z)).pow(2)
    };
    std::iter::from_fn(move || match (front.peek(), back.peek()) {
        (Some(f), Some(b)) if distance(b.0) < distance(f.0) => back.next(),
        (Some(_), _) => front.next(),
        (None, _) => back.next(),
    })
}

/// How far apart the places are that [`spots_about`] names, µm.
const ABOUT_STEP: i64 = 250_000;

/// The places all round the slot out to `most`, nearest to a crew whose node is at `from` first (#6034): where a part is
/// fed from when no place along its length will do. A feed slides its part from any side: a wide one between posts goes
/// in over a corner.
fn spots_about(from: Vec3, to: Vec3, most: i64) -> Vec<[i64; 2]> {
    let n = most / ABOUT_STEP;
    let far = |x: i64, z: i64, p: Vec3| i128::from(x - p.x).pow(2) + i128::from(z - p.z).pow(2);
    let mut spots: Vec<(i128, i64, i64)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |k| (to.x + i * ABOUT_STEP, to.z + k * ABOUT_STEP)))
        .filter(|(x, z)| far(*x, *z, to) <= i128::from(most).pow(2))
        .map(|(x, z)| (far(x, z, from), x, z))
        .collect();
    spots.sort_unstable();
    spots.into_iter().map(|(_, x, z)| [x, z]).collect()
}

/// Whether the front of a crew whose node stands at `p`, turned as at `to`, is toward `to`: its node's +x runs from its
/// back to its front.
fn front_toward(p: Vec3, to: (Vec3, Quat)) -> bool {
    to.1.rotate(Vec3::new(1 << 20, 0, 0)).is_ok_and(|u| {
        let ahead = |to: i64, p: i64, u: i64| i128::from(to - p) * i128::from(u);
        ahead(to.0.x, p.x, u.x) + ahead(to.0.z, p.z, u.z) > 0
    })
}

/// The carriers of a crew whose node stands at `from` as they would stand about it at `at`.
fn carriers_at(carriers: &[Carrier], from: (Vec3, Quat), at: (Vec3, Quat)) -> R<Vec<Carrier>> {
    let off = |e| refusal("part-pose", format!("{e:?}"));
    let turn = at.1.then(conj(from.1)?).map_err(off)?;
    let moved = |c: &Carrier| {
        let d = Vec3::new(c.feet.x - from.0.x, 0, c.feet.z - from.0.z);
        let d = turn.rotate(d).map_err(off)?;
        let feet = Vec3::new(at.0.x + d.x, c.feet.y, at.0.z + d.z);
        Ok(Carrier { feet, ..*c })
    };
    carriers.iter().map(moved).collect()
}

/// [`fed_from`] on one side of the slot only (`side` 1 or -1 along the part's length as it is seated), #9169: where
/// a part fed out that way ends over its carriers' hands.
pub fn fed_from_side<T>(
    t: &T,
    to: (Vec3, Quat),
    y: i64,
    feed: &Feed<T>,
    side: i64,
) -> Option<Vec3> {
    let mut d = feed.half_length + feed.place + FEED_CLEAR;
    while d <= feed.most {
        if let Some(p) = fed_at(t, to, y, feed, side, d) {
            return Some(p);
        }
        d += ADMIT_STEP;
    }
    None
}

/// The crew's node `d` µm from the slot on `side` of it, at height `y`, when both legs of a feed from there are
/// clear ([`fed_from`]).
fn fed_at<T>(t: &T, to: (Vec3, Quat), y: i64, feed: &Feed<T>, side: i64, d: i64) -> Option<Vec3> {
    let p = spot_along(to, side, d)?;
    let p = Vec3::new(p.x, y, p.z);
    legs_clear(t, p, to, feed).then_some(p)
}

/// The crew already reached a movable obstruction at one end. Judge the
/// shortest feed at the opposite end in full before suggesting the walk.
fn opposite_feed<T>(
    t: &T,
    carriers: &[Carrier],
    from: (Vec3, Quat),
    end: (Vec3, Quat),
    feed: &Feed<T>,
    under: Under,
) -> Option<Vec3> {
    let (_, side, distance) = starts_along(from.0, end, feed).next()?;
    let q = fed_at(t, end, from.0.y, feed, -side, distance)?;
    let at = (q, end.1);
    let crew = carriers_at(carriers, from, at).ok()?;
    if !crew.iter().all(|c| (feed.walk)(t, c.body, c.feet, c.feet)) {
        return None;
    }
    fed_stating(t, &crew, at, end, feed, under, &mut None).ok()?;
    Some(q)
}

/// The place `d` µm from `to` along the part's length as it is seated, on `side`, at the slot's height.
fn spot_along(to: (Vec3, Quat), side: i64, d: i64) -> Option<Vec3> {
    spot_in(to.0, feed_axis(to.1, None)?, side, d)
}

/// Along the seated part, with its sign chosen toward the front carrier for ties. Use the crew line
/// when the part stands upright or has no stated axis. Never change the pose judged by the sweep.
fn feed_axis(crew: Quat, load: Option<&Load>) -> Option<Vec3> {
    let front = crew.rotate(Vec3::new(1 << 20, 0, 0)).ok()?;
    let Some(load) = load else { return Some(front) };
    let seated = crew.then(load.turn).ok()?;
    let Some([x, z]) = load.lies_along(seated).ok()? else {
        return Some(front);
    };
    let dot = i128::from(front.x) * i128::from(x) + i128::from(front.z) * i128::from(z);
    Some(if dot < 0 {
        Vec3::new(-x, 0, -z)
    } else {
        Vec3::new(x, 0, z)
    })
}

fn spot_in(at: Vec3, u: Vec3, side: i64, d: i64) -> Option<Vec3> {
    let l = (i128::from(u.x).pow(2) + i128::from(u.z).pow(2))
        .isqrt()
        .max(1);
    let k = |v: i64| (i128::from(side) * i128::from(v) * i128::from(d) / l) as i64;
    Some(Vec3::new(
        at.x.checked_add(k(u.x))?,
        at.y,
        at.z.checked_add(k(u.z))?,
    ))
}

/// Whether a part held at `p` and turned as it is seated is clear on both legs of its feed: up, and over to its slot.
fn legs_clear<T>(t: &T, p: Vec3, to: (Vec3, Quat), feed: &Feed<T>) -> bool {
    let via = (Vec3::new(p.x, to.0.y, p.z), to.1);
    (feed.clear)(t, (p, to.1), via).is_ok() && (feed.clear)(t, via, to).is_ok()
}

/// The conjugate of a unit quaternion: its inverse turn. A half turn (w 0) is written with its other sign, its one
/// byte form (a crew whose front stands straight behind its back along -x faced a 2x4 the wrong way: `orientation-sign`).
fn conj(q: Quat) -> R<Quat> {
    let [w, x, y, z] = q.parts();
    // A half turn (w 0) is written with its other sign, its one byte form (as the deck lane's #5256 has it).
    Quat::new(w, -x, -y, -z)
        .or_else(|_| Quat::new(-w, x, y, z))
        .map_err(|e| refusal("part-pose", format!("{e:?}")))
}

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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn put_in(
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
        world: Option<&search::World<'_>>,
    ) -> R<(Vec<Effect>, Vec<Walk>)> {
        self.approaches.remove(&activity);
        self.searched = None;
        let part = *self
            .held
            .get(&activity)
            .ok_or_else(|| refusal("part.not-held", show(activity)))?;
        if self.busy(activity) {
            return Err(refusal("part.setting-in", show(activity)));
        }
        let s = &self.seating.structure;
        let (pk, tk) = (kind_of(tree, part)?, kind_of(tree, to)?);
        let (th, gh) = match (tree.handle(to), tree.handle(ground)) {
            (Some(t), Some(g)) => (t, g),
            _ => return Err(refusal("part-nowhere", show(to))),
        };
        let bay = slot.is_some() && s.is_bay(tk.as_str());
        let (place, at) = match (slot, point) {
            (Some(k), _) => {
                let at = slot_points(tree, th, gh)
                    .map_err(|e| refusal("part-pose", e))?
                    .into_iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, p)| p)
                    .ok_or_else(|| {
                        refusal("slot.unknown", format!("{} has no slot {k}", show(to)))
                    })?;
                (Vec3::ZERO, at)
            }
            (None, Some(p)) => {
                let x = xform_to(tree, th, gh).map_err(|e| refusal("part-pose", e))?;
                (p, x.point(p).map_err(|e| refusal("part-pose", e))?)
            }
            (None, None) => return Err(refusal("part-needs-a-place", "parameter 2 or 3")),
        };
        let (dx, dz) = (i128::from(at.x - from.0.x), i128::from(at.z - from.0.z));
        // Beyond a put's reach only a feed takes it (below).
        let far_off = (dx * dx + dz * dz > i128::from(PUT_REACH).pow(2)).then(|| {
            refusal(
                "part.out-of-reach",
                format!(
                    "{} mm from where it would go",
                    (dx * dx + dz * dz).isqrt() / 1000
                ),
            )
        });
        // #5067: where the set-in's track ends, the crew's node posed so the part, in its slot as it is held, is
        // exactly where it is seated (at `at`, turned as `to` is): it is never moved or turned at the commit.
        let pose = |e| refusal("part-pose", format!("{e:?}"));
        let held = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.place())
            .ok_or_else(|| refusal("part.not-held", show(part)))?;
        let x = xform_to(tree, th, gh).map_err(|e| refusal("part-pose", e))?;
        // A part the same turned a half turn about its upright is seated turned the nearer way to how it is held now
        // (#5067: `symmetry` `front_back`).
        let seat_turn = self.seating_turn(
            pk.as_str(),
            tk.as_str(),
            slot,
            from.1.then(held.orientation).map_err(pose)?,
            x.rot,
        )?;
        let end = {
            let q = x
                .rot
                .then(seat_turn)
                .map_err(pose)?
                .then(conj(held.orientation)?)
                .map_err(pose)?;
            let o = q.rotate(held.position).map_err(pose)?;
            (Vec3::new(at.x - o.x, at.y - o.y, at.z - o.z), q)
        };
        // #5067: every carrier is within reach of its hold where the set-in starts, and to its end stands within reach
        // or walks beside the part. One who can do neither is refused by name, never named as holding.
        // R107: its ends are its holders first, at the ends their holds have (`engine::by_holders`, #9096).
        let crew =
            crate::engine::by_holders(tree, activity, acts.members(activity).unwrap_or_default());
        let ends = match crew.as_slice() {
            [f, b, ..] => [f.body, b.body],
            _ => return Err(refusal("crew.size", show(activity))),
        };
        // Joins named by the put are its own (`--joins`): never filtered. Else the default ([`default_joins`]).
        let joins = match (joins, slot) {
            (Some(j), _) => j,
            (None, Some(k)) if bay => default_joins(tree, s, th, k, &|_| true),
            (None, _) => Vec::new(),
        };
        // #5528: a carrier's place on the crew's ground with the crew's node at `node` (`places`, as a crew walk keeps
        // it), on the plan at its feet's height.
        let spot = |c: &Carrier, (p, q): (Vec3, Quat)| -> R<Option<Vec3>> {
            let Some((_, o)) = places.iter().find(|(b, _)| *b == c.body) else {
                return Ok(None);
            };
            let o = q.rotate(*o).map_err(pose)?;
            Ok(Some(Vec3::new(p.x + o.x, c.feet.y, p.z + o.z)))
        };
        let moved = |c: &Carrier, feet: Vec3| Carrier { feet, ..*c };
        // #7579: a carrier whose place where the part goes will not do, and the crew's next step for it. Where it
        // could stand for a take again ([`retake_point`], judged where the part goes: its own class's cut, its hold
        // there, and its walk to it now), carried back to where the part is now: set down, the part lies where it is
        // held, and a take keeps each carrier where it stood from it. Else the largest smaller class that would fit.
        let pose_err = |e| refusal("part-pose", format!("{e:?}"));
        let back_end = conj(end.1)?;
        // On the plan: the node's height over the feet is no part of where a carrier stands from the part.
        let now_of = |p: Vec3| -> R<Vec3> {
            let e = back_end
                .rotate(Vec3::new(p.x - end.0.x, 0, p.z - end.0.z))
                .map_err(pose_err)?;
            let w = from.1.rotate(e).map_err(pose_err)?;
            Ok(Vec3::new(from.0.x + w.x, p.y, from.0.z + w.z))
        };
        let cut_by = |room: Room, at: Vec3| {
            sim::ground::scene::cut_at(
                tree,
                ground,
                part,
                Frame { node: to, slot },
                place,
                seat_turn,
                room,
                at,
            )
            .map_err(|e| refusal("seating.unread", e))
        };
        // #11574: whether a body at `at` would be shut in, for all this place has taught: one was that stood at one of
        // the points kept, and there is a straight way from there to here with the part in its place.
        let shut = {
            let goal = slot.and_then(|s| self.shut_in.get(&(to, s)));
            goal.filter(|(held, _)| *held == filled(tree, to))
                .map(|(_, points)| shut_since(points, now))
                .unwrap_or_default()
        };
        let shut_there = |body: Id, at: Vec3| {
            let room = room_of(around, body);
            shut.iter().any(|p| {
                on_plan(*p, at) <= i128::from(skills::route::AT_SPOT)
                    || (around.clear)(tree, *p, at, room.radius)
                        && (along(*p, at, ADMIT_STEP).into_iter())
                            .all(|q| !cut_by(room, q).unwrap_or(true))
            })
        };
        // #8145: whether the part would be too low over `body` at `at`, though over a usual head.
        let low = |body: Id, at: Vec3| {
            let room = room_of(around, body);
            let usual = Room {
                high: sim::ground::BODY_HIGH,
                ..room
            };
            if room == usual {
                return false;
            }
            if let Some(w) = world {
                w.record.site_boxes();
            }
            cut_by(room, at).unwrap_or(true) && !cut_by(usual, at).unwrap_or(false)
        };
        let under = |body: Id, at: Vec3| match low(body, at) {
            true => Some(Unfit::Low),
            false => shut_there(body, at).then_some(Unfit::Shut),
        };
        type Way = Result<Vec3, Option<replica::kinds::sizes::Size>>;
        let retake = |c: &Carrier, base: Vec3| -> R<Way> {
            let own = room_of(around, c.body);
            let reaches = |p: Vec3| out_of_reach(&[moved(c, p)], end).is_ok();
            let walk_now = |p: Vec3| now_of(p).is_ok_and(|w| walkable(c.body, c.feet, w));
            let find = |r: Room| retake_point(end.0, base, &|p| cut_by(r, p), &reaches, &walk_now);
            if let Some(p) = find(own)? {
                return Ok(Ok(now_of(p)?));
            }
            for class in replica::kinds::sizes::Size::ALL.iter().rev() {
                let narrower = Room {
                    radius: class.radius_mm(),
                    ..own
                };
                if narrower.radius < own.radius && find(narrower)?.is_some() {
                    return Ok(Err(Some(*class)));
                }
            }
            Ok(Err(None))
        };
        // #5528: one off its place (a crew walk ends within 0.3 m of its goal; one held up catches up behind it) and
        // so out of reach where the set-in starts is judged at its place there, and walked from where it stands to its
        // place at the track's end.
        let mut judged = carriers.to_vec();
        let mut off = Vec::new();
        for j in &mut judged {
            if out_of_reach(&[*j], from).is_ok() {
                continue;
            }
            if let Some(s) = spot(j, from)?
                && out_of_reach(&[moved(j, s)], from).is_ok()
            {
                off.push(*j);
                j.feet = s;
            }
        }
        // Those walked to their places are not asked to stand or to walk beside the part from where they stand.
        let rest: Vec<Carrier> = carriers
            .iter()
            .filter(|c| !off.iter().any(|o| o.body == c.body))
            .copied()
            .collect();
        let clear = |body: Id, at: Vec3| {
            if let Some(w) = world {
                w.record.site_boxes();
            }
            // As wide as a standard body, and to its own head (#8145).
            let room = Room {
                radius: sim::ground::HUMAN_RADIUS,
                ..room_of(around, body)
            };
            sim::ground::scene::cut_at(
                tree,
                ground,
                part,
                Frame { node: to, slot },
                place,
                seat_turn,
                room,
                at,
            )
            .is_ok_and(|inside| !inside)
                && !shut_there(body, at)
        };
        let rests = bay && !s.stands(pk.as_str()) && !joins.is_empty();
        // A set-in swings its part no further than a feed does. A build's crew that holds it further round finds no place
        // to set it in from, however near it comes: it comes turned as the part is seated, and its places are looked
        // for so. A part that rests on others is brought round to its feed.
        let across = !rests
            && crate::engine::steps::member_parent(tree, activity).is_some()
            && comes_round(from.1, end.1)?;
        let (node, placed) = if across {
            let node = (from.0, end.1);
            (node, carriers_at(&judged, from, node)?)
        } else {
            (from, judged.clone())
        };
        // Preserve the same translation of the actual end feet that admitted_clear_from
        // checked, including the sub-millimetre residuals omitted from the public hint.
        let mut admit = |p: Vec3| {
            if let (Some(slot), Some(members), Some(first)) = (
                slot,
                acts.members(activity),
                judged.iter().find(|c| c.body == ends[0]),
            ) && let Ok(front) = p.minus(from.0).and_then(|d| first.feet.plus(d))
            {
                self.approaches.insert(
                    activity,
                    Admitted {
                        part,
                        goal: (to, slot),
                        joins: members.iter().map(|m| m.intent).collect(),
                        approach: match across {
                            true => Approach::Feed(p, end.1),
                            false => Approach::Straight(front),
                        },
                    },
                );
            }
        };
        let straight = match far_off {
            Some(r) => Err(r),
            None => ways_turning(&rest, ends, from.0, end.0, (from.1, end.1), walkable),
        };
        // One who would be shut in where a straight set-in leaves it: the crew looks for another place to put it from.
        let straight = straight.and_then(|walks| {
            let ends = |c: &Carrier| {
                let walk = walks.iter().find(|w| w.body == c.body);
                walk.map_or(c.feet, |w| w.to)
            };
            let shut = rest.iter().find(|c| shut_there(c.body, ends(c)));
            match shut {
                Some(c) => Err(Unfit::Shut.refusal(c.body)),
                None => Ok(walks),
            }
        });
        // #8511: a part goes into a place of an assembly on a way clear of installed material: the straight set-in is
        // swept as a feed's legs are (`feed.clear`), and one that is blocked is not taken (a resting part is fed
        // instead, below).
        // A blocked straight way with no feed to try is refused after the checks of the place itself (its support,
        // its crew), which say more.
        let mut swept = None;
        // A blocked straight way whose crew all stand (nobody walks beside the part) goes on the planned track
        // instead: up, across and down, every carrier reaching its grip at each turn.
        let mut planned = None;
        // [`way_refuses`] off: the straight way's walks, kept for a part that cannot be fed either, and what a part
        // that goes straight with no clear track passes through.
        let (mut unswept, mut unclear) = (None, None);
        let straight = match (straight, feed.filter(|_| bay)) {
            (Ok(w), Some(feed)) => match (feed.straight)(&*tree, from, end) {
                Ok(()) => Ok(w),
                Err(r) => {
                    let reach = |at| out_of_reach(&rest, at);
                    let legs = match w.is_empty() {
                        true => (feed.planned)(&*tree, from, end, &reach),
                        false => None,
                    };
                    match legs {
                        Some(legs) => {
                            planned = Some((legs, r));
                            Ok(w)
                        }
                        // A part that rests on others is fed when it can be (below); straight is what is left.
                        None if rests => {
                            unswept = Some(w);
                            Err(r)
                        }
                        None if !way_refuses() => {
                            unclear = Some(r);
                            Ok(w)
                        }
                        None => {
                            swept = Some(r);
                            Ok(w)
                        }
                    }
                }
            },
            (straight, _) => straight,
        };
        // FOR-FABLE 6: a part that rests on others, its straight set-in not admitted, is fed over them when it can be
        // (judged where its carriers stand: a feed walks nobody to a place first).
        // #8717: a thing at rest that the part would meet at its place itself, whichever way it is brought there: it
        // stops every put there, however far off the crew stands. Read only for a refusal with no nearer cause.
        let at_its_place = |tree: &Tree| {
            let meets = |fixed: &Fixed| feed.is_some_and(|f| (f.meets)(fixed, end, end));
            met_at_rest(tree, ground, &meets)
        };
        let there = |mut r: Refusal, thing: Id, loose: bool| {
            r.detail = format!("{} is where it goes; {}", show(thing), r.detail);
            let thing = Some(thing);
            Stated {
                refusal: r,
                tested: Some(Tested::AtRest { thing, loose }),
            }
        };
        // #9186: where the set-in would be admitted, or [`SEARCHING`] while the search goes on.
        let things = std::cell::OnceCell::new();
        let things = || -> &Vec<AtRest> { things.get_or_init(|| at_rest(tree, ground)) };
        let site_boxes = || {
            let boxes = sim::ground::scene::site_boxes(
                tree,
                gh,
                part,
                Frame { node: to, slot },
                place,
                seat_turn,
            )
            .ok()?;
            Some(boxes.into_iter().map(|s| (s.ring, [s.y0, s.y1])).collect())
        };
        let inputs = std::cell::OnceCell::new();
        let current = || {
            world.zip(feed).map(|(world, f)| {
                inputs.get_or_init(|| search::Current {
                    world,
                    tree,
                    site_boxes: &site_boxes,
                    things: &things,
                    request: search::Request {
                        ground,
                        parent: crate::engine::steps::member_parent(tree, activity),
                        rests,
                        joins: joins.clone(),
                        members: acts.members(activity).unwrap_or_default().to_vec(),
                        grips: f.grips.to_vec(),
                        apart: f.apart.to_vec(),
                        load: world.load,
                        floor: world.floor,
                        sizes: carriers.iter().map(|m| (world.sizes)(m.body)).collect(),
                        kinds: (pk.as_str().to_owned(), tk.as_str().to_owned()),
                        frames: [part, to].map(|id| {
                            let n = tree.node(tree.handle(id)?)?;
                            Some((n.parent(), n.slot(), n.place()))
                        }),
                        placement: (place, seat_turn),
                    },
                })
            })
        };
        let searches = &mut self.searches;
        let turns = std::cell::RefCell::new((&mut self.turns, &mut self.searched));
        let sought = || Sought {
            part,
            goal: (to, slot),
            from,
            end,
            ends,
            carriers: judged.clone(),
            stood: carriers.to_vec(),
        };
        let mut look = |tree: &Tree, leave, pair_waiting, way: &dyn Fn(Vec3, Vec3) -> bool| {
            let try_at = |p, round: bool, t: &Tried| {
                let start = |at| match (round, across) {
                    (true, _) => round_from(end.0, at),
                    // How it comes there and turns on the way is its walk's to find.
                    (false, true) => Some(at),
                    (false, false) => Some(from.0),
                };
                let coming: Coming = (&start, way);
                let at = admitted_at(
                    &placed, ends, node, end, walkable, &clear, coming, p, &t.refused,
                )?;
                start(at).filter(|_| round).or(Some(at))
            };
            let reads = || feed.map(|f| (f.reads)(tree));
            // #9202: a build's crew comes round only where the part cannot be fed in from either end of its place. A
            // Soul's own put is told only of a place with a straight way to it.
            let rounds = || {
                !across
                    && crate::engine::steps::member_parent(tree, activity).is_some()
                    && feed
                        .filter(|_| rests)
                        .is_none_or(|f| fed_from(tree, end, from.0, f).is_none())
            };
            let tries = Tries {
                pair_waiting,
                first_cost: 1,
                current: current(),
                spots: &near_spots,
                rounds: &rounds,
                leave,
            };
            let (turns, searched) = &mut *turns.borrow_mut();
            **searched = Some(activity);
            let asks = (&tries, &try_at as &TryAt);
            let sought = Sought {
                from: node,
                carriers: placed.clone(),
                ..sought()
            };
            Self::look(searches, turns, (activity, now), sought, &reads, asks)
                .ok_or_else(|| refusal(SEARCHING, show(activity)))
        };
        let mut feeding = None;
        let mut unfed = None;
        let mut walks = match (straight, feed.filter(|_| rests)) {
            (Ok(w), _) => w,
            (Err(mut r), Some(feed)) => {
                match fed_stating(&*tree, carriers, from, end, feed, &under, &mut unfed) {
                    Ok(f) => {
                        let f = match end.0.y < from.0.y {
                            true => {
                                lowered_last(&*tree, carriers, from, end, feed, &under).unwrap_or(f)
                            }
                            false => f,
                        };
                        let w = f.walks.clone();
                        feeding = Some(f);
                        w
                    }
                    // #9142: straight is no last resort where the part would go through one of its carriers, who stands
                    // there: the crew is sent to another place, as with no way at all.
                    Err(_)
                        if !way_refuses()
                            && unswept.as_ref().is_some_and(|w| {
                                let walkers: Vec<Id> = w.iter().map(|w| w.body).collect();
                                goes_into(&rest, &walkers, &[from, end], feed).is_none()
                            }) =>
                    {
                        unclear = Some(r);
                        unswept.take().unwrap_or_default()
                    }
                    Err(why) => {
                        // #8717: the feed's walk beside the part, and the part's own way, were judged against the
                        // ground and what rests on it, never a body: what of that at rest stops it, by name.
                        // Read once, however many places are asked for.
                        let meets = |why: &Unfed, fixed: &Fixed| match *why {
                            Unfed::Walk(body, a, b) => {
                                let room = (feed.radius)(body) + sim::ground::CUT_ROOM;
                                !walk_clear(fixed, a, b, room)
                            }
                            Unfed::Load([a, b]) => (feed.meets)(fixed, a, b),
                        };
                        let met = |why| met_among(things(), &|fixed| meets(&why, fixed));
                        // Search along the part, then all round its slot. A free thing in
                        // the way can be carried off. A fixed one beside a carrier's walk is
                        // named only after exhausting the alternatives.
                        let obstacle = |why: &Unfed| {
                            if let Some(w) = world {
                                w.record.obstacle(why, feed);
                            }
                            feed_block(tree, to, things(), &|fixed| meets(why, fixed))
                        };
                        let brought = crate::engine::steps::member_parent(tree, activity).is_some();
                        let not_from = match turned_as_seated(from.1, end.1)? {
                            true if brought && !feed.apart.is_empty() => self
                                .not_from
                                .entry(activity)
                                .or_default()
                                .add((part, (to, slot)), feed.apart, from.0),
                            _ => Vec::new(),
                        };
                        let feeds = &mut self.feeds;
                        let pair_waiting = brought
                            && feeds
                                .get(&activity)
                                .is_some_and(|s| s.tried.deferred.get() && s.sought == sought());
                        let place = std::cell::OnceCell::new();
                        // #9142: a clear place it is not held from the whole way, with those apart where they stand.
                        let unheld = std::cell::Cell::new(None);
                        let mut whence = || {
                            let reads = || Some((feed.reads)(tree));
                            // #9142: with members of it above, a build's crew looks as a Soul's own does.
                            if !brought || !feed.apart.is_empty() {
                                if feed.apart.is_empty() {
                                    return Some(
                                        *place.get_or_init(|| fed_from(&*tree, end, from.0, feed)),
                                    );
                                }
                                // #9142: with members apart to take it over, a place it is held from the whole way.
                                let spots = |s: &Sought| over::places(s.from.0, s.end, feed);
                                let try_at = |[x, z]: [i64; 2], _: bool, tried: &Tried| {
                                    let p = Vec3::new(x, from.0.y, z);
                                    if NotFrom::has(&not_from, p) {
                                        return None;
                                    }
                                    let first = tried.blocked_walk.get().is_none();
                                    let mut swept = 0;
                                    let ask = (from, p, end);
                                    let room = over::judged_from(
                                        &*tree, &judged, ask, feed, &under, first, &mut swept,
                                    );
                                    tried.more.set(swept * (FEED_JUDGED + 1));
                                    if room == Some(false) && first {
                                        tried.blocked_walk.set(Some(p));
                                    }
                                    (room == Some(true)).then_some(p)
                                };
                                let tries = Tries {
                                    pair_waiting: false,
                                    first_cost: 1,
                                    current: current(),
                                    spots: &spots,
                                    rounds: &|| false,
                                    leave: 0,
                                };
                                let (turns, searched) = &mut *turns.borrow_mut();
                                **searched = Some(activity);
                                let asks = (&tries, &try_at as &TryAt);
                                let found = Self::look(
                                    feeds,
                                    turns,
                                    (activity, now),
                                    sought(),
                                    &reads,
                                    asks,
                                )?;
                                if found.is_none() {
                                    let ask = (from, end);
                                    unheld.set(over::clear_place(&*tree, &judged, ask, feed));
                                }
                                return Some(found.map(|p| (p, front_toward(p, end))));
                            }
                            let along: Vec<_> = spots_along(from.0, end, feed).collect();
                            let arrived = along.first().is_some_and(|&[x, z]| {
                                on_plan(from.0, Vec3::new(x, from.0.y, z))
                                    <= i128::from(skills::route::AT_SPOT)
                                    && on_plan(from.0, end.0) <= i128::from(feed.most)
                                    && turned_as_seated(from.1, end.1).unwrap_or(false)
                            });
                            let spots = |s: &Sought| {
                                let about = spots_about(s.from.0, s.end.0, feed.most);
                                along.iter().copied().chain(about).collect()
                            };
                            let try_at = |[x, z]: [i64; 2], _: bool, tried: &Tried| {
                                let p = Vec3::new(x, from.0.y, z);
                                let at = (p, end.1);
                                let crew = carriers_at(&judged, from, at).ok()?;
                                let mut stops = None;
                                let mut goes = || {
                                    tried.more.set(FEED_JUDGED);
                                    fed_stating(&*tree, &crew, at, end, feed, &under, &mut stops)
                                        .is_ok()
                                };
                                let will = match along.contains(&[x, z]) {
                                    true => {
                                        if !legs_clear(&*tree, p, end, feed) {
                                            return None;
                                        }
                                        if goes() {
                                            return Some(p);
                                        }
                                        let why = stops.as_ref()?;
                                        match obstacle(why)? {
                                            FeedBlock::Free => {
                                                // A movable object normally tells the crew where
                                                // to approach. Once there, a clear feed from the
                                                // other end is better than standing at this one.
                                                if arrived && along.first() == Some(&[x, z]) {
                                                    return Some(tried.opposite(p, || {
                                                        opposite_feed(
                                                            tree, &judged, from, end, feed, &under,
                                                        )
                                                    }));
                                                }
                                                true
                                            }
                                            FeedBlock::Fixed => {
                                                if tried.blocked_walk.get().is_none()
                                                    && matches!(why, Unfed::Walk(..))
                                                {
                                                    tried.blocked_walk.set(Some(p));
                                                }
                                                false
                                            }
                                        }
                                    }
                                    false => {
                                        let stands =
                                            |c: &Carrier| (feed.walk)(tree, c.body, c.feet, c.feet);
                                        crew.iter().all(stands) && goes()
                                    }
                                };
                                will.then_some(p)
                            };
                            let tries = Tries {
                                pair_waiting: false,
                                first_cost: if arrived { FEED_JUDGED + 1 } else { 1 },
                                current: current(),
                                spots: &spots,
                                rounds: &|| false,
                                leave: 0,
                            };
                            let (turns, searched) = &mut *turns.borrow_mut();
                            **searched = Some(activity);
                            let asks = (&tries, &try_at as &TryAt);
                            Self::look(feeds, turns, (activity, now), sought(), &reads, asks)
                                .map(|p| p.map(|p| (p, front_toward(p, end))))
                        };
                        // Too far off for any feed, a crew brought there looks for both at once (below).
                        let far = brought && on_plan(from.0, end.0) > i128::from(feed.most);
                        // A straight set-in admitted from nearby keeps its own answer, as before the feed (the client
                        // carries the crew there and asks again): the feed's is for a part with no such place.
                        let mut just_fed = None;
                        let near = match r.name {
                            "part.grip-out-of-reach" | "part.out-of-reach" | CUTS_OFF => {
                                let clear =
                                    |a, b| (feed.clear)(&*tree, (a, node.1), (b, node.1)).is_ok();
                                match look(
                                    &*tree,
                                    if far { TRIES / 2 } else { 0 },
                                    pair_waiting && !far,
                                    &clear,
                                ) {
                                    Ok(p) => p,
                                    // #9239: a build's crew too far off for any feed does not stand and wait for a
                                    // long search: with a place to feed it from it goes there, and its put is judged
                                    // anew where it arrives. The search is needed no more. Asked until it is known,
                                    // once a search.
                                    Err(goes_on) if goes_on.name == SEARCHING && far => {
                                        let fed = &mut || {
                                            just_fed = whence();
                                            just_fed.map(|p| p.is_some())
                                        };
                                        if !Self::fed_instead(&mut self.searches, activity, fed) {
                                            return Err(goes_on);
                                        }
                                        None
                                    }
                                    Err(why) => return Err(why),
                                }
                            }
                            _ => None,
                        };
                        if let Some(p) = near {
                            admit(p);
                            r.detail = format!(
                                "{}; {ADMITTED_AT} x={} z={} mm",
                                r.detail,
                                p.x / 1000,
                                p.z / 1000
                            );
                            return Err(r);
                        }
                        // A search that just used the tick's last try has already
                        // answered this put. Do not ask for a second turn to read it.
                        let Some(place) = just_fed.or_else(whence) else {
                            return Err(refusal(SEARCHING, show(activity)));
                        };
                        // Where it would work comes first: a refusal's detail is cut short where it is long.
                        let whence = match place {
                            Some((p, front)) => {
                                if let (Some(slot), Some(members)) = (slot, acts.members(activity))
                                    && crate::engine::steps::member_parent(tree, activity).is_some()
                                {
                                    self.approaches.insert(
                                        activity,
                                        Admitted {
                                            part,
                                            goal: (to, slot),
                                            joins: members.iter().map(|m| m.intent).collect(),
                                            approach: Approach::Feed(p, end.1),
                                        },
                                    );
                                }
                                format!(
                                    "{FED_FROM} x={} z={} mm, its crew's {} toward its slot",
                                    p.x / 1000,
                                    p.z / 1000,
                                    if front { "front" } else { "back" }
                                )
                            }
                            None if unheld.get().is_some() => over::UNHELD_FROM.to_owned(),
                            None => "no place beside it is clear to feed it from".to_owned(),
                        };
                        // What a straight way would pass through is short and comes before the feed's own reason.
                        r.detail = match r.name == WAY_BLOCKED {
                            true => format!(
                                "{whence}; not set in: {}; not fed from here: {} ({})",
                                r.detail, why.name, why.detail
                            ),
                            false => format!(
                                "{whence}; not fed from here: {} ({}); not set in: {}",
                                why.name, why.detail, r.detail
                            ),
                        };
                        if let Some(p) = unheld.get() {
                            r.detail += &over::where_to_stand(&judged, (from, p, end), feed);
                        }
                        // The fact is kept with this refusal as it is returned; its name and words stay.
                        let tested = unfed.map(|why| {
                            let met = met(why);
                            Tested::AtRest {
                                thing: met.map(|m| m.0),
                                loose: met.is_some_and(|m| m.1),
                            }
                        });
                        let mut stated = Stated { refusal: r, tested };
                        if stated.tested.is_none()
                            && let Some((thing, loose)) = at_its_place(tree)
                        {
                            stated = there(stated.refusal, thing, loose);
                        }
                        return Err(Self::state(&mut self.stated, activity, stated));
                    }
                }
            }
            // #5067: refused, it says where the crew's node would be admitted from, nearest where it is: the same
            // admission (`ways`) with the whole crew there, so a client carries it there and asks again.
            (Err(mut r), None)
                if matches!(
                    r.name,
                    "part.grip-out-of-reach" | "part.out-of-reach" | CUTS_OFF
                ) =>
            {
                if let Some(p) = look(&*tree, 0, false, &|a, b| {
                    feed.is_none_or(|f| (f.clear)(&*tree, (a, node.1), (b, node.1)).is_ok())
                })? {
                    admit(p);
                    r.detail = format!(
                        "{}; {ADMITTED_AT} x={} z={} mm",
                        r.detail,
                        p.x / 1000,
                        p.z / 1000
                    );
                    return Err(r);
                }
                let stated = match at_its_place(tree) {
                    Some((thing, loose)) => there(r, thing, loose),
                    None => r.into(),
                };
                return Err(Self::state(&mut self.stated, activity, stated));
            }
            (Err(r), None) => return Err(r),
        };
        // #5528: those off their places walk to them on a straight set-in (a fed one judged them where they stand).
        for c in off.iter().filter(|_| feeding.is_none()) {
            match spot(c, end)? {
                Some(to)
                    if out_of_reach(&[moved(c, to)], end).is_ok()
                        && walkable(c.body, c.feet, to) =>
                {
                    walks.retain(|w| w.body != c.body);
                    walks.push(Walk {
                        body: c.body,
                        from: c.feet,
                        to,
                        speed: 0,
                    });
                }
                // It cannot walk to its place: refused by its reach where it stands, saying why and what next.
                there => {
                    let mut r = out_of_reach(&[*c], from)
                        .err()
                        .unwrap_or_else(|| refusal("part.grip-out-of-reach", show(c.body)));
                    let why = match there {
                        Some(p) => format!(
                            "its place at the track's end, {},{} m, is {}",
                            metres(p.x),
                            metres(p.z),
                            if out_of_reach(&[moved(c, p)], end).is_ok() {
                                "not ground it can walk to"
                            } else {
                                "out of its reach"
                            }
                        ),
                        None => "it has no place in the crew".to_owned(),
                    };
                    let again = put_words(activity, Frame { node: to, slot }, at);
                    let way = retake(c, there.unwrap_or(c.feet))?;
                    r.detail = format!(
                        "{}; off its place: {why}; {}",
                        r.detail,
                        retake_words(activity, part, &again, &[(c.body, way)])
                    );
                    return Err(r);
                }
            }
        }
        let mut joined = Vec::new();
        for other in joins {
            let other_kind = kind_of(tree, other)?;
            s.mates(pk.as_str(), other_kind.as_str())?;
            let ty = s
                .joint_type(pk.as_str(), other_kind.as_str())
                .and_then(Name::new)
                .ok_or_else(|| refusal("joint-undeclared", pk.as_str()))?;
            joined.push((ty, other));
        }
        let target = Target {
            to: Frame { node: to, slot },
            place,
            turn: seat_turn,
            at,
            joins: joined,
            hold: bay && s.stands(pk.as_str()),
        };
        self.aim(tree, activity, ground)?;
        // The crew's own carriers are not where they stand now when it is seated (#5067: those who walk beside it),
        // nor counted as standing where it goes (#5528): left out here, each judged just below; everyone is counted
        // again when its track ends ([`Assembly::due`]).
        let walking: Vec<Id> = carriers.iter().map(|c| c.body).collect();
        let feet = feet_of(carriers, ends);
        // #9142: those on the level above who hold a fed part as it is seated reach higher than its carriers do.
        let above: Vec<(Id, i64)> = feeding
            .iter()
            .flat_map(|f| f.takes.iter().filter(|t| t.3.is_none()))
            .filter_map(|t| feed?.apart.iter().find(|a| a.body == t.0))
            .map(|a| (a.body, a.reach.saturating_add(a.feet.y - feet)))
            .collect();
        self.seating
            .check_by(
                tree,
                acts,
                &mut mint.clone(),
                activity,
                part,
                &target,
                (feet, reach_of(reach, &above)),
                &walking,
                &|b| room_of(around, b),
            )
            .map_err(|r| {
                let room = |b| room_of(around, b);
                let stated =
                    self.place_refused(tree, (activity, part), &target, &room, &walking, r);
                Self::state(&mut self.stated, activity, stated)
            })?;
        if let Some(r) = swept {
            return Err(r);
        }
        if let Some(r) = &unclear {
            way_unclear("in", part, &r.detail);
        }
        // #5528: the crew's own carriers hold the part and the set-in track is theirs: none counts as standing where
        // it goes. One that would end there is walked to its place beside the part (`places`, as a crew walk keeps
        // it); one whose place is there too, or that cannot walk or reach from it, is stepped just clear below (#5612).
        // Judged with the room the walkers' ground keeps a body from a box (its radius and the margin), as the commit's
        // BUILDSAFE judges whether the part buries it: one the site's body radius lets stand within that margin of
        // the part is left on no walkable spot, and the seating would be refused `edit.would-bury` at its commit.
        // #5547: judged by the ground's own cut (`cut_round`), not a circle of the radius and margin: the strangers'
        // back stood 341 mm from a post, clear of that circle and off the cut ground, and the put was refused
        // `off-surface` at its commit.
        // #7230: each carrier by its own size class's radius, as the walkers' map cuts round that class; #8145: and to
        // its own head, as the walkers' ground lets it stand there.
        let inside = |body: Id, at: Vec3| {
            sim::ground::scene::cut_at(
                tree,
                ground,
                part,
                target.to,
                place,
                seat_turn,
                room_of(around, body),
                at,
            )
            .map_err(|e| refusal("seating.unread", e))
        };
        // A fed part's walks are its feed's own: a carrier who would end where it goes (where it walks to, steps aside
        // to, else where it stands) is refused by name before anyone moves, never walked elsewhere.
        let is_body = |k: &str| {
            let kinds = &self.seating.rules.kinds;
            kinds.get(k).is_some_and(|d| d.owner == "family")
        };
        if let Some(f) = &feeding {
            // Neither path of a fed pass may cross a
            // bystander or another seated part outside the target assembly.
            if !f.asides.is_empty() || !f.walks.is_empty() {
                let joined = crate::engine::steps::member_parent(tree, activity).is_some();
                let open =
                    |k: Name| replica::world_model::plain(k.as_str()) == sim::ground::scene::GROUND;
                let seen = kind_of(tree, ground)
                    .is_ok_and(open)
                    .then(|| {
                        let closed = |k: &str| self.closed.contains(k);
                        others(tree, ground, &walking, now, &is_body, &closed, around)
                    })
                    .flatten();
                for w in f.asides.iter().map(|(w, _)| w).chain(&f.walks) {
                    let radius = radius_of(around, w.body);

                    // #8717: what stops the pass is stated here, where both facts are in hand: fixed geometry and
                    // things at rest (the thing met, where one child of the ground is), else the body in the way. The
                    // walker is the one that moves and is never the cause.
                    let fixed = !(around.level)(w) || !(around.clear)(tree, w.from, w.to, radius);
                    let in_way = seen.as_ref().and_then(|bodies| {
                        bodies.iter().find(|o| {
                            !pass_clear(w.from, w.to, o.at, passing_room(radius, o.reaches / 1000))
                        })
                    });
                    if fixed || seen.is_none() || in_way.is_some() {
                        if !fixed
                            && seen.is_some()
                            && let (Some(slot), Some(members)) = (slot, acts.members(activity))
                            && joined
                        {
                            self.approaches.insert(
                                activity,
                                Admitted {
                                    part,
                                    goal: (to, slot),
                                    joins: members.iter().map(|m| m.intent).collect(),
                                    approach: Approach::Passage(*w),
                                },
                            );
                        }
                        let met = fixed
                            .then(|| {
                                let meets = |fx: &Fixed| !walk_clear(fx, w.from, w.to, radius);
                                met_at_rest(tree, ground, &meets)
                            })
                            .flatten();
                        let body = in_way.map(|o| (o.id, o.within));
                        let stated = pass_stated(w.body, fixed, met, seen.is_some(), body);
                        return Err(Self::state(&mut self.stated, activity, stated));
                    }
                }
            }
            for c in carriers {
                let ends = f
                    .asides
                    .iter()
                    .map(|(w, _)| w)
                    .chain(&f.walks)
                    .find(|w| w.body == c.body)
                    .map_or(c.feet, |w| w.to);
                if inside(c.body, ends)? {
                    // #8717: its own carrier is the body in the part's way.
                    let words = format!(
                        "{} holds {} and would stand where it goes (at {},{} m) as it is fed in",
                        show(c.body),
                        show(part),
                        metres(ends.x),
                        metres(ends.z),
                    );
                    let stated = Stated {
                        refusal: refusal(OCCUPIED, words),
                        tested: Some(Tested::Body(c.body)),
                    };
                    return Err(Self::state(&mut self.stated, activity, stated));
                }
            }
        }
        let mut cut_off: Vec<(Carrier, Vec3, Option<Vec3>)> = Vec::new();
        for c in carriers.iter().filter(|_| feeding.is_none()) {
            let stands = walks
                .iter()
                .find(|w| w.body == c.body)
                .map_or(c.feet, |w| w.to);
            if !inside(c.body, stands)? {
                continue;
            }
            let there = spot(c, end)?;
            let walked = |to: Vec3| -> R<bool> {
                Ok(!inside(c.body, to)?
                    && out_of_reach(&[moved(c, to)], end).is_ok()
                    && walkable(c.body, c.feet, to))
            };
            match there {
                Some(to) if walked(to)? => {
                    walks.retain(|w| w.body != c.body);
                    walks.push(Walk {
                        body: c.body,
                        from: c.feet,
                        to,
                        speed: 0,
                    });
                }
                // #5612: stepped just clear below, once every other carrier's walk is as it was before.
                _ => cut_off.push((*c, stands, there)),
            }
        }
        // #5612: a crew's span is kept from its take, so its places can all be inside the cut, and no crew walk moves
        // them out of it. Each carrier left inside is stepped to the first point clear of it on its own line, else on
        // that line turned (#7187; [`clear_out`]), its whole walk judged against everything [`Around`] it, over a set-in long enough that no
        // such walk is faster than a set-in's pace. The first carrier with no such point refuses the put by name, with
        // its place, before anyone moves: not always the first carrier that's cut off.
        let mut span = set_in_time(dist(from.0, end.0));
        for (c, stands, there) in &cut_off {
            for base in there.iter().chain([stands]) {
                let far = i64::try_from(on_plan(c.feet, *base)).unwrap_or(i64::MAX);
                span = span.max(set_in_time(far.saturating_add(STEP_OUT)));
            }
        }
        let rule = StepRule {
            carriers,
            holds: &|b| rest.iter().any(|r| r.body == b),
            from,
            to: end,
            track: span,
            tree: &*tree,
            ground,
            now,
            is_body: &is_body,
            crew: &walking,
            walkable,
            around,
            seen: Seen::default(),
        };
        // #7579: every carrier with no such point is named in the refusal's next step, the first by name.
        let (mut first, mut stuck) = (None, Vec::new());
        for (c, stands, there) in &cut_off {
            let bases: Vec<Vec3> = there.iter().copied().chain([*stands]).collect();
            let step = |to: Vec3| may_step(&rule, c, &walks, to);
            let reaches = |p: Vec3| out_of_reach(&[moved(c, p)], end).is_ok();
            let its_cut = |p: Vec3| inside(c.body, p);
            let Some(to) = clear_out(end.0, &bases, &its_cut, Some(&reaches), &step)? else {
                first.get_or_insert((c.body, *stands, *there));
                stuck.push((c.body, retake(c, there.unwrap_or(*stands))?));
                continue;
            };
            walks.retain(|w| w.body != c.body);
            walks.push(Walk {
                body: c.body,
                from: c.feet,
                to,
                speed: 0,
            });
        }
        if let Some((body, stands, there)) = first {
            let its = there.map_or("none".to_owned(), |p| {
                format!("{},{} m", metres(p.x), metres(p.z))
            });
            let again = put_words(activity, target.to, target.at);
            let words = format!(
                "{} holds {} and would stand where it goes (at {},{} m; its place {its}); {}",
                show(body),
                show(part),
                metres(stands.x),
                metres(stands.z),
                retake_words(activity, part, &again, &stuck)
            );
            let stated = Stated {
                refusal: refusal(OCCUPIED, words),
                tested: Some(Tested::Body(body)),
            };
            return Err(Self::state(&mut self.stated, activity, stated));
        }
        // The seating as it would be committed, on a copy: the world's own rules refuse it now, not at the track's end.
        let mut copy = tree.frozen();
        self.seating.put(
            &mut copy,
            acts,
            &mut mint.clone(),
            now,
            activity,
            part,
            &target,
        )?;
        self.seating.parts.clear();
        // #5067: a track as a lift's is, its node's samples written a tick at a time ([`Assembly::step`]) from here,
        // where the carry's last sample has it.
        let span = match &feeding {
            Some(f) => f.rise + f.slide,
            None => span,
        };
        let effects = Vec::new();
        if feeding.is_none() {
            for w in &mut walks {
                w.speed = pace(w.from, w.to, span);
            }
        }
        // When a fed part slides: once it is raised to its place's height, or at once, to be lowered after.
        let slid = now
            + feeding
                .as_ref()
                .map_or(0, |f| if f.lowers { 0 } else { f.rise });
        let via = feeding.as_ref().map(|f| match f.lowers {
            true => (f.via, slid + f.slide),
            false => (f.via, slid),
        });
        // #8511: a planned track's turns, each leg at a set-in's pace. Its crew stands: a walk found since (a
        // carrier stepped to its place or clear of the part) is not timed to a track of several legs, so it is refused.
        let (via, pre, span) = match planned {
            Some((_, r)) if !walks.is_empty() => {
                if way_refuses() {
                    return Err(r);
                }
                way_unclear("in", part, &r.detail);
                (via, Vec::new(), span)
            }
            Some((legs, _)) => {
                let (mut at, mut here, mut stops) = (now, from, Vec::new());
                for leg in &legs {
                    at += set_in_time(dist(here.0, leg.0));
                    stops.push((*leg, at));
                    here = *leg;
                }
                stops.pop();
                (stops.pop(), stops, at - now)
            }
            None => {
                let before = feeding.iter().flat_map(|f| &f.before);
                let before = before.map(|(p, t)| (*p, now + t)).collect();
                (via, before, span)
            }
        };
        let lets = feeding
            .as_ref()
            .map(|f| f.lets.iter().map(|(b, t)| (*b, slid + t)).collect())
            .unwrap_or_default();
        let taken = feeding
            .as_ref()
            .map(|f| {
                let at = |t: Micros| slid + t;
                f.takes
                    .iter()
                    .map(|(b, g, t, u)| (*b, *g, at(*t), u.map(at)))
                    .collect()
            })
            .unwrap_or_default();
        // A fed part's walkers set off when its slide does ([`Assembly::slides`]), not while it is raised.
        let (now_walks, walked) = match slid > now {
            true => (Vec::new(), false),
            false => (walks.clone(), true),
        };
        let asides = feeding
            .as_ref()
            .map(|f| {
                f.asides
                    .iter()
                    .map(|(w, t)| {
                        let at = slid + t;
                        let far = i128::from(dist(w.from, w.to));
                        let takes = far * 1_000_000 / i128::from(w.speed.max(1));
                        Aside {
                            walk: *w,
                            at,
                            there: at + Micros::try_from(takes).unwrap_or(Micros::MAX / 4),
                            out: false,
                            back: false,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.setting.insert(
            activity,
            Setting {
                walks: walks.clone(),
                via,
                lowers: feeding.as_ref().is_some_and(|f| f.lowers),
                pre,
                fed: lets,
                taken,
                above,
                walked,
                asides,
                feet,
                ..Setting::new(
                    part,
                    target,
                    by,
                    ground,
                    reach,
                    (from, now),
                    (end, now + span),
                    apart,
                    rest.iter().map(|c| c.body).collect(),
                )
            },
        );
        Ok((effects, now_walks))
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

    pub(crate) fn blocked_fits(&self) -> Vec<(Id, Stated, Id, Vec<Walk>)> {
        self.setting
            .iter()
            .filter_map(|(&key, s)| Some((key, s.blocked.clone()?, s.ground, s.paths().collect())))
            .collect()
    }

    /// #9169: crew `activity`'s way back holds this tick where its last sample has it, for `why` (asked again each
    /// tick it still holds): both its clocks are delayed, as for a body in its way ([`Assembly::keep_returns`]).
    pub(crate) fn hold_return(&mut self, activity: Id, why: Refusal) {
        if let Some((s, ..)) = self.returning.get_mut(&activity) {
            s.blocked.get_or_insert(why.into());
        }
    }

    pub(crate) fn paused_fit(&self, key: Id) -> Option<(Id, Micros)> {
        let (s, ..) = self.returning.get(&key)?;
        Some((s.by.0, s.refused_return.as_ref()?.0))
    }

    pub(crate) fn explicit_return(&mut self, key: Id) -> Option<&mut Setting> {
        let (s, ..) = self.returning.get_mut(&key)?;
        s.explicit.then_some(s)
    }

    /// Transfer the stationary pose only after the landing and every track to stop
    /// have been checked. A failed write leaves the return and its deadline intact.
    pub(crate) fn stage_return(&mut self, tree: &mut Tree, key: Id, now: Micros) -> R<Vec<Effect>> {
        let s = self.explicit_return(key).expect("current explicit return");
        let (ground, here) = (s.ground, s.checked.1);
        self.hand_off(
            tree,
            now,
            key,
            ground,
            (Owner::Mover, Owner::Mover),
            here,
            Vec3::ZERO,
        )
    }

    pub(crate) fn pause_return(&mut self, activity: Id, now: Micros, stopped: Vec<Walk>) {
        if let Some((s, ..)) = self.returning.get_mut(&activity) {
            s.paused.get_or_insert((now, Vec::new())).1.extend(stopped);
        }
    }

    /// #7794: crew `activity`'s pause goes on for `by`, who stands in the way, or for its ground.
    pub(crate) fn paused_for(&mut self, activity: Id, by: Option<Id>) {
        if let Some((s, ..)) = self.returning.get_mut(&activity) {
            s.paused_by = by;
        }
    }

    /// #7794: crew `crew`'s part while its way is paused for somebody who stands in it: its ground, who that is, and
    /// the two walks beside it.
    pub(crate) fn paused_pass(&self, crew: Id) -> Option<PausedPass> {
        let (s, ..) = self.returning.get(&crew)?;
        s.paused.as_ref()?;
        let by = s.paused_by?;
        let mut passes = self.wide_passes(true).into_iter();
        let (_, ground, walks) = passes.find(|p| p.0 == crew)?;
        Some(PausedPass {
            part: s.part,
            ground,
            by,
            walks,
        })
    }

    /// #9142: crew `crew`'s part while its way back, or out of its place, is held for a body it would meet itself, or
    /// that stands where one of its carriers steps: that body.
    pub(crate) fn held_up(&self, crew: Id) -> Option<HeldUp> {
        let (s, ..) = self.returning.get(&crew)?;
        let (_, why) = s.refused_return.as_ref().filter(|_| s.paused.is_none())?;
        let Some(Tested::Body(by)) = why.tested else {
            return None;
        };
        Some(HeldUp {
            part: s.part,
            ground: s.ground,
            by,
            node: s.checked.1,
            walks: s.paths().collect(),
        })
    }

    pub(crate) fn resume_return(&mut self, activity: Id) -> Vec<Walk> {
        self.returning
            .get_mut(&activity)
            .and_then(|(s, ..)| {
                s.paused_by = None;
                s.paused.take()
            })
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    /// Keep the load, hold transitions and scheduled return of the second
    /// carrier on one sample until the controller can move both again.
    fn keep_returns(&mut self, now: Micros) {
        for (s, end, _, start) in self.returning.values_mut() {
            // A blocked step delays both clocks. Shifting only the end of a straight
            // return changes its interpolation fraction and the load creeps ahead.
            // #9142: why it is held is kept for every way back and way out, with who stands there: that one is sent
            // clear ([`Assembly::held_up`]) and the crew is told.
            let blocked = if s.paused.is_some() {
                Some(Stated {
                    refusal: refusal(
                        "part.way-back-held",
                        "a carrier cannot walk back beside the part. Clear the path or restore the footing",
                    ),
                    tested: s.paused_by.map(Tested::Body),
                })
            } else {
                s.blocked.clone()
            };
            let since = s.refused_return.as_ref().map_or(now, |r| r.0);
            if s.refused_return.is_none() {
                s.retry_rest = 0;
            }
            s.refused_return = blocked.map(|why| (since, why));
            let delay = if let Some((last, _)) = &mut s.paused {
                std::mem::replace(last, now)
            } else if s.blocked.take().is_some() {
                s.checked.0
            } else {
                continue;
            };
            let dt = now.saturating_sub(delay).max(0);
            *end = end.saturating_add(dt);
            *start = start.saturating_add(dt);
            s.checked.0 = now;
        }
    }

    /// The two paths of each fed pass. Until the aside has started back, it
    /// can still be walking out. Include that destination until it turns.
    pub(crate) fn wide_passes(&self, back: bool) -> Vec<(Id, Id, [Walk; 2])> {
        let pair = |id: Id, s: &Setting| {
            let [aside] = s.asides.as_slice() else {
                return None;
            };
            let [along] = s.walks.as_slice() else {
                return None;
            };
            let towards = |mut w: Walk, reverse| {
                if reverse {
                    std::mem::swap(&mut w.from, &mut w.to);
                }
                w
            };
            Some((
                id,
                s.ground,
                [
                    towards(*along, back),
                    towards(aside.walk, aside.back || (back && !aside.out)),
                ],
            ))
        };
        if back {
            self.returning
                .iter()
                .filter_map(|(&id, (s, ..))| pair(id, s))
                .collect()
        } else {
            self.setting
                .iter()
                .filter_map(|(&id, s)| pair(id, s))
                .collect()
        }
    }

    /// A mid-slide reversal can change the speed. Keep the exact track for
    /// cancellation if a body walks into its path on the way back.
    pub(crate) fn wide_return(&mut self, activity: Id, w: &Walk) -> bool {
        let Some((s, ..)) = self.returning.get_mut(&activity) else {
            return false;
        };
        if s.asides.len() != 1 || s.walks.len() != 1 {
            return false;
        }
        if s.walks[0].body == w.body {
            s.walks[0].speed = w.speed;
        }
        true
    }

    /// The walks beside fed parts whose slide starts by `now`, each once: the caller's to start, on the ground given.
    pub fn slides(&mut self, now: Micros) -> Vec<(Id, Vec<Walk>)> {
        self.setting
            .values_mut()
            .filter(|s| !s.walked && s.via.is_some_and(|(_, t)| t <= now))
            .map(|s| {
                s.walked = true;
                (s.ground, s.walks.clone())
            })
            .collect()
    }

    /// The steps off a fed part's line due by `now` ([`STEP_ASIDE`]), each once, by crew, on the ground given, and
    /// whether it is a step back: on the way in,
    /// from where a carrier let go; on a way back, onto the line again from wherever its body is, set off as the way
    /// back passes the time it was there and paced to be back by the time it stepped off. The caller's to start (a
    /// step back takes the place of a step still under way).
    pub fn asides(&mut self, now: Micros) -> Vec<(Id, Id, Walk, bool)> {
        let mut out = Vec::new();
        for (a, s) in self.setting.iter_mut() {
            for w in steps_out(&mut s.asides, now) {
                out.push((*a, s.ground, w, false));
            }
        }
        for (a, (s, end, _, _)) in self.returning.iter_mut() {
            if s.via.is_none() {
                continue;
            }
            // The way back replays the way in: at `now` it is where the way in was at `replay`.
            let replay = s.t0 + (*end - now).max(0);
            for w in steps_back(&mut s.asides, replay) {
                out.push((*a, s.ground, w, true));
            }
        }
        out
    }

    /// Whether crew `activity`'s part is being fed in, or is on its way back from a feed.
    pub fn feeding(&self, activity: Id) -> bool {
        let fed = |s: &Setting| s.via.is_some();
        self.setting.get(&activity).is_some_and(fed)
            || self.committing.get(&activity).is_some_and(fed)
            || self.returning.get(&activity).is_some_and(|r| fed(&r.0))
    }

    /// How long from `now` crew `activity`'s fed part, on its way back, is still on its slide: its walkers walk back
    /// in that time. None for a part not fed, or not on its way back.
    pub fn slide_back(&self, activity: Id, now: Micros) -> Option<Micros> {
        let (s, end, _, _) = self.returning.get(&activity)?;
        let (_, tm) = s.via?;
        // The way back replays the way in: at `now` it is where the way in was at `s.t0 + (end - now)`.
        let replay = s.t0 + (end - now);
        Some(match s.lowers {
            true => (replay.min(tm) - s.t0).max(0),
            false => (replay - tm).max(0),
        })
    }

    /// Whether crew `activity`'s part, on its way back, is still to be raised out of the height it was lowered to
    /// before it slides: those who walked beside it stand by it until then ([`Assembly::slides_back`]).
    pub(crate) fn raised_first(&self, activity: Id) -> bool {
        self.returning.get(&activity).is_some_and(|r| !r.0.walked)
    }

    /// The walks back beside parts lowered after their slide whose slide back starts by `now`, each once: the
    /// caller's to start, by crew, on the ground given.
    pub(crate) fn slides_back(&mut self, now: Micros) -> Vec<(Id, Id, Vec<Walk>)> {
        self.returning
            .iter_mut()
            .filter(|(_, (s, end, ..))| {
                !s.walked && s.via.is_none_or(|(_, tm)| s.t0 + (*end - now) <= tm)
            })
            .map(|(a, (s, ..))| {
                s.walked = true;
                (*a, s.ground, s.walks.clone())
            })
            .collect()
    }

    /// A straight put interrupted short of its seat has less walk left
    /// than planned. Use the time left on that same return (#9398).
    pub(crate) fn straight_back(&self, activity: Id, now: Micros) -> Option<Micros> {
        let (s, end, from, _) = self.returning.get(&activity)?;
        (s.explicit && s.via.is_none() && *from != s.end && now < *end).then_some(*end - now)
    }

    /// #9131: the members apart from crew `activity` who take hold on its part's way in, each with the grip it takes
    /// (the node's frame, µm).
    pub fn taking(&self, activity: Id) -> Vec<(Id, Vec3)> {
        self.setting
            .get(&activity)
            .map(|s| s.taken.iter().map(|t| (t.0, t.1)).collect())
            .unwrap_or_default()
    }

    /// #9274: the members apart from crew `activity` who hold its part on its way in at `now` or are due to later.
    pub fn due_to_hold(&self, activity: Id, now: Micros) -> Vec<Id> {
        let still = |t: &&(Id, Vec3, Micros, Option<Micros>)| t.3.is_none_or(|until| now < until);
        self.setting
            .get(&activity)
            .map(|s| s.taken.iter().filter(still).map(|t| t.0).collect())
            .unwrap_or_default()
    }

    /// #9274: crew `activity`'s part goes on its way in from `now` without `gone`, apart from its crew `carriers`, who
    /// holds it no more: the way is judged again without it ([`crate::held_way::without`]; `bears`: whether the part,
    /// its node there, rests on a fixed part). Where it holds, `gone` is off the way. Else refused `part.unheld`, saying
    /// where the part would be held by too few, and the way is as it was.
    pub fn goes_on_without(
        &mut self,
        activity: Id,
        gone: Id,
        carriers: &[Id],
        now: Micros,
        bears: &dyn Fn((Vec3, Quat)) -> bool,
    ) -> R<()> {
        let Some(s) = self.setting.get_mut(&activity) else {
            return Ok(());
        };
        let holds = s.dues(carriers);
        let borne = |t: Micros| bears(s.on(t));
        crate::held_way::without(&holds, gone, carriers.len(), s.ticks_from(now), &borne).map_err(
            |(t, n)| {
                let at = s.on(t).0;
                refusal(
                    crate::held_way::UNHELD,
                    format!(
                        "{} holds the part no more; without it, with the part at ({}, {}, {}) mm, {n} of the {} it needs \
                         would hold it",
                        show(gone),
                        at.x / 1000,
                        at.y / 1000,
                        at.z / 1000,
                        carriers.len()
                    ),
                )
            },
        )?;
        s.drop_hold(gone);
        Ok(())
    }

    /// #9142: whether `body`, apart from crew `activity`, holds its part on its way in at `now` and has to go on holding
    /// it: without it too few would hold the part somewhere on the rest of the way, and somewhere on the way back too.
    /// The crew is `carriers`, and only `members` hold (one may have left since the last tick); `bears` as for
    /// [`Assembly::goes_on_without`].
    pub fn has_to_hold(
        &self,
        activity: Id,
        body: Id,
        (carriers, members): (&[Id], &[Id]),
        now: Micros,
        bears: &dyn Fn((Vec3, Quat)) -> bool,
    ) -> bool {
        let Some(s) = self.setting.get(&activity) else {
            return false;
        };
        if !s.takes(now).contains(&body) {
            return false;
        }
        let mut holds = s.dues(carriers);
        holds.retain(|h| members.contains(&h.body));
        let borne = |t: Micros| bears(s.on(t));
        let fails = |times: Vec<Micros>| {
            crate::held_way::without(&holds, body, carriers.len(), times, &borne).is_err()
        };
        let tick = sim::activity::carry::HOIST_TICK;
        let back = (0..).map(|k| now - k * tick).take_while(|t| *t >= s.t0);
        fails(back.collect()) && fails(s.ticks_from(now).collect())
    }

    /// #9142: whether crew `activity`'s part is on its way back from a way in on which members apart took hold.
    pub(crate) fn handed_back(&self, activity: Id) -> bool {
        self.returning.get(&activity).is_some_and(|r| r.0.handed())
    }

    /// #9142: the part of crew `activity` on its way back, or out of its place, and where the crew's node is now.
    pub(crate) fn on_way_back(&self, activity: Id) -> Option<(Id, (Vec3, Quat))> {
        let (s, ..) = self.returning.get(&activity)?;
        Some((s.part, s.checked.1))
    }

    /// #9142: ends crew `activity`'s way back where its part is now, its node handed over there, at rest: what the
    /// caller does with the part is its own. None when it is on no way back, or that could not be written.
    pub(crate) fn end_return(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        now: Micros,
    ) -> Option<(Setting, Vec<Effect>)> {
        let (s, ..) = self.returning.get(&activity)?;
        let (ground, here) = (s.ground, s.checked.1);
        let owners = (Owner::Mover, Owner::Mover);
        match self.hand_off(tree, now, activity, ground, owners, here, Vec3::ZERO) {
            Ok(effects) => {
                let (s, ..) = self.returning.remove(&activity)?;
                self.ended(activity);
                Some((s, effects))
            }
            Err(r) => {
                eprintln!("worldd: a way back was not ended: {r}");
                self.seating.parts.clear();
                None
            }
        }
    }

    /// Where crew `activity`'s part, on its way in or back, was held as its track started, and the ground and the node
    /// it is set in on.
    pub fn way_from(&self, activity: Id) -> Option<(Vec3, Id, Id)> {
        let back = || self.returning.get(&activity).map(|r| &r.0);
        let s = self.setting.get(&activity).or_else(back)?;
        Some((s.start.0, s.ground, s.target.to.node))
    }

    /// The ground crew `activity`'s part is set in on, on its way in or back or waiting for its commit: the one its
    /// carriers stand on, in whose frame its track runs (#9963).
    pub fn set_in_ground(&self, activity: Id) -> Option<Id> {
        let on = |m: &BTreeMap<Id, Setting>| m.get(&activity).map(|s| s.ground);
        let back = || self.returning.get(&activity).map(|r| r.0.ground);
        on(&self.setting)
            .or_else(|| on(&self.committing))
            .or_else(back)
    }

    /// Crew `activity` sets `part` in on `ground`, for a test of what is read on the way.
    #[cfg(test)]
    pub(crate) fn sets_in_on(&mut self, activity: Id, part: Id, ground: Id) {
        let here = (Vec3::ZERO, Quat::IDENTITY);
        let target = Target {
            to: Frame {
                node: ground,
                slot: None,
            },
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            at: Vec3::ZERO,
            joins: Vec::new(),
            hold: false,
        };
        let by = (activity, activity);
        let way = ((here, 0), (here, 1));
        let s = Setting::new(part, target, by, ground, 0, way.0, way.1, 0, Vec::new());
        self.setting.insert(activity, s);
    }

    /// Crew `activity`'s `part` on its way back over `ground`, stopped at `here` by `why` since `since`, `apart` having
    /// taken hold of it on its way in: for a test of how such a way ends.
    #[cfg(test)]
    pub(crate) fn stopped_on_its_way_back(
        &mut self,
        (activity, part, ground): (Id, Id, Id),
        apart: Option<Id>,
        here: (Vec3, Quat),
        (since, why): (Micros, Stated),
    ) {
        let target = Target {
            to: Frame {
                node: ground,
                slot: None,
            },
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            at: Vec3::ZERO,
            joins: Vec::new(),
            hold: false,
        };
        let (by, way) = ((activity, activity), (here, since));
        let s = Setting {
            explicit: true,
            refused_return: Some((since, why)),
            taken: (apart.iter())
                .map(|b| (*b, Vec3::ZERO, since, None))
                .collect(),
            ..Setting::new(part, target, by, ground, 0, way, way, 0, Vec::new())
        };
        self.returning.insert(activity, (s, since, here, since));
    }

    /// Where each crew's node is on its set-in track or its way back at `now` (#5067 item 3).
    pub fn tracks(&self, now: Micros) -> Vec<OnTrack<'_>> {
        let on = |from, to, times| between(from, to, times, now).unwrap_or(to);
        let going = self.setting.iter().map(|(a, s)| OnTrack {
            activity: *a,
            node: s.on(now),
            until: s.due,
            back: false,
            holding: &s.holding,
            by: s.by,
            let_go: s.let_go(now),
            taken: s.takes(now),
        });
        let back = self
            .returning
            .iter()
            .map(|(a, (s, end, from, t0))| OnTrack {
                activity: *a,
                // A fed part goes back the way it came, at the pace it came.
                node: match s.via {
                    Some(_) => s.on(s.t0 + (*end - now).max(0)),
                    None => on(*from, s.start, (*t0, *end)),
                },
                until: *end,
                back: true,
                holding: &s.holding,
                by: s.by,
                let_go: match s.via {
                    Some(_) => s.let_go(s.t0 + (*end - now).max(0)),
                    None => Vec::new(),
                },
                taken: match s.via {
                    Some(_) => s.takes(s.t0 + (*end - now).max(0)),
                    None => Vec::new(),
                },
            });
        going.chain(back).collect()
    }

    /// One tick `now` of every crew's set-in track and way back (#5067 item 3): one motion sample of each crew's node
    /// where its track has it, written on `tree`, by the put's intent and Soul. A track's last sample is written at its
    /// end ([`Assembly::due`], [`Assembly::returned`]).
    pub fn step(&mut self, tree: &mut Tree, now: Micros) -> Vec<((Id, Id), Vec<Effect>)> {
        self.keep_returns(now);
        #[allow(clippy::type_complexity)]
        let on: Vec<(Id, (Id, Id), Id, (Vec3, Quat))> = self
            .tracks(now)
            .into_iter()
            .filter(|t| now < t.until)
            .filter_map(|t| {
                let s = self
                    .setting
                    .get(&t.activity)
                    .or_else(|| self.returning.get(&t.activity).map(|r| &r.0))?;
                Some((t.activity, s.by, s.ground, t.node))
            })
            .collect();
        let mut out = Vec::new();
        for (activity, by, ground, node) in on {
            match self.hand_off(
                tree,
                now,
                activity,
                ground,
                (Owner::Mover, Owner::Mover),
                node,
                Vec3::ZERO,
            ) {
                Ok(e) => out.push((by, e)),
                Err(r) => eprintln!("worldd: a set-in's sample was not written: {r}"),
            }
        }
        out
    }

    /// Claim only the track this request actually started. An already-satisfied put owns no track.
    pub(crate) fn explicit_put(&mut self, activity: Id, intent: Id) -> Option<Micros> {
        let s = self
            .setting
            .get_mut(&activity)
            .filter(|s| s.by.0 == intent)?;
        s.explicit = true;
        Some(s.due)
    }

    pub(crate) fn current_put(&self, r: &Ready) -> bool {
        self.committing
            .get(&r.activity)
            .is_some_and(|s| s.explicit && Some(s.by) == r.by)
    }

    /// A stopped request keeps the part held, just as a refusal at the end of the track does.
    pub(crate) fn stop_put(&mut self, intent: Id) -> Option<Id> {
        for active in [&mut self.setting, &mut self.committing] {
            if let Some((&activity, _)) =
                active.iter().find(|(_, s)| s.explicit && s.by.0 == intent)
            {
                let s = active.remove(&activity)?;
                self.stopped.push((activity, s));
                return Some(activity);
            }
        }
        None
    }

    /// When crew `activity`'s set-in track began and ended, while its seating waits for its commit (#5067).
    pub fn set_in_times(&self, activity: Id) -> Option<(Id, Micros, Micros)> {
        self.committing
            .get(&activity)
            .map(|s| (s.part, s.t0, s.due))
    }

    /// Stops crew `activity`'s set-in by `why` (#5067 item 3: a carrier out of reach of its grip): refused to the put's
    /// intent and stopped as a seating refused at its track's end is ([`Assembly::stop`]).
    pub fn refuse_set_in(&mut self, activity: Id, why: impl Into<Stated>) {
        if let Some(s) = self.setting.remove(&activity) {
            let why = Self::state(&mut self.stated, activity, why.into());
            self.refused.push((s.by.0, s.by.1, why));
            self.stopped.push((activity, s));
        }
    }

    /// Where crew `activity`'s part is being set in, while it is on its set-in track or waits for its commit (#5373):
    /// the node and the slot its put named.
    pub fn setting_to(&self, activity: Id) -> Option<(Id, Option<u64>)> {
        let s = self
            .setting
            .get(&activity)
            .or_else(|| self.committing.get(&activity))?;
        Some((s.target.to.node, s.target.to.slot))
    }

    /// Whether a crew is setting a part in.
    pub fn setting_in(&self) -> bool {
        !self.setting.is_empty() || !self.returning.is_empty()
    }

    /// An interrupted fit can wait indefinitely for a safe path back.
    pub(crate) fn returning(&self, activity: Id) -> bool {
        self.returning.contains_key(&activity)
    }

    /// Whether crew `activity`'s part is on its way in or back, or its seating waits for its commit: then the crew is
    /// not left and does not put again.
    pub fn busy(&self, activity: Id) -> bool {
        self.setting.contains_key(&activity)
            || self.committing.contains_key(&activity)
            || self.returning.contains_key(&activity)
    }

    /// The seatings whose track has ended by `now`, written on `tree`: each waits in [`Assembly::ready`], or is refused
    /// into [`Assembly::refused`], the part left in its crew's slot. A body where the part goes is judged by its
    /// `room` (its size class's: #7566; to its own head: #8145), as the put judged it.
    pub fn due(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &mut Minter,
        now: Micros,
        room: &dyn Fn(Id) -> Room,
    ) {
        let ended: Vec<Id> = self
            .setting
            .iter()
            .filter(|(_, s)| s.due <= now)
            .map(|(a, _)| *a)
            .collect();
        for activity in ended {
            let Some(s) = self.setting.remove(&activity) else {
                continue;
            };
            // The node's last sample at its track's end, the part exactly where it is seated, whatever its seating's
            // fate: no track runs on past it.
            match self.hand_off(
                tree,
                s.due,
                activity,
                s.ground,
                (Owner::Mover, Owner::Mover),
                s.end,
                Vec3::ZERO,
            ) {
                Ok(effects) => self.moved.push((s.by, effects)),
                Err(r) => eprintln!("worldd: a set-in track was not ended: {r}"),
            }
            // Checked again as the world is now: another crew may have filled the slot, or a Soul stepped in.
            let done = self.aim(tree, activity, s.ground).and_then(|()| {
                self.seating
                    .check_by(
                        tree,
                        acts,
                        &mut mint.clone(),
                        activity,
                        s.part,
                        &s.target,
                        (s.feet, s.reach_at_end()),
                        &[],
                        room,
                    )
                    .map_err(|r| {
                        let at = (activity, s.part);
                        let stated = self.place_refused(tree, at, &s.target, room, &[], r);
                        Self::state(&mut self.stated, activity, stated)
                    })?;
                self.seating
                    .put(tree, acts, mint, s.due, activity, s.part, &s.target)
            });
            match done {
                Ok(()) => {
                    self.drain(
                        tree,
                        s.due,
                        s.by,
                        activity,
                        if s.explicit {
                            Step::ExplicitPut
                        } else {
                            Step::Seated
                        },
                        Some(s.target.to.node),
                    );
                    self.committing.insert(activity, s);
                }
                Err(r) => {
                    self.seating.parts.clear();
                    self.refused.push((s.by.0, s.by.1, r));
                    self.stopped.push((activity, s));
                }
            }
        }
    }

    /// A take's or a seating's commit was written (`written`) or refused: a refused take's crew holds nothing; a
    /// seated part leaves its crew; a refused seating is stopped ([`Assembly::stop`]).
    pub fn written(&mut self, activity: Id, step: Step, written: bool) {
        match (step, written) {
            (Step::Taken, false) => {
                self.approaches.remove(&activity);
                self.held.remove(&activity);
            }
            (Step::Seated | Step::ExplicitPut, true) => {
                self.committing.remove(&activity);
                self.approaches.remove(&activity);
                self.held.remove(&activity);
            }
            (Step::Seated | Step::ExplicitPut, false) => {
                if let Some(s) = self.committing.remove(&activity) {
                    self.stopped.push((activity, s));
                }
            }
            (Step::Taken, true)
            | (Step::Laid, _)
            | (Step::Retired, _)
            | (Step::LetDown, _)
            | (Step::Forced, _)
            | (Step::GenericLift, _)
            | (Step::GenericLanding, _)
            | (Step::Probe, _)
            | (Step::Together, _) => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hand_off(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        ground: Id,
        (from, to): (Owner, Owner),
        (position, orientation): (Vec3, Quat),
        linear: Vec3,
    ) -> R<Vec<Effect>> {
        self.aim(tree, activity, ground)?;
        let support = match to {
            Owner::Mover => Support::Surface {
                surface: ground,
                height: 0,
            },
            _ => Support::Track,
        };
        let mut pose = Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position,
            orientation,
            support,
        };
        let mut linear = linear;
        // #8784: a crew's node lives on the open ground; a carry on a floor works in the floor's frame, and its node's
        // samples are said in its parent's ([`sim::activity::carry::onto`]).
        if let Some((parent, x)) = sim::activity::carry::node_frame(tree, activity, ground) {
            pose = sim::activity::carry::onto(&x, parent, pose)?;
            linear = x
                .rot
                .rotate(linear)
                .map_err(|e| refusal("carry-pose", format!("{e:?}")))?;
        }
        let change = replica::effects::Change::Motion(HandOff {
            node: activity,
            at: now,
            from,
            to,
            pose,
            linear,
            angular: Vec3::ZERO,
        });
        let body = replica::effects::Body::Changes(vec![replica::effects::ChangeRec {
            change,
            rest: replica::effects::Rest::new(),
        }]);
        let audience = self.seating.audience;
        self.seating
            .write(tree, now, vec![(activity, audience, body)])?;
        Ok(self.seating.parts.drain(..).flatten().collect())
    }

    /// Stops crew `activity`'s refused seating `s` at `now`, writing on `tree`: its node, where its set-in track has it
    /// now, handed to a straight track back to where the set-in started, the part still in its slot
    /// ([`Assembly::returned`] hands it back to the carry there). Never a jump.
    pub fn stop(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        s: Setting,
    ) -> R<Vec<Effect>> {
        // From where its track has it now, back to where it started, a sample a tick (#5067: blended as the set-in is).
        let mut s = s;
        let (at, here) = s.checked;
        s.checked.0 = now;
        s.blocked = None;
        let span = match s.via {
            // A fed part goes back the way it came, at the pace it came.
            Some(_) => (at.min(s.due) - s.t0).max(0),
            None => set_in_time(dist(here.0, s.start.0)),
        };
        // One stopped on its way down is raised again before anybody walks back beside it.
        s.walked = !(s.lowers && s.via.is_some_and(|(_, tm)| at.min(s.due) > tm));
        let effects = self.hand_off(
            tree,
            now,
            activity,
            s.ground,
            (Owner::Mover, Owner::Mover),
            here,
            Vec3::ZERO,
        )?;
        self.returning.insert(activity, (s, now + span, here, now));
        Ok(effects)
    }

    /// A part's way out of its place (#8511): crew `activity` has just taken `w.part` where it was seated, its node at
    /// `w.place`, and `w.legs` is the planned track from there into its carriers' hands (`sim::assembly::out`: two or
    /// three legs, the last pose their hands'). It runs on the track a refused set-in goes back on ([`Assembly::stop`]):
    /// the same samples, body checks, holds and hand-back to the crew's carry ([`Assembly::returned`]), so a part leaves
    /// its place exactly as one that was never seated comes back from it. Each leg takes a set-in's time.
    pub(crate) fn withdraw(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        w: Withdrawal,
    ) -> R<Vec<Effect>> {
        // The way in, which the way back replays: from the hands through the turns to the place.
        let Some((&hands, turns)) = w.legs.split_last() else {
            return Err(refusal("part-pose", "a way out with no legs"));
        };
        if let Some(f) = &w.fed {
            // The feed in, as a put would have set it going at `now` and brought it to its end: stopped there, it
            // goes back the way it came, its walkers beside it, those who let go back at their holds as it comes
            // within their reach.
            let slid = now + f.rise;
            let due = slid + f.slide;
            let walking: Vec<Id> = f.walks.iter().map(|w| w.body).collect();
            let asides = f
                .asides
                .iter()
                .map(|(walk, t)| {
                    let far = i128::from(dist(walk.from, walk.to));
                    let takes = far * 1_000_000 / i128::from(walk.speed.max(1));
                    Aside {
                        walk: *walk,
                        at: slid + t,
                        there: slid + t + Micros::try_from(takes).unwrap_or(Micros::MAX / 4),
                        out: true,
                        back: false,
                    }
                })
                .collect();
            let holding = w.holding.iter().copied();
            let holding = holding.filter(|b| !walking.contains(b)).collect();
            let s = Setting {
                pre: f.before.iter().map(|(p, t)| (*p, now + t)).collect(),
                via: Some((f.via, slid)),
                fed: f.lets.iter().map(|(b, t)| (*b, slid + t)).collect(),
                // #9142: those above who hand it down have it in its place and until its crew does.
                taken: (f.takes.iter())
                    .map(|(b, grip, t, until)| (*b, *grip, slid + t, until.map(|u| slid + u)))
                    .collect(),
                asides,
                walks: f.walks.clone(),
                ..Setting::out(&w, (hands, now), due, holding)
            };
            return self.stop(tree, now, activity, s);
        }
        let mut at = now;
        let mut from = hands;
        let mut stops = Vec::new();
        for turn in turns.iter().rev() {
            at += set_in_time(dist(from.0, turn.0));
            stops.push((*turn, at));
            from = *turn;
        }
        let due = at + set_in_time(dist(from.0, w.place.0));
        let via = stops.pop();
        let holding = w.holding.clone();
        let s = Setting {
            via,
            pre: stops,
            ..Setting::out(&w, (hands, now), due, holding)
        };
        self.stop(tree, now, activity, s)
    }

    /// The crews' nodes back where their set-in started by `now`, written on `tree`: each handed from its return track
    /// to its mover there, with the setting it came back from, so the engine starts its carry again.
    pub fn returned(&mut self, tree: &mut Tree, now: Micros) -> Vec<(Id, Setting, Vec<Effect>)> {
        let due: Vec<Id> = self
            .returning
            .iter()
            .filter(|(_, (_, at, _, _))| *at <= now)
            .map(|(a, _)| *a)
            .collect();
        let mut out = Vec::new();
        for activity in due {
            let Some((s, at, _, _)) = self.returning.remove(&activity) else {
                continue;
            };
            match self.hand_off(
                tree,
                at,
                activity,
                s.ground,
                (Owner::Mover, Owner::Mover),
                s.start,
                Vec3::ZERO,
            ) {
                Ok(effects) => out.push((activity, s, effects)),
                Err(r) => {
                    eprintln!("worldd: a crew's node did not come back: {r}");
                    self.seating.parts.clear();
                }
            }
        }
        out
    }

    /// Whether crew `activity`'s put for `goal`, its part held at `from` by `carriers`, has nothing to do at `now` but
    /// wait: its search goes on, with the crew where it was, and it is another's turn ([`Turns`]). Any other put is
    /// worked on at once.
    pub(crate) fn waits_turn(
        &mut self,
        activity: Id,
        goal: (Id, Option<u64>),
        from: Vec3,
        carriers: &[Carrier],
        now: Micros,
    ) -> bool {
        let mut both = [&self.searches, &self.feeds]
            .into_iter()
            .filter_map(|s| s.get(&activity));
        let going = both.any(|s| {
            (s.checking || s.found.is_none())
                && s.sought.goal == goal
                && unshifted(s.sought.from.0, from)
                && same_carriers(&s.sought.stood, carriers)
        });
        going && !self.turns.take(activity, now)
    }

    /// Whether crew `activity`'s search has no answer yet.
    pub(crate) fn searching(&self, activity: Id) -> bool {
        [&self.searches, &self.feeds]
            .into_iter()
            .filter_map(|s| s.get(&activity))
            .any(|s| s.checking || s.found.is_none())
    }

    /// Crew `activity`'s put came back with the refusal named `name` (none: it goes in).
    pub(crate) fn put_ended(&mut self, activity: Id, name: Option<&str>) {
        if name != Some(SEARCHING) {
            self.turns.answered(activity);
        }
        if name.is_none() {
            self.searches.remove(&activity);
            self.feeds.remove(&activity);
            self.kept.remove(&activity);
        }
    }

    /// Goes on with crew `activity`'s search for `sought` at `now`, when it is its turn, for the tries this tick has
    /// left: its answer once it has one (the first place in order that `try_at` admits, or that there is none), else
    /// none yet. A search under way goes on whatever else changes, so one always ends; ended, it is made again only when
    /// what it read is not as it was.
    fn look(
        searches: &mut BTreeMap<Id, Search>,
        turns: &mut Turns,
        (activity, now): (Id, Micros),
        sought: Sought,
        reads: &dyn Fn() -> Option<Reads>,
        (tries, try_at): (&Tries, &TryAt),
    ) -> Option<Option<Vec3>> {
        // The comparison itself may have to read installed material or a new
        // walking surface. Only the crew whose turn this is pays that cost.
        if tries.current.is_some()
            && let Some(s) = searches.get_mut(&activity).filter(|s| s.found.is_some())
        {
            s.checking = true;
            if !turns.take(activity, now) {
                return None;
            }
        }
        let stood = sought.stood.clone();
        let mut same_pose = true;
        let same = searches.get_mut(&activity).is_some_and(|s| {
            if !s.sought.same(&sought) {
                return false;
            }
            same_pose = s.sought == sought;
            if s.found.is_none() {
                return true;
            }
            match tries.current {
                Some(c) => same_pose && s.evidence.reusable(c),
                None => s.reads == reads(),
            }
        });
        if !same {
            let spots = (tries.spots)(&sought);
            let search = Search {
                sought,
                evidence: search::Evidence::default(),
                checking: false,
                reads: if tries.current.is_none() {
                    reads()
                } else {
                    None
                },
                spots,
                next: 0,
                tried: Tried::default(),
                round: None,
                found: None,
                unfed: false,
            };
            searches.insert(activity, search);
        }
        let s = searches.get_mut(&activity)?;
        // The crew may have walked since, its places by the part the same.
        s.sought.stood = stood;
        let (most, leave) = match same {
            true => (TRIES, tries.leave),
            false => (TRIES_BEGUN, 0),
        };
        if let Some(c) = tries.current {
            if let Some(Some(at)) = s.found {
                // A completed positive is only a hint. Check it again on this turn,
                // including a blocked walk held to explain why nothing else worked.
                if turns.left <= leave {
                    return None;
                }
                let trial = Tried::default();
                let fallback = s.tried.blocked_walk.get() == Some(at);
                if !fallback && s.next == 1 && turns.left - leave < tries.first_cost {
                    return None;
                }
                let n = s.spots.len();
                let k = if fallback {
                    [at.x, at.z]
                } else {
                    s.spots[(s.next - 1) % n]
                };
                // The cursor names the original start, even when its opposite won.
                trial
                    .budget
                    .set((!fallback && s.next == 1).then_some(turns.left - leave));
                let result = try_at(k, !fallback && s.next > n, &trial);
                turns.left = turns.left.saturating_sub(1 + trial.more.get());
                if trial.deferred.get() {
                    s.tried.deferred.set(true);
                    s.found = None;
                    s.next -= 1;
                    return None;
                }
                if result == Some(at) || fallback && trial.blocked_walk.get() == Some(at) {
                    s.checking = false;
                    return s.found;
                }
                s.evidence.invalidate();
                return None;
            }
            s.checking = false;
            c.begin();
        }
        let result = Self::advance(s, turns, activity, now, tries, try_at, most, leave);
        if let Some(c) = tries.current {
            s.evidence.finish(c, !same || same_pose);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn advance(
        s: &mut Search,
        turns: &mut Turns,
        activity: Id,
        now: Micros,
        tries: &Tries,
        try_at: &TryAt,
        most: usize,
        leave: usize,
    ) -> Option<Option<Vec3>> {
        let earlier = s.tried.blocked_walk.get();
        while s.found.is_none() {
            let n = s.spots.len();
            let round = s.next >= n && n > 0 && *s.round.get_or_insert_with(tries.rounds);
            let Some(&p) = s.spots.get(if round { s.next - n } else { s.next }) else {
                // The first blocked walk may have been seen many turns ago.
                // Check that exact position again before offering it. A position
                // found on this turn has already been checked in this world.
                if let Some(at) = earlier
                    && tries.current.is_some()
                {
                    if !turns.take(activity, now) || turns.left <= leave {
                        return None;
                    }
                    let check = Tried::default();
                    let place = try_at([at.x, at.z], false, &check);
                    turns.left = turns.left.saturating_sub(1 + check.more.get());
                    s.found = Some(place.or_else(|| check.blocked_walk.get()));
                } else {
                    s.found = Some(s.tried.blocked_walk.get());
                }
                break;
            };
            if !turns.take(activity, now) {
                return None;
            }
            turns.left = turns.left.min(most);
            if turns.left <= leave || s.next == 0 && turns.left - leave < tries.first_cost {
                return None;
            }
            // An overfull evidence area can force a new straight search every
            // time, leaving the same short turn for the feed forever. Keep the
            // final place of this pass for the next turn in that case. Judge
            // it first, so a straight answer still wins. No extra tries.
            if tries.pair_waiting
                && most == TRIES
                && s.next + 1 == (if round { 2 * n } else { n })
                && turns.left <= 2 * (FEED_JUDGED + 1)
            {
                return None;
            }
            s.tried.more.set(0);
            s.tried
                .budget
                .set((s.next == 0).then_some(turns.left - leave));
            let retried = s.tried.deferred.replace(false);
            let found = try_at(p, round, &s.tried);
            turns.left = turns.left.saturating_sub(1 + s.tried.more.get());
            if s.tried.deferred.get() {
                if !retried {
                    return None;
                }
                s.tried.deferred.set(false);
            }
            s.next += 1;
            s.found = found.map(Some);
        }
        s.found
    }

    /// Whether crew `activity`, whose search goes on, goes to a place to feed its part from instead (#9239): asked of
    /// `place` until it knows (none: not yet), once a search, which ends if there is one.
    fn fed_instead(
        searches: &mut BTreeMap<Id, Search>,
        activity: Id,
        place: &mut dyn FnMut() -> Option<bool>,
    ) -> bool {
        let Some(s) = searches.get_mut(&activity).filter(|s| !s.unfed) else {
            return false;
        };
        let there = place();
        s.unfed = there == Some(false);
        if there != Some(true) {
            return false;
        }
        searches.remove(&activity);
        true
    }

    /// The refusal kept for crew `activity`'s put as `asked`, with what it was tested against and the place it names,
    /// each as it was given: while it stands at `now`, or, with `late`, while the put asked again has no answer yet.
    pub(crate) fn kept_put(
        &mut self,
        activity: Id,
        asked: &Asked,
        now: Micros,
        late: bool,
    ) -> Option<Refusal> {
        let k = self
            .kept
            .get(&activity)
            .filter(|k| k.asked.same(asked) && (late || now < k.until))?;
        if let Some(a) = &k.approach {
            self.approaches.insert(activity, a.clone());
        }
        Some(Self::state(&mut self.stated, activity, k.stated.clone()))
    }

    /// Keeps `refusal` of crew `activity`'s put as `asked`: made again [`ASKED_AGAIN`] later when it searched.
    pub(crate) fn keep_put(&mut self, activity: Id, asked: Asked, refusal: &Refusal, now: Micros) {
        // One that searched nothing costs no search: it is asked again as soon as it is the crew's turn.
        let searched = self.searched == Some(activity);
        let kept = Kept {
            asked,
            until: now.saturating_add(if searched { ASKED_AGAIN } else { 0 }),
            stated: Stated {
                refusal: refusal.clone(),
                tested: self.tested(activity, refusal),
            },
            approach: self.approaches.get(&activity).cloned(),
        };
        self.kept.insert(activity, kept);
    }

    /// Keeps what crew `activity`'s refusal was tested against, with the refusal it belongs to, and gives the
    /// refusal back (#8717).
    fn state(kept: &mut BTreeMap<Id, Stated>, activity: Id, stated: Stated) -> Refusal {
        let refusal = stated.refusal.clone();
        match stated.tested {
            Some(_) => kept.insert(activity, stated),
            None => kept.remove(&activity),
        };
        refusal
    }

    /// What `refusal`, given to crew `activity`, was tested against (#8717): the fact kept with exactly that refusal,
    /// name and words. None for any other: a refusal that came back from another check, or with other words, states
    /// no fact.
    pub fn tested(&self, activity: Id, refusal: &Refusal) -> Option<Tested> {
        Self::stated_with(&self.stated, activity, refusal)
    }

    fn stated_with(kept: &BTreeMap<Id, Stated>, activity: Id, refusal: &Refusal) -> Option<Tested> {
        kept.get(&activity)
            .filter(|s| &s.refusal == refusal)
            .and_then(|s| s.tested)
    }

    /// A crew awaiting its landing still owns the delivery even when no
    /// obstacle can be named. Keep that refusal until its next ask or exit.
    pub(crate) fn keep_stated(&mut self, activity: Id, stated: Stated) -> Refusal {
        let refusal = stated.refusal.clone();
        self.stated.insert(activity, stated);
        refusal
    }

    pub(crate) fn stated_by(&self, activity: Id, reason: &Refusal) -> bool {
        self.stated
            .get(&activity)
            .is_some_and(|s| &s.refusal == reason)
    }

    /// Forgets what crew `activity`'s last refusal was tested against, before its next put is asked (#8717).
    pub(crate) fn unstate(&mut self, activity: Id) {
        self.stated.remove(&activity);
    }

    /// The carrier that has waited longest without coming nearer, and for how long (#9242).
    pub(crate) fn settling(
        &mut self,
        activity: Id,
        gaps: &[(Id, Id, i64, Vec3)],
        nearer: i64,
        now: Micros,
    ) -> Option<(Id, Micros)> {
        let s = self.sent.entry(activity).or_default();
        s.failures
            .retain(|order, _| gaps.iter().any(|g| g.1 == *order));
        s.orders.clear();
        let current: Vec<_> = gaps
            .iter()
            .map(|&(body, order, gap, goal)| {
                s.orders.insert(body, (order, goal));
                (body, gap)
            })
            .collect();
        s.observe(&current, nearer, now)
    }

    pub(crate) fn last_follow(&self, activity: Id, body: Id) -> Option<(Id, i64, Vec3)> {
        let s = self.sent.get(&activity)?;
        let &(order, goal) = s.orders.get(&body)?;
        Some((order, s.gaps.get(&body)?.0, goal))
    }

    /// Record who stood across the remaining step when the observed order failed.
    /// A put may be judged later, after somebody else has come along.
    pub(crate) fn failed_follow(
        &mut self,
        activity: Id,
        failed: impl Fn(Id, Id) -> bool,
        in_way: impl Fn(Id, Vec3) -> Option<(Id, Vec3)>,
    ) {
        let Some(s) = self.sent.get_mut(&activity) else {
            return;
        };
        if s.said.is_some() {
            return;
        }
        for (&body, &(order, goal)) in &s.orders {
            if failed(body, order) {
                s.failures
                    .entry(order)
                    .or_insert_with(|| in_way(body, goal));
            }
        }
    }

    pub(crate) fn say_short(
        &mut self,
        activity: Id,
        mover: Id,
        near: Option<(Id, Vec3)>,
        said: Stated,
    ) {
        if let Some(s) = self.sent.get_mut(&activity) {
            s.said = Some(SettlingWait {
                mover,
                since: s.gaps[&mover].1,
                near,
                statement: said,
            });
        }
    }

    pub(crate) fn short(&self, activity: Id) -> Option<&Stated> {
        Some(&self.sent.get(&activity)?.said.as_ref()?.statement)
    }

    pub(crate) fn settled(&mut self, activity: Id) {
        self.sent.remove(&activity);
    }

    /// A put refused by the very body the crew just waited beside continues that wait, provided
    /// the body has not moved off. An unrelated refusal keeps its own limit (#8717).
    pub(crate) fn after_follow(
        &mut self,
        activity: Id,
        tested: Option<Tested>,
        at: impl Fn(Id) -> Option<Vec3>,
        limit: Micros,
        now: Micros,
    ) -> bool {
        let Some(s) = self.sent.remove(&activity) else {
            return false;
        };
        let Some(Tested::Body(blocker)) = tested else {
            return false;
        };
        let same = |(id, was)| blocker == id && !moved_off(was, at(id));
        // An order can fail before the five-second notice. Only count its wait if
        // the same body stood across its remaining path when that order failed.
        let since = match s.said {
            Some(w) => w.near.filter(|p| same(*p)).map(|_| w.since),
            None => s
                .orders
                .iter()
                .filter_map(|(body, (order, _))| {
                    let seen = (*s.failures.get(order)?)?;
                    same(seen).then_some(s.gaps[body].1)
                })
                .min(),
        };
        let Some(since) = since else { return false };
        let Some(stall) = self.stalls.stalled.get_mut(&activity) else {
            return false;
        };
        stall.since = stall.since.min(since);
        stall.bound = stall.bound.min(limit);
        stall.up(now)
    }

    /// Crew `activity`, carrying its part `distance` µm on the plan from its place, was refused its put at `now` for
    /// `cause` with how long that may last. Whether its time is up (#8717): the cause's own, or a minute over all
    /// causes. The cause's time starts with it and starts again with another cause; both start again when the part is
    /// nearer its place than it has ever been in this crew's hands by more than `nearer`. Another refusal of the same
    /// cause starts neither again, and a pass on which no put is asked does not come here.
    pub(crate) fn stalls(
        &mut self,
        activity: Id,
        now: Micros,
        cause: (Stall, Micros),
        distance: i64,
        nearer: i64,
    ) -> bool {
        self.stalls.refused(activity, now, cause, distance, nearer)
    }

    /// Crew `activity`'s put was let begin at `now` (#8717): once its time is up, that is the last one asked. It ends no
    /// count: one turned back each time is never seated.
    pub(crate) fn let_begin(&mut self, activity: Id, now: Micros) {
        self.settled(activity);
        self.stalls.let_begin(activity, now);
    }

    /// Crew `activity`'s put was let begin and turned back at `now` (#8717), for `why`: on its way in, or as the map
    /// with the part in its place was made. Counted with the puts refused as asked ([`Assembly::stalls`]). `body_at`:
    /// where a body stands now.
    pub(crate) fn turned_back(
        &mut self,
        activity: Id,
        now: Micros,
        why: Refusal,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
    ) {
        let tested = self.tested(activity, &why);
        let stood = match tested {
            Some(Tested::Body(body)) => body_at(body),
            _ => None,
        };
        let why = Stated {
            refusal: why,
            tested,
        };
        self.stalls.turned_back(activity, now, why, stood);
    }

    /// The seating of crew `activity`'s part is refused at its commit for `body`, who stands at `at` and would have had
    /// no way out from there (#11574): the refusal that says so. For one of its own carriers the crew's next put ends
    /// nobody there. What it searched for ends too: that answer may be the same way.
    pub(crate) fn would_shut_in(
        &mut self,
        tree: &Tree,
        activity: Id,
        (body, at): (Id, Option<Vec3>),
        now: Micros,
    ) -> Option<Refusal> {
        let s = self.committing.get(&activity)?;
        let refusal = shuts_in(body, &show(s.part));
        let goal = s.target.to;
        if let (true, Some(at), Some(slot)) = (s.carries(body), at, goal.slot) {
            self.learn_shut_in(tree, activity, (goal.node, slot), (at, now));
        }
        let tested = Some(Tested::Body(body));
        Some(self.keep_stated(activity, Stated { refusal, tested }))
    }

    fn learn_shut_in(
        &mut self,
        tree: &Tree,
        activity: Id,
        (plan, slot): (Id, u64),
        (at, now): (Vec3, Micros),
    ) {
        let held = filled(tree, plan);
        // What no longer counts anywhere goes, so that nothing is kept of a plan that is done.
        self.shut_in
            .retain(|_, k| !shut_since(&k.1, now).is_empty());
        let known = self.shut_in.entry((plan, slot)).or_default();
        if known.0 != held {
            *known = (held, Vec::new());
        }
        known.1.retain(|(p, _)| *p != at);
        known.1.push((at, now));
        if known.1.len() > SHUT_IN_KEPT {
            known.1.remove(0);
        }
        self.searches.remove(&activity);
        self.feeds.remove(&activity);
        self.kept.remove(&activity);
    }

    /// Why crew `activity`'s last put was turned back, and where the body it names stood then, once its time is up: it
    /// is not asked again.
    pub(crate) fn given_up(&self, activity: Id) -> Option<(Stated, Option<Vec3>)> {
        self.stalls.given_up(activity)
    }

    /// Crew `activity`'s set-down was refused, so it still holds its part: a put given up is asked again.
    pub(crate) fn ask_again(&mut self, activity: Id) {
        self.stalls.ask_again(activity);
    }

    /// Crew `activity` is counted no more: its carry is broken off, and that sets the part down.
    pub(crate) fn unstalled(&mut self, activity: Id) {
        self.stalls.stalled.remove(&activity);
    }

    /// Whether crew `activity` holds its part refused its place, and the body that it is refused for, when it is one.
    pub(crate) fn put_refused(&self, activity: Id) -> Option<Option<Id>> {
        let stalled = self.stalls.stalled.get(&activity)?;
        Some(match stalled.cause {
            Stall::PutBody(body) => Some(body),
            _ => None,
        })
    }

    /// A voluntary departure on the timeout tick must see the
    /// same decision as the build, without starting a second count.
    pub(crate) fn lift_due(&self, crew: Id, pickup: Micros, now: Micros) -> bool {
        self.stalls
            .stalled
            .get(&crew)
            .is_some_and(|s| s.refused >= pickup && s.up(now))
    }

    /// Place `slot` of `plan` is passed over (#8717 part 1b): `reason` was its crew's refusal when the world set its
    /// part down, `joins` the build's members then. What the build says of it from now on is returned: it names what
    /// would have it tried again.
    /// `stood`: where the body the reason names stood at that refusal (#8717 part 2), as the body controller has it.
    /// None for one of the build's own members: the world itself walks one with empty hands out of the way
    /// where it can, and nothing sends another anywhere, so its move is not waited for. With no thing it is tried
    /// again [`TRIED_AGAIN_AFTER`] `now` at the latest.
    pub(crate) fn skip(
        &mut self,
        tree: &Tree,
        place: (Id, u64),
        reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        stood: Option<Vec3>,
        now: Micros,
    ) -> Refusal {
        // A thing where the part goes stops every put there until it is moved. #11020: the build itself never is, so what
        // stands in it is looked at again a minute on: from elsewhere, or with others, there may be a way.
        let timed = match reason.tested {
            Some(Tested::AtRest { thing: Some(t), .. }) => t == place.0,
            _ => true,
        };
        let none = (&[][..], Vec::new());
        self.skip_until(tree, place, reason, joins, stood, (now, timed), none)
    }

    /// As [`Assembly::skip`], where all of `watch` lies in the way (#6503), each with where it lay when that was read:
    /// moving any one of them may do, also between then and now, so each is waited for. `named`: those the build says it
    /// waits for, one of them the one `reason` names; with none it is tried again after a minute too. `tried`: the
    /// part that was brought there, where another that would do for the place is among what lies in the way: the place
    /// stays open to that one, for nobody else may be there to take it away ([`Assembly::no_way`]).
    pub(crate) fn skip_lying(
        &mut self,
        tree: &Tree,
        place: (Id, u64),
        reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        (named, watch, tried): (&[Id], Watched, Option<Id>),
        now: Micros,
    ) -> Refusal {
        let when = (now, named.is_empty());
        // Those brought there before for the same count too: each is tried once, not in turns for good.
        let before = self.no_way(place.0, place.1).cloned().unwrap_or_default();
        let mut amid = (self.skipped.get(&place)).map_or_else(Vec::new, |s| s.amid.clone());
        amid.extend(tried.iter().flat_map(|p| watch.iter().map(|w| (*p, w.0))));
        let said = self.skip_until(tree, place, reason, joins, None, when, (named, watch));
        if let Some(part) = tried
            && let Some(s) = self.skipped.get_mut(&place)
        {
            s.no_way = before;
            s.no_way.insert(part);
            s.amid = amid;
        }
        said
    }

    /// A timed pass expires after one minute even if its named obstacle remains. Where that is what is being built, each such
    /// wait that changed nothing is longer than the last ([`minutes_after`], #9242), and another part in it ends it.
    #[allow(clippy::too_many_arguments)]
    fn skip_until(
        &mut self,
        tree: &Tree,
        (plan, slot): (Id, u64),
        mut reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        stood: Option<Vec3>,
        (now, timed): (Micros, bool),
        (named, also): (&[Id], Watched),
    ) -> Refusal {
        reason.tested = as_it_stands(tree, plan, reason.tested);
        let thing = match reason.tested {
            Some(Tested::AtRest { thing: Some(t), .. }) => {
                let read = also.iter().find(|w| w.0 == t);
                Some((t, read.map_or_else(|| rested(tree, t), |w| w.1)))
            }
            _ => None,
        };
        // #8717 part 2: a body in the way is kept with where it stood: the place is tried again once it has moved.
        let stood = match reason.tested {
            Some(Tested::Body(body)) => stood.map(|at| (body, at)),
            _ => None,
        };
        // Moving any one of the things there may do: with one among them that is carried, somebody may carry it off.
        let known = stands_fixed(reason.tested) && !also.iter().any(|w| may_go(tree, plan, w.0));
        let fixed = known && !rides_slot(tree, thing.map(|t| t.0));
        let own = (thing.filter(|t| is_of(tree, t.0, plan))).map(|_| filled(tree, plan));
        let rounds = self.rounds.get(&(plan, slot)).copied().unwrap_or(0);
        let wait = own.map_or(1, |_| minutes_after(rounds));
        let until = match (thing, stood) {
            // Nobody is asked to move a part that is in its place there.
            (Some(_), _) if !timed && own.is_some() && also.is_empty() => {
                "another place is filled or emptied or a member joins".to_owned()
            }
            // The assembly itself is not waited for to be moved: it is what is being built.
            (Some((t, _)), _) if timed && t != plan => format!(
                "{} is moved, a minute has passed or a member joins",
                show(t)
            ),
            (Some(_), _) if !timed && named.len() > 1 => {
                let all: Vec<_> = named.iter().map(|t| show(*t)).collect();
                format!("one of {} is moved or a member joins", all.join(", "))
            }
            // (what lies in the way says itself who can do what about it)
            (Some((t, _)), _) if !timed && fixed && also.is_empty() => {
                format!("{} is moved ({CREATOR_CAN}) or a member joins", show(t))
            }
            (Some((t, _)), _) if !timed => format!("{} is moved or a member joins", show(t)),
            (None, Some((body, _))) => format!(
                "{} has moved, a minute has passed or a member joins",
                show(body)
            ),
            _ if wait > 1 => format!("{wait} minutes have passed or a member joins"),
            _ => "a minute has passed or a member joins".to_owned(),
        };
        // A minute says that the place is worth another try, whether or not a body named has moved (#9185): it may
        // sleep where it stands.
        let again = timed.then(|| now + wait * TRIED_AGAIN_AFTER);
        let stands = (!timed && known).then(|| {
            let all = also.iter().map(|w| w.0).chain(thing.map(|t| t.0));
            let all: std::collections::BTreeSet<Id> = all.collect();
            Stands::new(tree, all, rounds, now)
        });
        let said = Stated {
            refusal: Refusal {
                name: reason.refusal.name,
                detail: format!(
                    "place {slot} is passed over until {until}: {}",
                    reason.refusal.detail
                ),
            },
            tested: reason.tested,
        };
        let refusal = said.refusal.clone();
        self.skipped.insert(
            (plan, slot),
            Skipped {
                floor: None,
                said,
                thing,
                also,
                joins,
                stood,
                again,
                filled: None,
                about: None,
                lifted: false,
                stepped: false,
                no_way: std::collections::BTreeSet::new(),
                amid: Vec::new(),
                stays: false,
                alone: false,
                had: std::collections::BTreeSet::new(),
                stands,
                own,
            },
        );
        refusal
    }

    /// Place `slot` of `plan` is passed over as [`Assembly::skip`] does it, its crew having no way there with its part
    /// (#6034), `reason` saying why. It is tried again once the thing named is moved, the body named (one that stands
    /// holding something, at `stood`) has moved, something else `about` its way has, another place of the plan is filled
    /// or emptied, or a member has joined; not for the time that has passed, so nobody lifts the part again for a way that
    /// is as closed as it was. A reason tested against nothing (ways were found, and walks of them held up) is no proof
    /// that the way is closed: its place is tried again a minute on too. So is one that other places wait for (#9142):
    /// no other is filled meanwhile, and the build would stand for good; and one that is passed over because its crew got
    /// no further, whatever it was ([`About::timed`]). With nothing changed since, each such wait is longer than the last
    /// ([`minutes_after`]). #9242: none of these goes by the time where all that is in the way is known and nobody can carry
    /// it: that is looked at ([`Stands`]), and no part is lifted against it again. It is known too where nothing is named,
    /// but the search tried all there is to try and nothing about the way can move ([`About::stands_fixed`]).
    pub(crate) fn skip_no_way(
        &mut self,
        tree: &Tree,
        (plan, slot): (Id, u64),
        mut reason: Stated,
        joins: std::collections::BTreeSet<Id>,
        stood: Option<Vec3>,
        about: About,
    ) -> Refusal {
        reason.tested = as_it_stands(tree, plan, reason.tested);
        let (thing, stood) = match reason.tested {
            Some(Tested::AtRest { thing, .. }) => (thing.map(|t| (t, rested(tree, t))), None),
            Some(Tested::Body(body)) => (None, stood.map(|at| (body, at))),
            Some(Tested::Members { .. }) | None => (None, None),
        };
        // A place that waits for more members (`Tested::Members`, #10180) is refused as it is chosen and is not passed
        // over, so it is not met here; if one were, a join would have it tried again.
        // What is being built may be passed from elsewhere, or with others (#11020).
        let named = stands_fixed(reason.tested) && thing.is_none_or(|t| t.0 != plan);
        let unnamed = Tested::AtRest {
            thing: None,
            loose: false,
        };
        // (a search that was cut short says `carry-unproven`)
        let all_tried =
            reason.tested == Some(unnamed) && reason.refusal.name == "carry-load-blocked";
        let fixed = named || (all_tried && about.stands_fixed(tree));
        let timed = !fixed && (reason.tested.is_none() || about.awaited || about.timed);
        let wait = minutes_after(self.rounds.get(&(plan, slot)).copied().unwrap_or(0));
        let again = timed.then_some(about.since + wait * TRIED_AGAIN_AFTER);
        let mut until = match (thing, stood) {
            // Nobody is asked to move what is being built, or a part that is in its place there.
            (Some((t, _)), _) if is_of(tree, t, plan) => String::new(),
            (Some((t, _)), _) if fixed && !rides_slot(tree, Some(t)) => {
                format!("{} is moved ({CREATOR_CAN}), ", show(t))
            }
            (Some((t, _)), _) => format!("{} is moved, ", show(t)),
            (None, Some((body, _))) => format!("{} has moved, ", show(body)),
            (None, None) => String::new(),
        };
        if timed && wait == 1 {
            until.push_str("a minute has passed, ");
        } else if timed {
            until.push_str(&format!("{wait} minutes have passed, "));
        }
        let others = match about.awaited {
            true => "; other places wait for it",
            false => "",
        };
        let stands = fixed.then(|| {
            let all = about.things.keys().copied().chain(thing.map(|t| t.0));
            let all: std::collections::BTreeSet<Id> = all.collect();
            let rounds = self.rounds.get(&(plan, slot)).copied().unwrap_or(0);
            Stands::new(tree, all, rounds, about.since)
        });
        let refusal = Refusal {
            name: reason.refusal.name,
            detail: format!(
                "place {slot} is passed over until {until}something about its way has moved, another place is filled or emptied, or a member joins{others}: {}",
                reason.refusal.detail
            ),
        };
        let said = Stated {
            refusal: refusal.clone(),
            tested: reason.tested,
        };
        let skipped = Skipped {
            floor: None,
            said,
            thing,
            also: Vec::new(),
            joins,
            stood,
            again,
            filled: Some(filled(tree, plan)),
            no_way: (self.no_way(plan, slot).into_iter().flatten())
                .chain(&about.ours)
                .copied()
                .collect(),
            amid: Vec::new(),
            about: Some(about),
            lifted: false,
            stepped: false,
            stays: false,
            alone: false,
            had: std::collections::BTreeSet::new(),
            stands,
            own: None,
        };
        self.skipped.insert((plan, slot), skipped);
        refusal
    }

    /// #9202. Count the world's set-down on the way by empty place, across crews. Other stock or a
    /// different approach may work, so try again in a minute even if the obstruction stays put. Not if
    /// nobody can carry that (#9242): then its next lift waits for a change of it, as everywhere else.
    pub(crate) fn fell_short(
        &mut self,
        tree: &Tree,
        place: (Id, u64),
        (why, met): (&'static str, Option<Id>),
        joins: std::collections::BTreeSet<Id>,
        now: Micros,
    ) -> Option<Stated> {
        let times = self.set_downs.entry(place).or_default();
        *times = times.saturating_add(1);
        if *times < 2 {
            return None;
        }
        let words = met.map_or_else(String::new, |t| format!(": it met {}", show(t)));
        let detail =
            format!("a part was lifted for it {times} times and set down on the way{words}");
        let boxes = met.and_then(|t| {
            sim::ground::scene::solids_under(tree, tree.handle(t)?, tree.root()).ok()
        });
        let boxes = boxes.unwrap_or_default();
        let loose = boxes.iter().any(|s| s.loose);
        let reason = Stated {
            refusal: refusal(why, detail),
            tested: met.map(|t| Tested::AtRest {
                thing: Some(t),
                loose,
            }),
        };
        // What is being built may be passed from elsewhere, or with others (#11020).
        let known = !boxes.is_empty() && stands_fixed(as_it_stands(tree, place.0, reason.tested));
        let timed = !known || met == Some(place.0);
        let none = (&[][..], Vec::new());
        self.skip_until(tree, place, reason, joins, None, (now, timed), none);
        self.skipped(place.0, place.1).cloned()
    }

    /// `place`, just passed over for a time ([`Assembly::skip`]), is for `minutes` of them (#9142): what the build says
    /// then. None where it is one minute, or no time is waited for, or that is counted otherwise.
    pub(crate) fn passed_for(
        &mut self,
        place: (Id, u64),
        minutes: i64,
        now: Micros,
    ) -> Option<Refusal> {
        let s = (self.skipped.get_mut(&place)).filter(|s| minutes > 1 && s.filled.is_none())?;
        let (again, later) = (s.again.as_mut()?, now + minutes * TRIED_AGAIN_AFTER);
        if *again >= later {
            return None;
        }
        *again = later;
        s.says_minutes(minutes);
        Some(s.said.refusal.clone())
    }

    /// #11082: `body` said that it stays where it stands. Each place of `plan` that is passed over for it is still tried
    /// again on the clock, for there may be another way in, but with nothing changed since each such wait is longer than the
    /// last ([`minutes_after`]): nobody lifts the same part every minute for as long as somebody stands there.
    pub(crate) fn passed_for_one_who_stays(&mut self, plan: Id, body: Id) {
        let rounds = &self.rounds;
        let of = self.skipped.range_mut((plan, 0)..=(plan, u64::MAX));
        for (place, s) in of.filter(|(_, s)| !s.stays && s.stood.is_some_and(|(b, _)| b == body)) {
            s.stays = true;
            let minutes = minutes_after(rounds.get(place).copied().unwrap_or(0));
            if let Some(at) = s
                .again
                .as_mut()
                .filter(|_| minutes > 1 && s.filled.is_none())
            {
                *at += (minutes - 1) * TRIED_AGAIN_AFTER;
                s.says_minutes(minutes);
            }
        }
    }

    /// #9242: whether a place of `plan` is passed over with no time after which it is tried again, and none is for want of
    /// anything else to go on with. One that only something nobody can carry is in the way of has none ([`Stands`]).
    pub(crate) fn has_untimed(&self, plan: Id) -> bool {
        let mut of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        of.clone().all(|(_, s)| !s.alone)
            && of.any(|(_, s)| s.again.is_none() && s.stands.is_none())
    }

    /// #9242: a build of `plan` has nothing to go on with but `open` places. Where it passes some of them over until
    /// something changes and none of those is on this clock yet, one is from `now` on, the one that was so the fewest
    /// times: a minute on, and each time that changed nothing longer ([`minutes_after`]). Nobody else may ever be there to
    /// move what is waited for. Not one that only something nobody can carry is in the way of: the same part would be
    /// lifted against the same wall every few minutes. What that place says then.
    pub(crate) fn goes_by_time(
        &mut self,
        plan: Id,
        open: &std::collections::BTreeSet<u64>,
        now: Micros,
    ) -> Option<Refusal> {
        let of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        // One that is timed for a reason of its own, somebody who stands there, says nothing of the others.
        if of.clone().any(|(_, s)| s.alone) {
            return None;
        }
        let untimed = |s: &Skipped| s.again.is_none() && s.stands.is_none();
        let of = of.filter(|((_, slot), s)| open.contains(slot) && untimed(s));
        let round = |place: &(Id, u64)| self.rounds.get(place).copied().unwrap_or(0);
        let (rounds, place) = of.map(|(place, _)| (round(place), *place)).min()?;
        let minutes = minutes_after(rounds);
        let s = self.skipped.get_mut(&place)?;
        s.again = Some(now + minutes * TRIED_AGAIN_AFTER);
        s.alone = true;
        let said = &mut s.said.refusal.detail;
        *said = said.replacen(
            "a member joins",
            "a member joins, or a minute has passed",
            1,
        );
        if minutes > 1 {
            s.says_minutes(minutes);
        }
        Some(s.said.refusal.clone())
    }

    /// For which body place `slot` of `plan` is passed over, where it is for one.
    pub(crate) fn passed_over_for(&self, plan: Id, slot: u64) -> Option<Id> {
        self.skipped.get(&(plan, slot))?.stood.map(|(body, _)| body)
    }

    /// Place `slot` of `plan` is passed over no more: others than those who had no way there go now (#9142). Whether it
    /// was.
    pub(crate) fn others_go(&mut self, plan: Id, slot: u64) -> bool {
        self.skipped.remove(&(plan, slot)).is_some()
    }

    /// What the build says of place `slot` of `plan` while it is passed over.
    pub(crate) fn skipped(&self, plan: Id, slot: u64) -> Option<&Stated> {
        self.skipped.get(&(plan, slot)).map(|s| &s.said)
    }

    /// [`Assembly::skipped`] for a crew whose part is `part`: a place passed over because there was no way to it with
    /// others is open to this one (#9142).
    pub(crate) fn skipped_with(&self, plan: Id, slot: u64, part: Id) -> Option<&Stated> {
        self.skipped(plan, slot)
            .filter(|_| self.no_way(plan, slot).is_none_or(|n| n.contains(&part)))
    }

    /// The parts there was no way with to place `slot` of `plan`, while it is passed over for that.
    pub(crate) fn no_way(&self, plan: Id, slot: u64) -> Option<&std::collections::BTreeSet<Id>> {
        let skipped = self.skipped.get(&(plan, slot))?;
        Some(&skipped.no_way).filter(|n| !n.is_empty())
    }

    /// #9242: whether place `slot` of `plan` is passed over for want of a way there, and what shuts it is nothing that is
    /// known to walk off or be carried off: from another side, with another part like it, there may be a way.
    pub(crate) fn stays_shut(&self, plan: Id, slot: u64) -> bool {
        (self.skipped.get(&(plan, slot))).is_some_and(|s| {
            s.filled.is_some() && matches!(s.said.tested, Some(Tested::AtRest { loose: false, .. }))
        })
    }

    /// Whether what kept a crew from place `slot` of `plan` is gone from there now, by the build's own doing alone
    /// (#9142): the place stays passed over while another is open, and is tried again when none is.
    pub(crate) fn stepped(&self, plan: Id, slot: u64) -> bool {
        (self.skipped.get(&(plan, slot))).is_some_and(|s| s.stepped)
    }

    /// A crew is on its way to `part` for place `slot` of `plan`: one tried again for want of another is passed over no
    /// more. One still open to that part alone is kept, with the parts there was no way with, until that one is tried: its
    /// minute begins anew `now`.
    pub(crate) fn taken_up(&mut self, plan: Id, slot: u64, part: Id, now: Micros) {
        if self.skipped_with(plan, slot, part).is_none() {
            if let Some(s) = self.skipped.get_mut(&(plan, slot)) {
                s.again = s.again.map(|at| at.max(now + TRIED_AGAIN_AFTER));
            }
        } else if self.stepped(plan, slot) {
            self.skipped.remove(&(plan, slot));
            eprintln!(
                "worldd: member.place-tried-again: place {slot} of {} is passed over no more: no other place is open",
                show(plan)
            );
        }
    }

    /// Pair the current pass with the stock the worker actually stood on.
    pub(crate) fn keep_floor(&mut self, tree: &Tree, place: (Id, u64), parent: Id, stock: Id) {
        if let Some(skip) = self.skipped.get_mut(&place) {
            skip.floor = rested(tree, stock).map(|pose| (parent, stock, pose));
        }
    }

    /// A changed load, build or set of joins does not transfer this observation.
    pub(crate) fn occupied_floors<'a>(
        &'a self,
        tree: &'a Tree,
        parent: Id,
        plan: Id,
        members: &'a [replica::activity::Member],
    ) -> impl Iterator<Item = (u64, Id, Id, Micros)> + 'a {
        self.skipped
            .range((plan, 0)..=(plan, u64::MAX))
            .filter_map(move |(&(_, slot), skip)| {
                let (build, stock, pose) = skip.floor?;
                let (body, _) = skip.stood?;
                (build == parent
                    && skip.joins.len() == members.len()
                    && members.iter().all(|m| skip.joins.contains(&m.intent))
                    && rested(tree, stock) == Some(pose))
                .then_some((slot, stock, body, skip.again?))
            })
    }

    /// What a passed-over place's reason was tested against, read with exactly the refusal the build says of it.
    pub(crate) fn skipped_for(&self, plan: Id, refusal: &Refusal) -> Option<(u64, &Stated)> {
        self.skipped
            .range((plan, 0)..=(plan, u64::MAX))
            .find(|(_, s)| &s.said.refusal == refusal)
            .map(|(&(_, slot), s)| (slot, &s.said))
    }

    /// Whether `said` is why a place of `plan` is passed over, with a fact, whatever the build adds to it of whom it asked.
    pub(crate) fn skipped_says(&self, plan: Id, said: &Refusal) -> bool {
        let so = |s: &Skipped| {
            let why = &s.said.refusal;
            why.name == said.name && said.detail.starts_with(&why.detail) && s.said.tested.is_some()
        };
        let mut of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        of.any(|(_, s)| so(s))
    }

    /// Whether a place of `plan` is passed over for `body` standing in the way.
    pub(crate) fn skipped_for_body(&self, plan: Id, body: Id) -> bool {
        let mut of = self.skipped.range((plan, 0)..=(plan, u64::MAX));
        of.any(|(_, s)| s.said.tested == Some(Tested::Body(body)))
    }

    pub(crate) fn skipped_fact(&self, plan: Id, refusal: &Refusal) -> Option<Tested> {
        self.skipped_for(plan, refusal)?.1.tested
    }

    /// The count belongs to one uninterrupted vacancy. Check at commit, including
    /// when an edit fills a place and another empties it before any crew looks again.
    pub(crate) fn reset_filled(&mut self, tree: &Tree) {
        self.set_downs.retain(|&(p, slot), _| {
            if tree.handle(p).is_none() || in_slot(tree, p, slot).is_some() {
                self.skipped.remove(&(p, slot));
                false
            } else {
                true
            }
        });
    }

    /// A crew of a build of `plan` has `part` in its hands, or is about to (#9142): that it moves is no sign that the way
    /// to a place it is named for, or lay about, is open.
    pub(crate) fn lifted(&mut self, plan: Id, part: Id) {
        for (_, s) in self.skipped.range_mut((plan, 0)..=(plan, u64::MAX)) {
            if s.also.iter().any(|(t, _)| *t == part) {
                s.had.insert(part);
            }
            if let Some(about) = &mut s.about {
                about.lifted(part);
                s.lifted |= s.thing.is_some_and(|(t, _)| t == part);
            }
        }
    }

    /// The places of `plan` to be tried again (#8717 part 1b) are passed over no more: one whose named thing is gone
    /// or is not where it was (its parent, slot or pose; #6503: any of those in its way, but in the hands of a crew of
    /// `plan`), one whose body in the way (part 2) is gone or stands
    /// [`MOVED_OFF`] or more from where it stood (`body_at`: where a body stands now), and any when a member has joined
    /// since (`joins`: the build's members now). Ordinary waits naming no thing at rest expire after a minute.
    /// A closed way is tried again when something at rest nearby moves outside the crew's work, or another
    /// place is filled or emptied; where its own crew has laid the thing named elsewhere, or a member who stood there has
    /// stepped aside, a minute on, or before with no other place open ([`Assembly::stepped`], #9142). A plan that is gone
    /// keeps nothing.
    pub(crate) fn retry_skipped(
        &mut self,
        tree: &Tree,
        plan: Id,
        joins: &std::collections::BTreeSet<Id>,
        body_at: &dyn Fn(Id) -> Option<Vec3>,
        now: Micros,
    ) {
        self.rounds.retain(|(p, _), _| tree.handle(*p).is_some());
        let rounds = &mut self.rounds;
        self.skipped.retain(|(p, slot), s| {
            if tree.handle(*p).is_none() {
                return false;
            }
            if *p != plan {
                return true;
            }
            let lies = s.thing.map(|(t, was)| (rested(tree, t), was));
            let thing = lies.is_some_and(|(now, was)| now != was);
            let off = s.stood.filter(|&(body, was)| moved_off(was, body_at(body)));
            // #9142: what its own crews do is no sign that a way is open. Of two like parts each may be named for the
            // other, and a member who holds something there steps aside for a crew and back: were that to open the place,
            // the same parts would be lifted over and over while other places wait. It is worth a try a minute on, or
            // with no other place open.
            let member = |(b, _): (Id, Vec3)| (s.about.as_ref()).is_some_and(|a| a.member(b, joins));
            let crew = |r: Rested| r.0.and_then(|p| crate::engine::goal_of(tree, p));
            // Gone from the world, whoever had it in their hands: nobody lays it there again.
            let gone = s.thing.is_some_and(|(t, _)| tree.handle(t).is_none());
            let laid = lies.and_then(|(now, _)| now).is_some_and(|r| crew(r).is_none());
            let stepped = thing && s.lifted && laid
                || off.is_some_and(member)
                || (s.about.as_ref()).is_some_and(|a| {
                    now >= a.since + TRIED_AFTER_A_MOVE && a.stepped(joins, body_at)
                });
            // #6503: each of the things a part would tip over there counts by itself. One that a crew of this build has in
            // its hands does not: the place is open to that one ([`Assembly::skipped_with`]), and were it opened to all,
            // two parts each in the other's way would be carried there in turns for good. Nor does one they put back.
            let ours = |now: Option<Rested>| now.and_then(crew).is_some_and(|(p, _)| p == plan);
            let also = (s.also.iter()).any(|(t, was)| {
                let now = rested(tree, *t);
                now != *was && !ours(now) && !(s.had.contains(t) && put_back(now, *was))
            });
            // What is named is one of them there, and counts as they do.
            let named = thing && !s.lifted && s.also.is_empty();
            // #11082: of two like parts, each in the other's way, one went into another place: the other goes in here.
            let in_place = |t: Id| rested(tree, t).is_some_and(|r| r.0 == Some(plan) && r.1.is_some());
            let free = s.amid.iter().filter(|(_, t)| in_place(*t));
            let free: std::collections::BTreeSet<Id> = free.map(|(part, _)| *part).collect();
            s.no_way.retain(|p| !free.contains(p));
            s.amid.retain(|(p, _)| !free.contains(p));
            let free = !free.is_empty() && s.no_way.is_empty();
            let moved = gone || also || named || free || off.is_some_and(|b| !member(b));
            s.stepped = stepped;
            if stepped {
                s.again.get_or_insert(now + TRIED_AGAIN_AFTER);
            }
            let about = s
                .about
                .as_mut()
                .is_some_and(|a| {
                    a.moved(tree, plan, joins, body_at) && now >= a.since + TRIED_AFTER_A_MOVE
                });
            let moved = moved || about;
            let changed = (s.stands.as_mut()).is_some_and(|f| f.changed(tree, now));
            let refilled = s.filled.or(s.own).is_some_and(|was| filled(tree, plan) != was);
            let joined = !joins.is_subset(&s.joins);
            let due = s.again.is_some_and(|at| now >= at);
            if moved || refilled || joined {
                rounds.remove(&(*p, *slot));
            } else if changed || due && (s.filled.or(s.own).is_some() || s.stays || s.alone) {
                let n = rounds.entry((*p, *slot)).or_default();
                *n = n.saturating_add(1);
            }
            if moved || refilled || joined || due || changed {
                eprintln!(
                    "worldd: member.place-tried-again: place {slot} of {} is passed over no more: {}",
                    show(*p),
                    if refilled {
                        "another place was filled or emptied"
                    } else if moved {
                        "something in or about its way is not where it was"
                    } else if changed {
                        "something in or about its way has another shape"
                    } else if joined {
                        "a member has joined"
                    } else {
                        "its time has passed"
                    }
                );
            }
            !moved && !refilled && !joined && !due && !changed
        });
    }

    pub fn ended(&mut self, activity: Id) {
        self.stalls.ended(activity);
        self.sent.remove(&activity);
        self.stated.remove(&activity);
        self.approaches.remove(&activity);
        self.searches.remove(&activity);
        self.feeds.remove(&activity);
        self.not_from.remove(&activity);
        self.kept.remove(&activity);
        self.turns.answered(activity);
        self.held.remove(&activity);
        self.setting.remove(&activity);
        self.committing.remove(&activity);
        self.returning.remove(&activity);
    }
}

#[cfg(test)]
mod tests;
