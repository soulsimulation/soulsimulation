//! An agent puts its held thing down (Engine v2 E4's caller, #3604): the intent `hands:set-down`, checked off the
//! clock thread by the edit checker's thread ([`crate::answers`]) and committed at a tick with lookups only.
//!
//! - **The intent.** Verb [`VERB`], its target the thing held. Parameter 1 the word (`replica::kinds::place::Word`,
//!   by its placements name under [`NS`], `place:next_to`; `here` when absent), 2 the anchor (an id, for the words
//!   that need one), 3 the facing: a node's id (toward it) or `place:to_wall`; absent, as it was.
//! - **Off the clock** ([`check`]): on the newest frozen copy at or after the intent's arrival, with the acting body
//!   stood where the controller has it (Souls' bodies are not written to the tree as they walk), E4's
//!   `sim::setdown::plan` chooses the place on the checker's own town's ground, `sim::setdown::part` makes its one
//!   part, and G2's rule judges it on the town (`sim::edit::safety::check_on`, the call `sim::setdown::judge_on`
//!   makes, its guard kept for the commit), then for resting inside another thing's solid (`edit.overlaps-thing`,
//!   #8001). Refused by name: E4's (`not-held`, `setdown.no-room`, ...) and G2's.
//! - **At the tick** ([`still_held`] and the guard's judge): the thing is still in the same hand of the same body
//!   and its new parent still stands; the bodies as they stand now are judged by the kept guard (lookups only).
//!   Then the entries are written as one part under the intent: one receipt.
//! - **Within reach** (#8798): the place is chosen within the reach a form's own put has (`acts::reach_um`, the body's
//!   size included), from where the body is to the thing's outline there, and asked again at the tick against where the
//!   body is then ([`still_near`]): one that walked away meanwhile is refused `out-of-reach`, the thing in its hand.
//!   What the world itself sets down (a leave's, a retire's, a crew's) never comes through here.
//!
//! - **Things made at a body's feet** ([`check_makes`], #6575): the same check for a form's `create` into `here`. Each
//!   kind is planned as E4's make (`What::Make`, `here`, as it was), in the order asked, on a copy of the tree that
//!   already holds the pieces before it, so no two take one spot; one G2 guard is kept for them all. All or none.
//!   Flat things only for now: a kind walkers go round needs the walkers' maps a set-down prepares. Each is within the
//!   same reach, less how far the body may have moved by the tick that writes them (`acts::judge_made`).
//!
//! Not here: walking to the spot (a move's), the form that asks for a make (#6520), a thing's lifetime (F10).

use replica::apply::Replica;
use replica::edit::{BURIES, CUTS_OFF, Unsafe};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Refusal, Rest, Told, TransferRec,
};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use replica::encode::{Name, Value};
use replica::ids::{Id, Minter};
use replica::intents::{Intent, Stand, Target};
use replica::kinds::Kinds;
use replica::kinds::place::{Facing, Outlines, Word};
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{Place, Rules, Tree};
use replica::world_model::show;
use sim::compare::{Boxes, Pairs};
use sim::edit::safety::{self, Guard, Known, Who};
use sim::ground::scene::{slot_point, xform_to};
use sim::setdown::{self as e4, What};
use sim::slots::hands::Entry;
use sim::walk::town::Town;

use crate::closed::Closed;
use crate::edit_places::point_of;

type R<T> = Result<T, Refusal>;

/// The verb of a set-down.
pub const VERB: &str = "hands:set-down";
/// The name by which a receipt says, beside its words, that what was put down counts as somebody else's now
/// (`replica::who_may::counts_as`).
pub const COUNTS_AS: &str = "souls:counts-as";
/// The namespace of a placement word or a facing in the intent: a text in a part is a namespaced name
/// (`v2/docs/effects.md`), so `here` is sent as `place:here`.
pub const NS: &str = "place:";

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// The live bodies a proposed resting outline would cover, including the part's own crew and seated bodies.
/// `outline` and the absolute bottom/top `band` are in `ground`'s frame, from the same physical geometry the
/// caller is about to commit. A member must step clear before that commit; a stranger makes it wait or choose
/// another place. This reads state only and returns bodies in id order, never moves them or repairs a landing.
///
/// Both physical contact and the new walk cut matter: a body just outside the load but inside its cut would be
/// left off legal ground and could move on restart. The cut uses the existing map clearance, while contact uses
/// the body's admitted radius and full height, including feet below the map's step-over band. Lying and slotted
/// bodies use the same conservative horizontal reach (radius plus admitted height) as `assembly::others`. One held
/// where its thing lists no point is at the point the thing's entry gives (`entries`, the world's, by kind), at world
/// time `now` (#8827); one in a seat that runs about its thing where its run has it at `now`, and one on a thing away on
/// its own course is in nobody's way (#8849).
pub fn landing_blockers(
    tree: &Tree,
    (entries, now): (&Json, Micros),
    controller: &sim::controller::Controller,
    ground: Id,
    outline: &[[i64; 2]; 4],
    band: [i64; 2],
) -> R<Vec<Id>> {
    let solid = replica::kinds::solid::Solid {
        ring: *outline,
        y0: band[0],
        y1: band[1],
    };
    descent_blockers(tree, (entries, now), controller, ground, &[solid], 0)
}

/// A vertical set-down occupies the full remaining descent until it comes
/// to rest. Only the final solid cuts the walking map. In particular, a
/// board passing knee height on the way to the floor still needs to miss
/// every body, but it never creates a knee-high obstacle there.
pub(crate) fn descent_blockers(
    tree: &Tree,
    (entries, now): (&Json, Micros),
    controller: &sim::controller::Controller,
    ground: Id,
    rest: &[replica::kinds::solid::Solid],
    rise: i64,
) -> R<Vec<Id>> {
    let standing = bodies_on(tree, (entries, now), controller, ground)?;
    blockers_among(&standing, rest, rise)
}

/// A body as a landing meets it: the point it stands at in the ground's frame, and its measure.
#[derive(PartialEq)]
pub(crate) struct Standing {
    id: Id,
    at: Vec3,
    radius_mm: i64,
    height_mm: i64,
    /// How much farther than its radius it may reach as it lies or sits, µm.
    long: i64,
}

/// [`descent_blockers`] of the bodies `standing` ([`bodies_on`]).
pub(crate) fn blockers_among(
    standing: &[Standing],
    rest: &[replica::kinds::solid::Solid],
    rise: i64,
) -> R<Vec<Id>> {
    use sim::ground::{BODY_HIGH, BODY_LOW, cut_round, scene};

    if rest.is_empty()
        || rise < 0
        || rest
            .iter()
            .any(|q| q.y1 <= q.y0 || q.y1.checked_add(rise).is_none())
    {
        let why = "a resting load needs an outline and a positive height span";
        return Err(refusal("setdown.body-check", why));
    }
    let bars = |b: &&Standing| {
        rest.iter().any(|q| {
            let touches = q.y1 + rise > b.at.y
                && q.y0 < b.at.y + b.height_mm * 1000
                && scene::within(&q.ring, [b.at.x, b.at.z], b.radius_mm * 1000 + b.long);
            let off_ground = q.y1 > b.at.y + BODY_LOW * 1000
                && q.y0 < b.at.y + BODY_HIGH * 1000
                && cut_round(&q.ring, [b.at.x, b.at.z], b.radius_mm);
            touches || off_ground
        })
    };
    let mut blocked: Vec<Id> = standing.iter().filter(bars).map(|b| b.id).collect();
    blocked.sort();
    Ok(blocked)
}

