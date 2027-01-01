//! The engine's own acts in a running world (Engine v2 C2, #3366): joint activities (B5) and their offers (E8), and
//! carrying together (B9), each asked by a Soul's intent through the gateway. No code here names a kind.
//!
//! - **Verbs.** An engine act is an act verb in its system's namespace ([`Verb::of`]): `activity:propose`, `:offer`,
//!   `:join`, `:accept`, `:decline`, `:start` and `:leave`, and `carry:lift` and `carry:set-down`. They are not
//!   `souls:` verbs: T10 rule 4 keeps those a closed list of moves, cancels and orders, and an intent with any other
//!   `souls:` verb is refused `order-unknown` before it reaches the world.
//! - **Parameters.** The target is the place (propose, offer), the activity (join, start, leave, lift, set down) or the
//!   offer (accept, decline). Propose: 1 the activity's kind. Offer: 1 the kind, 2 the asker's role, 3 the bodies
//!   asked (ids), 4 for a give the thing the asker holds (0.133 R4: accepting hands it over, `sim::activity::offer`). Join: 1 the place, a role by name or `souls:any` (#5372), 2 the revision (default 1). Lift: 1 the thing carried, 2 where its front goes (optional, `[x, y, z]` µm: the way there is swept first, 0.135 C2). Its two carriers are the
//!   activity's first two members, the first in front; each member after them carries beside it, at a grip between
//!   (0.135 C5: one at each grip, `carry-crew-too-large`; nobody joins while it is lifted, `carry-lifted`). Only a load is lifted, a kind whose entry states its grips
//!   (`lift-not-a-load`), and only in a carry, an activity whose kind has a slot 1 for a thing (`not-a-carry`, 0.135
//!   C4). `carrier:steer`, `carrier:stop` and `carrier:land` steer the
//!   boat the Soul sits in ([`crate::carrier`], #3603): the target the boat, steer's 1 a point `[x, z]` µm (land's 1
//!   optional, a point by its home).
//! - **Seating parts** (0.135 A2, [`crate::assembly`]): `part:take`, `part:unseat` and `part:put`, the target the crew's
//!   activity (its members, the first in front). Take and unseat: 1 the part, by at least its kind's carry crew and no
//!   more than its grips take (`carry-crew-too-small`, `carry-crew-too-large`). Seat: 1 the node it goes in, 2 its
//!   slot, or 3 a point `[x, y, z]` µm in that node's frame, 4 the parts it joins (ids; by default a bearing part
//!   joins the bay's standing parts, a resting one its bearing parts). Their commits go through the walkers' maps, so
//!   they are answered then.
//! - **Written once, as the Soul's.** Each system writes through its own writer onto a copy of the tree; its entries,
//!   caused by the intent and acted by its Soul, are applied to the world with the tick's other entries
//!   ([`Engine::out`]), so the intent's receipt names them. An act is answered at once: a receipt, or its refusal by
//!   name (a take or a seating once its commit is written, below; a lift that names where its front goes once its way
//!   comes back, [`WayAsk`]). A carry in progress is sampled each tick between
//!   its carriers ([`Engine::tick`]). A carry that breaks off (a carrier's leave, carriers drifted apart, a restart)
//!   sets its load down where it is and says why (0.135 C3).
//! - **A restart keeps its activities** (E26, #3329): once the bodies are back, [`Engine::restore`] reads them from
//!   their nodes and membership links, so a member speaks in one and leaves it as before. Open offers and carries in
//!   progress are not restored.
//! - **A member whose Soul's client is away two minutes leaves** (#5378, [`Engine::gone`], told by `crate::away`):
//!   as its own leave would, a membership change only; a part that would fall stays held, the world naming who is
//!   missing. An activity whose last member goes ends.
//!
//! A served world reads its activity kinds from its entries (`crate::activity_kinds`) and births its Souls'
//! bodies as tree nodes (C3), so these acts run there as in a world given them (0.135 A2's served test,
//! `tests/edit_served.rs`).
//!
//! Not here: the view tier addressing an offer to the bodies asked (#3368's follow-up).

use crate::answers::EDIT_FAILED;
use crate::stalled::Tried;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::activity::ActivityKind;
use replica::effects::{Actor, Cause, Effect, Header, Refusal, Told, read_id};
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter, Scope};
use replica::intents::Stand;
use replica::moves::{Effector, Move};
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::time::{Mapping, Micros, Tempo, TickRate, Timeline};
use replica::tree::{Handle, Rules, Tree};
use replica::world_model::{named, plain, show};
use sim::activity::carry::grips::{self, Grip, Holds};
use sim::activity::carry::room::{quad_distance, walks_into};
use sim::activity::carry::{Carry, Fixed, Holder, Load, NoLift, OffGrip, SHIFTS, shift_of, turn};
use sim::activity::{Activities, Ask};
use sim::controller::Controller;
use sim::moves::{Moves, Reach};
use sim::slots::Slots;
use sim::timers::DueList;

mod act_on;
mod carrier_leaves;
mod crew_walks;
mod fed_out;
mod grip_reach;
mod in_the_way;
mod landings;
mod lay_ways;
mod lift_ends;
mod loads;
mod off_seat;
mod parts_written;
mod ready_checks;
mod riders;
mod stated;
mod ticking;
mod work_site;

use fed_out::*;
pub use in_the_way::*;
pub(crate) use off_seat::*;
pub use stated::*;
pub(crate) use work_site::*;
mod asked_way;
mod carrier_way;
mod carry_room;
mod contact;
mod crossed;
/// Things driven over the ground (#4932).
pub mod driven;
mod fit_return;
mod fit_room;
mod hand_down;
mod hand_on;
mod hand_up;
mod handed;
mod holder_stands;
mod holder_there;
mod holding_stance;
mod let_down;
mod lift_room;
mod lowering;
pub(crate) mod tilt;
use lowering::Departure;
pub(crate) use lowering::LandingProof;
mod named;
mod near_enough;
mod occupied;
pub(crate) use occupied::changes_material;
mod penetration;
mod raise;
#[cfg(test)]
mod restored_claims;
mod route;
mod standing;
/// The steps a joined activity's members are given, from its entry and the world (the fifth order).
#[path = "steps.rs"]
pub mod steps;
mod taken_up;
mod turning;
mod wait_told;
pub(crate) use wait_told::told_of;

type R<T> = Result<T, Refusal>;

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// The walk parameter that names the crew a walk carries a load with (#5373): its activity's id. Beside parameter 1
/// (the point), 2 (the gait) and 3 (the carry's heading at the goal). While a load is carried, only such a walk moves
/// a carrier: it leads the whole crew, whoever sends it.
pub const CREW_WALK: u64 = 4;
/// How near its goal's slot a crew's walk sent by one who did not open it must end, beyond the load's length, µm
/// (#5373).
pub const GOAL_NEAR: i64 = 2_000_000;

/// Crew `activity`'s goal on `tree` (`sim::activity::carry::F_GOAL`, #5373): its bay and slot, if it names one.
pub(crate) fn goal_of(tree: &Tree, activity: Id) -> Option<(Id, u64)> {
    let n = tree.handle(activity).and_then(|h| tree.node(h))?;
    match n.fields().get(&sim::activity::carry::F_GOAL)? {
        Value::Array(v) => match v.as_slice() {
            [bay, Value::Uint(slot)] => Some((read_id(bay).ok()?, *slot)),
            _ => None,
        },
        _ => None,
    }
}

/// Crew `activity`'s load field on `tree` (`sim::activity::carry::F_LOAD`, #5412): the load its goal named, if any.
fn named_load(tree: &Tree, activity: Id) -> Option<Id> {
    let n = tree.handle(activity).and_then(|h| tree.node(h))?;
    match n.fields().get(&sim::activity::carry::F_LOAD)? {
        Value::Array(v) => match v.as_slice() {
            [load] => read_id(load).ok(),
            _ => None,
        },
        _ => None,
    }
}

/// Whether crew `activity` has held anything since its goal was named, as its node says (#8910,
/// `sim::activity::carry::F_HELD`).
fn held_since_goal(tree: &Tree, activity: Id) -> bool {
    tree.handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| n.fields().get(&sim::activity::carry::F_HELD))
        == Some(&Value::Array(vec![Value::Uint(1)]))
}

/// What crew `activity`'s node says of a load the world set down (#5665, `sim::activity::carry::F_SET_DOWN`): the load
/// and why, if it says so.
fn set_down_of(tree: &Tree, activity: Id) -> Option<(Id, String)> {
    let n = tree.handle(activity).and_then(|h| tree.node(h))?;
    match n.fields().get(&sim::activity::carry::F_SET_DOWN)? {
        Value::Array(v) => match v.as_slice() {
            [load, Value::Text(why)] => Some((read_id(load).ok()?, why.as_str().to_owned())),
            _ => None,
        },
        _ => None,
    }
}

/// An engine act's verb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Propose,
    Offer,
    Join,
    Accept,
    Decline,
    Start,
    Leave,
    Lift,
    SetDown,
    /// A rider steers or lands the boat it sits in (#3603, [`crate::carrier`]).
    Steer,
    Land,
    Stop,
    /// A crew takes a part, takes one out of a bay, or asm the part it carries (0.135 A2, [`crate::assembly`]).
    Take,
    Unseat,
    Put,
    /// A crew tilts a lying part up about its foot until it stands, held, or lays a standing one down (#5067,
    /// [`raise`]).
    Raise,
    Lower,
    /// A crew turns the load it carries about its middle (#5067, [`turning`]).
    Turn,
    /// A crew's opener names the bay slot its load goes to (#5373, `sim::activity::carry::F_GOAL`).
    Goal,
}

impl Verb {
    /// Whether the act is answered once its entries are committed through the walkers' maps, not at once (a take or
    /// a seating, 0.135 A2).
    pub fn deferred(self) -> bool {
        matches!(
            self,
            Verb::Take | Verb::Unseat | Verb::Put | Verb::Raise | Verb::Lower
        )
    }

    /// The engine act a verb names, if it names one.
    pub fn of(verb: &str) -> Option<Verb> {
        Some(match verb {
            "activity:propose" => Verb::Propose,
            "activity:offer" => Verb::Offer,
            "activity:join" => Verb::Join,
            "activity:accept" => Verb::Accept,
            "activity:decline" => Verb::Decline,
            "activity:start" => Verb::Start,
            "activity:leave" => Verb::Leave,
            "carry:lift" => Verb::Lift,
            "carry:set-down" => Verb::SetDown,
            "carrier:steer" => Verb::Steer,
            "carrier:land" => Verb::Land,
            "carrier:stop" => Verb::Stop,
            "part:take" => Verb::Take,
            "part:unseat" => Verb::Unseat,
            "part:put" => Verb::Put,
            "part:raise" => Verb::Raise,
            "part:lower" => Verb::Lower,
            "carry:turn" => Verb::Turn,
            "carry:goal" => Verb::Goal,
            _ => return None,
        })
    }

    /// Whether it is one of a crew's own steps, taken at the crew of a Soul bound to it ([`Engine::bound`]).
    fn of_crew(self) -> bool {
        matches!(
            self,
            Verb::Lift
                | Verb::SetDown
                | Verb::Take
                | Verb::Unseat
                | Verb::Put
                | Verb::Raise
                | Verb::Lower
                | Verb::Turn
                | Verb::Goal
                | Verb::Join
                | Verb::Start
        )
    }
}

/// An engine act as the clock thread takes it.
#[derive(Clone, Debug)]
pub struct Act {
    pub id: Id,
    pub soul: Id,
    pub body: Id,
    pub verb: Verb,
    pub target: Option<Id>,
    pub params: BTreeMap<u64, Value>,
}

/// A take waiting for its commit (0.135 A2): the crew's ground, its node's place and turn between its carriers, their
/// span, each side carrier's place at the part (C5), and (#5067) the node's pose where the part was taken and where
/// the part lay on that ground: its carry's track starts there.
type Taking = (
    Id,
    Vec3,
    replica::pose::Quat,
    i64,
    Vec<(Id, [i64; 2])>,
    (Vec3, replica::pose::Quat),
    (Vec3, replica::pose::Quat),
    bool,
    // The kind's load with the two ends' grip height, retained across the deferred write.
    Option<Load>,
    // An unseat (`part:unseat`): its way out of the slot goes at a set-in's pace (#5067).
    bool,
    // Held straight up where it rested (#6152, `assembly::Taken::held`), else brought to its carriers' middle.
    bool,
);

/// A carrying ground's fixed geometry and what it was read at (0.135 C7, [`Engine`]'s `fixed`): the walkers' ground
/// versions, and the carries on it, each by its activity and when it began; the geometry with its seated parts
/// (#5571, [`with_seated`]), and those parts alone.
type FixedRead = (sim::ground::Versions, Vec<(Id, Micros)>, Fixed, Seated);

/// The material outline and vertical band of the part `part` in crew `crew`'s hands, its crew's node at `(p, q)`
/// ([`sim::host::Carried::outline`]); none when it is not in that crew's hands.
fn held_outline(
    tree: &Tree,
    (crew, part): (Id, Id),
    load: &Load,
    (p, q): (Vec3, replica::pose::Quat),
) -> Option<([[i64; 2]; 4], [i64; 2])> {
    let node = tree.node(tree.handle(part)?)?;
    if node.parent() != Some(crew) {
        return None;
    }
    let slot = node.place()?;
    let offset = slot
        .position
        .plus(slot.orientation.rotate(load.middle).ok()?)
        .ok()?;
    let centre = p.plus(q.rotate(offset).ok()?).ok()?;
    let load = Load {
        above: 0,
        turn: slot.orientation,
        ..*load
    };
    sim::activity::carry::outline_at(&load, (centre, q), 0).ok()
}

/// A carried rectangle is represented by points across it. Start on the
/// centres of the shorter ends, as for a part being fitted.
fn material_ends([a, b, c, d]: sim::activity::carry::Quad) -> (Ends, i64) {
    let mid = |p: [i64; 2], q: [i64; 2]| [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
    let (ab, bc) = (sim::reach::flat(a, b), sim::reach::flat(b, c));
    if ab >= bc {
        ((mid(b, c), mid(d, a)), bc / 2)
    } else {
        ((mid(a, b), mid(c, d)), ab / 2)
    }
}

/// #9405: a stationary rectangle skew to its carriers can put passing
/// points on both sides of somebody standing clear of its material.
/// A turn in place has no velocity at its centre. Check the whole pose.
fn still_askew(
    tree: &Tree,
    carry: &Carry,
    sample: (Vec3, replica::pose::Quat),
    recovered: Option<Here>,
) -> bool {
    let [w, x, y, z] = carry.load.turn.parts();
    if x != 0
        || z != 0
        || y == 0
        || w == 0
        || w.abs() == y.abs()
        || !matches!(sample.1.parts(), [_, 0, _, 0])
        || carry.hoist.is_some()
        || carry
            .staged
            .is_some_and(|s| s.lift.is_some() || s.sample != sample || s.node != sample)
    {
        return false;
    }
    let still = match carry.track.as_slice() {
        [.., (before, p, q), (at, _, _)] => at > before && (*p, *q) == sample,
        [] => recovered.is_some_and(|(at, _)| at == sample),
        _ => false,
    };
    still
        && tree
            .handle(carry.board)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.place())
            .is_some_and(|slot| slot.orientation == carry.load.turn)
}

/// How a crew held its part as a seating's track took it up ([`Engine`]'s `set_held`): the load as it was held, its
/// node's offset off its carriers (`Carry::held`) and whether it was lifted by its side holds (`Carry::across`).
type SetHeld = (Load, Option<(Vec3, replica::pose::Quat)>, bool);

/// The parts seated on a ground whose kinds give them no boxes of their own (#5571): a part lower than a step where it
/// lies (`replica::kinds::place::FLAT`: a beam, a 2x4, a rail) has no walk outline, so neither the walkers' ground nor
/// [`Fixed::of`] holds it, yet seated in a slot its holder gives a point for (at knee or chest height) a body or a load
/// carried into it would pass through it. Each is read by its kind's bounds as the world's entries state them
/// (`loads`), as a fed part reads them ([`bay_fixed`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seated {
    /// Their boxes on the ground's plan, each with the heights it spans above the ground under its middle (µm).
    pub fixed: Fixed,
    /// For each box, in order: the part, the thing on the ground that holds it (its assembly), and the heights it
    /// spans in the ground's frame (µm).
    pub parts: Vec<(Id, Id, [i64; 2])>,
}

/// The parts seated on `ground` ([`Seated`]): every node riding a slot its parent gives a point for, not carried and
/// whose kind `loads` states: that join makes it a seated part, whatever its boxes (#8550). It is read by the boxes it
/// records (a live place gives it one, #6022), which stay its own when its kind changes size, and by its kind's bounds
/// where it records none; an empty list says it has none. Of a part of several boxes only those lower than a step count
/// (a frame's posts stand in the walkers' own ground). Keep low boxes too, as the load can hang below its carriers’
/// walking height.
fn seated(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
    level: Option<i64>,
) -> Result<Seated, String> {
    use sim::ground::scene::{F_SOLIDS, Terrain, carried, slot_point, xform_to};
    let gh = tree.handle(ground).ok_or("no such ground")?;
    let terrain = Terrain::of(tree, ground).ok().flatten();
    let (mut quads, mut heights, mut parts) = (Vec::new(), Vec::new(), Vec::new());
    let mut stack: Vec<(Handle, Option<Id>)> = vec![(gh, None)];
    while let Some((h, top)) = stack.pop() {
        for &c in tree.children(h).ok_or("a node that is gone")?.iter() {
            // A thing being carried is nowhere on the ground, nor what it holds (as `Fixed::of` reads it).
            if carried(tree, c) {
                continue;
            }
            let n = tree.node(c).ok_or("a node that is gone")?;
            let holder = top.unwrap_or_else(|| n.id());
            stack.push((c, Some(holder)));
            let pointed = n
                .slot()
                .zip(n.parent().and_then(|p| tree.handle(p)))
                .is_some_and(|(sl, p)| slot_point(tree, p, sl).is_some());
            if !pointed {
                continue;
            }
            let Some(l) = loads.for_kind(n.kind().as_str()) else {
                continue;
            };
            let x = xform_to(tree, c, gh)?;
            let boxes: Vec<(sim::activity::carry::Quad, [i64; 2])> =
                if n.fields().contains_key(&F_SOLIDS) {
                    let own = replica::kinds::solid::now(n.fields(), x.pos, x.rot)?;
                    let one = own.len() == 1;
                    own.into_iter()
                        .filter(|b| one || b.y1 - b.y0 < replica::kinds::place::FLAT * 1000)
                        .map(|b| (b.ring, [b.y0, b.y1]))
                        .collect()
                } else {
                    let (m, e) = (l.middle, l.half);
                    let corner = |sx: i64, sz: i64| {
                        x.point(Vec3::new(m.x + sx * e.x, m.y, m.z + sz * e.z))
                            .map(|p| [p.x, p.z])
                            .map_err(|e| format!("{e:?}"))
                    };
                    let q = [
                        corner(1, 1)?,
                        corner(1, -1)?,
                        corner(-1, -1)?,
                        corner(-1, 1)?,
                    ];
                    let mid = x.point(m).map_err(|e| format!("{e:?}"))?.y;
                    vec![(q, [mid - e.y, mid + e.y])]
                };
            for (q, [y0, y1]) in boxes {
                // #8766: on a floor, from the floor's own surface, as its fixed geometry is ([`Fixed::level`]).
                let [mx, mz] = [0, 1].map(|k| q.iter().map(|p| p[k]).sum::<i64>() / 4);
                let g = level.unwrap_or_else(|| Terrain::ground(terrain.as_ref(), mx, mz, y0));
                if y1 <= g {
                    continue;
                }
                quads.push(q);
                heights.push([y0 - g, y1 - g]);
                parts.push((n.id(), holder, [y0, y1]));
            }
        }
    }
    Ok(Seated {
        fixed: Fixed::with_heights(quads, heights),
        parts,
    })
}

