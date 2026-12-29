//! Beside what stands there (#11675, #11757): a walk to a point of the open ground's plan where no body of its size may
//! stand, as a table, a bed or a counter stands there, or a wall or a floor's edge is too near, goes to the nearest
//! place beside it on the same storey.
//!
//! - **Which storey.** Of the floors under the point and the open ground, the one nearest the walker's own height: a
//!   table indoors is the room's, not the roof's over it or the storey's above; a bed upstairs is the walker's who is
//!   upstairs. [`View::level_under`] reads only where a body may stand, so it went to the other storey. Never one a
//!   floor lies over lower than a body is high (the ground under a deck), nor one a building's own box fills there (a
//!   roof over solid walls is the roof). A walk that names its floor goes to that floor, and is not read here. A wall or
//!   an edge too near counts only on the walker's own storey where another has a place at the very point: whoever is on a
//!   roof, or upstairs in the next house, and is sent to the street under a balcony's edge goes to the street.
//! - **Which place.** On the first ring round the point, [`crate::spots::REACH_PITCH`] apart out to [`OUT`], with a
//!   place the walk may reach, clear of every doorway and stair: the one nearest the walker. None with a building's own
//!   wall between it and the point, the sill under a window with it, or a thing over [`OVER`]: never the next room, nor
//!   the ground outside. Beside a wall or an edge, on a floor: only what lies within a step of that floor's height, so
//!   nobody is sent over an edge; and with no such place within [`OUT`], to the point on that floor, for the spot tables
//!   to grant the nearest place there. Never another storey.
//! - **Only then.** A point the walk may stand on, one with no ground at it but some of the same storey within a
//!   walker's goal tolerance (beside a post or a low beam: [`View::level_near`] and the spot tables grant the nearest
//!   place to the point), one in the open near no wall, one inside a wall and a thing wider than [`OUT`] each way are
//!   answered as before.
//!
//! Read once as a walk starts, and only for a point that is no place to stand on the walker's own level: what stands
//! about the point, from the tree, and map lookups. No route search.

use super::*;
use crate::ground::scene::{
    F_LINE, F_OUTLINE, PLACE, ROOM, Room as Height, Solid, WINDOW, carried, kind_of, solids_of,
    surfaces_held, within,
};
use crate::ground::{BODY_HIGH, STEP, cut_round, with_clearance};
use crate::walk::under::meets;
use replica::tree::Handle;

/// How far from the point a place beside what stands there may lie, µm: past the side of a bed 2 m wide.
pub const OUT: i64 = 1_500_000;
/// How far apart two storeys lie at the least, µm: less, and the two heights are one storey's (a stage on a floor, a
/// house's floor and the ground outside).
pub(super) const APART: i64 = 1_500_000;
/// How far from the nearest place on a floor its edge may lie, µm: what keeps the widest walker off it, and a little.
pub(super) const BY_EDGE: i64 = 750_000;
/// A thing higher over the floor than this parts one side from the other, µm: a fence, a wardrobe; not the chairs about
/// a table. What is a building's own parts them at any height that stops a body: a wall is cut at each opening, and
/// under a window only its sill is left.
const OVER: i64 = 1_000_000;

/// Where a walk to a point goes when no body of its size may stand there ([`View::beside_thing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beside {
    /// The thing that stands at the point; none, a wall or an edge too near.
    pub thing: Option<Id>,
    /// The ground or floor of the place beside it, and the place in its frame.
    pub node: Id,
    pub at: Vec3,
    /// The point asked for, in that frame.
    pub asked: Vec3,
}

/// What stands about a point, in the open ground's frame.
#[derive(Default)]
struct About {
    /// The floors under the point, each with its height there.
    floors: Vec<(i64, Id)>,
    /// Every box, with the thing it is of; none for a building's own (its walls).
    boxes: Vec<(Option<Id>, Solid)>,
}

