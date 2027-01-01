//! The world's side of walking over the engine as it stands: N5's map for routes and lines, N6's surfaces, N4's links
//! and door writer for crossings, all read from K2's tree. It answers the walk skill's questions ([`View`]) and gives
//! the controller its tracks ([`Links`]); it never moves a body.
//!
//! - **Legs.** The route (N5, a body with hands) from where the body stands to the goal; each link it crosses is a
//!   leg's end, at the link's near end on the node the body stands on (N4, read with the open ground: a doorway
//!   between a building and the open ground has one end on each).
//! - **The next corner** (#3167: a fixed cost a tick). Each walker keeps a line of corners toward its leg's end: the
//!   leg's end when a straight walk on the body's surface reaches it (N6's walk, on a copy of the body), else the
//!   first line of the route from where it stands (on the open ground, on to the next portal the route crosses), each
//!   corner between its ends aimed at [`ROUND`] out from its turn (#3473). It moves on as each corner is reached
//!   ([`AT_CORNER`]), and a new line is searched for ([`View::search`], counted in [`Spent`]) only for a new leg's
//!   end or node, when the walker is pushed more than [`OFF_LINE`] off it, at the end
//!   of a line that stops short of the leg's end, or when a straight walk to the next corner, checked once in
//!   [`CHECK`] calls, is refused. The stretch past the first piece's edge is the one stretch no search worked out:
//!   a walker refused on it, and offered it again by the next search, goes by the next piece's own line instead
//!   (#5650, [`Past`]), so it never walks into the same thing twice.
//! - **A crossing.** At the near end: a shut door is asked to open and the opening written at the end of that tick
//!   (N4's writer, the world as the cause and the walker as the Soul), and the body stands. Then the controller
//!   carries it along the
//!   link's line at its speed, never a longer step than speed times the tick, and stands on the far floor's surface
//!   at the line's end. The line is followed in the frame of the node the body stands on: a body coming in from the
//!   open ground follows it placed on the ground by the building's frame, and stands at the far end on the floor; a
//!   body going out follows it in the building's frame and stands at the far end on the open ground.
//! - **Changed ground** (G3, #2760). [`Town::rebuild`] runs off the clock thread on a copy of the tree: it applies a
//!   part as it will commit, finds the nodes whose ground it changes (`crate::ground::touched`) and bumps their
//!   versions. When the open ground is untouched it reads again only the buildings whose floors the part touches, on
//!   the open ground as last cut ([`Basis`], #3276). When the open ground alone is touched it cuts again only the
//!   squares the change meets (G3b, #3449, `crate::ground::open`), which the install puts on the route map and the
//!   ground's surface in place of the old ones (`Map::replace_squares`, `Surface::replace`). When it touches the open
//!   ground and buildings (a creator's building placed, moved or removed, S13), it cuts those squares again and reads
//!   again only those buildings on them; a removed one leaves the map. Each body class a world prepares is rebuilt
//!   the same way on its own basis (S13b, `Rebuilt::classes`): its own squares cut again (its body's radius reaches
//!   further), its buildings read again, each built whole only when it must be. Otherwise (a water, ground
//!   cover, a square by water, a doorway's meets changed: [`Rebuilt::why`]) it builds the ground, the links and the
//!   route map whole from the tree as the part leaves it. It reads what the part changes in the tree it is given
//!   before applying the part to it, so it makes no second copy of the tree, and it panics on the clock thread in a
//!   debug build (`crate::commit::off_clock`). [`Town::install`] runs on the tick the part commits: it commits the part
//!   through the zone's one write and, in the same call, swaps the ground in or replaces the buildings read again on
//!   the route map ([`Map::replace`]), so no tick sees new geometry over old ground. Each plan records the ground it
//!   crossed, each node with its version ([`Town::planned_on`]); the install lists the walks planned on the changed
//!   ground ([`Town::stale`]), and the ladder plans them again (`crate::unstick`).
//! - **Turns** (N8). A link under 1.2 m wide is taken in turns (`crate::links::turns`): at the start of each tick
//!   the marks of the last are read into each such link's facts (who waits at which end and how far from it, who is
//!   inside and how far along, whether each end has room to step out into), and its owning node writes who may
//!   enter. Who is inside is every body the controller carries across the link, from the end it went in by and the
//!   point it began at (recorded when the world gives its track). Without turns ([`Town::turns`] `None`) every link
//!   is free, as N7 walked them.
//! - **Standing spots** (N9, `crate::spots`). The marks of the last tick that ask a spot are read into the tables of
//!   their targets' nodes. A place is never in a doorway or on a stair: none within `spots::CLEAR` of a link's end on
//!   the target's node, or within half the link's width and half that of its line (placed on the open ground by its
//!   building's frame).

mod basis;
mod enter;
mod levels;
mod over_links;
mod past;
mod rebuild;
mod view;
pub use basis::*;
pub use levels::*;
pub(crate) use over_links::*;
pub use past::Bystander;

use super::water::Water;
use super::{Leg, Mark, World, node_of};
use crate::controller::{Controller, LANDING_ROOM, Track};
use crate::ground::open::{Beside, Edge, Index, looking};
use crate::ground::scene::{About, FLOOR, xform_to};
use crate::ground::{
    HUMAN_RADIUS, Meet, OpenGround, Piece, Terrain, Versions, changed, exits, grounds,
};
use crate::host::Links;
use crate::links::climb::{Climb, KindHolds};
use crate::links::locks::{DOOR_LOCKED, Locks};
use crate::links::turns::{Facts, ROOM, Turns, narrow};
use crate::links::{
    Asked, Building, Doors, END_ON_EDGE, End, Kind, Open, SquareMeet, back, door_shut,
    ground_doors, steps_from,
};
use crate::mover::{Body, PieceCut, Surface};
use crate::routes::reach::Reach;
use crate::routes::{
    By, CLIMB, HANDS, Hop, Map, Mask, Ready, Route, Scratch, Spot, nearest_dry, on_pieces,
};
use crate::spots::{Ask, CLEAR, ClassGround, Granted, Ground, Spots, Target, flat, to_segment};
use replica::effects::{Actor, Cause, Header, Part, Refusal};
use replica::encode::{Name, Value, encode};
use replica::host::{F_GRANTED, F_TURNS, STEP_TURNS, Seen};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{ControllerInput, Frame, Mode, Quat, Support, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{plain, show};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn refusal(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

/// How far a leg's end may lie off the ground and still be aimed at, mm: a link's end on its piece's edge.
const AT_EDGE: i64 = 20;
/// How near its end a straight walk [`Town::walks_straight`] checks must come, µm: the mover's rounding.
pub const STRAIGHT_WITHIN: i64 = 10_000;
/// How far a crossing's landing may be moved onto the far surface, µm: less than a body's radius (#3168).
pub(crate) const LAND: i64 = HUMAN_RADIUS * 1000;
/// What a landing beside one who lies keeps besides both radii, µm: the ground's rounding (#11528).
const LANDS_APART: i64 = 20_000;
/// How near an end's middle those who lie there are looked at, µm: more than half of any end and both radii (#11528).
pub(crate) const LYING_NEAR: i64 = 5_000_000;
/// How far from a link's near end a crossing may be asked, µm (the walk asks within 50 mm of it, #3168).
const REACH: i64 = 1_000_000;
/// How long a walker stands at a locked door, planned again from there, before its walk ends, µs (#11442).
const TURNED_AWAY: Micros = 3_000_000;

/// The squared distance across the ground (x and z), µm².
fn flat2(a: Vec3, b: Vec3) -> i128 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    d(a.x, b.x) + d(a.z, b.z)
}

/// The walker's existing half-gap rule, applied to a follower's input. Projecting only the excess toward a
/// stranger preserves sideways movement. Each stranger keeps its own half on the same tick snapshot.
fn follower_bound(p: Vec3, want: Vec3, tick: Micros, near: &[(Vec3, i64)], rounding: i128) -> Vec3 {
    let bounds: Vec<_> = near
        .iter()
        .filter_map(|(q, room)| {
            let room = i128::from(*room);
            let u = [i128::from(q.x - p.x), i128::from(q.z - p.z)];
            let gap = (u[0] * u[0] + u[1] * u[1]).isqrt();
            (gap > 0).then(|| {
                (
                    u,
                    gap,
                    ((gap - room).max(0) / 2 - rounding).max(0) * 1_000_000
                        / i128::from(tick.max(1)),
                )
            })
        })
        .collect();
    let mut v = [i128::from(want.x), i128::from(want.z)];
    let excess = |v: [i128; 2], (u, gap, most): &([i128; 2], i128, i128)| {
        v[0] * u[0] + v[1] * u[1] - most * gap
    };
    for _ in 0..3 {
        for b in &bounds {
            let e = excess(v, b);
            if e > 0 {
                let square = b.1 * b.1;
                v[0] -= (e * b.0[0]).div_euclid(square) + b.0[0].signum();
                v[1] -= (e * b.0[1]).div_euclid(square) + b.0[1].signum();
            }
        }
    }
    if bounds.iter().any(|b| excess(v, b) > 0) {
        return Vec3::ZERO;
    }
    Vec3::new(v[0] as i64, 0, v[1] as i64)
}

/// The points to go by from `from` to `to` round `by`, a body that stands still in the short way: eight points about
/// `to`, twice as far from it as bodies push, each stretch one that `walks` allows and as far from `by` as the two keep at
/// rest (`apart`). The first may begin nearer, never lead nearer. `None` when nobody is held there, when somebody
/// stands on the place itself, or with no such way at most six times that far.
fn around_still(
    from: Vec3,
    to: Vec3,
    by: Vec3,
    apart: i64,
    walks: impl Fn([i64; 2], [i64; 2]) -> bool,
) -> Option<Vec<Leg>> {
    use skills::route::{AT_GOAL, CROWDED, RANGE};
    let keep = apart + AT_GOAL;
    let start = flat(from, by);
    if start > RANGE
        || flat(from, to) > CROWDED
        || flat(by, to) < keep
        || !way_held(from, to, &[(by, crate::unstick::APART)])
    {
        return None;
    }
    let here = [from.x, from.z];
    let end = [to.x, to.z];
    let v = |[x, z]: [i64; 2]| Vec3::new(x, from.y, z);
    let r = 2 * RANGE;
    let via = [
        [-r, 0],
        [r, 0],
        [0, -r],
        [0, r],
        [-r, -r],
        [-r, r],
        [r, -r],
        [r, r],
    ]
    .map(|[x, z]| [to.x + x, to.z + z]);
    let edges = |a, b| {
        // The first leg can begin inside the room at rest. It may only lead away.
        // At every turn leave the distance at which a way point is passed.
        let room = if a == here { keep.min(start) } else { keep };
        flat(v(a), v(b)) > AT_GOAL
            && flat(v(b), by) >= keep
            && to_segment(by, v(a), v(b)) >= room
            && walks(a, b)
    };
    let points = super::under::round(here, end, &via, edges)?;
    let distance: i64 = points.windows(2).map(|w| flat(v(w[0]), v(w[1]))).sum();
    if points.len() <= 2 || distance > 6 * r {
        return None;
    }
    Some(
        points[1..points.len() - 1]
            .iter()
            .map(|&p| Leg {
                to: v(p),
                link: None,
            })
            .collect(),
    )
}

/// Whether one of `near` stands in the straight way from `p` to `to`: ahead, and nearer the way than its room.
pub(crate) fn way_held(p: Vec3, to: Vec3, near: &[(Vec3, i64)]) -> bool {
    let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
    near.iter().any(|(q, room)| {
        d(q.x, p.x) * d(to.x, p.x) + d(q.z, p.z) * d(to.z, p.z) > 0 && to_segment(*q, p, to) < *room
    })
}

const FOLLOW_ROOM: i64 = 2 * skills::route::ROOM + skills::route::SLACK;

#[cfg(test)]
pub(crate) fn follower_candidates(p: Vec3, want: Vec3, tick: Micros, near: &[Vec3]) -> Vec<Vec3> {
    let near: Vec<_> = near.iter().map(|q| (*q, FOLLOW_ROOM)).collect();
    follower_steps(p, want, tick, &near)
}

/// A direct guarded step first, or a guarded side step when the direct step would stop at a stranger. Both
/// sides are tried against the mover by the caller; no route, goal, stopping rule or body pose is changed.
fn follower_steps(p: Vec3, want: Vec3, tick: Micros, near: &[(Vec3, i64)]) -> Vec<Vec3> {
    // The mover rounds each horizontal displacement to whole micrometres. Reserve two micrometres in
    // proposed inputs, then check the actual probe against the original half-gap below; rounding must not
    // discard every otherwise legal side step at the clearance boundary.
    let direct = follower_bound(p, want, tick, near, 2);
    let length = |v: Vec3| i128::from(v.x) * i128::from(v.x) + i128::from(v.z) * i128::from(v.z);
    let mut candidates = Vec::new();
    if length(direct) * 4 < length(want) {
        for side in [1, -1] {
            let around = Vec3::new(
                want.x / 2 - side * want.z / 2,
                0,
                want.z / 2 + side * want.x / 2,
            );
            candidates.push(follower_bound(p, around, tick, near, 2));
        }
    }
    candidates.push(direct);
    candidates
}

/// The track a crossing carries a body along, and its ladder if the link is one (#5563).
type Way = (Track, Option<Climb>);

/// A crossing the controller carries: the end it went in by, where the body stood when it began, and its ladder.
struct Crossing {
    from: u8,
    start: Vec3,
    /// The ladder it is on, if the link is one (#5563).
    climb: Option<Climb>,
}

/// What finding the next corner cost (#3167): the calls, the searches and the straight-walk checks, counted always;
/// their time in ns only when the town is given a [`Town::meter`] (a bench's; the engine reads no clock).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spent {
    /// `corner` calls, and their time.
    pub corners: u64,
    pub corner_ns: u64,
    /// Straight-walk checks (`clear`), and their time. What a step aside and a leg round a held load ask of the ground
    /// beside them ([`Surface::leads_to`]) is not counted here.
    pub clears: u64,
    pub clear_ns: u64,
    /// Route searches (`Map::route`), and their time.
    pub searches: u64,
    pub search_ns: u64,
    /// Lines searched for ([`View::search`]: a straight-walk check to `to`, then a route search unless it passed), by
    /// why: a new `to` or node (a new leg, order or target), pushed off the line, at the end of a line that stops
    /// short of `to` (where the route leaves the piece it began on), and a straight walk to the next corner refused.
    pub lines_new: u64,
    pub lines_off: u64,
    pub lines_end: u64,
    pub lines_blocked: u64,
    /// Lines that took the next piece's own line past an edge, their walker refused on the straight stretch there
    /// before (#5650, [`Past`]).
    pub lines_by_route: u64,
}