impl Seated {
    /// The part and its holder that a body of radius `r` meets as it moves from `p` to `q`: a box within a body's
    /// height that it does not meet at `p`, or comes nearer.
    fn met(&self, p: [i64; 2], q: [i64; 2], r: i64) -> Option<(Id, Id)> {
        let band = [sim::ground::BODY_LOW * 1000, sim::ground::BODY_HIGH * 1000];
        let boxes = self.fixed.quads.iter().zip(&self.fixed.heights);
        boxes.zip(&self.parts).find_map(|((quad, [lo, hi]), part)| {
            let meets = *lo < band[1] && *hi > band[0] && walks_into(quad, p, q, r);
            meets.then_some((part.0, part.1))
        })
    }
}

/// `fixed` with the boxes of the parts seated on its ground (#5571): what a carried load must not meet.
fn with_seated(fixed: &Fixed, seated: &Seated) -> Fixed {
    fixed.with(&seated.fixed.quads, &seated.fixed.heights)
}

/// The fixed geometry of `ground` with the parts seated on it (#5571), and those parts alone.
fn fixed_seated(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
) -> Result<(Fixed, Seated), String> {
    let fixed = Fixed::of(tree, ground)?;
    let s = seated(tree, loads, ground, fixed.level())?;
    Ok((with_seated(&fixed, &s), s))
}

pub(super) fn lowering_occupied() -> Refusal {
    refusal(
        "carry.lowering-occupied",
        "this place is occupied during a set-down. Wait for it to clear",
    )
}

/// Check a material write against another crew's last occupied pose,
/// whether the write uses a prepared map or a direct emergency landing.
pub(super) fn clear_of_lowering(carry: &Carry, tree: &Tree, changed: &[Id]) -> R<()> {
    use sim::activity::carry::overlap;
    use sim::ground::scene::{carried, solids_under};
    // The ordinary overlap check skips carried subtrees. Do not write a
    // replacement for a solid used to admit this restart landing. On a
    // second restart only the committed row would still be available.
    if changed.contains(&carry.board) {
        carry.check_box_current(tree)?;
    }
    let h = carry.hoist.ok_or_else(lowering_occupied)?;
    let ground = tree.handle(carry.ground).ok_or_else(lowering_occupied)?;
    let floor = tree.node(ground).ok_or_else(lowering_occupied)?;
    // Interior floor frames coincide with their building. The
    // scene reads its other children too, including the solids of
    // another storey that project through this one.
    let frame = if replica::world_model::plain(floor.kind().as_str()) == sim::ground::scene::FLOOR {
        floor
            .parent()
            .and_then(|id| tree.handle(id))
            .ok_or_else(lowering_occupied)?
    } else {
        ground
    };
    let (ring, [bottom, top]) = carry
        .lowering_outline(h.at, 0)
        .map_err(|_| lowering_occupied())?;
    for id in changed {
        let Some(root) = tree.handle(*id) else {
            continue;
        };
        // A changed subtree outside the scene, or one lifted into
        // a hand, does not enter this ground's fixed geometry.
        let mut at = Some(root);
        while let Some(n) = at {
            if n == frame {
                break;
            }
            if carried(tree, n) {
                at = None;
                break;
            }
            at = tree
                .node(n)
                .and_then(|n| n.parent())
                .and_then(|p| tree.handle(p));
        }
        if at.is_none() || root == ground {
            continue;
        }
        let boxes = solids_under(tree, root, frame).map_err(|_| lowering_occupied())?;
        if boxes
            .iter()
            .any(|s| s.y0 < top && s.y1 > bottom && overlap(&s.ring, &ring))
        {
            return Err(lowering_occupied());
        }
    }

    Ok(())
}

/// Why a crew stood through a tick of the controller with its load (#6300): its load's step was refused, what the
/// refusal says, and the way refused (where its outline's ends were, where the step would have them, and its
/// carriers' floor) when the refusal is the ground's.
struct Held {
    said: String,
    way: Option<(Ends, Ends, i64)>,
}

/// One step of a carry's load with its carriers at `front` and `back` at `at` (#6300), taken ([`Carry::stage`]) or
/// refused. Every refusal holds the crew where it stood: one into its ground's fixed geometry with the way refused,
/// any other (a pose that cannot be made, `carry-pose`) with its name, so no step of the bodies is ever kept without
/// the load's.
fn joint_step(
    carry: &mut Carry,
    at: Micros,
    (front, back): (Vec3, Vec3),
    fixed: &Fixed,
) -> Option<Held> {
    let r = carry.stage(at, front, back, fixed).err()?;
    if r.name == "carry-load-blocked" || r.name == "carry-geometry" {
        let to = ([front.x, front.z], [back.x, back.z]);
        let to = carry.held_ends(to).unwrap_or(to);
        let way = carry.ends().ok().flatten().map(|from| (from, to, front.y));
        return Some(Held {
            said: r.detail,
            way,
        });
    }
    Some(Held {
        said: format!("its step could not be taken ({}: {})", r.name, r.detail),
        way: None,
    })
}

/// Writes the sample of a step `carry`'s crew took with it at a tick of the controller before it broke off (#6300):
/// it is set down from where they had it. A lift whose last sample that was is still a lift broken off: it goes back
/// along its track.
fn write_before_break(carry: &mut Carry, tree: &mut Tree, now: Micros) {
    let Some(s) = carry.staged else {
        return;
    };
    if let Err(r) = carry.write_staged(tree, now) {
        eprintln!("worldd: a carry's sample was not written: {r}");
    }
    if let (None, Some(h)) = (carry.hoist, s.lift) {
        carry.hoist = Some(sim::activity::carry::Hoist {
            to: s.node,
            at: s.sample,
            ..h
        });
    }
}

/// The carries in the controller's tick (#6300, [`Engine::joint`]): a crew's bodies' steps and its load's step are
/// taken together or not at all, at every tick the bodies catch up, so a load its ground's fixed geometry stops never
/// leaves its carriers a step ahead of it. Each crew is its carry's two carriers and its sides. A crew held stands
/// until the engine's tick, which stops its carry by the same name as ever (`souls:carry-blocked`) from where the
/// load is. A carry on its way down, or kept from a break-off, is no crew: it never steps.
pub struct CarryJoint<'a> {
    e: &'a mut Engine,
    live: &'a Tree,
    loads: BTreeMap<Id, (Id, Option<carry_room::Sweep>)>,
    /// #9097: where each place a body is held in is, read once a tick of the controller, when a crew is first admitted.
    places_at: Option<carry_room::PlacesAt>,
    /// #4932: the ground the things on their way have booked at this step.
    booked: driven::Booked,
}

impl sim::controller::Joint for CarryJoint<'_> {
    fn crews(&mut self, at: Micros) -> Vec<(Id, Vec<Id>)> {
        let e = &*self.e;
        self.booked = e.booked(at);
        // Sample before the first crew moves. Unprocessed and refused crews
        // still occupy their old material pose in either admission order.
        self.loads.clear();
        // One joint serves every tick the bodies catch up in: a body seated since the last is read where it is now.
        self.places_at = None;
        // A landing prepared on a copy still occupies the live slot until commit.
        for (&key, carry) in e.active_and_pending() {
            let pose = carry
                .staged
                .map(|s| s.sample)
                .or_else(|| carry.hoist.map(|h| h.at))
                .or_else(|| carry.track.last().map(|&(_, p, q)| (p, q)))
                // A restart can leave a load waiting for its landing without any live track.
                .or_else(|| e.kept.get(&key)?.1.map(|(pose, _)| pose));
            let sweep = pose.and_then(|p| carry_room::Sweep::held(self.live, carry, [p; 2]));
            self.loads.insert(key, (carry.ground, sweep));
        }
        e.carries
            .iter()
            .filter(|(a, carry)| !carry.lowering() && !e.kept.contains_key(a))
            .map(|(a, carry)| {
                let members = e.activities.members(*a).unwrap_or(&[]);
                let mut bodies: Vec<Id> = members.iter().take(2).map(|m| m.body).collect();
                bodies.extend(carry.sides.iter().map(|s| s.0));
                (*a, bodies)
            })
            .chain(e.asm.iter().flat_map(|asm| asm.fitting()).map(|(key, s)| {
                let sweep = e.set_held.get(&key).and_then(|(load, ..)| {
                    fit_room::sweep(self.live, key, s, load, [s.checked.1; 2])
                });
                self.loads.insert(key, (s.ground, sweep));
                (key, s.workers())
            }))
            // Each standing holder has a separate, short world track. Use its body as
            // key so another holder finishing or leaving cannot stop this one.
            .chain(
                e.stance_face
                    .iter()
                    .filter(|(_, s)| !s.arrived())
                    .map(|(&body, _)| (body, vec![body])),
            )
            .collect()
    }

    fn steer(
        &mut self,
        c: &Controller,
        controls: &mut [(Id, sim::controller::Driver, replica::pose::ControllerInput)],
        at: Micros,
        order: &dyn Fn(Id) -> Option<Id>,
    ) {
        let e = &mut *self.e;
        // #4932: a thing on its way brakes or goes on by where the bodies stand now, before they step.
        e.drive_on(self.live, c, at);
        e.steps_back(c, controls, at);
        // A catch-up can include several movement samples before the
        // engine tick. Do not revive contacts if either body walks back.
        e.offset_contacts.retain(|_, pair| pair.still_here(c));
        e.lift_contacts.retain(|_, h| h.standing(c));
        e.passes
            .retain(|key, p| e.led.get(key).is_some_and(|l| l.walk == p.walk));
        for (key, led) in &e.led {
            let Some((_, _, input)) = controls.iter_mut().find(|v| v.0 == led.front) else {
                continue;
            };
            let Some(carry) = e.carries.get(key) else {
                continue;
            };
            if order(led.front) != Some(led.walk)
                || led.turn.is_some()
                || carry.lifting()
                || carry.lowering()
                || carry.held.is_some()
                || input.velocity == Vec3::ZERO
            {
                continue;
            }
            let Some([a, b, ..]) = e.activities.members(*key) else {
                continue;
            };
            if led.front != a.body || c.carried(a.body) || c.carried(b.body) {
                continue;
            }
            if !e.passes.contains_key(key)
                && let Some(pass) = carry_room::Pass::new(self.live, c, carry, *led, b.body, at)
            {
                e.passes.insert(*key, pass);
            }
            if let Some(pass) = e.passes.get_mut(key)
                && let Some(v) = pass.velocity(c, a.body, input.velocity, at)
            {
                input.velocity = v;
            }
        }
    }

    fn has_obstacles(&self) -> bool {
        !self.loads.is_empty() || self.booked.any()
    }

    fn passes(&self, c: &Controller, step: [sim::mover::Body; 2]) -> bool {
        if self.booked.stops(c, &step).is_some() {
            return false;
        }
        self.loads.iter().all(|(&key, (ground, sample))| {
            let Some(carry) = self
                .e
                .carries
                .get(&key)
                .or_else(|| self.e.carry_landings.get(&key).map(|p| &p.0))
            else {
                // A part in a fit or its return is no longer an ordinary carry.
                let Some((_, fit)) = self
                    .e
                    .asm
                    .iter()
                    .flat_map(|a| a.fitting())
                    .find(|(k, _)| *k == key)
                else {
                    return false;
                };
                let workers = fit.workers().into_iter().filter(|&id| c.body(id).is_some());
                return sample
                    .as_ref()
                    .is_some_and(|sweep| sweep.passes(self.live, *ground, c, step, workers));
            };
            let members = self.e.walk_carriers(carry, c);
            sample
                .as_ref()
                .is_some_and(|sweep| sweep.passes(self.live, *ground, c, step, members))
        })
    }

    fn admit(
        &mut self,
        key: Id,
        at: Micros,
        controller: &Controller,
        path: &dyn Fn(Id) -> Option<[sim::mover::Body; 2]>,
    ) -> bool {
        if self.places_at.is_none() {
            let points = self.e.slot_points();
            self.places_at = Some(carry_room::places_at(
                self.live,
                controller,
                Some(&*points),
                at,
            ));
        }
        let places_at = self.places_at.as_ref().expect("read above");
        let e = &mut *self.e;
        if let Some((load, ..)) = e.set_held.get(&key)
            && let Some(asm) = e.asm.as_mut()
            && let Some(step) = asm.fit_step(key, at)
        {
            let reversing = e.walk_back.iter().any(|(a, ..)| *a == key);
            let ground = step.0.ground;
            let workers = step.0.workers();
            let moving = workers
                .into_iter()
                .filter(|&id| controller.body(id).is_some());
            let clear = carry_room::avoids(&self.loads, key, self.live, controller, path, moving);
            let Some(sweep) = fit_room::Fit::new(
                self.live, controller, key, load, places_at, &e.closed,
            )
            .advance(path, step, at, !reversing && clear) else {
                return false;
            };
            self.loads.insert(key, (ground, Some(sweep)));
            return true;
        }
        if let Some(stance) = e.stance_face.get_mut(&key) {
            let walls = e.fixed.get(&stance.ground).map(|(_, _, fixed, _)| fixed);
            return stance.admit(self.live, controller, walls, &self.loads, path, places_at);
        }
        e.joint_asked.insert(key);
        // Held at an earlier tick of this step: it stands until the engine's tick stops its carry.
        if e.joint_held.contains_key(&key) {
            return false;
        }
        let Some(carry) = e.carries.get_mut(&key) else {
            return true;
        };
        // #4932: nor does a crew with its load step onto ground a thing on its way has booked.
        if self.booked.any() {
            let bodies = e.activities.members(key).unwrap_or_default().iter().take(2);
            let bodies = bodies
                .map(|m| m.body)
                .chain(carry.sides.iter().map(|s| s.0));
            let steps: Vec<_> = bodies.filter_map(path).collect();
            let reach = driven::reach_of(&carry.load);
            if self.booked.stops_crew(controller, &steps, reach).is_some() {
                lift_held(&mut e.lift_holds, key, None, at);
                carry.hold_lift(at);
                return false;
            }
        }
        let crew = e
            .activities
            .members(key)
            .unwrap_or_default()
            .iter()
            .take(2)
            .map(|m| m.body)
            .chain(carry.sides.iter().map(|s| s.0));
        if !carry_room::avoids(&self.loads, key, self.live, controller, path, crew) {
            // Another crew's load, no body of its own to name.
            lift_held(&mut e.lift_holds, key, None, at);
            carry.hold_lift(at);
            return false;
        }
        // #8784: a crew carries on the floor it stands on. A member's step onto another node (a doorway, a stair's top
        // step) is not taken: the whole crew stands, nothing set down, and its leader's walk is stopped and told why
        // ([`Engine::held_up`]).
        let crossing = e
            .activities
            .members(key)
            .unwrap_or_default()
            .iter()
            .take(2)
            .map(|m| m.body)
            .chain(carry.sides.iter().map(|s| s.0))
            .find_map(|b| {
                let [was, next] = path(b)?;
                let (from, to) = (sim::index::place_of(&was).0, sim::index::place_of(&next).0);
                (from != to).then_some((b, from, to))
            });
        // #9123: but onto a floor a carry may work on, level with the crew, where its others can come after it, the
        // step is taken: the carry reads it in its own frame (#9122) until every member stands there, and is handed
        // over then ([`Engine::hand_over`]).
        if let Some(step) = crossing
            && !(e.through && may_cross(self.live, carry, key, path(step.0), step.2))
        {
            e.crossing.insert(key, step);
            carry.hold_lift(at);
            return false;
        }
        // #9122: each where its step would stand it, read in the carry's own frame.
        let (live, ground) = (self.live, carry.ground);
        let stands = |b: Id| path(b).and_then(|[_, m]| feet_on(live, ground, &m));
        // A carrier or a side with no body, or carriers drifted apart: the engine's tick this same tick breaks the
        // carry off by its own rules (`souls:partner-left`, `souls:carriers-apart`), its load set down from its last
        // sample, written; no step of the load is taken here, and none is checked there.
        let (ends, f, k) = match e.activities.members(key) {
            Some([f, k, ..]) => match (stands(f.body), stands(k.body)) {
                (Some(front), Some(back)) => ([f.body, k.body], front, back),
                _ => return true,
            },
            _ => return true,
        };
        let mut sides = BTreeMap::new();
        for (b, _) in &carry.sides {
            match stands(*b) {
                Some(at) => sides.insert(*b, at),
                None => return true,
            };
        }
        let apart = carry.stretched(f, k) || carry.side_apart(f, k, &sides).is_some();
        // A temporary body obstruction holds the entire step, without staging a sample or
        // breaking the grip. The load stands through a break-off, but the bodies still need room.
        let sample = (!apart).then(|| {
            carry
                .node_at(f, k)
                .and_then(|node| carry.step_samples(at, node))
        });
        if let Err(by) = carry_room::met(
            self.live,
            controller,
            path,
            carry,
            ends,
            sample.as_ref().and_then(|r| r.as_ref().ok()),
            (&e.loads, &e.grips),
            places_at,
        ) {
            lift_held(&mut e.lift_holds, key, by, at);
            carry.hold_lift(at);
            return false;
        }
        if apart {
            return true;
        }
        // Its ground's geometry is not read: nobody steps into what is not known. The engine's tick stops the carry.
        let Some((_, _, fixed, _)) = e.fixed.get(&carry.ground) else {
            return false;
        };
        match joint_step(carry, at, (f, k), fixed) {
            None => {
                let sweep = sample
                    .and_then(Result::ok)
                    .and_then(|poses| carry_room::Sweep::held(self.live, carry, poses));
                self.loads.insert(key, (carry.ground, sweep));
                true
            }
            Some(held) => {
                e.joint_held.insert(key, held);
                false
            }
        }
    }
}

