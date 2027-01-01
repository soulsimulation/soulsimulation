//! Soul Actions acts in a running world (Engine v2 C2, #3366): a form intent on a world with bodies is carried out
//! by F1/F2's form runner (`sim::forms`), over the world's loaded entries, on the clock thread. No code here names a
//! kind, a form or a move.
//!
//! - **Committed at the next tick.** [`crate::answers`] takes a form's act like a move: an id, a deadline and a place
//!   in the next tick. There [`Acts::commit`] finds the node's kind in the replica's tree and its entry in the world's
//!   entries (`souls-entry/1`), and hands the form to [`Forms::commit`], which binds its steps and effects (F1, F2),
//!   checks who may (F6) and starts the run. Its candidates are tried in rank order; the first refusal is the answer
//!   when none starts.
//! - **The world the runner reaches** is the bodies' own: their controller (B1), their town for a walk's corners (N7),
//!   and a due list, moves (B2) and a minter of the forms' own. A move's reach is measured across x and z from the
//!   body's edge to the nearer of the thing's point the move names and its nearest surface (its entry's bounds), on
//!   the floor the body stands on or another floor of its building (C22, #3485); from the feet to the node's place
//!   when its entry gives neither. Height counts too: what lies above the body's standing reach or more than
//!   [`BELOW_FEET`] under its feet is that much further (a thing on the floor above or below is out of reach).
//! - **Moves and their targets** (C23, #3494). A step's move is one of [`library`]'s: every move `content/moves`
//!   declares and the body's own ([`crate::moves`]). A move with no `at` is made where the body stands ([`AT_SELF`]);
//!   one whose `at`, or with no `at` whose `toward`, is a thing argument reaches that thing ([`AT_ARG`]); a missing
//!   one is refused `arg-missing`.
//! - **Written once.** What the runner writes ([`Forms::out`]) is numbered at the replica's version, applied as one
//!   part with the tick's other entries and handed back to [`Forms::logged`] (F2's log hook, #3257, as its issue
//!   describes it). A run's end is its intent's answer: `done` a receipt naming every entry the intent caused, else
//!   the run's ending by name.
//!
//! - **Places and indoors** (C17, #3453). A form's `sit` takes the bodies' own places ([`Bodies::slots`], the
//!   gateway's sit's table), and a form's walk is planned by the town across doors and stairs to its point carried
//!   up the tree onto the floor a body stands on ([`View::on_floor`], [`View::plan`]); its crossings are carried by
//!   the town's links after the forms' tick (`sim::host::carry`), and the walk sees itself carried ([`F_CROSSING`]).
//!
//! - **Planning off the clock** (C28). Form legs, standing targets and obstructed corners use the bodies' existing
//!   planner worker and recorded batches. Questions retain body, intent, stage, step, payload generation and one
//!   shared map-version snapshot; a cancelled cursor or stale answer cannot replace a current result. Pending plans
//!   keep the original walk timer and re-read a dynamic target. Corner answers are consumed once, then the town
//!   follows its kept line and asks for a new one only when needed. K18d separately propagates committed map changes.
//!
//! - **Deadlines** (C20, #3469). A form's act is due when its run's steps are, from the run's start ([`limits`],
//!   `sim::forms::span`): a walk across the town and a long pause are its own time, not the 10 s an act gets at its
//!   arrival.
//!
//! - **Timers and values** (C24, #3495). A form's `timer` written to the log ([`Acts::out`]) goes on the forms' due
//!   list; when it fires its clear is written and its form starts on its node with the world as actor, keyed by the
//!   timer ([`Acts::fired`]); its needs are decided then, on the world's state at its due time, and a refusal is
//!   written by name as a [`TIMER_REFUSED`] entry on the thing (#3991). Those the tree holds at a start (a restart, a sleeping world woken) go back on the list
//!   at the first tick (#3991). A form's value arguments ([`Args::values`]: a value by name, words by reference) reach
//!   its sets.
//! - **A walk that stalls** (C21, #3484). Each tick, every form's walk that asked its way is watched
//!   ([`sim::walk::stall::Watch`]) against the corner its line aims at and that line's leg's end (never the walk's
//!   goal, which on a route with crossings lies past the leg's end): one that gains less than a quarter metre on
//!   them over 3 s of world time, or whose least way left to the leg's end has not shrunk by a quarter metre in 30 s
//!   (it circles or goes to and fro), ends `walk.blocked` in that tick, its body's driver released, and the act's
//!   ending entry names the nearest thing or edge in its way ([`sim::walk::stall::blocker`]). A leg it leaves and
//!   comes back to (out of a still body's room and back toward its goal) resumes its watch (#7686).
//!
//! - **Needs at commit** (#3888). After who may, every need of the form is decided by R2's one evaluator on the
//!   world's own state, links, seats and hands included ([`crate::needs`]): an unmet need is refused by its reason's
//!   name and index before any walk or effect. Reach is the move's own, measured at its start (C22).
//!
//! - **A restart** (N2, 0.133). The forms are read back from the log ([`Acts::recover`]): a run open at the kill is
//!   ended `restart` in the first tick, so its reservation is freed and the log holds its end. Its intent, never
//!   answered, is taken again under its own id when the gateway sends it again (#8311): a walk is planned again from
//!   where the body stands, and an effect the log holds under that id is not done again (its first receipt).
//!
//! Not here: a form's reservation (F3's link needs both ends in the tree, so a form reserves nothing until bodies are
//! nodes); resuming a run mid-way after a restart.

mod pick;
mod running;
mod sight;
mod sight_reach;
mod start;
mod ties;
mod untie;

pub use pick::*;
pub use sight::*;
pub(crate) use sight_reach::*;
pub use ties::*;

use replica::host::{MakePlan, WalkPlan};
use sim::ground::Versions;
use sim::planner::{FormAnswer, FormKey, FormKind, FormQuery, FormQuestion, FormResult};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use replica::effects::{Actor, Body, Effect, Header, Refusal, TimerRec, Told};
use replica::encode::Name;
use replica::host::{Answer, Ask, F_CROSSING, Seen};
use replica::ids::{Id, Minter, Scope};
use replica::intents::{Intent as WireIntent, Target};
use replica::kinds::newer;
use replica::kinds::sizes::Build;
use replica::moves::{Effector, Move, REACH_MOST};
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::Tree;
use sim::controller::{Controller, Driver};
use sim::forms::amounts::Around;
use sim::forms::{Asked, Forms, Intent, Places, RunId, Settle, World};
use sim::ground::scene::xform_to;
use sim::host::{Geometry, Staged};
use sim::mover::Body as Moved;
use sim::moves::{Moves, Reach};
use sim::timers::{DueList, Timer};
use sim::walk::stall::{OnLine, Watch, blocker, closers, placed_closers};
use sim::walk::town::{Split, View};
use skills::form_runner::Limits;

use crate::bodies::Bodies;
use crate::closed::{Closed, Entries, InView};

type R<T> = Result<T, Refusal>;

/// The longest a form's walk may take, µs (C20, #3469), its route not yet planned when its timer is set: 30 minutes,
/// about 2.5 km at a body's free speed (1.4 m/s), twice the longest way across Eden. It is a bound, not a pace: as in
/// today's game, a walk that stops making progress ends `walk.blocked` by C21's watch ([`BLOCKED`]), and one that
/// cannot go on by its own name. It was 180 s, and every walk over about 250 m ended `act.timed-out` while moving.
pub const WALK_MOST: Micros = 1_800_000_000;

/// How an act its Soul stopped ends when its form had already seated the body on another thing's seat and linked it
/// (E14b: a listener on the hall's bench): it stays seated and linked until it leaves, which its form's own `leave`
/// does, or any rise does ([`Acts::untie`]).
pub const STILL_SEATED: &str = "act.stopped-still-seated";

/// The ending of a form's walk that stopped making progress (C21, #3484).
pub const BLOCKED: &str = "walk.blocked";
/// How a join ends when every place as near its thing as the role asks is inside another body's room (#9248).
pub const PLACE_FULL: &str = "place-full";

/// How near two points a walker came through may be to be one, µm ([`trodden`]).
const TRODDEN: i64 = 100_000;

/// Keeps `here` as the newest point of the way `body` came on `node` in run `run` (#9248). A walker going to and fro
/// comes back to where it was: the loop since then is let go, so the way back is the short one. Points further back than
/// a step back goes are let go too.
fn trodden(
    came: &mut BTreeMap<Id, (RunId, Id, Vec<[i64; 2]>)>,
    body: Id,
    run: RunId,
    node: Id,
    here: [i64; 2],
) {
    let (r, n, way) = came.entry(body).or_insert_with(|| (run, node, Vec::new()));
    if (*r, *n) != (run, node) {
        (*r, *n) = (run, node);
        way.clear();
    }
    let near = |p: &[i64; 2]| (p[0] - here[0]).abs().max((p[1] - here[1]).abs()) < TRODDEN;
    if let Some(k) = way.iter().position(near) {
        way.truncate(k + 1);
        return;
    }
    way.push(here);
    let most = (sim::unstick::BACK_MAX / TRODDEN) as usize + 2;
    if way.len() > most {
        way.remove(0);
    }
}

/// `ids` as a refusal says them: "a", "a and b", "a, b and 3 more"; one kept from the reader is "somebody".
pub(crate) fn named(ids: &[Option<Id>]) -> String {
    let say =
        |id: &Option<Id>| id.map_or_else(|| "somebody".to_owned(), replica::world_model::show);
    match ids {
        [] => "somebody".to_owned(),
        [a] => say(a),
        [a, b] => format!("{} and {}", say(a), say(b)),
        [a, b, more @ ..] => format!("{}, {} and {} more", say(a), say(b), more.len()),
    }
}

/// What a walk ended [`BLOCKED`] says when bodies close its way (#9248, [`closers`]: each with how far it is, none for
/// one kept from the asker, and whether it stands still): who, and the one next step. None with nobody in the way.
fn closed_by(by: &[(Option<(Id, i64)>, bool)]) -> Option<String> {
    let first = by.first()?;
    let ids: Vec<Option<Id>> = by.iter().map(|(b, _)| b.map(|(id, _)| id)).collect();
    let far = first.0.map_or_else(String::new, |(_, d)| {
        format!(", {}.{:02} m away", d / 1_000_000, (d % 1_000_000) / 10_000)
    });
    let one = by.len() == 1;
    // One that is walking, or that the asker cannot see, is waited for; those standing are asked.
    let next = if by.iter().any(|(b, still)| !still || b.is_none()) {
        "wait a few seconds, then send this again"
    } else if one {
        "ask it to step aside, then send this again"
    } else {
        "ask them to step aside, then send this again"
    };
    Some(format!(
        "{} {} in the way{far}; next: {next}",
        named(&ids),
        if one { "is" } else { "are" }
    ))
}

/// [`closed_by`] as the Soul of `body` may be told it: a body it may not be told of ([`crate::closed::Closed::tells_of`])
/// is "somebody", at no distance. What every order whose walk was closed off says (#9344). With nobody there who could
/// step aside (`by`), those in their places who close the way are named (`placed`, [`stopped_by`]).
pub(crate) fn way_closed(
    closed: &crate::closed::Closed,
    tree: &Tree,
    body: Id,
    by: OnLine,
    placed: OnLine,
) -> Option<String> {
    let by: Vec<_> = by
        .into_iter()
        .map(|(id, far, still)| {
            let seen = closed.tells_of(tree, id, Some(body));
            (seen.then_some((id, far)), still)
        })
        .collect();
    let seen = |id: Id| closed.tells_of(tree, id, Some(body)).then_some(id);
    let placed: Vec<_> = placed.iter().map(|(id, ..)| seen(*id)).collect();
    closed_by(&by).or_else(|| (!placed.is_empty()).then(|| stopped_by(&placed, "")))
}

/// [`way_closed`] when all who close the way sleep there (#11528): they are not asked, and the world had nowhere to walk them.
pub(crate) fn way_slept(
    closed: &crate::closed::Closed,
    tree: &Tree,
    body: Id,
    by: &OnLine,
) -> String {
    let seen = |id: Id| closed.tells_of(tree, id, Some(body)).then_some(id);
    slept(&by.iter().map(|&(id, ..)| seen(id)).collect::<Vec<_>>())
}

/// [`way_slept`] of `by`, none for one kept from the asker.
fn slept(by: &[Option<Id>]) -> String {
    format!(
        "{} {} asleep in the way, with no room beside; next: walk by another way, or send this again later",
        named(by),
        if by.len() == 1 { "lies" } else { "lie" }
    )
}

/// What a walk ended [`BLOCKED`] says when nobody who could step aside closes its way (#10423): those held in a place of
/// a thing who do (`placed`, none for one kept from the asker), else the thing or the edge nearest (`thing`,
/// [`blocker`]); and the one next step.
fn stopped_by(placed: &[Option<Id>], thing: &str) -> String {
    const ROUND: &str = "next: walk to another point first, then send this again";
    match placed {
        [] => format!("{thing}; {ROUND}"),
        [_] => format!(
            "{} is in the way, in its place there; {ROUND}",
            named(placed)
        ),
        _ => format!(
            "{} are in the way, in their places there; {ROUND}",
            named(placed)
        ),
    }
}

/// `words` of an act refused `out-of-reach` whose walk stopped short, with who stands on its line (`by`, [`closed_by`],
/// #9344): how far it is, who is in the way, and one next step. A step that says to stand somewhere is a point the walk
/// was just stopped from reaching, so theirs is said instead; any other stays. Words that name who is in the way already
/// are left as they are, and so are those that say no place there is reached on foot, whoever steps aside.
fn held_short(words: &str, by: &str) -> String {
    const NEXT: &str = "; next: ";
    if words.contains(" in the way") || words.contains("not joined on foot") {
        return words.to_owned();
    }
    let (far, next) = words.split_once(NEXT).unwrap_or((words, "stand"));
    if next.starts_with("stand") {
        return format!("{far}; {by}");
    }
    let who = by.split_once(NEXT).map_or(by, |(who, _)| who);
    format!("{far}; {who}{NEXT}{next}")
}

/// What a join refused [`PLACE_FULL`] says: how near `thing` its role stands, who is there, and the one next step.
fn place_full(thing: Id, within: i64, by: &[Option<Id>]) -> String {
    format!(
        "no free place to stand within {}.{:02} m of {}: {} {} there; next: ask for room, then send this again",
        within / 1_000_000,
        (within % 1_000_000) / 10_000,
        replica::world_model::show(thing),
        named(by),
        if by.len() > 1 { "stand" } else { "stands" }
    )
}

/// The longest a form's walk may take in a world that walks at `walk` µm a second (#8641): [`WALK_MOST`], and in a
/// slower world than the engine's own as much longer as its walk is slower, so the same way still ends by arriving.
fn walk_most(walk: i64) -> Micros {
    WALK_MOST * crate::bodies::WALK / walk.min(crate::bodies::WALK)
}

/// The runner's limits for a form's run here: the walk's [`walk_most`], its walks at the pace of `bodies`' world
/// ([`Bodies::paces`], #8641), the rest the runner's own. A run's act is given their sum as its deadline
/// (`sim::forms::span`).
pub fn limits(bodies: Option<&Bodies>) -> Limits {
    limits_at(bodies.map_or(crate::bodies::WALK, |b| b.paces().walk()))
}

/// [`limits`] of a run whose walks go at `speed`, µm a second.
fn limits_at(speed: i64) -> Limits {
    Limits {
        walk: walk_most(speed),
        speed,
        ..Limits::default()
    }
}

/// A gateway walk's route deadline. The route is read once N9 grants its actual spot; unrelated ticks do no route
/// search. The deadline counts from the tick the route is read, not from the move's start, so a walk whose planning or
/// spot waited still gets its whole route's time (W11, #4087). A walk that makes no progress is the never-stuck
/// ladder's (0.133 N1, [`crate::unstick`]): routed again at 3 s, still bodies stepped aside at 5 s, a shoulder turn at
/// 9 s, its order ended `goal-unreachable` at 15 s; C21's 3 s watch no longer ends it.
pub(crate) struct Walk {
    body: Id,
    order: Id,
    planned: bool,
    /// Still bodies were stepped aside for it once (0.132 A2-3).
    made_way: bool,
    /// Its gait's speed, µm a second (a walk's, a jog's, a run's): its deadline is the route at that speed.
    speed: i64,
}

/// A gateway walk's time once its route is planned: the route at its gait's `speed` (µm a second), plus half again for
/// bends and yielding (at least 5 s), but never less than the route at walking speed, plus 5 s per crossing or door. So
/// a run is told less time than a walk for the same way (trial 0.137), and a run held to walking pace (behind walkers,
/// at a door) still ends done, never by the clock. `walk` is its world's walking pace: where that is slower than the
/// engine's own it is the walking speed meant here, and where it is faster the engine's own stays it, for a loaded crew
/// goes no faster and others may walk behind one (#8641). No total cap: a long walk that keeps moving ends done; C21's
/// watch ends one that stalls, and the intent's expiry still bounds it.
fn walk_span(length_mm: u64, links: usize, speed: i64, walk: i64) -> Micros {
    let travel = |speed: i64| travel_time(length_mm, speed);
    let at_gait = travel(speed);
    // Half the free time at the gait for bends and yielding, at least 5 s; at least the walking time; 5 s per link.
    at_gait
        .saturating_add((at_gait / 2).max(5_000_000))
        .max(travel(walk.min(crate::bodies::WALK)))
        .saturating_add(
            i64::try_from(links)
                .unwrap_or(i64::MAX)
                .saturating_mul(5_000_000),
        )
        // And the ladder's whole climb: a walk that stops making progress is ended by the ladder, by name, before its
        // deadline (0.133 N1).
        .saturating_add(sim::unstick::END)
}

