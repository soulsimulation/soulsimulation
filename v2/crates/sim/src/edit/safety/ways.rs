//! Who is shut in keeps the way to what opens it (#11730).
//!
//! A thing may stand shut with somebody inside, who opens it again from there. While it does, a change that would bar
//! their way to where that is done is refused, whatever makes it: a box in the way, ground taken, a door locked.
//!
//! Asked of each body with no way out before the change: whether it gets out by opening what it gets to, one thing after
//! the other, before it and after it. One that did and does no more is named, with the first thing that it could open and
//! can't then. A second way to open it, or another way round, is enough; one that could not get out before keeps nothing.
//!
//! What opens what is read from the world by whoever has its entries ([`Opens`]): here no kind is named. An opening joins the
//! ground on every side of what goes, or comes, with it. Whether the body has what the act needs (a key) is not asked: the
//! way there stays free all the same.
//!
//! It is found once, off the clock, with the guard ([`Known::inside`]), and only where somebody is shut in; the commit tick
//! looks it up.

use super::*;

/// How far under the lower edge of what goes, and how far over its upper edge, the ground lies that it opens, mm: a hatch
/// is come to from the floor below.
const UNDER: i64 = 3_000;
const OVER: i64 = 500;
/// How far apart the points along its edges are at most, µm.
const APART: i64 = 250_000;
/// How much farther than a body's own round the ground beside what goes may begin, mm: a corner is cut a tenth farther, and
/// the nearest of the points may be off to the side. No more, for behind a wall another room begins.
const BETWEEN: i64 = 25;

/// An act of a thing that takes away something it stands in the way with, or lays ground where there was none.
#[derive(Clone, Debug)]
pub struct Opening {
    pub thing: Id,
    pub act: String,
    /// The points it is done at, µm in the open ground's frame, and how near a body gets to each, mm; none where it is
    /// done from anywhere.
    pub at: Vec<Vec3>,
    pub near: i64,
    /// Points along the edges of what goes or comes, at its lower edge, each with the height from there to its upper one,
    /// µm in the open ground's frame ([`Opening::along`]).
    pub edges: Vec<(Vec3, i64)>,
}

impl Opening {
    /// Adds the points along `ring`, a box or a surface from the height `y0` up to `y1`.
    pub fn along(&mut self, ring: &[[i64; 2]], (y0, y1): (i64, i64)) {
        for (k, a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let n = (dx.abs().max(dz.abs()) / APART + 1).min(1_000);
            let point = |i: i64| Vec3::new(a[0] + dx * i / n, y0, a[1] + dz * i / n);
            self.edges.extend((0..n).map(|i| (point(i), y1 - y0)));
        }
    }
}

/// What a world says of its things that stand shut and of its locked doors, by its entries.
pub trait Opens {
    /// Every act that opens something on `tree` as it stands, `ground` its open ground.
    fn openings(&self, tree: &Tree, ground: Id) -> Vec<Opening>;
    /// Which of `doors` are locked on `tree`, and to whom.
    fn locks(&self, tree: &Tree, doors: &BTreeSet<Id>) -> Arc<Locks>;
}

/// How a body gets out of where it is: whether it does, and which openings it came to on the way, in order.
#[derive(Clone, Default)]
struct Out {
    gets: bool,
    by: Vec<usize>,
}

/// One side of the change with what opens there.
struct Shut<'a> {
    side: &'a Side,
    openings: Vec<Opening>,
    locks: Arc<Locks>,
    /// How far from what goes the ground begins that a body of this class stands on, mm.
    beside: i64,
    /// The ground as a body walks it, by what it gets by.
    past: Found<Able, Arc<Past>>,
    /// The pieces each opening joins.
    joins: Found<usize, Arc<Vec<u32>>>,
    outs: Found<(Able, Vec<u32>), Out>,
}