/// #7793: a take-apart crew's places for laying its part down.
#[derive(Default)]
pub(crate) struct LayTries {
    /// Both carrier positions at the original pile, before trying any offset.
    pub(crate) pile: Option<[Vec3; 2]>,
    /// #9142: whether its part is laid the other way round from how it lay: settled as its crew has it in hand first.
    pub(crate) other_way_round: Option<bool>,
    /// The leader's last distinct position and when it got there, across changes of route and pile offset.
    pub(crate) stood: Option<(Vec3, Micros)>,
    /// How many it has given up.
    pub(crate) tried: usize,
    /// Whether the way to the one tried now has been searched again already.
    pub(crate) again: bool,
    /// Why the last was given up.
    pub(crate) why: Option<Refusal>,
    /// All given up: when, and what stood or lay round them then, each where it was.
    pub(crate) blocked: Option<(Micros, Vec<(Id, Vec3)>)>,
    /// How often its part was taken up again on the way back.
    pub(crate) taken_on: u8,
    /// #9142: whether its part, still standing, is laid down away from where it lay when it was stood up, and since when
    /// the way tried now is refused for more than where the crew stands.
    pub(crate) other_way: bool,
    pub(crate) way_shut: Option<Micros>,
    /// Why it could not be set down where the crew stands either, a minute after all were given up: since then places
    /// farther off are tried.
    pub(crate) kept_down: Option<Refusal>,
    /// Before the part is in hand: when its way out was refused last, where the crew stood then, and why.
    pub(crate) unseat_refused: Option<(Micros, Vec<Vec3>, Refusal)>,
    /// Laid down on its way, since when its crew is refused to take it up again: at first, and with no way given since.
    pub(crate) lies_since: Option<(Micros, Option<Micros>)>,
    /// #11082: in its place still, since when its crew is refused to take it out.
    pub(crate) kept_since: Option<Micros>,
    /// Let down on its way over somebody who stayed there: who, and where they stood over the ground.
    pub(crate) kept_by: Option<(Id, Vec3)>,
}

impl LayTries {
    /// The crew took its part up again off the ground, where it had set it down on the way: which way round it lays it
    /// is settled anew, from how it holds it now (#9142), and so is how long its leader has stood.
    pub(crate) fn took_up_again(&mut self) {
        self.taken_on += 1;
        self.other_way_round = None;
        self.stood = None;
        self.lies_since = None;
        self.kept_by = None;
    }

    /// Its part lies on its way, and its crew was given a way to take it up again (`goes`), or refused it. Whether it is
    /// left lying there: refused for a minute with no way given in between, or for three in all.
    pub(crate) fn left_lying(&mut self, goes: bool, now: Micros) -> bool {
        const MOST: Micros = crate::assembly::STALLED_CLEARABLE;
        if goes {
            if let Some((_, since)) = &mut self.lies_since {
                *since = None;
            }
            return false;
        }
        let (first, since) = self.lies_since.get_or_insert((now, None));
        now - *since.get_or_insert(now) >= MOST || now - *first >= 3 * MOST
    }
}

/// The engine's systems, with their own due list, moves and minter.
pub struct Engine {
    /// The world's step length, µs, as its bodies are stepped, given at each tick and act: a turn's walks are checked
    /// in it ([`Engine::turn_act`], #7758). `None` until given.
    pub(crate) controller_tick: Option<Micros>,
    /// #8305: the start of the newest tick due by the clock as this tick began, when the clock gives one (the world's
    /// own reading on a free-running clock, the recording's in a replay); given at each tick. See [`Engine::opened`].
    pub(crate) newest_due: Option<Micros>,
    /// #8136: of those an agreed activity waits for ([`Engine::agreed_members`]), who is at something it ordered itself
    /// this tick, and since which intent: the clock's word, for it knows the bodies' orders.
    pub at_own: crate::own_orders::Since,
    /// The world's clock runs in lockstep: it waits for each result asked of another thread (#9493: a place for a load
    /// that hangs), so two runs write the same records. Given at each tick.
    pub(crate) lockstep: bool,
    /// #8305: where a wait of this tick was counted from, when that is past the tick's own start: the world takes it
    /// and tells the recorder (its `Late` input).
    pub(crate) counted_late: Option<Micros>,
    header: Header,
    rules: Rules,
    kinds: Vec<ActivityKind>,
    activities: Activities,
    carries: BTreeMap<Id, Carry>,
    due: DueList,
    moves: Moves,
    mint: Minter,
    /// Entries written and not yet applied.
    out: Vec<Effect>,
    /// What the forms wrote this tick before the engine's acts, not yet applied either ([`Engine::forms_wrote`]).
    forms_out: Vec<Effect>,
    /// The start's bay waits (#5374), each to be written in a part of its own ([`Engine::start_waits`]).
    waits: Vec<Effect>,
    /// Whether a creator's edit was committed since the last tick: the assemblies' facts are written again (E209).
    edited: bool,
    /// The boats steered off their own loops (#3603).
    steered: BTreeSet<Id>,
    /// The things that go from stop to stop (#10182).
    lines: crate::lines::Lines,
    /// The things driven over the ground now (#4932).
    road: driven::Road,
    /// Whether the rides' seat courses (N14) were written to their things at this start.

    /// The moves an activity's roles may name (0.134 T1): content's, [`crate::moves::library`].
    library: Vec<Move>,
    /// The world's clock, whose beats a dance's moves start on (0.134 T3): the world's own ([`Engine::with_beats`]).
    line: Timeline,
    /// The loads the world's entries state, by plain kind (0.135 C2, [`Engine::with_loads`]).
    loads: BTreeMap<String, Load>,
    held_boxes: BTreeSet<String>,
    /// #8998: the closed container kinds the world's entries state, by plain kind: a body in one is never named.
    closed: BTreeSet<String>,
    /// #9011: for each held-up crew, where it was held (never told as a point aside) and the points aside it was told
    /// (not told again while another point is clear).
    aside_told: BTreeMap<Id, AsideTold>,
    /// What stopped this walk, retained across set-down checks (#9201, #9306).
    held_by: BTreeMap<Id, HeldBy>,
    /// #9201: the led carries whose held-up walk, asked again from where the crew stands, is the same walk: given up
    /// on the build's next pass.
    held_over: BTreeSet<Id>,
    /// #7136: the kinds whose entry states a load, grips or a raise that does not read, each its `entry.unread`.
    unread: BTreeMap<String, Refusal>,
    /// #8935: the kinds [`held_in_hands`] filled, of the engine's rules and of its activities' rules in that order:
    /// cleared and read again at each [`Engine::update_loads`].
    held_filled: [BTreeSet<String>; 2],
    /// Each load's grips by its entry's point names, by plain kind (#5067, [`grips::grips_of`]).
    grips: BTreeMap<String, Vec<Grip>>,
    /// Where one apart from a load's crew takes it over, by plain kind (#9142, [`grips::HAND_OVER`]).
    hand_overs: BTreeMap<String, Vec<Grip>>,
    /// The parts that are raised about a foot, by plain kind (#5067, `sim::activity::carry::raise::Spec`), and each
    /// crew's part on its way up or down ([`raise`]).
    raise_specs: BTreeMap<String, sim::activity::carry::raise::Spec>,
    raising: BTreeMap<Id, raise::Raising>,
    /// #5378: (crew, Soul) pairs whose gone member still holds the crew's part up alone, already said
    /// (`souls:hold-kept`): since when its client has been away, and the crew's members then.
    kept_named: BTreeMap<(Id, Id), (Micros, usize)>,
    /// #9552: (crew, Soul) pairs of gone members who are out of a crew that keeps their share of its hold, said to be
    /// missing (`souls:hold-kept`), with the body of each and the part held; and those of them whose clients are back,
    /// not said yet. In memory only: after a restart in between nobody is told that one is back.
    missing: BTreeMap<(Id, Id), (Id, Id)>,
    back: BTreeMap<(Id, Id), (Id, Id)>,
    /// #9493: the Souls whose clients are lost and whose bodies hold on alone to a load no place near takes, by crew and
    /// Soul: since when each has been away, and its crew's members then.
    held_on: BTreeMap<(Id, Id), (Micros, usize)>,
    /// #7320: the Souls of a withdrawn kind's activity kept holding a part alone (their leave would drop it), by
    /// (activity, Soul), with how many members it had then: named once, and asked again when its crew changes.
    withdraw_kept: BTreeMap<(Id, Id), usize>,
    /// Each crew's side carriers and their places while its part is on a seating's track (#5067): its carry, taken up
    /// again when the part comes back, keeps them.
    set_sides: BTreeMap<Id, Vec<(Id, [i64; 2])>>,
    /// Each such crew's offset its node was held at off its carriers (#6152, `Carry::held`), and whether it was lifted
    /// by its side holds (#8446, `Carry::across`), kept the same way.
    set_held: BTreeMap<Id, SetHeld>,
    /// Carriers to walk back beside their crew's part on a refused seating's way back (#5067), by crew: each begun at
    /// the next tick its body is free to be carried (`Engine::tick`).
    walk_back: Vec<(Id, Id, crate::assembly::Walk)>,
    /// The holds of each crew feeding its part in, as they were at the put (FOR-FABLE 6): a carrier who lets go on the
    /// slide is left out of the holds said from then, and is said again if the part comes back.
    fed_holds: BTreeMap<Id, Holds>,
    /// #9131: by crew, the hold of each member apart from it who takes a grip on its fed part's way in
    /// ([`crate::held_way`]), with where the grip is in the crew's node's frame: said from when it takes it, while the
    /// part is on its way, and its reach checked each tick as a carrier's is.
    fed_takes: BTreeMap<Id, Vec<(crate::held_way::Grip, grips::Hold)>>,
    /// The crews' seating, when the world's kinds join parts (0.135 A2, [`Engine::with_structure`]).
    asm: Option<crate::assembly::Assembly>,
    /// Each take waiting for its commit: the crew's ground, its node's pose and its audience, to start its carry.
    taking: BTreeMap<Id, Taking>,
    /// The crews whose part a lone holder lays down, prepared and not yet written or refused ([`Engine::lay_down`]): a
    /// kept leave asks no second one meanwhile (#7794).
    laying: BTreeSet<Id>,
    /// Each unseat waiting for its commit whose part leaves its place on a planned track of more than one leg (#8511,
    /// [`way_out`]): the place it leaves, the track, and its crew's reach.
    ways_out: BTreeMap<Id, WayOut>,
    /// #9169: the crews whose part is being fed out of its place: it waits where it is borne for one whose hold is
    /// due again and who is not within reach of it.
    fed_outs: std::collections::BTreeSet<Id>,
    /// #7793: by crew, what its feed-out was last refused with ([`kept_feed`]).
    feeds_kept: BTreeMap<Id, FeedKept>,
    /// #7793: by take-apart crew, the place one of it was last told to stand at, where it stood then, and since when.
    pub(crate) told_walks: BTreeMap<Id, (Vec3, Vec3, Micros)>,
    /// What a take-apart's next part is judged against in its crew's hands ([`Engine::take_side`]): the part, everything
    /// installed on its ground but it, and when that was read.
    pub(crate) take_round: BTreeMap<Id, (Id, Arc<Fixed>, Micros)>,
    /// Each member of a build that let another pass on its way to the place it is sent to ([`steps::LetPass`]).
    pub(crate) let_pass: BTreeMap<Id, steps::LetPass>,
    /// #7793: by take-apart crew, the places for laying its part down it has given up.
    pub(crate) lay_tries: BTreeMap<Id, LayTries>,
    /// #7793: by take-apart crew, its way to where its part is laid.
    pub(crate) lay_ways: BTreeMap<Id, LayWay>,
    /// The crews whose take is on its track into their hands (#5067): their holds are said in the phase `souls:lift`
    /// until the track ends (`souls:lifted`), then `souls:carry`, the part in their hands.
    take_lifting: BTreeSet<Id>,
    /// The entries the joined-part rule was read from, to read it again for the activities after a restart: the
    /// world's one shared library (M13, #5512).
    joining: Option<Arc<Json>>,
    /// Loads found riding a carry at a restart, set down at the first tick (0.135 C3): (activity, load).
    riding: Vec<(Id, Id)>,
    /// #9464: the crews whose load a restart still has to set down for the first time: held, one judged a tick.
    owed: BTreeSet<Id>,
    /// #9464: the crew whose owed load was taken last: the next waits until it lies.
    settling: Option<Id>,
    /// #9464: the crew whose kept load was judged again last, so the next in turn is judged at the next tick.
    kept_last: Option<Id>,
    /// #9464: the crews whose load this build leaves held ([`crate::stalled`]).
    left: BTreeMap<Id, crate::stalled::Left>,
    /// #9464: what the start's note says the run before ended itself on, until the first tick takes it.
    note: Option<crate::stalled::Note>,
    /// #9464: the trials of loads left held while a leave of their crew waits ([`Engine::trials`]).
    trials: BTreeMap<Id, crate::stalled::Trial>,
    /// #9464: a replay's word of the loads left held at this tick, from the recording's inputs: no note, build or trial
    /// is asked then.
    replayed: Option<BTreeMap<Id, crate::stalled::Left>>,
    /// #9464: the loads this start left held, for the recorder: each crew, and what its node says.
    pub(crate) left_now: Vec<(Id, Value)>,
    /// #9464: this build, by which a load left held is tried again only by another.
    build: String,
    /// #9464: what the clock is working on, for the watchdog's note.
    pub(crate) work: Arc<crate::stalled::Work>,
    /// #9493, #10083: the crews' loads that no place near takes: when each is judged again.
    slow: BTreeMap<Id, lowering::Again>,
    /// #10083: who and what barred the places near the load judged last, where they were looked at.
    barred: Option<lowering::Barred>,
    /// #9493: the loads that hang in the air with nobody at them.
    in_air: lowering::LeftInAir,
    /// #9665: the loads somebody stops on their way down: when another place is looked for.
    elsewhere: BTreeMap<Id, lowering::Elsewhere>,
    /// When another place was looked for last, by a load that begins to and by one that goes on with it: one of each at
    /// a tick, however many are stopped.
    looked_elsewhere: [Option<Micros>; 2],
    /// Interrupted lift origins and holds already announced for them.
    pub(crate) turn_origins: tilt::Turns,
    pub(crate) turn_notices: tilt::Notices,
    /// How often each retiring holder's set-down has been checked again (0.135 A2): its maps go stale as its body goes.
    retried: BTreeMap<Id, u8>,
    /// When each crew's seating at a track's end was first found stale (FOR-FABLE 15), and how long it may wait.
    seat_since: BTreeMap<Id, Micros>,
    seat_wait: Micros,
    /// Each carrying ground's fixed geometry, with what it was read at (0.135 C7): the walkers' ground versions and the
    /// carries on it then, each by its activity and when it began. A take, a lift or a set-down moves a load off or
    /// onto its ground without changing a walker's map (`crate::assembly::Ready::town_part`), so the versions alone
    /// would keep a part just taken where it stood, and a load just set down out of the geometry, until the next
    /// seating (two crews taking two bents at once).
    fixed: BTreeMap<Id, FixedRead>,
    /// The way searches lifts asked since the last call to [`Engine::ways_asked`], in order.
    asked: Vec<WayAsk>,
    /// Each lift waiting for its way, by intent: the act, run again when the way comes back ([`Engine::way_back`]).
    waiting: BTreeMap<Id, Act>,
    /// Each way back and not yet read by its lift run again, by intent: what was asked, and the way or its refusal.
    found: BTreeMap<Id, (WayAsk, Way)>,
    /// What [`Engine::resting`] keeps between calls.
    resting: Resting,
    /// What the world's facts say of the points their things list ([`Engine::with_laid`]).
    laid: Arc<import_eden::FactPlaces>,
    /// The world's entries by kind ([`Engine::with_loads`]): a seat's slots, which a touch reaches a seated body at.
    /// The world's one shared library (M13, #5512).
    entries: Arc<Json>,
    /// #8844 review: the same entries behind one handle that every reader of a seated body's place shares
    /// ([`Engine::slot_points`]). It is set again with them, so the walkers' follower guard and a give read a kind a
    /// creator re-places at once, and a restart's activities read them as the built ones did. Written and read on the
    /// clock thread only.
    seat_entries: Arc<std::sync::RwLock<Arc<Json>>>,
    /// Each lifted carry whose front has walked (`v2/docs/moving-group.md` rule 3): its front, which leads, the
    /// front's latest walk, and the turn that walk takes the crew through, if any. While the carry lasts its other
    /// carriers keep their places from the front, by follow orders `crate::answers` keeps ([`Engine::carry_follows`]).
    led: BTreeMap<Id, Led>,
    /// Why each led carry broke off (its load set down by the world), until [`Engine::led_over`] reads it.
    broke: BTreeMap<Id, &'static str>,
    /// What each led carry that broke off `souls:carriers-apart` says of it (#5441: who was off its place, how far, what
    /// was in its way, where the load was set down, the next step), for its front's walk.
    broke_said: BTreeMap<Id, String>,
    /// Why and when each crew's carry last broke off, its part set down (#5067): a put by a crew that holds nothing
    /// says so, never a bare `part.not-held`.
    set_down_why: BTreeMap<Id, (&'static str, Micros)>,
    /// Crews newly holding a standing part (#5067, E209).
    stances: BTreeSet<Id>,
    /// Held support to (approaching stock, waiting at the outer end).
    approaching: BTreeMap<Id, (Id, bool)>,
    /// #7757: each raise's crew whose hands go from where the raise ended to where a standing part is held, its
    /// contacts sampled until they are there (`raise::Finishing`): held only then.
    finishing_holds: BTreeMap<Id, raise::Finishing>,
    /// Each holder on the way to its stance, watched until arrival or interruption.
    stance_face: BTreeMap<Id, holding_stance::Stance>,
    /// What the stands of holders were found to be in the way of (#11474, [`Engine::holders_give_way`]).
    stands_tried: BTreeMap<Id, holder_stands::Tried>,
    /// Acts held while a carry's node is on a lift's or a set-down's track (#5067), by the carry: a set-down or a put
    /// asked during its lift, the last member's leave during its set-down (its node holds the load until it rests).
    /// Each runs again when the track ends ([`Engine::reruns`]), answered then.
    held: BTreeMap<Id, Vec<Act>>,
    /// Held acts whose track has ended, to be run again.
    rerun: Vec<Act>,
    /// Leaves taken that wait while bodies outside the crew stand where the carry they break off would set its load
    /// down (#7250), by intent: the crew.
    departures: steps::Departures,
    /// Each crew's ways aside in this lift (#9242).
    asides: BTreeMap<Id, steps::Aside>,
    /// Whose turn it is to look for ground far off: one crew's in a tick (#11485).
    far_turns: steps::Turns,
    /// What lies in the way where each crew's part is to be laid down to be raised, and would tip (#6503).
    lies: BTreeMap<Id, steps::Lies>,
    /// The builds' own parts that lie so, and who takes them aside (#11574).
    own_way: steps::OwnWay,
    no_asides: bool,
    /// Whether the world leaves a build that stands still to its members ([`steps::Pace`]).
    no_minute: bool,
    /// The same, `near` or `all` of it: it may still go back to where its part lay.
    test_no_ground: Option<String>,
    /// Whether the first crew that looks for a place aside has its walk broken off, its carriers too far apart, once:
    /// only in a test of a debug build.
    test_apart: bool,
    #[cfg(debug_assertions)]
    stops: steps::Stops,
    /// How many of a lift's ways aside are given up at their first step: none but in a test of a debug build.
    asides_up: usize,
    leave_waits: BTreeMap<Id, Id>,
    /// #6034: each crew's way with room for its part, those asked since the last call to [`Engine::routes_asked`], how
    /// many were ever asked, and whether nobody searches them (the way thread is gone).
    routes: route::Routes,
    routes_asked: Vec<CrewAsk>,
    /// #6034: the last straight walk judged of each crew.
    ways_judged: BTreeMap<Id, route::Judged>,
    route_number: u64,
    no_routes: bool,
    /// #9201: the bodies that step clear of the part they carried as the last part of their leave of a joined build
    /// ([`steps::StepClear`]).
    step_clears: BTreeMap<Id, steps::StepClear>,
    /// The joined builds seen with a crew at work: the pass that finds one finished sends its members back from it once
    /// ([`Engine::stand_back`]). In memory only: after a restart nobody is sent back from what stands finished.
    unfinished: BTreeSet<Id>,
    /// #11082: when each joined build last got something done, and what it says once that is long ago.
    quiets: BTreeMap<Id, steps::Quiet>,
    /// How each joined build gets on, and the step the world does for one that stands still ([`steps::Pace`]).
    forcing: BTreeMap<Id, steps::Pace>,
    /// Those who stand on a part that the world is to move, each with the ground and how what they stand on lies in it.
    carried_off: Vec<(Id, Id, sim::ground::scene::Xform)>,
    /// The crews whose step the world did, and when.
    overtaken: BTreeMap<Id, Micros>,
    /// #9242: by crew, the body its part's last put was refused for, and the ways that put needs clear.
    put_needs: BTreeMap<Id, (Id, Vec<steps::Way>)>,
    /// #9201: each crew of a joined build whose leader walks its lifted part to a place: the place, how near the
    /// leader has come to it, and since when it has come no nearer ([`steps::LED_SAID`], [`steps::LED_GIVEN_UP`]).
    led_stalls: BTreeMap<Id, (Vec3, i64, Micros)>,
    /// #9201: for a crew whose leader's walk was given up, the body of no member that stood nearest its part's way
    /// then, and where: its place is tried again once that body has moved.
    led_near: BTreeMap<Id, steps::Beside>,
    /// #9201: each carry whose begun lift a body holds: since when, and the last tick it was held at.
    lift_holds: LiftHolds,
    /// The last reported reason a joined build waits, cleared when it changes.
    build_waits: BTreeMap<Id, steps::BuildWait>,
    /// #10180: each build that too few have joined to begin: when it was last asked how many more it needs, and who was
    /// in it then. In memory only.
    counted: BTreeMap<Id, (Micros, Vec<Id>)>,
    /// The unanswered put of a joined build. Begins afresh after a restart.
    room_checks: BTreeMap<Id, steps::RoomCheck>,
    /// The active ordinary place walk that clears a joined crew's loaded approach.
    joined_clearances: BTreeMap<Id, steps::JoinedClearance>,
    /// The working places of each joined build that a body kept a member off (#9185).
    stations_off: BTreeMap<Id, Vec<steps::StationOff>>,
    /// #11082: who has nothing to do with a joined build and stands in its way.
    asked_aside: steps::AskedAside,
    /// The grounds its open builds work on, as last given to the bodies (#11441).
    grounds: steps::Grounds,
    /// #11082: by plan and place, a part that its crew was refused stays there for now, and why.
    takes_left: BTreeMap<(Id, u64), steps::TakeLeft>,
    /// The part each joined build's crew is on its way to lift (#9142).
    choices: steps::Choices,
    /// The part each joined build's crew is on its way to hand up, and who stands where for it (#9142).
    hand_ups: BTreeMap<Id, hand_up::Planned>,
    /// #9142: where those above stand for each place a part is handed up to ([`hand_up::Plans`]).
    hand_up_plans: hand_up::Plans,
    /// #9142: the places of builds that a crew found no way to with its part, and who they were.
    failed: steps::Failed,
    /// #9142: the loose parts that lie on a floor of a build, and the crews that fetch them down.
    fetches: steps::lies_above::Fetches,
    /// #9142: the ways in and up from the open ground ([`sim::walk::town::Town::passages_on_ground`]), and in which
    /// version of which ground.
    passages: (Option<(Id, u64)>, Vec<sim::walk::town::Passage>),
    /// Where each crew raises its part beside its place for those above (#9142): None once it was led there, and where
    /// there is no such place. From then on the put says where it goes.
    beside: BTreeMap<Id, Option<(Vec3, replica::pose::Quat)>>,
    /// #9983: the builds in which what a leaving member holds could not be laid down, and what each goes on to bring
    /// instead ([`Engine::decide_bracing`]).
    bracing: BTreeMap<Id, steps::Bracing>,
    /// The turns of the joined builds' members at their work, by body: whose is next ([`steps::by_turn`]). In memory
    /// only: after a restart nobody has worked yet.
    turns: BTreeMap<Id, steps::Turn>,
    /// The leaves kept on an activity's node ([`steps::F_PARKED_LEAVES`]), by intent: however each one's request ends,
    /// its row is cleared with its answer ([`Engine::kept_leave_ended`]).
    kept_leaves: BTreeSet<Id>,
    /// Why each kept holder's leave last waited, as the world said it ([`Engine::holder_leave_step`]), by intent.
    leave_said: BTreeMap<Id, wait_told::LeaveSaid>,
    /// Live notices for blocked explicit returns, separate from a parked leave.
    /// Whose leaves wait with it, too.
    return_said: BTreeMap<Id, (wait_told::Told, BTreeSet<Id>)>,
    /// The crews keeping their load held as breaking off would set it down on bodies outside them (#7250, #7259), and
    /// the bodies in the way as it was last judged ([`Engine::say_waiting`]), said to the crew or not; forgotten when it
    /// breaks off or its carry goes on.
    waiting_said: BTreeMap<Id, BTreeSet<Id>>,
    /// What each crew was told its load waits for, kept held or stopped on its way down (#9914).
    load_said: BTreeMap<Id, wait_told::LoadSaid>,
    /// The carries kept from the world's own break-off while a body outside the crew stands where its load would come
    /// down (#7259, [`Engine::kept_over`]): the break-off's name, and [`Carry::release`]'s `here` for one found after a
    /// restart. Each is judged again every tick and never steps.
    kept: BTreeMap<Id, (&'static str, Option<Here>)>,
    offset_contacts: BTreeMap<Id, contact::Contacts>,
    lift_contacts: BTreeMap<Id, contact::Pickup>,
    /// The carries whose crews a tick of the controller held where they stood, and why (#6300, [`CarryJoint`]): from
    /// the bodies' step to the engine's tick that stops each by that name.
    joint_held: BTreeMap<Id, Held>,
    /// #8784: the crews a tick of the controller held because a member's step would take it onto another node than the
    /// one it stood on (a doorway, a stair's top step): the member, the node it stands on and the one it would step onto.
    crossing: BTreeMap<Id, (Id, Id, Id)>,
    /// #9123: whether a crew's member may step onto another floor with its load ([`may_cross`]). Off: a crew's other
    /// members keep their places by a follow that crosses no doorway, so a crew that went through would be torn apart
    /// at the door; it is held there instead (#8784) until they can come after it (#9177).
    pub(crate) through: bool,
    /// The carries a tick of the controller asked about since the bodies' step began (#6300): each has stepped with
    /// its crew, been held, or is broken off by the engine's tick; none is checked again after its bodies moved.
    joint_asked: BTreeSet<Id>,
    passes: BTreeMap<Id, carry_room::Pass>,
    /// The crews whose load came to rest this tick (#5533): its move out of the crew's slot is not yet in the tree the
    /// tick's acts read. Cleared as each tick begins.
    landed: BTreeSet<Id>,
    /// Each crew's set-down on its way down, by the carry: its intent, answered when the load rests (#5067).
    answering: BTreeMap<Id, Id>,
    /// Set-downs whose load rests (or whose carry is gone), to be answered with their receipts.
    answered: Vec<Id>,
    /// Pending set-downs that the last retirement could not complete
    /// at the requested place. Answered through the ordinary refusals.
    interrupted_landings: Vec<(Id, Id, Refusal)>,
    /// #9110: the bodies whose own walks ended since the last tick's holds were taken ([`Engine::walk_ends_hold`]).
    walk_ends: Vec<Id>,
    /// #9470: the bodies whose hold ended as they walked off their part, until that walk ends
    /// ([`Engine::holders_there`]).
    let_go: BTreeSet<Id>,
    /// Each crew's lift prepared and waiting for its commit through the walkers' maps (#7128): the carry it starts
    /// and the intent and Soul that asked. The lift is written, and the carry begins, only with its map.
    carry_commits: BTreeMap<Id, (Carry, Option<(Id, Id)>)>,
    /// Each crew's final landing prepared and waiting for its commit through the walkers' maps (#7128): the carry,
    /// its load at its track's last sample, kept until the landing is written or refused.
    carry_landings: BTreeMap<Id, (Carry, LandingIdentity)>,
    /// Crews whose landing could not be prepared, or was refused for a reason other than bodies in its way (#7128):
    /// set down on the clock as before this cut, never left hanging ([`Engine::landing_unmapped`]).
    landings_unmapped: BTreeSet<Id>,
    /// The lifts and landings to commit through the walkers' maps, as a crew's takes and seatings are.
    carry_ready: Vec<crate::assembly::Ready>,
    /// The bodies each waiting landing was last said to wait for (`souls:landing-waiting`), said again only when
    /// they change.
    landing_waits: BTreeMap<Id, Vec<replica::edit::Unsafe>>,
    /// Each crew's landings judged off the clock before its load goes down (#7353), by where each would rest: one out
    /// at a time, and each answer kept a while ([`PROBE_KEPT`]).
    probes: BTreeMap<Id, Vec<Probe>>,
    /// The carries kept as no ground below or beside their load is clear (#7270, #7353), said once.
    no_ground: BTreeSet<Id>,
    /// Those of [`Engine::no_ground`] that are there only as their landing could not be worked out (#10427): until it is.
    unworked: BTreeSet<Id>,
    /// #9719: the kept crews whose load found no ground on the rings beside it, and how many looks between them
    /// ([`shift_of`]) found none either. Only how far the looking has come, as [`Engine::probes`]: the looks come in one
    /// order, so a world just started finds the same place, and where a load goes down is on its own track.
    between: BTreeMap<Id, u32>,
    /// Whether the open ground's fixed geometry was read once since the start (#9440).
    ground_read: bool,
    /// Whether a checker judges landings off the clock (#7353): with none (an engine driven without one), a load goes
    /// down as before, its landing judged by its own guard as it lands.
    judges: bool,
    /// How many times in a row each crew's landing came back unjudged (#7353), up to [`PROBE_TRIES`].
    unjudged: BTreeMap<Id, u32>,
    /// The carries kept by a break-off while their landing is judged or after it was refused, nobody outside the crew
    /// under the load (#7408): a walk of the crew carries such a one on, held.
    kept_judged: BTreeSet<Id>,
    /// The crews whose load's landing was last refused by its guard (#7408), until one is judged clear: a last
    /// member's leave never brings such a load straight down, however old the refusal.
    refused: BTreeSet<Id>,
    /// What each break-off kept while its landing is judged says with its set-down once it goes down (#7408: who was
    /// off its place, what the load met).
    kept_more: BTreeMap<Id, BTreeMap<u64, Value>>,
    /// The walks that name a loaded crew (#5373, walk parameter [`CREW_WALK`]), by intent, until each starts: such a
    /// walk leads its crew ([`Engine::walked`]), or is already done while another member's leads it.
    marked: BTreeMap<Id, Id>,
    /// How far beyond its place each end of a crew stands as each marked walk about to start begins, and by its end,
    /// µm (#7181, #7576, [`Engine::crew_walk_goal`]), until the walk leads its crew ([`Led::out_from`], [`Led::out`]).
    outs: BTreeMap<Id, (i64, i64)>,
    /// The crews whose node holds a goal (#5373, `sim::activity::carry::F_GOAL`), and whether each has held its load
    /// since: the goal is set to `[]` once a part is seated in its slot, or once the load it held is set down.
    goals: BTreeMap<Id, bool>,
    /// The crews that have said `souls:activity-ready` (#5412) and are ready still: each says it again only once it
    /// has stopped being ready and is ready again.
    ready: BTreeSet<Id>,
    /// The crews whose node says the world set their load down (#5665, `sim::activity::carry::F_SET_DOWN`), until each
    /// holds anything again: a walk still naming one is refused with it ([`Engine::bound`]).
    set_down: BTreeSet<Id>,
    /// #5665: the crew whose mark the act now running cleared, and its entries' place in the activities' stream.
    unmarked: Option<(Id, usize, usize)>,
    /// #8833: the place to stand the act now running named as it was refused, on its way out with that refusal
    /// ([`Engine::act_told`]). Empty between acts.
    told: Option<Box<replica::effects::Place>>,
}

/// A lifted carry's front walking (moving-group rule 3): its body, its walk, and where that walk turns the crew: the
/// walk's goal and the carry's heading there (x, z on its ground's plan, from its back toward its front), when the walk
/// names one (walk parameter 3, the client's `carry to <bay> <slot>`) or goes to a pose of the carry's way (0.135 R2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Led {
    pub front: Id,
    pub walk: Id,
    pub turn: Option<([i64; 2], [i64; 2])>,
    /// How far its carrier furthest off its place was as this walk began, µm (#5441, [`Engine::held_up`]).
    pub from: i64,
    /// The walk's goal on its ground, when it names one (#5571, [`Engine::walking_into_seated`]).
    pub goal: Option<Vec3>,
    /// How far beyond its place in the carry each end stands on this walk, µm (#7181, [`Engine::crew_walk_goal`]): zero
    /// unless an end's straight way to its place where the walk ends is ground it may not stand on.
    pub out: i64,
    /// How far beyond its place each end stood as this walk began, µm (#7576): each end's place eases from there to
    /// [`Led::out`] by the share of the way walked.
    pub out_from: i64,
}

/// A carrier keeping its place in a led carry (moving-group rule 3): the carry, its front, the carrier's body and
/// Soul, its place in the carry's frame (`[along, across]` µm from the front, +along from the back toward the front,
/// +across as [`Carry::place_of`] has it), the carry's heading now (from its last sample) and the front's walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keeps {
    pub activity: Id,
    pub front: Id,
    pub walker: Id,
    pub soul: Id,
    pub place: [i64; 2],
    /// Its place where the leader's walk begins, as `place` (#7181): `place` but for a walk whose ends go beyond their
    /// places ([`Led::out`]), which they do by the share of the way the leader has walked.
    pub start: [i64; 2],
    pub heading: [i64; 2],
    pub led: Led,
}