/// The time to cover `length_mm` at `speed` (µm a second), rounded up: a walk's estimated time, with no margin.
fn travel_time(length_mm: u64, speed: i64) -> Micros {
    let speed = i128::from(speed.max(1));
    i64::try_from((i128::from(length_mm) * 1_000_000_000 + speed - 1) / speed).unwrap_or(i64::MAX)
}

/// A gateway walk planned: when it is due at the latest ([`walk_span`]: the deadline the act is held to), and when it
/// is expected to end, its route at its gait's speed with no margin (#6621: the time a client tells its agent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Planned {
    pub(crate) due: Micros,
    pub(crate) expected: Micros,
}

impl Walk {
    pub(crate) fn new(body: Id, order: Id, speed: i64) -> Self {
        Self {
            body,
            order,
            planned: false,
            made_way: false,
            speed,
        }
    }

    /// The walking body.
    pub(crate) fn body(&self) -> Id {
        self.body
    }

    /// Whether still bodies may be stepped aside for this walk's stall: once a walk (0.132 A2-3). Marks it done.
    pub(crate) fn make_way_once(&mut self) -> bool {
        !std::mem::replace(&mut self.made_way, true)
    }

    /// A newly planned deadline and expected end, and whether the walk stalled: never, now (the ladder ends a walk that
    /// makes no progress, 0.133 N1). Neither changes the mover's path or authority.
    pub(crate) fn step(&mut self, b: &mut Bodies, now: Micros) -> (Option<Planned>, bool) {
        if !b.runner.running(self.body) {
            return (None, false);
        }
        let mut planned = None;
        // One that stood before a way somebody slept before is timed from where it goes on (#11528).
        self.planned &= !b.runner.timed_anew(self.order);
        if !self.planned
            && let Some(metrics) = b.runner.route_metrics(self.body, self.order)
        {
            let walk = b.paces().walk();
            let span = walk_span(metrics.length_mm, metrics.links, self.speed, walk);
            planned = Some(Planned {
                due: now.saturating_add(span),
                expected: now.saturating_add(travel_time(metrics.walked_mm, self.speed)),
            });
            self.planned = true;
        }
        (planned, false)
    }
}

/// Whether slot argument `key` of form `f` is the body's own place: a `select` of free slots that a `sit` or `lie` step
/// takes, or that an effect reparents the actor into (#3802).
fn selects_body_slot(f: &Json, key: &str) -> bool {
    let arg = |v: Option<&Json>| v.and_then(|v| v.get("arg")).and_then(Json::str) == Some(key);
    let take = f.get("takes").and_then(|t| t.get(key));
    let selects = take.and_then(|t| t.get("type")).and_then(Json::str) == Some("slot")
        && take
            .and_then(|t| t.get("select"))
            .and_then(|s| s.get("of"))
            .and_then(Json::str)
            == Some("free_slots");
    let steps = f.get("steps").and_then(Json::arr).unwrap_or(&[]);
    let effects = f.get("effects").and_then(Json::arr).unwrap_or(&[]);
    selects
        && (steps.iter().any(|s| {
            matches!(s.get("step").and_then(Json::str), Some("sit" | "lie")) && arg(s.get("slot"))
        }) || effects.iter().any(|e| {
            e.get("change").and_then(Json::str) == Some("reparent")
                && e.get("what").and_then(Json::str) == Some("actor")
                && arg(e.get("into"))
        }))
}

/// Whether `node`, which goes by `entry`, has slot `name` of that entry for a body (#12050). A thing that borrows another
/// kind's entry has only the places of its own ([`import_eden::body_slots_of`]): a fire in a bowl has none of a
/// campfire's logs. Read from the places the world has (`slots`: a ride's are given it at the start), else from what the
/// thing declares. True for any slot that is no body's, or whose entry gives it no point.
fn has_place(
    tree: &Tree,
    kinds: &Json,
    slots: &sim::slots::Slots,
    (node, entry): (Id, &Json),
    name: &str,
) -> bool {
    let all = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    let Some(i) = all.iter().position(|(n, _)| n == name) else {
        return true;
    };
    if all[i].1.get("admits").and_then(Json::str) != Some("body")
        || place_stand(entry, name).is_none()
    {
        return true;
    }
    let slot = i as u64 + 1;
    slots.place_in(node, slot).is_some()
        || crate::edit_places::entry_and_slots(tree, kinds, node)
            .is_none_or(|(_, own)| own.iter().any(|s| s.slot == slot))
}

/// #12050: whether `form` of `entry` puts whoever asks into a place that `node` does not have ([`has_place`]): one the
/// form names, or one the world chooses among the thing's own, none of which it has. Such a form can only be refused, so
/// the thing does not offer it; its other forms stay.
fn lacks_its_place(
    tree: &Tree,
    kinds: &Json,
    slots: &sim::slots::Slots,
    (node, entry): (Id, &Json),
    form: &str,
) -> bool {
    let Some(f) = entry.get("forms").and_then(|f| f.get(form)) else {
        return false;
    };
    let has = |name: &str| has_place(tree, kinds, slots, (node, entry), name);
    let list = |key: &str| f.get(key).and_then(Json::arr).unwrap_or(&[]);
    let sits = list("steps").iter().filter_map(|s| {
        matches!(s.get("step").and_then(Json::str), Some("sit" | "lie")).then(|| s.get("slot"))?
    });
    let puts = list("effects").iter().filter_map(|e| {
        let is = |key: &str, v: &str| e.get(key).and_then(Json::str) == Some(v);
        (is("change", "reparent") && is("what", "actor")).then(|| e.get("into"))?
    });
    if sits.chain(puts).filter_map(Json::str).any(|n| !has(n)) {
        return true;
    }
    let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    let takes = f.get("takes").and_then(Json::obj).unwrap_or(&[]);
    takes.iter().any(|(key, take)| {
        let mut may = (names.iter().zip(1u64..))
            .filter(|((_, s), n)| {
                s.get("admits").and_then(Json::str) == Some("body") && a_choice(take, names, *n)
            })
            .map(|((name, _), _)| name.as_str())
            .peekable();
        selects_body_slot(f, key)
            && selects_thing_slot(take)
            && may.peek().is_some()
            && !may.any(has)
    })
}

/// #11452: a place of `node` itself given as the thing and its number (`<id>/upper`, as the look lists it) is that place
/// by its name from here on, in every slot argument of `form`: held in its own posture, one of the form's choices, free
/// while one of its places is, as when the name alone is given. One of another thing stays ([`not_its_own`] refuses it
/// where the form takes only `node`'s), and so does a number `entry` has no place for, refused later.
fn by_own_name(entry: &Json, form: &str, node: Id, all: &mut skills::form_runner::Args) {
    use skills::form_runner::Arg;
    let Some(takes) = entry.get("forms").and_then(|fs| fs.get(form)?.get("takes")) else {
        return;
    };
    let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    for (key, arg) in all.iter_mut() {
        let Arg::Slot(on, slot) = *arg else { continue };
        let ty = takes.get(key).and_then(|t| t.get("type"));
        if on != node || ty.and_then(Json::str) != Some("slot") {
            continue;
        }
        let i = usize::try_from(slot).ok().and_then(|s| s.checked_sub(1));
        if let Some((name, _)) = i.and_then(|i| names.get(i)) {
            *arg = Arg::Name(name.clone());
        }
    }
}

/// Whether slot argument `take` is a place of the asked thing itself: it lists its own choices, or selects `in` `this`.
/// One that selects `in` its `parent` or `here` is a place of another thing (a lecture's seat on a bench).
fn takes_its_own(take: &Json) -> bool {
    take.get("type").and_then(Json::str) == Some("slot")
        && match take.get("select") {
            Some(select) => select.get("in").and_then(Json::str) == Some("this"),
            None => take.get("of").is_some(),
        }
}

/// #11452: why place `slot` of `on`, given for slot argument `take` of a form of `node`, is not one that form takes:
/// the argument is a place of `node` itself ([`takes_its_own`]), and `on` is another thing. Without this the body went
/// to that other thing, and what the form writes was written on `node`.
fn not_its_own(
    tree: &Tree,
    kinds: &Json,
    (key, take): (&str, &Json),
    node: Id,
    (on, slot): (Id, u64),
) -> Option<Refusal> {
    if on == node || !takes_its_own(take) {
        return None;
    }
    let show = replica::world_model::show;
    let place = slot_name(tree, kinds, on, slot).unwrap_or_else(|| format!("slot {slot}"));
    Some(refusal(
        "slot-unknown",
        format!(
            "{key}: {place} is a place of {}, not of {}; next: ask {} itself, or name a place of {}",
            show(on),
            show(node),
            show(on),
            show(node)
        ),
    ))
}

/// Whether form `f` takes one posture and keeps it: its only `sit`, `lie`, `rise` or `settle` step is a sit or a lie,
/// given as that step's name. Such a form asked by a body already in the slot it would take, in the posture it asks,
/// is done where it is (#7193, `sim::forms`); one that rises and sits again (sit-ups) is not.
fn seats_once(f: &Json) -> Option<&str> {
    let posture: Vec<&str> = f
        .get("steps")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .filter_map(|s| s.get("step").and_then(Json::str))
        .filter(|s| matches!(*s, "sit" | "lie" | "rise" | "settle"))
        .collect();
    match posture.as_slice() {
        [one @ ("sit" | "lie")] => Some(one),
        _ => None,
    }
}

/// Whether a `step` ("sit" or "lie") into slot `slot` of an entry whose slots are `names` lays the body down, as the
/// form runner reads it: a `lie` step, or a sit into a slot whose posture is `lie` (a bed's).
fn lays(step: &str, names: &[(String, Json)], slot: u64) -> bool {
    step == "lie"
        || usize::try_from(slot)
            .ok()
            .and_then(|s| s.checked_sub(1))
            .and_then(|i| names.get(i))
            .and_then(|(_, d)| d.get("posture").and_then(Json::str))
            == Some("lie")
}

/// Whether slot `slot` (1, 2, ... in the entry's order of `names`) is one of slot argument `take`'s choices: any, when
/// it lists none; else one its `of` names (a role's own places, #7036).
pub(crate) fn a_choice(take: &Json, names: &[(String, Json)], slot: u64) -> bool {
    let Some(of) = take.get("of").and_then(Json::arr) else {
        return true;
    };
    let name = usize::try_from(slot)
        .ok()
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| names.get(i));
    name.is_some_and(|(n, _)| of.iter().any(|x| x.str() == Some(n.as_str())))
}

/// Whether form `f` moves its thing argument `key` into a place of the thing (an effect's `reparent` of it into a slot
/// argument or a named slot): not into a hand, where its take walks to it first, nor loose `here`.
fn puts_in_place(f: &Json, key: &str) -> bool {
    f.get("effects")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .any(|e| {
            e.get("change").and_then(Json::str) == Some("reparent")
                && e.get("what").and_then(|w| w.get("arg")).and_then(Json::str) == Some(key)
                && !matches!(
                    e.get("into").and_then(Json::str),
                    Some("actor_hand" | "here")
                )
        })
}

/// The slot of the thing that form `f` puts its thing argument `key` into, as bound in `all`: none when no effect puts
/// it into a slot argument, or that is not a slot of the thing itself.
fn put_slot<'a>(f: &Json, key: &str, all: &'a skills::form_runner::Args) -> Option<&'a str> {
    let into = put_into(f, key)?;
    match all.get(into)? {
        skills::form_runner::Arg::Name(slot) => Some(slot),
        _ => None,
    }
}

/// Where form `f` puts its thing argument `key` into a place ([`puts_in_place`]), mm in the thing's frame: the stand
/// point the place names (`stand`, where the body puts it from), else the place's own point (#7196 review). The place
/// is the slot argument the effect puts it `into`, as bound in `all`. None when the form names no such place, or its
/// place has no point.
fn put_point(
    entry: &Json,
    f: &Json,
    key: &str,
    all: &skills::form_runner::Args,
) -> Option<[i64; 3]> {
    place_stand(entry, put_slot(f, key, all)?)
}

/// Where a body stands to use slot `slot` of `entry`, mm in the thing's frame: the stand point the place names
/// (`stand`), else the place's own point.
fn place_stand(entry: &Json, slot: &str) -> Option<[i64; 3]> {
    let place = entry.get("slots")?.get(slot)?;
    let mm = |v: Option<&Json>| -> Option<[i64; 3]> {
        let a = v?.arr()?;
        let n = |i: usize| match a.get(i) {
            Some(Json::Int(x)) => i64::try_from(*x).ok(),
            _ => None,
        };
        Some([n(0)?, n(1)?, n(2)?])
    };
    match place.get("stand").and_then(Json::str) {
        Some(stand) => mm(entry.get("points")?.get(stand)?.get("at_mm")),
        None => mm(place.get("at_mm")),
    }
}

/// Whether form `f` needs its thing argument `key` in the actor's hand (`held_by_actor`, #8799).
fn needs_in_hand(f: &Json, key: &str) -> bool {
    f.get("needs")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .any(|n| {
            let thing = n.get("thing").and_then(|t| t.get("arg"));
            n.get("need").and_then(Json::str) == Some("held_by_actor")
                && thing.and_then(Json::str) == Some(key)
        })
}

/// Whether form `f` walks to the place its slot argument `key` names.
fn walks_to(f: &Json, key: &str) -> bool {
    f.get("steps")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .any(|s| {
            s.get("step").and_then(Json::str) == Some("walk_to")
                && s.get("point")
                    .and_then(|p| p.get("arg"))
                    .and_then(Json::str)
                    == Some(key)
        })
}

/// The things a put of form `f` of `node` into slot argument `key`, on thing `on`, needs within reach of the body where
/// it is made (#8799), that `body` does not carry: the thing put there, and on another thing also the act's own, which a
/// hand step with no move measures. One that a closed container keeps from `body`'s Soul is left out: how far it is
/// would tell where it is.
fn put_needs(
    tree: &Tree,
    closed: &Closed,
    f: &Json,
    key: &str,
    (node, on): (Id, Option<Id>),
    body: Id,
    all: &skills::form_runner::Args,
) -> Vec<Id> {
    let by_hand = f
        .get("steps")
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .any(|s| {
            matches!(s.get("step").and_then(Json::str), Some("take" | "put"))
                && s.get("move").is_none()
        });
    let own = (on != Some(node) && by_hand).then_some(node);
    let carried_by_it = |t: Id| {
        let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
        std::iter::successors(Some(t), up).any(|id| id == body)
    };
    let mut needs: Vec<Id> = put_there(f, key, node, all)
        .into_iter()
        .chain(own)
        .collect();
    needs.dedup();
    needs.retain(|t| !carried_by_it(*t));
    if !needs.is_empty() {
        let soul = soul_of(tree, body);
        needs.retain(|t| !closed.keeps_places_from(tree, *t, soul));
    }
    needs
}

/// Where the walk before a put must end for the put to reach its thing (#8799).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PutReach {
    /// Where any walk to the point may, up to [`skills::route::AT_GOAL`] short of it; or the body stays where it is.
    Usual,
    /// At this point ([`skills::route::AT_SPOT`]), one of those places: the walk's point, or as little nearer the thing as
    /// its reach needs.
    At(Vec3),
    /// None of those places reaches: how far the thing is from the walk's point, and the reach, µm ([`reach_measured`]).
    Not(i128, i128),
}

/// Where the walk to `from` ends for a put of a thing of entry `e` at `at` (#8799). A body that stands (`here`) within a
/// walk's usual end of the point does not walk, so the thing need only be within its reach from there. The reach itself
/// is never longer.
fn put_reach(e: &Json, from: Vec3, at: Vec3, here: Option<Vec3>, more: i64) -> PutReach {
    let goal = i128::from(skills::route::AT_GOAL);
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    let (gap, reach) = reach_measured(e, from, at, more);
    let stays = here.is_some_and(|h| {
        d(h.x, from.x) + d(h.z, from.z) <= goal * goal
            && i128::from(h.y - from.y).abs() <= goal
            && reach_between(e, h, at, more)
    });
    if gap + goal <= reach || stays {
        return PutReach::Usual;
    }
    if gap > reach + goal {
        return PutReach::Not(gap, reach);
    }
    // A walk onto a point ends within AT_SPOT of it, on ground known to the millimetre.
    let short = i128::from(skills::route::AT_SPOT) + 5_000;
    let nearer = (gap + short - reach).clamp(0, goal);
    let part = |u: i64, v: i64| {
        let off = i128::from(v - u) * nearer / gap.max(1);
        i64::try_from(i128::from(u) + off).unwrap_or(u)
    };
    PutReach::At(Vec3::new(part(from.x, at.x), from.y, part(from.z, at.z)))
}

