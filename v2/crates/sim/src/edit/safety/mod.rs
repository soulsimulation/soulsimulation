//! The safety rule (Engine v2 G2, #2761): a change that would bury a Soul's body, change what it is using, or leave it
//! no way out is refused before it commits, naming the Soul (`replica::edit::Unsafe`). One function for every caller:
//! a creator's edit, a thing a Soul sets down (E4), a form's effect that can close a way, such as a lock or a shut
//! door (E16), and an undo. Each hands it the would-be change as the part it would commit; none writes a second.
//!
//! - **Two steps.** [`guard`] runs off the clock thread, on the frozen copy: it applies the part to a copy of the
//!   tree, cuts the ground and route map on both sides of it (N3, N4, N5) and keeps what the verdict needs. Then
//!   [`Guard::judge`] gives the verdict for bodies as they stand: on the copy's bodies when the change is checked, and
//!   again on the tick it commits, against the bodies as they are then, so a Soul that walked in after the check
//!   still refuses it. Judging is lookups only (a spot on each map per body). A held place's rise is searched over the
//!   few metres round it, once for each side: before the change, kept by the map ([`crate::routes::Map`]); after it, by
//!   the guard, so the commit tick reads what the check found. Only a body that took its place in between is searched
//!   for on the tick. No ground is cut on the tick.
//! - **Only what a change can affect** (G2b, #3488). In a zone with a town, [`guard_on`] takes the map before the
//!   change from the town and cuts again only the squares and floors G3b's rebuild cuts again; [`guard`] cuts the
//!   whole world on both sides and is the reference its verdicts are compared with.
//! - **Bury** (`edit.would-bury`): a standing body on ground before the change (within [`AT_EDGE`]) and on none after
//!   it: at its exact point, as the mover holds it, when it stood there before ([`crate::routes::Map::spot_exact`],
//!   #6708), else within [`AT_EDGE`]. The would-be ground is cut with every box grown by the body's radius and margin
//!   (N3), so a new or moved solid whose grown footprint holds the body, a floor shrunk or moved from under it, or its
//!   node removed, all bury it.
//! - **In use** (`edit.in-use`): the change removes, moves or sets a thing a body is using: the thing whose slot its
//!   pose is in (what it sits or lies in), a surface other than its own floor that supports it (a perch: a counter, a
//!   table, a stair), or a thing in one of its body's slots (in its hand: a child of the slot, not a link). Removing or
//!   moving an ancestor touches the thing too. A Soul's own change may move what it holds (setting it down). Setting what
//!   changes only how a thing looks or is named ([`replica::fields::sets_appearance`]: its title, other names,
//!   description, uses, tint) touches nothing (#6905, #7607): it never changes its shape, place or supports.
//! - **Cut off** (`edit.would-cut-off`): N10's meaning of a way out (`crate::ground::exits`: a doorway that still
//!   passes a centre, another usable link's end, the open ground going on) followed piece to piece through N5's map
//!   for the body's own abilities ([`crate::routes::Map::parts`], a door counted as needing hands): a body has a way
//!   out when its part of the map holds the open ground at large, the part with the most open ground. A body that
//!   had one before the change and has none after it is cut off. The part, not the piece, is what is judged: a room
//!   whose door opens on a corridor whose last door is blocked passes N10's check of the body's own piece
//!   (`tests.rs`), and so would a long thin pen whose pieces each reach a square's line.
//! - **Who is judged.** Every body handed in, in the order given, at most one failure each (in use first, then bury,
//!   then cut off); nothing stops at a count.
//! - **A way kept only because it is the last** (#9127) is no way out that a change leaves: with the whole-body room
//!   check on, a floor's last flight stays offered though something stands on it ([`crate::links::last_way`]), so a
//!   Soul already up there is not lost. A change that puts something there, or takes the other way, is judged with that
//!   flight shut; one after which the way there has no more on it than before, by whichever flight, is judged as before.
//!   So is a free place ([`Guard::stand_blocked`]): a floor with nobody on it may be shut off, one with a free place not.
//! - **Seated, lying or held standing in a place** (#3280, #8000): a body in a slot is judged for what it uses, and
//!   then for being shut in. One the world's seats hold ([`Who::rise`]) is judged by its own rise: the world's rule
//!   itself ([`crate::slots::find_rise`]: the step off, the climb down its holds, the climb out), asked of each side's
//!   ground with no other body in the way. It is cut off when it had a rise before the change and has none after it, or
//!   when its rise ended on ground with a way out and now ends on ground with none (walled in), named with the thing
//!   whose place it holds. One with no rise before the change is not cut off by it. One read off the tree stands up
//!   onto the ground nearest the thing it is in (within [`REACH`], at the thing's height on its floor or the open
//!   ground), and is cut off when that ground had a way out before the change and has none after it, or there is no
//!   ground left there to stand up onto.
//! - **What it sits or lies in, filled** (as today's game refuses it, `body.in-use`): a seated or lying body whose
//!   ground to stand up onto keeps its way out is still refused `edit.in-use` when a box the change newly stands
//!   (placed, moved or reshaped: a crate, a wall row) meets the body where it sits: within its radius of its slot's
//!   point, from the slot up to [`SEATED`] above it. A body shut in by the change is named cut off first (#3280).
//! - **Partway across a link** (#3280): a body crossing a doorway, stair, ramp or ladder ([`Who::crossing`]) runs the
//!   crossing to an end. A change that removes the link or newly blocks it (its passage filled, an end covered)
//!   buries the body in it, and so does one that sets the link elsewhere, by more than half its width (#11801: a
//!   doorway moved along its wall, or with its whole building); one that leaves neither end's piece with a way out cuts it off.
//!   A last way that is as it was and counts as shut only because a better one went (above) buries nobody on it.
//! - **A zone with no open ground** (`ground` none): no ground is cut, so only what a body uses is judged.
//!
//! - **Other body classes** (S12): [`guard_for`] cuts the whole world for a class on both sides;
//!   [`guard_kept_classes`] judges each class the town prepared on its own kept map, with what the same rebuild cut
//!   again for it (#6285), as [`guard_on`] does the standard class, with the same verdicts.
//!
//! Not here: moving a Soul aside, today's same-batch repair of blocked approaches to empty places to sit, who may pass
//! a door (F6).

#[cfg(test)]
mod tests;

mod overlap;
pub(crate) use overlap::through;
pub use overlap::{
    Apart, Free, LOW, OVERLAPS, Overlap, SEARCH_TESTS, SPOT_REACH, Search, Stood, TOUCH, To,
    from_under, overlaps, overlaps_meant, overlaps_of_edit, overlaps_only, refused, spot_near,
    stood,
};
#[cfg(test)]
pub(crate) use overlap::{overlaps_read, reads_in_part};

use crate::activity::carry::grips::{F_GRIPS, Holds, RELEASED};
use crate::ground::scene::{Terrain, slot_points, solids_under, within, xform_to};
use crate::ground::{Solid, Versions, blocks, cut_round, under};
use crate::links::locks::Locks;
use crate::links::{Building, Link};
use crate::routes::{ALL, GroundIn, LAST_NOW, Map, Mask, Past, SWIM, Scratch, Spot, WADE};
use crate::slots::{CLIMB_BOUND, Footing, Rise, find_rise, rise_bound};
use crate::walk::town::{Basis, Fresh, Rebuilt, Town};
use replica::edit::{BURIES, CUTS_OFF, IN_USE, Unsafe, Use};
use replica::effects::{Actor, Body, Change, Header, Part, TransferRec};
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Pose, Support, Vec3};
use replica::tree::{Handle, Tree};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

/// How far a body may stand off its piece and still be on it, mm (as a route's start, `crate::walk::town`).
const AT_EDGE: i64 = 20;
/// How far from the thing it sits or lies in a body may stand up onto the ground, mm: half the width of a thing to lie
/// in and a body's radius, with room to spare.
pub const REACH: i64 = 1_200;
/// How high above its slot's point a seated or lying body reaches, mm: a new box that meets this span over the slot
/// fills what it sits or lies in.
pub const SEATED: i64 = 1_000;
/// How high over the ground, and how far under it on a slope, a hand gets to a thing's point, mm ([`Guard::walks_to`]).
const HAND_HIGH: i64 = 2_000;
const HAND_LOW: i64 = 500;
/// Twice the ground, mm², that a piece has at least for its loss to count ([`Guard::parts_off`]): a quarter of a metre
/// square, so not a sliver behind a new box.
const ROOM: i128 = 500_000;
/// How far from a box the change newly stands a thing's origin may lie and still have its free places' stand points
/// judged, mm (#8544): a stand point lies within about a metre of its thing, and a box covers or closes off ground
/// within a body's width of it. Bounds the work: only the things near the change are read.
pub const FREE_NEAR: i64 = 2_500;

