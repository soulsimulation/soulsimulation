//! A floor's last way stays open (#9126). The room check (#8412, [`super::Building::read_checked`]) refuses a crossing
//! on whose line a whole body meets something. A refused crossing may be the only way on or off a floor, and a body up
//! there would be cut off for good: nothing frees it, since a floor is legal ground. So a building read with room keeps
//! some of what it refuses.
//!
//! **The rule.** What the crossings' ends join stays joined. The places of one building are the pieces of its floors
//! (what walls and things divide a floor into) and the open ground, which is one place. The crossings with room join
//! theirs first. Then the refused ones are taken in turn, the one a body reaches least far into what stands on it first
//! ([`swept::depth`]), then by id: one that joins two places nothing before it has joined is kept, offered on its whole
//! line like any other and marked with how far that is ([`super::Link::kept`], named [`KEPT`]). Every other one stays
//! `link-no-room`. So a floor keeps no refused crossing when it has another way, and one when it has none.
//!
//! - **For each size of body.** A way narrower than the body and its clearance is no way for it: it joins nothing and
//!   is not kept.
//! - **A building's own floors from the building alone.** A building is read again when it changes or the ground at its
//!   links' ends does, not when what leads to a neighbour changes. A choice that looked there would be another in a
//!   running world than after a restart, which reads every building. So a floor whose other way leads over a neighbour
//!   keeps its refused one too. That is a crossing too many, never one too few: as each building's places stay joined
//!   as their ends join them, so do the world's.
//! - **A flight onto another thing's floor where it is joined to it** ([`landings`], #8498): things joined by such
//!   steps and flights are always read again together, so there every way to that floor is seen, and one with no room
//!   is kept only if nothing else leads there.
//! - **The limit.** The open ground is one place. A yard closed all round, whose only way in is a refused step or
//!   flight of a house that has another door, is not kept open. A doorway is never refused for room.
//!
//! What is kept is listed ([`kept_ways`]): each is a place a body still passes through something, to be mended.
//!
//! **What nothing holds** is listed beside it ([`own_ways`], #9127). A thing's own boxes are read with its floors, so a
//! thing none of whose floors can be stood on has its crossings held against everything but itself, and one that leads
//! through the thing stays open without a word: the step from the ladder on a wall's face to the floor beside it, where
//! the wall goes on up. A thing with a floor holds its flight onto another thing's floor against itself only as far as
//! the flight's top, not on the piece from there onto that floor ([`super::floor_joins`]).

use super::{Building, End, Kind, Link, Open, about, swept};
use crate::ground::scene::{Scene, solids_under};
use crate::ground::sizes::too_narrow;
use crate::ground::{Patch, SQUARE};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::tree::Tree;
use replica::world_model::show;
use std::collections::{BTreeMap, BTreeSet};

/// The name of a crossing with no room that is offered all the same, as a floor's last way.
pub const KEPT: &str = "link-no-room-kept";

/// The name of a crossing that leads through its own thing's boxes, which nothing holds it against there: the thing has
/// no floor to stand on, or the crossing is joined to another thing's floor.
pub const UNHELD: &str = "link-through-own";

/// How far a doorway's or a step's end may lie off a piece and still be on it, mm: what the route map allows
/// (`crate::routes`).
const OFF: i64 = 60;

/// What a crossing joins: a piece of a floor, by its place in the floor's patch, or the open ground. An end on neither
/// is a place of its own, so a crossing with room joins nothing by it, and a refused one is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Place {
    Piece(Id, usize),
    Ground,
    Alone(Id, usize),
}

/// The place where end `k` of the crossing `link` lies, `floor` giving each floor's patch.
pub(super) fn place_of<'a>(
    link: (Id, Kind),
    k: usize,
    end: &End,
    floor: &dyn Fn(Id) -> Option<&'a Patch>,
    open: Option<&Open>,
) -> Place {
    let at = end.middle();
    let (id, kind) = link;
    let on = match (floor(end.floor), open) {
        (Some(patch), _) => {
            // A flight's end was carried onto its floor; a doorway's or a step's lies on its edge, within the grid's
            // rounding.
            let off = if matches!(kind, Kind::Doorway | Kind::Step) {
                OFF
            } else {
                0
            };
            piece_at(patch, at, off).map(|q| Place::Piece(end.floor, q))
        }
        (None, Some(o)) if o.ground == end.floor => meets_ground(end, o).then_some(Place::Ground),
        _ => None,
    };
    on.unwrap_or(Place::Alone(id, k))
}

/// Whether `end` meets the open ground in a square it crosses, by its part there: where the route map meets it.
fn meets_ground(end: &End, o: &Open) -> bool {
    let mm = |p: Vec3| {
        [
            (p.x + 500 * p.x.signum()) / 1000,
            (p.z + 500 * p.z.signum()) / 1000,
        ]
    };
    let (a, b) = (mm(end.a), mm(end.b));
    let sq = |v: i64| v.div_euclid(SQUARE);
    let across = |k: usize| sq(a[k].min(b[k]))..=sq(a[k].max(b[k]));
    across(0).any(|i| {
        across(1).any(|j| {
            let (x, z) = (i * SQUARE, j * SQUARE);
            crate::routes::clip(a, b, [x, z, x + SQUARE, z + SQUARE]).is_some_and(|(p, q)| {
                (o.on)((i as i32, j as i32), [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2])
            })
        })
    })
}