/// Where the walk to `from` ends for a put there to reach every one of `needs` ([`put_needs`]), each in reach from the
/// place's own stand point `stand`: at the point given, or, with none, where any walk does; else the first that is not
/// reached, as measured (#8799). What is not known is not measured: the put judges it. Each is measured where it is at
/// world time `now` ([`node_where`], #9075: on a thing under way, where its course has it).
fn put_from(
    tree: &Tree,
    kinds: &Json,
    needs: &[Id],
    (stand, from): (Vec3, Vec3),
    (here, now): (Option<Vec3>, Micros),
    more: i64,
) -> Result<Option<Vec3>, (Id, (i128, i128))> {
    let known = |t: Id| {
        let e = entry_in(kinds, tree, &tree.node(tree.handle(t)?)?)?;
        Some((e, node_where(tree, kinds, t, now)?))
    };
    let things: Vec<_> = needs
        .iter()
        .filter_map(|t| Some((*t, known(*t)?)))
        .collect();
    let mut end = None;
    for (t, (e, at)) in &things {
        let (gap, reach) = reach_measured(e, stand, *at, more);
        if gap > reach {
            return Err((*t, (gap, reach)));
        }
        match put_reach(e, from, *at, here, more) {
            PutReach::Usual => {}
            PutReach::At(p) => end = end.or(Some(p)),
            PutReach::Not(gap, reach) => return Err((*t, (gap, reach))),
        }
    }
    // The one point must do for each of them.
    if let Some(p) = end
        && things.len() > 1
    {
        for (t, (e, at)) in &things {
            let (gap, reach) = reach_measured(e, p, *at, more);
            if gap + i128::from(skills::route::AT_SPOT) > reach {
                return Err((*t, (gap, reach)));
            }
        }
    }
    Ok(end)
}

/// Point `p`, µm in the zone's frame, in thing `id`'s own at world time `now` ([`carried_when`] the other way: #9075,
/// a thing on a course of its own where its course has it then).
fn into_frame(tree: &Tree, id: Id, p: Vec3, now: Micros) -> Option<Vec3> {
    const METRE: i64 = 1_000_000;
    let zero = carried_when(tree, Some(id), Vec3::ZERO, Some(now))?;
    let along = |axis: Vec3| {
        let a = carried_when(tree, Some(id), axis, Some(now))?;
        let part = |p: i64, a: i64, z: i64| i128::from(p - z) * i128::from(a - z);
        let dot = part(p.x, a.x, zero.x) + part(p.y, a.y, zero.y) + part(p.z, a.z, zero.z);
        i64::try_from(dot / i128::from(METRE)).ok()
    };
    Some(Vec3::new(
        along(Vec3::new(METRE, 0, 0))?,
        along(Vec3::new(0, METRE, 0))?,
        along(Vec3::new(0, 0, METRE))?,
    ))
}

/// The thing's own point the walk of form `form` goes to with arguments `all`, by name and µm in the thing's frame, as
/// the start binds and aims it ([`sim::slots::hand_places::aim_walk`]: a rack's place is put into from the stand point
/// that reaches it, not always the one it names). `None` for a form that does not bind, or with no such walk.
fn walked_to(
    (tree, rules): (&Tree, &replica::tree::Rules),
    kinds: &Json,
    (node, entry): (Id, &Json),
    form: &str,
    all: &skills::form_runner::Args,
    build: Build,
) -> Option<(Name, Vec3)> {
    let mut steps = skills::form_runner::bind_with(entry, form, all).ok()?;
    let effects = skills::form_runner::bind_effects_args(entry, form, all).ok()?;
    let held = held_grips(kinds, tree, &effects);
    let grips = |t: Id| held.get(&t).cloned().unwrap_or_default();
    let world = (tree, rules);
    sim::slots::hand_places::aim_walk(world, node, entry, &effects, &grips, build, &mut steps)
        .ok()?;
    own_walk(&mut steps).map(|(point, at)| (point.clone(), *at))
}

/// The last walk of `steps` to a point of the form's own thing.
fn own_walk(steps: &mut [skills::form_runner::Step]) -> Option<(&Name, &mut Vec3)> {
    steps.iter_mut().rev().find_map(|s| match s {
        skills::form_runner::Step::WalkTo {
            point,
            at,
            on: None,
            approach: false,
            ..
        } => Some((&*point, at)),
        _ => None,
    })
}

/// Whether every one of `needs` ([`put_needs`]) may be in reach of a body by thing `on`, where a walk to it may end
/// (#8799): within [`skills::form_runner::REACH`] of its outline, and [`skills::route::AT_GOAL`] short of that. False only
/// when no such place is near enough to one of them. With a point not known there is nothing to measure: true. Each
/// is measured where it is at world time `now` (#9075: on a thing under way, where its course has it).
fn may_reach_beside(
    tree: &Tree,
    kinds: &Json,
    needs: &[Id],
    on: Id,
    (more, now): (i64, Micros),
) -> bool {
    let ring = || {
        let e = entry_in(kinds, tree, &tree.node(tree.handle(on)?)?)?;
        let (corners, _) = sim::spots::footprint(&e)?;
        corners
            .into_iter()
            .map(|c| carried_when(tree, Some(on), c, Some(now)))
            .collect::<Option<Vec<Vec3>>>()
    };
    let Some(ring) = ring() else { return true };
    let ends = skills::form_runner::REACH + more.max(0) + skills::route::AT_GOAL;
    needs.iter().all(|t| {
        let measured = tree.handle(*t).and_then(|h| {
            let e = entry_in(kinds, tree, &tree.node(h)?)?;
            let at = node_where(tree, kinds, *t, now)?;
            let (_, reach) = reach_measured(&e, at, at, more);
            Some(i128::from(sim::spots::to_outline(at, &ring)) <= reach + i128::from(ends))
        });
        measured.unwrap_or(true)
    })
}

/// The slot argument form `f` puts its thing argument `key` into.
fn put_into<'a>(f: &'a Json, key: &str) -> Option<&'a str> {
    f.get("effects")
        .and_then(Json::arr)?
        .iter()
        .filter(|e| {
            e.get("change").and_then(Json::str) == Some("reparent")
                && e.get("what").and_then(|w| w.get("arg")).and_then(Json::str) == Some(key)
        })
        .find_map(|e| e.get("into")?.get("arg").and_then(Json::str))
}

/// The name of slot `slot` of `entry`, and the stand point it names (else its own name) with [`place_stand`]'s point.
fn stand_of(entry: &Json, slot: u64) -> Option<(&str, &str, [i64; 3])> {
    let i = usize::try_from(slot).ok()?.checked_sub(1)?;
    let (name, d) = entry.get("slots")?.obj()?.get(i)?;
    let stand = d.get("stand").and_then(Json::str).unwrap_or(name);
    Some((name, stand, place_stand(entry, name)?))
}

/// Where slot argument `take` of a form is chosen from (its `select`'s `in`), when it is chosen from free slots.
fn free_slots_in(take: &Json) -> Option<&str> {
    let select = take.get("select")?;
    (take.get("type").and_then(Json::str) == Some("slot")
        && select.get("of").and_then(Json::str) == Some("free_slots"))
    .then(|| select.get("in").and_then(Json::str))
    .flatten()
}

/// Whether slot argument `take` of a form is a thing's place chosen from this thing's own free slots (`select` of
/// `free_slots` `in` `this`): a stand of a rack a bicycle is parked in, a bay a crate is stowed in (#7196).
fn selects_thing_slot(take: &Json) -> bool {
    free_slots_in(take) == Some("this")
}

/// Whether slot argument `take` of a form is chosen from the free slots of another thing (`select` of `free_slots`
/// `in` `here` or `parent`): a place of a board a held sheet is mounted in (#8745).
fn selects_other_slot(take: &Json) -> bool {
    matches!(free_slots_in(take), Some("here" | "parent"))
}

/// The free place of `thing`, whose entry is `entry`, that the left-out slot argument `take` is given
/// ([`thing_slot_pick`]), by its slot's name: a place is full when it holds as many things as its `most` (else one),
/// and places are ranked across x and z from `anchor`, in the zone's frame. One that `refuses` what is put there, by
/// its kinds, is passed over. With none, what its places that the argument may choose are instead.
fn free_place_of(
    tree: &Tree,
    thing: Id,
    entry: &Json,
    take: &Json,
    (anchor, now): (Option<Vec3>, Micros),
    refuses: &dyn Fn(u64) -> Option<Shut>,
) -> Result<String, NoPlace> {
    let most = |slot: u64| {
        let i = usize::try_from(slot).ok().and_then(|i| i.checked_sub(1));
        let d = i.and_then(|i| entry.get("slots")?.obj()?.get(i));
        match d.and_then(|(_, d)| d.get("most")) {
            Some(Json::Int(m)) => usize::try_from(*m).unwrap_or(usize::MAX),
            _ => 1,
        }
    };
    let held = |slot: u64| {
        tree.handle(thing)
            .and_then(|h| tree.children(h))
            .map_or(0, |c| {
                c.iter()
                    .filter_map(|c| tree.node(*c))
                    .filter(|n| n.slot() == Some(slot))
                    .count()
            })
    };
    let full = |slot: u64| held(slot) >= most(slot);
    let far = |p: [i64; 3]| {
        let (at, me) = (carried_mm(tree, thing, p, now)?, anchor?);
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        Some(d(at.x, me.x) + d(at.z, me.z))
    };
    let shut = |slot: u64| full(slot) || refuses(slot).is_some();
    thing_slot_pick(entry, take, &shut, &far).ok_or_else(|| {
        let mut no = NoPlace::default();
        for slot in thing_slots(entry, take) {
            match refuses(slot) {
                Some(Shut::Unfit) => no.unfit = true,
                Some(Shut::Full) => no.taken = true,
                why => {
                    no.taken = true;
                    // A full place is full whatever lies on it too: taking that away would open nothing.
                    if why.is_some() && !full(slot) {
                        no.blocked.get_or_insert(slot);
                    }
                }
            }
        }
        no
    })
}

/// Why the put would refuse a place: it does not take the thing; it names places, and none of them is free; or, free or
/// not, something loose lies where it goes, which can be taken away as what is in a taken place can.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shut {
    Unfit,
    Full,
    Blocked,
}

/// Why no place is given: some that would take the thing are taken, some do not take it ([`NoPlace::unfit`]), or
/// neither: there is none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct NoPlace {
    taken: bool,
    unfit: bool,
    /// The first that is free but for something loose there ([`Shut::Blocked`]); it counts as taken.
    blocked: Option<u64>,
}

/// The slots of `entry` that slot argument `take` may choose for a thing, by number: those that admit things and are
/// among its choices ([`a_choice`]).
fn thing_slots(entry: &Json, take: &Json) -> impl Iterator<Item = u64> {
    let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    (1u64..).zip(names).filter_map(move |(slot, (_, d))| {
        (d.get("admits").and_then(Json::str) == Some("thing") && a_choice(take, names, slot))
            .then_some(slot)
    })
}

/// The thing form `f` of `node` puts into its slot argument `key`, as bound in `all`: none when no effect puts one
/// there, or its argument is not bound.
fn put_there(f: &Json, key: &str, node: Id, all: &skills::form_runner::Args) -> Option<Id> {
    let effects = f.get("effects").and_then(Json::arr)?;
    let what = effects
        .iter()
        .filter(|e| {
            e.get("change").and_then(Json::str) == Some("reparent")
                && e.get("into").and_then(|i| i.get("arg")).and_then(Json::str) == Some(key)
        })
        .find_map(|e| e.get("what"))?;
    if what.str() == Some("this") {
        return Some(node);
    }
    match all.get(what.get("arg")?.str()?)? {
        skills::form_runner::Arg::Node(thing) => Some(*thing),
        _ => None,
    }
}

/// Whether slot `slot` of `on` would refuse the thing `around` is of at the put ([`Around::refused`], over the rules the
/// put itself asks, [`sim::forms::Forms::rules`]; #8809): by kind, or a thing with solids into fixed ground; else whether
/// none of its places is free ([`Around::full`]), or something loose lies where it goes ([`Around::blocked`]). So a place
/// the world chooses is never one the put refuses. Never for no thing.
fn refused_there(
    around: Option<&Around>,
    by: sim::forms::amounts::Asks,
    on: Id,
    slot: u64,
) -> Option<Shut> {
    let around = around?;
    if around.refused(on, slot).is_some() {
        return Some(Shut::Unfit);
    }
    if around.full(on, slot) {
        return Some(Shut::Full);
    }
    around.blocked(by, on, slot).map(|_| Shut::Blocked)
}

/// #8809: a place the caller names for argument `key` that would refuse `thing` at the put, refused before any walk by
/// the put's own question ([`refused_there`]), after [`other_refused`] so a place kept from the Soul is never described:
/// `child-not-admitted` with what the slot takes, `solid-into-slot`, or `place-blocked`.
#[allow(clippy::too_many_arguments)]
fn named_refused(
    tree: &Tree,
    kinds: &Json,
    rules: &replica::tree::Rules,
    by: sim::forms::amounts::Asks,
    key: &str,
    thing: Id,
    on: Id,
    slot: u64,
) -> Option<Refusal> {
    let show = replica::world_model::show;
    let no = sim::forms::amounts::place_takes(tree, rules, thing, on, slot)
        .or_else(|| sim::forms::amounts::place_blocked(tree, rules, by, thing, on, slot))?;
    let rest = match no.name {
        "child-not-admitted" => no
            .detail
            .split_once("; ")
            .map_or(no.detail.as_str(), |(_, r)| r),
        _ => return Some(refusal(no.name, format!("{key}: {}", no.detail))),
    };
    let place = slot_name(tree, kinds, on, slot).unwrap_or_else(|| format!("slot {slot}"));
    Some(refusal(
        no.name,
        format!(
            "{key}: {place} of {} does not take {}; {rest}",
            show(on),
            show(thing)
        ),
    ))
}

/// Where a left-out slot argument's places are ranked from, in the zone's frame: the act's node (`anchor` `this`), at
/// `node_at` when given ([`node_where`], #8990), else the body, at `body_at`.
fn slot_anchor(
    tree: &Tree,
    take: &Json,
    node: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
) -> Option<Vec3> {
    match take
        .get("select")
        .and_then(|s| s.get("anchor"))
        .and_then(Json::str)
    {
        Some("this") => node_at.or_else(|| world_at(tree, node)),
        _ => body_at,
    }
}

/// A point of `thing`, mm in its frame, in the zone's frame, µm, at world time `now` (#9075: a thing on a course of its
/// own where its course has it then, [`carried_when`]).
fn carried_mm(tree: &Tree, thing: Id, p: [i64; 3], now: Micros) -> Option<Vec3> {
    let micro = |v: i64| v.checked_mul(1000);
    carried_when(
        tree,
        Some(thing),
        Vec3::new(micro(p[0])?, micro(p[1])?, micro(p[2])?),
        Some(now),
    )
}

/// The slot of `entry` a left-out slot argument `take` ([`selects_thing_slot`]) is given (#7196): among the slots
/// that admit things, are among its choices ([`a_choice`]) and are not `full`, the one its selector ranks, by each
/// slot's own point in mm of the thing's frame (where the thing goes; a rack's stands share one stand point),
/// measured by `far` (squared, from the anchor; unmeasured ranked after, ties by slot number). None when none is free.
fn thing_slot_pick(
    entry: &Json,
    take: &Json,
    full: &dyn Fn(u64) -> bool,
    far: &dyn Fn([i64; 3]) -> Option<i128>,
) -> Option<String> {
    let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    let select = take.get("select");
    let mm = |v: Option<&Json>| -> Option<[i64; 3]> {
        let a = v?.arr()?;
        let n = |i: usize| match a.get(i) {
            Some(Json::Int(x)) => i64::try_from(*x).ok(),
            _ => None,
        };
        Some([n(0)?, n(1)?, n(2)?])
    };
    let mut free: Vec<(Option<i128>, u64, &str)> = thing_slots(entry, take)
        .filter(|slot| !full(*slot))
        .filter_map(|slot| {
            let (name, d) = names.get(usize::try_from(slot).ok()? - 1)?;
            // By the slot's own point, where the thing goes: a rack's stands share one stand point.
            Some((mm(d.get("at_mm")).and_then(far), slot, name.as_str()))
        })
        .collect();
    let furthest = select.and_then(|s| s.get("order")).and_then(Json::str) == Some("furthest");
    free.sort_by_key(|(d, slot, _)| {
        let d = match (d, furthest) {
            (Some(d), false) => *d,
            (Some(d), true) => -*d,
            (None, _) => i128::MAX,
        };
        (d, *slot)
    });
    let at = match select.and_then(|s| s.get("rank")) {
        Some(Json::Int(r)) => usize::try_from(*r).ok()?.checked_sub(1)?,
        Some(Json::Str(l)) if l == "last" => free.len().checked_sub(1)?,
        _ => 0,
    };
    free.get(at).map(|(_, _, name)| (*name).to_owned())
}