/// Ground the change takes the way out from ([`Guard::shut_off`]): a point a body stands at in it, in the open ground's
/// frame, µm, and the things whose new boxes stand in the way out there was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShutOff {
    pub at: Vec3,
    pub by: BTreeSet<Id>,
}

/// How far apart the points of a way are asked for a box in it, mm; and how much further off it than a body's room a box is
/// looked for when none stands there: the way is known where it goes from one piece to the next, not round a bend within
/// one.
const ALONG: i64 = 100;
const ASIDE: [i64; 4] = [0, 500, 1_000, 2_000];

/// A Soul's body as the rule judges it: the Soul, its body's node, its pose, its abilities (N5's bits), and the link
/// it is partway across, if it is crossing one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    pub soul: Id,
    pub body: Id,
    pub pose: Pose,
    pub has: Mask,
    pub crossing: Option<Id>,
    /// Where it would rise from, for a body held in a place as the world's seats hold it (#8000): its place is judged
    /// by that rise. None for a body in no place, or one read off the tree, judged as before.
    pub rise: Option<Arc<Rise>>,
    /// Where it sits or lies, for a body in a place (#9097): its thing's floor and the point there, µm, as
    /// [`crate::setdown::body_on`] reads it with the thing's entry, however far its thing's origin is. None for a body in
    /// no place, one whose place is not known (its thing away on its own course, a place nothing gives a point for),
    /// or one read off the tree; one held by a seat is then judged where [`Self::rise`] has it.
    pub held_at: Option<(Id, Vec3)>,
}

/// The ground on one side of the change: the route map, each ability mask's parts, each mask's part with the most
/// open ground, and each link's blocking and the pieces its ends lie on.
struct Side {
    map: Map,
    tops: Tops,
    parts: Vec<Vec<u32>>,
    main: Vec<Option<u32>>,
    links: BTreeMap<Id, (Option<&'static str>, Vec<u32>)>,
}

/// Both sides of the change, and where each thing stands before it: its floor or the open ground, and its origin
/// there (µm).
struct Sides {
    before: Side,
    after: Side,
    places: BTreeMap<Id, (Id, Vec3)>,
    /// Each slot (its thing and number) a box the change newly stands meets where a body sits or lies in it.
    filled: BTreeSet<(Id, u64)>,
    /// #8844: what the slots a thing lists no point for are judged by ([`Unlisted`]).
    unlisted: Unlisted,
    /// Where the rise of each held body judged ends after the change: found once, when the change is checked, and read
    /// again on its commit tick.
    rises: Rises,
    /// What [`Guard::parts_off`] and [`Guard::walks_to`] found for a part of the ground: many bodies share one, and the
    /// commit tick asks again for those that the check asked for.
    lost: Found<(Mask, Vec<u32>, Vec<u32>)>,
    walks: Found<Way>,
    /// The ground after the change as a body walks it, by its abilities and the locked doors it may undo.
    past: Found<Able, Arc<Past>>,
    /// The things whose origin lies within [`FREE_NEAR`] of a box the change newly stands (#8544): the ones whose free
    /// places' stand points are judged ([`Guard::stand_blocked`]).
    near: BTreeSet<Id>,
}

/// The height a body on the open ground stands at, none on flat ground (`crate::walk::town::Basis::tops`).
type Tops = Option<Arc<Terrain>>;

/// Where each held body's rise ends on one ground, found on first need (#8000): by its seat, the point it is held at and
/// its abilities, with the rise it was found for (a body held there by another rise is asked again).
#[derive(Default)]
pub(crate) struct Rises(Mutex<Kept>);

type Kept = BTreeMap<(Id, u64, [i64; 2], Mask), (Arc<Rise>, Option<End>)>;

/// Answers that follow from the two grounds and the question alone, each found once.
struct Found<K, V = bool>(Mutex<BTreeMap<K, V>>);

/// The locked doors, each with whether a body may undo it.
type Doors = Vec<(Id, bool)>;

/// What a body gets by: its abilities, and the doors locked just then.
type Able = (Mask, Doors);

/// A way that is asked for: whose, from which parts, to where, and how near to it.
type Way = (Able, Vec<u32>, [i64; 3], i64);

impl<K, V> Default for Found<K, V> {
    fn default() -> Self {
        Found(Mutex::new(BTreeMap::new()))
    }
}

impl<K: Ord, V: Clone> Found<K, V> {
    fn get(&self, ask: K, find: impl FnOnce(&K) -> V) -> V {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(said) = all.get(&ask) {
            return said.clone();
        }
        let said = find(&ask);
        all.insert(ask, said.clone());
        said
    }

    fn has(&self, ask: &K) -> bool {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.contains_key(ask)
    }
}

/// What `w` gets by, as `locks` stand.
fn able(w: &Who, locks: &Locks) -> Able {
    let doors = locks.0.iter();
    let doors = doors.map(|(d, l)| (*d, l.keys.contains(&w.body)));
    (w.has & ALL, doors.collect())
}

impl Sides {
    /// The ground after the change as `w` gets about on it past the doors that `locks` shut to it.
    fn past(&self, w: &Who, locks: &Arc<Locks>) -> Arc<Past> {
        let find = |by: &Able| Arc::new(self.after.map.past(by.0, (w.body, locks)));
        self.past.get(able(w, locks), find)
    }
}

/// Where a rise ends: whether the body has a way out from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct End {
    pub(crate) to: Vec3,
    out: bool,
}

/// The most rises one ground keeps: a seat on something that moves asks from a new point each time.
const RISES_KEPT: usize = 4_096;

impl Rises {
    /// Where the rise `r` of a body with abilities `has` ends: `find`'s answer, which must follow from this ground, the
    /// rise and the abilities alone. `find` runs with nothing locked.
    fn end(&self, r: &Arc<Rise>, has: Mask, find: impl FnOnce() -> Option<End>) -> Option<End> {
        let at = r.here.point;
        let key = (r.here.thing, r.here.place.slot, [at.x, at.z], has & ALL);
        let kept = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = kept().get(&key).filter(|(k, _)| k == r).map(|&(_, e)| e);
        if let Some(end) = known {
            return end;
        }
        let end = find();
        let mut all = kept();
        if all.len() >= RISES_KEPT {
            all.clear();
        }
        all.insert(key, (Arc::clone(r), end));
        end
    }
}

/// One side's ground as a held body's rise asks it ([`Footing`]), read off its route map near the place: the same ground
/// the world's surfaces hold (`Map::spot_exact`), at the same heights.
struct OnSide<'a> {
    side: &'a Side,
    ground: GroundIn,
    node: Id,
    tops: Option<&'a Terrain>,
    build: Build,
    has: Mask,
}

impl Footing for OnSide<'_> {
    fn stand(&self, p: Vec3) -> Option<Vec3> {
        let (_, y) = self.ground.at([p.x, p.z])?;
        let y = self.tops.and_then(|t| t.height_at(p.x, p.z)).unwrap_or(y);
        Some(Vec3::new(p.x, y + self.build.hover_mm * 1000, p.z))
    }

    fn holds(&self, p: Vec3) -> bool {
        self.ground.at([p.x, p.z]).is_some()
    }

    fn wet(&self, p: Vec3) -> bool {
        let map = &self.side.map;
        self.ground.water
            && map
                .spot_for(self.node, p, WADE | SWIM)
                .is_some_and(|s| map.piece(s.piece).ground != crate::gaits::Ground::Dry)
    }

    /// Ground with no way out, as the rule judges a standing body's.
    fn sealed(&self, p: Vec3) -> bool {
        let at = self.ground.at([p.x, p.z]);
        at.is_some_and(|(q, _)| !self.side.out_piece(q, self.has))
    }
}

impl Sides {
    /// Whether ground of the parts `was` before the change is still ground after it and in none of the parts `now`, for
    /// abilities `m`.
    fn lose(&self, m: usize, was: &[u32], now: &[u32]) -> bool {
        // Only pieces where they could walk are looked at: who had no way out had few.
        let before = &self.before.parts[m];
        let there = |q: &u32| was.contains(&before[*q as usize]);
        let patch = |map: &Map, q: u32| (map.patch_of(q).node, map.patch_of(q).square);
        let patches: BTreeSet<_> = (0..before.len() as u32)
            .filter(there)
            .map(|q| patch(&self.before.map, q))
            .collect();
        let map = &self.after.map;
        (0..map.counts().0 as u32).any(|q| {
            let at = patch(map, q);
            !now.contains(&self.after.parts[m][q as usize])
                && patches.contains(&at)
                && area2(map, q) >= ROOM
                && map.standing(q).into_iter().any(|p| {
                    let p = Vec3::new(p[0] * 1000, p[1] * 1000, p[2] * 1000);
                    let spot = self.before.map.spot_near(at.0, p, AT_EDGE);
                    spot.is_some_and(|b| there(&b.piece))
                })
        })
    }
}

