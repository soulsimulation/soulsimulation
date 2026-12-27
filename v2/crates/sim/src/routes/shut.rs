//! What a change to the ground shuts (#11342): the dry pieces no walk from the world's entry reaches on the map after it
//! that one reached before, and the floors that have none left it reaches. Piece by piece, no route searched.

use super::{CLIMB, HANDS, Map, Piece, Spot};
use crate::gaits::Ground;
use replica::ids::Id;
use replica::pose::Vec3;
use std::collections::{BTreeSet, HashSet};

/// How far a point may lie off a piece and still be on it, mm (as [`crate::walk::town`] judges sealed ground).
const AT_EDGE: i64 = 20;

/// The ground a change shut.
#[derive(Debug, Default)]
pub struct Shut {
    /// Each such piece's node and its extent there (least x, least z, most x, most z, µm). A piece cut again where the
    /// ground was sealed before is among them: that a thing on one is shut is for its own points to say.
    pub pieces: Vec<(Id, [i64; 4])>,
    /// The floors a walk reached some of before and reaches none of now.
    pub floors: BTreeSet<Id>,
}

impl Map {
    /// What this map, `before` with a change made, shuts of the ground that walks from the world's entry reached: from
    /// `was` on that map and from `is` on this one, each a node and a point in its frame (a thing put on the entry moves
    /// it, [`crate::walk::town::Town::enter_anew`]). None where either is no dry ground, as no ground is sealed where
    /// nothing is known.
    pub fn shut_since(&self, before: &Map, was: (Id, Vec3), is: (Id, Vec3)) -> Shut {
        let mut out = Shut::default();
        let main = |m: &Map, (node, at)| m.spot_near(node, at, AT_EDGE).map(|s: Spot| s.piece);
        let (Some(was), Some(is)) = (main(before, was), main(self, is)) else {
            return out;
        };
        let (mut sealed, mut reached) = (HashSet::new(), BTreeSet::new());
        for (rec, open) in before.dry_from(was) {
            if !open {
                sealed.insert(std::sync::Arc::as_ptr(&rec.body));
            } else if rec.at.square.is_none() {
                reached.insert(rec.at.node);
            }
        }
        for (rec, open) in self.dry_from(is) {
            if open {
                reached.remove(&rec.at.node);
            } else if !sealed.contains(&std::sync::Arc::as_ptr(&rec.body)) {
                out.pieces.push((rec.at.node, extent(&rec.piece)));
            }
        }
        // A floor the change took away is no floor it shut.
        reached.retain(|n| self.is_floor(*n));
        out.floors = reached;
        out
    }

    /// Each dry piece, and whether a walk from piece `from` may reach it ([`Map::may_reach`]).
    fn dry_from(&self, from: u32) -> impl Iterator<Item = (&super::PieceRec, bool)> {
        let parts = self.hands_parts.get_or_init(|| self.parts(HANDS | CLIMB));
        let main = parts.get(from as usize).copied();
        let dry = |(_, r): &(usize, &super::PieceRec)| r.piece.ground == Ground::Dry;
        let all = self.pieces.iter().enumerate().filter(dry);
        all.map(move |(q, r)| (r, parts.get(q).copied() == main))
    }
}

/// A piece's extent, µm.
fn extent(p: &Piece) -> [i64; 4] {
    let none = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    let mm = p.vertices.iter().fold(none, |e, v| {
        let (x, z) = (i64::from(v[0]), i64::from(v[2]));
        [e[0].min(x), e[1].min(z), e[2].max(x), e[3].max(z)]
    });
    mm.map(|v| v.saturating_mul(1000))
}