/// Where each body `controller` has stands on `ground` at `now`.
pub(crate) fn bodies_on(
    tree: &Tree,
    (entries, now): (&Json, Micros),
    controller: &sim::controller::Controller,
    ground: Id,
) -> R<Vec<Standing>> {
    let bad = |detail: String| refusal("setdown.body-check", detail);
    let frame = tree
        .handle(ground)
        .ok_or_else(|| bad("no resting ground".into()))?;
    let to_root = xform_to(tree, frame, tree.root()).map_err(&bad)?;
    let [w, x, y, z] = to_root.rot.parts();
    let inverse = if w == 0 {
        to_root.rot
    } else {
        replica::pose::Quat::new(w, -x, -y, -z).map_err(|e| bad(format!("{e:?}")))?
    };
    let mut out = Vec::new();
    for id in controller.ids() {
        let body = controller
            .body(id)
            .ok_or_else(|| bad(format!("no body {}", show(id))))?;
        let build = controller
            .build(id)
            .ok_or_else(|| bad(format!("no build {}", show(id))))?;
        let from = tree
            .handle(body.pose.frame.node)
            .ok_or_else(|| bad(format!("no frame for {}", show(id))))?;
        // A rider on a thing away on its own course is not where the tree has it, and not in the way of a landing.
        if e4::carried_away(tree, body.pose.frame, now) {
            continue;
        }
        // Its slot's point, where its run has it now for a seat that runs about its thing (#8849).
        let slot = e4::body_on(
            tree,
            body.pose.frame,
            Vec3::ZERO,
            &|thing, slot| point_of(tree, entries, thing, slot),
            now,
        )
        .map_err(|r| bad(format!("no slot for {}: {r}", show(id))))?;
        let in_frame = body
            .pose
            .position
            .plus(slot)
            .map_err(|e| bad(format!("{e:?}")))?;
        let world = xform_to(tree, from, tree.root())
            .and_then(|x| x.point(in_frame))
            .map_err(&bad)?;
        let relative = Vec3::new(
            world.x - to_root.pos.x,
            world.y - to_root.pos.y,
            world.z - to_root.pos.z,
        );
        let at = inverse
            .rotate(relative)
            .map_err(|e| bad(format!("{e:?}")))?;
        let lies = controller
            .input(id)
            .ok_or_else(|| bad(format!("no input for {}", show(id))))?
            .stance
            == sim::controller::Stance::Lie;
        let long = if lies || body.pose.frame.slot.is_some() {
            build.height_mm * 1000
        } else {
            0
        };
        out.push(Standing {
            id,
            at,
            radius_mm: build.size.radius_mm(),
            height_mm: build.height_mm,
            long,
        });
    }
    Ok(out)
}

/// A set-down as the clock thread takes it, for the checker.
#[derive(Clone, Debug)]
pub struct Ask {
    pub id: Id,
    pub soul: Id,
    pub body: Id,
    pub thing: Id,
    pub word: Word,
    pub anchor: Option<Id>,
    pub facing: Facing,
    /// The replica's version at its arrival: it is planned on a copy at least this new.
    pub planned: u64,
    pub at: Micros,
    /// The world time the clock had got to as it was taken (#8906): the start of the newest tick due, later than `at`
    /// when the world runs behind its clock (a restart running the ticks it owes, each at its own past start). What
    /// moves by a formula of world time (a seat on its run, a thing on its course) is read at this time, where the
    /// clock, and so every page, has it: never where it was at the owed tick.
    pub clock: Micros,
}

impl Ask {
    /// The things its words name: the place word's thing and the thing it faces. What it puts is in its own hand, never
    /// hidden from it. The hiding rule is asked of these at intake and again at the commit (#8901, #8921).
    pub fn named(&self) -> [Option<Id>; 2] {
        let toward = match self.facing {
            Facing::Toward(t) => Some(t),
            _ => None,
        };
        [self.anchor, toward]
    }
}

/// A set-down checked off the clock: the hand it is taken from, its entries, the parent it goes to, whether it asks
/// for G3's rebuild, G2's guard, and the Souls' bodies on the copy (those the controller holds are judged where it
/// has them at the commit).
pub struct Checked {
    pub thing: Id,
    pub body: Id,
    pub hand: u64,
    pub parent: Id,
    pub entries: Vec<Entry>,
    pub walk: bool,
    pub guard: Guard,
    pub souls: Vec<Who>,
    /// The reach it was chosen within, and the thing's outline in `parent`'s frame ([`still_near`]).
    pub reach: e4::Reach,
    pub outline: Vec<sim::activity::carry::Quad>,
    /// The height of the floor or ground it goes onto, in `parent`'s frame (`e4::SetDown::rest`).
    pub rest: Option<i64>,
    /// Where the body stood when it was chosen (#8833: the node it stood on and the point in that node's frame, so the
    /// words and the fact come from one place): where a body that walked away since is sent back to. None for one that
    /// sat or lay.
    pub stood: Option<(Id, Vec3)>,
    /// Whether that node is the open ground, where the words give the plan alone.
    pub open: bool,
    /// What its words named ([`Ask::named`]), asked the hiding rule again at the commit (#8921).
    pub named: [Option<Id>; 2],
    /// What it is put on, where in `parent` it goes, and what was near that point when it was chosen ([`came`]).
    pub surface: Id,
    pub at: Vec3,
    pub beside: BTreeMap<Id, Rests>,
    /// Whether what it goes in and what it stands on were private to someone else when it was chosen ([`shut`]).
    pub shut: [bool; 2],
}