/// A place `[along, across]` in a carry's frame as an offset on the plan, the carry heading `h` (x, z, any length,
/// not zero): along `h` and across it (`[-h.z, h.x]`), as [`Carry::place_of`] reads a place.
pub fn on_plan(place: [i64; 2], h: [i64; 2]) -> [i64; 2] {
    let (h0, h1) = (i128::from(h[0]), i128::from(h[1]));
    let l = h0
        .saturating_mul(h0)
        .saturating_add(h1.saturating_mul(h1))
        .isqrt()
        .max(1);
    let (a, c) = (i128::from(place[0]), i128::from(place[1]));
    let v = |n: i128| i64::try_from(n / l).unwrap_or(0);
    [
        v(a.saturating_mul(h0).saturating_sub(c.saturating_mul(h1))),
        v(a.saturating_mul(h1).saturating_add(c.saturating_mul(h0))),
    ]
}

/// The most a walk's heading for its carry (parameter 3) may be on either axis, µm: a direction, read at any length
/// up to this; one beyond is no heading.
pub const HEADING_MOST: i64 = 1 << 40;

/// How much narrower than a body the room is that a take-apart crew's way keeps for one standing beside it, µm (#7793):
/// what the search's own square of a carrier is wider than a body.
const BODY_CLOSE: i64 = turn::BODY_HALF - sim::ground::HUMAN_RADIUS * 1000;

mod physical;
pub use physical::Physical;
pub use route::{CrewAsk, CrewWay};

/// What the way thread searches: a lift's way, or a crew's with its part (#6034).
pub enum Search {
    Lift(Box<WayAsk>),
    Crew(Box<CrewAsk>),
    /// A driven thing's (#4932).
    Drive(Box<driven::DriveAsk>),
}

/// The holds kept on `activity`'s node (#5067, [`grips::F_GRIPS`]), if it keeps any.
pub fn holds_on(tree: &Tree, activity: Id) -> Option<Holds> {
    let n = tree.handle(activity).and_then(|h| tree.node(h))?;
    Holds::read(n.fields().get(&grips::F_GRIPS)?)
}

/// `activity`'s holds kept on its node said again in `phase`, from `by`'s time until `until` (a track's end), the same
/// carriers on the same grips (#5067); nothing when it keeps none.
fn regrip(
    activities: &mut Activities,
    tree: &mut Tree,
    activity: Id,
    phase: &str,
    until: Option<Micros>,
    by: (Micros, Actor, Cause),
) -> R<()> {
    let Some(mut h) = holds_on(tree, activity) else {
        return Ok(());
    };
    h.phase = phase.to_owned();
    h.since = by.0;
    h.until = until;
    activities.next = tree.next();
    activities.carry_grips(tree, activity, &h, by)
}

/// `activity`'s crew goes on holding its standing part (#5067): its holds said [`grips::HELD`], each holder's hands on
/// its end of the part, in its own plane, at a standing body's height ([`grips::standing`], E209), `half` being the
/// part's half size (µm).
fn hold_standing(
    activities: &mut Activities,
    tree: &mut Tree,
    activity: Id,
    half: Option<Vec3>,
    by: (Micros, Actor, Cause),
) -> R<()> {
    let Some(mut h) = holds_on(tree, activity) else {
        return Ok(());
    };
    if let Some(half) = half {
        h.holds = grips::standing(&h.holds, half);
    }
    h.phase = grips::HELD.to_owned();
    h.since = by.0;
    h.until = None;
    activities.next = tree.next();
    activities.carry_grips(tree, activity, &h, by)
}

/// `activity`'s carriers let go of their grips as its load comes to rest (#5067): at once for a load set down at once,
/// at the end of its set-down's track otherwise, or as that begins when it leaves their hands (#9142,
/// [`Engine::out_of_hands`]): said once. A failure is said and changes nothing.
fn let_go(activities: &mut Activities, tree: &mut Tree, activity: Id, by: (Micros, Actor, Cause)) {
    if holds_on(tree, activity).is_some_and(|h| h.phase == grips::RELEASED) {
        return;
    }
    if let Err(r) = regrip(activities, tree, activity, grips::RELEASED, None, by) {
        eprintln!(
            "worldd: the grips of {} were not let go: {r}",
            show(activity)
        );
    }
}