impl About {
    /// Adds what the ground's child `top` holds: a thing's boxes with all it holds, and in a building each thing by
    /// itself.
    fn add(&mut self, tree: &Tree, ground: Handle, top: Handle, p: [i64; 2]) -> Result<(), String> {
        let mut stack = vec![(top, None)];
        while let Some((h, of)) = stack.pop() {
            let Some(n) = tree.node(h).filter(|_| !carried(tree, h)) else {
                continue;
            };
            let kids = tree.children(h).unwrap_or(&[]);
            let kind = kind_of(tree, h);
            if kind == FLOOR {
                if let Some(holder) = n.parent().and_then(|b| tree.handle(b)) {
                    let under = surfaces_held(tree, h, &xform_to(tree, holder, ground)?)?;
                    let under = under.iter().filter(|s| within(&s.ring, p, 0));
                    self.floors.extend(under.map(|s| (s.y, n.id())));
                }
                stack.extend(kids.iter().map(|&c| (c, None)));
                continue;
            }
            let (f, part) = (n.fields(), [ROOM, WINDOW, PLACE].contains(&kind.as_str()));
            let holds = kids.iter().any(|&c| kind_of(tree, c) == FLOOR);
            let of = of.or((!part && !holds).then(|| n.id()));
            // A door is its doorway's; what is drawn along a line or an outline on the ground is none of its boxes.
            let shaped = f.contains_key(&F_OUTLINE) || f.contains_key(&F_LINE);
            if !part && !shaped && !f.contains_key(&crate::ground::scene::F_OPEN_DOOR_LINK) {
                let mut own = Vec::new();
                solids_of(tree, h, &xform_to(tree, h, ground)?, &mut own)?;
                self.boxes.extend(own.into_iter().map(|b| (of, b)));
            }
            stack.extend(kids.iter().map(|&c| (c, of)));
        }
        Ok(())
    }
}

/// Whether two nodes are, or are in, the same thing on the ground `ground`: two floors of a house, a chair on its porch.
pub(super) fn one_building(tree: &Tree, ground: Id, a: Id, b: Id) -> bool {
    let top = |of: Id| {
        let up = std::iter::successors(Some(of), |&n| {
            tree.node(tree.handle(n)?)?
                .parent()
                .filter(|&p| p != ground)
        });
        up.last()
    };
    top(a) == top(b)
}