/// The event of the entry a form's timer the world refused writes (#3991): on the timer's thing, at its due time,
/// changing nothing. Its fields: 1 the timer, 2 the refusal's name (a need's reason, `thing-missing`, a binder's),
/// 3 the form, 4 the refusal's detail.
pub const TIMER_REFUSED: &str = "souls:timer-refused";

fn timer_refused(t: &Timer, node: Id, form: &str, e: &Refusal) -> Effect {
    let text = |s: &str| replica::encode::Value::Bytes(s.as_bytes().to_vec());
    Effect {
        envelope: replica::effects::Envelope {
            sequence: 0,
            at: t.due,
            cause: replica::effects::Cause::World,
            actor: Actor::World,
            audience: replica::world_model::Audience::Everyone,
            node,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![replica::effects::Event {
            name: Name::new(TIMER_REFUSED).unwrap_or_else(|| unreachable!("a name")),
            fields: BTreeMap::from([
                (1, t.id.to_value()),
                (2, text(e.name)),
                (3, text(form)),
                (4, text(&e.detail)),
            ]),
            changes: Vec::new(),
            rest: replica::effects::Rest::new(),
        }]),
        rest: replica::effects::Rest::new(),
    }
}

fn name(t: &'static str) -> Name {
    Name::new(t).unwrap_or_else(|| unreachable!("a literal name"))
}

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// A `thing-missing` refusal's words (#8531): the thing the act named is not in the world (eaten, cut up or removed
/// since it was seen, or an id that never was), by its short id, which the client names, and the way on.
pub(crate) fn gone_words(node: Id) -> String {
    format!(
        "{} is not in the world as you see it (gone since it was seen, out of sight, or never was); next: find one like it, then ask again",
        replica::world_model::show(node)
    )
}

/// `place.none-free` for the places `key` names, with its next step (E16): the only seat, taken, is not a dead end.
fn none_free_refusal(key: &str) -> Refusal {
    refusal(
        sim::commit::bind::NONE_FREE,
        format!("{key}; next: wait until one is free, or ask for another place"),
    )
}

/// `child-not-admitted`, the name the write refuses a thing with solids by, before any walk: no place of `on` that argument `key` may
/// choose takes `thing`, free or not (#8745).
fn none_takes_refusal(key: &str, thing: Id, on: Id) -> Refusal {
    let show = replica::world_model::show;
    refusal(
        "child-not-admitted",
        format!(
            "{key}: no place of {} takes {}; next: put it somewhere else, or ask with a thing one of them takes",
            show(on),
            show(thing)
        ),
    )
}

/// A walker's ask for its way (C21): the node it stands on, where it stands, the corner it aims at and its leg's end,
/// and how much of its whole way is left, µm, where it keeps a line there.
type Way = (Id, [i64; 2], [i64; 2], [i64; 2], Option<i64>);

/// One way a form asked for: its cursor, and which of its questions.
pub(crate) type WayAsked = (FormKey, u64);

/// The current request for each exact form cursor. A new payload or map gets a new generation.
#[derive(Default)]
struct Planning {
    generation: u64,
    current: BTreeMap<FormKey, (FormQuestion, Arc<Versions>)>,
    answers: BTreeMap<FormKey, FormAnswer>,
    queued: BTreeMap<FormKey, FormQuestion>,
    /// How many maps in a row went by before the answer (#10418). None: not one.
    lost: BTreeMap<FormKey, usize>,
    /// The places of its thing that no way led to for a walk that goes there ([`Sight::place_ring`]): the next one is tried.
    tried: BTreeMap<FormKey, Vec<Vec3>>,
}

/// How many maps in a row may go by before a way is found, at most, before the next one waits for it (#10418).
const WAY_LOST_MOST: usize = 10;

impl Planning {
    fn keep(&mut self, context: &BTreeMap<Id, (Id, usize, usize)>) {
        self.current
            .retain(|k, _| context.get(&k.body) == Some(&(k.intent, k.stage, k.step)));
        self.answers.retain(|k, _| self.current.contains_key(k));
        self.queued.retain(|k, _| self.current.contains_key(k));
        self.lost.retain(|k, _| self.current.contains_key(k));
        self.tried
            .retain(|k, _| context.get(&k.body) == Some(&(k.intent, k.stage, k.step)));
    }

    /// The places tried in vain for the walk of `body` in progress.
    fn tried(&self, body: Id) -> &[Vec3] {
        let of = self.tried.iter().find(|(k, _)| k.body == body);
        of.map_or(&[], |(_, t)| t)
    }

    fn receive(&mut self, answers: BTreeMap<FormKey, FormAnswer>) {
        for (key, a) in answers {
            if self
                .current
                .get(&key)
                .is_some_and(|(q, map)| q.generation == a.generation && Arc::ptr_eq(map, &a.map))
            {
                self.answers.insert(key, a);
            }
        }
    }

    /// The ways asked for on `map` and not found yet, of those that [`WAY_LOST_MOST`] maps in a row left without an
    /// answer. One left over from another map is asked no more: it would be asked again on this one.
    fn asked(&self, map: &Arc<Versions>) -> Vec<WayAsked> {
        let waits = |(k, (_, m)): &(&FormKey, &(FormQuestion, Arc<Versions>))| {
            let lost = self.lost.get(*k).is_some_and(|n| *n >= WAY_LOST_MOST);
            lost && Arc::ptr_eq(m, map) && !self.answers.contains_key(*k)
        };
        let open = self.current.iter().filter(waits);
        open.map(|(k, (q, _))| (*k, q.generation)).collect()
    }

    /// Those of `ways` that are not found yet have had their time: what they lost is counted anew, so that a way that
    /// takes long to find holds up one map in [`WAY_LOST_MOST`], not each of them.
    fn late(&mut self, ways: &[WayAsked]) {
        for way in ways {
            if self.waits(way) {
                self.lost.remove(&way.0);
            }
        }
    }

    /// Whether `way` is asked for still, and not found.
    fn waits(&self, (key, generation): &WayAsked) -> bool {
        let same = |(q, _): &(FormQuestion, _)| q.generation == *generation;
        self.current.get(key).is_some_and(same) && !self.answers.contains_key(key)
    }

    fn answer(&self, key: &FormKey, map: &Arc<Versions>) -> Option<&FormResult> {
        let (q, current_map) = self.current.get(key)?;
        let a = self.answers.get(key)?;
        (q.generation == a.generation && Arc::ptr_eq(current_map, map) && Arc::ptr_eq(&a.map, map))
            .then_some(&a.result)
    }

    /// A line answer is one-shot, like the ordinary planner's Found batch. Keeping it after use would reinstall
    /// the same partial/blocked line instead of asking for a new search. Duplicate late batches are then ignored.
    fn line(
        &mut self,
        key: FormKey,
        body: Moved,
        to: Vec3,
        map: &Arc<Versions>,
    ) -> Option<Result<sim::walk::town::Line, Refusal>> {
        let matches = self.current.get(&key).is_some_and(|(q, _)| {
            same_asker(&q.query, &q.body, &body) && q.query == (FormQuery::Line { to })
        });
        let answer = self.answer(&key, map).cloned();
        if answer.is_some() {
            self.current.remove(&key);
            self.answers.remove(&key);
            self.queued.remove(&key);
        }
        match answer {
            Some(FormResult::Line(line)) if matches => Some(line),
            _ => None,
        }
    }

    fn ask(
        &mut self,
        key: FormKey,
        body: Moved,
        query: FormQuery,
        map: &Arc<Versions>,
    ) -> Option<FormResult> {
        let unchanged = self.current.get(&key).is_some_and(|(q, m)| {
            same_asker(&q.query, &q.body, &body)
                && same_question(&q.query, &query)
                && Arc::ptr_eq(m, map)
        });
        if !unchanged {
            match self.current.get(&key) {
                Some((_, m)) if Arc::ptr_eq(m, map) => {}
                Some(_) => *self.lost.entry(key).or_default() += 1,
                None => _ = self.lost.remove(&key),
            }
            self.generation += 1;
            let q = FormQuestion {
                key,
                generation: self.generation,
                body,
                query,
            };
            self.current.insert(key, (q, Arc::clone(map)));
            self.answers.remove(&key);
        }
        if let Some(answer) = self.answer(&key, map).cloned() {
            self.lost.remove(&key);
            return Some(answer);
        }
        self.queued.insert(key, self.current[&key].0.clone());
        None
    }
}

/// Whether a question asked for `asked` still stands for the body as it is now (S11). A walk's place and legs are
/// asked for the body exactly as it stood. A line is asked for a walker on its way, and a walker waiting for one is
/// still pushed along by those round it: its line stands while it is on the same floor, and the line it gets is the
/// planner's from where it was, which it follows from where it is, or asks again when pushed off it
/// (`Town::corner_planned`). Asked again for each new pose, a jostled walker's line was never the current one when it
/// came back, and the walker waited for it, standing, for as long as the crowd round it moved.
fn same_asker(query: &FormQuery, asked: &Moved, now: &Moved) -> bool {
    match query {
        FormQuery::Line { .. } => sim::walk::node_of(asked) == sim::walk::node_of(now),
        FormQuery::Walk { .. } => asked == now,
    }
}

/// The still body `now` for the question that follows `previous` ([`FormQuery::Walk`]'s `around`): the question changes
/// for it at most once. When it has gone, or another stands there, the ordinary way is asked and stays asked until its
/// answer is taken, however people come and go.
fn keep_around(previous: Option<&FormQuery>, now: (Vec3, i64)) -> Option<Box<(Vec3, i64)>> {
    if let Some(FormQuery::Walk { around, .. }) = previous
        && around.as_deref() != Some(&now)
    {
        return None;
    }
    Some(Box::new(now))
}

/// Whether `now` asks what `asked` asked. Where the others about a taken stand point rest may have changed since: the
/// walk is planned past them as they were when it was asked, and looked at once more where it ends
/// ([`Sight::kept_off`]).
fn same_question(asked: &FormQuery, now: &FormQuery) -> bool {
    let mut now = now.clone();
    if let FormQuery::Walk { taken: Some(n), .. } = &mut now
        && let FormQuery::Walk { taken: Some(a), .. } = asked
    {
        n.rests.clone_from(&a.rests);
    }
    now == *asked
}

/// The run's cursor its things made where its body stands are asked for (#6520): the body, its intent, its stage and
/// its step (the one past its last: its steps are done).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MakeKey {
    pub body: Id,
    pub intent: Id,
    pub stage: usize,
    pub step: usize,
}

/// One cursor's ask for its places: the pose its body stood in when it was planned, the kinds in order, whether it is
/// the second ask (the body was moved off the first), and whether it is on its way to the checker.
struct MakeAsked {
    pose: replica::pose::Pose,
    kinds: Vec<Name>,
    again: bool,
    sent: bool,
}

/// Forms' things made where the body stands (#6520), between a runner's ask and the tick its answer is judged at:
/// asked (each sent once to the edit checker's thread by the clock, `crate::answers`), back from the checker, and
/// judged, kept for the runner's next ask.
#[derive(Default)]
struct Makes {
    asked: BTreeMap<MakeKey, MakeAsked>,
    back: Vec<(MakeKey, R<crate::setdown::CheckedMakes>)>,
    ready: BTreeMap<MakeKey, MakePlan>,
}

/// What a plan back from the edit checker comes to at the tick (#6520): ask again from this pose, or the runner's
/// answer.
#[derive(Debug, PartialEq)]
pub enum Judged {
    Again(replica::pose::Pose),
    Plan(MakePlan),
}

/// Judges a plan made with the body at `asked` (the second ask's when `again`) as the bodies stand now: the body
/// `now` (`None`: gone, `intent.no-body`), and `moving`, the bodies the controller holds (`None` in a world without
/// them). Moved off its pose by more than a walk's [`skills::route::AT_GOAL`], or onto another node, the body is asked
/// for once more, and a second miss is `setdown.no-room`. Else the checker's refusal, or G2's kept guard judging the
/// bodies now (lookups only), is the answer by name; safe, the places in the order asked.
pub fn judge_made(
    asked: replica::pose::Pose,
    again: bool,
    now: Option<replica::pose::Pose>,
    checked: R<crate::setdown::CheckedMakes>,
    moving: Option<&[sim::edit::safety::Who]>,
) -> Judged {
    let Some(now) = now else {
        return Judged::Plan(MakePlan::Refused(name("intent.no-body"), NO_BODY.into()));
    };
    let (a, b) = (asked.position, now.position);
    let (dx, dz) = (i128::from(a.x - b.x), i128::from(a.z - b.z));
    let tol = i128::from(skills::route::AT_GOAL);
    if now.frame != asked.frame || dx * dx + dz * dz > tol * tol {
        return match again {
            false => Judged::Again(now),
            true => Judged::Plan(MakePlan::Refused(name("setdown.no-room"), MOVED_OFF.into())),
        };
    }
    let placed = checked.and_then(|c| {
        let judged = match moving {
            Some(m) => crate::buildsafe::judged(c.souls, m),
            None => c.souls,
        };
        crate::setdown::verdict(&c.guard.judge(&judged))?;
        Ok(c.made)
    });
    Judged::Plan(match placed {
        Ok(made) => MakePlan::Places(
            made.into_iter()
                .map(|m| replica::host::Made {
                    node: m.node,
                    kind: m.kind,
                    parent: m.parent,
                    pose: m.pose,
                    fields: m.fields,
                })
                .collect(),
        ),
        Err(r) => MakePlan::Refused(
            Name::new(r.name).unwrap_or_else(|| name("setdown.no-room")),
            r.detail,
        ),
    })
}

/// A make plan's words when the body is not in the world's view (#7192).
const NO_BODY: &str = "the body is not where the world sees bodies now; try again once it stands";
/// A make plan's words when the body moved off where its things were planned, twice (#7192).
const MOVED_OFF: &str =
    "the body moved off where its things were planned; try again standing still";

/// The pure reach measures, shared with the run gate's world (0.135 E19).
pub use sim::reach::BELOW_FEET;
use sim::reach::{flat, off_height, um, with_height};

pub use sim::reach::{AT_ARG, AT_SELF};

/// Whether `form` of `entry` (as [`targets`] binds it: a move at its thing argument is `at` [`AT_ARG`]) has a move
/// step made toward a thing argument (`"toward": {"arg": ..}`): its body faces that thing as the move begins.
fn moves_toward(entry: &Json, form: &str) -> bool {
    entry
        .get("forms")
        .and_then(|f| f.get(form))
        .and_then(|f| f.get("steps"))
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .any(|s| {
            s.get("step").and_then(Json::str) == Some("move")
                && s.get("at").is_none_or(|a| a.str() == Some(AT_ARG))
                && s.get("toward").and_then(|t| t.get("arg")).is_some()
        })
}
use sim::reach::{obj_mut, targets};

/// #11276: the thing argument that says where to, when `form` is the one `entry`'s vehicle names as its steer: what its
/// move is made toward. `None` for any other form, and for a steer that takes no such thing.
fn steers_to<'a>(entry: &'a Json, form: &str) -> Option<&'a str> {
    let steer = entry.get("vehicle")?.get("steer").and_then(Json::str);
    let steps = entry.get("forms")?.get(form)?.get("steps")?.arr()?;
    (steer == Some(form)).then_some(())?;
    (steps.iter())
        .find_map(|s| s.get("toward")?.get("arg"))
        .and_then(Json::str)
}

/// #11276: what the engine's steer of `vehicle`, whose entry is `entry`, is asked with to come beside `to`, a thing or
/// a body with its pose, where that is at `now`: a point in the frame the vehicle moves in, short of it on the side the
/// vehicle is on by half the thing's size, half the vehicle's and a metre, and that a place near it will do, for a thing
/// may take up that point too.
///
/// - One that is as near as that already is asked to where it is; one that is over the thing itself (a boat on a lake)
///   to its middle.
/// - A thing drawn as a line or an outline (a road, a shore, the sea) stands at its parent's origin: it is steered to
///   the nearest of its own shape, as a walk to it goes ([`nearest_on_drawn_shape`]), and from inside to its middle.
///
/// `None` when either is nowhere.
fn steer_point(
    tree: &Tree,
    kinds: &Json,
    (vehicle, entry): (Id, &Json),
    (to, pose): (Id, Option<&replica::pose::Pose>),
    now: Micros,
) -> Option<BTreeMap<u64, replica::encode::Value>> {
    use replica::encode::Value;
    use replica::sky::int;
    let here = node_where(tree, kinds, vehicle, now)?;
    let thing = tree.handle(to).and_then(|h| tree.node(h));
    let on_shape = thing.as_ref().and_then(|n| {
        let frame = n.parent()?;
        let q = into_frame(tree, frame, here, now)?;
        let near = nearest_on_drawn_shape(n, [q.x, q.z])?;
        let over = (near.x, near.z) == (q.x, q.z);
        let at = over.then(|| outline_middle(n)).flatten().unwrap_or(near);
        carried_when(tree, Some(frame), at, Some(now))
    });
    let (at, own) = match (pose, on_shape) {
        (Some(_), _) => (body_where(tree, kinds, to, pose, now)?, 0),
        (None, Some(at)) => (at, 0),
        (None, None) => {
            let own = (thing.as_ref()).and_then(|n| entry_in(kinds, tree, n));
            (
                node_where(tree, kinds, to, now)?,
                own.map_or(0, |e| half_um(&e)),
            )
        }
    };
    let ground = tree.node(tree.handle(vehicle)?)?.parent();
    let there = |p: Vec3| ground.map_or(Some(p), |g| into_frame(tree, g, p, now));
    let (at, here) = (there(at)?, there(here)?);
    let (dx, dz) = (i128::from(here.x - at.x), i128::from(here.z - at.z));
    let far = (dx * dx + dz * dz).isqrt().max(1);
    let own = Some(i128::from(own)).filter(|o| far > *o).unwrap_or(0);
    let short = (own + i128::from(half_um(entry) + 1_000_000)).min(far);
    let beside = |at: i64, d: i128| Some(int(at + i64::try_from(d * short / far).ok()?));
    let near = sim::courses::driven::Stand::ABOUT;
    Some(BTreeMap::from([
        (1, Value::Array(vec![beside(at.x, dx)?, beside(at.z, dz)?])),
        (2, int(near)),
    ]))
}