impl Spent {
    /// Adds what `o` counted: a thread's costs joined to the town's (N17b). Times are summed across threads.
    pub fn add(&mut self, o: &Spent) {
        self.corners += o.corners;
        self.corner_ns += o.corner_ns;
        self.clears += o.clears;
        self.clear_ns += o.clear_ns;
        self.searches += o.searches;
        self.search_ns += o.search_ns;
        self.lines_new += o.lines_new;
        self.lines_off += o.lines_off;
        self.lines_end += o.lines_end;
        self.lines_blocked += o.lines_blocked;
        self.lines_by_route += o.lines_by_route;
    }
}

/// The engine as the walk skill reads it.
pub struct Town {
    pub tree: Tree,
    /// Geometry only: ownership, turns, spots, lines and the tree remain singular.
    classes: BTreeMap<Size, Geometry>,
    /// Non-default classes of the current controller snapshot (also sent to the planner).
    pub body_classes: BTreeMap<Id, Size>,
    pub ground: Id,
    /// The world's entry, where Souls are born, on dry ground ([`Town::set_entry`]): the main ground is the part of it
    /// that holds this point, and ground no walk from there reaches is sealed off ([`crate::mover::Floors::sealed`]).
    /// `None`: no ground is sealed.
    entry: Option<(Id, Vec3)>,
    pub map: Map,
    /// Each node's surface for the mover: the open ground (every square), and every floor that cuts.
    pub surfaces: BTreeMap<Id, Surface>,
    pub buildings: Vec<Building>,
    pub doors: Doors,
    /// The turn states of the narrow links, written by their owners; `None` walks every link free.
    pub turns: Option<Turns>,
    /// The standing spots' tables, by owning node (N9).
    pub spots: Spots,
    /// A monotonic ns reader for timing [`Spent`], given by a bench; `None` (the engine's own) times nothing.
    pub meter: Option<fn() -> u64>,
    /// What the next corners cost so far.
    pub spent: Cell<Spent>,
    /// Each walker's line of corners (#3167), kept from the search that found it.
    lines: Vec<(Id, Line)>,
    /// One route search scratch per thread asking (N17b, #3255): the first is [`Town::view`]'s.
    scratches: Vec<ClassScratch>,
    crossings: BTreeMap<Id, Crossing>,
    /// Who stands at rest on the floors of things, as the last tick had them, while one of them stays there by its own
    /// order; else none (#11082, [`Town::past`]).
    pub stood: Vec<Bystander>,
    /// Where each link is in `buildings` (building, link), the first that holds it: read every tick by each walker
    /// with a link ahead, so not searched for (#3213).
    link_at: BTreeMap<Id, (usize, usize)>,
    /// [`in_passage_indexed`]'s index of `buildings` (S7), made with them.
    passages: Passages,
    /// Each node's ground version (G3).
    pub versions: Versions,
    /// What a building read again off the clock thread needs of the open ground ([`Town::basis`]).
    basis: Basis,
    /// Each square's pieces of the open ground's surface, by number (G3b).
    square_pieces: BTreeMap<(i32, i32), Vec<u32>>,
    /// The ground each body's last plan crossed, in order: each node with its version then (G3).
    planned: BTreeMap<Id, Vec<(Id, u64)>>,
    /// The open ground's squares each body's last plan crossed, in order (G3b): a change that cuts squares again
    /// leaves the walks that cross none of them as they are, and ranks the others by how soon they reach one.
    planned_squares: BTreeMap<Id, Vec<(i32, i32)>>,
    /// The walks planned on ground the last installs changed, not yet planned again: each body with how soon its
    /// route reaches the change (its index in the ground the plan crossed; 0 for the node it stood on).
    pub stale: BTreeMap<Id, usize>,
    /// The ground the installs cut again since it was last asked for ([`Town::take_recut`], #8794).
    recut: Recut,
    /// The same, since it was last asked for by who has the place classes judged again ([`Town::take_cut_here`], #12300).
    cut_here: Recut,
    /// Who may wade or swim, who stands in the water, and the open ground's wet surfaces (#3225).
    pub water: Water,
    /// The holds a ladder's kind gives it now, set by the world with its entries (#9283); without it, or where it says
    /// none, those its row was written with.
    pub kind_holds: Option<Arc<KindHolds>>,
    /// The locked doors, as the world says them after each tick, and the planner by each batch (#11442).
    pub locks: Arc<Locks>,
    /// Who came to a locked door that lets them not through: the door, since when and when last ([`Town::may_pass`]).
    turned_away: BTreeMap<Id, (Id, Micros, Micros)>,
    /// Those who came to one since the ladder last looked: it asks a way for each again, once.
    pub turned_back: BTreeSet<Id>,
}

impl Town {
    /// Everything on the open ground `ground`; openings are written by `doors`.
    pub fn new(tree: Tree, ground: Id, doors: Doors) -> Result<Town, String> {
        Town::new_on(tree, ground, doors, 1)
    }

    /// As [`Town::new`], assembled on at most `threads` threads ([`crate::ground::START_THREADS`] at a world's
    /// start): the same town.
    pub fn new_on(tree: Tree, ground: Id, doors: Doors, threads: usize) -> Result<Town, String> {
        Town::new_read(tree, ground, doors, threads, crate::links::WHOLE_BODY)
    }

    /// As [`Town::new`], each building read with the room check (`room`, #8412: [`Building::read_checked`]) or by
    /// its crossings' ends alone, whatever [`crate::links::WHOLE_BODY`] says; its buildings read again after a
    /// change, and its other sizes of body, are read the same way. For what must hold with the check on while
    /// worlds are read without it.
    pub fn new_reading(tree: Tree, ground: Id, doors: Doors, room: bool) -> Result<Town, String> {
        Town::new_read(tree, ground, doors, 1, room)
    }

    fn new_read(
        tree: Tree,
        ground: Id,
        doors: Doors,
        threads: usize,
        room: bool,
    ) -> Result<Town, String> {
        let versions = Versions::default();
        let (map, surfaces, buildings, basis, square_pieces) =
            Town::assemble_for(&tree, ground, &versions, Size::Standard, threads, room)?;
        let link_at = link_index(&buildings);
        let passages = passages_of(&buildings, ground);
        Ok(Town {
            tree,
            classes: BTreeMap::new(),
            body_classes: BTreeMap::new(),
            ground,
            entry: None,
            map,
            surfaces,
            buildings,
            link_at,
            passages,
            doors,
            turns: Some(Turns::new()),
            spots: Spots::new(),
            meter: None,
            spent: Cell::new(Spent::default()),
            lines: Vec::new(),
            scratches: vec![ClassScratch::default()],
            crossings: BTreeMap::new(),
            stood: Vec::new(),
            versions,
            basis,
            square_pieces,
            planned: BTreeMap::new(),
            planned_squares: BTreeMap::new(),
            stale: BTreeMap::new(),
            recut: Recut::default(),
            cut_here: Recut::default(),
            water: Water::default(),
            kind_holds: None,
            locks: Arc::default(),
            turned_away: BTreeMap::new(),
            turned_back: BTreeSet::new(),
        })
    }

    /// The tree and the ground as N9's spot tables read it, for a reader that is not a walker (E4's set-down, #2772).
    pub fn with_ground<T>(&mut self, f: impl FnOnce(&Tree, &mut dyn Ground) -> T) -> T {
        let Town {
            map,
            tree,
            buildings,
            ground,
            surfaces,
            passages,
            water,
            basis,
            ..
        } = self;
        let tree: &Tree = tree;
        let mut g = Grounds {
            walks: Walks::default(),
            tree,
            map: MapRef::Own(map),
            surfaces,
            buildings,
            ground: *ground,
            index: &basis.index,
            passages,
            door: None,
            mouths: true,
            water: Some(&*water),
        };
        f(tree, &mut g)
    }

    /// [`Town::with_ground`] with the ground of body class `size` beside it, when the town prepared that class (#8843):
    /// where a set-down sends a body of that class out of reach to stand. None for the standard class, whose ground is
    /// the first, or a class not prepared.
    pub fn with_grounds<T>(
        &mut self,
        size: Size,
        f: impl FnOnce(&Tree, &mut dyn Ground, Option<&dyn Ground>) -> T,
    ) -> T {
        let Town {
            map,
            tree,
            buildings,
            ground,
            surfaces,
            passages,
            water,
            classes,
            basis,
            ..
        } = self;
        let tree: &Tree = tree;
        let mut g = Grounds {
            walks: Walks::default(),
            tree,
            map: MapRef::Own(map),
            surfaces,
            buildings,
            ground: *ground,
            index: &basis.index,
            passages,
            door: None,
            mouths: true,
            water: Some(&*water),
        };
        let sized = classes
            .get_mut(&size)
            .filter(|_| size != Size::Standard)
            .map(|c| Grounds {
                walks: Walks::default(),
                tree,
                map: MapRef::Own(&mut c.map),
                surfaces: &c.surfaces,
                buildings: &c.buildings,
                ground: *ground,
                index: &basis.index,
                passages: &c.passages,
                door: None,
                mouths: true,
                water: None,
            });
        f(tree, &mut g, sized.as_ref().map(|s| s as &dyn Ground))
    }

    /// What [`Town::rebuild`] reads besides the tree, as the ground stands now.
    pub fn basis(&self) -> Basis {
        let mut basis = self.basis.clone();
        basis.classes = self
            .classes
            .iter()
            .map(|(&size, g)| (size, g.basis.clone()))
            .collect();
        basis
    }

    /// Each prepared class's route map and buildings, as the edit guard keeps them (#6285, `crate::edit::safety`).
    pub fn class_maps(&self) -> impl Iterator<Item = (Size, &Map, &[Building])> {
        self.classes
            .iter()
            .map(|(&size, g)| (size, &g.map, g.buildings.as_slice()))
    }

    /// Off-clock startup preparation, only for classes admitted by the configured catalogue.
    pub fn prepare_classes(&mut self, sizes: impl IntoIterator<Item = Size>) -> Result<(), String> {
        for size in sizes {
            if size != Size::Standard && !self.classes.contains_key(&size) {
                crate::commit::off_clock();
                let room = self.basis.room;
                let g = Self::assemble_for(&self.tree, self.ground, &self.versions, size, 1, room)?;
                self.classes.insert(size, Geometry::from(g, self.ground));
            }
        }
        Ok(())
    }

