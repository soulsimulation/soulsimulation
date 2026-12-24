//! #9142: in a joined build a part whose place its crew can't reach from the ground is handed up. The crew raises it
//! beside its place, and as many as it takes to carry it stand on a floor of the same build and take it over there
//! ([`crate::held_way`]). Here: whether a place is such a one, how far beside it the part is raised, and who stands
//! where. Nothing here moves a body and nothing is admitted: the put judges the whole way as it does any other
//! ([`crate::assembly::fed`]).
use super::steps::Stations;
use super::{Engine, body_class, stands_on};
use crate::assembly::HOLD_BELOW;
use crate::bodies::Bodies;
use replica::activity::Member;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::tree::Tree;
use replica::world_model::plain;
use sim::activity::carry::{GRIP_REACH, Load, yaw_toward};
use sim::ground::scene::{FLOOR, Surface, Xform, floors_held, slot_point, stood_on, xform_to};

/// How much nearer than its reach a grip has to be for one who is to take it, µm: the crew and the one above each end a
/// walk a little off their place.
const SPARE: i64 = 75_000;
/// How far the tries lie apart, µm: beside a place, and on a floor.
const BESIDE_STEP: i64 = 50_000;
const STAND_STEP: i64 = 100_000;
/// How far inside the floor's edge one stands on it while there is such a place, µm: a walk that is pushed aside a little
/// as it comes to a place on the edge itself is held there and never comes to it.
const EDGE: i64 = 100_000;

/// A part and the place it goes into.
pub(super) struct Goes<'a> {
    plan: Id,
    ground: Id,
    kind: String,
    load: &'a Load,
    /// Its node there, on the plan's ground.
    at: (Vec3, Quat),
    /// The height of that ground at the plan, µm.
    level: i64,
    /// Where the part lies now, there.
    pub(super) lies: (Vec3, Quat),
    /// The floors of the build it is taken over on.
    decks: Vec<Deck>,
}

/// The part a crew is to hand up, chosen while those who take it over are on their way: what it is and where it lay,
/// who goes, and where to, the carriers first.
pub(super) struct Planned {
    job: (Id, u64),
    lies: (Vec3, Quat),
    who: Vec<Id>,
    places: Stations,
}

impl Planned {
    pub(super) fn new(job: (Id, u64), lies: (Vec3, Quat), who: Vec<Id>, places: Stations) -> Self {
        Planned {
            job,
            lies,
            who,
            places,
        }
    }

    pub(super) fn is(&self, job: (Id, u64)) -> bool {
        self.job == job
    }

    /// Brings those who go to the front of `free`, in their order. No, and `free` is as it was, with one of them gone.
    pub(super) fn first(&self, free: &mut [&Member]) -> bool {
        let all = self.who.iter().all(|w| free.iter().any(|m| m.body == *w));
        if all {
            let last = self.who.len();
            free.sort_by_key(|m| self.who.iter().position(|w| *w == m.body).unwrap_or(last));
        }
        all
    }

    /// The places, for the same work by the same members while the part lies where it lay.
    pub(super) fn places(&self, job: (Id, u64), tree: &Tree, who: &[Id]) -> Option<Stations> {
        let lies = tree.node(tree.handle(job.0)?)?.place()?;
        let same = self.is(job)
            && who.starts_with(&self.who)
            && self.lies == (lies.position, lies.orientation);
        same.then(|| self.places.clone())
    }
}

/// A floor of a part that stands in the plan: its node, the way from its frame to the ground's, and its surfaces there.
pub(super) struct Deck {
    node: Id,
    to: Xform,
    tops: Vec<Surface>,
}

/// How good a place above is, the least the best: whether it is on the floor's edge, and how far the grip gets from it.
type Far = (bool, i128);

/// Where one above stands: the floor, the place on it and where it looks, and the same place in the ground's frame.
struct Stand {
    spot: (Id, Vec3, Quat),
    on_ground: Vec3,
}

/// The square of how far apart two points lie on the plan, µm².
fn off(a: Vec3, b: Vec3) -> i128 {
    let (x, z) = (
        i128::from(a.x) - i128::from(b.x),
        i128::from(a.z) - i128::from(b.z),
    );
    x * x + z * z
}