/// The middle of the box round thing `n`'s outline, µm in its parent's frame.
fn outline_middle(n: &replica::tree::NodeRef<'_>) -> Option<Vec3> {
    let ring = n.fields().get(&import_eden::F_OUTLINE).and_then(drawn)?;
    let mid = |k: usize| {
        let (least, most) = (
            ring.iter().map(|p| p[k]).min()?,
            ring.iter().map(|p| p[k]).max()?,
        );
        Some(least + (most - least) / 2)
    };
    Some(Vec3::new(mid(0)?, 0, mid(1)?))
}

/// `kinds` (entries by kind) with each form's `create` kind written as `pinned` names it (`<kind>@<hash>`), where it
/// pins one; any other is left as it is, and its make is refused by name (`name-not-pinned`). A world's kinds are its
/// header's and those a release added since, which its start gives (`serve`'s `added_pins`).
pub fn pin_made(kinds: Json, pinned: &[Name]) -> Json {
    let pin = |k: &str| {
        pinned
            .iter()
            .find(|n| plain(n) == k)
            .map(|n| n.as_str().to_owned())
    };
    let Json::Obj(entries) = kinds else {
        return kinds;
    };
    Json::Obj(
        entries
            .into_iter()
            .map(|(name, mut entry)| {
                for word in replica::kinds::reactions::take_in(&mut entry) {
                    eprintln!("worldd: {name}: {word} is left out: this version does not run it");
                }
                if let Some(Json::Obj(forms)) = obj_mut(&mut entry, "forms") {
                    for (_, f) in forms.iter_mut() {
                        if let Some(Json::Arr(effects)) = obj_mut(f, "effects") {
                            for e in effects.iter_mut() {
                                let made = (e.get("change").and_then(Json::str) == Some("create"))
                                    .then(|| e.get("kind").and_then(Json::str).and_then(pin))
                                    .flatten();
                                if let (Some(p), Json::Obj(o)) = (made, e) {
                                    for (k, v) in o.iter_mut() {
                                        if k == "kind" {
                                            *v = Json::s(&p);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                (name, entry)
            })
            .collect(),
    )
}

/// An intent's whole-number arguments split for `form` of `entry`: those it `takes` as an `int` or a `duration` (a
/// count, a start time) as values, the rest as slot numbers (#3703).
fn numbers(
    entry: &Json,
    form: &str,
    given: &BTreeMap<String, u64>,
) -> (skills::form_runner::Args, BTreeMap<String, u64>) {
    let takes = |k: &str| {
        entry
            .get("forms")
            .and_then(|f| f.get(form))
            .and_then(|f| f.get("takes"))
            .and_then(|t| t.get(k))
            .and_then(|t| t.get("type"))
            .and_then(Json::str)
    };
    let (mut counts, mut slots) = (skills::form_runner::Args::new(), BTreeMap::new());
    for (k, &n) in given {
        match (takes(k), i64::try_from(n)) {
            (Some("count" | "int" | "duration"), Ok(v)) => {
                drop(counts.insert(k.clone(), skills::form_runner::Arg::Int(v)))
            }
            _ => drop(slots.insert(k.clone(), n)),
        }
    }
    (counts, slots)
}

/// A form's arguments, from its intent: things by id (F4), slots of the node by number (C12).
#[derive(Clone, Debug, Default)]
pub struct Args {
    pub things: BTreeMap<String, Id>,
    pub slots: BTreeMap<String, u64>,
    /// Value arguments (C24): a value by name, words by their reference, as a set's `{"arg": a}` reads them (F14).
    pub values: skills::form_runner::Args,
}

/// The bodies as a [`Sight`] sees them: each body as the controller has it, those carried across a link now, and
/// each body's build. Built once for a batch of form starts in which no body moves ([`Acts::hold_sight`], S10).
type Held = (
    Arc<BTreeMap<Id, Moved>>,
    Arc<BTreeSet<Id>>,
    Arc<BTreeMap<Id, Build>>,
);

trait HeldOf {
    fn of(controller: &Controller) -> Held;
}

impl HeldOf for Held {
    fn of(controller: &Controller) -> Held {
        (
            Arc::new(
                controller
                    .ids()
                    .filter_map(|id| controller.body(id).map(|b| (id, *b)))
                    .collect(),
            ),
            Arc::new(
                controller
                    .bodies()
                    .filter(|b| controller.carrying(b.id).is_some())
                    .map(|b| b.id)
                    .collect(),
            ),
            Arc::new(
                controller
                    .ids()
                    .filter_map(|id| controller.build(id).map(|build| (id, build)))
                    .collect(),
            ),
        )
    }
}

/// The forms in progress, and what they reach that the bodies do not hold.
/// #5883 review: the place of the slot `to` (a thing's standing slot of several places) each of its `walkers` (body and run
/// step, by body id) walks to, as `(walker, place)`. A walker keeps the place `aims` gave it while that place is
/// `free`: its walk's route is fixed when the walk begins, so a later join or a leave never moves its aim, and no two
/// walkers are sent to one place. A new walker is given the lowest free place no other walker is given and no other
/// body stands on and that would take it by the hand-in's rule (`skip(place, walker)` says no to the rest, #8492); none
/// when there is no such place (its walk then aims as before at the seat). The same for the same inputs.
pub(crate) fn aim_places(
    aims: &mut BTreeMap<(Id, usize), (Id, u64, u32)>,
    to: (Id, u64),
    walkers: &[(Id, usize)],
    free: &[u32],
    skip: &dyn Fn(u32, Id) -> bool,
) -> Vec<((Id, usize), u32)> {
    let kept = |w: &(Id, usize), aims: &BTreeMap<(Id, usize), (Id, u64, u32)>| {
        aims.get(w)
            .filter(|&&(n, s, k)| (n, s) == to && free.contains(&k))
            .map(|a| a.2)
    };
    let mut given: BTreeSet<u32> = walkers.iter().filter_map(|w| kept(w, aims)).collect();
    let mut out = Vec::new();
    for w in walkers {
        let k = match kept(w, aims) {
            Some(k) => k,
            None => {
                let Some(&k) = free.iter().find(|&&k| !given.contains(&k) && !skip(k, w.0)) else {
                    continue;
                };
                given.insert(k);
                aims.insert(*w, (to.0, to.1, k));
                k
            }
        };
        out.push((*w, k));
    }
    out
}

pub struct Acts {
    /// #8354: the parts the world has turned whose drawn turn is not over, handed to the bodies each tick so a walk
    /// never ends where one is still being drawn.
    turning: crate::swing::Turning,
    /// #11383: the doors that open for whoever walks through.
    passing: crate::passing::Passing,
    /// The world has an off-clock map checker for form effects (#7820).
    pub defer_solids: bool,
    pub forms: Forms,
    /// What stood reserved as the world started, until its first tick's forms are written ([`Acts::freed`]).
    left: Vec<(Id, Id)>,
    /// The world's entries by kind (`souls-entry/1`).
    kinds: Arc<Json>,
    /// The closed kinds of those entries, read once.
    closed: Arc<Closed>,
    due: DueList,
    mint: Minter,
    moves: Moves,
    library: Vec<Move>,
    /// A controller for a world with no bodies: a form there may only have no steps.
    own: Controller,
    /// Each run's intent.
    runs: BTreeMap<RunId, Id>,
    /// #8122: each run's act, by its intent, that its end may name to everyone ([`Acts::tellable`]).
    told: BTreeMap<Id, ToldAct>,
    /// #9767: the seat each run's act was given of several equally near, by its intent ([`Acts::given_seat`]).
    evenly: BTreeMap<Id, (Id, u64)>,
    /// #11753: the words of the acts just asked that were done as they started, their wish being true already, by intent
    /// ([`Acts::needless`]).
    needless: BTreeMap<Id, String>,
    /// #11753: what each run that only moves amounts is asked of, by its intent: the thing, the form and its arguments, for
    /// the words of one that finds its source empty as it lands ([`Acts::stocked_since`]).
    sources: BTreeMap<Id, (Id, String, skills::form_runner::Args)>,
    /// #11276: the acts just started that are a vehicle's own steer, by intent: the vehicle and where to, as the
    /// engine's steer reads it ([`Acts::steers`]).
    steers: BTreeMap<Id, Steered>,
    /// Whether all the acts of a kind are everyone's ([`everyones`]), by the kind's full name and its entry's.
    everyones: BTreeMap<(String, String), bool>,
    /// The thing argument each body's run moves at or toward (C23).
    toward: BTreeMap<Id, Id>,
    /// The forms' timers (C24) pending on the due list, by id: each starts its form on its node when it fires.
    timers: BTreeMap<Id, (Id, Name)>,
    /// Each timer's run still going, by the timer's id: the timer and its form, so entries of the run the world
    /// refuses to write are named on its thing ([`Acts::timer_unwritten`]).
    timer_runs: BTreeMap<Id, (Timer, String)>,
    /// Each form a timer started in the last tick, by the timer's id: its run, or its refusal by name (C24). Emptied at
    /// each tick's start (#3991), so it holds one tick's timers however long the world runs; a refusal is also written
    /// to the log as a [`TIMER_REFUSED`] entry on the timer's thing, where Souls and the page read it.
    pub fired: Vec<(Id, R<Asked>)>,
    /// The form's walks watched for progress (C21).
    watch: Watch,
    /// The form walks still bodies were stepped aside for (0.133 N1, A2-3's rule): the body and its run's step, once.
    made_way: BTreeSet<(Id, usize)>,
    /// The way each form's walker came (#9248): its run, its node, and the points it walked through there, oldest first.
    came: BTreeMap<Id, (RunId, Id, Vec<[i64; 2]>)>,
    /// Each form's walk's line as it last asked for it (#9344): its node, the corner it aimed at and its leg's end.
    lines: BTreeMap<Id, (Id, [i64; 2], [i64; 2])>,
    /// Who stood on the line of a body whose walk stopped short and whose act was refused for it (#9344), in words.
    held_short: BTreeMap<Id, String>,
    /// What blocked each body whose walk ended [`BLOCKED`], until its run's ending is read.
    blocked: BTreeMap<Id, String>,
    /// Those of them whose walk was the run's approach, and the intents whose runs ended so at the last
    /// [`Acts::ended`] with nothing of them written ([`Acts::stopped_short`], #8276).
    approached: BTreeSet<Id>,
    short: BTreeSet<Id>,
    /// What the refused runs of the last [`Acts::ended`] stated beside their words, by intent ([`Acts::stated`], #9480).
    stated: BTreeMap<Id, sim::forms::Stated>,
    /// The Soul's own walk (its driver) each body's run started beside (#4171): a point or a look while walking. Only
    /// a walk sent after the run leaves it (intents rule 10); the walk it started beside goes on with it.
    beside: BTreeMap<Id, Driver>,
    planning: RefCell<Planning>,
    /// The forms' things made where the body stands, asked and answered (#6520).
    makes: RefCell<Makes>,
    /// #5883 review: the place of a standing slot of several places each walker to it is given ([`aim_places`]), by
    /// the walker and its run's step: the seat (thing, slot) and the place, kept for the whole walk.
    aims: BTreeMap<(Id, usize), (Id, u64, u32)>,
    /// The place each walk to be at a large thing ends by ([`Sight::place_ring`]).
    by_place: BTreeMap<Id, ByPlace>,
    /// The code hatches' modules this world ships (F8, #3713), loaded and checked once, by their SHA-256 multihash.
    hatches: BTreeMap<Vec<u8>, replica::hatch::Loaded>,
    /// #11558: the world's own rule for what a Soul may do, if it has one ([`Acts::ruled_out`]).
    pub(crate) rule: Option<crate::addons::Own>,
    /// The zone's header, which the forms write a take or a put under: given again to forms read back at a restart.
    zone: replica::effects::Header,
    /// While a batch of starts holds the bodies ([`Acts::hold_sight`]): the snapshot every [`Sight`] of it reads, built
    /// at its first use.
    held: Option<Option<Held>>,
    /// While a batch of starts holds the bodies: the places `here` selectors read ([`Here`]), built at the first one.
    here: Option<Arc<OnceLock<Here>>>,
    /// Each body seated by a form on a seat of another thing, with the links that form made from it (E14b): held
    /// with the seat, so a body that leaves the seat by any act but a form of the tie's own thing ([`Acts::untie`])
    /// leaves them too.
    ties: BTreeMap<Id, Tie>,
    /// Ties a body's later form of another thing put in place of its own while it still held their seat (a dancer
    /// who goes to attend a lecture): each ends as [`Acts::ties`] do when the body leaves that seat.
    displaced: Vec<(Id, Tie)>,
    /// #9221: the links bodies hold only while about their thing.
    about: Vec<AboutLink>,
    /// #5774: the bodies the world is lifting out of a standing slot because their Soul is away
    /// ([`Acts::stood_away`]): such a body's standing hold ends its links when it leaves the slot, even by a form of
    /// the tie's own thing.
    away_stood: BTreeSet<Id>,
    /// #7028: each away Soul whose leave the world's write refused ([`Acts::away_leaves`]): since when it has been
    /// away, and how many times.
    away_refused: BTreeMap<Id, (Micros, u32)>,
    /// Whether [`Acts::ties`] was read from the world as it stands (a restart's seated bodies), once.
    tied: bool,
    /// Whether the forms' timers the tree holds were put back on the due list (#3991), once, at the first tick.
    timed: bool,
    /// The world's stocked containers (#4837, [`crate::stock`]): given again to forms read back at a restart.
    stocks: Arc<sim::forms::Stocks>,
    /// Every kind's timed fields' defaults, read from the entries (#6371): a form's `create` sets each on the made
    /// thing at its tick; given again to forms read back at a restart.
    timed_defaults: Arc<sim::timed::Defaults>,
    /// How often in a row each thing's timer was refused for what is in its way (#11564).
    again: BTreeMap<(Id, Name), u32>,
    /// The stocks that refill ([`crate::refill`]).
    refills: crate::refill::Refills,
    /// The things that begin something by themselves ([`crate::reacts`]).
    reacts: crate::reacts::Reacts,
    /// The forms of the world's things whose walk point no body reaches, as the start worked them out (#7365,
    /// [`crate::no_reach`]): such a form is refused by the reason's name before any walk.
    no_reach: Arc<crate::no_reach::NoReach>,
    /// #9046: the things whose place classes the edit checker judges again ([`Acts::places_sent`]), one set a job:
    /// until its job is back, a listing of one of them proved for every class may be stale.
    places_out: PlacesOut,
}

/// #8122: an act whose end may say which it was ([`Acts::tellable`]).
struct ToldAct {
    /// `namespace:form`, as an intent names it.
    verb: String,
    node: Id,
    /// The things its arguments name.
    with: Vec<Id>,
}

impl ToldAct {
    /// Form `form` of `entry`, a kind all of whose acts are everyone's, on `node`.
    fn of(entry: &Json, form: &str, node: Id, args: &skills::form_runner::Args) -> Option<ToldAct> {
        let ns = entry.get("kind")?.str()?.split(':').next()?;
        Some(ToldAct {
            verb: format!("{ns}:{form}"),
            node,
            with: args
                .values()
                .filter_map(|a| match a {
                    skills::form_runner::Arg::Node(id) | skills::form_runner::Arg::Slot(id, _) => {
                        Some(*id)
                    }
                    _ => None,
                })
                .collect(),
        })
    }

    /// Whether its thing and those its arguments name are kept from nobody: neither closed containers nor in one, shown to
    /// everyone, and not marked private. One gone from the tree is kept from nobody: it was there as the act began, when
    /// this was asked first, and a missing name would tell that the act took it.
    fn open(&self, tree: &Tree, closed: &Closed) -> bool {
        std::iter::once(&self.node).chain(&self.with).all(|id| {
            tree.handle(*id).is_none()
                || !closed.holds(tree, *id)
                    && crate::closed::shown_to_all(tree, *id)
                    && replica::who_may::ownership(tree, *id).is_none_or(|(_, private, _)| !private)
        })
    }
}

/// #8122: whether all the acts of `node`'s kind are everyone's (`replica::rules::open_to_all`), worked out once for each
/// kind: a world's entries do not change while it runs, and a creator's kind has its record's hash in its full name.
fn everyones(
    known: &mut BTreeMap<(String, String), bool>,
    kinds: &Json,
    tree: &Tree,
    node: Id,
    entry: &Json,
) -> bool {
    let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
        return false;
    };
    *known
        .entry((n.kind().as_str().to_owned(), entry_of(&n).to_owned()))
        .or_insert_with(|| replica::rules::open_to_all(kinds, entry))
}

mod free_ground;
mod leads;
pub(crate) use leads::told as told_where;
pub mod made_anew;
mod membership;
mod ways;

/// Who a body acts for: its Soul, or the body itself with none.
pub(crate) fn soul_of(tree: &Tree, body: Id) -> Id {
    tree.links_at(body)
        .iter()
        .find(|e| plain(tree.ty(e)) == "souls:body-of")
        .map_or(body, |e| e.other)
}

/// Whether form `form` of `entry` moves amounts from one thing to another and does nothing else (#11753).
fn moves_amounts(entry: &Json, form: &str) -> bool {
    let f = entry.get("forms").and_then(|f| f.get(form));
    let effects = f.and_then(|f| f.get("effects")).and_then(Json::arr);
    effects.is_some_and(|es| {
        !es.is_empty()
            && (es.iter()).all(|e| e.get("change").and_then(Json::str) == Some("transfer"))
    })
}

/// The moves a form's step may name: every move content declares, and the body's own (C23, [`crate::moves`]).
pub fn library() -> R<Vec<Move>> {
    crate::moves::library()
}

/// The driver of `body`'s walk under way (a gateway walk, the runner's), if it is walking.
fn walk_driver(b: &Bodies, body: Id) -> Option<Driver> {
    b.runner
        .runs
        .iter()
        .find(|r| r.body == body)
        .map(|r| r.driver)
}

/// The name of a node's Soul Actions entry ([`import_eden::entry_name`]): the entry it names, else its kind's.
fn entry_of<'a>(n: &'a replica::tree::NodeRef<'_>) -> &'a str {
    import_eden::entry_name(n.kind().as_str(), n.fields())
}

/// What a form does with things, as a rule of the world's own is told it ([`Acts::ruled_out`]).
#[derive(Default)]
struct Handled {
    /// How many it puts into the actor's hands, taken up or made there, and the first it takes.
    comes: usize,
    takes: Option<skills::form_runner::Of>,
    /// Whether it puts one into a slot.
    puts: bool,
}

/// What form `form` of `entry`, bound with `args`, does with things.
fn handled(entry: &Json, form: &str, args: &skills::form_runner::Args) -> Handled {
    use skills::form_runner::{Effect as Fx, Place};
    let mut out = Handled::default();
    let see = |e: &Fx| match e {
        Fx::Make {
            into: Place::Hand, ..
        } => out.comes += 1,
        Fx::Take { what } => {
            out.comes += 1;
            out.takes.get_or_insert(*what);
        }
        Fx::Put { .. } => out.puts = true,
        _ => {}
    };
    match sim::forms::bind_stages_with(entry, form, args) {
        Ok(Some(all)) => all.list.iter().flat_map(|s| &s.effects).for_each(see),
        _ => (skills::form_runner::bind_effects_args(entry, form, args).iter())
            .flatten()
            .for_each(see),
    }
    out
}

/// #8567: the `grip` points of each thing a form's bound `effects` put or take, read from its kind's entry
/// ([`entry_in`]), µm in its own frame, scaled as the thing is (`import_eden::F_SCALE`, parts per million): a hand
/// holds what it puts or takes by them (`sim::slots::hand_places::Grips`).
fn held_grips(
    kinds: &Json,
    tree: &Tree,
    effects: &[skills::form_runner::Effect],
) -> BTreeMap<Id, Vec<Vec3>> {
    use skills::form_runner::{Effect as Fx, Of};
    effects
        .iter()
        .filter_map(|e| match e {
            Fx::Put {
                what: Of::Node(t), ..
            }
            | Fx::Take { what: Of::Node(t) } => Some(*t),
            _ => None,
        })
        .filter_map(|t| {
            let n = tree.node(tree.handle(t)?)?;
            let entry = entry_posed(kinds, tree, &n)?;
            let ppm = match n.fields().get(&import_eden::F_SCALE) {
                Some(replica::encode::Value::Uint(u)) => i64::try_from(*u).unwrap_or(1_000_000),
                _ => 1_000_000,
            };
            let scaled = |v: i64| i64::try_from(i128::from(v) * i128::from(ppm) / 1_000_000).ok();
            let grips = sim::slots::hand_places::grips_of(&entry)
                .into_iter()
                .filter_map(|g| Some(Vec3::new(scaled(g.x)?, scaled(g.y)?, scaled(g.z)?)))
                .collect();
            Some((t, grips))
        })
        .collect()
}

/// A node's entry ([`entry_posed`]) with its places and points where they are on a thing of its size (#11544): whoever
/// walks to it, reaches for it or sits on it goes to where the thing is, not to where one as large as its kind would be.
pub(crate) fn entry_in<'a>(
    kinds: &'a Json,
    tree: &Tree,
    n: &replica::tree::NodeRef<'_>,
) -> Option<std::borrow::Cow<'a, Json>> {
    use replica::kinds::at_size;
    let entry = entry_posed(kinds, tree, n)?;
    let size = at_size::size_of(n.kind().as_str(), n.fields(), &entry);
    Some(at_size::at_size(&entry, size).map_or(entry, std::borrow::Cow::Owned))
}

/// A node's entry, its points where its kind has them at the kind's own size ([`entry_in`] has them at the thing's):
/// the world's entry for its kind (or the entry it names), else the record of a creator's kind the
/// world defines, read by the one loader (`replica::kinds::defined`, #3697), so a creator's forms run as content's do.
fn entry_posed<'a>(
    kinds: &'a Json,
    tree: &Tree,
    n: &replica::tree::NodeRef<'_>,
) -> Option<std::borrow::Cow<'a, Json>> {
    let entry = entry_as_written(kinds, tree, n)?;
    // #8300: a point on a moving part is where the part has carried it (a door's handle on its open leaf).
    let fields = n.fields();
    let posed = replica::kinds::parts::posed(&entry, &replica::kinds::parts::held(&entry, fields));
    Some(posed.map_or(entry, std::borrow::Cow::Owned))
}

/// A node's entry as its kind writes it: its points where they are with every moving part at rest ([`entry_in`] poses
/// them).
pub(crate) fn entry_as_written<'a>(
    kinds: &'a Json,
    tree: &Tree,
    n: &replica::tree::NodeRef<'_>,
) -> Option<std::borrow::Cow<'a, Json>> {
    kinds
        .get(entry_of(n))
        .map(std::borrow::Cow::Borrowed)
        .or_else(|| {
            replica::kinds::defined::entry_named(tree, n.kind().as_str())
                .map(std::borrow::Cow::Owned)
        })
}