/// Sets `carry`'s load down where the carry last had it, at rest on `ground`, and has the world say `why`
/// (`souls:carry-set-down`, 0.135 C3): on a set-down's track (#5067, [`Carry::release`]), so the caller keeps the carry
/// until it rests ([`Carry::lowering`]); a lift's track is ended by name first (`souls:lift-cancelled`) and the load
/// goes back along it to where it lay. A carry already on its way down keeps to its track and nothing is said. Its
/// entries are stamped with `by`'s intent and Soul, or the world's, and go in the activities' stream, so every entry
/// leaves the engine in the order it was written.
#[allow(clippy::too_many_arguments)]
fn break_off(
    carry: &mut Carry,
    activities: &mut Activities,
    tree: &mut Tree,
    now: Micros,
    here: Option<((Vec3, replica::pose::Quat), Option<i64>)>,
    why: &'static str,
    by: Option<(Id, Id)>,
    more: BTreeMap<u64, Value>,
) -> R<()> {
    if carry.lowering() {
        return Ok(());
    }
    let lift = carry.hoist.filter(|_| carry.lifting());
    let track = carry.release(tree, now, carry.ground, here, why)?;
    let mut effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
    for e in &mut effects {
        if let Some((intent, soul)) = by {
            e.envelope.cause = Cause::Intent(intent);
            e.envelope.actor = Actor::Soul(soul);
        }
    }
    activities.stream.extend(effects);
    activities.next = tree.next();
    let (actor, cause) = match by {
        Some((intent, soul)) => (Actor::Soul(soul), Cause::Intent(intent)),
        None => (Actor::World, Cause::World),
    };
    let (a, load) = (carry.activity, carry.board);
    if let Some(h) = lift {
        let w = (now, actor, cause);
        activities.carry_track(
            tree,
            a,
            load,
            "souls:lift-cancelled",
            (h.t0, now),
            Some(why),
            w,
        )?;
    }
    if let Some(t) = track {
        let w = (now, actor, cause);
        activities.carry_track(tree, a, load, "souls:set-down", t, Some(why), w)?;
    }
    activities.carry_set_down_with(tree, a, load, why, (now, actor, cause), more)?;
    // #5067: its carriers let go of their grips when the load rests: now when it is set down at once, else at the end
    // of its set-down's track ([`let_go`]).
    if !carry.lowering() {
        let_go(activities, tree, a, (now, actor, cause));
    }
    Ok(())
}

/// What a look for a place to put a load down found ([`Engine::place_beside`]).
enum Beside {
    /// It goes down there: straight down, or `aside` as the carry holds it.
    Goes(Carry),
    /// One place is being judged off the clock.
    Judging(Carry),
    /// Whether it may go down at one place could not be worked out (#10427): no other is looked at meanwhile.
    Failed(Carry),
    /// None is clear, and whom each refused one would have harmed.
    Nowhere(Carry, Vec<replica::edit::Unsafe>),
}

/// How long a landing's off-clock verdict is kept, µs (#7353): a place refused is asked again after it, as the bodies
/// it was refused for may have moved.
const PROBE_KEPT: Micros = 1_000_000;

/// Why a load found riding at a start is set down (0.135 C3).
const RESTARTED: &str = "souls:world-restarted";

/// #9464: why a crew's load still waits: the restart sets down one load a tick, and this one's turn has not come.
const OWED: &str = "carry.set-down-owed";

/// #9464: what ends the wait of a carrier a load left held cannot be held without, said to it.
fn leave_waits_for(tried: Tried) -> &'static str {
    if tried == Tried::Ended {
        "another build of the world starts. Leaving the world (life:leave) lets you go at once; the load then stays \
         where it is"
    } else {
        "that is quick (it is worked out beside the clock once a minute) and the load lies. If it never is, it waits \
         until another build of the world starts. Leaving the world (life:leave) lets you go at once; the load then \
         stays where it is"
    }
}

/// #9464: why a crew's load still waits: another load is held under it.
const OVER_HELD: &str = "carry.over-held-load";

/// How many times a landing comes back unjudged before it is left to its own guard as it lands (#7353).
const PROBE_TRIES: u32 = 40;

/// How many places beside a load whose carrier is gone are judged off the clock, nearest first (#7353).
const PROBE_PLACES: usize = 4;

/// A landing judged off the clock before its load goes down (#7353, [`crate::assembly::Step::Probe`]): where it would
/// rest (the node, position and turn its set-down's track ends at), and the guard's verdict once it comes back, with
/// when: none while it is out.
#[derive(Clone, Debug)]
struct Probe {
    // A trial landing for a particular explicit fit and uninterrupted pause.
    // It has no authority over a later ordinary set-down of this same load.
    fit: Option<(Id, Micros)>,
    ordinary_waiting: bool,
    // Only while this check is out. An old answer must not unblock a
    // later order or attach its proof to a replacement landing.
    pending: Option<Box<crate::assembly::Ready>>,
    proof: Option<LandingProof>,
    board: Id,
    rest: (Id, Vec3, replica::pose::Quat),
    // Refused for nobody: it could not be worked out (#10427).
    answer: Option<(Micros, Result<(), Vec<replica::edit::Unsafe>>)>,
}

/// A body that may move, with the time the build first waited for it, or
/// the part and site a carrier would walk into. An unknown cause never authorizes moving the landing.
#[derive(Clone, Copy)]
enum HeldBy {
    Body(Id, Option<Micros>),
    Seated(Id, Id),
}

/// Re-preparation can reuse a requested transfer and its timestamp
/// while a member or one of the assigned hands has changed.
#[derive(Clone, Debug)]
struct LandingIdentity {
    transfer: Effect,
    release: Option<Holds>,
    holders: Vec<Id>,
}

fn release_hands(effects: &[Effect], activity: Id) -> Option<Holds> {
    effects
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .find_map(|ev| {
            if ev.name.as_str() != "souls:carry-grips"
                || ev.fields.get(&1) != Some(&activity.to_value())
            {
                return None;
            }
            Holds::read(&Value::Map(ev.fields.clone())).filter(|h| h.phase == grips::RELEASED)
        })
}

/// A landing's verdict for a load about to go down (#7353): clear, still out, refused for the Souls it names, or not to
/// be worked out though asked twice (#10427): its crew keeps holding it.
enum Judged {
    Clear,
    Pending,
    Failed,
    Refused(Vec<replica::edit::Unsafe>),
}

/// Where bodies stand, read from the controller before a move needs them (0.134 T1): a move one member of an activity
/// aims at another reaches across x and z from feet to feet, on one floor; on two floors it reaches nothing. A seated,
/// lying or riding body is where its seat is now ([`feet_of`]), as the served world's reach reads it, not at its slot
/// frame's zero, nor a rider where its seat started (#8972).
struct Feet(BTreeMap<Id, (Id, [i64; 2])>);

impl Feet {
    /// The feet of `bodies` at world time `now`.
    fn of(
        c: &Controller,
        tree: &Tree,
        entries: &Json,
        bodies: impl IntoIterator<Item = Id>,
        now: Micros,
    ) -> Feet {
        Feet(
            bodies
                .into_iter()
                .filter_map(|b| c.body(b).map(|m| (b, feet_of(tree, entries, &m.pose, now))))
                .collect(),
        )
    }
}

/// Whether `kind` is a carry: an activity whose kind has the slot a load rides in, for a thing (0.135 C4).
fn is_carry(rules: &Rules, kind: &str) -> bool {
    rules.kinds.get(kind).is_some_and(|k| {
        k.owner == "activity"
            && k.slots
                .get(&sim::activity::carry::SLOT)
                .is_some_and(|s| s.contains("thing"))
    })
}

/// #8784: where a carry of `kind` named at `place` is made. A carry lives on the open ground, never on a building's
/// floor: one named at a place that does not take it is made under the nearest node holding that place that does (for
/// a floor, the open ground), as if it had been named. Any other activity, and a place that takes it, as named.
fn carry_ground(tree: &Tree, rules: &Rules, kind: &Name, place: Id) -> Id {
    let takes = |n: &replica::tree::NodeRef<'_>| {
        rules
            .kinds
            .get(n.kind().as_str())
            .is_some_and(|k| k.children.contains(plain(kind.as_str())))
    };
    let Some(n) = tree.handle(place).and_then(|h| tree.node(h)) else {
        return place;
    };
    if !is_carry(rules, kind.as_str()) || takes(&n) {
        return place;
    }
    let mut at = n.parent();
    while let Some(p) = at {
        let Some(up) = tree.handle(p).and_then(|h| tree.node(h)) else {
            break;
        };
        if takes(&up) {
            return p;
        }
        at = up.parent();
    }
    place
}

/// #5434: the roles whose members are apart from their activity's crew, by full name (`<namespace>:<role>`, as
/// `activity_kinds` names a role): each role of an entry that states `crew: false`. Such a member takes a crew's load
/// from where it stands, on another level; it is never the crew's front, back or side and is not counted in its size
/// ([`Activities::members`]). No kind and no role is named here: the entries say which.
fn apart_roles(entries: &Json) -> BTreeSet<Name> {
    let mut out = BTreeSet::new();
    for (_, e) in entries.obj().unwrap_or(&[]) {
        let (Some(kind), Some(roles)) = (
            e.get("kind").and_then(Json::str),
            e.get("roles").and_then(Json::obj),
        ) else {
            continue;
        };
        let ns = kind.split_once(':').map_or("world", |(n, _)| n);
        for (role, v) in roles {
            if v.get("crew") == Some(&Json::Bool(false))
                && let Some(name) = Name::new(&format!("{ns}:{role}"))
            {
                out.insert(name);
            }
        }
    }
    out
}

/// #8784: the one node every one of `members` with a body stands on (where [`stands`] reads it: a seated or riding one
/// on the node its place is on); None when they stand on several, or none has a body.
fn one_node(c: &Controller, members: &[replica::activity::Member]) -> Option<Id> {
    let mut on = members
        .iter()
        .filter_map(|m| c.body(m.body))
        .map(|b| sim::index::place_of(b).0);
    let first = on.next()?;
    on.all(|n| n == first).then_some(first)
}

/// #8784: a lift by crew `activity`, its front on `ground`, with `members` the one node all its members stand on (None:
/// several). `carry-floors-apart` when they stand on several (a doorway between them); `carry-floor-moves` when
/// `ground` or a node holding it keeps a course (a deck that sails), whose frame a carry does not follow. The words say
/// what to do, under [`WORDS_MOST`] bytes.
fn one_floor(tree: &Tree, activity: Id, ground: Id, members: Option<Id>) -> R<()> {
    if members != Some(ground) {
        return Err(refusal(
            "carry-floors-apart",
            bounded(format!(
                "the members of {} stand on more than one floor; a crew lifts with all of them on one; next: walk each \
                 to its place on {}",
                show(activity),
                show(ground)
            )),
        ));
    }
    let mut up = Some(ground);
    while let Some(n) = up.and_then(|id| tree.node(tree.handle(id)?)) {
        let course = n.fields().get(&replica::schedule::F_COURSE);
        if course.is_some_and(|c| replica::schedule::course::Course::read(c).is_some()) {
            return Err(refusal(
                "carry-floor-moves",
                bounded(format!(
                    "{} moves with {}; a crew carries only on a floor that stays put; next: lift it where it is still",
                    show(ground),
                    show(n.id())
                )),
            ));
        }
        up = n.parent();
    }
    Ok(())
}

/// The most bytes a crew's words (a refusal's detail, a held walk's reason) take: an answer's detail stays short.
pub const WORDS_MOST: usize = 240;

/// `s` cut to [`WORDS_MOST`] bytes at a character's edge, `...` marking a cut.
fn bounded(s: String) -> String {
    if s.len() <= WORDS_MOST {
        return s;
    }
    let mut end = WORDS_MOST - 3;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &s[..end])
}

/// Where a body with pose `pose` stands at world time `now` (0.135 E21, [`sim::reach::body_now`]): a seated, lying or
/// riding one at its slot's point of the thing it is in now (a seat that runs about its thing, a lift's cabin, where
/// its run has it: #8972), carried from that thing's frame onto the node it is placed on; any other, or one whose
/// thing's entry or place is not found, where its pose has it.
fn feet_of(tree: &Tree, entries: &Json, pose: &replica::pose::Pose, now: Micros) -> (Id, [i64; 2]) {
    let thing = tree.handle(pose.frame.node).and_then(|h| tree.node(h));
    let within = thing
        .as_ref()
        .and_then(|n| crate::acts::entry_in(entries, tree, n));
    let on = |_: Id, p: Vec3| {
        let n = thing.as_ref()?;
        let place = n.place()?;
        let up = place
            .position
            .plus(place.orientation.rotate(p).ok()?)
            .ok()?;
        Some((n.parent()?, up))
    };
    let points = |thing, slot| crate::edit_places::point_of(tree, entries, thing, slot);
    let (floor, at) = sim::reach::body_now(tree, pose, within.as_deref(), (&points, now), on)
        .unwrap_or_else(|| {
            let node = match pose.support {
                replica::pose::Support::Surface { surface, .. } => surface,
                _ => pose.frame.node,
            };
            (node, pose.position)
        });
    (floor, [at.x, at.z])
}

impl Reach for Feet {
    fn distance(
        &self,
        body: Id,
        _: &Effector,
        _: Option<&Name>,
        target: Id,
        _: &Name,
    ) -> Option<i64> {
        let ((f, a), (g, b)) = (self.0.get(&body)?, self.0.get(&target)?);
        let (dx, dz) = (i128::from(a[0] - b[0]), i128::from(a[1] - b[1]));
        (f == g).then(|| i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX))
    }
}

/// A point `[x, y, z]` µm, parameter `k`.
fn param_point(p: &BTreeMap<u64, Value>, k: u64, what: &'static str) -> R<Option<Vec3>> {
    let Some(v) = p.get(&k) else {
        return Ok(None);
    };
    let int = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    };
    match v {
        Value::Array(a) => match a.iter().map(int).collect::<Option<Vec<_>>>().as_deref() {
            Some([x, y, z]) => Ok(Some(Vec3::new(*x, *y, *z))),
            _ => Err(refusal(what, format!("parameter {k}: [x, y, z] µm"))),
        },
        _ => Err(refusal(what, format!("parameter {k}: [x, y, z] µm"))),
    }
}

fn param_id(p: &BTreeMap<u64, Value>, k: u64, what: &'static str) -> R<Id> {
    p.get(&k)
        .and_then(|v| read_id(v).ok())
        .ok_or_else(|| refusal(what, format!("parameter {k}: an id")))
}

fn param_name(p: &BTreeMap<u64, Value>, k: u64, what: &'static str) -> R<Name> {
    match p.get(&k) {
        Some(Value::Text(n)) => Ok(n.clone()),
        _ => Err(refusal(what, format!("parameter {k}: a name"))),
    }
}

/// A pinned activity kind uses a bounded plain name and binary SHA-256 multihash (C30); short names stay names.
fn param_kind(p: &BTreeMap<u64, Value>, k: u64, what: &'static str) -> R<Name> {
    match p.get(&k) {
        Some(Value::Array(pair)) => match pair.as_slice() {
            [Value::Text(plain), Value::Bytes(hash)]
                if !plain.as_str().is_empty()
                    && plain.as_str().len()
                        <= replica::intent_decode::LIMITS.text_bytes as usize
                    && !plain.as_str().contains('@')
                    && hash.len() == 34
                    && hash[..2] == [0x12, 0x20] =>
            {
                Name::new(&format!(
                    "{}@{}",
                    plain.as_str(),
                    replica::encode::to_hex(hash)
                ))
                .ok_or_else(|| refusal(what, "a pinned kind"))
            }
            _ => Err(refusal(what, "a plain name and binary SHA-256 multihash")),
        },
        _ => param_name(p, k, what),
    }
}

/// How far a crew's carriers' middle may be from where its refused set-in started for its carry to start again there.
const BACK_SLACK: i64 = 300_000;
/// How far out from a seated part, along the side it is laid on, its middle rests, µm.
const LAY_OUT: i64 = 2_200_000;
/// How often a retiring holder's set-down is checked again when its walkers' maps went stale (a body beside it moving,
/// or its own body leaving): about one a tick, so some 5 s; then its hold stays kept.
const RETRIES: u8 = 100;
/// How long a seating at the end of a raise's or a set-in's track is tried again while the walkers' maps go stale, µs
/// of world time (FOR-FABLE 15): about 30 s. A test world may shorten it (`WORLDD_SEAT_WAIT_S`, whole seconds).
const SEAT_WAIT: Micros = 30_000_000;

/// How far apart the points of a carrier's way beside its part are checked against the ground it stands on, µm (#5067).
const WALK_STEP: i64 = 25_000;

/// Assembly paths are on the supporting surface. Controller waypoints are body roots,
/// including each intermediate point of a turn or raise.
fn root_at(c: &Controller, body: Id, mut at: Vec3) -> R<Vec3> {
    let hover = c.build(body).map_or(0, |b| b.hover_mm);
    at.y = hover
        .checked_mul(1000)
        .and_then(|h| at.y.checked_add(h))
        .ok_or_else(|| refusal("carry-pose", show(body)))?;
    Ok(at)
}

/// The world's carry of a carrier beside its crew's part on a set-in track or its way back (#5067,
/// [`crate::assembly::Walk`]): along the straight line to where it stands at the track's end on `ground`, at the
/// walk's pace, as the world carries a body out of a seat (`sim::slots::climb_track`); it waits for nobody.
fn walk_track(c: &Controller, ground: Id, w: &crate::assembly::Walk) -> R<sim::controller::Track> {
    Ok(sim::controller::Track {
        link: None,
        line: vec![root_at(c, w.body, w.to)?],
        speed: w.speed,
        to: ground,
        arrive: None,
        hold: false,
    })
}

/// A track can be interrupted on any tick. Its root stays at the same
/// height, so require the entire chord on the current class surface.
fn level_pass(
    c: &Controller,
    town: &sim::walk::town::Town,
    ground: Id,
    w: &crate::assembly::Walk,
) -> bool {
    let Some(body) = c.body(w.body) else {
        return false;
    };
    let Some(build) = c.build(w.body) else {
        return false;
    };
    let Some(on) = town.surfaces_for(build.size).and_then(|m| m.get(&ground)) else {
        return false;
    };
    let pose = body.pose;
    let Ok(here) = on.place_built(w.body, pose.frame, pose.position, pose.orientation, build)
    else {
        return false;
    };
    here.pose == pose
        && root_at(c, w.body, w.to).is_ok_and(|to| on.check_level_chord(&here, to).is_ok())
}

/// Both legs of a wider return are guarded before the controller steps.
/// Remember even a walk that cannot start on the current ground. Replace
/// an outgoing track immediately so it cannot continue during the pause.
pub(crate) fn start_wide_return(
    asm: &mut crate::assembly::Assembly,
    c: &mut Controller,
    town: &sim::walk::town::Town,
    activity: Id,
    ground: Id,
    w: crate::assembly::Walk,
    now: Micros,
) -> bool {
    if !asm.wide_return(activity, &w) {
        return false;
    }
    if (!c.carried(w.body) && !level_pass(c, town, ground, &w))
        || walk_track(c, ground, &w)
            .and_then(|t| fit_return::walk(Some(asm), c, activity, w.body, t))
            .is_err()
    {
        asm.pause_return(activity, now, vec![w]);
    }
    true
}

