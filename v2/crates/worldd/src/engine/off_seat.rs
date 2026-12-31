//! The way out of a seat and to a grip, and who still needs its hands.

use super::*;

/// Shortest distance available in one actual controller step of the
/// proposed walks. A missing clock cannot certify the diagonal bound.
pub(super) fn unseat_stride(dt: Option<Micros>, walks: &[crate::assembly::Walk]) -> Option<i128> {
    let speed = walks.iter().map(|w| w.speed).min()?;
    Some(i128::from(dt.filter(|t| *t > 0)?) * i128::from(speed) / 1_000_000)
}

/// #9353: an optional step can finish before the unseat commits. Check
/// both assigned hands for every combination of foot and load progress.
pub(super) fn ends_reach(
    t: &crate::assembly::Taken,
    old: [(Id, Vec3); 2],
    stride: Option<i128>,
) -> bool {
    reach_leg(&t.carriers, old, stride, t.from, t.to)
}

pub(super) fn reach_leg(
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
pub(super) fn off_seat(
    taken: &crate::assembly::Taken,
    front: Id,
    back: Id,
) -> Option<(Id, OffGrip)> {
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

pub(super) fn way_out(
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
pub(super) fn apart(f: Vec3, k: Vec3) -> i64 {
    let (dx, dz) = (i128::from(f.x - k.x), i128::from(f.z - k.z));
    i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX)
}

/// A straight segment stays inside each fixed hand's reach disc if both
/// ends do. A detour round the end must also pass at its bend.
pub(super) fn stance_reaches(feet: Vec3, line: &[Vec3], hands: [Vec3; 2]) -> bool {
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
pub(super) fn face_middle(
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
pub(super) fn face_holds(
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
pub(super) fn kept_of(tree: &Tree, activity: Id) -> u64 {
    tree.handle(activity)
        .and_then(|h| tree.node(h))
        .and_then(|n| match n.fields().get(&sim::structure::F_KEPT) {
            Some(Value::Uint(k)) => Some(*k),
            _ => None,
        })
        .unwrap_or(0)
}

/// Each of `carriers` with the hands its grip takes (#8800).
pub(super) fn needs(
    carriers: &[crate::assembly::Carrier],
) -> impl Iterator<Item = (Id, usize)> + '_ {
    carriers.iter().map(|h| (h.body, h.needs()))
}

/// `hands-full` for the first of `carriers` without the hands free that its grip of `load` takes
/// ([`sim::slots::hands::free_for_grip`], #8800).
pub(super) fn hands_free(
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
pub(super) fn spare_hands(c: &Controller, tree: &Tree, rules: &Rules, load: Id, body: Id) -> usize {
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
pub(super) fn holders_on(tree: &Tree, activity: Id, part: Id) -> Option<BTreeSet<Id>> {
    grips::holders_of(holds_on(tree, activity).as_ref(), part)
}

/// Whether crew `activity` carries a load: lifted, or its lift or landing being written (#7128).
pub(super) fn carrying<V, W, X>(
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
pub(super) fn gets_up_for(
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
pub(super) fn not_standing(how: &str, other: bool) -> Refusal {
    refusal(
        "together.not-standing",
        match other {
            true => format!("they are {how}; ask them to stand up first"),
            false => format!("you are {how}; stand up first; next: stand"),
        },
    )
}

/// How far apart two points of one floor are on the plan (x, z µm).
pub(super) fn plan_gap(a: [i64; 2], b: [i64; 2]) -> i128 {
    let (dx, dz) = (
        i128::from(b[0]) - i128::from(a[0]),
        i128::from(b[1]) - i128::from(a[1]),
    );
    (dx * dx + dz * dz).isqrt()
}