    /// Gives `body` the abilities `has` (`crate::routes`' masks, #3225): its routes, lines and crossings are a body's
    /// with them. The open ground's wet surfaces are cut the first time a body may wade or swim.
    pub fn allow(&mut self, body: Id, has: Mask) {
        self.water.abilities.insert(body, has);
        if has & (crate::routes::WADE | crate::routes::SWIM) != 0 && !self.water.built {
            self.water
                .cut(&self.map, self.ground, self.basis.open.terrain.as_ref());
        }
    }

    /// The surfaces a body of class `size` steps on while it stands on `ground` (#3225): its class's on dry ground,
    /// the open ground's wet surfaces otherwise (the standard class only).
    pub fn surfaces_on(
        &self,
        size: Size,
        ground: crate::gaits::Ground,
    ) -> Option<&BTreeMap<Id, Surface>> {
        match ground {
            crate::gaits::Ground::Dry => self.surfaces_for(size),
            g if size == Size::Standard => self.water.surfaces(g),
            _ => None,
        }
    }

    /// The open ground a standing body walks on, dry, and the height it stands at there (none: flat at 0), both shared:
    /// what a thing driven over it is judged by, off the clock too (#4932).
    pub fn open_ground(&self) -> Option<(Surface, Option<Arc<Terrain>>)> {
        Some((self.surfaces.get(&self.ground)?.clone(), self.basis.tops()))
    }

    /// [`View::ground_solids_near`], with no view.
    pub fn ground_solids_near(&self, bb: [i64; 4], skip: Id) -> Vec<crate::ground::scene::Solid> {
        self.basis.index.solids_near(bb, skip).cloned().collect()
    }

    /// [`Town::ground_solids_near`], each with the thing on the ground whose it is (#10182).
    pub fn boxes_near(
        &self,
        bb: [i64; 4],
        skip: Id,
    ) -> impl Iterator<Item = (Id, &crate::ground::scene::Solid)> {
        self.basis.index.boxes_near(bb, skip)
    }

    /// The boxes of each building whose part of the scene meets `bb` (as [`Town::boxes_near`]), of the buildings on the
    /// open ground alone (#12145).
    pub fn walls_near(&self, bb: [i64; 4]) -> impl Iterator<Item = &crate::ground::scene::Solid> {
        (self.buildings.iter()).flat_map(move |b| self.basis.index.boxes_of(b.thing, bb))
    }

    /// As [`View::deck_under`], in the town's own tree: for whoever asks of many things in one tick and has no view.
    pub fn deck_under(&self, thing: Id) -> Option<crate::ground::stands::Deck> {
        deck_in(
            &self.tree,
            self.ground,
            &self.basis.index,
            &self.surfaces,
            thing,
        )
    }

    pub fn surfaces_for(&self, size: Size) -> Option<&BTreeMap<Id, Surface>> {
        if size == Size::Standard {
            Some(&self.surfaces)
        } else {
            self.classes.get(&size).map(|g| &g.surfaces)
        }
    }

    pub fn size_of(&self, body: Id) -> Size {
        self.body_classes
            .get(&body)
            .copied()
            .unwrap_or(Size::Standard)
    }

    /// Whether `body` could walk from where it stands to `to` (µm, its node's frame), #5628: both points on dry ground
    /// of one part of the map for its size, the walkable area a walk's route is searched in ([`Map::may_reach`]), so
    /// a walk joins them. Ground a fence or a wall shuts off from where it stands is another part: false. Not a
    /// straight line: a body in a doorway may be stepped to a spot past the door's jamb, which a walk reaches round
    /// it. The world's step aside moves a still body only where this holds. Off the map (no dry ground within the
    /// edge's rounding at either point): false. So is a point with something too low over it for this body's head
    /// (#8145): the map is cut for a usual one.
    pub fn may_walk_to(&self, body: &Body, to: Vec3) -> bool {
        self.leads_to(body, to) && self.head_fits(body, node_of(body), to)
    }

    /// Whether the ground leads `body` to `to` of `node`, and only something too low there for its head keeps it off
    /// (#8145): one whose head is lower may go there.
    pub fn low_at(&self, body: &Body, node: Id, to: Vec3) -> bool {
        node == node_of(body) && self.leads_to(body, to) && !self.head_fits(body, node, to)
    }

    /// [`Town::may_walk_to`] by the map alone.
    fn leads_to(&self, body: &Body, to: Vec3) -> bool {
        let node = node_of(body);
        let Ok((map, ..)) = self.geometry(self.size_of(body.id)) else {
            return false;
        };
        let (Some(a), Some(b)) = (
            map.spot_near(node, body.pose.position, AT_EDGE),
            map.spot_near(node, to, AT_EDGE),
        ) else {
            return false;
        };
        map.may_reach(a.piece, b.piece)
    }

    /// Whether nothing hangs too low for `body`'s head over the point `to` of `node`'s dry ground (#8145).
    fn head_fits(&self, body: &Body, node: Id, to: Vec3) -> bool {
        let on = self.surfaces_for(self.size_of(body.id));
        on.and_then(|s| s.get(&node))
            .is_none_or(|s| s.check_headroom_at(body, to).is_ok())
    }

    /// Whether something hangs too low for `body`'s head, though not for a usual one's, within `about` µm of it (#8145).
    pub fn low_near(&self, body: &Body, about: i64) -> bool {
        let on = self.surfaces_for(self.size_of(body.id));
        node_of(body) == self.ground
            && (on.and_then(|s| s.get(&self.ground))).is_some_and(|s| low_about(s, body, about))
    }

    /// Where `body` is to stand to work at `to` of `node`: there, or, where that lies under the edge of something too
    /// low for its head, beside that edge, if it is no farther off than a walk's end may be
    /// ([`crate::orders::ARRIVED`], #8145).
    pub fn beside_low(&self, body: &Body, node: Id, to: Vec3) -> Vec3 {
        let on = self.surfaces_for(self.size_of(body.id));
        let Some(s) = on
            .and_then(|s| s.get(&node))
            .filter(|_| !self.head_fits(body, node, to))
        else {
            return to;
        };
        let at = |[x, z]: [i64; 2]| Vec3::new(x, to.y, z);
        let rings = s.low_over(body, [to.x, to.z, to.x, to.z]);
        let fits = |p: &[i64; 2]| self.may_walk_to(body, at(*p));
        super::under::out_from(&rings, [to.x, to.z], crate::orders::ARRIVED, fits).map_or(to, at)
    }

    /// Where a walk of `body` to the point `to` of floor `node` (µm, its frame) ends (#9184): dry ground there for its
    /// size, on the part of the map it stands on (a walk joins them, [`Map::may_reach`]; not asked of a body off the map,
    /// one in a seat) and clear of every doorway and stair, at the ground's own height. None otherwise. Lookups alone,
    /// no route search.
    pub fn walk_spot(&self, body: &Body, node: Id, to: Vec3) -> Option<Vec3> {
        let size = self.size_of(body.id);
        let (map, _, buildings, _) = self.geometry(size).ok()?;
        let passages = match size {
            Size::Standard => &self.passages,
            _ => &self.classes.get(&size)?.passages,
        };
        let start = map.spot_near(node_of(body), body.pose.position, AT_EDGE);
        let end = map.spot(node, to)?;
        let p = Vec3::new(end.at[0] * 1000, end.at[1] * 1000, end.at[2] * 1000);
        (start.is_none_or(|s| map.may_reach(s.piece, end.piece))
            && !in_passage_indexed(buildings, passages, self.ground, node, p, None)
            && self.head_fits(body, node, p))
        .then_some(p)
    }

    /// Whether a walk of `body` may end at `at` ([`Town::walk_spot`]) and the ground leads it straight from there to `to`
    /// (µm, the frame of the node it stands on), so that nothing solid stands on that place or between the two (#11932).
    pub fn leads_from(&self, body: &Body, at: Vec3, to: Vec3) -> bool {
        let node = node_of(body);
        let on = self.surfaces_for(self.size_of(body.id));
        self.walk_spot(body, node, at)
            .zip(on.and_then(|s| s.get(&node)))
            .and_then(|(p, s)| Some((s.land(body, p).ok()?, s)))
            .is_some_and(|(b, s)| s.leads_to(&b, [to.x, to.z]))
    }

    /// The thing whose solids stand in `body`'s way on the straight line from `at` to `to` (µm, the frame of the node it
    /// stands on), the one nearest `to`: on the open ground a thing that stands on it, on a floor what its building is
    /// made of or holds. None where no thing does (water, a slope).
    pub fn between(&self, body: &Body, at: Vec3, to: Vec3) -> Option<Id> {
        use crate::ground::scene::{Solid, carried, solids_of};
        let (node, size) = (node_of(body), self.size_of(body.id));
        let reach = size.radius_mm() * 1000;
        let mut met: Vec<(i64, Id)> = Vec::new();
        let mut look = |id: Id, s: &Solid| {
            if !crate::links::swept::clear(&[at, to], std::slice::from_ref(s), reach) {
                let c = (0..2).map(|i| s.ring.iter().map(|p| p[i]).sum::<i64>() / 4);
                let c: Vec<i64> = c.collect();
                let far = dist2_xz([c[0], c[1]], [to.x, to.z]);
                met.push((i64::try_from(far.isqrt()).unwrap_or(i64::MAX), id));
            }
        };
        if node == self.ground {
            let bb = [
                at.x.min(to.x) - reach,
                at.z.min(to.z) - reach,
                at.x.max(to.x) + reach,
                at.z.max(to.z) + reach,
            ];
            for (id, s) in self.basis.index.boxes_near(bb, body.id) {
                look(id, s);
            }
        } else {
            let (_, _, buildings, _) = self.geometry(size).ok()?;
            let of = buildings.iter().find(|b| b.floors.contains_key(&node))?;
            let (top, frame) = (self.tree.handle(of.thing)?, self.tree.handle(node)?);
            let mut stack = vec![top];
            while let Some(h) = stack.pop() {
                if h != top && carried(&self.tree, h) {
                    continue;
                }
                let mut own = Vec::new();
                if let (Some(n), Ok(x)) = (self.tree.node(h), xform_to(&self.tree, h, frame))
                    && solids_of(&self.tree, h, &x, &mut own).is_ok()
                {
                    own.iter().for_each(|s| look(n.id(), s));
                }
                stack.extend(self.tree.children(h).unwrap_or(&[]).iter().copied());
            }
        }
        met.into_iter().min().map(|(_, id)| id)
    }

    /// The floors a body of `size` walks on to from `floor` in steps alone, `floor` first, and the points where a way that
    /// can be crossed leads onto one of them from elsewhere (a ladder's end, a flight's), each with its floor, in that
    /// floor's frame (#9142). Lookups alone, no route search.
    pub fn ways_onto(&self, size: Size, floor: Id) -> (Vec<Id>, Vec<(Id, Vec3)>) {
        let mut floors = vec![floor];
        let Ok((_, _, buildings, _)) = self.geometry(size) else {
            return (floors, Vec::new());
        };
        let open = |l: &&crate::links::Link| l.blocked.is_none();
        let links = || buildings.iter().flat_map(|b| &b.links).filter(open);
        let ends = |l: &crate::links::Link| match &l.ends {
            [Some(a), Some(b)] => Some([(a.floor, a.middle()), (b.floor, b.middle())]),
            _ => None,
        };
        let mut next = 0;
        while let Some(&at) = floors.get(next) {
            for l in links().filter(|l| l.kind == Kind::Step) {
                let on = ends(l).map(|e| e.map(|(f, _)| f));
                if let Some(on) = on.filter(|on| on.contains(&at) && !on.contains(&self.ground)) {
                    for f in on {
                        if !floors.contains(&f) {
                            floors.push(f);
                        }
                    }
                }
            }
            next += 1;
        }
        let ways = links().filter_map(ends).filter_map(|[a, b]| {
            match (floors.contains(&a.0), floors.contains(&b.0)) {
                (true, false) => Some(a),
                (false, true) => Some(b),
                _ => None,
            }
        });
        let ways = ways.collect();
        (floors, ways)
    }

    /// [`View::in_passage_by`] for `body`'s size, asked of the town itself (#9248).
    pub fn in_passage_by(&self, body: &Body, node: Id, p: Vec3, more: i64) -> bool {
        let size = self.size_of(body.id);
        let Ok((_, _, buildings, _)) = self.geometry(size) else {
            return false;
        };
        let passages = match size {
            Size::Standard => &self.passages,
            _ => match self.classes.get(&size) {
                Some(class) => &class.passages,
                None => return false,
            },
        };
        in_passage_by(buildings, passages, self.ground, node, p, more)
    }