impl<'a> Shut<'a> {
    fn of(side: &'a Side, tree: &Tree, (ground, opens): (Id, &dyn Opens), size: Size) -> Shut<'a> {
        Shut {
            side,
            openings: opens.openings(tree, ground),
            locks: opens.locks(tree, &side.map.doors()),
            beside: size.radius_mm() * 6 / 5 + BETWEEN,
            past: Found::default(),
            joins: Found::default(),
            outs: Found::default(),
        }
    }

    fn joined(&self, k: usize) -> Arc<Vec<u32>> {
        self.joins.get(k, |_| {
            let edges = &self.openings[k].edges;
            let beside = |q: &u32| {
                edges.iter().any(|(p, up)| {
                    let high = (-(up + OVER * 1000))..=UNDER * 1000;
                    self.side.is_by(*q, *p, self.beside, &high)
                })
            };
            // Only what lies about it is looked at.
            let mut wide = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
            for (p, _) in edges {
                let (x, z, d) = (p.x / 1000, p.z / 1000, self.beside);
                wide[0] = wide[0].min(x - d);
                wide[1] = wide[1].min(z - d);
                wide[2] = wide[2].max(x + d);
                wide[3] = wide[3].max(z + d);
            }
            let map = &self.side.map;
            let mut on: BTreeSet<u32> = (0..map.counts().0 as u32)
                .filter(|&q| map.is_floor(map.patch_of(q).node) || map.meets(q, wide))
                .filter(beside)
                .collect();
            // A stair or a ladder that it bars.
            let barred = self.side.links.values().filter(|(why, _)| why.is_some());
            for (_, ends) in barred {
                if ends.iter().any(|q| on.contains(q)) {
                    on.extend(ends);
                }
            }
            Arc::new(on.into_iter().collect())
        })
    }

    /// How `w` gets out from the pieces `on`.
    fn out(&self, w: &Who, on: &[u32]) -> Out {
        let ask = (able(w, &self.locks), on.to_vec());
        self.outs.get(ask, |(by, on)| {
            let find = |by: &Able| Arc::new(self.side.map.past(by.0, (w.body, &self.locks)));
            let mut past = Past::clone(&self.past.get(by.clone(), find));
            let m = usize::from(w.has & ALL);
            let open = self.side.parts[m].iter().zip(&past.part);
            let open = open.filter(|(p, _)| self.side.main[m] == Some(**p));
            let open: BTreeSet<u32> = open.map(|(_, p)| *p).collect();
            let mut out = Out::default();
            loop {
                let comes = past.comes_to(on.iter().map(|q| past.part[*q as usize]));
                out.gets = !comes.is_disjoint(&open);
                if out.gets {
                    return out;
                }
                let theirs = past.part.iter().zip(0..);
                let theirs: Vec<u32> = (theirs.filter(|(p, _)| comes.contains(p)))
                    .map(|(_, q)| q)
                    .collect();
                let gets_to = |o: &Opening| {
                    o.at.iter().all(|p| {
                        let to = theirs.iter().filter(|q| self.side.at_hand(**q, *p, o.near));
                        let to = to.map(|q| past.part[*q as usize]).collect();
                        past.always(&comes, &to)
                    })
                };
                let left = (0..self.openings.len()).filter(|k| !out.by.contains(k));
                let now: Vec<usize> = left.filter(|k| gets_to(&self.openings[*k])).collect();
                if now.is_empty() {
                    return out;
                }
                for k in now {
                    let parts = self.joined(k);
                    past.join(parts.iter().map(|q| past.part[*q as usize]).collect());
                    out.by.push(k);
                }
            }
        })
    }
}

impl Side {
    /// Whether a body with abilities `has` on the pieces `on` has no way out; a zone with no open ground has none to go to.
    fn shuts_in(&self, on: &[u32], has: Mask) -> bool {
        let main = self.main[usize::from(has & ALL)].is_some();
        main && !on.is_empty() && !on.iter().any(|q| self.out_piece(*q, has))
    }

    /// Whether piece `q` comes within `near` mm across the ground of the point `at` (µm, the open ground's frame), its
    /// ground as far under that as `high` says, µm.
    pub(super) fn is_by(
        &self,
        q: u32,
        at: Vec3,
        near: i64,
        high: &std::ops::RangeInclusive<i64>,
    ) -> bool {
        let map = &self.map;
        let node = map.patch_of(q).node;
        let floor = map.is_floor(node);
        let Some(p) = (if floor { map.local(node, at) } else { Some(at) }) else {
            return false;
        };
        let low = map.piece(q).vertices.first();
        let low = low.map_or(0, |v| i64::from(v[1]) * 1000);
        let land = self.tops.as_ref().filter(|_| !floor);
        let foot = land.and_then(|t| t.height_at(p.x, p.z)).unwrap_or(low);
        high.contains(&(p.y - foot)) && map.off_piece(q, [p.x / 1000, p.z / 1000]) <= near
    }

