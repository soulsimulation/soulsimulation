//! Things that stood through each other before a change, and how the two stood (#10415). An imported world has such
//! pairs from its first day, and an edit that moves one of them away is no reason to keep it away: where an undo has the
//! two stand again exactly as they stood, neither has come into the other's way.
//!
//! The open ground is one of such a pair too, with what stood where it had no terrain yet (#10541): an undo takes ground
//! from under nothing that stands on it by now ([`from_under`]), but what stood over none before may do so again.

use super::*;
use crate::ground::open::standing_on;
use crate::ground::scene::{Terrain, tile_key};
use replica::apply::Replica;
use replica::pose::{Frame, Pose};

/// Pairs of things that stood through each other, each with how the two stood: of each, the pose of it and of what it is
/// in, up to what holds them both. A pair that moves with what holds it stands as it stood.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stood(pub(crate) BTreeMap<[Id; 2], Vec<[Vec<Pose>; 2]>>);

impl Stood {
    /// Whether `a` and `b` stand on `tree` as they did when they stood through each other.
    pub fn again(&self, tree: &Tree, a: Id, b: Id) -> bool {
        let pair = [a.min(b), a.max(b)];
        let how = |all: &Vec<_>| poses(tree, pair).is_some_and(|now| all.contains(&now));
        self.0.get(&pair).is_some_and(how)
    }

    /// Adds the pairs of `other`.
    pub fn extend(&mut self, other: &Stood) {
        for (pair, all) in &other.0 {
            let mine = self.0.entry(*pair).or_default();
            for how in all {
                if !mine.contains(how) {
                    mine.push(how.clone());
                }
            }
        }
    }

    /// About how many bytes it takes.
    pub fn size(&self) -> usize {
        let poses = self.0.values().flatten().flatten().map(Vec::len);
        self.0.len() * 64 + poses.sum::<usize>() * size_of::<Pose>()
    }
}

/// The poses of each of `pair` and of what it is in, up to what holds both.
fn poses(tree: &Tree, pair: [Id; 2]) -> Option<[Vec<Pose>; 2]> {
    let up = |id: Id| std::iter::successors(Some(id), move |i| parent(tree, *i));
    let first: BTreeSet<Id> = up(pair[0]).collect();
    let both = up(pair[1]).find(|i| first.contains(i))?;
    let pose = |id: Id| {
        let n = tree.node(tree.handle(id)?)?;
        let at = n.place()?;
        Some(Pose {
            frame: Frame {
                node: n.parent()?,
                slot: n.slot(),
            },
            position: at.position,
            orientation: at.orientation,
            support: at.support,
        })
    };
    let of = |id| up(id).take_while(|i| *i != both).map(pose).collect();
    let [a, b]: [Option<Vec<Pose>>; 2] = pair.map(of);
    Some([a?, b?])
}

