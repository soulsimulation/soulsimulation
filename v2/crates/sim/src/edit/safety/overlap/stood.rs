//! Things that stood through each other before a change, and how the two stood (#10415). An imported world has such
//! pairs from its first day, and an edit that moves one of them away is no reason to keep it away: where an undo has the
//! two stand again exactly as they stood, neither has come into the other's way.

use super::*;
use replica::pose::{Frame, Pose};

/// Pairs of things that stood through each other, each with how the two stood: of each, the pose of it and of what it is
/// in, up to what holds them both. A pair that moves with what holds it stands as it stood.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stood(BTreeMap<[Id; 2], Vec<[Vec<Pose>; 2]>>);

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
            if once
                && !along
                && meets(mb, &bb)
                && cross((&mine.0, mine.1.as_ref()), (boxes, top))
                && !holds(before, *thing, other)
            {
                let pair = [other.min(*thing), other.max(*thing)];
                out.0.entry(pair).or_default().extend(poses(before, pair));
            }
        }
    });
    out
}