/// The rise, slide and release are separate ticks. A body may have entered
/// either carrier's way since admission. Check the remaining straight paths
/// from the controller, including the tick each track is installed.
pub(crate) fn guard_wide_passes(
    asm: &mut crate::assembly::Assembly,
    c: &mut Controller,
    tree: &Tree,
    town: &sim::walk::town::Town,
    back: bool,
    now: Micros,
) {
    for (activity, ground, pair) in asm.wide_passes(back) {
        let mut blocked = None;
        for w in &pair {
            // Retirement removes the body and its grip. Do not keep the
            // remaining worker on a paused return waiting for it to reappear.
            if back && c.body(w.body).is_none() {
                continue;
            }
            let size = body_class(c, w.body);
            let level = level_pass(c, town, ground, w);
            let from = c
                .body(w.body)
                .filter(|m| sim::index::place_of(m).0 == ground)
                .and_then(feet);
            let in_way = from.and_then(|from| {
                c.bodies().find(|other| {
                    !pair.iter().any(|p| p.body == other.id)
                        && sim::index::place_of(other).0 == ground
                        && !crate::assembly::pass_clear(
                            from,
                            w.to,
                            other.pose.position,
                            size.apart_mm(body_class(c, other.id)),
                        )
                })
            });
            if level && from.is_some() && in_way.is_none() {
                continue;
            }
            blocked = Some((*w, level, from, in_way.map(|o| o.id)));
        }
        if blocked.is_none() && back {
            let mut pending = asm.resume_return(activity);
            pending.retain(|w| c.body(w.body).is_some());
            if pending.is_empty() {
                continue;
            }
            // A replacement order owns its track. Wait until there is room
            // for the pair. Never resume one worker without the other.
            let explicit = asm.explicit_return(activity).is_some();
            if (!explicit || c.check_activity_track_capacity(pending.len()).is_ok())
                && pending
                    .iter()
                    .all(|w| !c.carried(w.body) && walk_track(c, ground, w).is_ok())
            {
                for w in pending {
                    if let Ok(track) = walk_track(c, ground, &w) {
                        let _ = if explicit {
                            fit_return::walk(Some(asm), c, activity, w.body, track)
                        } else {
                            c.carry(w.body, track)
                        };
                    }
                }
            } else {
                asm.pause_return(activity, now, pending);
            }
            continue;
        }
        let Some((walk, level, from, in_way)) = blocked else {
            continue;
        };
        let mut stopped = Vec::new();
        for w in pair {
            let size = body_class(c, w.body);
            if let Ok(track) = walk_track(c, ground, &w)
                && let Some(on) = town.surfaces_for(size).and_then(|m| m.get(&ground))
            {
                match c.cancel_owned_track(w.body, &track, on) {
                    Ok(true) => stopped.push(w),
                    Ok(false) => (),
                    Err(r) => {
                        eprintln!("worldd: could not stop {} on its ground: {r}", show(w.body))
                    }
                }
            }
        }
        if back {
            asm.pause_return(activity, now, stopped);
            asm.paused_for(activity, in_way);
        } else {
            // #8717: what stops the pass is stated as the put states it: what is at rest, else the body in the way.
            let room = body_class(c, walk.body).radius_mm() + sim::ground::CUT_ROOM;
            let met = from.filter(|_| !level).and_then(|from| {
                let meets = |fx: &sim::activity::carry::Fixed| {
                    !crate::assembly::walk_clear(fx, from, walk.to, room)
                };
                crate::assembly::met_at_rest(tree, ground, &meets)
            });
            let body = in_way.map(|id| {
                let shown = shown_as(tree, Some(&asm.closed), id);
                (id, (shown != id).then_some(shown))
            });
            // Of a walker who is no longer on that ground nothing is stated.
            let fixed = !level && from.is_some();
            let why = crate::assembly::pass_stated(walk.body, fixed, met, from.is_some(), body);
            asm.refuse_set_in(activity, why);
        }
    }
}

/// Whether a body of `radius` (mm) walks straight from `a` to `b` through none of `fx`'s boxes: a square of its radius
/// about its feet at every [`WALK_STEP`], both ends included (a carrier beside a fed part).
fn walks_beside(fx: &sim::activity::carry::Fixed, a: Vec3, b: Vec3, radius: i64) -> bool {
    let r = radius * 1000;
    let n = (apart(a, b) / WALK_STEP).max(1);
    (0..=n).all(|k| {
        let at = |u: i64, v: i64| u + (i128::from(v - u) * i128::from(k) / i128::from(n)) as i64;
        let (x, z) = (at(a.x, b.x), at(a.z, b.z));
        let q = [
            [x - r, z - r],
            [x + r, z - r],
            [x + r, z + r],
            [x - r, z + r],
        ];
        fx.hit(&q).is_none()
    })
}

/// #9201: carry `crew`'s begun lift is held at `at`, by body `by` when that is known: one wait while it is held tick
/// after tick.
fn lift_held(holds: &mut LiftHolds, crew: Id, by: Option<Id>, at: Micros) {
    let h = holds.entry(crew).or_insert((at, at, by));
    if at - h.1 > LIFT_HELD_GAP {
        h.0 = at;
    }
    (h.1, h.2) = (at, by);
}

/// Each crew whose begun lift is held: since when, when it last was, and by which body.
type LiftHolds = BTreeMap<Id, (Micros, Micros, Option<Id>)>;

const LIFT_RETURN: &str = "souls:lift-held";

/// #11174: why any other lift somebody held up was ended: one that also drew its load in to its carriers has no straight
/// way back, and an ordinary crew asked. Its load comes down as any they hold: below, else beside.
const LIFT_ENDED: &str = "souls:lift-ended";

/// #11174: for how long somebody holds an ordinary crew's lift up before a set-down asked of it ends it, µs.
const LIFT_GIVEN_UP: Micros = 5_000_000;

/// A lift held again within this much world time is the same wait, µs.
const LIFT_HELD_GAP: Micros = 500_000;

/// The radius of `body`'s size class, mm, as the controller has its build (#7584): what a seating's check, a step aside
/// and a walk beside a part judge it by, as the walkers' map cuts round its class; standard for one with no build.
fn class_radius(c: &Controller, body: Id) -> i64 {
    body_class(c, body).radius_mm()
}

/// How much farther than most `body` reaches on the plan (#6521), µm: as it is wider.
fn reach_more(c: &Controller, body: Id) -> i64 {
    body_class(c, body).reach_more_mm() * 1000
}

/// The room `body` takes where it stands: its class's radius, and to its own head (#8145).
fn body_room(c: &Controller, body: Id) -> sim::ground::scene::Room {
    c.build(body).map_or(sim::ground::HUMAN_RADIUS.into(), |b| {
        sim::ground::scene::Room::of(&b)
    })
}

/// Each carrier's body where it stands, as its load is judged against it (#8486).
fn holders_stand<'a>(
    c: &Controller,
    crew: impl Iterator<Item = &'a (Id, Vec3)>,
) -> Vec<sim::activity::carry::clear::Stands> {
    crew.map(|(body, feet)| {
        let build = c
            .build(*body)
            .unwrap_or(replica::kinds::sizes::Build::STANDARD);
        sim::activity::carry::clear::Stands {
            body: *body,
            feet: *feet,
            radius: build.size.radius_mm() * 1000,
            height: build.height_mm * 1000,
        }
    })
    .collect()
}

/// Whether `load`, its carry's node going straight between two poses, goes through the body of `carrier`, who stands still
/// (#9142). A part that is tilted on its way is not judged here, as its carriers' walks do not judge it.
fn goes_into(
    c: &Controller,
    load: &Load,
    carrier: &crate::assembly::Carrier,
    way: [(Vec3, replica::pose::Quat); 2],
) -> bool {
    let up = |q: replica::pose::Quat| q.rotate(Vec3::new(0, 1_000_000, 0));
    let level = match (up(way[0].1), up(way[1].1)) {
        (Ok(a), Ok(b)) => apart(a, b).max((a.y - b.y).abs()) <= 20_000,
        _ => false,
    };
    let stands = holders_stand(c, std::iter::once(&(carrier.body, carrier.feet)));
    level
        && stands
            .iter()
            .any(|s| sim::activity::carry::clear::goes_through(load, way, s).unwrap_or(false))
}

/// `part.through-holder` (#8486): `thing` would go `met.1` µm into the body of `met.0` on its way into its carriers'
/// hands, and cannot be held clear of them from where they stand. `ends`: its front and back; `places`: where its back
/// and its front stand clear of it (mm).
fn through_holder(
    thing: Id,
    met: (Id, i64),
    ends: [(Id, Vec3); 2],
    [b, f]: [[i64; 2]; 2],
) -> Refusal {
    let who = match met.0 {
        id if id == ends[0].0 => "its front".to_owned(),
        id if id == ends[1].0 => "its back".to_owned(),
        id => format!("its side carrier {}", show(id)),
    };
    refusal(
        "part.through-holder",
        format!(
            "{} would go {} mm into the body of {who} on its way into its carriers' hands; next: stand beyond its ends, \
             the back at x={} z={} mm and the front at x={} z={} mm, then ask again",
            show(thing),
            met.1 / 1000,
            b[0],
            b[1],
            f[0],
            f[1]
        ),
    )
}

fn body_class(c: &Controller, body: Id) -> replica::kinds::sizes::Size {
    c.build(body)
        .map_or(replica::kinds::sizes::Size::Standard, |b| b.size)
}

/// Whether every step of the straight way from `a` to `b` on `ground` (µm), [`WALK_STEP`] apart, is ground a body of
/// `body`'s own size stands on, as the walkers' `town` has it now (#5067: where the world may carry a carrier beside
/// its crew's part).
fn way_is_ground(
    c: &Controller,
    town: &sim::walk::town::Town,
    ground: Id,
    body: Id,
    a: Vec3,
    b: Vec3,
) -> bool {
    let floor = c
        .build(body)
        .and_then(|build| town.surfaces_for(build.size))
        .and_then(|floors| floors.get(&ground));
    let Some(floor) = floor else {
        return false;
    };
    let n = (apart(a, b) / WALK_STEP).max(1);
    let holds = |k: i64| {
        let at = |u: i64, v: i64| u + (i128::from(v - u) * i128::from(k) / i128::from(n)) as i64;
        floor.holds([at(a.x, b.x), at(a.z, b.z)])
    };
    // Nor is one under something too low for its head (#8145): its steps there would be refused.
    c.body(body).is_some_and(|m| floor.head_clear(m, a, b)) && coarse_to_fine(n).all(holds)
}

/// Every step from 0 to `n` (1 or more) once, its ends first and then ever finer between them (#9186): a way that is
/// stopped is mostly found so in a few.
pub(crate) fn coarse_to_fine(n: i64) -> impl Iterator<Item = i64> {
    let strides = (0..=n.ilog2()).rev().map(|j| 1_i64 << j);
    [n, 0]
        .into_iter()
        .chain(strides.flat_map(move |s| (s..n).step_by(2 * s as usize)))
}

/// The holds said for a part being fed in or on its way back (FOR-FABLE 6): of `full`, its holds at the put, each of a
/// member of the crew still (`members`) who has not let go where the part is now (`let_go`), and is said now or
/// `reaches` its hold from where it stands (one coming back to its hold takes it only within reach).
fn fed_said(
    full: &Holds,
    said: &Holds,
    let_go: &[Id],
    members: &[Id],
    reaches: &dyn Fn(Id) -> bool,
) -> Vec<grips::Hold> {
    full.holds
        .iter()
        .filter(|h| members.contains(&h.body) && !let_go.contains(&h.body))
        .filter(|h| said.holds.iter().any(|s| s.body == h.body) || reaches(h.body))
        .cloned()
        .collect()
}

/// Installed material on `ground` as a part going into or out of a place meets it (#8511), and which part each box
/// is: the ground's own boxes first (every thing with boxes of its own: a frame's posts, a sheet, a wall), named
/// none, then each seated part that has none, by its kind's bounds ([`seated`]), but `but`, the part that moves.
/// The one reading a carry's steps take ([`fixed_seated`]), so a standing frame is its posts, never the slab of
/// its bounds.
fn installed(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
    but: Id,
) -> Option<(Fixed, Vec<Option<Id>>)> {
    let fixed = Fixed::of(tree, ground).ok()?;
    let seated = seated(tree, loads, ground, fixed.level()).ok()?;
    let mut parts = vec![None; fixed.quads.len()];
    let (mut quads, mut heights) = (Vec::new(), Vec::new());
    for (k, (id, _, _)) in seated.parts.iter().enumerate() {
        if *id == but {
            continue;
        }
        quads.push(seated.fixed.quads[k]);
        heights.push(seated.fixed.heights[k]);
        parts.push(Some(*id));
    }
    Some((fixed.with(&quads, &heights), parts))
}

