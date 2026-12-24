//! Where a thing can stand instead of its place (#10415): the nearest spot where it stands through nothing and has under
//! it what its place has. A cup stays on its table, a chair on its floor, and what stands on the open ground goes up and
//! down with it.

use super::*;
use crate::ground::STEP;
use crate::ground::scene::{Terrain, floors_held, within};

/// What a thing may stand on: the tops of the others near it, their floors, and the open ground.
struct Under {
    /// Each top's ring and height, and the lowest foot that is still on it: one lower stands through it or under it.
    tops: Vec<(Vec<[i64; 2]>, i64, i64)>,
    /// The ground's terrain; one without lies at 0.
    land: Option<Terrain>,
}

impl Under {
    /// What is there within `bb`, but for what is `mine`.
    fn of(tree: &Tree, ground: Id, bb: [i64; 4], mine: &BTreeSet<Id>) -> Option<Under> {
        let ga = tree.handle(ground)?;
        let mut tops = Vec::new();
        near(tree, ga, bb, |id, own, top| {
            if !mine.contains(&id) {
                let own = own.iter().map(|s| (s, s.y1));
                for (s, y) in own.chain(top.map(|(s, y)| (s, *y))) {
                    tops.push((s.ring.to_vec(), y, y - TOUCH));
                }
            }
        });
        let mut stack = vec![ga];
        while let Some(h) = stack.pop() {
            let kids = tree.children(h).unwrap_or(&[]);
            let thing = tree.node(h).filter(|_| !kids.is_empty());
            let Some(id) = thing.map(|n| n.id()).filter(|id| !mine.contains(id)) else {
                continue;
            };
            stack.extend(kids);
            let floors = floors_held(tree, id, ground).into_iter();
            tops.extend(floors.map(|s| (s.ring, s.y, s.y - STEP * 1000)));
        }
        let land = Terrain::within(tree, ground, bb).ok()?;
        Some(Under { tops, land })
    }

    fn land(&self, [x, z]: [i64; 2]) -> Option<i64> {
        self.land.as_ref().map_or(Some(0), |t| t.height_at(x, z))
    }

    /// How high what a foot at `foot` has under it at `p` is, and whether that is the open ground.
    fn at(&self, p: [i64; 2], foot: i64) -> Option<(i64, bool)> {
        let tops = self.tops.iter().filter(|(_, _, least)| foot >= *least);
        let tops = tops.filter(|(ring, ..)| within(ring, p, 0));
        let top = tops.map(|(_, y, _)| (*y, false)).max();
        let land = self.land(p).filter(|y| foot >= *y - STEP * 1000);
        top.max(land.map(|y| (y, true)))
    }
}

/// The nearest spot found ([`free_spot`]), at most `within` µm from where node `id` stands on `tree`, whose open ground is
/// `ground`, where it stands through no other thing and has under it what it has where it stands: its position there, as
/// its pose has it, µm. None when there is none so near, when the search stopped first, or when it is in a slot and
/// what holds it there is not known.
pub fn spot_near(tree: &Tree, ground: Id, id: Id, within: i64) -> Option<Vec3> {
    let (h, ga) = (tree.handle(id)?, tree.handle(ground)?);
    let n = tree.node(h)?;
    let up = tree.handle(n.parent()?)?;
    let here = xform_to(tree, h, ga).ok()?.pos;
    let whole = whole(tree, h, ga);
    let boxes = || whole.own.iter().chain(whole.tops.iter().map(|(s, _)| s));
    let b = bounds(boxes());
    let wide = [b[0] - within, b[1] - within, b[2] + within, b[3] + within];
    let under = Under::of(tree, ground, wide, &whole.ids)?;
    // The corners and the middle of each box it stands on.
    let foot = boxes().map(|s| s.y0).min()?;
    let on = boxes().filter(|s| s.y0 <= foot + TOUCH);
    let feet: Vec<[i64; 2]> = on
        .flat_map(|s| {
            let sum = |k: usize| s.ring.iter().map(|p| p[k]).sum::<i64>() / 4;
            s.ring.into_iter().chain([[sum(0), sum(1)]])
        })
        .collect();
    let held = feet.iter().filter_map(|p| under.at(*p, foot)).max();
    let on_it = held.is_some_and(|(y, _)| (foot - y).abs() <= LOW);
    if n.slot().is_some() && !on_it {
        return None;
    }
    let same = |p: [i64; 2], up: i64| match (under.at(p, foot + up), held) {
        (Some((_, true)), Some((_, true))) | (None, None) => true,
        (Some((y, _)), Some((was, _))) => (up + was - y).abs() <= LOW,
        _ => false,
    };
    let most = feet.iter().filter(|p| same(**p, 0)).count();
    let on_land = up == ga && held.is_some_and(|(_, land)| land);
    let lift = |dx: i64, dz: i64| {
        let up = match on_land {
            true => under.land([here.x + dx, here.z + dz])? - under.land([here.x, here.z])?,
            false => 0,
        };
        let there = feet.iter().filter(|p| same([p[0] + dx, p[1] + dz], up));
        (there.count() >= most).then_some(up)
    };
    let mut budget = SEARCH_TESTS;
    let free = free_spot(tree, ga, id, &mut budget, lift);
    let [x, y, z] = free.ok()??.at;
    // A slot's own point is not in the pose of what is in it.
    let point = n
        .slot()
        .map_or(Some(Vec3::ZERO), |s| slot_point(tree, up, s));
    let point = point?;
    let at = Vec3::new(x - point.x, y - point.y, z - point.z);
    let was = n.place()?.position;
    let far = [at.x - was.x, at.z - was.z].map(i128::from);
    let near = far[0] * far[0] + far[1] * far[1] <= i128::from(within).pow(2);
    near.then_some(at)
}
