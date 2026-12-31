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

fn lay_body_half(size: replica::kinds::sizes::Size) -> i64 {
    size.radius_mm() * 1000 - BODY_CLOSE
}

#[test]
fn i7793_a_lay_route_accounts_for_each_bystanders_width() {
    for size in replica::kinds::sizes::Size::ALL {
        assert_eq!(
            turn::BODY_HALF + lay_body_half(size),
            (sim::ground::HUMAN_RADIUS + size.radius_mm()) * 1000,
        );
    }
}

/// How near a pose of a carry's way (0.135 R2) its front's walk must go to turn the crew to that pose, µm: half the
/// way's lattice step.
pub const WAY_POSE_NEAR: i64 = turn::STEP / 2;

/// The kind of thing an activity of `kind` is played at (its entry's own, `<entry>_activity`), when its entry in
/// `entries` plays it through forms; None for one played anywhere (a touch, a dance) or a kind of no entry.
pub fn at_its_thing<'a>(entries: &'a Json, kind: &Name) -> Option<&'a str> {
    let entry = plain(kind.as_str()).strip_suffix("_activity")?;
    let (k, e) = entries.obj()?.iter().find(|(k, _)| k == entry)?;
    e.get("forms")
        .and_then(Json::obj)
        .is_some_and(|f| !f.is_empty())
        .then_some(k.as_str())
}

/// #7496: the slot points (field 13, `[[n, x, y, z, yaw mdeg, capacity]]` mm) of `entry`, every slot's row as a
/// creator's place gives them (`replica::kinds::defined::slots_of`, numbered in the entry's order), when the entry
/// holds a thing in a slot at a point; `None` otherwise, so an entry of seats alone gets none. A body slot's row is
/// written too: a step-high one is what keeps the ground under the thing open (`sim::ground::scene::under_slots`), and
/// an own-kind thing's seats are read from its entry, not from these rows (`import_eden::slots_on`).
pub fn thing_slot_rows(entry: &Json) -> Option<Value> {
    entry
        .get("slots")
        .and_then(Json::obj)?
        .iter()
        .any(|(_, s)| {
            s.get("admits").and_then(Json::str) == Some("thing") && s.get("at_mm").is_some()
        })
        .then(|| replica::kinds::defined::slots_of(entry))
        .flatten()
}

/// What a start reads once of a kind whose things stand, to give each the places its entry has by now
/// ([`added_slot_rows`]).
pub struct KindPlaces<'a> {
    /// Its plain or full name, and its entry.
    pub kind: &'a str,
    pub entry: &'a Json,
    /// The places for things to which the entry gives a point (`replica::tree::Sizes::pointed`).
    pub pointed: &'a BTreeSet<u64>,
    /// Every place's row, as a thing placed now lists it ([`thing_slot_rows`]).
    pub rows: &'a Value,
    /// What the world's facts say of the points its things list.
    pub laid: Option<&'a import_eden::FactPoints>,
}

/// The slots field of a thing of the kind `of` that stands with `fields`, where its entry has a place for things of
/// which the thing lists no point: the points it lists, and after them those it does not, as a thing placed now has them,
/// laid on its outline or at its scale where it has one. So a place a release adds to a kind is a place of every thing of
/// it that stands, and what was put into it before stands at its point.
///
/// The facts number a thing's other points after its places (where somebody stands before a shelf), so a place added may
/// want the number of one. Such a point is kept, under the next free number: an entry names none, so nothing asks for it
/// by number, and what reads every point of a thing still finds it. It keeps its number where what is in it stands by it
/// (`within`: whether something is in a place, and whether that is a body): a body, or a thing where the facts put one.
/// Then its row holds 0, and a put is told so ([`sim::forms::amounts::no_point`]).
///
/// None when nothing is to be changed, so a start after writes none. None too for one that goes by another kind's entry,
/// and for one that lists no point at all, as somebody said it has none. A smaller one of its kind gets no place: where
/// the entry has it may be beside it. That is one which lists fewer places than the facts gave its kind: one of the facts
/// (`seeded`), or one whose own points are not its entry's. A body's place is left out: who sits there is held by the
/// entry.
pub fn added_slot_rows(
    of: &KindPlaces,
    fields: &BTreeMap<u64, Value>,
    seeded: bool,
    within: &dyn Fn(u64) -> Option<bool>,
) -> Option<Value> {
    let number = |r: &Value| match r {
        Value::Array(c) => match c.first() {
            Some(Value::Uint(n)) => Some(*n),
            _ => None,
        },
        _ => None,
    };
    let point = |r: &Value| -> Option<[i64; 4]> {
        let Value::Array(c) = r else { return None };
        let mm = |v: &Value| match v {
            Value::Uint(v) => i64::try_from(*v).ok(),
            Value::Nint(v) => i64::try_from(*v).ok().map(|v| -v - 1),
            _ => None,
        };
        Some([
            mm(c.get(1)?)?,
            mm(c.get(2)?)?,
            mm(c.get(3)?)?,
            mm(c.get(4)?)?,
        ])
    };
    let no_place = |r: &Value| {
        let (Some(laid), Some(at)) = (of.laid, point(r)) else {
            return false;
        };
        laid.others.contains(&at)
    };
    let Some(Value::Array(had)) = fields.get(&sim::ground::scene::F_SLOTS) else {
        return None;
    };
    let listed: BTreeMap<u64, &Value> = had.iter().filter_map(|r| Some((number(r)?, r))).collect();
    let wanted = |n: &u64| listed.get(n).is_none_or(|r| no_place(r));
    if listed.is_empty()
        || !of.pointed.iter().any(wanted)
        || import_eden::entry_name(of.kind, fields) != plain(of.kind)
    {
        return None;
    }
    let laid_out = import_eden::slot_rows_on_outline(of.kind, of.entry, fields);
    let Value::Array(all) = laid_out.as_ref().unwrap_or(of.rows) else {
        return None;
    };
    let scale = match fields.get(&import_eden::F_SCALE) {
        Some(Value::Uint(ppm)) if laid_out.is_none() => *ppm,
        _ => 1_000_000,
    };
    let by_entry: BTreeMap<u64, Value> = (all.iter())
        .filter_map(|r| Some((number(r)?, row_at_scale(r, scale))))
        .collect();
    let its_own = |n: u64, r: &Value| by_entry.get(&n).is_none_or(|e| point(e) == point(r));

    let mut out = had.clone();
    let slots = of
        .entry
        .get("slots")
        .and_then(Json::obj)
        .map_or(0, <[_]>::len) as u64;
    let mut last = listed.keys().last().copied().unwrap_or(0).max(slots);
    for r in &mut out {
        let Some(n) = number(&*r).filter(|n| of.pointed.contains(n)) else {
            continue;
        };
        if !no_place(&*r) || its_own(n, &*r) {
            continue;
        }
        let at = point(&*r);
        let put_there = of
            .laid
            .zip(at)
            .is_some_and(|(laid, at)| laid.filled.contains(&at));
        let stays = within(n).is_some_and(|body| body || put_there);
        let Value::Array(cells) = r else { continue };
        if stays {
            if let Some(most) = cells.get_mut(5) {
                *most = Value::Uint(0);
            }
        } else {
            last += 1;
            cells[0] = Value::Uint(last);
        }
    }
    let has: BTreeSet<u64> = out.iter().filter_map(number).collect();
    let missing: Vec<u64> = of.pointed.difference(&has).copied().collect();
    let fewer = of
        .laid
        .is_some_and(|l| missing.iter().any(|n| l.places.contains(n)));
    let as_entered = || listed.iter().all(|(n, r)| no_place(r) || its_own(*n, r));
    if !fewer || (!seeded && as_entered()) {
        out.extend(missing.iter().filter_map(|n| by_entry.get(n).cloned()));
    }
    (out != *had).then_some(Value::Array(out))
}

/// A slot's row (`replica::kinds::defined::slots_of`) at `ppm` parts per million: its point, how far what hangs in it
/// hangs and its places are lengths; its number, turn, count and way of hanging are not.
fn row_at_scale(row: &Value, ppm: u64) -> Value {
    let Value::Array(cells) = row else {
        return row.clone();
    };
    let of = |v: u64| u64::try_from(u128::from(v) * u128::from(ppm) / 1_000_000).unwrap_or(v);
    let cells = cells.iter().enumerate().map(|(k, c)| match (k, c) {
        (0 | 4 | 5 | 7, _) => c.clone(),
        (_, Value::Uint(v)) => Value::Uint(of(*v)),
        (_, Value::Nint(v)) => match of(*v + 1) {
            0 => Value::Uint(0),
            v => Value::Nint(v - 1),
        },
        _ => c.clone(),
    });
    Value::Array(cells.collect())
}

/// A lift's way, found: none for a straight way, else the poses of one that turns the load, or its refusal.
pub type Way = R<Option<Vec<turn::Ends>>>;

/// A lift's way (0.135 R2, off the clock): a lift that names where its front goes has its way swept and, when the
/// straight way clips, a way that turns the load searched ([`Load::way_to`]) on a thread of its own, never on the
/// world's clock. The lift is answered when the way comes back, in the order the ways were asked; in lockstep the
/// clock waits for it before the next tick, as for every check, so the same inputs land the lift at the same tick.
/// The same inputs give the same way on any thread.
#[derive(Clone, Debug)]
pub struct WayAsk {
    /// The lift's intent.
    pub intent: Id,
    pub load: Load,
    pub fixed: Arc<Fixed>,
    /// Where the front and the back carriers stand, and where the front goes, on the open ground's plan, µm.
    pub front: [i64; 2],
    pub back: [i64; 2],
    pub to: [i64; 2],
    /// Where the back goes, when the whole pose is asked for (#7793, a take-apart crew's way to where its part is
    /// laid): `intent` is then the crew.
    pub back_to: Option<[i64; 2]>,
}

/// How many poses a take-apart crew's way may try (#7793): it goes round the assembly it takes down, a longer way than
/// through a door, and nobody waits for its answer.
const LAY_BUDGET: usize = 20_000;

/// #7793: a take-apart crew's way to where its part is laid.
pub(crate) struct LayWay {
    /// Where its front and its back go.
    pub(crate) to: ([i64; 2], [i64; 2]),
    /// None while it is searched, off the clock.
    pub(crate) way: Option<Way>,
    /// Which of its poses the crew walks to next.
    pub(crate) next: usize,
}

impl WayAsk {
    /// The sweep and the search, off the clock.
    pub fn search(&self) -> Way {
        if let Some(back) = self.back_to {
            let (from, to) = ((self.front, self.back), (self.to, back));
            return turn::way_between(&self.load, &self.fixed, from, to, LAY_BUDGET);
        }
        self.load
            .way_to(&self.fixed, self.front, self.back, self.to)
    }

    /// Whether `other` asks the same search.
    fn same(&self, other: &WayAsk) -> bool {
        (self.intent, self.load, self.front, self.back)
            == (other.intent, other.load, other.front, other.back)
            && (self.to, self.back_to) == (other.to, other.back_to)
            && *self.fixed == *other.fixed
    }
}

/// The loads, their grips and the raises a world's entries state, by plain kind, read once at its start (0.135 C2,
/// #7136). An entry that states none of them is left out. One whose load, grips or raise does not read is kept as
/// unread, `entry.unread` with the kind, what of it does not read and the reader's reason: the world runs, says so at
/// its start, and refuses that kind's carries, lifts, takes and raises by that name, never failing later in a carry.
/// The repository's own entries are read the same way before a release (`sim/tests/stated_loads.rs`).
#[derive(Clone, Debug, Default)]
pub struct Stated {
    loads: BTreeMap<String, Load>,
    grips: BTreeMap<String, Vec<Grip>>,
    hand_overs: BTreeMap<String, Vec<Grip>>,
    raises: BTreeMap<String, sim::activity::carry::raise::Spec>,
    unread: BTreeMap<String, Refusal>,
    /// #11180: by activity kind, the roles nobody can take here ([`crate::activity_kinds::newer_roles`]).
    newer: sim::activity::Newer,
}

/// #8867: each kind of `kinds` that says no hands takes the hands its entry's `motion` says, by full name or plain.
/// A kind a world imported carries no section 18 in its line, so a two-handed thing counted as one in the hands
/// it filled while the form's needs, which read the entry, counted two.
///
/// #8935: `filled` names the kinds an earlier call filled; each is cleared first and read again from `entries` as they
/// are now, so a changed entry is followed (one that no longer says how it is held leaves its kind saying none), and
/// a kind whose own line says its hands is never touched.
fn held_in_hands(
    kinds: &mut BTreeMap<String, replica::world_model::Kind>,
    entries: &Json,
    filled: &mut BTreeSet<String>,
) {
    for name in std::mem::take(filled) {
        if let Some(k) = kinds.get_mut(&name) {
            k.hands = None;
        }
    }
    for (name, kind) in kinds.iter_mut().filter(|(_, k)| k.hands.is_none()) {
        let how = entries
            .get(name)
            .or_else(|| entries.get(plain(name)))
            .and_then(|e| e.get("motion"))
            .and_then(|m| m.get("how"))
            .and_then(Json::str);
        kind.hands = match how {
            Some("one_hand") => Some(1),
            Some("two_hands") => Some(2),
            _ => None,
        };
        if kind.hands.is_some() {
            filled.insert(name.clone());
        }
    }
}

trait ByRevision<T> {
    fn for_kind(&self, full: &str) -> Option<&T>;
}
impl<T> ByRevision<T> for BTreeMap<String, T> {
    fn for_kind(&self, full: &str) -> Option<&T> {
        self.get(full).or_else(|| self.get(plain(full)))
    }
}

impl Stated {
    /// Two ordinary grips may suffice for a lift, even without a stated crew.
    /// Those entries can change shape between revisions. Never pool their loads.
    pub fn for_tree(entries: &Json, tree: &Tree) -> Self {
        let mut out = Self::read(entries);
        out.newer = crate::activity_kinds::newer_roles(tree);
        for (_, full, bytes) in replica::kinds::defined::nodes(tree) {
            if entries.get(plain(&full)).is_none()
                && let Some(d) = replica::kinds::defined::stored(&full, &bytes)
                && let Ok(load) = Load::of(&d.entry)
                && let Ok(g) = grips::grips_of(&d.entry)
                && let Ok(over) = grips::hand_overs_of(&d.entry)
            {
                out.loads.insert(full.clone(), load);
                out.hand_overs.insert(full.clone(), over);
                out.grips.insert(full, g);
            }
        }
        out
    }

    /// What `entries` (the world's kinds, an object of entries) state, and why each that does not read does not.
    pub fn read(entries: &Json) -> Stated {
        let mut stated = Stated::default();
        for (_, e) in entries.obj().unwrap_or(&[]) {
            let Some(kind) = e.get("kind").and_then(Json::str) else {
                continue;
            };
            let unread = |what: &'static str| {
                move |why: String| {
                    refusal(
                        "entry.unread",
                        format!(
                            "kind {kind}: {what}: {why}; it is not carried, lifted, taken or raised"
                        ),
                    )
                }
            };
            let read = || -> R<_> {
                let raise = sim::activity::carry::raise::Spec::stated(e)
                    .map_err(unread("its raise does not read"))?;
                let load = match Load::stated(e).map_err(unread("its load does not read"))? {
                    Some(load) => Some((
                        load,
                        grips::grips_of(e).map_err(unread("its grips do not read"))?,
                        grips::hand_overs_of(e).map_err(unread("its grips do not read"))?,
                    )),
                    None => None,
                };
                Ok((raise, load))
            };
            match read() {
                Ok((raise, load)) => {
                    if let Some(spec) = raise {
                        stated.raises.insert(kind.to_owned(), spec);
                    }
                    if let Some((load, g, over)) = load {
                        stated.loads.insert(kind.to_owned(), load);
                        stated.hand_overs.insert(kind.to_owned(), over);
                        stated.grips.insert(kind.to_owned(), g);
                    }
                }
                Err(why) => {
                    stated.unread.insert(kind.to_owned(), why);
                }
            }
        }
        stated
    }

    /// Each kind whose entry does not read, with its `entry.unread`.
    pub fn unread(&self) -> &BTreeMap<String, Refusal> {
        &self.unread
    }
}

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

/// One kind's resting geometry, as [`Engine::resting`] looked it up: its entry, and the boxes and slot points it gives.
struct KindRest<'a> {
    entry: std::borrow::Cow<'a, Json>,
    solids: Result<Option<Value>, String>,
    slots: Option<Value>,
    /// The places for things to which the entry gives a point; read at a start alone.
    pointed: BTreeSet<u64>,
}

/// The joined-part rule read from the engine's entries, kept for as long as they are the same allocation (#9440): it
/// takes every entry parsed again. A definition gives the engine other entries, and they are read then.
#[derive(Default)]
struct Resting(std::sync::Mutex<Option<(Arc<Json>, Arc<sim::structure::Structure>)>>);

impl Resting {
    fn structure(&self, entries: &Arc<Json>) -> Arc<sim::structure::Structure> {
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match &*kept {
            Some((of, s)) if Arc::ptr_eq(of, entries) => Arc::clone(s),
            _ => {
                let s = Arc::new(sim::structure::Structure::from_entries(entries));
                *kept = Some((Arc::clone(entries), Arc::clone(&s)));
                s
            }
        }
    }
}

/// What a part fed into bay `bay` must not meet (FOR-FABLE 6): `ground`'s fixed geometry, and every other part
/// seated in the bay by its kind's bounds as `loads` has them, each with the heights it spans above `floor` (the
/// crew's feet, µm in the ground's frame, as [`sim::activity::carry::node_way`] reads them). A
/// beam or a joist is too low to be cut out of a walker's ground where it lies, so the ground's own geometry leaves
/// it out; seated at knee or head height it is still there to a part slid past it. `but` moves, the crew's own node or
/// a seated part, and is not read: neither among the seated parts nor, with boxes of its own, among the ground's. The
/// bay itself, asked where nothing of it moves, leaves out nothing.
fn bay_fixed(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
    bay: Id,
    but: Id,
    floor: i64,
) -> Option<Fixed> {
    let mut fixed = Fixed::of(tree, ground).ok()?;
    if but != bay {
        fixed = fixed.without(tree, ground, but).ok()?;
    }
    let (mut quads, mut heights) = (fixed.quads.clone(), fixed.heights.clone());
    let (bh, gh) = (tree.handle(bay)?, tree.handle(ground)?);
    for &c in tree.children(bh)?.iter() {
        let n = tree.node(c)?;
        if n.id() == but {
            continue;
        }
        let Some(l) = loads.for_kind(n.kind().as_str()) else {
            continue;
        };
        let x = sim::ground::scene::xform_to(tree, c, gh).ok()?;
        let (m, h) = (l.middle, l.half);
        let corner = |sx: i64, sz: i64| {
            x.point(Vec3::new(m.x + sx * h.x, m.y, m.z + sz * h.z))
                .ok()
                .map(|p| [p.x, p.z])
        };
        let q = [
            corner(1, 1)?,
            corner(1, -1)?,
            corner(-1, -1)?,
            corner(-1, 1)?,
        ];
        let y = x.point(m).ok()?.y;
        quads.push(q);
        heights.push([y - h.y - floor, y + h.y - floor]);
    }
    Some(Fixed::with_heights(quads, heights))
}

/// A planned way out of a place ([`way_out`]): the place left, the track from it, and the crew's reach.
type WayOut = (
    replica::pose::Frame,
    Vec<(Vec3, replica::pose::Quat)>,
    i64,
    Option<crate::assembly::Fed>,
);

/// #9169: a seated part fed out, admitted ([`feed_out`]): the ends its take is written from (where its end carriers
/// stand when it is over their hands, brought back to its seat), the feed in from where the way out ends, and the
/// crew's node there.
struct FedOut {
    ends: (Vec3, Vec3),
    fed: crate::assembly::Fed,
    start: (Vec3, replica::pose::Quat),
}

/// Why a crew does not feed its part out from where it stands ([`feed_out`]): the one told to stand elsewhere, else why
/// it is fed out from neither side, and how many of the crew stand in place.
type NotFed = (Option<NoLift>, String, usize);

/// How long a refused feed-out's answer is kept while its crew stands where it stood (#7793, as #9186 keeps a put's), µs.
const FEED_KEPT: Micros = 1_000_000;

/// #7793: what a feed-out was refused with, and what it was asked for: the part, and the crew's ends where they stood.
/// It costs a sweep along the part's whole length for two orders and two sides, and one unseat asks it up to three
/// times, each member in turn.
struct FeedKept {
    part: Id,
    ends: [(Id, Vec3); 2],
    at: Micros,
    why: NotFed,
}

/// `ask`, or what it was refused with less than [`FEED_KEPT`] ago for the same part and the same ends. A feed-out that
/// is admitted is never kept: it is used at once.
fn kept_feed(
    kept: &mut BTreeMap<Id, FeedKept>,
    crew: Id,
    (part, ends, now): (Id, [(Id, Vec3); 2], Micros),
    ask: impl FnOnce() -> Result<Option<FedOut>, NotFed>,
) -> Result<Option<FedOut>, NotFed> {
    if let Some(k) = kept.get(&crew)
        && k.part == part
        && k.ends == ends
        && now - k.at < FEED_KEPT
    {
        return Err(k.why.clone());
    }
    let r = ask();
    match &r {
        Ok(_) => {
            kept.remove(&crew);
        }
        Err(why) => {
            let why = why.clone();
            let at = now;
            kept.insert(
                crew,
                FeedKept {
                    part,
                    ends,
                    at,
                    why,
                },
            );
        }
    }
    r
}

/// The `grips` of a load of `kind` in its carry's slot, at `at` there, and with them the points only one apart from the
/// crew takes it at: each as a member apart may take it, `held` by some already, and its hold.
fn grip_points(
    [grips, over]: [&BTreeMap<String, Vec<Grip>>; 2],
    (kind, l): (&str, &Load),
    (load, at): (Id, (Vec3, replica::pose::Quat)),
    held: &[grips::Hold],
) -> Vec<(crate::held_way::Grip, grips::Hold)> {
    let Some(g) = grips.for_kind(kind) else {
        return Vec::new();
    };
    let over = over.for_kind(kind).into_iter().flatten();
    g.iter()
        .chain(over)
        .filter_map(|g| {
            let hold = grips::hold_at(g, l, at, load).ok()?;
            let point = |p| at.0.plus(at.1.rotate(p).ok()?).ok();
            let [a, b] = hold.hands;
            let holds = held.iter().filter(|x| x.grip == g.name);
            let grip = crate::held_way::Grip {
                at: point(hold.middle())?,
                hands: match g.hand_offsets {
                    Some(_) => Some([point(a)?, point(b)?]),
                    None => None,
                },
                needs: hold.needs(),
                by: holds.map(|x| x.body).collect(),
            };
            Some((grip, hold))
        })
        .collect()
}

/// What an unseat's take would be from two ends' places ([`crate::assembly::Assembly::take_check`]).
type TakeFrom<'a> =
    dyn Fn((Vec3, Vec3)) -> R<(crate::assembly::Taken, (Vec3, replica::pose::Quat))> + 'a;

/// #9169: the way out of its place of a part that rests on others, for a crew of two: the feed in run backwards.
/// Along its length as it is seated, to either side, it is slid level off what bears it until it is clear, then
/// lowered into its carriers' hands; [`crate::assembly::fed`] admits it as the feed in from there, so the one who
/// would walk it in stands at its outer end and walks it out, and the one who would let it go takes hold again as
/// it comes within reach. `front` and `back` are the crew's ends where each stands now. Admitted only for a crew
/// standing where that feed in would have left it (within [`crate::assembly::PLACED`]); else the first one out of
/// place and where it stands, or None when the part is fed out from neither side. `lies_in`: the build on a floor of
/// which the part lies loose (#9142), when it is not in a place of one.
#[allow(clippy::too_many_arguments)]
fn feed_out(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    c: &Controller,
    town: &sim::walk::town::Town,
    (ground, lies_in): (Id, Option<Id>),
    part: Id,
    load: &Load,
    [(front, f), (_, k)]: [(Id, Vec3); 2],
    check: &TakeFrom,
) -> Result<Option<FedOut>, NotFed> {
    use crate::assembly::{Carrier, PLACED};
    // Why the first way tried is not one, for the refusal of a part with no way out at all.
    let mut why: Option<String> = None;
    let pose = (|| {
        let x =
            sim::ground::scene::xform_to(tree, tree.handle(part)?, tree.handle(ground)?).ok()?;
        let axis = load.lies_along(x.rot).ok()??;
        let m = x.rot.rotate(load.middle).ok()?;
        Some(([x.pos.x + m.x, x.pos.z + m.z], axis, x.pos.y))
    })();
    let Some((middle, axis, lies)) = pose else {
        return Ok(None);
    };
    let stands_in = || tree.node(tree.handle(part)?)?.parent();
    let Some(bay) = lies_in.or_else(stands_in) else {
        return Ok(None);
    };
    // #9142: one that lies on a floor is slid out as if it lay in the middle of it, wherever it does.
    let off_floor = lies_in.and_then(|plan| {
        let at = Vec3::new(middle[0], lies, middle[1]);
        let m = steps::lies_above::middle_of_floor(tree, (plan, ground), at)?;
        Some([m[0] - middle[0], m[1] - middle[1]])
    });
    let [lo, hi] = load.places();
    let at = |along: i64, y: i64| {
        let p = Load::stand_at(middle, axis, [along, 0]);
        Vec3::new(p[0], y, p[1])
    };
    let walkable =
        |body: Id, a: Vec3, b: Vec3| !c.carried(body) && way_is_ground(c, town, ground, body, a, b);
    let off =
        |a: Vec3, b: Vec3| (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt();
    // The nearest way to being in place: how far its crew is from it, who is told, and how many stand in place.
    // Nearest: the least to walk for those who hold it at its seat, then for all of them.
    let mut told: Option<((i128, i128), NoLift, usize)> = None;
    for (fv, kv) in [(at(hi, f.y), at(lo, k.y)), (at(lo, f.y), at(hi, k.y))] {
        let (t, slot) = match check((fv, kv)) {
            Ok(v) => v,
            Err(r) => {
                why.get_or_insert(format!("taken from its ends: {}: {}", r.name, r.detail));
                continue;
            }
        };
        let Ok(held) = load.held_at(slot.0, slot.1) else {
            continue;
        };
        let floor = t.to.0.y - held.carried;
        // What the feed in is judged against ([`bay_fixed`]), the part itself left out: it is the one that moves.
        let Some(fixed) = bay_fixed(tree, loads, ground, bay, part, floor) else {
            continue;
        };
        let fx = &fixed;
        // Each leg is swept as a way out of a place is (#8511): seated, the part touches what bears it, and what
        // it is seated in is not in its way.
        let Some((material, _)) = installed(tree, loads, ground, part) else {
            continue;
        };
        let material = material.seen_from(floor);
        let rest = t.from;
        let clear = |_: &Tree, a: (Vec3, replica::pose::Quat), b: (Vec3, replica::pose::Quat)| {
            let (place, hands) = if b == rest { (b, a) } else { (a, b) };
            match sim::assembly::straight(&material, &held, floor, place, hands)? {
                None => Ok(()),
                Some(_) => Err(crate::assembly::way_blocked(
                    None,
                    "would pass through what is installed on its way out",
                )
                .refusal),
            }
        };
        let bears =
            |_: &Tree, at| sim::activity::carry::node_bears(fx, &held, floor, at).unwrap_or(false);
        let walk = |_: &Tree, body: Id, a: Vec3, b: Vec3| {
            walkable(body, a, b) && walks_beside(&material, a, b, class_radius(c, body))
        };
        let radius = |b: Id| class_radius(c, b);
        // How far the floor's middle is from the part's, the way its crew faces.
        let off_middle = off_floor.map_or(0, |[x, z]| {
            let faces = t.from.1.rotate(Vec3::new(1 << 20, 0, 0));
            faces.map_or(0, |u| {
                let along = i128::from(x) * i128::from(u.x) + i128::from(z) * i128::from(u.z);
                i64::try_from(along >> 20).unwrap_or(0)
            })
        });
        for side in [1, -1] {
            let mut feed = crate::assembly::Feed::out(&held, &clear, &bears, &walk, &radius);
            feed.place = (feed.place + side * off_middle).max(-feed.half_length);
            let Some(p) = crate::assembly::fed_from_side(tree, t.from, t.to.0.y, &feed, side)
            else {
                why.get_or_insert(
                    "no place along its length is clear to slide it out to".to_owned(),
                );
                continue;
            };
            let start = (p, t.to.1);
            let (dx, dz) = (p.x - t.to.0.x, p.z - t.to.0.z);
            let from: Vec<Carrier> = t
                .carriers
                .iter()
                .map(|e| Carrier {
                    feet: Vec3::new(e.feet.x + dx, e.feet.y, e.feet.z + dz),
                    ..*e
                })
                .collect();
            let mut fed = match crate::assembly::fed(tree, &from, start, t.from, &feed) {
                Ok(fed) => fed,
                Err(r) => {
                    why.get_or_insert(format!("{}: {}", r.name, r.detail));
                    continue;
                }
            };
            // Where each stands as the way out starts: a walker at its walk's end, by the seated part; one who let
            // go where it stepped off the line, or on the line where it let go; any other where it stood.
            let mut missed: Option<(i128, NoLift)> = None;
            let (mut total, mut holders, mut placed) = (0, 0, 0);
            for e in &from {
                let here = if e.body == front { f } else { k };
                let walks = fed.walks.iter().position(|w| w.body == e.body);
                let aside = fed.asides.iter().position(|(w, _)| w.body == e.body);
                let (stands, also, what) = match (walks, aside) {
                    (Some(n), _) => (fed.walks[n].to, None, "holds the part where it is seated"),
                    (None, Some(n)) => (
                        fed.asides[n].0.to,
                        Some(e.feet),
                        "waits to take hold of the part as it comes out",
                    ),
                    (None, None) => (e.feet, None, "holds the part as it comes out"),
                };
                let d = also.map_or(off(here, stands), |a| off(here, stands).min(off(here, a)));
                if d <= i128::from(PLACED) {
                    // Its step back onto the line starts from where it stands.
                    if let Some(n) = aside {
                        fed.asides[n].0.to = here;
                    }
                    placed += 1;
                    continue;
                }
                total += d;
                if walks.is_some() {
                    holders += d;
                }
                let who = if e.body == front {
                    Holder::Front
                } else {
                    Holder::Back
                };
                missed.get_or_insert((
                    0,
                    NoLift::OffGrip(OffGrip {
                        name: "part.grip-out-of-reach",
                        words: format!(
                            "fed out, {} stands {} mm from where it {what}",
                            show(e.body),
                            d / 1000
                        ),
                        who,
                        to: [stands.x, stands.z],
                    }),
                ));
            }
            match missed {
                None => {
                    return Ok(Some(FedOut {
                        ends: (fv, kv),
                        fed,
                        start,
                    }));
                }
                Some((_, n)) => {
                    if told
                        .as_ref()
                        .is_none_or(|(least, ..)| (holders, total) < *least)
                    {
                        told = Some(((holders, total), n, placed));
                    }
                }
            }
        }
    }
    match (told, why) {
        (Some((_, n, placed)), _) => Err((Some(n), String::new(), placed)),
        (None, Some(why)) => Err((None, why, 0)),
        (None, None) => Ok(None),
    }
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

/// Shortest distance available in one actual controller step of the
/// proposed walks. A missing clock cannot certify the diagonal bound.
fn unseat_stride(dt: Option<Micros>, walks: &[crate::assembly::Walk]) -> Option<i128> {
    let speed = walks.iter().map(|w| w.speed).min()?;
    Some(i128::from(dt.filter(|t| *t > 0)?) * i128::from(speed) / 1_000_000)
}

/// #9353: an optional step can finish before the unseat commits. Check
/// both assigned hands for every combination of foot and load progress.
fn ends_reach(t: &crate::assembly::Taken, old: [(Id, Vec3); 2], stride: Option<i128>) -> bool {
    reach_leg(&t.carriers, old, stride, t.from, t.to)
}

fn reach_leg(
    carriers: &[crate::assembly::Carrier],
    old: [(Id, Vec3); 2],
    stride: Option<i128>,
    from: (Vec3, replica::pose::Quat),
    to: (Vec3, replica::pose::Quat),
) -> bool {
    if from.1 != to.1 {
        return false;
    }
    carriers.iter().all(|c| {
        let limit = i128::from(c.plan_reach()).pow(2);
        let start = old
            .iter()
            .find(|(body, _)| *body == c.body)
            .map_or(c.feet, |e| e.1);
        let feet = [start, c.feet];
        if feet.iter().any(|&feet| {
            [from, to].into_iter().any(|at| {
                crate::assembly::out_of_reach(&[crate::assembly::Carrier { feet, ..*c }], at)
                    .is_err()
            })
        }) {
            return false;
        }
        // Track::step_line truncates towards the starting point on each
        // tick. Both it and between stay within each coordinate's range.
        // The exact rectangle also admits stationary grips at the limit.
        c.hands.unwrap_or([c.grip; 2]).into_iter().all(|grip| {
            let Ok(g) = from.1.rotate(grip) else {
                return false;
            };
            let offsets = [
                (from.0, start),
                (from.0, c.feet),
                (to.0, start),
                (to.0, c.feet),
            ]
            .map(|(a, b)| {
                let x = (i128::from(a.x) + i128::from(g.x) - i128::from(b.x)).abs();
                let z = (i128::from(a.z) + i128::from(g.z) - i128::from(b.z)).abs();
                (x, z)
            });
            let (x, z) = offsets
                .iter()
                .fold((0i128, 0i128), |(u, v), &(x, z)| (u.max(x), v.max(z)));
            if x * x + z * z <= limit {
                return true;
            }
            // A diagonal's rectangle can include corners never visited.
            // Both exact lines give convex combinations of the four
            // offsets. between loses <1 µm per component. Each partial
            // end step adds <1 more, scaling previous error down.
            // Rounding costs <2 µm of distance per partial step.
            // Both endpoints reach the same point, so the walk spans
            // at most two reach radii. Axis-aligned walks need no bound.
            let steps = if start.x == c.feet.x || start.z == c.feet.z {
                0
            } else if let Some(step) = stride.filter(|v| *v > 2) {
                2 * i128::from(c.plan_reach()) / (step - 2)
            } else {
                return false;
            };
            let margin = steps + i128::from(from.0.x != to.0.x && from.0.z != to.0.z);
            offsets
                .into_iter()
                .all(|(x, z)| (x + margin).pow(2) + (z + margin).pow(2) <= limit)
        })
    })
}

/// The way of a seated part out of its place into its crew's hands, judged before anything is written (#8511,
/// `sim::assembly`): `taken` as the unseat would take it, the part held at `slot` in its crew's node. Its track is
/// swept against the ground's boxes and every other part seated in its assembly; the one reach test is
/// [`crate::assembly::out_of_reach`]. With no clear way the unseat is refused `part.way-blocked`, naming the part of
/// its own assembly it would meet (the assembly the asker's crew is working on) or where the box is, and the part
/// keeps its seat and its joins. `next` is the crew's leave, which is always answered. Returns the track: one leg is
/// the take's own straight track, more are run by [`crate::assembly::Assembly::withdraw`] once the take is committed.
/// #9169: the first carrier of `taken` who does not reach its grip on the plan where the part is seated (the crew's
/// node at `taken.from`), with where it stands to reach it: on its own line to that grip, [`PLACED`] inside the reach.
fn off_seat(taken: &crate::assembly::Taken, front: Id, back: Id) -> Option<(Id, OffGrip)> {
    let node = taken.from;
    for c in &taken.carriers {
        let mut far: Option<(i128, [i64; 2])> = None;
        for h in c.hands.unwrap_or([c.grip; 2]) {
            let g = node.1.rotate(h).ok()?;
            let p = [node.0.x + g.x, node.0.z + g.z];
            let off =
                (i128::from(p[0] - c.feet.x).pow(2) + i128::from(p[1] - c.feet.z).pow(2)).isqrt();
            if far.is_none_or(|f| off > f.0) {
                far = Some((off, p));
            }
        }
        let (off, grip) = far?;
        if off <= i128::from(c.plan_reach()) {
            continue;
        }
        let near = i128::from(c.plan_reach() - crate::assembly::PLACED);
        let k = |g: i64, f: i64| g + (i128::from(f - g) * near / off) as i64;
        let who = if c.body == front {
            Holder::Front
        } else if c.body == back {
            Holder::Back
        } else {
            Holder::Side(c.body)
        };
        return Some((
            c.body,
            OffGrip {
                name: "part.grip-out-of-reach",
                words: format!(
                    "{} stands {} mm from its grip at ({}, {}) mm where the part is seated; at most {} mm",
                    show(c.body),
                    off / 1000,
                    grip[0] / 1000,
                    grip[1] / 1000,
                    c.plan_reach() / 1000,
                ),
                who,
                to: [k(grip[0], c.feet.x), k(grip[1], c.feet.z)],
            },
        ));
    }
    None
}

fn way_out(
    tree: &Tree,
    loads: &BTreeMap<String, Load>,
    ground: Id,
    (crew, part): (Id, Id),
    load: &Load,
    taken: &crate::assembly::Taken,
    (slot, joined_take): ((Vec3, replica::pose::Quat), bool),
) -> R<sim::assembly::Way> {
    let held = load.held_at(slot.0, slot.1)?;
    let floor = taken.to.0.y - held.carried;
    let (fixed, parts) = installed(tree, loads, ground, part)
        .ok_or_else(|| refusal("carry-geometry", show(ground)))?;
    let fixed = fixed.seen_from(floor);
    let fixed = &*fixed;
    let reach = |at| crate::assembly::out_of_reach(&taken.carriers, at);
    let ask = sim::assembly::Ask {
        fixed,
        load: &held,
        floor,
        place: taken.from,
        hands: taken.to,
        // #6152: held straight over or under where it sat, off its carriers' middle, as a take holds a part.
        held: Some(Carry::straight_up(taken.from, taken.to)),
        reach: &reach,
    };
    let blocked = match sim::assembly::out(&ask) {
        // A planned way out (more than one leg, or held off its carriers' middle) has not yet run on a served world:
        // until it has (#9169) it is taken only where the world refuses; elsewhere the part goes straight, as before,
        // and the world says so.
        // A joined crew's part takes it: nobody asked for a straight one.
        Ok(way)
            if (way.legs.len() > 1 || way.held)
                && !joined_take
                && !crate::assembly::way_refuses() =>
        {
            let words = match way.held {
                true => {
                    "goes straight: its way out held off its carriers' middle is not taken here"
                }
                false => {
                    "goes straight: its planned way out over what is in the way is not taken here"
                }
            };
            crate::assembly::way_unclear("out", part, words);
            return Ok(sim::assembly::Way {
                legs: vec![taken.to],
                held: false,
            });
        }
        Ok(way) => return Ok(way),
        Err(b) => *b,
    };
    let other = blocked
        .reach
        .as_ref()
        .or(blocked.pose.as_ref())
        .map(|r| r.detail.clone());
    let words = match (blocked.met, blocked.reach, blocked.pose) {
        (Some((k, at)), _, _) => format!(
            "would pass through {} on its way out, {}",
            met_words(
                fixed,
                &Material {
                    tree,
                    loads,
                    ground,
                    floor,
                    parts: &parts,
                },
                k
            ),
            undersides(&held, floor, at, taken.from)
        ),
        (None, Some(r), _) | (None, None, Some(r)) => r.detail,
        (None, None, None) => "has no way out".to_owned(),
    };
    // What stopped the other tracks, after what the straight one would pass through.
    let words = match (words.starts_with("would pass through"), other) {
        (true, Some(other)) => format!("{words}; by another way: {other}"),
        _ => words,
    };
    // Until a part can be fed out with its crew walking beside it ([`crate::assembly::way_refuses`]): as before,
    // straight, and the world says so.
    if !joined_take && !crate::assembly::way_refuses() {
        crate::assembly::way_unclear("out", part, &words);
        return Ok(sim::assembly::Way {
            legs: vec![taken.to],
            held: false,
        });
    }
    let words = format!("{} {words}; next: carry leave {}", show(part), show(crew));
    Err(crate::assembly::way_blocked(None, words).refusal)
}

/// How far apart two carriers stand along the ground, µm.
fn apart(f: Vec3, k: Vec3) -> i64 {
    let (dx, dz) = (i128::from(f.x - k.x), i128::from(f.z - k.z));
    i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX)
}

/// A straight segment stays inside each fixed hand's reach disc if both
/// ends do. A detour round the end must also pass at its bend.
fn stance_reaches(feet: Vec3, line: &[Vec3], hands: [Vec3; 2]) -> bool {
    std::iter::once(&feet).chain(line).all(|&p| {
        hands.iter().all(|h| {
            let dx = i128::from(p.x) - i128::from(h.x);
            let dz = i128::from(p.z) - i128::from(h.z);
            dx * dx + dz * dz <= i128::from(sim::activity::carry::GRIP_REACH).pow(2)
        })
    })
}

/// Turns each body of `turn` that stands to face the middle of `members` (#423): `middle` when the world set it (an
/// activity with places: the node its members stand on and the point there), else the middle of where its members
/// are in its own frame: itself, each standing on its floor, and each seated where it sits (on the level: its place as
/// [`sim::setdown::body_on`] has it, the slot's point from the thing or its entry `points`; #8844, never the thing's
/// origin; one whose place is not known, a thing on its own course or no point anywhere, is left out).
/// With two members that middle lies the way the other is, so two face each other. Its facing input, set by a driver
/// of its legs as a walk's end sets it (`Bodies::turn_to`). A seated body keeps its seat's facing; one with no other
/// member to face, within [`sim::controller::FACE_NEAR`] of the middle, or whose legs something else drives (a walk,
/// a follow, settled on the ground: [`crate::bodies::turn_free`]) keeps its facing.
fn face_middle(
    c: &mut Controller,
    tree: &Tree,
    turn: &[Id],
    members: &[Id],
    middle: Option<(Id, Vec3)>,
    (points, now): (&sim::setdown::Points, Micros),
) {
    for &body in turn {
        let Some(m) = c.body(body).filter(|m| m.pose.frame.slot.is_none()) else {
            continue;
        };
        let (node, at, frame) = (
            sim::index::place_of(m).0,
            m.pose.position,
            m.pose.frame.node,
        );
        let to = match middle {
            Some((n, p)) => (n == node).then_some(p),
            None => {
                let pts: Vec<Vec3> = members
                    .iter()
                    .filter_map(|&o| {
                        let b = c.body(o)?;
                        if b.pose.frame.slot.is_some() {
                            let f = b.pose.frame;
                            if sim::setdown::carried_away(tree, f, now) {
                                return None;
                            }
                            let at = sim::setdown::body_on(tree, f, b.pose.position, points, now)
                                .ok()?;
                            replica::select::point_in(tree, f.node, at, frame).ok()
                        } else {
                            (sim::index::place_of(b).0 == node).then_some(b.pose.position)
                        }
                    })
                    .collect();
                let n = i128::try_from(pts.len()).unwrap_or(1);
                let sum = pts.iter().fold((0i128, 0i128), |s, p| {
                    (s.0 + i128::from(p.x), s.1 + i128::from(p.z))
                });
                (pts.len() > 1).then(|| {
                    let mean = |v: i128| i64::try_from(v / n).unwrap_or(0);
                    Vec3::new(mean(sum.0), at.y, mean(sum.1))
                })
            }
        };
        if let Some(facing) = to.and_then(|to| sim::controller::facing_toward(at, to)) {
            crate::bodies::turn_free(c, body, facing);
        }
    }
}

/// Turns each of `carriers` to face where it holds its crew's load, the crew's node at `node` (#5067: a carrier who
/// walked up from the side lifted with its back to the load, and one who walked on with it stood turned the way it
/// had walked). Its body's own turn: the facing input the mover turns a body to, set by the world's own rule
/// (`Controller::face`), so it holds whatever drives its legs, through a walk and at every stop. One standing on its
/// hold keeps its facing (`sim::controller::facing_toward`).
fn face_holds(
    c: &mut Controller,
    carriers: &[crate::assembly::Carrier],
    node: (Vec3, replica::pose::Quat),
) {
    for k in carriers {
        let Ok(g) = node.1.rotate(k.grip) else {
            continue;
        };
        let to = Vec3::new(node.0.x + g.x, k.feet.y, node.0.z + g.z);
        if let Some(facing) = sim::controller::facing_toward(k.feet, to) {
            let _ = c.face(k.body, facing);
        }
    }
}

/// Where the controller has a body: the node it stands on and its position there.
/// The holders crew `activity`'s kept hold stands for ([`sim::structure::F_KEPT`]), 0 with none.
fn kept_of(tree: &Tree, activity: Id) -> u64 {
    tree.handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| match n.fields().get(&sim::structure::F_KEPT) {
            Some(Value::Uint(k)) => Some(*k),
            _ => None,
        })
        .unwrap_or(0)
}

/// Each of `carriers` with the hands its grip takes (#8800).
fn needs(carriers: &[crate::assembly::Carrier]) -> impl Iterator<Item = (Id, usize)> + '_ {
    carriers.iter().map(|h| (h.body, h.needs()))
}

/// `hands-full` for the first of `carriers` without the hands free that its grip of `load` takes
/// ([`sim::slots::hands::free_for_grip`], #8800).
fn hands_free(
    c: &Controller,
    tree: &Tree,
    rules: &Rules,
    load: Id,
    carriers: impl Iterator<Item = (Id, usize)>,
) -> R<()> {
    for (body, need) in carriers {
        if let Some(claims) = c.claims(body) {
            let all = sim::slots::hands::hands(claims.family());
            sim::slots::hands::free_for_grip(tree, rules, body, &all, need, load)?;
        }
    }
    Ok(())
}

/// #9131: the most hands a grip of `load` may need for `body` to take it as it stands now: 2, 1, or 0 with none free
/// ([`hands_free`]: on what its hands hold, or on another crew's load).
fn spare_hands(c: &Controller, tree: &Tree, rules: &Rules, load: Id, body: Id) -> usize {
    [2, 1]
        .into_iter()
        .find(|n| hands_free(c, tree, rules, load, std::iter::once((body, *n))).is_ok())
        .unwrap_or(0)
}

/// #9096 (R107): crew `activity`'s `members` with the holders of the load its holds are on first, each at the end its
/// hold has ([`grips::holders_first`]): its front and back as every step reads them. With no holds, as they joined.
pub(crate) fn by_holders(
    tree: &Tree,
    activity: Id,
    members: &[replica::activity::Member],
) -> Vec<replica::activity::Member> {
    let holds = holds_on(tree, activity);
    let bodies: Vec<Id> = members.iter().map(|m| m.body).collect();
    let Some(load) = holds.as_ref().map(|h| h.load) else {
        return members.to_vec();
    };
    grips::holders_first(&bodies, holds.as_ref(), load)
        .into_iter()
        .filter_map(|b| members.iter().find(|m| m.body == b).cloned())
        .collect()
}

/// #9096: the members of crew `activity` whose hands are on `part`, by its holds as B18 reads them
/// ([`grips::holders_of`]); `None` when it has said no holds.
fn holders_on(tree: &Tree, activity: Id, part: Id) -> Option<BTreeSet<Id>> {
    grips::holders_of(holds_on(tree, activity).as_ref(), part)
}

/// Whether crew `activity` carries a load: lifted, or its lift or landing being written (#7128).
fn carrying<V, W, X>(
    carries: &BTreeMap<Id, V>,
    commits: &BTreeMap<Id, W>,
    landings: &BTreeMap<Id, X>,
    activity: Id,
) -> bool {
    carries.contains_key(&activity)
        || commits.contains_key(&activity)
        || landings.contains_key(&activity)
}

/// Where `body` is for a join's reach (E106): the floor it is on and its point there (x, z µm). One standing is where it
/// stands (`sim::index::place_of`); one resting in a seat or a standing slot is at its seat's slot point, on the floor
/// the seat stands on (its place's `floor`). A seat that moves (a ride, a boat) is not where it was placed: one riding
/// in it is read in the ride's frame, as before E106.
pub(crate) fn join_place(c: &Controller, slots: &Slots, body: Id) -> Option<(Id, [i64; 2])> {
    let m = c.body(body)?;
    let held = slots
        .held_place(body)
        .filter(|p| m.pose.support == replica::pose::Support::Slot && !slots.moves(p.thing));
    Some(match held {
        Some(p) => (p.floor, [p.point.x, p.point.z]),
        None => sim::index::place_of(m),
    })
}

/// How `body` rests in a place it has to get up from before it plays `role` of `kind` (#11933), "sitting" or "lying down";
/// None for one on its feet, and where the role is played from there. A move of the role takes the legs that place holds
/// (it would be refused when it begins, `sim::moves::legs_left`), or the kind pairs its members, who reach each other
/// only from the places they walk to.
fn gets_up_for(
    (c, slots): (&Controller, &Slots),
    (library, tree): (&[Move], &Tree),
    (kind, role): (&ActivityKind, &replica::activity::Role),
    body: Id,
) -> Option<&'static str> {
    use sim::controller::Stance;
    let rests = c.body(body)?.pose.support == replica::pose::Support::Slot;
    let stance = slots.stance(body).filter(|_| rests);
    let how = match stance? {
        Stance::Sit => "sitting",
        Stance::Lie => "lying down",
        Stance::Stand => return None,
    };
    let held = |mv: &Name| {
        sim::moves::named(library, tree, mv).is_some_and(|m| {
            sim::moves::takes_legs(&m) && !sim::moves::legs_left(&m, rests, stance)
        })
    };
    (kind.paired().is_some() || role.moves().any(held)).then_some(how)
}

/// The refusal of who has to get up first ([`gets_up_for`]): said to the one who rests, or (`other`) of the one who does.
fn not_standing(how: &str, other: bool) -> Refusal {
    refusal(
        "together.not-standing",
        match other {
            true => format!("they are {how}; ask them to stand up first"),
            false => format!("you are {how}; stand up first; next: stand"),
        },
    )
}

/// How far apart two points of one floor are on the plan (x, z µm).
fn plan_gap(a: [i64; 2], b: [i64; 2]) -> i128 {
    let (dx, dz) = (
        i128::from(b[0]) - i128::from(a[0]),
        i128::from(b[1]) - i128::from(a[1]),
    );
    (dx * dx + dz * dz).isqrt()
}

/// The assembly an activity works on, for a join's reach (#9184): the activity's own node is on it, and the structure
/// rule reads its kind as an assembly's. Its places are its slots' points, filled or open, on the floor it stands on.
struct WorkSite {
    id: Id,
    /// The nearest node above it a body stands on.
    floor: Id,
    /// Each place's point in `floor`'s frame, µm.
    places: Vec<Vec3>,
}

impl WorkSite {
    /// `activity`'s, or None when it works on none, or on one with no place on a floor. One walk up to the floor and
    /// one pass over the assembly's slots.
    fn of(
        tree: &Tree,
        asm: Option<&crate::assembly::Assembly>,
        town: &sim::walk::town::Town,
        activity: Id,
    ) -> Option<WorkSite> {
        WorkSite::at(
            tree,
            asm,
            town,
            tree.node(tree.handle(activity)?)?.parent()?,
        )
    }

    /// Assembly `id`'s own (#9242).
    fn at(
        tree: &Tree,
        asm: Option<&crate::assembly::Assembly>,
        town: &sim::walk::town::Town,
        id: Id,
    ) -> Option<WorkSite> {
        let h = tree.handle(id)?;
        let n = tree.node(h)?;
        asm.filter(|a| a.is_assembly(n.kind().as_str()))?;
        let mut floor = n.parent()?;
        while !town.surfaces.contains_key(&floor) {
            floor = tree.node(tree.handle(floor)?)?.parent()?;
        }
        let places: Vec<Vec3> = sim::ground::scene::slot_points(tree, h, tree.handle(floor)?)
            .ok()?
            .into_iter()
            .map(|(_, p)| p)
            .collect();
        (!places.is_empty()).then_some(WorkSite { id, floor, places })
    }

    /// The place nearest the point `p` of the floor (x, z µm) on the plan, and how far it is; the first listed of two.
    fn nearest(&self, p: [i64; 2]) -> Option<(i128, Vec3)> {
        self.places
            .iter()
            .map(|q| (plan_gap([q.x, q.z], p), *q))
            .min_by_key(|(d, _)| *d)
    }

    /// How far one standing at `(on, p)` is from the nearest place, µm: 0 on a part of the assembly itself (a floor laid
    /// in it), None on any other floor than the assembly's.
    fn gap(&self, tree: &Tree, (on, p): (Id, [i64; 2])) -> Option<i128> {
        if on == self.floor {
            return self.nearest(p).map(|(d, _)| d);
        }
        let mut at = on;
        while at != self.id {
            at = tree.node(tree.handle(at)?)?.parent()?;
        }
        Some(0)
    }

    /// Where `body`, at `from`, may stand to join within `most` µm of a place: round the place nearest it, on the side
    /// it comes from first, half of `most` off, then nearer and farther; where a walk of its own may end
    /// ([`sim::walk::town::Town::walk_spot`]) and nobody stands now; clear of `ways` where there is such a place. None
    /// when no place is found.
    fn stand(
        &self,
        town: &sim::walk::town::Town,
        c: &Controller,
        body: Id,
        from: Option<(Id, [i64; 2])>,
        most: i64,
        ways: &[steps::Way],
    ) -> Option<Stand> {
        /// The eighths of `most` tried, in order: at least a quarter of it is left for a walk that ends short.
        const EIGHTHS: [i64; 6] = [4, 3, 5, 2, 6, 1];
        let here = from.filter(|f| f.0 == self.floor).map(|f| f.1);
        let (gap, near) = match here {
            Some(p) => self.nearest(p)?,
            None => (0, *self.places.first()?),
        };
        let look = |ways: &[steps::Way]| {
            let look = Look::new(
                self,
                town,
                c,
                body,
                here,
                ([near.x, near.z], gap),
                ways,
                &[],
            )?;
            EIGHTHS.iter().find_map(|k| look.at(most / 8 * k, &ROUND))
        };
        // #9242: clear of the work first, for whoever joins last or stays apart waits there; else as near as it must be.
        let at = look(ways).or_else(|| look(&[]))?;
        Some(Stand {
            on: self.floor,
            at: [at.x, at.y, at.z],
            again: true,
            carried: false,
        })
    }

    /// What one who doesn't work on it stands clear of (#9242): its places, filled or open, and the loose parts they take
    /// ([`steps::loose_ways`]).
    fn ways(&self, of: (&Rules, &BTreeMap<String, Load>), tree: &Tree) -> Option<Vec<steps::Way>> {
        let mut ways = (self.places.iter())
            .map(|p| ([*p, *p], steps::STEP_CLEAR_WORK))
            .collect();
        steps::loose_ways(of, tree, self.id, self.floor, None, &mut ways)?;
        Some(ways)
    }

    /// Where `body` may stand beside it, clear of `ways` and of the points `taken` (#9242): out from the middle of its
    /// places, the nearest such point on the side the body comes from, else the nearest on any other, where a walk of
    /// its own may end and nobody stands now, within [`steps::STEP_CLEAR_MOST`] of that middle, then within
    /// [`steps::STEP_CLEAR_FAR`]. With all of that taken it is sent into the crowd, still clear of `ways`: its walk ends
    /// as near as they let it. None where no ground is clear of them.
    fn aside(
        &self,
        town: &sim::walk::town::Town,
        c: &Controller,
        body: Id,
        ways: &[steps::Way],
        taken: &[(Id, [i64; 2])],
    ) -> Option<Vec3> {
        let n = i64::try_from(self.places.len()).ok().filter(|n| *n > 0)?;
        let mean = |of: fn(&Vec3) -> i64| self.places.iter().map(|p| of(p) / n).sum::<i64>();
        let middle = [mean(|p| p.x), mean(|p| p.z)];
        let here = Some(sim::index::place_of(c.body(body)?)).filter(|(on, _)| *on == self.floor);
        let here = here.map(|(_, p)| p);
        let gap = here.map_or(0, |p| plan_gap(middle, p));
        let mut look = Look::new(self, town, c, body, here, (middle, gap), ways, taken)?;
        let (ahead, round) = ROUND.split_at(5);
        let rings = |to: i64| to / steps::STEP_CLEAR_PITCH;
        let find = |look: &Look<'_>, of: std::ops::RangeInclusive<i64>| {
            [ahead, round].into_iter().find_map(|side| {
                (of.clone()).find_map(|k| look.at(k * steps::STEP_CLEAR_PITCH, side))
            })
        };
        let (near, far) = (rings(steps::STEP_CLEAR_MOST), rings(steps::STEP_CLEAR_FAR));
        find(&look, 0..=near)
            .or_else(|| find(&look, near + 1..=far))
            .or_else(|| {
                look.taken.clear();
                find(&look, 0..=near)
            })
    }
}

/// Sixteen ways round, the nearest to straight first: (cos, sin) in thousandths.
const ROUND: [(i64, i64); 16] = [
    (1000, 0),
    (924, 383),
    (924, -383),
    (707, 707),
    (707, -707),
    (383, 924),
    (383, -924),
    (0, 1000),
    (0, -1000),
    (-383, 924),
    (-383, -924),
    (-707, 707),
    (-707, -707),
    (-924, 383),
    (-924, -383),
    (-1000, 0),
];

/// A look round a point of an assembly's floor for ground `body` may be sent to stand on ([`WorkSite`]).
struct Look<'a> {
    town: &'a sim::walk::town::Town,
    body: &'a sim::mover::Body,
    floor: Id,
    from: [i64; 2],
    /// The unit way from there to the body, in millionths; along the floor's x when there is none.
    way: (i64, i64),
    /// The height to look for ground at: the body's own on its floor, else the lowest place's.
    level: i64,
    /// What it is to stand clear of, and how much farther from it than that says: its own room.
    ways: &'a [steps::Way],
    more: i64,
    /// Where others stand on that floor, or are sent to.
    taken: Vec<[i64; 2]>,
}

impl<'a> Look<'a> {
    /// Round `from`, which is `gap` from where the body stands, at `here` on that floor.
    #[allow(clippy::too_many_arguments)]
    fn new(
        site: &WorkSite,
        town: &'a sim::walk::town::Town,
        c: &'a Controller,
        id: Id,
        here: Option<[i64; 2]>,
        (from, gap): ([i64; 2], i128),
        ways: &'a [steps::Way],
        taken: &[(Id, [i64; 2])],
    ) -> Option<Self> {
        let way = match here {
            Some(p) if gap > 0 => {
                let unit = |to: i64, at: i64| {
                    i64::try_from((i128::from(to) - i128::from(at)) * 1_000_000 / gap).ok()
                };
                (unit(p[0], from[0])?, unit(p[1], from[1])?)
            }
            _ => (1_000_000, 0),
        };
        let body = c.body(id)?;
        let level = match here.and_then(|_| feet(body)) {
            Some(f) if body.pose.frame.node == site.floor => f.y,
            _ => site.places.iter().map(|p| p.y).min()?,
        };
        let others = (c.bodies().filter(|b| b.id != id)).map(sim::index::place_of);
        let others = others.chain(taken.iter().copied());
        Some(Look {
            town,
            body,
            floor: site.floor,
            from,
            way,
            level,
            ways,
            more: class_radius(c, id) * 1000 + steps::STEP_CLEAR_MORE,
            taken: (others.filter(|(on, _)| *on == site.floor))
                .map(|(_, p)| p)
                .collect(),
        })
    }

    /// The first point `r` from there, one of `round` after the other, that is clear and where a walk of the body's own
    /// may end ([`sim::walk::town::Town::walk_spot`]).
    fn at(&self, r: i64, round: &[(i64, i64)]) -> Option<Vec3> {
        // More than this from each of them, as squares: asked of many points and many bodies.
        let room = i128::from(2 * replica::kinds::sizes::Size::Large.radius_mm() * 1000 + 1);
        let apart = |t: &[i64; 2], p: Vec3| {
            let (dx, dz) = (
                i128::from(t[0]) - i128::from(p.x),
                i128::from(t[1]) - i128::from(p.z),
            );
            dx * dx + dz * dz >= room * room
        };
        let way = self.way;
        round.iter().find_map(|(cos, sin)| {
            let (x, z) = (way.0 * cos - way.1 * sin, way.0 * sin + way.1 * cos);
            let off = |u: i64| i64::try_from(i128::from(u) * i128::from(r) / 1_000_000_000).ok();
            let p = Vec3::new(
                self.from[0].checked_add(off(x)?)?,
                self.level,
                self.from[1].checked_add(off(z)?)?,
            );
            let clear = self.clear(p) && self.taken.iter().all(|t| apart(t, p));
            clear
                .then(|| self.town.walk_spot(self.body, self.floor, p))
                .flatten()
        })
    }

    /// Whether `p` is clear of all it is to stand clear of.
    fn clear(&self, p: Vec3) -> bool {
        (self.ways.iter()).all(|(w, by)| steps::clear_of_way(p, *w, by + self.more))
    }
}

/// Where a carry with no sample is found, for [`Carry::release`]: the node's pose, and its carriers' floor when known.
pub(crate) type Here = ((Vec3, replica::pose::Quat), Option<i64>);

/// Count only an automatic stop on the way. A recovered carry has an explicit
/// landing pose. A Soul's request (including a departure) has its own cause.
fn interrupted_delivery(why: &str, by: Option<(Id, Id)>, here: Option<Here>) -> bool {
    by.is_none() && here.is_none() && matches!(why, "souls:carry-blocked" | "souls:carriers-apart")
}

/// The bodies outside `holders` that stand inside `outline` (a load's on the plan, in `ground`'s frame), each by its
/// own class's radius (#7129: where a load would land on a body that does not hold it): those on `ground`, and (#9122)
/// those on another node that stand there beside the carriers' floor at `level` ([`beside_in`]: just inside a doorway),
/// each read in `ground`'s frame, one in a place where the thing's entry puts it too (#9224, `places`).
fn under(
    c: &Controller,
    tree: &Tree,
    on: (Id, i64),
    outline: &sim::activity::carry::Quad,
    holders: &[Id],
    places: carry_room::PlacesNow<'_>,
) -> BTreeSet<Id> {
    let on = (&Onto::with_places(on.0, places), on.1);
    c.ids()
        .filter(|id| !holders.contains(id))
        .filter(|id| {
            let Some(p) = beside_in(tree, c, on, *id) else {
                return false;
            };
            let r = c
                .build(*id)
                .map_or(sim::ground::HUMAN_RADIUS, |b| b.size.radius_mm())
                * 1000;
            stands_in(outline, p, r)
        })
        .collect()
}

/// Whether a body of radius `r` at `p` (µm) stands inside `outline`.
fn stands_in(outline: &sim::activity::carry::Quad, p: [i64; 2], r: i64) -> bool {
    let square = [
        [p[0] - r, p[1] - r],
        [p[0] + r, p[1] - r],
        [p[0] + r, p[1] + r],
        [p[0] - r, p[1] + r],
    ];
    sim::activity::carry::overlap(outline, &square)
}

/// Where side carrier `body` is among `carry`'s sides when the carry goes on without it (0.135 C5): its load's crew is
/// still there with it gone. None for a front or back, or a side the load cannot do without.
fn side_goes_on(carry: &Carry, body: Id) -> Option<usize> {
    carry
        .sides
        .iter()
        .position(|(b, _)| *b == body)
        .filter(|_| (carry.sides.len() + 1) as u64 >= carry.load.crew)
}

fn for_ends(load: Load, c: &Controller, front: Id, back: Id) -> R<Load> {
    load.for_ends(
        [front, back].map(|b| c.build(b).unwrap_or(replica::kinds::sizes::Build::STANDARD)),
    )
}

/// Carry geometry uses the supporting surface in the body's own frame. A floating root rides above it.
fn feet(m: &sim::mover::Body) -> Option<Vec3> {
    let mut at = m.pose.position;
    if let replica::pose::Support::Surface { height, .. } = m.pose.support {
        at.y = at.y.checked_sub(height)?;
    }
    Some(at)
}

/// #8833: a crew's refusal as its asker is answered it. A carrier out of reach of its grip ([`OffGrip`]) is told
/// where to stand in the words, as before, and as a fact too, the place on the floor the crew stands on (`ground`)
/// at that carrier's own height, when the carrier is the one that asks: `asker`, its body and the open ground, on
/// which the words give the plan alone. Another member's place is no step of the asker's, so it stays words. The
/// ends and the sides are each carrier's body and where it stands; `about` is the load.
fn grip_told(
    n: NoLift,
    ground: Id,
    ((front, f), (back, k)): ((Id, Vec3), (Id, Vec3)),
    sides: &[(Id, Vec3)],
    about: Id,
    asker: Option<(Id, Id)>,
) -> Told {
    let o = match n {
        NoLift::Refused(r) => return Told::from(r),
        NoLift::OffGrip(o) => o,
    };
    let (who, y) = match o.who {
        Holder::Front => (front, f.y),
        Holder::Back => (back, k.y),
        Holder::Side(b) => (b, sides.iter().find(|s| s.0 == b).map_or(f.y, |s| s.1.y)),
    };
    let stand = Stand {
        on: ground,
        at: [o.to[0], y, o.to[1]],
        again: true,
        carried: false,
    };
    let open = asker.is_none_or(|(_, open)| open == ground);
    let told = Told::at(
        o.name,
        &format!("{}; next: ", o.words),
        (stand, open),
        "",
        "stand nearer to that grip, then ask again",
        Some(about),
    );
    if asker.is_some_and(|(body, _)| body == who) {
        told
    } else {
        // The words alone, as before, with no hiding check: safe only because a grip is measured only on a load that
        // is a child of the floor its carriers stand on (the lift refuses any other first, naming no place).
        Told::from(told.refusal)
    }
}

fn stands(c: &Controller, body: Id) -> R<(Id, Vec3)> {
    c.body(body)
        .and_then(|m| Some((sim::index::place_of(m).0, feet(m)?)))
        .ok_or_else(|| refusal("body-unknown", show(body)))
}

/// #9123: whether crew `activity`'s member may step from `was` to `next` onto node `to` with its load: `to` is a floor
/// a carry may work on (one that stays put, [`one_floor`]) and the step keeps the member level with its crew (within
/// [`STEP_LEVEL`] of where it stood, read in the carry's frame): a doorway's threshold, not a lift's cabin or a drop.
fn may_cross(
    tree: &Tree,
    carry: &Carry,
    activity: Id,
    step: Option<[sim::mover::Body; 2]>,
    to: Id,
) -> bool {
    let level = |m: &sim::mover::Body| feet_on(tree, carry.ground, m).map(|p| p.y);
    one_floor(tree, activity, to, Some(to)).is_ok()
        && step
            .and_then(|[was, next]| Some((level(&was)? - level(&next)?).abs() <= STEP_LEVEL))
            .unwrap_or(false)
}

/// The most a member's step onto another floor may raise or lower it, µm (#9123, [`may_cross`]).
const STEP_LEVEL: i64 = 250_000;

/// #9123: the floor carry `carry` is handed over to now, if any: the one node every one of `bodies` (its carriers and
/// its sides) stands on, when that is not the floor it works on, a carry may work there ([`one_floor`]) and the node
/// is on no track of a lift or a set-down with no step unwritten.
fn handed_to(tree: &Tree, c: &Controller, carry: &Carry, bodies: &[Id]) -> Option<Id> {
    let mut on = bodies
        .iter()
        .map(|b| c.body(*b).map(|m| sim::index::place_of(m).0));
    let to = on.next()??;
    let all = on.all(|n| n == Some(to));
    (all && to != carry.ground
        && carry.hoist.is_none()
        && carry.staged.is_none()
        && one_floor(tree, carry.activity, to, Some(to)).is_ok())
    .then_some(to)
}

/// #9122: where body `m` stands, said in `ground`'s frame, whatever node it stands on: one on `ground` as [`feet`]
/// has it; one on another node (through a doorway, on another floor, in a place of a thing) carried from that node's
/// frame into `ground`'s. A carry reads every body so, its members and the bodies round it: positions of two nodes are
/// never compared as they are written. None for a body with no feet or whose node is not in `ground`'s tree.
///
/// A body in a slot is read at its slot's point plus its own, the slot's turn left out: right only for a slot that
/// is not turned against its node.
fn feet_on(tree: &Tree, ground: Id, m: &sim::mover::Body) -> Option<Vec3> {
    feet_in(tree, &Onto::of(ground), m)
}

/// A ground and its move to the root, built once at the first body read on another node: for a call that reads many
/// bodies in one ground's frame ([`feet_in`]).
struct Onto<'a> {
    ground: Id,
    at: std::cell::OnceCell<Option<sim::ground::scene::Xform>>,
    /// #9224: how a body in a place is placed ([`carry_room::place_now`]); none for a reader of a crew's own carriers,
    /// who stand, and of bodies in no place.
    places: Option<carry_room::PlacesNow<'a>>,
}

impl<'a> Onto<'a> {
    /// For the crew's own carriers and bodies in no place: one in a place is read at the point its thing lists.
    fn of(ground: Id) -> Self {
        Onto {
            ground,
            at: std::cell::OnceCell::new(),
            places: None,
        }
    }

    /// For the bodies round a carry, some of them seated (#9224).
    fn with_places(ground: Id, places: carry_room::PlacesNow<'a>) -> Self {
        Onto {
            places: Some(places),
            ..Onto::of(ground)
        }
    }
}

/// [`feet_on`] in `on`'s ground, its move to the root built once for every body read through the same `on`.
fn feet_in(tree: &Tree, on: &Onto<'_>, m: &sim::mover::Body) -> Option<Vec3> {
    point_in(tree, on, m, feet(m)?)
}

/// Point `p` of the frame body `m` is written in, said in `on`'s ground ([`feet_on`], for a reader that compares
/// poses as they are written, a floating root's height included).
fn point_in(tree: &Tree, on: &Onto<'_>, m: &sim::mover::Body, p: Vec3) -> Option<Vec3> {
    let ground = on.ground;
    if sim::index::place_of(m).0 == ground {
        return Some(p);
    }
    let frame = m.pose.frame;
    let p = match frame.slot {
        Some(slot) => {
            let at = match on.places {
                Some(s) => carry_room::place_now(tree, frame, Some(s.points), s.now)?,
                None => sim::ground::scene::slot_point(tree, tree.handle(frame.node)?, slot)?,
            };
            p.plus(at).ok()?
        }
        None => p,
    };
    let read = || sim::ground::scene::xform_to(tree, tree.handle(ground)?, tree.root()).ok();
    let at = on.at.get_or_init(read);
    crate::swing::into(tree, frame.node, p, at.as_ref()?)
}

/// [`feet_on`] for the body `body` of `c`, `body-unknown` when it has none or cannot be read there.
fn stands_on(tree: &Tree, c: &Controller, ground: Id, body: Id) -> R<Vec3> {
    c.body(body)
        .and_then(|m| feet_on(tree, ground, m))
        .ok_or_else(|| refusal("body-unknown", show(body)))
}

/// How far a member of `kind` steps to its place, µm: as far as its moves at another member reach (0.134 T1), the
/// shortest of them; none where it makes none, or moves on the beat.
fn step_of(library: &[Move], kind: &ActivityKind) -> Option<i64> {
    let roles = kind.roles.iter().filter(|_| !kind.beat);
    roles
        .flat_map(|r| r.moves().map(|m| (m, r.at_own_place())))
        .filter_map(|(mv, listed)| {
            (library.iter()).find(|m| m.name == *mv && sim::moves::at_other(m, listed))
        })
        .map(|m| m.reach)
        .min()
}

/// Where the two of `pair` (each with its role, in the order the activity will hold them) will stand once they have
/// taken their places (`places::ahead`), on free ground (#11932, `places::lay`, as `pending_places` lays them).
/// Refused where a thing stands on a place or between the two and there is no free ground as near as `kind` allows: it
/// is named; ground not yet asked about after [`AT_ONCE`](sim::activity::places::AT_ONCE) refuses nothing. Nor does what
/// is no thing (water, a slope): they stay where they stand. With no `town` they are not
/// laid: those of an activity that has begun, or whose kind doesn't say they stand across from each other.
fn laid_ahead(
    c: &Controller,
    town: Option<&sim::walk::town::Town>,
    kind: &ActivityKind,
    step: Option<i64>,
    pair: [(Id, &replica::activity::Role); 2],
) -> R<Vec<Option<Vec3>>> {
    use sim::activity::places::{AT_ONCE, Laid, Lay, Search, ahead, lay};
    let at = |b: Id| (c.body(b)).map(|m| (sim::index::place_of(m).0, m.pose.position));
    let size = |b: Id| (c.build(b)).map_or(replica::kinds::sizes::Size::Standard, |x| x.size);
    let members = pair.map(|(b, r)| (r, at(b)));
    let mut places = ahead(&members, &pair.map(|(b, _)| size(b)));
    let (Some(town), [(_, Some((_, p0))), (_, Some((_, p1)))], [Some(a0), Some(a1)]) =
        (town, members, &places[..])
    else {
        return Ok(places);
    };
    let middle = Vec3::new((p0.x + p1.x) / 2, p0.y, (p0.z + p1.z) / 2);
    let of = |k: usize, place: Vec3, stands: Vec3| Laid {
        body: pair[k].0,
        size: size(pair[k].0),
        place,
        stands,
        within: pair[k].1.within,
        step,
    };
    let laid = [of(0, *a0, p0), of(1, *a1, p1)];
    let by = |p: Vec3, (dx, dz): (i64, i64)| Vec3::new(p.x + dx, p.y, p.z + dz);
    let (mut search, mut asks) = (Search::default(), AT_ONCE);
    let v = lay(
        &laid,
        middle,
        &[],
        None,
        &mut search,
        &mut asks,
        |m, v, _| {
            c.body(m.body)
                .is_some_and(|b| town.leads_from(b, by(m.place, v), by(middle, v)))
        },
    );
    match v {
        Lay::At(v) => {
            for p in places.iter_mut().flatten() {
                *p = by(*p, v);
            }
            return Ok(places);
        }
        // `pending_places` looks on, from tick to tick.
        Lay::GoesOn => return Ok(places),
        Lay::Nowhere => {}
    }
    let met = |m: &Laid| town.between(c.body(m.body)?, m.place, middle);
    match laid.iter().find_map(met) {
        Some(thing) => Err(refusal(
            "together.no-room",
            format!(
                "{}: {} stands between you and {}, and there is no free ground for you both as near as this allows; next: \
                 walk to open ground, both of you, then accept again",
                plain(kind.name.as_str()),
                show(thing),
                show(pair[0].0),
            ),
        )),
        None => Ok(places),
    }
}

/// #5434: whether `body` stands on a floor, so that it can hold: not in a slot (seated, lying) and not crossing a
/// link (a ladder, a stair's run). A body the world itself walks beside a part or steps aside, on a track or a glide
/// that is no link's, stands and holds as it goes.
fn stands_to_hold(c: &Controller, body: Id) -> bool {
    c.body(body).is_some_and(|m| {
        m.pose.frame.slot.is_none()
            && matches!(m.pose.support, replica::pose::Support::Surface { .. })
    }) && c.crossing(body).is_none()
}

/// `not-a-member` for `body` asking crew `activity` to lift or take; `crew.apart` (#5434) when it is a member apart
/// from the crew, which carries nothing.
fn not_a_carrier(acts: &Activities, activity: Id, body: Id) -> Refusal {
    let apart = acts
        .everyone(activity)
        .is_some_and(|ms| ms.iter().any(|m| m.body == body));
    match apart {
        true => refusal(
            "crew.apart",
            format!(
                "{} is in {} apart from its crew: it carries nothing, so it lifts and takes nothing; next: one of \
                 its carriers asks",
                show(body),
                show(activity)
            ),
        ),
        false => refusal("not-a-member", show(body)),
    }
}

/// #9122: how far above or below a carry's carriers' floor a body on another node stands and is still beside the
/// carry, µm: under its load, in its way, named in its words. One a storey up or down is not.
const NEAR_LEVEL: i64 = 1_500_000;

/// The height of `carry`'s carriers' floor in its ground's frame, µm (#9122): under its last sample, else under
/// `here` (its node's pose, for one with no sample), else 0.
fn level_of(carry: &Carry, here: Option<(Vec3, replica::pose::Quat)>) -> i64 {
    carry
        .track
        .last()
        .map(|t| t.1)
        .or(here.map(|h| h.0))
        .map_or(0, |p| p.y - carry.load.carried)
}

/// Where body `id` stands on the plan of `ground` (#9122, [`feet_on`]) when it is beside what is carried at `level`
/// there: any body on `ground` itself, and one on another node within [`NEAR_LEVEL`] of `level`.
///
/// The ground's move to the root is built once for every body read through the same `on`.
fn beside_in(
    tree: &Tree,
    c: &Controller,
    (on, level): (&Onto<'_>, i64),
    id: Id,
) -> Option<[i64; 2]> {
    let m = c.body(id)?;
    let p = feet_in(tree, on, m)?;
    (sim::index::place_of(m).0 == on.ground || (p.y - level).abs() < NEAR_LEVEL)
        .then_some([p.x, p.z])
}

impl Engine {
    /// #8784: the one node every member of `activity` with a body stands on (where [`stands`] reads it: a seated or
    /// riding one on the node its place is on); None when they stand on several, or none has a body.
    fn members_floor(&self, c: &Controller, activity: Id) -> Option<Id> {
        one_node(c, self.activities.members(activity)?)
    }

    /// The move target of a member still taking its place, if another body.
    pub(crate) fn place_partner(&self, activity: Id, body: Id) -> Option<Id> {
        self.activities.place_partner(activity, body, &self.library)
    }

    /// Current shared activities, including the started parent that joins working crews and waiting holders.
    pub fn activity_groups(&self) -> Vec<(Id, Vec<Id>)> {
        self.activities
            .memberships()
            .filter(|(id, _, _)| self.activities.started(*id))
            .map(|(id, _, members)| (id, members.iter().map(|m| m.body).collect()))
            .collect()
    }

    /// [`break_off`], its why kept for the crew's next put ([`Engine::not_held`]).
    #[allow(clippy::too_many_arguments)]
    fn broke_off(
        &mut self,
        c: &Controller,
        carry: &mut Carry,
        tree: &mut Tree,
        now: Micros,
        here: Option<((Vec3, replica::pose::Quat), Option<i64>)>,
        why: &'static str,
        by: Option<(Id, Id)>,
    ) -> R<()> {
        self.broke_off_with(c, carry, tree, now, here, why, by, BTreeMap::new())
    }

    // An obstruction in a crew's account can become a wait shared with the whole build,
    // including later joiners. Only a public, still visible node can be identified.
    fn open_obstacle(&self, tree: &Tree, id: Id) -> bool {
        tree.handle(id).and_then(|h| tree.node(h)).is_some_and(|n| {
            n.audience() == replica::world_model::Audience::Everyone
                && shown_as(tree, Some(&self.closed), id) == id
                && !matches!(replica::who_may::ownership(tree, id), Some((_, true, _)))
        })
    }

    /// [`Engine::broke_off`], its `souls:carry-set-down` with the fields `more` too (#5441: who was off its place).
    #[allow(clippy::too_many_arguments)]
    fn broke_off_with(
        &mut self,
        c: &Controller,
        carry: &mut Carry,
        tree: &mut Tree,
        now: Micros,
        here: Option<((Vec3, replica::pose::Quat), Option<i64>)>,
        why: &'static str,
        by: Option<(Id, Id)>,
        more: BTreeMap<u64, Value>,
    ) -> R<()> {
        // #9202: read before the break-off, which may end the crew's goal. Only a way that ended by itself: nobody asked
        // for this set-down, nobody left, and the world was not started again meanwhile.
        let short = (interrupted_delivery(why, by, here) && !carry.lowering() && !carry.lifting())
            .then(|| {
                let place = goal_of(tree, carry.activity)?;
                let parent = steps::member_parent(tree, carry.activity)?;
                // A separation may also name a person. Never publish that as a fixed obstacle.
                let met = more.get(&6).and_then(|v| read_id(v).ok()).filter(|&t| {
                    self.open_obstacle(tree, t)
                        && tree
                            .handle(t)
                            .and_then(|h| tree.node(h))
                            .and_then(|n| self.rules.kinds.get(n.kind().as_str()))
                            .is_some_and(|k| k.owner == "thing")
                        && tree
                            .handle(t)
                            .and_then(|h| {
                                sim::ground::scene::solids_under(tree, h, tree.root()).ok()
                            })
                            .is_some_and(|v| !v.is_empty())
                });
                Some((place, parent, met))
            })
            .flatten();
        let began = !carry.lowering();
        break_off(carry, &mut self.activities, tree, now, here, why, by, more)?;
        if began && self.out_of_hands(c, tree, carry, by.map(|b| b.1)) {
            let word = by.map_or((now, Actor::World, Cause::World), |(i, s)| {
                (now, Actor::Soul(s), Cause::Intent(i))
            });
            let_go(&mut self.activities, tree, carry.activity, word);
        }
        if let Some((place, parent, met)) = short {
            self.count_set_down(tree, parent, place, (why, met), now);
        }
        self.set_down_why.insert(carry.activity, (why, now));
        self.waiting_said.remove(&carry.activity);
        self.load_said.remove(&carry.activity);
        self.kept.remove(&carry.activity);
        Ok(())
    }

    /// `part.not-held` for crew `activity`'s put (#5067): why its part was set down, when it broke off on the way.
    fn not_held(&self, activity: Id) -> Refusal {
        match self.set_down_why.get(&activity) {
            Some((why, at)) => refusal(
                "part.not-held",
                format!(
                    "{} holds nothing: its carry broke off and its part was set down ({why}, at {at} µs); next: take \
                     it again (part take <crew> <part>), every carrier at its grip",
                    show(activity)
                ),
            ),
            None => refusal("part.not-held", show(activity)),
        }
    }

    /// The engine carrying each load whose kind `entries` states as its entry says (0.135 C2): `entries` is the
    /// world's kinds, an object of entries, read by [`Stated::read`] (#7136: one that does not read is not carried).
    pub fn with_loads(self, entries: &Arc<Json>) -> Engine {
        let stated = Stated::read(entries);
        self.with_stated(entries, stated)
    }

    /// The engine carrying the loads `stated` read from `entries` (0.135 C2). The entries are kept, so a touch
    /// reaches a seated body at its seat (0.135 E21, [`feet_of`]).
    pub fn with_stated(mut self, entries: &Arc<Json>, stated: Stated) -> Engine {
        self.update_loads(entries, stated);
        self
    }

    /// The engine knowing what the world's facts say of the points their things list, which a start asks
    /// ([`Engine::starting_geometry`]).
    pub fn with_laid(mut self, laid: &Arc<import_eden::FactPlaces>) -> Engine {
        self.laid = Arc::clone(laid);
        self
    }

    /// #8844: a slot's point as the world's entries give it whenever it is asked ([`crate::edit_places::point_of`]),
    /// for a body seated in a place its thing lists no point for: what a give, and the walkers' follower guard, read it
    /// by. It reads the engine's entries as they are then (`seat_entries`), never a copy of them as they were.
    pub fn slot_points(&self) -> Arc<sim::setdown::SlotPoints> {
        let handle = Arc::clone(&self.seat_entries);
        Arc::new(move |t: &Tree, thing, slot| {
            let entries = Arc::clone(&handle.read().unwrap_or_else(|e| e.into_inner()));
            crate::edit_places::point_of(t, &entries, thing, slot)
        })
    }

    /// The rules that say how many hands a thing takes, as the world's kinds and entries give it (#9282).
    pub(crate) fn hand_rules(&self) -> &Rules {
        &self.rules
    }

    /// #9283: the holds a ladder's kind gives it, as the world's entries give them whenever it is asked
    /// ([`crate::edit_places::holds_of`]).
    pub fn kind_holds(&self) -> Arc<sim::links::climb::KindHolds> {
        let handle = Arc::clone(&self.seat_entries);
        Arc::new(move |t: &Tree, link| {
            let entries = Arc::clone(&handle.read().unwrap_or_else(|e| e.into_inner()));
            crate::edit_places::holds_of(t, &entries, link)
        })
    }

    /// The entries [`Engine::slot_points`] reads now: the same allocation until a definition changes them.
    pub(crate) fn place_entries(&self) -> Arc<Json> {
        Arc::clone(&self.seat_entries.read().unwrap_or_else(|e| e.into_inner()))
    }

    fn update_loads(&mut self, entries: &Arc<Json>, stated: Stated) {
        let rules = [&mut self.rules, &mut self.activities.rules];
        for (rules, filled) in rules.into_iter().zip(self.held_filled.iter_mut()) {
            held_in_hands(&mut rules.kinds, entries, filled);
        }
        // #9948: what a Soul left behind is put down clear of things that state a size and no boxes.
        self.rules.sizes = replica::tree::Sizes::all(entries);
        self.entries = Arc::clone(entries);
        // #8844: every reader of a seated body's place reads these entries from now on.
        *self.seat_entries.write().unwrap_or_else(|e| e.into_inner()) = Arc::clone(entries);
        // A give reaches a taker seated where the entries put it.
        self.activities.slot_points = Some(self.slot_points());
        self.held_boxes = crate::assembly::held_box_kinds(entries);
        self.closed = crate::assembly::closed_kinds(entries);
        // #5434: the roles apart from their activity's crew, as the entries state them.
        self.activities.set_apart(apart_roles(entries));
        self.activities.set_newer(stated.newer);
        self.activities.set_worked(steps::worked_kinds(entries));
        self.loads = stated.loads;
        self.grips = stated.grips;
        self.hand_overs = stated.hand_overs;
        self.raise_specs = stated.raises;
        self.unread = stated.unread;
    }

    /// #7136: `entry.unread` for a kind whose entry states a load, its grips or a raise that does not read
    /// ([`Stated`]), so its carry, lift, take or raise is refused by that name; any other kind passes.
    pub(crate) fn readable(&self, kind: &str) -> R<()> {
        self.unread.get(kind).map_or(Ok(()), |why| Err(why.clone()))
    }

    /// Missing resting geometry from the same admitted entries the physical load reader uses. Creator definitions
    /// are resolved by their exact full kind first; boot definitions follow the existing adoption policy. Existing
    /// F_SOLIDS (including explicit empty geometry) always wins. Publish these with their prepared map, before a
    /// body observes a new resting placement, and before the first body intent at startup.
    ///
    /// #7496: so do a thing's slot points (F_SLOTS), where it has none and its entry holds things in slots at a point
    /// ([`thing_slot_rows`]): a thing seeded before its entry had them (Eden's washing lines) holds what hangs on it
    /// where its entry says, as one a creator places does (`crate::buildsafe`). Like the solids, they are given at
    /// start and again at every take, seating and lift (`Clock::parts_out`), to any node in the world still without.
    pub fn resting_geometry(&self, tree: &Tree, now: Micros) -> R<Vec<Effect>> {
        self.resting(tree, now, false)
    }

    /// The resting geometry a world records at start-up ([`Engine::resting_geometry`]), and, at start-up only, the
    /// points of the places its entry has beside those a thing lists ([`added_slot_rows`]: a release added them), and what
    /// a slot of several holds at its one point stood at the slot's places ([`Engine::seated_apart`], #7748). A take,
    /// a seating or a lift while the world runs gives the geometry alone: what it seats chose its place already. One that
    /// somebody put down before its kind's entry listed its boxes gets those ([`standing`], #11384).
    pub fn starting_geometry(&self, tree: &Tree, now: Micros) -> R<Vec<Effect>> {
        self.resting(tree, now, true)
    }

    /// #9440: asked at every lift, seating and set-down, so it looks up each kind once and only for a thing without
    /// its boxes or its slot points; nothing it looks up outlives the call but the joined-part rule ([`Resting`]).
    fn resting(&self, tree: &Tree, now: Micros, start: bool) -> R<Vec<Effect>> {
        use sim::ground::scene::{F_SLOTS, F_SOLIDS};
        let mut effects = Vec::new();
        // The things without one of the two, in the order of their ids.
        let mut without: Vec<(Id, Handle)> = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            let Some(n) = tree.node(h) else { continue };
            let f = n.fields();
            // At a start, one that lists places too: its entry may have more by now ([`added_slot_rows`]).
            if !f.contains_key(&F_SOLIDS) || !f.contains_key(&F_SLOTS) || start {
                without.push((n.id(), h));
            }
            stack.extend(tree.children(h).unwrap_or(&[]));
        }
        without.sort_unstable_by_key(|w| w.0);
        // The kinds the world's history defines: a start-written definition admits its kind whether or not these
        // rules name it yet (serve's walk map is projected before `added_kinds` names it, the writer after, #7101).
        let written: std::cell::OnceCell<std::collections::BTreeSet<String>> = Default::default();
        let written = |kind: &str| {
            let all = written.get_or_init(|| {
                let defined = replica::kinds::defined::nodes(tree).into_iter();
                defined.map(|(_, full, _)| full).collect()
            });
            all.contains(kind)
        };
        // The entries by the kind each states, the first of a kind.
        let mut stated: BTreeMap<&str, &Json> = BTreeMap::new();
        for (_, e) in self.entries.obj().unwrap_or(&[]) {
            if let Some(kind) = e.get("kind").and_then(Json::str) {
                stated.entry(kind).or_insert(e);
            }
        }
        let mut kinds: BTreeMap<&str, Option<KindRest>> = BTreeMap::new();
        let mut given: BTreeMap<Id, Value> = BTreeMap::new();
        let mut outdated = Vec::new();
        let nodes: Vec<_> = without
            .into_iter()
            .filter_map(|(id, h)| Some((id, h, tree.node(h)?)))
            .collect();
        for (id, h, node) in &nodes {
            let (id, fields) = (*id, node.fields());
            let (has_solids, has_slots) = (
                fields.contains_key(&F_SOLIDS),
                fields.contains_key(&F_SLOTS),
            );
            let kind = node.kind().as_str();
            let rest = kinds.entry(kind).or_insert_with(|| {
                let exact = replica::kinds::defined::entry_named(tree, kind);
                let entry = exact.map(std::borrow::Cow::Owned).or_else(|| {
                    // Restored creator definitions are admitted by their exact stored record, independently of
                    // the boot catalogue. Only the catalogue fallback requires a boot/import rule.
                    if !self.rules.kinds.contains_key(kind) && !written(kind) {
                        return None;
                    }
                    stated
                        .get(plain(kind))
                        .map(|e| std::borrow::Cow::Borrowed(*e))
                })?;
                Some(KindRest {
                    solids: sim::ground::scene::solids_for_entry(&entry),
                    slots: thing_slot_rows(&entry),
                    pointed: match start {
                        true => replica::tree::Sizes::of(&entry).pointed,
                        false => BTreeSet::new(),
                    },
                    entry,
                })
            });
            let Some(rest) = rest else { continue };
            let mut sets = Vec::new();
            // #12015: one that a start left without boxes, since they would shut something in, stays so where it stands
            // while the world runs. Taken away from there it gets them, and is marked no more.
            let held_back = !start && sim::borders::held_back(fields);
            // #7101: as a placement reads it: a thing walked by its own stair (its entry's, or the one its facts
            // seeded), shaped, or holding parts rests with no box from its entry.
            if !has_solids
                && (!held_back || self.in_hands(tree, *h))
                && let Some(solids) = rest
                    .solids
                    .as_ref()
                    .map_err(|detail| refusal("part.geometry", detail.clone()))?
                && !crate::buildsafe::rests_unboxed(
                    &rest.entry,
                    fields,
                    &self.resting.structure(&self.entries),
                )
                && !crate::buildsafe::walked_by_own_stair(tree, *h, &rest.entry)
            {
                sets.push((F_SOLIDS, solids.clone()));
                if held_back {
                    sets.push((sim::decks::F_LAID, Value::Uint(0)));
                }
            }
            if !has_slots
                && let Some(rows) = &rest.slots
                && import_eden::entry_name(kind, fields) == plain(kind)
            {
                given.insert(id, rows.clone());
                sets.push((F_SLOTS, rows.clone()));
            }
            if start
                && has_slots
                && let Some(rows) = &rest.slots
            {
                let of = KindPlaces {
                    kind,
                    entry: &rest.entry,
                    pointed: &rest.pointed,
                    rows,
                    laid: self.laid.kinds.get(plain(kind)),
                };
                // Whatever is not known as a thing is taken for a body, which nothing moves at a start.
                let body = |k: &str| self.rules.kinds.get(k).is_none_or(|k| k.owner != "thing");
                let within = |n: u64| {
                    let children = tree.children(*h).unwrap_or(&[]).iter();
                    let there =
                        children.filter_map(|c| tree.node(*c).filter(|c| c.slot() == Some(n)));
                    there.map(|c| body(c.kind().as_str())).max()
                };
                let seeded = self.laid.things.contains(&id);
                if let Some(rows) = added_slot_rows(&of, fields, seeded, &within) {
                    given.insert(id, rows.clone());
                    sets.push((F_SLOTS, rows));
                }
            }
            // #11384: one that was put down before its kind's entry listed its boxes.
            if start && has_solids {
                let rows = given.get(&id).or_else(|| fields.get(&F_SLOTS));
                outdated.extend(self.outdated((id, kind), &rest.entry, fields, rows));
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
        if start {
            let (real, kept) = self.real_boxes(tree, outdated, now)?;
            // The maps ask at 0, the log at the world's own time: so a start says it once.
            if let Some(said) = standing::said(real.len(), &kept).filter(|_| now > 0) {
                println!("{said}");
            }
            effects.extend(real);
            effects.extend(self.seated_apart(tree, &given, now)?);
        }
        Ok(effects)
    }

    /// Whether a body holds the node `h`, itself or in what it holds.
    fn in_hands(&self, tree: &Tree, h: Handle) -> bool {
        let up = |h: &Handle| tree.node(*h)?.parent().and_then(|p| tree.handle(p));
        std::iter::successors(up(&h), up).any(|h| {
            let kind = tree
                .node(h)
                .and_then(|n| self.rules.kinds.get(n.kind().as_str()));
            kind.is_some_and(|k| k.owner == "family")
        })
    }

    /// #7748: what a slot of several holds at its one point (seeded so, or held before the slot named its places)
    /// stands at the slot's free places, turned as the slot hangs it: the world's one choice
    /// (`sim::ground::scene::slot_spot`), as a creator's place and a Soul's put take it. A holder already at one of the
    /// slot's places keeps it, the first at each; a holder a creator stood elsewhere in the slot keeps its spot. `given`
    /// are the slots fields given this start, before the tree holds them.
    fn seated_apart(
        &self,
        tree: &Tree,
        given: &BTreeMap<Id, Value>,
        now: Micros,
    ) -> R<Vec<Effect>> {
        use replica::pose::{Frame, Pose, Support};
        use sim::ground::scene::{F_SLOTS, same_spot, slot_has_places, slot_spot, slot_spots};
        let mut effects = Vec::new();
        for (id, node) in tree.to_state().nodes {
            let Some(slots) = given.get(&id).or_else(|| node.fields.get(&F_SLOTS)) else {
                continue;
            };
            let Some(h) = tree.handle(id) else { continue };
            let mut by_slot: BTreeMap<u64, Vec<(Id, Pose)>> = BTreeMap::new();
            for c in tree.children(h).unwrap_or(&[]) {
                let Some(n) = tree.node(*c) else { continue };
                // Only a thing that holds nothing of its own, of a kind the world's rules know as a thing: never a
                // body, nor anything a body or another thing is in. Those keep their pose, left to the judged paths
                // (a put, a seating, a creator's place), which check support, reach and what they would cut off.
                let plain_thing = self
                    .rules
                    .kinds
                    .get(n.kind().as_str())
                    .is_some_and(|k| k.owner == "thing")
                    && tree.children(*c).is_none_or(<[_]>::is_empty);
                if let (Some(k), Some(p)) = (n.slot(), n.place())
                    && plain_thing
                    && slot_has_places(slots, k)
                {
                    by_slot.entry(k).or_default().push((
                        n.id(),
                        Pose {
                            frame: Frame {
                                node: id,
                                slot: Some(k),
                            },
                            position: p.position,
                            orientation: p.orientation,
                            support: Support::Slot,
                        },
                    ));
                }
            }
            for (k, holders) in by_slot {
                let Some((spots, _)) = slot_spots(slots, k) else {
                    continue;
                };
                let mut taken: Vec<Vec3> = Vec::new();
                let mut moved = Vec::new();
                for (child, pose) in holders {
                    let at_place = spots.iter().any(|s| same_spot(*s, pose.position));
                    if at_place && !taken.iter().any(|t| same_spot(*t, pose.position)) {
                        taken.push(pose.position);
                    } else if pose.position == Vec3::ZERO || at_place {
                        moved.push((child, pose));
                    }
                }
                for (child, from) in moved {
                    let Some((position, turn)) = slot_spot(slots, k, &taken) else {
                        break;
                    };
                    taken.push(position);
                    let to = Pose {
                        position,
                        orientation: turn,
                        ..from
                    };
                    effects.push(crate::carrier::entry(
                        tree,
                        child,
                        vec![replica::effects::Change::Reparent {
                            node: child,
                            from: from.frame,
                            pose: to,
                        }],
                        now,
                        Cause::World,
                        Actor::World,
                    )?);
                }
            }
        }
        Ok(effects)
    }

    /// The earliest due time of the activities and the boats on their loops (O2: when a sleeping world must be up).
    pub fn next_due(&self) -> Option<Micros> {
        // B10: an unstarted activity's expiry is due too, so a sleeping world wakes to end it.
        match (self.due.next_due(), self.activities.next_expiry()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    #[cfg(test)]
    pub(crate) fn test_fitting(&mut self, asm: crate::assembly::Assembly, key: Id, load: Load) {
        self.asm = Some(asm);
        self.set_held.insert(key, (load, None, false));
    }

    #[cfg(test)]
    pub(crate) fn test_fit_written(&mut self, key: Id, step: crate::assembly::Step) {
        self.asm.as_mut().unwrap().written(key, step, true);
    }

    /// The systems for a zone under `header`, checked by `rules`, with activities of `kinds`, minting ids of `scope`.
    pub fn new(header: Header, rules: Rules, kinds: Vec<ActivityKind>, scope: Scope) -> Engine {
        Engine {
            controller_tick: None,
            newest_due: None,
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

    /// The thing that `body` is handed when it says yes to `offer` at `now`, if it may.
    pub(crate) fn gives_to(&self, offer: Id, body: Id, now: Micros) -> Option<Id> {
        self.activities.gives_to(offer, body, now)
    }

    /// Whether act `id` waits for its way (a lift, [`WayAsk`]): it is answered when the way comes back.
    pub fn waits(&self, id: Id) -> bool {
        self.waiting.contains_key(&id)
            || self
                .carry_commits
                .values()
                .any(|(_, by)| by.is_some_and(|by| by.0 == id))
            || self.held.values().flatten().any(|a| a.id == id)
            || self.coming_down(id)
    }

    /// The end of an explicit fit and its bounded allowance for the walkers' map.
    pub(crate) fn put_started(&mut self, a: &Act) -> Option<(Micros, Micros)> {
        if a.verb != Verb::Put {
            return None;
        }
        let end = self.asm.as_mut()?.explicit_put(a.target?, a.id)?;
        Some((end, end.saturating_add(self.seat_wait)))
    }

    pub(crate) fn current_put(&self, r: &crate::assembly::Ready) -> bool {
        self.asm.as_ref().is_some_and(|asm| asm.current_put(r))
    }

    pub(crate) fn stop_put(&mut self, id: Id, live: &Tree, now: Micros) {
        if let Some(activity) = self.asm.as_mut().and_then(|asm| asm.stop_put(id)) {
            self.seat_since.remove(&activity);
            self.retried.remove(&activity);
            self.stop_refused(&mut live.frozen(), now);
        }
    }

    /// #9477: act `id` has ended. A lift of it that waits for its commit is dropped, as when a member leaves: nothing
    /// of it is written, its map finds no such lift when it comes back ([`Engine::ready_current`]), and what the crew
    /// asked meanwhile runs.
    pub(crate) fn stop_lift(&mut self, id: Id) {
        let crew = self
            .carry_commits
            .iter()
            .find(|(_, (_, by))| by.is_some_and(|by| by.0 == id))
            .map(|(crew, _)| *crew);
        if let Some(crew) = crew {
            self.carry_commits.remove(&crew);
            self.unhold(crew);
        }
    }

    /// #9477: whether `id` is a set-down whose load is on its way down: it is answered when the load rests.
    pub(crate) fn coming_down(&self, id: Id) -> bool {
        self.answering.values().any(|i| *i == id)
    }

    /// #9568: whether the world has begun on set-down `id`: its landing is being judged off the clock (it may still be
    /// refused), or its load is on its way down. One that only waits for the crew's lift to end has not begun.
    pub(crate) fn set_down_begun(&self, id: Id) -> bool {
        self.coming_down(id)
            || self
                .held
                .iter()
                .any(|(crew, acts)| self.probe_out(*crew) && acts.iter().any(|a| a.id == id))
    }

    /// #9477: set-down `id` is answered before its load rests, held up on its way down too long after its deadline. From
    /// here the world brings the load down, as it does one whose landing was refused ([`Engine::landing_written`]):
    /// what is written of it later is the world's, never the act's. A landing still out is prepared again so.
    pub(crate) fn world_sets_down(&mut self, id: Id) {
        let Some(activity) = self
            .answering
            .iter()
            .find(|(_, i)| **i == id)
            .map(|(activity, _)| *activity)
        else {
            return;
        };
        self.answering.remove(&activity);
        if let Some((carry, _)) = self.carry_landings.remove(&activity) {
            self.retried.remove(&activity);
            self.probes.remove(&activity);
            self.fixed.remove(&carry.ground);
            self.carries.insert(activity, carry);
        }
        if let Some(h) = self
            .carries
            .get_mut(&activity)
            .and_then(|c| c.hoist.as_mut())
        {
            h.by = None;
        }
        self.unhold(activity);
    }

    /// The crews' set-downs whose load has come to rest since the last call (#5067), by intent: each answered now.
    pub fn answered(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.answered)
    }

    /// Asks act `a` again at the next tick: its put's search goes on (#9186, [`crate::assembly::SEARCHING`]).
    pub fn ask_again(&mut self, a: Act) {
        self.rerun.push(a);
    }

    /// Asks act `id`, whose deadline passed, no more: whether it was a put whose search goes on (#9186). The search is
    /// kept: the same put sent again goes on with it.
    pub fn put_late(&mut self, id: Id) -> bool {
        let asm = self.asm.as_ref();
        let late = |a: &Act| {
            a.id == id
                && a.verb == Verb::Put
                && a.target
                    .is_some_and(|t| asm.is_some_and(|m| m.searching(t)))
        };
        let before = self.rerun.len();
        self.rerun.retain(|a| !late(a));
        self.rerun.len() < before
    }

    /// The acts held while a carry's node was on a lift's or a set-down's track that has ended since the last call
    /// (#5067), in order: each to be run again and answered then.
    pub fn reruns(&mut self) -> Vec<Act> {
        // #10060: a load whose landing was just written is out of its crew's hands for the acts that waited for it.
        self.ends_over();
        // #7250: a leave waiting for bodies to clear where its load would rest is asked again each tick; one no longer
        // held (answered, or its crew gone) waits no more.
        let held = &mut self.held;
        let rerun = &mut self.rerun;
        let (riding, owed) = (&self.riding, &self.owed);
        self.leave_waits.retain(|intent, activity| {
            let Some(acts) = held.get_mut(activity) else {
                return false;
            };
            // A leave kept across a restart waits while the restart still sets its crew's load down.
            if riding.iter().any(|(r, _)| r == activity) || owed.contains(activity) {
                return true;
            }
            let Some(i) = acts.iter().position(|a| a.id == *intent) else {
                return false;
            };
            rerun.push(acts.remove(i));
            if acts.is_empty() {
                held.remove(activity);
            }
            true
        });
        std::mem::take(&mut self.rerun)
    }

    /// Holds act `a` until carry `activity`'s track ends (#5067).
    fn hold(&mut self, activity: Id, a: &Act) {
        self.held.entry(activity).or_default().push(a.clone());
    }

    /// Carry `activity`'s track has ended, or the carry is gone: its held acts run again, and its set-down is answered.
    fn unhold(&mut self, activity: Id) {
        if let Some(acts) = self.held.remove(&activity) {
            self.rerun.extend(acts);
        }
        self.answered.extend(self.answering.remove(&activity));
    }

    /// The lifts waiting for their ways, by intent.
    pub fn waiting_ids(&self) -> Vec<Id> {
        self.waiting.keys().copied().collect()
    }

    /// Lifts waiting for ways and ways back not yet read: what the engine keeps between ticks for them (0.135 R2).
    pub fn ways_kept(&self) -> (usize, usize) {
        (self.waiting.len(), self.found.len())
    }

    /// The way searches asked since the last call, in order, to be searched off the clock.
    pub fn ways_asked(&mut self) -> Vec<WayAsk> {
        std::mem::take(&mut self.asked)
    }

    /// A take-apart crew's way come back (#7793), or given up (`way` an error): kept for its next pass, dropped when it
    /// goes elsewhere by now. Whether `ask` was a crew's.
    pub fn lay_way_back(&mut self, ask: &WayAsk, way: Way) -> bool {
        let Some(back) = ask.back_to else {
            return false;
        };
        if let Some(l) = self.lay_ways.get_mut(&ask.intent)
            && l.to == (ask.to, back)
        {
            l.way = Some(way);
        }
        true
    }

    /// The way thread ended: a crew still waiting for its way goes straight.
    pub fn lay_ways_gone(&mut self) {
        for l in self.lay_ways.values_mut() {
            l.way.get_or_insert(Ok(None));
        }
    }

    /// #7793: asks, off the clock, for take-apart crew `crew`'s way with its part from its carriers' feet at `from` to
    /// `to` (each its front and its back), past the ground's fixed things, the parts seated on it and every body on it
    /// that is not of the crew, each where it stands now.
    pub(crate) fn ask_lay_way(
        &mut self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        from: (Vec3, Vec3),
        to: (Vec3, Vec3),
    ) -> R<()> {
        let carry = self
            .carries
            .get(&crew)
            .ok_or_else(|| refusal("part.not-held", show(crew)))?;
        let (load, ground) = (carry.load, carry.ground);
        let (fixed, _) =
            fixed_seated(tree, &self.loads, ground).map_err(|e| refusal("carry-geometry", e))?;
        let hands = self.activities.members(crew).unwrap_or(&[]);
        let floor = (from.0.y + from.1.y) / 2;
        let (mut quads, mut heights) = (Vec::new(), Vec::new());
        for m in c.bodies() {
            if hands.iter().any(|h| h.body == m.id) {
                continue;
            }
            let Ok(p) = stands_on(tree, c, ground, m.id) else {
                continue;
            };
            // As wide as a body is less what the search keeps a carrier's own clear by, so one a body stands close to
            // is not walled in.
            let r = lay_body_half(body_class(c, m.id));
            quads.push([
                [p.x - r, p.z - r],
                [p.x + r, p.z - r],
                [p.x + r, p.z + r],
                [p.x - r, p.z + r],
            ]);
            heights.push([p.y - floor, p.y - floor + sim::ground::BODY_HIGH * 1000]);
        }
        let xz = |v: Vec3| [v.x, v.z];
        let to = (xz(to.0), xz(to.1));
        self.asked.push(WayAsk {
            intent: crew,
            load,
            fixed: Arc::new(fixed.seen_from(floor).with(&quads, &heights)),
            front: xz(from.0),
            back: xz(from.1),
            to: to.0,
            back_to: Some(to.1),
        });
        let next = 0;
        self.lay_ways.insert(
            crew,
            LayWay {
                to,
                way: None,
                next,
            },
        );
        Ok(())
    }

    /// A way come back for `ask`: the lift waiting for it, to be run again, which reads the way; none when the lift
    /// no longer waits (its deadline passed), and the way is dropped.
    pub fn way_back(&mut self, ask: WayAsk, way: Way) -> Option<Act> {
        let act = self.waiting.remove(&ask.intent)?;
        self.found.insert(ask.intent, (ask, way));
        Some(act)
    }

    /// Lift `id`'s deadline passed while it waited for its way: it waits no longer, and whether it was waiting.
    pub fn way_late(&mut self, id: Id) -> bool {
        self.found.remove(&id);
        self.road.late(id);
        self.waiting.remove(&id).is_some()
    }

    /// The engine on the world's own clock `line`, whose beats a dance's moves start on (0.134 T3).
    pub fn with_beats(mut self, line: Timeline) -> Engine {
        self.line = line;
        self
    }

    /// Members turn to face their activity's middle (#423, [`sim::activity::Activities::turns`]): two who begin a
    /// conversation (or any activity with no places) face each other, a group faces its middle as it begins and as
    /// another joins it, and a member of one with places left where it stands faces the middle its places are round.
    fn face_middles(&mut self, tree: &Tree, c: &mut Controller, now: Micros) {
        let points = |thing, slot| crate::edit_places::point_of(tree, &self.entries, thing, slot);
        for t in self.activities.turns() {
            face_middle(c, tree, &t.bodies, &t.members, t.middle, (&points, now));
        }
    }

    /// The roles' moves of the activities just started, aimed by each member at the other (0.134 T1). A refused one
    /// is left out, and the member plays its role without it.
    fn begin_moves(&mut self, tree: &mut Tree, c: &mut Controller, now: Micros) {
        self.face_middles(tree, c, now);
        let bodies = self.activities.beginning();
        if bodies.is_empty() {
            return;
        }
        let feet = Feet::of(c, tree, &self.entries, bodies, now);
        for (body, r) in self.activities.begin_moves(
            tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            &self.library,
            &feet,
            &self.line,
            now,
        ) {
            eprintln!("worldd: {}'s move was not aimed: {r}", show(body));
        }
    }

    /// The engine seating parts by the joined-part rule `structure` (0.135 A2), when the world's kinds join any.
    /// The joined-part rule of the world's `entries` (B18) also guards the activities' own writes: a holder leaving a
    /// part that would then hang is refused `support.none`, as it is after a restart.
    pub fn with_structure(mut self, entries: &Arc<Json>) -> Engine {
        self.update_structure(entries, sim::structure::Structure::from_entries(entries));
        self
    }

    pub(crate) fn physical(&mut self, tree: &Tree, catalog: &Physical, previous: &[String]) {
        let kinds = replica::kinds::defined::kinds_in(tree);
        for rules in [&mut self.rules, &mut self.activities.rules] {
            for name in previous.iter().filter(|n| !kinds.contains_key(*n)) {
                rules.kinds.remove(name);
            }
            for (name, kind) in &kinds {
                if catalog.entries.get(plain(name)).is_some() {
                    rules
                        .kinds
                        .entry(name.clone())
                        .or_insert_with(|| kind.clone());
                }
            }
        }
        self.update_loads(&catalog.entries, Stated::for_tree(&catalog.entries, tree));
        self.update_structure(&catalog.entries, (*catalog.structure).clone());
    }

    fn update_structure(&mut self, entries: &Arc<Json>, structure: sim::structure::Structure) {
        self.activities.structure = structure.clone();
        // Withdrawing the last plan must not discard an existing loose take or
        // an outstanding lay. The refreshed structure no longer admits that plan.
        if self.asm.is_none() && !structure.has_parts() {
            return;
        }
        if let Some(asm) = self.asm.as_mut() {
            asm.refresh(&self.rules, structure);
        } else {
            self.asm = Some(crate::assembly::Assembly::new(
                self.header.clone(),
                self.rules.clone(),
                structure,
            ));
        }
        let asm = self.asm.as_mut().unwrap();
        asm.held_boxes = crate::assembly::held_box_kinds(entries);
        asm.closed = crate::assembly::closed_kinds(entries);
        asm.symmetric = crate::assembly::symmetric_kinds(entries);
        asm.slot_turns = crate::assembly::slot_turns(entries);
        self.joining = Some(Arc::clone(entries));
    }

    /// The activity kinds the engine writes: the start's and those defined since.
    pub fn activity_kinds(&self) -> Vec<ActivityKind> {
        self.kinds.clone()
    }

    /// #7309: the activities a creator defined after the start (`definitions`, from `tree`), taken as the start takes
    /// its entries' ([`crate::activity_kinds::admit`]): each a kind of the rules, its activities written as theirs.
    /// Returns those it did not have.
    pub fn add_activities(
        &mut self,
        tree: &Tree,
        definitions: &[(String, Json)],
        kinds: Vec<ActivityKind>,
        ground: &str,
    ) -> Vec<ActivityKind> {
        let new: Vec<ActivityKind> = kinds
            .into_iter()
            .filter(|k| !self.activities.has_kind(&k.name))
            .collect();
        if new.is_empty() {
            return new;
        }
        for rules in [&mut self.rules, &mut self.activities.rules] {
            crate::activity_kinds::admit(&mut rules.kinds, Some(tree), definitions, &new, ground);
        }
        for k in &new {
            self.activities.add_kind(k.clone());
            if !self.kinds.iter().any(|x| x.name == k.name) {
                self.kinds.push(k.clone());
            }
        }
        new
    }

    /// #7320: the activity kinds of definitions a creator undid, withdrawn at the commit that undid them: none is
    /// proposed, offered or joined again (`activity-kind-unknown`, as after a restart), and each live one is let go at
    /// the clock's next step ([`Engine::withdraw_members`]). A kind's revision still defined is not withdrawn.
    pub fn withdraw(&mut self, kinds: &[Name]) {
        for k in kinds {
            self.activities.withdraw_kind(k);
        }
    }

    /// Whether an activity of `kind` can be made: known, and not withdrawn (#7320).
    pub fn knows(&self, kind: &Name) -> bool {
        self.activities.has_kind(kind)
    }

    /// Whether a live activity or an open offer of a withdrawn kind is still to be let go
    /// ([`Engine::withdraw_members`]). One kept holding a part alone is not, until its crew changes.
    pub fn withdrawing(&self) -> bool {
        self.activities.offers_withdrawing()
            || self.activities.withdrawing().iter().any(|(a, ms)| {
                let n = self.activities.members(*a).map_or(0, <[_]>::len);
                !self.lowers_first(*a)
                    && (ms.is_empty()
                        || ms
                            .iter()
                            .any(|m| self.withdraw_kept.get(&(*a, m.soul)) != Some(&n)))
            })
    }

    /// Whether crew `activity`, whose claims were not all taken back at a restart (#7773), still has a load in its
    /// hands: its lowering ends before a member is taken out of it.
    fn lowers_first(&self, activity: Id) -> bool {
        self.activities.withdrawing_why(activity) == sim::activity::CLAIMS_NOT_RESTORED
            && (self.riding.iter().any(|(a, _)| *a == activity)
                || self.carries.contains_key(&activity)
                || self.carry_landings.contains_key(&activity)
                || self.raising.contains_key(&activity)
                || self.raise_parked(activity))
    }

    /// #7320: each live activity of a withdrawn kind ends. Each member leaves it as the world takes a Soul out of an
    /// activity ([`Engine::leave_for_world`], as its own leave would: a carry breaks off, a crew's hold is let go or
    /// its share kept), all on one copy of the tree, and is told at its body, `souls:activity-ended` why
    /// `souls:kind-withdrawn`; once none is left, what is left of it goes. A membership change only: the world never
    /// moves a body. One alone holding a part up keeps holding, named once (`souls:hold-kept`), and is asked again
    /// when its crew changes. A leave refused for a passing reason is asked again at the next step, and what was
    /// written before the refusal stays, as at [`Engine::gone`] (#7343): a carry broken off is broken off in the
    /// engine's maps and in the tree alike, so nothing is rolled back. Each open offer of a withdrawn kind ends first
    /// ([`Activities::end_withdrawn_offers`]). The entries are the world's, in [`Engine::out`]. #7773: a crew whose
    /// claims were not all taken back at a restart goes on: only the members without theirs are taken out, once its
    /// load is down ([`Engine::lowers_first`]), told `souls:claims-not-restored`.
    pub fn withdraw_members(&mut self, live: &Tree, c: &mut Controller, now: Micros) {
        let first = self.out.len();
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        self.activities.end_withdrawn_offers(&mut tree, now);
        for (activity, members) in self.activities.withdrawing() {
            // #7728: a load found riding it at the restart is set down at this tick's step first (0.135 C3); its
            // members are let go at the next.
            if self.riding.iter().any(|(a, _)| *a == activity)
                || self.owed.contains(&activity)
                || self.lowers_first(activity)
            {
                continue;
            }
            let why = self.activities.withdrawing_why(activity);
            let mut left = Vec::new();
            for m in &members {
                let n = self.activities.members(activity).map_or(0, <[_]>::len);
                if self.withdraw_kept.get(&(activity, m.soul)) == Some(&n) {
                    continue;
                }
                match self.leave_for_world(
                    &mut tree,
                    c,
                    activity,
                    m.soul,
                    WorldLeave::Withdrawn(why),
                    now,
                ) {
                    Left::Again => {}
                    _ if self
                        .activities
                        .everyone(activity)
                        .is_some_and(|ms| ms.iter().any(|x| x.soul == m.soul)) => {}
                    _ => {
                        self.withdraw_kept.remove(&(activity, m.soul));
                        left.push(m.body);
                    }
                }
            }
            self.activities.next = tree.next();
            self.activities
                .end_withdrawn(&mut tree, c, activity, &left, now);
            if self.activities.members(activity).is_none() {
                self.carries.remove(&activity);
                self.raising.remove(&activity);
                self.withdraw_kept.retain(|(a, _), _| *a != activity);
                if let Some(s) = self.asm.as_mut() {
                    s.ended(activity);
                }
            }
        }
        self.collect(None);
        for e in &mut self.out[first..] {
            if steps::own_leave_row(e) {
                continue;
            }
            e.envelope.cause = Cause::World;
            e.envelope.actor = Actor::World;
        }
    }

    /// The activities `live` holds after a restart (their nodes and membership links are in the log), so a member can
    /// still speak in one and leave it: each started one takes its members' role claims again through `c`.
    /// The things on a course are handed to `slots` with the courses the log left them (#3603).
    pub fn restore(&mut self, live: &Tree, c: &mut Controller, slots: &mut Slots) -> R<()> {
        let kinds = self.kinds.clone();
        let newer = self.activities.newer().clone();
        self.activities =
            Activities::restore(self.header.clone(), self.rules.clone(), kinds, live, c)?;
        self.activities.set_newer(newer);
        // #8935: the activities' rules are now a copy of the engine's, with the hands `held_in_hands` filled there.
        self.held_filled[1] = self.held_filled[0].clone();
        self.activities.set_apart(apart_roles(&self.entries));
        self.activities
            .set_worked(steps::worked_kinds(&self.entries));
        // #6370: an activity that could not take its claims again ends alone at the first tick (#7773: of a crew, only
        // the members without theirs are taken out, [`Engine::withdraw_members`]); a node that did not
        // read is left in the tree, its linked members let go from the first tick as from a withdrawn kind's (#7728,
        // [`Engine::withdraw_members`]). Each is named here.
        for (id, kind, why) in self.activities.take_unrestored() {
            eprintln!(
                "worldd: activity {} of {} not restored: {why}",
                show(id),
                plain(kind.as_str())
            );
            // #7773: a crew does not end by its members' own leaves, which would let go of the part it holds.
            if self.is_crew(live, id) {
                self.activities.reclaim(id, c);
            }
        }
        if let Some(e) = &self.joining {
            self.activities.structure = sim::structure::Structure::from_entries(e);
        }
        // #8844 review: the restored activities give to a seated taker as the built ones did.
        self.activities.slot_points = Some(self.slot_points());
        self.steered = crate::carrier::restore(live, slots)?;
        // 0.135 C3: a carry is not stored, so a load still riding its carry is set down at the first tick.
        for a in self.activities.ids() {
            let Some(h) = live.handle(a) else { continue };
            if steps::clear_after_restart(
                live.node(h)
                    .and_then(|n| n.fields().get(&sim::activity::F_MEMBER_WAIT)),
            ) {
                self.build_waits.insert(a, steps::BuildWait::CheckingRoom);
            }
            for &k in live.children(h).into_iter().flatten() {
                if let Some(n) = live.node(k)
                    && n.slot() == Some(sim::activity::carry::SLOT)
                {
                    self.riding.push((a, n.id()));
                }
            }
            // #5373: a goal kept on its crew's node is watched again; a load riding to it is set down at the first
            // tick, which ends the goal.
            // #8910: whether the crew has held anything since is read from its node: one that has, with nothing in its
            // slot now, set its load down, and its goal ends at the first tick, as it would have.
            if goal_of(live, a).is_some() {
                let riding = self.riding.iter().any(|(r, _)| *r == a);
                self.goals.insert(a, riding || held_since_goal(live, a));
            }
            // #5665: a load the world set down, said on its crew's node, is watched again.
            if set_down_of(live, a).is_some() {
                self.set_down.insert(a);
            }
        }
        // #10060: and it goes on with the ends it had. A raise's holds say who lifts and who foots: no ends.
        for (a, load) in self.riding.clone() {
            let carried = [
                grips::LIFT,
                grips::CARRY,
                grips::SET_IN,
                grips::RETURN,
                grips::SUPPORTED_RETURN,
            ];
            if holds_on(live, a).is_some_and(|h| carried.contains(&h.phase.as_str())) {
                self.keep_ends(live, a, load);
            }
        }
        self.restore_finishing(live);
        self.restore_member_leaves(live);
        Ok(())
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

    /// [`Engine::act`]'s steps.
    fn act_on(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        (a, near): (&Act, bool),
        now: Micros,
    ) -> R<()> {
        // #12146: the same offered back is a yes to the offer that is open already, held to all that a yes is.
        if let Some(back) = self.offered_back(a, now) {
            let r = self.act_on(live, c, slots, town, (&back.yes, near), now);
            return r.map_err(|r| back.refused(r));
        }
        // A way this act asked for, come back (a lift run again, [`Engine::way_back`]): taken here, so however the act
        // ends (refused before its way is read, say `carry-lifted`) nothing of it is kept.
        let found = self.found.remove(&a.id);
        if let Some(ask) = match a.verb {
            Verb::Steer => Some(crate::carrier::Ask::Steer),
            Verb::Land => Some(crate::carrier::Ask::Land),
            Verb::Stop => Some(crate::carrier::Ask::Stop),
            _ => None,
        } {
            if let Some(t) = a.target.filter(|t| self.is_driven(live, *t)) {
                return self.drive_act(live, c, slots, town, (a, t, ask), now);
            }
            let by = (Cause::Intent(a.id), Actor::Soul(a.soul));
            let e = crate::carrier::act(live, slots, ask, a.body, a.target, &a.params, now, by)
                .map_err(|r| crate::carrier::aground(live, &self.entries, a.target, r))?;
            if let Some(t) = a.target {
                self.steered.insert(t);
            }
            self.out.push(e);
            return Ok(());
        }
        // #5521: no custom held-box kind may enter an unchecked track. Existing releases stay executable.
        if let Some(activity) = a.target
            && matches!(
                a.verb,
                Verb::Take
                    | Verb::Unseat
                    | Verb::Lift
                    | Verb::Put
                    | Verb::Turn
                    | Verb::Raise
                    | Verb::Lower
            )
            && self
                .activities
                .everyone(activity)
                .is_some_and(|ms| ms.iter().any(|m| m.body == a.body))
        {
            let held = crate::assembly::in_slot(live, activity, sim::activity::carry::SLOT);
            let part = match a.verb {
                Verb::Take | Verb::Unseat | Verb::Lift | Verb::Raise | Verb::Lower => a
                    .params
                    .get(&1)
                    .and_then(|v| read_id(v).ok())
                    .or(held)
                    .or_else(|| holds_on(live, activity).map(|h| h.load)),
                _ => held,
            };
            if let Some(part) = part.filter(|p| {
                live.handle(*p)
                    .and_then(|h| live.node(h))
                    .is_some_and(|n| self.held_boxes.contains(plain(n.kind().as_str())))
                    || crate::assembly::stored_held_box(live, *p)
            }) {
                let standing = self
                    .asm
                    .as_ref()
                    .is_some_and(|s| s.standing_release(live, activity, part))
                    .then_some(part);
                if !(a.verb == Verb::Unseat && standing.is_some()) {
                    return Err(crate::assembly::held_part_unproven(
                        live,
                        activity,
                        part,
                        held.is_some(),
                        standing,
                    ));
                }
            }
        }
        let mut tree = live.frozen();
        self.unmark(&mut tree, a, now);
        let target = |what| a.target.ok_or_else(|| refusal(what, "a target node"));
        let ask = Ask {
            soul: a.soul,
            intent: a.id,
            at: now,
        };
        self.activities.next = tree.next();
        let e = &mut self.activities;
        // Only the original parent joins may form a working crew. A new membership
        // link alone would count as support without the corresponding physical grip.
        if matches!(a.verb, Verb::Join | Verb::Accept)
            && let Some(child) = a.target
            && steps::member_parent(&tree, child).is_some()
            && !e.everyone(child).is_some_and(|ms| {
                ms.iter()
                    .any(|m| (m.soul, m.body, m.intent) == (a.soul, a.body, a.id))
            })
        {
            return Err(refusal("member.join-parent", show(child)));
        }
        match a.verb {
            Verb::Propose => {
                let kind = param_kind(&a.params, 1, "propose-needs-a-kind")?;
                let place =
                    carry_ground(&tree, &self.rules, &kind, target("propose-needs-a-place")?);
                e.propose(&mut tree, &mut self.mint, ask, &kind, place)?;
            }
            Verb::Offer => {
                let kind = param_kind(&a.params, 1, "offer-needs-a-kind")?;
                let role = param_name(&a.params, 2, "offer-needs-a-role")?;
                let asked: BTreeSet<Id> = match a.params.get(&3) {
                    Some(Value::Array(v)) => v.iter().filter_map(|x| read_id(x).ok()).collect(),
                    _ => BTreeSet::new(),
                };
                // #5434: a crew is opened by one who carries: its opener is its first carrier.
                if e.is_apart(&role) {
                    return Err(refusal(
                        "crew.opened-apart",
                        format!(
                            "{} is a role apart from the crew: one in it carries nothing and opens no crew; next: \
                             join a crew one of its carriers offered",
                            plain(role.as_str())
                        ),
                    ));
                }
                let place = carry_ground(&tree, &self.rules, &kind, target("offer-needs-a-place")?);
                // An activity its entry plays through forms on its own thing (a harvest's picks) is offered at a thing
                // of that kind: on the open ground no member would hold its role's link there, and every form refused.
                if let Some(at) = at_its_thing(&self.entries, &kind)
                    && tree
                        .handle(place)
                        .and_then(|h| tree.node(h))
                        .is_none_or(|n| plain(n.kind().as_str()) != at)
                {
                    return Err(refusal(
                        "together.at-its-thing",
                        format!(
                            "{} is played at a {at}, through its forms: offer it at one, not at {}",
                            plain(kind.as_str()),
                            show(place)
                        ),
                    ));
                }
                // A give (0.133 R4): 4 the thing the asker holds and hands over when the offer is accepted.
                let given = match a.params.get(&4) {
                    None => None,
                    Some(v) => Some(read_id(v).map_err(|_| Refusal {
                        name: "give-needs-a-thing",
                        detail: "parameter 4 is the thing given, an id".into(),
                    })?),
                };
                e.offer(
                    &mut tree,
                    &mut self.mint,
                    &mut self.due,
                    ask,
                    a.body,
                    &kind,
                    &role,
                    place,
                    asked,
                    given,
                )?;
            }
            Verb::Join => {
                // #5372: a place, or with none `souls:any`.
                let role = match a.params.get(&1) {
                    None => Name::new(replica::activity::ANY).expect("a name"),
                    Some(_) => param_name(&a.params, 1, "join-needs-a-role")?,
                };
                let revision = match a.params.get(&2) {
                    Some(Value::Uint(r)) => *r,
                    _ => 1,
                };
                let activity = target("join-needs-an-activity")?;
                // A resent join is answered from the node (#5372), before the checks below.
                let resent = e
                    .everyone(activity)
                    .is_some_and(|ms| ms.iter().any(|m| m.intent == a.id));
                // 0.135 C5: nobody joins a crew while its load is lifted; a replacement joins at a set-down. #7128:
                // nor while its lift or landing is being written, so a landing's holders are the crew it was lifted by.
                // #5434: but one of a role apart from the crew (it takes the load from another level) joins a crew
                // that is lifted: it is no carrier, and the lift's holders stay the crew it was lifted by. Not while
                // the crew's part is on a way in or back (`crew.setting-in`): who holds along that way is settled as
                // it begins.
                let stay = e.is_apart(&role);
                if !resent
                    && stay
                    && (self.set_held.contains_key(&activity)
                        || self.walk_back.iter().any(|(crew, ..)| *crew == activity))
                {
                    return Err(refusal(
                        "crew.setting-in",
                        format!(
                            "{} is setting its part in; next: join when the part is seated or back in its hands",
                            show(activity)
                        ),
                    ));
                }
                if !resent
                    && !stay
                    && carrying(
                        &self.carries,
                        &self.carry_commits,
                        &self.carry_landings,
                        activity,
                    )
                {
                    return Err(refusal("carry-lifted", show(activity)));
                }
                // #5372: anyone may join an open activity at a place or `any`, standing within its role's distance of
                // the opener, on one floor, as a dance's accept is checked. #9184: one that works on an assembly is
                // joined from near the assembly too, whichever is nearer: its opener walks about with the work.
                if let Some((opener, most)) = e.join_reach(activity, &role, now).filter(|_| !resent)
                    && opener != a.body
                {
                    // E106: one in a seat or a standing slot (a lecture's speaker at its lectern) is on the floor its
                    // seat stands on.
                    let from = join_place(&*c, &*slots, a.body);
                    let to = join_place(&*c, &*slots, opener);
                    let apart = match (to, from) {
                        // #5434: one apart from the crew stands on another level: how far it is from the opener in
                        // the opener's floor's frame, height included.
                        _ if stay => c.body(opener).zip(c.body(a.body)).and_then(|(o, m)| {
                            let ground = sim::index::place_of(o).0;
                            let (p, q) = (feet_on(&tree, ground, o)?, feet_on(&tree, ground, m)?);
                            let d = [q.x - p.x, q.y - p.y, q.z - p.z].map(i128::from);
                            Some((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).isqrt())
                        }),
                        (Some((n0, p0)), Some((n1, p1))) if n0 == n1 => Some(plan_gap(p0, p1)),
                        _ => None,
                    };
                    let far = |d: Option<i128>| d.is_none_or(|d| d > i128::from(most));
                    let site = far(apart)
                        .then(|| WorkSite::of(&tree, self.asm.as_ref(), town, activity))
                        .flatten();
                    let beside = site.as_ref().and_then(|s| s.gap(&tree, from?));
                    if far(apart) && far(beside) {
                        let gap = |d: Option<i128>| {
                            d.map_or("not on one floor".into(), |d| format!("{d} µm"))
                        };
                        let Some(site) = site else {
                            return Err(refusal(
                                "together.too-far",
                                format!(
                                    "{}: {} from its opener {}, its places are within {most} µm of it: walk over first",
                                    show(activity),
                                    gap(apart),
                                    show(opener),
                                ),
                            ));
                        };
                        let words = format!(
                            "{}: {} from {}, {} from its opener {}, joined within {most} µm of either; next: ",
                            show(activity),
                            gap(beside),
                            show(site.id),
                            gap(apart),
                            show(opener),
                        );
                        let bare = "walk nearer to it, then join again";
                        let ways = site
                            .ways((&self.rules, &self.loads), &tree)
                            .unwrap_or_default();
                        let Some(stand) = site.stand(town, c, a.body, from, most, &ways) else {
                            return Err(refusal("together.too-far", format!("{words}{bare}")));
                        };
                        let t = Told::at(
                            "together.too-far",
                            &words,
                            (stand, stand.on == town.ground),
                            ", then join again",
                            bare,
                            Some(site.id),
                        );
                        self.told = t.place;
                        return Err(t.refusal);
                    }
                }
                // #11933: one who rests where the activity's moves need its legs gets up first, as for an accept below.
                if let Some(part) = e.join_role(activity, &role, now).filter(|_| !resent)
                    && let Some(how) =
                        gets_up_for((&*c, &*slots), (&self.library, &tree), part, a.body)
                {
                    return Err(not_standing(how, false));
                }
                let joined = e.join(
                    &mut tree,
                    &mut self.mint,
                    c,
                    ask,
                    a.body,
                    activity,
                    &role,
                    revision,
                );
                // #9242: one a full build has no place for is told where to stand clear of it, when it stands where its
                // crews work.
                if let Err(r) = &joined
                    && r.name == "activity-full"
                    && let Some((site, on, at)) =
                        self.out_of_work(&tree, (&*c, town), a.body, activity)
                {
                    let stand = Stand {
                        on,
                        at: [at.x, at.y, at.z],
                        again: false,
                        carried: false,
                    };
                    let t = Told::at(
                        "activity-full",
                        &format!("{}; its crews work where you stand; next: ", r.detail),
                        (stand, on == town.ground),
                        ", clear of it",
                        "stand clear of it",
                        Some(site),
                    );
                    self.told = t.place;
                    return Err(t.refusal);
                }
                joined?;
            }
            Verb::Accept => {
                let offer = target("accept-needs-an-offer")?;
                // #12146: said by one who is in it with the asker already, or in what the asker joined instead.
                if let Some(on) = e.together_already(offer, a.body) {
                    e.say_already(&mut tree, ask, on, offer)?;
                    self.collect(Some((a.id, a.soul)));
                    return Ok(());
                }
                // 0.135 C5: nobody joins a crew's carry while its load is lifted; a replacement joins at a set-down.
                if carrying(
                    &self.carries,
                    &self.carry_commits,
                    &self.carry_landings,
                    offer,
                ) && e.offered(offer).is_some_and(|(k, _)| k.most > 2)
                {
                    return Err(refusal("carry-lifted", show(offer)));
                }
                // 0.134 T1: a touch starts only where its moves reach, read from the places the two will take when
                // it starts (0.135 G3), so two who walked up to each other touch: each steps to its place no farther
                // than the move reaches, and two farther apart are refused here, before anyone moves.
                // A dance (T3) touches nobody: its moves are at each member's own body. But its members take their
                // places together, within their role's `within` of the places' middle (0.135 G3), and one farther off
                // is left where it is: one who accepts from farther than twice that from the asker, or from another
                // floor, would be counted dancing while it stood 80 m off at a piano (trial of 25 Nov). It is
                // refused here, before anyone moves; it walks over and accepts again. One in a seat is on the floor its
                // seat stands on, as for a join (#11933).
                if let Some((kind, asker)) = e.offered(offer).filter(|(k, _)| k.beat)
                    && let Some(within) = e
                        .offered_roles(offer)
                        .and_then(|[_, other]| kind.role(other))
                        .and_then(|r| r.within)
                {
                    let at = |b: Id| join_place(&*c, &*slots, b);
                    let apart = match (at(asker), at(a.body)) {
                        (Some((n0, p0)), Some((n1, p1))) if n0 == n1 => Some(plan_gap(p0, p1)),
                        _ => None,
                    };
                    let most = i128::from(within) * 2;
                    if apart.is_none_or(|d| d > most) {
                        return Err(refusal(
                            "together.too-far",
                            format!(
                                "{}: {} from {}, its places are within {most} µm of each other: stand and walk over first",
                                plain(kind.name.as_str()),
                                apart.map_or("not on one floor".into(), |d| format!("{d} µm")),
                                show(asker),
                            ),
                        ));
                    }
                }
                // #11932: the places the two will take, on free ground; refused here, before anyone moves, where a thing
                // stands between them and there is none.
                let ahead = match (e.offered(offer), e.offered_roles(offer)) {
                    (Some((kind, asker)), Some(names)) => {
                        let step = step_of(&self.library, kind);
                        match names.map(|n| kind.role(n)) {
                            [Some(r0), Some(r1)] => {
                                let to_lay = (kind.across && e.lays_places(offer)).then_some(town);
                                laid_ahead(c, to_lay, kind, step, [(asker, r0), (a.body, r1)])?
                            }
                            _ => Vec::new(),
                        }
                    }
                    _ => Vec::new(),
                };
                if let Some((kind, asker)) = e.offered(offer).filter(|(k, _)| !k.beat) {
                    let mut feet = Feet::of(c, &tree, &self.entries, [asker, a.body], now);
                    let pair = [asker, a.body];
                    let mut steps = Vec::new();
                    for (b, p) in pair.into_iter().zip(ahead) {
                        // A seated member is placed where it sits (`Bodies::take_places`).
                        let seated = c.body(b).is_none_or(|m| m.pose.frame.slot.is_some());
                        if let (Some(p), false, Some((_, now))) = (p, seated, feet.0.get_mut(&b)) {
                            let (dx, dz) = (i128::from(now[0] - p.x), i128::from(now[1] - p.z));
                            steps.push((
                                b,
                                i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX),
                            ));
                            *now = [p.x, p.z];
                        }
                    }
                    let all = kind.roles.iter();
                    for (mv, listed) in all.flat_map(|r| r.moves().map(|m| (m, r.at_own_place()))) {
                        let of = |m: &&Move| m.name == *mv && sim::moves::at_other(m, listed);
                        let Some(m) = self.library.iter().find(of) else {
                            continue;
                        };
                        if let Some((b, step)) = steps.iter().find(|(_, s)| *s > m.reach) {
                            return Err(refusal(
                                "together.too-far",
                                format!(
                                    "{}: {} stands {step} µm from its place, it steps at most {} µm: walk up first",
                                    mv.as_str(),
                                    show(*b),
                                    m.reach
                                ),
                            ));
                        }
                        let held = Effector::Held;
                        match feet.distance(asker, &held, None, a.body, &m.contact) {
                            Some(d) if d <= m.reach => {}
                            d => {
                                return Err(refusal(
                                    "together.too-far",
                                    format!(
                                        "{}: {} µm apart, it reaches {} µm: stand closer, facing each other",
                                        mv.as_str(),
                                        d.map_or("not on one floor".into(), |d| d.to_string()),
                                        m.reach
                                    ),
                                ));
                            }
                        }
                    }
                }
                // #11933: near enough, but one of the two rests where the activity's moves need its legs: said as it is,
                // to the one who answers first.
                if let (Some((kind, asker)), Some(names)) =
                    (e.offered(offer), e.offered_roles(offer))
                {
                    for (b, role) in [(a.body, names[1]), (asker, names[0])] {
                        if let Some(role) = kind.role(role)
                            && let Some(how) =
                                gets_up_for((&*c, &*slots), (&self.library, &tree), (kind, role), b)
                        {
                            return Err(not_standing(how, b != a.body));
                        }
                    }
                }
                let over = crossed::over_with(e, &self.library, offer, a.body);
                e.accept_instead(
                    &mut tree,
                    &mut self.mint,
                    c,
                    &mut self.due,
                    ask,
                    a.body,
                    offer,
                    &over,
                )?;
            }
            Verb::Decline => {
                let offer = target("decline-needs-an-offer")?;
                // #11082: whom a build asked aside says so that it stays. Invited to that build as well, it says no to
                // both: its asker hears it, and the offer waits for it no longer.
                let stays = self.asked_aside.stays(offer, a.body);
                let declined = e.decline(&mut tree, &mut self.due, ask, a.body, offer);
                if stays {
                    let by = (a.id, a.soul);
                    self.out
                        .push(crate::unstick::stays(now, by, (a.body, offer)));
                } else {
                    declined?;
                }
            }
            Verb::Start => e.start(&mut tree, c, ask, target("start-needs-an-activity")?)?,
            Verb::Leave => {
                if self.answered.contains(&a.id) {
                    return Ok(());
                }
                let request = target("leave-needs-an-activity")?;
                let activity = self.leave_child(&tree, a).unwrap_or(request);
                // A minute already owed to this pickup can fall due
                // before the build gets its turn on the same tick. Once
                // its return is committed, the leave waits behind it.
                if let Some(parent) = steps::member_parent(&tree, activity)
                    && self.lift_held_for(activity, now).is_some()
                    && self
                        .follower_join(&tree, a.body, a.soul)
                        .is_some_and(|(id, _)| id == activity)
                {
                    if self.kept.get(&activity).is_some_and(|x| x.0 == LIFT_RETURN) {
                        return self
                            .holder_leave_step(live, c, slots, town, activity, a, None, now);
                    }
                    if !self.kept_leaves.contains(&a.id)
                        && !self.kept.contains_key(&activity)
                        && goal_of(&tree, activity).is_some()
                        && self
                            .carries
                            .get(&activity)
                            .and_then(|k| k.hoist)
                            .is_some_and(|h| {
                                self.asm
                                    .as_ref()
                                    .is_some_and(|asm| asm.lift_due(activity, h.t0, now))
                            })
                    {
                        self.lift_waits(&mut tree, c, (parent, activity), now);
                        return self
                            .holder_leave_step(&tree, c, slots, town, activity, a, None, now);
                    }
                }
                // Keep a parent request on its own node, even if a separate leave later
                // releases the worker or removes the child altogether.
                if (activity != request
                    || (steps::member_parent(&tree, activity).is_some()
                        && self.activities.holder(a.body) == Some(activity)))
                    && self.working(c, activity, now)
                    // #9201: a lift a body holds has no end to wait for: the leave breaks it off, as below.
                    && self.lift_held_for(activity, now).is_none()
                {
                    return self.holder_leave_step(live, c, slots, town, activity, a, None, now);
                }
                // #7128: a member's leave cancels its crew's lift waiting for its commit (nothing of it is written);
                // a leave while the crew's landing waits for its commit runs again once it is written or refused.
                if self.carry_landings.contains_key(&activity) {
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    return Ok(());
                }
                if self.carry_commits.contains_key(&activity)
                    && self
                        .activities
                        .everyone(activity)
                        .is_some_and(|m| m.iter().any(|m| m.body == a.body))
                {
                    self.carry_commits.remove(&activity);
                    self.unhold(activity);
                }
                // The fifth order: a holder's kept leave waits while its crew's part is on its way, or its own safe step
                // waits for its commit; it is asked again each tick ([`Engine::holder_leave_step`]).
                // Its part stopped for a body in its arc (#8500) is asked down below instead, so the reason is said.
                let stopped = self.raise_waits_for(&tree, activity).is_some();
                if self.kept_leaves.contains(&a.id) && self.crew_busy(activity) && !stopped {
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    self.leave_waits.insert(a.id, request);
                    return Ok(());
                }
                // A member's leave while its crew's part turns is kept, and taken once it stands or lies, or (stopped
                // held) once the leave's own lowering has laid it down. While it waits for a body in its arc (#8500) that
                // lowering is refused, naming the body: that is why the leave waits, said on the crew.
                if self.raising.contains_key(&activity)
                    && self
                        .activities
                        .everyone(activity)
                        .is_some_and(|m| m.iter().any(|m| m.body == a.body))
                {
                    let step = (self.raise_parked(activity) || stopped).then_some(Verb::Lower);
                    return self.holder_leave_step(live, c, slots, town, activity, a, step, now);
                }
                // A return can wait for another worker to move. Keep a member's leave
                // on the original request until the load is safely back in the crew's hands.
                if self.asm.as_ref().is_some_and(|s| s.returning(activity))
                    && self.activities.everyone(activity).is_some_and(|members| {
                        members.iter().any(|m| m.body == a.body && m.soul == a.soul)
                    })
                {
                    return self.holder_leave_step(live, c, slots, town, activity, a, None, now);
                }
                // #9142: one apart from the crew who holds the part up on its way holds on until others have it.
                if self.leaves_once_handed_back(live, activity, a, now)? {
                    return Ok(());
                }
                // 0.135 A2: while a crew's part is on its way in or back, or its take or seating waits for its commit,
                // the crew is not left; at any other time a leave breaks its carry off, as any carry's. #9274: one apart
                // from the crew leaves on a way in: the rest of the way is judged again without it as the part goes on.
                let apart = self.activities.everyone(activity).is_some_and(|all| {
                    let own = all.iter().find(|m| m.body == a.body);
                    own.is_some_and(|m| self.activities.is_apart(&m.role))
                });
                if self.taking.contains_key(&activity)
                    || !apart && self.asm.as_ref().is_some_and(|s| s.busy(activity))
                {
                    return Err(refusal("crew.setting-in", show(activity)));
                }
                // #5067: the last member's leave waits while its carry's load is on its way down: the node holds it;
                // and (#7353) while its landing is judged, the load held.
                // #9352: the last real hand keeps the same request until
                // transfer even with other, empty-handed members present.
                // #9464: and while this build leaves the load held for good: somebody has to hold it. The leave that
                // waits has the set-down tried beside the clock ([`Engine::trials`]).
                let lowering = self.carries.get(&activity).is_some_and(Carry::lowering)
                    || self.held_for_good(activity)
                    || self.judging(activity, now);
                if self.activities.everyone(activity).is_some_and(|members| {
                    (lowering && members.len() == 1 && members[0].body == a.body)
                        || (members.iter().any(|m| m.body == a.body && m.soul == a.soul)
                            && self
                                .supported_return(&tree, activity)
                                .is_some_and(|g| g.holds.len() == 1 && g.of(a.body).is_some()))
                }) {
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    return Ok(());
                }
                // 0.135 C3: a carrier's leave breaks the carry off; its load is set down where it is (a lift's track
                // ended by name and gone back down, #5067). A side carrier's with the load's crew left does not (C5).
                // A leave B18 would refuse (`support.none`, `support.holders`: a part its crew holds up) changes nothing
                // here: the holds a carrier's leave would say without it are taken back with it (#5067), and the leave
                // is kept while the part is laid down first ([`Engine::holder_leave_step`]).
                // #7250: a leave that breaks a carry off never sets its load down on a body that does not hold it. It is
                // taken and waits, as the last member's leave waits above: the crew keeps holding, the world says why on
                // the crew ([`Engine::say_waiting`]), and the leave is asked again each tick ([`Engine::reruns`]) until
                // the place is clear.
                let in_way = if self.held_for_good(activity) {
                    BTreeSet::new()
                } else {
                    let work = self.work.clone();
                    let _on = self
                        .carries
                        .get(&activity)
                        .map(|k| work.on(activity, k.board));
                    self.leave_lands_on(c, &tree, activity, a.body, now)
                };
                if !in_way.is_empty() {
                    let w = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
                    let why = "souls:partner-left";
                    let load = self.carries.get(&activity).map_or(activity, |c| c.board);
                    let who = (Some(a.body), None);
                    let (said, before) = (
                        self.activities.stream.len(),
                        (
                            self.waiting_said.get(&activity).cloned(),
                            self.load_said.get(&activity).cloned(),
                        ),
                    );
                    let fresh = !self.kept_leaves.contains(&a.id);
                    if fresh {
                        self.load_wait_asked(activity);
                    }
                    self.say_waiting(
                        &mut tree,
                        (activity, load),
                        (replica::edit::BURIES, why),
                        who,
                        in_way,
                        w,
                    );
                    // The crew announces an unchanged blocker only once.
                    // A fresh request still needs a current explanation,
                    // without repeating identities or changing a stored wait.
                    if fresh
                        && self.activities.stream.len() == said
                        && self.required_leave(&tree, activity, a)
                    {
                        self.say_obstructed_leave(&mut tree, activity, a.body, now)?;
                    }
                    let explained = self.activities.stream.len() > said;
                    // Not kept, nothing of it is said.
                    if let Err(r) = self.keep_parked_leave(&mut tree, request, a, now) {
                        self.activities.stream.truncate(said);
                        match before.0 {
                            Some(b) => self.waiting_said.insert(activity, b),
                            None => self.waiting_said.remove(&activity),
                        };
                        match before.1 {
                            Some(b) => self.load_said.insert(activity, b),
                            None => self.load_said.remove(&activity),
                        };
                        return Err(r);
                    }
                    if explained {
                        self.departures.obstruction_said(a.id);
                    }
                    self.leave_waits.insert(a.id, request);
                    self.collect(Some((a.id, a.soul)));
                    return Ok(());
                }
                if self.required_leave(&tree, activity, a) {
                    return self.holder_leave_step(live, c, slots, town, activity, a, None, now);
                }
                // #9586: the last one's hands stay on a load nobody has judged a rest for yet (a place under it was
                // refused and those beside are still out, or none was asked): letting go now would leave it in the air
                // with nobody at it. Its leave is taken and waits, as above, the crew's node says why, and the load is
                // judged and brought down from the next tick ([`Engine::landing_owed`]); the leave is asked again each
                // tick, waits on while the load goes down, and goes through once it lies. Where every place near was
                // judged and none takes the load, the leave goes through as before, with its reason written.
                let owed = self.landing_owed(c, &tree, activity, a.body, None, now);
                if owed == lowering::Owed::Soon {
                    self.say_owed(&mut tree, activity, now);
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    self.leave_waits.insert(a.id, request);
                    self.collect(Some((a.id, a.soul)));
                    return Ok(());
                }
                self.leave_waits.remove(&a.id);
                self.waiting_said.remove(&activity);
                self.load_said.remove(&activity);
                let said = self.activities.stream.len();
                // #9201: what the leaver of a joined build's crew carried, and where it goes, as the leave finds them.
                let carried = (activity != request)
                    .then(|| {
                        self.carried_way(&tree, activity)
                            .or_else(|| self.released_way(&tree, activity, a))
                    })
                    .flatten();
                self.carrier_leaves(
                    c,
                    &mut tree,
                    activity,
                    a.body,
                    now,
                    (a.id, a.soul),
                    Departure::Member,
                )?;
                let joined = self
                    .follower_join(&tree, a.body, a.soul)
                    .is_some_and(|(id, _)| id == activity);
                // #9354: the clock can still be judging or lowering an ordinary
                // carry after a member goes. Publish the change with the leave
                // so a refused or parked leave never loses a hand.
                let next = self.activities.next;
                let left = self
                    .departing_grip(&mut tree, activity, a.body, ask)
                    .and_then(|()| self.leave_member(&mut tree, c, ask, a.body, activity));
                if let Err(r) = left {
                    self.activities.next = next;
                    self.activities.stream.truncate(said);
                    // The fifth order: a holder whose part would stand held by too few (B18) is not refused. Its leave
                    // is kept and the part is laid down first, under the leave, as its holder would lay it.
                    // #9983: once that was refused and its build brings what braces the part, it holds on instead.
                    if matches!(r.name, "support.none" | "support.holders") {
                        if self.leaves_once_braced(live, activity, a, now)? {
                            return Ok(());
                        }
                        let step = Some(Verb::Unseat);
                        return self
                            .holder_leave_step(live, c, slots, town, activity, a, step, now);
                    }
                    return Err(r);
                }
                // #7794: what one held standing, as it was before; not looked for while its leave waits.
                let carried = carried.or_else(|| {
                    let of_a_build = activity != request;
                    (of_a_build.then(|| self.stood_way(live, activity, a.body))).flatten()
                });
                // After a pre-pickup departure, a surviving child releases
                // its reservation. Replacement workers need a fresh start.
                if joined && named_load(&tree, activity).is_some() {
                    use sim::activity::carry::{F_GOAL, F_LOAD};
                    let empty = Value::Array(vec![]);
                    let clear = vec![(F_GOAL, empty.clone()), (F_LOAD, empty)];
                    self.set_goal(&mut tree, now, activity, clear)?;
                }
                let joined_as = self
                    .activities
                    .members(request)
                    .and_then(|ms| ms.iter().find(|m| m.body == a.body).map(|m| m.intent));
                if activity != request {
                    self.leave_member(&mut tree, c, ask, a.body, request)?;
                }
                self.clear_parked_leave(&mut tree, request, a, now);
                if let Some((ground, ways)) = carried
                    && let Some(join) = joined_as
                    && self.activities.members(request).is_some()
                    && let Some(to) = steps::step_clear_to(c, town, a.body, ground, &ways)
                    && let Some(from) = c.body(a.body).map(|m| m.pose.position)
                {
                    // Its leave's answer says the walk; the walk itself is under its join, as its other moves were.
                    self.say_stepping_clear(
                        &mut tree,
                        request,
                        a.body,
                        (ground, to.0, sim::spots::flat(from, to.0)),
                        (now, Actor::Soul(a.soul), Cause::Intent(a.id)),
                    )?;
                    let step =
                        steps::StepClear::new(request, (a.soul, join, a.id), ground, to, now);
                    self.step_clears.insert(a.body, step);
                }
                // A carry ends with its activity: what it carried stays where the last sample put it.
                if self.activities.members(activity).is_none() {
                    self.carries.remove(&activity);
                    self.unhold(activity);
                    if let Some(s) = self.asm.as_mut() {
                        s.ended(activity);
                    }
                }
            }
            Verb::Steer | Verb::Land | Verb::Stop => {}
            Verb::Goal => {
                // #5373: the crew's opener (its first to join) names the bay slot its load goes to: 1 the bay, 2 the
                // slot's number. Refused for a slot that is filled or does not admit the load; the same goal named
                // again is already done.
                let activity = target("goal-needs-a-crew")?;
                // A crew is an activity whose kind has the slot a load rides in, for a thing (as a lift's).
                let kind = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .map(|n| n.kind().as_str().to_owned())
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                if !self.rules.kinds.get(&kind).is_some_and(|k| {
                    k.owner == "activity"
                        && k.slots
                            .get(&sim::activity::carry::SLOT)
                            .is_some_and(|s| s.contains("thing"))
                }) {
                    return Err(refusal("not-a-carry", plain(&kind).to_owned()));
                }
                e.members(activity)
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                let opener = e.joined(activity).first().copied();
                if opener != Some(a.body) {
                    return Err(refusal(
                        "goal.not-the-opener",
                        format!(
                            "{} names {}'s goal, {} opened it",
                            show(a.body),
                            show(activity),
                            opener.map_or("nobody".into(), show)
                        ),
                    ));
                }
                let bay = param_id(&a.params, 1, "goal-needs-a-bay")?;
                let Some(Value::Uint(slot)) = a.params.get(&2) else {
                    return Err(refusal("goal-needs-a-slot", "parameter 2: a slot number"));
                };
                let goal = Value::Array(vec![bay.to_value(), Value::Uint(*slot)]);
                let held = crate::assembly::in_slot(&tree, activity, sim::activity::carry::SLOT);
                let named = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.fields().get(&sim::activity::carry::F_GOAL).cloned());
                // #5412: parameter 3 names the crew's load while it holds none and was opened on none (T3b.1).
                let asked = match a.params.get(&3) {
                    Some(v) => Some(
                        read_id(v).map_err(|_| refusal("goal-load", "parameter 3: a load's id"))?,
                    ),
                    None => None,
                };
                let known = held.or_else(|| self.opened_on(&tree, activity));
                let field = named_load(&tree, activity);
                if named.as_ref() == Some(&goal) && asked.is_none_or(|l| Some(l) == known.or(field))
                {
                    let load = known.or(field).unwrap_or(bay);
                    return self.already(&mut tree, a, now, (activity, load), "carry:goal");
                }
                if let Some(l) = asked {
                    if tree.handle(l).is_none() {
                        return Err(refusal("goal.load-unknown", show(l)));
                    }
                    if let Some(k) = known.filter(|k| *k != l) {
                        return Err(refusal(
                            "goal.load-not-the-crews",
                            format!(
                                "{} names {} as its load; it holds or was opened on {}",
                                show(activity),
                                show(l),
                                show(k)
                            ),
                        ));
                    }
                }
                let asm = self
                    .asm
                    .as_ref()
                    .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
                // The crew's load: the part it holds, else the part it was opened on, else (#5412) the load its goal
                // names; with none known, only a filled slot is refused (#5373, decision 7248553878 Q2).
                let load = known.or(asked).or(field);
                asm.goal_admits(&tree, &self.rules, bay, *slot, load)?;
                // #8910: whether it has held since, kept on its node through a restart.
                let since = Value::Array(held.iter().map(|_| Value::Uint(1)).collect());
                let mut sets = vec![
                    (sim::activity::carry::F_GOAL, goal),
                    (sim::activity::carry::F_HELD, since),
                ];
                if let (None, Some(l)) = (known, asked) {
                    sets.push((
                        sim::activity::carry::F_LOAD,
                        Value::Array(vec![l.to_value()]),
                    ));
                }
                self.set_goal(&mut tree, now, activity, sets)?;
                if let Some(asm) = self.asm.as_mut() {
                    asm.approaches.remove(&activity);
                }
                self.goals.insert(activity, held.is_some());
            }
            Verb::Raise | Verb::Lower => {
                return self.raise_act(&mut tree, c, slots, town, a, now);
            }
            Verb::Turn => {
                return self.turn_act(&mut tree, c, town, a, now);
            }
            Verb::Take | Verb::Unseat | Verb::Put => {
                // A lone holder of a seated part lays it down beside its bay (0.135 A2): it cannot carry it alone, and
                // B18 would keep it holding the part for good. Alone counts the members whose bodies are in the world
                // (a retired one leaves the crew, `Engine::holder_retired`; a body taken out at a restart has none).
                // #9084: a kept leave's lay-down counts only the members whose hands are on the part: a helper that
                // joined with its hands full is no holder, so the last holder lays the part down alone.
                let kept_step = self.leave_waits.contains_key(&a.id);
                // Where no member's hands are on it (a hold whose holds name nobody), every member present counts.
                let alone =
                    |activity: Id, members: &[replica::activity::Member], part: Option<Id>| {
                        let here: Vec<Id> = members
                            .iter()
                            .map(|m| m.body)
                            .filter(|b| c.body(*b).is_some())
                            .collect();
                        match part.and_then(|p| holders_on(&tree, activity, p)) {
                            Some(on) if kept_step && here.iter().any(|b| on.contains(b)) => {
                                here.into_iter().filter(|b| on.contains(b)).collect()
                            }
                            _ => here,
                        }
                    };
                if a.verb == Verb::Unseat
                    && let Some(activity) = a.target
                    && let Some(members) = self.activities.members(activity)
                    && let [m] =
                        alone(activity, members, param_id(&a.params, 1, "").ok()).as_slice()
                    && *m == a.body
                {
                    let part = param_id(&a.params, 1, "take-needs-a-part")?;
                    // #9477: asked for, so it ends with its act, unless that is a kept leave's own step
                    // (`crate::answers::asks_a_part`); the other lay-down is in `Engine::holder_retired`.
                    return self.lay_down(
                        &mut tree,
                        c,
                        (a.id, a.soul),
                        activity,
                        a.body,
                        part,
                        now,
                    );
                }
                // #5067 item 3: who still holds the crew's part, and where, for a put's reach.
                let carriers = match (a.verb, a.target) {
                    (Verb::Put, Some(t)) => self.reaches(&tree, c, slots, t),
                    _ => Vec::new(),
                };
                let joined_take = a.verb == Verb::Unseat
                    && a.target
                        .and_then(|crew| steps::member_parent(&tree, crew))
                        .and_then(|parent| tree.node(tree.handle(parent)?))
                        .is_some_and(|n| self.member_takes_apart(n.kind()));
                // #9142: a crew of a build takes a loose part off one of its floors as it would take a seated one out.
                let fetched = (a.verb == Verb::Unseat)
                    .then(|| {
                        let crew = a.target?;
                        steps::member_parent(&tree, crew)?;
                        let plan = goal_of(&tree, crew)?.0;
                        let ground = tree.node(tree.handle(plan)?)?.parent()?;
                        let part = param_id(&a.params, 1, "").ok()?;
                        steps::lies_above::lies_above(&tree, part, (plan, ground)).then_some(plan)
                    })
                    .flatten();
                let joined_take = joined_take || fetched.is_some();
                let asm = self
                    .asm
                    .as_mut()
                    .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
                let activity = target("part-needs-a-crew")?;
                let members = self
                    .activities
                    .members(activity)
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                if !members.iter().any(|m| m.body == a.body) {
                    return Err(not_a_carrier(&self.activities, activity, a.body));
                }
                // #9084, #9096: a part its crew holds is taken by its holders first, as B18 reads them
                // ([`grips::holders_first`]): its front and back are its first two holders, never a member that joined
                // holding nothing of it. A kept leave's lay-down is carried by its holders alone, never by a helper
                // (its hands may be full).
                let ordered: Vec<_>;
                let members = match param_id(&a.params, 1, "take-needs-a-part") {
                    Ok(part) if a.verb != Verb::Put => {
                        let holds = holds_on(&tree, activity);
                        let bodies: Vec<Id> = members.iter().map(|m| m.body).collect();
                        let on = grips::holders_of(holds.as_ref(), part).unwrap_or_default();
                        let only = a.verb == Verb::Unseat
                            && kept_step
                            && members.iter().any(|m| on.contains(&m.body));
                        ordered = grips::holders_first(&bodies, holds.as_ref(), part)
                            .into_iter()
                            .filter(|b| !only || on.contains(b))
                            .filter_map(|b| members.iter().find(|m| m.body == b).cloned())
                            .collect();
                        ordered.as_slice()
                    }
                    _ => members,
                };
                // A crew of any size the carry takes (0.135 C5): its first two are its front and back, its sides
                // walk beside the part.
                let (front, back) = match members {
                    [f, b, ..] => (f.body, b.body),
                    _ => {
                        return Err(refusal(
                            "crew.size",
                            format!("{} has {} members", show(activity), members.len()),
                        ));
                    }
                };
                let ((ground, f), (_, k)) = (stands(c, front)?, stands(c, back)?);
                // #8784: a take or an unseat lifts its part, so as a lift is: every member on one floor, one that
                // stays put; no position is read across frames.
                if matches!(a.verb, Verb::Take | Verb::Unseat)
                    && !self.carries.contains_key(&activity)
                {
                    one_floor(&tree, activity, ground, one_node(c, members))?;
                }
                let by = (a.id, a.soul);
                if a.verb == Verb::Put {
                    let Some(carry) = self.carries.get(&activity) else {
                        // #5373: the same put asked again, its part on its way in or seated there, is already done.
                        let to = a.params.get(&1).and_then(|v| read_id(v).ok());
                        let slot = match a.params.get(&2) {
                            Some(Value::Uint(n)) => Some(*n),
                            _ => None,
                        };
                        let part = holds_on(&tree, activity).map(|h| h.load);
                        let going = asm
                            .setting_to(activity)
                            .is_some_and(|t| Some(t) == to.map(|to| (to, slot)));
                        let seated = matches!((to, slot, part), (Some(to), Some(k), Some(p))
                            if crate::assembly::in_slot(&tree, to, k) == Some(p));
                        if let (true, Some(p)) = (going || seated, part) {
                            return self.already(&mut tree, a, now, (activity, p), "part:put");
                        }
                        return Err(self.not_held(activity));
                    };
                    // #5067: a put waits for the lift's track to end; none while the load goes down.
                    if carry.lifting() {
                        self.hold(activity, a);
                        return Ok(());
                    }
                    if carry.lowering() {
                        return Err(refusal("carry-setting-down", show(activity)));
                    }
                    let from = carry
                        .track
                        .last()
                        .map(|(_, p, q)| (*p, *q))
                        .ok_or_else(|| refusal("part.not-held", show(activity)))?;
                    let to = param_id(&a.params, 1, "part-needs-a-place")?;
                    let slot = match a.params.get(&2) {
                        Some(Value::Uint(n)) => Some(*n),
                        None => None,
                        _ => return Err(refusal("part-needs-a-place", "parameter 2: a slot")),
                    };
                    let point = param_point(&a.params, 3, "part-needs-a-place")?;
                    let joins = match a.params.get(&4) {
                        Some(Value::Array(v)) => Some(
                            v.iter()
                                .map(read_id)
                                .collect::<Result<Vec<_>, _>>()
                                .map_err(|_| refusal("part-joins", "parameter 4: ids"))?,
                        ),
                        None => None,
                        _ => return Err(refusal("part-joins", "parameter 4: ids")),
                    };
                    // #9186: one crew's search goes on in a tick, each in turn; any other put is worked on at once.
                    if asm.waits_turn(activity, (to, slot), from.0, &carriers, now) {
                        return Err(refusal(crate::assembly::SEARCHING, show(activity)));
                    }
                    let reach = slots.shared_reach(&[front, back]);
                    // #5067: a carrier may walk beside the part where every step of the straight way is ground its
                    // body stands on, and the world is not carrying it already.
                    let record = crate::assembly::search::Recording::default();
                    let bodies: &Controller = c;
                    let walkable = |body: Id, a: Vec3, b: Vec3| {
                        record.walk(a, b, None);
                        !bodies.carried(body) && way_is_ground(bodies, town, ground, body, a, b)
                    };
                    // FOR-FABLE 6: what a feed over the parts it rests on asks of the ground's fixed geometry, read
                    // only when the straight set-in is not admitted.
                    let load = carry.load;
                    let floor = from.0.y - load.carried;
                    let fixed = std::cell::OnceCell::new();
                    let loads = &self.loads;
                    let geometry = |t: &Tree| {
                        fixed.get_or_init(|| bay_fixed(t, loads, ground, to, activity, floor))
                    };
                    let clear = |t: &Tree,
                                 a: (Vec3, replica::pose::Quat),
                                 b: (Vec3, replica::pose::Quat)| {
                        record.load(&load, floor, a, Some(b));
                        match geometry(t) {
                            Some(fx) => sim::activity::carry::node_way(fx, &load, floor, a, b),
                            None => Err(refusal("carry-geometry", show(ground))),
                        }
                    };
                    // #8511: the straight set-in, judged as the way out of its place the other way round, against
                    // installed material as a carry's steps read it.
                    let material = std::cell::OnceCell::new();
                    let installed_at = |t: &Tree| {
                        material
                            .get_or_init(|| {
                                // The part is in its crew's hands, so no box of it is installed: nothing
                                // is left out (the crew's own id names no part).
                                installed(t, loads, ground, activity)
                                    .map(|(fx, parts)| (fx.seen_from(floor).into_owned(), parts))
                            })
                            .as_ref()
                    };
                    let straight =
                        |t: &Tree,
                         hands: (Vec3, replica::pose::Quat),
                         place: (Vec3, replica::pose::Quat)| {
                            let Some((fx, parts)) = installed_at(t) else {
                                return Err(refusal("carry-geometry", show(ground)));
                            };
                            match sim::assembly::straight(fx, &load, floor, place, hands)? {
                                None => Ok(()),
                                Some((k, at)) => Err(crate::assembly::way_blocked(
                                    None,
                                    format!(
                                        "would pass through {} on its way in, {}",
                                        met_words(
                                            fx,
                                            &Material {
                                                tree: t,
                                                loads,
                                                ground,
                                                floor,
                                                parts,
                                            },
                                            k
                                        ),
                                        undersides(&load, floor, at, place)
                                    ),
                                )
                                .refusal),
                            }
                        };
                    let planned = |t: &Tree,
                                   hands: (Vec3, replica::pose::Quat),
                                   place: (Vec3, replica::pose::Quat),
                                   reach: &dyn Fn((Vec3, replica::pose::Quat)) -> R<()>| {
                        let ask = sim::assembly::Ask {
                            fixed: &installed_at(t)?.0,
                            load: &load,
                            floor,
                            place,
                            hands,
                            held: None,
                            reach,
                        };
                        sim::assembly::into(&ask).ok().filter(|legs| legs.len() > 1)
                    };
                    let meets = |fx: &sim::activity::carry::Fixed, a, b| {
                        sim::activity::carry::node_way(fx, &load, floor, a, b)
                            .is_err_and(|r| r.name == crate::assembly::WAY_BLOCKED)
                    };
                    let bears = |t: &Tree, at: (Vec3, replica::pose::Quat)| {
                        record.load(&load, floor, at, None);
                        geometry(t).as_ref().is_some_and(|fx| {
                            sim::activity::carry::node_bears(fx, &load, floor, at).unwrap_or(false)
                        })
                    };
                    // A carrier walks beside a fed part over ground, and through no part of the holder at a body's
                    // height, its body of its own size class's radius (#7584). #9172: a seated part is its own boxes
                    // there ([`installed`]), so a carrier walks on between the posts of an open one.
                    let walk = |t: &Tree, body: Id, a: Vec3, b: Vec3| {
                        // A refused foothold already records the surface and body. Only a
                        // walk over ground consults the installed material beside it.
                        if !walkable(body, a, b) {
                            return false;
                        }
                        let radius = class_radius(bodies, body);
                        record.walk(a, b, Some(radius * 1000));
                        installed_at(t).is_some_and(|(fx, _)| walks_beside(fx, a, b, radius))
                    };
                    let radius = |b: Id| class_radius(bodies, b);
                    // #9131: the members apart from the crew, each where it stands in the carry's frame, and the
                    // part's grips as its node holds it: one apart takes a grip nobody holds once it reaches one, with
                    // its hands free for it.
                    let on = holds_on(&tree, activity).map_or(activity, |h| h.load);
                    let all = self.activities.everyone(activity).unwrap_or_default();
                    let stays = hand_down::stand_apart(
                        (&tree, bodies, &*slots, &self.rules),
                        (ground, on),
                        all.iter()
                            .map(|m| m.body)
                            .filter(|b| !members.iter().any(|k| k.body == *b)),
                    );
                    let grips_held = Self::grips_held(
                        [&self.grips, &self.hand_overs],
                        &self.loads,
                        &tree,
                        activity,
                    );
                    let grip_points: Vec<crate::held_way::Grip> =
                        grips_held.iter().map(|g| g.0.clone()).collect();
                    // #9142: how high its node is once it is over the heads of those who carry it.
                    let over = |crew: &[crate::assembly::Carrier], turn: replica::pose::Quat| {
                        hand_down::over_heads(bodies, &load, crew, turn)
                    };
                    let into =
                        |c: &crate::assembly::Carrier, a, b| goes_into(bodies, &load, c, [a, b]);
                    let reads = |t: &Tree| crate::assembly::Reads {
                        fixed: geometry(t).clone(),
                        ground: town.versions.of(ground),
                        carriers: carriers
                            .iter()
                            .map(|c| (body_class(bodies, c.body), bodies.carried(c.body)))
                            .collect(),
                    };
                    let feed = crate::assembly::Feed {
                        load: steps::member_parent(&tree, activity)
                            .is_none()
                            .then_some(&load),
                        most: 2 * load.half_length + crate::assembly::PUT_REACH,
                        half_length: load.half_length,
                        place: load.places()[1],
                        clear: &clear,
                        straight: &straight,
                        planned: &planned,
                        meets: &meets,
                        bears: &bears,
                        walk: &walk,
                        radius: &radius,
                        apart: &stays,
                        grips: &grip_points,
                        over: &over,
                        into: &into,
                        reads: &reads,
                    };
                    // #5612: what a put's step of its own carrier just clear of its part is judged against, read only
                    // when one is tried: how another body is, and the fixed geometry with every part seated on it.
                    let seated = std::cell::OnceCell::new();
                    let entries = self.entries.clone();
                    let around = crate::assembly::Around {
                        points: &|t, thing, slot| {
                            crate::edit_places::point_of(t, &entries, thing, slot)
                        },
                        level: &|w| level_pass(bodies, town, ground, w),
                        body: &|b| {
                            let lies = bodies.input(b)?.stance == sim::controller::Stance::Lie;
                            Some((lies, bodies.build(b)?))
                        },
                        clear: &|t, a, b, r| {
                            seated
                                .get_or_init(|| fixed_seated(t, loads, ground).ok())
                                .as_ref()
                                .is_some_and(|(f, _)| crate::assembly::walk_clear(f, a, b, r))
                        },
                    };
                    // #5528: each carrier's place, as a crew walk keeps it (`carry_follows`): from its carriers'
                    // middle, the front half the span ahead, the back half behind, each side where it stood at the
                    // take; #7579: in the frame of the node they hold off that middle, so where each stood from the
                    // part at the take (a crew of two classes takes it off its middle, each beyond its own cut).
                    let places: Vec<(Id, Vec3)> = members
                        .iter()
                        .enumerate()
                        .filter_map(|(n, m)| {
                            let p = match n {
                                0 => [carry.span / 2, 0],
                                1 => [-carry.span / 2, 0],
                                _ => carry.sides.iter().find(|(b, _)| *b == m.body)?.1,
                            };
                            Some(carry.place_from_node(p).map(|o| (m.body, o)))
                        })
                        .collect::<Result<_, _>>()?;
                    let world = crate::assembly::search::World {
                        record: &record,
                        load,
                        floor,
                        sizes: &|body| (bodies.build(body).map(|b| b.size), bodies.carried(body)),
                        surface: &|size| town.surfaces_for(size)?.get(&ground),
                        fixed: &|t| geometry(t).as_ref(),
                        installed: &|t| installed_at(t).map(|v| &v.0),
                    };
                    let put = asm.put_in(
                        &mut tree,
                        &self.activities,
                        &self.mint,
                        now,
                        by,
                        activity,
                        (to, slot, point),
                        joins,
                        reach,
                        from,
                        ground,
                        apart(f, k),
                        &carriers,
                        &places,
                        &walkable,
                        Some(&feed),
                        &around,
                        Some(&world),
                    );
                    asm.put_ended(activity, put.as_ref().err().map(|r| r.name));
                    let (effects, walks) = put?;
                    // Before any track, grip or transfer is installed, including a straight fit. #9097: each body in a
                    // place where its entry puts it, read once for the whole check.
                    let places_at = carry_room::places_at(
                        &tree,
                        bodies,
                        Some(&|t: &Tree, thing, slot| {
                            crate::edit_places::point_of(t, &entries, thing, slot)
                        }),
                        now,
                    );
                    // #9242: what a body it is refused for has to stand clear of.
                    let mut needs = None;
                    let fits = asm.check_fit(activity, |s, closed| {
                        fit_room::Fit::new(&tree, bodies, activity, &load, &places_at, closed)
                            .preview(s)
                            .inspect_err(|why| {
                                if let Some(sim::activity::Tested::Body(id)) = &why.tested {
                                    let ways = steps::put_ways(&tree, bodies, (activity, s), &load);
                                    needs = ways.map(|ways| (*id, ways));
                                }
                            })
                    });
                    self.put_needs.remove(&activity);
                    self.put_needs.extend(needs.map(|n| (activity, n)));
                    fits?;
                    if asm.feeding(activity)
                        && let Some(h) = holds_on(&tree, activity)
                    {
                        self.fed_holds.insert(activity, h);
                    }
                    let takes: Vec<(crate::held_way::Grip, grips::Hold)> = asm
                        .taking(activity)
                        .into_iter()
                        .filter_map(|(body, at)| {
                            let (grip, hold) = grips_held.iter().find(|g| g.0.at == at)?;
                            let hold = grips::Hold {
                                body,
                                ..hold.clone()
                            };
                            Some((grip.clone(), hold))
                        })
                        .collect();
                    if !takes.is_empty() {
                        self.fed_takes.insert(activity, takes);
                    }
                    for w in walks {
                        if let Err(r) =
                            walk_track(c, ground, &w).and_then(|track| c.carry(w.body, track))
                        {
                            eprintln!("worldd: {} did not walk beside its part: {r}", show(w.body));
                        }
                    }
                    if let Some(carry) = self.carries.remove(&activity) {
                        self.set_sides.insert(activity, carry.sides);
                        self.set_held
                            .insert(activity, (carry.load, carry.held, carry.across));
                    }
                    // Each carrier faces its hold as the part is set in.
                    face_holds(c, &carriers, from);
                    self.push(effects, Some(by));
                    // #5067: the set-in is a track as a lift's is, said `souls:fit` from now to its end; the holds stay
                    // carried on it, until the part is seated (`souls:fitted`, then held or let go).
                    let until = self.asm.as_ref().and_then(|s| {
                        s.tracks(now)
                            .into_iter()
                            .find(|t| t.activity == activity)
                            .map(|t| t.until)
                    });
                    let word = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
                    let part = holds_on(&tree, activity).map(|h| h.load);
                    if let (Some(t1), Some(part)) = (until, part) {
                        self.activities.next = tree.next();
                        if let Err(r) = self.activities.carry_track(
                            &mut tree,
                            activity,
                            part,
                            "souls:fit",
                            (now, t1),
                            None,
                            word,
                        ) {
                            eprintln!("worldd: a set-in's track was not said: {r}");
                        }
                    }
                } else {
                    let part = param_id(&a.params, 1, "take-needs-a-part")?;
                    // #5533: asked while the crew's part is on its way down (a carry broken off), it waits until the
                    // part rests, then takes it (before, it was answered already done and the part came to rest out of
                    // the crew's hands).
                    if self.carries.get(&activity).is_some_and(Carry::lowering) {
                        // [`Engine::hold`], by its field: the crew's assembly is borrowed here.
                        self.held.entry(activity).or_default().push(a.clone());
                        return Ok(());
                    }
                    let in_hands =
                        crate::assembly::in_slot(&tree, activity, sim::activity::carry::SLOT)
                            == Some(part);
                    // #5533: the part still in the crew's slot came to rest this tick ([`Engine::landed`]), its move to
                    // the ground not yet in the tree the act reads: run again next tick, once (it is cleared then).
                    if in_hands && self.landed.contains(&activity) {
                        self.rerun.push(a.clone());
                        return Ok(());
                    }
                    // #5373: the part already in the crew's hands (taken, or on its way there) is already done.
                    if in_hands {
                        let step = if a.verb == Verb::Unseat {
                            "part:unseat"
                        } else {
                            "part:take"
                        };
                        return self.already(&mut tree, a, now, (activity, part), step);
                    }
                    if self.carries.contains_key(&activity) {
                        return Err(refusal("carry-lifted", show(activity)));
                    }
                    // #7136: a part whose entry does not read is not taken ([`Engine::readable`]; the assembly is
                    // borrowed here, so its field is read).
                    let node = tree.handle(part).and_then(|h| tree.node(h));
                    if let Some(why) = node.and_then(|n| self.unread.get(plain(n.kind().as_str())))
                    {
                        return Err(why.clone());
                    }
                    // A part is taken by as many as carry it (0.135 C6: its `carry_crew`, else its hold crew) and by no
                    // more than its grips take (C5): a shade cloth by four to six. Refused before anyone moves.
                    if let Some(load) = tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| self.loads.for_kind(n.kind().as_str()).copied())
                    {
                        let n = members.len();
                        if (n as u64) < load.crew {
                            return Err(refusal(
                                "carry-crew-too-small",
                                format!("{n} taking {}; it takes {}", show(part), load.crew),
                            ));
                        }
                        if n > load.most() {
                            return Err(refusal(
                                "carry-crew-too-large",
                                format!(
                                    "{n} taking {}; its grips take {}",
                                    show(part),
                                    load.most()
                                ),
                            ));
                        }
                    }
                    // #5067: every carrier, where it stands, for its reach of the hold the carry's rule gives it.
                    let stood = |body: Id, feet: Vec3| crate::assembly::Stood {
                        body,
                        feet,
                        more: reach_more(c, body),
                        reach: slots.reach_of(body),
                    };
                    let beside = members[2..]
                        .iter()
                        .map(|m| stands(c, m.body).map(|(_, at)| stood(m.body, at)))
                        .collect::<R<Vec<_>>>()?;
                    let kind = tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .map(|n| plain(n.kind().as_str()).to_owned());
                    let admitted = kind
                        .as_deref()
                        .and_then(|k| self.loads.get(k))
                        .map(|l| for_ends(*l, c, front, back))
                        .transpose()?;
                    let crew_at = |f: Vec3, k: Vec3| {
                        kind.as_deref().and_then(|kind| {
                            Some(crate::assembly::Crew {
                                grips: self.grips.get(kind)?,
                                load: admitted.as_ref()?,
                                front: stood(front, f),
                                back: stood(back, k),
                                sides: &beside,
                            })
                        })
                    };
                    let reach = slots.shared_reach(&[front, back]);
                    // #9142: a part that those who carry it do not reach in its place is handed down to them by the
                    // members apart from them who do, on another level. It leaves its place from as high as those reach.
                    let above = match (a.verb, tree.handle(part).zip(tree.handle(ground))) {
                        (Verb::Unseat, Some((ph, gh)))
                            if fetched.is_none() && beside.is_empty() =>
                        {
                            let at = sim::ground::scene::xform_to(&tree, ph, gh);
                            let feet = (f.y + k.y) / 2;
                            let all = self.activities.everyone(activity).unwrap_or_default();
                            let apart = all.iter().map(|m| m.body);
                            let apart = apart.filter(|b| !members.iter().any(|m| m.body == *b));
                            let own = kind.as_deref().and_then(|k| self.grips.for_kind(k));
                            let grips: Vec<Vec3> = at.map_or_else(
                                |_| Vec::new(),
                                |at| {
                                    let there =
                                        |g: &Grip| at.pos.plus(at.rot.rotate(g.at).ok()?).ok();
                                    own.into_iter().flatten().filter_map(there).collect()
                                },
                            );
                            if hand_down::beyond(&grips, feet.saturating_add(reach)) {
                                let read = (&tree, &*c, &*slots, &self.rules);
                                hand_down::stand_apart(read, (ground, part), apart)
                            } else {
                                Vec::new()
                            }
                        }
                        _ => Vec::new(),
                    };
                    let reach = hand_down::reach_with(reach, (f.y + k.y) / 2, &above);
                    // #7310: an unseat's ends are squared onto the part's line, and one gripped at its place between
                    // what stands at the part's ends, with no way across the part's line, is walked out on its own line
                    // from its hold as the part comes out ([`crate::assembly::unseat_place`]); each walk is judged as a
                    // put's step of its own carrier is, and the take is judged from where they go, else taken from
                    // where they stand with no walk ([`crate::assembly::unseat_ends`]).
                    let mut out = Vec::new();
                    let original = [(front, f), (back, k)];
                    let mut stride = None;
                    let (f, k) = match (a.verb, crew_at(f, k)) {
                        (Verb::Unseat, Some(crew)) => {
                            let check = |(f, k): (Vec3, Vec3), crew: &crate::assembly::Crew| {
                                asm.take_check(
                                    &tree,
                                    &self.activities,
                                    activity,
                                    part,
                                    (f, k),
                                    ground,
                                    true,
                                    reach,
                                    Some(crew),
                                )
                            };
                            match check((f, k), &crew) {
                                // #9169: where the world refuses a part with no clear way, its carriers are
                                // judged where they stand, hands on the part before it moves: nobody is stepped
                                // anywhere first. #9142: nor are two who stand where they fetch a part off a floor.
                                Ok(_)
                                    if fetched.is_some()
                                        || !above.is_empty()
                                        || crate::assembly::way_refuses() =>
                                {
                                    (f, k)
                                }
                                Ok((t, _)) => {
                                    let (len, (dx, dz)) =
                                        (apart(f, k).max(1), (f.x - k.x, f.z - k.z));
                                    let side =
                                        crew.load.half_width + sim::activity::carry::SIDE_REACH;
                                    let across = [-dz * side / len, dx * side / len];
                                    // The part's middle and long axis where it is seated, for each end's own place.
                                    let (lay, load) = (t.lay, crew.load);
                                    let axis = load.lies_along(lay.1).ok().flatten();
                                    let middle = lay.1.rotate(load.middle).ok().map(|m| {
                                        Vec3::new(lay.0.x + m.x, lay.0.y + m.y, lay.0.z + m.z)
                                    });
                                    let wanted: Vec<_> = [front, back]
                                        .iter()
                                        .filter_map(|body| {
                                            let e = t.carriers.iter().find(|e| e.body == *body)?;
                                            let g = t.to.1.rotate(e.grip).ok()?;
                                            let hold = Vec3::new(t.to.0.x + g.x, 0, t.to.0.z + g.z);
                                            let place = match (middle, axis) {
                                                (Some(m), Some(a)) => crate::assembly::end_place(
                                                    hold,
                                                    m,
                                                    a,
                                                    load.reach(),
                                                    e.feet,
                                                ),
                                                _ => None,
                                            };
                                            let to = crate::assembly::unseat_place(
                                                e,
                                                t.to,
                                                place,
                                                across,
                                                &|p, q| way_is_ground(c, town, ground, *body, p, q),
                                            )?;
                                            Some((*e, to))
                                        })
                                        .collect();
                                    let walks = match wanted.is_empty() {
                                        true => Vec::new(),
                                        false => {
                                            let seated = std::cell::OnceCell::new();
                                            let loads = &self.loads;
                                            let bodies = &*c;
                                            let entries = self.entries.clone();
                                            let around = crate::assembly::Around {
                                                points: &|t, thing, slot| {
                                                    crate::edit_places::point_of(
                                                        t, &entries, thing, slot,
                                                    )
                                                },
                                                level: &|w| level_pass(bodies, town, ground, w),
                                                body: &|b| {
                                                    let lies = bodies.input(b)?.stance
                                                        == sim::controller::Stance::Lie;
                                                    Some((lies, bodies.build(b)?))
                                                },
                                                clear: &|t, a, b, r| {
                                                    seated
                                                        .get_or_init(|| {
                                                            fixed_seated(t, loads, ground).ok()
                                                        })
                                                        .as_ref()
                                                        .is_some_and(|(f, _)| {
                                                            crate::assembly::walk_clear(f, a, b, r)
                                                        })
                                                },
                                            };
                                            let walkable = |body: Id, p: Vec3, q: Vec3| {
                                                !bodies.carried(body)
                                                    && way_is_ground(
                                                        bodies, town, ground, body, p, q,
                                                    )
                                            };
                                            let crew_ids: Vec<Id> =
                                                members.iter().map(|m| m.body).collect();
                                            asm.unseat_steps(
                                                &tree,
                                                ground,
                                                now,
                                                &crew_ids,
                                                &t.carriers,
                                                t.to,
                                                &wanted,
                                                &walkable,
                                                &around,
                                            )
                                            .unwrap_or_default()
                                        }
                                    };
                                    let busy = c.carried(front) || c.carried(back);
                                    if joined_take {
                                        stride = unseat_stride(self.controller_tick, &walks);
                                    }
                                    let ([f, k], walks) = crate::assembly::unseat_ends(
                                        [(front, f), (back, k)],
                                        walks,
                                        busy,
                                        &mut |[f, k]| {
                                            crew_at(f, k).is_some_and(|crew| {
                                                check((f, k), &crew).is_ok_and(|(t, _)| {
                                                    !joined_take || ends_reach(&t, original, stride)
                                                })
                                            })
                                        },
                                    );
                                    out = walks;
                                    (f, k)
                                }
                                Err(_) => (f, k),
                            }
                        }
                        _ => (f, k),
                    };
                    // #9169: where the world refuses a part with no clear way, a part that rests on others is fed
                    // out by a crew of two: when the take is refused from where they stand, and they stand where
                    // the feed in would have left them, it is taken as from the ends they come to.
                    let take_from = |(f, k): (Vec3, Vec3)| {
                        let crew = crew_at(f, k);
                        asm.take_check(
                            &tree,
                            &self.activities,
                            activity,
                            part,
                            (f, k),
                            ground,
                            true,
                            reach,
                            crew.as_ref(),
                        )
                    };
                    let feeds_out = a.verb == Verb::Unseat
                        && (joined_take || crate::assembly::way_refuses())
                        && beside.is_empty()
                        && above.is_empty();
                    // #9142: two who fetch a part off a floor were sent to the ends of that way.
                    let mut fed_out = None;
                    if !above.is_empty()
                        && let (Some(l), Some(kind)) = (admitted.as_ref(), kind.as_deref())
                    {
                        let points = |slot| -> Vec<crate::held_way::Grip> {
                            let held = self
                                .grips
                                .for_kind(kind)
                                .and_then(|g| grips::assign(g, l, slot, front, back, &[]).ok());
                            let held = held.unwrap_or_default();
                            let grips = [&self.grips, &self.hand_overs];
                            let points = grip_points(grips, (kind, l), (part, slot), &held);
                            points.into_iter().map(|g| g.0).collect()
                        };
                        let read = (&tree, &self.loads, &*c);
                        let ends = [f, k];
                        let parts = (ground, part, l);
                        fed_out = Some(hand_down::handed_out(
                            read,
                            parts,
                            ends,
                            (&above, &points),
                            &take_from,
                        )?);
                    }
                    if feeds_out
                        && let Some(l) = admitted.as_ref()
                        && (fetched.is_some() || take_from((f, k)).is_err())
                    {
                        match kept_feed(
                            &mut self.feeds_kept,
                            activity,
                            (part, [(front, f), (back, k)], now),
                            || {
                                let ends = [(front, f), (back, k)];
                                feed_out(
                                    &tree,
                                    &self.loads,
                                    c,
                                    town,
                                    (ground, fetched),
                                    part,
                                    l,
                                    ends,
                                    &take_from,
                                )
                            },
                        ) {
                            Ok(plan) => fed_out = plan,
                            // One of its two stands in place for the feed out: the other is told where it stands.
                            Err((Some(n), _, placed)) if placed > 0 => {
                                let ends = ((front, f), (back, k));
                                let asker = Some((a.body, town.ground));
                                let t = grip_told(n, ground, ends, &[], part, asker);
                                self.told = t.place;
                                return Err(t.refusal);
                            }
                            Err(_) => {}
                        }
                    }
                    let stand = (f, k);
                    let (f, k) = fed_out.as_ref().map_or((f, k), |p| p.ends);
                    let crew = crew_at(f, k);
                    // #8800: as a lift's carriers, each with the hands its grip takes, before anything is written.
                    let checked = asm.take_check_told(
                        &tree,
                        &self.activities,
                        activity,
                        part,
                        (f, k),
                        ground,
                        a.verb == Verb::Unseat,
                        reach,
                        crew.as_ref(),
                    );
                    let (check, slot) = match checked {
                        Ok(v) => v,
                        // #8833: a carrier told where to stand for its grip: the place leaves with this act's
                        // refusal, a fact for the one that asked when it is the one out of reach.
                        Err(n) => {
                            let sides: Vec<(Id, Vec3)> =
                                beside.iter().map(|s| (s.body, s.feet)).collect();
                            let ends = ((front, f), (back, k));
                            let asker = Some((a.body, town.ground));
                            let t = grip_told(n, ground, ends, &sides, part, asker);
                            self.told = t.place;
                            return Err(t.refusal);
                        }
                    };
                    hands_free(c, &tree, &self.rules, part, needs(&check.carriers))?;
                    // #9169: each carrier reaches its grip where the part is seated before it moves; one who does
                    // not is told where to stand, as a take tells it.
                    if a.verb == Verb::Unseat
                        && (joined_take || crate::assembly::way_refuses())
                        && fed_out.is_none()
                        && let Some((body, o)) = off_seat(&check, front, back)
                    {
                        // One of its two already stands in place for a feed out: the other is told its place there.
                        if feeds_out
                            && let Some(l) = admitted.as_ref()
                            && let Err((Some(n), _, placed)) = kept_feed(
                                &mut self.feeds_kept,
                                activity,
                                (part, [(front, stand.0), (back, stand.1)], now),
                                || {
                                    let ends = [(front, stand.0), (back, stand.1)];
                                    feed_out(
                                        &tree,
                                        &self.loads,
                                        c,
                                        town,
                                        (ground, fetched),
                                        part,
                                        l,
                                        ends,
                                        &take_from,
                                    )
                                },
                            )
                            && placed > 0
                        {
                            let ends = ((front, stand.0), (back, stand.1));
                            let asker = Some((a.body, town.ground));
                            let t = grip_told(n, ground, ends, &[], part, asker);
                            self.told = t.place;
                            return Err(t.refusal);
                        }
                        let here = check
                            .carriers
                            .iter()
                            .find(|e| e.body == body)
                            .map(|e| e.feet);
                        let to = here.map(|h| Vec3::new(o.to[0], h.y, o.to[1]));
                        let clear = here
                            .zip(to)
                            .is_some_and(|(h, to)| way_is_ground(c, town, ground, body, h, to));
                        if !clear {
                            return Err(refusal(
                                o.name,
                                format!(
                                    "{}; it has no straight way on the ground to within reach of that grip; next: \
                                     carry leave {}",
                                    o.words,
                                    show(activity)
                                ),
                            ));
                        }
                        let sides: Vec<(Id, Vec3)> =
                            beside.iter().map(|s| (s.body, s.feet)).collect();
                        let ends = ((front, f), (back, k));
                        let asker = Some((a.body, town.ground));
                        let t = grip_told(NoLift::OffGrip(o), ground, ends, &sides, part, asker);
                        self.told = t.place;
                        return Err(t.refusal);
                    }
                    if joined_take && fed_out.is_none() {
                        crate::assembly::out_of_reach(&check.carriers, check.from)?;
                    }
                    // #8511: a seated part leaves its place on a way clear of installed material, or stays seated.
                    self.ways_out.remove(&activity);
                    let (mut off_middle, mut planned_out) = (false, None);
                    let seated_in = tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| Some((n.parent()?, n.slot())));
                    if let (Some(p), Some((node, slot))) = (fed_out, seated_in) {
                        // #9169: fed out, each leg swept and every hold judged by the feed's own admission.
                        let frame = replica::pose::Frame { node, slot };
                        planned_out = Some((frame, vec![p.start], reach, Some(p.fed)));
                    } else if a.verb == Verb::Unseat
                        && let Some(l) = admitted.as_ref()
                    {
                        let way = match way_out(
                            &tree,
                            &self.loads,
                            ground,
                            (activity, part),
                            l,
                            &check,
                            (slot, joined_take),
                        ) {
                            Ok(way) => way,
                            // #9169: no clear way from where its crew stands, and it is fed out from elsewhere:
                            // the one out of place is told where it stands for that.
                            Err(r) if feeds_out => {
                                let fed = kept_feed(
                                    &mut self.feeds_kept,
                                    activity,
                                    (part, [(front, stand.0), (back, stand.1)], now),
                                    || {
                                        let ends = [(front, stand.0), (back, stand.1)];
                                        feed_out(
                                            &tree,
                                            &self.loads,
                                            c,
                                            town,
                                            (ground, fetched),
                                            part,
                                            l,
                                            ends,
                                            &take_from,
                                        )
                                    },
                                );
                                let mut o = match fed {
                                    Err((Some(NoLift::OffGrip(o)), ..)) => o,
                                    // Fed out from nowhere: why, before its next step.
                                    Err((None, no, _)) => {
                                        let (met, next) = r
                                            .detail
                                            .split_once("; next: ")
                                            .unwrap_or((&r.detail, ""));
                                        let met =
                                            met.split(", its underside").next().unwrap_or(met);
                                        return Err(refusal(
                                            r.name,
                                            format!("{met}; not fed out: {no}; next: {next}"),
                                        ));
                                    }
                                    _ => return Err(r),
                                };
                                let why = r.detail.split(", its underside").next().unwrap_or("");
                                o.words = format!("{why}; {}", o.words);
                                let ends = ((front, stand.0), (back, stand.1));
                                let asker = Some((a.body, town.ground));
                                let t =
                                    grip_told(NoLift::OffGrip(o), ground, ends, &[], part, asker);
                                self.told = t.place;
                                return Err(t.refusal);
                            }
                            Err(r) => return Err(r),
                        };
                        if joined_take {
                            let mut at = check.from;
                            for &to in &way.legs {
                                if !reach_leg(&check.carriers, original, stride, at, to) {
                                    return Err(crate::assembly::way_blocked(None, format!("{} needs a stance that keeps every grip in reach; next: carry leave {}",show(part),show(activity))).refusal);
                                }
                                at = to;
                            }
                        }
                        off_middle = way.held;
                        if let (true, Some((node, slot))) = (way.legs.len() > 1, seated_in) {
                            let frame = replica::pose::Frame { node, slot };
                            planned_out = Some((frame, way.legs, reach, None));
                        }
                    }
                    let mut taken = asm.take(
                        &mut tree,
                        &self.activities,
                        &mut self.mint,
                        now,
                        by,
                        activity,
                        part,
                        (f, k),
                        ground,
                        a.verb == Verb::Unseat,
                        reach,
                        crew.as_ref(),
                    )?;
                    // #8511: its way to its carriers' middle is blocked and they reach it over where it sat: held there.
                    taken.held |= off_middle;
                    // The take is written: its planned track is kept for the commit ([`Engine::ways_out`]).
                    if let Some(way) = planned_out {
                        self.ways_out.insert(activity, way);
                    }
                    // Both ends were free of any track ([`crate::assembly::unseat_ends`]): each is carried on its walk now.
                    for w in &out {
                        if let Err(r) =
                            walk_track(c, ground, w).and_then(|track| c.carry(w.body, track))
                        {
                            eprintln!(
                                "worldd: {} did not walk out of its place: {r}",
                                show(w.body)
                            );
                        }
                    }
                    let (at, turn) = taken.to;
                    // #6152: a take its carriers all reach straight up holds its part there; any other at their middle.
                    let held = match taken.held {
                        true => Carry::straight_up(taken.from, taken.to),
                        false => taken.to,
                    };
                    face_holds(c, &taken.carriers, held);
                    // A crew's sides (0.135 C5) carry beside the part from where they stand at the take.
                    let sides = beside
                        .iter()
                        .map(|s| (s.body, Carry::place_of(f, k, s.feet)))
                        .collect::<Vec<_>>();
                    self.taking.insert(
                        activity,
                        (
                            ground,
                            at,
                            turn,
                            apart(f, k),
                            sides,
                            taken.from,
                            taken.lay,
                            taken.rested,
                            admitted,
                            a.verb == Verb::Unseat,
                            taken.held,
                        ),
                    );
                }
            }
            Verb::Lift | Verb::SetDown => {
                let activity = target("carry-needs-an-activity")?;
                // 0.135 C4: a carry is an activity whose kind has the slot a load rides in, for a thing.
                let kind = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .map(|n| n.kind().as_str().to_owned())
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                let carries = is_carry(&self.rules, &kind);
                if !carries {
                    return Err(refusal("not-a-carry", plain(&kind).to_owned()));
                }
                let members = self
                    .activities
                    .members(activity)
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                if !members.iter().any(|m| m.body == a.body) {
                    return Err(not_a_carrier(&self.activities, activity, a.body));
                }
                // R107: its front and back are its holders first, at the ends their holds have.
                let members = by_holders(&tree, activity, members);
                let crew = members.len();
                let (front, back) = match members.as_slice() {
                    [f, b, ..] => (f.body, b.body),
                    _ => return Err(refusal("carry-needs-two", show(activity))),
                };
                // 0.135 C5: the members after the first two carry beside the load, in join order. Only a lift reads
                // where they stand: a set-down never waits on a side whose body is gone.
                let side_bodies: Vec<Id> = members[2..].iter().map(|m| m.body).collect();
                let holders: Vec<Id> = members.iter().map(|m| m.body).collect();
                if !self.activities.started(activity) {
                    // Never without its reason: a member held by another activity, say, or no accept yet.
                    let why = self.activities.unstarted_why(activity).unwrap_or_default();
                    return Err(refusal(
                        "activity-not-started",
                        format!("{}: {why}", show(activity)),
                    ));
                }
                let ((ground, f), (_, k)) = (stands(c, front)?, stands(c, back)?);
                // #8784: a lift is made with every member on one floor, read in that floor's frame; and never on a
                // floor that may move (a deck on a course), whose frame a carry does not follow yet.
                if a.verb == Verb::Lift && !self.carries.contains_key(&activity) {
                    one_floor(&tree, activity, ground, self.members_floor(c, activity))?;
                }
                // #9122: a carry reads its members in its own frame, wherever each stands.
                let (ground, f, k) = match self.carries.get(&activity).map(|k| k.ground) {
                    Some(g) => (
                        g,
                        stands_on(&tree, c, g, front)?,
                        stands_on(&tree, c, g, back)?,
                    ),
                    None => (ground, f, k),
                };
                // #5067: a lift or a set-down asked while the load is on its way down waits until it rests; a set-down
                // asked during the lift waits for the lift's end. #11174: one that somebody holds up ends for it
                // ([`Engine::lifts_given_up`]); with no room for the load, it is told who stands there.
                if a.verb == Verb::SetDown && self.ended_with_no_room(activity) {
                    let by = self.waiting_said.get(&activity).filter(|by| !by.is_empty());
                    let (why, next) = match by {
                        Some(by) => (
                            format!(
                                "{} stand{} where its load would rest, and nowhere beside is clear",
                                named(&tree, by),
                                if by.len() == 1 { "s" } else { "" }
                            ),
                            "it comes down once they stand clear",
                        ),
                        None => (
                            "no ground below its load or beside it is clear".to_owned(),
                            "it comes down once there is room",
                        ),
                    };
                    return Err(refusal(
                        replica::edit::BURIES,
                        format!(
                            "{}: {why}; next: ask them to stand clear, {next}",
                            show(activity)
                        ),
                    ));
                }
                if let Some(c) = self.carries.get(&activity)
                    && (c.lowering() || (a.verb == Verb::SetDown && c.lifting()))
                {
                    // #5373: a set-down asked while the load is already on its way down is already done.
                    if a.verb == Verb::SetDown && c.lowering() {
                        let board = c.board;
                        return self.already(
                            &mut tree,
                            a,
                            now,
                            (activity, board),
                            "carry:set-down",
                        );
                    }
                    self.hold(activity, a);
                    return Ok(());
                }
                // #7128: a lift or a landing waiting for its commit through the walkers' maps holds the crew's next
                // lift or set-down until it is written or refused.
                if self.carry_commits.contains_key(&activity)
                    || self.carry_landings.contains_key(&activity)
                {
                    self.hold(activity, a);
                    return Ok(());
                }
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                if a.verb == Verb::Lift {
                    if let Some(c) = self.carries.get(&activity) {
                        // #5373: the same lift asked again (by another member, say) is already done.
                        let board = c.board;
                        if a.params.get(&1).and_then(|v| read_id(v).ok()) == Some(board) {
                            return self.already(
                                &mut tree,
                                a,
                                now,
                                (activity, board),
                                "carry:lift",
                            );
                        }
                        return Err(refusal("carry-lifted", show(activity)));
                    }
                    let sides = side_bodies
                        .iter()
                        .map(|b| stands(c, *b).map(|(_, at)| (*b, at)))
                        .collect::<R<Vec<_>>>()?;
                    let board = param_id(&a.params, 1, "lift-needs-a-thing")?;
                    let to = param_point(&a.params, 2, "lift-destination")?;
                    // #5412: the lift's own checks, by which a crew's `ready` is judged too.
                    // #8833: a carrier told where to stand for its grip: the place leaves with this act's refusal.
                    let asker = Some((a.body, town.ground));
                    let checked = self.lift_check(
                        c,
                        &tree,
                        slots,
                        ground,
                        ((front, f), (back, k)),
                        &sides,
                        crew,
                        board,
                        asker,
                        now,
                    );
                    let (load, lay, facing, beside) = match checked {
                        Ok(v) => v,
                        Err(t) => {
                            self.told = t.place;
                            return Err(t.refusal);
                        }
                    };
                    let audience = tree
                        .handle(activity)
                        .and_then(|h| tree.node(h))
                        .map(|n| n.audience())
                        .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                    // #8446: a load lifted by two opposed side holds keeps its own place and turn and goes straight up.
                    let by_sides = self.by_side_holds(&tree, board, &load, lay.1, crew)?;
                    // #8486: so does one whose way to its carriers' middle goes through one of them.
                    let kept = by_sides || beside;
                    if kept {
                        // It is never turned to its carriers' line, and a way to a destination is searched for a load
                        // held along that line: not proven for this one.
                        if to.is_some() {
                            return Err(refusal(
                                "carry-unproven",
                                format!(
                                    "{}: a load lifted from beside it is held where it lies and not turned, so its way \
                                     to a destination is not proven; next: carry:lift it with no destination, then \
                                     walk it",
                                    show(board)
                                ),
                            ));
                        }
                        // The whole rise before it changes hands: past every fixed thing and seated part of its
                        // ground, low ones too, read as its carriers' floor has them and as its steps will. Read with
                        // the load lifted on a private copy, so its own resting box is not over it (on a slope that box
                        // is measured from the ground under it, not from its carriers' feet).
                        let mut projected = tree.frozen();
                        let mut preview = Carry::new(
                            activity,
                            board,
                            ground,
                            audience,
                            self.header.clone(),
                            self.rules.clone(),
                        );
                        preview.load = load;
                        preview.lift_as(&mut projected, now, f, k, lay, transfer, true)?;
                        let fixed = fixed_seated(&projected, &self.loads, ground)
                            .map_err(|e| refusal("carry-geometry", e))?
                            .0;
                        let floor = (f.y + k.y) / 2;
                        let from = load.lying(lay)?;
                        let up = Carry::straight_up(from, Carry::pose_at(f, k, load.carried)?);
                        sim::activity::carry::rise_way(
                            &fixed.seen_from(floor),
                            &load,
                            from,
                            up,
                            floor,
                        )?;
                    }
                    // The scene a lift is read against, when it is: with a destination (its way) or as any lift not
                    // taken by its sides (#8885). #5571: the parts seated on the ground are in the load's way too, but
                    // never the load's own resting box (#6494: a creator's edit records it on a load it places).
                    // The lift is made on a private copy first, so the scene reads the load as carried, and
                    // every other obstacle stays; neither its effects nor that carry enter the engine.
                    let fixed = if to.is_some() || !kept {
                        let mut projected = tree.frozen();
                        let mut preview = Carry::new(
                            activity,
                            board,
                            ground,
                            audience,
                            self.header.clone(),
                            self.rules.clone(),
                        );
                        preview.load = load;
                        preview.lift(&mut projected, now, f, k, lay, transfer)?;
                        Some(
                            fixed_seated(&projected, &self.loads, ground)
                                .map_err(|e| refusal("carry-geometry", e))?
                                .0,
                        )
                    } else {
                        None
                    };
                    if let (false, Some(fixed)) = (kept, &fixed) {
                        // #8885: any other lift brings the load into its carriers' hands between them. As it is
                        // carried there it meets no fixed thing or seated part in the heights between its top where it
                        // lies and its top as carried (a ceiling or a shelf over a tall thing), or nothing is written:
                        // one outline, once a lift, read as its steps will read it. What it already meets where it
                        // lies is not counted. Here and not in the checks a crew's `ready` shares, which run more
                        // often than a lift and build no scene.
                        let floor = (f.y + k.y) / 2;
                        sim::activity::carry::lift_way(
                            &fixed.seen_from(floor),
                            &load,
                            load.lying(lay)?,
                            Carry::pose_at(f, k, load.carried)?,
                            floor,
                        )
                        .map_err(|r| refusal(r.name, format!("{}: {}", show(board), r.detail)))?;
                    }
                    let fixed = if to.is_some() { fixed } else { None };
                    let xz = |v: Vec3| [v.x, v.z];
                    // 0.135 R2, off the clock: the way to a destination is swept, and when the straight way clips one
                    // that turns the load is searched, on the way thread; the lift waits for it, nothing written, and
                    // runs again when it comes back. A way asked for other inputs (a carrier moved since, the ground
                    // changed) is asked again.
                    let way = match (to, fixed) {
                        (Some(to), Some(fixed)) => {
                            let ask = WayAsk {
                                intent: a.id,
                                load,
                                // #8784: read from its carriers' height, as its steps will read it.
                                fixed: Arc::new(fixed.seen_from((f.y + k.y) / 2).into_owned()),
                                front: xz(f),
                                back: xz(k),
                                to: xz(to),
                                back_to: None,
                            };
                            match found {
                                Some((asked, way)) if asked.same(&ask) => way?,
                                _ => {
                                    self.waiting.insert(a.id, a.clone());
                                    self.asked.push(ask);
                                    return Ok(());
                                }
                            }
                        }
                        _ => None,
                    };
                    let mut carry = Carry::new(
                        activity,
                        board,
                        ground,
                        audience,
                        self.header.clone(),
                        self.rules.clone(),
                    );
                    carry.load = load;
                    let out_start = self.out.len();
                    // #5067: the lift is a track from where the load lies up into its carriers' hands, said at once.
                    // #7128: it is written with the walkers' maps at the next tick, so it starts then; one written
                    // later starts when it is ([`Engine::lift_written`]).
                    let start = now + sim::activity::carry::HOIST_TICK;
                    // #8446: kept where it lies or brought to its carriers' middle, decided once above.
                    let times = carry.lift_as(&mut tree, start, f, k, lay, transfer, kept)?;
                    if beside {
                        carry.held_beside();
                    }
                    carry.sides = sides
                        .iter()
                        .map(|(b, at)| (*b, Carry::place_of(f, k, *at)))
                        .collect();
                    self.take(&mut carry, Some((a.id, a.soul)));
                    self.activities.next = tree.next();
                    let by = (start, Actor::Soul(a.soul), Cause::Intent(a.id));
                    self.activities.carry_track(
                        &mut tree,
                        activity,
                        board,
                        "souls:lift",
                        times,
                        None,
                        by,
                    )?;
                    // #5067: who holds which grip, said with the lift; and each carrier turns to face its hold.
                    self.grip(&mut tree, activity, board, &carry.sides, grips::CARRY, by);
                    if let Some((holding, node)) = &facing {
                        face_holds(c, holding, *node);
                    }
                    // 0.135 R2: a way that turns the load is kept on the carry and said to its carriers after the lift.
                    if let Some(way) = way {
                        self.activities
                            .carry_way(&mut tree, activity, board, &way, by)?;
                        carry.way = way;
                    }
                    // #7128: the lift takes the load off its ground, so it is written with the walkers' maps, as a
                    // crew's take is: prepared off the clock, then committed in one transaction. Its carry begins
                    // when it is written ([`Engine::lift_written`]); the intent is answered then.
                    self.collect(Some((a.id, a.soul)));
                    let effects = self.out.split_off(out_start);
                    self.carry_ready.push(crate::assembly::Ready {
                        by: Some((a.id, a.soul)),
                        activity,
                        step: crate::assembly::Step::GenericLift,
                        effects,
                        holders: self.holders(activity),
                    });
                    self.carry_commits
                        .insert(activity, (carry, Some((a.id, a.soul))));
                } else {
                    let waits = self.waits_for_break_off(activity);
                    let points = self.slot_points();
                    let Some(carry) = self.carries.get_mut(&activity) else {
                        // #5373: a load the crew has set down already (asked again, or set down as its carry broke
                        // off), out of its hands and lying on the ground its carriers stand on, is already done.
                        if let Some(h) = holds_on(&tree, activity)
                            && tree
                                .handle(h.load)
                                .and_then(|n| tree.node(n))
                                .and_then(|n| n.parent())
                                == Some(ground)
                        {
                            return self.already(
                                &mut tree,
                                a,
                                now,
                                (activity, h.load),
                                "carry:set-down",
                            );
                        }
                        return Err(refusal("not-carried", show(activity)));
                    };
                    // #6501: a carry the world broke off and keeps while its landing is judged (#7408) comes down by
                    // that break-off; a set-down asked meanwhile waits for it, then is already done.
                    if waits {
                        self.hold(activity, a);
                        return Ok(());
                    }
                    // #9464: this build ended itself on this load twice, the last time as its crew asked.
                    let board = carry.board;
                    let tried = self.left.get(&activity).map(|l| l.tried);
                    if let Some(tried) = tried.filter(|t| t.for_good()) {
                        return Err(refusal(
                            crate::stalled::TOO_LONG,
                            format!(
                                "{}: working out where {} can rest has ended the world, so it stays held; \
                                 next: activity:leave, done at once where the others can hold it without you; else \
                                 it waits until {}",
                                show(activity),
                                show(board),
                                leave_waits_for(tried)
                            ),
                        ));
                    }
                    let work = self.work.clone();
                    let _on = work.on(activity, board);
                    // #7129: a load never lands on a body that does not hold it. Refused by the safety rule's name
                    // before the load moves, naming who stands there and the next step; the crew keeps holding.
                    let level = (f.y + k.y) / 2;
                    let in_way = under(
                        c,
                        &tree,
                        (ground, level),
                        &carry.landing(f, k)?,
                        &holders,
                        carry_room::PlacesNow {
                            points: &*points,
                            now,
                        },
                    );
                    if !in_way.is_empty() {
                        return Err(refusal(
                            replica::edit::BURIES,
                            format!(
                                "{}: {} stand{} where its load would rest; next: ask them to stand clear, or carry it \
                                 elsewhere, then carry:set-down {} again",
                                show(activity),
                                named(&tree, &in_way),
                                if in_way.len() == 1 { "s" } else { "" },
                                show(activity)
                            ),
                        ));
                    }
                    let by = (a.id, a.soul);
                    // #7353: never where its landing would be refused (a Soul it would cut off): judged off the clock
                    // before the load goes down, the crew holding it meanwhile, and refused by the guard's rule if so.
                    let planned = carry.planning_copy();
                    let mut shift = [0, 0];
                    let mut judged = self.judge_landing(&tree, &planned, now, |p, t| {
                        p.set_down(t, now, ground, f, k, Some(by), transfer)
                            .map(|_| ())
                    });
                    if near
                        && self.judges
                        && judged
                            .as_ref()
                            .is_err_and(|r| r.name == sim::activity::carry::UNBALANCED)
                    {
                        let crew = self.reaches(&tree, c, slots, activity);
                        let fixed = Fixed::of(&tree, ground).ok();
                        if crew.len() == holders.len()
                            && !crew.is_empty()
                            && let Some(fixed) = fixed
                        {
                            let places = carry_room::PlacesNow {
                                points: &*points,
                                now,
                            };
                            let bodies = |q: &sim::activity::carry::Quad| {
                                under(c, &tree, (ground, level), q, &[], places)
                            };
                            let rests = |q: &sim::activity::carry::Quad, band: [i64; 2]| {
                                crate::setdown::landing_blockers(
                                    &tree,
                                    (&self.entries, now),
                                    c,
                                    ground,
                                    q,
                                    band,
                                )
                                .is_ok_and(|v| v.is_empty())
                            };
                            for d in planned
                                .near_asides(&fixed, bodies, rests, PROBE_PLACES)
                                .unwrap_or_default()
                            {
                                let choice = self.judge_landing(&tree, &planned, now, |p, t| {
                                    p.set_down_by(t, now, ground, (f, k), Some(by), transfer, d)?;
                                    let h = p.hoist.as_ref().ok_or_else(|| {
                                        refusal("carry.landing-state", "no set-down track")
                                    })?;
                                    // Two translations at fixed yaw. The distance to
                                    // each hand is bounded by the endpoints of each leg.
                                    let across = Vec3::new(h.to.0.x, h.from.0.y, h.to.0.z);
                                    for point in [h.from, (across, h.from.1), h.to] {
                                        crate::assembly::out_of_reach(&crew, point)?;
                                    }
                                    Ok(())
                                });
                                if matches!(choice, Ok(Judged::Pending | Judged::Clear)) {
                                    shift = d;
                                    judged = choice;
                                    break;
                                }
                            }
                        }
                        if shift == [0, 0] {
                            return Err(refusal(
                                sim::activity::carry::UNBALANCED,
                                "the load would tip here. The crew is holding it and will try again when the ground below is clear.",
                            ));
                        }
                    }
                    match judged {
                        Ok(Judged::Clear) | Err(_) => {}
                        Ok(Judged::Pending) => {
                            self.hold(activity, a);
                            return Ok(());
                        }
                        Ok(Judged::Failed) => {
                            return Err(refusal(
                                EDIT_FAILED,
                                format!(
                                    "{}: where its load would rest could not be worked out, so the crew keeps holding \
                                     it; next: carry it elsewhere, then carry:set-down {} again",
                                    show(activity),
                                    show(activity)
                                ),
                            ));
                        }
                        Ok(Judged::Refused(found)) => {
                            let who: BTreeSet<Id> = found.iter().map(|u| u.soul).collect();
                            let rule = found.first().map_or(replica::edit::BURIES, |u| u.name);
                            return Err(refusal(
                                rule,
                                format!(
                                    "{}: its load would rest where {} could not walk out; next: carry it elsewhere, or \
                                     ask them to come out first, then carry:set-down {} again",
                                    show(activity),
                                    named(&tree, &who),
                                    show(activity)
                                ),
                            ));
                        }
                    }
                    let Some(carry) = self.carries.get_mut(&activity) else {
                        return Err(refusal("not-carried", show(activity)));
                    };
                    // A set-down's track straight down to rest, said at once; the load leaves the slot at its end.
                    let times =
                        carry.set_down_by(&tree, now, ground, (f, k), Some(by), transfer, shift)?;
                    let board = carry.board;
                    // Answered when the load rests. A new way down is a new wait (#9914).
                    self.answering.insert(activity, a.id);
                    self.load_said.remove(&activity);
                    self.activities.next = tree.next();
                    let w = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
                    self.activities.carry_track(
                        &mut tree,
                        activity,
                        board,
                        "souls:set-down",
                        times,
                        None,
                        w,
                    )?;
                    // A crew's part set down is no longer its own (0.135 A2).
                    if let Some(s) = self.asm.as_mut() {
                        s.ended(activity);
                    }
                }
            }
        }
        // #9110: a crew started on a standing part says whose hands are on it, before any kept hold on it ends.
        if matches!(a.verb, Verb::Accept | Verb::Join | Verb::Start)
            && let Some(t) = a.target
        {
            self.hold_on_part(
                &mut tree,
                (c, town),
                t,
                &[a.body],
                a.verb == Verb::Accept,
                (now, Actor::Soul(a.soul), Cause::Intent(a.id)),
            )?;
        }
        // A crew started on a part ends the kept holds on it (0.135 A2).
        if a.verb == Verb::Accept
            && let Some(t) = a.target
            && self.activities.started(t)
            && let Some(part) = tree
                .handle(t)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent())
        {
            self.unkeep(&mut tree, part, t, ask)?;
        }
        self.begin_moves(&mut tree, c, now);
        self.collect(Some((a.id, a.soul)));
        Ok(())
    }

    /// The body that holds carry `crew`'s begun lift, when it is known (#9219).
    pub(super) fn lift_held_by(&self, crew: Id) -> Option<Id> {
        self.lift_holds.get(&crew)?.2
    }

    /// #9201: for how long a body has held carry `crew`'s begun lift, when one holds it now.
    pub(super) fn lift_held_for(&self, crew: Id, now: Micros) -> Option<Micros> {
        let (since, last, _) = *self.lift_holds.get(&crew)?;
        // Broken off already (its landing judged, or waiting for its commit), it is held no more.
        (self.carries.get(&crew).is_some_and(Carry::lifting)
            && !self.judging(crew, now)
            && !self.carry_landings.contains_key(&crew)
            && now - last <= LIFT_HELD_GAP)
            .then_some(now - since)
    }

    // The minute crossed, but clearance or a judgment still holds
    // the pickup at its last sample. Never resume a forward lift.
    fn waiting_at_pickup(&self, k: &Carry) -> bool {
        k.back
            && k.lifting()
            && self
                .kept
                .get(&k.activity)
                .is_some_and(|r| r.0 == LIFT_RETURN)
    }

    fn returning_pickup(&self, k: &Carry) -> bool {
        self.waiting_at_pickup(k)
            || k.hoist
                .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
    }

    /// #9219: ends carry `crew`'s begun lift, held for `why`: broken off as every break-off of the world is
    /// ([`Engine::kept_over`]), so its load goes down where it was taken up, never onto a body. While one stands there it
    /// is kept, the lift over, and goes down once that ground is clear. #11174: one that also drew its load in to its
    /// carriers has no straight way back: it comes down from where it is, below or beside.
    pub(super) fn end_lift(&mut self, c: &Controller, tree: &mut Tree, crew: Id, now: Micros) {
        let hoist = self.carries.get(&crew).and_then(|k| k.hoist);
        let straight = hoist.is_none_or(|h| Carry::straight_up(h.from, h.to) == h.to);
        let why = if straight { LIFT_RETURN } else { LIFT_ENDED };
        self.end_lift_for(c, tree, crew, why, now);
    }

    fn end_lift_for(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        crew: Id,
        why: &'static str,
        now: Micros,
    ) {
        let world = (now, Actor::World, Cause::World);
        let Some(mut carry) = self.carries.remove(&crew) else {
            return;
        };
        carry.back &= why == LIFT_RETURN;
        if let Some(h) = carry.hoist {
            carry.check_released_box(tree, &self.entries, h.from.1);
        }
        let Some(mut carry) = self.kept_or_down(c, tree, carry, None, why, world) else {
            return;
        };
        if let Err(r) = self.broke_off(c, &mut carry, tree, now, None, why, None) {
            eprintln!("worldd: a held lift was not set down: {r}");
        }
        self.carries.insert(crew, carry);
        self.collect(None);
    }

    /// #11174: whether somebody has held ordinary crew `crew`'s lift up for so long that a set-down asked of it ends it.
    /// A build ends its own by itself ([`Engine::lift_waits`]).
    fn lift_given_up(&self, tree: &Tree, crew: Id, now: Micros) -> bool {
        steps::member_parent(tree, crew).is_none()
            && !self.kept.contains_key(&crew)
            && (self.lift_held_for(crew, now)).is_some_and(|held| held >= LIFT_GIVEN_UP)
    }

    /// #11174: whether crew `crew`'s ended lift keeps its load held, as no ground near takes it now.
    fn ended_with_no_room(&self, crew: Id) -> bool {
        self.no_ground.contains(&crew) && self.kept.get(&crew).is_some_and(|k| k.0 == LIFT_ENDED)
    }

    /// #11174: ends each lift that somebody holds up and a set-down waits for. The set-down is answered once the load lies,
    /// or at once where no ground near takes it.
    fn lifts_given_up(&mut self, c: &Controller, tree: &mut Tree, now: Micros) {
        let asked = |acts: &[Act]| acts.iter().any(|a| a.verb == Verb::SetDown);
        let crews = self.held.iter().filter(|(_, acts)| asked(acts));
        for crew in crews.map(|(crew, _)| *crew).collect::<Vec<_>>() {
            if self.lift_given_up(tree, crew, now) {
                self.end_lift_for(c, tree, crew, LIFT_ENDED, now);
            }
            if self.ended_with_no_room(crew) {
                self.unhold(crew);
            }
        }
    }

    /// The bodies kept off a crew whose load is kept held, as they stand where it would come down (#9219): none while its
    /// landing is judged.
    pub(super) fn kept_from(&self, crew: Id) -> Option<BTreeSet<Id>> {
        self.kept.get(&crew)?;
        Some(self.waiting_said.get(&crew).cloned().unwrap_or_default())
    }

    /// The bodies outside `activity`'s crew standing where its load would rest if member `body` left now (#7250): its
    /// carry broken off and lowered straight down ([`Engine::carrier_leaves`], [`Carry::release_landing`]). Empty when
    /// the leave breaks no carry off: no carry, one already on its way down, a side carrier the carry goes on without, or
    /// one apart who does not hold the load.
    fn leave_lands_on(
        &self,
        c: &Controller,
        tree: &Tree,
        activity: Id,
        body: Id,
        now: Micros,
    ) -> BTreeSet<Id> {
        let Some(carry) = self.carries.get(&activity) else {
            return BTreeSet::new();
        };
        let member = self
            .activities
            .everyone(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == body));
        if !member
            || side_goes_on(carry, body).is_some()
            || self.apart_empty_handed(tree, activity, body)
        {
            return BTreeSet::new();
        }
        self.release_onto(c, tree, carry, None, now)
    }

    /// The bodies outside `carry`'s crew standing where breaking it off now would rest its load (#7250, #7259): lowered
    /// straight down ([`Carry::release_landing`]), each body by its own class's radius ([`under`], as an asked set-down
    /// is judged, #7129), from `here` when it has no sample ([`Carry::release_landing`]). Empty when it keeps a track
    /// already, or when its landing cannot be worked out (not judged).
    fn release_onto(
        &self,
        c: &Controller,
        tree: &Tree,
        carry: &Carry,
        here: Option<(Vec3, replica::pose::Quat)>,
        now: Micros,
    ) -> BTreeSet<Id> {
        let holders: Vec<Id> = self
            .activities
            .members(carry.activity)
            .map(|m| m.iter().map(|m| m.body).collect())
            .unwrap_or_default();
        match carry.release_landing(here) {
            Ok(Some(outline)) => {
                let on = (carry.ground, level_of(carry, here));
                let points = self.slot_points();
                let places = carry_room::PlacesNow {
                    points: &*points,
                    now,
                };
                under(c, tree, on, &outline, &holders, places)
            }
            _ => BTreeSet::new(),
        }
    }

    /// #5665: crew `activity`'s node says the world set its `load` down (`why`, at a restart), so a walk that still names
    /// the crew is refused with it, even after another restart.
    fn set_down_by_world(
        &mut self,
        tr: &mut Tree,
        now: Micros,
        activity: Id,
        load: Id,
        why: &'static str,
    ) {
        let said = Value::Array(vec![
            load.to_value(),
            Value::Text(Name::new(why).expect("a name")),
        ]);
        let sets = vec![(sim::activity::carry::F_SET_DOWN, said)];
        match self.set_goal(tr, now, activity, sets) {
            Ok(()) => {
                self.set_down.insert(activity);
            }
            Err(r) => {
                eprintln!("worldd: {}'s set-down was not said: {r}", show(activity));
            }
        }
    }

    /// The world's own break-off of `carry` (`why`: its carriers apart, a blocked step, a part brought back to carriers
    /// apart, a restart) never sets its load down on a body outside its crew (#7259): when [`Engine::release_onto`] finds
    /// one, the carry is kept, put back among the carries with its crew holding its load where its last sample had it
    /// (or `here`), the world says why ([`Engine::say_waiting`]), and None is returned. A kept carry never steps: each
    /// tick judges it again ([`Engine::kept`]) and breaks it off as `why` once the place is clear. Otherwise the carry is
    /// handed back, to be broken off as before. `here` is [`Carry::release`]'s: the node's pose for a carry with no
    /// sample (after a restart), and its carriers' floor.
    fn kept_over(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        mut carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
    ) -> Option<Carry> {
        let in_way = if why == LIFT_RETURN {
            match self.reverse_lift(tree, c, &carry, by.0) {
                Ok(v) => v,
                Err(r) => return self.keep_lift(tree, carry, r.name, by),
            }
        } else {
            self.release_onto(c, tree, &carry, here.map(|h| h.0), by.0)
        };
        let (activity, load) = (carry.activity, carry.board);
        // #7353, #7408: never comes down where its landing would be refused (a Soul it would cut off): judged off the
        // clock first, kept held meanwhile.
        if in_way.is_empty() {
            // No body below. If this spot would leave the load balanced
            // on one end, use the same geometry for a search beside it.
            if why != LIFT_RETURN {
                let fixed = Fixed::of(tree, carry.ground).ok();
                let borne = fixed.as_ref().is_some_and(|f| carry.release_borne(f, here));
                // #9142: nor is a build's load left where nobody can take it up again.
                if !borne || !self.taken_up_below(tree, &carry, here, fixed.as_ref()) {
                    return self.down_beside(c, tree, carry, here, why, by, (fixed, borne));
                }
            }
            let now = by.0;
            let ground = carry.ground;
            let judged = self.judge_landing(tree, &carry, now, |p, t| {
                p.release(t, now, ground, here, why).map(|_| ())
            });
            match judged {
                Err(_) if why == LIFT_RETURN => {
                    return self.keep_lift(tree, carry, "carry.landing-state", by);
                }
                Ok(Judged::Clear) | Err(_) => return Some(carry),
                Ok(Judged::Pending) if why == LIFT_RETURN => {
                    if self
                        .unjudged
                        .get(&activity)
                        .is_some_and(|n| *n >= PROBE_TRIES)
                    {
                        self.say_waiting(
                            tree,
                            (activity, load),
                            ("carry.landing-state", why),
                            (None, None),
                            BTreeSet::new(),
                            by,
                        );
                    } else {
                        self.waiting_said.remove(&activity);
                    }
                }
                Ok(Judged::Pending) => {}
                Ok(Judged::Failed) => self.not_worked_out(c, tree, &mut carry, here, why, by),
                Ok(Judged::Refused(v)) => self.say_refused(tree, (activity, load), why, &v, by),
            }
            self.carries.insert(activity, carry);
            self.kept.insert(activity, (why, here));
            self.kept_judged.insert(activity);
            return None;
        }
        self.carries.insert(activity, carry);
        self.kept.insert(activity, (why, here));
        // #6501: bodies under the load: no landing is out to be judged, so a set-down waits for nothing; it is refused
        // at once, naming them.
        self.no_break_off(activity);
        self.say_waiting(
            tree,
            (activity, load),
            (replica::edit::BURIES, why),
            (None, None),
            in_way,
            by,
        );
        None
    }

    /// Whether a set-down asked of crew `activity` waits for the world's break-off (#6501): its carry is kept while
    /// that landing is judged (#7408) and was not refused (a refused one stays held, so its set-down is judged as any
    /// other).
    fn waits_for_break_off(&self, activity: Id) -> bool {
        self.kept_judged.contains(&activity) && !self.refused.contains(&activity)
    }

    /// Crew `activity`'s carry is no longer kept for a landing being judged (#7408): a set-down that waited for its
    /// break-off ([`Engine::waits_for_break_off`]) runs again now, never left to its deadline. Whether it was kept so.
    fn no_break_off(&mut self, activity: Id) -> bool {
        let was = self.kept_judged.remove(&activity);
        if was {
            self.unhold(activity);
        }
        was
    }

    /// Says on crew `activity` that its `load` is kept held, as its landing where breaking its carry off (`why`) would
    /// rest it was refused by the guard (#7353), by the first finding's rule, naming the bodies it found (`souls:set-down-
    /// waiting`), when that is due ([`Engine::say_waiting`]).
    fn say_refused(
        &mut self,
        tree: &mut Tree,
        (activity, load): (Id, Id),
        why: &'static str,
        found: &[replica::edit::Unsafe],
        by: (Micros, Actor, Cause),
    ) {
        let in_way: BTreeSet<Id> = found.iter().map(|u| u.soul).collect();
        let rule = found.first().map_or(replica::edit::BURIES, |u| u.name);
        self.say_waiting(
            tree,
            (activity, load),
            (rule, why),
            (None, None),
            in_way,
            by,
        );
    }

    /// #10427: whether kept `carry`'s load may come down could not be worked out. Its crew is told so by [`EDIT_FAILED`],
    /// naming nobody, and until it can be, it is as with no ground near that takes the load ([`Engine::down_beside`]):
    /// its crew may carry it on, its last holder may let go, and it is judged again ever more seldom.
    fn not_worked_out(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: &mut Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
    ) {
        let (activity, load) = (carry.activity, carry.board);
        if why == RESTARTED
            && carry.span == 0
            && let Some((at, _)) = here
        {
            let _ = self.ready_to_walk(tree, c, carry, at, by.0);
        }
        self.between.remove(&activity);
        self.barred = Some(lowering::Barred::default());
        if self.no_ground.insert(activity) {
            self.unworked.insert(activity);
            eprintln!(
                "worldd: carry.no-clear-ground: {} stays where it is, unsupported: whether it may come down could not \
                 be worked out",
                show(load)
            );
        }
        let rule = (EDIT_FAILED, why);
        self.say_waiting(
            tree,
            (activity, load),
            rule,
            (None, None),
            BTreeSet::new(),
            by,
        );
    }

    /// A carry broken off as a carrier is gone from the world (`why`, #7270): nobody holds that end, so it is never
    /// kept while it could come down. Straight down when no body outside the crew is there ([`Engine::release_onto`]);
    /// else on the nearest clear ground beside it ([`Carry::clear_aside`]: no body its landing would bury or touch there,
    /// judged by [`crate::setdown::landing_blockers`], and no fixed box over it), the
    /// world saying why on the crew with where ([`Engine::say_waiting`]). The carry is handed back to be broken off.
    /// With no clear ground within the load's own length it stays where it is, unsupported, kept as
    /// [`Engine::kept_over`] keeps one, and the world says so by name (`carry.no-clear-ground`, once): None.
    #[allow(clippy::too_many_arguments)]
    fn gone_down(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
        straight: bool,
    ) -> Option<Carry> {
        let fixed = Fixed::of(tree, carry.ground).ok();
        let borne = fixed.as_ref().is_some_and(|f| carry.release_borne(f, here));
        if !straight
            && borne
            && self.taken_up_below(tree, &carry, here, fixed.as_ref())
            && self
                .release_onto(c, tree, &carry, here.map(|h| h.0), by.0)
                .is_empty()
        {
            return Some(carry);
        }
        self.down_beside(c, tree, carry, here, why, by, (fixed, borne))
    }

    /// `carry`, kept from a break-off or owed one, judged as it was first: #7353, one broken off as a holder is gone
    /// straight down, else beside ([`Engine::gone_down`]), never in [`Engine::kept_over`]'s way, which waits for the
    /// place below.
    fn kept_or_down(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
    ) -> Option<Carry> {
        match matches!(why, "souls:partner-left" | LIFT_ENDED) {
            true => self.gone_down(c, tree, carry, here, why, by, true),
            false => self.kept_over(c, tree, carry, here, why, by),
        }
    }

    /// #9719: whether places between the rings are still to be looked at for crew `a`'s kept load.
    fn looks_on(&self, a: Id) -> bool {
        self.between.get(&a).is_some_and(|n| *n < SHIFTS)
    }

    /// #9719: whether crew `a`'s load is kept as no place near takes it, or none has been found yet.
    fn without_ground(&self, a: Id) -> bool {
        self.no_ground.contains(&a) || self.looks_on(a)
    }

    /// #9719: whether those in crew `a` can carry its load on from where it is held: as many as it takes, their
    /// distance known, and still at both its ends. One left alone cannot, nor a crew a restart found not holding it
    /// ([`Engine::ready_to_walk`]), nor one whose front or back has left: a side would be read as that end, and the
    /// carry break off at its first step.
    fn carries_on(&self, a: Id) -> bool {
        let Some([front, back, rest @ ..]) = self.activities.members(a) else {
            return false;
        };
        self.carries.get(&a).is_some_and(|k| {
            let side = |b: Id| k.sides.iter().any(|(s, _)| *s == b);
            k.span > 0
                && rest.len() as u64 + 2 >= k.load.crew
                && !side(front.body)
                && !side(back.body)
        })
    }

    /// #9719: carry `k`, found at `here` by a restart and with no ground near, is made ready for its crew to walk it to
    /// some ([`Engine::held_as_lifted`]): only by a whole crew whose every member holds it.
    fn ready_to_walk(
        &self,
        t: &Tree,
        c: &Controller,
        k: &mut Carry,
        here: (Vec3, replica::pose::Quat),
        now: Micros,
    ) -> Option<()> {
        let crew = self.activities.members(k.activity)?;
        let h = holds_on(t, k.activity)?;
        if h.phase != grips::CARRY
            || h.load != k.board
            || h.holds.len() != crew.len()
            || crew.iter().any(|m| h.of(m.body).is_none())
            || (crew.len() as u64) < k.load.crew
        {
            return None;
        }
        let reach = |b| {
            let build = c.build(b).unwrap_or(replica::kinds::sizes::Build::STANDARD);
            sim::slots::standing_reach(build)
        };
        self.held_as_lifted(t, c, reach, k, (crew, &h), here, now)
    }

    /// Probe the unshifted landing only if it balances, then nearby alternatives: on the rings first, and once they
    /// have none, at each later judging one of the looks between them too (#9719), each place by the same checks. That
    /// there is no ground is said once every look found none.
    #[allow(clippy::too_many_arguments)]
    fn down_beside(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
        (fixed, borne): (Option<Fixed>, bool),
    ) -> Option<Carry> {
        let in_way = self.release_onto(c, tree, &carry, here.map(|h| h.0), by.0);
        let (activity, load) = (carry.activity, carry.board);
        let straight = in_way.is_empty() && borne;
        // Said once judged: where it goes down, or that nowhere is clear.
        let rule = if !in_way.is_empty() {
            replica::edit::BURIES
        } else if !borne {
            sim::activity::carry::UNBALANCED
        } else if !self.taken_up_below(tree, &carry, here, fixed.as_ref()) {
            taken_up::NO_ROOM_TO_TAKE
        } else {
            replica::edit::BURIES
        };
        let still: &Tree = tree;
        let beside = Fixed::at_one_time(still, || {
            self.place_beside(c, still, carry, here, why, by, (fixed, straight))
        });
        let (mut carry, refused) = match beside {
            Beside::Goes(carry) => {
                if let Some(d) = carry.aside {
                    let to = (None, Some(d));
                    self.say_waiting(tree, (activity, load), (rule, why), to, in_way, by);
                }
                return Some(carry);
            }
            Beside::Judging(carry) => {
                self.carries.insert(activity, carry);
                self.kept.insert(activity, (why, here));
                return None;
            }
            Beside::Failed(mut carry) => {
                self.not_worked_out(c, tree, &mut carry, here, why, by);
                self.carries.insert(activity, carry);
                self.kept.insert(activity, (why, here));
                return None;
            }
            Beside::Nowhere(carry, refused) => (carry, refused),
        };
        let between = self.between.get(&activity).copied();
        // A place out to be judged is looked for again at the same look: only one that took nothing is passed over.
        // One of the rings that is refused for somebody needs no other: it is said, and free once they have gone.
        let all = if refused.is_empty() {
            let looked = between.map_or(0, |n| n.saturating_add(1));
            self.between.insert(activity, looked);
            looked >= SHIFTS
        } else {
            self.between.remove(&activity);
            true
        };
        // Only its crew can bring it to ground now: its walk is taken from here on ([`Engine::restart_holds`]).
        if all
            && why == RESTARTED
            && carry.span == 0
            && let Some((at, _)) = here
        {
            let _ = self.ready_to_walk(tree, c, &mut carry, at, by.0);
        }
        if all && self.no_ground.insert(activity) {
            eprintln!(
                "worldd: carry.no-clear-ground: {} stays where it is, unsupported: no ground below it or beside it \
                 within its own length is clear ({})",
                show(load),
                named(
                    tree,
                    &in_way
                        .iter()
                        .copied()
                        .chain(refused.iter().map(|u| u.soul))
                        .collect()
                ),
            );
        }
        self.carries.insert(activity, carry);
        self.kept.insert(activity, (why, here));
        if in_way.is_empty() && !refused.is_empty() {
            self.say_refused(tree, (activity, load), why, &refused, by);
        } else if all || !in_way.is_empty() {
            self.say_waiting(
                tree,
                (activity, load),
                (rule, why),
                (None, None),
                in_way,
                by,
            );
        }
        None
    }

    /// Where `carry`'s load goes down: straight down first when `straight`, then the nearest places beside, each judged
    /// in turn by its landing's own guard off the clock. Says and keeps nothing. A build's load goes where it can be
    /// taken up again before it goes anywhere else, straight down too (#9142, [`Engine::taken_up_at`]).
    #[allow(clippy::too_many_arguments)]
    fn place_beside(
        &mut self,
        c: &Controller,
        tree: &Tree,
        mut carry: Carry,
        here: Option<Here>,
        why: &'static str,
        by: (Micros, Actor, Cause),
        (fixed, straight): (Option<Fixed>, bool),
    ) -> Beside {
        if self.test_no_ground.as_deref() == Some("all") {
            return Beside::Nowhere(carry, Vec::new());
        }
        let from = here.map(|h| h.0);
        let (activity, load, ground) = (carry.activity, carry.board, carry.ground);
        let level = level_of(&carry, from);
        // The places beside are judged for burying and contact as their landing will be (`landing_blockers`: a body's
        // contact and the walkers' ground cut round the load where it rests); unjudged, a place is not clear.
        let t = tree;
        // Every body counts where it is set down, its own carriers' too; with no map of the ground, nowhere is clear.
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now: by.0,
        };
        // #10083: who bars a place is kept: it is not free before one of them has moved.
        let barred = std::cell::RefCell::new(lowering::Barred::default());
        let bodies = |q: &sim::activity::carry::Quad| {
            let there = under(c, t, (ground, level), q, &[], places);
            barred.borrow_mut().by.extend(&there);
            there
        };
        let entries = Arc::clone(&self.entries);
        let with = (&*entries, by.0);
        let around = fit_return::Around::default();
        let rests = |q: &sim::activity::carry::Quad, [y0, y1]: [i64; 2]| {
            let q = replica::kinds::solid::Solid { ring: *q, y0, y1 };
            let there = (around.standing(t, with, c, ground))
                .and_then(|standing| crate::setdown::blockers_among(standing, &[q], 0).ok());
            let mut barred = barred.borrow_mut();
            barred.more |= there.is_none();
            barred.by.extend(there.iter().flatten());
            there.is_some_and(|v| v.is_empty())
        };
        // #7353: straight down when no body outside the crew is there, then the nearest places beside: each judged in
        // turn by its landing's own guard, off the clock, before the load goes down (a Soul it would cut off too). The
        // first clear one is where it goes down; while one is out, the load is kept held.
        let named_places = places;
        let mut places: Vec<Option<[i64; 2]>> = Vec::new();
        let up = self.taken_up_at(tree, &carry, here);
        let below = self.taken_up_below(tree, &carry, here, fixed.as_ref());
        let mut checked_offset = false;
        let mut bends = BTreeMap::new();
        let between = self.between.get(&activity).copied();
        // `freely`: as where several hold it, wherever its one holder reaches.
        let mut look = |shift: Option<[i64; 2]>, up: Option<&taken_up::TakenUp>, freely: bool| {
            fixed.as_ref().and_then(|f| {
                let seen = up.map(|up| (up, f.seen_from(up.floor)));
                let room = |d: [i64; 2]| seen.as_ref().is_none_or(|(up, f)| up.room(f, d));
                let reached = |[low, _]: [i64; 2]| up.is_none_or(|up| up.reached(low));
                // The leave can be judged before it has removed the old hand.
                // A later retry sees the actual remaining assignments instead.
                let mut held = holds_on(tree, activity);
                if why == "souls:partner-left"
                    && let Actor::Soul(id) = by.1
                    && let Some(h) = &mut held
                {
                    let members = self.activities.everyone(activity)?;
                    h.holds
                        .retain(|x| !members.iter().any(|m| m.body == x.body && m.soul == id));
                }
                let start = carry
                    .hoist
                    .map(|h| h.at)
                    .or_else(|| carry.track.last().map(|t| (t.1, t.2)))
                    .or(from);
                let selected = held.filter(|h| {
                    !freely && h.holds.len() == 1 && h.load == load && h.phase == grips::CARRY
                });
                let Some((h, start)) = selected
                    .zip(start)
                    .filter(|(_, (_, q))| matches!(q.parts(), [_, 0, _, 0]))
                else {
                    return match (shift, up) {
                        (None, None) => carry.clear_asides(here, f, bodies, rests, PROBE_PLACES),
                        (None, Some(up)) => {
                            let rests = |_, q: &sim::activity::carry::Quad, band| {
                                reached(band) && rests(q, band)
                            };
                            let (most, far) = (PROBE_PLACES, up.far);
                            carry.asides_where(here, f, bodies, rests, most, far, &room)
                        }
                        (Some(by), _) => {
                            carry.asides_between(here, f, bodies, rests, PROBE_PLACES, by)
                        }
                    }
                    .ok();
                };
                checked_offset = true;
                let holder = self.offset_holder(tree, c, &carry, &h, start)?;
                let check = |d: [i64; 2], q: &sim::activity::carry::Quad, band: [i64; 2]| {
                    room(d)
                        && reached(band)
                        && holder.leg([0, 0], d)
                        && holder.can_lower(d, band[0] + carry.load.rest - carry.load.above)
                        && rests(q, band)
                };
                let mut corner = |d: [i64; 2],
                                  id: Id,
                                  q: &sim::activity::carry::Quad,
                                  band: [i64; 2]| {
                    let p = beside_in(
                        tree,
                        c,
                        (&Onto::with_places(ground, named_places), level),
                        id,
                    )?;
                    let r = c.build(id)?.size.radius_mm() * 1000;
                    let via =
                        holder.corner(p, r, d, q, band[0] + carry.load.rest - carry.load.above)?;
                    bends.insert(d, via);
                    Some(via)
                };
                carry
                    .around_body(
                        here,
                        f,
                        bodies,
                        check,
                        PROBE_PLACES,
                        &|d| holder.reaches(d),
                        &mut corner,
                        shift,
                    )
                    .ok()
            })
        };
        let mut found = |shift, up, freely| {
            let found = look(shift, up, freely);
            // A look that could not be made says nothing of what barred it.
            barred.borrow_mut().more |= found.is_none();
            found.into_iter().flatten().map(Some)
        };
        if straight && below {
            places.push(None);
        }
        if up.is_some() {
            places.extend(found(None, up.as_ref(), false));
            // One who alone has it, being handed up, may reach no place where it can be taken up again: after a restart,
            // or with the others gone, it goes there all the same, past nobody and out of their hands
            // ([`Engine::out_of_hands`]).
            if places.is_empty() && taken_up::leaves_hands(why) {
                places.extend(found(None, up.as_ref(), true));
            }
        }
        if straight && !below {
            places.push(None);
        }
        if places.len() < PROBE_PLACES {
            for more in found(None, None, false) {
                if !places.contains(&more) {
                    places.push(more);
                }
            }
        }
        let rings = places.len();
        if let Some(n) = between {
            places.extend(found(Some(shift_of(n)), None, false));
        }
        let now = by.0;
        let mut refused: Vec<replica::edit::Unsafe> = Vec::new();
        let mut occupied = None;
        for (n, place) in places.into_iter().enumerate() {
            carry.aside = place;
            carry.bend = place.and_then(|d| bends.get(&d).copied());
            if checked_offset && place.is_some() {
                let mut plan = carry.planning_copy();
                let mut free = || -> Result<(), Option<Id>> {
                    let planned = plan.release(tree, now, ground, here, why);
                    planned.ok().flatten().ok_or(None)?;
                    // At this point one grip can still be leaving. Check
                    // the planned landing for the remaining assignment.
                    let there = match plan.ground == ground {
                        true => self.blockers_about(&around, tree, &plan, c, now, 0),
                        false => self.physical_blockers(tree, &plan, c, now, 0),
                    };
                    if let Some(id) = there.map_err(|_| None)?.first() {
                        return Err(Some(*id));
                    }
                    let places = occupied
                        .get_or_insert_with(|| carry_room::places_at(tree, c, Some(&*points), now));
                    let pair = self.offset_contacts.get(&activity);
                    carry_room::offset_barred(tree, c, &plan, places, pair)
                };
                if let Err(by) = free() {
                    let mut barred = barred.borrow_mut();
                    barred.more |= by.is_none();
                    barred.by.extend(by);
                    continue;
                }
            }
            let judged = self.judge_landing(tree, &carry, now, |p, t| {
                p.release(t, now, ground, here, why).map(|_| ())
            });
            match judged {
                Err(_) if carry.bend.is_some() => barred.borrow_mut().more = true,
                Ok(Judged::Clear) | Err(_) => return Beside::Goes(carry),
                Ok(Judged::Pending) => {
                    carry.aside = None;
                    carry.bend = None;
                    return Beside::Judging(carry);
                }
                Ok(Judged::Failed) => {
                    carry.aside = None;
                    carry.bend = None;
                    return Beside::Failed(carry);
                }
                Ok(Judged::Refused(v)) => {
                    // The guard reads more of the world than is looked at here.
                    let mut barred = barred.borrow_mut();
                    barred.more = true;
                    barred.by.extend(v.iter().map(|u| u.soul));
                    // Those of the rings are said: the looks between change from one judging to the next.
                    if n < rings {
                        refused.extend(v);
                    }
                }
            }
        }
        self.barred = Some(barred.into_inner());
        carry.aside = None;
        carry.bend = None;
        Beside::Nowhere(carry, refused)
    }

    /// The bodies `in_way` as the members of crew `activity` are told of them (#8109): None for one that any of them may
    /// not see. Who is in the crew they all know.
    fn shown_in_way(&self, tree: &Tree, activity: Id, in_way: &BTreeSet<Id>) -> Vec<Option<Id>> {
        let known = |id: Id| self.member(activity, id) || self.visible_beside(tree, activity, id);
        in_way.iter().map(|&id| known(id).then_some(id)).collect()
    }

    /// Says on crew `activity` that its `load` is kept held, as breaking off its carry (`why`, by `leaver` when a
    /// member's leave) would set it down on the bodies `in_way` (#7250, #7259: `souls:set-down-waiting`), or (#7270) is
    /// set down `aside` of them. Asked each time it is judged, it is said when it is due ([`wait_told::LoadSaid`],
    /// #9914), where it is set down aside always. Who is in the way is kept either way, for what the engine does by it.
    /// A word not said is logged and changes nothing else. When the spot lacks support the rule names that instead of
    /// blaming a body (#9306).
    #[allow(clippy::too_many_arguments)]
    fn say_waiting(
        &mut self,
        tree: &mut Tree,
        (activity, load): (Id, Id),
        (rule, why): (&'static str, &'static str),
        (leaver, aside): (Option<Id>, Option<[i64; 2]>),
        in_way: BTreeSet<Id>,
        by: (Micros, Actor, Cause),
    ) {
        let who = self.shown_in_way(tree, activity, &in_way);
        self.waiting_said.insert(activity, in_way);
        if !self.load_wait_due(activity, rule, &who, by.0) && aside.is_none() {
            return;
        }
        // #9552: the one who leaves, too, is named only when everyone told may see it.
        let what = (leaver.map(|b| self.as_told(tree, activity, b)), aside);
        let e = &mut self.activities;
        e.next = tree.next();
        if let Err(r) = e.set_down_waiting_for(tree, activity, load, (rule, why), what, &who, by) {
            eprintln!(
                "worldd: why {} keeps holding was not said: {r}",
                show(activity)
            );
        }
    }

    /// #9364: a member who joined apart may hold a load. Check the
    /// binding while its membership link is still present. A joined child
    /// has its own checkpoint and a spare side already let go.
    fn departure_assignment(&self, tree: &Tree, activity: Id, body: Id, ask: Ask) -> Option<Holds> {
        let carry = self.carries.get(&activity)?;
        if steps::member_parent(tree, activity).is_some() {
            return None;
        }
        let bound = sim::slots::hands::on_load(tree, body)?;
        if bound.activity != activity || bound.load != carry.board {
            return None;
        }
        let mut g = holds_on(tree, activity)?;
        let members = if g.phase == grips::CARRY {
            self.activities.everyone(activity)?
        } else {
            self.activities.members(activity)?
        };
        if !members.iter().any(|m| m.body == body && m.soul == ask.soul) {
            return None;
        }
        g.holds.retain(|h| h.body != body);
        g.since = ask.at;
        Some(g)
    }

    fn departing_grip(&mut self, tree: &mut Tree, activity: Id, body: Id, ask: Ask) -> R<()> {
        if let Some(g) = self.departure_assignment(tree, activity, body, ask) {
            self.activities.next = tree.next();
            self.activities.carry_grips(
                tree,
                activity,
                &g,
                (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent)),
            )?;
        }
        Ok(())
    }

    /// Retirement and a client gone cannot be refused for a grip write.
    /// Keep a failed leave untouched. On success both changes go into
    /// the same part, with the same cause as the leave.
    fn leave_carrier(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        activity: Id,
    ) -> R<Micros> {
        let remaining = self.departure_assignment(tree, activity, body, ask);
        let at = self.leave_member(tree, c, ask, body, activity)?;
        if !self
            .activities
            .everyone(activity)
            .is_some_and(|ms| ms.iter().any(|m| m.body == body))
        {
            self.departures.lost(activity, body);
        }
        if let Some(g) = remaining
            && g.phase == grips::CARRY
            && self
                .activities
                .everyone(activity)
                .is_some_and(|ms| ms.iter().all(|m| m.body != body))
        {
            self.activities.next = tree.next();
            if let Err(r) = self.activities.carry_grips(
                tree,
                activity,
                &g,
                (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent)),
            ) {
                eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
            }
        }
        Ok(at)
    }

    // The last hand on a restarted slide can be a member who joined
    // apart. Ordinary crew size does not tell us who is holding.
    fn supported_return(&self, tree: &Tree, activity: Id) -> Option<Holds> {
        let carry = self
            .carries
            .get(&activity)
            .or_else(|| self.carry_landings.get(&activity).map(|(k, _)| k))?;
        holds_on(tree, activity)
            .filter(|g| g.phase == grips::SUPPORTED_RETURN && g.load == carry.board)
    }

    /// Carrier `body` leaves `activity` (a leave, or its retire), for `by`'s intent and Soul, before the leave is
    /// written: a carry it is in breaks off, its load set down where it is (`souls:partner-left`, 0.135 C3), unless
    /// it is a side carrier and the load's crew is left without it (0.135 C5), when the carry goes on with its place
    /// empty and the world says so (`souls:carry-going-on`, `souls:carrier-left`).
    #[allow(clippy::too_many_arguments)]
    fn carrier_leaves(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        activity: Id,
        body: Id,
        now: Micros,
        by: (Id, Id),
        departure: Departure<'_>,
    ) -> R<()> {
        // One who is not a member of the carry leaves nothing it holds.
        if !self
            .activities
            .everyone(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == body))
        {
            return Ok(());
        }
        // #5067: a part on its way up or down hangs on both its carriers: the leave waits until it stands or lies.
        if self.raise_given_up_held(activity).is_some() {
            return Err(refusal(
                "raise.under-way",
                format!(
                    "{} holds its part where it leans; next: part lower {} to lay it down, then leave",
                    show(activity),
                    show(activity)
                ),
            ));
        }
        if self.raise_parked(activity) {
            return Err(refusal(
                "raise.under-way",
                format!(
                    "{} holds its part standing, not seated (the ground's map stayed busy); next: part raise {} to set it in \
                     its slot, or part lower {} to lay it down, then leave",
                    show(activity),
                    show(activity),
                    show(activity)
                ),
            ));
        }
        if self.raising.contains_key(&activity) {
            return Err(refusal(
                "raise.under-way",
                format!(
                    "{} is turning its part up or down; next: leave once it stands or lies (a few seconds)",
                    show(activity)
                ),
            ));
        }
        // leave_one removes the node only with its final member.
        // A receiver may be apart from the walking crew yet remain
        // a member, including the sole member of a lowering.
        let supported = self.supported_return(tree, activity);
        let last = match &supported {
            Some(h) => h.holds.len() == 1 && h.of(body).is_some(),
            None => self
                .activities
                .everyone(activity)
                .is_some_and(|m| m.len() == 1),
        };
        // A prepared landing is still in the crew's slot. Retiring
        // its last member removes that node now, before the map drain.
        // Take back the real track and discard the obsolete prepared
        // effects at landing_changed.
        if let Some((carry, _)) = self.carry_landings.remove(&activity) {
            self.landing_waits.remove(&activity);
            self.landings_unmapped.remove(&activity);
            self.carry_ready.retain(|r| {
                r.activity != activity || r.step != crate::assembly::Step::GenericLanding
            });
            self.retried.remove(&activity);
            self.carries.insert(activity, carry);
            if !last {
                // RELEASED contains the last hands, and the prepared
                // guard exempts them. Prepare both again after departure.
                let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
                self.drop_grip(tree, activity, body, now, word);
                return Ok(());
            }
        }
        // A real loss during the timeout return drops just that grip,
        // as it does while its transfer is pending above. A remaining
        // carrier keeps the original descent, never an offset release.
        let interrupted = matches!(departure, Departure::Forced(_))
            && self
                .carries
                .get(&activity)
                .is_some_and(|k| self.returning_pickup(k));
        if (supported.is_some() || interrupted) && !last {
            if interrupted {
                if let Some(k) = self.carries.get_mut(&activity) {
                    k.sides.retain(|(id, _)| *id != body);
                }
                // A new judgment must account for the former carrier as
                // a possible bystander. An old reply matches only its own
                // request, including its exact holders and effects.
                if let Some(probes) = self.probes.get_mut(&activity) {
                    probes.retain(|p| {
                        if p.fit.is_some() {
                            return true;
                        }
                        if let Some(sent) = &p.pending {
                            self.carry_ready.retain(|r| {
                                r.activity != activity
                                    || r.step != sent.step
                                    || r.holders != sent.holders
                                    || r.effects != sent.effects
                            });
                        }
                        false
                    });
                }
                self.no_break_off(activity);
            }
            self.drop_grip(
                tree,
                activity,
                body,
                now,
                (now, Actor::Soul(by.1), Cause::Intent(by.0)),
            );
            return Ok(());
        }
        // #9142: one apart from the crew who has no hand on the load leaves the carry as it is.
        if self.apart_empty_handed(tree, activity, body) {
            return Ok(());
        }
        let Some(mut carry) = self.carries.remove(&activity) else {
            // #5067: a crew holding its part with no carry (a seated frame it holds, or a part on a seating's track,
            // which only a retire leaves) loses only the leaver's hold.
            let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
            self.drop_grip(tree, activity, body, now, word);
            return Ok(());
        };
        if supported.is_none()
            && let Some(i) = side_goes_on(&carry, body)
        {
            carry.sides.remove(i);
            // #5373: a side that led the crew's walk leads it no more; the rest stop where they are.
            if self.led.get(&activity).is_some_and(|l| l.front == body) {
                self.led.remove(&activity);
            }
            let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
            let (load, e) = (carry.board, &mut self.activities);
            self.carries.insert(activity, carry);
            e.next = tree.next();
            e.load_word(
                tree,
                activity,
                load,
                "souls:carry-going-on",
                "souls:carrier-left",
                word,
            )?;
            // #5067: only its own hold goes; every other carrier keeps its grip.
            if let Some(mut h) = holds_on(tree, activity) {
                h.holds.retain(|x| x.body != body);
                h.since = now;
                e.next = tree.next();
                if let Err(r) = e.carry_grips(tree, activity, &h, word) {
                    eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                }
            }
            return Ok(());
        }
        // #7270: never onto a body outside the crew (a leave was judged before it, #7250; a retire or a Soul gone is
        // set down beside it, [`Engine::gone_down`]).
        let w = (now, Actor::Soul(by.1), Cause::Intent(by.0));
        let why = "souls:partner-left";
        let was_lowering = carry.lowering();
        // A lowering or its pending transfer has a checked current pose.
        // An interrupted lift can still be on an unchecked unseat path
        // through installed material (#8511). Preserve its original release.
        let descent = was_lowering && !matches!(departure, Departure::Member);
        self.offset_contacts.remove(&activity);
        if matches!(departure, Departure::Member)
            && let Some(pair) = contact::Contacts::at_leave(self, tree, c, &carry, body)
        {
            self.offset_contacts.insert(activity, pair);
        }
        let retiring = match departure {
            Departure::Forced(r) => r,
            Departure::Member => None,
        };
        let requested = carry.hoist;
        let here = self.kept.get(&activity).and_then(|k| k.1);
        self.owed.remove(&activity);
        // #9464: a leave is always taken; a load this build cannot set down in time stays held where it is.
        let given = if self.held_for_good(activity) {
            self.carries.insert(activity, carry);
            None
        } else {
            let work = self.work.clone();
            let _on = work.on(activity, carry.board);
            self.gone_down(c, tree, carry, here, why, w, true)
        };
        let kept = match given {
            // #7353: the last member gone leaves nobody to hold the load while its landing is judged: it comes straight
            // down as before when no body outside the crew is under it; never where its guard refused it (#7408).
            None if last
                && self.probe_out(activity)
                && !self.landing_refused(activity)
                && !self.held_for_good(activity) =>
            {
                match self.carries.remove(&activity) {
                    Some(k)
                        if Fixed::of(tree, k.ground).is_ok_and(|f| k.release_borne(&f, here))
                            && self
                                .release_onto(c, tree, &k, here.map(|h| h.0), w.0)
                                .is_empty() =>
                    {
                        self.kept.remove(&activity);
                        Some(k)
                    }
                    Some(k) => {
                        self.carries.insert(activity, k);
                        None
                    }
                    None => None,
                }
            }
            kept => kept,
        };
        let Some(mut carry) = kept else {
            // The last member going takes the crew's node with it: a load with no clear ground to come down on is left
            // where it is held, on the ground and out of the crew, unsupported.
            if last && let Some(mut carry) = self.carries.remove(&activity) {
                self.kept.remove(&activity);
                let rule = match self.without_ground(activity) {
                    true => lowering::NoRest::Nowhere.rule(),
                    false => lowering::NoRest::Unjudged.rule(),
                };
                eprintln!(
                    "worldd: {rule}: {} stays where it is, unsupported as its last carrier goes",
                    show(carry.board)
                );
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                let ground = carry.ground;
                if descent {
                    carry.leave_lowering(tree, now, ground, transfer)?;
                } else {
                    carry.leave_held(tree, now, ground, here.map(|h| h.0), transfer)?;
                }
                let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
                self.activities.stream.extend(effects);
                self.activities.next = tree.next();
                self.left_in_the_air(tree, carry.board, now);
                self.fixed.remove(&ground);
                self.probes.remove(&activity);
                self.retirement_reply(tree, &carry, requested, false);
                let_go(&mut self.activities, tree, activity, w);
                self.unhold(activity);
            }
            // #7408: kept while its landing is judged, as after a lowering: the front's own leave lets it walk on; a
            // partner's stops the front's walk with the carry.
            match self.led.get(&activity).map(|l| l.front) {
                Some(front) if front == body => {
                    self.led.remove(&activity);
                }
                Some(_) => {
                    self.broke.insert(activity, why);
                }
                None => {}
            }
            return Ok(());
        };
        if let Err(r) = self.broke_off(c, &mut carry, tree, now, here, why, Some(by)) {
            self.unhold(activity);
            return Err(r);
        }
        // #5067: the load goes down on its track, its node kept until it rests. The last member going (a retire: a
        // leave of the last waits) takes the node with it, so its load is set down at once.
        if last && carry.lowering() {
            let t0 = carry.hoist.map_or(now, |h| h.t0);
            self.fixed.remove(&carry.ground);
            let found = self.retirement_rest(c, tree, &mut carry, now, retiring, was_lowering);
            self.probes.remove(&activity);
            let rest = found.ok().map(|r| r.0);
            if rest != Some([0, 0]) {
                self.waiting_said.remove(&activity);
                self.load_said.remove(&activity);
                self.say_waiting(
                    tree,
                    (activity, carry.board),
                    (found.map_or_else(|r| r.rule(), |r| r.1), why),
                    (None, rest),
                    BTreeSet::new(),
                    w,
                );
            }
            if let Err(r) = found {
                eprintln!(
                    "worldd: {}: {} stays where it is, unsupported at last retirement",
                    r.rule(),
                    show(carry.board)
                );
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                if descent {
                    carry.leave_lowering(tree, now, carry.ground, transfer)?;
                } else {
                    carry.leave_held(tree, now, carry.ground, here.map(|h| h.0), transfer)?;
                }
            } else {
                let mint = &mut self.mint;
                carry.lower(tree, now, || {
                    mint.mint()
                        .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
                })?;
            }
            let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
            self.activities.stream.extend(effects);
            self.activities.next = tree.next();
            if rest.is_none() {
                self.left_in_the_air(tree, carry.board, now);
            }
            let w = (now, Actor::Soul(by.1), Cause::Intent(by.0));
            if rest.is_some() {
                self.activities.carry_track(
                    tree,
                    activity,
                    carry.board,
                    "souls:released",
                    (t0, now),
                    None,
                    w,
                )?;
            }
            self.retirement_reply(tree, &carry, requested, rest.is_some());
            let_go(&mut self.activities, tree, activity, w);
            self.unhold(activity);
        } else if carry.lowering() {
            self.carries.insert(activity, carry);
        }
        // The front's own leave lets it walk on; a partner's stops the front's walk with the carry.
        if self.led.get(&activity).is_some_and(|l| l.front != body) {
            self.broke.insert(activity, "souls:partner-left");
        }
        if let Some(s) = self.asm.as_mut() {
            s.ended(activity);
        }
        Ok(())
    }

    /// Says who holds which grip of `load`, riding `activity`'s slot as it is now on `tree` (#5067, [`grips::assign`]):
    /// its first two holders its front and back ([`Engine::holds_for`], #9096), `sides` its side carriers and their places, in [`grips::CARRY`] from
    /// `by`'s time. A load of no grips has no holds. A failure is said and changes nothing: the carry goes on.
    fn grip(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        load: Id,
        sides: &[(Id, [i64; 2])],
        phase: &str,
        by: (Micros, Actor, Cause),
    ) {
        let holds = (|| -> R<Holds> {
            let n = tree
                .handle(load)
                .and_then(|h| tree.node(h))
                .ok_or_else(|| refusal("carry-grips", show(load)))?;
            let at = n
                .place()
                .ok_or_else(|| refusal("carry-grips", show(load)))?;
            let held = (at.position, at.orientation);
            let holds = self.holds_for(tree, activity, (load, n.kind().as_str()), held, sides)?;
            Ok(Holds {
                load,
                phase: phase.to_owned(),
                since: by.0,
                until: None,
                holds,
            })
        })();
        let said = holds.and_then(|h| {
            self.activities.next = tree.next();
            self.activities.carry_grips(tree, activity, &h, by)
        });
        if let Err(r) = said {
            eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
        }
    }

    /// The carriers still holding crew `activity`'s part, for the reach of their grips (#5067 item 3): each hold kept on
    /// its node whose body stands on the crew's ground, where it holds the part (the middle of its hands) in the crew's
    /// node's frame. Empty when it keeps no holds.
    fn reaches(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
    ) -> Vec<crate::assembly::Carrier> {
        match holds_on(tree, activity) {
            Some(h) => self.reaches_of(tree, c, slots, activity, &h),
            None => Vec::new(),
        }
    }

    /// [`Engine::reaches`] for holds `h` of crew `activity`, said or not (FOR-FABLE 6: a fed part's carrier who let go).
    fn reaches_of(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
        h: &Holds,
    ) -> Vec<crate::assembly::Carrier> {
        self.holds_reach(tree, slots, activity, h)
            .into_iter()
            .filter_map(|(ground, carrier)| {
                // #9122: where it stands, in the crew's ground's frame, whatever node it stands on.
                let feet = stands_on(tree, c, ground, carrier.body).ok()?;
                // #5434: one that does not stand on a floor reaches nothing ([`stands_to_hold`]).
                let stands = stands_to_hold(c, carrier.body);
                let reach = crate::assembly::reach_standing(stands, carrier.reach);
                Some(crate::assembly::Carrier {
                    feet,
                    reach,
                    more: reach_more(c, carrier.body),
                    ..carrier
                })
            })
            .collect()
    }

    /// The ground crew `activity`'s holds are read on: its carry's own (#8784: its carriers' floor, whose frame its
    /// node's pose is read in), its set-in's own (its carry ends where its part's track starts; #9963: on a building's
    /// floor too, while its node lives on the open ground), else its node's.
    fn crew_ground(&self, tree: &Tree, activity: Id) -> Option<Id> {
        self.carries
            .get(&activity)
            .or_else(|| self.carry_landings.get(&activity).map(|(carry, _)| carry))
            .map(|k| k.ground)
            .or_else(|| self.asm.as_ref()?.set_in_ground(activity))
            .or_else(|| {
                tree.handle(activity)
                    .and_then(|n| tree.node(n))
                    .and_then(|n| n.parent())
            })
    }

    /// Each contact of holds `h` with crew `activity`'s part, before where its body stands is read
    /// ([`Engine::reaches_of`]; #6300: the controller's tick asks with where its step would stand it): the crew's
    /// ground, where its feet must be for the contact to count, and the contact with no feet yet, nor how much farther its body
    /// reaches than most.
    fn holds_reach(
        &self,
        tree: &Tree,
        slots: &Slots,
        activity: Id,
        h: &Holds,
    ) -> Vec<(Id, crate::assembly::Carrier)> {
        let Some(ground) = self.crew_ground(tree, activity) else {
            return Vec::new();
        };
        self.contact_carriers(tree, ground, activity, h, |b| slots.reach_of(b))
    }
    fn contact_carriers(
        &self,
        tree: &Tree,
        ground: Id,
        activity: Id,
        h: &Holds,
        reach: impl Fn(Id) -> i64,
    ) -> Vec<(Id, crate::assembly::Carrier)> {
        let Some(at) = tree
            .handle(h.load)
            .and_then(|n| tree.node(n))
            .filter(|n| n.parent() == Some(activity))
            .and_then(|n| n.place())
        else {
            return Vec::new();
        };
        let grips = tree
            .handle(h.load)
            .and_then(|n| tree.node(n))
            .and_then(|n| self.grips.for_kind(n.kind().as_str()));
        h.holds
            .iter()
            .filter_map(|hold| {
                let [a, b] = hold.hands;
                let mid = Vec3::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2);
                let g = at.orientation.rotate(mid).ok()?;
                // Both hands' contacts on the crew's ground: admission checks each of an authored pair (#7755).
                let contact = |p| {
                    at.orientation.rotate(p).ok().map(|p| {
                        Vec3::new(
                            at.position.x + p.x,
                            at.position.y + p.y,
                            at.position.z + p.z,
                        )
                    })
                };
                let authored = grips.is_some_and(|g| crate::assembly::authored_hands(g, hold));
                let carrier = crate::assembly::Carrier {
                    hands: match authored {
                        true => Some([contact(a)?, contact(b)?]),
                        false => None,
                    },
                    body: hold.body,
                    feet: Vec3::ZERO,
                    more: 0,
                    reach: reach(hold.body),
                    grip: Vec3::new(
                        at.position.x + g.x,
                        at.position.y + g.y,
                        at.position.z + g.z,
                    ),
                };
                Some((ground, carrier))
            })
            .collect()
    }

    /// The fixed geometry of each ground a carry is on, read again where it is stale (0.135 C7, [`FixedRead`]): the
    /// walkers' ground has changed since (`versions`, G3's) or a carry on it has begun or ended (a load taken, lifted
    /// or set down, which no walker's map sees); each carry by its activity and when it began, as a crew's id outlives
    /// its carry (set down, then taking another part). Returns the grounds that could not be read, each with why.
    fn read_fixed(&mut self, tr: &Tree, versions: &sim::ground::Versions) -> BTreeMap<Id, String> {
        let mut on: BTreeMap<Id, Vec<(Id, Micros)>> = BTreeMap::new();
        for (a, c) in &self.carries {
            let began = c.track.first().map_or(0, |s| s.0);
            on.entry(c.ground).or_default().push((*a, began));
        }
        // Set-downs can change fixed material even when the walking map stays current.
        for s in self.stance_face.values() {
            on.entry(s.ground).or_default();
        }
        let mut unread = BTreeMap::new();
        for (ground, carries) in on {
            let fresh = self
                .fixed
                .get(&ground)
                .is_some_and(|(v, c, _, _)| v == versions && *c == carries);
            if fresh {
                continue;
            }
            // #5571: with the parts seated on it, which no walker's map holds.
            match fixed_seated(tr, &self.loads, ground) {
                Ok((g, seated)) => {
                    self.fixed
                        .insert(ground, (versions.clone(), carries, g, seated));
                }
                Err(e) => {
                    self.fixed.remove(&ground);
                    unread.insert(ground, e);
                }
            }
        }
        unread
    }

    /// #9123: each carry whose every member now stands on another floor than the one it works on is handed over to
    /// that floor ([`handed_to`], [`Carry::move_onto`]): one transform of its state at this tick, nothing moved in the
    /// world; the floor is kept on its node at once ([`F_FLOOR`](sim::activity::carry::F_FLOOR), so a restart sets
    /// the load down there), and its led walk's goal and turn are said in the new frame too. From then on its steps,
    /// its set-down and its break-off are that floor's. A carry kept from a break-off or on its way down stays.
    /// Whether any was handed over.
    fn hand_over(&mut self, tree: &mut Tree, c: &Controller, now: Micros) -> bool {
        // Off: no carry is ever handed over, and nothing here runs.
        if !self.through {
            return false;
        }
        let mut any = false;
        let ids: Vec<Id> = self.carries.keys().copied().collect();
        for a in ids {
            if self.kept.contains_key(&a) {
                continue;
            }
            let Some(members) = self.activities.members(a) else {
                continue;
            };
            let Some(carry) = self.carries.get_mut(&a) else {
                continue;
            };
            let bodies: Vec<Id> = members
                .iter()
                .take(2)
                .map(|m| m.body)
                .chain(carry.sides.iter().map(|s| s.0))
                .collect();
            if carry.lowering() || bodies.len() < 2 {
                continue;
            }
            let Some(to) = handed_to(tree, c, carry, &bodies) else {
                continue;
            };
            let from = carry.ground;
            if let Err(r) = carry.move_onto(tree, to) {
                eprintln!("worldd: the carry {} was not handed over: {r}", show(a));
                continue;
            }
            if let Err(r) = carry.keep_floor(tree, now) {
                eprintln!("worldd: a carry's floor was not kept: {r}");
            }
            any = true;
            self.crossing.remove(&a);
            // What was kept for it in the old floor's frame: a pass round a body, why a tick held it.
            self.passes.remove(&a);
            self.joint_held.remove(&a);
            if let Some(led) = self.led.get_mut(&a) {
                let onto = |p: Vec3| crate::swing::into_frame(tree, from, p, to);
                led.goal = led.goal.and_then(onto);
                led.turn = led.turn.and_then(|(g, h)| {
                    let at = onto(Vec3::new(g[0], 0, g[1]))?;
                    let ahead = onto(Vec3::new(g[0] + h[0], 0, g[1] + h[1]))?;
                    Some(([at.x, at.z], [ahead.x - at.x, ahead.z - at.z]))
                });
            }
        }
        any
    }

    /// The carries' say in the bodies' step that follows (#6300, [`CarryJoint`]): each crew's bodies and its load
    /// take every tick of the controller together, or the crew stands. The fixed geometry of the carries' grounds is
    /// read here, before the bodies step ([`Engine::read_fixed`]), into the cache the engine's tick reads: the tick
    /// checks no step its controller has judged, so the two never judge one step twice.
    pub fn joint<'a>(
        &'a mut self,
        live: &'a Tree,
        versions: &sim::ground::Versions,
    ) -> CarryJoint<'a> {
        for step in self.stance_face.values_mut() {
            step.check_ground(versions);
        }
        self.joint_held.clear();
        self.crossing.clear();
        self.joint_asked.clear();
        if !self.carries.is_empty() || !self.stance_face.is_empty() {
            self.read_fixed(live, versions);
        }
        CarryJoint {
            e: self,
            live,
            loads: BTreeMap::new(),
            places_at: None,
            booked: Default::default(),
        }
    }

    fn take(&mut self, carry: &mut Carry, by: Option<(Id, Id)>) {
        let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
        self.push(effects, by);
    }

    fn push(&mut self, effects: Vec<Effect>, by: Option<(Id, Id)>) {
        for mut e in effects {
            if let Some((intent, soul)) = by
                && !steps::own_leave_row(&e)
                && !said_to_one(&e)
            {
                e.envelope.cause = Cause::Intent(intent);
                e.envelope.actor = Actor::Soul(soul);
            }
            self.out.push(e);
        }
    }

    /// Moves the writers' entries to [`Engine::out`], caused by `by`'s intent and acted by its Soul.
    fn collect(&mut self, by: Option<(Id, Id)>) {
        let mut effects: Vec<Effect> = self.activities.stream.drain(..).collect();
        for c in self.carries.values_mut() {
            effects.extend(c.log.parts.drain(..).flatten());
        }
        self.push(effects, by);
    }

    /// Where a wait for work done off the clock thread (a commit out with the edit checker, a seating tried again
    /// for a stale map) is counted from, when it starts in the tick that starts at `now` (#8305, by #8614's rule for
    /// an act's open time): the newest tick due by the clock, when this one runs late. A world behind its clock runs
    /// its owed ticks back to back, each at its own past start: counted from there, a wait of ten world seconds is
    /// over in a fraction of a real one, before the work can come back. On time it is `now`. The clock's reading is
    /// an input from outside: counted from past the tick's start it is told to the recorder ([`Engine::counted_late`]),
    /// and a replay given it back counts from the same world time and gives the wait up at the same tick.
    pub(crate) fn opened(&mut self, now: Micros) -> Micros {
        let from = self.newest_due.map_or(now, |due| due.max(now));
        if from > now {
            self.counted_late = Some(from);
        }
        from
    }

    /// Restore this crew before a retirement or expired client can
    /// remove its last member and the slot with it. Consume exactly
    /// this rider. The first motion step still owns the others.
    fn rider_before_departure(&mut self, tr: &mut Tree, c: &Controller, activity: Id, now: Micros) {
        if let Some(i) = self.riding.iter().position(|(a, _)| *a == activity) {
            let (_, load) = self.riding.remove(i);
            self.resume_rider(tr, c, activity, load, now);
        } else if self.owed.contains(&activity) {
            // #9464: held since the first tick, its turn brought forward.
            self.rider_down(tr, c, activity, now);
        }
    }

    /// Recover from the actual slot and start the ordinary restart
    /// release. This takes no motion sample.
    fn resume_rider(&mut self, tr: &mut Tree, c: &Controller, activity: Id, load: Id, now: Micros) {
        if self.rider_held(tr, c, (activity, load), now, None, RESTARTED) {
            self.rider_down(tr, c, activity, now);
        }
    }

    /// The first half of [`Engine::resume_rider`] (#9464): the crew's carry as the restart found it, held where it is
    /// and owed a set-down ([`Engine::rider_down`]). Reads nothing of its ground's fixed geometry. False when there
    /// is nothing more to do for it: a raise or a lift goes on down its own track, and with `live_slots` a crew whose
    /// required leave still waits holds on, its rest found as before the restart (#9428). `why` it is set down.
    fn rider_held(
        &mut self,
        tr: &mut Tree,
        c: &Controller,
        (activity, load): (Id, Id),
        now: Micros,
        live_slots: Option<&Slots>,
        why: &'static str,
    ) -> bool {
        let found = tr.handle(activity).and_then(|h| tr.node(h)).and_then(|n| {
            Some((
                n.parent()?,
                n.audience(),
                n.place().map(|p| (p.position, p.orientation))?,
            ))
        });
        let Some((ground, audience, here)) = found else {
            return false;
        };
        // #8784: a crew whose carry worked on a floor has its load set down there, from where the node is, said in
        // that floor's frame: the floor its carry kept on its node, never guessed from where its members stand.
        let kept = tr.handle(activity).and_then(|h| tr.node(h)).and_then(|n| {
            match n.fields().get(&sim::activity::carry::F_FLOOR) {
                Some(Value::Array(v)) => v.first().and_then(|v| read_id(v).ok()),
                _ => None,
            }
        });
        let (ground, here) = kept
            .and_then(|f| {
                let (_, x) = sim::activity::carry::node_frame(tr, activity, f)?;
                let at = sim::activity::carry::back_onto(&x, here.0, here.1).ok()?;
                Some((f, at))
            })
            .unwrap_or((ground, here));
        let carry = Carry::new(
            activity,
            load,
            ground,
            audience,
            self.header.clone(),
            self.rules.clone(),
        );
        // #5067: a raise part way goes on down its own track until the part lies; never set down leaning.
        let Some(mut carry) = self.raise_resumed(tr, activity, load, ground, here, carry, c, now)
        else {
            return false;
        };
        // 0.135 C4: set down the way it is held, as its entry states it.
        if let Some((l, at, held)) = tr.handle(load).and_then(|h| tr.node(h)).and_then(|n| {
            let p = n.place()?;
            Some((
                self.loads.for_kind(n.kind().as_str())?,
                p.position,
                p.orientation,
            ))
        }) {
            carry.load = l.held_at(at, held).unwrap_or(Load { turn: held, ..*l });
        }
        // #5067: from where the node is, down a set-down's track to rest on its carriers' floor (a lift cut off
        // by the restart left the node between the floor and carrying height).
        let floor = self
            .activities
            .members(activity)
            .unwrap_or(&[])
            .iter()
            .filter_map(|m| c.body(m.body))
            .find(|m| {
                m.pose.frame.node == ground
                    && m.pose.frame.slot.is_none()
                    && matches!(m.pose.support, replica::pose::Support::Surface { .. })
            })
            .and_then(feet)
            .map(|at| at.y);
        // A restarted load can be partway through a lift or lowering. Its actual held
        // clearance decides which boxes can support it and where it can slide aside.
        let [_, x, _, z] = here.1.parts();
        let recorded = self.turn_origins.remove(&activity);
        let announced = self.turn_notices.remove(&activity) == Some(load);
        if x != 0 || z != 0 {
            let Some(h) =
                self.interrupted_lift(tr, c, &carry, (here, floor), recorded.as_ref(), now)
            else {
                carry.hoist = Some(sim::activity::carry::Hoist::unverified(
                    now, ground, here, announced,
                ));
                self.carries.insert(activity, carry);
                return false;
            };
            carry.back = true;
            carry.hoist = Some(h);
            if carry.lowering() {
                // The return is already admitted. Each step, including
                // this one, still needs the ordinary descent checks.
                self.carries.insert(activity, carry);
                return false;
            }
        } else if let Some(floor) = floor {
            carry.load = carry.load.at_height(here.0.y, floor);
            carry.check_released_box(tr, &self.entries, here.1);
            if let Some(slots) = live_slots
                && self
                    .restore_departure(tr, c, slots, &mut carry, here, now)
                    .is_some()
            {
                self.carries.insert(activity, carry);
                return false;
            }
        }
        self.carries.insert(activity, carry);
        self.kept.insert(activity, (why, Some((here, floor))));
        // A set-down its crew asks meanwhile waits for this one ([`Engine::waits_for_break_off`]).
        self.kept_judged.insert(activity);
        self.owed.insert(activity);
        true
    }

    /// The second half of [`Engine::resume_rider`] (#9464): sets the load of `activity`, held since the restart, down.
    fn rider_down(&mut self, tr: &mut Tree, c: &Controller, activity: Id, now: Micros) {
        self.owed.remove(&activity);
        // Set down otherwise since.
        let Some((why, here)) = self.kept.remove(&activity) else {
            return;
        };
        let Some(carry) = self.carries.remove(&activity) else {
            return;
        };
        self.settling = Some(activity);
        self.waiting_said.remove(&activity);
        self.load_said.remove(&activity);
        let load = carry.board;
        let work = self.work.clone();
        let _on = work.on(activity, load);
        // #7259: never onto a body outside the crew: kept held while one stands there.
        let world = (now, Actor::World, Cause::World);
        let Some(mut carry) = self.kept_or_down(c, tr, carry, here, why, world) else {
            // Held on, and no verdict is out: a set-down asked of its crew waits for nothing.
            if !self.probe_out(activity) {
                self.no_break_off(activity);
            }
            return;
        };
        self.kept_judged.remove(&activity);
        match self.broke_off(c, &mut carry, tr, now, here, why, None) {
            Ok(()) => {
                if carry.lowering() {
                    self.carries.insert(activity, carry);
                }
                self.set_down_by_world(tr, now, activity, load, why);
            }
            Err(r) => {
                eprintln!("worldd: {} was not set down ({why}): {r}", show(load));
                self.unhold(activity);
            }
        }
    }

    /// #9464: takes what a start read beside the log: this `build`, and the note of the run before, when it ended
    /// itself on a load ([`crate::stalled`]).
    pub fn with_note(
        mut self,
        build: String,
        note: Option<crate::stalled::Note>,
        replayed: Option<BTreeMap<Id, crate::stalled::Left>>,
        work: Arc<crate::stalled::Work>,
    ) -> Self {
        self.build = build;
        self.note = note;
        self.replayed = replayed;
        self.work = work;
        self
    }

    /// #9464, the first tick after a start: every load found riding is held where it is and owed a set-down, except one
    /// a run of this build ended itself on: that one is left held, which is written on its crew's node, so that the next
    /// restart needs no note to know it.
    fn hold_riders(
        &mut self,
        tr: &mut Tree,
        c: &Controller,
        slots: &Slots,
        note: Option<crate::stalled::Note>,
        now: Micros,
    ) {
        let note = note.filter(|n| n.build == self.build);
        for (activity, load) in std::mem::take(&mut self.riding) {
            let before = crate::stalled::Left::of(tr, activity);
            let told = note
                .as_ref()
                .filter(|n| (n.crew, n.load) == (activity, load))
                .filter(|n| before.as_ref().is_none_or(|b| b.at != n.at));
            let held = before
                .clone()
                .filter(|b| b.load == Some(load) && b.build == self.build);
            let replayed = self.replayed.as_ref().map(|r| r.get(&activity).cloned());
            let left = replayed.unwrap_or_else(|| match (told, held) {
                (Some(n), held) => Some(crate::stalled::Left {
                    load: Some(load),
                    build: n.build.clone(),
                    tried: held.map_or(Tried::No, |h| h.tried.at_start(true)),
                    at: n.at,
                }),
                (None, held) => held.map(|h| crate::stalled::Left {
                    tried: h.tried.at_start(false),
                    ..h
                }),
            });
            // One left held is not taken up again by a leave that waits: that would work it out unseen.
            let live_slots = left.is_none().then_some(slots);
            let owed = self.rider_held(tr, c, (activity, load), now, live_slots, RESTARTED);
            let Some(left) = left.filter(|_| owed) else {
                continue;
            };
            self.owed.remove(&activity);
            self.no_break_off(activity);
            self.left_now.push((activity, left.to_value()));
            if before.as_ref() != Some(&left) {
                let set = vec![(sim::activity::carry::F_LEFT_HELD, left.to_value())];
                if let Err(r) = self.set_goal(tr, now, activity, set) {
                    eprintln!("worldd: {} left held was not written: {r}", show(load));
                }
            }
            eprintln!(
                "worldd: {}: {} stays held by {}: this build ended itself while it was being set down{}",
                crate::stalled::TOO_LONG,
                show(load),
                show(activity),
                match left.tried {
                    Tried::No => "; tried again when its crew asks or leaves, or by another build",
                    Tried::Ended =>
                        ", also once it had been seen to be quick; tried again by another build only",
                    _ =>
                        ", and again when its crew asked; tried again beside the clock when its last holder leaves, or \
                         by another build",
                }
            );
            let world = (now, Actor::World, Cause::World);
            let rule = (crate::stalled::TOO_LONG, RESTARTED);
            self.say_waiting(
                tr,
                (activity, load),
                rule,
                (None, None),
                BTreeSet::new(),
                world,
            );
            self.left.insert(activity, left);
        }
        self.count_left();
    }

    /// #9464: the loads left held, for `health.json`.
    fn count_left(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        let good = self.left.values().filter(|l| l.tried.for_good()).count();
        crate::stalled::LEFT.store(self.left.len() as u64, Relaxed);
        crate::stalled::FOR_GOOD.store(good as u64, Relaxed);
    }

    /// #9464: a replay's word of the loads left held at the tick about to run ([`crate::answers::Config::left_held`]).
    pub(crate) fn replay_left(&mut self, left: BTreeMap<Id, crate::stalled::Left>) {
        self.replayed = Some(left);
    }

    /// #9464: a leave is always taken, so a load left held is no end: while a leave of its crew waits, its
    /// set-down is worked out beside the clock on a copy, once a minute, where it can hold up nobody. Quick there, it is
    /// owed again and set down from the next tick on as any other, its landing judged as ever, and the leave is done
    /// once it lies. That it was quick is on the crew's node first, so a run that still ends itself on it is the last.
    fn trials(&mut self, tr: &mut Tree, now: Micros) {
        let left = &self.left;
        self.trials
            .retain(|a, _| left.get(a).is_some_and(|l| l.tried.trial()));
        let waiting: Vec<(Id, Id, Tried)> = self
            .left
            .iter()
            .filter(|(_, l)| l.tried != Tried::Fits)
            .filter_map(|(a, l)| Some((*a, self.waiting_leave(*a)?, l.tried)))
            .collect();
        for (a, leave, tried) in &waiting {
            let why = refusal(
                crate::stalled::TOO_LONG,
                format!(
                    "working out where its load can rest has ended the world, so the leave of a carrier it cannot be \
                     held without waits until {}",
                    leave_waits_for(*tried)
                ),
            );
            self.say_leave_wait(tr, *a, *leave, Some(&why), now);
        }
        let mut quick: Vec<Id> = Vec::new();
        if let Some(r) = &self.replayed {
            quick.extend(r.iter().filter(|r| r.1.tried == Tried::Fits).map(|r| *r.0));
        } else {
            for (a, _, tried) in waiting {
                if !tried.trial() {
                    continue;
                }
                match self
                    .trials
                    .get_mut(&a)
                    .map(|t| (t.answer(), t.out(), t.again))
                {
                    Some((Some(true), ..)) => quick.push(a),
                    Some((Some(false), ..)) => {
                        if let Some(load) = self.carries.get(&a).map(|k| k.board) {
                            eprintln!(
                                "worldd: {}: {} is still too slow to set down, so the leave of its carrier waits; \
                                 tried again beside the clock in a minute, or by another build",
                                crate::stalled::TOO_LONG,
                                show(load)
                            );
                        }
                    }
                    Some((None, true, _)) => {
                        if self.trials.get_mut(&a).is_some_and(|t| t.overdue(now)) {
                            eprintln!(
                                "worldd: {}: the set-down of crew {}'s load tried beside the clock has not come back \
                                 in a minute; no other is begun for it",
                                crate::stalled::TOO_LONG,
                                show(a)
                            );
                        }
                    }
                    Some((None, false, again)) if now < again => {}
                    _ => {
                        if let (Some(k), Ok(transfer)) =
                            (self.carries.get(&a), self.mint.clone().mint())
                        {
                            let here = self.kept.get(&a).and_then(|k| k.1);
                            let (carry, tree) = (k.planning_copy(), tr.frozen());
                            let t = crate::stalled::Trial::begin(carry, tree, here, now, transfer);
                            self.trials.insert(a, t);
                        }
                    }
                }
            }
        }
        for a in quick {
            let Some(l) = self.left.get_mut(&a) else {
                continue;
            };
            l.tried = Tried::Fits;
            let to = l.to_value();
            self.trials.remove(&a);
            self.owed.insert(a);
            self.left_now.push((a, to.clone()));
            let set = vec![(sim::activity::carry::F_LEFT_HELD, to)];
            if let Err(r) = self.set_goal(tr, now, a, set) {
                eprintln!("worldd: {}'s load was not said to be quick: {r}", show(a));
            }
            self.count_left();
        }
        let late = self.trials.values().filter(|t| t.late()).count();
        crate::stalled::TRIALS_LATE.store(late as u64, std::sync::atomic::Ordering::Relaxed);
    }

    /// #9464: the leave of a member of crew `a` that waits, named to the crew or to the work it is part of.
    fn waiting_leave(&self, a: Id) -> Option<Id> {
        let members = self.activities.everyone(a)?;
        self.held
            .values()
            .flatten()
            .find(|x| x.verb == Verb::Leave && members.iter().any(|m| m.body == x.body))
            .map(|x| x.id)
    }

    /// #9464: whether crew `a`'s load is one the clock leaves alone unless asked.
    fn left_out(&self, a: &Id) -> bool {
        self.left.get(a).is_some_and(|l| l.tried != Tried::Fits)
    }

    /// #9464: the one kept load judged at this tick, so that however many are held a tick's work is one's: first one
    /// whose landing came back clear, then those a restart owes, the lowest first, then the others in turn. One left
    /// held is never judged unasked, and one whose verdict is still out is not judged again before it comes.
    fn kept_turn(&mut self, tr: &mut Tree, c: &Controller, now: Micros) -> Option<Id> {
        let clear = self.kept.keys().copied().find(|a| {
            !self.left_out(a)
                && !self.probe_out(*a)
                && self.probes.get(a).is_some_and(|p| {
                    p.iter()
                        .any(|x| matches!(x.answer, Some((t, Ok(()))) if now < t + PROBE_KEPT))
                })
        });
        if clear.is_some() {
            return clear;
        }
        let height = |a: &Id| {
            self.kept
                .get(a)
                .and_then(|k| k.1)
                .map_or(i64::MIN, |h| h.0.0.y)
        };
        // The next owed one is taken once the last lies, so what a slow one cost is on the log before the next is
        // begun; a load that waits for someone under it holds up no other.
        let settling = self.settling.is_some_and(|a| {
            self.goes_down(a) && !self.carries.get(&a).is_some_and(Carry::descent_waiting)
        });
        let mut owed: Vec<Id> = if settling {
            Vec::new()
        } else {
            self.owed.iter().copied().collect()
        };
        owed.sort_by_key(|a| (height(a), *a));
        for a in owed {
            match self.held_below(a) {
                None => return Some(a),
                // The lower one is on its way down, or its turn is still to come: this one waits for it.
                Some(b) if self.goes_down(b) => {}
                // It stays where it is: this one is held above it, and its crew told, then judged in turn.
                Some(_) => {
                    self.owed.remove(&a);
                    self.no_break_off(a);
                    if let Some(load) = self.carries.get(&a).map(|k| k.board) {
                        let world = (now, Actor::World, Cause::World);
                        let rule = (OVER_HELD, RESTARTED);
                        self.say_waiting(tr, (a, load), rule, (None, None), BTreeSet::new(), world);
                    }
                }
            }
        }
        let (tr, grounds) = (&*tr, lowering::Grounds::default());
        let ready = |a: &Id| {
            let why = self.kept.get(a).map(|k| k.0);
            !self.owed.contains(a)
                && !self.left_out(a)
                && self.slow_due(tr, c, *a, now, &grounds)
                && (why == Some(LIFT_RETURN) || !self.probe_out(*a))
                && (why != Some(RESTARTED) || self.held_below(*a).is_none())
        };
        let last = self.kept_last;
        let next = |after: bool| {
            self.kept
                .keys()
                .copied()
                .find(|a| (!after || Some(*a) > last) && ready(a))
        };
        next(true).or_else(|| next(false))
    }

    /// Whether crew `a`'s held load is going down, or still will without being asked.
    fn goes_down(&self, a: Id) -> bool {
        self.owed.contains(&a)
            || self.probe_out(a)
            || self.carry_landings.contains_key(&a)
            || self.carries.get(&a).is_some_and(Carry::lowering)
    }

    /// #9464: the crew whose load is held lower than crew `a`'s, on the same ground, where that one would come down.
    /// Nothing held is fixed ground, so no landing check sees it: a load is never set down through or onto one that
    /// still has to move.
    fn held_below(&self, a: Id) -> Option<Id> {
        let at = |a: Id| {
            let k = self
                .carries
                .get(&a)
                .or_else(|| self.carry_landings.get(&a).map(|l| &l.0))?;
            let p = match (k.hoist, k.track.last()) {
                (Some(h), _) => h.at,
                (None, Some(t)) => (t.1, t.2),
                (None, None) => self.kept.get(&a)?.1?.0,
            };
            let on_plan = sim::activity::carry::outline_at(&k.load, p, 0).ok()?.0;
            Some((k.ground, p.0.y, on_plan))
        };
        let (ground, y, over) = at(a)?;
        self.carries
            .keys()
            .chain(self.carry_landings.keys())
            .copied()
            .filter(|b| *b != a)
            .find(|b| {
                at(*b).is_some_and(|(g, by, q)| {
                    g == ground && (by, *b) < (y, a) && sim::activity::carry::overlap(&over, &q)
                })
            })
    }

    /// #9464: the loads left held that are out of their crews' slots now: each crew's node says so, keeping only which
    /// note it was, and the crew is as any other.
    fn left_over(&mut self, tr: &mut Tree, now: Micros) {
        let gone: Vec<Id> = self
            .left
            .iter()
            .filter(|(a, l)| {
                crate::assembly::in_slot(tr, **a, sim::activity::carry::SLOT) != l.load
            })
            .map(|(a, _)| *a)
            .collect();
        for a in gone {
            let Some(l) = self.left.remove(&a) else {
                continue;
            };
            self.count_left();
            if tr.handle(a).is_none() {
                continue;
            }
            let set = vec![(sim::activity::carry::F_LEFT_HELD, l.over().to_value())];
            if let Err(r) = self.set_goal(tr, now, a, set) {
                eprintln!("worldd: {}'s load left held was not cleared: {r}", show(a));
            }
        }
    }

    /// #9464: whether a restart still owes a load its first try: anything else that would set one down waits, so that a
    /// tick's work stays one load's.
    pub(crate) fn restart_owes(&self) -> bool {
        !self.riding.is_empty() || !self.owed.is_empty()
    }

    /// #9464: why a walk of crew `a` is not taken while a restart still holds its load: its set-down is to come or being
    /// judged, waits for room or for a load held under it, or was left out as too slow. #5665: a restart sets a crew's
    /// load down and its old walk is refused. Let through here, that walk would take the load out of the restart's
    /// hands, to be worked out wherever it ends, beside other crews' or again where it ended the world before.
    fn restart_holds(&self, a: Id) -> Option<String> {
        if let Some(left) = self.left.get(&a).filter(|_| self.left_out(&a)) {
            let next = match left.tried {
                Tried::No => "carry:set-down tries once more",
                Tried::Ended => "only another build of the world tries again",
                _ => {
                    "it is tried again beside the clock when its last holder leaves, or by another build of the world"
                }
            };
            return Some(format!(
                "it was not set down after a restart, as that took too long, and is left held: {next}"
            ));
        }
        if self.kept.get(&a).is_none_or(|k| k.0 != RESTARTED) {
            return None;
        }
        // #9719: every place it could go to was looked at and none takes it: only its crew can bring it to one that does.
        if self.no_ground.contains(&a) {
            return None;
        }
        let when = match self.held_below(a) {
            Some(_) => "after another crew's load held under it",
            None if self.owed.contains(&a) => "in its turn",
            None => "once it can rest there",
        };
        Some(format!(
            "it is to be set down by the world ({RESTARTED}) {when}, so this walk is not taken"
        ))
    }

    /// #9464: whether crew `a`'s load is held whatever its crew asks, until another build starts the world.
    pub(crate) fn held_for_good(&self, a: Id) -> bool {
        self.left.get(&a).is_some_and(|l| l.tried.for_good())
    }

    /// The engine's part of a tick at `now`: its due timers (a leave let go, an offer or a pair lapsed), then one
    /// sample of each carry between its carriers, checked against the fixed geometry of its ground as the walkers'
    /// ground `versions` have it (0.135 C7).
    pub fn tick(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        now: Micros,
    ) {
        let versions = &town.versions;
        let seen = (town.ground, versions.of(town.ground));
        if self.passages.0 != Some(seen) {
            self.passages = (Some(seen), town.passages_on_ground());
        }
        // #9440: read whole once, at the start's first tick, before anybody is here to wait for it: a carry's readings
        // from then on read only what has changed.
        if !std::mem::replace(&mut self.ground_read, true)
            && let Err(e) = Fixed::of(live, town.ground)
        {
            eprintln!("worldd: the ground's fixed geometry was not read: {e}");
        }
        self.landed.clear();
        self.ends_over();
        self.retain_departures();
        self.settle_departures(live, c);
        self.say_back(live, now);
        self.feeds_kept.retain(|_, k| now - k.at < FEED_KEPT);
        if !self.steered.is_empty() {
            let home = crate::carrier::settle(live, slots, &mut self.steered, now);
            self.out.extend(home);
        }
        let home = |t: Id| Some(live.node(live.handle(t)?)?.place()?.position);
        slots.near_on_the_way(c, &home, now);
        self.drives_tick(live, c, slots, town, now);
        // #5374: at the start's first tick, each assembly's facts where they are absent or not what they are now; E209:
        // again after a creator's edit.
        if let Some(asm) = self.asm.as_mut() {
            self.waits.extend(asm.start_waits(live, now));
            if std::mem::take(&mut self.edited) {
                self.waits.extend(asm.facts(live, now));
            }
        }
        // #11169: the courses of what an edit put down, and of what the start found with none (Eden's launch balloon on a
        // world seeded before its rides flew).
        for given in slots.courses_given() {
            self.out
                .extend(crate::carrier::begin(live, slots, given, now));
        }
        // N14: the courses of the rides whose runs were registered (a start) or registered again (a god edit).
        let changed = slots.runs_changed();
        if !changed.is_empty() {
            self.out.extend(slot_courses(live, slots, &changed, now));
        }
        // N14: a ride's trip ends when its seats next come to a stop: what its start form set goes back (a cable car's
        // `under_way`), so a ride set off once is boarded again.
        for (thing, ends) in slots.trip_ended(now) {
            self.out.extend(trip_end(live, thing, &ends, now));
        }
        let mut tree = None;
        self.count_in_the_air(live, &mut tree, now);
        self.let_down(live, c, now);
        self.activities.walk_up_again(now);
        self.start_member_moves(live, c, now, &mut tree);
        while let Some(t) = self.due.fire(now) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            // A role's move (0.134 T1): its phases end here, and at contact its reach is asked again.
            let aimed = self
                .moves
                .instance_of(&t)
                .and_then(|n| self.moves.record(n));
            if let Some((body, target)) = aimed.map(|r| (r.body, r.target)) {
                let feet = Feet::of(c, tr, &self.entries, [body, target], now);
                let _ = self.moves.fire(c, &mut self.due, &mut self.mint, &feet, &t);
                continue;
            }
            if self
                .activities
                .fire(c, &mut self.moves, &mut self.due, &t)
                .is_none()
            {
                let _ = self.activities.lapse(tr, c, &mut self.due, &t);
            }
        }
        // #11349: a dance goes on by itself after a restart, from the next beat. #11547: after a rest in a round, its next
        // movement starts, though nothing else happens now.
        let (resumed, due) = (self.activities.resumed(), self.activities.start_due(now));
        if resumed || due {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
        }
        if let Some(tr) = tree.as_mut() {
            self.begin_moves(tr, c, now);
        }
        // B10: a creator's edit that removed a thing took the activity bound to it: its members are let go at once.
        if self.activities.stranded(live) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            for a in self.activities.release_gone(tr, c, now) {
                self.carries.remove(&a);
                // A raise's crew gone (review of #5264): its raise is over, never waited on.
                self.raising.remove(&a);
                self.unhold(a);
            }
        }
        // B10: an unstarted activity past its expiry that no offer or pair waits on (a proposal, or an offer a restart
        // did not keep) ends, with its role links.
        if self.activities.expiring(now) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            self.activities.expire(tr, now);
        }
        let _ = self.activities.settle(c, &self.moves, &mut self.due);
        // A handshake, a hug or a high-five whose moves have ended ends: both arms free (0.134 T1).
        if self.activities.finishing() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            for (body, r) in
                self.activities
                    .finish(tr, c, &mut self.moves, &mut self.due, &mut self.mint, now)
            {
                eprintln!("worldd: {} did not leave its touch: {r}", show(body));
            }
            // #10932: the next movement of a list begins as the one before it has ended for all.
            if self.activities.goes_on() {
                self.begin_moves(tr, c, now);
            }
        }
        // 0.135 C3: loads found riding at a restart are set down where their carry last had them.
        // #9464: all are held at the first tick, and one is set down a tick, the first at once: each tick is saved
        // before the next begins, so a start cut short leaves less for the one after it.
        let first = !self.riding.is_empty();
        if let Some(n) = &self.note
            && !(n.build == self.build && self.riding.contains(&(n.crew, n.load)))
        {
            eprintln!(
                "worldd: the note of {} is of another build or a load no longer held, and is ignored",
                show(n.load)
            );
        }
        let note = self.note.take();
        if first {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.hold_riders(tr, c, slots, note, now);
        }
        if !self.left.is_empty() {
            self.left_over(tree.get_or_insert_with(|| live.frozen()), now);
        }
        // One set down otherwise is owed nothing more.
        let (held, kept) = (&self.carries, &self.kept);
        self.owed
            .retain(|a| held.contains_key(a) && kept.contains_key(a));
        // None at a first tick that left a load held: that is on the disk before another's work can end the process.
        let told = first && !self.left_now.is_empty();
        let turn = if told || self.kept.is_empty() || self.carries.is_empty() {
            None
        } else {
            self.kept_turn(tree.get_or_insert_with(|| live.frozen()), c, now)
        };
        // Found quick, one is owed from the next tick on: that is on the disk first.
        if !self.left.is_empty() {
            self.trials(tree.get_or_insert_with(|| live.frozen()), now);
        }
        let mut judged = turn;
        if let Some(a) = turn {
            self.kept_last = Some(a);
            if self.owed.contains(&a) {
                let tr = tree.get_or_insert_with(|| live.frozen());
                self.rider_down(tr, c, a, now);
                // Judged at this tick already.
                judged = None;
            }
        }
        // Those still waiting for their turn are told so, once.
        for a in self.owed.clone() {
            if !self.waiting_said.contains_key(&a)
                && let Some(load) = self.carries.get(&a).map(|k| k.board)
            {
                let tr = tree.get_or_insert_with(|| live.frozen());
                let world = (now, Actor::World, Cause::World);
                let rule = (OWED, RESTARTED);
                self.say_waiting(tr, (a, load), rule, (None, None), BTreeSet::new(), world);
            }
        }
        self.retain_contacts(tree.as_ref().unwrap_or(live), c);
        let mut pending_loss = BTreeSet::new();
        let mut pickups = std::mem::take(&mut self.lift_contacts);
        pickups.retain(|a, h| {
            self.carries
                .get(a)
                .or_else(|| self.carry_landings.get(a).map(|r| &r.0))
                .is_some_and(|k| {
                    let t = tree.as_ref().unwrap_or(live);
                    h.current(self, t, c, k)
                        || (h.awaiting_loss(self, t, c, k, now) && pending_loss.insert(*a))
                })
        });
        self.lift_contacts = pickups;
        // #9914: who stood in the way, and what a crew was told of its load, end with that carry, also when nothing else
        // is carried: its next load is another wait. Told stays while the landing is written, so [`Engine::say_owed`]
        // says once that it is not judged yet, whoever stood in the way before.
        let (carries, landings) = (&self.carries, &self.carry_landings);
        self.waiting_said.retain(|a, _| carries.contains_key(a));
        self.slow.retain(|a, _| carries.contains_key(a));
        self.load_said
            .retain(|a, _| carries.contains_key(a) || landings.contains_key(a));
        if !self.carries.is_empty() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            let mut gone = Vec::new();
            let mut apart = Vec::new();
            let mut offs = BTreeMap::new();
            let mut step = Vec::new();
            let mut lower = Vec::new();
            let mut again = Vec::new();
            // A carry that ended any other way (set down when asked, its crew gone) is no longer kept.
            let carries = &self.carries;
            self.kept.retain(|a, _| carries.contains_key(a));
            // Of the place it is held at: a crew that carried its load on is looked for anew.
            let kept = &self.kept;
            self.no_ground.retain(|a| kept.contains_key(a));
            let without = &self.no_ground;
            self.unworked.retain(|a| without.contains(a));
            self.between.retain(|a, _| kept.contains_key(a));
            self.elsewhere
                .retain(|a, _| carries.contains_key(a) || self.carry_landings.contains_key(a));
            self.unjudged.retain(|a, _| carries.contains_key(a));
            self.refused.retain(|a| carries.contains_key(a));
            let kept = &self.kept;
            self.kept_judged.retain(|a| kept.contains_key(a));
            self.kept_more.retain(|a, _| kept.contains_key(a));
            // #7353: an ended carry's verdicts go; one still out is kept, so its answer finds it (one out at a time, in
            // the order sent).
            self.probes.retain(|a, p| {
                if !carries.contains_key(a) && !self.carry_landings.contains_key(a) {
                    p.retain(|x| x.fit.is_some() || x.answer.is_none());
                }
                !p.is_empty()
            });
            for (activity, carry) in &self.carries {
                // Never act on a proposed grip change. Next tick even
                // a failed write faces the complete live check again.
                if pending_loss.contains(activity) {
                    continue;
                }
                // #5067: a load on its way down keeps to its track, whoever has gone.
                if carry.lowering() {
                    lower.push(*activity);
                    continue;
                }
                // #9464: of those kept, one is judged at a tick ([`Engine::kept_turn`]).
                if self.kept.contains_key(activity) && judged != Some(*activity) {
                    continue;
                }
                let carriers = self
                    .activities
                    .members(*activity)
                    .map(|m| m.iter().map(|m| m.body).collect::<Vec<_>>());
                let (f, k) = match carriers.as_deref() {
                    // A single survivor may only keep the checked
                    // emergency return. Never promote a side to an end
                    // or authorize another lift or walk.
                    Some([sole])
                        if self.waiting_at_pickup(carry)
                            && self.activities.holder(*sole) == Some(*activity)
                            && stands_on(tr, c, carry.ground, *sole).is_ok()
                            && carry.sides.iter().all(|(b, _)| b == sole) =>
                    {
                        again.push(*activity);
                        continue;
                    }
                    Some([f, k, ..]) => (*f, *k),
                    _ => {
                        gone.push(*activity);
                        continue;
                    }
                };
                // A carrier with no body (retired, or gone from the world) has left (0.135 A2's review).
                let (fb, kb) = (f, k);
                // #9122: each read in the carry's own frame, wherever it stands.
                let (Ok(f), Ok(k)) = (
                    stands_on(tr, c, carry.ground, f),
                    stands_on(tr, c, carry.ground, k),
                ) else {
                    gone.push(*activity);
                    continue;
                };
                // 0.135 C5: a side carrier with no body has left, as its ends.
                let mut sides = BTreeMap::new();
                for (b, _) in &carry.sides {
                    if let Ok(at) = stands_on(tr, c, carry.ground, *b) {
                        sides.insert(*b, at);
                    }
                }
                if sides.len() < carry.sides.len() {
                    gone.push(*activity);
                    continue;
                }
                // #7259: a carry kept from a break-off never steps; it is judged again (a carrier gone, above, is not
                // kept: nobody holds its end).
                if self.kept.contains_key(activity) {
                    again.push(*activity);
                    continue;
                }
                // 0.135 C3: one stopped (or its connection is gone) while the other walked on; C5, a side carrier
                // drifted from its place.
                let forced = self.test_apart && self.asides.contains_key(activity);
                if carry.stretched(f, k) || carry.side_apart(f, k, &sides).is_some() || forced {
                    apart.push(*activity);
                    // #5441: who is off its place, how far, and what is in its way.
                    let lead = self.led.get(activity).map(|l| l.front);
                    let span = span_now(carry, self.led.get(activity), self::apart(f, k));
                    let o = off_place((span, &carry.sides), [(fb, f), (kb, k)], &sides, lead);
                    let on = (carry.ground, level_of(carry, None));
                    let others = self.others_on(c, tr, on, *activity, now);
                    let thing = in_the_way(tr, carry.ground, *activity, o.at, o.place, &others);
                    offs.insert(*activity, (o, thing));
                } else {
                    step.push((*activity, [fb, kb], f, k));
                }
            }
            self.test_apart &= apart.is_empty();
            for (list, why, keep) in [
                (gone, "souls:partner-left", false),
                (apart, "souls:carriers-apart", true),
            ] {
                for a in list {
                    let Some(mut carry) = self.carries.remove(&a) else {
                        continue;
                    };
                    let work = self.work.clone();
                    let _on = work.on(a, carry.board);
                    // #6300: a step its crew took with it at an earlier tick of the controller is its last sample.
                    self.joint_held.remove(&a);
                    write_before_break(&mut carry, tr, now);
                    // #7259: never onto a body outside the crew: kept held while one stands there. A carrier gone from
                    // the world leaves nobody holding its end: that carry is not kept.
                    let world = (now, Actor::World, Cause::World);
                    // #7270: a carrier gone is never kept while the load can come down: on clear ground beside.
                    let kept_here = self.kept.get(&a).and_then(|k| k.1);
                    let kept = match keep {
                        true => self.kept_over(c, tr, carry, None, why, world),
                        false => self.gone_down(c, tr, carry, kept_here, why, world, true),
                    };
                    let Some(mut carry) = kept else {
                        // #7408: a led carry kept while its landing is judged stops its walk now, said as it would be.
                        if keep
                            && self.led.contains_key(&a)
                            && self.kept_judged.contains(&a)
                            && let (Some((o, t)), Some(k)) = (offs.remove(&a), self.carries.get(&a))
                        {
                            self.broke.insert(a, why);
                            let rest = k.track.last().map_or(Vec3::ZERO, |s| s.1);
                            let next =
                                apart_next(rest, " if clear", a, k.board, self.asm.is_some());
                            self.broke_said
                                .insert(a, format!("{}; {next}", off_words(&o, t)));
                            self.kept_more.insert(a, off_fields(&o, t));
                        }
                        continue;
                    };
                    let off = offs.remove(&a);
                    let more = off.map_or_else(BTreeMap::new, |(o, t)| off_fields(&o, t));
                    // A carry kept since a restart has no sample: it comes down from where it was found, and the
                    // crew's node says so (#5665).
                    let found = self.kept.get(&a).copied().filter(|k| k.1.is_some());
                    let here = found.and_then(|k| k.1);
                    let load = carry.board;
                    match self.broke_off_with(c, &mut carry, tr, now, here, why, None, more) {
                        // A crew's part set down is no longer its own (0.135 A2).
                        Ok(()) => {
                            if let Some((o, t)) = off {
                                let rest = carry.track.last().map_or(Vec3::ZERO, |s| s.1);
                                let next = apart_next(rest, "", a, carry.board, self.asm.is_some());
                                self.broke_said
                                    .insert(a, format!("{}; {next}", off_words(&o, t)));
                            }
                            if carry.lowering() {
                                self.carries.insert(a, carry);
                            }
                            if let Some((was, _)) = found {
                                self.set_down_by_world(tr, now, a, load, was);
                            }
                            if self.led.contains_key(&a) {
                                self.broke.insert(a, why);
                            }
                            if let Some(s) = self.asm.as_mut() {
                                s.ended(a);
                            }
                        }
                        Err(r) => {
                            eprintln!("worldd: a carry was not set down: {r}");
                            self.unhold(a);
                        }
                    }
                }
            }
            // #7259: each carry kept from a break-off is judged again; once the place is clear it breaks off as it would
            // have (a restart's, from where the node was found, and said on the crew's node, #5665).
            for a in again {
                let (Some(carry), Some((why, here))) =
                    (self.carries.remove(&a), self.kept.get(&a).copied())
                else {
                    continue;
                };
                let work = self.work.clone();
                let _on = work.on(a, carry.board);
                let world = (now, Actor::World, Cause::World);
                self.barred = None;
                let Some(mut carry) = self.kept_or_down(c, tr, carry, here, why, world) else {
                    if !self.probe_out(a) {
                        let barred = self.barred.take();
                        self.slow_judged(tr, c, a, barred, now);
                    }
                    continue;
                };
                let load = carry.board;
                let more = self.kept_more.remove(&a).unwrap_or_default();
                match self.broke_off_with(c, &mut carry, tr, now, here, why, None, more) {
                    Ok(()) => {
                        if carry.lowering() {
                            self.carries.insert(a, carry);
                        }
                        if here.is_some() {
                            self.set_down_by_world(tr, now, a, load, why);
                        }
                        if self.led.contains_key(&a) {
                            self.broke.insert(a, why);
                        }
                        if let Some(s) = self.asm.as_mut() {
                            s.ended(a);
                        }
                    }
                    Err(r) => {
                        eprintln!("worldd: a kept carry was not set down: {r}");
                        self.unhold(a);
                    }
                }
            }
            // 0.135 C7: every step is checked against its ground's fixed geometry, read again only when the walkers'
            // ground has changed since (`versions`, G3's) or a carry on it has begun or ended (a load taken, lifted or
            // set down, which no walker's map sees); each carry by its activity and when it began, as a crew's id
            // outlives its carry (set down, then taking another part). A step into it stops the carry, its load set
            // down where its last sample had it.
            let unread = self.read_fixed(tr, versions);
            let points = self.slot_points();
            // Read when a carry is first checked here: most are checked in the controller's tick.
            let mut places_at = None;
            let mut blocked = Vec::new();
            for (activity, ends, f, k) in step {
                // #6300: why a tick of the controller held its crew where it stood, if one did: it stops from there.
                let held = self.joint_held.remove(&activity);
                // A carry no tick of the controller asked about (none ran, or it began since) is checked here, as
                // ever: its bodies took no step with it. One it asked about is never checked again after they moved.
                let fresh = !self.joint_asked.contains(&activity);
                let Some(carry) = self.carries.get_mut(&activity) else {
                    continue;
                };
                // The lift's track it was on before this tick's steps, taken already or not: its end is said once.
                let lifting = match carry.staged {
                    Some(s) => s.lift,
                    None => carry.hoist.filter(|_| carry.lifting()),
                };
                // The sample of the steps its crew took with it is written first, whatever stopped it after.
                let wrote = carry.write_staged(tr, now);
                let (stop, done) = if let Some(e) = unread.get(&carry.ground) {
                    let said = format!("its ground's geometry could not be read ({e})");
                    (Some(Held { said, way: None }), wrote)
                } else if !fresh {
                    (held, wrote)
                } else {
                    // #5533: where its carriers had it, and where this step would take it; #6152: the held outline's
                    // ends there, about the node its carriers hold off their middle.
                    let from = carry.ends().ok().flatten();
                    let to = ([f.x, f.z], [k.x, k.z]);
                    let to = carry.held_ends(to).unwrap_or(to);
                    let places_at = &*places_at
                        .get_or_insert_with(|| carry_room::places_at(tr, c, Some(&*points), now));
                    let done = match self.fixed.get(&carry.ground) {
                        Some((_, _, g, _)) => {
                            // A new lift, or a tick without controller motion, can still move material.
                            let next = carry
                                .node_at(f, k)
                                .and_then(|node| carry.step_samples(now, node));
                            let met = next.map_or(Ok(()), |s| {
                                carry_room::met(
                                    tr,
                                    c,
                                    &|id| Some([*c.body(id)?; 2]),
                                    carry,
                                    ends,
                                    Some(&s),
                                    (&self.loads, &self.grips),
                                    places_at,
                                )
                            });
                            match met {
                                Ok(()) => carry.step(tr, now, f, k, g),
                                Err(by) => {
                                    lift_held(&mut self.lift_holds, activity, by, now);
                                    carry.hold_lift(now);
                                    Ok(())
                                }
                            }
                        }
                        None => Err(refusal("carry-geometry", show(carry.ground))),
                    };
                    match done {
                        Err(r) if r.name == "carry-load-blocked" || r.name == "carry-geometry" => {
                            let way = from.map(|from| (from, to, f.y));
                            (
                                Some(Held {
                                    said: r.detail,
                                    way,
                                }),
                                Ok(()),
                            )
                        }
                        done => (None, done),
                    }
                };
                // Every entry leaves in the order it was written: the carries' samples with the words between them.
                let (board, ended) = (carry.board, lifting.is_some() && !carry.lifting());
                self.activities
                    .stream
                    .extend(carry.log.parts.drain(..).flatten());
                // A lift waiting on body clearance stays on the same track. Say why once,
                // with the interval from the lift's start to this first blocked write.
                if let Some(start) = carry.lift_wait() {
                    self.activities.next = tr.next();
                    // #9219: naming the body, as the world shows it.
                    let by = self.lift_holds.get(&activity).and_then(|h| h.2);
                    let by = by.map(|id| shown_as(tr, Some(&self.closed), id));
                    if let Err(r) = self.activities.carry_track_naming(
                        tr,
                        activity,
                        board,
                        "souls:lift-waiting",
                        (start, now),
                        (Some("souls:body-in-way"), by),
                        (now, Actor::World, Cause::World),
                    ) {
                        eprintln!("worldd: a lift's wait was not said: {r}");
                    }
                }
                if let (Some(h), true) = (lifting, ended) {
                    // #5067: the lift's track ended, the load in its carriers' hands.
                    self.activities.next = tr.next();
                    let w = (now, Actor::World, Cause::World);
                    if let Err(r) = self.activities.carry_track(
                        tr,
                        activity,
                        board,
                        "souls:lifted",
                        (h.t0, now),
                        None,
                        w,
                    ) {
                        eprintln!("worldd: a lift's end was not said: {r}");
                    }
                    // #5067: a take's holds are carried now, the part in its carriers' hands.
                    if self.take_lifting.remove(&activity)
                        && let Err(r) =
                            regrip(&mut self.activities, tr, activity, grips::CARRY, None, w)
                    {
                        eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                    }
                    self.unhold(activity);
                }
                if let Err(r) = done {
                    eprintln!("worldd: a carry's sample was not written: {r}");
                }
                if let Some(Held { said, way }) = stop {
                    eprintln!("worldd: the carry {} stopped: {said}", show(activity));
                    blocked.push((activity, said, way));
                }
            }
            for (a, said, way) in blocked {
                let Some(carry) = self.carries.remove(&a) else {
                    continue;
                };
                // #7259: never onto a body outside the crew: kept held while one stands there.
                let world = (now, Actor::World, Cause::World);
                let why = "souls:carry-blocked";
                // #5533: what the load meets, and a way a metre or two aside that is clear, for its leader.
                let lead = self
                    .led
                    .get(&a)
                    .and_then(|l| stands_on(tr, c, carry.ground, l.front).ok())
                    .map(|at| (at, crew_at(&self.activities, tr, c, carry.ground, a)));
                let g = self.fixed.get(&carry.ground).map(|(_, _, g, s)| (g, s));
                // #5571: the leader's walk's goal, so the points named leave the way on to it clear.
                let goal = match (self.led.get(&a), way) {
                    (Some(led), Some((from, _, _))) => self
                        .activities
                        .members(a)
                        .and_then(|m| m.first())
                        .and_then(|m| goal_ends(&carry, led, m.body, from))
                        .and_then(|g| held_goal(&carry, g)),
                    _ => None,
                };
                let (thing, aside) = match (way, g) {
                    (Some(w), Some((g, s))) => {
                        blocked_by(tr, (g, s), &carry, w, lead.as_ref(), goal)
                    }
                    _ => (None, Vec::new()),
                };
                let Some(mut carry) = self.kept_over(c, tr, carry, None, why, world) else {
                    // #7408: a led carry kept while its landing is judged stops its walk now, said as it would be.
                    if self.led.contains_key(&a)
                        && self.kept_judged.contains(&a)
                        && let Some(k) = self.carries.get(&a)
                    {
                        self.broke.insert(a, why);
                        let rest = k.track.last().map_or(Vec3::ZERO, |s| s.1);
                        // The refusal's detail is at its length already: its words are the break-off's own; a refused
                        // landing is said on the crew (`souls:set-down-waiting`, `edit.would-cut-off`).
                        let words =
                            blocked_words(k, thing, &said, rest, &aside, self.asm.is_some());
                        self.broke_said.insert(a, words);
                        let more = thing
                            .map_or_else(BTreeMap::new, |t| BTreeMap::from([(6, t.to_value())]));
                        self.kept_more.insert(a, more);
                    }
                    continue;
                };
                let more =
                    thing.map_or_else(BTreeMap::new, |t| BTreeMap::from([(6, t.to_value())]));
                match self.broke_off_with(
                    c,
                    &mut carry,
                    tr,
                    now,
                    None,
                    "souls:carry-blocked",
                    None,
                    more,
                ) {
                    // A crew's part set down is no longer its own (0.135 A2).
                    Ok(()) => {
                        let rest = carry.track.last().map_or(Vec3::ZERO, |s| s.1);
                        self.broke_said.insert(
                            a,
                            blocked_words(&carry, thing, &said, rest, &aside, self.asm.is_some()),
                        );
                        if carry.lowering() {
                            self.carries.insert(a, carry);
                        }
                        if self.led.contains_key(&a) {
                            self.broke.insert(a, "souls:carry-blocked");
                        }
                        if let Some(s) = self.asm.as_mut() {
                            s.ended(a);
                        }
                    }
                    Err(r) => {
                        eprintln!("worldd: a carry was not set down: {r}");
                        self.unhold(a);
                    }
                }
            }
            self.lifts_given_up(c, tr, now);
            // #5067: each load on its way down, one sample a tick; at its track's end it rests, out of the crew's slot,
            // and the carry is over.
            let mut changed = false;
            for a in lower {
                if changed {
                    // A preceding unmapped release changed the tree in
                    // this very tick, without a new walking map.
                    self.read_fixed(tr, versions);
                    changed = false;
                }
                // #9351: a lowering owns its live slot until its final
                // transfer. A support can change after the order began.
                let Some(carry) = self.carries.get(&a) else {
                    continue;
                };
                let change = self
                    .fixed
                    .get(&carry.ground)
                    .ok_or_else(|| refusal("carry-geometry", "ground unavailable"))
                    .and_then(|(_, _, fixed, _)| {
                        carry.check_box_current(tr)?;
                        carry.descent_at(fixed, now)
                    });
                // A deeper descent may reach a body below the originally
                // reserved path. Existing holders remain subject to the
                // same independent map and body checks at the transfer.
                // #9563: how far down it met somebody, and whom.
                let (mut met, mut in_way) = (None, Vec::new());
                let change = change.and_then(|shift| {
                    self.return_room(tr, Some(c), carry, now)?;
                    self.release_descent_clear(tr, carry, Some(c), now, shift)
                        .inspect_err(|_| met = Some(shift))?;
                    if shift < 0 {
                        let h = carry.hoist.unwrap();
                        let (outline, band) =
                            sim::activity::carry::outline_at(&carry.load, h.to, 0)?;
                        let blocked = crate::setdown::landing_blockers(
                            tr,
                            (&self.entries, now),
                            c,
                            carry.ground,
                            &outline,
                            [band[0] + shift, band[1]],
                        )?;
                        if !blocked.is_empty() {
                            in_way = blocked;
                            return Err(refusal(replica::edit::BURIES, "the way down is occupied"));
                        }
                    }
                    if shift == 0 && carry.hoist.is_some_and(|h| now >= h.t1) {
                        self.direct_landing_clear(tr, carry, now, false)?;
                    }
                    Ok(shift)
                });
                let change = change
                    .and_then(|shift| {
                        let (_, _, fixed, seated) =
                            self.fixed.get(&carry.ground).expect("checked descent");
                        self.slide_holds(tr, carry, (fixed, seated), shift, Some((c, slots)))
                            .map(|active| (shift, active))
                    })
                    .and_then(|(shift, active)| {
                        if let Some(mut holds) = active {
                            holds.since = now;
                            self.activities.next = tr.next();
                            self.activities.carry_grips(
                                tr,
                                a,
                                &holds,
                                (now, Actor::World, Cause::World),
                            )?;
                        }
                        Ok(shift)
                    });
                let carry = self.carries.get_mut(&a).expect("current lowering");
                let reason = change.as_ref().err().map(|r| r.name);
                let renew = carry.descent_waiting() || change.as_ref().is_ok_and(|d| *d != 0);
                if !carry.adjust_descent(now, change) {
                    // #9914: told as a kept load is, by the one rule, however often it stops and goes on again.
                    let stops = carry.lift_wait().is_some();
                    // #9665: one that is due to look for another place does at once, not at its next look at who stops it.
                    let elsewhere = self.elsewhere_due(tr, a, now);
                    if !self.looks_who_stops(a, stops, now) && !elsewhere {
                        continue;
                    }
                    let carry = &self.carries[&a];
                    if let Some(shift) = met {
                        in_way = self.in_way_of_release(tr, carry, c, now, shift);
                    }
                    let who: Vec<_> = in_way.iter().map(|b| self.as_told(tr, a, *b)).collect();
                    let (board, name) = (carry.board, reason.unwrap_or("carry-geometry"));
                    if self.load_wait_due(a, name, &who, now) {
                        self.activities.next = tr.next();
                        if let Err(e) = self.activities.set_down_waiting_for(
                            tr,
                            a,
                            board,
                            (name, "souls:rest-blocked"),
                            (None, None),
                            &who,
                            (now, Actor::World, Cause::World),
                        ) {
                            eprintln!("worldd: could not say why lowering waits: {e}");
                        }
                    }
                    if elsewhere {
                        if let Some(shift) = met.filter(|_| in_way.is_empty()) {
                            in_way = self.in_way_of_release(tr, &self.carries[&a], c, now, shift);
                        }
                        self.look_elsewhere(c, tr, a, now, in_way.into_iter().collect());
                    }
                    continue;
                }
                let hoist = carry.hoist;
                self.load_goes_on(a);
                let carry = &self.carries[&a];
                if renew && let Some(h) = hoist {
                    // Same order, freshly timed leg. This clears the
                    // previous wait just as the original lowering did.
                    self.activities.next = tr.next();
                    let why = match h.phase {
                        sim::activity::carry::Phase::Release(why) => Some(why),
                        _ => None,
                    };
                    if let Err(e) = self.activities.carry_track(
                        tr,
                        a,
                        carry.board,
                        "souls:set-down",
                        (now, h.t1),
                        why,
                        (now, Actor::World, Cause::World),
                    ) {
                        eprintln!("worldd: the resumed lowering was not said: {e}");
                    }
                }
                // #7128: at its track's end the load's landing is written with the walkers' maps, judged against
                // the bodies as they stand then; until it is, the carry holds the load at its last sample.
                // It is prepared on the tick before the track's end, so it is written as the track ends.
                // One that could not be prepared, or was refused for a reason other than bodies in its way, is set
                // down on the clock as before (its recovery below), never left hanging.
                // A refused return cannot fall back to an unmapped write.
                let mapped = carry
                    .hoist
                    .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
                    || !self.landings_unmapped.contains(&a);
                // #9665: a landing refused for somebody who is still there looks for another place too.
                let waits = self.landing_waits.get(&a);
                let waits: BTreeSet<Id> = waits.into_iter().flatten().map(|u| u.soul).collect();
                if !waits.is_empty()
                    && self.elsewhere_due(tr, a, now)
                    && (self.physical_descent_clear(tr, &self.carries[&a], c, now, 0)).is_err()
                    && self.look_elsewhere(c, tr, a, now, waits)
                {
                    continue;
                }
                let end = self
                    .carries
                    .get(&a)
                    .and_then(|c| c.hoist)
                    .map(|h| h.t1)
                    .filter(|_| mapped);
                if end.is_some_and(|t1| now >= t1) {
                    let carry = self.carries.remove(&a).expect("carry checked above");
                    if let Err(error) = self.prepare_landing(tr, a, carry, now) {
                        eprintln!("worldd: a landing was not prepared: {error}");
                        self.landings_unmapped.insert(a);
                    }
                    continue;
                }
                let last = end.is_some_and(|t1| now + sim::activity::carry::HOIST_TICK >= t1);
                let Some(carry) = self.carries.get_mut(&a) else {
                    continue;
                };
                let h = carry.hoist;
                let mint = &mut self.mint;
                let landed = carry.lower(tr, now, || {
                    mint.mint()
                        .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
                });
                let by = h.and_then(|h| h.by);
                let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
                let board = carry.board;
                for mut e in effects {
                    if let Some((intent, soul)) = by {
                        e.envelope.cause = Cause::Intent(intent);
                        e.envelope.actor = Actor::Soul(soul);
                    }
                    self.activities.stream.push(e);
                }
                match landed {
                    Ok(false) if last => {
                        let carry = self.carries.remove(&a).expect("a carry lowering");
                        if let Err(error) = self.prepare_landing(tr, a, carry, now) {
                            eprintln!("worldd: a landing was not prepared: {error}");
                            self.landings_unmapped.insert(a);
                        }
                    }
                    Ok(false) => {}
                    Ok(true) => {
                        self.probes.remove(&a);
                        self.landings_unmapped.remove(&a);
                        self.fixed.remove(&carry.ground);
                        changed = true;
                        self.carries.remove(&a);
                        self.landed.insert(a);
                        self.unhold(a);
                        let Some(h) = h else { continue };
                        self.activities.next = tr.next();
                        let w = match by {
                            Some((intent, soul)) => (now, Actor::Soul(soul), Cause::Intent(intent)),
                            None => (now, Actor::World, Cause::World),
                        };
                        if let Err(r) = self.activities.carry_track(
                            tr,
                            a,
                            board,
                            "souls:released",
                            (h.t0, now),
                            None,
                            w,
                        ) {
                            eprintln!("worldd: a set-down's end was not said: {r}");
                        }
                        let_go(&mut self.activities, tr, a, w);
                    }
                    Err(r) => {
                        // Never stuck: a set-down whose floor is gone (a creator's edit) rests on the carry's own
                        // ground next tick; one that still cannot be written is ended, its load where it is.
                        eprintln!("worldd: a carry's set-down was not written: {r}");
                        let ground = self.carries.get(&a).map(|c| c.ground);
                        match self.carries.get_mut(&a).and_then(|c| c.hoist.as_mut()) {
                            Some(h) if Some(h.rest.0) != ground => {
                                h.rest.0 = ground.unwrap_or(h.rest.0);
                            }
                            _ => {
                                self.probes.remove(&a);
                                self.landings_unmapped.remove(&a);
                                self.carries.remove(&a);
                                self.unhold(a);
                                let_go(
                                    &mut self.activities,
                                    tr,
                                    a,
                                    (now, Actor::World, Cause::World),
                                );
                            }
                        }
                    }
                }
            }
            // #9123: handed over last, after this tick's steps are written: a crew that walks on has a step staged at
            // every tick's start, and a handover takes a carry with none unwritten. Then the new floors' fixed
            // geometry, before the next step is judged on them (one that does not read is read again by the next tick).
            if self.hand_over(tr, c, now) {
                self.read_fixed(tr, versions);
            }
        }
        // #5067 item 3: a carrier held to its reach who moves out of it stops its crew's set-in by name: the put is refused
        // and the part goes back, as a refused seating's does, to where the set-in started; there its carry goes on, or
        // breaks off when its carriers have gone (`Engine::came_back`). The way back only returns the part toward where
        // every carrier who stood could reach it.
        // #5067 item 3: each crew's node on its set-in track or its way back, one sample a tick.
        if let Some(s) = self.asm.as_mut()
            && s.setting_in()
        {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // A world tick can contain zero controller steps or end between them.
            let mut places_at = None;
            for key in s.fitting().map(|(key, _)| key).collect::<Vec<_>>() {
                if let Some((load, ..)) = self.set_held.get(&key)
                    && let Some(step) = s.fit_step(key, now)
                {
                    let places_at = places_at.get_or_insert_with(|| {
                        let points = Arc::clone(&self.seat_entries);
                        let points = move |t: &Tree, thing, slot| {
                            let entries =
                                Arc::clone(&points.read().unwrap_or_else(|e| e.into_inner()));
                            crate::edit_places::point_of(t, &entries, thing, slot)
                        };
                        carry_room::places_at(tr, c, Some(&points), now)
                    });
                    fit_room::Fit::new(tr, c, key, load, places_at, &self.closed).advance(
                        &|id| Some([*c.body(id)?; 2]),
                        step,
                        now,
                        true,
                    );
                }
            }
            for (key, why, ground, paths) in s.blocked_fits() {
                fit_room::stop_paths(c, town, ground, paths);
                s.refuse_set_in(key, why);
            }
            let samples = s.step(tr, now);
            self.send(samples);
        }
        if self.asm.as_ref().is_some_and(|s| s.setting_in()) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // FOR-FABLE 6: a fed part's walkers set off as its slide starts.
            for (ground, walks) in self.asm.as_mut().map(|s| s.slides(now)).unwrap_or_default() {
                for w in walks {
                    if let Err(r) =
                        walk_track(c, ground, &w).and_then(|track| c.carry(w.body, track))
                    {
                        eprintln!("worldd: {} did not walk beside its part: {r}", show(w.body));
                    }
                }
            }
            // E102 (found on #5386): one who let go steps off the part's line before a walker comes near; on a way
            // back, onto it again.
            // Review of the step (#5386, 5): judged again from where the body is, on its ground as it is now. A step
            // off that is no longer clear stops the set-in by name before the walker comes near; a step back that is
            // not clear is left, the part coming back without that carrier's hold (`came_back`).
            for (activity, ground, w, back) in
                self.asm.as_mut().map(|s| s.asides(now)).unwrap_or_default()
            {
                if back
                    && self
                        .asm
                        .as_mut()
                        .is_some_and(|s| start_wide_return(s, c, town, activity, ground, w, now))
                {
                    continue;
                }
                let at = c
                    .body(w.body)
                    .filter(|m| m.pose.frame.slot.is_none() && sim::index::place_of(m).0 == ground)
                    .and_then(feet);
                if !at.is_some_and(|at| way_is_ground(c, town, ground, w.body, at, w.to)) {
                    // #8717: judged against the walkers' ground alone, never a body; nothing is stated of a carrier
                    // who is no longer on it.
                    let tested = at.map(|at| {
                        let room = class_radius(c, w.body) + sim::ground::CUT_ROOM;
                        let meets = |fx: &sim::activity::carry::Fixed| {
                            !crate::assembly::walk_clear(fx, at, w.to, room)
                        };
                        let met = crate::assembly::met_at_rest(tr, ground, &meets);
                        sim::activity::Tested::AtRest {
                            thing: met.map(|m| m.0),
                            loose: met.is_some_and(|m| m.1),
                        }
                    });
                    let why = crate::assembly::way_blocked(
                        tested,
                        format!(
                            "{} could not step {} mm off its part's line: no ground there now",
                            show(w.body),
                            apart(w.from, w.to) / 1000
                        ),
                    );
                    eprintln!("worldd: {}", why.refusal.detail);
                    if !back && let Some(s) = self.asm.as_mut() {
                        s.refuse_set_in(activity, why);
                    }
                    continue;
                }
                if let Err(r) = walk_track(c, ground, &w).and_then(|track| {
                    if back {
                        fit_return::walk(self.asm.as_mut(), c, activity, w.body, track)
                    } else {
                        c.carry_on(w.body, track)
                    }
                }) {
                    eprintln!(
                        "worldd: {} did not step off its part's line: {r}",
                        show(w.body)
                    );
                }
            }
            if let Some(asm) = self.asm.as_mut() {
                guard_wide_passes(asm, c, tr, town, false, now);
            }
            let tracks: Vec<_> = self
                .asm
                .as_ref()
                .map(|s| {
                    s.tracks(now)
                        .into_iter()
                        .map(|t| {
                            (
                                t.activity,
                                t.node,
                                t.holding.to_vec(),
                                (t.let_go, t.taken),
                                t.until,
                                t.back,
                                t.by,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut hanging = Vec::new();
            for (activity, node, holding, (let_go, taken), until, back, by) in tracks {
                // FOR-FABLE 6: a fed part's holds are said without a carrier who has let go, and with it again when
                // the part is back within its reach.
                // Review of #5386: one who let go is said again only where it reaches its hold from where it stands
                // now, and one who has left the crew meanwhile never.
                let mut awaited = None;
                // #9131: each member apart who has taken its grip where the part is now: a member still, its hands
                // free for the grip as it takes it (on the part from then on), within reach of it where it stands now.
                // #9142: on a way back one who has it goes on holding it until the crew does, whatever the way's clock
                // says.
                let has = holds_on(tr, activity).filter(|_| back);
                let has = |body: Id| has.as_ref().is_some_and(|h| h.of(body).is_some());
                let mut takers: Vec<(crate::held_way::Grip, grips::Hold)> = self
                    .fed_takes
                    .get(&activity)
                    .into_iter()
                    .flatten()
                    .filter(|(_, h)| taken.contains(&h.body) || has(h.body))
                    .filter(|(_, h)| {
                        let all = self.activities.everyone(activity).unwrap_or_default();
                        let load = holds_on(tr, activity).map_or(activity, |s| s.load);
                        let hand = std::iter::once((h.body, h.needs()));
                        all.iter().any(|m| m.body == h.body)
                            && hands_free(c, tr, &self.rules, load, hand).is_ok()
                    })
                    .filter(|(g, h)| {
                        self.apart_reach(tr, c, slots, activity, h.body, g)
                            .is_some_and(|k| crate::assembly::out_of_reach(&[k], node).is_ok())
                    })
                    .cloned()
                    .collect();
                if let Some(mut said) = holds_on(tr, activity) {
                    let mut changed = false;
                    if let Some(full) = self.fed_holds.get(&activity) {
                        let members: Vec<Id> = self
                            .activities
                            .members(activity)
                            .map(|m| m.iter().map(|m| m.body).collect())
                            .unwrap_or_default();
                        let near = self.reaches_of(tr, c, slots, activity, full);
                        let reaches = |body: Id| {
                            near.iter().any(|k| {
                                k.body == body && crate::assembly::out_of_reach(&[*k], node).is_ok()
                            })
                        };
                        let mut holds = fed_said(full, &said, &let_go, &members, &reaches);
                        if holds.len() >= full.holds.len() {
                            takers.retain(|(_, h)| taken.contains(&h.body));
                        }
                        holds.extend(takers.iter().map(|(_, h)| h.clone()));
                        // #9169: fed out, one whose hold is due again and who is not within reach of it.
                        if back && self.fed_outs.contains(&activity) {
                            awaited = full.holds.iter().map(|h| h.body).find(|b| {
                                !let_go.contains(b) && !holds.iter().any(|x| x.body == *b)
                            });
                        }
                        // #9142: held by too few on its way back, it goes back no further (below).
                        if back
                            && now < until
                            && self.asm.as_ref().is_some_and(|s| s.handed_back(activity))
                            && !self.held_by_enough(
                                tr,
                                activity,
                                holds.len(),
                                full.holds.len(),
                                node,
                            )
                        {
                            hanging.push(activity);
                        }
                        let bodies =
                            |h: &[grips::Hold]| h.iter().map(|x| x.body).collect::<Vec<_>>();
                        if bodies(&holds) != bodies(&said.holds) {
                            said.holds = holds;
                            said.since = now;
                            changed = true;
                        }
                    }
                    // A pause extends straight and fed returns alike. A later deadline
                    // preserves the contact start and the hands still holding the part.
                    if back && said.phase == grips::RETURN && said.until != Some(until) {
                        said.until = Some(until);
                        changed = true;
                    }
                    if changed {
                        self.activities.next = tr.next();
                        let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
                        if let Err(r) = self.activities.carry_grips(tr, activity, &said, word) {
                            eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                        }
                    }
                }
                if back {
                    // #9169: the part waits where it is, borne and held by the rest, until that one has its hold.
                    if let (Some(body), Some(s)) = (awaited, self.asm.as_mut()) {
                        s.hold_return(
                            activity,
                            refusal(
                                "part.grip-out-of-reach",
                                format!("{} is not within reach of its hold", show(body)),
                            ),
                        );
                    }
                    continue;
                }
                let mut carriers = self.reaches(tr, c, slots, activity);
                carriers.retain(|c| holding.contains(&c.body) && !let_go.contains(&c.body));
                // #9131: and each member apart who has taken its grip: its reach is checked from where it stands now,
                // in the crew's ground's frame, as a carrier's is.
                carriers.extend(
                    takers
                        .iter()
                        .filter_map(|(g, h)| self.apart_reach(tr, c, slots, activity, h.body, g)),
                );
                // #9131, #9274: one apart who holds by the way's judgment, now or later on it, and does not (it is no
                // member now, its hands are full as it holds, or it stepped out of reach): the way is judged again
                // without it, from here to its end. Where the rest hold the part it goes on; else it goes back. #9142:
                // so it is of one whose leave waits: the part goes back with it still holding.
                let mut gone = None;
                let everyone = self.activities.everyone(activity).unwrap_or_default();
                let leaving = self.leaving_the_way(tr, activity);
                let crew = self.way_crew(activity);
                let due = self.asm.as_ref().map(|s| s.due_to_hold(activity, now));
                for body in due.unwrap_or_default() {
                    let holds = !taken.contains(&body)
                        || carriers.iter().any(|c| {
                            c.body == body && crate::assembly::out_of_reach(&[*c], node).is_ok()
                        });
                    if holds && everyone.iter().any(|m| m.body == body) && !leaving.contains(&body)
                    {
                        continue;
                    }
                    let bears = self.way_bears(tr, activity);
                    let Some(asm) = self.asm.as_mut() else {
                        continue;
                    };
                    match asm.goes_on_without(activity, body, &crew, now, &bears) {
                        Ok(()) => carriers.retain(|c| c.body != body),
                        Err(why) => {
                            gone.get_or_insert(why);
                        }
                    }
                }
                let reach = crate::assembly::out_of_reach(&carriers, node).err();
                if let Some(why) = reach.or(gone)
                    && let Some(s) = self.asm.as_mut()
                {
                    s.refuse_set_in(activity, why);
                }
            }
            for activity in hanging {
                self.way_let_down(tr, c, activity, now);
            }
        }
        if let Some(s) = self.asm.as_mut()
            && s.setting_in()
        {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // #7566: each body judged by its own size class, as the put and the walkers' map judge it.
            s.due(tr, &self.activities, &mut self.mint, now, &|b| {
                body_room(c, b)
            });
        }
        if let Some(tr) = tree.as_mut() {
            self.stop_refused(tr, now);
            self.came_back(tr, c, now);
            self.blocked_returns(tr, c, slots, town, now);
            self.fetches_end(tr, c, now);
        }
        self.expire_return_probes();
        if !self.fed_holds.is_empty() {
            let asm = self.asm.as_ref();
            self.fed_holds
                .retain(|a, _| asm.is_some_and(|s| s.busy(*a)));
            self.fed_takes
                .retain(|a, _| asm.is_some_and(|s| s.busy(*a)));
            self.fed_outs.retain(|a| asm.is_some_and(|s| s.busy(*a)));
        }
        // A part lowered after its slide is raised again before it slides back, its walkers standing by it until then.
        if let Some(asm) = self.asm.as_mut() {
            for (activity, ground, walks) in asm.slides_back(now) {
                let span = asm.slide_back(activity, now).unwrap_or(0);
                self.walk_back
                    .extend(walks.iter().map(|w| (activity, ground, w.back(span))));
            }
        }
        // #5067: those who walked beside a part whose seating was refused walk back beside it, from where each is, while
        // the part is on its way back.
        for (activity, ground, w) in std::mem::take(&mut self.walk_back) {
            if !self.asm.as_ref().is_some_and(|s| s.busy(activity)) {
                continue;
            }
            // From where its body is now, and only over ground it stands on (review of #5206): it may have stepped off
            // its line since its walk ended, or the ground may have been rebuilt since the put. One not standing on the
            // crew's ground, or with no such way back, stays where it stands; its carry breaks off as its part comes
            // back without it (`came_back`).
            let here = c
                .body(w.body)
                .filter(|m| m.pose.frame.slot.is_none() && sim::index::place_of(m).0 == ground)
                .and_then(feet);
            // Measure the walk back from the feet now. A feed keeps its remaining slide
            // time (#5386). A straight fit stopped partway keeps its return time (#9398).
            let mut w = w;
            if let (Some(span), Some(at)) = (
                self.asm.as_ref().and_then(|s| {
                    s.slide_back(activity, now)
                        .or_else(|| s.straight_back(activity, now))
                }),
                here,
            ) {
                w.speed = crate::assembly::pace(at, w.to, span);
            }
            if self
                .asm
                .as_mut()
                .is_some_and(|s| start_wide_return(s, c, town, activity, ground, w, now))
            {
                continue;
            }
            if !here.is_some_and(|at| way_is_ground(c, town, ground, w.body, at, w.to)) {
                eprintln!(
                    "worldd: {} stays where it stands: no ground straight back beside its part",
                    show(w.body)
                );
                continue;
            }
            if let Err(r) = walk_track(c, ground, &w)
                .and_then(|track| fit_return::walk(self.asm.as_mut(), c, activity, w.body, track))
            {
                eprintln!(
                    "worldd: {} did not walk back beside its part: {r}",
                    show(w.body)
                );
            }
        }
        if let Some(asm) = self.asm.as_mut() {
            guard_wide_passes(asm, c, live, town, true, now);
        }
        // #5067, E209: the holders of a part just held standing walk to their stances beside its ends and
        // face it once there.
        if !self.stances.is_empty()
            || !self.stance_face.is_empty()
            || !self.carries.is_empty()
            || !self.approaching.is_empty()
            || !self.holders_due(live, now).is_empty()
        {
            self.stance_walks(live, c, town, now);
        }
        self.holders_give_way(live, c, town, now);
        // #5067: each part on its way up or down turns as far as its lifter has walked.
        if !self.raising.is_empty() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.raise_tick(tr, c, town, now);
        }
        // #7757: a raise's crew's hands go on to where a standing part is held, sampled until they are there.
        if !self.finishing_holds.is_empty() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.finish_holds(tr, c, slots, now);
        }
        // #5067: while it holds a load, each carrier faces its hold: through the lift, the walk, every stop, the set-in
        // and the way back. Where the crew's node is: its last sample, or where its seating's track has it now.
        let mut nodes: Vec<(Id, (Vec3, replica::pose::Quat))> = self
            .carries
            .iter()
            .filter(|(_, carry)| !carry.lowering())
            .filter_map(|(a, carry)| carry.track.last().map(|(_, p, q)| (*a, (*p, *q))))
            .collect();
        if let Some(asm) = self.asm.as_ref() {
            nodes.extend(asm.tracks(now).into_iter().map(|t| (t.activity, t.node)));
        }
        for (activity, node) in nodes {
            let carriers = self.reaches(live, c, slots, activity);
            face_holds(c, &carriers, node);
        }
        // #5373: a crew's goal is set to `[]` once a part is seated in its slot, or once the load the crew held is
        // set down (it leaves the crew's slot): T3.3.
        let (over, took) = self.goals_over(live);
        for a in over {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // #5412: the crew's load field goes with its goal.
            let mut sets = vec![(sim::activity::carry::F_GOAL, Value::Array(Vec::new()))];
            if named_load(live, a).is_some() {
                sets.push((sim::activity::carry::F_LOAD, Value::Array(Vec::new())));
            }
            if let Err(r) = self.set_goal(tr, now, a, sets) {
                eprintln!("worldd: the goal of {} was not cleared: {r}", show(a));
            }
        }
        // #5412: a crew's load field is cleared once the crew holds anything (its lift or its take): from then its load
        // is the part it holds. #8910: and its node says it has held since its goal was named.
        for a in took {
            let tr = tree.get_or_insert_with(|| live.frozen());
            let mut sets = vec![(
                sim::activity::carry::F_HELD,
                Value::Array(vec![Value::Uint(1)]),
            )];
            if named_load(live, a).is_some() {
                sets.push((sim::activity::carry::F_LOAD, Value::Array(Vec::new())));
            }
            if let Err(r) = self.set_goal(tr, now, a, sets) {
                eprintln!("worldd: the first hold of {} was not written: {r}", show(a));
            }
        }
        // #5665: a crew the world set its load down for says so until it holds anything again (a lift or a take), or
        // its node is gone.
        // Read on this tick's own tree, where a set-down said in this tick already is.
        let said = tree.as_ref().unwrap_or(live);
        self.set_down.retain(|a| set_down_of(said, *a).is_some());
        let again: Vec<Id> = self
            .set_down
            .iter()
            .copied()
            .filter(|a| {
                self.carries.get(a).is_some_and(|c| !c.lowering())
                    || self.taking.contains_key(a)
                    || self.asm.as_ref().is_some_and(|s| s.busy(*a))
            })
            .collect();
        for a in again {
            let tr = tree.get_or_insert_with(|| live.frozen());
            let sets = vec![(sim::activity::carry::F_SET_DOWN, Value::Array(Vec::new()))];
            match self.set_goal(tr, now, a, sets) {
                Ok(()) => {
                    self.set_down.remove(&a);
                }
                Err(r) => eprintln!("worldd: the set-down of {} was not cleared: {r}", show(a)),
            }
        }
        self.ready_tick(live, &mut tree, c, slots, now);
        self.collect(None);
    }

    /// The crews whose goal is over on `live` (#5373): its slot holds a part, or the load the crew held since its goal
    /// was named is no longer in its hands. Each is forgotten here; a crew whose node or goal is gone is too. And
    /// (#5412) the crews that hold a load for the first time since their goal was named.
    fn goals_over(&mut self, live: &Tree) -> (Vec<Id>, Vec<Id>) {
        let (mut over, mut took) = (Vec::new(), Vec::new());
        self.goals.retain(|a, held| {
            let Some((bay, slot)) = goal_of(live, *a) else {
                return false;
            };
            let holds = crate::assembly::in_slot(live, *a, sim::activity::carry::SLOT).is_some();
            let first = holds && !*held;
            *held |= holds;
            let done = crate::assembly::in_slot(live, bay, slot).is_some() || (*held && !holds);
            if done {
                over.push(*a);
            } else if first {
                took.push(*a);
            }
            !done
        });
        (over, took)
    }

    /// The seatings refused at their track's end or at their commit (0.135 A2): each crew's node handed back from its
    /// track to its mover where the track ended, and its carry started again from there, the part still in its slot.
    fn stop_refused(&mut self, tree: &mut Tree, now: Micros) {
        let Some(asm) = self.asm.as_mut() else { return };
        let mut written = std::mem::take(&mut asm.moved);
        for (activity, s) in std::mem::take(&mut asm.stopped) {
            let by = s.by;
            let (walks, walked_on) = (s.walks.clone(), s.ground);
            match asm.stop(tree, now, activity, s) {
                Ok(effects) => {
                    written.push((by, effects));
                    // #5067: its holds on the way back, until it gets there.
                    let until = asm
                        .tracks(now)
                        .into_iter()
                        .find(|t| t.activity == activity)
                        .map(|t| t.until);
                    // Those who walked beside the part walk back beside it.
                    self.walk_back.retain(|(a, _, _)| *a != activity);
                    // A fed part's walkers are back when its slide is, before it is lowered.
                    let span = asm
                        .slide_back(activity, now)
                        .unwrap_or(until.map_or(0, |u| u - now));
                    let ground = walked_on;
                    if !asm.raised_first(activity) {
                        self.walk_back
                            .extend(walks.iter().map(|w| (activity, ground, w.back(span))));
                    }
                    let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
                    if let Err(r) = regrip(
                        &mut self.activities,
                        tree,
                        activity,
                        grips::RETURN,
                        until,
                        word,
                    ) {
                        eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                    }
                }
                Err(r) => eprintln!(
                    "worldd: a refused seating was not stopped: {}: {r}",
                    show(activity)
                ),
            }
        }
        self.send(written);
        self.collect(None);
    }

    fn send(&mut self, written: Vec<((Id, Id), Vec<Effect>)>) {
        for ((intent, soul), effects) in written {
            for mut e in effects {
                e.envelope.cause = Cause::Intent(intent);
                e.envelope.actor = Actor::Soul(soul);
                self.out.push(e);
            }
        }
    }

    /// The crews' nodes back where their refused set-in started (0.135 A2): each crew's carry starts again there when
    /// its carriers' middle is still within [`BACK_SLACK`] of it; else (they walked off meanwhile) it breaks off there
    /// and the part is set down where it is (C3), never pulled to where they went.
    fn came_back(&mut self, tree: &mut Tree, c: &Controller, now: Micros) {
        let Some(asm) = self.asm.as_mut() else { return };
        let back = asm.returned(tree, now);
        for (activity, s, effects) in back {
            self.send(vec![(s.by, effects)]);
            self.held_by_crew_alone(tree, activity, s.by, now);
            let Some(audience) = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .map(|n| n.audience())
            else {
                continue;
            };
            let mut carry = Carry::new(
                activity,
                s.part,
                s.ground,
                audience,
                self.header.clone(),
                self.rules.clone(),
            );
            carry.track.push((now, s.start.0, s.start.1));
            carry.span = s.span;
            // Its side carriers keep their places, as they kept their grips (#5067).
            carry.sides = self.set_sides.remove(&activity).unwrap_or_default();
            // #6152: held off its carriers as it was before the set-in.
            if let Some((load, held, across)) = self.set_held.remove(&activity) {
                carry.load = load;
                carry.held = held;
                carry.across = across;
            } else if let Some(l) = self.held_load(tree, s.part, None) {
                carry.load = l;
            }
            let middle = match self.activities.members(activity) {
                Some([f, k, ..]) => match (
                    stands_on(tree, c, carry.ground, f.body),
                    stands_on(tree, c, carry.ground, k.body),
                ) {
                    (Ok(f), Ok(k)) => carry.node_at(f, k).ok().map(|n| [n.0.x, n.0.z]),
                    _ => None,
                },
                _ => None,
            };
            let near =
                middle.is_some_and(|m| apart(Vec3::new(m[0], 0, m[1]), s.start.0) <= BACK_SLACK);
            if near {
                self.carries.insert(activity, carry);
                let word = (now, Actor::Soul(s.by.1), Cause::Intent(s.by.0));
                if let Err(r) = regrip(
                    &mut self.activities,
                    tree,
                    activity,
                    grips::CARRY,
                    None,
                    word,
                ) {
                    eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                }
                continue;
            }
            // #7259: never onto a body outside the crew: kept held while one stands there.
            let w = (now, Actor::Soul(s.by.1), Cause::Intent(s.by.0));
            let why = "souls:carriers-apart";
            let Some(mut carry) = self.kept_over(c, tree, carry, None, why, w) else {
                continue;
            };
            match self.broke_off(c, &mut carry, tree, now, None, why, Some(s.by)) {
                Ok(()) => {
                    if carry.lowering() {
                        self.carries.insert(activity, carry);
                    }
                    if let Some(asm) = self.asm.as_mut() {
                        asm.ended(activity);
                    }
                }
                Err(r) => {
                    eprintln!("worldd: a crew's part was not set down: {r}");
                    self.unhold(activity);
                }
            }
        }
    }

    /// Body `body` leaves the world (C3's retire, at `now`, for `intent` of `soul`): it leaves every activity it is a
    /// member of, as a leave (a carry it was in breaks off, `souls:partner-left`, its part set down where it is), so its
    /// partners are free to lay a part down, take it over or leave. The entries, to be written before the body goes.
    #[allow(clippy::too_many_arguments)]
    pub fn retiring(
        &mut self,
        live: &replica::apply::Replica,
        bodies: &mut crate::bodies::Bodies,
        unmapped: u64,
        body: Id,
        intent: Id,
        soul: Id,
        now: Micros,
    ) -> Vec<Effect> {
        let mut tree = live.tree().frozen();
        let ask = Ask {
            soul,
            intent,
            at: now,
        };
        let loss = self.before_lift_loss(&tree, &bodies.runner.controller, soul, Some(body));
        for activity in self.activities.ids() {
            let member = self
                .activities
                .everyone(activity)
                .is_some_and(|m| m.iter().any(|m| m.body == body));
            if !member {
                continue;
            }
            self.rider_before_departure(&mut tree, &bodies.runner.controller, activity, now);
            if let Err(r) = self.carrier_leaves(
                &bodies.runner.controller,
                &mut tree,
                activity,
                body,
                now,
                (intent, soul),
                Departure::Forced(Some(lowering::Retirement {
                    body,
                    live,
                    bodies,
                    unmapped,
                })),
            ) {
                eprintln!("worldd: a carry was not set down at a retire: {r}");
            }
            let c = &mut bodies.runner.controller;
            let left = self.leave_carrier(&mut tree, c, ask, body, activity);
            // The last holder of a part B18 would leave hanging: the part is set down as its retire's first step
            // (laid beside its bay, or where it stands), each part that hangs by it laid down before it, all checked by
            // B18 together; when that cannot be done whole, the structure is kept as it stands, its hold left for
            // another crew to take over. Named in the retire's entries; B18 is never broken by a Soul going.
            if left.as_ref().is_err_and(|r| r.name == "support.none")
                && let Some(part) = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent())
            {
                match self.holder_left(&mut tree, c, body, activity, part, now, (intent, soul)) {
                    Ok(()) => continue,
                    Err(r) => eprintln!("worldd: a retiring holder's hold was not kept: {r}"),
                }
            }
            // One of a crew whose other holders do not hold the part up alone (`support.holders`, N4): it leaves the
            // crew at once, the member list and the tree agreeing, and the part is laid down beside its bay by the
            // rest, as a lone holder lays it ([`Engine::holder_retired`]).
            if left.as_ref().is_err_and(|r| r.name == "support.holders")
                && let Some(part) = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent())
            {
                match self.holder_retired(&mut tree, c, ask, body, activity, part, now) {
                    Ok(()) => continue,
                    Err(r) => eprintln!("worldd: a retiring holder did not leave its crew: {r}"),
                }
            }
            if let Err(r) = left {
                eprintln!(
                    "worldd: {} did not leave {} as it retired: {r}",
                    show(body),
                    show(activity)
                );
            }
            if self.activities.members(activity).is_none() {
                self.raising.remove(&activity);
                if let Some(s) = self.asm.as_mut() {
                    s.ended(activity);
                }
            }
        }
        self.after_lift_loss(&tree, &bodies.runner.controller, loss, now);
        self.activities
            .stream
            .drain(..)
            .map(|mut e| {
                if steps::own_leave_row(&e) || said_to_one(&e) {
                    return e;
                }
                e.envelope.cause = Cause::Intent(intent);
                e.envelope.actor = Actor::Soul(soul);
                e
            })
            .collect()
    }

    /// Crew `activity`, holding its part with no carry, loses `body`'s hold (#5067): its side place and its grip.
    fn drop_grip(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        body: Id,
        now: Micros,
        word: (Micros, Actor, Cause),
    ) {
        if let Some(s) = self.set_sides.get_mut(&activity) {
            s.retain(|(b, _)| *b != body);
        }
        if let Some(mut h) = holds_on(tree, activity)
            && h.phase != grips::RELEASED
            && h.holds.iter().any(|x| x.body == body)
        {
            h.holds.retain(|x| x.body != body);
            h.since = now;
            self.activities.next = tree.next();
            // #9084: the last hold refused by B18 is a holder's leave that is kept (the fifth order), asked again each
            // tick and said on the crew why it waits: nothing to say here.
            if let Err(r) = self.activities.carry_grips(tree, activity, &h, word)
                && !matches!(r.name, "support.none" | "support.holders")
            {
                eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
            }
        }
    }

    /// #5378 (T8 of #5269): each of `souls` (a Soul, and since when its client has been away, at least
    /// [`replica::activity::GONE_AFTER`] before `now`) leaves each activity its body is a member of, all on one copy
    /// of the tree, as its own leave would (a carry it is in breaks off, its load set down where it is, as today), and
    /// the rest are told (`souls:member-gone`). A membership change only: the world never moves the body or acts for
    /// it. Where letting go would drop a part the crew holds up and others hold it too (B18's `support.holders`), its
    /// share of the hold is kept on the crew's node ([`sim::structure::F_KEPT`]) and it leaves; where it is the part's
    /// only holder (`support.none`) it stays holding until its crew changes ([`Engine::kept_changed`]). Either way the
    /// world says the hold is kept and names the Soul missing (`souls:hold-kept`, once). The entries are the world's,
    /// in [`Engine::out`]. Returns the Souls to ask again shortly: a part of theirs was on its way up or down, or a
    /// leave was refused for another reason.
    pub fn gone(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        souls: &[(Id, Micros)],
        now: Micros,
    ) -> Vec<Id> {
        let first = self.out.len();
        let mut tree = live.frozen();
        let later = souls
            .iter()
            .filter(|(soul, since)| !self.gone_one(&mut tree, c, *soul, *since, now))
            .map(|(soul, _)| *soul)
            .collect();
        self.collect(None);
        for e in &mut self.out[first..] {
            if steps::own_leave_row(e) {
                continue;
            }
            e.envelope.cause = Cause::World;
            e.envelope.actor = Actor::World;
        }
        later
    }

    /// The Souls kept holding a part alone ([`Engine::gone`]) whose crew's members changed since (another holder
    /// joined, or one left), and those holding on to a load no place took whose load is down since (#9493), with since when each has been away: to be asked again. Kept holds whose crew ended are
    /// forgotten.
    pub fn kept_changed(&mut self) -> Vec<(Id, Micros)> {
        let acts = &self.activities;
        self.kept_named
            .retain(|(a, _), _| acts.members(*a).is_some());
        let mut out = Vec::new();
        for ((a, soul), (since, n)) in &mut self.kept_named {
            let now = acts.members(*a).map_or(0, <[_]>::len);
            if now != *n {
                *n = now;
                out.push((*soul, *since));
            }
        }
        // #9493: one holding on to a load no place took, once the load is down or its crew changed.
        let held_on = std::mem::take(&mut self.held_on);
        for ((a, soul), (since, n)) in held_on {
            let Some(now) = self.activities.members(a).map(<[_]>::len) else {
                continue;
            };
            let up = self.carries.contains_key(&a) || self.carry_landings.contains_key(&a);
            if up && now == n {
                self.held_on.insert((a, soul), (since, n));
            } else {
                out.push((soul, since));
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Forgets the kept holds of the Souls `away` no longer says have been away since then (their clients came back).
    pub fn kept_retain(&mut self, away: impl Fn(Id) -> Option<Micros>) {
        self.held_on
            .retain(|(_, soul), (since, _)| away(*soul) == Some(*since));
        self.kept_named
            .retain(|(_, soul), (since, _)| away(*soul) == Some(*since));
        let missing = std::mem::take(&mut self.missing).into_iter();
        let (missing, back): (_, BTreeMap<_, _>) =
            missing.partition(|((_, soul), _)| away(*soul).is_some());
        self.missing = missing;
        self.back.extend(back);
    }

    /// Tells the members that hold a crew's part that one said to be missing from the crew is back (#9552,
    /// [`replica::activity::MEMBER_BACK`]), once. Nothing when its share is kept no more, when the part has left the
    /// place it was held in or that crew ([`Engine::holds_in_place`]), or when its body has left the world meanwhile.
    fn say_back(&mut self, live: &Tree, now: Micros) {
        if self.back.is_empty() {
            return;
        }
        let back = std::mem::take(&mut self.back);
        let said = self.member_tree(live).and_then(|mut tree| {
            for ((activity, soul), (body, part)) in back {
                if kept_of(&tree, activity) == 0
                    || !self.holds_in_place(&tree, activity, part)
                    || tree.handle(body).is_none()
                {
                    continue;
                }
                let who = self.told_of(&tree, activity, body).then_some(soul);
                let why = (replica::activity::MEMBER_BACK, Some(who));
                let world = (now, Actor::World, Cause::World);
                self.say_hold_kept(&mut tree, activity, part, why, None, world)?;
            }
            Ok(())
        });
        if let Err(r) = said {
            eprintln!("worldd: that one missing is back was not said: {r}");
        }
        self.collect(None);
    }

    /// Whether crew `activity` holds `part` where it stands in its assembly: the part in it, the crew's node under it.
    fn holds_in_place(&self, tree: &Tree, activity: Id, part: Id) -> bool {
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let over = node(part).and_then(|n| n.parent()).and_then(node);
        let assembly = self.asm.as_ref().zip(over);
        node(activity).and_then(|n| n.parent()) == Some(part)
            && assembly.is_some_and(|(asm, n)| asm.is_bay(n.kind().as_str()))
    }

    /// [`Engine::gone`] for one Soul, on `tree`: whether it is done with (it left, or stays holding a part alone).
    fn gone_one(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        soul: Id,
        since: Micros,
        now: Micros,
    ) -> bool {
        let mut done = true;
        let loss = self.before_lift_loss(tree, c, soul, None);
        for activity in self.activities.ids() {
            done &= self.leave_for_world(tree, c, activity, soul, WorldLeave::Gone(since), now)
                != Left::Again;
        }
        self.after_lift_loss(tree, c, loss, now);
        done
    }

    /// One Soul's leave of `activity` taken by the world ([`Engine::gone_one`], [`Engine::withdraw_members`]), as its
    /// own leave would: a carry breaks off, a crew's hold is let go or its share kept, the one alone holding a part up
    /// keeps holding and is named once (`souls:hold-kept`). `why` says what the rest are told: `souls:member-gone`
    /// for a Soul gone, nothing here for a withdrawn kind (its end is told by [`Engine::withdraw_members`]).
    fn leave_for_world(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        activity: Id,
        soul: Id,
        why: WorldLeave,
        now: Micros,
    ) -> Left {
        let world = (now, Actor::World, Cause::World);
        let mut again = false;
        let Some(m) = self
            .activities
            .everyone(activity)
            .and_then(|ms| ms.iter().find(|m| m.soul == soul))
            .cloned()
        else {
            return Left::Not;
        };
        // A fitting crew still owns its workers' tracks until the commit or return.
        // Let the existing world retry free the worker and its parent membership together.
        if self.asm.as_ref().is_some_and(|asm| {
            asm.busy(activity)
                || self.activities.holder(m.body).is_some_and(|child| {
                    steps::member_parent(tree, child) == Some(activity) && asm.busy(child)
                })
        }) {
            return Left::Again;
        }
        let Some((audience, part)) = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| (n.audience(), n.parent()))
        else {
            return Left::Not;
        };
        let ask = Ask {
            soul,
            intent: m.intent,
            at: now,
        };
        // A carry breaks off as at its own leave; a part on its way up or down is asked again later. A crew holding
        // its part with no carry loses the hold only once the leave is taken (below): one left holding keeps it.
        self.rider_before_departure(tree, c, activity, now);
        let carried = self.carries.contains_key(&activity)
            || self.carry_landings.contains_key(&activity)
            || self.raising.contains_key(&activity)
            || self.raise_parked(activity);
        // #9493: its body still has the load, and where the load may land is not judged yet: it holds on until it is down.
        // One of a withdrawn kind does not: its activity ends, as before.
        if carried && let WorldLeave::Gone(since) = why {
            let owed = self.landing_owed(c, tree, activity, m.body, None, now);
            if owed != lowering::Owed::No {
                self.say_owed(tree, activity, now);
                self.slow_down(activity, now);
                if owed == lowering::Owed::Soon {
                    return Left::Again;
                }
                // Nothing here may keep the world from its sleep: asked again once something has changed.
                let n = self.activities.members(activity).map_or(0, <[_]>::len);
                self.held_on.insert((activity, soul), (since, n));
                return Left::Done;
            }
        }
        if carried
            && let Err(r) = self.carrier_leaves(
                c,
                tree,
                activity,
                m.body,
                now,
                (m.intent, soul),
                Departure::Forced(None),
            )
        {
            eprintln!(
                "worldd: gone {} not let go of {}: {r}",
                show(soul),
                show(activity)
            );
            return Left::Again;
        }
        let mut left = self.leave_carrier(tree, c, ask, m.body, activity);
        let mut kept = false;
        if left.as_ref().is_err_and(|r| r.name == "support.holders") {
            // Its share of the hold stays on the crew's node, so the rest hold the part as B18 had it.
            let share = kept_of(tree, activity) + 1;
            let saved = (
                tree.frozen(),
                self.activities.stream.len(),
                self.activities.next,
            );
            let again = self
                .mark(tree, now, activity, audience, share)
                .and_then(|()| {
                    self.activities.next = tree.next();
                    self.activities.leave(
                        tree,
                        c,
                        &mut self.moves,
                        &mut self.due,
                        &mut self.mint,
                        ask,
                        m.body,
                        activity,
                    )
                });
            left = match again {
                Ok(at) => {
                    kept = true;
                    Ok(at)
                }
                // Letting go would drop it even with its share kept (it was the last but the kept shares): its
                // share is not written, and it stays holding.
                Err(r) => {
                    (*tree, self.activities.next) = (saved.0, saved.2);
                    self.activities.stream.truncate(saved.1);
                    Err(match r.name {
                        "support.none" | "support.holders" => refusal("support.none", r.detail),
                        _ => r,
                    })
                }
            };
        }
        let said = match left {
            Ok(_) => {
                self.kept_named.remove(&(activity, soul));
                if !carried {
                    self.drop_grip(tree, activity, m.body, now, world);
                }
                self.activities.next = tree.next();
                // #9552: told of as any body is, the last one too: no mate is left, but the public and the history read it.
                let named = self.told_of(tree, activity, m.body);
                let who = (m.body, soul, named);
                match why {
                    WorldLeave::Gone(since) => self.activities.member_gone(
                        tree,
                        (activity, part),
                        audience,
                        who,
                        since,
                        world,
                    ),
                    WorldLeave::Withdrawn(_) => Ok(()),
                }
            }
            // The part's only holder: it keeps holding (letting go would drop it), named once.
            Err(r) if r.name == "support.none" => {
                let n = self.activities.members(activity).map_or(0, <[_]>::len);
                kept = match why {
                    WorldLeave::Gone(since) => self
                        .kept_named
                        .insert((activity, soul), (since, n))
                        .is_none(),
                    WorldLeave::Withdrawn(_) => {
                        self.withdraw_kept.insert((activity, soul), n) != Some(n)
                    }
                };
                Ok(())
            }
            Err(r) => {
                // #7343: no input reaches a leave refused, other than for support, after its carry broke off (only the
                // structure check or the commit could refuse its unlink); what it wrote stays, so nothing is rolled back.
                debug_assert!(!carried, "a leave refused after its carry broke off: {r}");
                again = true;
                Err(r)
            }
        };
        if let Err(r) = said {
            eprintln!(
                "worldd: gone {} did not leave {}: {r}",
                show(soul),
                show(activity)
            );
        }
        if let (true, Some(part)) = (kept, part) {
            // Out of the crew: to be said when it is back ([`Engine::say_back`]).
            if matches!(why, WorldLeave::Gone(_)) && !self.member(activity, m.body) {
                self.missing.insert((activity, soul), (m.body, part));
            }
            let why = match why {
                WorldLeave::Withdrawn(why @ sim::activity::CLAIMS_NOT_RESTORED) => why,
                _ => replica::activity::MEMBER_GONE,
            };
            // #9552: a Soul is told of as its body is.
            let missing = self.told_of(tree, activity, m.body).then_some(soul);
            if let Err(r) =
                self.say_hold_kept(tree, activity, part, (why, Some(missing)), None, world)
            {
                eprintln!("worldd: a kept hold was not named: {r}");
            }
        }
        if self.activities.members(activity).is_none() {
            self.raising.remove(&activity);
            self.kept_named.retain(|(a, _), _| *a != activity);
            self.missing.retain(|(a, _), _| *a != activity);
            if let Some(s) = self.asm.as_mut() {
                s.ended(activity);
            }
        }
        if again { Left::Again } else { Left::Done }
    }

    /// Holder `body` of crew `activity` leaves the world while the rest of the crew do not hold `part` up alone (N4,
    /// the coordinator's decision of 28 Nov): its share of the hold is kept on the crew's node at once
    /// ([`sim::structure::F_KEPT`], one more), so the bay stays as B18 has it, and it leaves the crew, its membership
    /// link with it: no hold lives only in the engine's member list. Then the first holder left lays the part down beside
    /// its bay ([`Engine::lay_down`], a lone holder's lay-down, through the walkers' maps), its entries caused by the
    /// retire and acted by the retiring Soul. When it cannot be laid down (another part hangs by it, no side has room),
    /// the rest hold it on with the kept share, and another Soul may join them (`souls:hold-kept`).
    #[allow(clippy::too_many_arguments)]
    fn holder_retired(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        activity: Id,
        part: Id,
        now: Micros,
    ) -> R<()> {
        let audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let kept = kept_of(tree, activity);
        self.mark(tree, now, activity, audience, kept + 1)?;
        self.activities.next = tree.next();
        self.activities.leave(
            tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            ask,
            body,
            activity,
        )?;
        let by = (ask.intent, ask.soul);
        let rest = self
            .activities
            .members(activity)
            .and_then(|m| m.iter().find(|m| c.body(m.body).is_some()).map(|m| m.body));
        // #9477: the world's own care for the bay under the leaver's act: it goes on when that act is answered. One asked
        // for by `part:unseat` ends with its act (`crate::answers::asks_a_part`, which tells the two apart by verb).
        let laid = match rest {
            Some(holder) => self.lay_down(tree, c, by, activity, holder, part, now),
            None => Err(refusal("crew.size", show(activity))),
        };
        // In the same commit as the lay-down, which ends the kept share: the world's word of it, its reason the retire
        // (acted by the retiring Soul, #5313 review).
        if laid.is_ok() {
            // Written on the same tree as the lay-down's own entries (`Engine::lay_down`), after them.
            let n = self.activities.stream.len();
            self.activities.next = tree.next();
            self.activities.carry_set_down(
                tree,
                activity,
                part,
                "souls:holder-retired",
                (now, Actor::Soul(by.1), Cause::Intent(by.0)),
            )?;
            let mut more: Vec<Effect> = self.activities.stream.drain(n..).collect();
            for e in &mut more {
                e.envelope.cause = Cause::Intent(by.0);
                e.envelope.actor = Actor::Soul(by.1);
            }
            if let Some(r) = self.asm.as_mut().and_then(|a| a.ready.last_mut()) {
                r.effects.extend(more);
            }
        }
        if let Err(r) = laid {
            eprintln!(
                "worldd: {} not laid down at its holder's retire: {r}; held on by the rest",
                show(part)
            );
            self.kept_word(tree, activity, part, None, now, by)?;
        }
        Ok(())
    }

    /// The last holder `body` of crew `activity` leaves the world while it holds `part` in its bay (0.135 A2), for
    /// `by` (intent, Soul) at `now`. Its hold is kept at once: it keeps counting, for B18, the holders it has now
    /// ([`sim::structure::F_KEPT`]), so the bay stays as B18 had it once the body (and its membership link) is gone.
    /// When the structure can be set down ([`Engine::retire_plan`]), that set-down waits in `Assembly::ready` to be
    /// written as an unseat is, through the walkers' maps and G2 (`crate::answers`), the kept hold's node removed in
    /// the same part; refused there, or with no plan, the hold stays kept (`souls:holder-left-structure-kept`) until
    /// another crew holds, takes or unseats the part ([`Engine::unkeep`]).
    #[allow(clippy::too_many_arguments)]
    fn holder_left(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        body: Id,
        activity: Id,
        part: Id,
        now: Micros,
        by: (Id, Id),
    ) -> R<()> {
        let crew_audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let plan = self
            .retire_plan(tree, c, body, activity, part, crew_audience, now, by)
            .unwrap_or_else(|r| {
                eprintln!("worldd: a retiring holder's part has no set-down: {r}");
                None
            });
        // The holders its holds name on the part (#9110: a member the holds do not name holds nothing; the one
        // leaving is among them, B18 having refused its leave) and the share already kept for those who retired
        // before it (#5313 review).
        let holding = holds_on(tree, activity)
            .filter(|h| h.load == part && h.phase != grips::RELEASED)
            .map_or(0, |h| h.holds.len())
            .max(1) as u64
            + kept_of(tree, activity);
        self.mark(tree, now, activity, crew_audience, holding)?;
        match (plan, self.asm.as_mut()) {
            (Some(effects), Some(asm)) => asm.ready.push(crate::assembly::Ready {
                by: Some(by),
                activity,
                step: crate::assembly::Step::Retired,
                effects,
                holders: Vec::new(),
            }),
            _ => self.kept_word(tree, activity, part, Some(body), now, by)?,
        }
        Ok(())
    }

    /// The world's word that kept hold `activity` on `part` stays (`souls:hold-kept`,
    /// `souls:holder-left-structure-kept`), caused by `by`'s intent at `now` and acted by the world: whose act it was is
    /// not told to the one it is said to (#9552). `leaving`: a holder on its way out, still a member.
    fn kept_word(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        part: Id,
        leaving: Option<Id>,
        now: Micros,
        by: (Id, Id),
    ) -> R<()> {
        let why = ("souls:holder-left-structure-kept", None);
        let by = (now, Actor::World, Cause::Intent(by.0));
        self.say_hold_kept(tree, activity, part, why, leaving, by)
    }

    /// Says that crew `activity`'s hold on `part` is kept as it stands, and `why` (with the Soul missing, None for one
    /// a member may not see): to each member whose hands are on the part, but one `leaving`, in an entry of its own
    /// (#9552); with none left, once and to nobody, for the log.
    fn say_hold_kept(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        part: Id,
        why: (&'static str, Option<Option<Id>>),
        leaving: Option<Id>,
        by: (Micros, Actor, Cause),
    ) -> R<()> {
        let mut to: Vec<Option<Id>> = holds_on(tree, activity)
            .filter(|h| h.load == part && h.phase != grips::RELEASED)
            .into_iter()
            .flat_map(|h| h.holds)
            .map(|k| k.body)
            .filter(|b| Some(*b) != leaving && self.member(activity, *b))
            .map(Some)
            .collect();
        if to.is_empty() {
            to.push(None);
        }
        for holder in to {
            self.activities.next = tree.next();
            self.activities
                .hold_kept(tree, activity, part, why, holder, by)?;
        }
        Ok(())
    }

    /// How a retiring last holder's structure is set down (0.135 A2): each part joined to `part` in the bay (it would
    /// hang by it) laid down first as a lone holder's lay-down lays a part ([`Engine::lay_place`], with no reach), then
    /// `part` itself ([`Engine::holder_rest`]), the set-down named (`souls:carry-set-down`), and the crew's node
    /// removed: one part's entries, caused by `by`. B18 judges all of it together against the tree as it was. `None`
    /// when a part has no room or B18 refuses.
    #[allow(clippy::too_many_arguments)]
    fn retire_plan(
        &mut self,
        tree: &Tree,
        c: &Controller,
        body: Id,
        activity: Id,
        part: Id,
        crew_audience: replica::world_model::Audience,
        now: Micros,
        by: (Id, Id),
    ) -> R<Option<Vec<Effect>>> {
        let audience =
            |t: &Tree, id: Id| t.handle(id).and_then(|h| t.node(h)).map(|n| n.audience());
        let ground = stands(c, body)?.0;
        let mut scratch = tree.frozen();
        let mut laid: Vec<Effect> = Vec::new();
        let mut room = true;
        for hanging in self.joined_in_bay(tree, part) {
            let skip = self.joined_in_bay(&scratch, hanging);
            let Some(a) = audience(&scratch, hanging) else {
                room = false;
                break;
            };
            let Ok((_, place, yaw, load)) =
                self.lay_place(&scratch, c, body, hanging, false, &skip)
            else {
                room = false;
                break;
            };
            let mut carry = Carry::new(
                hanging,
                hanging,
                ground,
                a,
                self.header.clone(),
                self.rules.clone(),
            );
            // Its joints undone, each by the node that owns the link, then the part laid down.
            let unlinks = self.joints_of(&scratch, hanging, a);
            if !unlinks.is_empty() {
                carry.log.next = scratch.next();
                carry.log.write(&mut scratch, now, unlinks)?;
            }
            carry.load = load;
            carry.track.push((now, place, yaw));
            let transfer = self
                .mint
                .mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
            carry.set_down_here(&mut scratch, now, ground, None, transfer)?;
            laid.extend(carry.log.parts.drain(..).flatten());
        }
        let rest = match room {
            true => self.holder_rest(&scratch, c, body, part, ground),
            false => None,
        };
        let (header, rules) = (self.header.clone(), self.rules.clone());
        let held = |load: Load, place: Vec3, yaw: replica::pose::Quat| {
            let mut carry = Carry::new(
                activity,
                part,
                ground,
                crew_audience,
                header.clone(),
                rules.clone(),
            );
            carry.load = load;
            carry.track.push((now, place, yaw));
            carry
        };
        // B18 on the whole set-down, as the tree was.
        let whole = match (&rest, self.asm.as_ref()) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some((load, place, yaw, _)), Some(asm)) => {
                let mut probe = held(*load, *place, *yaw);
                let mut t = scratch.frozen();
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                probe.set_down_here(&mut t, now, ground, None, transfer)?;
                let mut all = laid.clone();
                all.extend(probe.log.parts.drain(..).flatten());
                asm.structure().check(tree, &all).is_ok()
            }
        };
        let Some((load, place, yaw, why)) = rest.filter(|_| whole) else {
            return Ok(None);
        };
        let mut effects = laid;
        let mut carry = held(load, place, yaw);
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        carry.set_down_here(&mut scratch, now, ground, None, transfer)?;
        effects.extend(carry.log.parts.drain(..).flatten());
        self.activities.next = scratch.next();
        let n = self.activities.stream.len();
        self.activities.carry_set_down(
            &mut scratch,
            activity,
            part,
            why,
            (now, Actor::Soul(by.1), Cause::Intent(by.0)),
        )?;
        effects.extend(self.activities.stream.drain(n..));
        {
            use replica::effects::{Body, Change, ChangeRec, Rest};
            let mut log = sim::slots::hands::Log::new(
                self.header.clone(),
                self.rules.clone(),
                scratch.next(),
            );
            log.write(
                &mut scratch,
                now,
                vec![(
                    activity,
                    crew_audience,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Remove { node: activity },
                        rest: Rest::new(),
                    }]),
                )],
            )?;
            effects.extend(log.parts.drain(..).flatten());
        }
        // #5374: the bay's waits, in the same part.
        let bay = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        if let Some(asm) = self.asm.as_ref() {
            effects.extend(asm.waits_written(&mut scratch, now, bay));
        }
        for e in &mut effects {
            e.envelope.cause = Cause::Intent(by.0);
            e.envelope.actor = Actor::Soul(by.1);
        }
        Ok(Some(effects))
    }

    /// Sets crew `activity`'s kept holders ([`sim::structure::F_KEPT`]) to `holding` on `tree`, its entry added to the
    /// activities' entries. With the first share kept of a hold, those said to be missing before are missing no more:
    /// they went from an earlier hold (#9776).
    fn mark(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        audience: replica::world_model::Audience,
        holding: u64,
    ) -> R<()> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        if holding > 0 && kept_of(tree, activity) == 0 {
            self.missing.retain(|(a, _), _| *a != activity);
            self.back.retain(|(a, _), _| *a != activity);
        }
        let mut log =
            sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let set = Change::Set {
            node: activity,
            field: sim::structure::F_KEPT,
            to: Value::Uint(holding),
            by: None,
        };
        log.write(
            tree,
            now,
            vec![(
                activity,
                audience,
                Body::Changes(vec![ChangeRec {
                    change: set,
                    rest: Rest::new(),
                }]),
            )],
        )?;
        self.activities.stream.extend(log.parts.drain(..).flatten());
        self.activities.next = tree.next();
        Ok(())
    }

    /// Crew `activity`'s node, under the part it held, put where its members set that part down: at `position`, turned
    /// `orientation`, in the frame of `floor`, on the node a carry named there is made on ([`carry_ground`]: the open
    /// ground, over a building's floor too). Its entries are added to the activities' entries. A crew's node is there
    /// whenever it holds no part in its place, and its next take or lift moves it from there.
    fn off_the_part(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        (activity, audience): (Id, replica::world_model::Audience),
        floor: Id,
        (position, orientation): (Vec3, replica::pose::Quat),
    ) -> R<()> {
        use replica::effects::{Body, TransferRec};
        use replica::pose::{Frame, Pose, Support};
        let missing = |id: Id| refusal("activity-missing", show(id));
        let at = |id: Id| tree.handle(id).ok_or_else(|| missing(id));
        let kind = tree
            .node(at(activity)?)
            .map(|n| n.kind().clone())
            .ok_or_else(|| missing(activity))?;
        let mut pose = Pose {
            frame: Frame {
                node: floor,
                slot: None,
            },
            position,
            orientation,
            support: Support::Surface {
                surface: floor,
                height: 0,
            },
        };
        let ground = carry_ground(tree, &self.rules, &kind, floor);
        if ground != floor {
            let x = sim::ground::scene::xform_to(tree, at(floor)?, at(ground)?)
                .map_err(|e| refusal("carry-pose", e))?;
            pose = sim::activity::carry::onto(&x, ground, pose)?;
        }
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        let leave = TransferRec::Leave {
            transfer,
            node: activity,
            lineage: self.header.lineage,
            zone: self.header.zone,
            pose,
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        let mut log =
            sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let entries = vec![
            (activity, audience, Body::Transfer(leave)),
            (ground, audience, Body::Transfer(arrive)),
        ];
        log.write(tree, now, entries)?;
        self.activities.stream.extend(log.parts.drain(..).flatten());
        self.activities.next = tree.next();
        Ok(())
    }

    /// The lift's own checks (0.135 C2 to C5, #5067), written nothing: crew `activity`'s `crew` carriers, its front and
    /// back where they stand and its sides at `sides`, lifting `board` off `ground`. The load as it will be carried
    /// (turned round when the front stands at its − end), where it lay, and each carrier's hold to face; or the lift's
    /// refusal. #5412: a crew's `ready` is judged by these ([`Engine::ready_check`]). #8833: a carrier out of reach of
    /// its grip is told where to stand as a fact too when it is the one that asks, `asker` (its body, and the open
    /// ground, whose plan the words give alone); none asks for a check that only judges.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    fn lift_check(
        &self,
        c: &Controller,
        tree: &Tree,
        slots: &Slots,
        ground: Id,
        ((front, f), (back, k)): ((Id, Vec3), (Id, Vec3)),
        sides: &[(Id, Vec3)],
        crew: usize,
        board: Id,
        asker: Option<(Id, Id)>,
        now: Micros,
    ) -> Result<
        (
            Load,
            (Vec3, replica::pose::Quat),
            Option<(Vec<crate::assembly::Carrier>, (Vec3, replica::pose::Quat))>,
            bool,
        ),
        Told,
    > {
        // #8833: a carrier out of reach of its grip, with the place it stands at for the one that asks.
        let ends = ((front, f), (back, k));
        let no_lift = |n: NoLift| grip_told(n, ground, ends, sides, board, asker);
        // 0.135 C2: a load whose kind has an entry is checked as it states, before anything is written.
        let node = tree
            .handle(board)
            .and_then(|h| tree.node(h))
            .ok_or_else(|| refusal("lift-needs-a-thing", show(board)))?;
        // 0.135 C4: only a load, a kind whose entry states its grips and crew, is carried (#7136: and reads).
        self.readable(plain(node.kind().as_str()))?;
        let mut load = *self.loads.for_kind(node.kind().as_str()).ok_or_else(|| {
            refusal(
                "lift-not-a-load",
                format!("{} ({})", show(board), plain(node.kind().as_str())),
            )
        })?;
        // #8725: never from under a body that uses a place of it, or of a thing that rests on it.
        let by: Vec<Id> = [front, back]
            .into_iter()
            .chain(sides.iter().map(|s| s.0))
            .collect();
        slots.not_in_use(c, tree, board, &by)?;
        let pose = |e| refusal("carry-pose", format!("{e:?}"));
        load = for_ends(load, c, front, back)?;
        // Its middle, wherever its origin is (a laid-flat upright's is at its end).
        let (middle, axis, lay) = match (node.parent(), node.place()) {
            (Some(p), Some(at)) if p == ground => {
                let m = at.orientation.rotate(load.middle).map_err(pose)?;
                let middle = Vec3::new(at.position.x + m.x, 0, at.position.z + m.z);
                (
                    middle,
                    load.lies_along(at.orientation)?,
                    (at.position, at.orientation),
                )
            }
            _ => {
                // #12181: what one alone may carry too is carried one way at a time.
                if let Some(one) = sim::slots::hands::holder_of(c, tree, board) {
                    let (it, one) = (show(board), show(one));
                    return Err(refusal(
                        "carry-held-by-one",
                        format!(
                            "{one} has {it} in hand alone; next: {one} sets it down first (set-down {it} here), then \
                             both lift it"
                        ),
                    )
                    .into());
                }
                return Err(refusal(
                    "carry-grip-out-of-reach",
                    format!("{} is not on the floor its carriers stand on", show(board)),
                )
                .into());
            }
        };
        // Its grips along its own long axis; the front at its − end lifts it the other way round.
        let axis = match axis {
            Some(v)
                if i128::from(v[0]) * i128::from(f.x - k.x)
                    + i128::from(v[1]) * i128::from(f.z - k.z)
                    < 0 =>
            {
                load = load.reversed()?;
                Some([-v[0], -v[1]])
            }
            v => v,
        };
        let xz = |v: Vec3| [v.x, v.z];
        // E202: a refusal names the grip by its point name and where to stand for it.
        let names = self
            .grips
            .for_kind(node.kind().as_str())
            .map_or(&[][..], |g| &g[..]);
        load.lift_grips(crew, xz(f), xz(k), xz(middle), axis, names)
            .map_err(no_lift)?;
        let on_plan: Vec<(Id, [i64; 2])> = sides.iter().map(|(b, at)| (*b, xz(*at))).collect();
        load.side_grips(crew, xz(f), xz(k), xz(middle), axis, &on_plan, names)
            .map_err(no_lift)?;
        let mut facing = None;
        // #8486: held where it lies, off its carriers' middle, for on its way there it would go through one of them.
        let mut off_middle = None;
        // #5067: and each carrier within reach of the hold it will be said to have, the load lifted between
        // its front and its back: the lift admits no carrier a seating would then find out of reach.
        if let Some(grips) = self.grips.for_kind(node.kind().as_str()) {
            let stood = |body: Id, feet: Vec3| crate::assembly::Stood {
                body,
                feet,
                more: reach_more(c, body),
                reach: slots.reach_of(body),
            };
            let beside: Vec<_> = sides.iter().map(|(b, at)| stood(*b, *at)).collect();
            let lifted = crate::assembly::Crew {
                grips,
                load: &load,
                front: stood(front, f),
                back: stood(back, k),
                sides: &beside,
            };
            let holding = lifted.carriers(load.held()?)?;
            // #8800: each carrier, a side one too, with the hands its grip takes.
            hands_free(c, tree, &self.rules, board, needs(&holding))?;
            // E210: at the load's own height, its grips where a standing body holds it.
            let node = Carry::pose_at(f, k, load.carried)?;
            // #8446: by two opposed side holds the load is not brought between its carriers: it goes straight up
            // from where it lies, so each hand is judged at its own hold there and at carrying height, and nobody,
            // its carriers included, stands where it rises.
            let stations = match axis {
                Some(a) if crew == 2 => load.side_stations(names, xz(middle), a)?,
                _ => None,
            };
            let node = match stations {
                Some([back_at, front_at]) => {
                    let from = load.lying(lay)?;
                    let up = Carry::straight_up(from, node);
                    for at in [from, up] {
                        for h in &holding {
                            let Err(r) = crate::assembly::out_of_reach(std::slice::from_ref(h), at)
                            else {
                                continue;
                            };
                            let (who, to) = if h.body == front {
                                (sim::activity::carry::Holder::Front, front_at)
                            } else {
                                (sim::activity::carry::Holder::Back, back_at)
                            };
                            return Err(no_lift(NoLift::OffGrip(OffGrip {
                                name: "carry-grip-out-of-reach",
                                words: r.detail,
                                who,
                                to,
                            })));
                        }
                    }
                    let places_at = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
                    lift_room::bodies_clear(tree, c, ground, &load, [from, up], &places_at)?;
                    up
                }
                None => {
                    // The lift's own name, whichever check found it.
                    let named = |n: NoLift| match n {
                        NoLift::Refused(r) => {
                            NoLift::Refused(refusal("carry-grip-out-of-reach", r.detail))
                        }
                        NoLift::OffGrip(o) => NoLift::OffGrip(OffGrip {
                            name: "carry-grip-out-of-reach",
                            ..o
                        }),
                    };
                    lifted
                        .reach_told(load.held()?, node, xz(middle), axis)
                        .map_err(|n| no_lift(named(n)))?;
                    crate::assembly::out_of_reach(&holding, node)
                        .map_err(|r| refusal("carry-grip-out-of-reach", r.detail))?;
                    let from = load.lying(lay)?;
                    let ends = [(front, f), (back, k)];
                    let crew = holders_stand(c, ends.iter().chain(sides));
                    // One that stands turns flat between them: its turn is no track this can put right, so it is as it was.
                    let met = match axis {
                        Some(a) => sim::activity::carry::clear::meets(&load, &[from, node], &crew)?
                            .map(|met| (met, a)),
                        None => None,
                    };
                    match met {
                        None => node,
                        Some((met, line)) => {
                            // Straight up from where it lies, when every hand reaches it all the way.
                            let kept = load.held_as_it_lies(lay.1, node.1)?;
                            let holding = lifted.carriers(kept.held()?)?;
                            let from = kept.lying(lay)?;
                            let up = Carry::straight_up(from, node);
                            let reached = [from, up]
                                .iter()
                                .all(|at| crate::assembly::out_of_reach(&holding, *at).is_ok());
                            if !reached
                                || sim::activity::carry::clear::meets(&kept, &[from, up], &crew)?
                                    .is_some()
                            {
                                let places = load.places().map(|p| {
                                    Load::stand_at(xz(middle), line, [p, 0]).map(|v| v / 1000)
                                });
                                return Err(through_holder(board, met, ends, places).into());
                            }
                            lift_room::others_clear(
                                tree,
                                c,
                                ground,
                                &kept,
                                [from, up],
                                &crew,
                                Some(&*self.slot_points()),
                                now,
                            )?;
                            off_middle = Some((kept, holding));
                            up
                        }
                    }
                }
            };
            facing = Some((holding, node));
        }
        if let Some((kept, holding)) = off_middle {
            return Ok((kept, lay, facing.map(|(_, node)| (holding, node)), true));
        }
        Ok((load, lay, facing, false))
    }

    /// Whether a crew of `crew` lifts `board`, lying turned `lay` and read as `load`, by two opposed side holds
    /// (#8446, [`Load::side_holds`]): straight up from where it lies and held there off its carriers
    /// ([`Carry::lift_as`]), never brought to their middle.
    fn by_side_holds(
        &self,
        tree: &Tree,
        board: Id,
        load: &Load,
        lay: replica::pose::Quat,
        crew: usize,
    ) -> R<bool> {
        let Some(names) = tree
            .handle(board)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.grips.for_kind(n.kind().as_str()))
        else {
            return Ok(false);
        };
        Ok(crew == 2 && load.lies_along(lay)?.is_some() && load.side_holds(names)?.is_some())
    }

    /// The part or load crew `activity` was opened on (#5373, #5412): its node's parent, when that is a part or a load.
    fn opened_on(&self, tree: &Tree, activity: Id) -> Option<Id> {
        let p = tree.handle(activity).and_then(|h| tree.node(h))?.parent()?;
        let kind = tree
            .handle(p)
            .and_then(|h| tree.node(h))?
            .kind()
            .as_str()
            .to_owned();
        let part = self.asm.as_ref().is_some_and(|s| s.is_part(&kind));
        (part || self.loads.for_kind(&kind).is_some()).then_some(p)
    }

    /// Whether activity `a` on `tree` is a crew: its kind has the slot a load rides in, for a thing (0.135 C4).
    fn is_crew(&self, tree: &Tree, a: Id) -> bool {
        tree.handle(a)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.rules.kinds.get(n.kind().as_str()))
            .is_some_and(|k| {
                k.owner == "activity"
                    && k.slots
                        .get(&sim::activity::carry::SLOT)
                        .is_some_and(|s| s.contains("thing"))
            })
    }

    /// Whether crew `activity` is ready (#5412, T3b.2), written nothing: every place its load needs is held and each
    /// holder stands where the load's next step takes it from, judged by that step's own checks against the crew's
    /// load: the part it holds, else the load it was opened on ([`Engine::opened_on`]), else its load field
    /// ([`named_load`]). A crew that holds or is taking its load already, is setting it in, or knows no load, is not
    /// ready, nor is one not started (the lift and the take both ask for that). The step is `part:take` for a part,
    /// judged by the take's checks (its crew's size, then [`crate::assembly::Assembly::take_check`]; a part seated in
    /// a bay is never ready, its unseat being judged by the structure rule at its commit), and `carry:lift` for any
    /// other load ([`Engine::lift_check`]). → the load and its step, or the refusal that step would get now.
    fn ready_check(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
        now: Micros,
    ) -> R<(Id, &'static str)> {
        let holds = crate::assembly::in_slot(tree, activity, sim::activity::carry::SLOT);
        if holds.is_some()
            || self.carries.contains_key(&activity)
            || self.taking.contains_key(&activity)
            || self.asm.as_ref().is_some_and(|s| s.busy(activity))
        {
            return Err(refusal("carry-lifted", show(activity)));
        }
        let load = self
            .opened_on(tree, activity)
            .or_else(|| named_load(tree, activity))
            .ok_or_else(|| refusal("crew.no-load", show(activity)))?;
        let members = by_holders(
            tree,
            activity,
            self.activities
                .members(activity)
                .ok_or_else(|| refusal("activity-missing", show(activity)))?,
        );
        let (front, back) = match members.as_slice() {
            [f, b, ..] => (f.body, b.body),
            _ => return Err(refusal("carry-needs-two", show(activity))),
        };
        // Both steps ask for a started crew: the lift itself, the take at its commit (`Seating::take`'s crew check).
        if !self.activities.started(activity) {
            return Err(refusal("activity-not-started", show(activity)));
        }
        let ((ground, f), (_, k)) = (stands(c, front)?, stands(c, back)?);
        let sides = members[2..]
            .iter()
            .map(|m| stands(c, m.body).map(|(_, at)| (m.body, at)))
            .collect::<R<Vec<_>>>()?;
        let kind = tree
            .handle(load)
            .and_then(|h| tree.node(h))
            .map(|n| plain(n.kind().as_str()).to_owned())
            .ok_or_else(|| refusal("crew.no-load", show(load)))?;
        self.readable(&kind)?;
        if self.held_boxes.contains(&kind) || crate::assembly::stored_held_box(tree, load) {
            return Err(crate::assembly::held_part_unproven(
                tree, activity, load, false, None,
            ));
        }
        let Some(asm) = self.asm.as_ref().filter(|s| s.is_part(&kind)) else {
            // It only judges whether the crew is ready: nobody is answered, so no place is made.
            self.lift_check(
                c,
                tree,
                slots,
                ground,
                ((front, f), (back, k)),
                &sides,
                members.len(),
                load,
                None,
                now,
            )
            .map_err(Told::words_only)?;
            return Ok((load, "carry:lift"));
        };
        // The take's own: as many as carry it and no more than its grips take (0.135 C5, C6), then the assembly's.
        if let Some(l) = self.loads.get(&kind) {
            let n = members.len();
            if (n as u64) < l.crew {
                return Err(refusal(
                    "carry-crew-too-small",
                    format!("{n}; it takes {}", l.crew),
                ));
            }
            if n > l.most() {
                return Err(refusal(
                    "carry-crew-too-large",
                    format!("{n}; its grips take {}", l.most()),
                ));
            }
        }
        let stood = |body: Id, feet: Vec3| crate::assembly::Stood {
            body,
            feet,
            more: reach_more(c, body),
            reach: slots.reach_of(body),
        };
        let beside: Vec<_> = sides.iter().map(|(b, at)| stood(*b, *at)).collect();
        let admitted = self
            .loads
            .get(&kind)
            .map(|l| for_ends(*l, c, front, back))
            .transpose()?;
        let crew = match (self.grips.get(&kind), admitted.as_ref()) {
            (Some(grips), Some(l)) => Some(crate::assembly::Crew {
                grips,
                load: l,
                front: stood(front, f),
                back: stood(back, k),
                sides: &beside,
            }),
            _ => None,
        };
        // A part seated in a bay is never said ready (#5412 review): its unseat is judged at its commit by the
        // structure rule (B18, `Seating::write`), which this check does not run; `take_check` refuses it
        // `part.seated`.
        let (taken, _) = asm.take_check(
            tree,
            &self.activities,
            activity,
            load,
            (f, k),
            ground,
            false,
            slots.shared_reach(&[front, back]),
            crew.as_ref(),
        )?;
        hands_free(c, tree, &self.rules, load, needs(&taken.carriers))?;
        Ok((load, "part:take"))
    }

    /// #5412 (T3b.2): each crew that has become ready ([`Engine::ready_check`]) says so once, the world's word
    /// `souls:activity-ready`, `{1: activity, 2: load, 3: the step it is ready for}`, to its members wherever they
    /// stand; it says it again only once it has stopped being ready and is ready again.
    fn ready_tick(
        &mut self,
        live: &Tree,
        tree: &mut Option<Tree>,
        c: &Controller,
        slots: &Slots,
        now: Micros,
    ) {
        let crews: Vec<Id> = self
            .activities
            .ids()
            .into_iter()
            .filter(|a| self.is_crew(live, *a))
            .collect();
        self.ready.retain(|a| crews.contains(a));
        for a in crews {
            let Ok((load, step)) = self.ready_check(live, c, slots, a, now) else {
                self.ready.remove(&a);
                continue;
            };
            if self.ready.contains(&a) {
                continue;
            }
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            let by = (now, Actor::World, Cause::World);
            // Kept as said only once written: a word not written is tried again at the next tick.
            match self
                .activities
                .load_word(tr, a, load, "souls:activity-ready", step, by)
            {
                Ok(()) => {
                    self.ready.insert(a);
                }
                Err(r) => eprintln!("worldd: {} did not say it is ready: {r}", show(a)),
            }
        }
    }

    /// Sets crew `activity`'s goal ([`sim::activity::carry::F_GOAL`], #5373) and, #5412, its load
    /// ([`sim::activity::carry::F_LOAD`]) to `sets` on `tree`, in one entry added to the activities' entries: the goal
    /// `[bay, slot]`, or `[]` once it is reached or its load is set down; the load `[load]` or `[]`.
    fn set_goal(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        sets: Vec<(u64, Value)>,
    ) -> R<()> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        let audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let mut log =
            sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let body = Body::Changes(
            sets.into_iter()
                .map(|(field, to)| ChangeRec {
                    change: Change::Set {
                        node: activity,
                        field,
                        to,
                        by: None,
                    },
                    rest: Rest::new(),
                })
                .collect(),
        );
        log.write(tree, now, vec![(activity, audience, body)])?;
        self.activities.stream.extend(log.parts.drain(..).flatten());
        self.activities.next = tree.next();
        Ok(())
    }

    /// A crew's step `a` asked again once it is done or under way (#5373, T3.4): answered by the world's word
    /// `souls:already-done`, `{1: activity, 2: load, 3: the step's verb}`, to the crew's audience, and nothing else is
    /// written. A take or a seating, answered at its commit otherwise, is answered with it.
    fn already(
        &mut self,
        tree: &mut Tree,
        a: &Act,
        now: Micros,
        (activity, load): (Id, Id),
        step: &'static str,
    ) -> R<()> {
        self.activities.next = tree.next();
        let by = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
        self.activities
            .load_word(tree, activity, load, "souls:already-done", step, by)?;
        if a.verb.deferred() {
            self.answered.push(a.id);
        }
        self.collect(Some((a.id, a.soul)));
        Ok(())
    }

    /// Another crew, `activity`, holds `part` now, or has taken or unseated it (0.135 A2): every kept hold on it (its
    /// last holder gone, [`Engine::holder_left`]) ends, its node removed and forgotten, for `ask`.
    /// #9110: crew `activity`, started on a standing part of an assembly (a hold crew made by an offer on it, a
    /// teardown's holders), says whose hands are on it: its holds, [`grips::HELD`], name each member whose hands are
    /// free for it and that stands within a grip's reach of its end, in join order, on the end of the part nearer where
    /// it stands, at a standing body's height ([`grips::standing`]). A member that joins later, its hands free and in
    /// reach, has its hold added; one whose hands are full, or that stands out of reach, holds nothing and is named by
    /// no hold: membership alone holds nothing. Holds a crew already says on the part in another phase (a raise's, a
    /// seating's) are its own steps' and are left to them; holds it let go ([`grips::RELEASED`]) stay let go, never
    /// taken again by a later member's join.
    ///
    /// A member out of reach is told so, not left believing it holds: for `asker` (the member whose act or whose
    /// walk's end this is), when it stands out of reach with its hands free, the world says `souls:hold-out-of-reach`
    /// on the crew, naming it and the point on its ground where it stands to hold its end
    /// ([`grips::stance_for`]), or, that one taken, the nearest clear one ([`holder_there::hold_from`], #9470). Its hold
    /// is taken when its own walk ends in reach ([`Engine::walk_ended`]).
    fn hold_on_part(
        &mut self,
        tree: &mut Tree,
        (c, town): (&Controller, &sim::walk::town::Town),
        activity: Id,
        askers: &[Id],
        all: bool,
        by: (Micros, Actor, Cause),
    ) -> R<()> {
        if !self.activities.started(activity) {
            return Ok(());
        }
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let Some(n) = node(activity) else {
            return Ok(());
        };
        let crew = self
            .asm
            .as_ref()
            .is_some_and(|s| s.structure().is_crew(n.kind().as_str()));
        let Some(part) = n.parent().filter(|_| crew) else {
            return Ok(());
        };
        let Some(p) = node(part).filter(|p| p.slot().is_some()) else {
            return Ok(());
        };
        let kind = p.kind().as_str().to_owned();
        let Some(half) = self.half_width(tree, part) else {
            return Ok(());
        };
        let mut h = match holds_on(tree, activity) {
            Some(h) if h.load == part && h.phase == grips::HELD => h,
            Some(h) if h.load == part => return Ok(()),
            _ => grips::Holds {
                load: part,
                phase: grips::HELD.to_owned(),
                since: by.0,
                until: None,
                holds: Vec::new(),
            },
        };
        let grips_of = self.grips.for_kind(&kind).cloned().unwrap_or_default();
        let members: Vec<Id> = self
            .activities
            .members(activity)
            .unwrap_or_default()
            .iter()
            .map(|m| m.body)
            .collect();
        let before = h.holds.len();
        let mut stand_at = Vec::new();
        // #9142: in a crew of more than two, two on one end never hold one place: the later one's hands are as far below
        // as after a raise ([`grips::standing`]).
        let most_below = match members.len() {
            0..=2 => 0,
            n => n as i64,
        };
        for b in members {
            if h.holds.iter().any(|x| x.body == b) {
                continue;
            }
            let full = hands_free(c, tree, &self.rules, part, std::iter::once((b, 2))).is_err();
            // Its end of the part: the side of the part's own frame it stands on. Its hands go on that end only when it
            // stands within a grip's reach of them on the plan ([`sim::activity::carry::GRIP_REACH`], as a lift asks):
            // a member standing farther off, or one whose place is not known, holds nothing and is named by no hold.
            let found = c.body(b).and_then(|m| {
                let x = holding_stance::part_pose(tree, part, m.pose.frame.node)?;
                let side = if holding_stance::inverse(x, m.pose.position)?.x < 0 {
                    -1
                } else {
                    1
                };
                let below = |k: i64| {
                    let y = |y: i64| (y - k * grips::HOLD_BELOW).max(0);
                    grips::HOLD_HANDS.map(|at| Vec3::new(side * half.x, y(at), 0))
                };
                let taken = |k: &i64| h.holds.iter().any(|o| o.hands == below(*k));
                let hands = below((0..=most_below).find(|k| !taken(k)).unwrap_or(0));
                let at = [x.point(hands[0]).ok()?, x.point(hands[1]).ok()?];
                Some((
                    side,
                    hands,
                    stance_reaches(m.pose.position, &[], at),
                    (x, m.pose.frame.node),
                ))
            });
            let Some((side, hands, reaches, (x, ground))) = found else {
                continue;
            };
            if !reaches {
                // Out of reach: where it stands to hold its end, for the member this act or walk's end is of; at an
                // accept, for every member, each told of itself alone, once for that accept.
                if all || askers.contains(&b) {
                    let hold = grips::Hold {
                        body: b,
                        grip: String::new(),
                        at: hands[0],
                        hands,
                    };
                    let ends = [x.point(hands[0]), x.point(hands[1])];
                    if let Some((at, _)) = grips::stance_for(&hold, body_class(c, b))
                        && let Ok(at) = x.point(at)
                        && let [Ok(h), Ok(k)] = ends
                    {
                        // Its end is the one on the side it stands on: a point on the other side is the other end's.
                        let own = |p: Vec3| {
                            holding_stance::inverse(x, p).is_some_and(|q| (q.x < 0) == (side < 0))
                        };
                        let (at, by_way) =
                            holder_there::hold_from((c, town), (b, ground), at, [h, k], &own);
                        stand_at.push((b, ground, at, full, by_way));
                    }
                }
                continue;
            }
            // In reach with its hands full it holds nothing, and is named by no hold: told so as one out of reach is,
            // the point its own place (it frees its hands where it stands).
            if full {
                if (all || askers.contains(&b))
                    && let Some(m) = c.body(b)
                {
                    stand_at.push((b, ground, m.pose.position, true, None));
                }
                continue;
            }
            let grip = grips_of
                .iter()
                .filter(|g| g.at.x.signum() == side)
                .max_by_key(|g| g.at.x.abs())
                .or(grips_of.first());
            h.holds.push(grips::Hold {
                body: b,
                grip: grip.map_or("hold".to_owned(), |g| g.name.clone()),
                at: grip.map_or(hands[0], |g| g.at),
                hands,
            });
        }
        for (body, ground, at, full, by_way) in stand_at {
            // Its own word (#9552): acted by itself and, at a walk's end, caused by its own join, so whose act or walk
            // it came of is not in it.
            let own = self.activities.members(activity).unwrap_or_default();
            let own = own.iter().find(|m| m.body == body);
            let by = match own.map(|m| (Actor::Soul(m.soul), Cause::Intent(m.intent))) {
                Some((actor, join)) if actor != by.1 => {
                    (by.0, actor, if all { by.2 } else { join })
                }
                _ => by,
            };
            // One a member may not see is "somebody", never named (#9552).
            let named = |id: Id| self.told_of(tree, activity, id).then_some(id);
            let holders: Vec<Option<Id>> = h.holds.iter().map(|k| named(k.body)).collect();
            let by_way = by_way.map(named);
            self.activities.next = tree.next();
            self.activities.hold_out_of_reach(
                tree,
                activity,
                part,
                body,
                (ground, at, full, &holders, by_way),
                by,
            )?;
        }
        if h.holds.len() == before {
            return Ok(());
        }
        self.activities.next = tree.next();
        self.activities.carry_grips(tree, activity, &h, by)
    }

    /// `body`'s own walk ended (#9110): noted, for the holds taken once this tick ([`Engine::walk_ends_hold`]).
    pub fn walk_ended(&mut self, body: Id) {
        self.let_go.remove(&body);
        if !self.walk_ends.contains(&body) {
            self.walk_ends.push(body);
        }
    }

    /// The holds of the bodies whose own walks ended since the last call (#9110), taken once a tick: each started crew
    /// on a part of an assembly that one or more of them is a member of writes its holds once
    /// ([`Engine::hold_on_part`]), naming every member now within reach with its hands free, caused by the join of
    /// the first of them; each of them still out of reach is told where to stand. One write a crew, so two members
    /// whose walks end in one tick both hold (#9152: each on its own copy of the tree, the second write would have
    /// replaced the first). An event, never a scan: only a walk's end asks. The entries wait in [`Engine::out`].
    pub fn walk_ends_hold(
        &mut self,
        live: &Tree,
        c: &Controller,
        town: &sim::walk::town::Town,
        now: Micros,
    ) {
        let ended = std::mem::take(&mut self.walk_ends);
        if ended.is_empty() {
            return;
        }
        let crews: Vec<(Id, Id, Id, Vec<Id>)> = self
            .activities
            .memberships()
            .filter_map(|(a, _, ms)| {
                let of: Vec<Id> = ms
                    .iter()
                    .map(|m| m.body)
                    .filter(|b| ended.contains(b))
                    .collect();
                let first = ms.iter().find(|m| ended.contains(&m.body))?;
                Some((a, first.soul, first.intent, of))
            })
            .filter(|(a, _, _, _)| {
                // A crew on a seated part only: nothing else is read or copied for a walk's end.
                let node = |id: Id| live.handle(id).and_then(|h| live.node(h));
                self.activities.started(*a)
                    && node(*a)
                        .and_then(|n| n.parent())
                        .and_then(node)
                        .is_some_and(|p| p.slot().is_some())
            })
            .collect();
        for (activity, soul, intent, of) in crews {
            // The hands as this tick has left them so far (#9223).
            let mut tree = self.as_written(live).unwrap_or_else(|| live.frozen());
            let by = (now, Actor::Soul(soul), Cause::Intent(intent));
            match self.hold_on_part(&mut tree, (c, town), activity, &of, false, by) {
                Ok(()) => self.collect(Some((intent, soul))),
                Err(e) => eprintln!(
                    "worldd: {}'s holds at a walk's end were not said: {e}",
                    show(activity)
                ),
            }
        }
    }

    fn unkeep(&mut self, tree: &mut Tree, part: Id, activity: Id, ask: Ask) -> R<()> {
        let kept: Vec<Id> = tree
            .handle(part)
            .and_then(|h| tree.children(h))
            .unwrap_or(&[])
            .iter()
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.id() != activity)
            // Only a crew's node is a kept hold.
            .filter(|n| self.asm.as_ref().is_some_and(|s| s.structure().is_crew(n.kind().as_str())))
            .filter(|n| {
                matches!(n.fields().get(&sim::structure::F_KEPT), Some(Value::Uint(k)) if *k > 0)
            })
            .map(|n| n.id())
            .collect();
        for k in kept {
            self.activities.next = tree.next();
            self.activities.forget(tree, k, ask)?;
            if let Some(s) = self.asm.as_mut() {
                s.ended(k);
            }
        }
        Ok(())
    }

    /// The parts of `part`'s bay joined to it (B18's joints): each would hang by it.
    fn joined_in_bay(&self, tree: &Tree, part: Id) -> Vec<Id> {
        let Some(s) = self.asm.as_ref().map(|a| a.structure()) else {
            return Vec::new();
        };
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let Some(ph) = tree.handle(part) else {
            return Vec::new();
        };
        let bay = node(part).and_then(|n| n.parent());
        let mut out = Vec::new();
        for e in tree.links_of(ph).unwrap_or(&[]) {
            if !s.joint_link(tree, e.link) {
                continue;
            }
            let Some((_, ends, _, _)) = tree.link(e.link) else {
                continue;
            };
            let other = if ends[0] == part { ends[1] } else { ends[0] };
            let in_bay =
                node(other).is_some_and(|n| s.is_part(n.kind().as_str()) && n.parent() == bay);
            if in_bay && !out.contains(&other) {
                out.push(other);
            }
        }
        out
    }

    /// The entries undoing `part`'s joints, each written by the node that owns the link (as an unseat undoes them).
    fn joints_of(
        &self,
        tree: &Tree,
        part: Id,
        audience: replica::world_model::Audience,
    ) -> Vec<sim::slots::hands::Entry> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        let Some(s) = self.asm.as_ref().map(|a| a.structure()) else {
            return Vec::new();
        };
        let Some(ph) = tree.handle(part) else {
            return Vec::new();
        };
        tree.links_of(ph)
            .unwrap_or(&[])
            .iter()
            .filter(|e| s.joint_link(tree, e.link))
            .filter_map(|e| {
                let (_, ends, owner, _) = tree.link(e.link)?;
                let by = ends[usize::from(owner == replica::world_model::End::Second)];
                Some((
                    by,
                    audience,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Unlink { link: e.link },
                        rest: Rest::new(),
                    }]),
                ))
            })
            .collect()
    }

    /// Where a retiring last holder `body` sets its seated `part` down on `ground` (0.135 A2): laid beside its bay
    /// when it is within reach and a side is free ([`Engine::lay_place`], `souls:holder-left`); else laid flat where
    /// it stands, as its entry lays it, when that resting outline is clear (`souls:holder-left-flat`); else left
    /// standing as it is (`souls:holder-left-standing`). Either of the last two rests on the part's own base, the
    /// ground under it (raised or sloped terrain included). Its load, the middle of its resting place at carrying
    /// height (C3's set-down takes it down from there), its turn, and why; `None` when it has no place on `ground`.
    fn holder_rest(
        &self,
        tree: &Tree,
        c: &Controller,
        body: Id,
        part: Id,
        ground: Id,
    ) -> Option<(Load, Vec3, replica::pose::Quat, &'static str)> {
        if let Ok((_, place, yaw, load)) = self.lay_place(tree, c, body, part, true, &[]) {
            return Some((load, place, yaw, "souls:holder-left"));
        }
        let entry = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.loads.for_kind(n.kind().as_str()).copied())
            .unwrap_or_else(Load::board);
        let st = tree
            .handle(part)
            .zip(tree.handle(ground))
            .and_then(|(p, g)| sim::ground::scene::xform_to(tree, p, g).ok())?;
        let ax = st
            .rot
            .rotate(Vec3::new(1_000_000, 0, 0))
            .map_or([1_000_000, 0], |v| [v.x, v.z]);
        let yaw = sim::activity::carry::yaw_toward(ax).unwrap_or(replica::pose::Quat::IDENTITY);
        let a = [
            (i128::from(ax[0]) * i128::from(entry.half_length) / 1_000_000) as i64,
            (i128::from(ax[1]) * i128::from(entry.half_length) / 1_000_000) as i64,
        ];
        let flat = sim::activity::carry::outline(
            [st.pos.x + a[0], st.pos.z + a[1]],
            [st.pos.x - a[0], st.pos.z - a[1]],
            &entry,
        );
        let over = Vec3::new(st.pos.x, st.pos.y + entry.carried, st.pos.z);
        if self.room_at(tree, c, ground, part, &flat, body) {
            return Some((entry, over, yaw, "souls:holder-left-flat"));
        }
        let standing = Load {
            turn: st.rot,
            middle: Vec3::ZERO,
            rest: 0,
            ..entry
        };
        Some((
            standing,
            over,
            replica::pose::Quat::IDENTITY,
            "souls:holder-left-standing",
        ))
    }

    /// Where a lone holder `holder` lays its seated `part` down beside its bay (0.135 A2): its ground, the middle of
    /// its resting place at carrying height (C3's set-down takes it down from there), its turn, and its load. The holder
    /// must be within reach of it. The sides of the part in its bay's frame are tried out of the bay first, then the
    /// free side nearest the holder, never into the bay: each a resting place [`LAY_OUT`] out, the part lying along
    /// that side. A side is taken when the plan area the part sweeps from where it stands to where it rests (their
    /// hull, as C4's route check sweeps a lift) is clear of fixed geometry (`carry::Fixed`), of every other part the
    /// joined-part rule reads at any height, and of every body but its holder's, and its resting outline of its holder
    /// too; else `laydown.no-room`, stated over a body that alone is in the way of a side (#9563): one the crew may be
    /// told of before one it may not.
    #[allow(clippy::too_many_arguments)]
    fn lay_place(
        &self,
        tree: &Tree,
        c: &Controller,
        holder: Id,
        part: Id,
        reach: bool,
        skip: &[Id],
    ) -> Result<(Id, Vec3, replica::pose::Quat, Load), crate::assembly::Stated> {
        use sim::activity::carry::{Fixed, Quad, outline, overlap};
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let pn = node(part).ok_or_else(|| refusal("part-missing", show(part)))?;
        let load = self
            .loads
            .for_kind(pn.kind().as_str())
            .copied()
            .unwrap_or_else(Load::board);
        let (ground, at) = stands(c, holder)?;
        let (ph, gh) = match (tree.handle(part), tree.handle(ground)) {
            (Some(p), Some(g)) => (p, g),
            _ => return Err(refusal("part-missing", show(part)).into()),
        };
        let x = sim::ground::scene::xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        if reach && apart(at, x.pos) > crate::assembly::GRASP {
            return Err(refusal("part.out-of-reach", show(part)).into());
        }
        let fixed = Fixed::of(tree, ground).map_err(|e| refusal("laydown.geometry", e))?;
        // Every other part the rule reads, at any height, as a square about its middle as wide as it is long; by its
        // own outline where nobody else can take the part over (#7794).
        let close =
            (self.activities.holder(holder)).is_some_and(|crew| self.nobody_takes_over(tree, crew));
        let is_part = |k: &str| self.asm.as_ref().is_some_and(|s| s.is_part(k));
        let mut others: Vec<Quad> = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = tree.node(h) else { continue };
            if n.id() == part || skip.contains(&n.id()) || !is_part(n.kind().as_str()) {
                continue;
            }
            let Ok(o) = sim::ground::scene::xform_to(tree, h, gh) else {
                continue;
            };
            let l = self
                .loads
                .for_kind(n.kind().as_str())
                .copied()
                .unwrap_or_else(Load::board);
            if let Some(own) = close.then(|| steps::own_outline(&l, &o)).flatten() {
                others.push(own);
                continue;
            }
            let m = o
                .rot
                .rotate(l.middle)
                .map_or(o.pos, |v| Vec3::new(o.pos.x + v.x, 0, o.pos.z + v.z));
            let r = l.half_length;
            others.push([
                [m.x - r, m.z - r],
                [m.x + r, m.z - r],
                [m.x + r, m.z + r],
                [m.x - r, m.z + r],
            ]);
        }
        // Bodies on this ground, in its frame (`place_of`), each a square of a body's radius; its holder apart.
        let radius = sim::ground::HUMAN_RADIUS * 1000;
        let square = |p: [i64; 2]| -> Quad {
            [
                [p[0] - radius, p[1] - radius],
                [p[0] + radius, p[1] - radius],
                [p[0] + radius, p[1] + radius],
                [p[0] - radius, p[1] + radius],
            ]
        };
        let (mut bodies, mut own) = (Vec::new(), None);
        for id in c.ids() {
            let Some(m) = c.body(id) else { continue };
            let (on, p) = sim::index::place_of(m);
            if on != ground {
                continue;
            }
            match id == holder {
                true => own = Some(square(p)),
                false => bodies.push((id, square(p))),
            }
        }
        // The bodies alone in the way of a side no wall or part blocks (E16): named in the refusal, so the holder
        // can ask them to stand clear.
        let mut in_way: BTreeSet<Id> = BTreeSet::new();
        // A side only the holder's own body stands on: it steps aside and lays it down again.
        let mut own_only = false;
        // The part's own footprint where it stands, and its own fixed outlines, which it leaves.
        let (lx, lz) = (
            load.half_length.max(load.half_width),
            load.half_width.min(load.half_length),
        );
        let own_plan = close.then(|| steps::own_outline(&load, &x)).flatten();
        let unit = |v: Vec3| x.rot.rotate(v).map(|r| [r.x, r.z]);
        let to_holder = [at.x - x.pos.x, at.z - x.pos.z];
        let bay_at = pn
            .parent()
            .and_then(|b| tree.handle(b))
            .and_then(|bh| sim::ground::scene::xform_to(tree, bh, gh).ok())
            .map_or(x.pos, |b| b.pos);
        let outward = [x.pos.x - bay_at.x, x.pos.z - bay_at.z];
        let dot = |d: &[i64; 2], v: [i64; 2]| {
            i128::from(d[0]) * i128::from(v[0]) + i128::from(d[1]) * i128::from(v[1])
        };
        // Each side as a vector LAY_OUT long, along the part's own axes (exact, not rounded to a diagonal).
        let mut sides: Vec<[i64; 2]> = [
            Vec3::new(LAY_OUT, 0, 0),
            Vec3::new(-LAY_OUT, 0, 0),
            Vec3::new(0, 0, LAY_OUT),
            Vec3::new(0, 0, -LAY_OUT),
        ]
        .into_iter()
        .filter_map(|v| unit(v).ok())
        .collect();
        sides.retain(|d| dot(d, outward) >= 0);
        sides.sort_by_key(|d| (dot(d, outward) <= 0, -dot(d, to_holder)));
        // Its own fixed outlines, and those of the parts it is joined to (`skip`, which it slides off): those lying
        // wholly within one of their plan footprints where they stand.
        let boxes: Vec<[i64; 4]> = std::iter::once(part)
            .chain(skip.iter().copied())
            .filter_map(|id| self.plan_box(tree, id, gh))
            .collect();
        let mine = |q: &Quad| {
            boxes.iter().any(|b| {
                q.iter()
                    .all(|p| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3])
            })
        };
        let scaled = |d: [i64; 2], by: i64| {
            [
                (i128::from(d[0]) * i128::from(by) / i128::from(LAY_OUT)) as i64,
                (i128::from(d[1]) * i128::from(by) / i128::from(LAY_OUT)) as i64,
            ]
        };
        let free = sides.into_iter().find_map(|d| {
            let c0 = [x.pos.x + d[0], x.pos.z + d[1]];
            let along = [-d[1], d[0]];
            let a = scaled(along, load.half_length);
            let rest = outline(
                [c0[0] + a[0], c0[1] + a[1]],
                [c0[0] - a[0], c0[1] - a[1]],
                &load,
            );
            // The sweep: from the part's far edge behind where it stands to the far edge of where it rests, as wide as
            // the larger of the two. Read by its own outline, it stands only as deep as it is.
            let lz = own_plan.as_ref().map_or(lz, |q| {
                let behind =
                    |p: &[i64; 2]| -dot(&d, [p[0] - x.pos.x, p[1] - x.pos.z]) / i128::from(LAY_OUT);
                q.iter().map(behind).max().map_or(lz, |b| b.max(0) as i64)
            });
            let (from, to) = (scaled(d, -lz), scaled(d, LAY_OUT + load.half_width));
            let mid = [
                x.pos.x + (from[0] + to[0]) / 2,
                x.pos.z + (from[1] + to[1]) / 2,
            ];
            let half_d = (LAY_OUT + load.half_width + lz) / 2;
            let e = scaled(d, half_d);
            let sweep_load = Load {
                half_length: half_d,
                half_width: load.half_length.max(lx),
                ..load
            };
            let sweep = outline(
                [mid[0] + e[0], mid[1] + e[1]],
                [mid[0] - e[0], mid[1] - e[1]],
                &sweep_load,
            );
            let fixed_hit = fixed
                .within([
                    sweep.iter().map(|p| p[0]).min().unwrap_or(0),
                    sweep.iter().map(|p| p[1]).min().unwrap_or(0),
                    sweep.iter().map(|p| p[0]).max().unwrap_or(0),
                    sweep.iter().map(|p| p[1]).max().unwrap_or(0),
                ])
                .into_iter()
                .filter(|q| !mine(q))
                .any(|q| overlap(&sweep, q));
            let walled = fixed_hit || others.iter().any(|q| overlap(&sweep, q));
            let standing: Vec<Id> = bodies
                .iter()
                .filter(|(_, b)| overlap(&sweep, b))
                .map(|(id, _)| *id)
                .collect();
            let mine = own.as_ref().is_some_and(|b| overlap(&rest, b));
            let clear = !walled && standing.is_empty() && !mine;
            own_only |= !walled && standing.is_empty() && mine;
            if !walled {
                in_way.extend(standing);
            }
            clear.then_some((c0, along))
        });
        let Some((c0, along)) = free else {
            // E16: a refusal names a next step. Bodies standing where it would lie are named (they may be asked to
            // stand clear): two at most, and only those everyone may see, the rest counted, so it fits an answer. A
            // side only the holder stands on: it steps aside. With every side walled, another Soul joining the crew
            // can take it down with this one.
            let detail = if !in_way.is_empty() {
                format!(
                    "{}: {} stand{} where it would lie; next: ask them to stand clear, then lay it down again",
                    show(part),
                    named(tree, &in_way),
                    if in_way.len() == 1 { "s" } else { "" }
                )
            } else if own_only && self.activities.unclaimed_in(holder).is_some() {
                // #7773: this holder is bound to the part ([`Engine::bound_unclaimed`]): it cannot step aside.
                format!(
                    "{}: its holder stands where it would lie and is bound to it; next: ask another Soul to join this \
                     crew, and the world lets the holder go",
                    show(part)
                )
            } else if own_only {
                format!(
                    "{}: its holder stands where it would lie; next: step aside, then lay it down again",
                    show(part)
                )
            } else {
                // #9084: a member of the crew whose hands are not on the part (a helper that joined with them full)
                // is named, with the step it takes: no other Soul need join.
                let idle: BTreeSet<Id> = sim::slots::hands::on_load(tree, holder)
                    .and_then(|on| {
                        let named = holders_on(tree, on.activity, part).unwrap_or_default();
                        self.activities.members(on.activity).map(|ms| {
                            ms.iter()
                                .map(|m| m.body)
                                .filter(|b| *b != holder && !named.contains(b))
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                // R101: one body named, one that everyone may see, else "someone"; its next step an act that works.
                let seen = |b: &Id| {
                    tree.handle(*b)
                        .and_then(|h| tree.node(h))
                        .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone)
                };
                let who = idle
                    .iter()
                    .find(|b| seen(b))
                    .map_or("someone".to_owned(), |b| show(*b));
                match idle.first() {
                    Some(_) => format!(
                        "{}: no side clear of walls and parts; {who} in this crew has no hands on it; next: {who} \
                         frees its hands (hands:set-down) and asks part:unseat with this crew, or {} cancels its leave",
                        show(part),
                        show(holder)
                    ),
                    None => format!(
                        "{}: no side clear of walls and parts; next: ask another Soul to join this crew, then take it \
                         down together (part:unseat)",
                        show(part)
                    ),
                }
            };
            let crew = sim::slots::hands::on_load(tree, holder).map(|on| on.activity);
            let told = |b: &&Id| crew.is_some_and(|crew| self.told_of(tree, crew, **b));
            let by = in_way.iter().find(told).or(in_way.first());
            let name = "laydown.no-room";
            return Err(match by {
                Some(by) => crate::assembly::in_the_way(name, tree, &self.closed, *by, |_| detail),
                None => refusal(name, detail).into(),
            });
        };
        // At the ground's height where it rests (raised or sloped terrain), as C4's set-down rests a load at its
        // carriers' feet; read near its bay's base (its own, out of a bay), never near a far-off holder's feet.
        let base = sim::ground::scene::Terrain::within(
            tree,
            ground,
            [c0[0] - 1, c0[1] - 1, c0[0] + 1, c0[1] + 1],
        )
        .ok()
        .flatten();
        let floor = sim::ground::scene::Terrain::ground(base.as_ref(), c0[0], c0[1], bay_at.y);
        let place = Vec3::new(c0[0], floor + load.carried, c0[1]);
        Ok((
            ground,
            place,
            sim::activity::carry::yaw_toward(along)?,
            load,
        ))
    }

    /// The plan box of part `id` where it stands, in the frame of ground `gh` (µm): its long axis's ends (its kind's
    /// load, C4) widened by its half width and 10 mm.
    fn plan_box(&self, tree: &Tree, id: Id, gh: replica::tree::Handle) -> Option<[i64; 4]> {
        let h = tree.handle(id)?;
        let l = self
            .loads
            .for_kind(tree.node(h)?.kind().as_str())
            .copied()
            .unwrap_or_else(Load::board);
        let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
        let a = x.point(l.middle.plus(l.long).ok()?).ok()?;
        let b = x.point(l.middle.minus(l.long).ok()?).ok()?;
        let w = l.half_width + 10_000;
        Some([
            a.x.min(b.x) - w,
            a.z.min(b.z) - w,
            a.x.max(b.x) + w,
            a.z.max(b.z) + w,
        ])
    }

    /// Whether `quad` (a resting outline on `ground`, µm) is clear of fixed geometry (`part`'s own outlines aside), of
    /// every other part B18 reads, at any height, and of every body but `skip`'s.
    fn room_at(
        &self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        part: Id,
        quad: &sim::activity::carry::Quad,
        skip: Id,
    ) -> bool {
        use sim::activity::carry::{Fixed, overlap};
        let (Some(gh), Some(ph)) = (tree.handle(ground), tree.handle(part)) else {
            return false;
        };
        let Ok(fixed) = Fixed::of(tree, ground) else {
            return false;
        };
        let Ok(x) = sim::ground::scene::xform_to(tree, ph, gh) else {
            return false;
        };
        let hw = tree
            .node(ph)
            .and_then(|n| self.loads.for_kind(n.kind().as_str()))
            .map_or(0, |l| l.half_width)
            + 10_000;
        let mine = |q: &sim::activity::carry::Quad| {
            q.iter()
                .all(|p| (p[0] - x.pos.x).abs() <= hw && (p[1] - x.pos.z).abs() <= hw)
        };
        let b = [
            quad.iter().map(|p| p[0]).min().unwrap_or(0),
            quad.iter().map(|p| p[1]).min().unwrap_or(0),
            quad.iter().map(|p| p[0]).max().unwrap_or(0),
            quad.iter().map(|p| p[1]).max().unwrap_or(0),
        ];
        if fixed
            .within(b)
            .into_iter()
            .any(|q| !mine(q) && overlap(quad, q))
        {
            return false;
        }
        let is_part = |k: &str| self.asm.as_ref().is_some_and(|s| s.is_part(k));
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = tree.node(h) else { continue };
            if n.id() == part || !is_part(n.kind().as_str()) {
                continue;
            }
            let Ok(o) = sim::ground::scene::xform_to(tree, h, gh) else {
                continue;
            };
            let r = self
                .loads
                .for_kind(n.kind().as_str())
                .map_or(1_000_000, |l| l.half_length);
            let sq = [
                [o.pos.x - r, o.pos.z - r],
                [o.pos.x + r, o.pos.z - r],
                [o.pos.x + r, o.pos.z + r],
                [o.pos.x - r, o.pos.z + r],
            ];
            if overlap(quad, &sq) {
                return false;
            }
        }
        let radius = sim::ground::HUMAN_RADIUS * 1000;
        !c.ids()
            .filter(|id| *id != skip)
            .filter_map(|id| c.body(id))
            .any(|m| {
                let (on, p) = sim::index::place_of(m);
                on == ground
                    && overlap(
                        quad,
                        &[
                            [p[0] - radius, p[1] - radius],
                            [p[0] + radius, p[1] - radius],
                            [p[0] + radius, p[1] + radius],
                            [p[0] - radius, p[1] + radius],
                        ],
                    )
            })
    }

    /// A lone holder `holder` of crew `activity` lays its seated `part` down beside its bay ([`Engine::lay_place`]), at
    /// rest as its kind's entry lays it (C3's set-down, C4's load); written through the walkers' maps as a seating is,
    /// and refused by B18 when another part hangs by it: asked here already, so that one that cannot be written is never
    /// sent to have maps made (#7794). Then its holder may leave. The hold ends in the same commit, as
    /// at a carry's set-down and at a lowering's end: the hands on the part let go of it ([`grips::RELEASED`]) and are
    /// free for whatever its Soul does next, the crew's node is on the ground again ([`Engine::off_the_part`]), and the
    /// shares kept for holders who went ([`sim::structure::F_KEPT`]) are kept no more (#9776). Refused at its commit,
    /// the hold is as it was.
    #[allow(clippy::too_many_arguments)]
    fn lay_down(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        by: (Id, Id),
        activity: Id,
        holder: Id,
        part: Id,
        now: Micros,
    ) -> R<()> {
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let pn = node(part).ok_or_else(|| refusal("part-missing", show(part)))?;
        if node(activity).and_then(|n| n.parent()) != Some(part) {
            return Err(refusal("part.not-held", show(activity)));
        }
        let bay = pn.parent();
        let in_bay = pn.parent().and_then(&node).is_some_and(|b| {
            self.asm
                .as_ref()
                .is_some_and(|s| s.is_bay(b.kind().as_str()))
        });
        if !in_bay {
            return Err(refusal("part.not-seated", show(part)));
        }
        let audience = node(activity)
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let (ground, place, yaw, load) = self
            .lay_place(tree, c, holder, part, true, &[])
            .map_err(|why| self.stated(activity, why))?;
        let mut carry = Carry::new(
            activity,
            part,
            ground,
            audience,
            self.header.clone(),
            self.rules.clone(),
        );
        carry.load = load;
        carry.track.push((now, place, yaw));
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        let was = tree.frozen();
        carry.set_down_here(tree, now, ground, None, transfer)?;
        let moved: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
        if let Some(asm) = &self.asm {
            asm.structure().check(&was, &moved)?;
        }
        let n = self.activities.stream.len();
        let foot = Vec3::new(place.x, place.y - carry.load.carried, place.z);
        let over = self.hold_over(tree, now, by, (activity, audience), ground, (foot, yaw));
        if let Err(r) = over {
            // Nothing of a refused lay-down is said later: its crew holds the part as before.
            self.activities.stream.truncate(n);
            return Err(r);
        }
        let effects: Vec<Effect> = (moved.into_iter())
            .chain(self.activities.stream.drain(n..))
            .map(|mut e| {
                e.envelope.cause = Cause::Intent(by.0);
                e.envelope.actor = Actor::Soul(by.1);
                e
            })
            .collect();
        let asm = self
            .asm
            .as_mut()
            .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        // #5374: the bay's waits, in the same part.
        let mut effects = effects;
        effects.extend(asm.waits_written(tree, now, bay));
        asm.ready.push(crate::assembly::Ready {
            by: Some(by),
            activity,
            step: crate::assembly::Step::Laid,
            effects,
            holders: Vec::new(),
        });
        self.laying.insert(activity);
        Ok(())
    }

    /// Crew `activity`'s hold on a part its last holder lays down is over, written with the activities' entries: its
    /// kept shares end, its node goes from under the part to `at` in the frame of `floor` ([`Engine::off_the_part`]) and
    /// its hands let go.
    fn hold_over(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        by: (Id, Id),
        (activity, audience): (Id, replica::world_model::Audience),
        floor: Id,
        at: (Vec3, replica::pose::Quat),
    ) -> R<()> {
        if kept_of(tree, activity) > 0 {
            self.mark(tree, now, activity, audience, 0)?;
        }
        self.off_the_part(tree, now, (activity, audience), floor, at)?;
        regrip(
            &mut self.activities,
            tree,
            activity,
            grips::RELEASED,
            None,
            (now, Actor::Soul(by.1), Cause::Intent(by.0)),
        )
    }

    /// Whether no part of crew `activity` waits to be written after a try that went stale ([`Engine::retry`]).
    pub(crate) fn first_try(&self, activity: Id) -> bool {
        !self.retried.contains_key(&activity) && !self.seat_since.contains_key(&activity)
    }

    /// A part `r` (not a take) whose walkers' maps went stale before its commit (0.135 A2: a retiring holder's body
    /// left meanwhile; #5067: a raise's or a seating's end while bodies walk): prepared again from the world as it is
    /// then, once a tick, at most [`RETRIES`] times; `false` when it has been, and it is refused. A seating at the end
    /// of a raise's or a set-in's track (FOR-FABLE 15) is under way: it is prepared again for up to the world's seat wait
    /// ([`SEAT_WAIT`]) of world time from its first stale try, counted from where the clock has got to then
    /// ([`Engine::opened`], #8305), and its raise does not count that as a commit that never
    /// came back. Past it a raise stops held where it stands (`raise.map-busy`, never turned back); a set-in is refused.
    pub fn retry(&mut self, r: crate::assembly::Ready, now: Micros, live: &Tree) -> bool {
        if self.overtaken(&r).is_err()
            || r.step == crate::assembly::Step::GenericLanding && !self.same_landing(&r)
        {
            return false;
        }
        if r.step.seating() {
            let since = match self.seat_since.get(&r.activity) {
                Some(since) => *since,
                None => {
                    let since = self.opened(now);
                    self.seat_since.insert(r.activity, since);
                    since
                }
            };
            if now.saturating_sub(since) > self.seat_wait {
                self.seat_since.remove(&r.activity);
                // A raise stops held where it stands; a set-in's seating is refused as before.
                return self.raise_busy(&r, now, live);
            }
        } else {
            let n = self.retried.entry(r.activity).or_insert(0);
            *n += 1;
            if *n > RETRIES {
                self.retried.remove(&r.activity);
                return false;
            }
        }
        // It came back: a raise waits anew for its take, as for its end (#10418).
        self.raise_waits(r.activity);
        if matches!(
            r.step,
            crate::assembly::Step::GenericLift | crate::assembly::Step::GenericLanding
        ) {
            if self.ready_current(&r).is_err() {
                return false;
            }
            self.carry_ready.push(r);
            return true;
        }
        match self.asm.as_mut() {
            Some(asm) => {
                asm.ready.push(r);
                true
            }
            None => false,
        }
    }

    /// Half of `part` in its own frame, µm (its entry's bounds): where its ends and faces are.
    fn half_width(&self, tree: &Tree, part: Id) -> Option<Vec3> {
        let n = tree.handle(part).and_then(|h| tree.node(h))?;
        Some(self.loads.for_kind(n.kind().as_str())?.half)
    }

    /// The load `part` is as its kind's entry states it, turned as it is held in its crew's slot (0.135 C4's
    /// `Load`), so a carry that breaks off sets it down the way it is held.
    fn held_load(&self, tree: &Tree, part: Id, admitted: Option<Load>) -> Option<Load> {
        let n = tree.handle(part).and_then(|h| tree.node(h))?;
        let l = admitted
            .as_ref()
            .or_else(|| self.loads.for_kind(n.kind().as_str()))?;
        let (at, turn) = n.place().map(|p| (p.position, p.orientation))?;
        Some(l.held_at(at, turn).unwrap_or(Load { turn, ..*l }))
    }

    /// The takes and seatings to commit through the walkers' maps (0.135 A2, `crate::answers`), and the seatings
    /// refused when their track ended (the intent, its Soul and why).
    pub fn assembled(&mut self) -> (Vec<crate::assembly::Ready>, Vec<(Id, Id, Refusal)>) {
        let mut ready = std::mem::take(&mut self.carry_ready);
        let mut refused = match self.asm.as_mut() {
            Some(s) => {
                ready.append(&mut s.ready);
                std::mem::take(&mut s.refused)
            }
            None => Vec::new(),
        };
        refused.append(&mut self.interrupted_landings);
        (ready, refused)
    }

    /// The crews' parts that go to the edit checker's thread as this tick ends ([`Engine::assembled`]); no carry's.
    pub fn to_assemble(&self) -> &[crate::assembly::Ready] {
        self.asm.as_ref().map_or(&[], |s| s.ready.as_slice())
    }

    /// A crew's load at its lowering track's last sample (#7128): its final move out of the crew's slot onto the
    /// ground, the track said ended and the grips let go, made on a copy of `live` and sent to be committed with the
    /// walkers' maps ([`crate::assembly::Step::GenericLanding`]). Nothing of it is written until then; the carry is
    /// kept in [`Engine::carry_landings`] meanwhile, its load where its track left it.
    fn prepare_landing(
        &mut self,
        live: &Tree,
        activity: Id,
        mut carry: Carry,
        now: Micros,
    ) -> R<()> {
        let h = carry
            .hoist
            .ok_or_else(|| refusal("carry.landing-state", "no lowering track"))?;
        let mut candidate = live.frozen();
        // The landing's own time: its track's end, or now when that has passed.
        let now = now.max(h.t1);
        let mint = &mut self.mint;
        let result = carry.lower(&mut candidate, now, || {
            mint.mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
        });
        let mut effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
        // The live carry still holds the load: its track is kept until the landing is written.
        carry.hoist = Some(h);
        if !matches!(result, Ok(true)) {
            self.carries.insert(activity, carry);
            return result.and_then(|_| {
                Err(refusal(
                    "carry.landing-state",
                    "the lowering has not reached its last sample",
                ))
            });
        }
        let word = h.by.map_or((now, Actor::World, Cause::World), |(i, s)| {
            (now, Actor::Soul(s), Cause::Intent(i))
        });
        for e in &mut effects {
            e.envelope.actor = word.1;
            e.envelope.cause = word.2;
        }
        let start = self.activities.stream.len();
        self.activities.next = candidate.next();
        let said = self.activities.carry_track(
            &mut candidate,
            activity,
            carry.board,
            "souls:released",
            (h.t0, now),
            None,
            word,
        );
        if let Err(error) = said {
            self.activities.stream.truncate(start);
            self.carries.insert(activity, carry);
            return Err(error);
        }
        let_go(&mut self.activities, &mut candidate, activity, word);
        effects.extend(self.activities.stream.drain(start..));
        // The transfer effect includes the actual load, transfer id,
        // target pose and the time and sequence of this preparation.
        // The operation id alone can survive a changed rest.
        use replica::effects::{Body, TransferRec};
        let Some(transfer)=effects.iter().find(|e|{
            matches!(&e.body,Body::Transfer(TransferRec::Leave{node,..}) if *node==carry.board)
        }).cloned() else {
            self.carries.insert(activity,carry);
            return Err(refusal("carry.landing-state","missing landing transfer"));
        };
        let identity = LandingIdentity {
            transfer,
            release: release_hands(&effects, activity),
            holders: self.holders(activity),
        };
        self.carry_ready.push(crate::assembly::Ready {
            by: h.by,
            activity,
            step: crate::assembly::Step::GenericLanding,
            effects,
            holders: identity.holders.clone(),
        });
        self.carry_landings.insert(activity, (carry, identity));
        Ok(())
    }

    fn active_and_pending(&self) -> impl Iterator<Item = (&Id, &Carry)> {
        self.carries
            .iter()
            .chain(self.carry_landings.iter().map(|(key, p)| (key, &p.0)))
    }

    fn same_landing(&self, r: &crate::assembly::Ready) -> bool {
        self.carry_landings
            .get(&r.activity)
            .is_some_and(|(carry, identity)| {
                carry.hoist.is_some_and(|h| h.by == r.by)
                    && r.effects.contains(&identity.transfer)
                    && identity.holders == r.holders
                    && identity.release == release_hands(&r.effects, r.activity)
            })
    }

    /// A landing waiting for a checker still occupies the same held
    /// material pose as a lowering in progress. Never guess its height
    /// from the requested rest or the ordinary carrying height.
    pub(super) fn lowering_poses(&self) -> impl Iterator<Item = &Carry> {
        self.active_and_pending()
            .map(|(_, c)| c)
            .filter(|c| c.lowering())
    }

    /// #9352. On a restarted level slide keep the assigned contacts that
    /// can reach all the way to rest. As on a feed, fewer than the full
    /// crew suffice only over continuous bearing. Nobody joins or leaves.
    fn slide_holds(
        &self,
        live: &Tree,
        carry: &Carry,
        (fixed, seated): (&Fixed, &Seated),
        shift: i64,
        crew: Option<(&Controller, &Slots)>,
    ) -> R<Option<Holds>> {
        self.check_departure(live, carry, shift, crew)?;
        // The restart creates this release, and break_off keeps its phase
        // through subsequent departures while the lowering is in flight.
        let Some(h) = carry
            .hoist
            .filter(|h| h.phase == sim::activity::carry::Phase::Release("souls:world-restarted"))
        else {
            return Ok(None);
        };
        let Some(mut active) = holds_on(live, carry.activity) else {
            return Ok(None);
        };
        // A second restart sees only the latest grips. A sole hand on the
        // original feed (#9361) and a sole hand left by this operation have
        // different obligations. A refused put's RETURN is unrelated.
        let reduced = active.phase == grips::SUPPORTED_RETURN;
        if !reduced && (active.phase != grips::CARRY || active.holds.len() < 2) {
            return Ok(None);
        }
        let unavailable = || {
            if reduced {
                Err(refusal(
                    crate::held_way::UNHELD,
                    "the slide needs support and a hand in reach",
                ))
            } else {
                // No proven reduction. Leave the original recovery alone.
                Ok(None)
            }
        };
        if h.from.0.y != h.to.0.y || h.from.1 != h.to.1 || (h.from.0 == h.to.0 && !reduced) {
            return unavailable();
        }
        let Some((controller, slots)) = crew else {
            return unavailable();
        };
        if self.crew_ground(live, carry.activity) != Some(carry.ground)
            || active.load != carry.board
            || active.until.is_some()
            || shift != 0
        {
            return unavailable();
        }
        let contacts = self.reaches_of(live, controller, slots, carry.activity, &active);
        let mut seen = BTreeSet::new();
        let mut kept = BTreeSet::new();
        for g in &active.holds {
            let Some(contact) = contacts.iter().find(|contact| contact.body == g.body) else {
                return unavailable();
            };
            if !seen.insert(g.body)
                || !sim::slots::hands::on_load(live, g.body).is_some_and(|bound| {
                    bound.activity == carry.activity && bound.load == carry.board
                })
                || crate::assembly::out_of_reach(&[*contact], h.at).is_err()
            {
                return unavailable();
            }
            if crate::assembly::out_of_reach(&[*contact], h.to).is_ok() {
                kept.insert(g.body);
            }
        }
        if !reduced && kept.len() == seen.len() {
            return Ok(None);
        }
        let bears = carry.bears_while_sliding(fixed).unwrap_or(false)
            && carry.on_seated_material(live, &self.entries, &seated.fixed, |k| {
                seated.parts.get(k).map(|p| p.0)
            });
        if !bears || !crate::held_way::enough(kept.len(), carry.load.crew as usize, || bears) {
            return unavailable();
        }
        if reduced {
            return if kept == seen {
                Ok(None)
            } else {
                unavailable()
            };
        }
        active.holds.retain(|g| kept.contains(&g.body));
        active.phase = grips::SUPPORTED_RETURN.to_owned();
        Ok(Some(active))
    }

    /// Recheck a prepared end against the ground at the write, including
    /// earlier writes in this drain. A replaced end has no receipt. Give
    /// the original track back to the clock, with its last visible pose,
    /// grips and request intact. Never promote it to a direct landing.
    pub fn landing_changed(
        &mut self,
        live: &Tree,
        r: &crate::assembly::Ready,
        crew: Option<(&Controller, &Slots)>,
    ) -> bool {
        // Discard even failures before retry, fallback or reply. They
        // must never touch a replacement for the same crew.
        if !self.same_landing(r) {
            return true;
        }
        let activity = r.activity;
        let (carry, identity) = &self.carry_landings[&activity];
        // A client going away changes membership before the grip row
        // reaches the replica. A preparation in this same tick may
        // still have read the previous assignments. Judge the actual
        // row again at commit, including a reassigned hand on the
        // same body. A joined crew has its own release history.
        let pickup = carry
            .hoist
            .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN));
        let current = (!pickup && steps::member_parent(live, activity).is_some())
            || (identity.holders == self.holders(activity)
                && match (&identity.release, holds_on(live, activity)) {
                    (None, None) => !pickup,
                    (Some(released), Some(h)) => {
                        (!pickup || h.phase == grips::LIFT)
                            && h.load == carry.board
                            && h.load == released.load
                            && h.holds == released.holds
                    }
                    _ => false,
                });
        if current
            && carry.check_box_current(live).is_ok()
            && fixed_seated(live, &self.loads, carry.ground).is_ok_and(|(fixed, seated)| {
                matches!(carry.descent_change(&fixed), Ok(0))
                    && matches!(
                        self.slide_holds(live, carry, (&fixed, &seated), 0, crew),
                        Ok(None)
                    )
            })
            && self
                .return_room(
                    live,
                    crew.map(|p| p.0),
                    carry,
                    carry.hoist.map_or(0, |h| h.t1),
                )
                .is_ok()
        {
            return false;
        }
        self.resume_landing(r);
        true
    }

    /// Keep the same request and grips on a stale rest or a conflict
    /// with another occupied lowering. The clock will say why it waits.
    pub(super) fn resume_landing(&mut self, r: &crate::assembly::Ready) {
        if !self.same_landing(r) {
            return;
        }
        let activity = r.activity;
        let Some((carry, _)) = self.carry_landings.remove(&activity) else {
            return;
        };
        self.fixed.remove(&carry.ground);
        self.carries.insert(activity, carry);
        self.retried.remove(&activity);
    }

    /// The verdict on `carry`'s landing as `plan` would set it going down now, on a copy of `live` (#7353): the
    /// guard's, off the clock, from a judge-only part ([`crate::assembly::Step::Probe`]) sent the first time that rest is
    /// asked, while none of the crew's is out. Clear also when the guard refused it for something other than a body (as
    /// a landing so refused is set down on the clock, [`Engine::landing_unmapped`]).
    fn judge_landing(
        &mut self,
        live: &Tree,
        carry: &Carry,
        now: Micros,
        plan: impl FnOnce(&mut Carry, &mut Tree) -> R<()>,
    ) -> R<Judged> {
        self.judge_rest(live, carry, now, None, |_, p, t| plan(p, t))
    }

    fn judge_rest(
        &mut self,
        live: &Tree,
        carry: &Carry,
        now: Micros,
        fit: Option<(Id, Micros)>,
        plan: impl FnOnce(&Self, &mut Carry, &mut Tree) -> R<()>,
    ) -> R<Judged> {
        if fit.is_some() && !self.judges {
            return Ok(Judged::Pending);
        }
        if !self.judges {
            return Ok(Judged::Clear);
        }
        let activity = carry.activity;
        let mut copy = carry.planning_copy();
        let mut tree = live.frozen();
        plan(self, &mut copy, &mut tree)?;
        // Where it would rest: its track's end, or (set down at once, as a carry found after a restart with no sample
        // is) where its last sample has it.
        let rest = match copy.hoist {
            Some(h) => h.rest,
            None => {
                let (_, at, turn) = copy.track.last().copied().unwrap_or((
                    now,
                    Vec3::ZERO,
                    replica::pose::Quat::IDENTITY,
                ));
                (copy.ground, at, turn)
            }
        };
        // #9665: what was refused stands until a load that looks for another place has been through them all, or the first
        // would be asked again before the last was.
        let round = self.goes_through_places(activity);
        let probes = self.probes.entry(activity).or_default();
        probes.retain(|p| {
            p.answer
                .as_ref()
                .is_none_or(|(at, v)| now < at + PROBE_KEPT || round && v.is_err())
        });
        if let Some(p) = probes
            .iter()
            .find(|p| p.fit == fit && p.board == carry.board && p.rest == rest)
        {
            return Ok(match &p.answer {
                None => Judged::Pending,
                Some((_, Ok(()))) => Judged::Clear,
                Some((_, Err(v))) if v.is_empty() => Judged::Failed,
                Some((_, Err(v))) => Judged::Refused(v.clone()),
            });
        }
        if let Some(p) = probes.iter_mut().find(|p| p.answer.is_none()) {
            // One request out per activity, across both kinds. An ordinary
            // order waiting for that slot will rerun, never inherit a result.
            p.ordinary_waiting |= fit.is_none();
            return Ok(Judged::Pending);
        }
        // Asked too often without a verdict (its maps late each time): judged by its own guard as it lands instead.
        if fit.is_none()
            && !copy
                .hoist
                .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
            && self
                .unjudged
                .get(&activity)
                .is_some_and(|n| *n >= PROBE_TRIES)
        {
            self.unjudged.remove(&activity);
            return Ok(Judged::Clear);
        }
        // Its set-down and landing as they would be written: the track run to its end on the copy, ids minted from a
        // copy of the engine's counter, so nothing of it is the world's.
        let mut mint = self.mint.clone();
        let landed = match copy.hoist {
            Some(h) => copy.lower(&mut tree, h.t1.max(now), || {
                mint.mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
            })?,
            None => true,
        };
        if !landed {
            return Err(refusal(
                "carry.landing-state",
                "a planned set-down did not reach its rest",
            ));
        }
        let effects: Vec<Effect> = copy.log.parts.drain(..).flatten().collect();
        eprintln!(
            "worldd: carry.landing-judged: {}'s landing is judged before it goes down",
            show(carry.board)
        );
        let request = crate::assembly::Ready {
            by: None,
            activity,
            step: crate::assembly::Step::Probe,
            effects,
            holders: self.holders(activity),
        };
        self.probes.entry(activity).or_default().push(Probe {
            fit,
            ordinary_waiting: false,
            pending: Some(Box::new(request.clone())),
            proof: None,
            board: carry.board,
            rest,
            answer: None,
        });
        self.carry_ready.push(request);
        Ok(Judged::Pending)
    }

    /// An engine whose landings a checker judges off the clock (#7353, [`Engine::judge_landing`]).
    pub fn with_judges(mut self, judges: bool) -> Self {
        self.judges = judges;
        self
    }

    /// Whether crew `activity`'s carry broke off while a walk led it and is kept while its landing is judged (#7408):
    /// the walk stops now, with the break-off's reason.
    fn stopping(&self, activity: Id) -> bool {
        self.broke.contains_key(&activity) && self.kept.contains_key(&activity)
    }

    /// Whether crew `activity`'s load is about to go down (#7408): its landing judged off the clock now, or kept as it
    /// was and judged clear within [`PROBE_KEPT`] of `now` (it goes down on the next tick). A last member's leave waits
    /// for it, as for a lowering.
    fn judging(&self, activity: Id, now: Micros) -> bool {
        self.probe_out(activity)
            || (self.kept.contains_key(&activity)
                && self
                    .probes
                    .get(&activity)
                    .and_then(|p| p.last())
                    .is_some_and(|p| matches!(p.answer, Some((t, Ok(()))) if now - t < PROBE_KEPT)))
    }

    /// Whether any crew's landing is being judged off the clock (#7408): the world is not still meanwhile, so its
    /// answer is read before it sleeps.
    /// #9464: nor while a restart still owes a load its first try, or one is tried beside the clock.
    pub fn landing_judged(&self) -> bool {
        // #9493: but for one whose client is lost: no place took it, and a wake asks again.
        self.restart_owes()
            || self
                .carries
                .keys()
                .any(|a| self.slow.get(a).is_none_or(|s| !s.lost) && self.probe_out(*a))
            || self.trials.values().any(crate::stalled::Trial::awaited)
    }

    /// Whether crew `activity`'s landing was last refused by its guard (#7408), however long ago: a last member's leave
    /// never brings it straight down then; it is left where it is held.
    fn landing_refused(&self, activity: Id) -> bool {
        self.refused.contains(&activity)
    }

    /// Whether crew `activity`'s landing is being judged off the clock (#7353): a probe of it out, its answer not back.
    fn probe_out(&self, activity: Id) -> bool {
        self.probes
            .get(&activity)
            .is_some_and(|p| p.iter().any(|x| x.answer.is_none()))
    }

    /// The guard's verdict on crew `r.activity`'s judge-only landing (#7353): `Ok`, refused naming the Souls (none: it
    /// could not be worked out, #10427), or
    /// `None` when it could not be judged in time (its maps stale: asked again). The acts held meanwhile run again.
    pub(crate) fn probe_answered(
        &mut self,
        r: &crate::assembly::Ready,
        answer: Option<Result<(), Vec<replica::edit::Unsafe>>>,
        proof: Option<LandingProof>,
        now: Micros,
    ) {
        let Some(probes) = self.probes.get_mut(&r.activity) else {
            return;
        };
        let Some(i) = probes.iter().position(|p| {
            p.pending.as_ref().is_some_and(|sent| {
                sent.step == r.step
                    && sent.by == r.by
                    && sent.holders == r.holders
                    && sent.effects == r.effects
            })
        }) else {
            return;
        };
        if probes[i].fit.is_some() {
            let wake = probes[i].ordinary_waiting;
            match answer {
                Some(a) => {
                    probes[i].pending = None;
                    probes[i].answer = Some((now, a));
                    probes[i].proof = proof;
                }
                None => {
                    probes.remove(i);
                }
            }
            if wake {
                self.unhold(r.activity);
            }
            return;
        }
        match answer {
            Some(a) => {
                self.unjudged.remove(&r.activity);
                // #10427: worked out again: it comes down, or waits for whoever is in its way as any load does.
                let known = !matches!(&a, Err(v) if v.is_empty());
                if known && self.unworked.remove(&r.activity) {
                    self.no_ground.remove(&r.activity);
                }
                match &a {
                    Ok(()) => self.refused.remove(&r.activity),
                    Err(_) => self.refused.insert(r.activity),
                };
                // Only the most recent successful check may
                // supply a prior judgment for immediate retirement.
                if proof.is_some() {
                    for p in probes.iter_mut() {
                        p.proof = None;
                    }
                }
                probes[i].pending = None;
                probes[i].proof = proof;
                probes[i].answer = Some((now, a));
            }
            None => {
                probes.remove(i);
                let n = self.unjudged.entry(r.activity).or_default();
                *n = n.saturating_add(1);
            }
        }
        self.unhold(r.activity);
    }

    /// The bodies holding crew `activity`'s load (#7128): its members, who cannot change while it carries
    /// ([`carrying`]).
    pub(crate) fn holders(&self, activity: Id) -> Vec<Id> {
        self.activities
            .members(activity)
            .unwrap_or_default()
            .iter()
            .map(|m| m.body)
            .collect()
    }

    /// A landing refused for a reason other than bodies in its way (#7128: no ground, a stale map past its retries,
    /// no checker): set down on the clock from then, as before this cut, so a load never hangs at its track's end.
    pub fn landing_unmapped(&mut self, activity: Id) {
        self.probes.remove(&activity);
        if self.goes_back(activity) {
            return;
        }
        self.landings_unmapped.insert(activity);
    }

    /// `e` as the world says it: where crew part `r` was refused at its commit for a body its seating would leave no way
    /// out, that body and the part are named, and one of its own carriers is not put there again
    /// ([`crate::assembly::Assembly::would_shut_in`], #11574).
    pub(crate) fn shut_in_said(
        &mut self,
        tree: &Tree,
        r: &crate::assembly::Ready,
        mut e: crate::setdown::PartRefusal,
        (c, now): (Option<&Controller>, Micros),
    ) -> crate::setdown::PartRefusal {
        if e.name == replica::edit::CUTS_OFF
            && r.step.seating()
            && let Some(u) = e.unsafe_bodies.first()
            && let Some(asm) = self.asm.as_mut()
        {
            let at = c.and_then(|c| Some(c.body(u.soul)?.pose.position));
            if let Some(said) = asm.would_shut_in(tree, r.activity, (u.soul, at), now) {
                e.reason = said;
            }
        }
        e
    }

    /// Whether crew `activity`'s prepared landing is a load going back down to where it was lifted from, which is never
    /// set down on the clock.
    fn goes_back(&self, activity: Id) -> bool {
        self.carry_landings
            .get(&activity)
            .and_then(|p| p.0.hoist)
            .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
    }

    /// #10427: `r`, when it is such a landing ([`Engine::goes_back`]), is not looked at again yet: the crew holds on, and
    /// the acts held meanwhile run again, as after one that was refused. Whether it is.
    pub(crate) fn goes_back_later(&mut self, r: &crate::assembly::Ready) -> bool {
        let back = r.step == crate::assembly::Step::GenericLanding && self.goes_back(r.activity);
        if back {
            self.resume_landing(r);
            self.unhold(r.activity);
        }
        back
    }

    /// The bodies a landing waits for (#7128), said by the world as `souls:landing-waiting` on the crew: field 1 the
    /// crew, field 2 each finding as the checker named it (its rule's name, the Soul, the frame, the point, and the
    /// thing it uses with how, or nothing). Said when the bodies it waits for change; nothing when none.
    pub fn landing_wait(
        &mut self,
        ready: &crate::assembly::Ready,
        now: Micros,
        live: &Tree,
        findings: &[replica::edit::Unsafe],
    ) -> R<Vec<Effect>> {
        if ready.step != crate::assembly::Step::GenericLanding
            || self.landing_waits.get(&ready.activity).map(Vec::as_slice) == Some(findings)
        {
            return Ok(Vec::new());
        }
        if findings.is_empty() {
            // A refused timeout return is prepared again, never written
            // without a verdict. Keep the reason on this live crew only.
            let a = ready.activity;
            let Some((k, _)) = self.carry_landings.get(&a) else {
                return Ok(Vec::new());
            };
            if !k
                .hoist
                .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
                || !self.same_landing(ready)
            {
                return Ok(Vec::new());
            }
            let mut copy = live.frozen();
            let e = &mut self.activities;
            let start = e.stream.len();
            let next = e.next;
            e.next = copy.next();
            let said = e.set_down_waiting_for(
                &mut copy,
                a,
                k.board,
                ("carry.landing-state", LIFT_RETURN),
                (None, None),
                &[],
                (now, Actor::World, Cause::World),
            );
            e.next = next;
            let effects = e.stream.drain(start..).collect();
            said?;
            self.landing_waits.insert(a, Vec::new());
            return Ok(effects);
        }
        let signed = |n: i64| {
            u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
        };
        let facts = findings
            .iter()
            .map(|f| {
                Value::Array(vec![
                    Value::Bytes(f.name.as_bytes().to_vec()),
                    f.soul.to_value(),
                    f.node.to_value(),
                    Value::Array(vec![signed(f.at.x), signed(f.at.y), signed(f.at.z)]),
                    Value::Array(
                        f.thing
                            .map(|(thing, usage)| {
                                vec![
                                    thing.to_value(),
                                    Value::Uint(match usage {
                                        replica::edit::Use::In => 0,
                                        replica::edit::Use::On => 1,
                                        replica::edit::Use::Holds => 2,
                                    }),
                                ]
                            })
                            .unwrap_or_default(),
                    ),
                ])
            })
            .collect();
        let mut effect = crate::carrier::entry(
            live,
            ready.activity,
            Vec::new(),
            now,
            Cause::World,
            Actor::World,
        )?;
        effect.events = Some(vec![replica::effects::Event {
            name: Name::new("souls:landing-waiting").expect("a fixed event name"),
            fields: BTreeMap::from([(1, ready.activity.to_value()), (2, Value::Array(facts))]),
            changes: Vec::new(),
            rest: replica::effects::Rest::new(),
        }]);
        self.landing_waits.insert(ready.activity, findings.to_vec());
        Ok(vec![effect])
    }

    /// #9131: each grip of crew `activity`'s load as its node holds it: where it is and who holds it, and the hold of
    /// one who takes it there ([`grips::hold_at`], its body not set). In the entry's order, then the points only one
    /// apart from the crew takes it at ([`grips::HAND_OVER`]); none for a load of no grips.
    fn grips_held(
        [grips, over]: [&BTreeMap<String, Vec<Grip>>; 2],
        loads: &BTreeMap<String, Load>,
        tree: &Tree,
        activity: Id,
    ) -> Vec<(crate::held_way::Grip, grips::Hold)> {
        let Some(h) = holds_on(tree, activity) else {
            return Vec::new();
        };
        let Some(n) = tree.handle(h.load).and_then(|n| tree.node(n)) else {
            return Vec::new();
        };
        let kind = n.kind().as_str();
        let (Some(at), Some(l)) = (n.place(), loads.for_kind(kind)) else {
            return Vec::new();
        };
        let at = (at.position, at.orientation);
        grip_points([grips, over], (kind, l), (h.load, at), &h.holds)
    }

    /// Each carrier's hold of crew `activity`'s load of `kind`, in its slot at `held`, its side carriers at `sides`;
    /// none for a kind that states no grips.
    fn holds_for(
        &self,
        tree: &Tree,
        activity: Id,
        (load, kind): (Id, &str),
        held: (Vec3, replica::pose::Quat),
        sides: &[(Id, [i64; 2])],
    ) -> R<Vec<grips::Hold>> {
        // #9096: its first two holders, as the take chose its ends ([`grips::holders_first`]).
        let bodies: Vec<Id> = self
            .activities
            .members(activity)
            .unwrap_or_default()
            .iter()
            .map(|m| m.body)
            .collect();
        let (front, back) =
            match grips::holders_first(&bodies, holds_on(tree, activity).as_ref(), load)[..] {
                [f, b, ..] => (f, b),
                _ => return Err(refusal("carry-grips", show(activity))),
            };
        match (self.grips.for_kind(kind), self.loads.for_kind(kind)) {
            (Some(g), Some(l)) => grips::assign(g, l, held, front, back, sides),
            _ => Ok(Vec::new()),
        }
    }

    /// Whether each carrier of a prepared lift, take or raise still has the hands its grip takes (#8800), just before its
    /// commit: ticks pass while the walkers' maps are prepared, and a carrier may have taken something up in them.
    pub fn hands_current(
        &self,
        c: &Controller,
        tree: &Tree,
        ready: &crate::assembly::Ready,
    ) -> R<()> {
        use replica::effects::{Body, TransferRec};
        if let (crate::assembly::Step::Taken, Some((part, two))) =
            (ready.step, self.raise_hands(ready.activity))
        {
            return hands_free(c, tree, &self.rules, part, two.into_iter());
        }
        let sides = match ready.step {
            crate::assembly::Step::GenericLift => {
                self.carry_commits.get(&ready.activity).map(|l| &l.0.sides)
            }
            crate::assembly::Step::Taken => self.taking.get(&ready.activity).map(|t| &t.4),
            _ => None,
        };
        let into = replica::pose::Frame {
            node: ready.activity,
            slot: Some(sim::activity::carry::SLOT),
        };
        let load = ready.effects.iter().find_map(|e| match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. }) if pose.frame == into => {
                Some((*node, (pose.position, pose.orientation)))
            }
            _ => None,
        });
        let (Some(sides), Some((load, held))) = (sides, load) else {
            return Ok(());
        };
        let Some(n) = tree.handle(load).and_then(|h| tree.node(h)) else {
            return Ok(());
        };
        let holds = self.holds_for(tree, ready.activity, (load, n.kind().as_str()), held, sides)?;
        let carriers = holds.iter().map(|h| (h.body, h.needs()));
        hands_free(c, tree, &self.rules, load, carriers)
    }

    /// Nothing is written into a hand that a crew's load has (#8800, [`sim::slots::hands::still_off_load`]).
    pub fn still_off_load(&self, c: &Controller, tree: &Tree, effects: &[Effect]) -> R<()> {
        sim::slots::hands::still_off_load(c, tree, &self.rules, effects)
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

    /// Whether what crew `take.activity` does still waits for its `take` (#10418): a part it takes up, or the raise or
    /// lowering that asked for it.
    fn take_awaited(&self, take: &crate::assembly::Ready) -> bool {
        self.taking.contains_key(&take.activity) || self.raises_by(take.activity, take.by)
    }

    /// A lift's own entries moved to `now` when it is written after the tick it was prepared for (#7128): its
    /// `souls:lift` word's track (fields 4 and 5) and its crew's first sample, at the track's start, by how late it
    /// is. Nothing else in the part is a time of the track.
    pub fn lift_from(effects: &mut [Effect], now: Micros) {
        let Some(lift) = Name::new("souls:lift").map(Value::Text) else {
            return;
        };
        let time = |v: Option<&Value>| match v {
            Some(Value::Uint(t)) => Micros::try_from(*t).ok(),
            _ => None,
        };
        let starts: BTreeMap<Id, Micros> = effects
            .iter()
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.fields.get(&3) == Some(&lift))
            .filter_map(|ev| {
                let crew = read_id(ev.fields.get(&1)?).ok()?;
                Some((crew, time(ev.fields.get(&4))?))
            })
            .filter(|(_, t0)| *t0 < now)
            .collect();
        for e in effects.iter_mut() {
            for ev in e.events.iter_mut().flatten() {
                let crew = ev.fields.get(&1).and_then(|v| read_id(v).ok());
                let Some(t0) = crew.and_then(|c| starts.get(&c)).copied() else {
                    continue;
                };
                if ev.fields.get(&3) != Some(&lift) {
                    continue;
                }
                for k in [4, 5] {
                    if let Some(t) = time(ev.fields.get(&k)) {
                        let moved = u64::try_from(t + now - t0).unwrap_or(0);
                        ev.fields.insert(k, Value::Uint(moved));
                    }
                }
            }
            if let replica::effects::Body::Changes(cs) = &mut e.body {
                for c in cs.iter_mut() {
                    if let replica::effects::Change::Motion(m) = &mut c.change
                        && starts.get(&m.node) == Some(&m.at)
                    {
                        m.at = now;
                    }
                }
            }
        }
    }

    /// A crew's lift was written with the walkers' maps or refused (#7128): written, its carry begins now, its
    /// track said from now for as long as it was to take; refused, nothing of it was written and the crew holds
    /// nothing. Either way the acts held meanwhile run again.
    fn lift_written(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        now: Micros,
        live: &Tree,
    ) {
        self.retried.remove(&r.activity);
        if self
            .carry_commits
            .get(&r.activity)
            .is_none_or(|(_, by)| *by != r.by)
        {
            return;
        }
        let Some((mut carry, by)) = self.carry_commits.remove(&r.activity) else {
            return;
        };
        if written {
            // The map's check takes no motion time: a lift written after the tick it was prepared for starts when
            // it is written, its entries moved to then before they were ([`lift_from`]).
            if let Some(h) = carry.hoist.as_mut().filter(|h| h.t0 < now) {
                let duration = h.t1 - h.t0;
                h.t0 = now;
                h.t1 = now + duration;
            }
            self.collect(by);
            if let Some(last) = carry.track.last_mut() {
                last.0 = now;
            }
            self.keep_ends(live, r.activity, carry.board);
            self.carries.insert(r.activity, carry);
        }
        self.unhold(r.activity);
    }

    /// #10060: crew `activity` carries `load` from here with the ends its take or lift gave it, its first two holders
    /// (R107, [`grips::holders_first`]) by its holds on `tree`, until it carries it no more ([`Engine::ends_over`]).
    /// Every step reads who is its front and its back from [`Activities::members`], which answers so meanwhile: read as
    /// they joined, the ends of a crew whose second to join held first changed places, and the load turned in its hands.
    /// Nothing is kept of a crew that holds as it joined. The holds are on the crew's own node, so a restart reads them
    /// the same ([`Engine::restore`]).
    fn keep_ends(&mut self, tree: &Tree, activity: Id, load: Id) {
        let holds = holds_on(tree, activity);
        let joined = self.activities.joined(activity);
        let order = grips::holders_first(&joined, holds.as_ref(), load);
        self.activities.carry_as(activity, &order);
    }

    /// The crews that carry no more, at the tick's start and before its acts, are read as they joined again
    /// ([`Engine::keep_ends`]): no load of theirs is in their hands, on its way into a place or back, or yet to be found
    /// again after a restart.
    fn ends_over(&mut self) {
        let fits = |a: Id| {
            let mut fitting = self.asm.iter().flat_map(|asm| asm.fitting());
            fitting.any(|(k, _)| k == a)
        };
        let carries = |a: Id| {
            carrying(&self.carries, &self.carry_commits, &self.carry_landings, a)
                || self.riding.iter().any(|(r, _)| *r == a)
                || fits(a)
        };
        let over: Vec<Id> = (self.activities.carried_as())
            .filter(|a| !carries(*a))
            .collect();
        for a in over {
            self.activities.carry_as(a, &[]);
        }
    }

    /// A crew's landing was written with the walkers' maps or refused (#7128). Written, the load rests and the carry
    /// is over. Refused, the carry keeps holding the load where its track left it and its landing is prepared
    /// again each tick; the set-down that asked for it is answered by its refusal, so the wait is the world's.
    fn landing_written(&mut self, r: &crate::assembly::Ready, written: bool, _now: Micros) {
        if !self.same_landing(r) {
            return;
        }
        self.retried.remove(&r.activity);
        let Some((mut carry, _)) = self.carry_landings.remove(&r.activity) else {
            return;
        };
        // Its set-down is answered with this commit (`crate::answers`), not again when the carry ends.
        self.answering.remove(&r.activity);
        self.probes.remove(&r.activity);
        if written {
            self.landing_waits.remove(&r.activity);
            self.lift_contacts.remove(&r.activity);
            // A pending landing was already absent from the moving
            // crews cache key. Its map may not see a low loose solid.
            self.fixed.remove(&carry.ground);
            self.landed.insert(r.activity);
        } else {
            if let Some(h) = carry.hoist.as_mut() {
                h.by = None;
                h.clock.held_off =
                    (self.landing_waits.get(&r.activity)).is_some_and(|v| !v.is_empty());
            }
            self.carries.insert(r.activity, carry);
        }
        // The acts held meanwhile run again: against a landed load, or a carry still lowering (whose last member's
        // leave waits again).
        self.unhold(r.activity);
    }

    /// A take or a seating was committed (`written`) or refused at its commit: a committed take starts its crew's
    /// carry (B9's samples between its carriers); a refused one leaves the crew holding nothing.
    pub fn part_written(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        now: Micros,
        live: &Tree,
    ) {
        self.part_committed(r, written, now, live, None)
    }

    pub(crate) fn part_committed(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        now: Micros,
        live: &Tree,
        controller: Option<&Controller>,
    ) {
        if r.step == crate::assembly::Step::Laid {
            self.laying.remove(&r.activity);
        }
        if written
            && r.step.seating()
            && let Some(asm) = self.asm.as_mut()
        {
            asm.reset_filled(live);
        }
        if r.step == crate::assembly::Step::GenericLanding {
            self.landing_written(r, written, now);
            return;
        }
        if r.step == crate::assembly::Step::GenericLift {
            self.lift_written(r, written, now, live);
            return;
        }
        if r.step == crate::assembly::Step::LetDown {
            self.let_down_written(r, written);
            return;
        }
        if r.step == crate::assembly::Step::Forced {
            self.forced_written(r, written, now, live);
            return;
        }
        let Some((intent, soul)) = r.by else {
            return;
        };
        // Written or refused for good: its retries of stale maps are over.
        self.retried.remove(&r.activity);
        self.seat_since.remove(&r.activity);
        // #10418: a take nobody waits for any more: what its crew does since is not touched.
        if r.step == crate::assembly::Step::Taken && !self.take_awaited(r) {
            return;
        }
        // #7773: the part a member was kept for lies on the ground, so the world asks again to let that member go. Not
        // under its own kept leave, which goes through now and is answered as its Soul's.
        if r.step == crate::assembly::Step::Laid
            && written
            && !self.leave_waits.contains_key(&intent)
        {
            self.withdraw_kept.retain(|(a, _), _| *a != r.activity);
        }
        // #5067: a raise's or a lowering's own commits.
        if self.raising.contains_key(&r.activity)
            && matches!(
                r.step,
                crate::assembly::Step::Taken | crate::assembly::Step::Seated
            )
        {
            self.raise_written(r, written, now, live);
            return;
        }
        let taking = self.taking.remove(&r.activity);
        // #5067: a set-in's track, said ended as its part is seated.
        let fit = self
            .asm
            .as_ref()
            .and_then(|a| a.set_in_times(r.activity))
            .filter(|_| written && r.step.seating());
        if let Some(asm) = self.asm.as_mut() {
            asm.written(r.activity, r.step, written);
        }

        if r.step == crate::assembly::Step::Retired {
            self.retried.remove(&r.activity);
            // A retiring holder's structure set down (its kept hold's node gone with it) is forgotten here; refused
            // (by the walkers' maps, G2 or B18), the hold stays kept.
            if written {
                self.activities.forgotten(r.activity);
                if let Some(asm) = self.asm.as_mut() {
                    asm.ended(r.activity);
                }
                return;
            }
            let mut tree = live.frozen();
            let part = tree
                .handle(r.activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent());
            if let Some(part) = part {
                let by = (intent, soul);
                match self.kept_word(&mut tree, r.activity, part, None, now, by) {
                    Ok(()) => self.collect(Some((intent, soul))),
                    Err(e) => eprintln!("worldd: a kept hold was not named: {e}"),
                }
            }
            return;
        }
        // A lay-down at a holder's retire refused at its commit (another part hangs by it, a body came where it would
        // lie): the rest hold it on with the retired share kept, and the world says so (#5313 review).
        if r.step == crate::assembly::Step::Laid && !written {
            let mut tree = live.frozen();
            if kept_of(&tree, r.activity) > 0
                && let Some(part) = tree
                    .handle(r.activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent())
            {
                let by = (intent, soul);
                match self.kept_word(&mut tree, r.activity, part, None, now, by) {
                    Ok(()) => self.collect(Some((intent, soul))),
                    Err(e) => eprintln!("worldd: a kept hold was not named: {e}"),
                }
                return;
            }
        }
        if r.step != crate::assembly::Step::Taken {
            // A seating refused at its commit is stopped where its track ended.
            let mut tree = live.frozen();
            // #5067: a part seated is let go of, unless its crew stays on holding it (a frame in a bay: their node moved
            // under it).
            if r.step.seating() && written {
                self.set_sides.remove(&r.activity);
                self.set_held.remove(&r.activity);
                let word = (now, Actor::Soul(soul), Cause::Intent(intent));
                if let Some((part, t0, t1)) = fit {
                    self.activities.next = tree.next();
                    if let Err(e) = self.activities.carry_track(
                        &mut tree,
                        r.activity,
                        part,
                        "souls:fitted",
                        (t0, t1),
                        None,
                        word,
                    ) {
                        eprintln!("worldd: a set-in's end was not said: {e}");
                    }
                }
                let holds = holds_on(&tree, r.activity).map(|h| h.load);
                let under = tree
                    .handle(r.activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent());
                // A frame held in its bay: its holders' hands on its posts at a standing body's height (#5067).
                let said = match holds.filter(|_| under == holds) {
                    Some(part) => {
                        let w = self.half_width(&tree, part);
                        self.stances.insert(r.activity);
                        hold_standing(&mut self.activities, &mut tree, r.activity, w, word)
                    }
                    None => regrip(
                        &mut self.activities,
                        &mut tree,
                        r.activity,
                        grips::RELEASED,
                        None,
                        word,
                    ),
                };
                if let Err(e) = said {
                    eprintln!(
                        "worldd: the grips of {} were not let go: {e}",
                        show(r.activity)
                    );
                }
                self.collect(Some((intent, soul)));
            }
            self.stop_refused(&mut tree, now);
            return;
        }
        let Some((ground, at, turn, span, sides, from, lay, rested, admitted, unseat, held)) =
            taking
        else {
            return;
        };
        let part = self
            .asm
            .as_ref()
            .and_then(|a| a.held.get(&r.activity).copied());
        let audience = live
            .handle(r.activity)
            .and_then(|h| live.node(h))
            .map(|n| n.audience());
        // A take or an unseat committed ends the kept holds on the part (0.135 A2): they rode out with it.
        if written && let Some(p) = part {
            let mut tree = live.frozen();
            let ask = Ask {
                soul,
                intent,
                at: now,
            };
            match self.unkeep(&mut tree, p, r.activity, ask) {
                Ok(()) => self.collect(Some((intent, soul))),
                Err(e) => eprintln!("worldd: a kept hold did not end at a take: {e}"),
            }
        }
        // #10060: from here to where the carry is over its ends are those the take read, as its holds are said next.
        if written && let Some(p) = part {
            self.keep_ends(live, r.activity, p);
        }
        // #8511: a part whose way out of its place has more than one leg leaves on the track a refused set-in goes
        // back on, and is handed to its crew's carry where that ends ([`Engine::came_back`]).
        let way = self.ways_out.remove(&r.activity).filter(|_| written);
        if let (Some((frame, legs, reach, fed)), Some(part)) = (way, part) {
            // #9169: fed out, its walkers walk back beside it and those who let go are not said to hold it until
            // it is back within their reach.
            let fed_walks = fed.as_ref().map(|f| f.walks.clone()).unwrap_or_default();
            let fed_lets: Option<Vec<Id>> = fed
                .as_ref()
                .map(|f| f.lets.iter().map(|(b, _)| *b).collect());
            // #9142: those apart from the crew who hold it on its way out, and who of them has it as it sets off.
            let fed_takes = fed.as_ref().map(|f| f.takes.clone()).unwrap_or_default();
            let holding: Vec<Id> = self
                .activities
                .members(r.activity)
                .map(|m| m.iter().map(|m| m.body).collect())
                .unwrap_or_default();
            let mut tree = live.frozen();
            let word = (now, Actor::Soul(soul), Cause::Intent(intent));
            let started = self.asm.as_mut().map(|asm| {
                let w = crate::assembly::Withdrawal {
                    part,
                    from: frame,
                    place: from,
                    legs,
                    by: (intent, soul),
                    ground,
                    reach,
                    span,
                    holding,
                    fed,
                };
                let effects = asm.withdraw(&mut tree, now, r.activity, w);
                let until = asm
                    .tracks(now)
                    .into_iter()
                    .find(|t| t.activity == r.activity)
                    .map(|t| t.until);
                (effects, until)
            });
            match started {
                Some((Ok(effects), until)) => {
                    self.send(vec![((intent, soul), effects)]);
                    if let Some(l) = self.held_load(live, part, admitted) {
                        self.set_held.insert(r.activity, (l, None, false));
                    }
                    self.grip(&mut tree, r.activity, part, &sides, grips::RETURN, word);
                    let points = [&self.grips, &self.hand_overs];
                    let points = Self::grips_held(points, &self.loads, &tree, r.activity);
                    let takes: Vec<_> = (fed_takes.iter())
                        .filter_map(|(body, at, ..)| hand_down::taken_at(&points, *body, *at))
                        .collect();
                    let said = match (&fed_lets, holds_on(&tree, r.activity)) {
                        (Some(lets), Some(full)) => {
                            let mut h = full.clone();
                            h.holds.retain(|x| !lets.contains(&x.body));
                            let first = |b: Id| fed_takes.iter().any(|t| t.0 == b && t.3.is_none());
                            let first = takes.iter().filter(|(_, hold)| first(hold.body));
                            h.holds.extend(first.map(|(_, hold)| hold.clone()));
                            if !takes.is_empty() {
                                self.fed_takes.insert(r.activity, takes);
                            }
                            h.phase = grips::RETURN.to_owned();
                            h.since = now;
                            h.until = until;
                            self.fed_holds.insert(r.activity, full);
                            self.fed_outs.insert(r.activity);
                            self.activities.next = tree.next();
                            self.activities.carry_grips(&mut tree, r.activity, &h, word)
                        }
                        _ => regrip(
                            &mut self.activities,
                            &mut tree,
                            r.activity,
                            grips::RETURN,
                            until,
                            word,
                        ),
                    };
                    if let Err(e) = said {
                        eprintln!(
                            "worldd: the grips of {} were not said: {e}",
                            show(r.activity)
                        );
                    }
                    if !fed_walks.is_empty() {
                        let span = self
                            .asm
                            .as_ref()
                            .and_then(|s| s.slide_back(r.activity, now))
                            .unwrap_or(until.map_or(0, |u| u - now));
                        self.walk_back.retain(|(a, _, _)| *a != r.activity);
                        self.walk_back
                            .extend(fed_walks.iter().map(|w| (r.activity, ground, w.back(span))));
                    }
                    self.set_sides.insert(r.activity, sides);
                    self.collect(Some((intent, soul)));
                    return;
                }
                // Never left where it was with no track: the take's own straight track, as before.
                Some((Err(e), _)) => eprintln!("worldd: a part's way out did not start: {e}"),
                None => {}
            }
        }
        let Some(asm) = self.asm.as_mut() else {
            return;
        };
        match (written, part, audience) {
            (true, Some(part), Some(audience)) => {
                let mut carry = Carry::new(
                    r.activity,
                    part,
                    ground,
                    audience,
                    self.header.clone(),
                    self.rules.clone(),
                );
                if let Some(l) = self.held_load(live, part, admitted) {
                    carry.load = l;
                }
                // A take broken off on its track sets the part back only where it rested on the ground; one taken out
                // of a slot or a stand, already unjoined, goes straight down from where it is.
                carry.back = rested;
                let mut tree = live.frozen();
                let word = (now, Actor::Soul(soul), Cause::Intent(intent));
                // #5067: the take is a track from where the part was into its carriers' hands, said as a lift's is; its
                // carriers' span at the take is kept (a carry they let drift apart breaks off, 0.135 C3).
                // Who holds which grip is said as it is true (#5067): `souls:lift` while the part is on its way into
                // their hands, `souls:carry` once it is there (`souls:lifted`, or at once with no track).
                let mut phase = grips::CARRY;
                let took = carry
                    .take_up(now, from, (at, turn), span, (ground, lay.0, lay.1), !held)
                    .map(|times| {
                        // An unseat's way out of its slot at a set-in's pace (#5067): `distance / 0.4 m/s`, 0.6 s at least.
                        match carry.hoist.as_mut().filter(|_| unseat) {
                            Some(h) => {
                                let d = |a: i64, b: i64| i128::from(a - b).pow(2);
                                let far = (d(h.to.0.x, h.from.0.x)
                                    + d(h.to.0.y, h.from.0.y)
                                    + d(h.to.0.z, h.from.0.z))
                                .isqrt();
                                h.t1 = now
                                    + crate::assembly::set_in_time(
                                        i64::try_from(far).unwrap_or(i64::MAX),
                                    );
                                (times.0, h.t1)
                            }
                            None => times,
                        }
                    });
                match took {
                    Ok(times) => {
                        phase = grips::LIFT;
                        self.take_lifting.insert(r.activity);
                        self.activities.next = tree.next();
                        if let Err(e) = self.activities.carry_track(
                            &mut tree,
                            r.activity,
                            part,
                            "souls:lift",
                            times,
                            None,
                            word,
                        ) {
                            eprintln!("worldd: a take's track was not said: {e}");
                        }
                    }
                    Err(e) => {
                        eprintln!("worldd: a take's track did not start: {e}");
                        carry.track.push((now, at, turn));
                        carry.span = span;
                    }
                }
                self.grip(&mut tree, r.activity, part, &sides, phase, word);
                carry.sides = sides;
                // #8784: the floor it works on is kept on its node from its first tick, as a lift's is.
                if let Err(e) = carry.keep_floor(&mut tree, now) {
                    eprintln!("worldd: a take's floor was not kept: {e}");
                }
                self.lift_contacts.remove(&r.activity);
                if phase == grips::LIFT
                    && let Some(pickup) = controller
                        .and_then(|c| contact::Pickup::capture(self, &tree, c, &carry, now))
                {
                    self.lift_contacts.insert(r.activity, pickup);
                }
                self.carries.insert(r.activity, carry);
                self.collect(Some((intent, soul)));
            }
            _ => asm.written(r.activity, r.step, false),
        }
    }

    /// The follow `activity` is over (0.135 G2: its follower's order ended): its follower leaves it, as
    /// `activity:leave` does, caused by the intent that joined, and so the leader too. Its entries wait in
    /// [`Engine::out`].
    pub fn end_follow(&mut self, live: &Tree, c: &mut Controller, activity: Id, now: Micros) {
        let Some((_, _, follower, _, _)) = self
            .activities
            .following()
            .into_iter()
            .find(|f| f.0 == activity)
        else {
            return;
        };
        let Some(m) = self
            .activities
            .everyone(activity)
            .and_then(|ms| ms.iter().find(|m| m.body == follower).cloned())
        else {
            return;
        };
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        let ask = Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        if let Err(r) = self.activities.leave(
            &mut tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            ask,
            follower,
            activity,
        ) {
            eprintln!("worldd: {}'s follow did not end: {r}", show(follower));
        }
        self.collect(None);
    }

    /// The crew whose load `body` carries (#5373, T3.2): from the lift (or the take) until the load rests, its landing
    /// being judged included (#9477: a carrier that walked off then left it up with nobody under it), and while its part
    /// is on a seating's track or waits for its commit.
    fn loaded_crew(&self, body: Id) -> Option<Id> {
        let a = self.activities.holder(body)?;
        let loaded = self.carries.contains_key(&a)
            || self.riding.iter().any(|(r, _)| *r == a)
            || self.carry_landings.contains_key(&a)
            || self.taking.contains_key(&a)
            || self.asm.as_ref().is_some_and(|s| s.busy(a));
        loaded.then_some(a)
    }

    /// Tells the bodies which of them carry a load with their crew (#8641): their walks keep the engine's own pace
    /// ([`crate::bodies::Bodies::pace`]), which is what [`CREW_PACE`] and the room a carry asks for are reckoned for.
    /// Before every walk a tick starts. A world that goes at the engine's own paces is told nothing: there it makes no
    /// difference.
    pub(crate) fn tell_laden(&self, b: &mut crate::bodies::Bodies) {
        if !b.own_paces() {
            return;
        }
        let members = (self.activities.memberships()).flat_map(|(.., m)| m.iter().map(|m| m.body));
        b.laden = members.filter(|m| self.loaded_crew(*m).is_some()).collect();
    }

    /// #7773: what an intent of `body` (`verb` at `target`) is refused while it holds a part or a load with no claims,
    /// a restart having not given them back: nothing else would stop its walk or its hands, and the part would stand
    /// held by nobody. The crew's own verbs at it, a decline, any `activity:leave` and speech are taken, as
    /// [`Engine::bound`] takes them of a loaded carrier. The part's last holder cannot leave (B18), so the refusal names
    /// what it can do: be relieved by one who joins (the world lets it go then, [`Engine::withdraw_members`]), or lay the
    /// part down.
    fn bound_unclaimed(
        &self,
        live: &Tree,
        body: Id,
        verb: &str,
        target: Option<Id>,
    ) -> Option<Refusal> {
        let a = self.activities.unclaimed_in(body)?;
        let load = crate::assembly::in_slot(live, a, sim::activity::carry::SLOT);
        let held = load.or_else(|| self.opened_on(live, a))?;
        match Verb::of(verb) {
            Some(Verb::Leave | Verb::Decline) => return None,
            Some(v) if target == Some(a) && v.of_crew() => return None,
            _ => {}
        }
        let (who, crew, part) = (show(body), show(a), show(held));
        // `; next: ` keeps the step whole where an answer's words are cut (`replica::intents::answer_detail`).
        let next = if load.is_some() {
            format!("wait, the world sets it down and lets {who} go")
        } else {
            format!(
                "another Soul joins (activity:join {crew}) and {who} is let go, or part:unseat {crew} {part} lays it down \
                 where there is room"
            )
        };
        Some(refusal(
            "in-a-crew",
            format!(
                "{who} holds {part} with crew {crew}, its hold not whole since a restart; next: {next}"
            ),
        ))
    }

    /// Bound while loaded (#5373, T3.2, Gene 28 Nov): what an intent of `body` (`verb` at `target`, `params`) is
    /// refused, if it is. While `body` carries a load with its crew, a walk that does not name that crew (walk
    /// parameter [`CREW_WALK`]) and any act that is not the crew's own are refused `in-a-crew`, try `leave`: the
    /// crew's own verbs (`carry:*`, `part:*` at it), a decline and any `activity:leave` are taken, as speech is
    /// (answered before it reaches here). With the crew's goal (`F_GOAL`), a member who is not its opener may only walk
    /// it to within the load's length and [`GOAL_NEAR`] of the goal's slot. Only a lifted load is walked: while its
    /// part is taken up, set in or lowered, the crew waits. A Soul's own standing order (a follow, a queue) is an act
    /// of its own. Before the lift nothing is bound. The leave the refusal offers is the world's own: while a part is
    /// set in or turned it waits too (`crew.setting-in`, `raise.under-way`).
    pub fn bound(
        &self,
        live: &Tree,
        body: Id,
        verb: &str,
        target: Option<Id>,
        params: &BTreeMap<u64, Value>,
    ) -> Option<Refusal> {
        if let Some(r) = self.bound_unclaimed(live, body, verb, target) {
            return Some(r);
        }
        let named = params.get(&CREW_WALK).and_then(|v| read_id(v).ok());
        // #5665: the world set the crew's load down (a restart), so a walk that still names the crew carries nothing:
        // it is refused, never walked as its Soul's own, whenever it comes.
        let set_down = |a: Id| {
            self.set_down
                .contains(&a)
                .then(|| set_down_of(live, a))
                .flatten()
                .map(|(load, why)| format!("{} was set down by the world ({why})", show(load)))
        };
        let Some(a) = self.loaded_crew(body) else {
            let a = named.filter(|a| self.member(*a, body))?;
            if replica::move_check::form(verb) != Some("walk") {
                return None;
            }
            let said = set_down(a)?;
            return Some(refusal(
                "crew.load-set-down",
                format!(
                    "{said}, so a walk naming crew {} carries nothing and is not taken; try: activity:leave {} \
                     (then walk on your own), or lift it again with the crew",
                    show(a),
                    show(a)
                ),
            ));
        };
        let load = self
            .carries
            .get(&a)
            .map(|c| c.board)
            .or_else(|| crate::assembly::in_slot(live, a, sim::activity::carry::SLOT));
        let what = load.map_or_else(|| "its part".to_owned(), show);
        let bound = |why: String| {
            refusal(
                "in-a-crew",
                format!(
                    "{} carries {what} with crew {}: {why}; try: activity:leave {} (its load is set down where it is)",
                    show(body),
                    show(a),
                    show(a)
                ),
            )
        };
        match Verb::of(verb) {
            Some(Verb::Leave | Verb::Decline) => return None,
            Some(v) if target == Some(a) && v.of_crew() => return None,
            Some(_) => return Some(bound("only the crew's own steps are taken".into())),
            None => {}
        }
        if replica::move_check::form(verb) != Some("walk") {
            return Some(bound(format!("{verb} is not one of the crew's steps")));
        }
        let marked = match params.get(&CREW_WALK) {
            Some(v) => read_id(v).ok(),
            None => None,
        };
        if marked != Some(a) {
            return Some(bound(format!(
                "a walk with the crew names it (walk parameter {CREW_WALK}: `carry to {}`)",
                show(a)
            )));
        }
        if let Some(why) = self.restart_holds(a) {
            return Some(bound(why));
        }
        // #9719: with too few left to carry it on it would stay behind. Nobody joins a crew whose load is up, so what
        // is left to them is to let go: taken at once where no place near takes it, else as soon as that is known.
        if self.without_ground(a) && !self.carries_on(a) {
            return Some(refusal(
                "in-a-crew",
                format!(
                    "{} carries {what} with crew {}: no ground near is found to set it down on, and those left in the \
                     crew cannot carry it on, so this walk is not taken; try: activity:leave {} (you are free then, \
                     and it stays where it is held)",
                    show(body),
                    show(a),
                    show(a)
                ),
            ));
        }
        if self.carries.get(&a).is_none_or(Carry::lowering) {
            // #5665: a load the world is setting down is said so; a part on another track (an assembly's step) keeps
            // main's words.
            if self.carries.get(&a).is_some_and(Carry::lowering)
                && let Some(said) = set_down(a)
            {
                return Some(bound(format!(
                    "{said} and is on its way down, so this walk is not taken"
                )));
            }
            return Some(bound(
                "its part is on its way into or out of its carriers' hands: wait until it is held or down".into(),
            ));
        }
        // With a goal, one who is not the opener walks the crew only to it; the opener may go round anything.
        let opener = self.activities.joined(a).first().copied();
        if opener != Some(body)
            && let Some((bay, slot)) = goal_of(live, a)
        {
            let near = self.goal_near(live, a, bay, slot, target, params.get(&1));
            if near.is_none_or(|ok| !ok) {
                return Some(bound(format!(
                    "its goal is slot {slot} of {}: one who did not open the crew walks it only to within the \
                     load's length and {} m of that slot",
                    show(bay),
                    GOAL_NEAR / 1_000_000
                )));
            }
        }
        None
    }

    /// Walk intent `id` of `body`, taken (#5373): kept until it starts when it names the crew whose lifted load `body`
    /// carries ([`Engine::bound`] admitted it), to lead that crew ([`Engine::crew_walks`], [`Engine::walked`]).
    pub fn mark_walk(&mut self, id: Id, body: Id, params: &BTreeMap<u64, Value>) {
        let named = params.get(&CREW_WALK).and_then(|v| read_id(v).ok());
        if let Some(a) = self.loaded_crew(body).filter(|a| named == Some(*a)) {
            self.marked.insert(id, a);
        }
    }

    /// Whether `body` takes part in a live activity now (#7427): a member of one, or a holder in the holds one keeps on
    /// its node ([`holds_on`]), between moves too. A change to its build waits until it has left.
    pub fn takes_part(&self, live: &Tree, body: Id) -> bool {
        self.activities
            .memberships()
            .any(|(_, _, m)| m.iter().any(|m| m.body == body))
            || self
                .activities
                .ids()
                .into_iter()
                .any(|a| holds_on(live, a).is_some_and(|h| h.holds.iter().any(|h| h.body == body)))
    }

    /// Whether `body` is a member of `activity` now.
    fn member(&self, activity: Id, body: Id) -> bool {
        self.activities
            .everyone(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == body))
    }

    /// Whether walk parameter 1 `point` at `target` ends within the load's length and [`GOAL_NEAR`] of slot `slot` of
    /// `bay`, on crew `a`'s ground's plan; None when either cannot be placed there.
    fn goal_near(
        &self,
        live: &Tree,
        a: Id,
        bay: Id,
        slot: u64,
        target: Option<Id>,
        point: Option<&Value>,
    ) -> Option<bool> {
        let ground = self.carries.get(&a).map(|c| c.ground).or_else(|| {
            live.handle(a)
                .and_then(|h| live.node(h))
                .and_then(|n| n.parent())
        })?;
        let gh = live.handle(ground)?;
        let at = sim::ground::scene::slot_points(live, live.handle(bay)?, gh)
            .ok()?
            .into_iter()
            .find(|(n, _)| *n == slot)?
            .1;
        let p = param_point(&BTreeMap::from([(1, point?.clone())]), 1, "walk").ok()??;
        let x = sim::ground::scene::xform_to(live, live.handle(target?)?, gh).ok()?;
        let p = x.point(p).ok()?;
        let length = self.carries.get(&a).map_or(0, |c| 2 * c.load.half_length);
        let (dx, dz) = (i128::from(p.x - at.x), i128::from(p.z - at.z));
        Some(dx * dx + dz * dz <= i128::from(length + GOAL_NEAR).pow(2))
    }

    /// #7181: where crew walk `intent` of `body` (on `node`, to `goal`, µm) goes, when it leads a lifted load and the
    /// last metre ([`BEYOND_NEAR`]) of an end carrier's straight way to its place in the crew where the walk ends is not
    /// ground it may stand on (it passes a body's room round a post beside where the part goes, say). Both ends then go the same
    /// distance beyond their places, each on its own line from its hold, the least at which each one's straight way
    /// there is ground and it reaches its hold ([`crate::assembly::step_beyond`], as a set-in's carrier is stepped): the
    /// crew's node, between its ends, still goes where the walk takes it. Each end is judged with the crew where the walk
    /// ends: its node moved as `body`'s walk moves it, not turned. How far is kept for the walk ([`Led::out`]), so every
    /// carrier keeps its place from it; the walk's own goal, beyond its place, is returned. None leaves the walk as it
    /// was asked: one that turns its crew (its heading named, not asked here), leads no lifted load, or whose ends walk
    /// to their places where they may, or not within reach beyond them either. When `body` is a side carrier, its own
    /// goal is left as asked (None) while both ends still go beyond their places on its walk.
    #[allow(clippy::too_many_arguments)]
    pub fn crew_walk_goal(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &Slots,
        town: &sim::walk::town::Town,
        intent: Id,
        body: Id,
        node: Id,
        goal: Vec3,
    ) -> Option<Vec3> {
        let a = *self.marked.get(&intent)?;
        // A walk that turns its crew (to a pose of its lift's way, say) is judged where it turns, not here.
        if self.turn_of(a, body, Some((node, goal)), None).is_some() {
            return None;
        }
        let carry = self
            .carries
            .get(&a)
            .filter(|k| k.ground == node && !k.lowering() && !k.lifting())?;
        let (at, turn) = carry.track.last().map(|(_, p, q)| (*p, *q))?;
        let members = self.activities.members(a)?;
        // #7315: each end's place where the walk ends is measured from the carry's own span about the walker's goal, as
        // its keepers' places are ([`crew_place`]), and the crew's node from those places as the carry holds it
        // ([`Carry::node_at`], off its carriers' middle after a take, #6152), never from where the walker and the ends
        // stand now: after a walk that took them beyond, they stand beyond already, and the next walk in would put the
        // node, and every place and hold judged from it, that much off.
        let (fe, be) = carry.ends().ok()??;
        let heading = [fe[0] - be[0], fe[1] - be[1]];
        if heading == [0, 0] {
            return None;
        }
        let leader = members.iter().position(|m| m.body == body)?;
        let lead = crew_place(carry, leader, body, 0)?;
        // Each member's place where the walk ends, its ends `out` beyond theirs.
        let place_at = |k: usize, e: &crate::assembly::Carrier, out: i64| -> Option<Vec3> {
            let own = crew_place(carry, k, e.body, out)?;
            let d = on_plan([own[0] - lead[0], own[1] - lead[1]], heading);
            Some(Vec3::new(goal.x + d[0], e.feet.y, goal.z + d[1]))
        };
        let place_of = |k: usize, e: &crate::assembly::Carrier| place_at(k, e, 0);
        let holds = holds_on(live, a)?;
        let carriers = self.reaches_of(live, c, slots, a, &holds);
        let ends = [members.first()?.body, members.get(1)?.body]
            .map(|e| carriers.iter().find(|x| x.body == e).copied());
        let [Some(front), Some(back)] = ends else {
            return None;
        };
        let to = {
            let n = carry
                .node_at(place_of(0, &front)?, place_of(1, &back)?)
                .ok()?
                .0;
            Vec3::new(n.x, at.y, n.z)
        };
        // Each end at its place where the walk ends, and the point `least` or more beyond it (within a step of
        // `least`) whose straight way from where it stands is ground and from which it reaches its hold.
        let beyond = |k: usize, e: &crate::assembly::Carrier, least: i64| -> Option<(i64, Vec3)> {
            let place = place_of(k, e)?;
            // Its straight way, as a set-in's carrier's is judged (a way bent round a body's room bends the node), over
            // its last [`BEYOND_NEAR`]: what it passes farther back is the walk's own way round.
            let ground = |p: Vec3| {
                let from = apart(e.feet, p);
                let near = if from > BEYOND_NEAR {
                    let t = |u: i64, v: i64| {
                        v + (i128::from(u - v) * i128::from(BEYOND_NEAR) / i128::from(from)) as i64
                    };
                    Vec3::new(t(e.feet.x, p.x), p.y, t(e.feet.z, p.z))
                } else {
                    e.feet
                };
                way_is_ground(c, town, node, e.body, near, p)
            };
            if least == 0 && ground(place) {
                return Some((0, place));
            }
            let moved = crate::assembly::Carrier { feet: place, ..*e };
            let far = |p: Vec3| apart(place, p) + STEP_EVEN >= least && ground(p);
            let p = crate::assembly::step_beyond(&moved, (to, turn), place, &far)?;
            Some((apart(place, p), p))
        };
        // #7576: how far beyond their places the ends stand as the walk begins: what the last walk took them out to, not
        // how far apart their feet stand now (a crew stretched by an end held up is not beyond its places).
        let from = self.led.get(&a).map_or(0, |l| l.out);
        let (mut f, mut k) = (beyond(0, &front, 0)?, beyond(1, &back, 0)?);
        if (f.0, k.0) == (0, 0) {
            if from == 0 {
                return None;
            }
            // Ends that start beyond come back in to their places only on a straight way that is ground: the keepers
            // ease each end from where it stands to its place at the goal by the share of the way walked, a straight
            // line behind a leader walking straight. Else each keeps the least offset, at most where it stands, whose
            // way is: beside what it passes, as far beyond as it already is, until a later walk from open ground.
            let clear = |out: i64| {
                [(0, &front), (1, &back)].into_iter().all(|(n, e)| {
                    place_at(n, e, out)
                        .is_some_and(|p| way_is_ground(c, town, node, e.body, e.feet, p))
                })
            };
            let out = least_clear(from, clear);
            self.outs.insert(intent, (from, out));
            if out == 0 {
                return None;
            }
            // The walker's own goal: its place, that far beyond, when it is an end.
            let (n, e) = if body == front.body {
                (0, &front)
            } else if body == back.body {
                (1, &back)
            } else {
                return None;
            };
            return place_at(n, e, out).map(|p| Vec3::new(p.x, goal.y, p.z));
        }
        // The farther of the two, for both: each is tried again from it until they agree.
        for _ in 0..4 {
            if (f.0 - k.0).abs() <= STEP_EVEN {
                self.outs.insert(intent, (from, f.0.max(k.0)));
                let own = if body == front.body { f.1 } else { k.1 };
                return (body == front.body || body == back.body)
                    .then_some(Vec3::new(own.x, goal.y, own.z));
            }
            let least = f.0.max(k.0);
            (f, k) = (beyond(0, &front, least)?, beyond(1, &back, least)?);
        }
        None
    }

    /// Of the walks starting now, `asks` (intent, body), those that name a crew already walking (#5373, T3.4): a crew
    /// walk is going when its leader still walks it (`moving`, a body's walk now), or an earlier walk of these leads
    /// it. Each is answered "already done" (`souls:already-done`, why `carry:walk`, written now, caused by its intent)
    /// and does not start: its walker keeps its place with the crew. The leader's own new walk replaces its last.
    pub fn crew_walks(
        &mut self,
        live: &Tree,
        asks: &[(Id, Id, Id)],
        moving: impl Fn(Id) -> Option<Id>,
        now: Micros,
    ) -> Vec<Id> {
        self.marked
            .retain(|_, a| self.activities.members(*a).is_some());
        // #7181: what a walk that never started kept for its ends goes with it.
        let marked = &self.marked;
        self.outs.retain(|id, _| marked.contains_key(id));
        let mut leading: BTreeMap<Id, Id> = self
            .led
            .iter()
            .filter(|(a, l)| moving(l.front) == Some(l.walk) && self.member(**a, l.front))
            .map(|(a, l)| (*a, l.front))
            .collect();
        let mut done = Vec::new();
        let mut tree = None;
        for &(id, body, soul) in asks {
            let Some(&a) = self.marked.get(&id) else {
                continue;
            };
            // One who left the crew since leads nothing.
            if !self.member(a, body) {
                self.marked.remove(&id);
                continue;
            }
            match leading.get(&a) {
                Some(l) if *l != body => {}
                _ => {
                    leading.insert(a, body);
                    continue;
                }
            }
            self.marked.remove(&id);
            let tr = tree.get_or_insert_with(|| live.frozen());
            let load = self.carries.get(&a).map_or(a, |c| c.board);
            self.activities.next = tr.next();
            let by = (now, Actor::Soul(soul), Cause::Intent(id));
            match self
                .activities
                .load_word(tr, a, load, "souls:already-done", "carry:walk", by)
            {
                Ok(()) => done.push(id),
                Err(r) => eprintln!("worldd: {}'s walk was not answered: {r}", show(body)),
            }
        }
        self.collect(None);
        done
    }

    /// `body`'s own agent has begun something that is no word ([`Activities::begins_itself`], #12188).
    pub fn begins_itself(&mut self, body: Id) {
        self.activities.begins_itself(body);
    }

    /// A move `body` started for `intent` (a walk, a sit) at `now` (0.134 T2): if `body` holds hands, or dances on the
    /// beat (T3), it leaves that activity as `activity:leave` does, and both hands come free. Its entries wait in [`Engine::out`].
    /// The walk of a hold's leader (0.135 R1: the first of the two to walk) leads instead: the other walks beside it.
    /// A sit or a lie (`walk` false) never leads: by either member, it lets go.
    /// `goal`, for a walk: the node it goes to and its point there; `heading`, the walk's parameter 3 (moving-group
    /// rule 3: a carry's heading at the goal, from its back toward its front).
    #[allow(clippy::too_many_arguments)]
    pub fn walked(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        body: Id,
        intent: Id,
        now: Micros,
        walk: bool,
        goal: Option<(Id, Vec3)>,
        heading: Option<[i64; 2]>,
    ) {
        // Carrying together (moving-group rule 3): a walk that names a lifted carry's crew (#5373, whoever sent it;
        // else its front's) leads the crew, turning it when the walk names the carry's heading at its goal or goes to
        // a pose of the way the lift found.
        let crew = self.marked.remove(&intent).filter(|a| {
            self.carries.get(a).is_some_and(|c| !c.lowering()) && self.member(*a, body)
        });
        if walk && let Some(a) = crew.or_else(|| self.front_of(body)) {
            // #7408: a carry kept as its landing was judged, or refused, goes on held with its crew's walk: nothing
            // rests where it would cut a Soul off, and the crew can always move on.
            // #9719: so does one no ground was found for: its crew carries it to some.
            if self.no_break_off(a) || self.without_ground(a) && self.carries_on(a) {
                self.kept.remove(&a);
                self.waiting_said.remove(&a);
                self.load_said.remove(&a);
            }
            let turn = self.turn_of(a, body, goal, heading);
            let from = self.off(&*c, live, a, Some(body)).map_or(0, |o| o.over);
            // One crew can walk under the same join more than once.
            // Nothing that stopped a previous walk applies to this one.
            self.held_by.remove(&a);
            self.held_over.remove(&a);
            self.led.insert(
                a,
                Led {
                    front: body,
                    walk: intent,
                    turn,
                    from,
                    // #5571: only a goal on the carry's own ground is a point on its plan.
                    goal: goal
                        .filter(|(n, _)| self.carries.get(&a).is_some_and(|c| c.ground == *n))
                        .map(|(_, g)| g),
                    out: self.outs.get(&intent).map_or(0, |o| o.1),
                    out_from: self.outs.remove(&intent).map_or(0, |o| o.0),
                },
            );
            return;
        }
        if walk && self.activities.lead(&self.moves, body) {
            return;
        }
        let Some(activity) = self.activities.walk_leaves(&self.moves, body) else {
            return;
        };
        let Some(soul) = self
            .activities
            .everyone(activity)
            .and_then(|m| m.iter().find(|m| m.body == body))
            .map(|m| m.soul)
        else {
            return;
        };
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        let ask = Ask {
            soul,
            intent,
            at: now,
        };
        if let Err(r) = self.activities.leave(
            &mut tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            ask,
            body,
            activity,
        ) {
            eprintln!("worldd: {}'s walk did not let go: {r}", show(body));
        }
        self.collect(Some((intent, soul)));
    }

    /// The places still to take (0.135 G3, `sim::activity::places`), each activity's frame set from where its members
    /// stand in `c`, on their node (`sim::index::place_of`): `(activity, body, Soul, node, point, facing)`. `moving`
    /// are the bodies a skill runs on: every other body, carried by none, is at rest where it stands, as the spot
    /// tables have it, and a shape that closes up after a leave is laid clear of those that are not its members
    /// (#7111), where `town` says its members can stand and reach. A body whose only walk is a place walk of that
    /// activity (`place_walks`, by activity and body) has left it on its way: that walk ends where it stands this
    /// pass (`Bodies::take_places`), so it is at rest there too.
    pub fn pending_places(
        &mut self,
        c: &Controller,
        moving: &BTreeSet<Id>,
        place_walks: &BTreeSet<(Id, Id)>,
        town: &mut sim::walk::town::Town,
    ) -> Vec<(Id, Id, Id, Id, Vec3, replica::pose::Quat)> {
        let size = |b: Id| {
            c.build(b)
                .map_or(replica::kinds::sizes::Size::Standard, |x| x.size)
        };
        let (town, library) = (std::cell::RefCell::new(town), &self.library);
        self.activities.pending_places(
            |b| {
                c.body(b)
                    .map(|m| (sim::index::place_of(m).0, m.pose.position))
            },
            size,
            |activity, node| {
                c.bodies()
                    .filter(|m| {
                        (!moving.contains(&m.id) || place_walks.contains(&(activity, m.id)))
                            && !c.carried(m.id)
                            && sim::index::place_of(m).0 == node
                    })
                    .map(|m| (m.id, m.pose.position, size(m.id)))
                    .collect()
            },
            |body, node, p| {
                let Some(from) = c
                    .body(body)
                    .map(|m| (sim::index::place_of(m).0, m.pose.position))
                else {
                    return false;
                };
                town.borrow_mut()
                    .view_for(body)
                    .is_ok_and(|v| v.stand_reached(node, p, from).is_some())
            },
            // #11932: the frame's node is the one every member stands on.
            |body, _, p, middle| {
                c.body(body)
                    .is_some_and(|m| town.borrow().leads_from(m, p, middle))
            },
            |kind| step_of(library, kind),
        )
    }

    /// Members whose taking of their places has ended (0.135 G3, [`crate::bodies::Taken`]), by (activity, body):
    /// placed, or left off their places where they stand (#7044), which face their activity's middle as any member
    /// left where it stands does. An activity's moves begin once every member's taking has ended, at `now` on a copy
    /// of `live`. Its entries wait in [`Engine::out`].
    pub fn placed(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        taken: &crate::bodies::Taken,
        now: Micros,
    ) {
        for &(a, b) in &taken.off {
            self.activities.left_off(a, b);
        }
        // #11347: one with no place to go to (its partner sits, or it stands too far off) is left by
        // `pending_places` itself and is not in `taken`. Its activity's moves begin now all the same.
        let left = self.activities.any_left();
        // #423: one left where it stands turns to its activity's middle now.
        self.face_middles(live, c, now);
        if taken.placed.is_empty() && !left {
            return;
        }
        for &(a, b) in &taken.placed {
            self.activities.placed(a, b);
        }
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        self.begin_moves(&mut tree, c, now);
        self.collect(None);
    }

    /// Every follow running (0.135 G2): its activity, the leader's body, the follower's body and Soul, and the width
    /// of a place beside the leader (R1, hand in hand).
    pub fn following(&self) -> Vec<(Id, Id, Id, Id, Option<i64>)> {
        self.activities.following()
    }

    /// The lifted carry whose front is `body`, if any: the first member of a carry being sampled.
    fn front_of(&self, body: Id) -> Option<Id> {
        // A carry on its way down (#5067) leads nobody.
        let carried = self.carries.iter().filter(|(_, c)| !c.lowering());
        carried.map(|(a, _)| *a).find(|a| {
            self.activities
                .members(*a)
                .and_then(|m| m.first())
                .is_some_and(|m| m.body == body)
        })
    }

    /// Every member of a live crew on `live` (#5605): the spot tables keep no rest room from a place one of them holds.
    /// Two Souls walking hand in hand (0.135 R1) count as one: each keeps its place beside the other.
    pub fn crew_bodies(&self, live: &Tree) -> BTreeSet<Id> {
        let mut out: BTreeSet<Id> = self
            .activities
            .ids()
            .into_iter()
            .filter(|a| self.is_crew(live, *a))
            .filter_map(|a| self.activities.everyone(a))
            .flat_map(|m| m.iter().map(|m| m.body))
            .collect();
        for (_, leader, follower, _, beside) in self.following() {
            if beside.is_some() {
                out.extend([leader, follower]);
            }
        }
        out
    }

    /// The loose load a walk to `at` on `node` is to a place of (#5605): a part of a load's kind lying on `node` whose
    /// outline on the plan holds `at` once widened by where its carriers stand (its ends [`sim::activity::carry::REACH`]
    /// or [`sim::activity::carry::END_CLEAR`] beyond it, its sides [`sim::activity::carry::SIDE_REACH`] off it) and a
    /// walk's [`crate::assembly::PLACED`]; of several, the one whose middle is nearest. The spot tables keep no room
    /// between two places of one thing, as its def spaced them.
    pub fn place_of(&self, live: &Tree, node: Id, at: Vec3) -> Option<Id> {
        use sim::activity::carry::{END_CLEAR, REACH, SIDE_REACH};
        if self.loads.is_empty() {
            return None;
        }
        let placed = i128::from(crate::assembly::PLACED);
        let children = live.children(live.handle(node)?)?;
        children
            .iter()
            .filter_map(|&c| {
                let n = live.node(c)?;
                let load = self.loads.for_kind(n.kind().as_str())?;
                let p = n.place()?;
                let m = p.orientation.rotate(load.middle).ok()?;
                let d = [
                    i128::from(at.x - p.position.x - m.x),
                    i128::from(at.z - p.position.z - m.z),
                ];
                let far = d[0] * d[0] + d[1] * d[1];
                let near = match load.lies_along(p.orientation).ok()? {
                    Some(a) => {
                        let a = [i128::from(a[0]), i128::from(a[1])];
                        let l = (a[0] * a[0] + a[1] * a[1]).isqrt().max(1);
                        let along = (d[0] * a[0] + d[1] * a[1]).abs() / l;
                        let across = (d[1] * a[0] - d[0] * a[1]).abs() / l;
                        along <= i128::from(load.half_length + REACH.max(END_CLEAR)) + placed
                            && across <= i128::from(load.half_width + SIDE_REACH) + placed
                    }
                    None => far.isqrt() <= i128::from(load.half_length + REACH) + placed,
                };
                near.then(|| (far, n.id()))
            })
            .min()
            .map(|(_, id)| id)
    }

    /// Each load being carried, where its carry's last sample has it, as walkers keep apart from it (moving-group rule
    /// 3, [`sim::host::Carried`]): its outline as it is held, between its ends along the carry, at its carriers' feet,
    /// moving at its last two samples' pace; seen by every walker but its own carriers.
    pub fn carried_loads(&self, tree: &Tree, c: &Controller) -> Vec<sim::host::Carried> {
        let mut out = Vec::new();
        // #7353: a load lowered and waiting for its landing's commit rests where it is: walkers keep off it as off a
        // held one, so nobody walks through it before it is written (or while its landing waits).
        for (a, carry) in self.active_and_pending() {
            let Ok((plan, _)) = carry.load.as_held() else {
                continue;
            };
            // A restart can retain a supported load without its old movement history.
            // Give the route the same stationary obstacle as joint admission.
            let sample = carry.track.last().copied().or_else(|| {
                let (p, q) = carry
                    .staged
                    .map(|s| s.sample)
                    .or_else(|| carry.hoist.map(|h| h.at))
                    .or_else(|| self.kept.get(a)?.1.map(|(pose, _)| pose))?;
                Some((0, p, q))
            });
            let Some((t1, c1, q1)) = sample else {
                continue;
            };
            // A recovered load has no carrier span. Its node still gives the
            // direction of the held plan. Keep the ordinary moving samples intact.
            let (mid, d) = match carry.ends() {
                Ok(Some((f, b))) if f != b => (
                    [(f[0] + b[0]) / 2, (f[1] + b[1]) / 2],
                    [f[0] - b[0], f[1] - b[1]],
                ),
                _ => {
                    let (p, q) = carry.staged.map(|s| s.node).unwrap_or((c1, q1));
                    let Ok(v) = q.rotate(Vec3::new(1 << 20, 0, 0)) else {
                        continue;
                    };
                    ([p.x, p.z], [v.x, v.z])
                }
            };
            let l = (i128::from(d[0]).pow(2) + i128::from(d[1]).pow(2)).isqrt();
            if l == 0 {
                continue;
            }
            let h = |v: i64| {
                i64::try_from(i128::from(v) * i128::from(plan.half_length) / l).unwrap_or(0)
            };
            let ends = (
                [mid[0] + h(d[0]), mid[1] + h(d[1])],
                [mid[0] - h(d[0]), mid[1] - h(d[1])],
            );
            let velocity = match carry
                .track
                .len()
                .checked_sub(2)
                .and_then(|k| carry.track.get(k))
            {
                Some(&(t0, c0, _)) if t1 > t0 && !self.kept.contains_key(a) => {
                    let v = |a: i64, b: i64| {
                        i64::try_from(i128::from(b - a) * 1_000_000 / i128::from(t1 - t0))
                            .unwrap_or(0)
                    };
                    Vec3::new(v(c0.x, c1.x), 0, v(c0.z, c1.z))
                }
                _ => Vec3::ZERO,
            };
            let carriers: Vec<_> = self.walk_carriers(carry, c).collect();
            let outline = (|| {
                let (p, q) = carry
                    .staged
                    .map(|s| s.sample)
                    .or_else(|| carry.hoist.map(|h| h.at))
                    .unwrap_or((c1, q1));
                let (ring, mut band) = held_outline(tree, (*a, carry.board), &carry.load, (p, q))?;
                // Once the load is above its landing the approach sees the
                // remaining descent, even before the underside reaches it.
                if let Some(h) = carry.hoist.filter(|_| carry.lowering())
                    && (p.x, p.z) == (h.to.0.x, h.to.0.z)
                {
                    band[0] = band[0].min(h.floor);
                }
                Some((ring, band))
            })();
            let (ends, width) = match outline {
                Some((ring, _))
                    if velocity == Vec3::ZERO
                        && still_askew(
                            tree,
                            carry,
                            (c1, q1),
                            self.kept.get(a).and_then(|k| k.1),
                        )
                        // walk_carriers omits missing bodies. Do not infer
                        // a stationary crew from an incomplete record.
                        && carriers.len() == 2 + carry.sides.len()
                        && carriers.len() as u64 >= carry.load.crew
                        && self.activities.members(*a).is_some_and(|members| members.len()==carriers.len())
                        && carriers
                            .iter()
                            .all(|&id| c.body(id).is_some_and(|b| b.linear == Vec3::ZERO)) =>
                {
                    material_ends(ring)
                }
                _ => (ends, plan.half_width),
            };
            let mut visible = sim::host::Carried::new(
                carry.board,
                carry.ground,
                ends,
                width,
                c1.y - carry.load.carried,
                velocity,
                carriers,
            );
            visible.outline = outline;
            out.push(visible);
        }
        // #8776: a part being set in, or on its way back from it, is still in its crew's hands, at the pose the step's
        // own check keeps occupied ([`CarryJoint`]). A put that a body in the way turns back is asked again and again:
        // were the part left out while each try lasts, a walker going round the crew would head back at it on every
        // try. It is told as standing: a set-in goes slowly, and the way round is found anew each tick. Its points are
        // its own outline's: a part held across its carriers' line has bounds that reach over a body beside it.
        // A part whose way back is stopped is left out: the body it waits for stands nearer than a walker keeps from
        // a load, and has to be free to walk off. The step's check still keeps every walker outside its crew out of it.
        for (key, s) in self.asm.iter().flat_map(|asm| asm.fitting()) {
            let Some((load, ..)) = self.set_held.get(&key).filter(|_| !s.stopped()) else {
                continue;
            };
            let Some(outline) = held_outline(tree, (key, s.part), load, s.checked.1) else {
                continue;
            };
            let (ends, width) = material_ends(outline.0);
            let mut visible = sim::host::Carried::new(
                s.part,
                s.ground,
                ends,
                width,
                s.checked.1.0.y - load.carried,
                Vec3::ZERO,
                s.workers()
                    .into_iter()
                    .filter(|&id| c.body(id).is_some())
                    .collect(),
            );
            visible.outline = Some(outline);
            out.push(visible);
        }
        out
    }

    // A required side can remain recorded on a kept or lowering load
    // after leaving the activity. Only its current holders get right of way.
    fn walk_carriers<'a>(
        &'a self,
        carry: &'a Carry,
        c: &'a Controller,
    ) -> impl Iterator<Item = Id> + Clone + 'a {
        self.activities
            .members(carry.activity)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(move |(i, m)| *i < 2 || carry.sides.iter().any(|s| s.0 == m.body))
            .map(|(_, m)| m.body)
            .filter(move |&id| c.body(id).is_some())
    }

    /// Where carry `a`'s front walk to `goal` turns its crew (moving-group rule 3): the goal on its ground's plan and
    /// the carry's heading there, `heading` when the walk names one (not zero), else the heading of a pose of the
    /// carry's way (0.135 R2) whose leader's own end (`lead`'s: the front's point for the front, the back's for the
    /// back, #5791) is within [`WAY_POSE_NEAR`] of the goal: of several, the one turned least from the carry's heading
    /// now (the next pose of a way differs by one move). A named heading more than a quarter turn from the carry's now
    /// is a quarter turn, on its side: a crew turns at most that much in one walk. None for a walk to another node, or
    /// one that names no heading and goes to no pose of a way (a side's walk goes to none): the crew moves without
    /// turning.
    fn turn_of(
        &self,
        a: Id,
        lead: Id,
        goal: Option<(Id, Vec3)>,
        heading: Option<[i64; 2]>,
    ) -> Option<([i64; 2], [i64; 2])> {
        let carry = self.carries.get(&a)?;
        let (node, p) = goal?;
        if node != carry.ground {
            return None;
        }
        let at = [p.x, p.z];
        let now = carry
            .ends()
            .ok()
            .flatten()
            .map(|(f, b)| [i128::from(f[0] - b[0]), i128::from(f[1] - b[1])])?;
        if let Some(h) = heading.filter(|h| {
            *h != [0, 0]
                && h.iter()
                    .all(|c| c.unsigned_abs() <= HEADING_MOST.unsigned_abs())
        }) {
            // At most a quarter turn a walk: a heading farther round is turned square across the load, on its side.
            let (x, z) = (i128::from(h[0]), i128::from(h[1]));
            if x * now[0] + z * now[1] < 0 {
                let side = if now[0] * z - now[1] * x >= 0 { 1 } else { -1 };
                let c = |v: i128| i64::try_from(v).unwrap_or(0);
                return Some((at, [c(-now[1] * side), c(now[0] * side)]));
            }
            return Some((at, h));
        }
        // #5791: a back's walk to its own point of a pose is matched there, never by another pose's front point.
        let back = match self
            .activities
            .members(a)
            .and_then(|m| m.iter().position(|m| m.body == lead))
        {
            Some(0) => false,
            Some(1) => true,
            _ => return None,
        };
        let unit = |v: [i128; 2]| (v[0] * v[0] + v[1] * v[1]).isqrt().max(1);
        carry
            .way
            .iter()
            .filter(|(f, b)| {
                let end = if back { b } else { f };
                f != b
                    && (i128::from(end[0] - at[0]).pow(2) + i128::from(end[1] - at[1]).pow(2))
                        <= i128::from(WAY_POSE_NEAR).pow(2)
            })
            .map(|(f, b)| [f[0] - b[0], f[1] - b[1]])
            .max_by_key(|h| {
                let v = [i128::from(h[0]), i128::from(h[1])];
                (v[0] * now[0] + v[1] * now[1]) * 1_000_000 / (unit(v) * unit(now))
            })
            .map(|h| (at, h))
    }

    /// Carrying together (`v2/docs/moving-group.md` rule 3): every carrier of a lifted carry whose front has walked,
    /// but the front, that keeps a place from it ([`Keeps`]): the back `span` behind the front, each side at its place
    /// from the carry's middle at the lift or take ([`Carry::sides`]); a member with no place is left out.
    pub fn carry_follows(&self) -> Vec<Keeps> {
        let mut out = Vec::new();
        for (a, led) in &self.led {
            let Some(carry) = self.carries.get(a).filter(|c| !c.lowering()) else {
                continue;
            };
            let Ok(Some((f, b))) = carry.ends() else {
                continue;
            };
            let heading = [f[0] - b[0], f[1] - b[1]];
            if heading == [0, 0] {
                continue;
            }
            // Each place from the carry's middle (#5373: kept from its leader, whoever it is): the front half its span
            // ahead, the back half behind, each side where it stood at the lift or take.
            let members = self.activities.members(*a).unwrap_or(&[]);
            // #7181: both ends stand `out` beyond their places, by the walk's end ([`Led::out`]).
            let from_middle = |k: usize, body: Id, out: i64| crew_place(carry, k, body, out);
            let lead = |out: i64| {
                members
                    .iter()
                    .enumerate()
                    .find(|(_, m)| m.body == led.front)
                    .and_then(|(k, m)| from_middle(k, m.body, out))
            };
            // #7576: each place eases from where the ends stood as the walk began ([`Led::out_from`]).
            let (Some(lead), Some(lead0)) = (lead(led.out), lead(led.out_from)) else {
                continue;
            };
            for (k, m) in members.iter().enumerate() {
                if m.body == led.front {
                    continue;
                }
                let (Some(at), Some(at0)) = (
                    from_middle(k, m.body, led.out),
                    from_middle(k, m.body, led.out_from),
                ) else {
                    continue;
                };
                let place = [at[0] - lead[0], at[1] - lead[1]];
                let start = [at0[0] - lead0[0], at0[1] - lead0[1]];
                out.push(Keeps {
                    activity: *a,
                    front: led.front,
                    walker: m.body,
                    soul: m.soul,
                    place,
                    start,
                    heading,
                    led: *led,
                });
            }
        }
        out
    }

    /// The carrier of carry `activity` furthest off its place as `c` has its carriers stand, `lead` leading (#5441).
    fn off(&self, c: &Controller, tree: &Tree, activity: Id, lead: Option<Id>) -> Option<Off> {
        let carry = self.carries.get(&activity)?;
        let m = self.activities.members(activity)?;
        let (fb, kb) = (m.first()?.body, m.get(1)?.body);
        // #9122: each read in the carry's own frame.
        let on = |b: Id| stands_on(tree, c, carry.ground, b).ok();
        let (f, k) = (on(fb)?, on(kb)?);
        let at = |b: &Id| Some((*b, on(*b)?));
        let sides = carry.sides.iter().filter_map(|(b, _)| at(b)).collect();
        Some(off_place(
            (
                span_now(carry, self.led.get(&activity), apart(f, k)),
                &carry.sides,
            ),
            [(fb, f), (kb, k)],
            &sides,
            lead,
        ))
    }

    /// A carrier of led carry `activity` about to walk into a part seated on its ground (#5571, [`Seated`]): its body,
    /// a circle of its size class's radius about its feet (#7584), moved on by its velocity for [`SEATED_AHEAD`] (from
    /// rest while its leader's walk is going, `walking`: at [`CREW_PACE`] toward its own place at the walk's goal), no
    /// further than it has left to that place, would meet a seated part's box within a body's height that it does not
    /// meet now, or come nearer one it already meets (so a carrier that starts beside or on one may walk off or along
    /// it, never further into it). The walk is stopped while the body is still clear: its carrier, the part and the
    /// thing that holds it.
    fn walking_into_seated(
        &self,
        c: &Controller,
        activity: Id,
        led: &Led,
        carry: &Carry,
        walking: bool,
    ) -> Option<(Id, Id, Id)> {
        let (_, _, _, seated) = self.fixed.get(&carry.ground)?;
        if seated.parts.is_empty() {
            return None;
        }
        let members = self.activities.members(activity)?;
        // Each carrier's place at the walk's goal: the front's and the back's ends there; any other, the leader's goal.
        let ends = carry.ends().ok().flatten();
        let goal = members
            .first()
            .zip(ends)
            .and_then(|(m, now)| goal_ends(carry, led, m.body, now));
        let place = |k: usize| -> Option<[i64; 2]> {
            match (k, goal) {
                (0, Some((g, _))) => Some(g.0),
                (1, Some((g, _))) => Some(g.1),
                _ => led.goal.map(|g| [g.x, g.z]),
            }
        };
        for (k, m) in members.iter().enumerate() {
            let body = c.body(m.body)?;
            let r = class_radius(c, m.body) * 1000;
            let p = [body.pose.position.x, body.pose.position.z];
            let to = place(k);
            let left = to.map_or(i64::MAX, |t| plan_len([t[0] - p[0], t[1] - p[1]]));
            let v = body.linear;
            let mut ahead = [
                i128::from(v.x) * i128::from(SEATED_AHEAD) / 1_000_000,
                i128::from(v.z) * i128::from(SEATED_AHEAD) / 1_000_000,
            ];
            if ahead == [0, 0]
                && walking
                && let Some(t) = to
            {
                // From rest: its first step, toward its place there.
                let d = [t[0] - p[0], t[1] - p[1]];
                let n = i128::from(plan_len(d).max(1));
                let pace = i128::from(CREW_PACE) * i128::from(SEATED_AHEAD) / 1_000_000;
                ahead = [i128::from(d[0]) * pace / n, i128::from(d[1]) * pace / n];
            }
            let far = (ahead[0] * ahead[0] + ahead[1] * ahead[1]).isqrt();
            if far > i128::from(left) {
                ahead = [
                    ahead[0] * i128::from(left) / far,
                    ahead[1] * i128::from(left) / far,
                ];
            }
            if ahead == [0, 0] {
                continue;
            }
            let q = [p[0] + ahead[0] as i64, p[1] + ahead[1] as i64];
            if let Some((part, holder)) = seated.met(p, q, r) {
                return Some((m.body, part, holder));
            }
        }
        None
    }

    /// Every body on `on`'s ground, or beside its level on another node (#9122, [`beside_in`]), but crew `activity`'s
    /// carriers, as it may be named ([`shown_as`]), and where it stands on that ground's plan, µm (#8998).
    fn others_on(
        &self,
        c: &Controller,
        tree: &Tree,
        on: (Id, i64),
        activity: Id,
        now: Micros,
    ) -> Vec<(Id, [i64; 2])> {
        let crew = self.activities.members(activity).unwrap_or(&[]);
        let closed = Some(&self.closed);
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (&Onto::with_places(on.0, places), on.1);
        c.ids()
            .filter(|id| !crew.iter().any(|m| m.body == *id))
            .filter_map(|id| Some((shown_as(tree, closed, id), beside_in(tree, c, on, id)?)))
            .collect()
    }

    /// #9011: where the bodies on `on`'s ground or beside its level (#9122) other than crew `activity`'s stand, those
    /// kept from `viewer`'s Soul left out ([`crate::closed::Closed::sight`], as [`crate::acts::tells_stand`] leaves out
    /// a place in one): the points aside steer by what the crew may see.
    fn seen_others(
        &self,
        c: &Controller,
        tree: &Tree,
        on: (Id, i64),
        activity: Id,
        (viewer, now): (Id, Micros),
    ) -> Vec<[i64; 2]> {
        let crew = self.activities.members(activity).unwrap_or(&[]);
        let closed = crate::closed::Closed::of(self.entries.obj().unwrap_or(&[]));
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (&Onto::with_places(on.0, places), on.1);
        c.ids()
            .filter(|id| !crew.iter().any(|m| m.body == *id))
            .filter(|id| !closed.hidden_from(tree, *id, viewer))
            .filter_map(|id| beside_in(tree, c, on, id))
            .collect()
    }

    /// The led carries held up (#5441): its leader's walk going (`moving`, a body's move now), a carrier more than
    /// [`HELD_UP`] off its place and [`HELD_SLACK`] further off than as that walk began (it presses on something, or has
    /// fallen behind), or (#5571) a carrier about to walk into a part seated on its ground ([`Engine::walking_into_seated`]).
    /// Each: the carry, its leader's walk, and the words of the walk's refusal (`souls:crew-held-up`). Nothing is set
    /// down: the crew keeps holding its load, its carriers free to walk it another way or leave.
    pub fn held_up(
        &mut self,
        c: &Controller,
        tree: &Tree,
        now: Micros,
        moving: impl Fn(Id) -> Option<Id>,
    ) -> Vec<(Id, Id, String)> {
        let mut out = Vec::new();
        let carries = &self.carries;
        self.aside_told.retain(|a, _| carries.contains_key(a));
        let mut told_now = Vec::new();
        let mut held_by = Vec::new();
        for (a, led) in &self.led {
            let Some(carry) = self
                .carries
                .get(a)
                .filter(|c| !c.lowering() && !c.lifting())
            else {
                continue;
            };
            let walking = moving(led.front) == Some(led.walk);
            // #8784: held where a member would step onto another floor: its walk stops, told why and where to go.
            let crossing = self.crossing.get(a).copied().filter(|_| walking);
            if crossing.is_none() && self.crossing.contains_key(a) {
                continue;
            }
            // #5571: a carrier about to walk into a seated part stops the walk (and the crew's orders, a turn finishing
            // after it included) before it does.
            let into = match crossing {
                Some(_) => None,
                None => self.walking_into_seated(c, *a, led, carry, walking),
            };
            let off = match (crossing, into) {
                (Some(_), _) | (_, Some(_)) => None,
                (None, None) if !walking => continue,
                (None, None) => match self.off(c, tree, *a, Some(led.front)) {
                    Some(o) if o.over > HELD_UP.max(led.from + HELD_SLACK) => Some(o),
                    _ => continue,
                },
            };
            let (Ok(l), Ok(Some((f, b)))) =
                (stands_on(tree, c, carry.ground, led.front), carry.ends())
            else {
                continue;
            };
            // #8998: the bodies round it, read only once a carrier is held up, one pass over the controller's.
            let on = (carry.ground, level_of(carry, None));
            let others = self.others_on(c, tree, on, *a, now);
            let stood = self.seen_others(c, tree, on, *a, (led.front, now));
            let told = self.aside_told.get(a).cloned().unwrap_or_default();
            // A metre square to the load either side of where its leader stands; #5533: only those (or one further
            // aside or back) whose way keeps the load clear of every box, when its ground's geometry is read.
            let (dx, dz) = (f[0] - b[0], f[1] - b[1]);
            // #8998: where its ground's geometry is not read, the same search with no boxes, so a point told is never
            // through a body; none clear, none told.
            let unread = Fixed::new(Vec::new());
            let walls_read = self.fixed.contains_key(&carry.ground);
            let aside = Some(
                self.fixed
                    .get(&carry.ground)
                    .map_or(&unread, |(_, _, g, _)| g),
            )
            .map(|g| {
                let bodies = crew_at(&self.activities, tree, c, carry.ground, *a);
                // #5571: points that leave the way on to the walk's goal clear; #8784: none for a goal on another
                // floor, said in that floor's frame.
                let to = crossing
                    .is_none()
                    .then_some(())
                    .and_then(|()| self.activities.members(*a))
                    .and_then(|m| m.first())
                    .and_then(|m| goal_ends(carry, led, m.body, (f, b)))
                    .and_then(|g| held_goal(carry, g));
                let but = carry.began_in.clone().unwrap_or_default();
                clear_aside(
                    g,
                    (&carry.load, &but),
                    (f, b),
                    [dx, dz],
                    (l, &bodies, &stood),
                    to,
                    (&told.0, &told.1),
                )
            })
            .unwrap_or_default();
            let said = match (crossing, into, off) {
                (Some((who, from, to)), _, _) => format!(
                    "{} would step from {} onto {}, another floor; a crew carries on the floor it stands on",
                    show(who),
                    show(from),
                    show(to)
                ),
                (None, Some((who, part, holder)), _) => {
                    held_by.push((*a, HeldBy::Seated(part, holder)));
                    format!(
                        "{} would walk into {}, seated in {}",
                        show(who),
                        show(part),
                        show(holder)
                    )
                }
                (None, None, Some(o)) => {
                    let way = in_the_way(tree, carry.ground, *a, o.at, o.place, &others);
                    // #9201: a body that is not of the crew may go by; a part, the ground or nothing does not.
                    if let Some(id) = way.filter(|id| c.body(*id).is_some()) {
                        let since = match self.held_by.get(a) {
                            Some(HeldBy::Body(who, since)) if *who == id => *since,
                            _ => None,
                        };
                        held_by.push((*a, HeldBy::Body(id, since)));
                    }
                    off_words(&o, way)
                }
                (None, None, None) => continue,
            };
            told_now.push((*a, [l.x, l.z], aside.clone()));
            let words = match (crossing, aside.is_empty()) {
                // #8784: no way on through the door: carried aside on its own floor, or set down there.
                (Some(_), false) => format!(
                    "{said}; still held; next: carry set-down {}, or carry to {} {}",
                    show(*a),
                    show(*a),
                    points(&aside)
                ),
                (_, false) => format!(
                    "{said}; still held; next: carry to {} {}{}, then on",
                    show(*a),
                    points(&aside),
                    if walls_read {
                        ""
                    } else {
                        " (clear of bodies; walls here not read)"
                    }
                ),
                (_, true) => format!(
                    "{said}; still held; no point to carry it to is clear; next: carry set-down {}",
                    show(*a)
                ),
            };
            out.push((*a, led.walk, bounded(words)));
        }
        for (a, held, aside) in told_now {
            let (h, t) = self.aside_told.entry(a).or_default();
            h.push(held);
            t.extend(aside);
        }
        for (a, _, _) in &out {
            self.held_by.remove(a);
        }
        self.held_by.extend(held_by);
        self.held_by.retain(|a, _| carries.contains_key(a));
        out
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

/// A carrier of a carry off its place (#5441): its body, how far off (µm: an end, its distance from the other end
/// against the span at the lift or take, as [`Carry::stretched`] reads it; a side, from its place then, as
/// [`Carry::side_apart`]), where it stands and where its place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Off {
    pub who: Id,
    pub over: i64,
    pub at: Vec3,
    pub place: Vec3,
}

/// The carrier of a carry furthest off its place: the end that does not lead (`lead`; the back when none does), or a
/// side; `span` and `placed` the carry's span and its sides' places at the lift or take ([`Carry::sides`]), its ends
/// `(body, where it stands)`, its sides where they stand.
fn off_place(
    (span, placed): (i64, &[(Id, [i64; 2])]),
    [(fb, f), (kb, k)]: [(Id, Vec3); 2],
    sides: &BTreeMap<Id, Vec3>,
    lead: Option<Id>,
) -> Off {
    // Each carrier's place in the carry's frame (`[along, across]` from its middle, as `Engine::carry_follows` keeps
    // it), and where its place is now: kept from the leader as `carry_follows` keeps it; with none leading, from the
    // ends' middle.
    let h = [f.x - k.x, f.z - k.z];
    let mut all: Vec<(Id, Vec3, [i64; 2])> = vec![(fb, f, [span / 2, 0]), (kb, k, [-span / 2, 0])];
    all.extend(
        placed
            .iter()
            .filter_map(|(b, was)| Some((*b, *sides.get(b)?, *was))),
    );
    let (from, at0) = match all.iter().find(|c| Some(c.0) == lead) {
        Some(&(_, at, p)) => (p, [at.x, at.z]),
        None => ([0, 0], [(f.x + k.x) / 2, (f.z + k.z) / 2]),
    };
    let place = |p: [i64; 2], y: i64| {
        let o = on_plan([p[0] - from[0], p[1] - from[1]], h);
        Vec3::new(at0[0] + o[0], y, at0[1] + o[1])
    };
    // How far off: an end, its distance from the other against the span ([`Carry::stretched`]); the end named is the
    // one further from its place (the back with none leading). A side, its drift from its place ([`Carry::side_apart`]).
    let ends: Vec<_> = all[..2].iter().filter(|c| Some(c.0) != lead).collect();
    let end = ends
        .iter()
        .max_by_key(|c| (apart(c.1, place(c.2, c.1.y)), c.0 == kb))
        .map(|&&(who, at, p)| Off {
            who,
            over: (apart(f, k) - span).abs(),
            at,
            place: place(p, at.y),
        });
    let side = |&(who, at, was): &(Id, Vec3, [i64; 2])| {
        let now = Carry::place_of(f, k, at);
        let over = apart(Vec3::new(now[0], 0, now[1]), Vec3::new(was[0], 0, was[1]));
        Off {
            who,
            over,
            at,
            place: place(was, at.y),
        }
    };
    let worst = all[2..]
        .iter()
        .filter(|c| Some(c.0) != lead)
        .map(side)
        .max_by_key(|o| o.over);
    match (end, worst) {
        (Some(e), Some(w)) if w.over > e.over => w,
        (Some(e), _) => e,
        (None, Some(w)) => w,
        (None, None) => side(&all[0]),
    }
}

/// The thing on `ground` (not `but`, the carry's own node with its load) whose boxes a carrier at `at` meets on its
/// side toward `place`, within a body's radius and 0.1 m (#5441): what holds it off its place, when it is fixed. Its
/// subtree's boxes count as its own (a frame in a stand is the stand's).
/// How high above a carrier's feet a box is in its way (#5441, [`in_the_way`]), µm: lower than the walkers' band
/// ([`sim::ground::BODY_LOW`], for a load's way), since the walkers' cut holds a body off a frame stand's 0.1 m base (the
/// strangers' back stood still at the stand's face plus a body's radius, tick after tick).
const STEP_OVER: i64 = 50_000;

fn in_the_way(
    tree: &Tree,
    ground: Id,
    but: Id,
    at: Vec3,
    place: Vec3,
    others: &[(Id, [i64; 2])],
) -> Option<Id> {
    // A box a body's radius and 0.1 m each side of a point half that ahead of it, toward its place: what it presses on
    // as it is held off (a box beside it counts; one behind it, beyond half its radius, does not).
    let (r, d) = (sim::ground::HUMAN_RADIUS * 1000 + 100_000, apart(at, place));
    if d == 0 {
        return None;
    }
    let (x, z) = (
        at.x + (place.x - at.x) * r / (2 * d),
        at.z + (place.z - at.z) * r / (2 * d),
    );
    let probe = [
        [x - r, z - r],
        [x + r, z - r],
        [x + r, z + r],
        [x - r, z + r],
    ];
    let thing = || {
        let gh = tree.handle(ground)?;
        tree.children(gh)?.iter().find_map(|h| {
            let id = tree.node(*h)?.id();
            let solids = sim::ground::scene::solids_under(tree, *h, gh).ok()?;
            let heights = solids.iter().map(|s| [s.y0 - at.y, s.y1 - at.y]).collect();
            let g = Fixed::with_heights(solids.iter().map(|s| s.ring).collect(), heights);
            let band = [STEP_OVER, sim::ground::BODY_HIGH * 1000];
            (id != but && g.hit_but(&probe, band, &[]).is_some()).then_some(id)
        })
    };
    thing()
        // #8998: else a body there, the nearest, as the public is told of it ([`Engine::others_on`]).
        .or_else(|| {
            others
                .iter()
                .filter(|o| quad_distance(&probe, o.1) < sim::ground::HUMAN_RADIUS * 1000)
                .min_by_key(|o| plan_len([o.1[0] - at.x, o.1[1] - at.z]))
                .map(|o| o.0)
        })
}

/// Whether `e` says a word to one member alone (#9552): its actor is that member or the world, never another.
fn said_to_one(e: &Effect) -> bool {
    let to_one = replica::activity::to_one;
    let mut said = e.events.iter().flatten();
    said.any(|v| to_one(v.name.as_str(), &v.fields).is_some())
}

/// `id`, or the outermost container of a kind in `closed` it is in (#8998, the hiding rule: a body in a closed container
/// is never named, the container is).
pub(crate) fn shown_as(tree: &Tree, closed: Option<&BTreeSet<String>>, id: Id) -> Id {
    let node = |n: Id| {
        let n = tree.node(tree.handle(n)?)?;
        Some((plain(n.kind().as_str()).to_owned(), n.parent()))
    };
    shown_by(&node, closed, id)
}

/// [`shown_as`] over `node`: a node's plain kind and its parent.
fn shown_by(
    node: &dyn Fn(Id) -> Option<(String, Option<Id>)>,
    closed: Option<&BTreeSet<String>>,
    id: Id,
) -> Id {
    let Some(closed) = closed.filter(|k| !k.is_empty()) else {
        return id;
    };
    let (mut out, mut at) = (id, node(id).and_then(|n| n.1));
    let mut seen = BTreeSet::new();
    while let Some(p) = at.filter(|p| seen.insert(*p)) {
        let Some((kind, parent)) = node(p) else { break };
        if closed.contains(&kind) {
            out = p;
        }
        at = parent;
    }
    out
}

/// A carry's two ends on the plan, `(front, back)` µm.
type Ends = ([i64; 2], [i64; 2]);

/// What a carry stopped by fixed geometry meets (#5533): the thing on its ground (not the carry itself) whose boxes the
/// load's way from carriers at `from` to `to` meets, as [`sim::activity::carry::way`] checks it, `floor` the carriers'
/// feet; and the leader's points (`lead`, where it stands) a metre, then two, either side of that way or back along it,
/// whose way the load, carried from where it was set down, keeps clear of every box: at most two, nearest first.
fn blocked_by(
    tree: &Tree,
    (fixed, seated): (&Fixed, &Seated),
    carry: &Carry,
    (from, to, floor): (Ends, Ends, i64),
    lead: Option<&(Vec3, Vec<[i64; 2]>)>,
    goal: Option<(Ends, bool)>,
) -> (Option<Id>, Vec<[i64; 2]>) {
    use sim::activity::carry::way;
    let but = carry.began_in.clone().unwrap_or_default();
    // #5571: a part seated on the ground, by the thing that holds it (its assembly).
    let part = || {
        seated
            .parts
            .iter()
            .enumerate()
            .find_map(|(k, (_, holder, [y0, y1]))| {
                let g = Fixed::with_heights(
                    vec![seated.fixed.quads[k]],
                    vec![[y0 - floor, y1 - floor]],
                );
                (*holder != carry.activity && way(&g, &carry.load, from, to, &but).is_err())
                    .then_some(*holder)
            })
    };
    let thing = tree.handle(carry.ground).and_then(|gh| {
        tree.children(gh)?.iter().find_map(|h| {
            let id = tree.node(*h)?.id();
            let solids = sim::ground::scene::solids_under(tree, *h, gh).ok()?;
            let heights = solids
                .iter()
                .map(|s| [s.y0 - floor, s.y1 - floor])
                .collect();
            let g = Fixed::with_heights(solids.iter().map(|s| s.ring).collect(), heights);
            (id != carry.activity && way(&g, &carry.load, from, to, &but).is_err()).then_some(id)
        })
    });
    let thing = thing.or_else(part);
    let Some((l, bodies)) = lead else {
        return (thing, Vec::new());
    };
    // The way the load was going (its heading when it did not move).
    let mid = |e: Ends| [(e.0[0] + e.1[0]) / 2, (e.0[1] + e.1[1]) / 2];
    let (m0, m1) = (mid(from), mid(to));
    let mut u = [m1[0] - m0[0], m1[1] - m0[1]];
    if u == [0, 0] {
        u = [from.0[0] - from.1[0], from.0[1] - from.1[1]];
    }
    (
        thing,
        clear_aside(
            fixed,
            (&carry.load, &but),
            from,
            u,
            (*l, bodies, &[]),
            goal,
            (&[], &[]),
        ),
    )
}

/// Where each of crew `activity`'s carriers stands, on the plan of `ground`, its carry's (µm; #9122: each read in
/// that frame).
fn crew_at(
    acts: &Activities,
    tree: &Tree,
    c: &Controller,
    ground: Id,
    activity: Id,
) -> Vec<[i64; 2]> {
    acts.members(activity)
        .unwrap_or(&[])
        .iter()
        .filter_map(|m| stands_on(tree, c, ground, m.body).ok())
        .map(|p| [p.x, p.z])
        .collect()
}

/// The leader's points (it stands at `l`) a metre, then two, either side of `u` (a way on the plan) or back along it,
/// whose way the load, its carriers at `from` moved with it, keeps clear of `fixed` but what it began in, as
/// [`sim::activity::carry::way`] checks it, and each of its carriers (standing at `bodies`) walks clear of every box a
/// body meets (#5533): at most two, nearest first. With `to`, where the carriers stand at the goal of the leader's walk
/// and whether the front leads ([`goal_ends`]), only points from which the load's way on to that goal is clear too
/// ([`swing_clear`]); after those aside, the points a metre to three short of the goal or either side of its line
/// (#5571: a point that clears the step but not the way on to a slot leads back to the same refusal). With none such,
/// the points whose step alone is clear, as before.
fn clear_aside(
    fixed: &Fixed,
    (load, but): (&Load, &[sim::activity::carry::Quad]),
    from: Ends,
    u: [i64; 2],
    (l, bodies, others): (Vec3, &[[i64; 2]], &[[i64; 2]]),
    to: Option<(Ends, bool)>,
    (held, told): (&[[i64; 2]], &[[i64; 2]]),
) -> Vec<[i64; 2]> {
    let unit = |u: [i64; 2]| {
        let n = apart(Vec3::new(u[0], 0, u[1]), Vec3::ZERO).max(1);
        [u[0] * 1_000_000 / n, u[1] * 1_000_000 / n]
    };
    let u = unit(u);
    let mid = |e: Ends| [(e.0[0] + e.1[0]) / 2, (e.0[1] + e.1[1]) / 2];
    // Each candidate: how far the crew moves, as the leader's point moves.
    let mut moves: Vec<[i64; 2]> = Vec::new();
    for m in [1, 2] {
        for d in [[-u[1], u[0]], [u[1], -u[0]], [-u[0], -u[1]]] {
            moves.push([d[0] * m, d[1] * m]);
        }
    }
    if let Some((goal, _)) = to {
        // Short of the goal along its line, or beside it, the load as it is held now.
        let g = unit([goal.0[0] - goal.1[0], goal.0[1] - goal.1[1]]);
        let (gm, fm) = (mid(goal), mid(from));
        for m in [1, 2, 3] {
            for d in [[-g[0], -g[1]], [-g[1], g[0]], [g[1], -g[0]]] {
                moves.push([gm[0] + d[0] * m - fm[0], gm[1] + d[1] * m - fm[1]]);
            }
        }
    }
    let step_clear = |d: [i64; 2]| {
        let shifted = (
            [from.0[0] + d[0], from.0[1] + d[1]],
            [from.1[0] + d[0], from.1[1] + d[1]],
        );
        // A body's way: its square swept from where it stands to `d` on (a hair inside its radius, so a body that
        // stands against a box is not held to meet it).
        let r = sim::ground::HUMAN_RADIUS * 1000 - 10_000;
        let n = apart(Vec3::new(d[0], 0, d[1]), Vec3::ZERO).max(1);
        let (v, w) = ([d[0] * r / n, d[1] * r / n], [-d[1] * r / n, d[0] * r / n]);
        let walks = |p: &[i64; 2]| {
            let (a, b) = (*p, [p[0] + d[0], p[1] + d[1]]);
            let q = [
                [a[0] - v[0] - w[0], a[1] - v[1] - w[1]],
                [b[0] + v[0] - w[0], b[1] + v[1] - w[1]],
                [b[0] + v[0] + w[0], b[1] + v[1] + w[1]],
                [a[0] - v[0] + w[0], a[1] - v[1] + w[1]],
            ];
            // #8998: nor through another body (where it stands, a body's room about it).
            fixed.hit(&q).is_none()
                && others
                    .iter()
                    .all(|o| quad_distance(&q, *o) >= sim::ground::HUMAN_RADIUS * 1000)
        };
        // #9011: and the load's own sweep, and the carriers', clear of every other body.
        (bodies.iter().all(walks)
            && sim::activity::carry::way(fixed, load, from, shifted, but).is_ok()
            && sweep_clear(from, shifted, others, load.half_width))
        .then_some(shifted)
    };
    let near = |list: &[[i64; 2]], p: [i64; 2]| {
        list.iter()
            .any(|t| apart(Vec3::new(t[0] - p[0], 0, t[1] - p[1]), Vec3::ZERO) < TOLD_AGAIN)
    };
    let aside = |on: bool, fresh: bool| {
        let mut out = Vec::new();
        for d in &moves {
            if out.len() >= 2 {
                break;
            }
            // #9011: never where the crew was held before (back and forth), and a point told before only when no
            // other is clear.
            let point = [l.x + d[0], l.z + d[1]];
            if near(held, point) || (fresh && near(told, point)) {
                continue;
            }
            let Some(shifted) = step_clear(*d) else {
                continue;
            };
            let on_ok = match to {
                Some((goal, front)) if on => {
                    swing_clear(fixed, load, shifted, goal, front, but, others)
                }
                _ => true,
            };
            if on_ok {
                out.push(point);
            }
        }
        out
    };
    // With a goal, points whose way on is clear first (#5571); a point told before only when nothing else is clear.
    let tries: &[(bool, bool)] = match to {
        Some(_) => &[(true, true), (true, false), (false, true), (false, false)],
        // As before #5571: a metre or two aside or back.
        None => &[(false, true), (false, false)],
    };
    tries
        .iter()
        .map(|(on, fresh)| aside(*on, *fresh))
        .find(|p| !p.is_empty())
        .unwrap_or_default()
}

/// Whether led carry `carry`'s load, its carriers at `from`, is carried clear of `fixed` (but `but`) to where they
/// stand at `to` as a crew walk takes it (#5571): the leader's end (the front, if `front`) straight there, the load's
/// heading turned with it from its heading now to its heading there, each piece checked as
/// [`sim::activity::carry::way`] checks a step.
fn swing_clear(
    fixed: &Fixed,
    load: &Load,
    from: Ends,
    to: Ends,
    front: bool,
    but: &[sim::activity::carry::Quad],
    others: &[[i64; 2]],
) -> bool {
    let (p0, p1) = if front {
        (from.0, to.0)
    } else {
        (from.1, to.1)
    };
    let h = |e: Ends| [e.0[0] - e.1[0], e.0[1] - e.1[1]];
    let (h0, h1) = (h(from), h(to));
    // More than a quarter turn is no crew walk's (`Engine::turn_of`), and the blend below would pass through nothing.
    if i128::from(h0[0]) * i128::from(h1[0]) + i128::from(h0[1]) * i128::from(h1[1]) <= 0 {
        return false;
    }
    let len = |v: [i64; 2]| apart(Vec3::new(v[0], 0, v[1]), Vec3::ZERO);
    let span = len(h0).max(1);
    let far = len([p1[0] - p0[0], p1[1] - p0[1]]) + len([h1[0] - h0[0], h1[1] - h0[1]]);
    let n = (far / 250_000).clamp(1, 80);
    let lerp =
        |a: i64, b: i64, k: i64| a + (i128::from(b - a) * i128::from(k) / i128::from(n)) as i64;
    let at = |k: i64| {
        let p = [lerp(p0[0], p1[0], k), lerp(p0[1], p1[1], k)];
        let v = [lerp(h0[0], h1[0], k), lerp(h0[1], h1[1], k)];
        let m = len(v).max(1);
        let v = [
            (i128::from(v[0]) * i128::from(span) / i128::from(m)) as i64,
            (i128::from(v[1]) * i128::from(span) / i128::from(m)) as i64,
        ];
        if front {
            (p, [p[0] - v[0], p[1] - v[1]])
        } else {
            ([p[0] + v[0], p[1] + v[1]], p)
        }
    };
    // #9011: each piece clear of every other body too (one standing still on the goal line holds it up again).
    (0..n).all(|k| {
        sim::activity::carry::way(fixed, load, at(k), at(k + 1), but).is_ok()
            && sweep_clear(at(k), at(k + 1), others, load.half_width)
    })
}

/// #9011: for a held-up crew, where it was held and the points aside it was told (plan µm).
type AsideTold = (Vec<[i64; 2]>, Vec<[i64; 2]>);

/// #9011: how near a point aside may come to one told before for the same crew, or to where it was held before, and
/// still be told (µm): the walk's own tolerance at its goal, and slack.
const TOLD_AGAIN: i64 = 500_000;

/// #9011: whether a crew whose carriers stand at `a` and step to `b` keeps clear of each body standing at `others`:
/// the line between the carriers sweeps no nearer than a body's radius and the load's half width (`half_width`, µm,
/// as `carry_room` keeps a body off a load's side), and each carrier's own way no nearer than two bodies keep. One
/// already nearer (a body the crew is pressed against) only holds it when the step, or its sweep, brings it nearer
/// still.
fn sweep_clear(a: Ends, b: Ends, others: &[[i64; 2]], half_width: i64) -> bool {
    let r = sim::ground::HUMAN_RADIUS * 1000;
    let m = r + half_width;
    let seg = |p: [i64; 2], q: [i64; 2], o: [i64; 2]| quad_distance(&[p, q, q, p], o);
    // A cheap reject first: a body farther than the margin from everything the step covers is clear of it.
    let (lo, hi) = [a.0, a.1, b.0, b.1].iter().fold(
        ([i64::MAX, i64::MAX], [i64::MIN, i64::MIN]),
        |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        },
    );
    let reach = m.max(2 * r);
    others.iter().all(|&o| {
        if o[0] < lo[0] - reach
            || o[0] > hi[0] + reach
            || o[1] < lo[1] - reach
            || o[1] > hi[1] + reach
        {
            return true;
        }
        let load = quad_distance(&[a.0, a.1, b.1, b.0], o);
        let (was, now) = (seg(a.0, a.1, o), seg(b.0, b.1, o));
        let load_ok = load >= m || (was < m && now >= was && load >= was);
        let walk_ok = |p: [i64; 2], q: [i64; 2]| {
            let (start, end) = (seg(p, p, o), seg(q, q, o));
            seg(p, q, o) >= 2 * r
                || (start < 2 * r && end >= start && seg(p, q, o) >= start.min(end))
        };
        load_ok && walk_ok(a.0, b.0) && walk_ok(a.1, b.1)
    })
}

/// Where led carry `carry`'s carriers stand when its leader's walk reaches its goal (#5571), `(front, back)` on the
/// plan, from its ends `now`: the leader's end at the goal, the load turned to the walk's heading there (`led.turn`)
/// or kept as it is (`led.goal`); and whether the front leads. None when the walk names no goal.
fn goal_ends(carry: &Carry, led: &Led, front: Id, now: Ends) -> Option<(Ends, bool)> {
    let leads = led.front == front;
    let h = [now.0[0] - now.1[0], now.0[1] - now.1[1]];
    let (at, h) = match (led.turn, led.goal) {
        (Some((at, h)), _) => (at, h),
        (None, Some(g)) => ([g.x, g.z], h),
        _ => return None,
    };
    let n = apart(Vec3::new(h[0], 0, h[1]), Vec3::ZERO).max(1);
    let now_span = apart(
        Vec3::new(now.0[0] - now.1[0], 0, now.0[1] - now.1[1]),
        Vec3::ZERO,
    );
    let span = if carry.span > 0 {
        led_span(carry, led)
    } else {
        now_span
    };
    let v = [
        (i128::from(h[0]) * i128::from(span) / i128::from(n)) as i64,
        (i128::from(h[1]) * i128::from(span) / i128::from(n)) as i64,
    ];
    let ends = if leads {
        (at, [at[0] - v[0], at[1] - v[1]])
    } else {
        ([at[0] + v[0], at[1] + v[1]], at)
    };
    Some((ends, leads))
}

/// Member `k`'s place in carry `carry` (`body`, the `k`th of its members), `[along, across]` from its middle in its
/// frame, µm: the front (`k` 0) half its span ahead and the back (1) half behind, each `out` beyond ([`Led::out`]), and
/// each side where it stood at the lift or take; None for a member with no place. The one rule both a crew walk's goal
/// ([`Engine::crew_walk_goal`]) and its keepers' places ([`Engine::carry_follows`]) measure an end's place by (#7315).
fn crew_place(carry: &Carry, k: usize, body: Id, out: i64) -> Option<[i64; 2]> {
    match k {
        0 => Some([carry.span / 2 + out, 0]),
        1 => Some([-carry.span / 2 - out, 0]),
        _ => carry
            .sides
            .iter()
            .find(|(s, _)| *s == body)
            .map(|(_, p)| *p),
    }
}

/// The span between a led carry's ends on its leader's walk, µm: its span at the lift or take, and both ends beyond
/// their places as far as the walk has them ([`Led::out`], #7181).
fn led_span(carry: &Carry, led: &Led) -> i64 {
    carry.span + 2 * led.out
}

/// The span a led carry's ends keep now, standing `now` apart, µm: their span at the lift or take, or as far beyond as
/// the walk takes them ([`led_span`]), whichever is nearest (#7181: they go beyond by the share of the way walked).
fn span_now(carry: &Carry, led: Option<&Led>, now: i64) -> i64 {
    led.map_or(carry.span, |l| span_kept(carry.span, l, now))
}

/// The span a led walk's ends keep, standing `now` apart, its carry's own span `span`, µm (#7576): between as far beyond
/// as they stood as the walk began ([`Led::out_from`]) and as far as it takes them ([`Led::out`]), in or out.
fn span_kept(span: i64, led: &Led, now: i64) -> i64 {
    let (a, b) = (span + 2 * led.out_from, span + 2 * led.out);
    now.clamp(a.min(b), a.max(b))
}

/// The offset a walk keeps its ends beyond their places by when they stand `from` beyond and its goal needs none
/// (#7576): the least of none, half and all of `from` at which every end's straight way to its place is ground
/// (`clear`), else `from`: they come back in only where they can walk.
fn least_clear(from: i64, clear: impl Fn(i64) -> bool) -> i64 {
    [0, from / 2, from]
        .into_iter()
        .find(|o| clear(*o))
        .unwrap_or(from)
}

/// [`goal_ends`]'s carriers' ends as the ends of the held outline there (#6152, `Carry::held_ends`): about the node its
/// carriers hold off their middle, as the way is checked.
fn held_goal(carry: &Carry, (ends, leads): (Ends, bool)) -> Option<(Ends, bool)> {
    Some((carry.held_ends(ends).ok()?, leads))
}

/// Points on the plan as a next names them: `x,z or x,z` (metres).
fn points(p: &[[i64; 2]]) -> String {
    p.iter()
        .map(|p| format!("{},{}", metres(p[0]), metres(p[1])))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// The words of a carry stopped by fixed geometry (#5533): what it met, where it was set down, the crew's next (take
/// it again, then carry it to a point whose way is clear, [`blocked_by`]) and last where the load stopped and the
/// heights compared.
///
/// #9505: the take is named only where the world would take it (`joins`: its kinds join parts, so it has an assembly).
/// Where it would refuse every `part take`, the words say what was met, where the load is and the points aside that
/// are clear, and name no step.
fn blocked_words(
    carry: &Carry,
    thing: Option<Id>,
    said: &str,
    rest: Vec3,
    aside: &[[i64; 2]],
    joins: bool,
) -> String {
    let what = thing.map_or_else(
        || "the load met fixed geometry".to_owned(),
        |t| format!("the load met {}", show(t)),
    );
    let again = take_again(carry.activity, carry.board, joins);
    let then = match aside {
        [] => " (no point a metre or two aside is clear of it: take it, then carry it another way)"
            .to_owned(),
        _ => format!(
            ", then carry to {} {}, then on",
            show(carry.activity),
            points(aside)
        ),
    };
    // #8885: what was compared (the load's heights and the box's, now said too) comes last. An answer's detail holds
    // 240 bytes, and the set-down and the next, which a carrier acts on, are never the part cut. #8961: what was
    // compared is said whole or not at all, never cut inside a number (a height cut short reads as another height).
    let next = match (again, aside) {
        (Some(again), _) => format!("; next: {again}{then}"),
        (None, []) => String::new(),
        (None, _) => format!("; clear aside: {}", points(aside)),
    };
    let head = format!(
        "{what}; set down at {},{} m{next}",
        metres(rest.x),
        metres(rest.z)
    );
    if said.is_empty() || head.len() + 2 + said.len() > replica::intents::DETAIL_MOST {
        return head;
    }
    format!("{head}; {said}")
}

/// Where a carry broken off with a carrier off its place came down, and the crew's next: take it again. #9505: the
/// take is named only where the world would take it (`joins`, as [`blocked_words`]).
fn apart_next(rest: Vec3, clear: &str, crew: Id, part: Id, joins: bool) -> String {
    let down = format!("set down at {},{} m{clear}", metres(rest.x), metres(rest.z));
    match take_again(crew, part, joins) {
        Some(again) => format!("{down}; next: {again}"),
        None => down,
    }
}

/// The step that takes a part set down again, for its crew, or none where the world would refuse it (#9505): a world
/// whose kinds join no parts (`joins` false: it has no assembly) refuses every `part take` (`seating-off`). The one
/// place that decides it: the words are made from this value.
fn take_again(crew: Id, part: Id, joins: bool) -> Option<String> {
    joins.then(|| format!("part take {} {}", show(crew), show(part)))
}

/// µm as metres, to the mm: `-6.951`.
pub(crate) fn metres(v: i64) -> String {
    let (sign, mm) = (if v < 0 { "-" } else { "" }, v.unsigned_abs() / 1000);
    format!("{sign}{}.{:03}", mm / 1000, mm % 1000)
}

/// What a carrier off its place says (#5441): who, how far, where it stands and its place, and what is in its way.
fn off_words(o: &Off, thing: Option<Id>) -> String {
    let way = thing.map_or("nothing in its way".to_owned(), |t| {
        format!("in its way: {}", show(t))
    });
    format!(
        "{} is {} mm off its place (at {},{} m; place {},{}); {way}",
        show(o.who),
        o.over / 1000,
        metres(o.at.x),
        metres(o.at.z),
        metres(o.place.x),
        metres(o.place.z)
    )
}

/// The fields a carry broken off by a carrier off its place adds to its `souls:carry-set-down` (#5441): 4 the carrier,
/// 5 how far off its place (µm), 6 the thing in its way (absent when none).
fn off_fields(o: &Off, thing: Option<Id>) -> BTreeMap<u64, Value> {
    let mut f = BTreeMap::from([
        (4, o.who.to_value()),
        (5, Value::Uint(o.over.unsigned_abs())),
    ]);
    if let Some(t) = thing {
        f.insert(6, t.to_value());
    }
    f
}

/// The entry that sets ride `thing`'s fields `ends` back (N14, a trip's end): those that hold another value; none when
/// every one holds it already or is unset.
fn trip_end(live: &Tree, thing: Id, ends: &[(u64, Value)], now: Micros) -> Option<Effect> {
    let node = live.handle(thing).and_then(|h| live.node(h))?;
    let changes: Vec<_> = ends
        .iter()
        .filter(|(n, to)| node.fields().get(n).is_some_and(|v| v != to))
        .map(|(n, to)| crate::carrier::set(thing, *n, to.clone()))
        .collect();
    if changes.is_empty() {
        return None;
    }
    match crate::carrier::entry(live, thing, changes, now, Cause::World, Actor::World) {
        Ok(e) => Some(e),
        Err(r) => {
            eprintln!("worldd: {}'s trip does not end: {r}", show(thing));
            None
        }
    }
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
mod off_tests {
    use super::*;

    /// #5441: a back 1.1 m further from its front than the 2 m span at the lift is the carrier off its place, its place
    /// 2 m behind the front on their line; a side 1.2 m off its place is worse; the set-down's fields name the worst.
    #[test]
    fn a_carrier_off_its_place_is_named_with_how_far_and_its_place() {
        let mut mint = Minter::new(Scope([7; 16]));
        let mut id = || mint.mint().unwrap();
        let (front, back, side, stand) = (id(), id(), id(), id());
        let (f, k) = (Vec3::new(3_100_000, 0, 0), Vec3::ZERO);
        let o = off_place(
            (2_000_000, &[]),
            [(front, f), (back, k)],
            &BTreeMap::new(),
            Some(front),
        );
        assert_eq!(
            (o.who, o.over, o.at, o.place),
            (back, 1_100_000, k, Vec3::new(1_100_000, 0, 0))
        );
        let fields = off_fields(&o, Some(stand));
        assert_eq!(
            fields,
            BTreeMap::from([
                (4, back.to_value()),
                (5, Value::Uint(1_100_000)),
                (6, stand.to_value())
            ])
        );
        assert!(
            !off_fields(&o, None).contains_key(&6),
            "nothing in its way: no field 6"
        );
        // A side placed 0.6 m across the line at the lift, now 1.8 m across: 1.2 m off, worse than the back.
        let at = BTreeMap::from([(side, Vec3::new(1_550_000, 0, 1_800_000))]);
        let o = off_place(
            (2_000_000, &[(side, [0, 600_000])]),
            [(front, f), (back, k)],
            &at,
            Some(front),
        );
        // Its place is kept from the front, as `carry_follows` keeps it: 1 m behind the front, 0.6 m across.
        assert_eq!(
            (o.who, o.over, o.place),
            (side, 1_200_000, Vec3::new(2_100_000, 0, 600_000))
        );
        // A side leads (#5373) and the front is held 0.9 m short of its place while the back keeps its own: the front
        // is named, never the leader.
        let (f, k) = (Vec3::new(1_100_000, 0, 0), Vec3::ZERO);
        let at = BTreeMap::from([(side, Vec3::new(1_000_000, 0, 600_000))]);
        let o = off_place(
            (2_000_000, &[(side, [0, 600_000])]),
            [(front, f), (back, k)],
            &at,
            Some(side),
        );
        assert_eq!(
            (o.who, o.over, o.place),
            (front, 900_000, Vec3::new(2_000_000, 0, 0))
        );
    }
}

#[cfg(test)]
mod kind_tests {
    use super::*;

    #[test]
    fn activity_kinds_preserve_the_exact_pin_and_short_names() {
        let plain = Name::new("souls:conversation").unwrap();
        let mut hash = vec![0x12, 0x20];
        hash.extend([7; 32]);
        let params = |v| BTreeMap::from([(1, v)]);
        let pair = |h| Value::Array(vec![Value::Text(plain.clone()), Value::Bytes(h)]);
        assert_eq!(
            param_kind(&params(pair(hash.clone())), 1, "bad")
                .unwrap()
                .as_str(),
            format!("souls:conversation@{}", replica::encode::to_hex(&hash))
        );
        assert_eq!(
            param_kind(&params(Value::Text(plain.clone())), 1, "bad").unwrap(),
            plain
        );
        for h in [
            vec![0; 34],
            hash[..33].to_vec(),
            [hash.as_slice(), &[0]].concat(),
        ] {
            assert_eq!(
                param_kind(&params(pair(h)), 1, "bad").unwrap_err().name,
                "bad"
            );
        }
    }
}

#[cfg(test)]
mod held_in_hands_tests {
    use super::*;

    /// #8935: the hands a kind takes from its entry follow the entry each time the entries are read. A kind its entry
    /// first says two-handed, then one-handed, then says nothing of, says 2, 1, then none; a kind whose own line says
    /// its hands keeps them whatever its entry says.
    #[test]
    fn i8935_a_changed_entry_is_followed() {
        let mut kinds = replica::world_model::parse_kinds(
            "{1: \"test:plank\", 2: \"thing\"}\n{1: \"test:mug\", 2: \"thing\", 18: {1: \"one_hand\"}}",
        )
        .expect("the kinds");
        let entries = |how: &str| {
            let motion = |h: &str| match h {
                "" => String::new(),
                h => format!(r#", "motion": {{"how": "{h}"}}"#),
            };
            replica::rules::json::parse(&format!(
                r#"{{"test:plank": {{"kind": "test:plank"{}}}, "test:mug": {{"kind": "test:mug"{}}}}}"#,
                motion(how),
                motion(if how.is_empty() { "two_hands" } else { how }),
            ))
            .expect("the entries")
        };
        let named = |kinds: &BTreeMap<String, replica::world_model::Kind>, p: &str| {
            kinds
                .keys()
                .find(|n| plain(n) == p)
                .expect("the kind")
                .clone()
        };
        let (plank, mug) = (named(&kinds, "test:plank"), named(&kinds, "test:mug"));
        let mut filled = BTreeSet::new();
        for (how, want) in [
            ("two_hands", Some(2)),
            ("one_hand", Some(1)),
            ("", None),
            ("two_hands", Some(2)),
        ] {
            held_in_hands(&mut kinds, &entries(how), &mut filled);
            println!(
                "#8935 entry {how:?}: the plank takes {:?}",
                kinds[&plank].hands
            );
            assert_eq!(kinds[&plank].hands, want, "the plank's entry says {how:?}");
            assert_eq!(
                kinds[&mug].hands,
                Some(1),
                "the mug's own line says one hand"
            );
        }
    }
}

#[cfg(test)]
mod feet_tests {
    use super::*;
    use replica::pose::{Frame, Pose, Quat, Support};

    #[test]
    fn a_holder_keeps_its_stance_when_the_bend_loses_contact() {
        let hands = grips::HOLD_HANDS.map(|y| Vec3::new(0, y, 0));
        let start = Vec3::new(280_000, 0, 615_000);
        let end = Vec3::new(570_000, 0, 0);
        let bend = Vec3::new(end.x, 0, start.z);
        assert!(stance_reaches(start, &[end], hands));
        assert!(!stance_reaches(start, &[bend, end], hands));
        assert!(stance_reaches(
            start,
            &[Vec3::new(300_000, 0, 610_000), end],
            hands
        ));
    }

    /// 0.135 E21 follow-up: a touch's reach to a seated Soul (an accept, a role's move) is from its seat. The testworld
    /// building (60 m west, turned 33°) read as a bench whose end seat is 9.5 m from its origin: a Soul standing 0.4 m
    /// from that seat is 0.4 m from the seated one, both ways, inside a handshake's reach; before, it was measured from
    /// the bench's origin, 9.5 m off.
    #[test]
    fn a_touch_reaches_a_seated_body_at_its_seat() {
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let imported = import_eden::load(&generated.text).expect("the imported world");
        let (ground, bench) = (imported.nodes["ground"], imported.nodes["building"]);
        let tree = &imported.tree;
        let node = tree.node(tree.handle(bench).unwrap()).unwrap();
        let end_x = testworld::BUILDING_LENGTH / 2 + 1_500;
        let entry = replica::rules::json::parse(&format!(
            r#"{{"slots":{{"middle":{{"admits":"body","at_mm":[0,450,0]}},"end":{{"admits":"body","at_mm":[{end_x},450,0]}}}}}}"#
        ))
        .unwrap();
        let entries = Json::Obj(vec![(plain(node.kind().as_str()).to_owned(), entry)]);
        let place = node.place().unwrap();
        let out = |x: i64, z: i64| {
            let d = place
                .orientation
                .rotate(Vec3::new(x * 1000, 0, z * 1000))
                .unwrap();
            place.position.plus(d).unwrap()
        };
        let seated = Pose {
            frame: Frame {
                node: bench,
                slot: Some(2),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        let standing = Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position: out(end_x, 400),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        };
        let id = |n: u64| Id::new(Scope([0xce; 16]), n).unwrap();
        let feet = Feet(BTreeMap::from([
            (id(1), feet_of(tree, &entries, &seated, 0)),
            (id(2), feet_of(tree, &entries, &standing, 0)),
        ]));
        let d = |a, b| {
            feet.distance(
                id(a),
                &Effector::Held,
                None,
                id(b),
                &Name::new("p").unwrap(),
            )
            .expect("one floor")
        };
        let (to, from) = (d(2, 1), d(1, 2));
        println!("a touch from 0.4 m off the end slot: {to} µm, {from} µm back");
        assert!((to - 400_000).abs() <= 10_000, "to the seated Soul: {to}");
        assert_eq!(to, from);
        // With no entry for the bench its seat is not found: the old measure, from the bench's origin, 9.5 m off.
        assert_eq!(feet_of(tree, &Json::Null, &seated, 0), (bench, [0, 0]));
    }

    /// #8972: a rider's feet are where its seat's run has it now, not where the seat started. The bench of
    /// [`a_touch_reaches_a_seated_body_at_its_seat`], its end seat made to run as a lift's cabin does
    /// (`replica::schedule::F_SEAT_COURSES`): standing 10 s at its own point, then 4 m along the bench's z at 1 m/s to a
    /// far stop it stands at from 14 s to 24 s. A Soul on the ground 0.4 m past the far stop is 0.4 m from the rider
    /// there, both ways, and 4.4 m from it while the seat stands at its start. Before, the rider was measured from where
    /// its seat started at any time: 4.4 m at the far stop too.
    #[test]
    fn a_rider_and_a_body_on_the_ground_are_measured_from_where_the_seat_is_now() {
        use replica::effects::{Body, Change, ChangeRec, Envelope, Part, Rest};
        use replica::schedule::course::{Course, Shape, Station};
        const S: Micros = 1_000_000;
        let generated = testworld::generate(1, 0).expect("the synthetic world");
        let mut imported = import_eden::load(&generated.text).expect("the imported world");
        let (ground, bench) = (imported.nodes["ground"], imported.nodes["building"]);
        let end_x = testworld::BUILDING_LENGTH / 2 + 1_500;
        let station = |z: i64| Station {
            at: Vec3::new(end_x * 1000, 450_000, z),
            dwell: 10 * S,
        };
        let run = Course {
            stations: vec![station(0), station(4_000_000)],
            shape: Shape::ThereAndBack,
            speed: 1_000_000,
            t0: 0,
            within: 1_000 * S,
            going: Default::default(),
        };
        run.load().expect("the run loads");
        let header = Header::read(&imported.log.0).expect("the import's header");
        let tree = &mut imported.tree;
        let set = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node: bench,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: bench,
                    field: replica::schedule::F_SEAT_COURSES,
                    to: replica::encode::Value::Map(BTreeMap::from([(2, run.to_value())])),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let part = replica::encode::Value::Map(BTreeMap::from([
            (1, replica::encode::Value::Bytes(header.hash().to_bytes())),
            (2, replica::encode::Value::Array(vec![set.to_value()])),
        ]));
        let part = Part::read(&replica::encode::encode(&part).unwrap()).unwrap();
        tree.apply(&header, &part).expect("the run is set");
        let tree = &*tree;
        let node = tree.node(tree.handle(bench).unwrap()).unwrap();
        let entry = replica::rules::json::parse(&format!(
            r#"{{"slots":{{"middle":{{"admits":"body","at_mm":[0,450,0]}},"end":{{"admits":"body","at_mm":[{end_x},450,0]}}}}}}"#
        ))
        .unwrap();
        let entries = Json::Obj(vec![(plain(node.kind().as_str()).to_owned(), entry)]);
        let place = node.place().unwrap();
        let out = |x: i64, z: i64| {
            let d = place
                .orientation
                .rotate(Vec3::new(x * 1000, 0, z * 1000))
                .unwrap();
            place.position.plus(d).unwrap()
        };
        let riding = Pose {
            frame: Frame {
                node: bench,
                slot: Some(2),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        let standing = Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position: out(end_x, 4_400),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        };
        let id = |n: u64| Id::new(Scope([0xce; 16]), n).unwrap();
        let apart = |now: Micros| {
            let feet = Feet(BTreeMap::from([
                (id(1), feet_of(tree, &entries, &riding, now)),
                (id(2), feet_of(tree, &entries, &standing, now)),
            ]));
            let d = |a, b| {
                feet.distance(
                    id(a),
                    &Effector::Held,
                    None,
                    id(b),
                    &Name::new("p").unwrap(),
                )
                .expect("one floor")
            };
            let (to, from) = (d(2, 1), d(1, 2));
            assert_eq!(to, from, "at {now} µs");
            to
        };
        let (at_start, at_far) = (apart(5 * S), apart(18 * S));
        println!(
            "from the ground to the rider: {at_start} µm at its start, {at_far} µm at its far stop"
        );
        assert!(
            (at_start - 4_400_000).abs() <= 10_000,
            "at its start: {at_start}"
        );
        assert!(
            (at_far - 400_000).abs() <= 10_000,
            "at its far stop: {at_far}"
        );
    }
}

#[cfg(test)]
mod fed_tests {
    use super::*;

    /// #7584: a carrier walks beside a fed part as a body of its own size class. A post 76 mm square, its face 240 mm
    /// off the walk's line: a small body (200 mm) passes it, a standard one (280 mm) does not; 300 mm off, both do.
    #[test]
    fn a_walk_beside_a_fed_part_is_judged_by_the_walkers_own_class() {
        use replica::kinds::sizes::Size;
        let post = |off: i64| {
            let (x, z) = (1_000_000, off * 1000 + 38_000);
            sim::activity::carry::Fixed::new(vec![[
                [x - 38_000, z - 38_000],
                [x + 38_000, z - 38_000],
                [x + 38_000, z + 38_000],
                [x - 38_000, z + 38_000],
            ]])
        };
        let (a, b) = (Vec3::ZERO, Vec3::new(2_000_000, 0, 0));
        let walks = |off: i64, size: Size| walks_beside(&post(off), a, b, size.radius_mm());
        assert!(walks(240, Size::Small), "a small body passes 240 mm off");
        assert!(!walks(240, Size::Standard), "a standard body does not");
        assert!(
            walks(300, Size::Standard),
            "300 mm off, a standard body passes"
        );
        assert!(!walks(300, Size::Large), "a large one does not");
    }

    /// Review of #5386: a fed part's holds are said without the carrier who let go; on the way back it is said again
    /// only once it reaches its hold from where it stands, and a carrier who has left the crew is never said again.
    #[test]
    fn a_carrier_who_let_go_is_said_again_only_within_reach_and_only_while_a_member() {
        let id = |n| Id::new(replica::ids::Scope([1; 16]), n).expect("an id");
        let hold = |n| grips::Hold {
            body: id(n),
            grip: format!("g{n}"),
            at: Vec3::ZERO,
            hands: [Vec3::ZERO; 2],
        };
        let holds = |hs: Vec<grips::Hold>| Holds {
            load: id(9),
            phase: grips::CARRY.to_owned(),
            since: 0,
            until: None,
            holds: hs,
        };
        let full = holds(vec![hold(1), hold(2)]);
        let said = holds(vec![hold(1)]);
        let both = [id(1), id(2)];
        let bodies = |h: Vec<grips::Hold>| h.into_iter().map(|h| h.body).collect::<Vec<_>>();
        // On the slide, where it has let go: not said, though it reaches.
        assert_eq!(
            bodies(fed_said(&full, &said, &[id(2)], &both, &|_| true)),
            [id(1)]
        );
        // Back before where it let go: said again only where it reaches its hold.
        assert_eq!(
            bodies(fed_said(&full, &said, &[], &both, &|_| false)),
            [id(1)]
        );
        assert_eq!(
            bodies(fed_said(&full, &said, &[], &both, &|_| true)),
            [id(1), id(2)]
        );
        // One who left the crew meanwhile is not said again, within reach or not.
        assert_eq!(
            bodies(fed_said(&full, &said, &[], &[id(1)], &|_| true)),
            [id(1)]
        );
        let said = holds(vec![hold(2)]);
        assert_eq!(
            bodies(fed_said(&full, &said, &[], &[id(2)], &|_| true)),
            [id(2)]
        );
    }
}

#[cfg(test)]
mod aside_tests {
    use super::*;

    /// #5571: a crew carrying a 2 m board east is stopped before a wall (x 0.6 m to 1.0 m, z -0.5 m to 1.6 m) on its
    /// way to a goal 6 m east. A metre north clears the step aside, but the way on from there to the goal meets the
    /// wall. With the goal, that point is not named, and every point named leaves the way on clear; without it (as
    /// before), it is named first.
    #[test]
    fn the_points_named_leave_the_way_on_to_the_goal_clear() {
        let load = Load::board();
        let span = sim::activity::carry::SPAN;
        let m = 1_000_000;
        let wall = [
            [600_000, -500_000],
            [1_000_000, -500_000],
            [1_000_000, 1_600_000],
            [600_000, 1_600_000],
        ];
        let fixed = Fixed::new(vec![wall]);
        let from: Ends = ([0, 0], [-span, 0]);
        let bodies = [from.0, from.1];
        let goal: Ends = ([6 * m, 0], [6 * m - span, 0]);
        let at = (Vec3::ZERO, &bodies[..], &[][..]);
        assert!(
            !swing_clear(&fixed, &load, from, goal, true, &[], &[]),
            "the straight way meets the wall"
        );
        let before = clear_aside(&fixed, (&load, &[]), from, [1, 0], at, None, (&[], &[]));
        assert_eq!(
            before.first(),
            Some(&[0, m]),
            "as before: a metre north first: {before:?}"
        );
        let named = clear_aside(
            &fixed,
            (&load, &[]),
            from,
            [1, 0],
            at,
            Some((goal, true)),
            (&[], &[]),
        );
        let first = ([0, m], [-span, m]);
        assert!(
            !swing_clear(&fixed, &load, first, goal, true, &[], &[]),
            "north: the way on meets the wall"
        );
        assert!(
            !named.is_empty() && !named.contains(&[0, m]),
            "not north: {named:?}"
        );
        for p in &named {
            let shifted = ([p[0], p[1]], [p[0] - span, p[1]]);
            assert!(
                swing_clear(&fixed, &load, shifted, goal, true, &[], &[]),
                "{p:?}: the way on is clear"
            );
        }
    }
}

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
mod out_from_tests {
    use super::*;

    /// #7576 on a beam between two columns (not the shade): a 2.4 m beam carried along x, its ends at z = ±1.2 m, two
    /// 0.1 m columns at x = 0.85 m on its ends' lines, a body's room 0.25 m. The crew walked in to x = 0.6 m stands 0.3 m
    /// beyond (the ends at z = ±1.5 m). Walked out to x = 2 m, an end's straight way at its plain place passes the
    /// column's room, so the walk keeps the ends beyond; walked on from open ground, they come back in.
    #[test]
    fn a_beam_walked_out_from_between_its_columns_keeps_its_ends_beyond_until_its_way_is_clear() {
        const SPAN: i64 = 2_400_000;
        const ROOM: i64 = 250_000;
        let column = [850_000, 1_200_000];
        // The back end's straight way, x from `x0` to `x1`, beyond its place by `from` at the start and `out` at the
        // end: whether it keeps clear of the column's room (a 0.1 m square, its centre `column`).
        let way_clear = |x0: i64, x1: i64, from: i64, out: i64| {
            (0..=100).all(|k| {
                let x = x0 + (x1 - x0) * k / 100;
                let z = SPAN / 2 + from + (out - from) * k / 100;
                let (dx, dz) = (
                    ((x - column[0]).abs() - 50_000).max(0),
                    ((z - column[1]).abs() - 50_000).max(0),
                );
                i128::from(dx).pow(2) + i128::from(dz).pow(2) >= i128::from(ROOM).pow(2)
            })
        };
        let from = 300_000;
        // Walked out to 2 m: back in at once would cross the column's room; half way in, still; kept beyond, clear.
        assert!(!way_clear(600_000, 2_000_000, from, 0));
        assert_eq!(
            least_clear(from, |o| way_clear(600_000, 2_000_000, from, o)),
            from
        );
        // Walked on from 2 m to 3 m, open ground: back to their places.
        assert_eq!(
            least_clear(from, |o| way_clear(2_000_000, 3_000_000, from, o)),
            0
        );
        // The span its ends keep follows: kept beyond on the walk out, eased back in on the next.
        let led = |out_from: i64, out: i64| Led {
            front: Id::new(replica::ids::Scope([1; 16]), 1).expect("an id"),
            walk: Id::new(replica::ids::Scope([1; 16]), 2).expect("an id"),
            turn: None,
            from: 0,
            goal: None,
            out,
            out_from,
        };
        let beyond = SPAN + 2 * from;
        assert_eq!(
            span_kept(SPAN, &led(from, from), SPAN),
            beyond,
            "never pulled in walking out"
        );
        assert_eq!(
            span_kept(SPAN, &led(from, 0), beyond),
            beyond,
            "starts where it stands"
        );
        assert_eq!(
            span_kept(SPAN, &led(from, 0), SPAN),
            SPAN,
            "and comes in to its places"
        );
        assert_eq!(
            span_kept(SPAN, &led(from, 0), SPAN - 100_000),
            SPAN,
            "never nearer than its own span"
        );
        // The walk in that took it beyond: from its places out, as before.
        assert_eq!(span_kept(SPAN, &led(0, from), SPAN), SPAN);
        assert_eq!(span_kept(SPAN, &led(0, from), beyond + 100_000), beyond);
    }
}

#[cfg(test)]
mod joint_tests {
    use super::*;

    /// #6501 point 1: a step of the load refused for a reason that is not its ground's (a pose that cannot be made,
    /// `carry-pose`) holds the crew, named, and takes no step: the bodies never step on without the load.
    #[test]
    fn a_step_refused_for_a_pose_that_cannot_be_made_holds_the_crew() {
        let mut mint = Minter::new(Scope([7; 16]));
        let mut id = || mint.mint().unwrap();
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let header = Header::read(&fixture).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let everyone = replica::world_model::Audience::Everyone;
        let mut carry = Carry::new(id(), id(), id(), everyone, header, rules);
        // Held off its carriers by more than a turned offset can be: turning it is refused.
        carry.held = Some((
            Vec3::new(i64::MAX, 0, i64::MAX),
            replica::pose::Quat::IDENTITY,
        ));
        let (front, back) = (Vec3::new(1_000_000, 0, 1_000_000), Vec3::ZERO);
        let held = joint_step(&mut carry, 50_000, (front, back), &Fixed::new(Vec::new()));
        let held = held.expect("the crew is held");
        assert!(held.said.contains("carry-pose"), "{}", held.said);
        assert!(held.way.is_none());
        assert!(
            carry.staged.is_none() && carry.track.is_empty(),
            "no step taken"
        );
    }

    /// #8961: a carry stopped on its walk says what was compared last, whole or not at all. Fails on main, where words
    /// past an answer's 240 bytes were cut where they reached it, inside a word or a number (a height cut short reads
    /// as another height).
    #[test]
    fn i8961_carry_blocked_words_drop_what_was_compared_whole() {
        let mut mint = Minter::new(Scope([0xab; 16]));
        let mut id = || mint.mint().unwrap();
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let header = Header::read(&fixture).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let everyone = replica::world_model::Audience::Everyone;
        let carry = Carry::new(id(), id(), id(), everyone, header, rules);
        let thing = Some(id());
        let rest = Vec3::new(-12_345_678, 0, 23_456_789);
        let aside = [[-11_222_333, 24_555_666], [-13_444_555, 22_666_777]];
        let said = "the load between (-12950, 23300) and (-11750, 23620) mm, from 150 to 1835 mm above the floor, \
                    meets the box at (-12000, 23000) mm, from 1700 to 1900 mm above the floor";
        let words = blocked_words(&carry, thing, said, rest, &aside, true);
        let sent = replica::intents::answer_detail(&words).unwrap();
        assert_eq!(sent, words, "nothing of it is cut");
        let next = format!(
            ", then carry to {} -11.222,24.555 or -13.444,22.666, then on",
            show(carry.activity)
        );
        assert!(sent.ends_with(&next), "the next is whole and last: {sent}");
        // With what was compared after it, the words pass 240 bytes: that tail is the part left out.
        assert!(words.len() + 2 + said.len() > replica::intents::DETAIL_MOST);
        assert!(!sent.contains("from 150"), "{sent}");
        // Short words still fit whole after the next.
        let short = blocked_words(&carry, thing, "it met a box", rest, &aside, true);
        assert!(short.ends_with("; it met a box"), "{short}");
        assert!(short.len() <= replica::intents::DETAIL_MOST);
        // #9505: a world whose kinds join no parts refuses every `part take`, so none is named: what was met, where
        // the load is and the points aside stay.
        let plain = blocked_words(&carry, thing, "", rest, &aside, false);
        assert!(
            !plain.contains("part take") && !plain.contains("next:"),
            "{plain}"
        );
        assert!(
            plain.ends_with(
                "; set down at -12.345,23.456 m; clear aside: -11.222,24.555 or -13.444,22.666"
            ),
            "{plain}"
        );
        let none = blocked_words(&carry, thing, "", rest, &[], false);
        assert!(none.ends_with("; set down at -12.345,23.456 m"), "{none}");
    }

    /// #8725: a crew's lift of a thing a body uses a place of is refused by the same rule as one body's take, naming the
    /// user and the way out: another's is asked to leave, a carrier's own is told to leave it. Once the user has left,
    /// the lift is judged on. A thing that is no load is said so first.
    #[test]
    fn i8725_a_crew_never_lifts_a_thing_in_use() {
        let (town, ground) = crate::testbodies::town().expect("the test world");
        let at = |x: i64| Vec3::new(x, 0, 30_000_000);
        let thing = town
            .tree
            .handle(ground)
            .and_then(|h| town.tree.children(h)?.first().copied())
            .and_then(|h| town.tree.node(h))
            .expect("a thing on the ground")
            .id();
        const CHAIR: &str = include_str!("../../replica/fixtures/seats/chair.diag");
        let chair = replica::effects::fixture_bytes(CHAIR).unwrap();
        let chair = replica::encode::decode(&chair).unwrap().value;
        let mut slots = Slots::new();
        slots
            .add(sim::slots::PlaceAt {
                thing,
                place: replica::moves::Place::from_value(&chair).expect("reads"),
                point: Vec3::new(-36_000_000, 450_000, 30_000_000),
                facing: replica::pose::Quat::IDENTITY,
                floor: ground,
                more: Vec::new(),
                turns: Vec::new(),
                yaw: 0,
            })
            .expect("a place");
        let body = crate::testbodies::body();
        let frame = replica::pose::Frame {
            node: ground,
            slot: None,
        };
        let placed = town.surfaces[&ground]
            .place(body, frame, at(-36_000_000), replica::pose::Quat::IDENTITY)
            .expect("placed");
        let leg = |n: &str| replica::bodies::Resource {
            name: replica::encode::Name::new(n).expect("a fixed name"),
            class: replica::bodies::Class::Locomotion,
            slot: None,
        };
        let family = replica::bodies::Family {
            name: replica::encode::Name::new("souls:humanoid").expect("a fixed name"),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let mut c = Controller::new();
        c.add(family, placed).expect("added");
        let sit = sim::controller::Stance::Sit;
        slots
            .restore(&mut c, body, (thing, None), None, None, sit, 0)
            .expect("seated");

        let mut mint = Minter::new(Scope([6; 16]));
        let (front, back) = (mint.mint().unwrap(), mint.mint().unwrap());
        let mut e = engine();
        let lift = |e: &Engine, c: &Controller, slots: &Slots, front: Id| {
            let ends = ((front, at(-37_000_000)), (back, at(-35_000_000)));
            e.lift_check(c, &town.tree, slots, ground, ends, &[], 2, thing, None, 0)
                .map_or_else(Told::words_only, |_| refusal("lifted", String::new()))
        };
        let why = lift(&e, &c, &slots, front);
        assert_eq!(why.name, "lift-not-a-load", "{}", why.detail);
        let kind = town
            .tree
            .handle(thing)
            .and_then(|h| town.tree.node(h))
            .map(|n| plain(n.kind().as_str()).to_owned())
            .expect("its kind");
        e.loads.insert(kind, Load::board());
        let why = lift(&e, &c, &slots, body);
        assert_eq!(why.name, sim::slots::THING_IN_USE, "{}", why.detail);
        assert!(why.detail.contains("next: leave it"), "{}", why.detail);
        let why = lift(&e, &c, &slots, front);
        assert_eq!(why.name, sim::slots::THING_IN_USE, "{}", why.detail);
        assert!(why.detail.contains(&show(body)), "{}", why.detail);
        assert!(why.detail.contains("next: ask"), "{}", why.detail);
        slots.release_body(body);
        let why = lift(&e, &c, &slots, front);
        assert_ne!(why.name, sim::slots::THING_IN_USE, "free");
        // #8833: a load that is not a child of the floor its carriers stand on (in a container, on another floor) is
        // refused before any grip is measured, with no place in its words or beside them. That is what lets a carrier
        // the refusal does not name be answered a grip's words with no hiding check ([`grip_told`]).
        let ends = ((front, at(-37_000_000)), (back, at(-35_000_000)));
        let asker = Some((front, ground));
        let t = e
            .lift_check(&c, &town.tree, &slots, back, ends, &[], 2, thing, asker, 0)
            .map(|_| ())
            .expect_err("not on that floor");
        assert_eq!(t.place, None);
        assert_eq!(t.refusal.name, "carry-grip-out-of-reach");
        assert!(
            t.refusal
                .detail
                .ends_with("is not on the floor its carriers stand on"),
            "{}",
            t.refusal.detail
        );
        assert!(
            !t.refusal.detail.contains("stand at"),
            "{}",
            t.refusal.detail
        );
    }

    /// An engine with no kinds.
    fn engine() -> Engine {
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        Engine::new(
            Header::read(&fixture).unwrap(),
            rules,
            Vec::new(),
            Scope([8; 16]),
        )
    }

    #[test]
    fn i9352_prepared_slide_uses_the_same_floor_as_the_active_carry() {
        let im = import_eden::load(seated_floor_tests::FACTS).unwrap();
        let mut e = engine();
        let crew = im.nodes["e_stand"];
        let floor = im.nodes["e_hall/floor-0"];
        let carry = Carry::new(
            crew,
            im.nodes["e_part"],
            floor,
            replica::world_model::Audience::Everyone,
            e.header.clone(),
            e.rules.clone(),
        );
        assert_ne!(e.crew_ground(&im.tree, crew), Some(floor));
        e.carries.insert(crew, carry);
        assert_eq!(e.crew_ground(&im.tree, crew), Some(floor));
        let preparing = e.carries.remove(&crew).unwrap();
        let effect = replica::effects::Part::read(&im.log.1)
            .unwrap()
            .effects
            .remove(0);
        e.carry_landings.insert(
            crew,
            (
                preparing,
                LandingIdentity {
                    transfer: effect,
                    release: None,
                    holders: Vec::new(),
                },
            ),
        );
        assert_eq!(e.crew_ground(&im.tree, crew), Some(floor));
    }

    /// #9963: a set-in's holders are read on the ground its way runs on. On open ground that is the ground its crew's
    /// node lives on, so nothing is read elsewhere than before; on a building's floor it is the floor.
    #[test]
    fn i9963_a_set_ins_holders_are_read_on_the_ground_its_way_runs_on() {
        let im = import_eden::load(seated_floor_tests::FACTS).unwrap();
        let mut e = engine();
        // Stands for a crew: a node on the open ground, as a crew's is.
        let (crew, part) = (im.nodes["e_hall"], im.nodes["e_part"]);
        let (open, floor) = (im.nodes["ground"], im.nodes["e_hall/floor-1"]);
        assert_eq!(e.crew_ground(&im.tree, crew), Some(open), "no set-in");
        e.asm = Some(crate::assembly::Assembly::new(
            e.header.clone(),
            e.rules.clone(),
            Default::default(),
        ));
        for on in [open, floor] {
            let asm = e.asm.as_mut().unwrap();
            asm.sets_in_on(crew, part, on);
            assert_eq!(e.crew_ground(&im.tree, crew), Some(on));
        }
    }

    /// A `carry:set-down` of crew `activity`.
    fn set_down(id: &mut impl FnMut() -> Id, activity: Id) -> Act {
        Act {
            id: id(),
            soul: id(),
            body: id(),
            verb: Verb::of("carry:set-down").unwrap(),
            target: Some(activity),
            params: BTreeMap::new(),
        }
    }

    /// #6501: a set-down asked while the world's break-off is kept for its landing waits for it; once the carry is no
    /// longer kept so (its crew walked it on, or bodies came under the load), the set-down runs again at once, judged
    /// as any other, never left to its deadline. One whose landing was refused never waits.
    #[test]
    fn a_set_down_waiting_for_a_break_off_runs_again_once_the_carry_is_no_longer_kept_for_it() {
        let mut mint = Minter::new(Scope([9; 16]));
        let mut id = || mint.mint().unwrap();
        let mut e = engine();
        let a = id();
        e.kept_judged.insert(a);
        assert!(e.waits_for_break_off(a), "kept while judged: waits");
        let act = set_down(&mut id, a);
        e.hold(a, &act);
        assert!(e.reruns().is_empty(), "held meanwhile");
        assert!(e.no_break_off(a), "it was kept for its landing");
        let again = e.reruns();
        assert_eq!(again.len(), 1, "the set-down runs again at once");
        assert_eq!(again[0].id, act.id);
        assert!(!e.waits_for_break_off(a), "and waits no more");
        assert!(!e.no_break_off(a), "nothing else to release");
        // A landing refused keeps the load held: a set-down then is judged, and refused, at once.
        e.kept_judged.insert(a);
        e.refused.insert(a);
        assert!(!e.waits_for_break_off(a), "a refused landing: no wait");
    }
}

#[cfg(test)]
mod one_floor_tests {
    use super::*;
    use replica::effects::{Body, Change, ChangeRec, Envelope, Part, Rest};
    use replica::schedule::course::{Course, Shape, Station};

    /// #8784: a lift is made with every member on the front's floor, and never on a floor that keeps a course, or
    /// stands on a node that does. Each refusal names what to do in at most [`WORDS_MOST`] bytes.
    #[test]
    fn a_lift_is_refused_with_members_on_several_floors_and_on_a_floor_that_moves() {
        const S: Micros = 1_000_000;
        let mut im = import_eden::load(seated_floor_tests::FACTS).unwrap();
        let (hall, low, high) = (
            im.nodes["e_hall"],
            im.nodes["e_hall/floor-0"],
            im.nodes["e_hall/floor-1"],
        );
        let crew = im.nodes["e_part"];
        assert!(one_floor(&im.tree, crew, high, Some(high)).is_ok());
        for members in [None, Some(low)] {
            let apart = one_floor(&im.tree, crew, high, members).unwrap_err();
            assert_eq!(apart.name, "carry-floors-apart");
            assert!(
                apart.detail.len() <= WORDS_MOST && apart.detail.contains("; next: walk each"),
                "{}",
                apart.detail
            );
        }
        // The building is given a course (a deck that sails): its floors move with it.
        let station = |x: i64| Station {
            at: Vec3::new(x, 0, 0),
            dwell: 10 * S,
        };
        let run = Course {
            stations: vec![station(0), station(5_000_000)],
            shape: Shape::ThereAndBack,
            speed: 1_000_000,
            t0: 0,
            within: 1_000 * S,
            going: Default::default(),
        };
        let header = Header::read(&im.log.0).expect("the import's header");
        let set = Effect {
            envelope: Envelope {
                sequence: im.tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node: hall,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: hall,
                    field: replica::schedule::F_COURSE,
                    to: run.to_value(),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let part = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![set.to_value()])),
        ]));
        let part = Part::read(&replica::encode::encode(&part).unwrap()).unwrap();
        im.tree.apply(&header, &part).expect("the course is set");
        let moves = one_floor(&im.tree, crew, high, Some(high)).unwrap_err();
        assert_eq!(moves.name, "carry-floor-moves");
        assert!(
            moves.detail.len() <= WORDS_MOST
                && moves.detail.contains(&show(hall))
                && moves.detail.contains("; next: lift it where it is still"),
            "{}",
            moves.detail
        );
    }

    #[test]
    fn words_are_cut_at_a_characters_edge() {
        assert_eq!(bounded("short".into()), "short");
        let long = bounded("é".repeat(200));
        assert!(long.len() <= WORDS_MOST && long.ends_with("..."), "{long}");
    }
}

#[cfg(test)]
mod one_frame_tests {
    use super::*;
    use replica::pose::{Frame, Pose, Quat, Support};

    fn body(id: Id, node: Id, at: Vec3) -> sim::mover::Body {
        sim::mover::Body {
            height_mm: 1_700,
            id,
            pose: Pose {
                frame: Frame { node, slot: None },
                position: at,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: node,
                    height: 0,
                },
            },
            linear: Vec3::ZERO,
            piece: 0,
            tri: 0,
        }
    }

    /// #9122: a crew split by a doorway is read in one frame. Its front stands just inside a building (on the lowest
    /// floor's node, in that floor's frame), its back outside on the open ground 2 m from it. Read in the carry's own
    /// frame the two are 2 m apart and the carry is not stretched; as each is written (main) the front is read in the
    /// floor's frame as if it were the ground's, somewhere else, and the carry breaks off `souls:carriers-apart`. A
    /// bystander inside the door stands under a load that would land there, read where it is (main: no body on another
    /// node was ever under a load); one a storey up over the same spot does not.
    #[test]
    fn a_crew_split_by_a_doorway_and_the_bodies_round_it_are_read_in_the_carrys_frame() {
        const M: i64 = 1_000_000;
        let w = testworld::generate(1, 40).expect("a world");
        let im = import_eden::load(&w.text).expect("the world loads");
        let tree = &im.tree;
        let (ground, floor, upper) = (
            im.nodes["ground"],
            im.nodes["building/floor-0"],
            im.nodes["building/floor-1"],
        );
        let x = sim::ground::scene::xform_to(
            tree,
            tree.handle(floor).unwrap(),
            tree.handle(ground).unwrap(),
        )
        .unwrap();
        let inside = Vec3::new(M, 0, M);
        let f = x.point(inside).unwrap();
        let k = Vec3::new(f.x + 2 * M, f.y, f.z);
        let mut mint = Minter::new(Scope([0x91; 16]));
        let mut id = || mint.mint().unwrap();
        let (front, back, by, above) = (id(), id(), id(), id());
        let leg = |n: &str| replica::bodies::Resource {
            name: Name::new(n).expect("a fixed name"),
            class: replica::bodies::Class::Locomotion,
            slot: None,
        };
        let family = || replica::bodies::Family {
            name: Name::new("souls:humanoid").expect("a fixed name"),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let near = Vec3::new(M + 300_000, 0, M);
        let mut c = Controller::new();
        for b in [
            body(front, floor, inside),
            body(back, ground, k),
            body(by, floor, near),
            // A floor's node is at its building's origin: a body upstairs has its storey's height in its own y.
            body(above, upper, Vec3::new(near.x, 3 * M, near.z)),
        ] {
            c.add(family(), b).expect("added");
        }
        // The joint's reading: both ends in the carry's frame (the open ground's, where it was lifted).
        let (fo, ko) = (
            stands_on(tree, &c, ground, front).unwrap(),
            stands_on(tree, &c, ground, back).unwrap(),
        );
        // Carried through the tree's root, so within a few µm of the direct move.
        let close = |a: Vec3, b: Vec3| {
            (a.x - b.x).abs() <= 10 && (a.y - b.y).abs() <= 10 && (a.z - b.z).abs() <= 10
        };
        assert!(close(fo, f) && ko == k, "{fo:?} {f:?} {ko:?} {k:?}");
        let raw = stands(&c, front).unwrap();
        assert_eq!(raw, (floor, inside), "as it is written: the floor's frame");
        assert_ne!(inside, f, "the floor's frame is not the open ground's");
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let everyone = replica::world_model::Audience::Everyone;
        let header = Header::read(&fixture).unwrap();
        let mut carry = Carry::new(id(), id(), ground, everyone, header, rules);
        carry.span = 2 * M;
        assert!(!carry.stretched(fo, ko), "2 m apart, as at the lift");
        assert!(
            carry.stretched(raw.1, ko),
            "main: read as written, torn apart"
        );
        // The bodies round it: where a load would land just inside the door.
        let q = |dx: i64, dz: i64| [f.x + dx, f.z + dz];
        let outline = [q(-M, -M), q(M, -M), q(M, M), q(-M, M)];
        let crew = [front, back];
        let given = |thing: Id, slot: u64| (thing == floor && slot == 9).then_some(near);
        let points = |_: &Tree, thing, slot| {
            given(thing, slot).map(|at| sim::setdown::Given { at, stand: at })
        };
        let places = carry_room::PlacesNow {
            points: &points,
            now: 0,
        };
        let under_at = |level: i64| under(&c, tree, (ground, level), &outline, &crew, places);
        assert_eq!(
            under_at(f.y),
            BTreeSet::from([by]),
            "the one inside the door, not the one upstairs"
        );
        assert!(
            !under_at(f.y + 3 * M).contains(&by),
            "a load a storey up is not over it"
        );
        // #9224: one seated in a place its thing lists no point for is under it where the thing's entry puts it, and in
        // nobody's way where nothing says where the place is.
        // The same for a carrier's way in a turn, here from its place to theirs (`by` stands there too, as a carrier).
        let ways = [(front, vec![f, x.point(near).unwrap()]), (by, Vec::new())];
        for (who, slot) in [(id(), 10), (id(), 9)] {
            let mut b = body(who, floor, Vec3::ZERO);
            b.pose.frame.slot = Some(slot);
            b.pose.support = Support::Slot;
            c.add(family(), b).expect("added");
            let found = under(&c, tree, (ground, f.y), &outline, &crew, places);
            assert_eq!(found.contains(&who), slot == 9, "place {slot}");
            let turn = turning::check_turn_room(tree, &c, ground, &ways, places);
            let named = turn.is_err_and(|r| r.detail.contains(&show(who)));
            assert_eq!(named, slot == 9, "place {slot}: in a turn's way");
        }
        let on = Onto::of(ground);
        assert_eq!(beside_in(tree, &c, (&on, f.y), above), None);
        let at = beside_in(tree, &c, (&on, f.y), by).expect("beside the carry");
        let there = x.point(near).unwrap();
        assert!(
            (at[0] - there.x).abs() <= 10 && (at[1] - there.z).abs() <= 10,
            "placed where it is: {at:?} {there:?}"
        );
    }
}

#[cfg(test)]
mod hand_over_tests {
    use super::*;
    use replica::pose::{Frame, Pose, Quat, Support};

    fn body(id: Id, node: Id, at: Vec3) -> sim::mover::Body {
        sim::mover::Body {
            height_mm: 1_700,
            id,
            pose: Pose {
                frame: Frame { node, slot: None },
                position: at,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: node,
                    height: 0,
                },
            },
            linear: Vec3::ZERO,
            piece: 0,
            tri: 0,
        }
    }

    /// #9123: when a carry is handed over, and which step onto another floor a member may take. A carry lifted on the
    /// open ground is handed to a building's lowest floor at the tick both its carriers stand there: not while one is
    /// still outside, not with a step of it unwritten, and not again once it works there. A member's step from the
    /// open ground onto that floor at its own level may be taken; one that would stand it a storey up may not. Main
    /// has neither: a carry keeps the frame of its lift for good.
    #[test]
    fn a_carry_is_handed_over_when_every_carrier_stands_on_the_new_floor() {
        const M: i64 = 1_000_000;
        let w = testworld::generate(1, 40).expect("a world");
        let im = import_eden::load(&w.text).expect("the world loads");
        let tree = &im.tree;
        let (ground, floor, upper) = (
            im.nodes["ground"],
            im.nodes["building/floor-0"],
            im.nodes["building/floor-1"],
        );
        let x = sim::ground::scene::xform_to(
            tree,
            tree.handle(floor).unwrap(),
            tree.handle(ground).unwrap(),
        )
        .unwrap();
        let inside = Vec3::new(M, 0, M);
        let f = x.point(inside).unwrap();
        let outside = Vec3::new(f.x + 2 * M, f.y, f.z);
        let mut mint = Minter::new(Scope([0x92; 16]));
        let mut id = || mint.mint().unwrap();
        let (front, back) = (id(), id());
        let leg = |n: &str| replica::bodies::Resource {
            name: Name::new(n).expect("a fixed name"),
            class: replica::bodies::Class::Locomotion,
            slot: None,
        };
        let family = || replica::bodies::Family {
            name: Name::new("souls:humanoid").expect("a fixed name"),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let world = |back_at: (Id, Vec3)| {
            let mut c = Controller::new();
            c.add(family(), body(front, floor, inside)).expect("added");
            c.add(family(), body(back, back_at.0, back_at.1))
                .expect("added");
            c
        };
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let everyone = replica::world_model::Audience::Everyone;
        let header = Header::read(&fixture).unwrap();
        let mut carry = Carry::new(id(), id(), ground, everyone, header, rules);
        let crew = [front, back];
        let split = world((ground, outside));
        assert_eq!(handed_to(tree, &split, &carry, &crew), None, "one outside");
        let both = world((floor, Vec3::new(3 * M, 0, M)));
        assert_eq!(handed_to(tree, &both, &carry, &crew), Some(floor));
        carry.staged = Some(sim::activity::carry::Staged {
            node: (f, Quat::IDENTITY),
            sample: (f, Quat::IDENTITY),
            lift: None,
        });
        assert_eq!(
            handed_to(tree, &both, &carry, &crew),
            None,
            "a step unwritten"
        );
        // The tick writes the step its crew took, then hands the carry over: with the step written (here to a tree
        // that has no node for it; the step is taken off the carry either way) it is handed over in that tick.
        let mut written = tree.frozen();
        let _ = carry.write_staged(&mut written, 1_000);
        assert_eq!(
            handed_to(tree, &both, &carry, &crew),
            Some(floor),
            "the step written"
        );
        carry.move_onto(tree, floor).expect("handed over");
        assert_eq!(carry.ground, floor);
        assert_eq!(
            handed_to(tree, &both, &carry, &crew),
            None,
            "it works there"
        );

        // A member's step onto another floor, read in the frame of a carry on the open ground.
        let carry = {
            let header = Header::read(&fixture).unwrap();
            let rules = Rules {
                sizes: Default::default(),
                kinds: BTreeMap::new(),
                souls: BTreeSet::new(),
                audiences: BTreeMap::new(),
                plain: Default::default(),
                lends: Default::default(),
            };
            let everyone = replica::world_model::Audience::Everyone;
            Carry::new(carry.activity, carry.board, ground, everyone, header, rules)
        };
        let was = body(front, ground, Vec3::new(f.x + 300_000, f.y, f.z));
        let level = Some([was, body(front, floor, inside)]);
        assert!(may_cross(tree, &carry, carry.activity, level, floor));
        // A floor's node is at its building's origin: a body upstairs has its storey's height in its own y.
        let up = Some([
            was,
            body(front, upper, Vec3::new(inside.x, 3 * M, inside.z)),
        ]);
        assert!(!may_cross(tree, &carry, carry.activity, up, upper));
        assert!(!may_cross(tree, &carry, carry.activity, None, floor));
    }
}

#[cfg(test)]
mod seated_floor_tests {
    use super::*;

    /// A building of two floors 3 m apart; upstairs a stand with one slot 0.9 m up, and a part seated in it.
    pub(super) const FACTS: &str = r#"{
      "format": "souls/import-eden/1",
      "kinds": [{"ref": "core-hall@1", "hash": "aa", "name": "core:hall", "form": "point"},
                {"ref": "core-stand@1", "hash": "ab", "name": "core:stand", "form": "point"},
                {"ref": "core-part@1", "hash": "ac", "name": "core:part", "form": "point"}],
      "things": [
        {"id": "e_hall", "def": "core-hall@1", "ref": "core-hall@1", "parent": null, "pose": [0, 0, 0, 0],
         "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-hall",
         "floors": [{"level": 0, "y": 0, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]},
                    {"level": 1, "y": 3000, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}],
         "rooms": [{"id": "low", "name": "Low", "floor": 0, "pose": [0, 0, 0, 0], "height": 2400,
                    "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]},
                   {"id": "high", "name": "High", "floor": 1, "pose": [0, 3000, 0, 0], "height": 2400,
                    "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}]},
        {"id": "e_stand", "def": "core-stand@1", "ref": "core-stand@1", "parent": "e_hall",
         "pose": [3000, 0, 3000, 0], "world": [3000, 3000, 3000, 0], "scale_ppm": 1000000,
         "slot": {"room": "high"}, "name": "stand", "slots": [{"n": 1, "at": [0, 900, 0], "yaw": 0}]},
        {"id": "e_part", "def": "core-part@1", "ref": "core-part@1", "parent": "e_stand",
         "pose": [0, 900, 0, 0], "world": [3000, 3900, 3000, 0], "scale_ppm": 1000000,
         "slot": {"n": 1}, "name": "part"}
      ],
      "doors": [],
      "places": [],
      "bake": {"things": 3},
      "byRef": {"core-hall@1": 1, "core-stand@1": 1, "core-part@1": 1}
    }"#;

    /// #8766: a part seated on an upper floor is as high as it is over that floor (0.85 to 0.95 m), where a carried
    /// load meets it, and is read from another height of its building with the floor's own boxes. Measured from the
    /// building's origin, as it was (no level given), it stood 3.85 m up and no load upstairs met it.
    #[test]
    fn a_part_seated_upstairs_is_as_high_as_it_is_over_its_own_floor() {
        const UP: i64 = 3_000_000;
        let im = import_eden::load(FACTS).unwrap();
        let (tree, upper) = (&im.tree, im.nodes["e_hall/floor-1"]);
        let part = tree.node(tree.handle(im.nodes["e_part"]).unwrap()).unwrap();
        let kind = part.kind();
        let load = Load {
            half: Vec3::new(1_000_000, 50_000, 50_000),
            ..Load::board()
        };
        let loads = BTreeMap::from([(plain(kind.as_str()).to_owned(), load)]);
        let before = seated(tree, &loads, upper, None).unwrap();
        assert_eq!(before.fixed.heights, vec![[UP + 850_000, UP + 950_000]]);
        let (fixed, now) = fixed_seated(tree, &loads, upper).unwrap();
        assert_eq!(fixed.level(), Some(UP));
        assert_eq!(now.fixed.heights, vec![[850_000, 950_000]]);
        assert_eq!(now.parts[0].2, [UP + 850_000, UP + 950_000]);
        assert!(fixed.heights.contains(&[850_000, 950_000]));
        assert!(
            fixed
                .seen_from(0)
                .heights
                .contains(&[UP + 850_000, UP + 950_000])
        );
    }

    /// #9142: what goes into a build may not meet the build's own boxes, nor those of what stands in it, of whatever
    /// kind: they stay in the way where nothing of it moves. What moves is not in its own way.
    #[test]
    fn i9142_a_build_is_in_the_way_of_what_goes_into_it() {
        let w = testworld::generate(1, 40).expect("a world");
        let im = import_eden::load(&w.text).expect("the world loads");
        let (tree, ground) = (&im.tree, im.nodes["ground"]);
        let all = Fixed::of(tree, ground).unwrap();
        let own = |id: Id| {
            let others = all.without(tree, ground, id).unwrap();
            all.quads.len() - others.quads.len()
        };
        let kids = tree.children(tree.handle(ground).unwrap()).unwrap().iter();
        let things = kids.map(|h| tree.node(*h).unwrap().id());
        let things: Vec<Id> = things.filter(|id| own(*id) > 0).take(2).collect();
        let [bay, other] = things[..] else {
            panic!("two things with boxes of their own: {things:?}");
        };
        let met = |but: Id| {
            let fixed = bay_fixed(tree, &BTreeMap::new(), ground, bay, but, 0).unwrap();
            fixed.quads.len()
        };
        assert_eq!(met(bay), all.quads.len(), "nothing of it moves");
        assert_eq!(met(other), all.quads.len() - own(other), "one that moves");
    }

    /// #8550: a part joined to its holder is met by a carrier's body whatever box it records: its kind's bounds, those
    /// its kind had before it changed size, a creator's own, or none. It is met where its own box is. One that records
    /// an empty list has no box, and of one of several boxes a tall one is left to the walkers' ground.
    #[test]
    fn a_seated_part_whose_recorded_box_is_not_its_kinds_is_still_met_by_a_carriers_body() {
        let met = |solids: Option<&str>| {
            let with = solids.map(|s| format!(r#""solids": {s}, "name": "part""#));
            let facts = FACTS.replace(
                r#""name": "part""#,
                &with.unwrap_or(r#""name": "part""#.into()),
            );
            let im = import_eden::load(&facts).unwrap();
            let (tree, upper) = (&im.tree, im.nodes["e_hall/floor-1"]);
            let part = im.nodes["e_part"];
            // Its holder is the topmost thing on the floor that holds it: the stand's room.
            let up = |n: Id| {
                tree.node(tree.handle(n).unwrap())
                    .unwrap()
                    .parent()
                    .unwrap()
            };
            let room = up(im.nodes["e_stand"]);
            assert_eq!(up(room), upper);
            let node = tree.node(tree.handle(part).unwrap()).unwrap();
            let kind = node.kind();
            let load = Load {
                half: Vec3::new(1_000_000, 50_000, 50_000),
                ..Load::board()
            };
            let loads = BTreeMap::from([(plain(kind.as_str()).to_owned(), load)]);
            let s = fixed_seated(tree, &loads, upper).unwrap().1;
            // A body of radius 0.25 m walks at the part's middle, and at a point 0.8 m along it, from a metre south.
            [3_000_000, 3_800_000].map(|x| {
                let got = s.met([x, 2_000_000], [x, 2_800_000], 250_000);
                assert!(got.is_none_or(|g| g == (part, room)), "{got:?}");
                got.is_some()
            })
        };
        assert_eq!(
            met(None),
            [true, true],
            "no box recorded: its kind's bounds"
        );
        assert_eq!(
            met(Some("[[0, 0, 1000, 50, 0, 0, 100]]")),
            [true, true],
            "its kind's"
        );
        assert_eq!(
            met(Some("[[0, 0, 961, 50, 0, 0, 100]]")),
            [true, true],
            "its kind's before"
        );
        assert_eq!(
            met(Some("[[0, 0, 300, 50, 0, 0, 100]]")),
            [true, false],
            "a creator's own"
        );
        assert_eq!(met(Some("[]")), [false, false], "none");
        let two = "[[0, 0, 300, 50, 0, 0, 100], [800, 0, 50, 50, 0, 0, 900]]";
        assert_eq!(met(Some(two)), [true, false], "a low box and a tall one");
    }
}

#[cfg(test)]
mod body_in_the_way {
    use super::*;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    #[test]
    fn i9202_leaves_deliberate_set_downs_and_recovery_out_of_the_count() {
        let at = ((Vec3::ZERO, replica::pose::Quat::IDENTITY), Some(0));
        for reason in ["souls:carry-blocked", "souls:carriers-apart"] {
            assert!(interrupted_delivery(reason, None, None));
            assert!(!interrupted_delivery(reason, Some((id(1), id(2))), None));
            assert!(!interrupted_delivery(reason, None, Some(at)));
        }
        for reason in ["souls:partner-left", "souls:lift-held", "souls:set-down"] {
            assert!(!interrupted_delivery(reason, None, None));
        }
    }

    /// #8998: a carrier held off its place by a body, no thing there, is told that body: the nearest in the square
    /// ahead of it toward its place; one behind it or well aside is not in its way.
    #[test]
    fn a_body_ahead_of_a_held_carrier_is_named_and_one_behind_is_not() {
        let tree = Tree::start(id(1), Name::new("souls:place").unwrap());
        let (at, place) = (Vec3::ZERO, Vec3::new(1_000_000, 0, 0));
        let way = |others: &[(Id, [i64; 2])]| in_the_way(&tree, id(2), id(3), at, place, others);
        assert_eq!(way(&[]), None, "nothing in its way");
        assert_eq!(
            way(&[(id(4), [500_000, 100_000])]),
            Some(id(4)),
            "a body ahead"
        );
        assert_eq!(
            way(&[(id(4), [700_000, 0]), (id(5), [450_000, 0])]),
            Some(id(5)),
            "the nearer of two"
        );
        assert_eq!(way(&[(id(4), [-700_000, 0])]), None, "one behind it");
        assert_eq!(
            way(&[(id(4), [400_000, 1_200_000])]),
            None,
            "one well aside"
        );
    }

    /// #8998, the hiding rule: a body in a closed container is never named; the outermost closed container it is in
    /// is, and a body in an open one is named itself.
    #[test]
    fn a_body_in_a_closed_container_is_told_as_the_container() {
        // 10 a closed crate on the ground (1), in it 11 an open box, in that 12 a body; 13 a body on the ground.
        let nodes = BTreeMap::from([
            (id(1), ("souls:ground".to_owned(), None)),
            (id(10), ("test:crate".to_owned(), Some(id(1)))),
            (id(11), ("test:box".to_owned(), Some(id(10)))),
            (id(12), ("souls:body".to_owned(), Some(id(11)))),
            (id(13), ("souls:body".to_owned(), Some(id(1)))),
        ]);
        let node = |n: Id| nodes.get(&n).cloned();
        let closed = BTreeSet::from(["test:crate".to_owned()]);
        assert_eq!(shown_by(&node, Some(&closed), id(12)), id(10));
        assert_eq!(shown_by(&node, Some(&closed), id(13)), id(13));
        assert_eq!(shown_by(&node, None, id(12)), id(12), "nothing closed");
        // A closed chest inside the closed crate, a body in the chest: the outer crate is told.
        let mut nested = nodes.clone();
        nested.insert(id(14), ("test:chest".to_owned(), Some(id(10))));
        nested.insert(id(15), ("souls:body".to_owned(), Some(id(14))));
        let node = |n: Id| nested.get(&n).cloned();
        let both = BTreeSet::from(["test:crate".to_owned(), "test:chest".to_owned()]);
        assert_eq!(
            shown_by(&node, Some(&both), id(15)),
            id(10),
            "the outermost of two"
        );
        let inner = BTreeSet::from(["test:chest".to_owned()]);
        assert_eq!(
            shown_by(&node, Some(&inner), id(15)),
            id(14),
            "the one that closes"
        );
    }

    /// #8998: the closed kinds come from the world's entries, not from its assembly, which a world with no structure
    /// parts has none of: an engine with a closed kind and no assembly reads it.
    #[test]
    fn the_closed_kinds_are_read_with_no_assembly() {
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let e = Engine::new(
            Header::read(&fixture).unwrap(),
            rules,
            Vec::new(),
            Scope([8; 16]),
        );
        let entries = replica::rules::json::parse(
            r#"{"test:crate": {"format": "souls-entry/1", "kind": "test:crate", "owner": "thing",
                "closed": {"audience": {"rule": "creator"}, "fields": []}}}"#,
        )
        .unwrap();
        let e = e.with_loads(&Arc::new(entries));
        assert!(e.asm.is_none(), "no assembly");
        assert_eq!(e.closed, BTreeSet::from(["test:crate".to_owned()]));
    }

    /// #8844 review: the place a stage gives a body in its spot is read from the engine's entries as they are when it is
    /// asked. A creator re-places the kind (the spot 1 m further along): the handle the walkers' follower guard was given
    /// at the start reads the new place, with no restart. And a restart's activities, which a give reads the seated
    /// taker's place by, read it too (before, a restart left them none, so every give to such a taker was refused).
    #[test]
    fn i8844_a_seated_bodys_place_is_read_from_the_entries_as_they_are_now() {
        use replica::rules::json::{Value as J, parse};
        let fixture = replica::effects::fixture_bytes(replica::effects::FIXTURE_HEADER).unwrap();
        let rules = Rules {
            sizes: Default::default(),
            kinds: BTreeMap::new(),
            souls: BTreeSet::new(),
            audiences: BTreeMap::new(),
            plain: Default::default(),
            lends: Default::default(),
        };
        let mut f = parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
        let J::Obj(top) = &mut f else { panic!("facts") };
        for (key, value) in top.iter_mut() {
            match (key.as_str(), value) {
                ("kinds", J::Arr(a)) => a.push(
                    parse(&format!(
                        r#"{{"ref":"core-stage@1","hash":"{:064x}","name":"core:stage","form":"point","layer":"solid","door":false,"mesh":false,"slots":2}}"#,
                        0x8844
                    ))
                    .unwrap(),
                ),
                ("things", J::Arr(a)) => a.push(
                    parse(r#"{"id":"stage","def":"core-stage@1","ref":"core-stage@1","parent":null,"pose":[0,0,-6000,0],"world":[0,0,-6000,0],"scale_ppm":1000000,"name":"stage"}"#)
                        .unwrap(),
                ),
                _ => {}
            }
        }
        let im = import_eden::load(&f.to_json()).expect("the world loads");
        let (tree, stage) = (im.tree, im.nodes["stage"]);
        let entry = |x: i64| {
            parse(&format!(
                r#"{{"eden:stage": {{"format": "souls-entry/1", "kind": "eden:stage", "owner": "thing",
                    "points": {{"steps": {{"role": "stand", "at_mm": [0, 0, 3300], "yaw_mdeg": 180000}}}},
                    "slots": {{"spot_1": {{"admits": "body", "most": 1, "at_mm": [{x}, 940, 1800], "stand": "steps"}}}}}}}}"#
            ))
            .unwrap()
        };
        let mut e = Engine::new(
            Header::read(&fixture).unwrap(),
            rules,
            Vec::new(),
            Scope([8; 16]),
        )
        .with_loads(&Arc::new(entry(-3_150)));
        let guard = e.slot_points();
        let at = |points: &sim::setdown::SlotPoints| points(&tree, stage, 1).map(|g| g.at.x);
        assert_eq!(at(&*guard), Some(-3_150_000), "where the entry puts it");
        // Re-placed, as a creator's definition does: the guard's handle reads the new place at once.
        let moved = Arc::new(entry(-2_150));
        e.update_loads(&moved, Stated::for_tree(&moved, &tree));
        assert_eq!(
            at(&*guard),
            Some(-2_150_000),
            "the new place, with no restart"
        );
        // Restarted: the activities a give reads still have it.
        e.restore(&tree, &mut Controller::new(), &mut Slots::new())
            .expect("restored");
        let give = e
            .activities
            .slot_points
            .clone()
            .expect("a restart's activities read the entries");
        assert_eq!(at(&*give), Some(-2_150_000), "a give after a restart");
    }

    /// #8998: the points aside a held crew is told are only those whose carriers' way passes clear of every other body:
    /// a body a metre north of the back takes the metre north away, as a wall would.
    #[test]
    fn the_points_aside_pass_clear_of_another_body() {
        let load = Load::board();
        let span = sim::activity::carry::SPAN;
        let fixed = Fixed::new(Vec::new());
        let from: Ends = ([0, 0], [-span, 0]);
        let bodies = [from.0, from.1];
        let aside = |others: &[[i64; 2]]| {
            clear_aside(
                &fixed,
                (&load, &[]),
                from,
                [1, 0],
                (Vec3::ZERO, &bodies, others),
                None,
                (&[], &[]),
            )
        };
        let none = aside(&[]);
        assert_eq!(
            none.first(),
            Some(&[0, 1_000_000]),
            "a metre north first: {none:?}"
        );
        let past = aside(&[[-span, 1_000_000]]);
        assert!(
            !past.is_empty() && !past.contains(&[0, 1_000_000]),
            "not north through the body: {past:?}"
        );
    }
    /// #9011: the way on from a point aside to the walk's goal, and the load's own sweep, keep clear of other bodies: a
    /// body standing still on the goal line, or in the middle of the load's way aside, takes those points away; a point
    /// told before, or where the crew was held, is never told again; and a body the crew is pressed against holds a
    /// step only when the step brings it nearer.
    #[test]
    fn the_points_aside_keep_the_way_on_and_the_sweep_clear_of_bodies_and_are_told_once() {
        let load = Load::board();
        let span = sim::activity::carry::SPAN;
        let m = 1_000_000;
        let fixed = Fixed::new(Vec::new());
        let from: Ends = ([0, 0], [-span, 0]);
        let bodies = [from.0, from.1];
        // The goal 8 m east along the load's line: a body stands still 3 m east on that line, held by nobody.
        let goal: Ends = ([8 * m, 0], [8 * m - span, 0]);
        let on_line = [3 * m, 0];
        assert!(swing_clear(&fixed, &load, from, goal, true, &[], &[]));
        assert!(
            !swing_clear(
                &fixed,
                &load,
                ([0, m], [-span, m]),
                goal,
                true,
                &[],
                &[on_line]
            ),
            "from a metre north the way on swings back through it"
        );
        let aside = |others: &[[i64; 2]], (held, told): (&[[i64; 2]], &[[i64; 2]])| {
            clear_aside(
                &fixed,
                (&load, &[]),
                from,
                [1, 0],
                (Vec3::ZERO, &bodies, others),
                Some((goal, true)),
                (held, told),
            )
        };
        let all = aside(&[on_line], (&[], &[]));
        assert!(!all.is_empty(), "points round it");
        for p in &all {
            let shifted = ([p[0], p[1]], [p[0] - span, p[1]]);
            assert!(
                swing_clear(&fixed, &load, shifted, goal, true, &[], &[on_line]),
                "from {p:?} the way on is clear of the body: {all:?}"
            );
        }
        let hw = load.half_width;
        // The load's own sweep: a body in its middle, a metre and a half north, takes away the points north.
        let middle = [-span / 2, 1_500_000];
        assert!(!sweep_clear(
            from,
            ([0, 2 * m], [-span, 2 * m]),
            &[middle],
            hw
        ));
        assert!(sweep_clear(
            from,
            ([0, -2 * m], [-span, -2 * m]),
            &[middle],
            hw
        ));
        // The load's margin is a body's radius and its half width: a body 0.4 m beyond where the line between the
        // carriers ends up is within it, one 0.5 m beyond is not.
        assert!(!sweep_clear(
            from,
            ([0, m], [-span, m]),
            &[[-span / 2, 1_400_000]],
            hw
        ));
        assert!(sweep_clear(
            from,
            ([0, m], [-span, m]),
            &[[-span / 2, 1_500_000]],
            hw
        ));
        // Through clear_aside, with no goal: a body 0.6 m north of the load's middle, clear of both carriers' ways, is
        // in the load's own sweep north, so no point north is told.
        let swept = clear_aside(
            &fixed,
            (&load, &[]),
            from,
            [1, 0],
            (Vec3::ZERO, &bodies, &[[-span / 2, 600_000]]),
            None,
            (&[], &[]),
        );
        assert!(
            !swept.is_empty() && swept.iter().all(|p| p[1] <= 0),
            "not north through the body under the load: {swept:?}"
        );
        // Told once while another point is clear: what was told is not told again, and where the crew was held never.
        let first = aside(&[], (&[], &[]));
        assert!(!first.is_empty(), "points: {first:?}");
        let again = aside(&[], (&[[0, 0]], &[first[0]]));
        assert!(!again.contains(&first[0]), "{first:?} then {again:?}");
        assert!(again.iter().all(|p| p != &[0, 0]));
        // The same hold-up asked eight times from one spot is never told to set down while a point is clear: once
        // every clear point has been told, they are told again, but never a spot where the crew was held.
        let here = |told: &[[i64; 2]], held: &[[i64; 2]]| {
            clear_aside(
                &fixed,
                (&load, &[]),
                from,
                [1, 0],
                (Vec3::ZERO, &bodies, &[]),
                None,
                (held, told),
            )
        };
        let held = [[0, 0], [0, m]];
        let mut told: Vec<[i64; 2]> = Vec::new();
        for ask in 0..8 {
            let now = here(&told, &held);
            assert!(
                !now.is_empty(),
                "ask {ask}: told to set down; told before {told:?}"
            );
            assert!(
                !now.contains(&[0, m]),
                "ask {ask}: a spot where it was held: {now:?}"
            );
            told.extend(now);
        }
        // Pressed against a body: stepping away is clear, stepping into it is not.
        let pressed = [-span, -550_000];
        assert!(sweep_clear(from, ([0, m], [-span, m]), &[pressed], hw));
        assert!(!sweep_clear(from, ([0, -m], [-span, -m]), &[pressed], hw));
        // A body pressed against the board's edge (0.3 m off its line, within the margin): a step whose sweep would
        // pass through it is refused, though the load ends farther off; a step away is clear.
        let edge = [-span / 2, 300_000];
        assert!(!sweep_clear(from, ([0, m], [-span, m]), &[edge], hw));
        assert!(sweep_clear(from, ([0, -m], [-span, -m]), &[edge], hw));
    }
}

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
mod apart_tests {
    use super::*;
    use crate::assembly::{Carrier, HOLD_BELOW, out_of_reach, reach_standing};

    /// The end steps in #9353 clear the exit but outrun the seated load.
    /// A second shape has two authored contacts. Only the far one misses.
    #[test]
    fn i9353_grip_reach_includes_the_seat_and_both_ends_of_each_step() {
        use replica::pose::Quat;
        let mut mint = Minter::new(Scope([0x74; 16]));
        let a = mint.mint().unwrap();
        let b = mint.mint().unwrap();
        let old = [
            (a, Vec3::new(-400_000, 0, 514_000)),
            (b, Vec3::new(-400_000, 0, -515_000)),
        ];
        let from = (Vec3::new(0, 551_000, 0), Quat::IDENTITY);
        let mut taken = crate::assembly::Taken {
            from,
            to: (Vec3::new(-400_000, 1_101_000, -500), Quat::IDENTITY),
            lay: from,
            carriers: old
                .iter()
                .map(|(body, feet)| Carrier {
                    body: *body,
                    feet: *feet,
                    grip: Vec3::ZERO,
                    hands: None,
                    more: 0,
                    reach: 2_000_000,
                })
                .collect(),
            held: false,
            rested: false,
        };
        assert!(ends_reach(&taken, old, None));
        taken.carriers[0].feet.z += 120_000;
        taken.carriers[1].feet.z -= 120_000;
        assert!(out_of_reach(&taken.carriers, taken.to).is_ok());
        assert!(!ends_reach(&taken, old, None));
        for (c, (_, feet)) in taken.carriers.iter_mut().zip(old) {
            c.feet = feet;
        }
        let hands = |z| Some([Vec3::new(0, 0, z), Vec3::new(0, 0, -z)]);
        taken.carriers[0].hands = hands(59_000);
        assert!(ends_reach(&taken, old, None));
        taken.carriers[0].hands = hands(61_000);
        assert!(!ends_reach(&taken, old, None));
        taken.carriers[0].hands = None;
        let moved = [(a, Vec3::new(-400_000, 0, 634_000)), old[1]];
        assert!(!ends_reach(&taken, moved, None));

        let mut edge = taken.carriers[0];
        edge.feet = Vec3::ZERO;
        let pose = |x, z| (Vec3::new(x, 551_000, z), Quat::IDENTITY);
        let feet = [(a, Vec3::ZERO), (b, Vec3::ZERO)];
        let exact = pose(700_000, 0);
        assert!(reach_leg(&[edge], feet, None, exact, exact));
        // sqrt truncates to 700,000, but the point is outside.
        assert!(!reach_leg(&[edge], feet, None, exact, pose(700_000, 1)));
        // Both endpoints fit. At halfway truncation leaves x unchanged
        // while z has already moved out of the disc.
        let near = pose(699_999, 1_000);
        assert!(reach_leg(&[edge], feet, None, near, near));
        let half = sim::activity::carry::between(exact, near, (0, 100_000), 50_000).unwrap();
        assert_eq!(half, pose(700_000, 500));
        assert!(!reach_leg(&[edge], feet, None, exact, near));
        assert!(!reach_leg(
            &[edge],
            feet,
            None,
            exact,
            (exact.0, Quat::from_yaw_mdeg(1_000).unwrap())
        ));
        // Unrelated x/z extrema make the enclosing rectangle too large.
        assert!(reach_leg(
            &[edge],
            feet,
            None,
            pose(650_000, 100_000),
            pose(100_000, 650_000)
        ));
        edge.feet = Vec3::new(550_000, 0, -550_000);
        let held = pose(650_000, 100_000);
        let walk = |speed| crate::assembly::Walk {
            body: a,
            from: Vec3::ZERO,
            to: edge.feet,
            speed,
        };
        let walks = [walk(500_000), walk(400_000)];
        assert_eq!(unseat_stride(Some(50_000), &walks), Some(20_000));
        for dt in [None, Some(0), Some(5)] {
            assert!(!reach_leg(
                &[edge],
                feet,
                unseat_stride(dt, &walks),
                held,
                held
            ));
        }
        assert!(reach_leg(
            &[edge],
            feet,
            unseat_stride(Some(125_000), &walks),
            held,
            held
        ));
    }

    /// #5434: a holder the world walks beside its part (a track that is no link's) still stands and holds; one
    /// crossing a link (a ladder, a stair) does not. Read as any carried body before, a put whose holder the world
    /// was stepping would have been refused part way.
    #[test]
    fn a_holder_the_world_walks_still_holds_and_one_crossing_a_link_does_not() {
        use replica::pose::{Frame, Pose, Quat, Support};
        let mut mint = Minter::new(Scope([0x55; 16]));
        let mut id = || mint.mint().unwrap();
        let (ground, walked, crossing, still, link) = (id(), id(), id(), id(), id());
        let leg = |n: &str| replica::bodies::Resource {
            name: Name::new(n).expect("a fixed name"),
            class: replica::bodies::Class::Locomotion,
            slot: None,
        };
        let family = || replica::bodies::Family {
            name: Name::new("souls:humanoid").expect("a fixed name"),
            resources: vec![leg("souls:leg-left"), leg("souls:leg-right")],
        };
        let mut c = Controller::new();
        for (k, b) in [walked, crossing, still].into_iter().enumerate() {
            let body = sim::mover::Body {
                height_mm: 1_700,
                id: b,
                pose: Pose {
                    frame: Frame {
                        node: ground,
                        slot: None,
                    },
                    position: Vec3::new(k as i64 * 2_000_000, 0, 0),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground,
                        height: 0,
                    },
                },
                linear: Vec3::ZERO,
                piece: 0,
                tri: 0,
            };
            c.add(family(), body).expect("added");
        }
        let track = |at: i64, link: Option<Id>| sim::controller::Track {
            link,
            line: vec![Vec3::new(at + 500_000, 0, 0)],
            speed: 1_000_000,
            to: ground,
            arrive: None,
            hold: false,
        };
        c.carry(walked, track(0, None))
            .expect("walked by the world");
        c.carry(crossing, track(2_000_000, Some(link)))
            .expect("on a link");
        assert!(c.carried(walked) && c.carried(crossing) && !c.carried(still));
        assert!(stands_to_hold(&c, still), "one that stands");
        assert!(stands_to_hold(&c, walked), "one the world walks");
        assert!(!stands_to_hold(&c, crossing), "one crossing a link");
    }

    /// #5434: the roles apart from a crew are the ones the entries say (`crew: false`), by full name. Content's carry
    /// states one, its `stay`; no other role of it is apart.
    #[test]
    fn the_entries_say_which_roles_are_apart_from_the_crew() {
        let path = format!(
            "{}/../../../content/kinds/construction/carry.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let carry = replica::rules::json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let other = replica::rules::json::parse(
            r#"{"kind":"test:talk","roles":{"a":{"need":"required"},"b":{"crew":true}}}"#,
        )
        .unwrap();
        let entries = Json::Obj(vec![("carry".into(), carry), ("talk".into(), other)]);
        let stay = Name::new("mars:stay").unwrap();
        assert_eq!(apart_roles(&entries), BTreeSet::from([stay]));
    }

    /// #5434: how far down a member reaches, and who reaches nothing. A member standing on a deck 2.4 m up, 0.3 m
    /// from a hold: a hold 0.4 m below its feet is reached; one 0.5 m below, and one 1 m below, are refused
    /// `part.grip-out-of-reach` (main: any hold below the feet passed). One that does not stand on a floor (seated, on
    /// a ladder) reaches no hold at any height. A member on the ground under the same hold reaches it as before.
    #[test]
    fn a_hold_half_a_metre_below_the_feet_is_out_of_reach_and_one_not_standing_reaches_nothing() {
        const M: i64 = 1_000_000;
        let body = Id::new(Scope([0x54; 16]), 1).unwrap();
        let on_deck = |reach: i64| Carrier {
            body,
            feet: Vec3::new(300_000, 2_400_000, 0),
            more: 0,
            reach,
            grip: Vec3::ZERO,
            hands: None,
        };
        let hold_at = |y: i64| (Vec3::new(0, y, 0), replica::pose::Quat::IDENTITY);
        let stands = on_deck(reach_standing(true, 2 * M));
        assert!(out_of_reach(&[stands], hold_at(2_400_000 - 400_000)).is_ok());
        assert!(out_of_reach(&[stands], hold_at(2_400_000 + M)).is_ok());
        for below in [HOLD_BELOW, M] {
            let r = out_of_reach(&[stands], hold_at(2_400_000 - below)).unwrap_err();
            assert_eq!(r.name, "part.grip-out-of-reach");
            assert!(r.detail.contains("below the feet"), "{}", r.detail);
        }
        let seated = on_deck(reach_standing(false, 2 * M));
        for y in [2_000_000, 2_400_000, 3_000_000] {
            let r = out_of_reach(&[seated], hold_at(y)).unwrap_err();
            assert_eq!(r.name, "part.grip-out-of-reach");
            assert!(r.detail.contains("reaches no hold"), "{}", r.detail);
        }
        let below = Carrier {
            feet: Vec3::new(300_000, 0, 0),
            ..stands
        };
        assert!(out_of_reach(&[below], hold_at(1_900_000)).is_ok());
        assert!(out_of_reach(&[below], hold_at(2_100_000)).is_err());
    }
}

#[cfg(test)]
mod kept_reads_tests {
    //! #9440: a held load's tick looks once at each thing on its ground, and works none of its geometry out again.
    use super::turning::support_tests::board_fixture;
    use super::*;
    use replica::effects::{Body, Change, ChangeRec, Effect, Envelope, Part, Rest};
    use replica::encode::{Value, encode};
    use replica::ids::Minter;
    use replica::pose::{Frame, Pose, Quat, Support};

    /// `more` boxes standing on `carry`'s ground, 500 m from it and farther off, each of its load's kind.
    pub(super) fn far_boxes(e: &Engine, tree: &mut Tree, carry: &Carry, more: i64) {
        let far = |k| Vec3::new(500_000_000 + 3_000_000 * k, 0, 0);
        boxes_at(e, tree, carry, (0..more).map(far).collect());
    }

    /// A box 0.4 m wide both ways and 1.2 m high at each of `places` on `carry`'s ground, of its load's kind.
    pub(super) fn boxes_at(e: &Engine, tree: &mut Tree, carry: &Carry, places: Vec<Vec3>) {
        let ground = carry.ground;
        let board = tree.node(tree.handle(carry.board).unwrap()).unwrap();
        let kind = board.kind().clone();
        let mut mint = Minter::new(Scope([0x73; 16]));
        let row = Value::Array([0, 0, 400, 400, 0, 0, 1200].map(Value::Uint).to_vec());
        let creates: Vec<ChangeRec> = (places.into_iter())
            .map(|position| ChangeRec {
                change: Change::Create {
                    node: mint.mint().unwrap(),
                    kind: kind.clone(),
                    pose: Pose {
                        frame: Frame {
                            node: ground,
                            slot: None,
                        },
                        position,
                        orientation: Quat::IDENTITY,
                        support: Support::Surface {
                            surface: ground,
                            height: 0,
                        },
                    },
                    audience: replica::world_model::Audience::Everyone,
                    fields: BTreeMap::from([(
                        sim::ground::scene::F_SOLIDS,
                        Value::Array(vec![row.clone()]),
                    )]),
                },
                rest: Rest::new(),
            })
            .collect();
        if !creates.is_empty() {
            let effect = Effect {
                envelope: Envelope {
                    sequence: tree.next(),
                    at: 5_000_000,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: replica::world_model::Audience::Everyone,
                    node: ground,
                },
                body: Body::Changes(creates),
                events: None,
                rest: Rest::new(),
            };
            let part = Value::Map(BTreeMap::from([
                (1, Value::Bytes(e.header.hash().to_bytes())),
                (2, Value::Array(vec![effect.to_value()])),
            ]));
            let part = Part::read(&encode(&part).unwrap()).unwrap();
            tree.commit(&e.header, &part, &e.rules).unwrap();
        }
    }

    /// The nodes read from the tree in one tick's look at a load held after its partner left, by each of the two
    /// functions that take that look, with `more` boxes standing 500 m and farther off.
    fn read(more: i64) -> [u64; 2] {
        [false, true].map(|gone| {
            let (mut e, mut tree, c, act) = board_fixture(None, 400_000, 0, 0, true, false);
            let activity = act.target.unwrap();
            let carry = e.carries.remove(&activity).unwrap();
            let ground = carry.ground;
            far_boxes(&e, &mut tree, &carry, more);
            let by = (6_000_000, Actor::World, Cause::World);
            let why = "souls:partner-left";
            // Its lift read the ground.
            sim::activity::carry::Fixed::of(&tree, ground).unwrap();
            tree.reset_reads();
            match gone {
                true => e.gone_down(&c, &mut tree, carry, None, why, by, false),
                false => e.kept_over(&c, &mut tree, carry, None, why, by),
            };
            tree.reads().0
        })
    }

    #[test]
    fn i9440_a_held_loads_tick_does_not_read_the_whole_ground() {
        let (few, many) = (read(0), read(1_000));
        println!("nodes read in a tick: {few:?}, with 1,000 more things {many:?}");
        for (few, many) in few.into_iter().zip(many) {
            assert!(many - few <= 5 * 1_000, "{few} to {many}");
        }
    }
}