    /// Whether a hand gets to `at` from piece `q`, as near as `near` mm across the ground.
    pub(super) fn at_hand(&self, q: u32, at: Vec3, near: i64) -> bool {
        self.is_by(q, at, near, &(-HAND_LOW * 1000..=HAND_HIGH * 1000))
    }
}

impl Guard {
    /// Off the clock: which of `bodies` the change keeps from what would let them out, each with the thing that it could
    /// open before.
    pub(super) fn finds_barred(
        &mut self,
        (before, after): (&Tree, &Tree),
        (ground, opens): (Id, &dyn Opens),
        size: Size,
        bodies: &[Who],
    ) {
        let Some(s) = self.sides.as_ref() else {
            return;
        };
        let on = |side: &Side, rises: &Rises, w: &Who| side.pieces_of(&s.places, rises, w);
        let inside = bodies.iter().filter_map(|w| {
            let on = on(&s.before, &s.before.map.rises, w);
            s.before.shuts_in(&on, w.has).then_some((w, on))
        });
        let inside: Vec<_> = inside.collect();
        if inside.is_empty() {
            return;
        }
        let then = Shut::of(&s.after, after, (ground, opens), size);
        let kept = inside.into_iter().filter_map(|(w, was)| {
            let to = then.out(w, &on(&s.after, &s.rises, w));
            (!to.gets).then_some((w, was, to))
        });
        let kept: Vec<_> = kept.collect();
        if kept.is_empty() {
            return;
        }
        let now = Shut::of(&s.before, before, (ground, opens), size);
        let mut barred = BTreeMap::new();
        for (w, was, to) in kept {
            let out = now.out(w, &was);
            if !out.gets {
                continue;
            }
            let of = |o: &Opening| (o.thing, o.act.clone());
            let left: BTreeSet<_> = to.by.iter().map(|k| of(&then.openings[*k])).collect();
            let by = || out.by.iter().map(|k| &now.openings[*k]);
            let first = by().find(|o| !left.contains(&of(o))).or(by().next_back());
            barred.extend(first.map(|o| (w.body, o.thing)));
        }
        self.barred = barred;
    }

    /// The refusal of body `w` that the change keeps from what lets it out. Lookups only.
    pub(super) fn bars(&self, w: &Who) -> Option<Unsafe> {
        let (thing, s) = (self.barred.get(&w.body)?, self.sides.as_ref()?);
        let on = s.before.pieces_of(&s.places, &s.before.map.rises, w);
        s.before.shuts_in(&on, w.has).then_some(Unsafe {
            name: CUTS_OFF,
            soul: w.soul,
            node: w.pose.frame.node,
            at: w.pose.position,
            thing: Some((*thing, Use::Opens)),
            slot: None,
            place_unknown: false,
        })
    }
}

/// Off the clock, before a guard is made for what would else need none: whether any of `bodies` may have no way out as the
/// world stands, `classes` those not of the standard class. One on its way across a link is not asked.
pub fn anybody_inside(known: &Known, bodies: &[Who], classes: &BTreeMap<Id, Size>) -> bool {
    let mut grounds: BTreeMap<(Size, Mask), (Vec<u32>, Option<u32>)> = BTreeMap::new();
    bodies.iter().filter(|w| w.crossing.is_none()).any(|w| {
        let size = classes.get(&w.body).copied().unwrap_or(Size::Standard);
        let map = match known.classes.get(&size) {
            Some((map, _)) if size != Size::Standard => *map,
            _ => known.map,
        };
        let spot = match &w.rise {
            Some(r) => map.spot_near(r.here.floor, r.here.point, REACH),
            None => map.spot_near(w.pose.frame.node, w.pose.position, AT_EDGE),
        };
        let has = w.has & ALL;
        let (parts, main) = grounds.entry((size, has)).or_insert_with(|| {
            let parts = map.parts(has);
            let main = main_part(&open_ground(map), &parts);
            (parts, main)
        });
        // In a place that nothing says the ground of: it is asked.
        let Some(spot) = spot else {
            return w.pose.frame.slot.is_some();
        };
        main.is_some_and(|main| parts[spot.piece as usize] != main)
    })
}
