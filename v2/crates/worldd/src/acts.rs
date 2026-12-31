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

/// What a point of a thing is on, up the world's tree ([`Sight::host_below`]).
enum Host {
    /// A floor a body stands on, and the point in its frame.
    Floor(Id, Vec3),
    /// The body that holds it.
    Holder(Id),
}

/// The move a body's walk in progress comes right before.
struct MoveNext {
    /// Its reach, µm.
    reach: i64,
    /// The thing it is made at, and the point of it, if it names one.
    thing: Id,
    point: Option<Name>,
    /// Every body on its way now, by its own walk or a form's: the others rest.
    walking: Arc<BTreeSet<Id>>,
}

/// A walk before a sit: its step, the seat's floor and stand point, and the still body that held it off twice, with
/// where that stood ([`Forms::walk_around`]).
type SeatApproach = (usize, Id, Vec3, Option<(Id, Vec3)>);

/// #12142: a thing none of whose corners is farther than this from one of its places, µm, is at hand wherever one stands by it: a
/// walk to it ends by its outline. One to a larger thing with places (a ride, a long boat) ends by the nearest of them.
const AT_HAND: i64 = 4_000_000;
/// A walk's step, the thing it goes to, and where one stands for the place of it that it ends by: its floor, the point.
type ByPlace = (usize, Id, (Id, Vec3));
/// How far round such a place its walk's end lies, µm: beside the point where one gets in, not on it.
const BY_PLACE: i64 = 500_000;
/// How many places of one thing are tried when no way leads to them, before its outline is.
const PLACES_TRIED: usize = 4;

/// What the runner sees: the bodies as the controller had them at the call, the town's corners and the tree.
struct Sight<'a> {
    bodies: Arc<BTreeMap<Id, Moved>>,
    /// The bodies carried across a link now.
    carrying: Arc<BTreeSet<Id>>,
    split: Option<RefCell<Split<'a>>>,
    builds: Arc<BTreeMap<Id, Build>>,
    tree: &'a Tree,
    kind: Name,
    /// The world's entries by kind, for a thing's points and bounds.
    kinds: &'a Json,
    /// What the closed kinds of those entries keep from whom.
    closed: &'a Closed,
    /// The thing argument each body's run moves at or toward ([`AT_ARG`]).
    toward: &'a BTreeMap<Id, Id>,
    /// Each walker that asked its way this call (C21): the node it stands on, where it stands, the corner it aims at
    /// and its leg's end, x and z µm.
    asked: RefCell<BTreeMap<Id, Way>>,
    context: BTreeMap<Id, (Id, usize, usize)>,
    /// Each run's walk in progress to a named point: its step, the point's node and the point's name (C34, #3599).
    walks: BTreeMap<Id, (usize, Id, Name)>,
    /// The bodies whose walk in progress is an approach to a move's point (#3688).
    approaches: BTreeSet<Id>,
    /// #8300: of those, each one whose form sets fields of its thing: the thing and those fields' new values, so the
    /// approach is aimed clear of what a moving part would sweep.
    swing_sets: BTreeMap<Id, (Id, Vec<(u64, replica::encode::Value)>)>,
    /// Each run's walk in progress right before a sit into a slot the places hold: its step, the seat's floor and its
    /// stand point on that floor (moved clear at registration when the entry's point is blocked).
    sit_walks: BTreeMap<Id, SeatApproach>,
    /// The bodies whose walk in progress is to be there, not to act from there ([`Forms::goal_walks`]).
    goals: BTreeSet<Id>,
    /// Of those, to a thing with places: where one stands for the nearest of them ([`Bodies::nearest_place`]).
    by_place: BTreeMap<Id, ByPlace>,
    /// Of those, the ones going out at the far end of a way they cross ([`Forms::walks_over`], #11970).
    over: BTreeSet<Id>,
    /// The move each walk in progress comes right before ([`Forms::walk_moves`]).
    walk_moves: BTreeMap<Id, MoveNext>,
    planning: &'a RefCell<Planning>,
    map: Arc<Versions>,
    /// The forms' things made where the body stands, asked and answered (#6520).
    makes: &'a RefCell<Makes>,
    /// Each form walker's near bodies and carried loads, as the bodies' own walks see them (`Runner::near`, within
    /// the walk's [`skills::route::RANGE`]): a form's walk keeps apart from them on the same terms (#7261).
    near: BTreeMap<Id, Vec<replica::host::Near>>,
    /// The marks of each form walker and the bodies near it, as a body's own walk reads them (`Runner::marks_of`,
    /// #7273): waiting for a link, giving way, standing on a granted spot.
    marks: BTreeMap<Id, BTreeMap<u64, replica::encode::Value>>,
    /// World time of this call: where a body in a seat that runs about its thing is ([`sim::reach::body_now`], #8917).
    now: Micros,
}

impl Sight<'_> {
    /// #8744: the stand point `point` of `target`, `at` in the zone's frame, when `body` can walk to it now: a place to
    /// stand ([`Sight::stand_within`]) no further from it than a walk ends from its goal ([`skills::route::AT_GOAL`]).
    /// Else why not, as far as [`Sight::no_stand`] knows.
    fn put_stand(
        &self,
        body: Id,
        target: Id,
        point: &Name,
        at: Option<Vec3>,
    ) -> Result<[i64; 2], Option<sim::moves::NoStand>> {
        // The least reach whose search takes a walk's end in on every side.
        let reach = 2 * skills::route::AT_GOAL;
        match self.stand_within(body, target, point, reach) {
            Some([x, z]) => {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                let goal = i128::from(skills::route::AT_GOAL);
                at.filter(|p| d(p.x, x) + d(p.z, z) <= goal * goal)
                    .map(|_| [x, z])
                    .ok_or(None)
            }
            None => Err(self.no_stand(body, target, point, reach)),
        }
    }

    /// #9480: where `body` may walk to now to stand within a form's reach of `target` ([`within_reach`]), for a refusal
    /// that says to walk to it: the place nearest the thing where a body may stand, joined on foot to where this one
    /// stands, from which the thing is in reach wherever a walk there ends ([`skills::route::AT_GOAL`]). Lookups only, as
    /// [`Sight::stand_within`]. Where somebody stands at that place, a walk there would end beside it, perhaps out of
    /// reach: another side of the thing is named (#10315), the one nearest the body that nobody stands at, of eight. None
    /// for a body in a slot (it rises first), a body as the thing, a thing on another floor, or no such place.
    fn form_stand(&self, body: Id, target: Id) -> Option<replica::intents::Stand> {
        let seated = |b: &Moved| b.pose.support == replica::pose::Support::Slot;
        let me = self.bodies.get(&body)?;
        if seated(me) || self.bodies.contains_key(&target) {
            return None;
        }
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let thing = node_where(self.tree, self.kinds, target, self.now)?;
        let more = Geometry::reach_more(self, body);
        let short = i128::from(skills::route::AT_GOAL);
        let (_, reach) = reach_measured(&entry, thing, thing, more);
        let within = i64::try_from(reach - short).ok()?.min(STAND_WITHIN_MOST);
        let (floor, _) = self.body_on_floor(body, me);
        let from = (sim::walk::node_of(me), me.pose.position);
        let apart = |p: Vec3, q: Vec3| {
            let d = |u: i64, v: i64| (i128::from(u) - i128::from(v)).pow(2);
            d(p.x, q.x) + d(p.z, q.z)
        };
        let room = i128::from(2 * replica::kinds::sizes::Size::Large.radius_mm() * 1_000);
        let free = |at: Vec3| {
            self.bodies.iter().all(|(id, b)| {
                *id == body
                    || seated(b)
                    || sim::walk::node_of(b) != floor
                    || apart(b.pose.position, at) > room * room
            })
        };
        let reaches = |at: Vec3| {
            carried_when(self.tree, Some(floor), at, Some(self.now))
                .is_some_and(|there| reach_measured(&entry, there, thing, more).0 + short <= reach)
        };
        let at = self
            .with_view(body, |view| {
                let keep = |f: Id| self.same_frame(f, floor);
                let (on, p) = self.carry_now(view, target, Vec3::ZERO, &keep)?;
                if on != floor {
                    return None;
                }
                let stands = |aim: Vec3, within: i64| {
                    let near = view.stand_near(on, aim, within, None)?;
                    view.stand_reached(on, near, from).filter(|at| reaches(*at))
                };
                let nearest = stands(p, within)?;
                if free(nearest) {
                    return Some(nearest);
                }
                let mut sides = SIDES.map(|[x, z]| {
                    let off = |n: i64| n * (within / 1_000);
                    Vec3::new(p.x.saturating_add(off(x)), p.y, p.z.saturating_add(off(z)))
                });
                sides.sort_by_key(|q| apart(*q, from.1));
                (sides.into_iter())
                    .filter_map(|q| stands(q, skills::route::AT_GOAL))
                    .find(|at| free(*at))
            })
            .flatten()?;
        Some(replica::intents::Stand {
            on: floor,
            at: [at.x, at.y, at.z],
            again: true,
            carried: false,
        })
    }

    /// #8799: a spot beside `on` from which `body` reaches every one of `needs` wherever a walk onto it ends
    /// ([`skills::route::AT_SPOT`] round it), as its offset from `on` in `on`'s parent's frame: on each of the four sides
    /// the point nearest the first of them, a body's radius and room off, the nearest first, where the ground has a place
    /// to stand joined on foot to where the body stands. Four lookups at the most, and no walk searched for. Who stands
    /// there now is not read.
    fn spot_beside(&self, body: Id, on: Id, needs: &[Id]) -> Option<Vec3> {
        let me = self.bodies.get(&body)?;
        let n = self.tree.node(self.tree.handle(on)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let ([_, _, half, _], _) = sim::spots::footprint(&entry)?;
        let more = Geometry::reach_more(self, body);
        let things = needs
            .iter()
            .map(|t| {
                let n = self.tree.node(self.tree.handle(*t)?)?;
                Some((
                    entry_in(self.kinds, self.tree, &n)?,
                    node_where(self.tree, self.kinds, *t, self.now)?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        let first = into_frame(self.tree, on, things.first()?.1, self.now)?;
        let (x, z) = (
            first.x.clamp(-half.x, half.x),
            first.z.clamp(-half.z, half.z),
        );
        let off = self.builds.get(&body)?.size.radius_mm() * 1_000 + skills::route::ROOM;
        // A walk ends this near the spot, and the ground's place this near it.
        let short = i128::from(2 * skills::route::AT_SPOT);
        let mut spots: Vec<(i128, Vec3)> = [
            Vec3::new(x, 0, half.z + off),
            Vec3::new(x, 0, -half.z - off),
            Vec3::new(half.x + off, 0, z),
            Vec3::new(-half.x - off, 0, z),
        ]
        .into_iter()
        .filter_map(|spot| {
            let from = carried_when(self.tree, Some(on), spot, Some(self.now))?;
            let gaps = things.iter().map(|(e, at)| {
                let (gap, reach) = reach_measured(e, from, *at, more);
                (gap + short <= reach).then_some(gap)
            });
            Some((gaps.collect::<Option<Vec<_>>>()?.first().copied()?, spot))
        })
        .collect();
        spots.sort_by_key(|(gap, _)| *gap);
        let (floor, _) = self.body_on_floor(body, me);
        let spot = self.with_view(body, |view| {
            spots.iter().map(|(_, spot)| *spot).find(|spot| {
                let stands = || {
                    // #9075: the ground under the spot where `on` is now, as the gaps above are measured
                    let (f, p) = self.carry_now(view, on, *spot, &|f| self.same_frame(f, floor))?;
                    let near = view.stand_near(f, p, skills::route::AT_SPOT, None)?;
                    let end =
                        view.stand_reached(f, near, (sim::walk::node_of(me), me.pose.position))?;
                    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                    let most = i128::from(skills::route::AT_SPOT);
                    (d(end.x, p.x) + d(end.z, p.z) <= most * most).then_some(())
                };
                stands().is_some()
            })
        })??;
        let turn = n
            .place()
            .map_or(replica::pose::Quat::IDENTITY, |p| p.orientation);
        turn.rotate(spot).ok()
    }

    fn with_view<T>(&self, body: Id, f: impl FnOnce(&View<'_>) -> T) -> Option<T> {
        let size = self.builds.get(&body)?.size;
        let mut split = self.split.as_ref()?.try_borrow_mut().ok()?;
        let Split {
            shared,
            scratches,
            lines,
            spent,
        } = &mut *split;
        let view = shared
            .view_for(
                size,
                &mut scratches[0],
                sim::walk::town::Lines::All(lines),
                spent,
            )
            .ok()?;
        Some(f(&view))
    }
    fn key(&self, body: Id, step: usize, kind: FormKind) -> Option<FormKey> {
        let &(intent, stage, _) = self.context.get(&body)?;
        Some(FormKey {
            body,
            intent,
            stage,
            step,
            kind,
        })
    }

    /// Point `at` of node `node`'s frame carried onto the floor of `node` nearest its height (#3688), when `node` has
    /// floors: `None` when it has none. A floor's heights are its surfaces' (N1's `F_SURFACES`, mm in the thing's
    /// frame) and its rooms': every floor node stands at the thing's origin, so its place says nothing of its height
    /// (#1960: an upper landing's door was carried onto the ground floor, where no place is within an arm of it).
    fn floor_of(&self, node: Id, at: Vec3) -> Option<(Id, Vec3)> {
        use import_eden::{FLOOR, ROOM};
        use replica::encode::Value;
        let mm = |v: &Value| match v {
            Value::Uint(n) => i64::try_from(*n).ok(),
            Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
            _ => None,
        };
        let floor = self
            .tree
            .children(self.tree.handle(node)?)?
            .iter()
            .filter_map(|&c| self.tree.node(c))
            .filter(|f| plain(f.kind()) == FLOOR)
            .filter_map(|f| {
                let place = f.place()?;
                let surfaces = match f.fields().get(&sim::ground::scene::F_SURFACES) {
                    Some(Value::Array(rows)) => rows.as_slice(),
                    _ => &[],
                };
                let rooms = self
                    .tree
                    .children(self.tree.handle(f.id())?)?
                    .iter()
                    .filter_map(|&c| self.tree.node(c))
                    .filter(|r| plain(r.kind()) == ROOM)
                    .filter_map(|r| Some(r.place()?.position.y));
                let off = surfaces
                    .iter()
                    .filter_map(|r| match r {
                        Value::Array(r) => r.first().and_then(mm).map(|y| y * 1000),
                        _ => None,
                    })
                    .chain(rooms)
                    .map(|y| (y - at.y).abs())
                    .min()
                    .unwrap_or((place.position.y - at.y).abs());
                Some((off, f.id(), place))
            })
            .min_by_key(|(off, _, _)| *off)
            .map(|(_, id, place)| (id, place))?;
        let [w, x, y, z] = floor.1.orientation.parts();
        // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
        let back = replica::pose::Quat::new(w, -x, -y, -z)
            .or_else(|_| replica::pose::Quat::new(-w, x, y, z))
            .ok()?;
        let local = back.rotate(at.minus(floor.1.position).ok()?).ok()?;
        Some((floor.0, local))
    }

    /// A walk to a building's named area, resolved onto the building's own room and floor (C34, #3599). `body`'s run
    /// walks, at step `step`, to point `at` of node `node`'s frame, a point its entry names as an `areas` entry of a
    /// thing on `node` that has floors: the area is the thing's room of that name, on that room's floor (a lantern room
    /// four floors up, whatever height the kind's area gives), else the thing's only floor; the point is carried into
    /// the floor's frame (the thing's), at the room's height. An area that is no room is on the thing's floor where a
    /// body may stand within `reach` of it, the nearest such in height; with none, it is off the thing's floors (a
    /// house's back garden, a bridge's ends) and planned as any other point, on the open ground under it, as today's
    /// game walks to an area by its centre. `None` for any other walk, planned as before. With `drawn`, `at` is already
    /// laid on the thing's own drawn shape ([`Sight::on_shape`]), so it is not fitted to the thing's floors again.
    fn area_floor(
        &self,
        body: Id,
        step: usize,
        node: Id,
        at: Vec3,
        reach: i64,
        drawn: bool,
    ) -> Option<(Id, Vec3)> {
        use import_eden::{F_ORIGIN, FLOOR, ROOM};
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        let th = self.tree.handle(thing)?;
        let n = self.tree.node(th)?;
        if n.parent() != Some(node) {
            return None;
        }
        entry_in(self.kinds, self.tree, &n)?
            .get("areas")?
            .get(point.as_str())?;
        let place = n.place()?;
        let floors: Vec<_> = self
            .tree
            .children(th)?
            .iter()
            .filter_map(|&c| self.tree.node(c))
            .filter(|f| plain(f.kind()) == FLOOR)
            .collect();
        if floors.is_empty() {
            return None;
        }
        // The room the area names: its origin is `<thing>/<area>` (an area's `_` is a room id's `-`).
        let names = [point.as_str().to_owned(), point.as_str().replace('_', "-")];
        let room = floors.iter().find_map(|f| {
            self.tree
                .children(self.tree.handle(f.id())?)?
                .iter()
                .filter_map(|&c| self.tree.node(c))
                .filter(|r| plain(r.kind()) == ROOM)
                .find(|r| match r.fields().get(&F_ORIGIN) {
                    Some(replica::encode::Value::Bytes(o)) => names
                        .iter()
                        .any(|nm| o.ends_with(format!("/{nm}").as_bytes())),
                    _ => false,
                })
                .map(|r| (f.id(), r.place().map(|p| p.position.y)))
        });
        let [w, x, yq, z] = place.orientation.parts();
        // Its turn back; a half turn (w 0) is its own, with every sign changed (#5629).
        let back = replica::pose::Quat::new(w, -x, -yq, -z)
            .or_else(|_| replica::pose::Quat::new(-w, x, yq, z))
            .ok()?;
        let local = back.rotate(at.minus(place.position).ok()?).ok()?;
        if let Some((floor, y)) = room {
            return Some((floor, Vec3::new(local.x, y.unwrap_or(local.y), local.z)));
        }
        let own: Vec<Id> = floors.iter().map(|f| f.id()).collect();
        if let Some(on) = self.stand_on(body, th, &own, local, reach, false) {
            return Some(on);
        }
        // Deck-stand (#1960): a thing with no rooms is sized by its own floors and stairs, not by its kind's frame (a
        // bridge laid along a path in the world's frame, its pose the world's origin; a flight three times the kind's
        // height). Its kind's areas are fitted to them, axis by axis (the areas' span onto the floors' and stairs'),
        // and the area is on a floor that stands a body near the fitted point, else on the ground under it.
        let roomless = floors.iter().all(|f| {
            self.tree
                .handle(f.id())
                .and_then(|h| self.tree.children(h))
                .is_some_and(|cs| {
                    cs.iter()
                        .filter_map(|&c| self.tree.node(c))
                        .all(|r| plain(r.kind()) != ROOM)
                })
        });
        if !roomless {
            return None;
        }
        let entry = self.kinds.get(entry_of(&n))?;
        // A point on the thing's own drawn shape is in its floors' frame already: fitted again, the kind's areas'
        // span stretched onto the floors would carry it off the thing (a flower garden's path 670 m away, #6820).
        let fitted = if drawn {
            local
        } else {
            fit(&areas_span(entry)?, &extent(self.tree, &own)?, local)
        };
        // A body is in an area within its radius: its floor is sought within that and `reach`.
        let reach = match entry.get("areas")?.get(point.as_str())?.get("radius_mm") {
            Some(Json::Int(r)) => {
                reach.saturating_add(i64::try_from(*r).unwrap_or(0).saturating_mul(1000))
            }
            _ => reach,
        };
        if let Some(on) = self.stand_on(body, th, &own, fitted, reach, true) {
            return Some(on);
        }
        let on_node = place
            .position
            .plus(place.orientation.rotate(fitted).ok()?)
            .ok()?;
        Some((node, on_node))
    }

    /// Where a body may stand within `reach` of point `p` of thing `th`'s frame on one of the floors `own` of the thing,
    /// else, when `beyond`, on a floor its links land on (the roof its flight leads up to, #1960): that floor and the
    /// place, in that floor's frame, the one nearest `p` in height.
    fn stand_on(
        &self,
        body: Id,
        th: replica::tree::Handle,
        own: &[Id],
        p: Vec3,
        reach: i64,
        beyond: bool,
    ) -> Option<(Id, Vec3)> {
        let thing = self.tree.node(th)?.id();
        self.with_view(body, |v| {
            let others: Vec<Id> = if beyond {
                v.floors_reached(thing)
                    .into_iter()
                    .filter(|f| !own.contains(f))
                    .collect()
            } else {
                Vec::new()
            };
            [own, &others[..]]
                .iter()
                .find_map(|floors| self.nearest_on(v, th, floors, p, reach))
        })
        .flatten()
    }

    /// [`Sight::stand_on`] on the floors `floors` alone.
    fn nearest_on(
        &self,
        v: &View<'_>,
        th: replica::tree::Handle,
        floors: &[Id],
        p: Vec3,
        reach: i64,
    ) -> Option<(Id, Vec3)> {
        floors
            .iter()
            .filter_map(|&f| {
                let owner = self.tree.node(self.tree.handle(f)?)?.parent()?;
                let oh = self.tree.handle(owner)?;
                // Carried through the frame both stand in (the open ground, for two things on it).
                let at = if oh == th {
                    p
                } else {
                    let up = self.tree.handle(self.tree.node(th)?.parent()?)?;
                    let w = xform_to(self.tree, th, up).ok()?.point(p).ok()?;
                    sim::links::back(&xform_to(self.tree, oh, up).ok()?, w).ok()?
                };
                let s = v.stand_near(f, at, reach, None)?;
                Some(((s.y - at.y).abs(), f, s))
            })
            .min_by_key(|c| c.0)
            .map(|(_, f, s)| (f, s))
    }
}

/// The span `[least, most]` of an entry's areas on each axis, µm in its kind's frame.
fn areas_span(entry: &Json) -> Option<[[i64; 2]; 3]> {
    let mut span: Option<[[i64; 2]; 3]> = None;
    for (_, a) in entry.get("areas")?.obj()? {
        let at = a.get("at_mm")?.arr()?;
        let mut p = [0i64; 3];
        for (k, v) in at.iter().take(3).enumerate() {
            match v {
                Json::Int(n) => p[k] = i64::try_from(*n).ok()?.checked_mul(1000)?,
                _ => return None,
            }
        }
        let s = span.get_or_insert([[p[0]; 2], [p[1]; 2], [p[2]; 2]]);
        for k in 0..3 {
            s[k] = [s[k][0].min(p[k]), s[k][1].max(p[k])];
        }
    }
    span
}

/// #8563: how far past its building's floors on the plan a point may lie and still be measured from them, µm: a door
/// in an outer wall and its handles stand at, or a hand past, the floors' edge.
const OVER_FLOOR: i64 = 1_500_000;

/// The span on each axis of a thing's floors' surfaces and stairs (the floors `floors`, `F_SURFACES` and `F_STAIRS`),
/// µm in the thing's frame (its floors stand at its origin).
fn extent(tree: &replica::tree::Tree, floors: &[Id]) -> Option<[[i64; 2]; 3]> {
    use replica::encode::Value as V;
    let int = |v: &V| match v {
        V::Uint(n) => i64::try_from(*n).ok(),
        V::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    };
    let arr = |v: &V| match v {
        V::Array(a) => a.clone(),
        _ => Vec::new(),
    };
    let mut span: Option<[[i64; 2]; 3]> = None;
    let mut add = |x: i64, y: i64, z: i64| {
        let p = [x * 1000, y * 1000, z * 1000];
        let s = span.get_or_insert([[p[0]; 2], [p[1]; 2], [p[2]; 2]]);
        for k in 0..3 {
            s[k] = [s[k][0].min(p[k]), s[k][1].max(p[k])];
        }
    };
    let points = |v: &V| -> Vec<(i64, i64)> {
        arr(v)
            .iter()
            .filter_map(|p| match arr(p).as_slice() {
                [x, z, ..] => Some((int(x)?, int(z)?)),
                _ => None,
            })
            .collect()
    };
    for &f in floors {
        let n = tree.node(tree.handle(f)?)?;
        if let Some(v) = n.fields().get(&import_eden::F_SURFACES) {
            for s in arr(v) {
                if let [y, ring] = arr(&s).as_slice() {
                    let y = int(y)?;
                    points(ring).into_iter().for_each(|(x, z)| add(x, y, z));
                }
            }
        }
        if let Some(v) = n.fields().get(&import_eden::F_STAIRS) {
            for r in arr(v) {
                let r = arr(&r);
                let (Some(y0), Some(y1)) = (r.get(4).and_then(int), r.get(5).and_then(int)) else {
                    continue;
                };
                for (x, z) in r.get(6).map(points).unwrap_or_default() {
                    add(x, y0, z);
                    add(x, y1, z);
                }
            }
        }
    }
    span
}

/// Point `p` of a kind's frame fitted to a thing, axis by axis: the areas' span `areas` onto the thing's span `thing`;
/// on an axis where the areas do not spread, the middle of the thing's span.
fn fit(areas: &[[i64; 2]; 3], thing: &[[i64; 2]; 3], p: Vec3) -> Vec3 {
    let axis = |k: usize, v: i64| {
        let ([a0, a1], [t0, t1]) = (areas[k], thing[k]);
        if a1 > a0 {
            let f = i128::from(v - a0) * i128::from(t1 - t0) / i128::from(a1 - a0);
            t0 + i64::try_from(f).unwrap_or(0)
        } else {
            t0 + (t1 - t0) / 2
        }
    };
    Vec3::new(axis(0, p.x), axis(1, p.y), axis(2, p.z))
}

impl Sight<'_> {
    /// The radius of the area a body walks to, at step `step`, to be there (no move or sit after it): the walk may end
    /// within reach of the area's circle. `None` for any other walk.
    fn area_radius(&self, body: Id, step: usize) -> Option<i64> {
        if !self.goals.contains(&body) {
            return None;
        }
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        let n = self.tree.node(self.tree.handle(thing)?)?;
        let r = self
            .kinds
            .get(entry_of(&n))?
            .get("areas")?
            .get(point.as_str())?
            .get("radius_mm")?;
        match r {
            Json::Int(mm) => i64::try_from(*mm).ok()?.checked_mul(1000),
            _ => None,
        }
    }

    /// Where a walk that goes out at the far end `end` of a way ends (#11970): on the ground a metre past it, straight on
    /// from the way's middle, where that end is an area. Before, it ended as every walk into an area does, on its near side:
    /// 1.6 m before the end, on the planks. The nearest such place to the line on, with nothing between it and the end that
    /// stops a body on a straight line; no route is searched, for this runs on the clock. `None` for any other walk, and
    /// where there is no such place: it ends as before.
    fn past_the_end(&self, body: Id, step: usize, node: Id, end: Vec3) -> Option<Vec3> {
        // From how far out, µm, and between the places tried there; how far to either side.
        const OUT: i64 = 1_000_000;
        const PITCH: i64 = 100_000;
        const SIDE: i64 = 300_000;
        let &(at_step, thing, _) = self.walks.get(&body)?;
        if at_step != step || !self.over.contains(&body) {
            return None;
        }
        self.area_radius(body, step)?;
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent() != Some(node) {
            return None;
        }
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let middle = match laid_on_drawn_shape(&n, &entry, Vec3::ZERO) {
            Some(p) => p,
            None => n.place()?.position,
        };
        let [dx, dz] = [end.x - middle.x, end.z - middle.z].map(i128::from);
        let long = (dx * dx + dz * dz).isqrt().max(1);
        let spot = |out: i64, side: i64| {
            let [out, side] = [out, side].map(i128::from);
            let on = |d: i128| i64::try_from(d / long).ok();
            let [x, z] = [on(dx * out - dz * side)?, on(dz * out + dx * side)?];
            Some(Vec3::new(end.x + x, end.y, end.z + z))
        };
        let me = self.bodies.get(&body)?.pose;
        let build = *self.builds.get(&body)?;
        let radius = build.size.radius_mm() * 1000;
        self.with_view(body, |v| {
            // Where the way's own end covers the ground there, nobody stands on the end's point: what stands beside it says
            // whether the line on is free.
            let stood = v.on_map(node, end);
            let round = OUT + 6 * PITCH + SIDE + radius;
            let bb = [end.x - round, end.z - round, end.x + round, end.z + round];
            let solids = match stood {
                true => Vec::new(),
                false if node == v.ground() => v.ground_solids_near(bb, thing),
                false => return None,
            };
            (0..=5)
                .flat_map(|k| [0, SIDE, -SIDE].map(|side| (OUT + k * PITCH, side)))
                .filter_map(|(out, side)| spot(out, side))
                .find_map(|p| {
                    let p = v.stand_reached(node, p, (me.frame.node, me.position))?;
                    let free = match stood {
                        true => v.straight_on(node, end, p, build),
                        false => sim::links::swept::clear(&[end, p], &solids, radius),
                    };
                    free.then_some(p)
                })
        })
        .flatten()
    }

    /// What a form's own walk of `body` at step `step` to the stand point `at` of `node` is planned with for the move
    /// right after it: the floor the point is on, the point there, whether another body rests on it, so that the walk
    /// cannot end there, and what the move reaches ([`sim::spots::Taken`]). None for a move at no point its thing's entry
    /// declares, and for a thing drawn over its own shape. An approach has no stand point: it goes to the move's own
    /// point, and who rests about that is not asked. It has none for a thing above or below the body's reach from that
    /// floor, which no other side brings nearer.
    fn taken(
        &self,
        body: Id,
        step: usize,
        node: Id,
        at: Vec3,
    ) -> Option<(Id, Vec3, sim::spots::Taken)> {
        let next = self.walk_moves.get(&body)?;
        if self.walks.get(&body)?.0 != step {
            return None;
        }
        let approach = self.approaches.contains(&body);
        let n = self.tree.node(self.tree.handle(next.thing)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let points = entry.get("points")?;
        let contact = um(points.get(next.point.as_ref()?.as_str())?.get("at_mm"))?;
        if drawn_in_parent(&n) {
            return None;
        }
        let size = self.builds.get(&body)?.size;
        self.with_view(body, |view| {
            let (floor, stand) = self.on_floor(view, node, at)?;
            let flat = |p: Vec3| [p.x, p.z];
            if approach {
                let point = next.point.as_ref()?;
                let feet = (floor == view.ground())
                    .then(|| on_surface(view, floor, body, stand))
                    .flatten()
                    .unwrap_or(stand);
                if self.to_thing_in(view, body, floor, feet, (&n, &entry), point)? > 0 {
                    return None;
                }
            }
            // Near enough to keep a place this walk may end on from it.
            let about =
                sim::spots::TAKEN_MOST + 2 * replica::kinds::sizes::Size::Giant.radius_mm() * 1000;
            let mut rests: Vec<(i64, Id, i64)> = (self.bodies.iter())
                .filter(|(id, b)| {
                    !approach
                        && **id != body
                        && !next.walking.contains(id)
                        && b.pose.support != replica::pose::Support::Slot
                        && sim::walk::node_of(b) == floor
                })
                .filter_map(|(id, b)| {
                    let far = sim::reach::flat(flat(b.pose.position), flat(stand));
                    let apart = size.apart_mm(self.builds.get(id)?.size) * 1000;
                    (far < about).then_some((far, *id, apart))
                })
                .collect();
            rests.sort_unstable();
            // A walk passes a body at rest this far off, so none ends nearer.
            let on_it = sim::unstick::APART + skills::route::AT_SPOT;
            let on_it = rests.first().filter(|r| r.0 < on_it).map(|r| r.1);
            let by = on_it.filter(|by| self.closed.tells_of(self.tree, *by, Some(body)));
            let on = |p: Vec3| {
                self.carry_now(view, next.thing, p, &|f| self.same_frame(f, floor))
                    .filter(|(f, _)| *f == floor)
                    .map(|(_, p)| flat(p))
            };
            let outline = sim::spots::footprint(&entry)
                .and_then(|([a, b, c, d], _)| Some([on(a)?, on(b)?, on(c)?, on(d)?]));
            let taken = sim::spots::Taken {
                rested: on_it.is_some(),
                by,
                contact: on(contact)?,
                outline,
                within: next.reach + size.radius_mm() * 1000 - skills::route::AT_SPOT,
                rests: (rests.iter())
                    .map(|&(_, id, apart)| (flat(self.bodies[&id].pose.position), apart))
                    .collect(),
            };
            Some((floor, stand, taken))
        })
        .flatten()
    }

    fn on_shape(&self, body: Id, step: usize, node: Id) -> Option<Vec3> {
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent() != Some(node) {
            return None;
        }
        let entry = self.kinds.get(entry_of(&n));
        if let Some(at) = entry.and_then(|e| on_drawn_shape(&n, e, point.as_str())) {
            return Some(at);
        }
        // A thing argument names no point of the thing (#4072): the walk goes to the nearest place on its own shape,
        // from where the body stands, carried into the thing's parent's frame.
        let me = self.bodies.get(&body)?;
        let p = crate::swing::into_frame(self.tree, me.pose.frame.node, me.pose.position, node)?;
        nearest_on_drawn_shape(&n, [p.x, p.z])
    }

    /// The footprint of the thing argument a body walks to at step `step` (#4072), when the thing is a child of `node`,
    /// not a body, names no point of its entry (a base form's `go_to`, `wait_by`, `touch`, `lean_on`) and its entry
    /// gives bounds ([`sim::spots::footprint`], the rule [`Sight::to_thing`] judges reach by): the floor it stands
    /// over, its corners and its middle carried onto that floor, whether the walk ends on it, and how near its outline
    /// it ends.
    ///
    /// - A walk to be at a walkable thing ([`sim::spots::walkable`]: a stage, a rug, a deck, a court) ends on it.
    /// - A walk right before a move ends within that move's own reach of the outline, as [`Sight::to_thing`] measures
    ///   it from the body's edge, less how near a walk comes to its end ([`skills::route::AT_GOAL`]): so a `touch`
    ///   after it is in reach.
    /// - Any other walk ends within `reach` (the form's) of the outline.
    fn footprint_walk(
        &self,
        body: Id,
        step: usize,
        node: Id,
        reach: i64,
    ) -> Option<(Id, [Vec3; 4], Vec3, bool, i64)> {
        let &(at_step, thing, ref point) = self.walks.get(&body)?;
        if at_step != step || self.bodies.contains_key(&thing) {
            return None;
        }
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent() != Some(node) {
            return None;
        }
        let entry = self.kinds.get(entry_of(&n))?;
        let named = ["points", "slots", "areas"]
            .iter()
            .any(|s| entry.get(s).and_then(|x| x.get(point.as_str())).is_some());
        if named {
            return None;
        }
        let (corners, _) = sim::spots::footprint(entry)?;
        let on = self.goals.contains(&body) && sim::spots::walkable(entry);
        let reach = match self.walk_moves.get(&body) {
            Some(&MoveNext { reach: r, .. }) => {
                let radius = self.builds.get(&body)?.size.radius_mm() * 1000;
                (r + radius - skills::route::AT_GOAL).clamp(sim::spots::REACH_PITCH, reach)
            }
            None => reach,
        };
        // #8812: carried up the world's tree, each slot's point included, as every other point of an act's walk is: the
        // thing it stands on may have been moved since the walking map last heard of it. #9048: and one riding in a seat
        // that runs where the run has it now ([`running_step`]), as [`Sight::read`] reads it.
        let step = running_step(self.tree, self.kinds, thing, self.now).unwrap_or(Vec3::ZERO);
        let moved = step_in(self.tree, node, step)?;
        let (floor, ring, middle) = self.with_view(body, |v| {
            let on_floor = |p: Vec3| {
                let (parent, p) = up_one(self.tree, &n, p)?;
                let p = p.plus(moved).ok()?;
                match self.host_below(v, Some(thing), parent, p)? {
                    Host::Floor(floor, p) => Some((floor, p)),
                    Host::Holder(_) => None,
                }
            };
            let (floor, middle) = on_floor(Vec3::ZERO)?;
            let mut ring = [Vec3::ZERO; 4];
            for (r, c) in ring.iter_mut().zip(corners) {
                let (f, p) = on_floor(c)?;
                if f != floor {
                    return None;
                }
                *r = p;
            }
            Some((floor, ring, middle))
        })??;
        Some(match self.place_ring(body, floor, &ring, on) {
            Some((floor, ring, stand)) => (floor, ring, stand, false, reach),
            None => (floor, ring, middle, on, reach),
        })
    }

    /// For a walk to be at a thing far larger than what one gets into (a cable car's box reaches from the valley to the
    /// top), `ring` its outline on `floor`: the ground about the nearest of its places, that place's floor and where one
    /// stands for it; with no way there, the next one ([`Planning::tried`]), at last the outline. `None` where the outline is
    /// right as it is: a walk that comes before a move or ends in a lean, a thing one walks onto
    /// (`on`), one with no place, one that is at hand from any side ([`AT_HAND`]), and one whose place is not by it.
    fn place_ring(
        &self,
        body: Id,
        floor: Id,
        ring: &[Vec3; 4],
        on: bool,
    ) -> Option<(Id, [Vec3; 4], Vec3)> {
        if on || self.walk_moves.contains_key(&body) {
            return None;
        }
        let &(.., (its, stand)) = self.by_place.get(&body)?;
        let by = crate::swing::into_frame(self.tree, its, stand, floor)?;
        let far = |p: &Vec3| (p.x - by.x).abs().max((p.z - by.z).abs()) > AT_HAND;
        if !ring.iter().any(far) || sim::spots::to_outline(by, ring) > AT_HAND {
            return None;
        }
        let corner = |x: i64, z: i64| Vec3::new(stand.x + x, stand.y, stand.z + z);
        let (a, b) = (BY_PLACE, -BY_PLACE);
        Some((
            its,
            [corner(b, b), corner(a, b), corner(a, a), corner(b, a)],
            stand,
        ))
    }
}

/// Point `point` of entry `entry` laid on thing `n`'s own shape, when `n` is drawn in its parent's frame (placed at its
/// origin, with a line or an outline field), as Eden's land features are: on its line ([`on_line`]) when the entry
/// is long along x (a hedge's, a bridge's: x at least twice z), else on the box of its line's or outline's points
/// ([`on_outline`]: a pond, a garden, a winding channel). `None` for any other thing or point.
pub fn on_drawn_shape(n: &replica::tree::NodeRef<'_>, entry: &Json, point: &str) -> Option<Vec3> {
    let p = ["points", "areas"]
        .iter()
        .find_map(|k| um(entry.get(k)?.get(point)?.get("at_mm")))?;
    laid_on_drawn_shape(n, entry, p)
}

/// Eight ways off a thing, x and z, thousandths ([`Sight::form_stand`]).
const SIDES: [[i64; 2]; 8] = [
    [1_000, 0],
    [707, 707],
    [0, 1_000],
    [-707, 707],
    [-1_000, 0],
    [-707, -707],
    [0, -1_000],
    [707, -707],
];

/// How far round the point of a move out of reach [`Sight::stand_within`] looks for a place to stand, at the most,
/// µm (#8187): `sim::spots::within`'s rings, a tenth of a metre apart, are 30 at this, about 2,900 places, each one
/// lookup on the walk map, in the one pass it makes with no walker; the clock thread asks it once per refusal
/// answered. A bound only: no hand's or foot's move reaches beyond 700 mm, about 130 places.
pub const STAND_WITHIN_MOST: i64 = 3_000_000;

/// Point `p` of entry `entry`'s own frame (µm) laid on thing `n`'s own shape, as [`on_drawn_shape`] lays a named point:
/// the rule a walk to such a thing's point goes by, which its reach is measured by too (#8187: a garden bed's soil,
/// drawn over its area, was measured at the world's origin, where the thing is placed). `None` for a thing not drawn
/// in its parent's frame, or an entry with no bounds.
pub fn laid_on_drawn_shape(n: &replica::tree::NodeRef<'_>, entry: &Json, p: Vec3) -> Option<Vec3> {
    use import_eden::{F_LINE, F_OUTLINE};
    if n.place().is_some_and(|p| p.position != Vec3::ZERO) {
        return None;
    }
    let bounds = um(entry.get("geometry")?.get("bounds_mm"))?;
    if let Some(line) = n.fields().get(&F_LINE).and_then(drawn) {
        if bounds.x >= 2 * bounds.z {
            return on_line(p, bounds, &line);
        }
        return on_outline(p, bounds, &line);
    }
    on_outline(p, bounds, &n.fields().get(&F_OUTLINE).and_then(drawn)?)
}

/// Point `q` of thing `n` drawn in its parent's frame ([`laid_on_drawn_shape`]) raised by the height of the parent's
/// ground under it, when the parent is a surface the view holds (the open ground): a drawn thing's heights are above
/// the ground, as its shape's are. `None` off that ground.
fn over_ground(view: &View<'_>, n: &replica::tree::NodeRef<'_>, q: Vec3) -> Option<Vec3> {
    let under = on_surface(view, n.parent()?, n.id(), Vec3::new(q.x, 0, q.z))?;
    Some(Vec3::new(q.x, q.y + under.y, q.z))
}

/// Where `who` stands at `at` (µm, `node`'s frame) on surface `node`: at its height there (the open ground's terrain).
/// `None` when `node` is no surface of the view, or `at` is off it.
fn on_surface(view: &View<'_>, node: Id, who: Id, at: Vec3) -> Option<Vec3> {
    let frame = replica::pose::Frame { node, slot: None };
    let placed = view
        .surfaces()
        .get(&node)?
        .place(who, frame, at, replica::pose::Quat::IDENTITY)
        .ok()?;
    Some(placed.pose.position)
}

/// Where a walk to `feet` (on surface `node`) may leave `who`, at its farthest (#8187): sixteen points of the circle it
/// ends in ([`skills::route::AT_GOAL`]), each at the surface's height there. A point off the surface, where no walk
/// ends, is left out.
fn ends_round<'a>(
    view: &'a View<'_>,
    node: Id,
    who: Id,
    feet: Vec3,
) -> impl Iterator<Item = Vec3> + 'a {
    // A quarter of them, in thousandths of the circle's radius, rounded so that none lies outside it.
    const QUARTER: [(i64, i64); 4] = [(1_000, 0), (923, 382), (707, 707), (382, 923)];
    let part = |k: i64| skills::route::AT_GOAL * k / 1000;
    QUARTER
        .into_iter()
        .flat_map(|(u, v)| [(u, v), (-v, u), (-u, -v), (v, -u)])
        .filter_map(move |(u, v)| {
            let at = Vec3::new(feet.x + part(u), feet.y, feet.z + part(v));
            on_surface(view, node, who, at)
        })
}

/// Whether thing `n` is drawn in its parent's frame: placed at its origin, with a line or an outline field, as Eden's
/// land features are ([`laid_on_drawn_shape`], [`nearest_on_drawn_shape`]).
fn drawn_in_parent(n: &replica::tree::NodeRef<'_>) -> bool {
    use import_eden::{F_LINE, F_OUTLINE};
    n.place().is_none_or(|p| p.position == Vec3::ZERO)
        && (n.fields().contains_key(&F_LINE) || n.fields().contains_key(&F_OUTLINE))
}

/// The surface of thing `n` drawn in its parent's frame, from a body whose feet are at `from` in that frame (#8187): how
/// far across x and z it is from the shape ([`nearest_on_drawn_shape`]: 0 inside an outline, else to its nearest edge;
/// to a line, less half the line's width, its width field else its entry's z), and the heights the shape spans there,
/// from the ground under that point up its entry's height. `None` when it has no such shape.
fn drawn_surface(
    view: &View<'_>,
    n: &replica::tree::NodeRef<'_>,
    entry: &Json,
    from: Vec3,
) -> Option<(i64, i64, i64)> {
    use import_eden::{F_LINE, F_LINE_WIDTH};
    let near = nearest_on_drawn_shape(n, [from.x, from.z])?;
    let bounds = um(entry.get("geometry").and_then(|g| g.get("bounds_mm")));
    let half = match n.fields().get(&F_LINE) {
        Some(_) => {
            n.fields()
                .get(&F_LINE_WIDTH)
                .and_then(int_of)
                .map(|w| w * 1000)
                .or(bounds.map(|b| b.z))
                .unwrap_or(0)
                / 2
        }
        None => 0,
    };
    let gap = flat([from.x, from.z], [near.x, near.z])
        .saturating_sub(half)
        .max(0);
    let lo = over_ground(view, n, near).map_or(0, |p| p.y);
    Some((gap, lo, lo + bounds.map_or(0, |b| b.y.max(0))))
}

/// A line's or an outline's points (`[[x, z], ...]` mm) as `[x, z]` µm.
fn drawn(v: &replica::encode::Value) -> Option<Vec<[i64; 2]>> {
    let replica::encode::Value::Array(rows) = v else {
        return None;
    };
    rows.iter()
        .map(|r| match r {
            replica::encode::Value::Array(c) => {
                Some([int_of(c.first()?)? * 1000, int_of(c.get(1)?)? * 1000])
            }
            _ => None,
        })
        .collect()
}

/// The place on thing `n`'s own shape nearest `q` (`[x, z]` µm in its parent's frame), when `n` is drawn in its
/// parent's frame (placed at its origin, with a line or an outline field), as Eden's land features are: the nearest
/// point of its line, or of its outline's edge, or `q` itself when it is inside the outline (#4072). `None` for any
/// other thing.
pub fn nearest_on_drawn_shape(n: &replica::tree::NodeRef<'_>, q: [i64; 2]) -> Option<Vec3> {
    use import_eden::{F_LINE, F_OUTLINE};
    if n.place().is_some_and(|p| p.position != Vec3::ZERO) {
        return None;
    }
    let (points, closed) = match n.fields().get(&F_LINE).and_then(drawn) {
        Some(line) => (line, false),
        None => (n.fields().get(&F_OUTLINE).and_then(drawn)?, true),
    };
    let k = points.len();
    if k == 0 {
        return None;
    }
    if closed && inside(q, &points) {
        return Some(Vec3::new(q[0], 0, q[1]));
    }
    let edges = if closed { k } else { (k - 1).max(1) };
    let near = (0..edges)
        .map(|i| on_segment(q, points[i], points[(i + 1) % k]))
        .min_by_key(|p| flat(q, *p))?;
    Some(Vec3::new(near[0], 0, near[1]))
}

/// The point of segment `a`..`b` nearest `q`, across x and z (µm).
fn on_segment(q: [i64; 2], a: [i64; 2], b: [i64; 2]) -> [i64; 2] {
    let d = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
    let w = [i128::from(q[0] - a[0]), i128::from(q[1] - a[1])];
    let len = d[0] * d[0] + d[1] * d[1];
    if len == 0 {
        return a;
    }
    let t = (d[0] * w[0] + d[1] * w[1]).clamp(0, len);
    [0, 1].map(|k| a[k] + i64::try_from(d[k] * t / len).unwrap_or(0))
}

/// Whether `q` is inside the closed outline `ring` (its corners in order), by the even-odd rule.
fn inside(q: [i64; 2], ring: &[[i64; 2]]) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = i128::from(a[0])
                + i128::from(b[0] - a[0]) * i128::from(q[1] - a[1]) / i128::from(b[1] - a[1]);
            if i128::from(q[0]) < x {
                odd = !odd;
            }
        }
    }
    odd
}

/// `v` stretched from `from` to `to` (µm).
fn stretch(v: i64, from: i64, to: i64) -> Option<i64> {
    i64::try_from(i128::from(v) * i128::from(to) / i128::from(from.max(1))).ok()
}

/// Point `p` of an entry whose bounds are `bounds` laid on `line` (`[x, z]` µm): its x along the line from the first
/// point to the last, stretched from the bounds' x to the line's length, from the line's middle; its z across it, as
/// it is; its y as it is.
fn on_line(p: Vec3, bounds: Vec3, line: &[[i64; 2]]) -> Option<Vec3> {
    let (a, b) = (line.first()?, line.last()?);
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let len = flat(*a, *b);
    if len == 0 {
        return None;
    }
    let along = stretch(p.x, bounds.x, len)?;
    let on = |u: i64, w: i64| i64::try_from(i128::from(u) * i128::from(w) / i128::from(len)).ok();
    // The line's way is (dx, dz), and across it (-dz, dx), each over its length.
    Some(Vec3::new(
        (a[0] + b[0]) / 2 + on(along, dx)? - on(p.z, dz)?,
        p.y,
        (a[1] + b[1]) / 2 + on(along, dz)? + on(p.z, dx)?,
    ))
}

/// Point `p` of an entry whose bounds are `bounds` laid on `outline` (`[x, z]` µm): from the middle of the outline's
/// box, each of x and z stretched from the bounds to the box; its y as it is.
fn on_outline(p: Vec3, bounds: Vec3, outline: &[[i64; 2]]) -> Option<Vec3> {
    let lo = [0, 1].map(|k| outline.iter().map(|q| q[k]).min());
    let hi = [0, 1].map(|k| outline.iter().map(|q| q[k]).max());
    let ([Some(x0), Some(z0)], [Some(x1), Some(z1)]) = (lo, hi) else {
        return None;
    };
    Some(Vec3::new(
        (x0 + x1) / 2 + stretch(p.x, bounds.x, x1 - x0)?,
        p.y,
        (z0 + z1) / 2 + stretch(p.z, bounds.z, z1 - z0)?,
    ))
}

/// A whole number of the encoding as an `i64`.
pub(crate) fn int_of(v: &replica::encode::Value) -> Option<i64> {
    match v {
        replica::encode::Value::Uint(u) => i64::try_from(*u).ok(),
        replica::encode::Value::Nint(n) => i64::try_from(*n).ok().map(|n| -n - 1),
        _ => None,
    }
}

impl Geometry for Sight<'_> {
    fn ask(&self, body: Id, q: &Ask) -> Option<Answer> {
        match q {
            Ask::Toward { to, .. } => {
                let me = self.bodies.get(&body)?;
                let waiting = std::cell::Cell::new(false);
                let left = std::cell::Cell::new(None);
                let [x, z] = match &self.split {
                    Some(_) => self.with_view(body, |v| {
                        let step = self.context.get(&body)?.2;
                        let key = self.key(body, step, FormKind::Line)?;
                        let found = self
                            .planning
                            .borrow_mut()
                            .line(key, *me, *to, &self.map)
                            .map(|line| BTreeMap::from([(body, (*to, line))]))
                            .unwrap_or_default();
                        let asked = RefCell::new(Vec::new());
                        let corner = v
                            .corner_planned(
                                me,
                                *to,
                                &sim::walk::town::Plans {
                                    found: &found,
                                    asked: &asked,
                                },
                            )
                            .ok()?;
                        let pending = asked.into_inner();
                        for (sample, goal) in &pending {
                            self.planning.borrow_mut().ask(
                                key,
                                *sample,
                                FormQuery::Line { to: *goal },
                                &self.map,
                            );
                        }
                        // Waiting for the existing planner is not evidence that a physical walk stalled.
                        if !pending.is_empty() {
                            waiting.set(true);
                            return Some([me.pose.position.x, me.pose.position.z]);
                        }
                        left.set(v.way_left(me, *to));
                        Some(corner)
                    })??,
                    None => [to.x, to.z],
                };
                let y = if [x, z] == [to.x, to.z] { to.y } else { 0 };
                let here = [me.pose.position.x, me.pose.position.z];
                // A tick spent waiting for the planner is no tick of walking: the stall watch starts again (C21).
                if !waiting.get() {
                    let way = (
                        sim::walk::node_of(me),
                        here,
                        [x, z],
                        [to.x, to.z],
                        left.get(),
                    );
                    self.asked.borrow_mut().insert(body, way);
                }
                Some(Answer::Point(Vec3::new(x, y, z)))
            }
            // #7261: the bodies near a form's walker, as near its walk asks, so it steers round them, waits or is held
            // as a body's own walk is; before, none, and it walked through them.
            Ask::Near { radius } => {
                let me = self.bodies.get(&body).map(|b| b.pose.position);
                let within = |p: Vec3| {
                    me.is_some_and(|m| {
                        i128::from(p.x - m.x).pow(2) + i128::from(p.z - m.z).pow(2)
                            <= i128::from(*radius).pow(2)
                    })
                };
                Some(Answer::Near(
                    self.near
                        .get(&body)
                        .map(|n| n.iter().filter(|n| within(n.position)).copied().collect())
                        .unwrap_or_default(),
                ))
            }
            Ask::Distance { .. } => None,
        }
    }

    /// #6520: the first ask of a cursor is kept with the body's pose now, for the clock to send to the edit checker's
    /// thread ([`Acts::make_asks`]); the answer, judged at a later tick ([`Acts::tick`]), is handed to the next ask.
    fn plan_makes(&self, body: Id, step: usize, kinds: &[Name]) -> MakePlan {
        if self.split.is_none() {
            return MakePlan::Refused(name("setdown.no-ground"), String::new());
        }
        let Some(&(intent, stage, _)) = self.context.get(&body) else {
            return MakePlan::Pending;
        };
        let key = MakeKey {
            body,
            intent,
            stage,
            step,
        };
        let mut makes = self.makes.borrow_mut();
        if let Some(plan) = makes.ready.remove(&key) {
            makes.asked.remove(&key);
            return plan;
        }
        if makes.asked.contains_key(&key) {
            return MakePlan::Pending;
        }
        let Some(me) = self.bodies.get(&body) else {
            return MakePlan::Refused(name("intent.no-body"), NO_BODY.into());
        };
        makes.asked.insert(
            key,
            MakeAsked {
                pose: me.pose,
                kinds: kinds.to_vec(),
                again: false,
                sent: false,
            },
        );
        MakePlan::Pending
    }

    fn kept_off(&self, body: Id, step: usize, node: Id, at: Vec3) -> bool {
        let Some(next) = self.walk_moves.get(&body) else {
            return false;
        };
        let far = |p: &Name| {
            self.distance(body, &Effector::Held, None, next.thing, p)
                .is_some_and(|d| d > next.reach)
        };
        next.point.as_ref().is_some_and(far)
            && (self.taken(body, step, node, at)).is_some_and(|(_, _, t)| t.rested)
    }

    fn plan_walk(&self, body: Id, step: usize, node: Id, at: Vec3, reach: i64) -> WalkPlan {
        if self.split.is_none() {
            return WalkPlan::Unplanned;
        }
        let Some(key) = self.key(body, step, FormKind::Walk) else {
            return WalkPlan::Pending;
        };
        // A body the world does not hold has no legs to plan: its own reason, never no way there (#7914 review).
        let Some(me) = self.bodies.get(&body) else {
            return WalkPlan::Refused(name("body-unknown"), format!("{body:?} is not a body here"));
        };
        let shape = self.on_shape(body, step, node);
        // A thing argument with a footprint and no drawn shape (#4072): the walk ends within reach of its outline, or
        // on it.
        let foot = shape
            .is_none()
            .then(|| self.footprint_walk(body, step, node, reach))
            .flatten();
        let at = shape.unwrap_or(at);
        // The place of its thing that it ends by, if it does.
        let by_place = (self.by_place.get(&body))
            .filter(|(s, _, by)| *s == step && foot.is_some_and(|(f, _, m, ..)| (f, m) == *by))
            .map(|(.., (_, stand))| *stand);
        let (node, at, ring, reach) = match foot {
            Some((floor, ring, middle, on, near)) => (floor, middle, Some((ring, on)), near),
            None => (node, at, None, reach),
        };
        // A walk to be in an area ends within reach of the area's circle, not of its middle; one over a way, on the
        // other side of it.
        let past = self.past_the_end(body, step, node, at);
        let reach = match past {
            Some(_) => reach,
            None => reach.saturating_add(self.area_radius(body, step).unwrap_or(0)),
        };
        // A walk before a sit goes to the seat's own stand point, the one its sit is measured from.
        let sat = matches!(self.sit_walks.get(&body), Some(&(at_step, ..)) if at_step == step);
        let (node, at, held) = match self.sit_walks.get(&body) {
            Some(&(at_step, floor, stand, held)) if at_step == step => (floor, stand, held),
            _ => (node, at, None),
        };
        let (node, at) = match past {
            Some(p) => (node, p),
            None => self
                .area_floor(body, step, node, at, reach, shape.is_some())
                .unwrap_or((node, at)),
        };
        // A point of a thing placed in or on another thing, or held, is resolved through that host to the floor the
        // host stands on (#8529). An approach's point is left as it is: with no way to it, its move is tried from
        // where the body stands.
        let (node, at) = (!self.approaches.contains(&body))
            .then(|| self.through_host(body, step, node, at))
            .flatten()
            .unwrap_or((node, at));
        let taken = (shape.is_none() && ring.is_none() && !sat && !self.approaches.contains(&body))
            .then(|| self.taken(body, step, node, at))
            .flatten();
        let (node, at, taken) = match taken {
            Some((floor, p, t)) if t.rested => (floor, p, Some(t)),
            t => (node, at, t.map(|t| t.2)),
        };
        // An approach to a move's point (#3688): a point of a thing on a building with floors (an inner door) is on
        // the building's floor nearest its height, so the walk goes in to it, and once in through a link the runner
        // approaches again from that floor; on the floor the body stands on, it is aimed short of the point, on the
        // body's side. When the body is not before the point (behind the building whose door it is), the point moved
        // toward it may have no place within an arm (#1960): then the walk aims at the point itself, and the search
        // for a place to stand, from the body, finds the body's side.
        // An approach's move acts on the run's own thing: when that is a doorway's door, the walk may end in its
        // doorway (#3688). Whether a body may stand by the aim is the planner's to find (a route search), never the
        // clock's: the walk waits for its answer as any walk does.
        let door = self
            .approaches
            .contains(&body)
            .then(|| self.walks.get(&body).map(|w| w.1))
            .flatten();
        let (node, at, aim) = if self.approaches.contains(&body) {
            let (node, at) = self.floor_of(node, at).unwrap_or((node, at));
            // #8812: up the world's tree, as any other walk's point ([`Sight::host_below`]): the map's may have the thing it
            // is on where it stood before it was moved. One in a hand is left as it is.
            self.with_view(body, |v| {
                let below = self.walked_in(body, step, node);
                let Host::Floor(floor, p) = self.host_below(v, below, node, at)? else {
                    return None;
                };
                let aim = (floor == sim::walk::node_of(me)).then(|| {
                    // #8860: never further short of the point than the walk's reach of it, less 100 mm (the reach an
                    // arm allows to a thing on the floor is under the usual 500 mm for a small body).
                    let short = skills::form_runner::APPROACH_SHORT.min(
                        reach
                            .saturating_add(skills::route::AT_SPOT - 100_000)
                            .max(0),
                    );
                    skills::form_runner::short_of(p, me.pose.position, short)
                });
                Some((floor, p, aim))
            })
            .flatten()
            .unwrap_or((node, at, None))
        } else {
            (node, at, None)
        };
        let (node, at, aim) = match aim {
            Some(a) => {
                let (node, at, aim) = self.clear_of_swing(body, a, node, at, door);
                (node, at, Some(aim))
            }
            None => (node, at, None),
        };
        // With no place by the point or short of it in the move's reach (a wide planter by a wall, its soil in the
        // middle), the approach ends on another side its move reaches from. Not where a part would swing: only the aim
        // is kept clear of that.
        let taken = taken.or_else(|| {
            let swings = (self.swing_sets.get(&body))
                .is_some_and(|(thing, sets)| self.sweeps_of(*thing, sets).is_some());
            (self.approaches.contains(&body) && shape.is_none() && !swings)
                .then(|| self.taken(body, step, node, at))
                .flatten()
                .filter(|(floor, ..)| *floor == node)
                .map(|(.., t)| t)
        });
        let mut planning = self.planning.borrow_mut();
        // Whether it still stands there, alone in the way and on the same dry floor, is read at every ask, the one that
        // takes the answer too.
        let around = held.and_then(|(by, was)| {
            let [other] = self.near.get(&body)?.as_slice() else {
                return None;
            };
            let b = self.bodies.get(&by)?;
            if other.id != by
                || other.end
                || other.position != was
                || other.velocity != Vec3::ZERO
                || b.pose.position != was
                || b.linear != Vec3::ZERO
                || b.pose.frame != me.pose.frame
                || b.pose.frame.node != node
                || !matches!(
                    b.pose.support,
                    replica::pose::Support::Surface { height: 0, .. }
                )
                || !matches!(
                    me.pose.support,
                    replica::pose::Support::Surface { height: 0, .. }
                )
                || self.carrying.contains(&by)
                || self.carrying.contains(&body)
            {
                return None;
            }
            let room = self
                .builds
                .get(&body)?
                .size
                .apart_mm(self.builds.get(&by)?.size)
                * 1_000;
            let previous = planning.current.get(&key).map(|(q, _)| &q.query);
            keep_around(previous, (was, room))
        });
        let query = FormQuery::Walk {
            node,
            at,
            reach,
            door,
            ring: (ring.filter(|_| !self.approaches.contains(&body) && !sat)).map(Box::new),
            aim,
            taken: taken.map(Box::new),
            around,
        };
        match planning.ask(key, *me, query, &self.map) {
            Some(FormResult::Walk(walk)) => {
                // A later stage may start in this same call before Sight's context is refreshed: it must request its
                // own answer, even when its step number and target repeat the preceding stage.
                planning.current.remove(&key);
                planning.answers.remove(&key);
                planning.queued.remove(&key);
                let no_way = |r: &Refusal| r.name == sim::planner::NO_WAY;
                if walk.as_ref().is_err_and(no_way)
                    && let Some(stand) = by_place
                {
                    planning.tried.entry(key).or_default().push(stand);
                    return WalkPlan::Pending;
                }
                match walk {
                    Ok(legs) => WalkPlan::Legs(legs.into_iter().map(|l| (l.to, l.link)).collect()),
                    // The planner's refusal reaches the form by its own name and words (S13d, #7192): no way says
                    // why; a name the profile does not allow (none does today) is no way.
                    Err(r) if r.name == sim::planner::NO_WAY => WalkPlan::NoWay(r.detail),
                    Err(r) => Name::new(r.name).map_or(WalkPlan::NoWay(r.detail.clone()), |n| {
                        WalkPlan::Refused(n, r.detail)
                    }),
                }
            }
            _ => WalkPlan::Pending,
        }
    }

    /// A body where the controller has it; a seated, lying or riding one at its slot's point in the frame of the thing
    /// it is in now ([`Sight::body_now`], 0.135 E21; a rider where its seat's run has it, #8917), so a walk to it goes
    /// to its seat, not to the thing's origin. A
    /// thing in a slot its holder gives a point likewise at that point (#4120: a walk to a thing just made into a
    /// bench's slot goes to the slot); any other thing is read from the tree by the host.
    fn read(&self, node: Id) -> Option<Seen> {
        let Some(b) = self.bodies.get(&node) else {
            // #7273: a link taken in turns reads as it reads to a body's own walk (its turns, the walker let in).
            if let Some(seen) = self
                .split
                .as_ref()
                .and_then(|s| s.try_borrow().ok()?.shared.read_link(node))
            {
                return Some(seen);
            }
            let n = self.tree.node(self.tree.handle(node)?)?;
            // #9048: one riding in a seat that runs (in a cabin's slot, or on a thing in one) where the run has it now,
            // so a walk to it goes to where it is, not to the seat's still point
            let step = running_step(self.tree, self.kinds, node, self.now).unwrap_or(Vec3::ZERO);
            let slot = match slot_at(self.tree, &n) {
                Some(s) => s,
                None if step != Vec3::ZERO => Vec3::ZERO,
                None => return None,
            };
            let at = n.place().map_or(Vec3::ZERO, |p| p.position);
            let moved = n
                .parent()
                .and_then(|p| step_in(self.tree, p, step))
                .unwrap_or(Vec3::ZERO);
            return Some(Seen {
                id: node,
                kind: n.kind().clone(),
                parent: n.parent(),
                position: at.plus(slot).ok()?.plus(moved).ok()?,
                fields: n.fields().clone(),
            });
        };
        let mut fields = self.marks.get(&node).cloned().unwrap_or_default();
        if self.carrying.contains(&node) {
            fields.insert(F_CROSSING, replica::encode::Value::Uint(1));
        }
        let (parent, position) = self
            .body_now(&b.pose, |n, p| Some((n, p)))
            .unwrap_or((sim::index::place_of(b).0, b.pose.position));
        Some(Seen {
            id: node,
            kind: self.kind.clone(),
            parent: Some(parent),
            position,
            fields,
        })
    }

    /// The body's class's reach beyond a standard body's (#6521), µm.
    fn reach_more(&self, body: Id) -> i64 {
        self.builds
            .get(&body)
            .map_or(0, |b| b.size.reach_more_mm() * 1000)
    }

    /// A form's reach ([`within_reach`]) from where the controller has the body now, carried into the zone's frame,
    /// to the node where it is now ([`node_where`]: as the tree places it, one in a seat that runs where its run has
    /// it, #8990), measured by the node's own entry (#4086).
    fn reach_gap(&self, body: Id, node: Id) -> Option<(i64, i64)> {
        let seen = self.read(body)?;
        // #9049: a body on a thing under way on its own course (a rider in a punt rowed out) where the course has it.
        let b = carried_when(self.tree, seen.parent, seen.position, Some(self.now))?;
        let n = self.tree.node(self.tree.handle(node)?)?;
        let entry = entry_in(self.kinds, self.tree, &n);
        let entry = entry.as_deref().unwrap_or(&Json::Null);
        // Counted from the body's edge (#6521): a larger body reaches further by its class.
        let more = Geometry::reach_more(self, body);
        let at = node_where(self.tree, self.kinds, node, self.now)?;
        let (gap, reach) = reach_measured(entry, b, at, more);
        Some((i64::try_from(gap).ok()?, i64::try_from(reach).ok()?))
    }

    /// How far a thing in a closed container that keeps it from `body`'s Soul is would tell where it is (#8799).
    fn reach_told(&self, body: Id, node: Id) -> Option<(i64, i64)> {
        (!hidden_from(self.tree, self.closed, node, body))
            .then(|| self.reach_gap(body, node))
            .flatten()
    }

    /// #8860: the rule of a hand's place ([`sim::slots::hand_places::from_shoulder`]) for a take of `thing`, in the
    /// zone's frame. The hold is the nearest of the grips its kind names, else its origin. The body stands at `from`
    /// (the frame of the floor it is on; on the open ground at the terrain's height there), or is where the controller
    /// has it: one in a seat is measured from the seat's point by a seated body's span. Not measured for a thing
    /// kept from the body's Soul ([`hidden_from`]), one a body holds, a body, or a place `from` where no body of
    /// this class stands. One tree walk for each point, and for `from` two lookups (the walk map, the places).
    fn hand_reach(
        &self,
        body: Id,
        thing: Id,
        from: Option<Vec3>,
        held: replica::host::Held,
    ) -> Option<replica::host::HandReach> {
        use replica::host::Held;
        use sim::slots::hand_places as hp;
        if self.bodies.contains_key(&thing) || hidden_from(self.tree, self.closed, thing, body) {
            return None;
        }
        let me = self.bodies.get(&body)?;
        let build = *self.builds.get(&body)?;
        let n = self.tree.node(self.tree.handle(thing)?)?;
        if n.parent().is_some_and(|p| self.bodies.contains_key(&p)) {
            return None;
        }
        let entry = entry_in(self.kinds, self.tree, &n);
        let grips = entry.as_deref().map(hp::grips_of).unwrap_or_default();
        // #9048: a thing riding in a seat that runs, its holds where the run has them now ([`running_step`])
        let step = running_step(self.tree, self.kinds, thing, self.now).unwrap_or(Vec3::ZERO);
        let at = |g: Vec3| carried(self.tree, Some(thing), g)?.plus(step).ok();
        let origin = at(Vec3::ZERO)?;
        let holds: Vec<Vec3> = if grips.is_empty() {
            vec![origin]
        } else {
            grips.into_iter().filter_map(at).collect()
        };
        // A body in a place of a thing, measured where it is: one a moving thing carries is not measured (only that
        // thing's forms take it out, so no rise would bring it within its arm); one in a standing place stands there.
        let in_place = from.is_none() && me.pose.support == replica::pose::Support::Slot;
        if in_place && held == Held::Riding {
            return None;
        }
        let seated = in_place && held == Held::Seated;
        let feet = match from {
            Some(at) => {
                let floor = sim::walk::node_of(me);
                // A point where no body of this class stands (inside a solid, off the floor) is no place to reach
                // from: lookups on its walk map and its places, no route.
                let stands = |v: &View<'_>| {
                    v.on_map(floor, at)
                        && v.stand_near(floor, at, skills::route::AT_SPOT, None)
                            .is_some()
                };
                let stood = self.with_view(body, |v| {
                    stands(v).then(|| {
                        (floor == v.ground())
                            .then(|| on_surface(v, floor, body, at))
                            .flatten()
                            .unwrap_or(at)
                    })
                })??;
                // #9075: a floor that rides a thing on its course where the course has it, as the holds are
                carried_when(self.tree, Some(floor), stood, Some(self.now))?
            }
            None => {
                let seen = self.read(body)?;
                carried_when(self.tree, seen.parent, seen.position, Some(self.now))?
            }
        };
        let (gap, hold) = holds
            .into_iter()
            .map(|h| {
                let gap = if seated {
                    hp::from_seated_shoulder(feet, h, build)
                } else {
                    hp::from_shoulder(feet, h, build)
                };
                (gap, h)
            })
            .min_by_key(|(gap, _)| *gap)?;
        Some(replica::host::HandReach {
            gap,
            arm: hp::arm(build),
            across: hp::across(hold.y - feet.y, build),
            off: flat([origin.x, origin.z], [hold.x, hold.z]),
            hold,
        })
    }

    /// #8860: the one maker of a place to stand that a refusal names: the floor `body` stands on, the point in its
    /// frame, and the point on the ground's plan for the words. None for a body in a seat, or a floor the ground's
    /// plan does not reach.
    fn stand_told(&self, body: Id, at: Vec3) -> Option<replica::host::Stand> {
        let me = self.bodies.get(&body)?;
        if me.pose.support == replica::pose::Support::Slot {
            return None;
        }
        let node = sim::walk::node_of(me);
        let plan = self
            .with_view(body, |view| {
                let to_plan = xform_to(
                    self.tree,
                    self.tree.handle(node)?,
                    self.tree.handle(view.ground())?,
                )
                .ok()?;
                to_plan.point(at).ok()
            })
            .flatten()?;
        Some(replica::host::Stand {
            node,
            at,
            plan: [plan.x, plan.z],
        })
    }

    fn took_beyond_arm(&self) {
        crate::measures::TAKES_BEYOND_ARM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The pure reach measures, shared with the run gate's world (0.135 E19).
pub use sim::reach::BELOW_FEET;
use sim::reach::{flat, off_height, um, with_height};

impl Sight<'_> {
    /// Whether floors `a` and `b` share one frame: the same node, or two floors of one building, each placed at the
    /// building's origin (a storey's height is in its rooms' and things' places).
    fn same_frame(&self, a: Id, b: Id) -> bool {
        let at_origin = |id: Id| {
            let n = self.tree.handle(id).and_then(|h| self.tree.node(h))?;
            n.place()
                .is_none_or(|p| p.position == Vec3::ZERO)
                .then(|| n.parent())
                .flatten()
        };
        a == b || at_origin(a).is_some_and(|pa| at_origin(b) == Some(pa))
    }

    /// How far a body standing at `from` on floor `floor` is from thing `target` (C22, #3485): across x and z from
    /// the body's edge (its class's radius from its feet: a hand reaches from the shoulder, not the feet) to the nearer of the thing's point `point` its entry names and its nearest surface, the
    /// box its entry's `geometry.bounds_mm` gives (centred on its place), each turned with the thing and carried onto
    /// that floor ([`View::on_floor`]) or another floor of its building; and in height, how far the point or the box
    /// lies outside the body's reach above and below its feet ([`off_height`]), so a thing on the floor above or
    /// below is out of reach however near across x and z. `None` when its entry gives neither, or the thing is not
    /// over that floor or its building.
    fn to_thing(&self, body: Id, floor: Id, from: Vec3, target: Id, point: &Name) -> Option<i64> {
        self.with_view(body, |view| {
            let n = self.tree.node(self.tree.handle(target)?)?;
            let entry = entry_in(self.kinds, self.tree, &n)?;
            self.to_thing_in(view, body, floor, from, (&n, &entry), point)
        })?
    }

    /// [`Sight::to_thing`] in `view`, the thing and its entry found.
    fn to_thing_in(
        &self,
        view: &View<'_>,
        body: Id,
        floor: Id,
        from: Vec3,
        (n, entry): (&replica::tree::NodeRef<'_>, &Json),
        point: &Name,
    ) -> Option<i64> {
        let build = *self.builds.get(&body)?;
        let target = n.id();
        // A body on one of the thing's own floors (inside a greenhouse, C34 #3599) is in the thing's frame: a floor
        // is placed at its building's origin. Carried up the tree, the point would land on the ground cut out under it.
        let own_floor = self
            .tree
            .handle(floor)
            .and_then(|h| self.tree.node(h))
            .is_some_and(|f| {
                f.parent() == Some(target) && f.place().is_none_or(|p| p.position == Vec3::ZERO)
            });
        let on = |p: Vec3| {
            if own_floor {
                return Some(p);
            }
            // #9075: where the thing is now (on its course, or a thing's that carries it)
            self.carry_now(view, target, p, &|f| self.same_frame(f, floor))
                .map(|(_, p)| p)
                .or_else(|| {
                    // #8563: through the tree's root only to a point in a doorway or stair joined to the body's
                    // floor (a door in the building's wall), never through a shut wall to a thing past it.
                    let q = self.through_root(target, p, floor)?;
                    let (on, at) = self.on_floor(view, target, p)?;
                    view.in_passage_joined(on, at, floor).then_some(q)
                })
        };
        if !drawn_in_parent(n) {
            return sim::reach::to_thing(entry, build, from, point.as_str(), on);
        }
        // A thing drawn over its own shape (a garden bed's area, a river's line, #8187): its named point laid on
        // that shape, as its walks are, its height above the ground under it, as the shape's are; its surface the
        // shape itself ([`drawn_surface`]), not the box its points are laid in, which is the whole of a winding
        // line's or an irregular outline's bounding box.
        let named = um(entry
            .get("points")
            .and_then(|ps| ps.get(point.as_str()))
            .and_then(|p| p.get("at_mm")))
        .and_then(|p| laid_on_drawn_shape(n, entry, p))
        .map(|q| over_ground(view, n, q).unwrap_or(q))
        .and_then(&on);
        let surface = n
            .parent()
            .filter(|&p| !own_floor && self.same_frame(p, floor))
            .and_then(|_| drawn_surface(view, n, entry, from));
        sim::reach::to_named_or_surface(build, from, named, surface)
    }

    /// Point `p` of node `target`'s frame on a floor `keep` keeps, with that floor: the view's floor under it, else,
    /// for a thing of a building with floors (an inner door, #3688), from a body on that building's floor, or a loose
    /// thing the view's tree does not hold (a bench a world placed, #4072), carried from its parent.
    /// #9075: [`Sight::carry`] with `target` where it is at the sight's world time: one on a course of its own, or on a
    /// thing that is, or in a seat that runs, moved by its step ([`running_step`]) in its parent's frame, as
    /// `footprint_walk` and [`Sight::read`] read it.
    fn carry_now(
        &self,
        view: &View<'_>,
        target: Id,
        p: Vec3,
        keep: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, Vec3)> {
        let step = running_step(self.tree, self.kinds, target, self.now).unwrap_or(Vec3::ZERO);
        let n = self.tree.node(self.tree.handle(target)?)?;
        match n.parent() {
            Some(parent) if step != Vec3::ZERO => {
                let moved = step_in(self.tree, parent, step)?;
                let (parent, up) = up_one(self.tree, &n, p)?;
                self.carry(view, parent, up.plus(moved).ok()?, keep)
            }
            _ => self.carry(view, target, p, keep),
        }
    }

    fn carry(
        &self,
        view: &View<'_>,
        target: Id,
        p: Vec3,
        keep: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, Vec3)> {
        if let Some(found) = self.on_floor(view, target, p).filter(|(f, _)| keep(*f)) {
            return Some(found);
        }
        let n = self.tree.node(self.tree.handle(target)?)?;
        let (parent, up) = up_one(self.tree, &n, p)?;
        if let Some(found) = self.on_floor(view, parent, up).filter(|(f, _)| keep(*f)) {
            return Some(found);
        }
        self.floor_of(parent, up).filter(|(f, _)| keep(*f))
    }

    /// Point `at` of node `node`'s frame carried up the tree to the first node the view has a surface for (the open
    /// ground, or a building's floor), each slot's point included ([`up_one`]). #4120: up the world's own tree, which
    /// holds every part committed, not the town's: the town takes only parts that change its ground, so a take, a
    /// thing made into a slot, or a thing set down that walkers do not go round never reach it, and a take right
    /// after one was measured to where the thing had been (or to its holder's origin). The town's tree is read only
    /// for a node the world's does not hold.
    fn on_floor(&self, view: &View<'_>, node: Id, at: Vec3) -> Option<(Id, Vec3)> {
        let surfaces = view.surfaces();
        let (mut on, mut p) = (node, at);
        let mut below = None;
        for _ in 0..64 {
            if surfaces.contains_key(&on) {
                return self.on_its_deck(view, below, p).or(Some((on, p)));
            }
            let Some(n) = self.tree.handle(on).and_then(|h| self.tree.node(h)) else {
                break;
            };
            below = Some(on);
            (on, p) = up_one(self.tree, &n, p)?;
        }
        view.on_floor(node, at).map(|(f, p, _)| (f, p))
    }

    /// Where a walk to point `at` of node `node`'s frame goes when `node` is no floor but a host (#8529): a thing
    /// another thing is placed in or on, or a body that holds one. The point is resolved through the host to the floor
    /// the host stands on:
    /// - up the world's own tree, each slot's point included ([`up_one`]), to the first node the view has a surface
    ///   for. The world's tree, not the town's (#4120): the town's holds only what changes its ground, so a host set
    ///   down since the start, and every body, has no place in it, and the planner found the point on no floor;
    /// - a body on the way up (the holder of the thing, or of what the thing is in) stands where the controller has
    ///   it, not where the tree placed it at its birth: the walk is to where that body stands on its floor
    ///   ([`Sight::body_on_floor`]), within the walk's reach of it as of any point.
    ///
    /// - the open ground itself, for a thing it holds that stands on a deck: that deck (#11484).
    ///
    /// `None` when `node` is itself such a floor or is not in the world's tree (nothing to resolve), or no floor is
    /// found above it (the planner says so, as before).
    fn through_host(&self, body: Id, step: usize, node: Id, at: Vec3) -> Option<(Id, Vec3)> {
        let found = self.with_view(body, |view| {
            if view.surfaces().contains_key(&node) {
                let on = self.on_its_deck(view, self.walked_in(body, step, node), at);
                return on.map(|(floor, p)| Host::Floor(floor, p));
            }
            self.host_below(view, None, node, at)
        })??;
        match found {
            Host::Floor(floor, p) => Some((floor, p)),
            Host::Holder(holder) => Some(self.body_on_floor(body, self.bodies.get(&holder)?)),
        }
    }

    /// #8812: what point `at` of node `node`'s frame is on, up the world's own tree (each slot's point included,
    /// [`up_one`]): the first floor the view has a surface for, with the point there, or the body that holds it. The one
    /// reader of where an act's walk goes, whatever it walks to; `None` with neither above it.
    ///
    /// `below`: the thing that `node` holds and the point is one of, where that is known.
    fn host_below(
        &self,
        view: &View<'_>,
        mut below: Option<Id>,
        node: Id,
        at: Vec3,
    ) -> Option<Host> {
        let surfaces = view.surfaces();
        let (mut on, mut p) = (node, at);
        for _ in 0..64 {
            if self.bodies.contains_key(&on) {
                return Some(Host::Holder(on));
            }
            if surfaces.contains_key(&on) {
                let (floor, p) = self.on_its_deck(view, below, p).unwrap_or((on, p));
                return Some(Host::Floor(floor, p));
            }
            let n = self.tree.node(self.tree.handle(on)?)?;
            below = Some(on);
            (on, p) = up_one(self.tree, &n, p)?;
        }
        None
    }

    /// Of what `node` holds, the thing that the walk of `body` at step `step` goes to, or that holds it.
    fn walked_in(&self, body: Id, step: usize, node: Id) -> Option<Id> {
        let &(at_step, mut thing, _) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        for _ in 0..64 {
            let up = self.tree.node(self.tree.handle(thing)?)?.parent()?;
            if up == node {
                return Some(thing);
            }
            thing = up;
        }
        None
    }

    /// Point `p` of the open ground's frame on the floor of the deck that `thing`, which the ground holds, stands on
    /// (#11484). None where it stands on the ground, and for what the ground does not hold.
    fn on_its_deck(&self, view: &View<'_>, thing: Option<Id>, p: Vec3) -> Option<(Id, Vec3)> {
        let deck = view.deck_under(self.tree, thing?)?;
        Some((deck.floor, deck.carry(p, Quat::IDENTITY)?.0))
    }

    /// Where a body with pose `pose` is, carried by `on` from its frame's node ([`sim::reach::body_now`]): one in a slot
    /// where its slot is at this call's world time, a rider in a seat that runs where its run has it, not where its
    /// seat started (#8917).
    fn body_now(
        &self,
        pose: &replica::pose::Pose,
        on: impl Fn(Id, Vec3) -> Option<(Id, Vec3)>,
    ) -> Option<(Id, Vec3)> {
        let within = self.entry_at(pose.frame.node);
        let points = |thing, slot| crate::edit_places::point_of(self.tree, self.kinds, thing, slot);
        sim::reach::body_now(self.tree, pose, within.as_deref(), (&points, self.now), on)
    }

    /// The entry of the thing `node` is.
    fn entry_at(&self, node: Id) -> Option<std::borrow::Cow<'_, Json>> {
        entry_in(
            self.kinds,
            self.tree,
            &self.tree.node(self.tree.handle(node)?)?,
        )
    }

    /// Where body `b` is on a floor, seen for `body`'s build ([`Sight::body_now`], 0.135 E21): a seated, lying or
    /// riding body at its slot's point of the thing it is in now (a rider where its seat's run has it, #8917, and
    /// where that thing's own course has it, #11715), carried onto the floor under it; any other at its pose.
    /// A seat whose entry or floor is not found leaves the pose as it is.
    fn body_on_floor(&self, body: Id, b: &Moved) -> (Id, Vec3) {
        let found = self.with_view(body, |view| {
            self.body_now(&b.pose, |n, p| self.carry_now(view, n, p, &|_| true))
        });
        found
            .flatten()
            .unwrap_or((sim::walk::node_of(b), b.pose.position))
    }
}

impl Sight<'_> {
    /// #8563: [`Sight::through_root`] wherever the point lies on the plan: point `p` of node `target`'s frame on
    /// building floor `floor`, when the building's floor nearest its height is `floor`.
    fn root_onto(&self, target: Id, p: Vec3, floor: Id) -> Option<Vec3> {
        let building = self.tree.node(self.tree.handle(floor)?)?.parent()?;
        let p = crate::swing::into_frame(self.tree, target, p, building)?;
        self.floor_of(building, p)
            .filter(|(f, _)| *f == floor)
            .map(|(_, q)| q)
    }

    /// #8563: point `p` of node `target`'s frame on building floor `floor`, in that floor's frame, carried through the
    /// tree's root into the floor's building ([`crate::swing::into_frame`]): when the building's floor nearest the
    /// point's height ([`Sight::floor_of`]) is `floor` and the point is within [`OVER_FLOOR`] of the building's floors
    /// on the plan. A point held anywhere in the tree (a door placed at the world's top, in a building's outer wall) is
    /// found by where it is, not by which node holds it, so a reach and a swing are measured from a body inside as
    /// from one outside. `None` for a floor of no building, another storey, or a point off the building.
    fn through_root(&self, target: Id, p: Vec3, floor: Id) -> Option<Vec3> {
        let building = self.tree.node(self.tree.handle(floor)?)?.parent()?;
        let q = self.root_onto(target, p, floor)?;
        let p = crate::swing::into_frame(self.tree, target, p, building)?;
        let floors: Vec<Id> = self
            .tree
            .children(self.tree.handle(building)?)?
            .iter()
            .filter_map(|&c| self.tree.node(c))
            .filter(|f| plain(f.kind()) == import_eden::FLOOR)
            .map(|f| f.id())
            .collect();
        let [x, _, z] = extent(self.tree, &floors)?;
        let near = |v: i64, [lo, hi]: [i64; 2]| lo - OVER_FLOOR <= v && v <= hi + OVER_FLOOR;
        (near(p.x, x) && near(p.z, z)).then_some(q)
    }

    /// How far a body in slot `slot` of `thing` (numbered from 1 in its entry's order, as the places register them) is
    /// from the thing's point `point`, µm: from the body's edge at the seat to the point across x and z, and in height
    /// how far the point lies outside the body's reach above and below its feet, at the seat's stand point's height
    /// (the floor it took the seat from), both in the thing's own frame, so where the thing is placed and how it is
    /// turned change nothing. A point the entry does not declare is the thing itself, which the body is in: 0.
    fn reach_in_slot(&self, body: Id, thing: Id, slot: u64, point: &Name) -> Option<i64> {
        let build = *self.builds.get(&body)?;
        let n = self.tree.node(self.tree.handle(thing)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        sim::reach::in_slot(&entry, build, slot, point.as_str())
    }
}

impl Sight<'_> {
    /// #8300: the space the moving parts of `target` would sweep if its fields `sets` (by number) took those values,
    /// in the thing's frame: each part with its wedge, and how high the parts stand (its entry's `geometry.bounds_mm`;
    /// with none, as high as any body). None when no part would turn.
    fn sweeps_of(
        &self,
        target: Id,
        sets: &[(u64, replica::encode::Value)],
    ) -> Option<(
        Vec<(replica::kinds::parts::Part, replica::kinds::parts::Sweep)>,
        i64,
    )> {
        use replica::kinds::parts;
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let number = |field: &str| match entry.get("state")?.get(field)?.get("n")? {
            Json::Int(k) => u64::try_from(*k).ok(),
            _ => None,
        };
        let after = |field: &str| {
            let k = number(field)?;
            let (_, v) = sets.iter().find(|(f, _)| *f == k)?;
            parts::held_words(&entry, field, v)
        };
        let found = parts::sweeps(&entry, &parts::held(&entry, n.fields()), &after);
        if found.is_empty() {
            return None;
        }
        let high = match entry
            .get("geometry")
            .and_then(|g| g.get("bounds_mm"))
            .and_then(Json::arr)
            .and_then(|b| b.get(1))
        {
            Some(Json::Int(h)) => i64::try_from(*h).ok().and_then(|h| h.checked_mul(1000)),
            _ => None,
        };
        Some((found, high.unwrap_or(i64::MAX / 4)))
    }

    /// #8300: the sweeps `found` of `target`'s parts ([`Sight::sweeps_of`]) carried onto floor `floor`, seen for
    /// `body`'s build: each wedge on that floor, with the heights it spans there, from the part's foot up `high` µm. A
    /// floor of the thing's own (a building's) is its frame; any other is reached as a reach is ([`Sight::carry`]): the
    /// ground under the thing, or a floor of the building it stands in, from a body on either side of an outer door.
    /// Empty when the thing stands over no part of that floor (another building's).
    fn sweeps_onto(
        &self,
        body: Id,
        target: Id,
        floor: Id,
        (found, high): (
            &[(replica::kinds::parts::Part, replica::kinds::parts::Sweep)],
            i64,
        ),
    ) -> Vec<(replica::kinds::parts::Sweep, [i64; 2])> {
        let own_floor = self
            .tree
            .handle(floor)
            .and_then(|h| self.tree.node(h))
            .is_some_and(|f| {
                f.parent() == Some(target) && f.place().is_none_or(|p| p.position == Vec3::ZERO)
            });
        // #8563: a thing held at the world's top is carried into a building through the tree's root, when its part's
        // pivot lies by the building's floors ([`Sight::through_root`]); the leaf's edge, a part's length past the
        // pivot, goes with it wherever it lies.
        let on = |p: Vec3, by_floors: bool| {
            if own_floor {
                return Some(p);
            }
            self.with_view(body, |view| {
                self.carry(view, target, p, &|f| self.same_frame(f, floor))
            })
            .flatten()
            .map(|(_, q)| q)
            .or_else(|| match by_floors {
                true => self.through_root(target, p, floor),
                false => self.root_onto(target, p, floor),
            })
        };
        found
            .iter()
            .filter_map(|(part, s)| {
                let foot = part.pivot.y;
                let pivot = on(Vec3::new(s.pivot[0], foot, s.pivot[1]), true)?;
                let end = |d: [i64; 2]| {
                    on(Vec3::new(s.pivot[0] + d[0], foot, s.pivot[1] + d[1]), false)
                        .map(|q| [q.x - pivot.x, q.z - pivot.z])
                };
                let carried = replica::kinds::parts::Sweep {
                    pivot: [pivot.x, pivot.z],
                    from: end(s.from)?,
                    to: end(s.to)?,
                    turn_mdeg: s.turn_mdeg,
                };
                Some((carried, [pivot.y, pivot.y.saturating_add(high)]))
            })
            .collect()
    }

    /// #8300: an approach's aim `aim` (on floor `floor`, at the move's point `at`) moved clear of what a part of the
    /// run's thing would sweep, by the body's radius and how near a walk comes to its end ([`skills::route::AT_GOAL`]),
    /// so the body stands outside the swing when the move starts: of the places round the point within a hand's reach
    /// ([`SWING_RINGS_MM`], every [`SWING_STEP_MDEG`]) that are so clear and that the body can stand on and walk to
    /// (#8354), the one nearest the body; with none, the place nearest the aim that is. The walk's floor, its point and
    /// its aim: each place is judged on the floor it lies on ([`sim::walk::View::level_under`]), and a doorway's mouth,
    /// or the door's own doorway, counts as `walk_end`'s mouth search counts it (#8563: by an outer door whose point
    /// lies on the ground in its doorway, every clear place on the ground side is in the swing, and the clear ones lie
    /// on the building's floor, so the walk goes to that floor and the point is carried onto it).
    fn clear_of_swing(
        &self,
        body: Id,
        aim: Vec3,
        floor: Id,
        at: Vec3,
        door: Option<Id>,
    ) -> (Id, Vec3, Vec3) {
        let Some((thing, sets)) = self.swing_sets.get(&body) else {
            return (floor, at, aim);
        };
        let Some(found) = self.sweeps_of(*thing, sets) else {
            return (floor, at, aim);
        };
        let sweeps: Vec<_> = self
            .sweeps_onto(body, *thing, floor, (&found.0, found.1))
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        let clear = self.radius_of(body) + skills::route::AT_GOAL;
        let held = |q: [i64; 2]| sweeps.iter().any(|s| s.holds(q, clear));
        if !held([aim.x, aim.z]) {
            return (floor, at, aim);
        }
        let me = self.bodies.get(&body);
        let from = me.map_or(aim, |b| b.pose.position);
        let mine = me.map(sim::walk::node_of);
        // #8354: a place the body can stand on and walk to from where it stands (one map lookup each, no route
        // search): by a door in a wall, half the ring is past the wall, and some of it in the wall. #8563: on the floor
        // the place lies on, which past an outer door's wall is the building's, not the ground's.
        let stands = |q: [i64; 2]| -> Option<(Id, Vec3)> {
            let Some(me) = me else {
                return Some((floor, Vec3::new(q[0], aim.y, q[1])));
            };
            self.with_view(body, |view| {
                let ground = view.ground();
                let p = crate::swing::into_frame(
                    self.tree,
                    floor,
                    Vec3::new(q[0], aim.y, q[1]),
                    ground,
                )?;
                // Asked for on the open ground: the ground there, not a floor over it that is nearer the body (#11941).
                let on = (floor == ground)
                    .then(|| view.ground_under(me, p))
                    .flatten();
                let (node, p) = on.or_else(|| view.level_under(me, p))?;
                let p = view.stand_reached_at_door(
                    node,
                    p,
                    (sim::walk::node_of(me), me.pose.position),
                    door,
                )?;
                // The map snaps a place to its own grid: the place it gives is judged clear of the swing again.
                let on = match node == floor {
                    true => p,
                    false => crate::swing::into_frame(self.tree, node, p, floor)?,
                };
                (!held([on.x, on.z])).then_some((node, p))
            })
            .flatten()
        };
        let gap =
            |q: [i64; 2]| (i128::from(q[0] - from.x)).pow(2) + (i128::from(q[1] - from.z)).pow(2);
        let round = SWING_RINGS_MM.iter().flat_map(|r| {
            (0..360_000 / SWING_STEP_MDEG).filter_map(move |k| {
                let v = replica::pose::Quat::from_yaw_mdeg(k * SWING_STEP_MDEG)
                    .ok()?
                    .rotate(Vec3::new(r * 1000, 0, 0))
                    .ok()?;
                Some([at.x + v.x, at.z + v.z])
            })
        });
        let found = round
            .filter(|q| !held(*q))
            .filter_map(|q| Some((q, stands(q)?)))
            .min_by_key(|(q, (node, _))| (Some(*node) != mine, gap(*q)));
        // With no such place, the aim pushed out of every sweep.
        let swept = || {
            let q = sweeps
                .iter()
                .fold([aim.x, aim.z], |q, s| s.clear_of(q, clear));
            (floor, at, Vec3::new(q[0], aim.y, q[1]))
        };
        match found {
            Some((_, (node, p))) if node == floor => (floor, at, p),
            // The walk goes to the place's own floor, the point carried there through the tree's root (a door at the
            // world's top is in no building's subtree).
            Some((_, (node, p))) => crate::swing::into_frame(self.tree, floor, at, node)
                .map_or_else(swept, |at| (node, at, p)),
            None => swept(),
        }
    }

    /// How far a body keeps clear of a part's sweep, µm: its class's radius.
    fn radius_of(&self, body: Id) -> i64 {
        self.builds
            .get(&body)
            .map_or(replica::kinds::sizes::Size::Standard.radius_mm(), |b| {
                b.size.radius_mm()
            })
            * 1000
    }
}

/// Point `at` of `floor`'s frame, µm, in the open ground's (#8746).
pub(crate) fn on_ground(tree: &Tree, floor: Id, ground: Id, at: Vec3) -> Option<Vec3> {
    sim::ground::scene::xform_to(tree, tree.handle(floor)?, tree.handle(ground)?)
        .ok()?
        .point(at)
        .ok()
}

/// What a body reaches for, its thing argument named, and the floor the body stands on with its point there.
type Ends = (Id, (Id, Vec3));

impl Sight<'_> {
    /// How far `target` is from `body`, and, when no floor holds both, the two ends ([`Ends`]). To another
    /// body, from feet to feet, each where it is ([`body_where`]: a seated one at its seat); to a thing, from the body's
    /// edge to its point or its nearest surface ([`Sight::to_thing`]), else from its feet to the thing's place
    /// ([`node_where`]); across x and z, and in height beyond the body's reach above and below its feet
    /// ([`off_height`]). Both ends are always read in one frame (#11715): the body's floor's when that floor reaches the
    /// thing, else the zone's.
    fn measured(&self, body: Id, target: Id, point: &Name) -> Option<(i64, Option<Ends>)> {
        let me = self.bodies.get(&body)?;
        // C23: a move at the body itself, or at the thing argument its run named.
        let target = match point.as_str() {
            AT_SELF => return Some((0, None)),
            AT_ARG => *self.toward.get(&body)?,
            _ => target,
        };
        // A thing in the body's own hand is within its reach (#3715): a held kettle's switch.
        let parent = self
            .tree
            .handle(target)
            .and_then(|h| self.tree.node(h)?.parent());
        if parent == Some(body) {
            return Some((0, None));
        }
        // A body in a slot of the thing it acts on (a helm and its key, a chess seat and the board) reaches from its
        // seat (0.135 E13): its controller pose is the seat's frame at zero, which measures nothing on any floor.
        if me.pose.support == replica::pose::Support::Slot && me.pose.frame.node == target {
            return self
                .reach_in_slot(body, target, me.pose.frame.slot?, point)
                .map(|d| (d, None));
        }
        // Each body where it is (0.135 E21): a seated one at its slot of the thing it is in, not its slot frame's zero.
        let (floor, a) = self.body_on_floor(body, me);
        if let Some(d) = self.to_thing(body, floor, a, target, point) {
            return Some((d, None));
        }
        // #11715: no floor holds both, so both are read in the zone's one frame, turns and courses included, as intake
        // measures them: never one on its floor and the other in the zone, which is off by where the building stands.
        let at = |b: &Moved| body_where(self.tree, self.kinds, b.id, Some(&b.pose), self.now);
        let from = at(me)?;
        let b = match self.bodies.get(&target) {
            Some(t) => at(t)?,
            None => node_where(self.tree, self.kinds, target, self.now)?,
        };
        let reach = sim::slots::standing_reach(*self.builds.get(&body)?);
        let v = off_height(from.y, reach, b.y, b.y);
        let d = with_height(flat([from.x, from.z], [b.x, b.z]), v);
        Some((d, Some((target, (floor, a)))))
    }

    /// Whether `target` stands on another floor than `body` at `at` (a floor and a point on it), and neither of the two
    /// is in a doorway or on a stair that joins the floors ([`View::in_passage_joined`], as [`Sight::to_thing`] asks of
    /// a point, #8563). A target on no floor is, from a building's floor, and is not from the open ground.
    fn divided(&self, body: Id, (floor, at): (Id, Vec3), target: Id) -> bool {
        let there = (self.bodies.get(&target)).map(|t| self.body_on_floor(body, t));
        if there.is_some_and(|(on, _)| self.same_frame(on, floor)) {
            return false;
        }
        let of = self.tree.handle(floor).and_then(|h| self.tree.node(h));
        let indoors = of.is_some_and(|n| plain(n.kind()) == import_eden::FLOOR);
        self.with_view(body, |view| {
            let there = there
                .or_else(|| {
                    self.carry_now(view, target, Vec3::ZERO, &|f| self.same_frame(f, floor))
                })
                .or_else(|| self.on_floor(view, target, Vec3::ZERO));
            there.map_or(indoors, |(on, p)| {
                !self.same_frame(on, floor)
                    && !view.in_passage_joined(on, p, floor)
                    && !view.in_passage_joined(floor, at, on)
            })
        })
        .unwrap_or(indoors)
    }
}

impl Reach for Sight<'_> {
    fn laid(&self, node: Id, at: Vec3) -> Option<Vec3> {
        let n = self.tree.node(self.tree.handle(node)?)?;
        laid_on_drawn_shape(&n, self.kinds.get(entry_of(&n))?, at)
    }

    fn free_ground(
        &self,
        mine: &sim::forms::free_ground::Lain,
        others: &[sim::forms::free_ground::Lain],
        again: bool,
    ) -> Option<sim::forms::free_ground::Free> {
        self.ground_to_lie(mine, others, again)
    }

    /// #8300: the point on the part where it is now and once moved, the entry as written posed each way.
    fn touch(
        &self,
        target: Id,
        point: &Name,
        sets: &[(u64, replica::encode::Value)],
    ) -> Option<(Vec3, Vec3)> {
        use replica::kinds::parts;
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_as_written(self.kinds, self.tree, &n)?;
        let name = point.as_str().rsplit(':').next()?;
        entry.get("points")?.get(name)?.get("part")?;
        let fields = n.fields();
        let now = parts::held(&entry, fields);
        let number = |field: &str| match entry.get("state")?.get(field)?.get("n")? {
            Json::Int(k) => u64::try_from(*k).ok(),
            _ => None,
        };
        let after = |field: &str| {
            number(field)
                .and_then(|k| sets.iter().find(|(f, _)| *f == k))
                .and_then(|(_, v)| parts::held_words(&entry, field, v))
                .or_else(|| now(field))
        };
        // A part at rest leaves its points where the entry writes them.
        let at = |posed: Option<Json>| {
            let p = posed.unwrap_or_else(|| entry.as_ref().clone());
            let a = p.get("points")?.get(name)?.get("at_mm")?;
            let mm = |i: usize| match a.arr()?.get(i)? {
                Json::Int(v) => i64::try_from(*v).ok()?.checked_mul(1000),
                _ => None,
            };
            Some(Vec3::new(mm(0)?, mm(1)?, mm(2)?))
        };
        Some((
            at(parts::posed(&entry, &now))?,
            at(parts::posed(&entry, &after))?,
        ))
    }

    fn out_of_sight(&self, out: &[Effect], body: Id, named: &BTreeSet<Id>) -> Option<Refusal> {
        not_in_sight((self.tree, self.closed, out), body, named)
    }

    /// #9214: decided by the rules as it was when the act was asked ([`crate::needs::landing`]).
    fn still_needed(
        &self,
        out: &[Effect],
        body: Id,
        node: Id,
        (form, args): (&str, &skills::form_runner::Args),
        others: &BTreeMap<u64, Vec<Id>>,
        moved: &BTreeSet<Id>,
    ) -> Result<(), Told> {
        let at = self.tree.handle(node).and_then(|h| self.tree.node(h));
        at.and_then(|n| entry_in(self.kinds, self.tree, &n))
            .map_or(Ok(()), |entry| {
                let asked = (&*entry, form, args);
                let entries = Entries::of(self.kinds, self.closed);
                let world = (self.tree, None, entries, out, Some(others));
                crate::needs::landing(world, body, node, asked, self.now)?;
                let pose = self.bodies.get(&body).map(|b| &b.pose);
                let me = body_where(self.tree, self.kinds, body, pose, self.now);
                let at = (me, node_where(self.tree, self.kinds, node, self.now));
                let world = (self.tree, entries, out);
                let who = (node, body);
                named_right(
                    world,
                    &entry,
                    form,
                    args,
                    who,
                    at,
                    AskedAt::Since(moved),
                    self.now,
                )
                .map_err(|r| moved_away(r, "before you were done"))
            })
    }

    /// Its entry's `motion`, when no hand carries it.
    fn pushed(&self, out: &[Effect], going: sim::slots::hands::Going<'_>) -> Option<String> {
        use sim::slots::hands::Going;
        let of = |kind: &str| self.kinds.get(replica::world_model::plain(kind));
        let kept;
        let entry = match going {
            Going::Kind(k) => of(k)?,
            Going::Thing(t) => match self.tree.handle(t).and_then(|h| self.tree.node(h)) {
                Some(n) => {
                    kept = entry_in(self.kinds, self.tree, &n)?;
                    &*kept
                }
                None => of(sim::forms::amounts::kind_now(self.tree, out, t)?.as_str())?,
            },
        };
        let how = entry.get("motion")?.get("how")?.str()?;
        (!matches!(how, "one_hand" | "two_hands")).then(|| how.to_owned())
    }

    fn follows(&self, out: &[Effect], from: usize) -> R<Vec<Effect>> {
        crate::follows::entries_with(self.kinds, self.tree, out, from)
    }

    fn followed(&self, node: Id, field: u64) -> bool {
        let n = self.tree.handle(node).and_then(|h| self.tree.node(h));
        let entry = n.and_then(|n| entry_as_written(self.kinds, self.tree, &n));
        entry.is_some_and(|e| replica::kinds::follows::fields(&e).contains(&field))
    }

    /// #8300: each body, on whichever floor it stands, whose edge is within the sweep carried onto that floor
    /// ([`Sight::sweeps_onto`]) at a height the parts span, with the place nearest it clear of every part's sweep by its
    /// radius.
    fn in_swing(
        &self,
        _body: Id,
        target: Id,
        sets: &[(u64, replica::encode::Value)],
    ) -> Vec<(Id, [i64; 2])> {
        let Some((found, high)) = self.sweeps_of(target, sets) else {
            return Vec::new();
        };
        // Each body on its own floor, whichever it is: the swing carried onto it, and held there only at the heights
        // the parts span, so a Soul inside an outer door counts as one outside it does, and one a storey up does not.
        let mut onto: BTreeMap<Id, Vec<(replica::kinds::parts::Sweep, [i64; 2])>> = BTreeMap::new();
        let mut out = Vec::new();
        for (id, b) in self.bodies.iter() {
            // Each body seen through its own build's view: the actor may be no body (a timer's world form, #8354).
            let (on, p) = self.body_on_floor(*id, b);
            let sweeps = onto
                .entry(on)
                .or_insert_with(|| self.sweeps_onto(*id, target, on, (&found, high)));
            let (r, tall) = (
                self.radius_of(*id),
                self.builds
                    .get(id)
                    .map_or(sim::slots::STANDARD_BUILD.height_mm, |b| b.height_mm)
                    .saturating_mul(1000),
            );
            let held: Vec<_> = sweeps
                .iter()
                .filter(|(s, [low, top])| {
                    p.y < *top && *low < p.y.saturating_add(tall) && s.holds([p.x, p.z], r)
                })
                .map(|(s, _)| *s)
                .collect();
            if held.is_empty() {
                continue;
            }
            let clear = held.iter().fold([p.x, p.z], |q, s| s.clear_of(q, r));
            out.push((*id, clear));
        }
        out
    }

    /// How far [`Sight::measured`] says, but beyond every touch for a hand, a foot or a body at what
    /// [`Reach::cut_off`] tells.
    fn distance(
        &self,
        body: Id,
        effector: &Effector,
        _: Option<&Name>,
        target: Id,
        point: &Name,
    ) -> Option<i64> {
        let (d, by) = self.measured(body, target, point)?;
        let touches = *effector != Effector::Aim && d <= REACH_MOST;
        let apart = touches && by.is_some_and(|(t, at)| self.divided(body, at, t));
        Some(if apart { REACH_MOST + 1 } else { d })
    }

    fn cut_off(&self, body: Id, target: Id, point: &Name) -> Option<i64> {
        let (d, by) = self.measured(body, target, point)?;
        let (target, at) = by?;
        (d <= REACH_MOST && self.divided(body, at, target)).then_some(d)
    }

    /// The thing argument this body's run named, for a move at it ([`AT_ARG`]). The record that names it is seen by
    /// everyone, so a thing in a closed container is not named (#4339): the record keeps the form's own node.
    fn aimed(&self, body: Id, point: &Name) -> Option<Id> {
        if point.as_str() != AT_ARG {
            return None;
        }
        let thing = *self.toward.get(&body)?;
        let mut up = self.tree.node(self.tree.handle(thing)?)?.parent();
        while let Some(p) = up {
            let n = self.tree.node(self.tree.handle(p)?)?;
            let closes = match entry_in(self.kinds, self.tree, &n) {
                Some(e) => Closed::closes(&e),
                None => crate::closed::kept::closes(n.kind().as_str()),
            };
            if closes {
                return None;
            }
            up = n.parent();
        }
        Some(thing)
    }

    /// #5063: a thing is seen from afar when it stands on the body's own floor, found where it is ([`Sight::carry`]),
    /// not by what holds it in the tree (a bench placed by a cottage's door is on the open ground): a body on the open
    /// ground sees what stands on the open ground, one on a building's floor what that floor carries. A thing on
    /// another building's floor, or a storey up or down, is behind a wall. Ground cover's floors (a lawn, a path) are
    /// the open ground's.
    fn seen(&self, body: Id, thing: Id) -> bool {
        let Some(me) = self.bodies.get(&body) else {
            return false;
        };
        let floor = self.body_on_floor(body, me).0;
        if let Some(b) = self.bodies.get(&thing) {
            return self.body_on_floor(body, b).0 == floor;
        }
        self.with_view(body, |v| self.carry(v, thing, Vec3::ZERO, &|_| true))
            .flatten()
            .is_some_and(|(f, _)| f == floor)
    }

    /// #7374: where the point `point` of `target` lies from `body`'s feet on its floor (x and z), the point carried onto
    /// that floor as [`Sight::to_thing`] carries it, and the body's edge (its build's radius, as `to_thing` measures
    /// from): what a move that goes round its contact goes round. None for a body in a slot, or a point its thing's
    /// entry does not declare.
    fn round(&self, body: Id, target: Id, point: &Name) -> Option<([i64; 2], i64)> {
        let me = self.bodies.get(&body)?;
        if me.pose.support == replica::pose::Support::Slot {
            return None;
        }
        let (floor, a) = self.body_on_floor(body, me);
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let at = sim::reach::um(
            entry
                .get("points")
                .and_then(|ps| ps.get(point.as_str()))
                .and_then(|p| p.get("at_mm")),
        )?;
        let at = laid_on_drawn_shape(&n, &entry, at).unwrap_or(at);
        let p = self
            .with_view(body, |view| {
                self.carry(view, target, at, &|f| self.same_frame(f, floor))
            })
            .flatten()?
            .1;
        let edge = self.builds.get(&body)?.size.radius_mm() * 1000;
        Some(([p.x - a.x, p.z - a.z], edge))
    }

    /// #8187: where `body` may stand to make a move of reach `reach` at the point `point` its entry declares of
    /// `target` (a thing argument's thing at its origin, when the point stands for one), on the open ground's plan, as
    /// a walk to a point is given: the point laid and carried onto the body's floor as [`Sight::to_thing`] carries it;
    /// the place nearest it ([`View::stand_near`]) within the reach and the body's edge, less how near a walk comes to
    /// its end ([`skills::route::AT_GOAL`]), and at most [`STAND_WITHIN_MOST`], of it; joined on foot to where the
    /// body stands ([`View::stand_reached`]); where a walk to that point of the plan ends on the body's own floor
    /// ([`View::level_under`]), its feet at the terrain's height on the open ground; and kept only when the move's own
    /// measure from there ([`Sight::to_thing`], height and all) is within its reach less
    /// [`skills::route::AT_GOAL`], and within its reach from places all round it the walk may end at, at the ground's
    /// height there ([`ends_round`]). Lookups only: it runs on the clock, so no
    /// walk is searched for. None for a body in a slot (it rises first), a move at a body or at a point the entry does
    /// not declare (a seat's contact), or no such place.
    fn stand_within(&self, body: Id, target: Id, point: &Name, reach: i64) -> Option<[i64; 2]> {
        let me = self.bodies.get(&body)?;
        if me.pose.support == replica::pose::Support::Slot {
            return None;
        }
        let target = match point.as_str() {
            AT_SELF => return None,
            AT_ARG => *self.toward.get(&body)?,
            _ => target,
        };
        if self.bodies.contains_key(&target) {
            return None;
        }
        let (floor, _) = self.body_on_floor(body, me);
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        // A point its entry declares, or the thing a thing argument names (its origin); none for another contact (a
        // seat's, which its walk goes to).
        let declared = um(entry
            .get("points")
            .and_then(|ps| ps.get(point.as_str()))
            .and_then(|p| p.get("at_mm")));
        let at = match declared {
            Some(at) => at,
            None if point.as_str() == AT_ARG => Vec3::ZERO,
            None => return None,
        };
        let at = laid_on_drawn_shape(&n, &entry, at).unwrap_or(at);
        let edge = self.builds.get(&body)?.size.radius_mm() * 1000;
        let within = (reach + edge - skills::route::AT_GOAL).min(STAND_WITHIN_MOST);
        if within <= 0 {
            return None;
        }
        self.with_view(body, |view| {
            let (on, p) = self.carry(view, target, at, &|f| self.same_frame(f, floor))?;
            // The place nearest the point, and joined on foot to where the body stands (lookups only: no walk is
            // searched for on the clock).
            let near = view.stand_near(on, p, within, None)?;
            let spot = view.stand_reached(on, near, (sim::walk::node_of(me), me.pose.position))?;
            let to_plan = sim::ground::scene::xform_to(
                self.tree,
                self.tree.handle(on)?,
                self.tree.handle(view.ground())?,
            )
            .ok()?;
            let plan = to_plan.point(spot).ok()?;
            // Where a walk to that point of the plan ends (`walk x,z`: the level nearest the body's own,
            // [`View::level_under`]): kept only on the body's own floor, so a place on the storey above is not
            // named to a body below it.
            let (level, landed) = view.level_under(me, plan)?;
            if level != on || on != floor || (landed.y - spot.y).abs() > skills::route::AT_GOAL {
                return None;
            }
            // The open ground's places are a plan at 0; a body there stands on its terrain (#3227).
            let feet = if on == view.ground() {
                on_surface(view, on, body, landed)?
            } else {
                landed
            };
            // Within reach from anywhere the walk may end, as near as it comes to its end: across the ground, and on
            // a slope as much lower or higher as that leaves it.
            let within = |from: Vec3, most: i64| {
                self.to_thing_in(view, body, on, from, (&n, &entry), point)
                    .is_some_and(|gap| gap <= most)
            };
            (within(feet, reach - skills::route::AT_GOAL)
                && ends_round(view, on, body, feet).all(|end| within(end, reach)))
            .then_some([plan.x, plan.z])
        })
        .flatten()
    }

    /// #8530: why [`Sight::stand_within`] named no place, asked only when it named none: the body is in a slot
    /// ([`NoStand::InSlot`]; one a moving thing carries [`NoStand::Riding`], #8917); no place a body may stand lies within the move's reach of the point, carried onto the
    /// body's floor ([`View::stand_near`] finds none: [`NoStand::NoPlace`]); or
    /// one does, and the nearest is not joined on foot to where the body stands ([`View::stand_reached`]:
    /// [`NoStand::NotJoined`]). None for a reach whose search would be empty or past [`STAND_WITHIN_MOST`]. None otherwise (a body, a point the entry does not declare or on another floor, a place that the
    /// stricter checks of `stand_within` turned down): the words say nothing more. Lookups only, as `stand_within`.
    fn no_stand(
        &self,
        body: Id,
        target: Id,
        point: &Name,
        reach: i64,
    ) -> Option<sim::moves::NoStand> {
        use sim::moves::NoStand;
        let me = self.bodies.get(&body)?;
        let target = match point.as_str() {
            AT_SELF => return None,
            AT_ARG => *self.toward.get(&body)?,
            _ => target,
        };
        if self.bodies.contains_key(&target) {
            return None;
        }
        if me.pose.support == replica::pose::Support::Slot {
            // #8917: a rider never rises; only what carries it takes it out.
            if sim::reach::rides(self.tree, me.pose.frame) {
                return Some(NoStand::Riding);
            }
            return Some(NoStand::InSlot);
        }
        let (floor, _) = self.body_on_floor(body, me);
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let declared = um(entry
            .get("points")
            .and_then(|ps| ps.get(point.as_str()))
            .and_then(|p| p.get("at_mm")));
        let at = match declared {
            Some(at) => at,
            None if point.as_str() == AT_ARG => Vec3::ZERO,
            None => return None,
        };
        let at = laid_on_drawn_shape(&n, &entry, at).unwrap_or(at);
        let edge = self.builds.get(&body)?.size.radius_mm() * 1000;
        // A reach too short for any walk's end, or beyond the search's bound: nothing is known of places, so nothing
        // is said (#8530 review).
        let within = reach + edge - skills::route::AT_GOAL;
        if within <= 0 || within > STAND_WITHIN_MOST {
            return None;
        }
        self.with_view(body, |view| {
            // A point on another floor (a storey up) has its places there: not this body's to judge.
            let (on, p) = self.carry(view, target, at, &|f| self.same_frame(f, floor))?;
            let Some(near) = view.stand_near(on, p, within, None) else {
                return Some(NoStand::NoPlace);
            };
            view.stand_reached(on, near, (sim::walk::node_of(me), me.pose.position))
                .is_none()
                .then_some(NoStand::NotJoined)
        })
        .flatten()
    }

    /// #8746: a point of a floor's frame on the open ground's plan, by the tree's transforms, kept only where a walk of
    /// `body` there ends on that floor, both as [`Sight::stand_within`] does for its place.
    fn on_plan(&self, body: Id, floor: Id, at: Vec3) -> Option<[i64; 2]> {
        let me = self.bodies.get(&body)?;
        self.with_view(body, |view| {
            let p = on_ground(self.tree, floor, view.ground(), at)?;
            (view.level_under(me, p)?.0 == floor).then_some([p.x, p.z])
        })
        .flatten()
    }

    /// P4e R3: the side of `body` the thing its aimed move aims at lies on (the thing [`Reach::aimed`] gives, else
    /// `target`): the body's forward `f` is its facing turning +x on the level (in a slot, the way its slot faces: the
    /// thing's +z turned by the slot's own yaw), `d` runs from the body to the target,
    /// both on the body's floor (x and z), `cross = f.x * d.z - f.z * d.x`; `cross > 0` is the right, `< 0` the left.
    /// None within about 10° of straight ahead or behind (`cross² * 100 <= 3 * |f|² * |d|²`), for a body in a slot of
    /// a thing that moves (a ride), or with no position for either.
    fn side(&self, body: Id, target: Id, point: &Name) -> Option<sim::moves::Side> {
        let me = self.bodies.get(&body)?;
        // A body faces along its +x; one in a slot (seated, lying, or standing at a lectern) faces the way its slot
        // does, the thing's +z turned by the slot's own yaw (`sim::slots::PlaceAt::front`), its pose being in the
        // thing's axes.
        let forward = if me.pose.support == replica::pose::Support::Slot {
            let node = self.tree.node(self.tree.handle(me.pose.frame.node)?)?;
            let entry = entry_in(self.kinds, self.tree, &node)?;
            if entry.get("ride").is_some() {
                return None;
            }
            let yaw = replica::kinds::defined::slot_yaw(node.fields(), &entry, me.pose.frame.slot?);
            sim::slots::slot_front(yaw).ok()?
        } else {
            Vec3::new(1_000_000, 0, 0)
        };
        let target = self.aimed(body, point).unwrap_or(target);
        // Where a pose of `body` stands on a floor, carried as a seated body's seat is ([`sim::reach::body_at`]).
        let on = |pose: &replica::pose::Pose| {
            let within = self.entry_at(pose.frame.node);
            self.with_view(body, |view| {
                sim::reach::body_at(pose, within.as_deref(), |n, p| {
                    self.carry(view, n, p, &|_| true)
                })
            })
            .flatten()
        };
        let (floor, a) = on(&me.pose)?;
        let mut ahead = me.pose;
        ahead.position = ahead
            .position
            .plus(me.pose.orientation.rotate(forward).ok()?)
            .ok()?;
        let (_, a2) = on(&ahead)?;
        let b = match self.bodies.get(&target) {
            Some(t) => on(&t.pose).filter(|(g, _)| self.same_frame(*g, floor))?.1,
            None => {
                self.with_view(body, |v| {
                    self.carry(v, target, Vec3::ZERO, &|f| self.same_frame(f, floor))
                })
                .flatten()?
                .1
            }
        };
        let f = [i128::from(a2.x - a.x), i128::from(a2.z - a.z)];
        let d = [i128::from(b.x - a.x), i128::from(b.z - a.z)];
        let cross = f[0] * d[1] - f[1] * d[0];
        let (ff, dd) = (f[0] * f[0] + f[1] * f[1], d[0] * d[0] + d[1] * d[1]);
        if cross.checked_mul(cross)?.checked_mul(100)? <= ff.checked_mul(dd)?.checked_mul(3)? {
            return None;
        }
        Some(if cross > 0 {
            sim::moves::Side::Right
        } else {
            sim::moves::Side::Left
        })
    }
}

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

/// #9046: the place-classes jobs out on the edit checker, oldest first, each the things it judges again. The checker
/// takes them in order and answers each once (`Event::PlacesNoneTake`), so each answer is the front job's.
#[derive(Debug, Default)]
struct PlacesOut(std::collections::VecDeque<BTreeSet<Id>>);

impl PlacesOut {
    fn sent(&mut self, touched: &BTreeSet<Id>) {
        self.0.push_back(touched.clone());
    }

    /// The front job is back, or (`all`, the edit checker gone) none will come back.
    fn back(&mut self, all: bool) {
        match all {
            true => self.0.clear(),
            false => _ = self.0.pop_front(),
        }
    }

    /// Whether a job out judges `thing` again.
    fn judging(&self, thing: Id) -> bool {
        self.0.iter().any(|t| t.contains(&thing))
    }
}

/// A form's links from a body that sat it on a seat of another thing (E14b: a lecture's listener on the hall's
/// bench): the form's node, the seat (its thing and slot), the links' types, and whether the body was seen in it.
#[derive(Clone, Debug)]
struct Tie {
    node: Id,
    on: Id,
    slot: u64,
    links: Vec<String>,
    /// #7417: the body's Soul (the body itself without joins): a form's link `from` the Soul ends at it, not at the
    /// body, and is the tie's as much as one from the body.
    soul: Id,
    seated: bool,
    /// #5774: held standing in a standing slot a `reparent` of the actor handed it into (no `sit` or `lie` step).
    stand: bool,
    /// #5774: it left the seat by a form of the tie's own thing (a pool player's `rack` walks it to the table's end),
    /// whose standing hold keeps its links.
    own: bool,
    /// #6608: the fields the thing's own leave by rising sets (a piano's `stop`: `music` back to silent), each its
    /// number and value: written when the body leaves the seat by another act and no holder of its links is left.
    sets: Vec<(u64, replica::encode::Value)>,
    /// #7943: how near the thing its members belong, µm, when every link the form makes is a role whose places are
    /// near the thing in no slot of its own ([`skills::form_runner::role_within`]: a guest about the party table). Such
    /// a member who leaves its seat by another act (it stands to use a thing there) keeps its links while its body
    /// stays that near; farther, they end as E14b ends any other. None: the seat is the place, as before.
    near: Option<i64>,
}

/// #11276: the vehicle an act steers and the way it is asked; #11936: or, for one that names no place, its form and its
/// place argument.
pub type Steered = (
    Id,
    BTreeMap<u64, replica::encode::Value>,
    Option<(String, String)>,
);

mod free_ground;
mod leads;
pub(crate) use leads::told as told_where;
pub mod made_anew;
mod membership;
mod ways;

/// #9221: a link a body holds only while it is about the thing: its type says how far it may be (`within_mm`, a
/// question's asker at its stand). The world ends it once the body is farther or its Soul is away.
#[derive(Clone, Debug, PartialEq)]
struct AboutLink {
    body: Id,
    node: Id,
    ty: String,
    /// Where the body stood when the world first saw it hold the link, its node and its point there. A walk to a thing
    /// may end a little off it, beside whoever is in the way ([`HELD_BESIDE_MM`]), and be done: that body is not
    /// dropped where it was let in, however near the thing `within_mm` is (#10978).
    began: Option<(Id, Vec3)>,
    /// The body had the thing in its hands then: it walked to nothing, so nothing beyond `within_mm` is let pass once
    /// it has set the thing down or handed it on (#11939).
    in_hand: bool,
}

/// How far beyond its link's reach a walk to the thing may still end and be done, beside whoever stands in its way, µm.
const LET_IN_BESIDE: i64 = crate::bodies::HELD_BESIDE_MM as i64 * 1_000;
/// A body this near where it began to hold the link stands there still, µm (a walker's goal tolerance).
const STOOD: i64 = crate::bodies::STOPPED_SHORT_MM as i64 * 1_000;

/// How far from its thing one end of the link `name` of `entry` may be and keep it, µm ([`AboutLink`]); none when its
/// type says no distance.
fn link_within(entry: &Json, name: &str) -> Option<i64> {
    let def = entry.get("links")?.get(name)?;
    if name == "owner"
        || !membership::public(def)
        || !matches!(def.get("from")?.str()?, "body" | "soul")
    {
        return None;
    }
    // A kind's own check holds it to 100 km (`replica::kinds::defined`). Any here fits in µm.
    match def.get("within_mm")? {
        Json::Int(n) if (1..=9_007_199_254_740_991).contains(n) => {
            i64::try_from(*n).ok()?.checked_mul(1000)
        }
        _ => None,
    }
}

impl AboutLink {
    // Re-read the declaration for a held link just as on restart. Keep only
    // the watched pair and type in memory, never a previous entry's limits.
    fn current(&self, kinds: &Json, tree: &Tree) -> Option<(i64, Option<membership::Membership>)> {
        let node = tree.node(tree.handle(self.node)?)?;
        if node.audience() != replica::world_model::Audience::Everyone {
            return None;
        }
        let entry = entry_as_written(kinds, tree, &node)?;
        let name = self.ty.split_once(':')?.1;
        let kind = entry.get("kind")?.str()?;
        if replica::audience::link_type(kind, name) != self.ty {
            return None;
        }
        Some((
            link_within(&entry, name)?,
            membership::Membership::read(&entry, name),
        ))
    }

    /// What the thing's own leave sets for this link ([`about_leave_sets`]), read from its entry as it is now.
    fn leave_sets(&self, kinds: &Json, tree: &Tree) -> Vec<(u64, replica::encode::Value)> {
        let entry = tree
            .handle(self.node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_as_written(kinds, tree, &n));
        match (entry, self.ty.split_once(':')) {
            (Some(entry), Some((_, name))) => about_leave_sets(&entry, name),
            _ => Vec::new(),
        }
    }
}

/// Puts the sets a form's code hatch answers (`sets`) in place of the form's own sets of those fields.
fn answer_by(
    effects: &mut Vec<skills::form_runner::Effect>,
    sets: Vec<skills::form_runner::Effect>,
) {
    let answered = |field: &u64| {
        sets.iter()
            .any(|s| matches!(s, skills::form_runner::Effect::Set { field: f, .. } if f == field))
    };
    effects.retain(
        |e| !matches!(e, skills::form_runner::Effect::Set { field, .. } if answered(field)),
    );
    effects.extend(sets);
}

/// The links form `form` of `entry`, the thing `node`'s, makes from its actor that name a distance ([`AboutLink`]).
fn about_links(entry: &Json, form: &str, node: Id, body: Id) -> Vec<AboutLink> {
    let Some(kind) = entry.get("kind").and_then(Json::str) else {
        return Vec::new();
    };
    entry
        .get("forms")
        .and_then(|f| f.get(form))
        .and_then(|f| f.get("effects"))
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .filter(|e| {
            e.get("change").and_then(Json::str) == Some("link")
                && e.get("from").and_then(Json::str) == Some("actor")
        })
        .filter_map(|e| {
            let name = e.get("link").and_then(Json::str)?;
            link_within(entry, name)?;
            Some(AboutLink {
                body,
                node,
                ty: replica::audience::link_type(kind, name),
                began: None,
                in_hand: false,
            })
        })
        .collect()
}

/// What [`Acts::untie`] ends this tick (E14b, #6608).
#[derive(Default)]
pub struct Untied {
    /// Each link to take down, `(node, link)`, those [`Untied::written`] takes down among them.
    pub links: Vec<(Id, Id)>,
    /// Each thing whose holder left by another act than its own leave by rising, with what that leave sets.
    pub leaves: Vec<Leave>,
    /// #7943: those of [`Untied::links`] ended because a member of a near role went beyond its reach: each is told
    /// why at the thing (`souls:activity-ended`, why [`OUT_OF_REACH`]). #9221: so is a link held only about the thing,
    /// also when its Soul was away ([`AWAY`]).
    pub why: BTreeMap<Id, &'static str>,
    /// #8297: the world's entries for each thing whose own leave does more than take links down ([`more_than_unlinks`]),
    /// left as that leave would leave it ([`sim::forms::leave_links`]): its links passed on to the next holder and what
    /// it removes from the actor's hands removed. Refused, [`Untied::links`] alone still ends every link.
    pub written: Vec<Effect>,
}

/// #7943: why a near role's link ended when its member went beyond the role's reach of the thing.
pub const OUT_OF_REACH: &str = "souls:out-of-reach";

/// #9221: why a link held only about a thing ended when its Soul's client was away too long.
pub const AWAY: &str = "souls:away";

/// #6608: a thing a holder left by another act than its own leave (by rising, or for a link held only about the thing,
/// [`AboutLink`]): `sets` are written at `node` once none of its `links` (their full types) is left there, as its own leave by the last holder leaves it.
pub struct Leave {
    pub node: Id,
    pub links: Vec<String>,
    pub sets: Vec<(u64, replica::encode::Value)>,
}

impl Leave {
    /// The world's entry that writes the sets, once no link of the leave's is left at the thing but those `gone` takes
    /// down; `None` while another holds one. In the thing's own audience, as its own leave writes it (a set in another
    /// is refused).
    pub fn written(self, tree: &Tree, gone: &BTreeSet<Id>, at: Micros) -> Option<Effect> {
        if tree
            .links_at(self.node)
            .iter()
            .any(|e| !gone.contains(&e.link) && self.links.iter().any(|t| t == tree.ty(e).as_str()))
        {
            return None;
        }
        let audience = tree
            .handle(self.node)
            .and_then(|h| tree.node(h))?
            .audience();
        let sets = self
            .sets
            .into_iter()
            .map(|(field, to)| replica::effects::Change::Set {
                node: self.node,
                field,
                to,
                by: None,
            });
        Some(by_world(self.node, audience, sets.collect(), at))
    }
}

/// `changes` as one entry of the world's own at `node`.
fn by_world(
    node: Id,
    audience: replica::world_model::Audience,
    changes: Vec<replica::effects::Change>,
    at: Micros,
) -> Effect {
    Effect {
        envelope: replica::effects::Envelope {
            sequence: 0,
            at,
            cause: replica::effects::Cause::World,
            actor: Actor::World,
            audience,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| replica::effects::ChangeRec {
                    change,
                    rest: replica::effects::Rest::new(),
                })
                .collect(),
        ),
        events: None,
        rest: replica::effects::Rest::new(),
    }
}

impl Tie {
    /// What becomes of the tie of `body` this tick: kept (`None`) while the body holds its seat, or a form of the
    /// tie's own thing runs on it, or it never reached the seat and a form still runs on it; else ended, with its
    /// links (`Some(true)`) when the body left a seat it was seen in by any act but a form of the tie's own thing (a
    /// walk, a rise, a form of another thing, an activity's place walk, a carry, a restart's eject), or the world
    /// stood it up because its Soul was away, or the seat was not a standing one. Its links end the tick it leaves.
    /// #7943: `near`, asked only once the body is in neither its seat nor a form of the tie's own thing: whether it
    /// stands within the tie's [`Tie::near`] of its thing in its place, its links still held. A member of a role near
    /// the thing who left its seat is kept then, unless it was stood up because it is away.
    fn settle(
        &mut self,
        body: Id,
        b: &Bodies,
        at: Option<Id>,
        stood_away: bool,
        near: impl FnOnce(&Tie) -> bool,
    ) -> Option<bool> {
        // One of the slot's places (#5774: a pétanque circle holds six).
        if b.slots.holders_in(self.on, self.slot).contains(&body) {
            self.seated = true;
            return None;
        }
        match at {
            // The tie's own thing's form: one that ends the links itself (the lecture's `leave`, the dance floor's
            // `leave_the_dance`) is never written twice; a standing hold it walks off keeps them (#5774).
            Some(node) if node == self.node => {
                self.own |= self.seated;
                return None;
            }
            Some(_) if !self.seated => return None,
            _ => {}
        }
        if self.seated && self.near.is_some() && !stood_away && near(self) {
            return None;
        }
        Some(self.seated && (!self.stand || stood_away || !self.own))
    }
}

/// #7943: whether `body` stands within tie `t`'s reach of its thing in its place ([`crate::parts::placed_near`]), a
/// link of the tie still held there.
fn near(tree: &Tree, now: Option<(Id, Vec3)>, body: Id, t: &Tie) -> bool {
    t.near.is_some_and(|r| {
        ends_at(tree, body, t.soul).any(|l| {
            l.other == t.node
                && tree
                    .link(l.link)
                    .is_some_and(|(ty, ..)| t.links.iter().any(|n| n == ty.as_str()))
        }) && crate::parts::placed_near(tree, now, body, t.node, r)
    })
}

/// Each thing that owns a link `soul` or its body `body` holds, once, in id order.
fn linked_things(tree: &Tree, soul: Id, body: Id) -> Vec<Id> {
    let mut nodes: Vec<Id> = tree
        .links_at(soul)
        .iter()
        .chain(tree.links_at(body).iter())
        .filter(|l| {
            tree.link(l.link)
                .is_some_and(|(_, ends, owner, _)| owning(ends, owner) == l.other)
        })
        .map(|l| l.other)
        .collect();
    nodes.sort();
    nodes.dedup();
    nodes
}

/// The end that owns a link between `ends`.
fn owning(ends: [Id; 2], owner: replica::world_model::End) -> Id {
    match owner {
        replica::world_model::End::First => ends[0],
        replica::world_model::End::Second => ends[1],
    }
}

/// The links of `tree` that `written` takes down, `(node, link)`: the plain unlinks that end them should it be refused.
pub(crate) fn ends_taken(tree: &Tree, written: &[Effect]) -> Vec<(Id, Id)> {
    unlinked(written)
        .into_iter()
        .filter_map(|link| {
            let (_, ends, owner, _) = tree.link(link)?;
            Some((owning(ends, owner), link))
        })
        .collect()
}

/// The links `written` takes down.
pub(crate) fn unlinked(written: &[Effect]) -> BTreeSet<Id> {
    written
        .iter()
        .flat_map(|e| match &e.body {
            Body::Changes(c) => c
                .iter()
                .filter_map(|r| match r.change {
                    replica::effects::Change::Unlink { link } => Some(link),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// #7417: `body`'s Soul by its `souls:body-of` link; a body with none (a world without joins) is its own.
fn soul_of_body(tree: &Tree, body: Id) -> Id {
    tree.links_at(body)
        .iter()
        .find(|e| plain(tree.ty(e)) == "souls:body-of")
        .map_or(body, |e| e.other)
}

/// #7417: the links at `body` and, when it has one of its own, at its Soul `soul`: each end a tie's links may have.
fn ends_at<'t>(
    tree: &'t Tree,
    body: Id,
    soul: Id,
) -> impl Iterator<Item = &'t replica::tree::Entry> + 't {
    let souls = if soul == body {
        &[][..]
    } else {
        tree.links_at(soul)
    };
    tree.links_at(body).iter().chain(souls.iter())
}

/// The tie form `form` of `entry` makes when it starts with arguments `all`: a slot of another thing the actor is
/// seated in (a `sit` or `lie` step's slot, or a `reparent` of the actor into it), the links it makes from the actor,
/// and those the thing's own leave for them takes down from the actor too. `None` when it makes no such link or takes
/// no such seat.
fn tie_of(
    entry: &Json,
    form: &str,
    all: &skills::form_runner::Args,
    node: Id,
    soul: Id,
) -> Option<Tie> {
    let f = entry.get("forms")?.get(form)?;
    fn arg(v: Option<&Json>) -> Option<&str> {
        v.and_then(|v| v.get("arg")).and_then(Json::str)
    }
    let steps = f.get("steps").and_then(Json::arr).unwrap_or(&[]);
    let effects = f.get("effects").and_then(Json::arr).unwrap_or(&[]);
    let sits = || {
        steps
            .iter()
            .filter(|s| matches!(s.get("step").and_then(Json::str), Some("sit" | "lie")))
    };
    let sat = sits().find_map(|s| arg(s.get("slot")));
    // #6608: a seat of the thing's own, named (a piano's `bench`): its number is its place among the entry's slots.
    let own_seat = sat
        .is_none()
        .then(|| sits().find_map(|s| s.get("slot").and_then(Json::str)))
        .flatten()
        .and_then(|n| {
            let i = entry
                .get("slots")
                .and_then(Json::obj)?
                .iter()
                .position(|(m, _)| m == n)?;
            Some((node, u64::try_from(i).ok()? + 1))
        });
    let stand = sat.is_none() && own_seat.is_none();
    let seat_key = sat.or_else(|| {
        effects
            .iter()
            .filter(|e| {
                e.get("change").and_then(Json::str) == Some("reparent")
                    && e.get("what").and_then(Json::str) == Some("actor")
            })
            .find_map(|e| arg(e.get("into")))
    });
    let (on, slot) = match (seat_key, own_seat) {
        (_, Some(at)) => at,
        (Some(seat_key), None) => match all.get(seat_key)? {
            &skills::form_runner::Arg::Slot(on, slot) => (on, slot),
            // #5774: a slot of the form's own thing, named (the lecture's `lectern`, picked from its free slots): its
            // number is its place among the entry's slots, as the pick numbers them. #7417: a seat as much as a standing
            // place (a table's own seat a `sit` takes): before, a sit there made no tie, and its links outlived it.
            skills::form_runner::Arg::Name(n) => {
                let names = entry.get("slots").and_then(Json::obj)?;
                let i = names.iter().position(|(m, _)| m == n)?;
                (node, u64::try_from(i).ok()? + 1)
            }
            _ => return None,
        },
        (None, None) => return None,
    };
    let kind = entry.get("kind").and_then(Json::str)?;
    let mine = |e: &&Json, change: &str| {
        e.get("change").and_then(Json::str) == Some(change)
            && e.get("from").and_then(Json::str) == Some("actor")
    };
    let made: Vec<&str> = effects
        .iter()
        .filter(|e| mine(e, "link"))
        .filter_map(|e| e.get("link").and_then(Json::str))
        .collect();
    // The thing's own leave for one of those links (a form for it that stands the actor `here`: the panel's
    // `step_down`) takes down every link of the actor's it unlinks (the panel's `floor` too): leaving the place by
    // another act ends the same ones.
    let left = entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter(|(_, g)| {
            let who = g.get("who").and_then(|w| w.get("link")).and_then(Json::str);
            let effects = g.get("effects").and_then(Json::arr).unwrap_or(&[]);
            who.is_some_and(|w| made.contains(&w))
                && effects.iter().any(|e| {
                    e.get("change").and_then(Json::str) == Some("reparent")
                        && e.get("what").and_then(Json::str) == Some("actor")
                        && e.get("into").and_then(Json::str) == Some("here")
                })
        })
        .flat_map(|(_, g)| g.get("effects").and_then(Json::arr).unwrap_or(&[]))
        .filter(|e| mine(e, "unlink"))
        .filter_map(|e| e.get("link").and_then(Json::str));
    let mut links: Vec<String> = Vec::new();
    for l in made.iter().copied().chain(left) {
        let ty = replica::audience::link_type(kind, l);
        if !links.contains(&ty) {
            links.push(ty);
        }
    }
    let sets = leave_sets(entry, &made);
    // #7943: every link it makes a role whose members belong near the thing: the nearest of their reaches
    let near = made
        .iter()
        .map(|l| skills::form_runner::role_within(entry, l))
        .collect::<Option<Vec<i64>>>()
        .and_then(|r| r.into_iter().min());
    (!made.is_empty()).then_some(Tie {
        node,
        on,
        slot,
        links,
        soul,
        seated: false,
        stand,
        own: false,
        sets,
        near,
    })
}

/// #7028: how many times the world's write of an away member's leave ([`Acts::away_leaves`]) may be refused before it
/// passes nothing on and only takes the member's links down: a turn never stays with one who has gone.
pub const AWAY_TRIES: u32 = 6;

/// The bound effects of `entry`'s own leave for one of the links `held` (their full types) when it does more than take
/// links down: a form whose `who` is one of them, which only takes the actor out (every step a rise, every effect an
/// unlink of the actor's own, its stand `here` or a removal of what it holds of a kind, #8219), and passes a link on
/// (`unlink` with `to: {next: <role>}`, a turn, #6485) or makes such a removal (a table's hand, #8297). A Soul that
/// leaves the thing by another way (a walk off, a rise, going away, a retire) leaves it as that leave would
/// ([`Acts::untie`], [`Acts::away_leaves`], [`Acts::retire_leaves`]). `None` when it has none: a leave that only takes
/// links down is left to each way's own unlinks.
fn more_than_unlinks(
    entry: &Json,
    kind: &str,
    held: &[String],
) -> Option<Vec<skills::form_runner::Effect>> {
    use skills::form_runner::Effect as E;
    entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .find_map(|(form, g)| {
            let who = g
                .get("who")
                .and_then(|w| w.get("link"))
                .and_then(Json::str)?;
            if !held.contains(&replica::audience::link_type(kind, who)) {
                return None;
            }
            let effects = skills::form_runner::bind_effects(entry, form).ok()?;
            let rises = g
                .get("steps")
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .all(|s| s.get("step").and_then(Json::str) == Some("rise"));
            let only_out = effects.iter().all(|e| {
                matches!(
                    e,
                    E::Unlink { all: false, .. }
                        | E::Here
                        | E::RemoveHeld { .. }
                        | E::TransferHeld { .. }
                )
            });
            let more = effects.iter().any(|e| {
                matches!(
                    e,
                    E::Unlink { to: Some(_), .. } | E::RemoveHeld { .. } | E::TransferHeld { .. }
                )
            });
            (rises && only_out && more).then_some(effects)
        })
}

/// #6608: the fields the thing's own leave by rising sets, for links `made`: each form for one of them that only rises
/// (every step a rise) and stands the actor `here` (a piano's `stop`, a drum kit's), its `set`s to plain values. Leaving
/// the seat by another act (the body's own rise, a walk off, a form of another thing) leaves the thing as its own
/// leave would, so a played thing falls silent when its player has gone.
fn leave_sets(entry: &Json, made: &[&str]) -> Vec<(u64, replica::encode::Value)> {
    let mut out: Vec<(u64, replica::encode::Value)> = Vec::new();
    for (form, g) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        let who = g.get("who").and_then(|w| w.get("link")).and_then(Json::str);
        let steps = g.get("steps").and_then(Json::arr).unwrap_or(&[]);
        let effects = g.get("effects").and_then(Json::arr).unwrap_or(&[]);
        let rises = !steps.is_empty()
            && steps
                .iter()
                .all(|s| s.get("step").and_then(Json::str) == Some("rise"));
        let here = effects.iter().any(|e| {
            e.get("change").and_then(Json::str) == Some("reparent")
                && e.get("what").and_then(Json::str) == Some("actor")
                && e.get("into").and_then(Json::str) == Some("here")
        });
        if !(rises && here && who.is_some_and(|w| made.contains(&w))) {
            continue;
        }
        for e in skills::form_runner::bind_effects(entry, form).unwrap_or_default() {
            if let skills::form_runner::Effect::Set { field, to } = e
                && !out.iter().any(|(f, _)| *f == field)
            {
                out.push((field, to));
            }
        }
    }
    out
}

/// The fields the thing's own leave sets for the link `name`, held only about the thing ([`AboutLink`]): the one form
/// for that link's holder that takes no step and ends the link (a music stand's `stop`), its `set`s to plain values. The
/// world writes them when the holder walks off, so a thing left is as its own leave leaves it. A thing with two such
/// leaves (a question is withdrawn, or marked answered) does not say which a Soul meant by walking off: nothing is set.
/// Nor when that one leave does anything else (it pays, makes, or takes another link down): it is never done by half.
fn about_leave_sets(entry: &Json, name: &str) -> Vec<(u64, replica::encode::Value)> {
    let mut leaves = entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter(|(_, g)| {
            let who = g.get("who").and_then(|w| w.get("link")).and_then(Json::str);
            let steps = g.get("steps").and_then(Json::arr).unwrap_or(&[]);
            let effects = g.get("effects").and_then(Json::arr).unwrap_or(&[]);
            who == Some(name)
                && steps.is_empty()
                && effects.iter().any(|e| {
                    e.get("change").and_then(Json::str) == Some("unlink")
                        && e.get("link").and_then(Json::str) == Some(name)
                })
        });
    let (Some((form, _)), None) = (leaves.next(), leaves.next()) else {
        return Vec::new();
    };
    let Some(kind) = entry.get("kind").and_then(Json::str) else {
        return Vec::new();
    };
    let own = replica::audience::link_type(kind, name);
    let mut sets = Vec::new();
    for e in skills::form_runner::bind_effects(entry, form).unwrap_or_default() {
        match e {
            skills::form_runner::Effect::Set { field, to } => sets.push((field, to)),
            skills::form_runner::Effect::Unlink {
                ty,
                all: false,
                to: None,
                ..
            } if ty.as_str() == own => {}
            _ => return Vec::new(),
        }
    }
    sets
}

/// Every slot argument form `form` takes, as slot `slot` of `on`: what [`tie_of`] reads a restart's seat by.
fn seat_args(entry: &Json, form: &str, on: Id, slot: u64) -> skills::form_runner::Args {
    entry
        .get("forms")
        .and_then(|f| f.get(form))
        .and_then(|f| f.get("takes"))
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter(|(_, t)| t.get("type").and_then(Json::str) == Some("slot"))
        .map(|(k, _)| (k.clone(), skills::form_runner::Arg::Slot(on, slot)))
        .collect()
}

/// The sections of an entry read from the entry itself (`sim`'s areas, rides and vehicles, a stocked container's
/// stock), which the kind format does not read ([`replica::kinds::entry::entry_to_kind`]): [`loaded`] leaves them out.
const BESIDE_THE_KIND: [&str; 4] = ["stock", "areas", "ride", "vehicle"];

/// The entries' amounts as F4 reads them (`Forms::kinds`): each entry without its forms and roles, a timed field left
/// out. An activity's roles are not part of its kind (`Structure::from_entries` leaves them out too): kept, the kind
/// loader refused the whole entry, and a form's `set ... by` on a harvest's basket was refused `field-unknown`. The
/// `closed` section is kept: a field it names declares no audience of its own and takes the section's where the entry
/// becomes a kind (`entry_to_kind`, #6968), so a closed container's count loads and its take's fall of the count is
/// bound against it (#6822: refused for its missing audience, it left the container with no amounts).
pub(crate) fn loaded(kinds: &Json) -> replica::kinds::Kinds {
    loaded_and_left_out(kinds).0
}

/// Each entry of `kinds` this build leaves out of the kinds its acts read their fields from, by its name with the
/// loader's refusal: what its start says of them, for `worldd entries unread` (#9512).
pub fn left_out(kinds: &Json) -> Vec<(String, String)> {
    loaded_and_left_out(kinds).1
}

/// [`loaded`], and each entry left out of it by its name with the loader's refusal, so the world says which it does
/// not know the fields of ([`Acts::pinned`]): left out without a word, the first sign of one was an act refused
/// `field-unknown` (#8267).
fn loaded_and_left_out(kinds: &Json) -> (replica::kinds::Kinds, Vec<(String, String)>) {
    let mut loaded = replica::kinds::Kinds::default();
    let mut left_out = Vec::new();
    for (name, entry) in kinds.obj().unwrap_or(&[]) {
        let mut e = entry.clone();
        if let Json::Obj(o) = &mut e {
            o.retain(|(k, _)| k != "forms" && k != "roles");
            // A timed field (a kettle's heat) is not an amount, and the kind format cannot hold its default yet:
            // left out, so the entry's amounts load (#3715).
            if let Some((_, Json::Obj(state))) = o.iter_mut().find(|(k, _)| k == "state") {
                state.retain(|(_, f)| f.get("type").and_then(Json::str) != Some("timed"));
                // Nor a schedule (a stall's open times), which no form reads as an amount (#6369).
                state.retain(|(_, f)| f.get("type").and_then(Json::str) != Some("schedule"));
            }
            // Nor the sections read from the entry itself, beside the kind, which the kind format does not read: a
            // stock (#6369), the areas a Soul stands, sits or lies in, a ride's and a vehicle's (#8267). Without them the
            // entry loads, so a stocked container's take, or a meadow's pick, has its count bound against its fields;
            // with one the loader refused the whole entry and each change of a count was refused `field-unknown`.
            o.retain(|(k, _)| !BESIDE_THE_KIND.contains(&k.as_str()));
        }
        let refused = loaded.refused().len();
        match replica::kinds::entry::entry_to_kind(&e.to_json()) {
            Ok(text) => {
                loaded.load(&[(name.as_str(), text.as_str())]);
            }
            Err(why) => left_out.push((name.clone(), why)),
        }
        for why in &loaded.refused()[refused..] {
            left_out.push((name.clone(), why.to_string()));
        }
    }
    (loaded, left_out)
}

/// The refusal of a thing argument the caller left out whose selector finds nothing (#3914): `form-rules` names the
/// same end `none_selected`.
pub const NONE_SELECTED: &str = "thing.none-selected";

/// What a thing argument's selector found none of, and the next step, in words (#8185): the selector's own kind or
/// kinds by their ids (`kind`, one or a list; none is any thing) and its set (`in`), as `letter: no eden:letter in
/// hand or within 20 m; next: take one, or stand within 20 m of one`. A `here` set over kinds whose entries in
/// `kinds` offer no take (a sink) is said without the hand and the take. One measured from the thing itself
/// (`anchor: this`, a cord's board) says which of the two to bring to the other. `far`: the words of an act refused
/// `out-of-reach` before the selector is told (a far act never shows what a hiding place holds). A `has` field is said
/// as `that holds <field>`. A place of another thing (`of: free_slots`, #8745) is said as the things it is sought on,
/// `with a place free to you`. `unfit`: the thing to put there when places were found that do not take it, and whether
/// others that do are taken; the words then say which of the two it is.
///
/// `nowhere` (#8122): no thing of the selector's kinds is out anywhere in the world ([`Here::has_out`]). The words then
/// never send the asker to stand near one: a step that cannot be done is not offered.
///
/// `off`: the nearest there is within reach across the ground but on another floor ([`off_this_floor`]), which the
/// selector passes over. The words then say so, and where it is: never that there is none near.
///
/// With them, the step they name last as a fact (#10067), where it is to look for a thing of the kinds it names: one to
/// hold, to have near or to put in the thing. It is made of the entry and of which words are said, so it tells nothing
/// they do not; none beside words that say another step, that name no kind, or that seek a place on a thing (any thing
/// of the kind would do for the step, a full one too).
fn sought(
    key: &str,
    select: &Json,
    kinds: &Json,
    (far, nowhere): (bool, bool),
    unfit: Option<(Id, bool)>,
    off: Option<&OffFloor>,
) -> (String, Option<Box<replica::intents::NextStep>>) {
    use replica::intents::{FindIn, NextStep};
    let ids: Vec<&str> = match select.get("kind") {
        None => Vec::new(),
        Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
        Some(k) => k.str().into_iter().collect(),
    };
    let takes = |k: &str| kinds.get(k).is_some_and(puts_in_hand);
    let any = ids.is_empty();
    let (one, some) = if any {
        ("something", "something")
    } else {
        ("one", "one")
    };
    let m = HERE_REACH_MM / 1000;
    let a_place = select.get("of").and_then(Json::str) == Some("free_slots");
    let of_this = select.get("anchor").and_then(Json::str) == Some("this");
    let empty = match unfit {
        Some(_) => "empty a place that takes it",
        None => "empty a place on one",
    };
    let (place, mut next) = match select.get("in").and_then(Json::str) {
        Some("here") if a_place && of_this => (
            format!("within {m} m of it"),
            format!("{empty}, or bring one with a free place within {m} m of it"),
        ),
        Some("here") if a_place => (
            format!("within {m} m"),
            format!("{empty}, or stand within {m} m of one with a free place"),
        ),
        Some("parent") if a_place => (
            "beside it".to_owned(),
            format!("{empty}, or put one with a free place beside it"),
        ),
        Some("held") => ("in hand".to_owned(), format!("take {one} first")),
        // Measured from the thing acted on, not the body: one of the two is brought to the other, never walked to.
        Some("here") if of_this => (
            format!("within {m} m of it"),
            if any || ids.iter().any(|k| takes(k)) {
                format!("bring {one} within {m} m of it")
            } else {
                format!("bring it within {m} m of one")
            },
        ),
        Some("here") if any || ids.iter().any(|k| takes(k)) => (
            format!("in hand or within {m} m"),
            format!("take {one}, or stand within {m} m of {some}"),
        ),
        Some("here") => (
            format!("within {m} m"),
            format!("stand within {m} m of one"),
        ),
        Some("this") => ("in it".to_owned(), format!("put {one} in it first")),
        Some("parent") => ("beside it".to_owned(), format!("put {one} beside it first")),
        _ => ("near".to_owned(), format!("bring {one} near")),
    };
    // `has` (#8585): the field the thing must have, as `into: nothing that holds water in hand or within 20 m`.
    let mut holds = select
        .get("has")
        .and_then(Json::str)
        .map_or_else(String::new, |f| format!(" that holds {f}"));
    match unfit.map(|(t, taken)| (replica::world_model::show(t), taken)) {
        _ if !a_place => {}
        None => holds.push_str(" with a place free to you"),
        Some((t, true)) => holds.push_str(&format!(" with a place free to you that takes {t}")),
        Some((t, false)) => {
            holds.push_str(&format!(" with a place open to you that takes {t}"));
            next = "put it somewhere else, or ask with a thing one of them takes".to_owned();
        }
    }
    let what = ids.join(" or ");
    if let Some(off) = off.filter(|_| !far) {
        let what = if any {
            format!("nothing{holds}")
        } else {
            format!("no {what}{holds}")
        };
        let (it, m, next) = (replica::world_model::show(off.thing), off.metres, off.next);
        if off.carried {
            let words = format!(
                "{key}: {it}, which you carry, is not on this floor or ground; next: {next}"
            );
            return (words, None);
        }
        let words = format!(
            "{key}: {what} {place} on this floor or ground; the nearest, {it}, is {m} m away but not on it; next: {next}"
        );
        return (words, None);
    }
    // A thing sought near, never a place on one (`a_place`): whether a place is free to the asker is another rule.
    if nowhere && !far && !any && !a_place && select.get("in").and_then(Json::str) == Some("here") {
        let words = format!(
            "{key}: no {what}{holds} is out anywhere in this world now, so walking finds none; next: choose another act"
        );
        return (words, None);
    }
    let set = match select.get("in").and_then(Json::str) {
        _ if far || any || a_place => None,
        Some("held") => Some(FindIn::Held),
        Some("here") if !of_this => Some(FindIn::Here),
        Some("this") => Some(FindIn::This),
        _ => None,
    };
    // A kind without the field the thing must have would be found for nothing.
    let has = select.get("has").and_then(Json::str);
    let fits = |k: &&&str| {
        let of = |f: &str| kinds.get(k)?.get("state")?.get(f);
        has.is_none_or(|f| of(f).is_some())
    };
    let step = set
        .and_then(|set| NextStep::find(ids.iter().filter(fits).copied(), set))
        .map(Box::new);
    let words = match (far, any) {
        (false, true) => format!("{key}: nothing{holds} {place}; next: {next}"),
        (false, false) => format!("{key}: no {what}{holds} {place}; next: {next}"),
        (true, true) => format!(
            "{key}: any thing{holds} {place} is told only within reach; next: walk to it, then ask again"
        ),
        (true, false) => format!(
            "{key}: {what}{holds} {place} is told only within reach; next: walk to it, then ask again"
        ),
    };
    (words, step)
}

/// Whether kind entry `entry` has a form that puts the thing itself in the actor's hand.
fn puts_in_hand(entry: &Json) -> bool {
    let is = |e: &Json, k: &str, v: &str| e.get(k).and_then(Json::str) == Some(v);
    let into_hand = |e: &Json| {
        is(e, "change", "reparent") && is(e, "what", "this") && is(e, "into", "actor_hand")
    };
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    forms.iter().any(|(_, f)| {
        let effects = f.get("effects").and_then(Json::arr).unwrap_or(&[]);
        effects.iter().any(into_hand)
    })
}

/// How far from the anchor a thing `here` may be, mm: today's reach for a thing a form uses nearby (a tap for a
/// kettle, `TAP_REACH` in today's tea).
pub const HERE_REACH_MM: i64 = 20_000;

/// A node of [`Here`]: its place, and whether it lies in the open: in no closed container and in nothing that is shown to
/// some alone.
type InCell = (replica::tree::Handle, Vec3, bool);

/// Every node with a place in the zone's frame, by square cell of [`HERE_REACH_MM`] across x and z, with that place:
/// the set a `here` selector reads ([`ranked_things`]). A thing within the reach of an anchor lies in the anchor's
/// cell or one of its eight neighbours, so a selector reads those nine cells, not every node of the tree (an even load
/// at 1,000 Souls spent up to 0.7 s of a tick reading every node's place, once per form start, #5202's follow-up).
/// Built from the tree as it stands at the first `here` selector of a batch of starts and kept for the batch
/// ([`Acts::hold_sight`]): a start reads the tree and never changes it, and between the batch's starts the world
/// writes only entries that change no node. Cells are a [`BTreeMap`], read by key only; the ranked list is sorted by a
/// total order, so the order a cell keeps its nodes in reaches nothing.
pub(crate) struct Here {
    cells: BTreeMap<(i64, i64), Vec<InCell>>,
    /// #8122: the kinds, by plain name and by entry, of the nodes with a place that a `here` selector could name
    /// ([`named_here`]: seen by everyone, no body, no named place) and that lie in no closed container: what is out in
    /// the world at all, wherever. Gathered on the walk that fills the cells, so a refusal that found none near reads
    /// whether walking could find one without a second walk of the tree. A thing kept from anyone (a private
    /// audience, a closed container) is left out, as the selector leaves it out: whether one exists changes no word.
    out: BTreeSet<String>,
    /// Of a kind not in `out` when the walk came by it, by the same names: what is as open, but in or on a thing that
    /// is not everyone's (a public letter in a room shown to one Soul). Out for those who may be told of it alone.
    kept: BTreeMap<String, Vec<Id>>,
}

impl Here {
    /// The places of every node of `tree` that has one, by cell, at world time `now`: each where [`node_where`] has it
    /// (#9048: one in a seat that runs, or under one, where the seat's run has it, not at the seat's still point; #9075:
    /// one on a course of its own, a punt rowed out or a balloon aloft, or on a thing that is, where its course has it,
    /// not where it was placed). The step is read once, at the node in the running seat or on the course, as the whole
    /// of its step from where the tree has it (a course above it and a seat's run both), and carried down to all under
    /// it, as `node_where` moves them (neither a course nor a run turns its node): one tree walk, and a step read only
    /// where a node sits in a slot that runs or has a course.
    pub(crate) fn of(tree: &Tree, kinds: &Json, now: Micros) -> Self {
        let mut cells: BTreeMap<(i64, i64), Vec<InCell>> = BTreeMap::new();
        let mut out = BTreeSet::new();
        let mut kept: BTreeMap<String, Vec<Id>> = BTreeMap::new();
        // The kinds whose entry, or the rule kept for one with none, closes what they hold, read once: a look-up in the
        // entries is a scan of them.
        let closes: BTreeSet<String> = kinds
            .obj()
            .unwrap_or(&[])
            .iter()
            .filter(|(_, e)| e.get("closed").is_some())
            .map(|(k, _)| k.clone())
            .chain(crate::closed::kept::closed(|k| kinds.get(k).is_some()))
            .collect();
        let mut stack = vec![(tree.root(), Vec3::ZERO, (false, false))];
        while let Some((h, above, (shut, private))) = stack.pop() {
            let Some(n) = tree.node(h) else { continue };
            let still = world_at(tree, n.id());
            let runs = |parent, slot| {
                sim::setdown::slot_course(
                    tree,
                    replica::pose::Frame {
                        node: parent,
                        slot: Some(slot),
                    },
                )
                .is_some()
            };
            let steps = n.fields().contains_key(&replica::schedule::F_COURSE)
                || replica::roam::has_walk(n.fields())
                || matches!((n.parent(), n.slot()), (Some(p), Some(s)) if runs(p, s));
            let step = match still {
                Some(at) if steps => node_where(tree, kinds, n.id(), now)
                    .and_then(|w| w.minus(at).ok())
                    .unwrap_or(above),
                _ => above,
            };
            let (kind, entry) = (plain(n.kind()), entry_of(&n));
            let entry = entry.split_once('@').map_or(entry, |(p, _)| p);
            let closed = closes.contains(kind);
            let below = tree.children(h).unwrap_or(&[]).iter();
            let of_some = n.audience() != replica::world_model::Audience::Everyone;
            let within = (shut || closed, private || of_some);
            stack.extend(below.map(|c| (*c, step, within)));
            if let Some(p) = still.and_then(|p| p.plus(step).ok()) {
                let open = !shut && !private;
                cells.entry(Self::cell(p)).or_default().push((h, p, open));
                // Asked of a node only while its kind is not yet known to be out: a kind's first open thing settles it.
                let new = [kind, entry].iter().any(|k| !out.contains(*k));
                if !shut && new && named_here(tree, &n) {
                    if private {
                        for k in BTreeSet::from([kind, entry]) {
                            kept.entry(k.to_owned()).or_default().push(n.id());
                        }
                    } else {
                        out.extend([kind.to_owned(), entry.to_owned()]);
                    }
                }
            }
        }
        Self { cells, out, kept }
    }

    /// Whether a thing of one of `kinds` is out in the world, wherever: in no closed container, and in no place kept from
    /// the asker, who is told of what `told` says.
    fn has_out(&self, kinds: &[&str], told: &dyn Fn(Id) -> bool) -> bool {
        let kept = |k: &&str| {
            self.kept
                .get(*k)
                .is_some_and(|l| l.iter().any(|i| told(*i)))
        };
        kinds.iter().any(|k| self.out.contains(*k) || kept(k))
    }

    /// The thing of one of `kinds` that is out in the open nearest to `at`, however far, of those that `may` (the asker
    /// may use it), and how far it is, whole metres (#11935). Ties by thing. A walk over every node: asked only for the
    /// words of a refusal.
    fn nearest(
        &self,
        tree: &Tree,
        kinds: &[&str],
        at: Vec3,
        may: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, i64)> {
        if !kinds.iter().any(|k| self.out.contains(*k)) {
            return None;
        }
        let of_kind = |n: &replica::tree::NodeRef<'_>| {
            let entry = entry_of(n);
            let entry = entry.split_once('@').map_or(entry, |(p, _)| p);
            kinds.iter().any(|k| *k == plain(n.kind()) || *k == entry)
        };
        let gap = |p: Vec3| {
            let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
            d(at.x, p.x) + d(at.y, p.y) + d(at.z, p.z)
        };
        let (d2, id) = (self.cells.values().flatten())
            .filter(|(_, _, open)| *open)
            .filter_map(|(h, p, _)| Some((tree.node(*h)?, *p)))
            .filter(|(n, _)| of_kind(n) && named_here(tree, n) && may(n.id()))
            .map(|(n, p)| (gap(p), n.id()))
            .min()?;
        Some((id, i64::try_from((d2.isqrt() + 500_000) / 1_000_000).ok()?))
    }

    fn cell(p: Vec3) -> (i64, i64) {
        let side = HERE_REACH_MM * 1_000;
        (p.x.div_euclid(side), p.z.div_euclid(side))
    }

    /// Every node in the cell of `at` and its eight neighbours, with its place: a superset of those within
    /// [`HERE_REACH_MM`] of `at` across x and z.
    fn near(&self, at: Vec3) -> impl Iterator<Item = &InCell> {
        let (x, z) = Self::cell(at);
        (-1..=1)
            .flat_map(move |i| (-1..=1).map(move |j| Some((x.checked_add(i)?, z.checked_add(j)?))))
            .flatten()
            .filter_map(|c| self.cells.get(&c))
            .flatten()
    }
}

/// Whether a selector over what is near (`in: here`) may name node `n` at all, wherever it is and whoever asks (#8122):
/// everyone may see it, it is no body, and no named place or room. The one rule for [`ranked_things`], which picks among
/// such nodes, and for [`Here::has_out`], which says whether any of a kind is out in the world: the two cannot differ,
/// so a refusal's words never turn on a thing the asker may not see.
fn named_here(tree: &Tree, n: &replica::tree::NodeRef<'_>) -> bool {
    n.audience() == replica::world_model::Audience::Everyone && a_thing_here(tree, n)
}

/// [`named_here`] but for who may see it.
fn a_thing_here(tree: &Tree, n: &replica::tree::NodeRef<'_>) -> bool {
    replica::arrival::middle(n.fields()).is_none()
        && !tree
            .links_at(n.id())
            .iter()
            .any(|e| plain(tree.ty(e)) == "souls:body-of")
}

/// Whether `node` is a body (a Soul's, or of a body's kind) and form `form` of its `entry` changes it: any effect but a
/// thing handed on, which leaves the body it is asked at as it was.
fn writes_on_a_body(tree: &Tree, node: Id, entry: &Json, form: &str) -> bool {
    let is_body = entry.get("owner").and_then(Json::str) == Some("family")
        || (tree.links_at(node).iter()).any(|e| plain(tree.ty(e)) == "souls:body-of");
    let effects = entry
        .get("forms")
        .and_then(|f| f.get(form)?.get("effects")?.arr())
        .unwrap_or(&[]);
    is_body
        && effects
            .iter()
            .any(|e| e.get("change").and_then(Json::str) != Some("reparent"))
}

/// How near a body stands to a thing to be within a form's reach of it, mm, beyond the thing's own half size.
const NEAR_MM: i64 = 1_500;

/// The distance [`Acts::offering`] gives a thing in the asker's own hand: before every other.
pub(crate) const IN_HAND: i128 = -1;

/// Whether the form `f` of an entry needs its own thing in the actor's hand (`held_by_actor`, naming no other thing).
fn needs_itself_in_hand(f: &Json) -> bool {
    f.get("needs").and_then(Json::arr).is_some_and(|needs| {
        needs.iter().any(|n| {
            n.get("need").and_then(Json::str) == Some("held_by_actor") && n.get("thing").is_none()
        })
    })
}

/// A node's place in the zone's frame, µm: its position from its slot's point ([`slot_at`]), carried up the tree
/// through each parent's place, turns included.
pub(crate) fn world_at(tree: &Tree, node: Id) -> Option<Vec3> {
    world_when(tree, node, None)
}

/// [`world_at`] at world time `now` when given (#9049): each node on a course of its own on the way up (a punt rowed
/// out, a balloon aloft) where its course has it then ([`replica::schedule::course::place_at`]), not where it was
/// placed.
pub(crate) fn world_when(tree: &Tree, node: Id, now: Option<Micros>) -> Option<Vec3> {
    let n = tree.node(tree.handle(node)?)?;
    let at = n
        .place()
        .map_or(Vec3::ZERO, |p| placed_at(&n, p.position, now));
    let at = match slot_at(tree, &n) {
        Some(s) => at.plus(s).ok()?,
        None => at,
    };
    carried_when(tree, n.parent(), at, now)
}

/// Where node `n`, placed at `placed` in its parent's frame, is at world time `now` (#9049): where its course has it, if
/// it has one; else, or with no time, where it was placed. #10179: one the world moves by itself where its walk has it.
fn placed_at(n: &replica::tree::NodeRef<'_>, placed: Vec3, now: Option<Micros>) -> Vec3 {
    match now {
        Some(t) if replica::roam::has_walk(n.fields()) => {
            replica::roam::place_at(n.fields(), placed, t)
        }
        Some(t) => replica::schedule::course::place_at(n.fields(), placed, t).0,
        None => placed,
    }
}

/// Where body `body`, its controller pose `pose`, is in the zone's frame at world time `now` (#8971): one in a slot by
/// the served reach's own answer ([`sim::reach::body_now`]: where its slot is now, a rider where its seat's run has
/// it, not where its seat started, #8917), carried up the tree; any other at its pose carried up from its frame, else
/// where the tree has it ([`world_at`]). What intake measures a body from ([`body_measured`]): its reach
/// ([`within_reach`]), a selector's `me`, a seat's anchor and the hand step's reach before any walk
/// (`needs::hand_reach`).
pub(crate) fn body_where(
    tree: &Tree,
    kinds: &Json,
    body: Id,
    pose: Option<&replica::pose::Pose>,
    now: Micros,
) -> Option<Vec3> {
    if let Some(pose) = pose.filter(|p| p.support == replica::pose::Support::Slot) {
        let within = tree
            .node(tree.handle(pose.frame.node)?)
            .and_then(|n| entry_in(kinds, tree, &n));
        let points = |thing, slot| crate::edit_places::point_of(tree, kinds, thing, slot);
        let found = sim::reach::body_now(tree, pose, within.as_deref(), (&points, now), |n, p| {
            Some((n, carried_when(tree, Some(n), p, Some(now))?))
        });
        if let Some((_, at)) = found {
            return Some(at);
        }
    }
    pose.and_then(|p| carried_when(tree, Some(p.frame.node), p.position, Some(now)))
        .or_else(|| world_when(tree, body, Some(now)))
}

/// Where node `node`, an act's target, is in the zone's frame at world time `now` (#8990): one in a seat that runs about
/// its thing (another rider, a thing in a cabin's slot) where its run has it, read as [`body_where`] reads a body in a
/// slot ([`sim::reach::body_now`]), not at its slot's still point; any other where the tree has it ([`world_at`]).
/// What intake measures a target from: its reach ([`within_reach`]) and a selector's `this` anchor.
///
/// #9005: so is one further down, under the nearest node above it that sits in a seat that runs (a thing in a rider's
/// hand, one resting on a thing in a cabin's slot): where the tree has it, moved as that seat's run moves the one in
/// it. A seat's run moves its slot's point and never turns it (`sim::setdown`'s slot now is a point, the run's table
/// gives no turn), so what is under the one in the seat moves with it by the same step. A node with no parent (the
/// zone's root) is where the tree has it.
pub(crate) fn node_where(tree: &Tree, kinds: &Json, node: Id, now: Micros) -> Option<Vec3> {
    let still = world_when(tree, node, Some(now))?;
    let mut up = node;
    for _ in 0..64 {
        let n = tree.node(tree.handle(up)?)?;
        let Some(parent) = n.parent() else {
            return Some(still);
        };
        let frame = replica::pose::Frame {
            node: parent,
            slot: n.slot(),
        };
        if frame.slot.is_some() && sim::setdown::slot_course(tree, frame).is_some() {
            let place = n.place()?;
            let pose = replica::pose::Pose {
                frame,
                position: place.position,
                orientation: place.orientation,
                support: replica::pose::Support::Slot,
            };
            let moving = body_where(tree, kinds, up, Some(&pose), now)?;
            let seated = if up == node {
                still
            } else {
                world_when(tree, up, Some(now))?
            };
            return still.plus(moving.minus(seated).ok()?).ok();
        }
        up = parent;
    }
    None
}

/// #9048: how far node `node` is from where the tree has it ([`world_at`]) at world time `now`, in the zone's frame:
/// the step its running seat's run has moved it, or the one above it in a seat that runs ([`node_where`]). Zero for any
/// other node.
pub(crate) fn running_step(tree: &Tree, kinds: &Json, node: Id, now: Micros) -> Option<Vec3> {
    node_where(tree, kinds, node, now)?
        .minus(world_at(tree, node)?)
        .ok()
}

/// A step `step` in the zone's frame as seen in node `frame`'s frame: turned back by every turn above it, `frame`'s own
/// place's included, as [`carried`] turns a point of `frame`'s frame into the zone's (a seat's run moves a point and
/// never turns it, so a place moved by it is its still place plus this). Only the turns are composed: a slot its parent
/// gives no point for (a body in a seat that runs, a carried load) moves nothing and turns nothing.
fn step_in(tree: &Tree, frame: Id, step: Vec3) -> Option<Vec3> {
    if step == Vec3::ZERO {
        return Some(step);
    }
    let mut turns = Vec::new();
    let mut up = Some(frame);
    for _ in 0..64 {
        let Some(at) = up else { break };
        let n = tree.node(tree.handle(at)?)?;
        if let Some(place) = n.place() {
            turns.push(place.orientation);
        }
        up = n.parent();
    }
    if up.is_some() {
        return None;
    }
    turns
        .iter()
        .rev()
        .try_fold(step, |v, turn| turn.unrotate(v).ok())
}

/// Where intake measures body `body` from, in the zone's frame: one the tree holds in a slot at `body_at` ([`body_where`],
/// where its slot is now: a rider where its seat's run has it, #8971), not the tree's still point of its slot; any
/// other where the tree has it, else at `body_at` (a body that is no node of the tree).
///
/// #9075: so is one on a thing on a course of its own (standing on a deck under way), at `body_at`, which
/// [`body_where`] reads at the act's time, not where the tree has the deck placed.
pub(crate) fn body_measured(tree: &Tree, body: Id, body_at: Option<Vec3>) -> Option<Vec3> {
    let in_slot = tree
        .handle(body)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.slot().is_some());
    match in_slot || on_course(tree, body) {
        true => body_at.or_else(|| world_at(tree, body)),
        false => world_at(tree, body).or(body_at),
    }
}

/// #9075: whether node `node`, or a node above it, has a course of its own (`F_COURSE`: a punt rowed out, a balloon
/// aloft), so that where it is now is read at a time ([`world_when`]).
pub(crate) fn on_course(tree: &Tree, node: Id) -> bool {
    let mut up = Some(node);
    for _ in 0..64 {
        let Some(n) = up.and_then(|id| tree.node(tree.handle(id)?)) else {
            return false;
        };
        if n.fields().contains_key(&replica::schedule::F_COURSE) {
            return true;
        }
        up = n.parent();
    }
    false
}

/// #9075: the nearest node at or above `node` with a course of its own that is under way at world time `now`: not at rest
/// at one of its stops with a crossing's time of it left ([`sim::slots::Slots::rests_on_course`], as boarding asks of a home);
/// for one the slots do not move, whether its course has it moving.
pub(crate) fn under_way(
    tree: &Tree,
    slots: Option<&sim::slots::Slots>,
    node: Id,
    now: Micros,
) -> Option<Id> {
    let mut up = Some(node);
    for _ in 0..64 {
        let n = up.and_then(|id| tree.node(tree.handle(id)?))?;
        if n.fields().contains_key(&replica::schedule::F_COURSE)
            && let Some(p) = n.place()
        {
            let rests = slots
                .and_then(|s| s.rests_on_course(n.id(), now))
                .unwrap_or_else(|| {
                    replica::schedule::course::place_at(n.fields(), p.position, now).1 == Vec3::ZERO
                });
            if !rests {
                return Some(n.id());
            }
        }
        up = n.parent();
    }
    None
}

/// #9075: when node `node`, on a thing under way on its own course ([`under_way`]), next rests at a stop, world µs and
/// the whole seconds until then (`None` inside: never long enough to board): `None` when it is not under way (then it is
/// walked to).
fn away_back(
    tree: &Tree,
    bodies: Option<&crate::bodies::Bodies>,
    node: Id,
    now: Micros,
) -> Option<Option<(Micros, Micros)>> {
    let slots = &bodies?.slots;
    let carrier = under_way(tree, Some(slots), node, now)?;
    Some(slots.next_rest(carrier, now))
}

/// #9075: the refusal of an act that would walk a body toward thing `carrier`, under way (#3603): when it next rests at
/// a stop long enough to board, and the wait until then as its next step (#9480); one that never does is said so, with
/// another way. One that goes from stop to stop says the stop nearest to who asks, at `from`, and when it stands there
/// (#10182).
fn under_way_refusal(
    bodies: Option<&Bodies>,
    carrier: Id,
    now: Micros,
    from: Option<Vec3>,
) -> Told {
    if let (Some(b), Some(from)) = (bodies.filter(|b| b.slots.has_stops(carrier)), from)
        && let Err(e) = (b.slots).boardable_from(carrier, now, from, b.paces().walk())
    {
        return e;
    }
    let slots = bodies.map(|b| &b.slots);
    let rest = slots.and_then(|s| s.next_rest(carrier, now));
    let back = rest.map_or_else(
        || "; it never rests at a stop long enough to board; next: choose a place or thing not on it".to_owned(),
        |(_, s)| format!("; at rest at a stop in {s} s"),
    );
    let on = replica::world_model::show(carrier);
    let words = format!("{on} is under way{back}");
    sim::slots::wait_told("boarding-frame-away", words, rest.map(|(_, s)| s))
}

/// A position in node `frame`'s frame carried into the zone's: through each node's place up the tree, turns included,
/// and the point of each slot a node stands in ([`slot_at`]) (a seated body's controller pose is in its seat's frame).
fn carried(tree: &Tree, frame: Option<Id>, local: Vec3) -> Option<Vec3> {
    carried_when(tree, frame, local, None)
}

/// [`carried`], each node on the way up placed where it is at world time `now` when given ([`placed_at`], #9049).
fn carried_when(tree: &Tree, frame: Option<Id>, local: Vec3, now: Option<Micros>) -> Option<Vec3> {
    let mut at = local;
    let mut up = frame;
    for _ in 0..64 {
        let Some(p) = up else { return Some(at) };
        let pn = tree.node(tree.handle(p)?)?;
        if let Some(pp) = pn.place() {
            let to = placed_at(&pn, pp.position, now);
            at = pp.orientation.rotate(at).ok()?.plus(to).ok()?;
        }
        if let Some(s) = slot_at(tree, &pn) {
            at = at.plus(s).ok()?;
        }
        up = pn.parent();
    }
    None
}

/// The point, in its parent's frame, of the slot node `n` stands in (`F_SLOTS`, as [`xform_to`] carries it): a thing
/// in a slot stands from its slot's point, and a thing a form makes or puts into one stands at its zero (#4120).
/// `None` outside a slot, or in one its parent gives no point (a hand).
fn slot_at(tree: &Tree, n: &replica::tree::NodeRef<'_>) -> Option<Vec3> {
    sim::ground::scene::slot_point(tree, tree.handle(n.parent()?)?, n.slot()?)
}

/// Point `p` of node `n`'s frame in its parent's frame, with the parent: turned and moved by its place, from its
/// slot's point ([`slot_at`]).
fn up_one(tree: &Tree, n: &replica::tree::NodeRef<'_>, p: Vec3) -> Option<(Id, Vec3)> {
    let place = n.place()?;
    let at = place
        .orientation
        .rotate(p)
        .ok()?
        .plus(place.position)
        .ok()?;
    let at = match slot_at(tree, n) {
        Some(s) => at.plus(s).ok()?,
        None => at,
    };
    Some((n.parent()?, at))
}

/// Whether `body` stands within a form's reach of `node`: within its half size (its entry's bounds), [`NEAR_MM`] and
/// `more` (µm, how much further than a standard body it reaches, #6521), across x and z, in the zone's frame
/// (the body where [`body_measured`] has it, the node at `node_at` when given, [`node_where`], else where the tree has
/// it).
pub(crate) fn within_reach(
    tree: &Tree,
    entry: &Json,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    node: Id,
    more: i64,
) -> bool {
    let n = node_at.or_else(|| world_at(tree, node));
    let (Some(b), Some(n)) = (body_measured(tree, body, body_at), n) else {
        return false;
    };
    reach_between(entry, b, n, more)
}

/// How far `body` is from `node` and the reach, µm, as [`within_reach`] measures them, for a refusal's words (#8971).
pub(crate) fn reach_gap_of(
    tree: &Tree,
    entry: &Json,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    node: Id,
    more: i64,
) -> Option<(i64, i64)> {
    let n = node_at.or_else(|| world_at(tree, node))?;
    let b = body_measured(tree, body, body_at)?;
    let (gap, reach) = reach_measured(entry, b, n, more);
    Some((i64::try_from(gap).ok()?, i64::try_from(reach).ok()?))
}

/// How far a form's reach goes beyond a thing's edge, µm: [`NEAR_MM`] and `more`, how much further than a standard
/// body this one reaches (#6521). A set-down's reach is this one too (#8798).
pub(crate) fn reach_um(more: i64) -> i64 {
    NEAR_MM * 1_000 + more.max(0)
}

/// Whether a body at `b` is within a form's reach of a thing of entry `entry` at `n` (both in the zone's frame): its
/// half size and [`NEAR_MM`], and `more` (µm, how much further than a standard body it reaches), across x and z.
fn reach_between(entry: &Json, b: Vec3, n: Vec3, more: i64) -> bool {
    let (gap, reach) = reach_measured(entry, b, n, more);
    gap <= reach
}

/// Half the longer side across the floor of a thing of entry `entry`, µm: 0 when it gives no bounds.
fn half_um(entry: &Json) -> i64 {
    let half = entry
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .and_then(Json::arr)
        .map_or(0, |b| {
            [b.first(), b.get(2)]
                .into_iter()
                .flatten()
                .filter_map(|v| match v {
                    Json::Int(n) => i64::try_from(*n).ok(),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
                / 2
        });
    half * 1_000
}

/// What [`reach_between`] compares, µm: how far across x and z `b` is from `n`, rounded up, and the reach.
fn reach_measured(entry: &Json, b: Vec3, n: Vec3, more: i64) -> (i128, i128) {
    let reach = i128::from(half_um(entry)) + i128::from(reach_um(more));
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    let square = d(b.x, n.x) + d(b.z, n.z);
    let down = square.isqrt();
    (down + i128::from(down * down < square), reach)
}

/// Why a thing a form puts into a place is too far from where it is put, in the move check's words (#8744, as #8530):
/// the gap measured and the reach it was compared with (µm), and the next step. The body puts it there from its stand
/// point: `stand` says where that is when the body can walk there now, or why not.
fn too_far_to_put(
    key: &str,
    thing: Id,
    (gap, reach): (i128, i128),
    stand: Result<[i64; 2], Option<sim::moves::NoStand>>,
) -> String {
    use sim::moves::NoStand;
    let next = match stand {
        Ok([x, z]) => format!(
            "; next: bring it nearer, then stand at ({}, {}) mm and ask again",
            x / 1000,
            z / 1000
        ),
        Err(Some(NoStand::InSlot)) => "; next: rise, bring it nearer, then ask again".to_owned(),
        Err(Some(NoStand::Riding)) => sim::moves::RIDING_NEXT.to_owned(),
        Err(Some(NoStand::NoPlace)) => "; no place a body may stand is there".to_owned(),
        Err(Some(NoStand::NotJoined)) => {
            "; where it is put is not joined on foot to where the body stands".to_owned()
        }
        Err(None) => "; next: bring it nearer, then ask again".to_owned(),
    };
    format!(
        "{key}: {} mm to {} from where it is put, reach {} mm{next}",
        (gap + 999) / 1000,
        replica::world_model::show(thing),
        reach / 1000
    )
}

/// [`too_far_to_put`] for a place on another thing, `on`, the first the act's selector ranks, none being near enough
/// to `thing` (#8799).
fn place_too_far(key: &str, thing: Id, on: Id, (gap, reach): (i128, i128)) -> String {
    let show = replica::world_model::show;
    let reach = reach / 1000;
    format!(
        "{key}: {} mm to {} from where a body puts things on {}, reach {reach} mm; next: bring the two nearer, until \
         that is {reach} mm or less, then ask again",
        (gap + 999) / 1000,
        show(thing),
        show(on)
    )
}

/// Whether `thing` is in the hand of a body other than `body`.
fn in_anothers_hand(tree: &Tree, bodies: Option<&Bodies>, thing: Id, body: Id) -> bool {
    let at = tree.handle(thing).and_then(|h| tree.node(h)).and_then(|n| {
        Some(replica::pose::Frame {
            node: n.parent()?,
            slot: n.slot(),
        })
    });
    bodies.zip(at).is_some_and(|(b, at)| {
        sim::slots::hands::holder_other_than(&b.runner.controller, at, body).is_some()
    })
}

/// [`too_far_to_put`] for a thing in another body's hand, which the asker cannot bring nearer (#8744). The holder is not
/// named: the asker may not perceive them.
fn held_too_far_to_put(key: &str, thing: Id) -> String {
    format!(
        "{key}: somebody holds {}, too far from where it is put; next: wait until they put it down, or name another, \
         then ask again",
        replica::world_model::show(thing)
    )
}

/// Binds a `thing` argument the caller left out by its `select` (E2's closed list, the entry format's `select`;
/// `form-rules`' `selectThing` reads it the same way, #3914). `Ok(Some(thing))` binds it, `Ok(None)` finds nothing
/// that qualifies, and `Err(())` is a selector this does not read (the argument stays missing).
///
/// - **The set** (`in`): `this` the children of the act's node; `here` every thing within [`HERE_REACH_MM`] of the
///   anchor across x and z, what the body holds included, in the same building or on the same ground as the act's
///   node when both say (#3715: the kettle fills at the nearest sink in its own building), and never one inside a
///   closed container, nor what the body or the act's node stands in, nor a named place or room (#7395); `parent`
///   those of the act's node's parent; `held` what the body holds (#7638). Never the act's node, the actor's body, a
///   body (a node linked `souls:body-of`) or a node of a private audience; with `kind`, only things of that kind or
///   entry, or of one of a list of them; with `has`, only things whose entry declares a state field of that name (#8585).
/// - **The order**: by squared distance in the zone's frame (x, y and z) from the `anchor` (`me` the body, `this`
///   the act's node), `nearest` first or `furthest` first, ties by id; a thing with no place goes after every placed
///   one, by id.
/// - **The rank**: 1, 2, ... or `last`. Too few is nothing.
#[cfg(test)]
pub(crate) fn select_thing(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    body_at: Option<Vec3>,
) -> Result<Option<Id>, ()> {
    let all = |_: Id| false;
    select_thing_at(
        tree,
        kinds,
        near,
        select,
        node,
        body,
        (body_at, None),
        0,
        &all,
    )
}

/// [`select_thing`] with the act's node at `node_at` when given ([`node_where`], #8990): a `this` anchor in a seat that
/// runs is where its run has it; each candidate where it is at world time `now` (#9048), but those `left_out`.
#[allow(clippy::too_many_arguments)]
fn select_thing_at(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    at: (Option<Vec3>, Option<Vec3>),
    now: Micros,
    left_out: &dyn Fn(Id) -> bool,
) -> Result<Option<Id>, ()> {
    if select.get("of").and_then(Json::str) != Some("things") {
        return Err(());
    }
    let (ranked, rank) = ranked_things_at(tree, kinds, near, select, node, body, at, now)?;
    let ids = ranked.iter().map(|(_, id)| *id);
    Ok(match rank {
        // (asked one by one, up to the one it takes)
        Some(r) => ids.filter(|id| !left_out(*id)).nth(r - 1),
        None => ids.rev().find(|id| !left_out(*id)),
    })
}

/// The thing argument `key` of form `f` takes when the asker leaves it out ([`select_thing_at`]). Where the form moves
/// the thing or an amount of it, one that is private to somebody else is passed over, as a place on one is. With
/// `anothers`, one that the asker sees is picked when there is no other, so the act is refused by whose it is.
pub(crate) fn thing_to_use(
    (tree, Entries { kinds, closed }, out): (&Tree, Entries<'_>, &[Effect]),
    near: &OnceLock<Here>,
    (f, key, select): (&Json, &str, &Json),
    (node, body): (Id, Id),
    at: (Option<Vec3>, Option<Vec3>),
    now: Micros,
    anothers: bool,
) -> Result<Option<Id>, ()> {
    let soul = soul_of(tree, body);
    let moves = sim::forms::touch::moves(f, key);
    // (what is in the hand is there to be let go of; whether it may be used up is asked as the act starts)
    let theirs = |id: Id| {
        moves
            && !replica::who_may::in_hand(tree, id, body)
            && replica::who_may::kept_from(tree, id, (soul, body)).is_some()
    };
    let pick = |left_out: &dyn Fn(Id) -> bool| {
        select_thing_at(tree, kinds, near, select, node, body, at, now, left_out)
    };
    match pick(&theirs)? {
        None if moves && anothers => {
            pick(&|id| !theirs(id) || closed.sight((tree, out), id, soul) != InView::Shown)
        }
        found => Ok(found),
    }
}

/// Whether `p` is within [`HERE_REACH_MM`] of `a`, across x and z.
fn within_here(a: Vec3, p: Vec3) -> bool {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    let reach = i128::from(HERE_REACH_MM * 1_000);
    d(a.x, p.x) + d(a.z, p.z) <= reach * reach
}

/// Why a thing is not one a selector may pick ([`Pickable::takes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotOne {
    /// Not in the set `in` names: not in this thing, not in the hand, not beside it; or never one of what is near (a
    /// body, a room, the act's own thing, a thing in a closed container).
    Elsewhere,
    /// Near by its sort, but too far off.
    Far,
    /// Near enough across x and z, but not on the floor or ground the act's own thing is on.
    OtherFloor,
    /// Of another kind than the selector's.
    Kind,
    /// It has no field of the selector's `has`.
    Field,
}

/// The things a selector may pick, by its `in`, `kind` and `has` ([`select_thing`] says each): one test, asked of what the
/// world picks among ([`ranked_things_at`]) and of a thing the asker names ([`named_right`]), so the two differ only
/// where `told` says so.
struct Pickable<'a> {
    tree: &'a Tree,
    kinds: &'a Json,
    /// What was written since the tree, as an act's effects land: where a thing is, is read after it.
    out: &'a [Effect],
    node: Id,
    body: Id,
    now: Micros,
    /// `here`: near, whatever holds them.
    here: bool,
    /// Else what holds every one of them (`this`, `held`, `parent`); none when there is no such thing.
    holder: Option<Id>,
    /// One kind, or any of a list (#7638).
    wanted: Option<Vec<&'a str>>,
    /// `has`: only a thing whose entry declares a state field of that name (#8585: a pour into a thing that holds water).
    /// The declaration alone is enough here: a node's fields are numbered by its entry's declaration, so it can hold no
    /// named field its entry does not declare (the rules, given plain named fields, also accept a stated value).
    field: Option<&'a str>,
    /// Of a thing the asker names, when the form's use of it tells what it has to be
    /// ([`sim::forms::touch::told_by_use`]): the fields its entry has to declare, in place of a kind of `wanted`.
    told: Option<Vec<&'a str>>,
    /// Here: what the body or the act's node stands in, never one of them (#7395: the root and the ground, at 0 mm from a
    /// body born at the ground's origin, were its nearest things).
    stood_in: BTreeSet<Id>,
    /// Here: the building or ground the act's node stands in.
    frame: Option<Id>,
}

impl<'a> Pickable<'a> {
    /// What `select` may pick for `body`'s act at `node`; `Err` for a selector this does not read.
    fn of(
        tree: &'a Tree,
        kinds: &'a Json,
        out: &'a [Effect],
        select: &'a Json,
        node: Id,
        body: Id,
        now: Micros,
    ) -> Result<Self, ()> {
        let parent = |id: Id| tree.node(tree.handle(id)?)?.parent();
        let (here, holder) = match select.get("in").and_then(Json::str) {
            Some("this") => (false, Some(node)),
            // Every node of the tree, narrowed by reach, building and closed containers.
            Some("here") => (true, None),
            Some("parent") => (false, parent(node)),
            // What the body holds (#7638): the things in its hands, its children.
            Some("held") => (false, Some(body)),
            _ => return Err(()),
        };
        let wanted = match select.get("kind") {
            None => None,
            Some(Json::Arr(l)) => Some(l.iter().filter_map(Json::str).collect()),
            Some(k) => Some(k.str().into_iter().collect()),
        };
        let field = match select.get("has") {
            None => None,
            Some(f) => Some(f.str().ok_or(())?),
        };
        let mut stood_in = BTreeSet::new();
        if here {
            // the floor each stands on (its frame: a thing whose slot holds the act's node is no frame and stays) and
            // every node above that frame, to the root
            for from in [body, node] {
                let Ok((frame, _)) = replica::select::standing(tree, from) else {
                    continue;
                };
                let mut up = Some(frame);
                for _ in 0..64 {
                    let Some(p) = up else { break };
                    stood_in.insert(p);
                    up = parent(p);
                }
            }
        }
        let frame = (here.then(|| replica::select::standing(tree, node).ok())).flatten();
        Ok(Self {
            tree,
            kinds,
            out,
            node,
            body,
            now,
            here,
            holder,
            wanted,
            field,
            told: None,
            stood_in,
            frame: frame.map(|f| f.0),
        })
    }

    /// What holds `n` now, this tick's entries counted.
    fn holds(&self, n: &replica::tree::NodeRef<'_>) -> Option<Id> {
        match self.out.is_empty() {
            true => n.parent(),
            false => sim::forms::amounts::parent_now(self.tree, self.out, n.id()),
        }
    }

    /// Whether what holds `n`, at any depth, keeps it from the act's body: it is a closed container, the act's own thing
    /// aside, or shown to somebody else alone.
    fn shut_in(&self, n: &replica::tree::NodeRef<'_>) -> bool {
        let mut up = self.holds(n);
        for _ in 0..64 {
            let Some(p) = up else { return false };
            let Some(pn) = self.tree.handle(p).and_then(|h| self.tree.node(h)) else {
                return false;
            };
            let kind = plain(pn.kind());
            let closed = match self.kinds.get(kind) {
                Some(e) => e.get("closed").is_some(),
                None => crate::closed::kept::closes(kind),
            };
            if p != self.node && closed {
                return true;
            }
            let shown = pn.audience() == replica::world_model::Audience::Everyone || {
                let soul = soul_of(self.tree, self.body);
                crate::closed::given((self.tree, self.out), p, soul)
            };
            if !shown {
                return true;
            }
            up = pn.parent();
        }
        true
    }

    /// Whether `n` is one of them, and where it is now: one riding in a seat that runs where its run has it (#9048).
    /// Near is measured from any place of `from`; with none given it is not asked, nor in which building it is (a thing
    /// the act takes its asker to, or one that has not moved since it was asked). Who may see it is not asked here.
    ///
    /// Every test is pure, so their order changes only the work. The reach is asked before the frame and container
    /// walks (an even load at 1,000 Souls held the clock for seconds walking every node's frame, many form starts a
    /// tick, #5202), and the entry is looked up only for those within it.
    fn takes(
        &self,
        n: &replica::tree::NodeRef<'_>,
        from: Option<&[Option<Vec3>]>,
    ) -> Result<Option<Vec3>, NotOne> {
        let (here, id) = (self.here, n.id());
        if id == self.node || id == self.body {
            return Err(NotOne::Elsewhere);
        }
        if !here && (self.holder.is_none() || self.holds(n) != self.holder) {
            return Err(NotOne::Elsewhere);
        }
        let of_kind = |k: &&str| plain(n.kind()) == *k || entry_of(n).split('@').next() == Some(*k);
        let has = |f: &str| {
            entry_in(self.kinds, self.tree, n)
                .is_some_and(|e| e.get("state").and_then(|s| s.get(f)).is_some())
        };
        let told = || (self.told.as_ref()).is_some_and(|fs| fs.iter().all(|f| has(f)));
        if (self.wanted.as_ref()).is_some_and(|ks| !ks.iter().any(of_kind)) && !told() {
            return Err(NotOne::Kind);
        }
        if here && self.stood_in.contains(&id) {
            return Err(NotOne::Elsewhere);
        }
        let place = node_where(self.tree, self.kinds, id, self.now);
        // (a thing taken up this tick is where who holds it is)
        let held = self.holds(n).filter(|h| Some(*h) != n.parent());
        let place = held.map_or(place, |h| node_where(self.tree, self.kinds, h, self.now));
        let near = |a: &Option<Vec3>| a.zip(place).is_some_and(|(a, p)| within_here(a, p));
        if here && from.is_some_and(|from| !from.iter().any(near)) {
            return Err(NotOne::Far);
        }
        if self.field.is_some_and(|f| !has(f)) {
            return Err(NotOne::Field);
        }
        // By the rule the index of what is out goes by ([`a_thing_here`]), or never a body.
        let sort = match here {
            true => a_thing_here(self.tree, n),
            false => soul_of(self.tree, id) == id,
        };
        if !sort {
            return Err(NotOne::Elsewhere);
        }
        if here {
            // The same building or ground as the act's node, when both say; never inside a closed container, nor in a
            // place shown to somebody else alone.
            let same = match (self.frame, replica::select::standing(self.tree, id)) {
                (Some(f), Ok((g, _))) => f == g,
                _ => true,
            };
            if from.is_some() && !same {
                return Err(NotOne::OtherFloor);
            }
            if self.shut_in(n) {
                return Err(NotOne::Elsewhere);
            }
        }
        Ok(place)
    }
}

/// When [`named_right`] is asked.
#[derive(Clone, Copy)]
pub(crate) enum AskedAt<'a> {
    /// As the act is asked, with the things the asker names; the world picked the others.
    Start(&'a BTreeMap<String, Id>),
    /// Later, of the things moved since: one named was in sight when the act was asked.
    Since(&'a BTreeSet<Id>),
}

/// Whether each thing form `form` of `entry` takes from somewhere ([`sim::forms::touch::chosen`]) is one its selector
/// may pick, whoever chose it: asked before anything of the act is done, so with two things named and the second wrong
/// the first is not touched; and again, of those `moved` since, as a walk to a seat ends and as the effects land. The
/// first that is not is refused by name, with the next step.
///
/// - One the asker names and may not see ([`Closed::sight`]) is `thing-missing`, in the words of a thing that never was,
///   and so is one that is gone: nothing of where it is. What the world picked by itself is not held to that (a search
///   of a place closed to whoever searches it finds what is in it); only when it is no longer to be had is that told,
///   without its id: the asker may never have seen it.
/// - One in another body's hand that has to be in this thing, beside it or in the asker's hand is `held-by-another`.
/// - `here` is judged where the act takes its asker: near it now, or near the act's thing, which it walks to. A thing the
///   form walks to itself is near once it is there (the sink a kettle is filled at), so how far off it is now is not
///   asked.
/// - A kind the selector does not list is right too when the form's use of the thing tells what it has to be
///   ([`sim::forms::touch::told_by_use`]): one that declares the field an amount is moved in (a creator's basin a
///   pitcher is poured into), one put into a place, whose own list says what goes there.
/// - A thing shown to its asker alone may be named, though the world never picks one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn named_right(
    (tree, Entries { kinds, closed }, out): (&Tree, Entries<'_>, &[Effect]),
    entry: &Json,
    form: &str,
    args: &skills::form_runner::Args,
    (node, body): (Id, Id),
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    when: AskedAt<'_>,
    now: Micros,
) -> Result<(), Refusal> {
    let moved = match when {
        AskedAt::Start(_) => None,
        AskedAt::Since(moved) => Some(moved),
    };
    let Some(f) = entry.get("forms").and_then(|f| f.get(form)) else {
        return Ok(());
    };
    let soul = soul_of(tree, body);
    for (key, id, select) in sim::forms::touch::chosen(f, args) {
        let by_name = matches!(when, AskedAt::Start(named) if named.contains_key(key));
        let missing = || match by_name {
            true => refusal("thing-missing", gone_words(id)),
            false => refusal(
                "thing-missing",
                format!("{key}: the thing meant is no longer there; next: ask again"),
            ),
        };
        let seen = || closed.sight((tree, out), id, soul) == InView::Shown;
        if by_name && !seen() {
            return Err(missing());
        }
        if moved.is_some_and(|m| !m.contains(&id)) {
            continue;
        }
        // One that is not in the tree is told by the act itself, by the kind it had.
        let Some(n) = tree.handle(id).and_then(|h| tree.node(h)) else {
            continue;
        };
        let Ok(mut set) = Pickable::of(tree, kinds, out, select, node, body, now) else {
            continue;
        };
        set.told = sim::forms::touch::told_by_use(f, key);
        let me = body_measured(tree, body, body_at);
        let from = [me, node_at.or_else(|| world_at(tree, node))];
        let from = match select.get("anchor").and_then(Json::str) {
            Some("this") => &from[1..],
            _ => &from[..],
        };
        // (once it has moved, it is judged by where it is now, the asker being where the act took it)
        let from = (moved.is_some() || !walks_to_thing(f, key)).then_some(from);
        let Err(why) = set.takes(&n, from) else {
            continue;
        };
        if !seen() {
            return Err(missing());
        }
        let by = set.holds(&n).filter(|p| *p != body);
        let by = by.filter(|p| soul_of(tree, *p) != *p);
        if let (NotOne::Elsewhere, Some(by)) = (why, by) {
            let (it, by) = (
                replica::world_model::show(id),
                replica::world_model::show(by),
            );
            return Err(refusal(
                "held-by-another",
                format!("{it} is in {by}'s hand; next: ask {by} to give it"),
            ));
        }
        let words = not_one(key, &n, select, why, (tree, kinds), (node, body));
        return Err(refusal(NONE_SELECTED, words));
    }
    Ok(())
}

/// #3915: the first of `named`, what the asker of an act named (its own thing among them), that the Soul of `body` may not
/// see now, as this tick's entries `out` leave the world: gone since, or kept from it. One answer for both, the one it
/// would have had at the start: no walk and no act on its way tells that a thing it lost sight of is there.
fn not_in_sight(
    (tree, closed, out): (&Tree, &Closed, &[Effect]),
    body: Id,
    named: &BTreeSet<Id>,
) -> Option<Refusal> {
    let soul = soul_of(tree, body);
    let lost = |id: &&Id| closed.sight((tree, out), **id, soul) != InView::Shown;
    let id = named.iter().find(lost)?;
    Some(refusal("thing-missing", gone_words(*id)))
}

/// Refusal `r` of a thing that was right when the act was asked: it says so.
fn moved_away(r: Refusal, when: &str) -> Told {
    let (what, next) = match r.detail.split_once("; next: ") {
        Some((w, n)) => (w, n),
        None => (
            r.detail.as_str(),
            "look at it again and ask for what it offers now",
        ),
    };
    // (of one out of sight nothing is said, not even that it moved)
    let detail = match r.name {
        "thing-missing" => r.detail.clone(),
        _ => format!("{what}: it was moved {when}; next: {next}"),
    };
    Told::from(refusal(r.name, detail))
}

/// Whether form `f` takes its asker to the thing argument `key` names: a step walks to it, or a move is made at or
/// toward it, which the act walks up for ([`sim::reach::approach_argument`]).
fn walks_to_thing(f: &Json, key: &str) -> bool {
    let is =
        |s: &Json, k: &str| s.get(k).and_then(|v| v.get("arg")).and_then(Json::str) == Some(key);
    let steps = f.get("steps").and_then(Json::arr).unwrap_or(&[]);
    steps
        .iter()
        .any(|s| is(s, "point") || is(s, "at") || is(s, "toward"))
}

/// Why `thing`, which argument `key` names, is not one its selector may pick, and the next step ([`named_right`]). Of a
/// kind a creator defines it says too how such a thing is made to count as one of a listed kind.
fn not_one(
    key: &str,
    thing: &replica::tree::NodeRef<'_>,
    select: &Json,
    why: NotOne,
    (tree, kinds): (&Tree, &Json),
    (node, body): (Id, Id),
) -> String {
    let it = replica::world_model::show(thing.id());
    let within = HERE_REACH_MM / 1000;
    let ids: Vec<&str> = match select.get("kind") {
        None => Vec::new(),
        Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
        Some(k) => k.str().into_iter().collect(),
    };
    let has = select.get("has").and_then(Json::str).unwrap_or("it");
    match (why, select.get("in").and_then(Json::str)) {
        (NotOne::Kind, _) => {
            let kinds = ids.join(" or ");
            let own = replica::kinds::defined::defined_named(tree, thing.kind().as_str()).is_some();
            let borrow = match ids.first().filter(|_| own) {
                Some(k) => format!(
                    "; or let its creator set field {} of {it} to {k}: it then goes by that kind's entry, and counts as \
                     one",
                    import_eden::F_ENTRY
                ),
                None => String::new(),
            };
            format!(
                "{key}: {it} is no {kinds}; next: name one that is, or none, and one is chosen{borrow}"
            )
        }
        (NotOne::Field, _) => {
            format!(
                "{key}: {it} holds no {has}; next: name one that does, or none, and one is chosen"
            )
        }
        (NotOne::Far, _) => {
            format!("{key}: {it} is not within {within} m; next: go near it, or bring it here")
        }
        (NotOne::OtherFloor, _) => {
            let next = onto_one_floor((tree, kinds), thing.id(), (node, body));
            let next = next.unwrap_or("name another, or none, and one is chosen");
            format!("{key}: {it} is near, but not on this floor or ground; next: {next}")
        }
        (NotOne::Elsewhere, Some("this")) => {
            format!("{key}: {it} is not in it; next: name one that is, or none, and one is chosen")
        }
        (NotOne::Elsewhere, Some("held")) => {
            format!("{key}: {it} is not in your hand; next: take it first")
        }
        (NotOne::Elsewhere, Some("parent")) => {
            format!("{key}: {it} is not beside it; next: put it beside it first")
        }
        (NotOne::Elsewhere, _) => {
            format!(
                "{key}: {it} is not out in the open near it; next: name another, or none, and one is chosen"
            )
        }
    }
}

/// #8122: a thing a selector of what is near would pick, were it on the floor or ground the act's own thing is on.
struct OffFloor {
    thing: Id,
    /// How far off it is, whole metres, at least one.
    metres: i64,
    /// The asker carries it itself: it stands on another floor than the act's own thing.
    carried: bool,
    /// What brings the two onto one floor.
    next: &'static str,
}

/// Whether body `body` carries `id`: in its hand, or in what is there.
fn carried_by(tree: &Tree, id: Id, body: Id) -> bool {
    let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
    id != body && std::iter::successors(Some(id), up).any(|n| n == body)
}

/// What brings `thing` and the act's own thing `node`, on two floors, onto one for the asker `body`: never a step that
/// ends in the same refusal (the floor asked about is `node`'s, so walking to `thing` helps only one who carries
/// `node`). None when neither can be carried.
fn onto_one_floor(
    (tree, kinds): (&Tree, &Json),
    thing: Id,
    (node, body): (Id, Id),
) -> Option<&'static str> {
    let takes = |id: Id| {
        let entry = tree.handle(id).and_then(|h| tree.node(h));
        entry.is_some_and(|n| entry_in(kinds, tree, &n).is_some_and(|e| puts_in_hand(&e)))
    };
    match () {
        () if carried_by(tree, node, body) => Some("walk to it, then ask again"),
        () if carried_by(tree, thing, body) || takes(thing) => {
            Some("bring it here, then ask again")
        }
        () if takes(node) => Some("take this to it, then ask again"),
        () => None,
    }
}

/// The nearest thing `select` (`in: here`) would pick but that it is on another floor, in another building or out on the
/// ground ([`NotOne::OtherFloor`]), for a refusal that found none: `None` when there is none, or none its asker may be
/// told of. Told are only things everyone may see, out in the open, by the test the selector itself asks, none in
/// another's hand and none in or on a thing kept from the asker (`told`, [`crate::closed::Closed::tells_of`]: a public
/// letter in a room shown to one Soul): of any other nothing is said, not that there is one.
fn off_this_floor(
    (tree, kinds, bodies): (&Tree, &Json, Option<&Bodies>),
    (near, told): (Option<&Here>, &dyn Fn(Id) -> bool),
    select: &Json,
    node: Id,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    now: Micros,
) -> Option<OffFloor> {
    if select.get("of").and_then(Json::str) != Some("things") {
        return None;
    }
    let set = Pickable::of(tree, kinds, &[], select, node, body, now).ok()?;
    let anchor = match select.get("anchor").and_then(Json::str) {
        Some("this") => node_at.or_else(|| world_at(tree, node)),
        _ => body_measured(tree, body, body_at),
    }?;
    let (d2, thing) = near?
        .near(anchor)
        .filter_map(|(h, ..)| tree.node(*h))
        .filter(|n| n.audience() == replica::world_model::Audience::Everyone)
        .filter(|n| set.takes(n, Some(&[Some(anchor)])) == Err(NotOne::OtherFloor))
        // (the floor is asked before the closed containers: asked again without it, each other condition holds)
        .filter_map(|n| Some((set.takes(&n, None).ok()??, n.id())))
        .filter(|(_, id)| !in_anothers_hand(tree, bodies, *id, body))
        .filter(|(_, id)| told(*id))
        .map(|(p, id)| {
            let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
            let d2 = d(anchor.x, p.x) + d(anchor.y, p.y) + d(anchor.z, p.z);
            (d2, id)
        })
        .min()?;
    let metres = i64::try_from((d2.isqrt() + 500_000) / 1_000_000).ok()?;
    let next = onto_one_floor((tree, kinds), thing, (node, body));
    Some(OffFloor {
        thing,
        metres: metres.max(1),
        carried: carried_by(tree, thing, body),
        next: next.unwrap_or("choose another act"),
    })
}

/// Things in a selector's order, each with its squared distance from the anchor (none for a thing with no place).
type Ranked = Vec<(Option<i128>, Id)>;

/// [`select_thing`]'s set in its order, each with its squared distance from the anchor (none for a thing with no
/// place), and the selector's rank (`None` for `last`). Reads `in`, `anchor`, `order`, `rank`, `kind` and `has`, whatever
/// `of` says: a seat of another thing (E14b) is chosen from the same set in the same order. A `here` set is read from
/// `near` ([`Here`]), built from `tree` at its first use.
#[cfg(test)]
fn ranked_things(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    body_at: Option<Vec3>,
) -> Result<(Ranked, Option<usize>), ()> {
    ranked_things_at(tree, kinds, near, select, node, body, (body_at, None), 0)
}

/// [`ranked_things`] with the act's node at `node_at` when given ([`node_where`], #8990), else where the tree has it;
/// each candidate where it is at world time `now` ([`node_where`], #9048).
#[allow(clippy::too_many_arguments)]
fn ranked_things_at(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    select: &Json,
    node: Id,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    now: Micros,
) -> Result<(Ranked, Option<usize>), ()> {
    let set = Pickable::of(tree, kinds, &[], select, node, body, now)?;
    let anchor = match select.get("anchor").and_then(Json::str) {
        Some("me") => body_measured(tree, body, body_at),
        Some("this") => node_at.or_else(|| world_at(tree, node)),
        _ => return Err(()),
    };
    let furthest = match select.get("order").and_then(Json::str) {
        Some("nearest") => false,
        Some("furthest") => true,
        _ => return Err(()),
    };
    let rank = match select.get("rank") {
        Some(Json::Int(n)) if *n >= 1 => Some(usize::try_from(*n).map_err(|_| ())?),
        Some(Json::Str(l)) if l == "last" => None,
        _ => return Err(()),
    };
    let d2 = |a: Vec3, p: Vec3| {
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        d(a.x, p.x) + d(a.y, p.y) + d(a.z, p.z)
    };
    // Here: only the nodes with a place within the reach of the anchor, from the cells around it; none with no anchor.
    // The set's own test drops every other node, so what is left is the same as from every node of the tree.
    let handles: Vec<replica::tree::Handle> = match set.here {
        true => anchor.map_or_else(Vec::new, |a| {
            near.get_or_init(|| Here::of(tree, kinds, now))
                .near(a)
                .filter(|(_, p, _)| within_here(a, *p))
                .map(|(h, ..)| *h)
                .collect()
        }),
        false => (set.holder)
            .and_then(|on| tree.children(tree.handle(on)?))
            .unwrap_or_default()
            .to_vec(),
    };
    // The world never picks a private thing, its asker's own neither: that Soul may name it.
    let mut ranked: Vec<(Option<i128>, Id)> = handles
        .into_iter()
        .filter_map(|h| tree.node(h))
        .filter(|n| n.audience() == replica::world_model::Audience::Everyone)
        .filter_map(|n| {
            let p = set.takes(&n, Some(&[anchor])).ok()?;
            Some((anchor.zip(p).map(|(a, p)| d2(a, p)), n.id()))
        })
        .collect();
    ranked.sort_by(|(da, a), (db, b)| {
        let by = match (da, db) {
            (Some(x), Some(y)) if furthest => y.cmp(x),
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        };
        by.then(a.cmp(b))
    });
    Ok((ranked, rank))
}

/// Why slot `slot` of `on`, which argument `key` names, is not the act's to take, by the names `Forms::other_slots`
/// gives at commit (E14): `slot-of-a-body`, `object.private` (another Soul's, #3700), `slot-unknown` (neither its
/// entry declares it nor the world holds it as a seat). `None` when it may be.
fn other_refused(
    tree: &Tree,
    Entries { kinds, closed }: Entries<'_>,
    b: &Bodies,
    body: Id,
    key: &str,
    on: Id,
    slot: u64,
) -> Option<Refusal> {
    let body_of = |id: Id| {
        tree.links_at(id)
            .iter()
            .find(|e| plain(tree.ty(e)) == "souls:body-of")
            .map(|e| e.other)
    };
    if b.runner.controller.body(on).is_some() || body_of(on).is_some() {
        return Some(refusal("slot-of-a-body", key));
    }
    let soul = body_of(body).unwrap_or(body);
    // #8745: a thing's place in a closed container the Soul may not see in is answered as no place at all, before
    // anything of the thing is said. A place the world holds for a body is that container's own matter, as before.
    if b.slots.place_in(on, slot).is_none() && closed.keeps_places_from(tree, on, soul) {
        return Some(refusal("slot-unknown", format!("{key}: slot {slot}")));
    }
    if let Some(words) = replica::who_may::kept_from(tree, on, (soul, body)) {
        return Some(refusal(
            "object.private",
            format!("{key}: who may: {words}"),
        ));
    }
    if b.slots.place_in(on, slot).is_none() && slot_name(tree, kinds, on, slot).is_none() {
        return Some(refusal("slot-unknown", format!("{key}: slot {slot}")));
    }
    None
}

/// Whether `id` is kept from the Soul of `body` ([`Closed::sight`], #8799): how far it is, and where one stands at it, is
/// never told to that Soul. A closed container in the open is no such thing, only what it holds.
pub(crate) fn hidden_from(tree: &Tree, closed: &Closed, id: Id, body: Id) -> bool {
    closed.hidden_from(tree, id, body)
}

/// #8833: whether the place to stand a refusal names may be told to the Soul of `body`, by the hiding rules every act
/// asks, called and not copied. Not when what the refusal is about is not one that Soul may see ([`Closed::sight`]); not
/// when the node to stand on is in a closed container, or is one, or is in one at any depth, that keeps its places from
/// that Soul ([`Closed::keeps_places_from`]: a closed container is not hidden itself, but its floor is inside it); not
/// when either is not in the tree. A Soul that sees in is told. Lookups up the tree only.
pub(crate) fn tells_stand(
    tree: &Tree,
    closed: &Closed,
    p: &replica::effects::Place,
    body: Id,
) -> bool {
    let soul = soul_of(tree, body);
    let seen = |id: Id| closed.sight((tree, &[]), id, soul) == InView::Shown;
    seen(p.stand.on)
        && !closed.keeps_places_from(tree, p.stand.on, soul)
        && p.about.is_none_or(seen)
}

/// The thing not everyone may see, whoever asks ([`Closed::hidden_from_all`]), that form `form` on `node` puts the
/// actor's own body in a place of (an effect that reparents `actor`): `node`, or the thing of a place an argument names
/// (#8878).
fn into_out_of_sight(
    tree: &Tree,
    closed: &Closed,
    entry: &Json,
    form: &str,
    node: Id,
    all: &skills::form_runner::Args,
) -> Option<Id> {
    let effects = entry.get("forms")?.get(form)?.get("effects")?.arr()?;
    let moves_actor = effects.iter().any(|e| {
        e.get("change").and_then(Json::str) == Some("reparent")
            && e.get("what").and_then(Json::str) == Some("actor")
    });
    if !moves_actor {
        return None;
    }
    let slots = all.values().filter_map(|a| match a {
        skills::form_runner::Arg::Slot(on, _) => Some(*on),
        _ => None,
    });
    std::iter::once(node)
        .chain(slots)
        .find(|t| closed.hidden_from_all(tree, *t))
}

/// The refusal of a sit or a lie on `on`, asked directly or waited for in its line, where not everyone may see it
/// ([`Closed::hidden_from_all`]), with the way on.
pub(crate) fn out_of_sight(tree: &Tree, closed: &Closed, on: Id) -> Option<Refusal> {
    if !closed.hidden_from_all(tree, on) {
        return None;
    }
    let (why, next) = match closed.hides(tree, on) {
        true => (
            "is inside a closed container",
            "take it out and ask again, or choose another place",
        ),
        false => ("is not shown to everyone", "choose another place"),
    };
    let on = replica::world_model::show(on);
    Some(refusal(
        sim::orders::OUT_OF_SIGHT,
        format!("{on} {why}: a body there would show everybody where it is; next: {next}"),
    ))
}

/// The name of slot `slot` (1, 2, ... in its entry's order) of `thing`, by its entry.
fn slot_name(tree: &Tree, kinds: &Json, thing: Id, slot: u64) -> Option<String> {
    let n = tree.node(tree.handle(thing)?)?;
    let entry = entry_in(kinds, tree, &n)?;
    let names = entry.get("slots").and_then(Json::obj)?;
    let i = usize::try_from(slot).ok()?.checked_sub(1)?;
    names.get(i).map(|(name, _)| name.clone())
}

/// A free seat [`other_seat`] may choose: its thing's squared distance from the anchor, the thing, the slot, and the
/// slot's stand point's squared distance from the body across x and z.
type Open = (Option<i128>, Id, u64, Option<i128>);

/// A body's seat the caller left out that the form selects from the free slots `in` its node's `parent` or `here`
/// (E14b: a lecture's attendee on a bench of its hall): the things [`ranked_things`] ranks by the select's anchor,
/// order, rank and `kind`, those with a free seat only, and that thing's free slot whose stand point is nearest the
/// body (C19's pick). A seat that is `taken` is not free: another is on its way to it, or its cabin is away, as for the
/// act's own thing (#9214: two who came to listen at one moment were given one seat, and the second refused). Two open that rank the same, on different things equally far from the anchor, go to the one
/// nearer the body; equally near both, the one with the lower id, then the lower slot: a free seat is never refused
/// because another is as good (#9767). The third says it was so, for the act's end to name the seat.
/// None free is refused by name, as on the act's own thing. `None` for a select of the node's own slots (`in`:
/// `this`, or none), which [`Acts::start`]'s own pick takes.
///
/// #11308: the body's own seat, of a thing the select may choose, is no obstacle ([`own_seat`]): it is given that seat
/// when it takes part from there, and with a form that says no distance when it is the one the select ranks. With no
/// other free, the refusal says why not from there.
#[allow(clippy::too_many_arguments)]
fn other_seat(
    tree: &Tree,
    kinds: &Json,
    near: &OnceLock<Here>,
    b: &Bodies,
    (entry, f, select): (&Json, &Json, &Json),
    node: Id,
    body: Id,
    key: &str,
    taken: &dyn Fn(Id, u64) -> bool,
    now: Micros,
) -> Option<R<(Id, u64, bool)>> {
    if !matches!(
        select.get("in").and_then(Json::str),
        Some("parent" | "here")
    ) {
        return None;
    }
    let c = &b.runner.controller;
    let me = c.body(body).map(|m| m.pose.position);
    let body_at = body_where(tree, kinds, body, c.body(body).map(|m| &m.pose), now);
    let at = (body_at, node_where(tree, kinds, node, now));
    let Ok((ranked, rank)) = ranked_things_at(tree, kinds, near, select, node, body, at, now)
    else {
        return Some(Err(refusal("arg-malformed", key)));
    };
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    // Never a thing private to someone else (#3700): the body's Soul, or the body with none, as `private_to` asks.
    let soul = soul_of(tree, body);
    let (mut own, mut why_not) = (None, None);
    match own_seat(tree, kinds, b, (entry, f, key), (node, body), now) {
        // One of the things the select may choose, a private one too: the body sits there already.
        Some(Ok(o)) if o.near => {
            let set = Pickable::of(tree, kinds, &[], select, node, body, now).ok();
            let n = tree.handle(o.on).and_then(|h| tree.node(h));
            if set
                .zip(n)
                .is_some_and(|(set, n)| set.takes(&n, None).is_ok())
            {
                return Some(Ok((o.on, o.slot, false)));
            }
        }
        Some(Ok(o)) => own = Some(o),
        Some(Err(e)) => why_not = Some(e),
        _ => {}
    }
    // Each thing with a free seat, in the selector's order: its anchor distance, the seat, and the seat's stand
    // point's squared distance from the body across x and z.
    let open: Vec<Open> = ranked
        .into_iter()
        .filter(|(_, t)| replica::who_may::private_to(tree, *t, soul).is_none())
        .filter_map(|(far, t)| {
            let s = match &own {
                Some(o) if o.on == t => o.slot,
                _ => b.slots.free_unless(c, body, t, &|s| taken(t, s))?,
            };
            let near = b
                .slots
                .place_by(t, s, b.stands_by(body, t))
                .and_then(|p| p.stand().ok())
                .zip(me)
                .map(|(p, m)| d(p.x, m.x) + d(p.z, m.z));
            Some((far, t, s, near))
        })
        .collect();
    let at = match rank {
        Some(r) => r.checked_sub(1).filter(|i| *i < open.len()),
        None => open.len().checked_sub(1),
    };
    let Some(at) = at else {
        return Some(Err(why_not.unwrap_or_else(|| none_free_refusal(key))));
    };
    let ((_, thing, slot, _), even) = nearest_even(&open, at);
    Some(Ok((*thing, *slot, even)))
}

/// #11308: a body that sits or lies in a place of another thing, and is asked to take part in something from a place it
/// is in already: how that place refuses it.
const NOT_FROM_HERE: &str = "place.not-from-here";
/// How near the thing a body in its own seat may be and need not face it, µm: it is at it.
const AT_IT: i64 = 600_000;

/// The seat a body already holds, as a form that would seat it finds it ([`own_seat`]).
struct OwnSeat {
    on: Id,
    slot: u64,
    /// Whether the form says how far its member may be ([`skills::form_runner::role_within`]), and the seat is no
    /// farther.
    near: bool,
}

/// #11308: a body's own seat is no obstacle to taking part in a thing it already reaches from there. The place `body`
/// holds on another thing than `node`, when form `f` of `entry` takes one posture, in its slot argument `key`, and the
/// body holds that place in that posture: it is where the form would put it (#7193, on a thing of its own). Refused
/// when it is farther from `node` than the links the form makes let a member be (`within_mm`), or faces away from it.
/// None for a body in no such place, or still on its way into it or out of it, and for a rider
/// ([`sim::reach::rides`]): a boat that passes would carry the member off.
fn own_seat(
    tree: &Tree,
    kinds: &Json,
    b: &Bodies,
    (entry, f, key): (&Json, &Json, &str),
    (node, body): (Id, Id),
    now: Micros,
) -> Option<R<OwnSeat>> {
    let (on, slot) = b.slots.seated_in(body).filter(|(t, _)| *t != node)?;
    let frame = replica::pose::Frame {
        node: on,
        slot: Some(slot),
    };
    if sim::reach::rides(tree, frame) {
        return None;
    }
    let step = seats_once(f)?;
    let takes = f.get("steps").and_then(Json::arr)?.iter().any(|s| {
        s.get("step").and_then(Json::str) == Some(step)
            && s.get("slot").and_then(|v| v.get("arg")).and_then(Json::str) == Some(key)
    });
    let held = match b.slots.stance(body)? {
        sim::controller::Stance::Sit => step == "sit",
        sim::controller::Stance::Lie => step == "lie",
        _ => false,
    };
    if !takes || !held {
        return None;
    }
    let pose = b.runner.controller.body(body).map(|m| m.pose);
    let me = body_where(tree, kinds, body, pose.as_ref(), now)?;
    let it = node_where(tree, kinds, node, now)?;
    let flat = |a: Vec3, b: Vec3| {
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        (d(a.x, b.x) + d(a.z, b.z)).isqrt()
    };
    let far = flat(me, it);
    // The nearest of the reaches of the links it makes from the actor, as a tie's ([`Tie::near`]).
    let within = (f.get("effects").and_then(Json::arr).unwrap_or(&[]).iter())
        .filter(|e| {
            e.get("change").and_then(Json::str) == Some("link")
                && e.get("from").and_then(Json::str) == Some("actor")
        })
        .filter_map(|e| skills::form_runner::role_within(entry, e.get("link")?.str()?))
        .min();
    let refused = |why: String| {
        Some(Err(refusal(
            NOT_FROM_HERE,
            format!("{key}: {why}; next: rise, then ask again once a place nearer it is free"),
        )))
    };
    if let Some(w) = within.filter(|w| far > i128::from(*w)) {
        // Up, so that what is said is never within the reach it is told to be beyond.
        let dm = |um: i128| {
            let dm = (um + 99_999) / 100_000;
            format!("{}.{} m", dm / 10, dm % 10)
        };
        return refused(format!(
            "from where you are it is {} away, and one takes part within {} of it",
            dm(far),
            dm(i128::from(w))
        ));
    }
    let away = || {
        let ahead = crate::setdown::ahead_in(tree, kinds, frame);
        let from = carried_when(tree, Some(on), Vec3::ZERO, Some(now))?;
        let to = carried_when(tree, Some(on), ahead, Some(now))?;
        let (dx, dz) = (i128::from(to.x - from.x), i128::from(to.z - from.z));
        Some(dx * i128::from(it.x - me.x) + dz * i128::from(it.z - me.z) < 0)
    };
    if far > i128::from(AT_IT) && away() == Some(true) {
        return refused("you face away from it where you are".into());
    }
    Some(Ok(OwnSeat {
        on,
        slot,
        near: within.is_some(),
    }))
}

/// The place of `open` (in a selector's order) at `at`, or, of those whose things are equally far from the anchor,
/// the one whose stand point is nearest the body, then the one with the lower id and slot; and whether another was
/// equally near too.
fn nearest_even(open: &[Open], at: usize) -> (&Open, bool) {
    let far = open[at].0;
    let mut even: Vec<&Open> = open
        .iter()
        .filter(|s| far.is_some() && s.0 == far)
        .collect();
    if even.len() < 2 {
        return (&open[at], false);
    }
    even.sort_by_key(|s| (s.3.unwrap_or(i128::MAX), s.1, s.2));
    (even[0], even[0].3 == even[1].3)
}

/// A thing's place the caller left out that the form selects from the free slots of another thing (`in` its node's
/// `parent` or `here`, [`selects_other_slot`], #8745): of the things [`ranked_things`] ranks, none private to someone
/// else, carried by a body or inside a closed container that keeps it from the Soul, the first with a free place
/// ([`free_place_of`]) that does not refuse the thing put there (`refuses`); of two that rank the same, the one nearer
/// the body ([`nearest_even`]), and equally near too, refused `arg-ambiguous`, naming the argument: where a thing is put
/// is its Soul's to say. When none has one, why ([`NoPlace`], of the things it may tell of); a select this does not
/// read is refused `arg-malformed`. Whether it is still free is asked again as the put is written, as for a place the
/// caller names; whether it takes the thing, only for a thing with solids.
#[allow(clippy::too_many_arguments)]
fn other_place(
    tree: &Tree,
    Entries { kinds, closed }: Entries<'_>,
    near: &OnceLock<Here>,
    take: &Json,
    node: Id,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    is_body: &dyn Fn(Id) -> bool,
    refuses: &dyn Fn(Id, u64) -> Option<Shut>,
    key: &str,
    now: Micros,
) -> R<Result<(Id, u64), NoPlace>> {
    let malformed = || refusal("arg-malformed", key);
    let select = take.get("select").ok_or_else(malformed)?;
    let at = (body_at, node_at);
    let (ranked, _) = ranked_things_at(tree, kinds, near, select, node, body, at, now)
        .map_err(|()| malformed())?;
    let soul = soul_of(tree, body);
    let anchor = slot_anchor(tree, take, node, at);
    // A carried thing offers no place until it is set down, as for a seat (#8726).
    let carried_by_a_body = |t: Id| {
        let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
        std::iter::successors(Some(t), up).any(|id| {
            is_body(id)
                || tree
                    .links_at(id)
                    .iter()
                    .any(|e| plain(tree.ty(e)) == "souls:body-of")
        })
    };
    let mut open: Vec<Open> = Vec::new();
    let mut no = NoPlace::default();
    for (far, t) in ranked {
        // Only those that rank the same as the first with a free place are read after it.
        if open.first().is_some_and(|o| o.0.is_none() || o.0 != far) {
            break;
        }
        if replica::who_may::private_to(tree, t, soul).is_some()
            || carried_by_a_body(t)
            || closed.keeps_places_from(tree, t, soul)
        {
            continue;
        }
        let Some(entry) = tree
            .handle(t)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(kinds, tree, &n))
        else {
            continue;
        };
        let name = match free_place_of(tree, t, &entry, take, (anchor, now), &|s| refuses(t, s)) {
            Ok(name) => name,
            Err(why) => {
                no.taken |= why.taken;
                no.unfit |= why.unfit;
                continue;
            }
        };
        let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        let Some(i) = names.iter().position(|(n, _)| *n == name) else {
            continue;
        };
        let near = place_stand(&entry, &name)
            .and_then(|p| carried_mm(tree, t, p, now))
            .zip(body_at)
            .map(|(p, m)| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                d(p.x, m.x) + d(p.z, m.z)
            });
        open.push((far, t, i as u64 + 1, near));
    }
    if open.is_empty() {
        return Ok(Err(no));
    }
    match nearest_even(&open, 0) {
        (_, true) => Err(refusal("arg-ambiguous", key)),
        ((_, on, slot, _), false) => Ok(Ok((*on, *slot))),
    }
}

/// Who a body acts for: its Soul, or the body itself with none.
pub(crate) fn soul_of(tree: &Tree, body: Id) -> Id {
    tree.links_at(body)
        .iter()
        .find(|e| plain(tree.ty(e)) == "souls:body-of")
        .map_or(body, |e| e.other)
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

    /// Reads the ties of the world as it stands, once ([`Acts::tie_from_state`]). The world asks it before anything
    /// moves a body in its first tick (#9535): a body whose thing's own form takes it out in that tick (a duet's
    /// `leave_primo`) is in no seat when the tick ends, so its tie would be missed then, and a link that leave does not
    /// take down itself would stay.
    pub fn read_ties(&mut self, tree: &Tree, b: &Bodies) {
        if !std::mem::replace(&mut self.tied, true) {
            self.tie_from_state(tree, b);
        }
    }

    /// The ties of the world as it stands, read once at the first tick (a restart's seated bodies, K18c): each body
    /// seated in a seat of another thing that a link from it to a node holds, where that node's entry has a form that
    /// sits the actor on a slot argument and makes that link from it. A tie a form made since is kept.
    /// A body with links to several things from that one seat (#11308: a guest at a table who listens to the band from
    /// its chair) has a tie to each, the first its own and the others as displaced ones, so it leaves them all with it.
    fn tie_from_state(&mut self, tree: &Tree, b: &Bodies) {
        self.near_from_state(tree, b);
        self.about_from_state(tree, b);
        for (body, on, _) in b.slots.seated() {
            if self.ties.contains_key(&body) {
                continue;
            }
            let Some(slot) = b.slots.held_place(body).map(|p| p.place.slot) else {
                continue;
            };
            let soul = soul_of_body(tree, body);
            for l in ends_at(tree, body, soul) {
                let Some((ty, ..)) = tree.link(l.link) else {
                    continue;
                };
                let node = l.other;
                let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
                    continue;
                };
                let Some(entry) = entry_in(&self.kinds, tree, &n) else {
                    continue;
                };
                // Each form's tie that holds the body here with this link: whether one is a standing hold, and
                // what the thing's own leave by rising sets (#6608).
                let held: Vec<Tie> = entry
                    .get("forms")
                    .and_then(Json::obj)
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|(form, _)| {
                        let all = seat_args(&entry, form, on, slot);
                        tie_of(&entry, form, &all, node, soul)
                            .filter(|t| t.links.iter().any(|x| x == ty.as_str()))
                    })
                    .collect();
                let stand = held.iter().any(|t| t.stand);
                // A seat of the form's own thing (a sleeper in its tent, a pianist at its bench) is a tie as another
                // thing's is (#6608), one it stands up from when away only where others need it
                // ([`Acts::stands_when_away`]).
                let Some((sets, near)) = held.into_iter().map(|t| (t.sets, t.near)).next() else {
                    continue;
                };
                let tie = Tie {
                    node,
                    on,
                    slot,
                    links: Vec::new(),
                    soul,
                    seated: true,
                    stand,
                    own: false,
                    sets,
                    near,
                };
                let mine = |(who, t): &(Id, Tie)| *who == body && t.node == node;
                let t = if self.ties.get(&body).is_none_or(|t| t.node == node) {
                    self.ties.entry(body).or_insert(tie)
                } else {
                    let at = self.displaced.iter().position(mine).unwrap_or_else(|| {
                        self.displaced.push((body, tie));
                        self.displaced.len() - 1
                    });
                    &mut self.displaced[at].1
                };
                if !t.links.iter().any(|x| x == ty.as_str()) {
                    t.links.push(ty.as_str().to_owned());
                }
            }
        }
    }

    /// #9221: the links bodies held about a thing before a restart ([`AboutLink`]).
    fn about_from_state(&mut self, tree: &Tree, b: &Bodies) {
        for body in b.runner.controller.ids().collect::<Vec<_>>() {
            for l in ends_at(tree, body, soul_of_body(tree, body)) {
                let Some((
                    ty,
                    [_, target],
                    replica::world_model::End::Second,
                    replica::world_model::Audience::Everyone,
                )) = tree.link(l.link)
                else {
                    continue;
                };
                if target != l.other {
                    continue;
                }
                let link = AboutLink {
                    body,
                    node: target,
                    ty: ty.as_str().to_owned(),
                    began: None,
                    in_hand: false,
                };
                let known = |a: &AboutLink| (a.body, a.node, &a.ty) == (body, target, &link.ty);
                if link.current(&self.kinds, tree).is_some() && !self.about.iter().any(known) {
                    self.about.push(link);
                }
            }
        }
        self.about.extend(self.about_left(tree));
    }

    /// The links held about a thing whose Soul has no body in the world: one that left it under an engine that kept
    /// such a link (0.200). Watched under the Soul's own id, which is nowhere near the thing, so the first
    /// [`Acts::end_about`] ends each and leaves the thing as its own leave does.
    fn about_left(&self, tree: &Tree) -> Vec<AboutLink> {
        let mut out = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            for l in tree.links_of(h).unwrap_or(&[]) {
                let gone = tree.handle(l.other).is_none()
                    && !tree
                        .links_at(l.other)
                        .iter()
                        .any(|e| plain(tree.ty(e)) == "souls:body-of");
                let Some((_, [soul, node], replica::world_model::End::Second, _)) =
                    tree.link(l.link).filter(|_| gone)
                else {
                    continue;
                };
                let link = AboutLink {
                    body: soul,
                    node,
                    ty: tree.ty(l).as_str().to_owned(),
                    began: None,
                    in_hand: false,
                };
                if soul == l.other && link.current(&self.kinds, tree).is_some() {
                    out.push(link);
                }
            }
        }
        out
    }

    /// #9221: ends each link held about a thing ([`AboutLink`]) whose body went beyond its distance or is away, told
    /// which at the thing. One not made yet is kept while its body's form at the thing runs.
    fn end_about(&mut self, tree: &Tree, b: &Bodies, out: &mut Untied) {
        let (forms, away) = (&self.forms, &self.away_stood);
        self.about.retain_mut(|a| {
            let held = ends_at(tree, a.body, soul_of_body(tree, a.body)).find(|l| {
                l.other == a.node
                    && matches!(tree.link(l.link), Some((ty,[_,target],replica::world_model::End::Second,replica::world_model::Audience::Everyone))
                        if target == a.node && ty.as_str() == a.ty)
            });
            let Some(link) = held.map(|l| l.link) else {
                return forms.at_node(a.body) == Some(a.node);
            };
            let Some((within,membership))=a.current(&self.kinds,tree) else {return false};
            let now = b.pose(a.body);
            let near = |reach| crate::parts::placed_near(tree, now, a.body, a.node, reach);
            if a.began.is_none() {
                let thing = tree.handle(a.node).and_then(|h| tree.node(h));
                a.in_hand = thing.and_then(|n| n.parent()) == Some(a.body);
            }
            let stood = a.began.or(now);
            a.began = stood;
            let stands = stood.zip(now).is_some_and(|((from, was), (on, at))| {
                let gap = |x: i64, y: i64| i128::from(x - y).pow(2);
                from == on && gap(was.x, at.x) + gap(was.z, at.z) <= i128::from(STOOD).pow(2)
            });
            let beside = stands && !a.in_hand && near(within.saturating_add(LET_IN_BESIDE));
            let far = !(near(within) || beside);
            let why = if far {
                OUT_OF_REACH
            } else if away.contains(&a.body) {
                AWAY
            } else if membership
                .as_ref()
                .is_some_and(|m| m.ended(&self.kinds, tree, a.node, link, a.body))
            {
                "souls:membership-ended"
            } else {
                return true;
            };
            out.links.push((a.node, link));
            out.why.insert(link, why);
            let sets = a.leave_sets(&self.kinds, tree);
            if !sets.is_empty() {
                out.leaves.push(Leave {
                    node: a.node,
                    links: vec![a.ty.clone()],
                    sets,
                });
            }
            // Retain the declaration through the unlink commit, then forget
            // it when the link is gone. A failed write can be tried next tick.
            true
        });
    }

    /// #9221: whether `body` holds a link it keeps only while about the thing ([`AboutLink`]).
    pub fn held_about(&self, body: Id) -> bool {
        self.about.iter().any(|a| a.body == body)
    }

    /// #7943: the ties of members of a near role who stood off their seat before a restart ([`Tie::near`]): each body
    /// in no seat that holds a link to a thing whose entry names that link a role seated near the thing (a posture). Its seat is not
    /// known (none holds it), so it is kept while the body stays near, as before the restart, and ends beyond that.
    fn near_from_state(&mut self, tree: &Tree, b: &Bodies) {
        let seated: BTreeSet<Id> = b
            .slots
            .seated()
            .into_iter()
            .map(|(body, ..)| body)
            .collect();
        for body in b.runner.controller.ids().collect::<Vec<_>>() {
            if seated.contains(&body) || self.ties.contains_key(&body) {
                continue;
            }
            let soul = soul_of_body(tree, body);
            for l in ends_at(tree, body, soul) {
                let Some((ty, ..)) = tree.link(l.link) else {
                    continue;
                };
                let node = l.other;
                let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
                    continue;
                };
                let Some(entry) = entry_in(&self.kinds, tree, &n) else {
                    continue;
                };
                let Some(kind) = entry.get("kind").and_then(Json::str) else {
                    continue;
                };
                let Some((role, near)) = entry
                    .get("roles")
                    .and_then(Json::obj)
                    .unwrap_or(&[])
                    .iter()
                    .filter(|(role, _)| replica::audience::link_type(kind, role) == ty.as_str())
                    // Only a role whose place sits or lays its member (a seat near the thing): one that stays where
                    // it is (a band's player) never had a seat to leave, so no tie.
                    .filter(|(_, r)| {
                        r.get("places")
                            .and_then(|p| p.get("posture"))
                            .and_then(Json::str)
                            .is_some_and(|p| p != "stand")
                    })
                    .find_map(|(role, _)| {
                        Some((
                            role.clone(),
                            skills::form_runner::role_within(&entry, role)?,
                        ))
                    })
                else {
                    continue;
                };
                let sets = leave_sets(&entry, &[role.as_str()]);
                self.ties.entry(body).or_insert(Tie {
                    node,
                    on: node,
                    slot: 0,
                    links: vec![ty.as_str().to_owned()],
                    soul,
                    seated: true,
                    stand: false,
                    own: false,
                    sets,
                    near: Some(near),
                });
            }
        }
    }

    /// E14b: the links to end because their body left the seat or standing place its form put it in, by any act but a
    /// form of the tie's own thing (a walk, a rise, a form of another thing, an activity's place walk, a carry, a
    /// restart's eject), in the tick it leaves ([`Tie::settle`]): each `(node, link)`, for one world entry at the node,
    /// as the form's own unlink takes it down. A dancer who walks off the floor is no longer one of its dancers. A form
    /// of the tie's own thing is left to end first, so its own unlink (the lecture's `leave`) is never written twice,
    /// and a standing hold it walks off keeps its links (#5774: a pool player's `rack`). A tie whose body never
    /// reached its seat is dropped once no run holds the body.
    ///
    /// #6608: with them, each tie ended so whose thing's own leave by rising sets fields ([`Untied::leaves`]): written
    /// when none of its links is left at the thing.
    pub fn untie(&mut self, tree: &Tree, bodies: Option<&Bodies>, now: Micros) -> Untied {
        let Some(b) = bodies else {
            self.ties.clear();
            self.displaced.clear();
            self.about.clear();
            return Untied::default();
        };
        self.read_ties(tree, b);
        let mut out = Untied::default();
        self.end_about(tree, b, &mut out);
        let mut left: Vec<(Id, Id, Id)> = Vec::new();
        let forms = &self.forms;
        let away = &mut self.away_stood;
        let mut end = |body: Id, t: &Tie| {
            let mut ended = false;
            for l in ends_at(tree, body, t.soul) {
                if l.other == t.node
                    && let Some((ty, ..)) = tree.link(l.link)
                    && t.links.iter().any(|n| n == ty.as_str())
                {
                    out.links.push((t.node, l.link));
                    ended = true;
                }
            }
            if ended {
                left.push((body, t.node, t.soul));
            }
            if ended && !t.sets.is_empty() {
                out.leaves.push(Leave {
                    node: t.node,
                    links: t.links.clone(),
                    sets: t.sets.clone(),
                });
            }
        };
        let mut gone_far: Vec<(Id, Id)> = Vec::new();
        self.ties.retain(|body, t| {
            let stood_away = away.contains(body);
            let Some(links) = t.settle(*body, b, forms.at_node(*body), stood_away, |t| {
                near(tree, b.pose(*body), *body, t)
            }) else {
                return true;
            };
            away.remove(body);
            if links {
                // #7943: a near member not stood up as away left by going beyond its reach: told why
                if t.near.is_some() && !stood_away {
                    gone_far.push((*body, t.node));
                }
                end(*body, t);
            }
            false
        });
        self.displaced.retain_mut(|(body, t)| {
            let Some(links) = t.settle(*body, b, forms.at_node(*body), false, |_| false) else {
                return true;
            };
            if links {
                end(*body, t);
            }
            false
        });
        for (body, node) in gone_far {
            let soul = soul_of_body(tree, body);
            out.why.extend(
                ends_at(tree, body, soul)
                    .filter(|l| l.other == node)
                    .map(|l| l.link)
                    .filter(|l| out.links.contains(&(node, *l)))
                    .map(|l| (l, OUT_OF_REACH)),
            );
        }
        // #8297: a thing whose own leave does more than take links down is left as that leave leaves it, each leaver
        // after the ones before it.
        if !left.is_empty() {
            let in_use = self.forms.in_use();
            for (body, node, soul) in left {
                self.leave_as_its_own(tree, node, soul, body, &in_use, &mut out.written, now);
            }
            // One its leave takes down that the tie did not name ends with the rest should the entries be refused.
            out.links.extend(ends_taken(tree, &out.written));
        }
        out.links.sort();
        out.links.dedup();
        out
    }

    /// #8297: leaves `node` as its own leave would for `soul` (its body `body`), by the links it holds there, when that
    /// leave does more than take links down ([`more_than_unlinks`]): the world's entries are put on the end of `written`,
    /// each seeing those before it ([`sim::forms::leave_links`]). Nothing is written when the thing has no such leave.
    #[allow(clippy::too_many_arguments)]
    fn leave_as_its_own(
        &mut self,
        tree: &Tree,
        node: Id,
        soul: Id,
        body: Id,
        in_use: &[Id],
        written: &mut Vec<Effect>,
        now: Micros,
    ) {
        let Some(effects) = self.own_leave(tree, node, soul, body) else {
            return;
        };
        let left = sim::forms::leave_links(
            tree,
            node,
            soul,
            body,
            &effects,
            self.forms.amounts(),
            in_use,
            written,
            &mut self.mint,
            now,
            None,
        );
        if let Some(r) = &left.unpassed {
            eprintln!(
                "worldd: {} left {}: link taken down, not passed on: {r}",
                replica::world_model::show(soul),
                replica::world_model::show(node)
            );
        }
    }

    /// The effects of `node`'s own leave for the links `soul` or its body `body` holds there ([`more_than_unlinks`]).
    fn own_leave(
        &self,
        tree: &Tree,
        node: Id,
        soul: Id,
        body: Id,
    ) -> Option<Vec<skills::form_runner::Effect>> {
        let n = tree.handle(node).and_then(|h| tree.node(h))?;
        let entry = entry_in(&self.kinds, tree, &n)?;
        let kind = entry.get("kind").and_then(Json::str)?;
        let held: Vec<String> = tree
            .links_at(soul)
            .iter()
            .chain(tree.links_at(body).iter())
            .filter(|l| l.other == node)
            .map(|l| tree.ty(l).as_str().to_owned())
            .collect();
        more_than_unlinks(&entry, kind, &held)
    }

    /// #8297: the world's entries that leave each thing `soul` (its body `body`) is linked to as the thing's own leave
    /// would, when that leave does more than take links down ([`Acts::leave_as_its_own`]), for a Soul retired at `now`:
    /// its turn passed on and the hand a table gave it taken back, never set down with what else it held.
    pub fn retire_leaves(&mut self, tree: &Tree, soul: Id, body: Id, now: Micros) -> Vec<Effect> {
        let in_use = self.forms.in_use();
        let mut out = Vec::new();
        for node in linked_things(tree, soul, body) {
            self.leave_as_its_own(tree, node, soul, body, &in_use, &mut out, now);
        }
        // A link held only about a thing goes with its Soul, and the thing is left as its own leave leaves it. One tied
        // to an activity too is taken down with the body, and one the thing's own leave took down above is done.
        let mut gone = unlinked(&out);
        for l in ends_at(tree, body, soul) {
            let Some((ty, ..)) = tree.link(l.link) else {
                continue;
            };
            let about = AboutLink {
                body,
                node: l.other,
                ty: ty.as_str().to_owned(),
                began: None,
                in_hand: false,
            };
            if !matches!(about.current(&self.kinds, tree), Some((_, None))) || !gone.insert(l.link)
            {
                continue;
            }
            let unlink = replica::effects::Change::Unlink { link: l.link };
            let everyone = replica::world_model::Audience::Everyone;
            out.push(by_world(about.node, everyone, vec![unlink], now));
            let left = Leave {
                node: about.node,
                sets: about.leave_sets(&self.kinds, tree),
                links: vec![about.ty],
            };
            if !left.sets.is_empty() {
                out.extend(left.written(tree, &gone, now));
            }
        }
        out
    }

    /// #7943: whether `body` holds a near role's place off its seat (it stood to use a thing there): its tie kept while
    /// it stays near, not in the seat it was put in. The world takes it out when its Soul is away too long, as it
    /// stands up one still seated ([`Acts::still_seated`]).
    pub fn held_near(&self, tree: &Tree, bodies: Option<&Bodies>, body: Id) -> bool {
        let (Some(t), Some(b)) = (self.ties.get(&body), bodies) else {
            return false;
        };
        t.near.is_some()
            && t.seated
            && !b.slots.holders_in(t.on, t.slot).contains(&body)
            && near(tree, b.pose(body), body, t)
    }

    /// Whether `body`'s Soul has a form act running or waiting to run (`Forms::running`). A run in a repeated move (a
    /// dance held until the Soul's next act) is not: joining an activity is that next act, so its place walk ends it.
    pub fn acting(&self, body: Id) -> bool {
        self.forms.running(body) && !self.forms.in_repeat(body)
    }

    /// Whether `body` sits in the seat of another thing its form took, still linked by it (E14b): an act stopped
    /// after its seat was taken is answered so ([`STILL_SEATED`]).
    pub fn still_seated(&self, tree: &Tree, bodies: Option<&Bodies>, body: Id) -> bool {
        let (Some(t), Some(b)) = (self.ties.get(&body), bodies) else {
            return false;
        };
        b.slots.holders_in(t.on, t.slot).contains(&body)
            && ends_at(tree, body, t.soul).any(|l| {
                l.other == t.node
                    && tree
                        .link(l.link)
                        .is_some_and(|(ty, ..)| t.links.iter().any(|n| n == ty.as_str()))
            })
    }

    /// #5774: the world is lifting `body` out of its hold because its Soul is away ([`crate::bodies::Bodies::stand_away`]):
    /// when it leaves, a standing hold's links end too ([`Acts::untie`]). A form the body starts next clears it.
    pub fn stood_away(&mut self, body: Id) {
        self.away_stood.insert(body);
    }

    /// #5774: `body`'s Soul acted again: the world is no longer standing it up for being away. A hold it leaves later
    /// ends its links as any present body's does ([`Acts::untie`]): by its own rise, yes; by a form of the hold's own
    /// thing, no.
    pub fn acted(&mut self, body: Id) {
        self.away_stood.remove(&body);
    }

    /// #6485: the world's entries that take `soul` (its body `body`), away since `since`, out of each thing whose own
    /// leave does more than take links down ([`more_than_unlinks`]): it passes a link on (a turn) or takes back what the
    /// thing gave (#8297). It is written as the world, in order ([`sim::forms::leave_links`]): the turn it held goes to
    /// the next member, or, when it was the last, is only taken down. A membership change only: the body is not moved and the form is not run for it. The first entry at each
    /// thing carries `souls:member-gone` (1 the thing, 2 the body, 3 the Soul, 4 since when it has been away, 5 `1` when a
    /// link it passed on found nobody left to take it: the round is over; 6, #7028, the refusal's name when a link could
    /// not be passed on and was only taken down, the round over), so the rest are told why. 2 and 3 are `souls:somebody`
    /// for a body not everyone there may see (#9552, [`crate::engine::told_of`]). A member away
    /// holds up no round: without this a turn whose holder's agent dropped would wait for it.
    pub fn away_leaves(
        &mut self,
        tree: &Tree,
        soul: Id,
        body: Id,
        since: Micros,
        now: Micros,
    ) -> Vec<Effect> {
        use replica::effects::{Event, Rest};
        use replica::encode::Value;
        let nodes = linked_things(tree, soul, body);
        // #7028: its write refused [`AWAY_TRIES`] times since it went away, nothing is passed on: its links are only
        // taken down, so a turn never stays with it while the world is awake.
        let no_pass = self
            .away_refused
            .get(&soul)
            .filter(|&&(at, n)| at == since && n >= AWAY_TRIES)
            .map(|&(_, n)| Refusal {
                name: "away-leave-unwritten",
                detail: format!("the world's write of this leave was refused {n} times"),
            });
        if nodes.is_empty() {
            return Vec::new();
        }
        let closed = crate::assembly::closed_kinds(&self.kinds);
        let in_use = self.forms.in_use();
        let mut out = Vec::new();
        for node in nodes {
            let Some(effects) = self.own_leave(tree, node, soul, body) else {
                continue;
            };
            let first = out.len();
            let sim::forms::LeftLinks { ended, unpassed } = sim::forms::leave_links(
                tree,
                node,
                soul,
                body,
                &effects,
                self.forms.amounts(),
                &in_use,
                &mut out,
                &mut self.mint,
                now,
                no_pass.clone(),
            );
            // #9552: one that not everyone there may see is somebody, by the rule of a crew's own word.
            let named = crate::engine::told_of(tree, &closed, node, false, body);
            let who = |id: Id| match named {
                true => id.to_value(),
                false => Value::Text(Name::new("souls:somebody").expect("a name")),
            };
            let mut fields = BTreeMap::from([
                (1, node.to_value()),
                (2, who(body)),
                (3, who(soul)),
                (4, Value::Uint(u64::try_from(since).unwrap_or(0))),
                (5, Value::Uint(u64::from(ended))),
            ]);
            // #7028: a link it held that could not be passed on was only taken down (the round over); the world says
            // why, by the refusal's name.
            if let Some(r) = &unpassed {
                eprintln!(
                    "worldd: away {} at {}: link taken down, not passed on: {r}",
                    replica::world_model::show(soul),
                    replica::world_model::show(node)
                );
                if let Some(why) = Name::new(r.name) {
                    fields.insert(6, Value::Text(why));
                }
            }
            if let Some(e) = out.get_mut(first) {
                let changes = match &e.body {
                    Body::Changes(c) => (0..c.len() as u64).collect(),
                    _ => Vec::new(),
                };
                e.events = Some(vec![Event {
                    name: Name::new(replica::activity::MEMBER_GONE).expect("a name"),
                    fields,
                    changes,
                    rest: Rest::new(),
                }]);
            }
        }
        out
    }

    /// #7028: the world's write of `soul`'s leave ([`Acts::away_leaves`]), away since `since`, answered at `now`: written,
    /// its refusals are forgotten; refused, the refusal is named, counted, and the Soul is asked again shortly
    /// ([`crate::away::Away::again`]), the next ask reading the tree as it is then. Once refused [`AWAY_TRIES`] times,
    /// the next ask passes nothing on and only takes its links down (`away-leave-unwritten`).
    pub fn away_leave_answered(
        &mut self,
        away: &mut crate::away::Away,
        soul: Id,
        since: Micros,
        now: Micros,
        written: R<()>,
    ) {
        let Err(r) = written else {
            self.away_refused.remove(&soul);
            return;
        };
        let tries = match self.away_refused.get(&soul) {
            Some(&(at, n)) if at == since => n + 1,
            _ => 1,
        };
        self.away_refused.insert(soul, (since, tries));
        eprintln!(
            "worldd: away-leave-unwritten: {} refused {tries} of {AWAY_TRIES} times, asked again: {r}",
            replica::world_model::show(soul)
        );
        away.again(soul, now);
    }

    /// #5759, #5774: whether `body`'s form holds it where it stands up when its Soul is away: a seat of another thing (a
    /// lecture's listener on the hall's bench), or a standing slot it was handed into (a speaker at its lectern, a
    /// dealer at the deck), never a seat or bed of the form's own thing (a sleeper in its tent), but one that others
    /// need free ([`Acts::seat_others_need`]).
    pub fn stands_when_away(&self, tree: &Tree, body: Id) -> bool {
        self.ties
            .get(&body)
            .is_some_and(|t| t.on != t.node || t.stand || self.seat_others_need(tree, t))
    }

    /// #12211: whether tie `t` holds a role its thing cannot go on without (`need: required`) and anybody may take
    /// (`open`): a player at a table for two. Whoever else would play there waits for that very seat. Never on a thing
    /// that carries who sits in it (`ride`, `vehicle`): nobody is put off a boat because their client has gone.
    fn seat_others_need(&self, tree: &Tree, t: &Tie) -> bool {
        let Some(n) = tree.handle(t.node).and_then(|h| tree.node(h)) else {
            return false;
        };
        let Some(entry) = entry_in(&self.kinds, tree, &n) else {
            return false;
        };
        if entry.get("ride").is_some() || entry.get("vehicle").is_some() {
            return false;
        }
        let Some(kind) = entry.get("kind").and_then(Json::str) else {
            return false;
        };
        let roles = entry.get("roles").and_then(Json::obj).unwrap_or(&[]);
        roles.iter().any(|(role, r)| {
            r.get("need").and_then(Json::str) == Some("required")
                && r.get("open") == Some(&Json::Bool(true))
                && t.links.contains(&replica::audience::link_type(kind, role))
        })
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

    /// Starts the act's first candidate that starts (`(node, form)` in rank order) for intent `intent` on `body`, or
    /// the first refusal. A resend of an intent whose run is going joins it; one whose effects are logged gets them.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        body: Id,
        candidates: &[(Id, String)],
        args: &Args,
        intent: Intent,
        tick: u64,
        now: Micros,
    ) -> Result<Asked, Told> {
        let mut bodies = bodies;
        let mut first = None;
        // #9480: the step the first refusal states, when it is one of the rules' or a wait for a ride, or the place it
        // says to walk to.
        let mut next = None;
        let mut said = None;
        let mut place = None;
        // #9990: the candidate refused first, and the arguments it had by then.
        let mut asked = None;
        let mut bound = skills::form_runner::Args::new();
        // #7417: the Soul a tie's links from the Soul end at (the body itself without joins), as the forms link it.
        let soul = match intent.actor {
            Actor::Soul(s) => s,
            _ => body,
        };
        let by_soul = matches!(intent.actor, Actor::Soul(_));
        let claims = bodies.as_deref().map(|b| &b.runner.controller);
        let asks = sim::forms::amounts::Asks {
            hands: claims
                .and_then(|c| c.claims(body))
                .map_or(0, |c| sim::slots::hands::hands(c.family()).len()),
            soul,
        };
        // Outside a held batch, the places are read afresh for this start, at its first `here` selector.
        let near = self.here.clone().unwrap_or_default();
        for (node, form) in candidates {
            if first.is_none() {
                asked = Some((node, form));
            }
            let found = tree
                .handle(*node)
                .and_then(|h| tree.node(h))
                .map(|n| (entry_of(&n).to_owned(), entry_in(&self.kinds, tree, &n)));
            // A thing already gone is refused by name here, never handed to the runner (F4's known gap): what is
            // missing and the way on (#8531), not its id alone.
            let Some((kind, entry)) = found else {
                first.get_or_insert(refusal("thing-missing", gone_words(*node)));
                continue;
            };
            // #8878: a thing the Soul may not see, or gone in this tick, is answered as one not in the world, before
            // anything is judged or walked: so near or far, with a way or none, held or not, one answer, and no walk
            // shows where it is.
            let lost = |id: Id| {
                let world = (tree, &self.forms.out[..]);
                by_soul && self.closed.sight(world, id, soul_of(tree, body)) != InView::Shown
            };
            if lost(*node) {
                first.get_or_insert(refusal("thing-missing", gone_words(*node)));
                continue;
            }
            let Some(entry) = entry else {
                first.get_or_insert(refusal("no_such_kind", kind));
                continue;
            };
            let entry: &Json = &entry;
            // #11180: an act with a word this version doesn't know is refused before anybody walks to it.
            if let Some(word) = newer::of_act(entry, form) {
                first.get_or_insert(refusal(newer::REFUSED, newer::says(form, word)));
                continue;
            }
            // #12050: nor is one offered that needs a place the thing does not have.
            if bodies
                .as_deref()
                .is_some_and(|b| lacks_its_place(tree, &self.kinds, &b.slots, (*node, entry), form))
            {
                let shown = replica::world_model::show(*node);
                first.get_or_insert(refusal(
                    "form-not-offered",
                    format!(
                        "{shown} offers no {form}: it has no place of its own for that; next: choose a thing that has \
                         one, then ask again"
                    ),
                ));
                continue;
            }
            // What an act of a body's own kind writes on that body (its posture) is its own Soul's to say: refused by
            // name before anything starts. One that writes nothing there (a wave) is done as before.
            if *node != body && writes_on_a_body(tree, *node, entry, form) {
                first.get_or_insert(refusal(
                    "not-permitted",
                    "who may: the Soul whose body it is; next: do it at your own body, or ask that Soul",
                ));
                continue;
            }
            // A whole number the form takes as a `count`, an `int` or a `duration` is that value (#3703, #3713); any
            // other is a slot of the node by number (C12).
            let (counts, slots) = numbers(entry, form, &args.slots);
            let mut all = match skills::form_runner::args_in(entry, &args.things, &slots) {
                Ok(all) => all,
                Err(e) => {
                    first.get_or_insert(e);
                    continue;
                }
            };
            by_own_name(entry, form, *node, &mut all);
            // #8878: so is a thing the caller names; a place it names on such a thing is answered as a place of a thing
            // not in the world is (#8745): no such slot.
            let named_hidden = all.iter().find_map(|(key, a)| match a {
                skills::form_runner::Arg::Node(t) if lost(*t) => {
                    Some(refusal("thing-missing", gone_words(*t)))
                }
                skills::form_runner::Arg::Slot(on, s) if lost(*on) => {
                    Some(refusal("slot-unknown", format!("{key}: slot {s}")))
                }
                _ => None,
            });
            // What the asker names, its thing among them: asked again as a walk ends and as the effects land.
            let named: BTreeSet<Id> = match by_soul {
                true => (all.values())
                    .filter_map(|a| match a {
                        skills::form_runner::Arg::Node(t)
                        | skills::form_runner::Arg::Slot(t, _) => Some(*t),
                        _ => None,
                    })
                    .chain([*node])
                    .collect(),
                false => BTreeSet::new(),
            };
            if let Some(r) = named_hidden {
                first.get_or_insert(r);
                continue;
            }
            // #8878, from #8882: a body that sits or lies in a place of a thing inside a closed container would name
            // that thing to everybody by its pose. Refused before anything starts, also to a Soul that sees in.
            if by_soul
                && let Some(r) = into_out_of_sight(tree, &self.closed, entry, form, *node, &all)
                    .and_then(|on| out_of_sight(tree, &self.closed, on))
            {
                first.get_or_insert(r);
                continue;
            }
            let mut ambiguous = None;
            for (key, value) in counts.iter().chain(&args.values) {
                if all.insert(key.clone(), value.clone()).is_some() {
                    ambiguous = Some(key.clone());
                    break;
                }
            }
            if let Some(key) = ambiguous {
                first.get_or_insert(refusal("arg-ambiguous", key));
                continue;
            }
            // #10154: an argument left out that states its value has it, for the needs, the steps and the effects alike.
            skills::form_runner::fill_stated(entry, form, body, &mut all);
            // A body's slot the caller left out, which the form selects from the thing's free slots, is the free one
            // whose stand point is nearest the body (C19's pick); a thing with none free is refused by name (#3802).
            // One the caller named that another body holds is refused `place-taken`, also before any walk. A seat
            // of another thing (E14b): one named that another body holds is refused `place-taken` too, and one left
            // out that the form selects `in` its `parent` or `here` is the free seat of the thing its selector ranks
            // ([`other_seat`]).
            let (mut picked, mut none_free, mut taken, mut other) = (false, None, None, None);
            // #9767: the seat of another thing taken of several equally near.
            let mut evenly = None;
            if let (Some(b), Some(f)) = (
                bodies.as_deref(),
                entry.get("forms").and_then(|f| f.get(form)),
            ) {
                let own = b.slots.place(*node).is_some();
                let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if let Some(skills::form_runner::Arg::Slot(on, s)) = all.get(key) {
                        // Refused by the names the form runner's commit gives (`Forms::other_slots`, E14), here
                        // before the needs read the slot: a body, a thing private to another, an undeclared slot.
                        if let Some(e) = other_refused(
                            tree,
                            Entries::of(&self.kinds, &self.closed),
                            b,
                            body,
                            key,
                            *on,
                            *s,
                        ) {
                            other = Some(e);
                        } else if let Some(e) =
                            not_its_own(tree, &self.kinds, (key, take), *node, (*on, *s))
                        {
                            other = Some(e);
                        } else if let Some(e) = put_there(f, key, *node, &all).and_then(|t| {
                            named_refused(
                                tree,
                                &self.kinds,
                                self.forms.rules(),
                                asks,
                                key,
                                t,
                                *on,
                                *s,
                            )
                        }) {
                            other = Some(e);
                        } else if let Some(e) = b
                            .slots
                            .ground_refused(body, *on, Some(*s))
                            .filter(|_| b.slots.holder_in(*on, *s) != Some(body))
                        {
                            other = Some(e);
                        } else if b.slots.holder_in(*on, *s).is_some_and(|h| h != body) {
                            taken =
                                Some(slot_name(tree, &self.kinds, *on, *s).unwrap_or(key.clone()));
                        } else if b.slots.holder_in(*on, *s) == Some(body)
                            && let Some(Err(e)) =
                                own_seat(tree, &self.kinds, b, (entry, f, key), (*node, body), now)
                        {
                            // #11308: its own seat, named, is judged as the one it is given is.
                            other = Some(e);
                        }
                        continue;
                    }
                    if !selects_body_slot(f, key) {
                        continue;
                    }
                    if !all.contains_key(key)
                        && let Some(chosen) = take.get("select").and_then(|select| {
                            let taken = |t: Id, s: u64| self.seat_reserved(b, t, s, body, now);
                            other_seat(
                                tree,
                                &self.kinds,
                                &near,
                                b,
                                (entry, f, select),
                                *node,
                                body,
                                key,
                                &taken,
                                now,
                            )
                        })
                    {
                        match chosen {
                            Ok((on, s, even)) => {
                                all.insert(key.clone(), skills::form_runner::Arg::Slot(on, s));
                                picked = true;
                                evenly = even.then_some((on, s));
                            }
                            Err(e) => other = Some(e),
                        }
                        continue;
                    }
                    if !own {
                        continue;
                    }
                    if let Some(skills::form_runner::Arg::Name(n)) = all.get(key) {
                        let slot = names.iter().position(|(m, _)| m == n).map(|i| i as u64 + 1);
                        // Taken when every place of it is held, by others (a tent's two sleepers, E16); refused for its
                        // ground when nobody could stand at it to take it (#8794).
                        if let Some(e) = slot
                            .filter(|s| !b.slots.holders_in(*node, *s).contains(&body))
                            .and_then(|s| b.slots.ground_refused(body, *node, Some(s)))
                        {
                            other = Some(e);
                        } else if slot.is_some_and(|s| {
                            b.slots.all_held(*node, s)
                                && !b.slots.holders_in(*node, s).contains(&body)
                        }) {
                            taken = Some(n.clone());
                        }
                        continue;
                    }
                    if all.contains_key(key) {
                        continue;
                    }
                    // A seat another Soul's run is on its way to is not free (#4575): two Souls asking for a seat at
                    // one moment are given different seats. Nor is one whose cabin is away from its own stop now (N14):
                    // a big wheel is boarded at a gondola that waits at the platform.
                    // Only the argument's own choices, when it lists them (a role's own places, #7036).
                    let forms = &self.forms;
                    let unlisted = |s: u64| !a_choice(take, names, s);
                    // A body seated or lying in one of this thing's slots the argument may choose is given that
                    // slot: it is where it is (a sleep asked by a Soul lying in the bed, #7193), never moved to
                    // another. One standing in a place keeps the pick as before (a step from spot to spot), and so
                    // does one held in another posture than the form's (a sit asked lying there, #7272): it is never
                    // answered done in the posture it did not ask for.
                    let stance = b.slots.stance(body);
                    let held = b
                        .slots
                        .held_place(body)
                        .filter(|p| p.thing == *node && !unlisted(p.place.slot))
                        .filter(|p| match (seats_once(f), stance) {
                            (Some(step), Some(sim::controller::Stance::Lie)) => {
                                lays(step, names, p.place.slot)
                            }
                            (Some(step), Some(sim::controller::Stance::Sit)) => {
                                !lays(step, names, p.place.slot)
                            }
                            _ => false,
                        })
                        .map(|p| p.place.slot);
                    // #11813: of places that come to the platform one after another, the one that is there when it is.
                    let soonest = || {
                        let taken = |s| forms.seat_taken(&b.slots, *node, s, body) || unlisted(s);
                        let pace = b.paces().walk();
                        (b.slots).free_soonest(&b.runner.controller, body, *node, pace, now, &taken)
                    };
                    let stands = b.stands_by(body, *node);
                    let free = held.or_else(soonest).or_else(|| {
                        b.slots
                            .free_unless(&b.runner.controller, body, *node, &|s| {
                                forms.seat_taken(&b.slots, *node, s, body)
                                    || !b.slots.at_stop(*node, s, stands, now)
                                    || unlisted(s)
                            })
                    });
                    match free.and_then(|s| names.get(usize::try_from(s).ok()?.checked_sub(1)?)) {
                        Some((n, _)) => {
                            all.insert(key.clone(), skills::form_runner::Arg::Name(n.clone()));
                            picked = true;
                        }
                        None => none_free = Some(key.clone()),
                    }
                }
            }
            if let Some(name) = taken {
                first.get_or_insert(refusal("place-taken", name));
                continue;
            }
            if let Some(key) = none_free {
                // N14: none free only because every free slot's cabin is away: say so, and when the next with a free place is
                // back.
                let away = bodies.as_deref().and_then(|b| {
                    let taken = |s| self.forms.seat_taken(&b.slots, *node, s, body);
                    let free = b
                        .slots
                        .free_unless(&b.runner.controller, body, *node, &taken);
                    free.and_then(|_| {
                        let stands = b.stands_by(body, *node);
                        b.slots
                            .boardable_seat_unless(*node, stands, now, Some(body), &taken)
                            .err()
                    })
                });
                // #8794: or because nobody can stand at those nobody holds.
                let why = away.or_else(|| {
                    let r = bodies.as_deref()?.slots.ground_refused(body, *node, None);
                    r.map(Told::from)
                });
                // #10926: or because the one left is a place nobody is given unasked.
                let why = why.or_else(|| {
                    let r = bodies.as_deref()?.slots.only_by_name(*node);
                    r.map(Told::from)
                });
                let e = why.unwrap_or_else(|| none_free_refusal(&key).into());
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            if let Some(e) = other.take() {
                first.get_or_insert(e);
                continue;
            }
            // A thing the caller left out, which the form describes by a selector, is bound by it now (#3914); a
            // selector that finds nothing is refused by name, before any walk.
            let mut none_selected = None;
            let mut selected: Vec<(String, Id)> = Vec::new();
            // The body's place in the zone's frame now ([`body_where`]): a rider where its seat's run has it (#8971).
            let pose = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.body(body))
                .map(|b| b.pose);
            let body_at = body_where(tree, &self.kinds, body, pose.as_ref(), now);
            // The act's node where it is now ([`node_where`]): a target in a seat that runs where its run has it (#8990).
            let node_at = node_where(tree, &self.kinds, *node, now);
            // Where it stands now, when it is in no slot: one in a slot rises first (#8799).
            let here = body_at.filter(|_| {
                bodies
                    .as_deref()
                    .and_then(|b| b.runner.controller.body(body))
                    .is_some_and(|b| b.pose.frame.slot.is_none())
            });
            // How much further than a standard body it reaches (#6521), as the run's own hand contact counts it.
            let more = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.build(body))
                .map_or(0, |b| b.size.reach_more_mm() * 1000);
            let build = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.build(body))
                .unwrap_or(sim::slots::STANDARD_BUILD);
            if let Some(f) = entry.get("forms").and_then(|f| f.get(form)) {
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if all.contains_key(key)
                        || take.get("type").and_then(Json::str) != Some("thing")
                    {
                        continue;
                    }
                    let Some(select) = take.get("select") else {
                        continue;
                    };
                    let at = (body_at, node_at);
                    let entries = Entries::of(&self.kinds, &self.closed);
                    let world = (tree, entries, &self.forms.out[..]);
                    let arg = (f, key.as_str(), select);
                    match thing_to_use(world, &near, arg, (*node, body), at, now, true) {
                        Ok(Some(t)) => {
                            all.insert(key.clone(), skills::form_runner::Arg::Node(t));
                            selected.push((key.clone(), t));
                            picked = true;
                        }
                        Ok(None) => {
                            none_selected = Some((key.clone(), select, None));
                            break;
                        }
                        Err(()) => {}
                    }
                }
            }
            // A thing's place on another thing the caller left out (#8745), after the things: a missing thing is told
            // before its place. None free is told as nothing selected is.
            // A put of a thing the body does not carry walks to the place's stand point, from where its reach was measured:
            // the argument, the thing it is on, the stand point's name and its point from that thing (#8799).
            let mut to_stand: Option<(String, Id, Name, Vec3)> = None;
            // Whether the walk before the put ends on its point, the thing being perhaps out of reach from a walk's usual end
            // (#8799); and that point, µm in the zone's frame, for a place of the act's own thing.
            let mut on_spot = false;
            let mut own_end: Option<Vec3> = None;
            // A place the put may be made into from beside its thing: the argument, the thing, the stand point's name, and
            // what must be in reach there. The spot is looked for once nothing else refuses the act (#8799).
            let mut to_spot: Option<(String, Id, Name, Vec<Id>)> = None;
            if none_selected.is_none()
                && let Some(f) = entry.get("forms").and_then(|f| f.get(form))
            {
                let is_body = |id: Id| {
                    bodies
                        .as_deref()
                        .is_some_and(|b| b.runner.controller.body(id).is_some())
                };
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if all.contains_key(key)
                        || !selects_other_slot(take)
                        || selects_body_slot(f, key)
                    {
                        continue;
                    }
                    let thing = put_there(f, key, *node, &all);
                    let pick = |refuses: &dyn Fn(Id, u64) -> Option<Shut>| {
                        other_place(
                            tree,
                            Entries::of(&self.kinds, &self.closed),
                            &near,
                            take,
                            *node,
                            body,
                            (body_at, node_at),
                            &is_body,
                            refuses,
                            key,
                            now,
                        )
                    };
                    let around = thing.and_then(|t| Around::thing(tree, self.forms.rules(), t));
                    let refuses = |on: Id, s: u64| refused_there(around.as_ref(), asks, on, s);
                    let needs = if walks_to(f, key) {
                        put_needs(tree, &self.closed, f, key, (*node, None), body, &all)
                    } else {
                        Vec::new()
                    };
                    let stand = |on: Id, s: u64| {
                        let n = tree.node(tree.handle(on)?)?;
                        let e = entry_in(&self.kinds, tree, &n)?;
                        let (_, name, p) = stand_of(&e, s)?;
                        Some((Name::new(name)?, p))
                    };
                    let reached = |on: Id, s: u64| {
                        stand(on, s)
                            .and_then(|(_, p)| carried_mm(tree, on, p, now))
                            .map_or(Ok(None), |from| {
                                put_from(tree, &self.kinds, &needs, (from, from), (here, now), more)
                            })
                    };
                    // The first place the put is sure from (#8799), its stand point walked to; with none, the first the put
                    // may reach from some spot beside: the walk goes to such a spot where one is found, else as any walk
                    // to the thing does, and the put judges it; with none, the first there is, to say how far it is.
                    // Whether there is one of the second is noted as the first is looked for, so the places are looked through
                    // at most twice.
                    let by = |on: Id| may_reach_beside(tree, &self.kinds, &needs, on, (more, now));
                    let some_beside = std::cell::Cell::new(false);
                    let mut found = if needs.is_empty() {
                        pick(&refuses)
                    } else {
                        pick(&|on, s| {
                            if let Some(no) = refuses(on, s) {
                                return Some(no);
                            }
                            let no = reached(on, s).is_err();
                            if no && !some_beside.get() {
                                some_beside.set(by(on));
                            }
                            no.then_some(Shut::Unfit)
                        })
                    };
                    let mut beside = needs.is_empty();
                    if !beside && matches!(found, Ok(Err(_))) {
                        let looked = some_beside.get();
                        found = pick(&|on, s| {
                            refuses(on, s).or_else(|| (looked && !by(on)).then_some(Shut::Unfit))
                        });
                        beside = looked && matches!(found, Ok(Ok(_)));
                    }
                    // #9075: a place on a thing riding one under way now is refused as away before it is measured, as
                    // a place of the act's own thing is below; not for a body riding it.
                    let away = match &found {
                        Ok(Ok((on, _))) => {
                            under_way(tree, bodies.as_deref().map(|b| &b.slots), *on, now).filter(
                                |c| {
                                    let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
                                    !std::iter::successors(Some(body), up).any(|id| id == *c)
                                },
                            )
                        }
                        _ => None,
                    };
                    if let Some(carrier) = away {
                        let from = body_measured(tree, body, body_at);
                        let e = under_way_refusal(bodies.as_deref(), carrier, now, from);
                        if first.is_none() {
                            next = e.next;
                        }
                        other = Some(e.refusal);
                        break;
                    }
                    match found {
                        Ok(Ok((on, s))) => {
                            let end = match reached(on, s) {
                                _ if beside => None,
                                Ok(end) => end,
                                Err((t, measured)) => {
                                    other = Some(refusal(
                                        "out-of-reach",
                                        place_too_far(key, t, on, measured),
                                    ));
                                    break;
                                }
                            };
                            if let Some((name, [x, y, z])) =
                                stand(on, s).filter(|_| !needs.is_empty())
                            {
                                if beside {
                                    to_spot = Some((key.clone(), on, name, needs.clone()));
                                } else {
                                    let turn = tree
                                        .handle(on)
                                        .and_then(|h| tree.node(h)?.place())
                                        .map_or(replica::pose::Quat::IDENTITY, |p| p.orientation);
                                    let at = match end {
                                        Some(end) => into_frame(tree, on, end, now),
                                        None => Some(Vec3::new(x * 1000, y * 1000, z * 1000)),
                                    }
                                    .and_then(|p| turn.rotate(p).ok());
                                    on_spot = at.is_some() && end.is_some();
                                    to_stand = at.map(|at| (key.clone(), on, name, at));
                                }
                            }
                            all.insert(key.clone(), skills::form_runner::Arg::Slot(on, s));
                            picked = true;
                        }
                        Ok(Err(no)) => {
                            let unfit = thing.filter(|_| no.unfit).map(|t| (t, no.taken));
                            none_selected = take.get("select").map(|s| (key.clone(), s, unfit));
                            break;
                        }
                        Err(e) => {
                            other = Some(e);
                            break;
                        }
                    }
                }
            }
            if let Some(e) = other {
                first.get_or_insert(e);
                continue;
            }
            // #11936: a steer that names no place is told where it can go, whether or not something is near.
            if let Some((key, ..)) = &none_selected
                && steers_to(entry, form) == Some(key.as_str())
                && sim::forms::may(tree, &BTreeMap::new(), &|_| None, body, *node, entry, form)
                    .is_ok()
                && let Some(told) = self.steer_where(tree, body, (*node, entry), (form, key), now)
            {
                if first.is_none() {
                    next = told.next;
                }
                first.get_or_insert(told.refusal);
                continue;
            }
            // The same on level ground, where the engine searches the ways: its refusal is this act's.
            if let Some((key, ..)) = &none_selected
                && steers_to(entry, form) == Some(key.as_str())
                && sim::forms::may(tree, &BTreeMap::new(), &|_| None, body, *node, entry, form)
                    .is_ok()
                && crate::engine::driven::drives(entry)
            {
                let said = (form.to_owned(), key.clone());
                self.steers
                    .insert(intent.id, (*node, BTreeMap::new(), Some(said)));
                return Ok(Asked::Applied(sim::forms::Receipt {
                    intent: intent.id,
                    entries: Vec::new(),
                }));
            }
            // Nothing selected is told only to one who may do the form and stands within its reach, so a far act
            // is never a way to learn what a hiding place holds; what the body itself holds hides nothing (#8185).
            // Either says what the selector looked for, where, and the next step ([`sought`]).
            if let Some((key, select, unfit)) = none_selected {
                let none = BTreeMap::<Id, BTreeSet<Id>>::new();
                let own = select.get("in").and_then(Json::str) == Some("held");
                let named: Result<(), (Refusal, _)> =
                    sim::forms::may(tree, &none, &|_| None, body, *node, entry, form)
                        .map_err(|e| (e, None))
                        .and_then(|()| {
                            if own
                                || within_reach(tree, entry, body, (body_at, node_at), *node, more)
                            {
                                // #8122: read from the cells the selector itself built; with none built (no
                                // `here` set was read), nothing is said of the world.
                                let ids: Vec<&str> = match select.get("kind") {
                                    None => Vec::new(),
                                    Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
                                    Some(k) => k.str().into_iter().collect(),
                                };
                                let told = |id: Id| self.closed.tells_of(tree, id, Some(body));
                                let nowhere = near.get().is_some_and(|h| !h.has_out(&ids, &told));
                                let off = off_this_floor(
                                    (tree, &self.kinds, bodies.as_deref()),
                                    (near.get(), &told),
                                    select,
                                    *node,
                                    body,
                                    (body_at, node_at),
                                    now,
                                );
                                let (all, off) = ((false, nowhere), off.as_ref());
                                let (words, step) =
                                    sought(&key, select, &self.kinds, all, unfit, off);
                                Err((refusal(NONE_SELECTED, words), step))
                            } else {
                                let far = (true, false);
                                let (words, step) =
                                    sought(&key, select, &self.kinds, far, None, None);
                                Err((refusal("out-of-reach", words), step))
                            }
                        });
                if let Err((e, step)) = named
                    && first.is_none()
                {
                    next = step;
                    // #9480: `walk to it` says where as a fact too, the words as they were: by the thing the asker named,
                    // never what was sought in it. A thing under way, or in somebody's hand, is not walked to.
                    if e.name == "out-of-reach"
                        && !in_anothers_hand(tree, bodies.as_deref(), *node, body)
                        && under_way(tree, bodies.as_deref().map(|b| &b.slots), *node, now)
                            .is_none()
                    {
                        let stand = self.with(tree, bodies.as_deref_mut(), (tick, now), |_, w| {
                            w.reach.form_stand(body, *node)
                        });
                        place = stand.map(|stand| {
                            Box::new(replica::effects::Place {
                                stand,
                                about: Some(*node),
                                bare: e.detail.clone(),
                            })
                        });
                    }
                    first = Some(e);
                }
                continue;
            }
            // #8809: a place the caller named, asked again now that the selectors have chosen the things, still before
            // any walk: a thing a selector picked is judged as one the caller named ([`named_refused`]). Its other
            // refusals were asked above. A place of the asked thing is asked by its name.
            if bodies.is_some()
                && let Some(f) = entry.get("forms").and_then(|f| f.get(form))
                && let Some(e) = all.iter().find_map(|(key, a)| {
                    let (on, s) = match a {
                        skills::form_runner::Arg::Slot(on, s) => (*on, *s),
                        skills::form_runner::Arg::Name(n) => {
                            let names = entry.get("slots").and_then(Json::obj)?;
                            let i = names.iter().position(|(m, _)| m == n)?;
                            (*node, u64::try_from(i).ok()? + 1)
                        }
                        _ => return None,
                    };
                    let thing = put_there(f, key, *node, &all)?;
                    let rules = self.forms.rules();
                    named_refused(tree, &self.kinds, rules, asks, key, thing, on, s)
                })
            {
                first.get_or_insert(e);
                continue;
            }
            // A thing's place the caller left out, which the form selects from this thing's free slots (a stand of a
            // rack, #7196), is the free one its selector ranks from the body; none free is refused by name, as a
            // body's seat is. After the things are chosen: a missing bicycle is told before its stand.
            let mut no_place = None;
            if let Some(f) = entry.get("forms").and_then(|f| f.get(form)) {
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if all.contains_key(key)
                        || !selects_thing_slot(take)
                        || selects_body_slot(f, key)
                    {
                        continue;
                    }
                    let anchor = slot_anchor(tree, take, *node, (body_at, node_at));
                    let thing = put_there(f, key, *node, &all);
                    let around = thing.and_then(|t| Around::thing(tree, self.forms.rules(), t));
                    let refuses = |s: u64| refused_there(around.as_ref(), asks, *node, s);
                    // The first place the put is sure from (#8799); with none, the first there is: told below.
                    let needs = if walks_to(f, key) {
                        put_needs(tree, &self.closed, f, key, (*node, Some(*node)), body, &all)
                    } else {
                        Vec::new()
                    };
                    let too_far = |s: u64| {
                        let ends = || {
                            let (name, _, p) = stand_of(entry, s)?;
                            let stand = carried_mm(tree, *node, p, now)?;
                            let mut with = all.clone();
                            with.insert(
                                key.clone(),
                                skills::form_runner::Arg::Name(name.to_owned()),
                            );
                            let own = (*node, entry);
                            let world = (tree, self.forms.rules());
                            let from = walked_to(world, &self.kinds, own, form, &with, build)
                                .and_then(|(_, at)| carried_when(tree, Some(*node), at, Some(now)))
                                .unwrap_or(stand);
                            Some((stand, from))
                        };
                        !needs.is_empty()
                            && ends().is_some_and(|ends| {
                                put_from(tree, &self.kinds, &needs, ends, (here, now), more)
                                    .is_err()
                            })
                    };
                    let pick = |refuses: &dyn Fn(u64) -> Option<Shut>| {
                        free_place_of(tree, *node, entry, take, (anchor, now), refuses)
                    };
                    let mut found = if needs.is_empty() {
                        pick(&refuses)
                    } else {
                        pick(&|s| refuses(s).or_else(|| too_far(s).then_some(Shut::Unfit)))
                    };
                    if !needs.is_empty() && found.is_err() {
                        found = pick(&refuses);
                    }
                    match found {
                        Ok(name) => {
                            all.insert(key.clone(), skills::form_runner::Arg::Name(name));
                            picked = true;
                        }
                        Err(no) => {
                            // None of them takes it, free or not: waiting for one to be free would not help.
                            let unfit = thing.filter(|_| no.unfit && !no.taken);
                            // One of them is free but for something loose there: said, with what it is.
                            let blocked = thing.zip(no.blocked).and_then(|(t, s)| {
                                let rules = self.forms.rules();
                                named_refused(tree, &self.kinds, rules, asks, key, t, *node, s)
                            });
                            no_place = Some((key.clone(), unfit, blocked));
                            break;
                        }
                    }
                }
            }
            // A thing so chosen that the form puts into a place of its own, with no take of it first (a bicycle
            // wheeled into a rack's stand, #7196 review), is one the body holds, or one within reach of where the put
            // is made ([`put_point`]: the place's stand point, else its own; the act's thing when the place is not
            // known): the body walks there alone, so one further off is refused `out-of-reach` by its name before any
            // walk, never moved to the place from afar. Told before a place none free: the bicycle first. One the caller
            // named is measured so too when the form walks to the place it goes into (#8799): not one the form needs in
            // the hand, which is refused as not held however far it is, and not for a place kept from the Soul in a closed
            // container, which the refusal would tell the nearness of.
            if let Some(f) = entry
                .get("forms")
                .and_then(|f| f.get(form))
                .filter(|_| !hidden_from(tree, &self.closed, *node, body))
            {
                for (key, _) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if let Some(skills::form_runner::Arg::Node(t)) = all.get(key)
                        && !selected.iter().any(|(_, c)| c == t)
                        && let Some(into) = put_into(f, key)
                        && matches!(all.get(into), Some(skills::form_runner::Arg::Name(_)))
                        && walks_to(f, into)
                        && !needs_in_hand(f, key)
                        && put_needs(
                            tree,
                            &self.closed,
                            f,
                            into,
                            (*node, Some(*node)),
                            body,
                            &all,
                        )
                        .contains(t)
                    {
                        selected.push((key.clone(), *t));
                    }
                }
            }
            // #9075: no body is walked toward a thing under way (#3603). An act that walks to a thing, or puts into a
            // place, riding one under way now (a can in a punt on its loop, a berth on a moving float, a place
            // `other_place` chose or the caller named on such a thing) is refused as away; one at rest at a stop, even
            // away from its home, is reached where it is. Not for a body riding the same thing, nor a hand step made
            // where the body stands, which walks nowhere.
            let slots = bodies.as_deref().map(|b| &b.slots);
            let riding = |carrier: Id| {
                let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
                std::iter::successors(Some(body), up).any(|id| id == carrier)
            };
            let mut toward: Vec<Id> = Vec::new();
            if let Some(f) = entry.get("forms").and_then(|f| f.get(form)) {
                for e in f.get("effects").and_then(Json::arr).unwrap_or(&[]) {
                    if e.get("change").and_then(Json::str) != Some("reparent") {
                        continue;
                    }
                    match e.get("into") {
                        Some(Json::Str(into))
                            if !matches!(into.as_str(), "actor_hand" | "here") =>
                        {
                            toward.push(*node);
                        }
                        Some(into) => {
                            match into.get("arg").and_then(Json::str).and_then(|k| all.get(k)) {
                                Some(skills::form_runner::Arg::Slot(on, _)) => toward.push(*on),
                                Some(skills::form_runner::Arg::Name(_)) => toward.push(*node),
                                _ => {}
                            }
                        }
                        None => {}
                    }
                }
            }
            // The walks as the run binds them: a move at a thing argument approached at that thing (#6980), and each
            // stage of a long form (F11).
            let (resolved, argument) = sim::reach::targets(entry, form, &all)
                .map_or_else(|_| (entry.clone(), None), |(e, t)| (e, t));
            let mut lists = match sim::forms::bind_stages_with(&resolved, form, &all) {
                Ok(Some(stages)) => stages.list.into_iter().map(|s| s.steps).collect(),
                _ => skills::form_runner::bind_with(&resolved, form, &all)
                    .map(|s| vec![s])
                    .unwrap_or_default(),
            };
            for steps in &mut lists {
                if let Some(t) = argument {
                    sim::reach::approach_argument(steps, t);
                }
                for s in steps.iter() {
                    if let skills::form_runner::Step::WalkTo { on, .. } = s {
                        toward.push(on.unwrap_or(*node));
                    }
                }
            }
            if first.is_none()
                && let Some(carrier) = toward
                    .iter()
                    .find_map(|t| under_way(tree, slots, *t, now).filter(|c| !riding(*c)))
            {
                let from = body_measured(tree, body, body_at);
                let e = under_way_refusal(bodies.as_deref(), carrier, now, from);
                (first, next) = (Some(e.refusal), e.next);
                continue;
            }
            let far_off = entry.get("forms").and_then(|f| f.get(form)).and_then(|f| {
                selected.iter().find_map(|(key, t)| {
                    let n = tree.handle(*t).and_then(|h| tree.node(h));
                    let put_at = put_point(entry, f, key, &all)
                        .and_then(|p| {
                            let micro = |v: i64| v.checked_mul(1000);
                            let local = Vec3::new(micro(p[0])?, micro(p[1])?, micro(p[2])?);
                            carried_when(tree, Some(*node), local, Some(now))
                        })
                        .or_else(|| node_where(tree, &self.kinds, *node, now));
                    if !puts_in_place(f, key) || n.as_ref().and_then(|n| n.parent()) == Some(body) {
                        return None;
                    }
                    // The stand point the place names (`stand`), by its name in the entry.
                    let stand = put_slot(f, key, &all)
                        .and_then(|s| entry.get("slots")?.get(s)?.get("stand")?.str())
                        .and_then(Name::new);
                    // None: the thing or the place has no known point, so there is nothing to measure.
                    let Some((e, (from, at))) = n
                        .and_then(|n| entry_in(&self.kinds, tree, &n))
                        .zip(put_at.zip(node_where(tree, &self.kinds, *t, now)))
                    else {
                        return Some((key.clone(), *t, None, stand, put_at));
                    };
                    let measured = reach_measured(&e, from, at, more);
                    if measured.0 > measured.1 {
                        return Some((key.clone(), *t, Some(measured), stand, put_at));
                    }
                    // Within reach of the place's stand point; and of where the walk ends, when the form walks to the
                    // place (#8799): it goes to the stand point that reaches the place, and ends on it, or as much nearer
                    // the thing as the put needs.
                    if !put_into(f, key).is_some_and(|into| walks_to(f, into)) {
                        return None;
                    }
                    let world = (tree, self.forms.rules());
                    let (point, walked) =
                        walked_to(world, &self.kinds, (*node, entry), form, &all, build)?;
                    let walked = carried_when(tree, Some(*node), walked, Some(now))?;
                    match put_reach(&e, walked, at, here, more) {
                        PutReach::Usual => None,
                        PutReach::At(end) => {
                            (on_spot, own_end) = (true, Some(end));
                            None
                        }
                        PutReach::Not(gap, reach) => {
                            let measured = Some((gap, reach));
                            Some((key.clone(), *t, measured, Some(point), Some(walked)))
                        }
                    }
                })
            });
            if let Some((key, thing, measured, stand, put_at)) = far_off {
                // An earlier refusal is the one answered: no stand point is searched for (#8744).
                if first.is_some() {
                    continue;
                }
                // #9075: a thing on a course of its own away from its stop (a punt rowed out) is told so, and when it is
                // back, as below: not a stand point on it to walk to.
                if let Some(Err(e)) = bodies.as_deref().map(|b| b.slots.boardable(*node, now)) {
                    (first, next) = (Some(e.refusal), e.next);
                    continue;
                }
                // Asked of a thing in a closed container that keeps it from the Soul, neither how far its place is from
                // the thing nor where one stands at it is told (#8799).
                let hidden = |id: Id| hidden_from(tree, &self.closed, id, body);
                let words = match measured {
                    None => key,
                    Some(_) if hidden(*node) || hidden(thing) => key,
                    Some(_) if in_anothers_hand(tree, bodies.as_deref(), thing, body) => {
                        held_too_far_to_put(&key, thing)
                    }
                    Some(measured) => {
                        let place = stand.map_or(Err(None), |p| {
                            self.with(tree, bodies.as_deref_mut(), (tick, now), |_, w| {
                                w.reach.put_stand(body, *node, &p, put_at)
                            })
                        });
                        too_far_to_put(&key, thing, measured, place)
                    }
                };
                first = Some(refusal("out-of-reach", words));
                continue;
            }
            if let Some((key, unfit, blocked)) = no_place {
                first.get_or_insert(match (blocked, unfit) {
                    (Some(blocked), _) => blocked,
                    (None, Some(thing)) => none_takes_refusal(&key, thing, *node),
                    (None, None) => none_free_refusal(&key),
                });
                continue;
            }
            if first.is_none() {
                bound.clone_from(&all);
            }
            let incompatible = entry
                .get("forms")
                .and_then(|f| f.get(form))
                .and_then(|f| f.get("takes"))
                .and_then(Json::obj)
                .unwrap_or(&[])
                .iter()
                .find_map(|(key, take)| {
                    let fits = match take.get("type").and_then(Json::str) {
                        Some("part") => all
                            .get(key)
                            .map(|a| matches!(a, skills::form_runner::Arg::Name(_))),
                        Some("text") => all
                            .get(key)
                            .map(|a| matches!(a, skills::form_runner::Arg::Text(_))),
                        _ => return None,
                    };
                    match fits {
                        Some(true) => None,
                        Some(false) => Some(refusal("arg-type", key)),
                        None => Some(refusal("arg-missing", key)),
                    }
                });
            if let Some(e) = incompatible {
                first.get_or_insert(e);
                continue;
            }
            // A thing on a course away from its stop (a punt out on the water, #3603) is refused before any walk to it, and
            // so is one that goes from stop to stop and would have left before the asker is there (#10182).
            // Not a vehicle's own steer (#11276): who steers sits in it, and is walked nowhere.
            let from = body_measured(tree, body, body_at);
            let boarded = bodies
                .as_deref()
                .filter(|_| steers_to(entry, form).is_none());
            let boards = boarded.map(|b| match from {
                Some(from) => {
                    let walk = b.paces().walk();
                    b.slots.boardable_from(*node, now, from, walk)
                }
                None => b.slots.boardable(*node, now),
            });
            if let Some(Err(e)) = boards {
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // A form that sits in a ride's seat that moves with its cabin (N14) is refused before any walk while no cabin
            // stands at its stop, saying when the next is back; but not where its own comes while it walks there, or soon
            // after (#11813).
            let own = || {
                let f = entry.get("forms")?.get(form)?;
                let names = entry.get("slots")?.obj()?;
                (f.get("takes")?.obj()?.iter()).find_map(|(key, _)| match all.get(key) {
                    Some(skills::form_runner::Arg::Name(n)) if selects_body_slot(f, key) => {
                        let k = names.iter().position(|(m, _)| m == n)?;
                        u64::try_from(k + 1).ok()
                    }
                    _ => None,
                })
            };
            let comes = |b: &Bodies| {
                let (c, pace) = (&b.runner.controller, b.paces().walk());
                own().is_some_and(|s| b.slots.cabin_in_time(c, body, (*node, s), pace, now))
            };
            let sits = entry
                .get("forms")
                .and_then(|f| f.get(form))
                .and_then(|f| f.get("steps"))
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .any(|s| matches!(s.get("step").and_then(Json::str), Some("sit" | "lie")));
            if sits
                && let Some(Err(e)) = bodies.as_deref().filter(|b| !comes(b)).map(|b| {
                    let taken = |s| self.forms.seat_taken(&b.slots, *node, s, body);
                    let stands = b.stands_by(body, *node);
                    b.slots
                        .boardable_seat_unless(*node, stands, now, Some(body), &taken)
                })
            {
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // The same complete arguments reach target resolution, step binding and effects.
            let (entry, thing) = match targets(entry, form, &all) {
                Ok(t) => t,
                Err(e) => {
                    first.get_or_insert(e);
                    continue;
                }
            };
            // Who may, then every need of the form, decided by the world on its own state (#3888): an act whose
            // intent the forms already hold is its run or its receipt, never checked again.
            let mut permitted = false;
            if !self.forms.known(intent.id) {
                let audiences = BTreeMap::<Id, BTreeSet<Id>>::new();
                // The binder's refusals and who may's come first, from the run's own path below: a form the binder or who
                // may refuses is left to it, so its refusal is the same as before.
                let bound = match sim::forms::bind_stages_with(&entry, form, &all) {
                    Ok(Some(_)) => true,
                    Ok(None) => skills::form_runner::bind_with(&entry, form, &all)
                        .and_then(|_| skills::form_runner::bind_effects_args(&entry, form, &all))
                        .is_ok(),
                    Err(_) => false,
                } || crate::needs::place_not_listed(&entry, form, &all);
                permitted = bound
                    && self
                        .forms
                        .may_or_linking(tree, &audiences, &|_| None, body, *node, &entry, form)
                        .is_ok();
                if permitted
                    && let Err(e) = crate::needs::check(
                        tree,
                        bodies.as_deref(),
                        Entries::of(&self.kinds, &self.closed),
                        &self.forms.out,
                        body,
                        *node,
                        &entry,
                        form,
                        &all,
                        now,
                    )
                    .and_then(|()| {
                        crate::needs::hand_reach(
                            tree,
                            &entry,
                            form,
                            &all,
                            body,
                            (body_at, node_at),
                            *node,
                            (more, away_back(tree, bodies.as_deref(), *node, now)),
                        )
                    })
                    .and_then(|()| {
                        // A thing the asker names is held to what the world's own pick is, before anything is done.
                        let entries = Entries::of(&self.kinds, &self.closed);
                        let world = (tree, entries, &self.forms.out[..]);
                        let at = (body_at, node_at);
                        // (what a Soul may see is asked of what that Soul names)
                        let none = BTreeMap::new();
                        let asked = AskedAt::Start(if by_soul { &args.things } else { &none });
                        named_right(world, &entry, form, &all, (*node, body), at, asked, now)
                            .map_err(Told::from)
                    })
                    .and_then(|()| {
                        // #8375: a put or a take at a place of the thing's slot that no point a body works from there
                        // brings within an arm of its shoulder is refused `place-out-of-reach`, before any walk.
                        let build = bodies
                            .as_deref()
                            .and_then(|b| b.runner.controller.build(body))
                            .unwrap_or(sim::slots::STANDARD_BUILD);
                        match skills::form_runner::bind_effects_args(&entry, form, &all) {
                            Ok(effects) => {
                                let held = held_grips(&self.kinds, tree, &effects);
                                sim::slots::hand_places::check_hand_places(
                                    (tree, self.forms.rules()),
                                    *node,
                                    &entry,
                                    &effects,
                                    &|t| held.get(&t).cloned().unwrap_or_default(),
                                    build,
                                )
                                .map_err(Told::from)
                            }
                            Err(_) => Ok(()),
                        }
                    })
                {
                    if first.is_none() {
                        (next, said) = (e.next, e.said);
                    }
                    first.get_or_insert(e.refusal);
                    continue;
                }
            }
            // #7365: a form whose walk point no body reaches, as the start worked it out and its clients read it, is
            // refused by that reason's name before any walk, never `souls:no-way` after one, while the thing is where
            // it was judged.
            // The fact is judged for a standard body: a body of another class is left to its own walk, unless the
            // listing is proved for every class (#7681: read off the place-classes fact).
            let standard = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.build(body))
                .is_none_or(|b| b.size == replica::kinds::sizes::Size::Standard);
            if (standard || self.no_reach.all_classes(*node, form))
                && !self.forms.known(intent.id)
                && let Some(e) = self.no_reach.refusal(tree, *node, form)
            {
                // #9046: a listing proved for every class whose thing's place classes are being judged again (its
                // ground changed since) may be stale: said so by name, never refused on it.
                let e = match self.no_reach.all_classes(*node, form)
                    && self.places_out.judging(*node)
                {
                    true => Refusal {
                        name: sim::slots::PLACE_JUDGING,
                        detail: format!(
                            "{form} walks to a place of {}: which bodies can stand to take it is being worked out \
                             again; next: ask again in a moment",
                            crate::no_reach::id_text(*node)
                        ),
                    },
                    false => e,
                };
                first.get_or_insert(e);
                continue;
            }
            // #11276: the form its kind's vehicle names as its steer drives it. It has no run of its own: who may and
            // what it needs are asked above, and the rest is the engine's steer, whose answer is this act's.
            if permitted && let Some(key) = steers_to(&entry, form) {
                // #11936: one that names no place, on level ground: the engine searches where it can go and refuses it so.
                if !args.things.contains_key(key) && crate::engine::driven::drives(&entry) {
                    let said = (form.to_owned(), key.to_owned());
                    self.steers
                        .insert(intent.id, (*node, BTreeMap::new(), Some(said)));
                    return Ok(Asked::Applied(sim::forms::Receipt {
                        intent: intent.id,
                        entries: Vec::new(),
                    }));
                }
                let at = match args.things.get(key) {
                    // #11936: with where it can go, for a thing steered on water.
                    None => match self.steer_where(tree, body, (*node, &entry), (form, key), now) {
                        Some(told) => {
                            if first.is_none() {
                                next = told.next;
                            }
                            Err(told.refusal)
                        }
                        None => Err(refusal(
                            "steer-needs-a-point",
                            format!("{key}: the thing to steer to; next: name it"),
                        )),
                    },
                    Some(t) => {
                        let pose = (bodies.as_deref())
                            .and_then(|b| b.runner.controller.body(*t))
                            .map(|b| b.pose);
                        steer_point(tree, &self.kinds, (*node, &entry), (*t, pose.as_ref()), now)
                            .ok_or_else(|| refusal("thing-missing", gone_words(*t)))
                    }
                };
                match at {
                    Ok(params) => {
                        self.steers.insert(intent.id, (*node, params, None));
                        return Ok(Asked::Applied(sim::forms::Receipt {
                            intent: intent.id,
                            entries: Vec::new(),
                        }));
                    }
                    Err(e) => {
                        first.get_or_insert(e);
                        continue;
                    }
                }
            }
            // A form's code hatch (F8, #3713) checks the act before any walk, and its answered fields are written
            // with the form's effects, in place of the form's own sets of those fields.
            let hatched = match self.hatch_sets(tree, *node, &entry, form, &all) {
                Ok(h) => h,
                Err(e) => {
                    first.get_or_insert(e);
                    continue;
                }
            };
            // #9940: what the act's effects would be refused for as they land, whatever changes on the way, is told now.
            if permitted
                && let Some(b) = bodies.as_deref()
                && let Some(e) = self.refused_ahead(
                    tree,
                    b,
                    (body, *node),
                    (&entry, form, &all),
                    hatched.as_deref(),
                    &intent,
                    now,
                )
            {
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // #11558: the world's own rule, once the core has nothing against it.
            if permitted
                && by_soul
                && let Some(e) = self.ruled_out(
                    tree,
                    bodies.as_deref(),
                    (body, *node),
                    (&entry, form, &all),
                    now,
                )
            {
                if first.is_none() {
                    (next, said) = (e.next, e.said);
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            let was = match thing {
                Some(t) => self.toward.insert(body, t),
                None => self.toward.remove(&body),
            };
            // A move made toward its thing argument (`bow_to toward=<Soul>`, `point toward=`) is made facing it: the
            // body turns to it first, as a walk's end turns it (trial of 25 Nov: a bow to a Soul faced away from it). Only
            // a new act turns it: one the forms hold already is its run or its receipt.
            if let (Some(t), Some(b)) = (thing, bodies.as_deref_mut())
                && !self.forms.known(intent.id)
                && moves_toward(&entry, form)
            {
                b.face_to(tree, body, t);
            }
            // F3's reservation is a link from the body: until bodies are nodes of the tree, a form reserves nothing.
            if tree.handle(body).is_none() {
                self.forms.shared(*node);
            }
            let audiences = BTreeMap::<Id, BTreeSet<Id>>::new();
            // #8567: the grips of what the form puts or takes, read here, where the kinds are.
            let held = skills::form_runner::bind_effects_args(&entry, form, &all)
                .map(|effects| held_grips(&self.kinds, tree, &effects))
                .unwrap_or_default();
            if let Some((key, on, name, needs)) = to_spot {
                let at = self.with(tree, bodies.as_deref_mut(), (tick, now), |_, w| {
                    w.reach.spot_beside(body, on, &needs)
                });
                on_spot = at.is_some();
                to_stand = at.map(|at| (key, on, name, at));
            }
            // #11543: a rule of the world's own says how fast this Soul goes to the thing, asked as its act starts.
            let limits = match bodies.as_deref_mut() {
                Some(b) if by_soul && b.pace_rule.is_some() => {
                    let act = (intent.id, body);
                    if !self.forms.known(intent.id) {
                        b.ask_pace(tree, act, None, now);
                    }
                    limits_at(b.pace(act, None))
                }
                b => limits(b.as_deref()),
            };
            let r = self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
                if !picked && hatched.is_none() && all.is_empty() {
                    return forms.commit(
                        w,
                        &audiences,
                        &|_| None,
                        body,
                        *node,
                        &entry,
                        form,
                        intent,
                        limits,
                        now,
                    );
                }
                // #11112: an act with stages has no steps or effects of its own to bind below: its stages are bound with
                // its arguments, and run.
                if hatched.is_none() && sim::forms::staged(&entry, form) {
                    return forms.commit_with(
                        w,
                        &audiences,
                        &|_| None,
                        body,
                        *node,
                        &entry,
                        form,
                        &all,
                        thing,
                        &|t| held.get(&t).cloned().unwrap_or_default(),
                        intent,
                        Limits { on_spot, ..limits },
                        now,
                    );
                }
                // Thing, slot and value arguments (F4, C12, C24, C25): bound here, as `Forms::commit` binds none yet.
                let mut steps = skills::form_runner::bind_with(&entry, form, &all)?;
                // An approach to a move at the thing argument walks to that thing (#6980).
                if let Some(t) = thing {
                    sim::reach::approach_argument(&mut steps, t);
                }
                sim::forms::Forms::to_role_place(w, body, *node, &entry, form, &mut steps);
                if let Some((key, thing, stand, from)) = &to_stand {
                    for s in &mut steps {
                        if let skills::form_runner::Step::WalkTo {
                            point,
                            at,
                            on: Some(on),
                            approach: false,
                            ..
                        } = s
                            && *on == *thing
                            && point.as_str() == key
                        {
                            (*point, *at) = (stand.clone(), *from);
                        }
                    }
                }
                let mut effects = skills::form_runner::bind_effects_args(&entry, form, &all)?;
                // #8375: a put or take walks to the stand point that reaches its place, the one the check above found.
                let build = w
                    .controller
                    .build(body)
                    .unwrap_or(sim::slots::STANDARD_BUILD);
                let grips = |t: Id| held.get(&t).cloned().unwrap_or_default();
                sim::slots::hand_places::aim_walk(
                    (w.tree, forms.rules()),
                    *node,
                    &entry,
                    &effects,
                    &grips,
                    build,
                    &mut steps,
                )?;
                if let Some(end) = own_end.and_then(|p| into_frame(w.tree, *node, p, now))
                    && let Some((_, at)) = own_walk(&mut steps)
                {
                    *at = end;
                }
                if let Some(sets) = hatched {
                    answer_by(&mut effects, sets);
                }
                forms.may_or_linking(w.tree, &audiences, &|_| None, body, *node, &entry, form)?;
                // A slot of another thing is checked as `Forms::commit` checks it (E14): no body, nothing private
                // to another, a slot its kind declares or a seat the world holds.
                forms.other_slots(w, body, &entry, form, &all)?;
                let act = sim::forms::touch::Act {
                    node: *node,
                    entry: &entry,
                    form,
                    args: &all,
                };
                forms.note(w.tree, (intent.id, body), &act, Some((&steps, &effects)));
                forms.start(
                    w,
                    body,
                    *node,
                    intent,
                    steps,
                    effects,
                    Limits { on_spot, ..limits },
                    now,
                )
            });
            match r {
                Ok(a) => {
                    if let Asked::Started(run) | Asked::Running(run) = a {
                        self.runs.insert(run, intent.id);
                    }
                    if let Asked::Started(run) = a {
                        self.forms.named(run, named);
                        let told = everyones(&mut self.everyones, &self.kinds, tree, *node, &entry)
                            .then(|| ToldAct::of(&entry, form, *node, &all))
                            .flatten()
                            .filter(|t| t.open(tree, &self.closed));
                        match told {
                            Some(t) => self.told.insert(intent.id, t),
                            None => self.told.remove(&intent.id),
                        };
                        match evenly {
                            Some(place) => self.evenly.insert(intent.id, place),
                            None => self.evenly.remove(&intent.id),
                        };
                        match bodies.as_deref().and_then(|b| walk_driver(b, body)) {
                            Some(d) => self.beside.insert(body, d),
                            None => self.beside.remove(&body),
                        };
                    }
                    if let Asked::Started(_) = a {
                        let about = about_links(&entry, form, *node, body);
                        if !about.is_empty() {
                            // A refused form must leave every previously held type tracked.
                            self.about.retain(|a| {
                                (a.body, a.node) != (body, *node)
                                    || !about.iter().any(|new| a.ty == new.ty)
                            });
                            self.about.extend(about);
                            self.away_stood.remove(&body);
                        }
                    }
                    if let Asked::Started(_) = a
                        && let Some(mut t) = tie_of(&entry, form, &all, *node, soul)
                    {
                        // Its ties to this thing from this seat are one (#11308): a second role there joins the first,
                        // and one displaced since is its own again.
                        let mut joins = |old: &Tie| {
                            let one = (old.node, old.on, old.slot) == (t.node, t.on, t.slot);
                            if one && old.seated {
                                t.links.extend(old.links.iter().cloned());
                                t.links.sort();
                                t.links.dedup();
                            }
                            one
                        };
                        self.displaced
                            .retain(|(who, old)| *who != body || !joins(old));
                        let older = self.ties.remove(&body).filter(|old| !joins(old));
                        self.ties.insert(body, t);
                        // A tie of another thing whose seat the body still holds ends when it leaves that seat.
                        if let Some(old) = older
                            && old.node != *node
                            && old.seated
                        {
                            self.displaced.push((body, old));
                        }
                        self.away_stood.remove(&body);
                    }
                    return Ok(a);
                }
                Err(e) => {
                    // A refused act leaves the body's run as it was.
                    match was {
                        Some(t) => self.toward.insert(body, t),
                        None => self.toward.remove(&body),
                    };
                    first.get_or_insert(e);
                }
            }
        }
        let told = Told {
            refusal: first.unwrap_or_else(|| refusal("no_candidate", "")),
            place,
            next,
            said,
        };
        let entry = asked.filter(|_| by_soul).and_then(|(node, form)| {
            let n = tree.node(tree.handle(*node)?)?;
            Some((*node, form, entry_in(&self.kinds, tree, &n)?))
        });
        let Some((node, form, entry)) = entry else {
            return Err(told);
        };
        let act = ways::Act {
            body,
            node,
            entry: &entry,
            form,
            args: &bound,
        };
        let on = ways::On {
            tree,
            bodies: bodies.as_deref(),
            near: &near,
            now,
            out: &Default::default(),
            asked: &Default::default(),
            deep: 0,
        };
        Err(self.with_a_way(on, act, told))
    }

    /// #9990: what the act form `form` of `node` left out, for a put that names a place, refused before a start: what
    /// each takes and an example, and what stands in the way, if anything does.
    pub(crate) fn put_left_out(
        &self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        (body, node, form): (Id, Id, &str),
        args: &Args,
        now: Micros,
    ) -> Told {
        let missing = |detail: String| Told::from(refusal("arg-missing", detail));
        let entry = (tree.handle(node))
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n));
        let Some(entry) = entry else {
            return missing(String::new());
        };
        let mut given = args.values.clone();
        let things = args.things.iter();
        given.extend(things.map(|(k, id)| (k.clone(), skills::form_runner::Arg::Node(*id))));
        let act = ways::Act {
            body,
            node,
            entry: &entry,
            form,
            args: &given,
        };
        // What is near is read once for a batch, as a start reads it.
        let near = self.here.clone().unwrap_or_default();
        let on = ways::On {
            tree,
            bodies,
            near: &near,
            now,
            out: &Default::default(),
            asked: &Default::default(),
            deep: 0,
        };
        self.with_a_way(on, act, missing(String::new()))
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

    /// The forms' part of a tick at world time `now`: their walks, each one that stalled ended [`BLOCKED`] (C21), then
    /// every timer of theirs due by `now`. Whoever `stands` for something that goes by does not stall.
    pub fn tick(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        tick: u64,
        now: Micros,
        stands: impl Fn(Id) -> bool,
    ) {
        self.fired.clear();
        self.turning.start(&self.kinds, tree);
        self.turning.expire(now);
        let mut bodies = bodies;
        if let Some(b) = bodies.as_deref_mut()
            && let Some(drawn) = self.turning.changed()
        {
            b.turning = drawn;
        }
        self.judge_makes(bodies.as_deref());
        if !self.timed {
            self.timed = true;
            self.timers_from_state(tree);
        }
        let timers = self.timers.keys().copied().collect::<BTreeSet<Id>>();
        let mut watch = std::mem::take(&mut self.watch);
        let mut blocked = Vec::new();
        // Intents rule 10 (0.134 I4): a Soul's own walk replaces its open run. In the run's walk its claim on the legs
        // ends the run (`claim-taken`); a hand move holds no legs, so the run is left, at the move's next phase end
        // (its contact or its end: never mid-contact). A run started beside a walk of its Soul's (a point while walking)
        // is left only by a newer walk (#4171): before, the walk it was sent during left it at its first phase end.
        let walking: Vec<Id> = bodies.as_deref().map_or_else(Vec::new, |b| {
            b.runner
                .running_bodies()
                .into_iter()
                .filter(|body| {
                    self.forms.in_hand_move(*body)
                        && walk_driver(b, *body) != self.beside.get(body).copied()
                })
                .collect()
        });
        let mut stalled = Vec::new();
        // Each walk ended blocked: the body and its leg's end (#7637).
        let mut stopped: Vec<(Id, [i64; 2])> = Vec::new();
        let mut approached = std::mem::take(&mut self.approached);
        let mut came = std::mem::take(&mut self.came);
        let mut lines = std::mem::take(&mut self.lines);
        let made_way = self.made_way.clone();
        let fired = self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
            for body in walking {
                let _ = forms.leave(w, body, None, now);
            }
            forms.tick(w, now);
            let mut asked = std::mem::take(&mut *w.geometry.asked.borrow_mut());
            asked.retain(|body, _| !stands(*body));
            watch.keep(&asked.keys().copied().collect(), now);
            for (body, (node, here, aim, to, left)) in asked {
                // Its walk, by run and step: legs set aside resume only within it (#7686).
                let step = forms.at(body).unwrap_or(0);
                let approaching = forms.approaching(body);
                let run = forms.run_of(body).unwrap_or(0);
                watch.walk(body, [run, step as u64]);
                trodden(&mut came, body, run, node, here);
                lines.insert(body, (node, aim, to));
                if let Some(left) = left {
                    watch.way(body, to, left, now);
                }
                if !watch.seen(body, here, aim, to, now) {
                    continue;
                }
                // The only way blocked (A2-3's rule): a form's walk that stalls has the still bodies on its line
                // stepped aside once, below, before it ends `walk.blocked`.
                if !made_way.contains(&(body, step)) {
                    stalled.push((body, step, node, here, aim, to));
                    continue;
                }
                // #10315: one the crowd kept from its place before walks on to it for its time.
                if forms.stalled_in_crowd(w, body, now) {
                    watch.forget(body);
                } else if forms.stall(w, body, BLOCKED, now) {
                    let by = closers(w.controller, body, node, here, aim);
                    let placed = placed_closers(w.controller, body, node, here, aim);
                    blocked.push((body, by, placed, blocker(w.tree, node, here)));
                    if approaching {
                        approached.insert(body);
                    }
                    // Its walk is over: a later one starts a watch of its own, none of this one's legs set aside.
                    watch.forget(body);
                    stopped.push((body, to));
                }
            }
            let mut fired = Vec::new();
            while let Some(t) = w.due.fire(now) {
                if !forms.fire(w, &t) && timers.contains(&t.id) {
                    fired.push(t);
                }
            }
            fired
        });
        self.arrivals(tree, bodies.as_deref_mut(), tick, now);
        for (body, step, node, here, aim, to) in stalled {
            self.made_way.insert((body, step));
            let aside = bodies
                .as_deref_mut()
                .map(|b| b.make_way(body))
                .unwrap_or_default();
            if !aside.is_empty() {
                watch.forget(body);
                let at = bodies
                    .as_deref()
                    .and_then(|b| b.runner.controller.body(body))
                    .map_or(node, sim::walk::node_of);
                for (moved, from, to) in aside {
                    self.forms.out.push(crate::unstick::stepped_aside(
                        now, body, moved, at, from, to,
                    ));
                }
                continue;
            }
            let approaching = self.forms.approaching(body);
            let ended = self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
                if forms.stalled_in_crowd(w, body, now) {
                    watch.forget(body);
                    return None;
                }
                forms.stall(w, body, BLOCKED, now).then(|| {
                    let by = closers(w.controller, body, node, here, aim);
                    let placed = placed_closers(w.controller, body, node, here, aim);
                    (by, placed, blocker(w.tree, node, here))
                })
            });
            if let Some((by, placed, why)) = ended {
                // Its walk is over: none of its legs set aside resume.
                watch.forget(body);
                blocked.push((body, by, placed, why));
                if approaching {
                    approached.insert(body);
                }
                stopped.push((body, to));
            }
        }
        // #9248: one whose act ended as its walk did (its next move refused: what it walked to is out of its reach) too,
        // away from the nearest it is inside.
        if let Some(b) = bodies.as_deref() {
            for body in self.forms.take_walk_ended() {
                let Some(at) = b.runner.controller.body(body).map(|m| m.pose.position) else {
                    continue;
                };
                let here = [at.x, at.z];
                stopped.push((body, here));
                // #9344: stopped short of its line's end, it is told who stands on that line, not to go where it could not.
                if let Some(&(node, aim, to)) = lines.get(&body)
                    && (0..2).any(|k| (to[k] - here[k]).abs() > skills::route::AT_SPOT)
                {
                    let by = closers(&b.runner.controller, body, node, here, aim);
                    let placed = placed_closers(&b.runner.controller, body, node, here, aim);
                    if let Some(by) = way_closed(&self.closed, tree, body, by, placed) {
                        self.held_short.insert(body, by);
                    }
                }
            }
        }
        // #7637: a walk ended blocked inside another body's room steps back out of it (`Bodies::step_out_blocked`),
        // recorded by the ladder as a step aside, as a timed-out walk's is.
        if let Some(b) = bodies.as_deref_mut() {
            for (body, to) in stopped {
                let Some((on, y)) = b
                    .runner
                    .controller
                    .body(body)
                    .map(|m| (sim::walk::node_of(m), m.pose.position.y))
                else {
                    continue;
                };
                let way: Vec<Vec3> = came
                    .get(&body)
                    .filter(|(_, node, _)| *node == on)
                    .into_iter()
                    .flat_map(|(_, _, way)| way.iter().map(|p| Vec3::new(p[0], y, p[1])))
                    .collect();
                let _ = b.step_out_blocked(body, Vec3::new(to[0], y, to[1]), &way);
            }
        }
        // #9248: a form's last walk that got there leaves its body apart from the others there, before the form is done.
        for (run, body, thing) in self.forms.take_rested() {
            let how = self.settled(tree, bodies.as_deref_mut(), run, body, thing);
            self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
                forms.settle(w, run, how, now);
            });
        }
        // A body with no run any more keeps no step aside.
        let running: BTreeSet<Id> = self.forms.walks().keys().copied().collect();
        self.made_way
            .retain(|(b, _)| running.contains(b) || self.forms.at(*b).is_some());
        self.watch = watch;
        came.retain(|b, _| running.contains(b));
        self.came = came;
        lines.retain(|b, _| running.contains(b));
        self.lines = lines;
        // #9248: a Soul that closes the way is what is named, with what to do; else those in their places who do, or the
        // thing or the edge nearest (#10423).
        for (body, by, placed, thing) in blocked {
            let by = way_closed(&self.closed, tree, body, by, placed);
            self.blocked
                .insert(body, by.unwrap_or_else(|| stopped_by(&[], &thing)));
        }
        self.approached = approached;
        for t in fired {
            self.timer_fired(tree, bodies.as_deref_mut(), &t, tick);
        }
        // The walks' crossings, carried by the town's links as the bodies' own walks are (C17), past the same queue
        // (#7273).
        let mut staged = Staged::default();
        staged.crossings.append(&mut self.forms.crossings);
        if let Some(b) = bodies
            && !staged.crossings.is_empty()
        {
            let queued = b.runner.queued();
            let _ =
                sim::host::carry_past(&staged, &mut b.runner.controller, &mut b.town, now, &queued);
        }
    }

    /// Each body whose walk ended at the place its act takes (#9214): what the act needs of the thing is decided again on
    /// the thing as it is now, before the place is taken. One that no longer holds ends the act by the need's own reason,
    /// with what changed and what is open instead, and nothing of the act is done.
    fn arrivals(&mut self, tree: &Tree, bodies: Option<&mut Bodies>, tick: u64, now: Micros) {
        let arrivals = std::mem::take(&mut self.forms.arrivals);
        if arrivals.is_empty() {
            return;
        }
        let decided: Vec<_> = arrivals
            .into_iter()
            .map(|a| {
                let still = tree
                    .handle(a.node)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| entry_in(&self.kinds, tree, &n))
                    .map_or(Ok(()), |entry| {
                        let entries = Entries::of(&self.kinds, &self.closed);
                        crate::needs::still(
                            tree,
                            bodies.as_deref(),
                            entries,
                            &self.forms.out,
                            a.body,
                            a.node,
                            &entry,
                            &a.form,
                            &a.args,
                            &a.empty,
                            now,
                        )?;
                        let pose = bodies
                            .as_deref()
                            .and_then(|b| b.runner.controller.body(a.body))
                            .map(|b| b.pose);
                        let me = body_where(tree, &self.kinds, a.body, pose.as_ref(), now);
                        let at = (me, node_where(tree, &self.kinds, a.node, now));
                        let world = (tree, entries, &self.forms.out[..]);
                        let who = (a.node, a.body);
                        let since = AskedAt::Since(&a.moved);
                        named_right(world, &entry, &a.form, &a.args, who, at, since, now)
                            .map_err(|r| moved_away(r, "while you were on your way"))
                    });
                (a, still)
            })
            .collect();
        self.with(tree, bodies, (tick, now), |forms, w| {
            for (a, still) in decided {
                forms.arrived(w, a, still, now);
            }
        });
    }

    /// The name a timer of `form` has on `node`: the form's, in the namespace of the node's kind; none where the node's entry
    /// has no such form.
    fn timer_named(&self, tree: &Tree, node: Id, form: &str) -> Option<Name> {
        let n = tree.handle(node).and_then(|h| tree.node(h))?;
        let e = entry_as_written(&self.kinds, tree, &n)?;
        e.get("forms").and_then(|fs| fs.get(form))?;
        let kind = e.get("kind").and_then(Json::str);
        let ns = kind.and_then(|k| k.split_once(':'));
        Name::new(&format!("{}:{form}", ns.map_or("souls", |(ns, _)| ns)))
    }

    /// The forms' timers the tree holds (#3991): each pending timer whose node's entry has the form it names goes on
    /// the due list, as [`Acts::out`] puts one there when it is written. The tree carries them over a restart (a
    /// deploy, a sleeping world woken, effects.md rule 15) and the due list did not, so a timer pending then never fired
    /// and its thing stayed as it was (a bell ringing, a lamp lit). One already due fires in the first tick, at its
    /// due time. The sky's and the loose things' timers name no form of their node and are left to their own lists.
    fn timers_from_state(&mut self, tree: &Tree) {
        for (id, t) in tree.timers() {
            if self.timers.contains_key(id) {
                continue;
            }
            let Some((_, form)) = t.name.as_str().split_once(':') else {
                continue;
            };
            if self.timer_named(tree, t.node, form).as_ref() != Some(&t.name) {
                continue;
            }
            let timer = Timer {
                node: t.node,
                id: *id,
                due: t.due,
                name: t.name.clone(),
            };
            if self.due.set(timer).is_ok() {
                self.timers.insert(*id, (t.node, t.name.clone()));
            }
        }
    }

    /// The forms' things made where the body stands asked since the clock last sent them (#6520): each cursor's, once
    /// (twice when its body was moved off the first plan), with the pose it is planned from and its kinds in order.
    pub fn make_asks(&mut self) -> Vec<(MakeKey, replica::pose::Pose, Vec<Name>)> {
        let mut makes = self.makes.borrow_mut();
        makes
            .asked
            .iter_mut()
            .filter(|(_, a)| !a.sent)
            .map(|(k, a)| {
                a.sent = true;
                (*k, a.pose, a.kinds.clone())
            })
            .collect()
    }

    /// A cursor's places back from the edit checker's thread, or its refusal (#6520): judged at the next tick.
    pub fn made(&mut self, key: MakeKey, checked: R<crate::setdown::CheckedMakes>) {
        self.makes.borrow_mut().back.push((key, checked));
    }

    /// At the tick's start (#6520), each plan back from the checker is judged for the run that asked, as the bodies
    /// stand now. A run no longer at that cursor (ended, a restart) has its ask and its plan dropped. A body moved off
    /// the pose it was planned from (more than a walk's [`skills::route::AT_GOAL`], or onto another node) is asked for
    /// once more; a second miss is `setdown.no-room`. Else G2's kept guard judges the bodies (lookups only): unsafe, or
    /// the checker's refusal, is the run's ending by name, and nothing is written; safe, its places are kept for its
    /// next ask.
    fn judge_makes(&mut self, bodies: Option<&Bodies>) {
        let context = self.forms.planning_context();
        let mut makes = self.makes.borrow_mut();
        let current = |k: &MakeKey| context.get(&k.body) == Some(&(k.intent, k.stage, k.step));
        makes.asked.retain(|k, _| current(k));
        makes.ready.retain(|k, _| current(k));
        // The bodies as they stand now, read only when a plan came back.
        let moving = (!makes.back.is_empty())
            .then(|| bodies.map(crate::buildsafe::moving))
            .flatten();
        for (key, checked) in std::mem::take(&mut makes.back) {
            let now = bodies.and_then(|b| b.runner.controller.body(key.body).map(|m| m.pose));
            let Some(asked) = makes.asked.get_mut(&key).filter(|a| a.sent) else {
                continue;
            };
            match judge_made(asked.pose, asked.again, now, checked, moving.as_deref()) {
                Judged::Again(pose) => {
                    asked.again = true;
                    asked.sent = false;
                    asked.pose = pose;
                }
                Judged::Plan(plan) => {
                    makes.ready.insert(key, plan);
                }
            }
        }
    }

    /// The earliest due time on the forms' due list (#3991): their timers, and their runs' moves and pauses. The world
    /// counts it with its other due lists, so it neither sleeps past a form's timer nor says it is still until later.
    pub fn next_due(&self) -> Option<Micros> {
        self.due.next_due()
    }

    /// A form's timer fired (C24): its clear is written, and its form is started on its node with the world as
    /// actor, keyed by the timer; its run or its refusal by name is kept in [`Acts::fired`]. Its needs are decided at
    /// its due time on the world's state then, as an act's are at commit (#3991): a bell already hushed is not faded
    /// again. A refusal is written as a [`TIMER_REFUSED`] entry on the thing, so why the thing never changed is seen.
    fn timer_fired(&mut self, tree: &Tree, bodies: Option<&mut Bodies>, t: &Timer, tick: u64) {
        let Some((node, form)) = self.timers.remove(&t.id) else {
            return;
        };
        // A timer the tree no longer holds went with its thing (a removal drops its timers) or was never written: it
        // has nothing to clear and no thing to write on, and an entry on a node gone would sink the tick's other world
        // entries with it.
        if !tree.timers().contains_key(&t.id) || tree.handle(node).is_none() {
            return;
        }
        self.forms.out.push(Effect {
            envelope: replica::effects::Envelope {
                sequence: 0,
                at: t.due,
                cause: replica::effects::Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node,
            },
            body: Body::Timers(vec![TimerRec::Clear { timer: t.id }]),
            events: None,
            rest: replica::effects::Rest::new(),
        });
        let name = form
            .as_str()
            .split_once(':')
            .map_or(form.as_str(), |(_, f)| f);
        let entry = tree
            .handle(node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n).map(std::borrow::Cow::into_owned));
        let asked = match entry {
            None => Err(refusal("thing-missing", replica::world_model::show(node))),
            Some(entry) => {
                let intent = Intent {
                    id: t.id,
                    expiry: t.due,
                    actor: Actor::World,
                    digest: replica::ids::sha256(
                        &replica::encode::encode(&t.id.to_value()).unwrap_or_default(),
                    ),
                };
                let none = skills::form_runner::Args::new();
                let limits = limits(bodies.as_deref());
                match crate::needs::check(
                    tree,
                    bodies.as_deref(),
                    Entries::of(&self.kinds, &self.closed),
                    &self.forms.out,
                    node,
                    node,
                    &entry,
                    name,
                    &none,
                    t.due,
                ) {
                    Err(e) => Err(e.words_only()),
                    Ok(()) => self.with(tree, bodies, (tick, t.due), |forms, w| {
                        let steps = skills::form_runner::bind(&entry, name)?;
                        let effects = skills::form_runner::bind_effects(&entry, name)?;
                        forms.start(w, node, node, intent, steps, effects, limits, t.due)
                    }),
                }
            }
        };
        match &asked {
            Ok(Asked::Started(run) | Asked::Running(run)) => {
                self.runs.insert(*run, t.id);
                self.timer_runs.insert(t.id, (t.clone(), name.to_owned()));
            }
            Ok(_) => {}
            Err(e) => self.forms.out.push(timer_refused(t, node, name, e)),
        }
        self.fired.push((t.id, asked));
    }

    /// What the forms wrote, to be numbered and applied. The forms' timers set there go on the due list, and those
    /// cleared come off it (C24).
    pub fn out(&mut self) -> Vec<Effect> {
        let out = std::mem::take(&mut self.forms.out);
        self.effect_timers(&out);
        out
    }

    /// `r`, the refusal of act `intent`, without the names of those of `bodies` that its asker may not see.
    pub fn named_to(
        &self,
        tree: &Tree,
        intent: Id,
        mut r: Refusal,
        bodies: impl Iterator<Item = Id>,
    ) -> Refusal {
        let Some(asker) = self.forms.asker(intent) else {
            return r;
        };
        for body in bodies {
            if r.detail.contains(&replica::world_model::show(body))
                && !self.tells_of(tree, body, asker)
            {
                r.detail = crate::unstick::unnamed(&r.detail, body);
            }
        }
        r
    }

    /// Whether `body` may do the act that opens again what `out`, act `intent`'s, shuts (#11564), once `out` is written; else
    /// why not, in no words where whoever is told may not be told of `body`.
    pub fn opens(
        &self,
        world: (&Tree, Option<&Bodies>, &[Effect]),
        intent: Id,
        body: Id,
        by: &crate::follows::Opener,
        now: Micros,
    ) -> Result<(), String> {
        let told = (self.closed).tells_of(world.0, body, self.forms.asker(intent));
        self.may_open(world, body, by, now)
            .map_err(|why| if told { why } else { String::new() })
    }

    fn may_open(
        &self,
        (tree, bodies, out): (&Tree, Option<&Bodies>, &[Effect]),
        body: Id,
        by: &crate::follows::Opener,
        now: Micros,
    ) -> Result<(), String> {
        let node = by.node;
        if !self.tells_of(tree, node, body) {
            return Err("it is kept from it".into());
        }
        let entry = (tree.handle(node).and_then(|h| tree.node(h)))
            .and_then(|n| entry_in(&self.kinds, tree, &n))
            .ok_or("it is gone")?;
        let nobody = BTreeMap::<Id, BTreeSet<Id>>::new();
        self.forms
            .may_or_linking(tree, &nobody, &|_| None, body, node, &entry, &by.form)
            .map_err(|r| r.detail)?;
        let world = (tree, bodies, Entries::of(&self.kinds, &self.closed), out);
        crate::needs::once_written(world, body, node, (&entry, &by.form), now)
            .map_err(|t| t.refusal.detail)
    }

    /// Timer `t`'s run ended as `how`: refused for who or what stands or lies where its thing would, it is set again a
    /// while later (#11564), as nobody else asks for it.
    fn timer_over(&mut self, tree: &Tree, t: Timer, how: &str, now: Micros) {
        let key = (t.node, t.name.clone());
        let tries = self.again.get(&key).copied().unwrap_or(0);
        let (Some(wait), Some(_)) = (crate::follows::asks_again(how, tries), tree.handle(t.node))
        else {
            self.again.remove(&key);
            return;
        };
        let pending = tree
            .timers_on(t.node)
            .any(|(id, p)| id != t.id && p.name == t.name);
        let Ok(timer) = self.mint.mint() else { return };
        if pending {
            return;
        }
        self.again.insert(key, tries.saturating_add(1));
        self.forms.out.push(Effect {
            envelope: replica::effects::Envelope {
                sequence: 0,
                at: now,
                cause: replica::effects::Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node: t.node,
            },
            body: Body::Timers(vec![TimerRec::Set {
                timer,
                due: now.saturating_add(wait),
                name: t.name,
            }]),
            events: None,
            rest: replica::effects::Rest::new(),
        });
    }

    /// After a tick's commits, `effects`: the timers of the refills that are due and that nothing started
    /// ([`crate::refill`]), to be written by the world and handed back to [`Acts::effect_timers`].
    pub fn refills(&mut self, tree: &Tree, effects: &[Effect], now: Micros) -> Vec<Effect> {
        let entry = |n: &replica::tree::NodeRef<'_>| entry_as_written(&self.kinds, tree, n);
        (self.refills).due(tree, effects, &entry, &mut self.mint, now)
    }

    /// After a tick's commits, `effects`: the timers of the reactions they begin ([`crate::reacts`]), to be written by the
    /// world and handed back to [`Acts::effect_timers`].
    pub fn reactions(
        &mut self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        effects: &[Effect],
        now: Micros,
    ) -> Vec<Effect> {
        let entry = |n: &replica::tree::NodeRef<'_>| {
            entry_as_written(&self.kinds, tree, n).map(std::borrow::Cow::into_owned)
        };
        let ready = |node: Id, entry: &Json, form: &str| {
            let entries = Entries::of(&self.kinds, &self.closed);
            let (out, none) = (&self.forms.out, skills::form_runner::Args::new());
            crate::needs::check(
                tree, bodies, entries, out, node, node, entry, form, &none, now,
            )
            .is_ok()
        };
        let world = crate::reacts::Now {
            tree,
            bodies,
            closed: &self.closed,
            entry: &entry,
            ready: &ready,
            at: now,
        };
        self.reacts.due(&world, effects, &mut self.mint)
    }

    /// Install timers only once their effect group is accepted for writing.
    pub fn effect_timers(&mut self, effects: &[Effect]) {
        for e in effects {
            let Body::Timers(ts) = &e.body else { continue };
            for t in ts {
                match t {
                    TimerRec::Set { timer, due, name } => {
                        let set = self.due.set(Timer {
                            node: e.envelope.node,
                            id: *timer,
                            due: *due,
                            name: name.clone(),
                        });
                        if set.is_ok() {
                            self.timers.insert(*timer, (e.envelope.node, name.clone()));
                        }
                    }
                    TimerRec::Clear { timer } => {
                        if self.timers.remove(timer).is_some() {
                            let _ = self.due.clear(e.envelope.node, *timer);
                        }
                    }
                }
            }
        }
    }

    /// Entries [`Acts::out`] handed back that the world refused to write: the timers they set come off the due list.
    pub fn unwritten(&mut self, effects: &[Effect]) {
        for e in effects {
            let Body::Timers(ts) = &e.body else { continue };
            for t in ts {
                if let TimerRec::Set { timer, .. } = t
                    && self.timers.remove(timer).is_some()
                {
                    let _ = self.due.clear(e.envelope.node, *timer);
                }
            }
        }
    }

    /// Runs that started late since the last call (#4187: an act that waited on its body's posture step), each
    /// with its intent.
    pub fn started_late(&mut self) -> Vec<(Id, sim::forms::RunId)> {
        std::mem::take(&mut self.forms.late)
            .into_iter()
            .filter_map(|run| Some((*self.runs.get(&run)?, run)))
            .collect()
    }

    /// Runs that began to wait on a way out of a standing place since the last call (#7472), each with its intent and
    /// the reason, `way-out-blocked` and its words.
    pub fn waits(&mut self, tree: &Tree) -> Vec<(Id, sim::forms::RunId, &'static str, String)> {
        // #8853: each body standing still in a sit's way is told once, by the world's own entry, as a stalled walk
        // tells one (`souls:make-way`). Nobody learns of a body it may not see: with either kept from the other by
        // the one hiding rule, no entry is written and the one who waits reads "somebody".
        let mut words = BTreeMap::new();
        for w in std::mem::take(&mut self.forms.in_way) {
            let closed = &*self.closed;
            let told = closed.tells_both(tree, w.by, w.waiter);
            if w.tell && told {
                // #8941: the place's point, field 6, is public and logged ([`crate::unstick::place_shown`]).
                let thing = crate::unstick::thing_shown(closed, tree, w.thing);
                let shown = crate::unstick::place_shown(closed, tree, w.thing, w.to);
                self.forms
                    .out
                    .push(crate::unstick::in_way(&w, thing, shown));
            }
            words.insert(
                w.intent,
                crate::unstick::way_waits(w.thing, told.then_some(w.by)),
            );
        }
        std::mem::take(&mut self.forms.waits)
            .into_iter()
            .filter_map(|(run, r)| {
                let id = *self.runs.get(&run)?;
                let said = match words.remove(&id) {
                    Some(said) if r.name == sim::forms::WAY_WAITS => said,
                    _ => r.detail,
                };
                Some((id, run, r.name, said))
            })
            .collect()
    }

    /// How run `run` of `body`, whose last walk to `thing` got there, goes on (#9248): with both bodies' room from every
    /// other where it stands, or stepped to the nearest place that has it. A body that joins a role whose places are
    /// near the thing (`within_mm`) stays that near it. Where no step finds a place and a look at all of that ground,
    /// where it is no more than a step's length about the thing, finds none either ([`Bodies::full_about`]), the run is
    /// refused [`PLACE_FULL`], naming who is there; else it stays where its walk ended.
    fn settled(
        &self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        run: RunId,
        body: Id,
        thing: Id,
    ) -> Settle {
        let Some(b) = bodies else {
            return Settle::Here;
        };
        let about = b.runner.controller.body(body).and_then(|m| {
            let h = tree.handle(thing)?;
            let to = tree.handle(sim::walk::node_of(m))?;
            let at = xform_to(tree, h, to).ok()?.point(Vec3::ZERO).ok()?;
            let n = tree.node(h)?;
            let entry = entry_in(&self.kinds, tree, &n)?;
            let made = self.forms.links_made(run);
            let within = entry
                .get("roles")?
                .obj()?
                .iter()
                .filter(|(role, _)| {
                    let ty = replica::audience::link_type(n.kind().as_str(), role);
                    made.iter().any(|m| m.as_str() == ty)
                })
                .filter_map(|(role, _)| skills::form_runner::role_within(&entry, role))
                .min()?;
            Some((at, within))
        });
        match b.stand_apart(body, about) {
            sim::unstick::Rest::Stepping => return Settle::Stepping,
            sim::unstick::Rest::Room => return Settle::Here,
            sim::unstick::Rest::Crowded(_) => {}
        }
        let near = about.filter(|&(_, within)| within <= sim::unstick::BACK_MAX);
        let Some((by, within)) = near.and_then(|a| Some((b.full_about(body, a)?, a.1))) else {
            return Settle::Here;
        };
        let by: Vec<Option<Id>> = by
            .into_iter()
            .map(|id| self.tells_of(tree, id, body).then_some(id))
            .collect();
        Settle::Full(refusal(PLACE_FULL, place_full(thing, within, &by)))
    }

    /// Runs that ended since the last call: each one's intent, its ending's name and, for [`BLOCKED`], what blocked
    /// its walk, or for a step the world refused, the refusal's words (a move out of reach: how far, what reach).
    ///
    /// #8941: a sit refused at its wait's bound (`place-way-taken`) names the body then in its way; with either kept
    /// from the other by the one hiding rule (`tree`'s), its words say "somebody", as the wait's own words do.
    pub fn ended(&mut self, tree: &Tree, now: Micros) -> Vec<(Id, String, Option<String>)> {
        self.short.clear();
        self.stated.clear();
        let named = std::mem::take(&mut self.forms.way_named);
        std::mem::take(&mut self.forms.ended)
            .into_iter()
            .filter_map(|e| {
                let why = self.blocked.remove(&e.body);
                let held = self.held_short.remove(&e.body);
                let approach = self.approached.remove(&e.body);
                let why = why.filter(|_| e.how.as_str() == BLOCKED).or(e.why);
                let why = match named.get(&e.run) {
                    Some(&by)
                        if !self.tells_of(tree, by, e.body) || !self.tells_of(tree, e.body, by) =>
                    {
                        why.map(|w| crate::unstick::unnamed(&w, by))
                    }
                    _ => why,
                };
                // #9344: how far it is, then who stopped the walk, and no point to stand at past them.
                let held = held.filter(|_| e.how.as_str() == "out-of-reach");
                let next = e.next.filter(|_| held.is_none());
                let why = match (why, held) {
                    (Some(w), Some(by)) => Some(held_short(&w, &by)),
                    (why, held) => why.or(held),
                };
                let id = self.runs.remove(&e.run)?;
                if let Some((t, _)) = self.timer_runs.remove(&id) {
                    self.timer_over(tree, t, e.how.as_str(), now);
                }
                // Known still: an effect of it is in the log.
                if approach && e.how.as_str() == BLOCKED && !self.forms.known(id) {
                    self.short.insert(id);
                }
                if next.is_some() || e.said.is_some() {
                    self.stated.insert(id, (next, e.said));
                }
                Some((id, e.how.as_str().to_owned(), why))
            })
            .collect()
    }

    /// #8122: the act of `intent` (`namespace:form`) and the thing it was done at, for the entry that ends it and that
    /// everyone gets: only an act all of which is everyone's ([`replica::rules::open_to_all`]), at a thing and with
    /// things kept from nobody as it began and as it is asked now ([`ToldAct::open`]). Asked once, as the act ends.
    pub(crate) fn tellable(&mut self, tree: &Tree, intent: Id) -> Option<(String, Id)> {
        let t = self.told.remove(&intent)?;
        t.open(tree, &self.closed).then_some((t.verb, t.node))
    }

    /// #9767: the seat `intent`'s act was given of several equally near, in words for the entry that ends it: the thing,
    /// its kind and the seat's name (`eden:bench ab:12, place right, one of several equally near`). Asked once, as the
    /// act ends.
    pub(crate) fn given_seat(&mut self, tree: &Tree, intent: Id) -> Option<String> {
        let (on, slot) = self.evenly.remove(&intent)?;
        let node = tree.node(tree.handle(on)?)?;
        Some(format!(
            "{} {}, place {}, one of several equally near",
            replica::world_model::plain(node.kind().as_str()),
            replica::world_model::show(on),
            slot_name(tree, &self.kinds, on, slot).unwrap_or_else(|| slot.to_string()),
        ))
    }

    /// Whether `intent`'s run, one of those the last [`Acts::ended`] gave, was cut short on its way: its approach walk
    /// ended [`BLOCKED`] before any effect of it, so another thing may be tried for it (#8276).
    pub fn stopped_short(&self, intent: Id) -> bool {
        self.short.contains(&intent)
    }

    /// What `intent`'s run, one of those the last [`Acts::ended`] gave, was refused with beside its words: the step
    /// (#9480) and the words in their parts.
    pub fn stated(&mut self, intent: Id) -> sim::forms::Stated {
        self.stated.remove(&intent).unwrap_or_default()
    }

    /// A timer's run whose entries the world refused to write at `at` (#3991): the [`TIMER_REFUSED`] entry naming why,
    /// on its thing, when `id` is a timer's run still going; none for any other.
    pub fn timer_unwritten(&self, id: Id, e: &Refusal, at: Micros) -> Option<Effect> {
        let (t, form) = self.timer_runs.get(&id)?;
        let mut entry = timer_refused(t, t.node, form, e);
        entry.envelope.at = at;
        Some(entry)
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
mod gateway_walk_tests {
    use super::*;

    #[test]
    fn a_gateway_walks_route_time_includes_margin_and_links_with_no_ceiling() {
        let walk = crate::bodies::WALK;
        // 10 s of walking, 5 s of margin, and the ladder's 15 s climb (0.133 N1).
        assert_eq!(walk_span(14_000, 0, walk, walk), 30_000_000);
        assert_eq!(walk_span(14_000, 2, walk, walk), 40_000_000);
        assert!(walk_span(20_000, 0, walk, walk) > 14_000_000);
        assert!(walk_span(70_000, 0, walk, walk) >= 75_000_000);
        // A 600 m route is not capped at the old 180 s: 429 s of walking, plus half again.
        assert!(walk_span(600_000, 0, walk, walk) > 600_000_000);
        assert_eq!(walk_span(u64::MAX, usize::MAX, walk, walk), Micros::MAX);
    }

    #[test]
    fn a_gateway_walks_expected_time_is_its_route_at_its_gait_with_no_margin() {
        // #6621: 14 m at walking pace is 10 s expected; its deadline is 30 s.
        let walk = crate::bodies::WALK;
        assert_eq!(travel_time(14_000, walk), 10_000_000);
        assert!(travel_time(14_000, walk) < walk_span(14_000, 0, walk, walk));
        assert!(
            travel_time(140_000, crate::bodies::speed(Some("run"))) < travel_time(140_000, walk)
        );
        assert_eq!(travel_time(u64::MAX, 0), Micros::MAX);
    }

    #[test]
    fn trial_0137_a_run_is_told_less_time_than_a_walk_for_the_same_way() {
        // 140 m: 100 s walking, 50 s margin, 15 s ladder. A run's 35 s and 17.5 s margin are under the walking time,
        // so it is given the 100 s a run held to walking pace takes, and the ladder's 15 s.
        let walk = crate::bodies::WALK;
        let span = |gait: Option<&str>| walk_span(140_000, 0, crate::bodies::speed(gait), walk);
        assert_eq!(span(None), 165_000_000);
        assert_eq!(span(Some("run")), 115_000_000);
        assert!(span(Some("jog")) < span(None) && span(Some("run")) <= span(Some("jog")));
        assert!(
            span(Some("wade")) > span(None),
            "a slower gait is given more"
        );
    }

    /// #8641: in a slow world a run held to that world's walk still ends by its arrival; in a fast one a walker behind a
    /// loaded crew, which keeps the engine's own pace, does.
    #[test]
    fn a_walk_is_never_given_less_than_the_way_behind_the_slowest_walker_of_its_world() {
        let own = crate::bodies::WALK;
        for (walk, run) in [(own / 2, own), (own * 2, own * 2), (own, 4_000_000)] {
            let slowest = travel_time(140_000, walk.min(own));
            assert!(
                walk_span(140_000, 0, run, walk) > slowest,
                "a walk of {walk}"
            );
        }
        // A form's walk: as far as ever in a slow world, and never less time than before.
        let most = [own / 2, own, own * 2].map(walk_most);
        assert_eq!(most, [2 * WALK_MOST, WALK_MOST, WALK_MOST]);
    }
}

#[cfg(test)]
mod number_tests {
    use super::*;

    /// #3703: a whole number a form takes as an int or a duration is a value; any other names a slot.
    #[test]
    fn whole_numbers_a_form_takes_as_counts_are_values_and_others_slots() {
        let entry = replica::rules::json::parse(
            r#"{"forms":{"post":{"takes":{"start":{"type":"duration"},"n":{"type":"int"},"spot":{"type":"slot"}}}}}"#,
        )
        .expect("an entry");
        let given = BTreeMap::from([
            ("start".to_owned(), 1_800_000_000_000_000u64),
            ("n".to_owned(), 3),
            ("spot".to_owned(), 2),
            ("other".to_owned(), 1),
        ]);
        let (counts, slots) = numbers(&entry, "post", &given);
        assert_eq!(
            counts,
            skills::form_runner::Args::from([
                ("n".to_owned(), skills::form_runner::Arg::Int(3)),
                (
                    "start".to_owned(),
                    skills::form_runner::Arg::Int(1_800_000_000_000_000)
                ),
            ])
        );
        assert_eq!(
            slots,
            BTreeMap::from([("other".to_owned(), 1), ("spot".to_owned(), 2)])
        );
        // A number past i64 stays a slot number, refused there by name.
        let huge = BTreeMap::from([("n".to_owned(), u64::MAX)]);
        assert_eq!(numbers(&entry, "post", &huge).1, huge);
    }
}

#[cfg(test)]
mod aim_tests {
    use super::*;

    /// #5883 review: walkers to one standing slot of several places join one after another, and a holder leaves while
    /// two of them walk. Each keeps the place it was first given for its whole walk (its route is fixed when the walk
    /// begins); no two are given one place; a later walker takes the lowest place no walker has and no body stands on.
    #[test]
    fn i5883_each_walker_keeps_its_place_through_staggered_joins_and_a_leave() {
        let id = |n| Id::new(Scope([0x58; 16]), n).unwrap();
        let (floor, other) = ((id(100), 1), (id(101), 1));
        let (e, c, d, f) = ((id(1), 0), (id(3), 0), (id(4), 0), (id(5), 0));
        let mut aims = BTreeMap::new();
        let none = |_: u32, _: Id| false;
        let all: Vec<u32> = (0..8).collect();
        // a holder stands in place 0: C walks in and is given 1, then D joins (staggered) and is given 2
        let held = &all[1..];
        assert_eq!(
            aim_places(&mut aims, floor, &[c], held, &none),
            vec![(c, 1)]
        );
        assert_eq!(
            aim_places(&mut aims, floor, &[c, d], held, &none),
            vec![(c, 1), (d, 2)]
        );
        // the holder leaves while both walk: place 0 is free again, and neither is moved off its place
        assert_eq!(
            aim_places(&mut aims, floor, &[c, d], &all, &none),
            vec![(c, 1), (d, 2)]
        );
        // E (a lower id) joins after: the lowest place no walker has, not C's
        assert_eq!(
            aim_places(&mut aims, floor, &[e, c, d], &all, &none),
            vec![(e, 0), (c, 1), (d, 2)]
        );
        // C is handed in (its place held, it walks no more): the others keep theirs; F is given the next place no body
        // stands on (someone stands on 3)
        aims.remove(&c);
        let held: Vec<u32> = all.iter().copied().filter(|&k| k != 1).collect();
        let on3 = |k: u32, _: Id| k == 3;
        assert_eq!(
            aim_places(&mut aims, floor, &[e, d, f], &held, &on3),
            vec![(e, 0), (d, 2), (f, 4)]
        );
        // a walker now bound for another seat is given a place there, not its old one
        assert_eq!(
            aim_places(&mut aims, other, &[f], &all, &none),
            vec![(f, 0)]
        );
        assert_eq!(aims[&f], (other.0, other.1, 0));
        // no free place: no aim
        assert_eq!(
            aim_places(&mut BTreeMap::new(), floor, &[f], &[], &none),
            vec![]
        );
    }
}

#[cfg(test)]
mod tests;