/// The ask of intent `id` driving `body`: its thing, words and facing, or the reason it is not one. `at`: the tick's
/// start it is taken at, and how far the clock had got by then ([`Ask::clock`]).
pub fn read(
    intent: &Intent,
    id: Id,
    body: Id,
    planned: u64,
    (at, clock): (Micros, Micros),
) -> Result<Ask, &'static str> {
    let Some(Target::Node(thing)) = intent.target else {
        return Err("setdown.no-thing");
    };
    let p = &intent.parameters;
    let word = match p.get(&1) {
        None => Word::Here,
        Some(Value::Text(t)) => t
            .as_str()
            .strip_prefix(NS)
            .and_then(Word::from_name)
            .ok_or("setdown.unknown-word")?,
        Some(_) => return Err("setdown.unknown-word"),
    };
    let id_at = |k| match p.get(&k) {
        None => Ok(None),
        Some(v) => replica::effects::read_id(v)
            .map(Some)
            .map_err(|_| "arg-malformed"),
    };
    let anchor = id_at(2)?;
    let facing = match p.get(&3) {
        None => Facing::AsItWas,
        Some(Value::Text(t)) if t.as_str().strip_prefix(NS) == Some("to_wall") => Facing::ToWall,
        Some(Value::Text(t)) if t.as_str().strip_prefix(NS) == Some("as_it_was") => Facing::AsItWas,
        Some(_) => Facing::Toward(id_at(3)?.ok_or("arg-malformed")?),
    };
    Ok(Ask {
        id,
        soul: match intent.actor {
            Actor::Soul(s) => s,
            _ => body,
        },
        body,
        thing,
        word,
        anchor,
        facing,
        planned,
        at,
        clock,
    })
}

/// What a put that names a place sets down: the thing, the word and the anchor ([`of_form`]).
pub type PutDown = (Id, Word, Option<Id>);

/// A form's put that names a place, not a slot (#7246): `{"step": "put", "place": {"at": .., "anchor": ..}}`, as a
/// body's `put thing=<id> at=<placement> [anchor=<id>]` is written (SA-F11, #2883). It is the set-down this module
/// checks: the thing the step's `what` names (else the form's `reparent` effect's `what`, as the form runner reads a
/// put with no `what`), the word its `at` gives (a word, or an argument holding one) and the thing its `anchor` names
/// when the caller gave one. `None` for any other form (one with other steps, or effects besides its `reparent`);
/// refused `arg-missing` for a thing the caller left out and `setdown.unknown-word` for a word not in the placements
/// list. Facing stays as it was.
pub fn of_form(
    form: &Json,
    things: &BTreeMap<String, Id>,
    values: &skills::form_runner::Args,
) -> Option<Result<PutDown, &'static str>> {
    // Only a form that is that one put and nothing more: a form with other steps or other effects is the form
    // runner's, which would lose them here.
    let [step] = form.get("steps").and_then(Json::arr)? else {
        return None;
    };
    if step.get("step").and_then(Json::str) != Some("put") || step.get("slot").is_some() {
        return None;
    }
    let effects = form.get("effects").and_then(Json::arr).unwrap_or(&[]);
    if effects.len() > 1
        || effects
            .iter()
            .any(|e| e.get("change").and_then(Json::str) != Some("reparent"))
    {
        return None;
    }
    let place = step.get("place")?;
    fn arg(v: Option<&Json>) -> Option<&str> {
        v.and_then(|v| v.get("arg")).and_then(Json::str)
    }
    let what = step.get("what").or_else(|| {
        form.get("effects")
            .and_then(Json::arr)?
            .iter()
            .find(|e| e.get("change").and_then(Json::str) == Some("reparent"))?
            .get("what")
    });
    Some((|| {
        let key = arg(what).ok_or("arg-missing")?;
        let thing = *things.get(key).ok_or("arg-missing")?;
        let word = match (place.get("at").and_then(Json::str), arg(place.get("at"))) {
            (Some(w), _) => Some(w),
            (None, Some(a)) => match values.get(a) {
                Some(skills::form_runner::Arg::Name(n)) => Some(n.as_str()),
                None => return Err("arg-missing"),
                Some(_) => None,
            },
            (None, None) => Some(Word::Here.name()),
        }
        .and_then(|w| Word::from_name(w.strip_prefix(NS).unwrap_or(w)))
        .ok_or("setdown.unknown-word")?;
        let anchor = arg(place.get("anchor")).and_then(|a| things.get(a).copied());
        Ok((thing, word, anchor))
    })())
}

/// The copy's tree with `body` at `pose`, where the controller has it, or where the tree has it with none. A body held
/// in a slot its thing lists no point for, or one that moves about its thing, is put at the point it is at now
/// ([`e4::in_thing`], #8827), in the thing's own axes: every reader of this tree then finds it, and what it holds, where it is.
fn standing(copy: &Replica, entries: &Json, body: Id, pose: Option<Pose>, at: Micros) -> R<Tree> {
    let mut tree = copy.tree().frozen();
    let had = || {
        let n = tree.node(tree.handle(body)?)?;
        let (node, place) = (n.parent()?, n.place()?);
        Some(Pose {
            frame: Frame {
                node,
                slot: n.slot(),
            },
            position: place.position,
            orientation: place.orientation,
            support: place.support,
        })
    };
    let listed = |f: Frame| match (f.slot, tree.handle(f.node)) {
        (Some(slot), Some(h)) => {
            slot_point(&tree, h, slot).is_some() && e4::slot_course(&tree, f).is_none()
        }
        _ => true,
    };
    let pose = match pose.or_else(had) {
        Some(p) if !listed(p.frame) => Some(Pose {
            frame: Frame {
                node: p.frame.node,
                slot: None,
            },
            position: e4::in_thing(
                &tree,
                p.frame,
                p.position,
                &|thing, slot| point_of(&tree, entries, thing, slot),
                at,
            )?,
            support: Support::Surface {
                surface: p.frame.node,
                height: 0,
            },
            ..p
        }),
        _ => pose,
    };
    let Some(pose) = pose else { return Ok(tree) };
    let n = tree
        .handle(body)
        .and_then(|h| tree.node(h))
        .ok_or_else(|| refusal("intent.no-body", show(body)))?;
    let Some(parent) = n.parent() else {
        return Ok(tree);
    };
    let from = Frame {
        node: parent,
        slot: n.slot(),
    };
    let entry: Entry = (
        body,
        n.audience(),
        Body::Changes(vec![ChangeRec {
            change: Change::Reparent {
                node: body,
                from,
                pose,
            },
            rest: Rest::new(),
        }]),
    );
    let p = e4::part(
        copy.header(),
        tree.next(),
        at,
        body,
        Cause::World,
        vec![entry],
    )?;
    tree.apply(copy.header(), &p)?;
    Ok(tree)
}

/// Every Soul's body where it is, in the root's frame, with its size class: no place is chosen within its own class's
/// clearance of one, as that class's ground is cut round the thing (#6320). One held in a slot is at the slot's point,
/// as [`e4::body_in_root`] has it (#8827); where neither its thing nor the thing's entry (`entries`) gives one, the
/// thing's own place is kept clear for it. One in a seat that runs about its thing is where its run has it at world
/// time `at` (#8849); one on a thing away on its own course is left out: it is not where the tree has it.
pub(crate) fn stood(
    tree: &Tree,
    entries: &Json,
    bodies: &[Who],
    classes: &BTreeMap<Id, Size>,
    at: Micros,
) -> Vec<(Vec3, Size)> {
    let points = |thing, slot| point_of(tree, entries, thing, slot);
    bodies
        .iter()
        .filter_map(|w| {
            let Pose {
                frame, position, ..
            } = w.pose;
            let bare = Frame {
                slot: None,
                ..frame
            };
            if e4::carried_away(tree, frame, at) {
                return None;
            }
            let at = e4::body_in_root(tree, frame, position, &points, at)
                .or_else(|_| e4::body_in_root(tree, bare, position, &points, at))
                .ok()?;
            Some((at, classes.get(&w.body).copied().unwrap_or(Size::Standard)))
        })
        .collect()
}

