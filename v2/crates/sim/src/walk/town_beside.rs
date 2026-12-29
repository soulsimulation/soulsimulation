//! Beside what stands there (#11675): a walk to a point of the open ground's plan where a table, a bed or a counter
//! stands goes to the nearest place beside that thing on the same storey.
//!
//! - **Which storey.** Of the floors under the point and the open ground, the one nearest the walker's own height: a
//!   table indoors is the room's, not the roof's over it or the storey's above; a bed upstairs is the walker's who is
//!   upstairs. [`View::level_under`] reads only where a body may stand, so it went to the other storey.
//! - **Which place.** On the first ring round the point, [`crate::spots::REACH_PITCH`] apart out to [`OUT`], with a
//!   place the walk may reach, clear of every doorway and stair: the one nearest the walker. None with a building's own
//!   wall between it and the point, the sill under a window with it, or a thing over [`OVER`]: never the next room, nor
//!   the ground outside.
//! - **Only then.** A point the walk may stand on, one with no ground at it but some of the same storey within a
//!   walker's goal tolerance (beside a post or a low beam: [`View::level_near`] and the spot tables grant the nearest
//!   place to the point), one under which nothing stands, a wall and a thing wider than [`OUT`] each way are answered
//!   as before.
//!
//! Read once as a walk starts, and only for a point that is no place to stand on the walker's own level: what stands
//! about the point, from the tree, and map lookups. No route search.

use super::*;
use crate::ground::scene::{
    F_LINE, F_OUTLINE, PLACE, ROOM, Room as Height, Solid, WINDOW, carried, kind_of, solids_of,
    surfaces_held, within,
};
use crate::ground::{MARGIN, cut_round};
use crate::walk::under::meets;
use replica::tree::Handle;

/// How far from the point a place beside what stands there may lie, µm: past the side of a bed 2 m wide.
pub const OUT: i64 = 1_500_000;
/// How far apart two storeys lie at the least, µm: less, and the two heights are one storey's (a stage on a floor, a
/// house's floor and the ground outside).
const APART: i64 = 1_500_000;
/// A thing higher over the floor than this parts one side from the other, µm: a fence, a wardrobe; not the chairs about
/// a table. What is a building's own parts them at any height that stops a body: a wall is cut at each opening, and
/// under a window only its sill is left.
const OVER: i64 = 1_000_000;

/// Where a walk to a point goes when a thing stands there ([`View::beside_thing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beside {
    /// The thing that stands at the point.
    pub thing: Id,
    /// The ground or floor of the place beside it, and the place in its frame.
    pub node: Id,
    pub at: Vec3,
    /// The point asked for, in that frame.
    pub asked: Vec3,
}

/// What stands about a point, in the open ground's frame.
#[derive(Default)]
struct About {
    /// The heights of the floors under the point.
    floors: Vec<i64>,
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
                    self.floors.extend(under.map(|s| s.y));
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

impl View<'_> {
    /// Where a walk of `body`, of `radius` mm, to the point `p` of the open ground's plan (µm; its height is not read)
    /// goes when a thing stands there: the module's rule, `near` (µm) a walker's goal tolerance. `None`: as
    /// [`View::level_under`] and [`View::level_near`] have it.
    pub fn beside_thing(&self, body: &Body, radius: i64, p: Vec3, near: i64) -> Option<Beside> {
        let found = self.level_keyed(body, p);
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
        let reach = (radius + MARGIN + 2) * 1_000;
        let bb = [p.x - reach, p.z - reach, p.x + reach, p.z + reach];
        let mut about = About::default();
        for top in self.index.near(bb) {
            about
                .add(self.tree, ground, self.tree.handle(top)?, [p.x, p.z])
                .ok()?;
        }
        let floors = (about.floors.iter().copied()).chain([self.terrain(body, p)]);
        let y = floors.min_by_key(|y| ((y - stood.y).abs(), -y))?;
        let same = |h: i64| (h - y).abs() < APART;
        if found.is_some_and(|(_, _, node, at)| height(node, at).is_none_or(same)) {
            return None;
        }
        // No ground at the point, and some of this storey as near as a walk may end: as before.
        if found.is_none()
            && (self.ring_near(body, p, near))
                .is_some_and(|(far, _, node, at)| !far && height(node, at).is_some_and(same))
        {
            return None;
        }
        // The thing whose box holds the point, else one whose box keeps a body of this size off it.
        let room = Height::from(radius);
        let at = [p.x, p.z];
        let thing = (about.boxes.iter())
            .filter(|(_, b)| room.at_height(y, [b.y0, b.y1]) && cut_round(&b.ring, at, radius))
            .filter_map(|(of, b)| Some((!within(&b.ring, at, 0), (*of)?)))
            .min()?
            .1;
        let walls: Vec<&Solid> = (about.boxes.iter())
            .filter(|(of, b)| match of {
                None => room.at_height(y, [b.y0, b.y1]),
                Some(of) => *of != thing && b.y0 < y + OVER && b.y1 > y + OVER,
            })
            .map(|(_, b)| b)
            .collect();
        let keyed = self.level_keyed_near(body, p, OUT);
        let pitch = crate::spots::REACH_PITCH;
        let (node, at) = (1..=OUT / pitch).find_map(|k| {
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