    /// Every way in or up that starts on the open ground, as lines there and how near each nobody stands, µm: what
    /// [`Town::in_passage_by`] asks for one point, for many at once (#9142). Within a doorway its whole width counts.
    pub fn passages_on_ground(&self) -> Vec<Passage> {
        let mut out = Vec::new();
        for &(bi, li) in self
            .passages
            .on
            .get(&self.ground)
            .map_or(&[][..], |v| &v[..])
        {
            let b = &self.buildings[bi as usize];
            let l = &b.links[li as usize];
            if l.kind == Kind::Step && l.nodes[0] == l.nodes[1] {
                continue;
            }
            let ends = l.ends.iter().flatten().filter(|e| e.floor == self.ground);
            out.extend(ends.map(|e| ([e.a, e.b], CLEARS.0)));
            let wide = match l.kind {
                Kind::Step => 0,
                _ => l.width / 2,
            };
            let at = |p: Vec3| b.place.point(p).unwrap_or(p);
            let line = l.line.windows(2).map(|s| [at(s[0]), at(s[1])]);
            out.extend(line.map(|s| (s, wide + CLEARS.1)));
        }
        out
    }

    /// Keep active followers the same distance from strangers as walkers. Memberships come from the live
    /// activity tree, not this map snapshot; a shared activity exempts only that pair. This changes controller
    /// inputs, never poses. The mover probes the proposed input before it is handed to the real controller.
    pub fn guard_followers(
        &mut self,
        controller: &Controller,
        followers: &BTreeSet<Id>,
        memberships: &BTreeMap<Id, BTreeSet<Id>>,
        controls: &mut [(Id, crate::controller::Driver, ControllerInput)],
        tick: Micros,
        places: (Option<&crate::setdown::SlotPoints>, Micros),
    ) -> Vec<(Id, Refusal)> {
        self.guard_followers_by(
            controller,
            followers,
            controls,
            tick,
            places,
            &|id, other| Self::follow_room(memberships, id, other),
        )
    }

    pub(crate) fn follow_room(
        memberships: &BTreeMap<Id, BTreeSet<Id>>,
        id: Id,
        other: Id,
    ) -> Option<i64> {
        let members = memberships
            .get(&id)
            .zip(memberships.get(&other))
            .is_some_and(|(a, b)| !a.is_disjoint(b));
        (!members).then_some(FOLLOW_ROOM)
    }

    /// #8844: where each body of `controller` is on the root's frame, for the follower guard: a body on the ground at
    /// its pose, a seated one where [`crate::setdown::body_on`] has it (its slot's point from the thing or, where the
    /// thing lists none, from the world's entries `points`), never its thing's origin. One whose place is not known (a
    /// thing it is on away on its own course, a balloon aloft; no point anywhere) is left out: it stops no follower,
    /// and it is never taken to be where it is not. Once per guard call, not per follower: each seated body's point is
    /// read once. With it, for one the world itself moves onto its floor, where that ends ([`Controller::landing`]).
    fn bodies_at(
        &self,
        controller: &Controller,
        (points, now): (Option<&crate::setdown::SlotPoints>, Micros),
    ) -> BTreeMap<Id, (Vec3, Option<Vec3>)> {
        let given = |thing: Id, slot: u64| points.and_then(|f| f(&self.tree, thing, slot));
        controller
            .ids()
            .filter_map(|id| {
                let b = controller.body(id)?;
                let frame = b.pose.frame;
                if crate::setdown::carried_away(&self.tree, frame, now) {
                    return None;
                }
                let local =
                    crate::setdown::body_on(&self.tree, frame, b.pose.position, &given, now)
                        .ok()?;
                let from = self.tree.handle(frame.node)?;
                let to_root = xform_to(&self.tree, from, self.tree.root()).ok()?;
                let lands = (controller.landing(id))
                    .filter(|(node, _)| frame.slot.is_none() && *node == frame.node)
                    .and_then(|(_, to)| to_root.point(to).ok());
                Some((id, (to_root.point(local).ok()?, lands)))
            })
            .collect()
    }

    pub(crate) fn guard_followers_by(
        &mut self,
        controller: &Controller,
        followers: &BTreeSet<Id>,
        controls: &mut [(Id, crate::controller::Driver, ControllerInput)],
        tick: Micros,
        places: (Option<&crate::setdown::SlotPoints>, Micros),
        room: &dyn Fn(Id, Id) -> Option<i64>,
    ) -> Vec<(Id, Refusal)> {
        let mut refused = Vec::new();
        // #8844: where each body is, on the root's frame, worked out once for every follower of this call.
        let mut at = None;
        for (id, _, input) in controls {
            if !followers.contains(id) || input.velocity == Vec3::ZERO {
                continue;
            }
            let at = at.get_or_insert_with(|| self.bodies_at(controller, places));
            match self.follower_input(controller, *id, input.velocity, room, tick, at) {
                Ok(v) => input.velocity = v,
                Err(r) => {
                    input.velocity = Vec3::ZERO;
                    refused.push((*id, r));
                }
            }
        }
        refused
    }

    /// The bodies on `body`'s level that a follower keeps clear of, in its frame, each with the room `room` gives it.
    fn near_follower(
        &self,
        controller: &Controller,
        body: &Body,
        room: &dyn Fn(Id, Id) -> Option<i64>,
        at: &BTreeMap<Id, (Vec3, Option<Vec3>)>,
    ) -> Result<Vec<(Vec3, i64)>, Refusal> {
        let bad = |s: String| refusal("follow.body-check", s);
        let frame = self
            .tree
            .handle(body.pose.frame.node)
            .ok_or_else(|| bad("no follower frame".into()))?;
        let to_root = xform_to(&self.tree, frame, self.tree.root()).map_err(&bad)?;
        let [w, x, y, z] = to_root.rot.parts();
        let inverse = if w == 0 {
            to_root.rot
        } else {
            Quat::new(w, -x, -y, -z).map_err(|e| bad(format!("{e:?}")))?
        };
        let mut near = Vec::new();
        for other in controller.ids().filter(|other| *other != body.id) {
            let Some(gap) = room(body.id, other) else {
                continue;
            };
            // #8844: a body whose place is not known ([`Town::bodies_at`]) is in no follower's way here.
            let Some(&(root, lands)) = at.get(&other) else {
                continue;
            };
            let here = |root: Vec3| {
                let relative = Vec3::new(
                    root.x - to_root.pos.x,
                    root.y - to_root.pos.y,
                    root.z - to_root.pos.z,
                );
                inverse.rotate(relative).map_err(|e| bad(format!("{e:?}")))
            };
            let mut p = here(root)?;
            // #12300: nothing stops the world's own move of it, so the whole way it has left is kept clear.
            if let Some(to) = lands {
                p = crate::spots::on_segment(body.pose.position, p, here(to)?);
            }
            if (p.y - body.pose.position.y).abs() < skills::route::LEVEL {
                near.push((p, gap));
            }
        }
        Ok(near)
    }

    /// #8776: whether a body stands in follower `id`'s straight way to `to` (its own frame), so that the guard above
    /// would stop it short: ahead of it, and nearer that way than `room` gives. A body beside or behind it is not.
    pub(crate) fn follower_way_held(
        &self,
        controller: &Controller,
        id: Id,
        to: Vec3,
        places: (Option<&crate::setdown::SlotPoints>, Micros),
        room: &dyn Fn(Id, Id) -> Option<i64>,
    ) -> Result<bool, Refusal> {
        let body = controller
            .body(id)
            .ok_or_else(|| refusal("follow.body-check", "no follower body"))?;
        let near =
            self.near_follower(controller, body, room, &self.bodies_at(controller, places))?;
        Ok(way_held(body.pose.position, to, &near))
    }

    fn follower_input(
        &mut self,
        controller: &Controller,
        id: Id,
        want: Vec3,
        room: &dyn Fn(Id, Id) -> Option<i64>,
        tick: Micros,
        at: &BTreeMap<Id, (Vec3, Option<Vec3>)>,
    ) -> Result<Vec3, Refusal> {
        let bad = |s: String| refusal("follow.body-check", s);
        let body = controller
            .body(id)
            .ok_or_else(|| bad("no follower body".into()))?;
        let near = self.near_follower(controller, body, room, at)?;
        let p = body.pose.position;
        let view = self.view_for(id)?;
        let surface = view
            .surface_of(body)
            .ok_or_else(|| bad("no follower surface".into()))?;
        for v in follower_steps(p, want, tick, &near) {
            let moved = Controller::probe(surface, body, walk([v.x, v.z]), tick, 0)?;
            let actual = Vec3::new(
                (moved.pose.position.x - p.x) * 1_000_000 / tick.max(1),
                0,
                (moved.pose.position.z - p.z) * 1_000_000 / tick.max(1),
            );
            if (v == Vec3::ZERO || actual != Vec3::ZERO)
                && follower_bound(p, actual, tick, &near, 0) == actual
            {
                return Ok(v);
            }
        }
        Ok(Vec3::ZERO)
    }

    /// Whether `body` walks from where it stands to `to` in a straight line on its own surface for its size (#5711):
    /// the controller's dry run of that walk ends within [`STRAIGHT_WITHIN`] of `to`, so no wall, fence or edge of
    /// its ground lies on the way. Dry ground only; false with no surface.
    pub fn walks_straight(&self, body: &Body, to: Vec3) -> bool {
        self.walks_within(body, to, STRAIGHT_WITHIN)
    }

    /// As [`Town::walks_straight`], ending within `near` µm of `to`.
    pub fn walks_within(&self, body: &Body, to: Vec3, near: i64) -> bool {
        let Some(s) = self
            .surfaces_for(self.size_of(body.id))
            .and_then(|s| s.get(&node_of(body)))
        else {
            return false;
        };
        let p = body.pose.position;
        // In one second, at the velocity that is the whole way: the controller's dry run, moving nothing.
        Controller::probe(s, body, walk([to.x - p.x, to.z - p.z]), 1_000_000, 0).is_ok_and(|b| {
            dist2_xz([b.pose.position.x, b.pose.position.z], [to.x, to.z]) <= sq(near)
        })
    }

    /// A successful class change invalidates that body's line; refused changes never call this.
    pub fn set_class(&mut self, body: Id, size: Size) {
        if size == Size::Standard {
            self.body_classes.remove(&body);
        } else {
            self.body_classes.insert(body, size);
        }
        self.lines.retain(|(id, _)| *id != body);
        self.planned.remove(&body);
        self.turned_away.remove(&body);
        self.planned_squares.remove(&body);
    }

    fn keep_scratches(&mut self) {
        for s in &mut self.scratches {
            self.map.keep(&mut s.standard);
            for (size, scratch) in &mut s.other {
                if let Some(g) = self.classes.get_mut(size) {
                    g.map.keep(scratch);
                }
            }
        }
    }

    /// The ground `body`'s last plan crossed, each node with its version then.
    pub fn planned_on(&self, body: Id) -> &[(Id, u64)] {
        self.planned.get(&body).map_or(&[], Vec::as_slice)
    }

    /// The corner `body`'s line aims at next: the node it was searched on and x and z there, µm (read only).
    pub fn next_corner(&self, body: Id) -> Option<(Id, [i64; 2])> {
        self.next_corner_toward(body).map(|(node, c, _)| (node, c))
    }

    /// [`Town::next_corner`] with the leg's end the line goes toward, x and z µm in the same node's frame: what C21's
    /// stall watch measures a walk's progress against (a route with crossings has a leg's end short of its goal).
    /// `None` for the leg's end of a line forgotten on a planner's thread (`Lines::forget`: aimed at no point), whose
    /// kept corner is still given.
    pub fn next_corner_toward(&self, body: Id) -> Option<(Id, [i64; 2], Option<[i64; 2]>)> {
        let i = self.lines.binary_search_by_key(&body, |e| e.0).ok()?;
        let l = &self.lines[i].1;
        let to = (l.to.x != i64::MIN).then_some([l.to.x, l.to.z]);
        Some((l.node, *l.points.get(l.next)?, to))
    }

    /// Every corner `body`'s line still goes by, in order, and its leg's end last, x and z µm in that node's frame (read
    /// only).
    pub fn corners_left(&self, body: Id) -> Option<(Id, Vec<[i64; 2]>)> {
        let i = self.lines.binary_search_by_key(&body, |e| e.0).ok()?;
        let l = &self.lines[i].1;
        let mut left = l.points.get(l.next..)?.to_vec();
        let (last, to) = (left.last()?, [l.to.x, l.to.z]);
        if l.to.x != i64::MIN && *last != to {
            left.push(to);
        }
        Some((l.node, left))
    }