/// How long a set-down looks for a place that comes down on nobody and shuts nobody in: judging one costs a cut of the
/// ground round it, in a dead end none of the many near may do, and every other set-down and edit asked meanwhile
/// waits for the same thread.
const LOOKS_FOR: Duration = Duration::from_millis(500);

/// [`LOOKS_FOR`]; in a debug build a test may set another, `$WORLDD_TEST_LOOKS_FOR_MS`, where it asks for the place found
/// and not for the time (#9535): on a busy machine half a second is too short for some. A release build has no such code.
fn looks_for() -> Duration {
    #[cfg(debug_assertions)]
    if let Ok(ms) = std::env::var("WORLDD_TEST_LOOKS_FOR_MS")
        && let Ok(ms) = ms.parse()
    {
        return Duration::from_millis(ms);
    }
    LOOKS_FOR
}

/// [`check_while`], looking on for [`looks_for`].
// A limit on this thread's own work, in real time: read off the clock thread, and nothing of it is written.
#[allow(clippy::disallowed_methods, clippy::too_many_arguments)]
pub fn check(
    a: &Ask,
    copy: &Replica,
    said: (&Json, &Closed),
    town: Option<&mut Town>,
    rules: &Rules,
    mint: &mut Minter,
    bodies: &[Who],
    classes: &BTreeMap<Id, Size>,
    souls: Vec<Who>,
) -> Result<Checked, Told> {
    let (began, most) = (Instant::now(), looks_for());
    let mut on = || began.elapsed() < most;
    check_while(
        a, copy, said, town, rules, mint, bodies, classes, souls, &mut on,
    )
}

/// Checks `a` off the clock thread on `copy` and the checker's `town` (its open ground's), with `bodies` the Souls'
/// bodies as G2 judges them (the controller's where it holds them), `classes` each body's size class where it is not
/// the standard (the clock's snapshot), and `souls` the copy's. `entries` are the world's, by kind, and
/// `closed` the closed kinds among them: a table its Soul may not see is never named as the next step. `on`: asked after
/// each place that G2's rule refuses, whether to go on to the next.
#[allow(clippy::too_many_arguments)]
pub fn check_while(
    a: &Ask,
    copy: &Replica,
    (entries, closed): (&Json, &Closed),
    town: Option<&mut Town>,
    rules: &Rules,
    mint: &mut Minter,
    bodies: &[Who],
    classes: &BTreeMap<Id, Size>,
    souls: Vec<Who>,
    on: &mut dyn FnMut() -> bool,
) -> Result<Checked, Told> {
    let town = town.ok_or_else(|| refusal("setdown.no-ground", "the zone has no open ground"))?;
    let pose = bodies.iter().find(|w| w.body == a.body).map(|w| w.pose);
    let held = match pose {
        Some(p) => p.frame,
        None => placed(copy.tree(), a.body)?.0,
    };
    // Whether it stands: a seat it was in is no point to send it back to (#8827).
    let stands = held.slot.is_none();
    // #8833: a rider refused while what it rides is under way is told where it gets off next as a fact too.
    let tree = standing(copy, entries, a.body, pose, a.clock).map_err(|r| {
        let frame = pose.map(|p| p.frame);
        way_off_told(copy.tree(), entries, a.body, frame, a.clock, r)
    })?;
    let open = town.ground;
    let hand = tree
        .handle(a.thing)
        .and_then(|h| tree.node(h))
        .filter(|n| n.parent() == Some(a.body))
        .and_then(|n| n.slot())
        .ok_or_else(|| {
            refusal(
                "not-held",
                format!("{} holds no {}", show(a.body), show(a.thing)),
            )
        })?;
    let standing = stood(&tree, entries, bodies, classes, a.clock);
    let (frame, position) = placed(&tree, a.body)?;
    let reach = reach_from(
        &tree,
        (frame, position),
        classes.get(&a.body).copied(),
        a.clock,
    )?;
    let ask = e4::Ask {
        soul: a.soul,
        body: a.body,
        what: What::Held(a.thing),
        word: a.word,
        anchor: a.anchor,
        facing: a.facing,
        bodies: &standing,
        reach: Some(reach),
        ahead: ahead_in(copy.tree(), entries, held),
    };
    let header = copy.header();
    let none = |_: &Name| None;
    let unseen = |id| closed.hidden_from(&tree, id, a.body);
    // A place where G2's rule refuses it is passed over for the next nearest; the first one's refusal is said only
    // where none is left, or it has looked for long enough.
    let (mut search, mut first): (e4::Search, Option<Unsafe>) = Default::default();
    let (planned, part, guard) = loop {
        // #8843: a body of another class out of reach is sent to a point on its own class's ground.
        let planned = town.with_grounds(reach.size, |_, ground, sized| {
            let mut w = e4::World {
                tree: &tree,
                rules,
                ground,
                sized,
                outlines: &none,
                unseen: &unseen,
                header,
                mint: &mut *mint,
            };
            e4::plan_from(&mut w, &ask, a.at, a.clock, &mut search)
        });
        // #8833: a place out of reach, with where to stand for it as a fact beside the words.
        let (planned, more) = match (planned, first.take()) {
            (Err(_), Some(u)) => return Err(in_the_way(&u, a.body, true).into()),
            (Err(n), None) => return Err(far_told(n, open)),
            (Ok(p), u) => {
                first = u;
                p
            }
        };
        // Judged as the body's: G2's bodies name their Soul by its body (`crate::buildsafe`), so the holder's own thing
        // is not counted in use by it.
        let part = e4::part(
            header,
            tree.next(),
            a.at,
            a.body,
            Cause::Intent(a.id),
            planned.entries.clone(),
        )?;
        // G2's rule as `sim::setdown::judge_on` calls it, its guard kept for the commit's lookups.
        let (guard, v) = safety::check_on(&tree, header, &part, bodies, &Known::of(town))
            .map_err(|e| refusal("setdown.unsafe-check", e))?;
        let Some(u) = v.first() else {
            break (planned, part, guard);
        };
        if ![BURIES, CUTS_OFF].contains(&u.name) {
            verdict(&v)?;
        }
        let first = first.get_or_insert_with(|| u.clone());
        if !more || !on() {
            return Err(in_the_way(first, a.body, false).into());
        }
    };
    // Then a thing that would rest inside another thing's solid (#8001), as `sim::setdown::judge_on` refuses it.
    let found = safety::overlaps(&tree, header, town.ground, &part)
        .map_err(|e| refusal("setdown.unsafe-check", e))?;
    // A set-down makes no joint: no pair is set aside as joined.
    if let Some(o) = safety::refused(&found, |_| false) {
        return Err(refusal(safety::OVERLAPS, o.text()).into());
    }
    let (parent, surface) = (planned.chosen.parent, planned.chosen.surface);
    let at = planned.chosen.pose.position;
    let beside = beside(copy.tree(), [parent, surface], at, (a.thing, &souls)).collect();
    Ok(Checked {
        thing: a.thing,
        body: a.body,
        hand,
        parent,
        entries: planned.entries,
        walk: planned.walk,
        guard,
        souls,
        reach,
        outline: planned.outline,
        rest: planned.rest,
        stood: stands.then_some((frame.node, position)),
        open: frame.node == open,
        named: a.named(),
        surface,
        at,
        beside,
        shut: not_ones_own(copy.tree(), [parent, surface], a.soul),
    })
}