/// The piece of `patch` nearest `p` (µm) at its height, within `off` mm; the first of those as near.
fn piece_at(patch: &Patch, p: Vec3, off: i64) -> Option<usize> {
    let at = |tol: i64| (patch.pieces.iter()).position(|pc| super::on_piece(pc, p, tol));
    at(off)?;
    let (mut lo, mut hi) = (0, off);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if at(mid).is_some() {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    at(lo)
}

/// A crossing refused for room: how far a body reaches into what stands on it, µm, its id, and what it joins.
pub(super) type Refused = (i64, Id, [Place; 2]);

/// Which of `refused` stay offered, where those with room join `clear`.
pub(super) fn kept(clear: &[[Place; 2]], mut refused: Vec<Refused>) -> BTreeSet<Id> {
    let mut joined = Joined::default();
    for [a, b] in clear {
        joined.join(*a, *b);
    }
    refused.sort();
    (refused.into_iter())
        .filter(|(_, _, [a, b])| joined.join(*a, *b))
        .map(|(_, id, _)| id)
        .collect()
}

/// Decides which of the flights in `joins` with no room stay: they land on another thing's floor, and are found with
/// every step and flight that joins the things `bs` ([`super::floor_joins`]). What each thing's own crossings join, and
/// the joins with room, join first; the rest are taken as the rule above takes them. One not kept is `link-no-room`,
/// its line emptied. `bs` holds every thing that shares a step or a flight with one of them, so an edit that reads some
/// things again decides as a whole build does: two things not joined so meet on the open ground alone, and no way round
/// from one of them to its own floor leads through the other.
pub fn landings<K>(bs: &[&Building], joins: &mut [(K, Link)]) {
    if joins.iter().all(|(_, l)| l.kept.is_none()) {
        return;
    }
    let rooms: Vec<_> = bs.iter().filter_map(|b| b.room.as_deref()).collect();
    let floors: BTreeMap<Id, &Patch> = (bs.iter())
        .flat_map(|b| b.floors.iter().map(|(f, (_, p))| (*f, p)))
        .collect();
    let mut clear: Vec<_> = rooms.iter().flat_map(|r| r.joins.iter().copied()).collect();
    let mut refused = Vec::new();
    let radius = rooms.first().map_or(0, |r| r.radius);
    let wide = |l: &Link| l.kind == Kind::Ladder || !too_narrow(l.width, radius);
    for (_, l) in joins.iter().filter(|(_, l)| wide(l)) {
        let [Some(a), Some(b)] = &l.ends else {
            continue;
        };
        let floor = |f: Id| floors.get(&f).copied();
        let place = |k, e| place_of((l.id, l.kind), k, e, &floor, None);
        let foot = rooms.iter().find_map(|r| Some(r.flights.get(&l.id)?.0));
        let places = [foot.unwrap_or_else(|| place(0, a)), place(1, b)];
        match l.kept {
            None => clear.push(places),
            Some(depth) => refused.push((depth, l.id, places)),
        }
    }
    let stay = kept(&clear, refused);
    for (_, l) in joins {
        if l.kept.is_some() && !stay.contains(&l.id) {
            l.kept = None;
            l.blocked = Some("link-no-room");
            l.line.clear();
        }
    }
}

/// Places joined so far: each names another of its part, the first of a part itself.
#[derive(Default)]
struct Joined(BTreeMap<Place, Place>);

impl Joined {
    fn top(&self, mut p: Place) -> Place {
        while let Some(&up) = self.0.get(&p) {
            p = up;
        }
        p
    }

    /// Joins `a` and `b`; whether they were apart.
    fn join(&mut self, a: Place, b: Place) -> bool {
        let (a, b) = (self.top(a), self.top(b));
        if a != b {
            self.0.insert(a.max(b), a.min(b));
        }
        a != b
    }
}

/// A crossing that is open though a whole body has no room on it: kept ([`KEPT`]), or not held against what it meets
/// ([`UNHELD`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptWay {
    /// [`KEPT`] or [`UNHELD`].
    pub name: &'static str,
    /// The thing whose crossing it is, the crossing, its kind and the two nodes it joins.
    pub thing: Id,
    pub link: Id,
    pub kind: Kind,
    pub nodes: [Id; 2],
    /// Its foot on the open ground, µm.
    pub at: Vec3,
    /// How far a body reaches into what stands on it, µm.
    pub reaches: i64,
}