/// The things that `part` moves, removes or reshapes, with all that is in them, and what each of those stands through on
/// `before`, the world without it. Two that it takes along together are none: they stand as they stood.
pub fn stood(before: &Tree, ground: Id, part: &Part) -> Stood {
    let mut out = Stood::default();
    let Some(ga) = before.handle(ground) else {
        return out;
    };
    if let Some((side, laid)) = laid(before, ground, part) {
        for id in standing_on(before, ground, (side, &laid)).unwrap_or_default() {
            let pair = [ground.min(id), ground.max(id)];
            out.0.entry(pair).or_default().extend(poses(before, pair));
        }
    }
    let changed = crate::ground::changed(before, part).into_iter();
    let changed: BTreeSet<Id> = changed.filter(|id| *id != ground).collect();
    // Each with the outermost thing that takes it along, its shape and the bounds of that.
    let mut own: BTreeMap<Id, (Id, Shape, [i64; 4])> = BTreeMap::new();
    for &id in &changed {
        let mut above = std::iter::successors(parent(before, id), |p| parent(before, *p));
        let Some(h) = before
            .handle(id)
            .filter(|_| !above.any(|p| changed.contains(&p)))
        else {
            continue;
        };
        let mut stack = vec![h];
        while let Some(at) = stack.pop() {
            let Some(n) = before.node(at) else { continue };
            if at != h && carried(before, at) {
                continue;
            }
            stack.extend(before.children(at).unwrap_or(&[]));
            let shape = shape(before, at, ga);
            let solids = shape.0.iter().chain(shape.1.iter().map(|(s, _)| s));
            let bb = bounds(solids);
            if bb[0] <= bb[2] {
                own.insert(n.id(), (id, shape, bb));
            }
        }
    }
    if own.is_empty() {
        return out;
    }
    let all = own.values().map(|(.., b)| *b).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    });
    near(before, ga, all.unwrap_or_default(), |other, boxes, top| {
        let bb = bounds(boxes.iter().chain(top.map(|(s, _)| s)));
        let mover = own.get(&other).map(|(top, ..)| *top);
        for (thing, (top_of_it, mine, mb)) in &own {
            let along = mover == Some(*top_of_it)
                && ![*thing, other]
                    .iter()
                    .any(|n| n != top_of_it && changed.contains(n));
            // A pair of its own is met twice.
            let once = mover.is_none() || *thing < other;
            let (it, them) = ((&mine.0[..], mine.1.as_ref()), (boxes, top));
            // What is in the other is a pair only where the rule takes it for one (#11587).
            let a_pair = || {
                !holds(before, *thing, other)
                    || walls::in_a_wall(before, ground, (*thing, it), (other, them))
            };
            if once && !along && meets(mb, &bb) && cross(it, them) && a_pair() {
                let pair = [other.min(*thing), other.max(*thing)];
                out.0.entry(pair).or_default().extend(poses(before, pair));
            }
        }
    });
    out
}

/// The tiles, `side` µm a side, that `part` gives the open ground `ground` where it has none on `before`: none when there
/// are no such, or it has no terrain yet.
fn laid(before: &Tree, ground: Id, part: &Part) -> Option<(i64, BTreeSet<(i64, i64)>)> {
    let changes = part.effects.iter().flat_map(|e| match &e.body {
        Body::Changes(cs) => cs.as_slice(),
        _ => &[],
    });
    let rows = changes.flat_map(|c| match &c.change {
        Change::Rows {
            node, field, rows, ..
        }
        | Change::Set {
            node,
            field,
            to: Value::Array(rows),
            ..
        } if *node == ground && *field == F_TILES => rows.as_slice(),
        _ => &[],
    });
    let mut laid: BTreeSet<(i64, i64)> = rows.filter_map(tile_key).collect();
    if laid.is_empty() {
        return None;
    }
    let (side, was) = Terrain::keys(before, ground).ok()??;
    for tile in &was {
        laid.remove(tile);
    }
    (!laid.is_empty()).then_some((side, laid))
}

/// The first thing that stands on a tile which `part` takes off the open ground `ground` of `copy`, once it has: none where
/// it takes none off. Not one that stood so before that ground was laid (`stood`), nor a body among `bodies`, which the
/// guard judges.
pub fn from_under(
    copy: &Replica,
    ground: Id,
    part: &Part,
    (stood, bodies): (&Stood, &[Id]),
) -> Result<Option<Id>, String> {
    let Some((side, was)) = Terrain::keys(copy.tree(), ground)? else {
        return Ok(None);
    };
    let mut after = copy.tree().frozen();
    after.apply(copy.header(), part).map_err(|r| r.detail)?;
    let mut gone: BTreeSet<(i64, i64)> = was.into_iter().collect();
    for tile in Terrain::keys(&after, ground)?.map_or(Vec::new(), |(_, now)| now) {
        gone.remove(&tile);
    }
    if gone.is_empty() {
        return Ok(None);
    }
    let on = standing_on(&after, ground, (side, &gone))?;
    let new = |id: &Id| !bodies.contains(id) && !stood.again(&after, *id, ground);
    Ok(on.into_iter().find(new))
}