/// The farther of `p` from a grip at `hold`, seated and raised `beside` that, µm² on the plan. It is held on a straight
/// line between the two, so whoever reaches both ends reaches it all the way.
fn worst(p: Vec3, hold: Vec3, beside: Vec3) -> i128 {
    let raised = Vec3::new(hold.x + beside.x, hold.y, hold.z + beside.z);
    off(p, hold).max(off(p, raised))
}

/// Where the part is tried beside its place, the nearest first: to either side of its length `axis`, then along it.
fn tries(axis: [i64; 2], most: i64) -> impl Iterator<Item = Vec3> {
    (1..=most / BESIDE_STEP).flat_map(move |k| {
        let d = k * BESIDE_STEP;
        [[0, d], [0, -d], [d, 0], [-d, 0]].map(|place| {
            let [x, z] = Load::stand_at([0, 0], axis, place);
            Vec3::new(x, 0, z)
        })
    })
}

impl Engine {
    /// Loose part `part` as it goes into place `slot` of `plan`, when it is handed up to that: nobody of `members`
    /// reaches it there from the ground, and a floor of the build is there to take it over on.
    pub(super) fn handed_up<'a>(
        &'a self,
        tree: &Tree,
        b: &Bodies,
        (plan, slot): (Id, u64),
        part: Id,
        members: &[Member],
    ) -> Option<Goes<'a>> {
        let turned = tree.node(tree.handle(part)?)?.place()?.orientation;
        let mut goes = self.goes_in(tree, (plan, slot), (part, turned))?;
        let reaches = members.iter().map(|m| b.slots.reach_of(m.body));
        goes.decks = self.decks(tree, &goes, reaches);
        (!goes.decks.is_empty()).then_some(goes)
    }

    /// Part `part`, turned as `turned` on the plan's ground now, as it goes into place `slot` of `plan`.
    fn goes_in<'a>(
        &'a self,
        tree: &Tree,
        (plan, slot): (Id, u64),
        (part, turned): (Id, Quat),
    ) -> Option<Goes<'a>> {
        let ph = tree.handle(plan)?;
        let (node, parent) = (tree.node(tree.handle(part)?)?, tree.node(ph)?);
        let ground = parent.parent()?;
        let stands = parent.place()?;
        let world = xform_to(tree, ph, tree.handle(ground)?).ok()?;
        let kind = node.kind().as_str().to_owned();
        let lies = node.place()?;
        let turn = self.asm.as_ref()?.seating_turn(
            &kind,
            parent.kind().as_str(),
            Some(slot),
            turned,
            stands.orientation,
        );
        let at = world.point(slot_point(tree, ph, slot)?).ok()?;
        Some(Goes {
            plan,
            ground,
            load: self.loads.get(plain(&kind))?,
            kind,
            at: (at, world.rot.then(turn.ok()?).ok()?),
            level: stands.position.y,
            lies: (lies.position, lies.orientation),
            decks: Vec::new(),
        })
    }

    /// Where the part's grips are in its place, on the ground's frame: its crew's own, and with `over` the points only
    /// one apart from the crew takes it at.
    fn grips_there(&self, goes: &Goes, over: bool) -> Vec<Vec3> {
        let kind = plain(&goes.kind);
        let own = self.grips.get(kind).into_iter().flatten();
        let more = self.hand_overs.get(kind).filter(|_| over);
        own.chain(more.into_iter().flatten())
            .filter_map(|g| goes.at.0.plus(goes.at.1.rotate(g.at).ok()?).ok())
            .collect()
    }

    /// The floors of the build from which the part is taken into its place, when nobody who carries it reaches it there
    /// from the ground: none where somebody does. `reaches`: how high the members reach above their feet, µm.
    fn decks(&self, tree: &Tree, goes: &Goes, reaches: impl Iterator<Item = i64>) -> Vec<Deck> {
        let reaches: Vec<i64> = reaches.collect();
        let (Some(&least), Some(&most)) = (reaches.iter().min(), reaches.iter().max()) else {
            return Vec::new();
        };
        let own = self.grips_there(goes, false);
        if own.is_empty() || own.iter().any(|h| h.y <= goes.level.saturating_add(most)) {
            return Vec::new();
        }
        let holds = self.grips_there(goes, true);
        // From there each reaches it seated, and takes it while those below still hold it.
        let serves = |y: i64| {
            holds
                .iter()
                .all(|h| h.y - y <= least && h.y - y > -HOLD_BELOW)
                && y - HOLD_BELOW + SPARE < goes.level.saturating_add(least)
        };
        let (Some(ph), Some(gh)) = (tree.handle(goes.plan), tree.handle(goes.ground)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for part in tree.children(ph).unwrap_or(&[]) {
            let Some(thing) = tree.node(*part).filter(|n| n.slot().is_some()) else {
                continue;
            };
            let mut tops = floors_held(tree, thing.id(), goes.ground);
            tops.retain(|s| serves(s.y));
            if tops.is_empty() {
                continue;
            }
            for floor in tree.children(*part).unwrap_or(&[]) {
                if let Some(n) = tree.node(*floor)
                    && plain(n.kind().as_str()) == FLOOR
                    && let Ok(to) = xform_to(tree, *floor, gh)
                {
                    out.push(Deck {
                        node: n.id(),
                        to,
                        tops: tops.clone(),
                    });
                }
            }
        }
        out
    }

    /// Whether the crew `hands` (front, back) can raise the part `beside` its place: the ground leads each to where it
    /// stands under it, and no floor of the build is over it there.
    fn raised(
        &self,
        b: &Bodies,
        goes: &Goes,
        (axis, hands): ([i64; 2], &[Id]),
        beside: Vec3,
    ) -> bool {
        let Ok(middle) = goes
            .at
            .1
            .rotate(goes.load.middle)
            .and_then(|m| goes.at.0.plus(m))
        else {
            return false;
        };
        let at = [middle.x + beside.x, middle.z + beside.z];
        let under = |along: i64| {
            let [x, z] = Load::stand_at(at, axis, [along, 0]);
            Vec3::new(x, goes.level, z)
        };
        let [back, front] = goes.load.places();
        let stands = hands.iter().zip([front, back]).all(|(body, along)| {
            let p = under(along);
            let c = &b.runner.controller;
            let spot = c
                .body(*body)
                .and_then(|m| b.town.walk_spot(m, goes.ground, p));
            spot.is_some_and(|q| off(p, q) <= i128::from(skills::route::AT_SPOT).pow(2))
        });
        let half = goes.load.half_length;
        stands
            && [-half, -half / 2, 0, half / 2, half]
                .into_iter()
                .all(|along| {
                    let p = under(along);
                    !goes.decks.iter().flat_map(|d| &d.tops).any(|s| {
                        let room = goes.load.half_width + BESIDE_STEP;
                        stood_on(std::slice::from_ref(s), Vec3::new(p.x, s.y, p.z), room)
                    })
                })
    }

    /// Where each of `above` stands on a floor of the build to take the part over from `hands`, who raise it beside its
    /// place: at a grip of its own that it reaches there and in the place. The nearest there is.
    pub(super) fn hand_up(
        &self,
        b: &Bodies,
        goes: &Goes,
        (hands, above): (&[Id], &[Id]),
    ) -> Option<Stations> {
        let axis = goes.load.lies_along(goes.at.1).ok()??;
        let holds = self.grips_there(goes, true);
        let far = GRIP_REACH - SPARE;
        tries(axis, 2 * far)
            .filter(|d| self.raised(b, goes, (axis, hands), *d))
            .find_map(|d| {
                // From each grip as the first one's, the next always the one that is reached best.
                let all = (0..holds.len()).filter_map(|first| {
                    let (mut got, mut free) = (Vec::<Stand>::new(), vec![first]);
                    let mut far_off = Far::default();
                    for &body in above {
                        let best = free.iter().filter_map(|&k| {
                            let (w, stand) = stand(b, &goes.decks, (body, &got), holds[k], d)?;
                            Some((w, k, stand))
                        });
                        let (w, k, stand) = best.min_by_key(|x| (x.0, x.1))?;
                        if got.is_empty() {
                            free = (0..holds.len()).collect();
                        }
                        free.retain(|&f| f != k);
                        far_off = far_off.max(w);
                        got.push(stand);
                    }
                    Some((far_off, first, got))
                });
                all.min_by_key(|x| (x.0, x.1)).map(|x| x.2)
            })
            .map(|got| got.into_iter().map(|s| s.spot).collect())
    }

    /// Where crew `crew` raises `part`, which it holds turned as `turned`, for those of it who stand on a floor above to
    /// take it over into place `slot` of `plan`: the pose of the carry there. None for a crew with nobody above.
    pub(super) fn raises_beside(
        &self,
        tree: &Tree,
        b: &Bodies,
        crew: Id,
        (plan, slot): (Id, u64),
        (part, turned): (Id, Quat),
    ) -> Option<(Vec3, Quat)> {
        let c = &b.runner.controller;
        let all = self.activities.everyone(crew)?;
        let hands: Vec<Id> = self
            .activities
            .members(crew)?
            .iter()
            .map(|m| m.body)
            .collect();
        if hands.len() == all.len() {
            return None;
        }
        let mut goes = self.goes_in(tree, (plan, slot), (part, turned))?;
        let feet: Vec<Vec3> = (all.iter())
            .filter(|m| !hands.contains(&m.body))
            .filter_map(|m| stands_on(tree, c, goes.ground, m.body).ok())
            .collect();
        goes.decks = self.decks(tree, &goes, hands.iter().map(|h| b.slots.reach_of(*h)));
        if feet.is_empty() || goes.decks.is_empty() {
            return None;
        }
        let axis = goes.load.lies_along(goes.at.1).ok()??;
        let holds = self.grips_there(&goes, true);
        // Each ended its walk a little off its place.
        let far = i128::from(GRIP_REACH - SPARE / 3).pow(2);
        let takes = |f: &Vec3, d: Vec3| holds.iter().any(|h| worst(*f, *h, d) <= far);
        let d = tries(axis, 2 * GRIP_REACH)
            .filter(|d| feet.iter().all(|f| takes(f, *d)))
            .find(|d| self.raised(b, &goes, (axis, &hands), *d))?;
        let at = goes.at.0;
        let there = Vec3::new(at.x + d.x, at.y, at.z + d.z);
        goes.load.lying((there, goes.at.1)).ok()
    }
}