/// #8300: how far from a move's point the places an approach clear of a swing may stand, mm: within a hand's reach of
/// it from a body's edge (a move's usual reach, 600 mm, and a standard body's radius, 280 mm).
const SWING_RINGS_MM: [i64; 3] = [500, 650, 800];
/// #8300: the turn between two such places on a ring, millidegrees.
const SWING_STEP_MDEG: i64 = 15_000;

/// The plain name (`namespace:name`) of a node's kind.
fn plain(kind: &Name) -> &str {
    let k = kind.as_str();
    k.split_once('@').map_or(k, |(p, _)| p)
}

/// The declared nearest-free seat form (#3573): `sit` (or `lie`: a bed's, a hammock's) taking one slot of this thing's
/// free slots nearest me, walked to and then sat or lain in. Its slot is bound by the form runner's pick (#3802); this
/// only recognises the shape, so a bare fixture sit or lie is routed through the form's own approach.
fn fixture_seat<'a>(entry: &'a Json, form: &str) -> Option<&'a str> {
    if !matches!(form, "sit" | "lie") {
        return None;
    }
    let f = entry.get("forms")?.get(form)?;
    let [(arg, take)] = f.get("takes")?.obj()? else {
        return None;
    };
    let select = take.get("select")?;
    if take.get("type")?.str()? != "slot"
        || select.obj()?.len() != 5
        || select.get("of")?.str()? != "free_slots"
        || select.get("in")?.str()? != "this"
        || select.get("anchor")?.str()? != "me"
        || select.get("order")?.str()? != "nearest"
        || !matches!(select.get("rank"), Some(Json::Int(1)))
    {
        return None;
    }
    let [walk, sit] = f.get("steps")?.arr()? else {
        return None;
    };
    (walk.get("step")?.str()? == "walk_to"
        && walk.get("point")?.get("arg")?.str()? == arg
        && sit.get("step")?.str()? == "sit"
        && sit.get("slot")?.get("arg")?.str()? == arg)
        .then_some(arg.as_str())
}

impl Acts {
    /// Whether slot `slot` of `thing` is not `body`'s to pick now, as a form's own pick skips it: held, or another run
    /// on its way to it (#4575), or its cabin away from the stop nearest to it (N14). A sit by kind binds by it (#3178).
    pub(crate) fn seat_reserved(
        &self,
        b: &Bodies,
        thing: Id,
        slot: u64,
        body: Id,
        now: Micros,
    ) -> bool {
        self.forms.seat_taken(&b.slots, thing, slot, body)
            || !(b.slots).at_stop(thing, slot, b.stands_by(body, thing), now)
    }

    /// Whether `id` is kept from the Soul of `body`: the one hiding rule every act asks ([`hidden_from`],
    /// [`Closed::sight`]), for the paths that start outside the form runner (#8901): a bare act word's list, a set-down,
    /// an engine act.
    pub(crate) fn hides_from(&self, tree: &Tree, id: Id, body: Id) -> bool {
        hidden_from(tree, &self.closed, id, body)
    }

    /// Whether form `form` of `this` only leaves it, or only puts down what `body` holds ([`sim::forms::lets_go`]).
    pub(crate) fn lets_go(&self, tree: &Tree, this: Id, body: Id, form: &str) -> bool {
        let n = tree.handle(this).and_then(|h| tree.node(h));
        n.and_then(|n| entry_in(&self.kinds, tree, &n))
            .is_some_and(|entry| sim::forms::lets_go(tree, this, body, &entry, form))
    }

    /// Whether an answer to `to` may name the body `id` ([`Closed::tells_of`]); else it says "somebody".
    fn tells_of(&self, tree: &Tree, id: Id, to: Id) -> bool {
        self.closed.tells_of(tree, id, Some(to))
    }

    /// #9143: how many may hold link `link` (its name on the tree, `<namespace>:<link>`) of the thing `thing`, by its
    /// kind's entry (`links.<link>.most`): what an order to wait in line for that role is checked against. None: the
    /// thing's entry has no such link.
    pub(crate) fn role_most(&self, tree: &Tree, thing: Id, link: &str) -> Option<u64> {
        let entry = entry_in(&self.kinds, tree, &tree.node(tree.handle(thing)?)?)?;
        let local = link.rsplit(':').next()?;
        if replica::audience::link_type(entry.get("kind")?.str()?, local) != link {
            return None;
        }
        match entry.get("links")?.get(local)?.get("most")? {
            Json::Int(m) => u64::try_from(*m).ok(),
            _ => None,
        }
    }

    /// #9143: whether form `verb` of the thing `thing` gives its actor link `link` (an effect `link` of that link
    /// `from` `actor`): the act that takes the role others wait in line for.
    pub(crate) fn takes_role(&self, tree: &Tree, thing: Id, verb: &str, link: &str) -> bool {
        let takes = || {
            let entry = entry_in(&self.kinds, tree, &tree.node(tree.handle(thing)?)?)?;
            let (form, local) = (verb.rsplit(':').next()?, link.rsplit(':').next()?);
            let effects = entry.get("forms")?.get(form)?.get("effects")?.arr()?;
            Some(effects.iter().any(|e| {
                e.get("change").and_then(Json::str) == Some("link")
                    && e.get("link").and_then(Json::str) == Some(local)
                    && e.get("from").and_then(Json::str) == Some("actor")
            }))
        };
        takes().unwrap_or(false)
    }

    /// #8833: whether the place to stand a refusal names may be told to the Soul of `body` ([`tells_stand`]).
    pub(crate) fn tells_stand(&self, tree: &Tree, p: &replica::effects::Place, body: Id) -> bool {
        tells_stand(tree, &self.closed, p, body)
    }

    /// The things of `tree` that offer `form` by the entry each goes by and `may` allows (not a body, not another's
    /// private thing), nearest the point `from` (in the root's frame) first, ties by id, each with its kind and its
    /// distance squared, µm²: where a bare act word goes (#7290). One pass over the tree, each entry read once. What
    /// `body` has in its hand comes before all ([`IN_HAND`]) for a form that needs its thing there, as a cup's `sip`
    /// does (#12045); for any other form it is passed over, so a bare `take` never means what is held already.
    pub(crate) fn offering(
        &self,
        tree: &Tree,
        form: &str,
        (body, from): (Id, Vec3),
        may: &dyn Fn(Id) -> bool,
    ) -> Vec<(i128, Id, String)> {
        let root = tree.root();
        // By entry and kind: whether it offers the form, and if so, whether the form needs its thing in the hand.
        let mut offers: BTreeMap<(String, String), Option<bool>> = BTreeMap::new();
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = tree.node(h) else { continue };
            let key = (entry_of(&n).to_owned(), n.kind().as_str().to_owned());
            let offered = match offers.get(&key) {
                Some(o) => *o,
                None => {
                    let o = entry_in(&self.kinds, tree, &n).and_then(|e| {
                        e.get("forms")
                            .and_then(|f| f.get(form))
                            .map(needs_itself_in_hand)
                    });
                    offers.insert(key, o);
                    o
                }
            };
            let Some(by_hand) = offered else { continue };
            if !may(n.id()) {
                continue;
            }
            // A hand is no slot of the body's own fields, so what is in it has no point in the root's frame.
            if n.parent() == Some(body) {
                if by_hand {
                    out.push((IN_HAND, n.id(), plain(n.kind()).to_owned()));
                }
                continue;
            }
            let Some(at) = xform_to(tree, h, root)
                .ok()
                .and_then(|x| x.point(Vec3::new(0, 0, 0)).ok())
            else {
                continue;
            };
            let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
            let gap = d(at.x, from.x) + d(at.y, from.y) + d(at.z, from.z);
            out.push((gap, n.id(), plain(n.kind()).to_owned()));
        }
        out.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        out
    }

    /// Whether `node` lacks the place its form `form` puts whoever asks into (#12050, [`lacks_its_place`]).
    pub(crate) fn lacks_place(
        &self,
        tree: &Tree,
        slots: &sim::slots::Slots,
        node: Id,
        form: &str,
    ) -> bool {
        tree.handle(node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n))
            .is_some_and(|e| lacks_its_place(tree, &self.kinds, slots, (node, &e), form))
    }

    /// A bare fixture sit or lie uses its actual entry's approach (a lie in a bed walks to it first, as its sleep does);
    /// explicit arguments and selectors keep their path.
    pub(crate) fn fixture_sit(&self, tree: &Tree, intent: &WireIntent) -> bool {
        let form = match intent.verb.as_str().split_once(':') {
            Some((ns, f @ ("sit" | "lie"))) if ns != "souls" => f,
            _ => return false,
        };
        if intent.parameters.contains_key(&1) {
            return false;
        }
        let Some(Target::Node(node)) = &intent.target else {
            return false;
        };
        // By the entry the node goes by (#3980): a thing that borrows `eden:chair` (field 27) sits as a chair does.
        tree.handle(*node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n))
            .is_some_and(|entry| fixture_seat(&entry, form).is_some())
    }

    /// #11276: the vehicle and the way the act of `intent`, just started, steers it, for the engine to drive: once.
    pub fn steers(&mut self, intent: Id) -> Option<Steered> {
        self.steers.remove(&intent)
    }

    /// The set-down form `form` of `node` asks when its put names a place, not a slot (#7246,
    /// [`crate::setdown::of_form`]): the thing, the word and the anchor, read from `args`. `None` for any other form.
    pub(crate) fn set_down_of(
        &self,
        tree: &Tree,
        node: Id,
        form: &str,
        args: &Args,
    ) -> Option<Result<crate::setdown::PutDown, &'static str>> {
        let n = tree.node(tree.handle(node)?)?;
        let entry = entry_in(&self.kinds, tree, &n)?;
        let f = entry.get("forms").and_then(|f| f.get(form))?;
        crate::setdown::of_form(f, &args.things, &args.values)
    }
}