impl Sides {
    /// Whether the change leaves `link` open but elsewhere, so that who is partway across it stands in what is there now:
    /// one of its ends more than half its width from where it was, on the same floor.
    fn goes_from_under(&self, link: Id) -> bool {
        let of = |side: &Side| side.map.link_ends(link);
        let (Some((wide, was)), Some((_, now))) = (of(&self.before), of(&self.after)) else {
            return false;
        };
        was.into_iter().zip(now).any(|ends| match ends {
            (Some((floor, a)), Some((on, b))) if floor == on => {
                let d = [a[0] - b[0], a[1] - b[1]];
                wide > 0 && 4 * (d[0] * d[0] + d[1] * d[1]) > wide * wide
            }
            _ => false,
        })
    }
}

impl Side {
    /// The parts of this side's ground that `w` is on, or would rise onto; those at the ends of the link it is on. `places`
    /// is where things stand, `rises` this side's.
    fn parts_of(&self, places: &BTreeMap<Id, (Id, Vec3)>, rises: &Rises, w: &Who) -> Vec<u32> {
        let parts = &self.parts[usize::from(w.has & ALL)];
        let on = self.pieces_of(places, rises, w);
        on.iter().map(|q| parts[*q as usize]).collect()
    }

    /// The pieces of [`Side::parts_of`].
    fn pieces_of(&self, places: &BTreeMap<Id, (Id, Vec3)>, rises: &Rises, w: &Who) -> Vec<u32> {
        let (map, frame) = (&self.map, w.pose.frame);
        if let Some(link) = w.crossing {
            let ends = self.links.get(&link);
            return ends.map_or(Vec::new(), |(_, ends)| ends.clone());
        }
        let spot = match (frame.slot, &w.rise) {
            (Some(_), Some(r)) => {
                let end = rises.end(r, w.has, || self.rise_end(r, w.has));
                end.and_then(|e| map.spot_near(r.here.floor, e.to, AT_EDGE))
            }
            (Some(_), None) => {
                let on = places.get(&frame.node);
                on.and_then(|&(patch, p)| map.spot_near(patch, p, REACH))
            }
            (None, _) => map.spot_near(frame.node, w.pose.position, AT_EDGE),
        };
        spot.iter().map(|s| s.piece).collect()
    }

    /// Where the rise `r` of a body with abilities `has` ends on this side, by the world's own rule ([`find_rise`]) with no
    /// other body in its way: bodies move on, the ground does not. None: it has no way out of its place.
    fn rise_end(&self, r: &Rise, has: Mask) -> Option<End> {
        let (node, here) = (r.here.floor, r.here.point);
        let stand = r.from.stand().ok()?;
        // All a rise asks lies within its bound of the stand point or a climb out of the place, on the lines between.
        let far = CLIMB_BOUND + 2 * rise_bound(r.build);
        let around = [
            here.x.min(stand.x) - far,
            here.z.min(stand.z) - far,
            here.x.max(stand.x) + far,
            here.z.max(stand.z) + far,
        ];
        let on = OnSide {
            side: self,
            ground: self.map.ground_in(node, around),
            node,
            tops: self.tops.as_deref().filter(|_| !self.map.is_floor(node)),
            build: r.build,
            has,
        };
        let to = find_rise(&on, r, &|_| false, None, None).ok()??.to();
        Some(End {
            to,
            out: !on.sealed(to),
        })
    }
}

/// Twice a piece's area, mm².
fn area2(map: &Map, q: u32) -> i128 {
    let pc = map.piece(q);
    pc.triangles
        .iter()
        .map(|t| {
            let v = |k: usize| pc.vertices[t[k] as usize].map(i128::from);
            let (a, b, c) = (v(0), v(1), v(2));
            ((b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0])).abs()
        })
        .sum()
}

impl Side {
    fn of(map: Map, tops: Tops) -> Side {
        let n = map.counts().0;
        // Each piece of the open ground with its area.
        let open: Vec<(usize, i128)> = (0..n)
            .filter(|&q| map.patch_of(q as u32).square.is_some())
            .map(|q| (q, area2(&map, q as u32)))
            .filter(|&(_, a)| a > 0)
            .collect();
        let (mut parts, mut main) = (Vec::new(), Vec::new());
        let mut sum = vec![0i128; n];
        for has in 0..=ALL {
            let p = map.parts(has);
            sum.fill(0);
            for &(q, a) in &open {
                sum[p[q] as usize] += a;
            }
            main.push(
                (0..n as u32)
                    .filter(|&r| sum[r as usize] > 0)
                    .max_by_key(|&r| (sum[r as usize], Reverse(r))),
            );
            parts.push(p);
        }
        let links = map
            .links()
            .iter()
            .zip(map.link_pieces())
            .map(|(l, pieces)| (l.id, (l.blocked, pieces)))
            .collect();
        Side {
            map,
            tops,
            parts,
            main,
            links,
        }
    }

    /// Whether a body on `spot` with abilities `has` is in the part with the most open ground.
    fn out(&self, spot: Spot, has: Mask) -> bool {
        self.out_piece(spot.piece, has)
    }

    fn out_piece(&self, piece: u32, has: Mask) -> bool {
        let m = usize::from(has & ALL);
        self.main[m] == Some(self.parts[m][piece as usize])
    }
}

/// Where each node under a floor or the open ground stands: the nearest such ancestor and the node's origin in its
/// frame (µm).
fn places(tree: &Tree, root: Id, ground: Id, map: &Map) -> BTreeMap<Id, (Id, Vec3)> {
    let mut out = BTreeMap::new();
    let mut stack: Vec<(Handle, Option<(Id, Handle)>)> =
        tree.handle(root).into_iter().map(|h| (h, None)).collect();
    while let Some((h, on)) = stack.pop() {
        let Some(n) = tree.node(h) else { continue };
        let id = n.id();
        let on = if id == ground || map.is_floor(id) {
            Some((id, h))
        } else {
            if let Some((p, ph)) = on
                && let Ok(at) = xform_to(tree, h, ph).and_then(|x| x.point(Vec3::ZERO))
            {
                out.insert(id, (p, at));
            }
            on
        };
        stack.extend(tree.children(h).unwrap_or(&[]).iter().map(|&c| (c, on)));
    }
    out
}

/// What [`guard`] keeps of a change for its verdict, read from both sides of it.
pub struct Guard {
    /// None in a zone with no open ground.
    sides: Option<Sides>,
    /// Nodes the change removes, each removed node's subtree whole.
    removed: BTreeSet<Id>,
    /// Nodes it removes, moves (subtrees whole) or sets.
    touched: BTreeSet<Id>,
    /// Of those, the ones in a slot, by the node whose slot holds them.
    held: BTreeMap<Id, Vec<Id>>,
    /// The Souls the change is made by: what each holds is its own to move.
    by: BTreeSet<Id>,
    /// What the change only tells of, and all it holds: it lies there already ([`Guard::along`]).
    along: BTreeSet<Id>,
}

/// Each node of the subtree at `id` in `tree`, added to `out`.
fn subtree(tree: &Tree, id: Id, out: &mut BTreeSet<Id>) {
    let mut stack: Vec<_> = tree.handle(id).into_iter().collect();
    while let Some(h) = stack.pop() {
        if let Some(n) = tree.node(h) {
            out.insert(n.id());
        }
        stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
    }
}

/// Off the clock thread: the guard for the would-be change `part` on `before` (the frozen copy's tree; `header` is the
/// zone's, `ground` its open ground, none in a zone without one), with the route maps of the whole world cut on both
/// sides of it. For a zone with a town, [`guard_on`] cuts only what the change can affect, with the same verdicts.
/// Refused with why when the part does not apply to the copy.
pub fn guard(
    before: &Tree,
    header: &Header,
    ground: Option<Id>,
    part: &Part,
) -> Result<Guard, String> {
    guard_for(before, header, ground, part, Size::Standard)
}

/// The identical safety rule, with both geometry sides cut for the admitted class.
pub fn guard_for(
    before: &Tree,
    header: &Header,
    ground: Option<Id>,
    part: &Part,
    size: Size,
) -> Result<Guard, String> {
    // It cuts the ground on both sides of the change: never on the clock thread (G3b, #3449).
    crate::commit::off_clock();
    let mut after = before.frozen();
    after
        .apply(header, part)
        .map_err(|e| format!("{}: {}", e.name, e.detail))?;
    let sides = match ground {
        Some(g) => {
            let side = |tree: &Tree| -> Result<(Map, Tops), String> {
                let (map, tops) = Map::build_with_tops(tree, g, size, &|_| 0)?;
                Ok((map, tops.map(Arc::new)))
            };
            let (b, a) = (side(before)?, side(&after)?);
            Some(Sides::of((before, &after), part, header.zone, g, b, a))
        }
        None => None,
    };
    Ok(Guard::of(before, part, sides))
}