    /// How far `body`, standing at `here`, has still to walk to its line's end, µm: by every corner of the line and on
    /// by the route it was taken from, with that node and that end (x and z µm). None without a line.
    pub fn way_left(&self, body: Id, here: [i64; 2]) -> Option<(Id, [i64; 2], i64)> {
        let i = self.lines.binary_search_by_key(&body, |e| e.0).ok()?;
        let l = &self.lines[i].1;
        Some((l.node, [l.to.x, l.to.z], l.left(here)?))
    }

    fn geometry(&self, size: Size) -> Result<GeometryRead<'_>, Refusal> {
        if size == Size::Standard {
            Ok((&self.map, &self.surfaces, &self.buildings, &self.link_at))
        } else {
            self.classes
                .get(&size)
                .map(|g| (&g.map, &g.surfaces, g.buildings.as_slice(), &g.link_at))
                .ok_or_else(|| refusal("body-class-unprepared", "no prepared geometry"))
        }
    }

    /// A copy of this town for a planner (K18b, #3175): built again from a frozen copy of the tree, with its own map
    /// and spot tables, and a door writer of its own (the planner never opens a door).
    pub fn copy(&self) -> Result<Town, String> {
        let d = &self.doors;
        let mut copy = Town::new(
            self.tree.frozen(),
            self.ground,
            Doors::new(d.header.clone(), d.rules.clone(), d.next),
        )?;
        copy.prepare_classes(self.classes.keys().copied())?;
        copy.body_classes.clone_from(&self.body_classes);
        copy.entry = self.entry;
        Ok(copy)
    }

    /// A copy of this town by memory copy, as it stands (#3743): the edit checker's own town, seeded at boot from the
    /// town the boot already built instead of assembled again. Its ground, classes and versions are this town's;
    /// its tree is a frozen copy and its door writer its own. No walker, line, plan or spot table is copied.
    pub fn duplicate(&self) -> Town {
        let d = &self.doors;
        Town {
            tree: self.tree.frozen(),
            classes: self.classes.clone(),
            body_classes: self.body_classes.clone(),
            ground: self.ground,
            entry: self.entry,
            map: self.map.clone(),
            surfaces: self.surfaces.clone(),
            buildings: self.buildings.clone(),
            link_at: self.link_at.clone(),
            passages: self.passages.clone(),
            doors: Doors::new(d.header.clone(), d.rules.clone(), d.next),
            turns: Some(Turns::new()),
            spots: Spots::new(),
            meter: None,
            spent: Cell::new(Spent::default()),
            lines: Vec::new(),
            scratches: vec![ClassScratch::default()],
            crossings: BTreeMap::new(),
            stood: Vec::new(),
            versions: self.versions.clone(),
            basis: self.basis.clone(),
            square_pieces: self.square_pieces.clone(),
            planned: BTreeMap::new(),
            planned_squares: BTreeMap::new(),
            stale: BTreeMap::new(),
            recut: Recut::default(),
            cut_here: Recut::default(),
            water: Water::default(),
            kind_holds: None,
            locks: Arc::default(),
            turned_away: BTreeMap::new(),
            turned_back: BTreeSet::new(),
        }
    }

    /// A town on `tree` and its planner's copy (K18b, #3175), with the ground assembled once (#3672): the planner
    /// gets a clone of the assembled ground instead of a second assembly. Equal to [`Town::new`] then
    /// [`Town::copy`]: assembly reads only the tree, the ground and fresh versions, all the same for both.
    /// Assembled on at most `threads` threads (a world's start-up: [`crate::ground::START_THREADS`]).
    pub fn with_planner_on(
        tree: Tree,
        ground: Id,
        doors: Doors,
        threads: usize,
    ) -> Result<(Town, Town), String> {
        let frozen = tree.frozen();
        let planner_doors = Doors::new(doors.header.clone(), doors.rules.clone(), doors.next);
        let town = Town::new_on(tree, ground, doors, threads)?;
        let (map, surfaces, buildings, basis, square_pieces) = (
            town.map.clone(),
            town.surfaces.clone(),
            town.buildings.clone(),
            town.basis.clone(),
            town.square_pieces.clone(),
        );
        let link_at = town.link_at.clone();
        let passages = town.passages.clone();
        let planner = Town {
            tree: frozen,
            classes: BTreeMap::new(),
            body_classes: BTreeMap::new(),
            ground,
            entry: None,
            map,
            surfaces,
            buildings,
            link_at,
            passages,
            doors: planner_doors,
            turns: Some(Turns::new()),
            spots: Spots::new(),
            meter: None,
            spent: Cell::new(Spent::default()),
            lines: Vec::new(),
            scratches: vec![ClassScratch::default()],
            crossings: BTreeMap::new(),
            stood: Vec::new(),
            versions: Versions::default(),
            basis,
            square_pieces,
            planned: BTreeMap::new(),
            planned_squares: BTreeMap::new(),
            stale: BTreeMap::new(),
            recut: Recut::default(),
            cut_here: Recut::default(),
            water: Water::default(),
            kind_holds: None,
            locks: Arc::default(),
            turned_away: BTreeMap::new(),
            turned_back: BTreeSet::new(),
        };
        Ok((town, planner))
    }

    /// As [`Town::with_planner_on`], with each body class in `sizes` prepared too ([`Town::prepare_classes`]) for a
    /// world's start (S12, 0.133): every class's ground is cut once, beside the standard one and each on at most
    /// `threads` threads, and the planner gets a copy, as it gets the standard class's. The same towns as preparing each
    /// alone, one class at a time on one thread.
    pub fn with_planner_classes_on(
        tree: Tree,
        ground: Id,
        doors: Doors,
        threads: usize,
        sizes: impl IntoIterator<Item = Size>,
    ) -> Result<(Town, Town), String> {
        let wanted: std::collections::BTreeSet<Size> =
            sizes.into_iter().filter(|&s| s != Size::Standard).collect();
        // The calling thread is checked, as [`Town::prepare_classes`] checks it: never on the clock.
        if !wanted.is_empty() {
            crate::commit::off_clock();
        }
        let (copy, versions) = (tree.frozen(), Versions::default());
        let room = crate::links::WHOLE_BODY;
        let (towns, classes) = std::thread::scope(|s| {
            let jobs: Vec<_> = wanted
                .iter()
                .map(|&size| {
                    let (copy, versions) = (&copy, &versions);
                    let job = crate::threads::part(s, move || {
                        crate::commit::off_clock();
                        Self::assemble_for(copy, ground, versions, size, threads, room)
                    });
                    (size, job)
                })
                .collect();
            let towns = Town::with_planner_on(tree, ground, doors, threads);
            let classes: Vec<_> = jobs
                .into_iter()
                .map(|(size, job)| (size, job.join()))
                .collect();
            (towns, classes)
        });
        let (mut town, mut planner) = towns?;
        for (size, g) in classes {
            let g = Geometry::from(g?, ground);
            planner.classes.insert(size, g.clone());
            town.classes.insert(size, g);
        }
        Ok((town, planner))
    }

    /// The line from where `body` stands toward `to` on its node ([`View::search`], the planning call): the planner's
    /// (K18b, #3175), not the clock's.
    pub fn line(&mut self, body: &Body, to: Vec3) -> Result<Line, Refusal> {
        self.view_for(body.id)?.search(body, to)
    }

    /// `body` as it stands at `at` of floor `node` (µm, that floor's frame), wherever it is now. None where no ground is.
    pub fn stood_at(&self, body: &Body, (node, at): (Id, Vec3)) -> Option<Body> {
        let on = self.surfaces_for(self.size_of(body.id))?.get(&node)?;
        let frame = Frame { node, slot: None };
        let mut there = on.place(body.id, frame, at, body.pose.orientation).ok()?;
        there.height_mm = body.height_mm;
        Some(there)
    }

    /// The frame on the open ground of the building that holds the floor `node`.
    fn frame_of(&self, node: Id) -> Option<crate::ground::scene::Xform> {
        self.buildings
            .iter()
            .find(|b| b.floors.contains_key(&node))
            .map(|b| b.place)
    }

    /// What a walker's near query needs to see across nodes (#6719): the tree and which nodes are walked surfaces.
    pub fn across(&self) -> crate::host::Across<'_> {
        crate::host::Across {
            tree: &self.tree,
            surfaces: &self.surfaces,
        }
    }

    /// The town as the host's questions read it in a tick: the map shared, a route search's scratch behind a cell
    /// (what it finds is cached), the rest shared.
    pub fn view(&mut self) -> View<'_> {
        self.view_for_size(Size::Standard)
            .expect("standard geometry is always prepared")
    }
    pub fn view_for(&mut self, body: Id) -> Result<View<'_>, Refusal> {
        self.view_for_size(self.size_of(body))
    }
    pub fn view_for_size(&mut self, size: Size) -> Result<View<'_>, Refusal> {
        let split = self.split(1);
        split.shared.view_for(
            size,
            &mut split.scratches[0],
            Lines::All(split.lines),
            split.spent,
        )
    }

    /// The town split for `workers` threads asking its questions side by side (N17b, #3255): the parts every thread
    /// reads, one route search scratch each, and the walkers' lines and the costs, which the caller hands out. What
    /// the scratches found since the last split joins the map's caches first.
    pub fn split(&mut self, workers: usize) -> Split<'_> {
        self.keep_scratches();
        let workers = workers.max(1);
        if self.scratches.len() < workers {
            self.scratches.resize_with(workers, ClassScratch::default);
        }
        Split {
            shared: Shared {
                tree: &self.tree,
                classes: &self.classes,
                map: &self.map,
                surfaces: &self.surfaces,
                buildings: &self.buildings,
                link_at: &self.link_at,
                passages: &self.passages,
                turns: self.turns.as_ref(),
                meter: self.meter,
                ground: self.ground,
                entry: self.entry,
                water: &self.water,
                index: &self.basis.index,
                locks: &self.locks,
            },
            scratches: &mut self.scratches[..workers],
            lines: &mut self.lines,
            spent: &self.spent,
        }
    }
}

/// The town split for threads ([`Town::split`]).
pub struct Split<'a> {
    pub shared: Shared<'a>,
    pub scratches: &'a mut [ClassScratch],
    /// Each walker's line of corners, by walker: a thread's view needs those of the walkers it steps.
    pub lines: &'a mut Vec<(Id, Line)>,
    pub spent: &'a Cell<Spent>,
}

/// The parts of the town every thread reads in a tick, never writes.
#[derive(Clone, Copy)]
pub struct Shared<'a> {
    pub tree: &'a Tree,
    classes: &'a BTreeMap<Size, Geometry>,
    map: &'a Map,
    surfaces: &'a BTreeMap<Id, Surface>,
    buildings: &'a [Building],
    link_at: &'a BTreeMap<Id, (usize, usize)>,
    passages: &'a Passages,
    turns: Option<&'a Turns>,
    meter: Option<fn() -> u64>,
    ground: Id,
    entry: Option<(Id, Vec3)>,
    water: &'a Water,
    index: &'a Index,
    locks: &'a Arc<Locks>,
}

impl crate::mover::Floors for Shared<'_> {
    fn for_build(&self, build: replica::kinds::sizes::Build) -> Option<&BTreeMap<Id, Surface>> {
        if build.size == Size::Standard {
            Some(self.surfaces)
        } else {
            self.classes.get(&build.size).map(|g| &g.surfaces)
        }
    }

    fn wet(&self, node: Id, at: Vec3) -> bool {
        wet_on(self.map, node, at)
    }

    fn sealed(&self, node: Id, at: Vec3, build: replica::kinds::sizes::Build) -> bool {
        let map = if build.size == Size::Standard {
            Some(self.map)
        } else {
            self.classes.get(&build.size).map(|g| &g.map)
        };
        map.is_some_and(|m| sealed_on(m, self.entry, node, at))
    }
}
impl crate::mover::Floors for Town {
    fn for_build(&self, build: replica::kinds::sizes::Build) -> Option<&BTreeMap<Id, Surface>> {
        self.surfaces_for(build.size)
    }

    fn wet(&self, node: Id, at: Vec3) -> bool {
        wet_on(&self.map, node, at)
    }

    fn sealed(&self, node: Id, at: Vec3, build: replica::kinds::sizes::Build) -> bool {
        self.geometry(build.size)
            .is_ok_and(|(m, ..)| sealed_on(m, self.entry, node, at))
    }
}