impl Acts {
    /// No forms yet, over the world's entries by kind and the moves' library ([`library`]), in the zone `header`
    /// names, minting ids of `scope`: F4's amounts read the entries' fields (`Forms::kinds`), and a take or a put writes under the zone.
    pub fn new(
        kinds: Json,
        library: Vec<Move>,
        header: replica::effects::Header,
        scope: Scope,
    ) -> Acts {
        // A form's `create` names its kind plainly; the world makes it as the header pins it (#3703).
        let kinds = Arc::new(pin_made(kinds, &header.kinds));
        let closed = Arc::new(Closed::of(kinds.obj().unwrap_or(&[])));
        Acts::pinned((kinds, closed), library, header, scope)
    }

    /// [`Acts::new`] over entries already pinned by `header` ([`pin_made`]) and the closed kinds read from them, both
    /// kept shared (M13, #5512).
    pub fn pinned(
        (kinds, closed): (Arc<Json>, Arc<Closed>),
        library: Vec<Move>,
        header: Header,
        scope: Scope,
    ) -> Acts {
        let mut forms = Forms::new();
        let (known, left_out) = loaded_and_left_out(&kinds);
        for (name, why) in left_out {
            eprintln!(
                "worldd: entry {name} is left out of the kinds acts read their fields from: {why}"
            );
        }
        forms.kinds(&known);
        forms.sizes(&kinds);
        forms.zone(header.clone());
        let timed_defaults = Arc::new(sim::timed::defaults_of(&kinds));
        forms.timed(Arc::clone(&timed_defaults));
        Acts {
            turning: Default::default(),
            passing: Default::default(),
            left: Vec::new(),
            defer_solids: false,
            forms,
            kinds,
            closed,
            due: DueList::new(),
            mint: Minter::new(scope),
            moves: Moves::new(),
            library,
            own: Controller::new(),
            runs: BTreeMap::new(),
            told: BTreeMap::new(),
            evenly: BTreeMap::new(),
            needless: BTreeMap::new(),
            sources: BTreeMap::new(),
            steers: BTreeMap::new(),
            everyones: BTreeMap::new(),
            toward: BTreeMap::new(),
            timers: BTreeMap::new(),
            fired: Vec::new(),
            timer_runs: BTreeMap::new(),
            watch: Watch::new(),
            made_way: BTreeSet::new(),
            came: BTreeMap::new(),
            lines: BTreeMap::new(),
            held_short: BTreeMap::new(),
            beside: BTreeMap::new(),
            blocked: BTreeMap::new(),
            approached: BTreeSet::new(),
            short: BTreeSet::new(),
            stated: BTreeMap::new(),
            planning: RefCell::new(Planning::default()),
            makes: RefCell::new(Makes::default()),
            aims: BTreeMap::new(),
            by_place: BTreeMap::new(),
            hatches: BTreeMap::new(),
            rule: None,
            zone: header,
            held: None,
            here: None,
            ties: BTreeMap::new(),
            displaced: Vec::new(),
            about: Vec::new(),
            away_stood: BTreeSet::new(),
            away_refused: BTreeMap::new(),
            tied: false,
            timed: false,
            stocks: Arc::default(),
            timed_defaults,
            again: BTreeMap::new(),
            refills: Default::default(),
            reacts: Default::default(),
            no_reach: Arc::default(),
            places_out: PlacesOut::default(),
        }
    }

    /// N2 (0.133): the forms read back from the log at a restart at `now` (`Forms::recover`): every run the log shows
    /// started and not ended is ended `restart` now, its ending entry (which frees what it reserved) written with the
    /// first tick, and what a run begun before the log read here reserved is freed then too ([`Acts::freed`]). Its intent is
    /// not answered here: the gateway sends it again and it starts afresh from where the body stands. `log` is the
    /// restart's replayed entries of the Souls' acts, in order, and `tree` the world as the whole log leaves it.
    pub fn recover(&mut self, tree: &Tree, log: &[Effect], now: Micros) {
        let mut forms = Forms::recover(log, now, &|id| tree.handle(id).is_none());
        self.left = sim::forms::reserved(tree);
        forms.kinds(&loaded(&self.kinds));
        forms.sizes(&self.kinds);
        forms.zone(self.zone.clone());
        forms.stocks(Arc::clone(&self.stocks));
        forms.timed(Arc::clone(&self.timed_defaults));
        self.forms = forms;
    }

    /// #11331: the entries at `now` that free what stood reserved at the start ([`Acts::recover`]) and still does, once
    /// the forms' own endings are written; nothing from the second tick on.
    pub fn freed(&mut self, tree: &Tree, now: Micros) -> Vec<Effect> {
        sim::forms::freed(tree, &std::mem::take(&mut self.left), now)
    }

    /// The forms whose walk point no body reaches, as the world's start worked them out (#7365): the same fact the
    /// gateway serves its clients (`no-reach.json`).
    pub fn no_reach(&mut self, no_reach: Arc<crate::no_reach::NoReach>) {
        self.no_reach = no_reach;
    }

    /// #7681: the no-reach listing of each thing of `changed` made again from the place-classes fact as the edit
    /// checker judged it again (whether no class can take any place of it, [`crate::no_reach::NoReach::thing_places`]),
    /// and swapped in whole: nothing is judged here.
    pub fn places_again(&mut self, tree: &Tree, changed: &[(Id, bool)]) {
        let mut next = (*self.no_reach).clone();
        for (thing, none) in changed {
            let Some(n) = tree.handle(*thing).and_then(|h| tree.node(h)) else {
                continue;
            };
            if let Some(entry) = entry_in(&self.kinds, tree, &n) {
                next.thing_places(tree, &entry, *thing, *none);
            }
        }
        self.no_reach = Arc::new(next);
    }

    /// The ways Souls' forms asked for on the walkers' map `map` and that are not found yet, of those lost to
    /// [`WAY_LOST_MOST`] maps before it (#10418).
    pub(crate) fn ways_asked(&self, map: &Arc<Versions>) -> Vec<WayAsked> {
        self.planning.borrow().asked(map)
    }

    /// Whether `way` is asked for still, and not found.
    pub(crate) fn way_waits(&self, way: &WayAsked) -> bool {
        self.planning.borrow().waits(way)
    }

    /// The time the next map waited for `ways` is over.
    pub(crate) fn ways_late(&self, ways: &[WayAsked]) {
        self.planning.borrow_mut().late(ways);
    }

    /// #9046: the place classes of `touched` are sent to be judged again, off the clock.
    pub fn places_sent(&mut self, touched: &BTreeSet<Id>) {
        self.places_out.sent(touched);
    }

    /// #9046: a judgement of place classes is back (its listing made again by [`Acts::places_again`] first), or none
    /// will come back (`all`, the edit checker gone): a thing waits only on the jobs out that judge it.
    pub fn places_back(&mut self, all: bool) {
        self.places_out.back(all);
    }

    /// The world's stocked containers (#4837, [`crate::stock`]): a take from one gives the thing it makes the fields
    /// of the row at the top of its pile.
    pub fn stocks(&mut self, stocks: Arc<sim::forms::Stocks>) {
        self.forms.stocks(Arc::clone(&stocks));
        self.stocks = stocks;
    }

    /// Loads the code hatches' modules the world ships (`<world>/hatches/*.wasm`, #3713), each named by the hash of
    /// its bytes: a module refused at load is refused here by its name, before the world serves.
    pub fn hatches(&mut self, modules: &[Vec<u8>]) -> Result<usize, Refusal> {
        for bytes in modules {
            let mut named = vec![replica::ids::SHA2_256, 32];
            named.extend(replica::ids::sha256(bytes));
            let loaded = replica::hatch::Loaded::load(bytes, &named)?;
            self.hatches.insert(named, loaded);
        }
        Ok(self.hatches.len())
    }

    /// The sets form `form`'s code hatch answers for `node`, if the form has one (F8, #3713): its declared reads from
    /// the node's fields and the act's arguments, run in the module the world ships under its hash. A no refuses the
    /// act `hatch-said-no` with the words of its `why`; a module the world does not ship is `hatch-module-missing`.
    fn hatch_sets(
        &self,
        tree: &Tree,
        node: Id,
        entry: &Json,
        form: &str,
        args: &skills::form_runner::Args,
    ) -> Result<Option<Vec<skills::form_runner::Effect>>, Refusal> {
        let Some(hatch) = skills::form_runner::bind_hatch(entry, form)? else {
            return Ok(None);
        };
        let Some(module) = self.hatches.get(&hatch.module) else {
            return Err(refusal("hatch-module-missing", form));
        };
        let empty = BTreeMap::new();
        let fields = tree
            .handle(node)
            .and_then(|h| tree.node(h))
            .map(|n| n.fields().clone());
        let reads = skills::form_runner::hatch_reads(
            entry,
            &hatch,
            fields.as_ref().unwrap_or(&empty),
            args,
        )?;
        let v = skills::form_runner::run_hatch(&hatch, module, entry, &reads)?;
        if !v.yes {
            return Err(skills::form_runner::hatch_no(entry, &hatch));
        }
        Ok(Some(
            v.sets
                .into_iter()
                .map(|(field, to)| skills::form_runner::Effect::Set { field, to })
                .collect(),
        ))
    }

    /// #11558: what a rule of the world's own has against form `form` of `node`, whose entry is `entry`, for `body` with
    /// `args`. Asked last, of an act the core finds nothing against, so it only ever adds a no. Never of a leave or of getting
    /// up, nor of putting down, putting into a thing's own place or letting go of what the body holds, unless that brings
    /// it something else (what uses it up, a letter posted, is asked); nor of what one in a vehicle does with it, or a rule
    /// against steering would keep somebody out on the water.
    pub(crate) fn ruled_out(
        &self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        (body, node): (Id, Id),
        (entry, form, args): (&Json, &str, &skills::form_runner::Args),
        now: Micros,
    ) -> Option<Told> {
        use skills::form_runner::{Arg, Of, Step, bind_with};
        self.rule.as_ref()?;
        let f = entry.get("forms").and_then(|f| f.get(form))?;
        let rises = || {
            bind_with(entry, form, args)
                .is_ok_and(|s| !s.is_empty() && s.iter().all(|s| matches!(s, Step::Rise)))
        };
        if sim::forms::leaves(tree, node, body, entry, form) || (node == body && rises()) {
            return None;
        }
        let does = handled(entry, form, args);
        let lets_go = does.puts
            || sim::forms::lets_go(tree, node, body, entry, form)
            || crate::setdown::of_form(f, &BTreeMap::new(), args).is_some();
        // A vehicle is the one thing today that brings somebody where no walk leads out. One that carries people by an act,
        // a lift by its button, belongs here too once there is one: what gets somebody out is never asked.
        let aboard = || entry.get("vehicle").is_some() && sim::forms::within(tree, node, body);
        if does.comes == 0 && (lets_go || aboard()) {
            return None;
        }
        // What it is done to: the thing it takes, else one it is given.
        let given = |a: &Arg| match a {
            Arg::Node(t) | Arg::Slot(t, _) => Some(*t),
            _ => None,
        };
        let to = match does.takes {
            Some(Of::Node(t)) => t,
            Some(Of::This) => node,
            None => args.values().find_map(given).unwrap_or(node),
        };
        self.rule_says(tree, bodies, (body, node, to), (form, does.comes), now)
    }

    /// What the rule says of `act` of the thing `of`, done to the thing `to` (itself with no other), which puts `comes`
    /// things into the hands of `body`.
    pub(crate) fn rule_says(
        &self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        (body, of, to): (Id, Id, Id),
        (act, comes): (&str, usize),
        now: Micros,
    ) -> Option<Told> {
        let rule = self.rule.as_ref()?;
        let hands = bodies
            .and_then(|b| b.runner.controller.claims(body))
            .map(|c| sim::slots::hands::hands(c.family()))
            .unwrap_or_default();
        let at = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let kind = |id: Id| {
            at(id).map_or(String::new(), |n| {
                let kind = entry_of(&n);
                kind.split_once('@').map_or(kind, |(k, _)| k).to_owned()
            })
        };
        let on = at(body).and_then(|n| n.parent());
        rule.against(&crate::addons::act::Asked {
            comes: comes as i64,
            soul: crate::addons::pace::soul(tree, body, &hands, now),
            act: act.to_owned(),
            kind: kind(to),
            thing: crate::no_reach::id_text(to),
            of_kind: kind(of),
            of_thing: crate::no_reach::id_text(of),
            on: on.map_or(String::new(), crate::no_reach::id_text),
        })
    }