/// What [`guard_on`] reads of the town besides the copy's tree (G2b, #3488), as the town stood at the copy's version:
/// its open ground, route map, basis and versions, and each link as its building was read.
pub struct Known<'a> {
    pub ground: Id,
    pub map: &'a Map,
    pub basis: Basis,
    pub versions: &'a Versions,
    links: BTreeMap<Id, &'a Link>,
    /// Each body class the town prepared (S13b): its route map and links, kept as the standard class's are (#6285).
    classes: BTreeMap<Size, (&'a Map, BTreeMap<Id, &'a Link>)>,
}

/// Each link of `buildings`, the first building that holds it (as the town finds it).
fn links_of(buildings: &[Building]) -> BTreeMap<Id, &Link> {
    let mut links = BTreeMap::new();
    for l in buildings.iter().flat_map(|b| &b.links) {
        links.entry(l.id).or_insert(l);
    }
    links
}

impl<'a> Known<'a> {
    /// What `town` gives the guard; its tree is the copy's.
    pub fn of(town: &'a Town) -> Known<'a> {
        Known {
            ground: town.ground,
            map: &town.map,
            basis: town.basis(),
            versions: &town.versions,
            links: links_of(&town.buildings),
            classes: town
                .class_maps()
                .map(|(size, map, buildings)| (size, (map, links_of(buildings))))
                .collect(),
        }
    }

    /// Whether the town keeps a basis for body class `size`, so [`guard_kept_classes`] judges it on its kept map, never
    /// a whole build (#6285). The standard class always.
    pub fn keeps(&self, size: Size) -> bool {
        size == Size::Standard || self.classes.contains_key(&size)
    }
}

/// Off the clock thread: [`guard`] for a zone with a town (G2b, #3488), cutting only what the change can affect. G3b's
/// rebuild cuts again the open ground's squares the part touches and reads again the buildings whose floors it
/// touches (`Town::rebuild_on`). The map before the change is the town's own; the map after it is that map with those
/// squares and buildings put on. Every body whose way out crosses them is found by joining each map's parts again,
/// which cuts no ground. The whole world is built after the change only when the rebuild builds it whole
/// (`Rebuilt::whole`, `Rebuilt::why`).
pub fn guard_on(
    before: &Tree,
    header: &Header,
    part: &Part,
    known: &Known,
) -> Result<Guard, String> {
    guard_kept(before, header, part, known).map(|(g, _)| g)
}

/// [`guard_on`], keeping the ground its rebuild built (#3743): the map preparation installs it instead of building
/// the same ground again, when it is for the same part on the same basis.
pub fn guard_kept(
    before: &Tree,
    header: &Header,
    part: &Part,
    known: &Known,
) -> Result<(Guard, Rebuilt), String> {
    guard_kept_classes(before, header, part, known, []).map(|(g, _, r)| (g, r))
}

thread_local! {
    /// How many times this thread has cut the ground for an edit ([`cut`]).
    static CUTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many times this thread has cut the ground for edits since it started: a measure, read by no rule (#8714).
pub fn cuts() -> u64 {
    CUTS.get()
}

/// `Town::rebuild_on`, counted, so an edit that cuts the same ground twice shows ([`cuts`], #8714): the edit checker's
/// guards', the walkers' maps' and its own town's cuts go through here. Not counted: a town or a guard's ground built
/// whole, and the preview `worldd`'s `edit_places` cuts for itself when an edit has no walkers' maps.
pub fn cut(
    base: &mut Tree,
    header: &Header,
    ground: Id,
    versions: &Versions,
    basis: &Basis,
    part: &Part,
) -> Result<Rebuilt, String> {
    CUTS.set(CUTS.get() + 1);
    Town::rebuild_on(base, header, ground, versions, basis, part)
}

/// [`guard_kept`] with the guard for each body class in `sizes` too (#6285): a class the town prepared is judged on
/// its own map before the change and that map with what the same rebuild cut again for it put on (S13b), as the
/// standard class is, so an edit cuts no class's whole ground; a class the town has not prepared is built whole on
/// both sides ([`guard_for`]). The same verdicts as [`guard_for`]. The rebuild builds the classes side by side (#7076,
/// `Town::rebuild_on`); the guards are made on this thread, the classes in order.
pub fn guard_kept_classes(
    before: &Tree,
    header: &Header,
    part: &Part,
    known: &Known,
    sizes: impl IntoIterator<Item = Size>,
) -> Result<(Guard, BTreeMap<Size, Guard>, Rebuilt), String> {
    crate::commit::off_clock();
    let g = known.ground;
    let mut after = before.frozen();
    let r = cut(&mut after, header, g, known.versions, &known.basis, part)?;
    let side = |map: &Map, links: &BTreeMap<Id, &Link>, fresh: &Fresh| -> Result<Guard, String> {
        let a = map_after(g, &r.versions, map, links, fresh)?;
        let b = (map.clone(), known.basis.tops());
        let sides = Sides::of((before, &after), part, header.zone, g, b, (a, r.tops()));
        Ok(Guard::of(before, part, Some(sides)))
    };
    let standard = side(known.map, &known.links, &r.fresh)?;
    let sizes: BTreeSet<Size> = sizes.into_iter().filter(|&s| s != Size::Standard).collect();
    let mut classes = BTreeMap::new();
    for size in sizes {
        let guard = match (known.classes.get(&size), r.class(size)) {
            (Some((map, links)), Some(fresh)) => side(map, links, fresh)?,
            _ => guard_for(before, header, Some(g), part, size)?,
        };
        classes.insert(size, guard);
    }
    Ok((standard, classes, r))
}

/// One class's route map after a change, from its map `before` it and what the rebuild built for it: the whole
/// ground, or its squares cut again and its buildings read again put on, as the install puts them (G2b).
fn map_after(
    g: Id,
    versions: &Versions,
    before: &Map,
    links: &BTreeMap<Id, &Link>,
    fresh: &Fresh,
) -> Result<Map, String> {
    let v = |n: Id| versions.of(n);
    let link_of = |id: Id| links.get(&id).map(|l| (*l).clone());
    let (mut map, bs) = match fresh {
        Fresh::Whole(a) => (a.0.clone(), &[][..]),
        Fresh::Squares(squares, _, bs) => {
            let mut m = before.clone();
            let cut = squares.iter().map(|s| (s.at, s.map.clone())).collect();
            m.replace_squares(g, v(g), cut, &link_of)?;
            (m, &bs[..])
        }
        Fresh::Buildings(bs) => (before.clone(), &bs[..]),
    };
    map.replace_all(bs.iter().map(|(b, _)| b), &v);
    Ok(map)
}

impl Sides {
    /// Both sides from the route maps before (`b`) and after (`a`) the change `part` (`after` is `before` with it).
    fn of(
        (before, after): (&Tree, &Tree),
        part: &Part,
        zone: Id,
        ground: Id,
        (b, b_tops): (Map, Tops),
        (mut a, a_tops): (Map, Tops),
    ) -> Sides {
        a.shut_newly_kept(&b);
        let b = Side::of(b, b_tops);
        let places = places(before, zone, ground, &b.map);
        let (filled, near, unlisted) = filled_near(before, after, part, ground, &places, true);
        Sides {
            filled,
            unlisted,
            near,
            places,
            before: b,
            after: Side::of(a, a_tops),
            rises: Rises::default(),
            lost: Found::default(),
            walks: Found::default(),
            past: Found::default(),
        }
    }
}

/// #8844: what judges a body by where the world's seats hold it ([`Who::rise`]: its seat's point as the thing's entry
/// gives it, the same entry [`crate::setdown::body_on`] reads), however far its thing's origin is from the change, and
/// a slot its thing lists no point for (a stage's place, a bench's in a world seeded from facts): the boxes the change
/// newly stands, in the open ground's frame, the things within [`REACH`] of them, each with the slots it lists a point
/// for, and each floor's frame. One held by no seat in a slot listed with no point, on a thing near a box, is not known,
/// and the change is refused.
#[derive(Default)]
struct Unlisted {
    new: Vec<Solid>,
    /// The thing of each of `new`, in its order (#11342).
    of: Vec<Id>,
    listed: BTreeMap<Id, BTreeSet<u64>>,
    frames: BTreeMap<Id, Option<crate::ground::scene::Xform>>,
}

impl Unlisted {
    /// The things whose new boxes stand in the way `way`, points in the open ground's frame, mm: so near it that a body on
    /// it has no room, and neither stepped over nor passed under; else those nearest to it ([`ASIDE`]). On the open ground,
    /// whose plan lies at 0 ([`on_plan`]), a box is measured from the ground `tops` under it, as the cut does.
    fn in_way(&self, way: &[[i64; 3]], tops: Option<&Terrain>) -> BTreeSet<Id> {
        let land = |p: [i64; 3]| {
            let h = tops.and_then(|t| t.height_at(p[0] * 1000, p[2] * 1000));
            [p[0], h.unwrap_or(0) / 1000, p[2]]
        };
        // Each point, and whether it is on the plan.
        let mut points = Vec::new();
        for s in way.windows(2) {
            let plan = s.iter().all(on_plan);
            // From the ground up to a floor, or down from one: from the ground as high as it lies there.
            let raise = |p: [i64; 3]| if !plan && on_plan(&p) { land(p) } else { p };
            let [a, b] = [raise(s[0]), raise(s[1])];
            let d = [0, 1, 2].map(|k| b[k] - a[k]);
            let n = ((d[0] * d[0] + d[2] * d[2]).isqrt() / ALONG).max(1);
            points.extend((0..=n).map(|i| ([0, 1, 2].map(|k| a[k] + d[k] * i / n), plan)));
        }
        let stops = |b: &Solid, (p, plan): &([i64; 3], bool), aside: i64| {
            let radius = Size::Standard.radius_mm() + aside;
            let foot = if *plan { under(b, tops) } else { p[1] * 1000 };
            blocks(b.y0, b.y1, true, foot) && cut_round(&b.ring, [p[0] * 1000, p[2] * 1000], radius)
        };
        for aside in ASIDE {
            let near = |b: &Solid| points.iter().any(|p| stops(b, p, aside));
            let by = self.new.iter().zip(&self.of).filter(|(b, _)| near(b));
            let by: BTreeSet<Id> = by.map(|(_, id)| *id).collect();
            if !by.is_empty() {
                return by;
            }
        }
        BTreeSet::new()
    }
}

/// Whether a point of a way is on the open ground, whose map lies at 0, its plan (`crate::ground`, "Height"): a floor's has
/// the floor's own height.
fn on_plan(p: &[i64; 3]) -> bool {
    p[1] == 0
}

/// Whether a box of `new` meets a body sitting or lying at `p` (the open ground's frame, µm): within its radius of the
/// point, from it up to [`SEATED`] above it.
fn meets(new: &[Solid], p: Vec3) -> bool {
    let r = Size::Standard.radius_mm() * 1000;
    new.iter()
        .any(|s| s.y1 > p.y && s.y0 < p.y + SEATED * 1000 && within(&s.ring, [p.x, p.z], r))
}

/// What makes two boxes the same box: their corners and height span.
fn key(s: &Solid) -> ([[i64; 2]; 4], i64, i64) {
    (s.ring, s.y0, s.y1)
}

/// The slots a change fills ([`filled_near`]), each by its thing and number.
#[cfg(test)]
type Filled = BTreeSet<(Id, u64)>;

/// The seats `part` fills on `before` read in part and read whole ([`filled_read`]), and whether it reads in part
/// (#8464), with the places its guard finds.
#[cfg(test)]
pub(crate) fn filled_both(
    before: &Tree,
    header: &Header,
    ground: Id,
    part: &Part,
) -> Result<(Filled, Filled, bool), String> {
    let places = guard(before, header, Some(ground), part)?
        .sides
        .ok_or("no ground")?
        .places;
    let mut after = before.frozen();
    after.apply(header, part).map_err(|e| e.name.to_string())?;
    let read = |skip| filled_read(before, &after, part, ground, &places, skip);
    let fast = overlap::untouched(before, &after, ground, part).is_some();
    Ok((read(true), read(false), fast))
}

/// The slots a change fills ([`filled_near`]), comparing under a ground changed only in its tiles only what the change
/// names (`skip`, #8464) or every box the ground holds.
#[cfg(test)]
pub(crate) fn filled_read(
    before: &Tree,
    after: &Tree,
    part: &Part,
    ground: Id,
    places: &BTreeMap<Id, (Id, Vec3)>,
    skip: bool,
) -> BTreeSet<(Id, u64)> {
    filled_near(before, after, part, ground, places, skip).0
}

/// The slots a box the change `part` newly stands meets where a body sits or lies (see the module's notes), each
/// read in the open ground's frame: the boxes of what it places, moves or reshapes in `after` that `before` did not
/// have, and the slots of the things in `places` near them. A node that cannot be read is passed over. With them, the
/// things whose origin lies within [`FREE_NEAR`] of those boxes (#8544), whose free places' stand points are judged.
fn filled_near(
    before: &Tree,
    after: &Tree,
    part: &Part,
    ground: Id,
    places: &BTreeMap<Id, (Id, Vec3)>,
    skip: bool,
) -> (BTreeSet<(Id, u64)>, BTreeSet<Id>, Unlisted) {
    let (mut out, mut near) = (BTreeSet::new(), BTreeSet::new());
    let (Some(gb), Some(ga)) = (before.handle(ground), after.handle(ground)) else {
        return (out, near, Unlisted::default());
    };
    let (mut new, mut of): (Vec<Solid>, Vec<Id>) = Default::default();
    // Under a ground the change names only for its tiles, or as the end of a doorway it takes away or makes (#10130),
    // only what it names can have a box it did not (#8464, as `overlaps` reads it, #8463): each of those is compared
    // with itself before, not with every box the ground holds, which on Eden took about 110 ms a land edit and 300 ms
    // an edit of a few things with doorways. A box it places exactly on an identical box another thing already
    // has counts as new here, where compared with the ground's every box it does not: the guard can only refuse
    // more, never let through what that would refuse.
    let mut ids = crate::ground::changed(before, part);
    if skip
        && ids.contains(&ground)
        && let Some(n) = overlap::untouched(before, after, ground, part)
    {
        let mut named = n.named;
        named.extend(ids);
        named.remove(&ground);
        ids = named.into_iter().collect();
    }
    for id in ids {
        let Some(now) = after
            .handle(id)
            .and_then(|h| solids_under(after, h, ga).ok())
        else {
            continue;
        };
        // Looked up, not scanned (#8150): a node the change names may hold the whole world's boxes (the open ground,
        // a doorway's end), and comparing each with each took Eden about 0.6 s.
        let was: BTreeSet<_> = before
            .handle(id)
            .and_then(|h| solids_under(before, h, gb).ok())
            .unwrap_or_default()
            .iter()
            .map(key)
            .collect();
        new.extend(now.into_iter().filter(|s| !was.contains(&key(s))));
        of.resize(new.len(), id);
    }
    if new.is_empty() {
        return (out, near, Unlisted::default());
    }
    // Only things within reach of a new box are read for their slots.
    let mut listed = BTreeMap::new();
    let far = REACH * 1000;
    let free = FREE_NEAR * 1000;
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for p in new.iter().flat_map(|s| s.ring) {
        bb = [
            bb[0].min(p[0]),
            bb[1].min(p[1]),
            bb[2].max(p[0]),
            bb[3].max(p[1]),
        ];
    }
    // Each new box's extent, x and z, for the things near it (#8544).
    let boxes: Vec<[i64; 4]> = new
        .iter()
        .map(|s| {
            s.ring
                .iter()
                .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |e, p| {
                    [
                        e[0].min(p[0]),
                        e[1].min(p[1]),
                        e[2].max(p[0]),
                        e[3].max(p[1]),
                    ]
                })
        })
        .collect();
    let mut frames = BTreeMap::new();
    for (&thing, &(patch, origin)) in places {
        let x = frames.entry(patch).or_insert_with(|| {
            before
                .handle(patch)
                .and_then(|h| xform_to(before, h, gb).ok())
        });
        let Some(o) = x.as_ref().and_then(|x| x.point(origin).ok()) else {
            continue;
        };
        let off = |d: i64| o.x < bb[0] - d || o.x > bb[2] + d || o.z < bb[1] - d || o.z > bb[3] + d;
        // Near one of the new boxes itself, not only their joint extent: an edit's boxes far apart judge only what is
        // near each.
        if !off(free) && boxes.iter().any(|b| within_box(b, o, free)) {
            near.insert(thing);
        }
        if off(far) {
            continue;
        }
        let Some(slots) = before
            .handle(thing)
            .and_then(|h| slot_points(before, h, gb).ok())
        else {
            continue;
        };
        let these: &mut BTreeSet<u64> = listed.entry(thing).or_default();
        for (slot, p) in slots {
            these.insert(slot);
            // Only the boxes about it: a start may stand hundreds up at once.
            let mut about = new.iter().zip(&boxes);
            if about.any(|(s, b)| within_box(b, p, far) && meets(std::slice::from_ref(s), p)) {
                out.insert((thing, slot));
            }
        }
    }
    // `frames` holds every floor a thing stands on: each place's patch was read above, near the boxes or not.
    let unlisted = Unlisted {
        new,
        of,
        listed,
        frames,
    };
    (out, near, unlisted)
}

/// Whether `o` lies within `d` of the extent `e` (x and z: least x, least z, most x, most z).
fn within_box(e: &[i64; 4], o: Vec3, d: i64) -> bool {
    o.x >= e[0] - d && o.x <= e[2] + d && o.z >= e[1] - d && o.z <= e[3] + d
}

impl Guard {
    /// What the change `part` on `before` removes, moves, sets and holds, and who makes it; `sides` its ground.
    fn of(before: &Tree, part: &Part, sides: Option<Sides>) -> Guard {
        let (mut removed, mut touched, mut by) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let mut held: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        let mut creator_changed = BTreeSet::new();
        for e in &part.effects {
            if let Actor::Soul(s) = e.envelope.actor {
                by.insert(s);
            }
            let changes = match &e.body {
                Body::Changes(c) => c,
                // A crossing to a new parent (a thing set down, picked up or carried through a door) moves its
                // subtree.
                Body::Transfer(TransferRec::Leave { node, .. }) => {
                    subtree(before, *node, &mut touched);
                    continue;
                }
                _ => continue,
            };
            for c in changes {
                match &c.change {
                    Change::Remove { node } => {
                        subtree(before, *node, &mut removed);
                        if matches!(e.envelope.actor, Actor::Creator(_)) {
                            subtree(before, *node, &mut creator_changed);
                        }
                    }
                    Change::Reparent { node, pose, .. } => {
                        subtree(before, *node, &mut touched);
                        if matches!(e.envelope.actor, Actor::Creator(_))
                            && let Some(n) = before.handle(*node).and_then(|h| before.node(h))
                            && (n.parent() != Some(pose.frame.node)
                                || n.slot() != pose.frame.slot
                                || n.place().map(|p| (p.position, p.orientation, p.support))
                                    != Some((pose.position, pose.orientation, pose.support)))
                        {
                            subtree(before, *node, &mut creator_changed);
                        }
                    }
                    // How a thing looks or is named is not what a body uses: a naming pass or a tint on a seat in use
                    // is safe (#6905, #7607). An activity's node is no thing: its field 4 is its members.
                    // #8380: a rows write is a set of its field, row by row, and is judged as one.
                    Change::Set { node, field, .. } | Change::Rows { node, field, .. }
                        if before
                            .handle(*node)
                            .and_then(|h| before.node(h))
                            .is_some_and(|n| {
                                replica::fields::sets_appearance(n.fields(), *field)
                            }) => {}
                    // What an act leaves standing of a thing (#11564) takes nobody's place in it: whether a box now meets
                    // who sits there, or shuts them in, is asked of the ground.
                    Change::Set {
                        field: crate::ground::scene::F_SOLIDS | crate::ground::scene::F_SURFACES,
                        ..
                    } if !matches!(e.envelope.actor, Actor::Creator(_)) => {}
                    Change::Set {
                        node, field, to, ..
                    } => {
                        touched.insert(*node);
                        if matches!(e.envelope.actor, Actor::Creator(_))
                            && matches!(*field, 12 | replica::kinds::solid::F_HELD_BOX)
                            && let Some(n) = before.handle(*node).and_then(|h| before.node(h))
                            && n.fields().get(field) != Some(to)
                        {
                            creator_changed.insert(*node);
                        }
                    }
                    // Only rows that differ are written, so a rows write always changes its field.
                    Change::Rows { node, field, .. } => {
                        touched.insert(*node);
                        if matches!(e.envelope.actor, Actor::Creator(_))
                            && matches!(*field, 12 | replica::kinds::solid::F_HELD_BOX)
                        {
                            creator_changed.insert(*node);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Read physical holders before this batch can clear the crew or move its load elsewhere.
        for node in creator_changed {
            if let Some(n) = before.handle(node).and_then(|h| before.node(h))
                && let (Some(parent), Some(_)) = (n.parent(), n.slot())
                && let Some(holds) = before
                    .handle(parent)
                    .and_then(|h| before.node(h))
                    .and_then(|p| p.fields().get(&F_GRIPS))
                    .and_then(Holds::read)
                && holds.load == node
                && holds.phase != RELEASED
            {
                for hold in holds.holds {
                    held.entry(hold.body).or_default().push(node);
                }
            }
        }
        touched.extend(removed.iter().copied());
        for &t in &touched {
            if let Some(n) = before.handle(t).and_then(|h| before.node(h))
                && let (Some(p), Some(_)) = (n.parent(), n.slot())
            {
                held.entry(p).or_default().push(t);
            }
        }
        Guard {
            sides,
            removed,
            touched,
            held,
            by,
            along: BTreeSet::new(),
        }
    }

    /// The change puts `thing` where it lies already, or takes it from where it lies no more, with whoever is in it on
    /// `before` or since (a load let go, a thing driven there or on its way, #4932): it takes nothing they use and fills
    /// no place of theirs, so only whether they still have a way out when they get up is judged of them.
    pub fn along(&mut self, before: &Tree, thing: Id) {
        subtree(before, thing, &mut self.along);
    }

    /// What the change newly stands, box by box in the open ground's frame, each with its thing, and where every thing
    /// stood before the change: its floor or the open ground, and its origin there, µm (#11342). None in a zone with no
    /// open ground.
    #[allow(clippy::type_complexity)]
    pub fn stands(
        &self,
    ) -> Option<(
        impl Iterator<Item = (Id, &Solid)> + '_,
        &BTreeMap<Id, (Id, Vec3)>,
    )> {
        let s = self.sides.as_ref()?;
        let new = s.unlisted.of.iter().copied().zip(&s.unlisted.new);
        Some((new, &s.places))
    }

    /// The nodes the change moves, removes or sets, each moved or removed one's subtree whole.
    pub fn touched(&self) -> &BTreeSet<Id> {
        &self.touched
    }

    /// The things near the boxes the change newly stands (#8544, [`FREE_NEAR`]), whose free places' stand points the
    /// commit judges with [`Guard::stand_blocked`]. Empty in a zone with no open ground, or for a change that stands no
    /// new box.
    pub fn near(&self) -> impl Iterator<Item = Id> + '_ {
        self.sides.iter().flat_map(|s| s.near.iter().copied())
    }

    /// A free place's stand point (#8544), `at` on `floor`'s frame, judged as a body standing there with abilities
    /// `has` would be: [`BURIES`] when it was on ground before the change and is on none after it (a box now covers
    /// it), [`CUTS_OFF`] when it had a way out to the open ground and has none after. None when the change leaves it
    /// as it was, or it was on no ground before (nothing to keep). Lookups only.
    pub fn stand_blocked(&self, floor: Id, at: Vec3, has: Mask) -> Option<&'static str> {
        let s = self.sides.as_ref()?;
        let b = s.before.map.spot_near(floor, at, AT_EDGE)?;
        let Some(a) = s.after.map.spot_near(floor, at, AT_EDGE) else {
            return Some(BURIES);
        };
        (s.before.out(b, has) && !s.after.out(a, has)).then_some(CUTS_OFF)
    }

    /// Whether a body with abilities `has` standing at `at` on `floor`'s frame has a way out after the change, as a body is
    /// judged. None where the change leaves no ground to stand on, and for every point in a zone with no open ground.
    /// Lookups only.
    pub fn out_after(&self, floor: Id, at: Vec3, has: Mask) -> Option<bool> {
        let s = self.sides.as_ref()?;
        let spot = s.after.map.spot_near(floor, at, AT_EDGE)?;
        Some(s.after.out(spot, has))
    }

    /// Whether a body with abilities `has` at `at` on `floor` stands on ground with a way out after the change, and not only
    /// beside it. Lookups only.
    pub fn stands_free(&self, floor: Id, at: Vec3, has: Mask) -> bool {
        let Some(s) = self.sides.as_ref() else {
            return false;
        };
        let spot = s.after.map.spot_near(floor, at, 0);
        spot.is_some_and(|spot| s.after.out(spot, has))
    }

    /// Whether body `w` had a way out before the change and has none after it, whatever else the change does to it and
    /// whatever it holds: on its feet where it stands, also where no ground is left there, in a place where it would get
    /// up, and on its way into one or out of it. Lookups only.
    pub fn loses_way(&self, w: &Who) -> bool {
        let Some(s) = self.sides.as_ref() else {
            return false;
        };
        let was = s.before.pieces_of(&s.places, &s.before.map.rises, w);
        // Getting up or sitting down it is over no ground for a moment, beside a stool say: it counts where the ground
        // nearest to it is.
        if was.is_empty() && w.pose.frame.slot.is_none() && w.crossing.is_none() {
            let node = w.pose.frame.node;
            let Some(spot) = s.before.map.spot_near(node, w.pose.position, REACH) else {
                return false;
            };
            let at = Vec3::new(spot.at[0] * 1000, w.pose.position.y, spot.at[2] * 1000);
            return s.before.out(spot, w.has) && self.out_after(node, at, w.has) != Some(true);
        }
        if !was.iter().any(|q| s.before.out_piece(*q, w.has)) {
            return false;
        }
        if w.pose.frame.slot.is_none() && w.crossing.is_none() {
            return !self.stands_free(w.pose.frame.node, w.pose.position, w.has);
        }
        let now = s.after.pieces_of(&s.places, &s.rises, w);
        !now.iter().any(|q| s.after.out_piece(*q, w.has))
    }

    /// Finds which ground is joined for body `w` past the doors that `locks` shut to it, off the clock: a look at the whole
    /// map, once for all with its abilities and keys.
    pub fn finds_ways(&self, w: &Who, locks: &Arc<Locks>) {
        if let Some(s) = self.sides.as_ref() {
            s.past(w, locks);
        }
    }

    /// Whether that was found, or there is nothing to find: else a door was locked or undone since, or who has other keys
    /// came.
    pub fn has_ways(&self, w: &Who, locks: &Arc<Locks>) -> bool {
        let found = |s: &Sides| s.past.has(&able(w, locks));
        self.sides.as_ref().is_none_or(found)
    }

    /// Whether body `w`, from where it is or rises to, may walk to within `near` mm (across the ground) of `at` (µm, the
    /// open ground's frame) once the change is made, where a hand gets to it from the ground: through no door that `locks`
    /// shut to it, and wherever else it goes first, as it goes out by such a one and not in again. Lookups
    /// only, once [`Guard::finds_ways`] was asked for it.
    pub fn walks_to(&self, w: &Who, at: Vec3, near: i64, locks: &Arc<Locks>) -> bool {
        let Some(s) = self.sides.as_ref() else {
            return false;
        };
        let (map, by) = (&s.after.map, able(w, locks));
        let past = s.past(w, locks);
        let on = s.after.pieces_of(&s.places, &s.rises, w);
        let comes = past.comes_to(on.iter().map(|q| past.part[*q as usize]));
        let is_near = |q: u32| {
            let node = map.patch_of(q).node;
            let floor = map.is_floor(node);
            let Some(p) = (if floor { map.local(node, at) } else { Some(at) }) else {
                return false;
            };
            let low = map
                .piece(q)
                .vertices
                .first()
                .map_or(0, |v| i64::from(v[1]) * 1000);
            let land = s.after.tops.as_ref().filter(|_| !floor);
            let foot = land.and_then(|t| t.height_at(p.x, p.z)).unwrap_or(low);
            (-HAND_LOW * 1000..=HAND_HIGH * 1000).contains(&(p.y - foot))
                && map.off_piece(q, [p.x / 1000, p.z / 1000]) <= near
        };
        let ask = (
            by,
            comes.iter().copied().collect(),
            [at.x, at.y, at.z],
            near,
        );
        s.walks.get(ask, |_| {
            // A body that would be shut in has few pieces left to it.
            let theirs = (past.part.iter().zip(0..)).filter(|(p, _)| comes.contains(p));
            let to = theirs.filter(|(_, q)| is_near(*q)).map(|(p, _)| *p);
            past.always(&comes, &to.collect())
        })
    }

    /// The refusal of body `w`, that had no way out before the change, when the change takes ground from it that it could
    /// walk to and that still is ground: [`Guard::judge`] passes it. Lookups only.
    pub fn parts_off(&self, w: &Who) -> Option<Unsafe> {
        let s = self.sides.as_ref()?;
        let m = usize::from(w.has & ALL);
        let was = s.before.parts_of(&s.places, &s.before.map.rises, w);
        if was.is_empty() || s.before.main[m].is_some_and(|main| was.contains(&main)) {
            return None;
        }
        let now = s.after.parts_of(&s.places, &s.rises, w);
        let lost = |(_, was, now): &(Mask, Vec<u32>, Vec<u32>)| s.lose(m, was, now);
        let lost = s.lost.get((w.has & ALL, was, now), lost);
        lost.then_some(Unsafe {
            name: CUTS_OFF,
            soul: w.soul,
            node: w.pose.frame.node,
            at: w.pose.position,
            thing: None,
            slot: None,
            place_unknown: false,
        })
    }

    /// The ground of tree `before` that had a way out for a body with abilities `has` and has none after the change, each
    /// part of it once, that has room to stand in ([`ROOM`]), with the things whose new boxes stand in its way out
    /// (#12015): whether or not anybody is there. It searches for that way: never on the clock thread.
    pub fn shut_off(&self, before: &Tree, ground: Id, has: Mask) -> Vec<ShutOff> {
        let Some(s) = self.sides.as_ref() else {
            return Vec::new();
        };
        let (was, now, m) = (&s.before.map, &s.after.map, usize::from(has & ALL));
        // Where a body stood on piece `q` of the map after the change, with its way out then: the spot, and the point on
        // the open ground's plan.
        let stood = |q: u32| {
            let node = now.patch_of(q).node;
            now.standing(q).into_iter().find_map(|p| {
                let at = Vec3::new(p[0] * 1000, p[1] * 1000, p[2] * 1000);
                let spot = was.spot_near(node, at, AT_EDGE)?;
                (s.before.out(spot, has)).then(|| (spot, now.world(q, p)))
            })
        };
        // The largest piece of each part that is shut off, by the part.
        let mut shut: BTreeMap<u32, (i128, Spot, [i64; 3])> = BTreeMap::new();
        for q in 0..now.counts().0 as u32 {
            if s.after.out_piece(q, has) {
                continue;
            }
            let (part, room) = (s.after.parts[m][q as usize], area2(now, q));
            if room < ROOM || shut.get(&part).is_some_and(|l| l.0 >= room) {
                continue;
            }
            if let Some((spot, at)) = stood(q) {
                shut.insert(part, (room, spot, at));
            }
        }
        if shut.is_empty() {
            return Vec::new();
        }
        let away = |a: [i64; 3], b: [i64; 3]| {
            let d = [a[0] - b[0], a[2] - b[2]];
            d[0] * d[0] + d[1] * d[1]
        };
        let open: Vec<([i64; 3], u32)> = (0..now.counts().0 as u32)
            .filter(|q| now.patch_of(*q).square.is_some() && s.after.out_piece(*q, has))
            .filter_map(|q| Some((now.world(q, now.standing(q).into_iter().next()?), q)))
            .collect();
        let mut scratch = Scratch::default();
        let mut one = |(_, from, at): (i128, Spot, [i64; 3])| {
            // The way there was to the nearest open ground that still is out, as far as the first such ground on it.
            let near = open.iter().map(|(p, q)| (away(*p, at), *q)).min();
            let to = near.and_then(|(_, q)| stood(q));
            let mut way = vec![at];
            if let Some((to, end)) = to {
                let found = was.route_in(&mut scratch, before, from, to, has);
                let points = found.map(|r| r.waypoints).unwrap_or_default();
                for p in points.into_iter().chain([end]) {
                    way.push(p);
                    // On a floor over ground that is out one is not out yet.
                    let at = Vec3::new(p[0] * 1000, p[1] * 1000, p[2] * 1000);
                    if on_plan(&p) && self.out_after(ground, at, has) == Some(true) {
                        break;
                    }
                }
            }
            ShutOff {
                at: Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000),
                by: s.unlisted.in_way(&way, s.before.tops.as_deref()),
            }
        };
        shut.into_values().map(&mut one).collect()
    }

    /// The verdict for `bodies` as they stand now: each body the change would leave unsafe, in the order given (see
    /// the module's notes). Empty: the change is safe for them.
    pub fn judge(&self, bodies: &[Who]) -> Vec<Unsafe> {
        bodies.iter().filter_map(|w| self.one(w)).collect()
    }

    fn one(&self, w: &Who) -> Option<Unsafe> {
        let (frame, at) = (w.pose.frame, w.pose.position);
        let fail = |name, thing| {
            Some(Unsafe {
                name,
                soul: w.soul,
                node: frame.node,
                at,
                thing,
                slot: None,
                place_unknown: false,
            })
        };
        // In a place of it; or held by it where it is on its way, on the ground there ([`Guard::along`]).
        let along = match (frame.slot, w.pose.support) {
            (Some(_), _) => self.along.contains(&frame.node),
            (None, Support::Surface { surface, .. }) => {
                surface != frame.node && self.along.contains(&surface)
            }
            (None, _) => false,
        };
        if frame.slot.is_some() && !along && self.touched.contains(&frame.node) {
            return fail(IN_USE, Some((frame.node, Use::In)));
        }
        if let Support::Surface { surface, .. } = w.pose.support
            && surface != frame.node
            && !along
            && self.touched.contains(&surface)
        {
            return fail(IN_USE, Some((surface, Use::On)));
        }
        if !self.by.contains(&w.soul)
            && !along
            && let Some(t) = self.held.get(&w.body).and_then(|t| t.first())
        {
            return fail(IN_USE, Some((*t, Use::Holds)));
        }
        let s = self.sides.as_ref()?;
        if let Some(slot) = frame.slot {
            // Held in a place the world's seats know: shut in when its rise had a way out before the change and has none
            // after it, or ends after it on ground with no way out when it did not before (#8000).
            if let Some(r) = &w.rise {
                let end =
                    |side: &Side, kept: &Rises| kept.end(r, w.has, || side.rise_end(r, w.has));
                if let Some(b) = end(&s.before, &s.before.map.rises)
                    && end(&s.after, &s.rises).is_none_or(|a| b.out && !a.out)
                {
                    return Some(Unsafe {
                        name: CUTS_OFF,
                        soul: w.soul,
                        node: r.here.floor,
                        at: r.here.point,
                        thing: Some((frame.node, Use::In)),
                        slot: Some(slot),
                        place_unknown: false,
                    });
                }
            } else if let Some(&(patch, p)) = s.places.get(&frame.node)
                && let Some(b) = s.before.map.spot_near(patch, p, REACH)
            {
                // Read off the tree: shut in when the ground it stands up onto loses its way out.
                let a = s.after.map.spot_near(patch, p, REACH);
                if s.before.out(b, w.has) && !a.is_some_and(|a| s.after.out(a, w.has)) {
                    return Some(Unsafe {
                        name: CUTS_OFF,
                        soul: w.soul,
                        node: patch,
                        at: p,
                        thing: None,
                        slot: None,
                        place_unknown: false,
                    });
                }
            }
            // The boxes that are new there are those of what it came with.
            if along {
                return None;
            }
            // Else in use when a new box fills what it sits or lies in, where it sits or lies.
            if s.filled.contains(&(frame.node, slot)) {
                return fail(IN_USE, Some((frame.node, Use::In)));
            }
            // #8844: where the world's seats hold it, however far its thing's origin: in use when a new box meets it
            // there, named with that place (its floor and point there, its slot). Held by no seat, in a slot its thing
            // lists no point for, on a thing near a new box: where it is is not known, and it is in use too, saying
            // so; never passed over.
            // #9097: where it is, by the place's entry, for a body held by a seat or by none.
            let u = &s.unlisted;
            let here = w.held_at.or_else(|| {
                let h = &w.rise.as_ref()?.here;
                (h.thing == frame.node).then_some((h.floor, h.point))
            });
            let on = here.and_then(|(floor, point)| {
                let p = u.frames.get(&floor)?.as_ref()?.point(point).ok()?;
                Some(((floor, point), p))
            });
            let in_use = |node, at, place_unknown| {
                Some(Unsafe {
                    name: IN_USE,
                    soul: w.soul,
                    node,
                    at,
                    thing: Some((frame.node, Use::In)),
                    slot: Some(slot),
                    place_unknown,
                })
            };
            match on {
                Some(((floor, point), p)) if meets(&u.new, p) => {
                    return in_use(floor, point, false);
                }
                Some(_) => {}
                None if u
                    .listed
                    .get(&frame.node)
                    .is_some_and(|l| !l.contains(&slot)) =>
                {
                    return in_use(frame.node, at, true);
                }
                None => {}
            }
            return None;
        }
        if self.removed.contains(&frame.node) {
            return fail(BURIES, None);
        }
        if let Some(link) = w.crossing {
            // Partway across a link: buried in it when it goes or is newly blocked, cut off when neither end is out.
            let (was, ends) = s.before.links.get(&link)?;
            let Some((now, after)) = s.after.links.get(&link) else {
                return fail(BURIES, None);
            };
            // One counted as shut though nothing was put on it (#9127) is no way out, and buries nobody on it.
            if was.is_none() && now.is_some_and(|n| n != LAST_NOW) {
                return fail(BURIES, None);
            }
            if s.goes_from_under(link) {
                return fail(BURIES, None);
            }
            let out = |side: &Side, ends: &[u32]| ends.iter().any(|&q| side.out_piece(q, w.has));
            if out(&s.before, ends) && !out(&s.after, after) {
                return fail(CUTS_OFF, None);
            }
            return None;
        }
        // On ground before within `AT_EDGE`, as a route starts. A body on ground at its exact point before, as the mover
        // holds it, is judged there after too (#6708): one the change leaves even a micrometre inside a cut is buried.
        // A point only near the ground before (a walk's corner at a link's end) keeps `AT_EDGE` after.
        let b = s.before.map.spot_near(frame.node, at, AT_EDGE)?;
        let a = if s.before.map.spot_exact(frame.node, at).is_some() {
            s.after.map.spot_exact(frame.node, at)
        } else {
            s.after.map.spot_near(frame.node, at, AT_EDGE)
        };
        let Some(a) = a else {
            return fail(BURIES, None);
        };
        if s.before.out(b, w.has) && !s.after.out(a, w.has) {
            return fail(CUTS_OFF, None);
        }
        None
    }
}

/// [`check`] for a zone with a town, by [`guard_on`] (G2b, #3488).
pub fn check_on(
    before: &Tree,
    header: &Header,
    part: &Part,
    bodies: &[Who],
    known: &Known,
) -> Result<(Guard, Vec<Unsafe>), String> {
    let g = guard_on(before, header, part, known)?;
    let v = g.judge(bodies);
    Ok((g, v))
}

/// A part's guards and verdict by class ([`check_on_classes`]): the standard guard, each other class's guard, and the
/// bodies it would bury.
pub type ClassVerdict = (Guard, BTreeMap<Size, Guard>, Vec<Unsafe>);

/// [`check_on`] with each body judged on its own class's map (#7230): `classes` names each body not of the standard
/// class, and the guard of each class among `bodies` is made as [`guard_kept_classes`] makes it. Also gives the class
/// guards, so a later verdict ([`judge_by_class`]) judges each body as this one did.
pub fn check_on_classes(
    before: &Tree,
    header: &Header,
    part: &Part,
    bodies: &[Who],
    known: &Known,
    classes: &BTreeMap<Id, Size>,
) -> Result<ClassVerdict, String> {
    check_kept_classes(before, header, part, bodies, known, classes).map(|(v, _)| v)
}

/// [`check_on_classes`], keeping the ground its rebuild built, as [`guard_kept`] does (#9242).
pub fn check_kept_classes(
    before: &Tree,
    header: &Header,
    part: &Part,
    bodies: &[Who],
    known: &Known,
    classes: &BTreeMap<Id, Size>,
) -> Result<(ClassVerdict, Rebuilt), String> {
    let sizes = bodies.iter().filter_map(|w| classes.get(&w.body).copied());
    let (g, by_class, rebuilt) = guard_kept_classes(before, header, part, known, sizes)?;
    // Every class among `bodies` was given its guard just now, so none is unchecked.
    let v = judge_by_class(&g, &by_class, classes, bodies).map_err(|b| b.to_string())?;
    Ok(((g, by_class, v), rebuilt))
}

/// The refusal of a body whose class has no prepared guard (a class it took after the check), as an edit's commit
/// refuses it.
pub const CLASS_UNCHECKED: &str = "edit.class-unchecked";

/// The verdict for `bodies`, each on its own class's guard (#7230): `classes` names each body not of the standard
/// class. A body of a class with no guard in `by_class` (one it took since the guards were made) is never judged on
/// another class's guard (#7584): the body is given back, to be refused [`CLASS_UNCHECKED`] or asked again.
pub fn judge_by_class(
    standard: &Guard,
    by_class: &BTreeMap<Size, Guard>,
    classes: &BTreeMap<Id, Size>,
    bodies: &[Who],
) -> Result<Vec<Unsafe>, Unchecked> {
    let mut v = Vec::new();
    for w in bodies {
        let guard = match classes.get(&w.body) {
            None | Some(Size::Standard) => standard,
            Some(size) => by_class.get(size).ok_or(Unchecked {
                body: w.body,
                size: *size,
            })?,
        };
        v.extend(guard.judge(std::slice::from_ref(w)));
    }
    Ok(v)
}

/// A body [`judge_by_class`] has no guard for: its class has none prepared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unchecked {
    pub body: Id,
    pub size: Size,
}

impl std::fmt::Display for Unchecked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}'s footprint ({:?}) was not prepared",
            replica::world_model::show(self.body),
            self.size
        )
    }
}

/// The rule in one call, for a change judged once: the guard, and its verdict for `bodies` as they stand on the copy.
pub fn check(
    before: &Tree,
    header: &Header,
    ground: Option<Id>,
    part: &Part,
    bodies: &[Who],
) -> Result<(Guard, Vec<Unsafe>), String> {
    let g = guard(before, header, ground, part)?;
    let v = g.judge(bodies);
    Ok((g, v))
}