/// The best place on `decks` for `body` to take the part at the grip that is at `hold` in its place, raised `beside` it,
/// clear of those who have theirs (`got`), and off the floor's edge where there is such a one ([`EDGE`]): how far the
/// grip gets from it, and the place.
fn stand(
    b: &Bodies,
    decks: &[Deck],
    (body, got): (Id, &[Stand]),
    hold: Vec3,
    beside: Vec3,
) -> Option<(Far, Stand)> {
    let c = &b.runner.controller;
    let m = c.body(body)?;
    let far = GRIP_REACH - SPARE;
    let n = far / STAND_STEP;
    let size = body_class(c, body);
    let room = i128::from(size.apart_mm(size) * 1000 + skills::route::AT_SPOT).pow(2);
    let mut tries: Vec<(i128, Vec3)> = (-n..=n)
        .flat_map(|i| (-n..=n).map(move |k| (i * STAND_STEP, k * STAND_STEP)))
        .map(|(x, z)| Vec3::new(hold.x + x, hold.y, hold.z + z))
        .map(|p| (worst(p, hold, beside), p))
        .filter(|(w, _)| *w <= i128::from(far).pow(2))
        .collect();
    tries.sort_unstable_by_key(|(w, p)| (*w, p.x, p.z));
    let place = |(w, p): (i128, Vec3), edge: i64| {
        if got.iter().any(|s| off(s.on_ground, p) < room) {
            return None;
        }
        decks.iter().find_map(|d| {
            let on = |s: &Surface, x: i64, z: i64| {
                stood_on(std::slice::from_ref(s), Vec3::new(p.x + x, s.y, p.z + z), 0)
            };
            let within = |s: &&Surface| {
                let around = [(0, 0), (edge, 0), (-edge, 0), (0, edge), (0, -edge)];
                around.into_iter().all(|(x, z)| on(s, x, z))
            };
            let top = d.tops.iter().find(within)?;
            let on_ground = Vec3::new(p.x, top.y, p.z);
            let at = d.to.back(on_ground).ok()?;
            let spot = b.town.walk_spot(m, d.node, at)?;
            if off(spot, at) > i128::from(skills::route::ON_SPOT).pow(2) {
                return None;
            }
            let out = Vec3::new(p.x + beside.x, top.y, p.z + beside.z);
            let look = d.to.back(out).ok()?.minus(at).ok()?;
            let face = yaw_toward([look.x, look.z]).ok()?;
            Some((
                (edge < EDGE, w),
                Stand {
                    spot: (d.node, spot, face),
                    on_ground,
                },
            ))
        })
    };
    [EDGE, 0]
        .into_iter()
        .find_map(|edge| tries.iter().find_map(|t| place(*t, edge)))
}