/// #8833: `r`, the refusal of a set-down asked by a rider of a seat that runs about its thing while it may not act from
/// its place (`e4::in_thing`), with where it gets off next (`e4::way_off`) as a fact beside the words that say it: the
/// thing it rides and the stand point in that thing's own axes, true wherever the thing is, to ask again from, and
/// marked as no walk target (`Stand::carried`): its seat carries it there. The
/// words are `r`'s own. Any other refusal is `r` alone.
fn way_off_told(
    tree: &Tree,
    entries: &Json,
    body: Id,
    frame: Option<Frame>,
    at: Micros,
    r: Refusal,
) -> Told {
    let points = |thing, slot| point_of(tree, entries, thing, slot);
    let off = frame
        .or_else(|| placed(tree, body).ok().map(|p| p.0))
        .filter(|f| r.name == "setdown.frame" && !e4::rests(tree, *f, &points, at))
        .and_then(|f| Some((f.node, e4::way_off(tree, f, &points, at)?)));
    let Some((ride, p)) = off else {
        return r.into();
    };
    let bare = format!(
        "{} is under way with you on it; next: get off at its next stop, then ask again",
        show(ride)
    );
    Told {
        refusal: r,
        place: Some(Box::new(replica::effects::Place {
            stand: Stand {
                on: ride,
                at: [p.x, p.y, p.z],
                again: true,
                carried: true,
            },
            about: Some(ride),
            bare,
        })),
        next: None,
        said: None,
    }
}

/// #8833: why [`check`] planned nothing, as its asker is answered it: a place out of reach names where to stand for it
/// in the words and as a fact, the node and the point in its frame; `open` is the open ground, where the words give
/// the plan alone.
fn far_told(n: e4::NoPlan, open: Id) -> Told {
    let f = match n {
        e4::NoPlan::Refused(r) => return r.into(),
        e4::NoPlan::Far(f) => f,
    };
    // #8992: a place on a level the body's walk does not end on is reached by getting down first; #9014: where no walk
    // from where it stands reaches that level, that is said plainly, with no step to take.
    if f.next == e4::Next::NoWayDown {
        return refusal("out-of-reach", format!("{}; {}", f.words, e4::NO_WAY_DOWN)).into();
    }
    let (before, bare) = if f.next == e4::Next::GetDown {
        (format!("{}; next: {}", f.words, e4::GET_DOWN), e4::WALK_OFF)
    } else {
        (format!("{}; next: ", f.words), e4::WALK_NEARER)
    };
    match f.stand {
        Some((node, p, _)) => Told::at(
            "out-of-reach",
            &before,
            (
                Stand {
                    on: node,
                    at: [p.x, p.y, p.z],
                    again: true,
                    carried: false,
                },
                node == open,
            ),
            ", then ask again",
            bare,
            Some(f.about),
        ),
        None => refusal("out-of-reach", format!("{before}{bare}")).into(),
    }
}

/// Where the tree has `body`: its frame and its position there.
fn placed(tree: &Tree, body: Id) -> R<(Frame, Vec3)> {
    tree.handle(body)
        .and_then(|h| tree.node(h))
        .and_then(|n| {
            let frame = Frame {
                node: n.parent()?,
                slot: n.slot(),
            };
            Some((frame, n.place()?.position))
        })
        .ok_or_else(|| refusal("intent.no-body", show(body)))
}

/// The way a body in `frame` faces, in its own pose's axes ([`e4::Ask::ahead`]): in a slot of a thing, that slot's front.
fn ahead_in(tree: &Tree, entries: &Json, frame: Frame) -> Vec3 {
    let slot_facing = || {
        let n = tree.node(tree.handle(frame.node)?)?;
        let entry = crate::acts::entry_in(entries, tree, &n)?;
        let yaw = replica::kinds::defined::slot_yaw(n.fields(), &entry, frame.slot?);
        sim::slots::slot_front(yaw).ok()
    };
    slot_facing().unwrap_or(e4::AHEAD)
}

/// The reach of a body of class `size` (the standard when `None`) at a place of `tree` at world time `at`: a form's
/// own ([`crate::acts`]).
fn reach_from(
    tree: &Tree,
    (frame, position): (Frame, Vec3),
    size: Option<Size>,
    at: Micros,
) -> R<e4::Reach> {
    let size = size.unwrap_or(Size::Standard);
    Ok(e4::Reach {
        from: e4::body_in_root(tree, frame, position, &|_, _| None, at)?,
        um: crate::acts::reach_um(size.reach_more_mm() * 1000),
        size,
    })
}

/// Things made at a body's feet (#6575), as the clock thread takes them for the checker: the intent, its Soul and
/// body, where the controller has the body (`None`: its entry in the bodies judged, else where the copy has it; given,
/// it is the one pose the maker stands, is kept clear of and is judged at), the kinds to make in order, and when.
#[derive(Clone, Debug)]
pub struct MakeAsk {
    pub id: Id,
    pub soul: Id,
    pub body: Id,
    pub pose: Option<Pose>,
    pub kinds: Vec<Name>,
    /// The replica's version at its arrival: it is planned on a copy at least this new.
    pub planned: u64,
    pub at: Micros,
    /// As [`Ask::clock`].
    pub clock: Micros,
}

/// One thing a make writes: its id (minted off the clock: the one committed), its kind, its parent, its pose there
/// (its support in it) and the planner's fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub node: Id,
    pub kind: Name,
    pub parent: Id,
    pub pose: Pose,
    pub fields: BTreeMap<u64, Value>,
}

/// Things made at a body's feet, checked off the clock: each made thing in the order asked, the entries that write
/// them (one `Create` each, the same order), G2's guard for the commit tick, and the copy's Souls.
pub struct CheckedMakes {
    pub body: Id,
    pub made: Vec<Made>,
    pub entries: Vec<Entry>,
    pub guard: Guard,
    pub souls: Vec<Who>,
}

