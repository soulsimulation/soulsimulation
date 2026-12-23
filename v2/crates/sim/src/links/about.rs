//! What a building's crossings are held against beside its own boxes, for the room check (#8498): parts seated in the
//! same assembly while the world runs, what stands on another thing's floor, a neighbour's walls. All of it is where the
//! tree has it now, at its true height and turn; what is carried is not there
//! ([`crate::ground::scene::About`]).
//!
//! - **On the open ground's frame.** The line is moved onto it, not the boxes off it: they are other things'.
//! - **A flight onto another thing's floor** is held against them when it is joined to that floor
//!   ([`super::floor_joins`]): its line ends there, and the floor is one of the boxes about it, which it climbs onto.
//! - **Read again when they change.** What a building was held against is decided by where its crossings run
//!   ([`Room::near`]): an edit that changes something there reads the building again, as a restart reads it.
//! - Not here: the short step between two things' floors ([`super::floor_joins`]), which is no flight.

use super::last_way::Place;
use super::{APRON_MAX, Building, Kind, Link, Loose};
use crate::ground::MARGIN;
use crate::ground::scene::{About, Solid, Xform, meets};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::tree::Handle;
use std::collections::BTreeMap;

/// What a building read with room is known by beyond its links. A building read by its crossings' ends has none.
#[derive(Clone, Debug, Default)]
pub struct Room {
    /// The body's radius it was read for, mm.
    pub(super) radius: i64,
    /// Where each crossing held against a body's room runs on the open ground, with as far as such a body reaches from
    /// it: a box each (x and z, µm: least, then most).
    pub near: Vec<[i64; 4]>,
    /// The places its own crossings that are offered join.
    pub(super) joins: Vec<[Place; 2]>,
    /// Each flight that lands on no floor of its own: the place its foot stands on, and the boxes about it.
    pub(super) flights: BTreeMap<Id, (Place, Vec<Solid>)>,
}

/// A line and the boxes about it, in the open ground's frame.
pub(super) type Around = (Vec<Vec3>, Vec<Solid>);

/// Whether a body walks or climbs a line on a link of `kind`: only such a one is held against a body's room.
pub(super) fn walked(kind: Kind) -> bool {
    matches!(kind, Kind::Stairs | Kind::Ramp | Kind::Ladder | Kind::Step)
}

/// `line` of a building that stands at `place`, on the open ground.
pub(super) fn on_ground(place: &Xform, line: &[Vec3]) -> Result<Vec<Vec3>, String> {
    line.iter().map(|p| place.point(*p)).collect()
}

/// The box round `points`, grown by `by` µm; none round none.
fn round(points: impl Iterator<Item = [i64; 2]>, by: i64) -> Option<[i64; 4]> {
    let all = points.fold(None, |b: Option<[i64; 4]>, [x, z]| {
        Some(b.map_or([x, z, x, z], |b| {
            [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)]
        }))
    });
    all.map(|b| [b[0] - by, b[1] - by, b[2] + by, b[3] + by])
}

/// The boxes about each crossing of the building `thing` at `place` that is held against a body's room, for a body of
/// `reach` µm; and where each runs, added to `near`. One query for the building: its crossings share most of what stands
/// about them.
pub(super) fn around(
    about: &About,
    thing: Handle,
    place: &Xform,
    links: &[Link],
    loose: &[Loose],
    reach: i64,
    near: &mut Vec<[i64; 4]>,
) -> Result<BTreeMap<Id, Around>, String> {
    let own = links
        .iter()
        .filter(|l| walked(l.kind) && l.blocked.is_none());
    let own = own.map(|l| (l.id, &l.line, 0));
    // A flight goes on past its top, onto the floor it lands on.
    let flights = loose.iter().filter_map(|l| {
        let line = &l.stair.as_ref()?.line;
        Some((l.link, line, APRON_MAX * 1000))
    });
    let mut lines = Vec::new();
    for (id, line, on) in own.chain(flights) {
        let line = on_ground(place, line)?;
        if let Some(bb) = round(line.iter().map(|p| [p.x, p.z]), reach + on) {
            near.push(bb);
            lines.push((id, line, bb));
        }
    }
    let corners = near.iter().flat_map(|b| [[b[0], b[1]], [b[2], b[3]]]);
    let mut boxes = Vec::new();
    if let Some(all) = round(corners, 0) {
        about.boxes(thing, all, &mut boxes)?;
    }
    let by = |bb: [i64; 4]| -> Vec<Solid> {
        let there = |s: &&Solid| round(s.ring.iter().copied(), 0).is_some_and(|r| meets(r, bb));
        boxes.iter().filter(there).cloned().collect()
    };
    let lines = lines.into_iter();
    Ok(lines.map(|(id, l, bb)| (id, (l, by(bb)))).collect())
}

/// How far a body gets into what stands about flight `l` of `b`, µm, on its whole `line` (the building's frame) onto
/// another thing's floor; none where it has room, or where `b` was not read with room.
pub(super) fn landing(b: &Building, l: &Loose, line: &[Vec3]) -> Option<i64> {
    let (_, boxes) = b.room.as_ref()?.flights.get(&l.link)?;
    if boxes.is_empty() {
        return None;
    }
    let line = on_ground(&b.place, line).ok()?;
    super::swept::worst(&line, boxes, (l.radius + MARGIN) * 1000)
}