/// The deck `thing`, a child of the open ground `ground` in `tree`, stands on, of those in `surfaces`: the land, read
/// already, is asked first, and nearly everything stands on it.
fn deck_in(
    tree: &Tree,
    ground: Id,
    index: &Index,
    surfaces: &BTreeMap<Id, Surface>,
    thing: Id,
) -> Option<crate::ground::stands::Deck> {
    let land = |x, z| index.land_at(x, z);
    if crate::ground::stands::on_land(tree, ground, thing, land) {
        return None;
    }
    crate::ground::stands::deck_among(tree, ground, thing, surfaces.keys().copied())
}

/// Whether `at` on `node` lies on dry ground of `map` (one body size's) that no walk from the world's `entry` reaches
/// ([`Map::may_reach`]): ground sealed off from the main ground. False with no entry, with no dry ground at the entry
/// or at `at` on this map: never sealed when unknown.
fn sealed_on(map: &Map, entry: Option<(Id, Vec3)>, node: Id, at: Vec3) -> bool {
    let Some(main) = entry.and_then(|(n, p)| map.spot_near(n, p, AT_EDGE)) else {
        return false;
    };
    map.spot_near(node, at, AT_EDGE)
        .is_some_and(|s| !map.may_reach(main.piece, s.piece))
}

/// Whether `at` on `node` lies on a wet piece of the map: water or wading ground (E11d).
fn wet_on(map: &Map, node: Id, at: Vec3) -> bool {
    map.spot_for(node, at, crate::routes::WADE | crate::routes::SWIM)
        .is_some_and(|s| map.piece(s.piece).ground != crate::gaits::Ground::Dry)
}

impl<'a> Shared<'a> {
    /// A link taken in turns as the walk reads it ([`Town::read_link`]): a form's walk reads it so too (#7273).
    pub fn read_link(&self, link: Id) -> Option<Seen> {
        link_seen(self.turns, self.link_at, self.buildings, self.tree, link)
    }

    /// The town as one thread's questions read it: its own scratch, the lines of the walkers it steps, and the costs
    /// it counts.
    pub fn view<'b>(
        &self,
        scratch: &'b mut ClassScratch,
        lines: Lines<'b>,
        spent: &'b Cell<Spent>,
    ) -> View<'b>
    where
        'a: 'b,
    {
        self.view_for(Size::Standard, scratch, lines, spent)
            .expect("standard geometry")
    }
    pub fn view_for<'b>(
        &self,
        size: Size,
        scratch: &'b mut ClassScratch,
        lines: Lines<'b>,
        spent: &'b Cell<Spent>,
    ) -> Result<View<'b>, Refusal>
    where
        'a: 'b,
    {
        let (map, surfaces, buildings, link_at, passages, scratch) = if size == Size::Standard {
            (
                self.map,
                self.surfaces,
                self.buildings,
                self.link_at,
                self.passages,
                &mut scratch.standard,
            )
        } else {
            let g = self
                .classes
                .get(&size)
                .ok_or_else(|| refusal("body-class-unprepared", "no prepared geometry"))?;
            (
                &g.map,
                &g.surfaces,
                g.buildings.as_slice(),
                &g.link_at,
                &g.passages,
                scratch.other.entry(size).or_default(),
            )
        };
        Ok(View {
            tree: self.tree,
            map,
            scratch: RefCell::new(scratch),
            surfaces,
            buildings,
            link_at,
            passages,
            turns: self.turns,
            meter: self.meter,
            spent,
            lines: RefCell::new(lines),
            ground: self.ground,
            entry: self.entry,
            water: (size == Size::Standard).then_some(self.water),
            index: self.index,
            locks: self.locks,
        })
    }
}

/// Walkers' lines of corners as one view holds them, in walker order (N17b): all of them, or a thread's run of them
/// and the lines it found for walkers that had none (joined to the rest after the tick's skills).
pub enum Lines<'a> {
    All(&'a mut Vec<(Id, Line)>),
    Part(&'a mut [(Id, Line)], &'a mut Vec<(Id, Line)>),
}

impl Lines<'_> {
    fn get_mut(&mut self, id: Id) -> Option<&mut Line> {
        match self {
            Lines::All(v) => match v.binary_search_by_key(&id, |e| e.0) {
                Ok(i) => Some(&mut v[i].1),
                Err(_) => None,
            },
            Lines::Part(kept, new) => match kept.binary_search_by_key(&id, |e| e.0) {
                Ok(i) => Some(&mut kept[i].1),
                Err(_) => new.iter_mut().find(|e| e.0 == id).map(|e| &mut e.1),
            },
        }
    }

    fn insert(&mut self, id: Id, l: Line) {
        match self {
            Lines::All(v) => match v.binary_search_by_key(&id, |e| e.0) {
                Ok(i) => v[i].1 = l,
                Err(i) => v.insert(i, (id, l)),
            },
            Lines::Part(kept, new) => match kept.binary_search_by_key(&id, |e| e.0) {
                Ok(i) => kept[i].1 = l,
                Err(_) => match new.iter_mut().find(|e| e.0 == id) {
                    Some(e) => e.1 = l,
                    None => new.push((id, l)),
                },
            },
        }
    }

    /// Forgets `id`'s line (K18b): its next corner is asked for as a new line's. A thread's run cannot take an entry
    /// out of its kept part, so that line is left aimed at no point a walk asks for, which reads as none. So is a
    /// line whose walker was refused a stretch past an edge (#5650) or led round anew (#8555): the line found next
    /// reads that.
    fn forget(&mut self, id: Id) {
        let nowhere = Vec3::new(i64::MIN, i64::MIN, i64::MIN);
        match self {
            Lines::All(v) => {
                if let Ok(i) = v.binary_search_by_key(&id, |e| e.0) {
                    if v[i].1.refused.is_some() || v[i].1.again.is_some() {
                        // Kept for what it remembers alone: no corner of it is given ([`Town::next_corner`]).
                        v[i].1.to = nowhere;
                        v[i].1.points.clear();
                    } else {
                        v.remove(i);
                    }
                }
            }
            Lines::Part(kept, new) => {
                if let Ok(i) = kept.binary_search_by_key(&id, |e| e.0) {
                    kept[i].1.to = nowhere;
                    kept[i].1.points.clear();
                }
                new.retain(|e| e.0 != id);
            }
        }
    }
}

/// The town as the walk skill's questions read it ([`Town::view`], [`Shared::view`]).
pub struct View<'a> {
    pub tree: &'a Tree,
    map: &'a Map,
    scratch: RefCell<&'a mut Scratch>,
    surfaces: &'a BTreeMap<Id, Surface>,
    buildings: &'a [Building],
    link_at: &'a BTreeMap<Id, (usize, usize)>,
    passages: &'a Passages,
    turns: Option<&'a Turns>,
    meter: Option<fn() -> u64>,
    spent: &'a Cell<Spent>,
    lines: RefCell<Lines<'a>>,
    ground: Id,
    entry: Option<(Id, Vec3)>,
    /// Who may wade or swim and who stands in the water (#3225); none for a class that never leaves dry ground.
    water: Option<&'a Water>,
    locks: &'a Arc<Locks>,
    /// The open ground's scene by child.
    index: &'a Index,
}

/// A corner is reached within this, µm.
pub const AT_CORNER: i64 = 100_000;
/// A line's corner is aimed at this far out from its turn, µm (#3473): twice [`AT_CORNER`], so the walker, turning
/// within [`AT_CORNER`] of it for the next corner, is on the outer side of the edge it went round.
pub const ROUND: i64 = 2 * AT_CORNER;
/// A walker pushed further than this off the stretch of its line it walks is searched for again, µm.
pub const OFF_LINE: i64 = 1_000_000;
/// A straight walk to the next corner is checked once in this many of a walker's corner calls (a second at 20 ticks
/// a second); each walker's first check is staggered by its id.
pub const CHECK: u32 = 20;
/// Whether a walker still goes round what lies there as it should is asked once in this many of its corner calls.
const LEAVE: u32 = 4;
/// How far a step aside past somebody goes at most, µm: twice the range of a push, and a little.
const ASIDE: i64 = 2_500_000;
/// How near the points asked for a walk of [`View::walks`] must land and end, µm: a walk up or down a slope covers a
/// little less level ground than it was sent.
const ON_POINT: i64 = 5_000;

/// A walker's line of corners toward `to` on `node` (#3167): where the body stood when it was searched for, then
/// the corners, x and z µm. It ends at `to` (`whole`), or where the route leaves the piece the search began on.
#[derive(Clone, Debug)]
pub struct Line {
    node: Id,
    to: Vec3,
    points: Vec<[i64; 2]>,
    /// The corner aimed at: an index into `points`, from 1.
    next: usize,
    whole: bool,
    /// The way on from its last point to `to`, by the route's own length, µm: none for a `whole` line.
    beyond: i64,
    /// Corner calls until the next straight-walk check.
    check: u32,
    /// Its straight stretch past the edge of the piece it was searched on, where it has one with another way.
    past: Option<Box<Past>>,
    /// A straight stretch past an edge its walker was refused ([`Past::stretch`]): a line that offers it again goes
    /// by the next piece's own line ([`Line::reroute`]).
    refused: Option<[[i64; 2]; 2]>,
    /// Those of its points that only lead it round something lying there ([`View::round_lying`], #8555). No edge is
    /// there: such a point is left as soon as the straight way on has no more underfoot than the way by it, so one
    /// another body stands beside holds nobody up.
    led: Vec<[i64; 2]>,
    /// The end toward which its walker, pushed aside, was led round what lies there anew ([`View::led_astray`]): once
    /// for each end, kept from line to line. Led back each time, one pushed by a body that stays never got past it.
    again: Option<Vec3>,
}

/// A line's straight stretch past the edge of the piece it was searched on (#5650): from the edge to the next portal
/// the route crosses, or the goal. The route search works out no way across the next piece, so nothing says a body
/// can walk this stretch; a walker refused on it and searched for again from the first piece would be given it
/// again, and go to and fro between the edge and what stands in the way until its order ends.
#[derive(Clone, Debug)]
struct Past {
    /// The stretch's far end: an index into the line's points.
    at: usize,
    /// The stretch as the route gave it: the edge's point, then where the route aims at the next portal (#6145) or the
    /// goal, x and z mm.
    stretch: [[i64; 2]; 2],
    /// The line with the stretch replaced by the next piece's own line between its ends, its corners moved out as
    /// [`View::round`] moves them.
    by_route: Vec<[i64; 2]>,
}

/// The planner's side of a tick's corners (K18b, #3175): what it found for the last tick's asks, by walker (the leg's
/// end asked, and the line or the search's refusal), and the walkers that ask it for one in this tick (the body as it
/// stood, and the leg's end).
pub struct Plans<'a> {
    pub found: &'a Found,
    pub asked: &'a RefCell<Vec<(Body, Vec3)>>,
}

/// The planner's lines by walker: the leg's end asked, and the line or the search's refusal.
pub type Found = BTreeMap<Id, (Vec3, Result<Line, Refusal>)>;

impl Line {
    /// Its points in order, where it begins first (µm, its node's frame, at the height of its end).
    pub fn corners(&self) -> Vec<Vec3> {
        let at = |&[x, z]: &[i64; 2]| Vec3::new(x, self.to.y, z);
        self.points.iter().map(at).collect()
    }

    /// A line for `body` toward `to` through `points` (the first where it stands), aiming at the second. Its first
    /// check is a whole period away, plus a share of one by id, so checks spread over ticks.
    fn new(body: &Body, to: Vec3, points: Vec<[i64; 2]>, whole: bool) -> Line {
        Line {
            node: node_of(body),
            to,
            points,
            next: 1,
            whole,
            beyond: 0,
            check: CHECK + (body.id.counter() % u64::from(CHECK)) as u32,
            past: None,
            refused: None,
            led: Vec::new(),
            again: None,
        }
    }

    /// The way left from `p`, µm: by its corners still ahead, and on by the route to `to`. None of one kept for what it
    /// remembers alone.
    fn left(&self, p: [i64; 2]) -> Option<i64> {
        let ahead = self.points.get(self.next..).filter(|a| !a.is_empty())?;
        let d = |a: &[i64; 2], b: &[i64; 2]| i64::try_from(dist2_xz(*a, *b).isqrt()).ok();
        std::iter::once(&p)
            .chain(ahead)
            .zip(ahead)
            .try_fold(self.beyond, |sum, (a, b)| sum.checked_add(d(a, b)?))
    }