    /// Runs `f` on the world the runner reaches.
    fn with<T>(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        (seed, now): (u64, Micros),
        f: impl FnOnce(&mut Forms, &mut World<'_, Sight<'_>, Sight<'_>>) -> T,
    ) -> T {
        self.forms.defer_solids = self.defer_solids && bodies.is_some();
        self.forms.asks_arrivals = true;
        self.forms.apart = true;
        let context = self.forms.planning_context();
        let walks = self.forms.walks();
        let approaches = self.forms.approaches();
        let swing_sets = self.forms.approach_sets();
        self.planning.borrow_mut().keep(&context);
        let mut sit_walks = BTreeMap::new();
        let mut near = BTreeMap::new();
        let mut marks = BTreeMap::new();
        let mut lent = bodies;
        let next = self.forms.walk_moves();
        let walking = (lent.as_deref().filter(|_| !next.is_empty())).map(|b| {
            let mut on = b.runner.running_bodies();
            on.extend(walks.keys());
            on
        });
        let walking = Arc::new(walking.unwrap_or_default());
        let mut by_place = BTreeMap::new();
        let (controller, split, slots, map, questions) = match lent.as_deref_mut() {
            Some(b) => {
                // #7261: the near bodies of each body with a run open (a walk may begin and step in this call),
                // before the controller is lent to the forms; none in a batch of starts, which steps no walk.
                // #7273: and their marks, and the walker's own.
                if self.held.is_none() {
                    for body in context.keys() {
                        let n = b.runner.near(*body, skills::route::RANGE, &b.town);
                        for id in n.iter().map(|n| n.id).chain([*body]) {
                            marks.entry(id).or_insert_with(|| b.runner.marks_of(id));
                        }
                        near.insert(*body, n);
                    }
                }
                // #5883: the walkers to one standing slot of several places (a dance floor's), each to its own place,
                // fixed for its whole walk ([`aim_places`]), so a walk ends where its body will stand and is handed in
                // there (`Slots` takes the free place nearest it).
                let mut shared: BTreeMap<(Id, u64), Vec<(Id, usize)>> = BTreeMap::new();
                // (to a place that moves with its cabin, at the stop its walker is by: #12107)
                let place = |body: Id, node: Id, slot: u64| {
                    b.slots.place_by(node, slot, b.stands_by(body, node))
                };
                for (body, (step, node, slot, standing)) in self.forms.seat_walks() {
                    let Some(p) = place(body, node, slot) else {
                        continue;
                    };
                    if standing && p.most() > 1 {
                        shared.entry((node, slot)).or_default().push((body, step));
                    } else if let Ok(end) = p.walk_end() {
                        let held = self.forms.walk_around(body);
                        sit_walks.insert(body, (step, p.floor, end, held));
                    }
                }
                let walking: BTreeSet<(Id, usize)> = shared.values().flatten().copied().collect();
                self.aims.retain(|w, _| walking.contains(w));
                for ((node, slot), walkers) in shared {
                    let free = b.slots.free_places(node, slot);
                    let ends: BTreeMap<Id, (&sim::slots::PlaceAt, Vec3)> = (walkers.iter())
                        .filter_map(|(body, _)| {
                            let p = place(*body, node, slot)?;
                            Some((*body, (p, p.walk_end().ok()?)))
                        })
                        .collect();
                    // a place another body stands on (not held: one stepping off, a passer-by) is given to no new walker,
                    // nor one that would not take it by the hand-in's rule (#8492, `Slots::takes`): its hand-in there is
                    // refused `place-no-stand-point`, so it is sent to the next, as the published place classes judge
                    let near = b.runner.controller.near();
                    let (controller, floors): (_, &dyn sim::mover::Floors) =
                        (&b.runner.controller, &b.town);
                    // the cheap look at who stands there first, then the entry rule
                    let skip = |k: u32, walker: Id| {
                        let Some(&(p, stand)) = ends.get(&walker) else {
                            return true;
                        };
                        p.facing.rotate(p.spot(k)).is_ok_and(|d| {
                            near.bodies_within(
                                p.floor,
                                [stand.x + d.x, stand.z + d.z],
                                sim::controller::LANDING_ROOM,
                            )
                            .iter()
                            .any(|(o, _)| *o != walker)
                        }) || !controller.build(walker).is_some_and(|build| {
                            b.slots.takes(
                                floors,
                                p,
                                k,
                                sim::controller::Stance::Stand,
                                walker,
                                build,
                            )
                        })
                    };
                    let aimed = aim_places(&mut self.aims, (node, slot), &walkers, &free, &skip);
                    for ((body, step), k) in aimed {
                        if let Some(&(p, _)) = ends.get(&body)
                            && let Ok(end) = p.walk_end_of(k, sim::controller::Stance::Stand)
                        {
                            sit_walks.insert(body, (step, p.floor, end, None));
                        }
                    }
                }
                // (fixed for the whole walk, however it winds: the one nearest as it began)
                let planning = self.planning.borrow();
                by_place = (self.forms.goes_there(tree).into_iter())
                    .filter_map(|body| {
                        let &(step, thing, _) = walks.get(&body)?;
                        let was = self.by_place.get(&body);
                        let kept = was.filter(|w| (w.0, w.1) == (step, thing)).map(|w| w.2.1);
                        let tried = planning.tried(body);
                        if tried.len() >= PLACES_TRIED {
                            return None;
                        }
                        let by = b.nearest_place((body, thing), kept, (tried, AT_HAND))?;
                        Some((body, (step, thing, by)))
                    })
                    .collect();
                drop(planning);
                self.by_place.clone_from(&by_place);
                self.planning
                    .borrow_mut()
                    .receive(std::mem::take(&mut b.form_answers));
                (
                    &mut b.runner.controller,
                    Some(b.town.split(1)),
                    Some(&mut b.slots),
                    Arc::clone(&b.form_map),
                    Some(&mut b.form_questions),
                )
            }
            None => (
                &mut self.own,
                None,
                None,
                Arc::new(Versions::default()),
                None,
            ),
        };
        let floors = split.as_ref().map(|s| s.shared);
        let places = match (slots, floors.as_ref()) {
            (Some(slots), Some(floors)) => Some(Places { slots, floors }),
            _ => None,
        };
        // Held for a batch of starts: built at the first of them and read by the rest, none of which moves a body.
        let (bodies, carrying, builds) = match &mut self.held {
            Some(Some(h)) => {
                debug_assert!(
                    *h == Held::of(controller),
                    "a start moved a body while the bodies were held"
                );
                h.clone()
            }
            Some(slot) => slot.insert(Held::of(controller)).clone(),
            None => Held::of(controller),
        };
        let sight = Sight {
            bodies,
            carrying,
            builds,
            split: split.map(RefCell::new),
            tree,
            kind: Name::new("souls:body").unwrap_or_else(|| unreachable!("a literal name")),
            kinds: &self.kinds,
            closed: &self.closed,
            toward: &self.toward,
            asked: RefCell::new(BTreeMap::new()),
            context,
            walks,
            approaches,
            swing_sets,
            sit_walks,
            goals: self.forms.goal_walks(),
            by_place,
            over: self.forms.walks_over(),
            walk_moves: next
                .into_iter()
                .filter_map(|(b, (mv, thing, point))| {
                    let next = MoveNext {
                        // A creator's own movement too (#11060): its walk also ends beside whoever rests on the point.
                        reach: sim::moves::named(&self.library, tree, &mv)?.reach,
                        thing,
                        point,
                        walking: Arc::clone(&walking),
                    };
                    Some((b, next))
                })
                .collect(),
            planning: &self.planning,
            map,
            makes: &self.makes,
            near,
            marks,
            now,
        };
        let mut w = World {
            tree,
            geometry: &sight,
            reach: &sight,
            controller,
            due: &mut self.due,
            mint: &mut self.mint,
            moves: &mut self.moves,
            library: &self.library,
            seed,
            places,
        };
        let result = f(&mut self.forms, &mut w);
        let context = self.forms.planning_context();
        self.planning.borrow_mut().keep(&context);
        if let Some(out) = questions {
            out.retain(|k, _| context.get(&k.body) == Some(&(k.intent, k.stage, k.step)));
            out.extend(std::mem::take(&mut self.planning.borrow_mut().queued));
        }
        // #7273: the marks the forms' walks set go on their bodies as a body's own walk's do, for the runner's walks,
        // its turns and spot tables, and the next forms call to read.
        let walk_marks = self.forms.take_marks();
        if let Some(b) = lent {
            b.runner.form_walk_marks(walk_marks);
        }
        result
    }

    /// Whether the words an act of form `verb` (`<namespace>:<form>`) on `node` carries are everyone's (#3712): the
    /// node's entry has the form, and the form sets a field whose audience is everyone from one of its `text`
    /// arguments (words written on a board for all to read). Words in any other act stay their sender's (T8).
    pub fn public_words(&self, tree: &Tree, node: Id, verb: &str) -> bool {
        let Some(form) = verb.split_once(':').map(|(_, f)| f) else {
            return false;
        };
        let Some(entry) = tree
            .handle(node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n))
        else {
            return false;
        };
        let Some(f) = entry.get("forms").and_then(|fs| fs.get(form)) else {
            return false;
        };
        let text = |a: &str| {
            f.get("takes")
                .and_then(|t| t.get(a))
                .and_then(|t| t.get("type"))
                .and_then(Json::str)
                == Some("text")
        };
        let everyone = |field: &str| {
            entry
                .get("state")
                .and_then(|s| s.get(field))
                .and_then(|d| d.get("audience"))
                .and_then(|a| a.get("rule"))
                .and_then(Json::str)
                == Some("everyone")
        };
        f.get("effects")
            .and_then(Json::arr)
            .unwrap_or(&[])
            .iter()
            .any(|e| {
                e.get("change").and_then(Json::str) == Some("set")
                    && e.get("to")
                        .and_then(|t| t.get("arg"))
                        .and_then(Json::str)
                        .is_some_and(text)
                    && e.get("field").and_then(Json::str).is_some_and(everyone)
            })
    }

    /// Holds one snapshot of the bodies for every [`Sight`] until [`Acts::release_sight`] (S10): for the tick's form
    /// starts, between which no body moves (a start claims legs and sets timers; the controller steps them in a later
    /// tick). Each start otherwise rebuilt it whole: every body, every build, at about 0.4 ms each at 750 bodies.
    /// The snapshot is built at the first start that needs it, so a tick with no starts builds none.
    /// The places `here` selectors read are held with it ([`Here`]), built at the batch's first such selector.
    pub fn hold_sight(&mut self) {
        self.held = Some(None);
        self.here = Some(Arc::default());
    }

    /// Lets each [`Sight`] read the bodies afresh again, and each `here` selector the tree's places.
    pub fn release_sight(&mut self) {
        self.held = None;
        self.here = None;
    }

    /// #9940: the refusal act `form` of `entry` at `node` would meet as its effects land, asked before anybody walks by the
    /// landing's own rule ([`sim::forms::Forms::refused_ahead`]). A count past its limit names the act that moves it back,
    /// where the entry has one (a full workbench's `tidy`).
    #[allow(clippy::too_many_arguments)]
    fn refused_ahead(
        &mut self,
        tree: &Tree,
        bodies: &Bodies,
        (body, node): (Id, Id),
        (entry, form, all): (&Json, &str, &skills::form_runner::Args),
        hatched: Option<&[skills::form_runner::Effect]>,
        intent: &Intent,
        now: Micros,
    ) -> Option<Told> {
        let steps = skills::form_runner::bind_with(entry, form, all).ok()?;
        let mut effects = skills::form_runner::bind_effects_args(entry, form, all).ok()?;
        if let Some(sets) = hatched {
            answer_by(&mut effects, sets.to_vec());
        }
        let asking = sim::forms::ahead::Asking {
            body,
            node,
            actor: intent.actor,
            form: (entry, form),
            steps: &steps,
            effects: &effects,
        };
        let (n, refusal) =
            self.forms
                .refused_ahead(tree, &bodies.runner.controller, &self.mint, &asking, now)?;
        if refusal.name == sim::forms::amounts::NOTHING_TO_MOVE
            && let Some(skills::form_runner::Effect::Transfer {
                field,
                from: skills::form_runner::Of::Node(from),
                ..
            }) = effects.get(n)
        {
            let words = self.stocked_near(
                (tree, Some(bodies)),
                (body, node),
                (entry, form, all),
                (*from, field),
                now,
            );
            return Some(Told::from(Refusal {
                name: refusal.name,
                detail: words.unwrap_or(refusal.detail),
            }));
        }
        let way = match effects.get(n) {
            Some(skills::form_runner::Effect::Add { field, by }) => crate::needs::past_limit(
                tree,
                Some(bodies),
                Entries::of(&self.kinds, &self.closed),
                &self.forms.out,
                body,
                node,
                (entry, form, all),
                (*field, *by),
                now,
            ),
            _ => None,
        };
        Some(match way {
            Some(told) => Told {
                refusal: Refusal {
                    name: refusal.name,
                    detail: told.refusal.detail,
                },
                ..told
            },
            None => Told::from(refusal),
        })
    }

    /// #11753: the words of act `intent`, just asked, that was done as it started because its wish was true already: once.
    pub fn needless(&mut self, intent: Id) -> Option<String> {
        self.needless.remove(&intent)
    }

    /// #11753: whether an amount that form `form` of `entry` at `node` moves is kept from somebody, so that its end, which
    /// everybody gets, may not tell that it is full.
    fn moves_kept(
        &self,
        tree: &Tree,
        node: Id,
        entry: &Json,
        form: &str,
        all: &skills::form_runner::Args,
    ) -> bool {
        let Ok(effects) = skills::form_runner::bind_effects_args(entry, form, all) else {
            return true;
        };
        effects.iter().any(|e| match e {
            skills::form_runner::Effect::Transfer {
                field,
                into,
                into_field,
                ..
            } => {
                let into = match into {
                    skills::form_runner::Of::This => node,
                    skills::form_runner::Of::Node(id) => *id,
                };
                self.amount_kept(tree, into, into_field.as_ref().unwrap_or(field), None)
            }
            _ => false,
        })
    }

    /// Whether amount `field` of `id` is kept from `soul`; from anybody at all, for none. So is one of a thing that is gone.
    fn amount_kept(&self, tree: &Tree, id: Id, field: &Name, soul: Option<Id>) -> bool {
        let Some(n) = tree.handle(id).and_then(|h| tree.node(h)) else {
            return true;
        };
        let kind = import_eden::entry_name(n.kind().as_str(), n.fields());
        let kind = kind.split_once('@').map_or(kind, |(k, _)| k);
        let field = field.as_str();
        let field = field.split_once(':').map_or(field, |(_, f)| f);
        (self.kinds.get(kind))
            .is_some_and(|e| crate::closed::field_kept(tree, (kind, e), field, id, soul))
    }

    /// #11753: the words of the run of `intent`, by `body`, that found its source empty as it landed (somebody else had the
    /// last of it): as one is told before it walks ([`Acts::stocked_near`]). None when it is no longer known what it was
    /// asked of, after a restart.
    fn stocked_since(
        &self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        body: Id,
        (node, form, all): &(Id, String, skills::form_runner::Args),
        now: Micros,
    ) -> Option<String> {
        let entry = entry_in(&self.kinds, tree, &tree.node(tree.handle(*node)?)?)?;
        let effects = skills::form_runner::bind_effects_args(&entry, form, all).ok()?;
        let from = |e| match e {
            &skills::form_runner::Effect::Transfer {
                ref field,
                from: skills::form_runner::Of::Node(from),
                ..
            } => Some((from, field)),
            _ => None,
        };
        let mut of = effects.iter().filter_map(from);
        let (from, field) = of.find(|(from, field)| !self.forms.gives(tree, *from, field))?;
        let asked = (&*entry, form.as_str(), all);
        self.stocked_near((tree, bodies), (body, *node), asked, (from, field), now)
    }

    /// #11753: what an act is told whose source `from` has none of `field` to give: that, and the nearest thing its
    /// argument may be instead that has some, however far, or that none is out in the world. None when `from` is no
    /// argument of the act. Every node is walked over once, only for these words.
    fn stocked_near(
        &self,
        (tree, bodies): (&Tree, Option<&Bodies>),
        (body, node): (Id, Id),
        (entry, form, all): (&Json, &str, &skills::form_runner::Args),
        (from, field): (Id, &Name),
        now: Micros,
    ) -> Option<String> {
        let arg = (all.iter()).find_map(|(k, a)| {
            matches!(a, skills::form_runner::Arg::Node(n) if *n == from).then_some(k)
        })?;
        let select = (entry.get("forms")?.get(form)?.get("takes")?.get(arg)?).get("select")?;
        let kinds: Vec<&str> = match select.get("kind")? {
            Json::Arr(l) => l.iter().filter_map(Json::str).collect(),
            k => k.str().into_iter().collect(),
        };
        let none = sim::forms::amounts::none_to_give(from, field);
        let show = replica::world_model::show;
        let who = (soul_of(tree, body), body);
        // One whose amount is not the asker's to read is never named as having some.
        let kept = |id: Id| self.amount_kept(tree, id, field, Some(who.0));
        let may = |id: Id| {
            id != from
                && id != node
                && !pick::in_anothers_hand(tree, bodies, id, body)
                && replica::who_may::kept_from(tree, id, who).is_none()
                && self.closed.tells_of(tree, id, Some(body))
                && self.forms.gives(tree, id, field)
                && !kept(id)
        };
        let pose = bodies.and_then(|b| b.runner.controller.body(body).map(|b| b.pose));
        let at = body_where(tree, &self.kinds, body, pose.as_ref(), now);
        let at = body_measured(tree, body, at)?;
        let near = pick::Here::of(tree, &self.kinds, now).nearest(tree, &kinds, at, &may);
        Some(match near {
            Some((thing, metres)) => format!(
                "{none}; the nearest that has some is {by}, {} m away; next: {form} on {} with {arg} {by}",
                metres.max(1),
                show(node),
                by = show(thing),
            ),
            None => format!("{none}; no other it may come from has any now"),
        })
    }

    /// The Soul's leave: the run on `body` ends `left` at its next stable moment; or, when `intent` names the act
    /// waiting on that run (#4187), that act alone ends `left` and never starts.
    pub fn leave(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        body: Id,
        intent: Option<Id>,
        now: Micros,
    ) {
        let _ = self.with(tree, bodies, (0, now), |forms, w| {
            forms.leave(w, body, intent, now)
        });
    }

    /// `body` goes out of the world for good at world time `now`: whatever it is in the middle of ends now, with all it
    /// holds of any thing and the act that waits behind it ([`Forms::gone`]). Called while the body is still the
    /// controller's, before its node is removed: what is returned is written first, the entries and then each act that
    /// ended, by its intent, with how. [`Acts::ended`] does not give those again.
    pub fn gone(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        body: Id,
        now: Micros,
    ) -> (Vec<Effect>, Vec<(Id, String)>) {
        let ending = self.with(tree, bodies, (0, now), |forms, w| forms.gone(w, body, now));
        let (its, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.forms.ended)
            .into_iter()
            .partition(|e| e.body == body);
        self.forms.ended = others;
        self.blocked.remove(&body);
        self.held_short.remove(&body);
        self.approached.remove(&body);
        let acts = its.into_iter().filter_map(|e| {
            let id = self.runs.remove(&e.run)?;
            self.timer_runs.remove(&id);
            Some((id, e.how.as_str().to_owned()))
        });
        (ending, acts.collect())
    }

    /// Whether act `intent`'s `effects`, held back until the walkers' maps were ready, may land now, each count they
    /// move worked out again as the world is ([`Forms::landing`]).
    pub fn landing(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        intent: Id,
        effects: &[Effect],
        now: Micros,
    ) -> R<Vec<Effect>> {
        self.with(tree, bodies, (0, now), |forms, w| {
            forms.landing(w, intent, effects)
        })
    }

    /// The clock committed this form's effects with their maps, or refused them; resume its hand boundary.
    pub fn committed(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        intent: Id,
        result: R<()>,
        now: Micros,
    ) {
        self.with(tree, bodies, (0, now), |forms, w| {
            forms.committed(w, intent, result, now)
        });
    }

    /// #8354: the effects a tick committed at world time `now`, `tree` as they left it: the parts they turned, drawn
    /// turning for as long as their looks say, which walks keep out of ([`crate::swing::Turning`]).
    pub fn turned(&mut self, tree: &Tree, effects: &[Effect], now: Micros) {
        self.turning.committed(&self.kinds, tree, effects, now);
        self.passing.committed(effects);
        self.passing.locking.committed(tree, effects);
    }

    /// #11442: the locked doors as those effects leave them, for the walks asked from here on.
    pub fn locks(&mut self, tree: &Tree, b: &mut Bodies) {
        b.town.locks = Arc::clone(self.passing.locking.now(tree, &self.kinds));
    }

    /// #11383: what the world writes of the doors its walkers go through, as a tick leaves them and `tree`
    /// ([`crate::passing::Passing`]).
    pub fn passes(&mut self, tree: &Tree, b: &mut Bodies, now: Micros) -> Vec<Effect> {
        let world = (tree, &*self.kinds, self.turning.drawn.as_slice());
        let acted = |door, field| self.forms.will_set(door, field);
        self.passing
            .tick(world, &mut b.town, &b.runner, &acted, now)
    }
}

/// F2's intent for a world intent: its id, its expiry, its actor and its bytes' digest.
pub fn intent(id: Id, expiry: Micros, actor: Actor, bytes: &[u8]) -> Intent {
    Intent {
        id,
        expiry,
        actor,
        digest: replica::ids::sha256(bytes),
    }
}

#[cfg(test)]
mod gateway_walk_tests;

#[cfg(test)]
mod number_tests;

#[cfg(test)]
mod aim_tests;

#[cfg(test)]
mod tests;