/// The thing on `ground` a box of its fixed geometry belongs to (#8511, to name it): of the things under the ground
/// that are not carried and whose kind states its bounds, the smallest whose bounds hold the box's middle (`at`, on
/// the plan, and `y`, its height in the ground's frame). None where no such thing holds it (a wall, the scene).
fn owner_of(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
    at: [i64; 2],
    y: i64,
) -> Option<Id> {
    /// How far outside a thing's bounds a box of its own may reach, µm (a rounded corner, a joint).
    const SLACK: i64 = 50_000;
    let gh = tree.handle(ground)?;
    let mut best: Option<(i128, Id)> = None;
    let mut stack = vec![gh];
    while let Some(h) = stack.pop() {
        for &c in tree.children(h)?.iter() {
            if sim::ground::scene::carried(tree, c) {
                continue;
            }
            stack.push(c);
            let n = tree.node(c)?;
            let Some(l) = loads.for_kind(n.kind().as_str()) else {
                continue;
            };
            let Ok(x) = sim::ground::scene::xform_to(tree, c, gh) else {
                continue;
            };
            let (m, half) = (l.middle, l.half);
            let corner = |sx: i64, sz: i64| {
                x.point(Vec3::new(
                    m.x + sx * (half.x + SLACK),
                    m.y,
                    m.z + sz * (half.z + SLACK),
                ))
                .ok()
            };
            let (Some(a), Some(b), Some(d)) = (corner(-1, -1), corner(1, -1), corner(-1, 1)) else {
                continue;
            };
            // The box's middle along each of the bounds' two sides, as a fraction of that side.
            let along = |to: Vec3| {
                let (ux, uz) = (i128::from(to.x - a.x), i128::from(to.z - a.z));
                let (px, pz) = (i128::from(at[0] - a.x), i128::from(at[1] - a.z));
                let (dot, len) = (px * ux + pz * uz, ux * ux + uz * uz);
                (0..=len).contains(&dot).then_some(len)
            };
            let (Some(w), Some(d)) = (along(b), along(d)) else {
                continue;
            };
            if (y - a.y).abs() > half.y + SLACK {
                continue;
            }
            let size = w.isqrt() * d.isqrt();
            if best.is_none_or(|(s, _)| size < s) {
                best = Some((size, n.id()));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Installed material read for a part's way ([`installed`]) from the height its crew stands at, and what is needed to
/// name a box of it: which seated part each box is where that is known, and the ground and floor it was read on.
struct Material<'a> {
    tree: &'a Tree,
    loads: &'a BTreeMap<String, Load>,
    ground: Id,
    floor: i64,
    parts: &'a [Option<Id>],
}

/// How high the underside of `load` is with its crew's node at `at` and at `place`, mm over `floor`: where it met
/// something, and where it is seated. A part met at the height it is seated at would be one it rests on.
fn undersides(
    load: &Load,
    floor: i64,
    at: (Vec3, replica::pose::Quat),
    place: (Vec3, replica::pose::Quat),
) -> String {
    let under = |p| {
        sim::activity::carry::outline_at(load, p, floor)
            .map(|(_, band)| band[0] / 1000)
            .unwrap_or(0)
    };
    format!(
        "its underside {} mm up, {} mm where it is seated",
        under(at),
        under(place)
    )
}

/// What a part met on its way is called: the part box `k` of `fixed` is, a seated one by [`installed`]'s list, a
/// thing with boxes of its own by its bounds ([`owner_of`]); else where the box is.
fn met_words(fixed: &Fixed, m: &Material, k: usize) -> String {
    let owner = m.parts.get(k).copied().flatten().or_else(|| {
        let (q, h) = (fixed.quads.get(k)?, fixed.heights.get(k)?);
        let at = q
            .iter()
            .fold([0, 0], |a, p| [a[0] + p[0] / 4, a[1] + p[1] / 4]);
        owner_of(m.tree, m.loads, m.ground, at, m.floor + (h[0] + h[1]) / 2)
    });
    match owner {
        Some(other) => show(other),
        None => format!(
            "the box at ({}, {}) mm",
            fixed.quads.get(k).map_or(0, |q| q[0][0] / 1000),
            fixed.quads.get(k).map_or(0, |q| q[0][1] / 1000)
        ),
    }
}

impl Engine {
    /// The systems for a zone under `header`, checked by `rules`, with activities of `kinds`, minting ids of `scope`.
    pub fn new(header: Header, rules: Rules, kinds: Vec<ActivityKind>, scope: Scope) -> Engine {
        Engine {
            controller_tick: None,
            newest_due: None,
            at_own: BTreeMap::new(),
            lockstep: false,
            counted_late: None,
            activities: Activities::new(header.clone(), rules.clone(), 0, kinds.clone()),
            kinds,
            header,
            rules,
            carries: BTreeMap::new(),
            due: DueList::new(),
            moves: Moves::new(),
            mint: Minter::new(scope),
            out: Vec::new(),
            forms_out: Vec::new(),
            waits: Vec::new(),
            edited: false,
            steered: BTreeSet::new(),
            lines: crate::lines::Lines::default(),
            road: Default::default(),

            asm: None,
            raise_specs: BTreeMap::new(),
            raising: BTreeMap::new(),
            kept_named: BTreeMap::new(),
            missing: BTreeMap::new(),
            back: BTreeMap::new(),
            held_on: BTreeMap::new(),
            withdraw_kept: BTreeMap::new(),
            taking: BTreeMap::new(),
            laying: BTreeSet::new(),
            take_lifting: BTreeSet::new(),
            ways_out: BTreeMap::new(),
            fed_outs: std::collections::BTreeSet::new(),
            feeds_kept: BTreeMap::new(),
            told_walks: BTreeMap::new(),
            let_pass: BTreeMap::new(),
            take_round: BTreeMap::new(),
            lay_tries: BTreeMap::new(),
            lay_ways: BTreeMap::new(),
            joining: None,
            library: crate::moves::library().unwrap_or_else(|r| {
                eprintln!("worldd: no moves for activities: {r}");
                Vec::new()
            }),
            line: Timeline::start(
                Mapping::new(0, 0, 1, 1).expect("rate one"),
                TickRate::new(0, 0, 20).expect("20 a second"),
                Tempo::per_minute(0, 0, 120).expect("120 a minute"),
            )
            .expect("a line from zero"),
            loads: BTreeMap::new(),
            held_boxes: BTreeSet::new(),
            closed: BTreeSet::new(),
            aside_told: BTreeMap::new(),
            held_by: BTreeMap::new(),
            held_over: BTreeSet::new(),
            unread: BTreeMap::new(),
            held_filled: Default::default(),
            grips: BTreeMap::new(),
            hand_overs: BTreeMap::new(),
            set_sides: BTreeMap::new(),
            set_held: BTreeMap::new(),
            walk_back: Vec::new(),
            fed_holds: BTreeMap::new(),
            fed_takes: BTreeMap::new(),
            riding: Vec::new(),
            owed: BTreeSet::new(),
            settling: None,
            kept_last: None,
            left: BTreeMap::new(),
            note: None,
            trials: BTreeMap::new(),
            replayed: None,
            left_now: Vec::new(),
            build: String::new(),
            work: Arc::default(),
            slow: BTreeMap::new(),
            barred: None,
            in_air: lowering::LeftInAir::default(),
            elsewhere: BTreeMap::new(),
            looked_elsewhere: [None; 2],
            turn_origins: tilt::Turns::new(),
            turn_notices: tilt::Notices::new(),
            retried: BTreeMap::new(),
            seat_since: BTreeMap::new(),
            seat_wait: std::env::var("WORLDD_SEAT_WAIT_S")
                .ok()
                .and_then(|s| s.parse::<i64>().ok())
                .map_or(SEAT_WAIT, |s| s.clamp(0, 30).saturating_mul(1_000_000)),
            fixed: BTreeMap::new(),
            asked: Vec::new(),
            waiting: BTreeMap::new(),
            found: BTreeMap::new(),
            resting: Resting::default(),
            laid: Arc::default(),
            entries: Arc::new(Json::Null),
            seat_entries: Arc::new(std::sync::RwLock::new(Arc::new(Json::Null))),
            led: BTreeMap::new(),
            broke: BTreeMap::new(),
            broke_said: BTreeMap::new(),
            set_down_why: BTreeMap::new(),
            stances: BTreeSet::new(),
            approaching: BTreeMap::new(),
            finishing_holds: BTreeMap::new(),
            stance_face: BTreeMap::new(),
            stands_tried: BTreeMap::new(),
            held: BTreeMap::new(),
            departures: steps::Departures::default(),
            asides: BTreeMap::new(),
            far_turns: Default::default(),
            lies: BTreeMap::new(),
            own_way: Default::default(),
            // A debug build's switch, so that a test can hold a crew where it finds no place aside.
            no_asides: cfg!(debug_assertions) && std::env::var_os("WORLDD_TEST_NO_ASIDE").is_some(),
            // The same, so that a test sees what those who build do by themselves, however long it takes them.
            no_minute: cfg!(debug_assertions)
                && std::env::var_os("WORLDD_TEST_NO_MINUTE").is_some(),
            test_no_ground: (std::env::var("WORLDD_TEST_NO_GROUND").ok())
                .filter(|_| cfg!(debug_assertions)),
            test_apart: cfg!(debug_assertions) && std::env::var_os("WORLDD_TEST_APART").is_some(),
            #[cfg(debug_assertions)]
            stops: steps::Stops::asked(),
            asides_up: (std::env::var("WORLDD_TEST_ASIDES_UP").ok())
                .filter(|_| cfg!(debug_assertions))
                .and_then(|n| n.parse().ok())
                .unwrap_or(0),
            leave_waits: BTreeMap::new(),
            routes: BTreeMap::new(),
            routes_asked: Vec::new(),
            ways_judged: BTreeMap::new(),
            route_number: 0,
            // A debug build's switch, so that a test can drive a walk its crew would not be sent on.
            no_routes: cfg!(debug_assertions)
                && std::env::var_os("WORLDD_TEST_NO_ROUTES").is_some(),
            step_clears: BTreeMap::new(),
            unfinished: BTreeSet::new(),
            quiets: BTreeMap::new(),
            forcing: BTreeMap::new(),
            carried_off: Vec::new(),
            overtaken: BTreeMap::new(),
            put_needs: BTreeMap::new(),
            led_stalls: BTreeMap::new(),
            led_near: BTreeMap::new(),
            lift_holds: BTreeMap::new(),
            build_waits: BTreeMap::new(),
            counted: BTreeMap::new(),
            room_checks: BTreeMap::new(),
            stations_off: BTreeMap::new(),
            asked_aside: steps::AskedAside::default(),
            grounds: steps::Grounds::default(),
            takes_left: BTreeMap::new(),
            choices: steps::Choices::default(),
            hand_ups: BTreeMap::new(),
            hand_up_plans: Default::default(),
            failed: Default::default(),
            fetches: Default::default(),
            passages: Default::default(),
            beside: BTreeMap::new(),
            bracing: BTreeMap::new(),
            turns: BTreeMap::new(),
            joined_clearances: BTreeMap::new(),
            kept_leaves: BTreeSet::new(),
            leave_said: BTreeMap::new(),
            return_said: BTreeMap::new(),
            waiting_said: BTreeMap::new(),
            load_said: BTreeMap::new(),
            kept: BTreeMap::new(),
            offset_contacts: BTreeMap::new(),
            lift_contacts: BTreeMap::new(),
            joint_held: BTreeMap::new(),
            crossing: BTreeMap::new(),
            through: false,
            joint_asked: BTreeSet::new(),
            passes: BTreeMap::new(),
            rerun: Vec::new(),
            landed: BTreeSet::new(),
            answering: BTreeMap::new(),
            answered: Vec::new(),
            interrupted_landings: Vec::new(),
            walk_ends: Vec::new(),
            let_go: BTreeSet::new(),
            carry_commits: BTreeMap::new(),
            carry_landings: BTreeMap::new(),
            landings_unmapped: BTreeSet::new(),
            carry_ready: Vec::new(),
            landing_waits: BTreeMap::new(),
            probes: BTreeMap::new(),
            no_ground: BTreeSet::new(),
            unworked: BTreeSet::new(),
            between: BTreeMap::new(),
            ground_read: false,
            judges: false,
            unjudged: BTreeMap::new(),
            kept_judged: BTreeSet::new(),
            refused: BTreeSet::new(),
            kept_more: BTreeMap::new(),
            goals: BTreeMap::new(),
            marked: BTreeMap::new(),
            outs: BTreeMap::new(),
            ready: BTreeSet::new(),
            set_down: BTreeSet::new(),
            unmarked: None,
            told: None,
        }
    }

    /// Runs act `a` at `now` on a copy of `live`, the bodies' controller `c`, the walkers' `town` (its ground for each
    /// size of body, for the ways carriers walk beside a part on its set-in track, #5067). Its entries wait in
    /// [`Engine::out`]. #5665: a crew's own lift, take, put or set-down ends what its node says of a load the world
    /// set down ([`Engine::unmark`]); a refused one leaves it as it was.
    pub fn act(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        a: &Act,
        now: Micros,
    ) -> R<()> {
        self.act_told(live, c, slots, town, a, now)
            .map_err(Told::words_only)
    }

    /// [`Engine::act`] for the one who answers the act's Soul (#8833): a refusal that names a place to stand carries
    /// it as a value beside its words.
    pub fn act_told(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        a: &Act,
        now: Micros,
    ) -> Result<(), Told> {
        self.act_at(live, c, slots, town, (a, false), now)
    }

    /// Only the joined build may opt in to a nearby set-down after a fixed
    /// obstruction ends its walk. A caller's own act always keeps its target.
    fn act_at(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        (a, near): (&Act, bool),
        now: Micros,
    ) -> Result<(), Told> {
        // A leave reads the memberships and the whole pending-leave field. Earlier acts may
        // already have changed both this tick, including rows awaiting their answer context.
        // Any other act reads the hands as this tick has left them so far (#9223), or as they stood where that cannot be read.
        let current = if a.verb == Verb::Leave && !self.out.is_empty() {
            Some(self.member_tree(live)?)
        } else {
            self.as_written(live)
        };
        self.told = None;
        let r = self.act_on(
            current.as_ref().unwrap_or(live),
            c,
            slots,
            town,
            (a, near),
            now,
        );
        // #8833: the place to stand this act's own refusal named, if it named one: made as it was refused, and gone
        // with this call.
        let place = self.told.take();
        let r = r.map_err(|refusal| Told {
            refusal,
            place,
            next: None,
            said: None,
        });
        if let Some((crew, from, to)) = self.unmarked.take()
            && r.is_err()
        {
            if self.activities.stream.len() >= to {
                self.activities.stream.drain(from..to);
            }
            self.set_down.insert(crew);
        }
        r
    }

    /// #5665: before crew step `a` runs on `tree`, the crew's set-down mark is cleared when the step handles its load
    /// (a lift, a set-down, a take, an unseat or a put), its entries' place in the stream kept in case it is refused.
    fn unmark(&mut self, tree: &mut Tree, a: &Act, now: Micros) {
        let Some(crew) = a.target.filter(|t| {
            matches!(
                a.verb,
                Verb::Lift | Verb::SetDown | Verb::Take | Verb::Unseat | Verb::Put
            ) && self.set_down.contains(t)
        }) else {
            return;
        };
        let from = self.activities.stream.len();
        let sets = vec![(sim::activity::carry::F_SET_DOWN, Value::Array(Vec::new()))];
        match self.set_goal(tree, now, crew, sets) {
            Ok(()) => {
                self.set_down.remove(&crew);
                self.unmarked = Some((crew, from, self.activities.stream.len()));
            }
            Err(r) => eprintln!(
                "worldd: the set-down of {} was not cleared: {r}",
                show(crew)
            ),
        }
    }

    /// #8920: what crew `activity` holds, for its member `body`: the load in its slot, the load its holds are on, and
    /// the node it is under (a part it holds where it stands). `None` when `body` is no member of it. A member is
    /// never asked the hiding rule about these ([`Act::named`]): laying down what it holds stays free.
    pub fn held_by_crew_of(&self, tree: &Tree, activity: Id, body: Id) -> Option<Vec<Id>> {
        let members = self.activities.everyone(activity)?;
        if !members.iter().any(|m| m.body == body) {
            return None;
        }
        let under = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        Some(
            crate::assembly::in_slot(tree, activity, sim::activity::carry::SLOT)
                .into_iter()
                .chain(holds_on(tree, activity).map(|h| h.load))
                .chain(under)
                .collect(),
        )
    }

    /// #8926: where the world puts down `thing`, which nobody holds (what a Soul left on a seat that carried it on):
    /// the ordinary choice of a set-down's `here` round point `local` of floor or ground `on`
    /// ([`sim::setdown::plan_left`]), on a surface and clear of every other thing and of `bodies`, read on the walkers'
    /// own ground. Lookups only: nothing is written here.
    pub fn put_left(
        &mut self,
        tree: &Tree,
        town: &mut sim::walk::town::Town,
        thing: Id,
        (on, local): (Id, Vec3),
        bodies: &[(Vec3, replica::kinds::sizes::Size)],
    ) -> R<sim::setdown::SetDown> {
        let none = |_: &Name| None;
        let (rules, header, mint) = (&self.rules, &self.header, &mut self.mint);
        town.with_ground(|_, ground| {
            let mut w = sim::setdown::World {
                tree,
                rules,
                ground,
                sized: None,
                outlines: &none,
                unseen: &|_| false,
                header,
                mint,
            };
            sim::setdown::plan_left(&mut w, thing, on, local, bodies)
        })
    }

    /// #8920: whether `id` is an activity or an offer the engine knows though it has no node in the world: an open
    /// offer without a node of its own, or one ended with its withdrawn kind or for another (#12146). A join, a start or
    /// an accept of one is answered by the engine's own rules (`kind-withdrawn`), never as a thing that is not there.
    pub fn knows_activity(&self, id: Id) -> bool {
        self.activities.knows(id)
    }

    /// #8969: whether the asker of `a` has a part in what it is aimed at: a member of that activity, the maker of that
    /// offer or one it asks, or (a leave) a worker under that request. Such a Soul is never asked the hiding rule to
    /// let go of it. An act aimed at nothing has its own answer.
    pub fn has_part_in(&self, tree: &Tree, a: &Act) -> bool {
        let Some(target) = a.target else {
            return true;
        };
        self.activities.has_part(target, a.body)
            || (a.verb == Verb::Leave
                && (self.activities.holder(a.body) == Some(target)
                    || self.leave_child(tree, a).is_some()))
    }

    /// The Souls who are in `activity` now.
    pub fn souls_in(&self, activity: Id) -> Vec<Id> {
        let members = self.activities.everyone(activity);
        members.map_or(Vec::new(), |all| all.iter().map(|m| m.soul).collect())
    }

    /// Only an actual join of this activity grants leave through its access mark.
    /// Proposing it, receiving an offer or holding another crew's load cannot do so.
    pub(crate) fn leave_join(&self, a: &Act) -> Option<(Id, Id)> {
        if a.verb != Verb::Leave {
            return None;
        }
        self.activities
            .everyone(a.target?)?
            .iter()
            .find(|m| m.soul == a.soul && m.body == a.body)
            .map(|m| (m.intent, m.link))
    }

    /// #8969: the place an open offer with no node of its own was made at ([`Engine::knows_activity`]): the hiding
    /// rule is asked of that place.
    pub fn offered_at(&self, offer: Id) -> Option<Id> {
        self.activities.offered_at(offer)
    }

    /// #9568: for the log, the load that `r`'s check is of, and the act that waits for it: the one it was prepared
    /// for, else the crew's set-down on its way down, else the first act held on the crew.
    pub(crate) fn check_is_for(&self, r: &crate::assembly::Ready) -> (Option<Id>, Option<Id>) {
        use crate::assembly::Step;
        let crew = &r.activity;
        let load = match r.step {
            Step::Probe => self
                .probes
                .get(crew)
                .and_then(|ps| ps.iter().find(|p| p.pending.is_some()))
                .map(|p| p.board),
            Step::GenericLift => self.carry_commits.get(crew).map(|(c, _)| c.board),
            Step::GenericLanding => self.carry_landings.get(crew).map(|(c, _)| c.board),
            _ => None,
        };
        let act = r
            .answer_intent()
            .or_else(|| self.answering.get(crew).copied())
            .or_else(|| self.held.get(crew)?.first().map(|a| a.id));
        (load, act)
    }

    /// #8920: the load a prepared lift or take moves into its crew's slot, for the hiding rule asked again just before
    /// its commit. `None` for every other step: a landing, a seating, a part laid down, and a raise's or a lowering's
    /// own commits let go of a load or keep holding it.
    pub fn prepared_load(&self, ready: &crate::assembly::Ready) -> Option<Id> {
        use replica::effects::{Body, TransferRec};
        let prepared = match ready.step {
            crate::assembly::Step::GenericLift => true,
            crate::assembly::Step::Taken => !self.raising.contains_key(&ready.activity),
            _ => false,
        };
        let into = replica::pose::Frame {
            node: ready.activity,
            slot: Some(sim::activity::carry::SLOT),
        };
        ready
            .effects
            .iter()
            .filter(|_| prepared)
            .find_map(|e| match &e.body {
                Body::Transfer(TransferRec::Leave { node, pose, .. }) if pose.frame == into => {
                    Some(*node)
                }
                _ => None,
            })
    }

    /// A prepared lift is still the crew's own just before its commit (#7128): a member may have left, cancelling
    /// it, while the walkers' maps were prepared. Retirement can also supersede a landing.
    pub fn ready_current(&self, ready: &crate::assembly::Ready) -> R<()> {
        self.overtaken(ready)?;
        if ready.step == crate::assembly::Step::GenericLanding && !self.same_landing(ready) {
            return Err(refusal("carry.landing-state", "superseded landing"));
        }
        if ready.step == crate::assembly::Step::GenericLift
            && self
                .carry_commits
                .get(&ready.activity)
                .is_none_or(|(_, by)| *by != ready.by)
        {
            return Err(refusal(
                "carry.lift-cancelled",
                "a carrier left, or its act ended, before the lift was written",
            ));
        }
        // #8305: a seating that comes back after the wait for it was given up, its part already being laid down
        // again, is never written: the lowering the world said is the one that happens.
        if ready.step == crate::assembly::Step::Seated && self.raise_turned_back(ready.activity) {
            return Err(refusal(
                "part.turned-back",
                "the part was being laid down again before its seating was written",
            ));
        }
        // #10418: nor is a take whose raise was given up meanwhile: nothing would go on with the part.
        if ready.step == crate::assembly::Step::Taken && !self.take_awaited(ready) {
            return Err(refusal(
                "part.turned-back",
                "its raise was given up before the part was taken; next: ask again",
            ));
        }
        // A holder gone from its crew meanwhile (left, or left the world) cancels its lift too.
        let members = self.activities.members(ready.activity).unwrap_or_default();
        if ready.step == crate::assembly::Step::GenericLift
            && !ready
                .holders
                .iter()
                .all(|b| members.iter().any(|m| m.body == *b))
        {
            return Err(refusal(
                "carry.lift-cancelled",
                "a carrier left before the lift was written",
            ));
        }
        Ok(())
    }

    /// The led carries that are over (set down, put, or broken off) since the last call, forgotten here: for each that
    /// broke off, its crew, its front's walk and why (`souls:partner-left`, `souls:carriers-apart`,
    /// `souls:carry-blocked`), so the whole group stops with that one reason.
    pub fn led_over(&mut self) -> Vec<(Id, Id, &'static str, Option<String>)> {
        // A carry on its way down (#5067) is over for its front: its walk stops now, not when the load rests.
        let over: Vec<Id> = self
            .led
            .keys()
            .filter(|a| self.carries.get(a).is_none_or(|c| c.lowering()) || self.stopping(**a))
            .copied()
            .collect();
        let mut out = Vec::new();
        for a in over {
            let Some(led) = self.led.remove(&a) else {
                continue;
            };
            if let Some(why) = self.broke.remove(&a) {
                out.push((a, led.walk, why, self.broke_said.remove(&a)));
            }
        }
        self.broke.retain(|a, _| self.led.contains_key(a));
        self.broke_said.retain(|a, _| self.led.contains_key(a));
        out
    }

    /// The entries written since the last call, in order, to be numbered and applied.
    pub fn out(&mut self) -> Vec<Effect> {
        self.forms_out.clear();
        std::mem::take(&mut self.out)
    }

    /// What the forms wrote this tick, `effects`, told before the engine's acts run (#9223): they are written in one part
    /// with the acts' entries, before them, so an act finds in a hand what a form has put there. Kept until
    /// [`Engine::out`], and only when it changes what a hand holds.
    pub fn forms_wrote(&mut self, effects: &[Effect]) {
        if steps::changes_hands(effects) {
            self.forms_out = effects.to_vec();
        }
    }

    /// The world with what this tick has written so far, when that changes what a hand holds or what it is on; none when
    /// it does not, or cannot be read: the world is then as it stood.
    pub fn as_written(&self, live: &Tree) -> Option<Tree> {
        (self.hands_written())
            .then(|| self.member_tree(live).ok())
            .flatten()
    }

    /// Whether what this tick has written so far, not yet applied, changes what a hand holds or what it is on.
    fn hands_written(&self) -> bool {
        !self.forms_out.is_empty() || steps::changes_hands(&self.out)
    }

    /// The gives in what [`Engine::out`] gave are written, all but those refused ([`Engine::give_unwritten`]) (#8867).
    /// Whoever is `acting` is not turned to the other (#11243).
    pub fn gives_written(&mut self, acting: impl Fn(Id) -> bool) {
        self.activities.gives_written(acting);
    }

    /// The first of `both` said a line to the second by name: who is free for it turns to who speaks (#12088).
    pub fn spoken_to(&mut self, live: &Tree, c: &Controller, both: (Id, Id)) {
        (self.activities).spoken_to(live, c, both, sim::speech::LEAVE);
    }

    /// The give accepted by `intent` was refused where it is written (#8867): its offer stands as it was.
    pub fn give_unwritten(&mut self, intent: Id) {
        if let Err(r) = self.activities.give_unwritten(&mut self.due, intent) {
            eprintln!("worldd: a refused give's offer was not kept: {r}");
        }
    }

    /// The start's bay waits (#5374), and those after a creator's edit (E209), each to be written in a part of its
    /// own, never with the tick's other entries.
    pub fn start_waits(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.waits)
    }

    /// The lines' part of a tick (#10182), before the acts' and after [`Engine::lines_asked`]: `coming` is who walks to a
    /// place of a thing.
    pub(crate) fn lines_tick(
        &mut self,
        live: &Tree,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        (now, tick): (Micros, Micros),
        coming: &dyn Fn(Id) -> Option<Id>,
        (told, gone): (&dyn Fn(Id) -> bool, &dyn Fn(Id) -> bool),
    ) {
        let on = crate::lines::On {
            live,
            kinds: &self.entries,
            town,
            now,
            tick,
            told,
            gone,
        };
        self.out.extend(self.lines.tick(&on, slots, coming));
    }

    /// A creator's edit was committed (E209): at the next tick, every assembly whose facts it changed has them written
    /// ([`crate::assembly::Assembly::facts`]).
    pub fn edited(&mut self, live: &Tree) {
        self.edited = true;
        self.lines.edited();
        if let Some(asm) = self.asm.as_mut() {
            asm.reset_filled(live);
        }
    }
}

/// How far a carrier of a led carry may be off its place before its leader's walk is stopped, the crew left holding
/// its load (#5441), µm: short of the break ([`sim::activity::carry::STRETCH`], #6502), and room enough for a follower
/// to step round somebody who stands in its way. The stop is judged once a tick, so a walk begun already off its place
/// can be stopped a tick's step late, at up to about 740 mm. Both ends are safe: short of the break the crew holds on,
/// and a turn asked there is refused where a hand is out of reach; past it the load is set down.
pub const HELD_UP: i64 = 500_000;
const _: () = assert!(HELD_UP + HELD_SLACK < sim::activity::carry::STRETCH);
/// How much further off its place than as its walk began a carrier may fall before that walk is held up (#5441): a
/// crew that starts a walk already off (held up, say, and now stepping aside) is stopped only if it falls further
/// behind, not by its first tick's lag.
pub const HELD_SLACK: i64 = 100_000;
/// How near two ends' distances beyond their places are taken as one, µm (#7181, [`Engine::crew_walk_goal`]): half
/// the step [`crate::assembly::step_beyond`] tries points at.
const STEP_EVEN: i64 = 5_000;
/// How much of an end's straight way to its place where a crew walk ends is judged for whether it goes beyond its
/// place, µm (#7181, [`Engine::crew_walk_goal`]): its last metre, beside where the part goes; what it passes before
/// that is its walk's own way round.
const BEYOND_NEAR: i64 = 1_000_000;
/// How far ahead a led carry's carriers are looked for a seated part they are about to walk into (#5571): 0.1 s of
/// their walk, two ticks at 20 a second, so a walk at any pace a crew walks is stopped while every body is clear.
pub const SEATED_AHEAD: Micros = 100_000;
/// The pace a crew's carrier is looked ahead at from rest (#5571, [`Engine::walking_into_seated`]), µm a second: a walk's.
pub const CREW_PACE: i64 = 1_400_000;

/// The length of `v` on the plan, µm.
fn plan_len(v: [i64; 2]) -> i64 {
    let (x, z) = (i128::from(v[0]), i128::from(v[1]));
    i64::try_from((x * x + z * z).isqrt()).unwrap_or(i64::MAX)
}

/// The courses of the slots that move with their cabins (N14) of the rides `changed`, written onto each whose
/// [`replica::schedule::F_SEAT_COURSES`] is not what its slots run now (`slots`, from its entry), or cleared on one whose
/// slots no longer run (a ride a god edit moved where they do not, one whose entry a release changed): one entry of the
/// world's a ride, so every copy and the page read where each slot and its rider are. A restart with the same entries
/// writes nothing.
fn slot_courses(live: &Tree, slots: &Slots, changed: &BTreeSet<Id>, now: Micros) -> Vec<Effect> {
    let mut by: BTreeMap<Id, BTreeMap<u64, Value>> =
        changed.iter().map(|t| (*t, BTreeMap::new())).collect();
    for (thing, slot, c) in slots.slot_courses() {
        if let Some(m) = by.get_mut(&thing) {
            m.insert(slot, c.to_value());
        }
    }
    let mut out = Vec::new();
    for (thing, courses) in by {
        let to = Value::Map(courses);
        let held = live
            .handle(thing)
            .and_then(|h| live.node(h))
            .map(|n| n.fields().get(&replica::schedule::F_SEAT_COURSES).cloned());
        let Some(held) = held else {
            continue;
        };
        if held.as_ref() == Some(&to) || (held.is_none() && to == Value::Map(BTreeMap::new())) {
            continue;
        }
        let e = crate::carrier::entry(
            live,
            thing,
            vec![crate::carrier::set(
                thing,
                replica::schedule::F_SEAT_COURSES,
                to,
            )],
            now,
            Cause::World,
            Actor::World,
        );
        match e {
            Ok(e) => out.push(e),
            Err(r) => eprintln!(
                "worldd: {}'s slot courses are not written: {r}",
                show(thing)
            ),
        }
    }
    out
}

#[cfg(test)]
mod off_tests;

#[cfg(test)]
mod kind_tests;

#[cfg(test)]
mod held_in_hands_tests;

#[cfg(test)]
mod feet_tests;

#[cfg(test)]
mod fed_tests;

#[cfg(test)]
mod aside_tests;

/// Why the world takes a Soul out of an activity ([`Engine::leave_for_world`]).
#[derive(Clone, Copy)]
enum WorldLeave {
    /// Its client has been away since then (#5378).
    Gone(Micros),
    /// The activity's kind was withdrawn (#7320), or a restart did not bring it back whole (#7728, #7732, #7773): why,
    /// as its members are told ([`Activities::withdrawing_why`]).
    Withdrawn(&'static str),
}

/// What [`Engine::leave_for_world`] did.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Left {
    /// The Soul is not a member of it, or it is gone.
    Not,
    /// Done with: left, or kept holding a part alone.
    Done,
    /// Refused for a passing reason: asked again later.
    Again,
}

#[cfg(test)]
mod out_from_tests;

#[cfg(test)]
mod joint_tests;

#[cfg(test)]
mod one_floor_tests;

#[cfg(test)]
mod one_frame_tests;

#[cfg(test)]
mod hand_over_tests;

#[cfg(test)]
mod seated_floor_tests;

#[cfg(test)]
#[path = "engine/body_in_the_way_tests.rs"]
mod body_in_the_way;

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // The times are printed, never judged.
mod resting_tests {
    //! #9440: the resting geometry given at a lift, a seating and a set-down is what it was when each call copied the
    //! whole world and parsed every kind's entry.
    use super::*;
    use replica::effects::{Body, Change, ChangeRec, Envelope, Header, Part, Rest};
    use replica::pose::{Frame, Pose, Quat, Support};
    use replica::world_model::Audience;

    /// [`Engine::resting`] as it was before #9440, without the start's standing apart.
    fn as_before(e: &Engine, tree: &Tree, now: Micros) -> R<Vec<Effect>> {
        let mut effects = Vec::new();
        let structure = sim::structure::Structure::from_entries(&e.entries);
        // The kinds the world's history defines: a start-written definition admits its kind whether or not these
        // rules name it yet (serve's walk map is projected before `added_kinds` names it, the writer after, #7101).
        let written: std::collections::BTreeSet<String> = replica::kinds::defined::nodes(tree)
            .into_iter()
            .map(|(_, full, _)| full)
            .collect();
        let mut given: BTreeMap<Id, Value> = BTreeMap::new();
        for (id, node) in tree.to_state().nodes {
            let (has_solids, has_slots) = (
                node.fields.contains_key(&sim::ground::scene::F_SOLIDS),
                node.fields.contains_key(&sim::ground::scene::F_SLOTS),
            );
            if has_solids && has_slots {
                continue;
            }
            let exact = replica::kinds::defined::entry_named(tree, node.kind.as_str());
            let entry = exact.as_ref().or_else(|| {
                // Restored creator definitions are admitted by their exact stored record, independently of
                // the boot catalogue. Only the catalogue fallback requires a boot/import rule.
                let kind = node.kind.as_str();
                if !e.rules.kinds.contains_key(kind) && !written.contains(kind) {
                    return None;
                }
                e.entries.obj()?.iter().find_map(|(_, e)| {
                    (e.get("kind").and_then(Json::str) == Some(plain(node.kind.as_str())))
                        .then_some(e)
                })
            });
            let Some(entry) = entry else { continue };
            let mut sets = Vec::new();
            // #7101: as a placement reads it: a thing walked by its own stair (its entry's, or the one its facts
            // seeded), shaped, or holding parts rests with no box from its entry.
            if !has_solids
                && let Some(solids) = sim::ground::scene::solids_for_entry(entry)
                    .map_err(|detail| refusal("part.geometry", detail))?
                && !crate::buildsafe::rests_unboxed(entry, &node.fields, &structure)
                && !tree
                    .handle(id)
                    .is_some_and(|h| crate::buildsafe::walked_by_own_stair(tree, h, entry))
            {
                sets.push((sim::ground::scene::F_SOLIDS, solids));
            }
            if !has_slots
                && import_eden::entry_name(node.kind.as_str(), &node.fields)
                    == plain(node.kind.as_str())
                && let Some(rows) = thing_slot_rows(entry)
            {
                given.insert(id, rows.clone());
                sets.push((sim::ground::scene::F_SLOTS, rows));
            }
            if sets.is_empty() {
                continue;
            }
            effects.push(crate::carrier::entry(
                tree,
                id,
                sets.into_iter()
                    .map(|(field, to)| replica::effects::Change::Set {
                        node: id,
                        field,
                        to,
                        by: None,
                    })
                    .collect(),
                now,
                Cause::World,
                Actor::World,
            )?);
        }
        Ok(effects)
    }

    /// The world's shipped entries, by kind.
    fn entries() -> Arc<Json> {
        let mut dirs = vec![std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../content/kinds"
        ))];
        let mut all = Vec::new();
        while let Some(dir) = dirs.pop() {
            for p in std::fs::read_dir(dir).unwrap().map(|p| p.unwrap().path()) {
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "json")
                    && let Ok(v) =
                        replica::rules::json::parse(&std::fs::read_to_string(&p).unwrap())
                    && let Some(kind) = v.get("kind").and_then(Json::str)
                {
                    all.push((kind.to_owned(), v.clone()));
                }
            }
        }
        all.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(all.len() > 100, "the shipped entries");
        Arc::new(Json::Obj(all))
    }

    fn apply(tree: &mut Tree, header: &Header, mut effects: Vec<Effect>) {
        for (i, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = tree.next() + i as u64;
        }
        let part = Part::of_effects(header.hash().to_bytes(), effects).unwrap();
        tree.apply(header, &part).unwrap();
    }

    /// `e`'s answer for `tree`, held to the old way's: how many things it gives something.
    fn alike(e: &Engine, tree: &Tree, when: &str) -> usize {
        let said = |r: R<Vec<Effect>>| r.map_err(|e| format!("{e:?}"));
        let (now, before) = (said(e.resting(tree, 7, false)), said(as_before(e, tree, 7)));
        assert!(now == before, "{when}: {now:?}\nbefore: {before:?}");
        // Asked again, with what was kept.
        assert!(said(e.resting(tree, 7, false)) == before, "{when}, again");
        now.map_or(0, |v| v.len())
    }

    /// `text`'s world (exported facts): as it is imported and as it is recorded; with a thing without its geometry in
    /// a crew's hands, seated in another thing's slot and set down on the ground; and with its kind's entry changed,
    /// the world running, then with no joined-part kind left.
    fn alike_all_along(text: &str) {
        let im = import_eden::load(text).unwrap();
        let header = Header::read(&im.log.0).unwrap();
        let mut tree = im.tree.frozen();
        let all = entries();
        let mut e = Engine::new(header.clone(), im.rules.clone(), vec![], Scope([0x94; 16]))
            .with_loads(&all);
        let first = alike(&e, &tree, "as imported");
        let given = e.resting(&tree, 7, false).unwrap();
        println!("{first} things given their geometry");
        assert!(first > 0);
        let thing = given[0].envelope.node;
        apply(&mut tree, &header, given);
        assert_eq!(alike(&e, &tree, "as recorded"), 0);
        // What a lift, a seating or a set-down asks of a world whose things all have theirs.
        let took = |ask: &dyn Fn() -> R<Vec<Effect>>| {
            let mut t: Vec<_> = (0..15)
                .map(|_| {
                    let clock = std::time::Instant::now();
                    assert!(ask().is_ok());
                    clock.elapsed()
                })
                .collect();
            t.sort();
            format!("median {:?}, most {:?}", t[7], t[14])
        };
        println!("before: {}", took(&|| as_before(&e, &tree, 7)));
        println!("now: {}", took(&|| e.resting(&tree, 7, false)));
        let kind = tree.node(tree.handle(thing).unwrap()).unwrap();
        let kind = kind.kind().clone();
        let ground = im.nodes["ground"];
        let put = |tree: &mut Tree, node, kind: &Name, (on, slot): (Id, Option<u64>), fields| {
            let support = match slot {
                Some(_) => Support::Slot,
                None if on == header.zone => Support::None,
                None => Support::Surface {
                    surface: ground,
                    height: 0,
                },
            };
            let made = Change::Create {
                node,
                kind: kind.clone(),
                pose: Pose {
                    frame: Frame { node: on, slot },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support,
                },
                audience: Audience::Everyone,
                fields,
            };
            let effect = Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: 7,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: on,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: made,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            apply(tree, &header, vec![effect]);
        };
        let mut last = None;
        // Lifted into a slot of a thing, seated in another of its slots, set down on the ground.
        for (n, (on, slot)) in [(thing, Some(1)), (thing, Some(2)), (ground, None)]
            .into_iter()
            .enumerate()
        {
            let node = Id::new(Scope([0x95; 16]), n as u64 + 1).unwrap();
            put(&mut tree, node, &kind, (on, slot), BTreeMap::new());
            assert_eq!(alike(&e, &tree, "one more without"), n + 1);
            last = Some(node);
        }
        // A kind a creator defined in this world, which no entry of the start names: its things are given their
        // geometry from their own record.
        let creators = replica::kinds::defined::read(
            br#"{"format": "souls-entry/1", "kind": "trial:stand", "owner": "thing",
                "geometry": {"bounds_mm": [1000, 1200, 1000], "solids_mm": [[0, 0, 400, 300, 0, 0, 900]]},
                "text": {"name": "stand"}}"#,
            &|_| false,
        )
        .unwrap();
        let own_id = |n| Id::new(Scope([0x96; 16]), n).unwrap();
        let full = Name::new(&creators.full).unwrap();
        let definition = BTreeMap::from([
            (replica::kinds::defined::NAME, Value::Text(full.clone())),
            (replica::kinds::defined::ENTRY, Value::Bytes(creators.bytes)),
        ]);
        let source = Name::new(&replica::kinds::defined::kind().0).unwrap();
        put(
            &mut tree,
            own_id(1),
            &source,
            (header.zone, None),
            definition,
        );
        assert_eq!(alike(&e, &tree, "a creator's kind"), 3);
        put(&mut tree, own_id(2), &full, (ground, None), BTreeMap::new());
        assert_eq!(alike(&e, &tree, "a thing of a creator's kind"), 4);
        let rests = e.resting(&tree, 7, false).unwrap();
        assert!(rests.iter().any(|x| x.envelope.node == own_id(2)));
        let boxes = |e: &Engine| {
            let all = e.resting(&tree, 7, false).unwrap();
            let one = all.into_iter().find(|x| Some(x.envelope.node) == last);
            one.map(|x| format!("{:?}", x.body))
        };
        let before = boxes(&e);
        // A definition gives the engine other entries while it runs: this kind's box is another.
        let changed = |f: &dyn Fn(&str, &Json) -> Option<Json>| {
            let kinds = all.obj().unwrap().iter();
            Arc::new(Json::Obj(
                kinds
                    .filter_map(|(k, v)| Some((k.clone(), f(k, v)?)))
                    .collect(),
            ))
        };
        let own =
            replica::rules::json::parse(r#"{"solids_mm": [[0, 0, 321, 123, 0, 0, 77]]}"#).unwrap();
        let other = changed(&|k, v| {
            let mut v = v.clone();
            if k == plain(kind.as_str())
                && let Json::Obj(o) = &mut v
                && let Some((_, g)) = o.iter_mut().find(|(n, _)| n == "geometry")
            {
                *g = own.clone();
            }
            Some(v)
        });
        e.update_loads(&other, Stated::read(&other));
        alike(&e, &tree, "its entry changed");
        assert_ne!(boxes(&e), before, "the changed entry is read");
        // No kind joins parts any more: what held them rests on its own boxes.
        let joined = e.resting.structure(&other).has_parts();
        let none = changed(&|_, v| (!v.to_json().contains("\"connector\"")).then(|| v.clone()));
        e.update_loads(&none, Stated::read(&none));
        alike(&e, &tree, "no joined parts");
        assert!(joined && !e.resting.structure(&none).has_parts());
    }

    #[test]
    fn i9440_the_test_world_is_given_what_it_was() {
        // The test world's own things have their geometry: one of every shipped kind of thing stands on it without.
        let all = entries();
        let (mut kinds, mut things) = (String::new(), String::new());
        for (k, (name, _)) in (all.obj().unwrap().iter())
            .filter(|(_, e)| e.get("owner").and_then(Json::str) == Some("thing"))
            .enumerate()
        {
            let (x, z) = (200_000 + 5_000 * (k % 20), 5_000 * (k / 20));
            kinds += &format!(
                r#"{{"ref": "x-{k}@1", "hash": "{k:04x}", "name": "{name}", "form": "point"}},"#
            );
            things += &format!(
                r#"{{"id": "x_{k}", "def": "x-{k}@1", "ref": "x-{k}@1", "parent": null, "pose": [{x}, 0, {z}, 0],
                "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "x-{k}"}},"#
            );
        }
        let mut text = testworld::generate(1, 200).unwrap().text;
        for (key, more) in [("\"things\":[", things), ("\"kinds\":[", kinds)] {
            let at = text.find(key).expect("the list") + key.len();
            text.insert_str(at, &more);
        }
        alike_all_along(&text);
    }

    #[test]
    #[ignore = "needs Eden's exported facts file (EDEN_FACTS)"]
    fn i9440_eden_is_given_what_it_was() {
        let path = std::env::var("EDEN_FACTS").expect("EDEN_FACTS");
        alike_all_along(&std::fs::read_to_string(path).unwrap());
    }

    /// Asked again, it reads each node of the world and copies none, and no entry is parsed again.
    #[test]
    fn i9440_the_joined_part_rule_is_read_once_for_the_same_entries() {
        let (a, b) = (entries(), entries());
        let kept = Resting::default();
        assert!(Arc::ptr_eq(&kept.structure(&a), &kept.structure(&a)));
        let was = kept.structure(&a);
        assert!(
            !Arc::ptr_eq(&was, &kept.structure(&b)),
            "other entries, read again"
        );
    }
}

#[cfg(test)]
mod apart_tests;

#[cfg(test)]
mod kept_reads_tests;