impl std::fmt::Display for KeptWay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {:?} {} of {} from {} to {} at ({}, {}) mm: a body reaches {} mm into {}",
            self.name,
            self.kind,
            show(self.link),
            show(self.thing),
            show(self.nodes[0]),
            show(self.nodes[1]),
            self.at.x / 1000,
            self.at.z / 1000,
            self.reaches / 1000,
            match self.name {
                UNHELD => "its own thing",
                _ => "what stands on it",
            }
        )
    }
}

/// The crossings of `buildings` kept open though a whole body has no room on them, in the buildings' order; none where
/// the room check is not asked for.
pub fn kept_ways(buildings: &[Building]) -> Vec<KeptWay> {
    let ways = |b: &Building| {
        let of = (b.links.iter()).filter_map(|l| Some(way(KEPT, b, l, l.kept?)));
        of.collect::<Vec<_>>()
    };
    buildings.iter().flat_map(ways).collect()
}

fn way(name: &'static str, b: &Building, l: &Link, reaches: i64) -> KeptWay {
    let foot = l.line.first().copied().unwrap_or(Vec3::ZERO);
    KeptWay {
        name,
        thing: b.thing,
        link: l.id,
        kind: l.kind,
        nodes: l.nodes,
        at: b.place.point(foot).unwrap_or(foot),
        reaches,
    }
}

/// The open crossings that lead through their own thing's boxes where nothing holds them against those, in the
/// buildings' order: every one of a thing with no floor to stand on, and of the others the ones joined to another
/// thing's floor. None where the room check is not asked for. A thing's boxes are read here alone, for this list, as
/// its floors read them (without the leaves of its doors).
pub fn own_ways(tree: &Tree, buildings: &[Building]) -> Result<Vec<KeptWay>, String> {
    let mut out = Vec::new();
    for b in buildings {
        let (Some(room), Some(th)) = (&b.room, tree.handle(b.thing)) else {
            continue;
        };
        let floor = b.floors.keys().next();
        let unheld = |l: &Link| floor.is_none() || b.loose.iter().any(|s| s.link == l.id);
        let open = |l: &&Link| about::walked(l.kind) && l.blocked.is_none() && l.kept.is_none();
        let mut open = (b.links.iter().filter(open))
            .filter(|l| unheld(l))
            .peekable();
        if open.peek().is_none() {
            continue;
        }
        let own = match floor {
            Some(&f) => Scene::of(tree, f)?.solids,
            None => solids_under(tree, th, th)?,
        };
        out.extend(open.filter_map(|l| {
            let reaches = swept::no_room(&l.line, &own, room.radius)?;
            Some(way(UNHELD, b, l, reaches))
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    fn id(n: u64) -> Id {
        Id::new(Scope([3; 16]), n).unwrap()
    }

    fn joined<'a>(ways: impl IntoIterator<Item = &'a [Place; 2]>) -> Joined {
        let mut out = Joined::default();
        for [a, b] in ways {
            out.join(*a, *b);
        }
        out
    }

    /// Over many small made-up buildings: what the kept ways and the clear ones join is what all the ways join; a way
    /// is left out only if the clear ways and those before it (reached less far into, or as far and of a lesser id)
    /// join its places already, and kept only if they do not; the order they are given in changes nothing.
    #[test]
    fn what_is_kept_joins_all_that_was_joined_and_nothing_twice() {
        let mut seed = 0x9126_u64;
        let mut next = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        let (mut some, mut left) = (0, 0);
        for _ in 0..2_000 {
            let mut places = vec![Place::Ground];
            places.extend((0..2 + next(5)).map(|k| Place::Piece(id(1 + k / 2), (k % 2) as usize)));
            let way = |next: &mut dyn FnMut(u64) -> u64| {
                [0; 2].map(|_: u8| places[next(places.len() as u64) as usize])
            };
            let clear: Vec<[Place; 2]> = (0..next(4)).map(|_| way(&mut next)).collect();
            let refused: Vec<Refused> = (0..next(7))
                .map(|k| (next(3) as i64, id(100 + k), way(&mut next)))
                .collect();
            let stay = kept(&clear, refused.clone());
            let mut turned = refused.clone();
            turned.reverse();
            assert_eq!(kept(&clear, turned), stay, "in any order");
            let ways = |of: &dyn Fn(&Refused) -> bool| {
                let some = refused.iter().filter(|r| of(r)).map(|r| &r.2);
                joined(clear.iter().chain(some))
            };
            let (all, now) = (ways(&|_| true), ways(&|r| stay.contains(&r.1)));
            for (a, b) in places
                .iter()
                .flat_map(|a| places.iter().map(move |b| (*a, *b)))
            {
                let same = |j: &Joined| j.top(a) == j.top(b);
                assert_eq!(same(&all), same(&now), "{a:?} and {b:?}");
            }
            for r in &refused {
                let before = ways(&|q| (q.0, q.1) < (r.0, r.1));
                let already = before.top(r.2[0]) == before.top(r.2[1]);
                assert_eq!(stay.contains(&r.1), !already, "{r:?}");
            }
            some += stay.len();
            left += refused.len() - stay.len();
        }
        assert!(some > 1_000 && left > 1_000, "{some} kept, {left} left out");
    }
}