/// The made thing's outlines from the world's `kinds` (section 7), refused before anything is planned:
/// `setdown.unknown-kind` for a kind that gives none, `effect-not-built` for one walkers go round.
fn flat_outlines(kinds: &Kinds, kind: &Name) -> R<Outlines> {
    let o = kinds
        .get(kind.as_str())
        .and_then(|k| k.geometry)
        .map(|g| g.outlines())
        .ok_or_else(|| {
            refusal(
                "setdown.unknown-kind",
                format!("{} gives no outline", kind.as_str()),
            )
        })?;
    if o.walk.is_some() {
        return Err(refusal(
            "effect-not-built",
            format!(
                "create here of a thing walkers go round ({})",
                kind.as_str()
            ),
        ));
    }
    Ok(o)
}

/// Checks `a` off the clock thread (#6575), as [`check`] does a set-down: on `copy` with the body stood where the
/// controller has it, on the checker's `town`, each standing body kept clear by its own class (`classes`). Each kind
/// is E4's make `here`, as it was, planned on this function's own tree with the pieces before it already made, so
/// their footprints are among what the next must not meet; then G2's rule judges them all as one part, its guard
/// kept. All or none: the first piece with no place refuses the whole ask by the planner's name (`setdown.no-room`).
#[allow(clippy::too_many_arguments)]
pub fn check_makes(
    a: &MakeAsk,
    copy: &Replica,
    entries: &Json,
    town: Option<&mut Town>,
    rules: &Rules,
    kinds: &Kinds,
    mint: &mut Minter,
    bodies: &[Who],
    classes: &BTreeMap<Id, Size>,
    souls: Vec<Who>,
) -> R<CheckedMakes> {
    let town = town.ok_or_else(|| refusal("setdown.no-ground", "the zone has no open ground"))?;
    if a.kinds.is_empty() {
        return Err(refusal("setdown.no-thing", "nothing to make"));
    }
    let mut outlines = BTreeMap::new();
    for k in &a.kinds {
        outlines.insert(k.clone(), flat_outlines(kinds, k)?);
    }
    // One pose for the maker everywhere: where it stands on the tree, the clearance the planner keeps from it, and
    // where G2 judges it. `a.pose`, when given, is the controller's and replaces the maker's entry in `bodies`.
    let moved: Vec<Who>;
    let bodies = match a.pose {
        Some(pose) => {
            moved = bodies
                .iter()
                .map(|w| {
                    if w.body == a.body {
                        Who { pose, ..w.clone() }
                    } else {
                        w.clone()
                    }
                })
                .collect();
            &moved[..]
        }
        None => bodies,
    };
    let pose = bodies
        .iter()
        .find(|w| w.body == a.body)
        .map(|w| w.pose)
        .or(a.pose);
    let held = match pose {
        Some(p) => p.frame,
        None => placed(copy.tree(), a.body)?.0,
    };
    let ahead = ahead_in(copy.tree(), entries, held);
    let before = standing(copy, entries, a.body, pose, a.clock)?;
    let standing = stood(&before, entries, bodies, classes, a.clock);
    let mut reach = reach_from(
        &before,
        placed(&before, a.body)?,
        classes.get(&a.body).copied(),
        a.clock,
    )?;
    // The tick that writes them takes a body this far off the pose they were planned from (`acts::judge_made`).
    reach.um -= skills::route::AT_GOAL;
    let header = copy.header();
    // Only the kinds asked give outlines here, so a thing already made of one (with no boxes) is met by its footprint.
    let outline = |k: &Name| outlines.get(k).copied();
    let mut tree = before.frozen();
    let (made, entries) = town.with_ground(|_, ground| -> R<(Vec<Made>, Vec<Entry>)> {
        let (mut made, mut entries) = (Vec::new(), Vec::new());
        for kind in &a.kinds {
            let ask = e4::Ask {
                soul: a.soul,
                body: a.body,
                what: What::Make(kind.clone()),
                word: Word::Here,
                anchor: None,
                facing: Facing::AsItWas,
                bodies: &standing,
                reach: Some(reach),
                ahead,
            };
            let planned = {
                let mut w = e4::World {
                    tree: &tree,
                    rules,
                    ground: &mut *ground,
                    sized: None,
                    outlines: &outline,
                    unseen: &|_| false,
                    header,
                    mint: &mut *mint,
                };
                e4::plan(&mut w, &ask, a.at)?
            };
            // The piece made on this tree, so the next is planned round it.
            let p = e4::part(
                header,
                tree.next(),
                a.at,
                a.body,
                Cause::Intent(a.id),
                planned.entries.clone(),
            )?;
            tree.apply(header, &p)?;
            let c = planned.chosen;
            let fields = planned
                .entries
                .iter()
                .find_map(|(_, _, b)| match b {
                    Body::Changes(cs) => cs.iter().find_map(|r| match &r.change {
                        Change::Create { node, fields, .. } if *node == c.thing => {
                            Some(fields.clone())
                        }
                        _ => None,
                    }),
                    _ => None,
                })
                .unwrap_or_default();
            made.push(Made {
                node: c.thing,
                kind: kind.clone(),
                parent: c.parent,
                pose: c.pose,
                fields,
            });
            entries.extend(planned.entries);
        }
        Ok((made, entries))
    })?;
    // G2's rule on the copy as it stands, the pieces as one part, its guard kept for the commit's lookups.
    let part = e4::part(
        header,
        before.next(),
        a.at,
        a.body,
        Cause::Intent(a.id),
        entries.clone(),
    )?;
    let (guard, v) = safety::check_on(&before, header, &part, bodies, &Known::of(town))
        .map_err(|e| refusal("setdown.unsafe-check", e))?;
    verdict(&v)?;
    Ok(CheckedMakes {
        body: a.body,
        made,
        entries,
        guard,
        souls,
    })
}

/// Why what `body` sets down has no place, by G2's name for `u`: whom it would bury or shut in, `all` when every other
/// place near was passed over too, and one next step.
fn in_the_way(u: &Unsafe, body: Id, all: bool) -> Refusal {
    let who = if u.soul == body {
        "you".to_owned()
    } else {
        show(u.soul)
    };
    let why = if u.name == BURIES {
        format!("it would come down on {who}")
    } else {
        format!("it would leave {who} no way out")
    };
    let all = if all {
        ", or has no room, at every place near"
    } else {
        ""
    };
    refusal(u.name, format!("{why}{all}; next: {}", e4::WALK_TO_ROOM))
}

/// The first unsafe body's refusal, by the rule's name, naming the Soul.
pub fn verdict(v: &[replica::edit::Unsafe]) -> R<()> {
    match v.first() {
        Some(u) => Err(refusal(
            u.name,
            format!("{} at {}", show(u.soul), show(u.node)),
        )),
        None => Ok(()),
    }
}

/// A crew's checked refusal, retaining safety facts separately from its human-readable reason.
#[derive(Clone, Debug)]
pub struct PartRefusal {
    pub reason: Refusal,
    pub unsafe_bodies: Vec<replica::edit::Unsafe>,
}

impl From<Refusal> for PartRefusal {
    fn from(reason: Refusal) -> Self {
        Self {
            reason,
            unsafe_bodies: Vec::new(),
        }
    }
}