impl View<'_> {
    /// Where a walk of `body`, of `radius` mm, to the point `p` of the open ground's plan (µm; its height is not read)
    /// goes when no body of that size may stand there: the module's rule, `near` (µm) a walker's goal tolerance.
    /// `None`: as [`View::level_under`] and [`View::level_near`] have it.
    /// Where the ground itself is `meant` (#11941), and it is none to stand on at `p`: on the ground's storey, not the
    /// walker's.
    pub fn beside_thing(
        &self,
        body: &Body,
        radius: i64,
        p: Vec3,
        near: i64,
        meant: bool,
    ) -> Option<Beside> {
        let found = self.level_keyed(body, p).filter(|_| !meant);
        // On its own level already, or within a storey of it by both heights: no other floor is nearer.
        if found.is_some_and(|(far, gap, ..)| !far && gap < APART / 2) {
            return None;
        }
        let ground = self.tree.handle(self.ground)?;
        let height = |node: Id, at: Vec3| {
            if node == self.ground {
                return Some(self.terrain(body, at));
            }
            let x = xform_to(self.tree, self.tree.handle(node)?, ground).ok()?;
            Some(x.point(at).ok()?.y)
        };
        let from = (node_of(body), body.pose.position);
        let stood = xform_to(self.tree, self.tree.handle(from.0)?, ground)
            .and_then(|x| x.point(from.1))
            .ok()?;
        let own = match meant {
            true => self.terrain(body, p),
            false => stood.y,
        };
        let reach = (with_clearance(radius) + 2) * 1_000;
        let bb = [p.x - reach, p.z - reach, p.x + reach, p.z + reach];
        let mut about = About::default();
        for top in self.index.near(bb) {
            about
                .add(self.tree, ground, self.tree.handle(top)?, [p.x, p.z])
                .ok()?;
        }
        let room = Height::from(radius);
        let at = [p.x, p.z];
        // A storey a body has the height for there: no floor close over it, and no wall of the building's in it.
        let under = |y: i64| {
            let low = |(h, _): &(i64, Id)| *h > y && *h < y + BODY_HIGH * 1_000;
            let wall = |(of, b): &(Option<Id>, Solid)| {
                of.is_none() && room.at_height(y, [b.y0, b.y1]) && within(&b.ring, at, 0)
            };
            !about.floors.iter().any(low) && !about.boxes.iter().any(wall)
        };
        let floors = about.floors.iter().map(|&(y, on)| (y, Some(on)));
        let (y, on) = floors
            .chain([(self.terrain(body, p), None)])
            .filter(|(y, _)| under(*y))
            .min_by_key(|(y, _)| ((y - own).abs(), -y))?;
        let on = on.filter(|&on| self.map.is_floor(on));
        let storey = |h: i64| (h - y).abs() < APART;
        if found.is_some_and(|(_, _, node, at)| height(node, at).is_none_or(storey)) {
            return None;
        }
        // No ground at the point, and some of this storey as near as a walk may end: as before.
        if found.is_none()
            && (self.ring_near(body, p, near))
                .is_some_and(|(far, _, node, at)| !far && height(node, at).is_some_and(storey))
        {
            return None;
        }
        // The thing whose box holds the point, else one whose box keeps a body of this size off it; with none, a
        // building's own box that does, or the edge of the floor the point is on.
        let too_near = |(_, b): &&(Option<Id>, Solid)| {
            room.at_height(y, [b.y0, b.y1]) && cut_round(&b.ring, at, radius)
        };
        let thing = (about.boxes.iter().filter(too_near))
            .filter_map(|(of, b)| Some((!within(&b.ring, at, 0), (*of)?)))
            .min()
            .map(|(_, thing)| thing);
        if thing.is_none() && on.is_none() && !about.boxes.iter().any(|b| too_near(&b)) {
            return None;
        }
        // An edge or a wall of a floor that is not the walker's own storey, over or under a place to stand at the very point:
        // that place. From a roof, the street under a balcony's edge, not the balcony.
        if let (None, Some(on), Some((false, _, node, _))) = (thing, on, found)
            && !((y - stood.y).abs() < APART
                && (node != self.ground || one_building(self.tree, self.ground, from.0, on)))
        {
            return None;
        }
        let apart = match (thing, on) {
            (None, Some(_)) => STEP * 1_000 + 1,
            _ => APART,
        };
        let same = |h: i64| (h - y).abs() < apart;
        let walls: Vec<&Solid> = (about.boxes.iter())
            .filter(|(of, b)| match of {
                None => room.at_height(y, [b.y0, b.y1]),
                Some(of) => Some(*of) != thing && b.y0 < y + OVER && b.y1 > y + OVER,
            })
            .map(|(_, b)| b)
            .collect();
        let keyed = self.level_keyed_near(body, p, OUT);
        let pitch = crate::spots::REACH_PITCH;
        let beside = (1..=OUT / pitch).find_map(|k| {
            let n = (6_283 * k / 1_000).max(6);
            (0..n)
                .filter_map(|j| {
                    let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                        .and_then(|q| q.rotate(Vec3::new(0, 0, k * pitch)))
                        .ok()?;
                    let q = Vec3::new(p.x + off.x, 0, p.z + off.z);
                    let (far, _, node, there) = keyed(q)?;
                    if far
                        || !height(node, there).is_some_and(same)
                        || walls.iter().any(|b| meets(&b.ring, at, [q.x, q.z]))
                    {
                        return None;
                    }
                    let stand = self.stand_reached(node, there, from)?;
                    Some((flat(q, stood), node, stand))
                })
                .min_by_key(|(far, ..)| *far)
                .map(|(_, node, stand)| (node, stand))
        });
        let (node, at) = beside.or_else(|| {
            let on = on.filter(|_| thing.is_none())?;
            let at = self.plan_in(on, p)?;
            Some((on, Vec3::new(at.x, y - height(on, at)?, at.z)))
        })?;
        let asked = match node == self.ground {
            true => p,
            false => self.plan_in(node, p)?,
        };
        Some(Beside {
            thing,
            node,
            at,
            asked: Vec3::new(asked.x, at.y, asked.z),
        })
    }
}