    /// With the way on from its last point as a route `length` mm long from its first gives it, unless it is whole.
    fn on_by(mut self, length: u64) -> Line {
        if !self.whole
            && let Some(points) = self.points.first().and_then(|&p| self.left(p))
        {
            let all = i64::try_from(length).unwrap_or(i64::MAX);
            self.beyond = all.saturating_mul(1000).saturating_sub(points).max(0);
        }
        self
    }

    /// Takes the next piece's own line in place of its straight stretch past the edge, when that stretch is the one
    /// its walker was `refused` (#5650), and remembers the refusal, so a later line that offers the stretch is
    /// carried round it too. Whether it did.
    fn reroute(&mut self, refused: [[i64; 2]; 2]) -> bool {
        let Some(past) = self.past.take_if(|past| past.stretch == refused) else {
            return false;
        };
        self.points = past.by_route;
        self.refused = Some(refused);
        true
    }

    /// Whether `to` is a step aside for its walker at `p`: near, and not where this line leads, whose end it has not
    /// reached. A line kept for what it remembers alone leads nowhere ([`Lines::forget`]).
    fn steps_aside(&self, p: [i64; 2], to: Vec3) -> bool {
        !self.points.is_empty()
            && self.to != to
            && dist2_xz(p, [to.x, to.z]) <= sq(ASIDE)
            && dist2_xz(p, [self.to.x, self.to.z]) > sq(AT_CORNER)
    }

    /// Moves on past the corners `p` has reached or gone past. Why the line no longer serves, if it does not: `p` is
    /// more than [`OFF_LINE`] off the stretch it walks ([`Why::Off`]), or it has reached the end of a line that stops
    /// short of `to` ([`Why::End`]).
    fn follow(&mut self, p: [i64; 2]) -> Option<Why> {
        loop {
            let (a, c) = (self.points[self.next - 1], self.points[self.next]);
            let past = (p[0] - c[0]) as i128 * (c[0] - a[0]) as i128
                + (p[1] - c[1]) as i128 * (c[1] - a[1]) as i128
                > 0;
            if dist2_xz(p, c) > sq(AT_CORNER) && !past {
                return (dist2_xz(p, nearest_on(p, a, c)) > sq(OFF_LINE)).then_some(Why::Off);
            }
            if self.next + 1 == self.points.len() {
                // The last corner: `to` is aimed at until the walk arrives; a piece's end is searched on from.
                return (!self.whole).then_some(Why::End);
            }
            self.next += 1;
        }
    }
}

/// Why a walker's line is searched for again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Why {
    New,
    Off,
    End,
    Blocked,
}

/// A unit length for directions (x and z), in millionths.
const UNIT: i128 = 1_000_000;

/// The way out from the turn at `c` on the line `a`-`c`-`n` (x and z, [`UNIT`] long): away from the inside of the
/// turn, where the edge it goes round lies. `None` where the line goes on straight or doubles back.
fn outward(a: [i64; 2], c: [i64; 2], n: [i64; 2]) -> Option<[i128; 2]> {
    let unit = |v: [i128; 2]| {
        let l = (v[0] * v[0] + v[1] * v[1]).isqrt();
        (l > 0).then(|| [v[0] * UNIT / l, v[1] * UNIT / l])
    };
    let i = unit([i128::from(c[0] - a[0]), i128::from(c[1] - a[1])])?;
    let o = unit([i128::from(n[0] - c[0]), i128::from(n[1] - c[1])])?;
    let v = [i[0] - o[0], i[1] - o[1]];
    // Under a thousandth of a radian of turn, or a full turn back: no side to move out to.
    let (l2, tiny) = (v[0] * v[0] + v[1] * v[1], (UNIT / 1_000).pow(2));
    if l2 < tiny || l2 > 4 * UNIT * UNIT - tiny {
        return None;
    }
    unit(v)
}

fn sq(v: i64) -> i128 {
    i128::from(v) * i128::from(v)
}

fn dist2_xz(a: [i64; 2], b: [i64; 2]) -> i128 {
    sq(a[0] - b[0]) + sq(a[1] - b[1])
}

/// The point of the segment `a`-`c` nearest `p` (x and z).
pub(super) fn nearest_on(p: [i64; 2], a: [i64; 2], c: [i64; 2]) -> [i64; 2] {
    let e = [i128::from(c[0] - a[0]), i128::from(c[1] - a[1])];
    let l2 = e[0] * e[0] + e[1] * e[1];
    if l2 == 0 {
        return a;
    }
    let t = (i128::from(p[0] - a[0]) * e[0] + i128::from(p[1] - a[1]) * e[1]).clamp(0, l2);
    [a[0] + (e[0] * t / l2) as i64, a[1] + (e[1] * t / l2) as i64]
}

fn walk(v: [i64; 2]) -> ControllerInput {
    ControllerInput {
        velocity: Vec3::new(v[0], 0, v[1]),
        mode: Mode::Surface,
    }
}

fn dist2(a: Vec3, b: Vec3) -> i128 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
}

/// How far from a thing's target its own walkable ground may lie, mm, for its overflow onto the open ground (A2-5).
const OVERFLOW_FIND: i64 = 20_000;

impl World for Town {
    fn spots(&mut self, marks: &[Mark], at: Micros) -> Result<(), Refusal> {
        let asks = marks
            .iter()
            .filter_map(|m| {
                m.spot.map(|(target, order)| {
                    (
                        Ask {
                            who: m.who,
                            order,
                            node: m.node,
                            from: m.at,
                            target,
                            carried: m.carried || m.crossing.is_some(),
                        },
                        self.size_of(m.who),
                    )
                })
            })
            .collect::<Vec<_>>();
        if asks
            .iter()
            .any(|(_, size)| self.surfaces_for(*size).is_none())
        {
            return Err(refusal("body-class-unprepared", "standing spot geometry"));
        }
        // The bodies at rest that ask for no place (#5617): no place near one is granted. A body on its way somewhere
        // (a walk to a thing, walked out by the world) is not at rest, nor is a crew's member, which the world moves with
        // its load or keeps at its grip (#5605). Their ground is read only when an ask is answered.
        let others = marks
            .iter()
            .filter(|m| {
                m.rests && !m.crew && m.spot.is_none() && !m.carried && m.crossing.is_none()
            })
            .map(|m| (m.who, m.node, m.at, self.size_of(m.who)))
            .filter(|(_, _, _, size)| self.surfaces_for(*size).is_some())
            .collect::<Vec<_>>();
        // Whoever is down on the floor (#11884), by an act that runs on or none: nobody is given a place in it.
        let down = marks
            .iter()
            .filter(|m| !m.carried && m.crossing.is_none())
            .filter_map(|m| Some((m.who, m.node, m.down?, self.size_of(m.who))))
            .filter(|(_, _, _, size)| self.surfaces_for(*size).is_some())
            .collect::<Vec<_>>();
        // A crew's member at rest holding a claim, where it stands (#6940): the world never steps it aside, so it keeps
        // the walk's room from the places of walkers in no crew. One carried or crossing stands nowhere yet.
        let holding = marks
            .iter()
            .filter(|m| m.holds && !m.carried && m.crossing.is_none())
            .map(|m| (m.who, m.node, m.at, self.size_of(m.who)))
            .filter(|(_, _, _, size)| self.surfaces_for(*size).is_some())
            .collect::<Vec<_>>();
        let Town {
            spots,
            map,
            tree,
            buildings,
            ground,
            surfaces,
            classes,
            passages,
            water,
            basis,
            ..
        } = self;
        let mut gs = BTreeMap::new();
        gs.insert(
            Size::Standard,
            Grounds {
                walks: Walks::default(),
                tree,
                map: MapRef::Own(map),
                surfaces,
                buildings,
                ground: *ground,
                index: &basis.index,
                passages,
                door: None,
                mouths: true,
                water: Some(&*water),
            },
        );
        for (&size, g) in classes {
            gs.insert(
                size,
                Grounds {
                    walks: Walks::default(),
                    tree,
                    map: MapRef::Own(&mut g.map),
                    surfaces: &g.surfaces,
                    buildings: &g.buildings,
                    ground: *ground,
                    index: &basis.index,
                    passages: &g.passages,
                    door: None,
                    mouths: true,
                    water: None,
                },
            );
        }
        spots.crews = marks.iter().filter(|m| m.crew).map(|m| m.who).collect();
        spots.holding = holding;
        spots.down = down;
        spots.places_of = marks
            .iter()
            .filter_map(|m| Some((m.who, m.place_of?)))
            .collect();
        spots.place_partners = marks
            .iter()
            .filter_map(|m| Some((m.who, m.place_partner?)))
            .collect();
        spots.write_sized(&mut ClassGrounds(gs), &asks, &others, at)
    }

    fn spot(&self, who: Id, target: &Target) -> Option<Result<Granted, &'static str>> {
        self.spots.granted(who, target)
    }

    fn revoked(&mut self) -> Vec<Id> {
        self.spots.revoked()
    }

    fn turns(&mut self, marks: &[Mark], at: Micros) -> Result<(), Refusal> {
        // A crossing ends when the controller no longer carries the body.
        let carried: BTreeSet<Id> = marks
            .iter()
            .filter(|m| m.crossing.is_some())
            .map(|m| m.who)
            .collect();
        self.crossings.retain(|who, _| carried.contains(who));
        // Out of the town while they are written, which is read beside them.
        let Some(mut turns) = self.turns.take() else {
            return Ok(());
        };
        // The links waited for, crossed, or with a state already.
        let mut ids: BTreeSet<Id> = marks
            .iter()
            .flat_map(|m| [m.waiting.map(|w| w.0), m.crossing])
            .flatten()
            .collect();
        ids.extend(turns.owners.values().flat_map(|m| m.keys().copied()));
        let mut refused = None;
        for id in ids {
            let Some(l) = find_link(&self.link_at, &self.buildings, id) else {
                continue;
            };
            // A wide link is taken in turns while anyone waits for it or is inside it (A2-4; #6719: its line is one
            // track whatever its width, so a walker coming to its other end waits its turn outside the mouth, not on
            // the spot the one inside lands on, nor walks onto the line toward it).
            if !narrow(l) {
                let busy = marks
                    .iter()
                    .any(|m| m.waiting.map(|w| w.0) == Some(id) || m.crossing == Some(id));
                if !busy {
                    if turns.wide_in_turns.remove(&id) {
                        turns.forget(l);
                    }
                    continue;
                }
                turns.wide_in_turns.insert(id);
            }
            let mut f = Facts::default();
            for m in marks {
                if let Some((w, gap)) = m.waiting
                    && w == id
                    && let Some(k) = (0..2)
                        .filter(|&k| l.ends[k].is_some_and(|e| e.floor == m.node))
                        .min_by_key(|&k| l.ends[k].map_or(i128::MAX, |e| dist2(m.at, e.middle())))
                {
                    f.waiting[k].push((gap, m.who));
                }
                if m.crossing == Some(id)
                    && let Some(c) = self.crossings.get(&m.who)
                {
                    f.inside
                        .push((c.from, dist2(c.start, m.at).isqrt() as i64, m.who));
                }
            }
            // A body staying by its own order counts only where a crossing could not land beside it (#6263): within
            // LANDING_ROOM of the end's middle, the link too narrow for another spot: the narrower of its two ends'
            // half spans, as the spots a landing may take instead are kept (`end_room`). Else none is let in that the
            // landing then holds.
            let narrow_end = l
                .ends
                .iter()
                .map(|e| e.as_ref().map_or(0, |e| flat2(e.a, e.b).isqrt() as i64 / 2))
                .min()
                .is_some_and(|h| h < LANDING_ROOM);
            for (k, e) in l.ends.iter().enumerate() {
                let Some(e) = e else { continue };
                let near = |m: &Mark, far: i64| {
                    m.node == e.floor && dist2(m.at, e.middle()) < i128::from(far).pow(2)
                };
                f.room[k] = !marks.iter().any(|m| {
                    m.crossing.is_none()
                        && m.waiting.map(|w| w.0) != Some(id)
                        && !m.lies
                        && match m.staying {
                            true => narrow_end && near(m, LANDING_ROOM),
                            false => near(m, ROOM),
                        }
                });
                // Who lies there counts where one who waits at the other end lands nowhere past them (#11528).
                let lying: Vec<_> = (marks.iter())
                    .filter(|m| m.lies && near(m, LYING_NEAR))
                    .map(|m| (m.who, m.at))
                    .collect();
                f.room[k] &= lying.is_empty()
                    || (f.waiting[1 - k].iter())
                        .all(|&(_, who)| self.lies_before(who, id, k, &lying).is_empty());
            }
            // One link's refusal does not stop the others' writes; the first is returned once all are written.
            if let Err(r) = turns.write(l.owner, l, &f, at) {
                refused.get_or_insert(r);
            }
        }
        self.turns = Some(turns);
        refused.map_or(Ok(()), Err)
    }

    fn plan(&mut self, body: &Body, node: Id, goal: Vec3) -> Result<Vec<Leg>, Refusal> {
        self.plan_with_metrics(body, node, goal)
            .map(|(legs, _)| legs)
    }
}

