//! Where a thing can stand instead of its place (#10415): the nearest spot where it stands through nothing and has under
//! it what its place has. A cup stays on its table, a chair on its floor, and what stands on the open ground goes up and
//! down with it, a [`STEP`] at most, and not into a water.
//!
//! - **On this side of the wall.** What is in a room with an outline stays inside it. Any other goes no way that a wall is
//!   in: between the middle of its place and that of the spot nothing stands that is taller than a [`STEP`] and that a
//!   body cannot go under, but for what is in its way at its place. One on a floor of its building ([`super::walls`]) stays
//!   on the floors there, and a wall of that building it stands in is in its way only round its middle.
//! - **Bounded.** The tests of boxes, footings and ways of all the searches of one change come out of one count.

use super::*;
use crate::courses::punts::waters_of;
use crate::ground::scene::{F_OUTLINE, Terrain, Water, floors_held, ring_mm, wet, within};
use crate::ground::{BODY_HIGH, STEP};

/// What a search for a spot goes by ([`spot_near`]).
#[derive(Clone, Copy)]
pub struct Search<'a> {
    /// How far from its place the thing may stand, µm.
    pub within: i64,
    /// What is in its way at its place, and is no wall between that and a spot.
    pub by: &'a BTreeSet<Id>,
    /// How many tests may still be made; at most [`SEARCH_TESTS`] at first.
    pub tests: &'a Cell<u64>,
    /// Boxes on the open ground that it stands clear of, though nothing is there (ways, #11654). Where there are any, it
    /// may stand through what is in its way at its place (`by`), as it does there.
    pub clear_of: &'a [Solid],
}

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

/// What keeps a thing on its side of a wall.
#[derive(Default)]
struct Side {
    /// The outlines it stays inside, where there are any: that of the room it is in, or of the floors it is on.
    rings: Vec<Vec<[i64; 2]>>,
    /// The boxes that a body does not get past, round the middle of its place.
    middle: [i64; 2],
    walls: Vec<[[i64; 2]; 4]>,
}

impl Side {
    /// That of the thing `whole` with node `id`, which is in `up`; `foot` is how low it stands, `bb` how far it may go.
    fn of(
        tree: &Tree,
        [ga, up]: [Handle; 2],
        (id, whole, foot): (Id, &Whole, i64),
        bb: [i64; 4],
        by: &BTreeSet<Id>,
    ) -> Option<Side> {
        let outline = tree.node(up)?.fields().get(&F_OUTLINE);
        if let Some(outline) = outline.filter(|_| up != ga) {
            let x = xform_to(tree, up, ga).ok()?;
            let ring = ring_mm(outline).ok()?.into_iter();
            let ring = ring.map(|[u, v]| x.point(Vec3::new(u, 0, v)).ok().map(|p| [p.x, p.z]));
            return Some(Side {
                rings: vec![ring.collect::<Option<_>>()?],
                ..Side::default()
            });
        }
        let boxes = || whole.own.iter().chain(whole.tops.iter().map(|(s, _)| s));
        let b = bounds(boxes());
        let middle = [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];
        let ground = tree.node(ga)?.id();
        let inside = Inside::all(tree, ground, id);
        let rings = inside.first().map(|i| i.outlines(tree, ground));
        let rings = rings.unwrap_or_default();
        // With its middle past the outer wall it comes back in through that wall.
        if !rings.is_empty() && !rings.iter().any(|r| within(r, middle, 0)) {
            return Some(Side {
                rings,
                ..Side::default()
            });
        }
        let top = boxes().map(|s| s.y1).max()?;
        let (low, high) = (foot + STEP * 1000, top.max(foot + BODY_HIGH * 1000));
        let mut walls = Vec::new();
        near(tree, ga, bb, |other, own, _| {
            if whole.ids.contains(&other) {
                return;
            }
            let gives_way = by.contains(&other) || holds(tree, id, other);
            for o in own.iter().filter(|o| o.y1 > low && o.y0 < high) {
                let wall = inside.iter().any(|i| i.holder == other && i.wall(o));
                let through_it = || match wall {
                    true => within(&o.ring, middle, 0),
                    false => whole.own.iter().any(|s| through(s, o).is_some()),
                };
                // What hangs over its place is no wall.
                let over = o.y0 >= top - TOUCH && within(&o.ring, middle, 0);
                if !(over || gives_way && through_it()) {
                    walls.push(o.ring);
                }
            }
        });
        Some(Side {
            rings,
            middle,
            walls,
        })
    }

    /// How many tests one spot costs with so many `feet`.
    fn tests(&self, feet: usize) -> u64 {
        let points = self.rings.iter().map(Vec::len).sum::<usize>();
        (feet * points + self.walls.len()) as u64
    }

    /// Whether the thing is still on it with its feet at `feet`, `off` from where they are.
    fn holds(&self, feet: &[[i64; 2]], off: [i64; 2]) -> bool {
        let to = |p: &[i64; 2]| [p[0] + off[0], p[1] + off[1]];
        let on = |p: &[i64; 2]| self.rings.iter().any(|r| within(r, to(p), TOUCH));
        let way = [self.middle, to(&self.middle)];
        (self.rings.is_empty() || feet.iter().all(on)) && !self.walls.iter().any(|w| cuts(way, w))
    }
}