impl std::ops::Deref for PartRefusal {
    type Target = Refusal;
    fn deref(&self) -> &Refusal {
        &self.reason
    }
}

impl std::fmt::Display for PartRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        #[cfg(debug_assertions)]
        if !self.unsafe_bodies.is_empty() {
            return write!(f, "{} {:?}", self.reason, self.unsafe_bodies);
        }
        self.reason.fmt(f)
    }
}

/// The safety boundary shared by initial crew checks and the live commit guard.
pub fn part_verdict(v: &[replica::edit::Unsafe]) -> Result<(), PartRefusal> {
    verdict(v).map_err(|reason| PartRefusal {
        reason,
        unsafe_bodies: v.to_vec(),
    })
}

/// How far on the plan from where a thing is put down another put down since is looked at, µm: past the size of what
/// hands carry.
const BESIDE: u64 = 5_000_000;

/// Where a thing rests: the node it is on or in, its place there when it is in one, and its pose.
pub type Rests = (Id, Option<u64>, Place);

/// What rests within [`BESIDE`] of point `at` of node `parent`, in `parent` or on `surface` (what the thing is put on),
/// in a place that has a point or in none, but for `thing` and the bodies `souls`: what is carried goes with its body.
/// Lookups only.
fn beside<'a>(
    tree: &'a Tree,
    [parent, surface]: [Id; 2],
    at: Vec3,
    (thing, souls): (Id, &'a [Who]),
) -> impl Iterator<Item = (Id, Rests)> + 'a {
    let other = Some(surface).filter(|s| *s != parent);
    [Some(parent), other]
        .into_iter()
        .flatten()
        .filter_map(move |on| {
            let spot = e4::across(tree, parent, at, on).ok()?;
            Some((on, tree.handle(on)?, spot))
        })
        .flat_map(move |(on, h, spot)| {
            let of = tree.children(h).unwrap_or(&[]).iter();
            of.filter_map(move |&c| {
                let n = tree.node(c).filter(|n| n.moved().is_none())?;
                let place = n.place()?;
                let point = match n.slot() {
                    Some(slot) => slot_point(tree, h, slot)?,
                    None => Vec3::ZERO,
                };
                let p = point.plus(place.position).ok()?;
                let near = p.x.abs_diff(spot.x) <= BESIDE && p.z.abs_diff(spot.z) <= BESIDE;
                let counts = near && n.id() != thing && souls.iter().all(|w| w.body != n.id());
                counts.then(|| (n.id(), (on, n.slot(), place)))
            })
        })
}

/// A thing that a form or a crew brings to rest and that is not written yet ([`landing`]): the node it goes to, where in that
/// node's frame, and whether it is only made then.
pub struct Landing {
    thing: Id,
    on: Id,
    at: Vec3,
    turn: Quat,
    made: bool,
}