/// Metrics of the actual N5 route, kept beside its legs for a gateway act's deadline (C29). Neither straight
/// distance nor the legs alone include the route's obstacle corners and crossing frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteMetrics {
    pub length_mm: u64,
    pub links: usize,
    /// Its length as a body walks it ([`crate::routes::Map::walked`]: each crossing where the straight way on meets
    /// it, never more than `length_mm`), mm: what a walk's expected time is measured by (#6621).
    pub walked_mm: u64,
}

impl Town {
    /// [`Town::plan_with_metrics`] by another way than the links `off`, on which somebody lies whom no walk moves
    /// (#11528); the way over them when there is no other, and whether it is the only one.
    #[allow(clippy::type_complexity)]
    pub fn plan_off(
        &mut self,
        body: &Body,
        node: Id,
        goal: Vec3,
        off: Option<&BTreeSet<Id>>,
    ) -> (Result<(Vec<Leg>, RouteMetrics), Refusal>, bool) {
        let Some(off) = off.filter(|o| !o.is_empty()) else {
            return (self.plan_with_metrics(body, node, goal), false);
        };
        let size = self.size_of(body.id);
        let other = |t: &mut Town, off: &BTreeSet<Id>| match size {
            Size::Standard => t.map.keep_off(off),
            _ => {
                if let Some(g) = t.classes.get_mut(&size) {
                    g.map.keep_off(off);
                }
            }
        };
        other(self, off);
        let by_another = self.plan_with_metrics(body, node, goal);
        other(self, &BTreeSet::new());
        match by_another {
            Ok(way) => (Ok(way), false),
            Err(_) => {
                let way = self.plan_with_metrics(body, node, goal);
                let only = way.is_ok();
                (way, only)
            }
        }
    }

    /// The existing route search, with its metrics retained. Called by the planner, never by the clock.
    pub fn plan_with_metrics(
        &mut self,
        body: &Body,
        node: Id,
        goal: Vec3,
    ) -> Result<(Vec<Leg>, RouteMetrics), Refusal> {
        let size = self.size_of(body.id);
        if node == self.ground
            && node_of(body) == node
            && let Some(surface) = self.surfaces_for(size).and_then(|s| s.get(&node))
        {
            // Over the goal itself: the way there need not be the straight line (#9691).
            surface.check_headroom_at(body, goal)?;
        }
        let (has, wet) = if size == Size::Standard {
            (self.water.has(body.id), self.water.here(&self.map, body))
        } else {
            (super::water::WALKER, None)
        };
        let (map, link_at, buildings) = if size == Size::Standard {
            (&mut self.map, &self.link_at, self.buildings.as_slice())
        } else {
            let g = self
                .classes
                .get_mut(&size)
                .ok_or_else(|| refusal("body-class-unprepared", "no prepared geometry"))?;
            (&mut g.map, &g.link_at, g.buildings.as_slice())
        };
        let (mut legs, ground, squares, metrics) = plan_on(
            &mut MapRef::Own(map),
            &self.tree,
            link_at,
            buildings,
            self.ground,
            (has, wet),
            &self.locks,
            body,
            node,
            goal,
        )?;
        self.planned.insert(body.id, ground);
        self.planned_squares.insert(body.id, squares);
        self.legs_past(body, &mut legs);
        Ok((legs, metrics))
    }
}

/// A walk's name when no route reaches a top too high to step up onto (#5906).
pub const TOP_TOO_HIGH: &str = "walk.top-too-high";

/// The world's name for a body whose feet lie below what it stands on (#5916, [`Town::sunk`]): an invariant broken,
/// counted per world in its health (`sunk`), never repaired by moving the body.
pub const BODY_SUNK: &str = "walk.body-sunk";

/// A route refused `no-route` to spot `to` (on the map `map` of the open ground `open`) is refused
/// [`TOP_TOO_HIGH`] instead when `to` lies on a floor no link leads onto from anywhere else whose top there is more
/// than two steps ([`crate::ground::STEP`]) above the open ground under it: a stair, a ramp or a ladder reaches such a
/// top, never a step up (N3 gives a tread only up to two steps).
fn too_high(map: &Map, tree: &Tree, open: Id, to: Spot, e: Refusal) -> Refusal {
    if e.name != "no-route" {
        return e;
    }
    let node = map.patch_of(to.piece).node;
    if node == open || map.ways_off(node) {
        return e;
    }
    let w = map.world(to.piece, to.at);
    let (x, y, z) = (w[0] * 1000, w[1] * 1000, w[2] * 1000);
    let r = 2_000_000;
    let t = crate::ground::scene::Terrain::within(tree, open, [x - r, z - r, x + r, z + r])
        .ok()
        .flatten();
    let over = y - crate::ground::scene::Terrain::ground(t.as_ref(), x, z, y);
    let most = 2 * crate::ground::STEP * 1000;
    if over <= most {
        return e;
    }
    refusal(
        TOP_TOO_HIGH,
        format!(
            "the top of {} is {} mm over the ground there, more than a step up ({} mm), and no stair, ramp or \
             ladder leads onto it; next: walk to the ground beside it",
            show(node),
            over / 1000,
            most / 1000
        ),
    )
}

/// The ground a route crosses, each node with its version then (G3).
type Crossed = Vec<(Id, u64)>;
/// The open ground's squares a route crosses, in order (N17b).
type Squares = Vec<(i32, i32)>;

/// The legs from where `body` stands to `goal` (µm, `node`'s frame) over `map`, the ground the route crosses with its
/// versions, and the open ground's squares it crosses (N17b): [`Town::plan`]'s, shared with [`View::plan`].
#[allow(clippy::too_many_arguments)]
fn plan_on(
    map: &mut MapRef,
    tree: &Tree,
    link_at: &BTreeMap<Id, (usize, usize)>,
    buildings: &[Building],
    open: Id,
    (has, wet): (Mask, Option<Spot>),
    locks: &Arc<Locks>,
    body: &Body,
    node: Id,
    goal: Vec3,
) -> Result<(Vec<Leg>, Crossed, Squares, RouteMetrics), Refusal> {
    let here = node_of(body);
    // A body in the water starts from its own wet piece (#3225).
    let from = wet
        .or_else(|| map.get().spot_near(here, body.pose.position, AT_EDGE))
        .ok_or_else(|| refusal("off-ground", show(here)))?;
    let to = map
        .get()
        .spot_for(node, goal, has)
        .ok_or_else(|| refusal("destination-gone", show(node)))?;
    let route = map
        .route(
            tree,
            from,
            to,
            By {
                has,
                who: Some((body.id, locks)),
            },
        )
        .map_err(|e| too_high(map.get(), tree, open, to, e))?;
    let mut ground: Vec<(Id, u64)> = Vec::new();
    let mut squares: Vec<(i32, i32)> = Vec::new();
    for p in route.patches() {
        if ground.last().map(|l| l.0) != Some(p.node) {
            ground.push((p.node, p.version));
        }
        if p.node == open
            && let Some(sq) = p.square
            && squares.last() != Some(&sq)
        {
            squares.push(sq);
        }
    }
    let (mut legs, mut on, mut at) = (Vec::new(), here, body.pose.position);
    let mut entered = map.get().entered(&route).into_iter();
    for h in &route.hops {
        let Hop::Link { id, kind } = h else { continue };
        let by = entered.next();
        // A shore (#3225): its near end is the middle of the edge the two grounds share, on the open ground.
        if matches!(kind, Kind::Wade | Kind::Swim)
            && let Some((_, _, a, b)) = map.get().shore(*id)
        {
            at = Vec3::new((a[0] + b[0]) * 500, 0, (a[1] + b[1]) * 500);
            on = open;
            legs.push(Leg {
                to: at,
                link: Some(*id),
            });
            continue;
        }
        let l = find_link(link_at, buildings, *id)
            .ok_or_else(|| refusal("link-not-walked", show(*id)))?;
        // The end the route goes in by: where both lie on this ground (a gate's, #11141), the nearer one in a straight
        // line may be the one beyond what it leads through.
        let near = (0..2)
            .filter(|&k| l.ends[k].is_some_and(|e| e.floor == on))
            .min_by_key(|&k| {
                let far = l.ends[k].map_or(i128::MAX, |e| dist2(at, e.middle()));
                (by != Some(k), far)
            })
            .ok_or_else(|| refusal("link-not-walked", show(*id)))?;
        let (a, b) = (l.ends[near], l.ends[1 - near]);
        let (Some(a), Some(b)) = (a, b) else {
            return Err(refusal("link-not-walked", show(*id)));
        };
        legs.push(Leg {
            to: a.middle(),
            link: Some(*id),
        });
        (on, at) = (b.floor, b.middle());
    }
    legs.push(Leg {
        to: goal,
        link: None,
    });
    let walked_mm = map.walked(&route, from, to);
    let metrics = RouteMetrics {
        walked_mm,
        length_mm: route.length,
        links: route
            .hops
            .iter()
            .filter(|h| matches!(h, Hop::Link { .. }))
            .count(),
    };
    Ok((legs, ground, squares, metrics))
}

/// Whether something over `on` hangs too low for `body`'s head within `about` µm of it (#8145).
fn low_about(on: &Surface, body: &Body, about: i64) -> bool {
    let Vec3 { x, z, .. } = body.pose.position;
    let bb = [x - about, z - about, x + about, z + about];
    !on.low_over(body, bb).is_empty()
}

#[cfg(test)]
mod prepared_transport_tests;

#[cfg(test)]
mod passage_tests;

#[path = "town_beside.rs"]
pub mod beside;

#[path = "town_compared.rs"]
pub mod compared;

#[cfg(test)]
#[path = "town_local_tests.rs"]
mod local_tests;

#[cfg(test)]
mod start_classes_tests;

#[cfg(test)]
mod shared_ground_tests;

#[test]
fn a_wider_way_keeps_the_blocker_clear_and_falls_back_when_shut() {
    use std::cell::Cell;
    let from = Vec3::new(-1_500_000, 0, 0);
    let to = Vec3::ZERO;
    let by = Vec3::new(-1_100_000, 0, 0);
    let room = 560_000;
    let tries = Cell::new(0);
    let open = |_, _| {
        tries.set(tries.get() + 1);
        true
    };
    assert!(around_still(from, to, Vec3::new(100_000, 0, 0), room, open).is_none());
    assert!(around_still(from, to, Vec3::new(-1_900_000, 0, 0), room, open).is_none());
    assert_eq!(
        tries.get(),
        0,
        "no search for an occupied goal or somebody behind"
    );
    let first = around_still(from, to, by, room, open).expect("open on both sides");
    assert!(!first.is_empty() && first.len() <= 8 && tries.get() <= 45);
    assert_eq!(
        Some(first.clone()),
        around_still(from, to, by, room, |_, _| true)
    );
    let mut p = from;
    for leg in first {
        assert!(leg.link.is_none() && leg.to != to);
        assert!(to_segment(by, p, leg.to) >= flat(from, by));
        p = leg.to;
    }
    assert!(to_segment(by, p, to) >= room + skills::route::AT_GOAL);
    assert!(around_still(from, to, by, room, |_, _| false).is_none());
}

#[test]
fn a_wider_way_can_back_out_of_a_lane_and_enter_the_other_end() {
    use skills::route::RANGE;
    let r = 2 * RANGE;
    for side in [-1, 1] {
        let from = Vec3::new(-1_500_000, 0, 0);
        let to = Vec3::ZERO;
        let by = Vec3::new(-1_100_000, 0, 0);
        // Only the two ends of this lane give onto a parallel lane.
        let lanes = |[x, z]: [i64; 2], [u, v]: [i64; 2]| {
            (z == v && (z == 0 || z == side * r))
                || (x == u && x.abs() == r && z * side >= 0 && v * side >= 0)
        };
        let route = around_still(from, to, by, 560_000, lanes).unwrap();
        assert_eq!(route.first().unwrap().to.x, -r);
        assert!(route.iter().any(|leg| leg.to.z == side * r));
        assert_eq!(route.last().unwrap().to, Vec3::new(r, 0, 0));
    }
}