/// Whether the way from one point to the other of `way` meets the box over `ring`, its edge too.
pub(super) fn cuts(way: [[i64; 2]; 2], ring: &[[i64; 2]; 4]) -> bool {
    let sides = (0..4).map(|k| [ring[k], ring[(k + 1) % 4]]);
    // No line along the way or along a side of the box has the two on either side of it.
    sides.chain([way]).all(|[p, q]| {
        let n = [q[1] - p[1], p[0] - q[0]].map(i128::from);
        let span = |points: &[[i64; 2]]| {
            let far = |v: &[i64; 2]| n[0] * i128::from(v[0]) + n[1] * i128::from(v[1]);
            let ends = |(a, b): (i128, i128), d: i128| (a.min(d), b.max(d));
            points.iter().map(far).fold((i128::MAX, i128::MIN), ends)
        };
        let (a, b) = (span(&way), span(ring));
        a.0 <= b.1 && b.0 <= a.1
    })
}

/// The nearest spot found ([`free_spot`]) near where node `id` stands on `tree`, whose open ground is `ground`, where it
/// stands through no other thing, has under it what it has where it stands and is on the same side of every wall: its
/// position there, as its pose has it, µm. None when there is none so near, when the tests ran out first, or when it is
/// in a slot and what holds it there is not known.
pub fn spot_near(tree: &Tree, ground: Id, id: Id, search: Search<'_>) -> Option<Vec3> {
    let Search {
        within: reach,
        by,
        tests,
        clear_of,
    } = search;
    let (h, ga) = (tree.handle(id)?, tree.handle(ground)?);
    let n = tree.node(h)?;
    let up = tree.handle(n.parent()?)?;
    let here = xform_to(tree, h, ga).ok()?.pos;
    let whole = whole(tree, h, ga);
    let boxes = || whole.own.iter().chain(whole.tops.iter().map(|(s, _)| s));
    let b = bounds(boxes());
    let wide = [b[0] - reach, b[1] - reach, b[2] + reach, b[3] + reach];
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
    let footing = (feet.len() * (under.tops.len() + 1)) as u64;
    spends(tests, 2 * footing).ok()?;
    let held = feet.iter().filter_map(|p| under.at(*p, foot)).max();
    let on_it = held.is_some_and(|(y, _)| (foot - y).abs() <= LOW);
    if n.slot().is_some() && !on_it {
        return None;
    }
    let side = Side::of(tree, [ga, up], (id, &whole, foot), wide, by)?;
    let on_land = up == ga && held.is_some_and(|(_, land)| land);
    let waters: Vec<Water> = waters_of(tree, ground).ok()?.0;
    // One that was in a water may be in it again.
    let dry = !feet.iter().any(|p| wet(&waters, *p));
    let same = |p: [i64; 2], up: i64| match (under.at(p, foot + up), held) {
        (Some((y, land)), Some((was, _))) => {
            let step = if on_land && land { STEP * 1000 } else { LOW };
            (up + was - y).abs() <= step && !(land && dry && wet(&waters, p))
        }
        (None, None) => true,
        _ => false,
    };
    let most = feet.iter().filter(|p| same(**p, 0)).count();
    let footing = footing + (feet.len() * waters.len()) as u64;
    let near = |dx: i64, dz: i64| {
        let [x, z, r] = [dx, dz, reach].map(|v| i128::from(v).pow(2));
        x + z <= r
    };
    let on_a_way = |dx: i64, dz: i64| {
        let to = |s: &Solid| Solid {
            ring: s.ring.map(|[x, z]| [x + dx, z + dz]),
            ..s.clone()
        };
        let own = whole.own.iter().map(to);
        let mut own = own.flat_map(|s| clear_of.iter().map(move |w| through(&s, w).is_some()));
        let tops = whole.tops.iter().map(|(s, y)| (to(s), *y));
        let mut tops =
            tops.flat_map(|(s, y)| clear_of.iter().map(move |w| crosses(w, &s, y).is_some()));
        own.any(|on| on) || tops.any(|on| on)
    };
    // One that is in no way already is not what shuts it.
    if !clear_of.is_empty() && !on_a_way(0, 0) {
        return None;
    }
    let lift = |dx: i64, dz: i64| {
        if !near(dx, dz) {
            return Ok(None);
        }
        spends(tests, (clear_of.len() * boxes().count()) as u64)?;
        if on_a_way(dx, dz) {
            return Ok(None);
        }
        spends(tests, side.tests(feet.len()))?;
        if !side.holds(&feet, [dx, dz]) {
            return Ok(None);
        }
        spends(tests, footing)?;
        let land = |p: [i64; 2]| under.land(p);
        let up = match on_land {
            true => land([here.x + dx, here.z + dz]).zip(land([here.x, here.z])),
            false => Some((0, 0)),
        };
        let up = up.map(|(to, from)| to - from);
        let there = |up: i64| {
            let on = feet.iter().filter(|p| same([p[0] + dx, p[1] + dz], up));
            up.abs() <= STEP * 1000 && on.count() >= most
        };
        Ok(up.filter(|up| there(*up)))
    };
    let none = BTreeSet::new();
    let aside = if clear_of.is_empty() { &none } else { by };
    let free = free_spot(tree, ga, (id, aside), tests, lift);
    let [x, y, z] = free.ok()??.at;
    // A slot's own point is not in the pose of what is in it.
    let point = n
        .slot()
        .map_or(Some(Vec3::ZERO), |s| slot_point(tree, up, s));
    let point = point?;
    Some(Vec3::new(x - point.x, y - point.y, z - point.z))
}