/// The things `effects`, not written yet, move or make: each that goes to a place with a point or to none.
pub fn landing<'a>(tree: &Tree, effects: impl Iterator<Item = &'a Effect>) -> Vec<Landing> {
    let mut out = Vec::new();
    let mut lands = |thing: Id, pose: &Pose, made: bool| {
        let (on, turn) = (pose.frame.node, pose.orientation);
        out.extend(point_in(tree, pose).map(|at| Landing {
            thing,
            on,
            at,
            turn,
            made,
        }));
    };
    for e in effects {
        match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. }) => lands(*node, pose, false),
            Body::Changes(changes) => {
                for c in changes {
                    match &c.change {
                        Change::Create { node, pose, .. } => lands(*node, pose, true),
                        Change::Reparent { node, pose, .. } => lands(*node, pose, false),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Where `pose` is in the frame of the node it is on or in; none in a place with no point (a hand).
fn point_in(tree: &Tree, pose: &Pose) -> Option<Vec3> {
    let point = match pose.frame.slot {
        Some(slot) => slot_point(tree, tree.handle(pose.frame.node)?, slot)?,
        None => Vec3::ZERO,
    };
    point.plus(pose.position).ok()
}

impl Landing {
    /// Whether it goes to `parent` or `surface`, within [`BESIDE`] of point `at` of `parent`.
    fn near(&self, tree: &Tree, [parent, surface]: [Id; 2], at: Vec3) -> bool {
        let close = |a: i64, b: i64| a.abs_diff(b) <= BESIDE;
        [parent, surface].contains(&self.on)
            && e4::across(tree, parent, at, self.on)
                .is_ok_and(|p| close(p.x, self.at.x) && close(p.z, self.at.z))
    }
}

/// Whether a thing came to rest where `c` goes since that was chosen: two Souls who put something on one table in one
/// moment are each planned on a table without the other's, so the second is planned again. One that rests clear of it
/// changes nothing. `lands` is what is put there and written after it, counted the same way; one only made then is
/// not there to be measured, and counts wherever it is near. All of it is compared as a choice of place compares what
/// lies there ([`Pairs`]).
pub fn came(tree: &Tree, rules: &Rules, c: &Checked, lands: &[Landing]) -> bool {
    let Some(own) = Boxes::outlines(c.outline.clone()) else {
        return false;
    };
    let pairs = Pairs::default();
    let own = (&own, &pairs);
    let to = [c.parent, c.surface];
    beside(tree, to, c.at, (c.thing, &c.souls)).any(|(id, rests)| {
        c.beside.get(&id) != Some(&rests) && e4::meets(rules, tree, id, c.parent, own)
    }) || land(tree, rules, lands, (c.thing, to, c.at), own)
}

/// Whether one of `lands` comes to rest where `thing` goes: at `at` of the first of `to`, put on the second, over `own`.
fn land(
    tree: &Tree,
    rules: &Rules,
    lands: &[Landing],
    (thing, to, at): (Id, [Id; 2], Vec3),
    own: (&Boxes<sim::activity::carry::Quad>, &Pairs),
) -> bool {
    lands.iter().any(|l| {
        let there = (l.thing, l.on, l.at, l.turn);
        l.thing != thing
            && l.near(tree, to, at)
            && (l.made || e4::will_meet(rules, tree, there, to[0], own))
    })
}

/// Whether one of `lands`, not written yet, comes to rest where the world would put a thing down by `p` ([`came`]).
pub fn lands_there(tree: &Tree, rules: &Rules, p: &e4::SetDown, lands: &[Landing]) -> bool {
    let (c, pairs) = (&p.chosen, Pairs::default());
    let goes = (c.thing, [c.parent, c.surface], c.pose.position);
    Boxes::outlines(p.outline.clone())
        .is_some_and(|own| land(tree, rules, lands, goes, (&own, &pairs)))
}

/// Which of `on` are private to someone other than `soul`.
fn not_ones_own(tree: &Tree, on: [Id; 2], soul: Id) -> [bool; 2] {
    on.map(|n| replica::who_may::private_to(tree, n, soul).is_some())
}

/// Whether what `c` goes in or stands on was made private to someone other than `soul` since that was chosen: it is
/// planned again, so the words asked for choose as on a thing that was private all along.
pub fn shut(tree: &Tree, c: &Checked, soul: Id) -> bool {
    let now = not_ones_own(tree, [c.parent, c.surface], soul);
    now.iter().zip(c.shut).any(|(now, then)| *now && !then)
}

/// The commit's lookups: the thing is still in the same hand of the same body, and its new parent still stands.
pub fn still_held(tree: &Tree, c: &Checked) -> R<()> {
    let held = tree
        .handle(c.thing)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.parent() == Some(c.body) && n.slot() == Some(c.hand));
    if !held {
        return Err(refusal(
            "not-held",
            format!("{} no longer holds {}", show(c.body), show(c.thing)),
        ));
    }
    if tree.handle(c.parent).is_none() {
        return Err(refusal("setdown.gone", show(c.parent)));
    }
    Ok(())
}

/// The commit's second look at the reach (#8798), by lookups: the body where `bodies` has it now (where the tree has
/// it, in a world with none) is still within the reach its set-down was chosen within, of the place where its parent has
/// it now. Either may have moved. Past it: `out-of-reach`, with how far it is, and where the body stood when the place
/// was chosen if the body is the one that moved. `entries` are the world's, by kind, as [`check`] had them, and `at`
/// the world's time.
pub fn still_near(
    tree: &Tree,
    entries: &Json,
    bodies: Option<&crate::bodies::Bodies>,
    c: &Checked,
    at: Micros,
) -> Result<(), Told> {
    let now = bodies
        .and_then(|b| b.runner.controller.body(c.body))
        .map(|b| (b.pose.frame, b.pose.position));
    let (frame, position) = match now {
        Some(p) => p,
        None => placed(tree, c.body)?,
    };
    let points = |thing, slot| point_of(tree, entries, thing, slot);
    // #8833: a ride that set off since the check tells its rider where it gets off next, as the check does.
    let from = e4::resting_in_root(tree, frame, position, &points, at)
        .map_err(|r| way_off_told(tree, entries, c.body, Some(frame), at, r))?;
    near_on(tree, c, frame.node, from)
}

/// [`still_near`] for a body at root point `from`, on the floor the tree has it on.
pub fn near(tree: &Tree, c: &Checked, from: Vec3) -> Result<(), Told> {
    near_on(tree, c, c.body, from)
}

/// [`near`] for a body in node `on` (its floor is read from it, `e4::floor_under`).
fn near_on(tree: &Tree, c: &Checked, on: Id, from: Vec3) -> Result<(), Told> {
    let far = e4::gap(tree, c.parent, &c.outline, c.rest, on, from)?;
    if far <= c.reach.um {
        return Ok(());
    }
    let before = format!(
        "{} is now {} mm from where it would be put down, reach {} mm; next: ",
        show(c.body),
        e4::mm(far),
        c.reach.um / 1000
    );
    let words = |next: &str| Told::from(refusal("out-of-reach", format!("{before}{next}")));
    Err(match c.stood {
        _ if from == c.reach.from => words("ask again"),
        // #8833: the place it stood, a fact beside the words.
        Some((node, p)) => Told::at(
            "out-of-reach",
            &before,
            (
                Stand {
                    on: node,
                    at: [p.x, p.y, p.z],
                    again: true,
                    carried: false,
                },
                c.open,
            ),
            ", then ask again",
            e4::WALK_NEARER,
            Some(c.parent),
        ),
        None => words(e4::WALK_NEARER),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::effects::Envelope;
    use replica::world_model::Audience;

    /// A body in a seat faces the seat's way, not its own +x: what it sets down lands in front of the seat.
    #[test]
    fn a_body_in_a_slot_faces_the_way_of_the_slot() {
        let chair = Id::new(replica::ids::Scope([7; 16]), 1).unwrap();
        let tree = Tree::start(chair, Name::new("test:chair").unwrap());
        let entries = r#"{"test:chair":{"slots":{"place":{},"side":{"yaw_mdeg":90000}}}}"#;
        let entries = replica::rules::json::parse(entries).unwrap();
        let ahead = |slot| ahead_in(&tree, &entries, Frame { node: chair, slot });
        assert_eq!(ahead(None), e4::AHEAD);
        assert_eq!(ahead(Some(1)), Vec3::new(0, 0, 1_000_000));
        assert_eq!(ahead(Some(2)), Vec3::new(1_000_000, 0, 0));
    }

    /// A set-down with no place left says whom it would come down on or shut in, and one next step.
    #[test]
    fn what_is_in_the_way_is_said_with_one_next_step() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let at = |name, soul| Unsafe {
            name,
            soul,
            node: id(1),
            at: Vec3::ZERO,
            slot: None,
            thing: None,
            place_unknown: false,
        };
        let said = |u: &Unsafe, all| {
            let r = in_the_way(u, id(4), all);
            assert_eq!(r.name, u.name);
            let (why, next) = r.detail.split_once("; next: ").expect("a next step");
            assert_eq!(next, e4::WALK_TO_ROOM);
            why.to_owned()
        };
        let other = show(id(5));
        let bury = at(BURIES, id(5));
        assert_eq!(said(&bury, false), format!("it would come down on {other}"));
        assert_eq!(
            said(&at(CUTS_OFF, id(4)), true),
            "it would leave you no way out, or has no room, at every place near"
        );
    }

    /// #10498: what the world puts down from a ride waits while something else comes to rest there in the same tick, and
    /// not for what comes to rest farther off, or is the same thing.
    #[test]
    fn i10498_what_lands_there_in_the_same_tick_is_seen() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let (ground, left, new) = (id(1), id(2), id(3));
        let tree = Tree::start(ground, Name::new("souls:zone").unwrap());
        let rules = Rules {
            kinds: BTreeMap::new(),
            souls: std::collections::BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: BTreeMap::new(),
            lends: BTreeMap::new(),
            sizes: BTreeMap::new(),
        };
        let pose = |x: i64| Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        };
        let goes = e4::SetDown {
            chosen: e4::Chosen {
                thing: left,
                parent: ground,
                pose: pose(1_000_000),
                surface: ground,
                ring: 0,
                k: 0,
            },
            entries: Vec::new(),
            hand_off: None,
            walk: false,
            outline: vec![[[0, 0], [2_000_000, 0], [2_000_000, 9_000], [0, 9_000]]],
            rest: None,
        };
        let lands = |node: Id, x: i64| {
            let made = Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: ground,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Create {
                        node,
                        kind: Name::new("test:thing").unwrap(),
                        pose: pose(x),
                        audience: Audience::Everyone,
                        fields: BTreeMap::new(),
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            let lands = landing(&tree, std::iter::once(&made));
            assert_eq!(lands.len(), 1);
            lands_there(&tree, &rules, &goes, &lands)
        };
        assert!(lands(new, 1_500_000));
        assert!(!lands(new, 60_000_000), "far off");
        assert!(!lands(left, 1_500_000), "itself");
        assert!(!lands_there(&tree, &rules, &goes, &[]));
    }
}
