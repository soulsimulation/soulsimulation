//! Levels, passages and the ground of each class of body, as a walk reads them.

use super::*;

/// [`in_passage_but`]'s index of a town's buildings (S7, 0.133): each building's box on the open ground
/// ([`ground_boxes`]), and for each node the links with an end on it (building, link), in the buildings' and links'
/// order. A link with no end on a node is in no passage there, so testing only these gives the same answer as testing
/// every link; it is made with the buildings and kept with them, not made again for each question.
#[derive(Clone, Default)]
pub struct Passages {
    pub(super) boxes: Vec<Option<[i64; 4]>>,
    pub(super) on: BTreeMap<Id, Vec<(u32, u32)>>,
}

/// [`Passages`] of `buildings` on the open ground `ground`.
pub fn passages_of(buildings: &[Building], ground: Id) -> Passages {
    let mut on: BTreeMap<Id, Vec<(u32, u32)>> = BTreeMap::new();
    for (bi, b) in buildings.iter().enumerate() {
        for (li, l) in b.links.iter().enumerate() {
            let mut nodes: Vec<Id> = l.ends.iter().flatten().map(|e| e.floor).collect();
            nodes.dedup();
            nodes.sort();
            nodes.dedup();
            for n in nodes {
                on.entry(n).or_default().push((bi as u32, li as u32));
            }
        }
    }
    Passages {
        boxes: ground_boxes(buildings, ground),
        on,
    }
}

/// Each building's reach on the open ground for [`in_passage`] (C8, #3396): the box (x min, z min, x max, z max, µm)
/// round every link end and placed line point it tests there, each widened by the most it is tested within; `None`
/// when no link has an end on the ground. A point outside the box is in none of its passages, so skipping the building
/// gives the same answer without placing its lines (a spot table on Eden tested 651 doors at each of its places).
pub fn ground_boxes(buildings: &[Building], ground: Id) -> Vec<Option<[i64; 4]>> {
    let grow = |bx: Option<[i64; 4]>, p: Vec3, m: i64| {
        let r = [p.x - m, p.z - m, p.x + m, p.z + m];
        Some(bx.map_or(r, |o| {
            [
                o[0].min(r[0]),
                o[1].min(r[1]),
                o[2].max(r[2]),
                o[3].max(r[3]),
            ]
        }))
    };
    let boxes = buildings.iter().map(|b| {
        let mut bx = None;
        for l in &b.links {
            let ends: Vec<_> = l
                .ends
                .iter()
                .flatten()
                .filter(|e| e.floor == ground)
                .collect();
            if ends.is_empty() {
                continue;
            }
            let m = CLEAR.max(l.width / 2 + CLEAR / 2);
            let line = l.line.iter().map(|s| b.place.point(*s).unwrap_or(*s));
            for p in ends.iter().flat_map(|e| [e.a, e.b]).chain(line) {
                bx = grow(bx, p, m);
            }
        }
        bx
    });
    boxes.collect()
}

/// Whether `p` (µm, the frame of `node`) lies in a doorway or on a stair: within [`CLEAR`] of the end on `node` of a
/// link, or within half the link's width and half [`CLEAR`] of its line. On the open ground a building outside its
/// box in `boxes` ([`ground_boxes`]) is skipped; with no boxes, every building is tested.
///
/// Two limits (#4072): on a building's own floor, a flight's line counts only where it lies from a step below `p`'s
/// height to a body's height above it ([`level_part`]), so a landing over a stair's foot is no stair (the open
/// ground's plan has no heights, so there the whole line counts). And a step's or a doorway's width lies along its
/// edge, which its ends hold: a step's line counts only within half [`CLEAR`], so a porch front 9 m wide is no doorway
/// 4.85 m deep through the wall behind it; a doorway's, between its ends, within half its widest end and half
/// [`CLEAR`], and past them within half [`CLEAR`], so a market pavilion's open side 11.6 m wide is no doorway 6 m deep
/// into the pavilion (#5003's Eden audit). A flight's width lies across its line, so a flight's line counts to its
/// sides.
pub fn in_passage(
    buildings: &[Building],
    boxes: &[Option<[i64; 4]>],
    ground: Id,
    node: Id,
    p: Vec3,
) -> bool {
    in_passage_but(buildings, boxes, ground, node, p, None)
}

/// [`in_passage`], with the doorway of thing `door`'s own link not counted (#3688): a body acting on a door may stand
/// in that door's own doorway, as no place out of it may be within an arm of the door's panel.
pub fn in_passage_but(
    buildings: &[Building],
    boxes: &[Option<[i64; 4]>],
    ground: Id,
    node: Id,
    p: Vec3,
    door: Option<Id>,
) -> bool {
    buildings.iter().enumerate().any(|(i, b)| {
        if node == ground
            && let Some(bx) = boxes.get(i)
            && bx.is_none_or(|r| p.x < r[0] || p.z < r[1] || p.x > r[2] || p.z > r[3])
        {
            return false;
        }
        b.links
            .iter()
            .any(|l| link_passage(b, l, ground, node, p, door, false, CLEARS) != Lies::Clear)
    })
}

/// [`in_passage_but`] through a town's [`Passages`] (S7): only the links with an end on `node`, the same answer.
pub fn in_passage_indexed(
    buildings: &[Building],
    passages: &Passages,
    ground: Id,
    node: Id,
    p: Vec3,
    door: Option<Id>,
) -> bool {
    passage_indexed(buildings, passages, ground, node, p, door, false) != Lies::Clear
}

/// [`View::in_passage_by`], from the town's own parts.
pub(super) fn in_passage_by(
    buildings: &[Building],
    passages: &Passages,
    ground: Id,
    node: Id,
    p: Vec3,
    more: i64,
) -> bool {
    let clears = (CLEARS.0 + more, CLEARS.1);
    let links = passages.on.get(&node).map_or(&[][..], |v| &v[..]);
    links.iter().any(|&(bi, li)| {
        if node == ground
            && let Some(bx) = passages.boxes.get(bi as usize)
            && bx.is_none_or(|r| {
                p.x < r[0] - more || p.z < r[1] - more || p.x > r[2] + more || p.z > r[3] + more
            })
        {
            return false;
        }
        let b = &buildings[bi as usize];
        let l = &b.links[li as usize];
        link_passage(b, l, ground, node, p, None, false, clears) != Lies::Clear
    })
}

/// Whether `p` (µm, `node`'s frame), in a passage ([`in_passage_but`]), lies only at a doorway's mouth: within
/// [`CLEAR`] of a doorway's end on `node`, on the room's side of that end (not between its ends), off every link's
/// line and off every end but a doorway's (#5003's Eden audit). A cottage kitchen whose table, chairs and counter leave floor
/// only by its doorway has every place there; a body walking to act at a thing for a moment may stand there when it
/// reaches no place clear of every passage ([`crate::spots::within`]). The spot tables give one only in a room with no
/// other floor to stand on (#12085).
pub fn in_mouth_indexed(
    buildings: &[Building],
    passages: &Passages,
    ground: Id,
    node: Id,
    p: Vec3,
    door: Option<Id>,
) -> bool {
    passage_indexed(buildings, passages, ground, node, p, door, true) == Lies::Mouth
}

/// How `p` lies in the passages of the links with an end on `node` ([`in_passage_indexed`]): the most of any link's
/// ([`link_passage`]); with `mouths` false, a mouth is not told from the rest.
fn passage_indexed(
    buildings: &[Building],
    passages: &Passages,
    ground: Id,
    node: Id,
    p: Vec3,
    door: Option<Id>,
    mouths: bool,
) -> Lies {
    let mut most = Lies::Clear;
    for &(bi, li) in passages.on.get(&node).map_or(&[][..], |v| &v[..]) {
        let i = bi as usize;
        if node == ground
            && let Some(bx) = passages.boxes.get(i)
            && bx.is_none_or(|r| p.x < r[0] || p.z < r[1] || p.x > r[2] || p.z > r[3])
        {
            continue;
        }
        let b = &buildings[i];
        most = most.max(link_passage(
            b,
            &b.links[li as usize],
            ground,
            node,
            p,
            door,
            mouths,
            CLEARS,
        ));
        if most == Lies::In {
            break;
        }
    }
    most
}

/// A way in or up as a line on the open ground, and how near it nobody stands, µm ([`Town::passages_on_ground`]).
pub type Passage = ([Vec3; 2], i64);

/// The passage's clearances [`in_passage_but`] tests (µm): [`CLEAR`] round a link's end on a floor, and half
/// [`CLEAR`] past its width along its line.
pub(super) const CLEARS: (i64, i64) = (CLEAR, CLEAR / 2);

/// The first link of `buildings` with an end on `node` whose passage `p` lies in, read with a walker's clearance
/// ([`CLEARS`]: [`CLEAR`] round its ends, half [`CLEAR`] past its width along its line, #5254; A3): the thing it
/// belongs to and the link's kind. It is the passage [`in_passage_indexed`] finds.
pub fn passage_named(
    buildings: &[Building],
    passages: &Passages,
    ground: Id,
    node: Id,
    p: Vec3,
    door: Option<Id>,
) -> Option<(Id, Kind)> {
    for &(bi, li) in passages.on.get(&node).map_or(&[][..], |v| &v[..]) {
        let i = bi as usize;
        if node == ground
            && let Some(bx) = passages.boxes.get(i)
            && bx.is_none_or(|r| p.x < r[0] || p.z < r[1] || p.x > r[2] || p.z > r[3])
        {
            continue;
        }
        let b = &buildings[i];
        let l = &b.links[li as usize];
        if link_passage(b, l, ground, node, p, door, false, CLEARS) != Lies::Clear {
            return Some((b.thing, l.kind));
        }
    }
    None
}

/// How a point lies in one link's passage ([`link_passage`]): clear of it, only at its mouth (a doorway's, on the
/// room's side of its end, [`in_mouth_indexed`]), or in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Lies {
    Clear,
    Mouth,
    In,
}

/// How `p` lies in link `l`'s doorway or on its flight ([`in_passage_but`]'s test of one link of `b`). With `mouths`
/// false, a point at a doorway's mouth is told [`Lies::In`] without reading its line. `(end, band)` is how far round
/// its ends and past its width along its line it reaches, µm: [`CLEARS`] for a walker's passage (#5254).
#[allow(clippy::too_many_arguments)]
pub(super) fn link_passage(
    b: &Building,
    l: &crate::links::Link,
    ground: Id,
    node: Id,
    p: Vec3,
    door: Option<Id>,
    mouths: bool,
    (end, band): (i64, i64),
) -> Lies {
    if door.is_some() && l.door == door {
        return Lies::Clear;
    }
    // A step between two surfaces of one floor (a humped deck's quads, a few centimetres apart) is ground a body walks
    // and stands on, no doorway or stair (#1960).
    if l.kind == Kind::Step && l.nodes[0] == l.nodes[1] {
        return Lies::Clear;
    }
    // So is a step between two things' floors, neither the open ground (racks T9): the seam where two deck sheets meet,
    // a boat beside a pier.
    if l.kind == Kind::Step && !l.nodes.contains(&ground) {
        return Lies::Clear;
    }
    // And a ladder's top on a floor its own thing holds (racks T6: a frame's standing place) is where one stands.
    if l.kind == Kind::Ladder && node != ground && b.floors.contains_key(&node) {
        return Lies::Clear;
    }
    let doorway = l.kind == Kind::Doorway;
    let ends = l.ends.iter().flatten().filter(|e| e.floor == node);
    let (mut on, mut at_end) = (false, false);
    for e in ends {
        on = true;
        if to_segment(p, e.a, e.b) < end {
            if !(mouths && doorway) {
                return Lies::In;
            }
            at_end = true;
        }
    }
    // The line is in the building's frame: read on the open ground or on the building's own floors (not on another
    // thing's floor a step or a flight lands on).
    let read = on && (node == ground || b.floors.contains_key(&node));
    let framed = |s: Vec3| {
        if node == ground {
            b.place.point(s).unwrap_or(s)
        } else {
            s
        }
    };
    let flight = matches!(l.kind, Kind::Stairs | Kind::Ramp | Kind::Ladder);
    // Whether `p` lies between a doorway's ends: along its line from its first point to its last, past neither.
    let between = doorway
        && read
        && match (l.line.first(), l.line.last()) {
            (Some(&a), Some(&c)) => {
                let (a, c) = (framed(a), framed(c));
                let (ex, ez) = (i128::from(c.x - a.x), i128::from(c.z - a.z));
                let t = i128::from(p.x - a.x) * ex + i128::from(p.z - a.z) * ez;
                t > 0 && t < ex * ex + ez * ez
            }
            _ => false,
        };
    // Between a doorway's ends its band is as wide as they are (the passage where it meets each floor), and half CLEAR;
    // past them only half CLEAR, so an opening's width is no disc round its ends.
    let reach = match l.kind {
        Kind::Step => band,
        Kind::Doorway if between => {
            let held = l.ends.iter().flatten().map(|e| flat(e.a, e.b) / 2).max();
            held.unwrap_or(0) + band
        }
        Kind::Doorway => band,
        _ => l.width / 2 + band,
    };
    let on_line = read
        && l.line.windows(2).any(|s| {
            let (a, c) = (framed(s[0]), framed(s[1]));
            if flight && node != ground {
                level_part(a, c, p.y).is_some_and(|(a, c)| to_segment(p, a, c) < reach)
            } else {
                to_segment(p, a, c) < reach
            }
        });
    if on_line {
        return Lies::In;
    }
    if !at_end {
        return Lies::Clear;
    }
    // At a doorway's end, off its band: its mouth unless it lies between its ends, in the doorway itself.
    if between { Lies::In } else { Lies::Mouth }
}

/// The part of a flight's line segment `a`–`c` (µm) a body standing at height `y` meets ([`in_passage_but`]): from a
/// step ([`crate::ground::STEP`]) below `y`, its foot, to the body's height ([`crate::ground::BODY_HIGH`]) above; `None`
/// when no part does. A flight lower than a step under `y` runs beneath that floor.
pub fn level_part(a: Vec3, c: Vec3, y: i64) -> Option<(Vec3, Vec3)> {
    let (under, over) = (crate::ground::STEP * 1000, crate::ground::BODY_HIGH * 1000);
    let (a, c) = if a.y <= c.y { (a, c) } else { (c, a) };
    let rise = i128::from(c.y - a.y);
    if rise == 0 {
        return (a.y >= y - under && a.y <= y + over).then_some((a, c));
    }
    // Along the segment from `a` (0) to `c` (`rise`), as heights above `a`.
    let lo = i128::from(y - under - a.y).max(0);
    let hi = i128::from(y + over - a.y).min(rise);
    if lo > hi {
        return None;
    }
    let at = |t: i128| {
        let f = |u: i64, v: i64| u + (i128::from(v - u) * t / rise) as i64;
        Vec3::new(f(a.x, c.x), f(a.y, c.y), f(a.z, c.z))
    };
    Some((at(lo), at(hi)))
}

/// Point `p` of the open ground's plan (µm, the frame of the open ground `ground`; its height is not read) in the frame
/// of floor `node`, at y 0: the inverse of the floor's move to the ground's frame.
pub(super) fn plan_in(tree: &Tree, ground: Id, node: Id, p: Vec3) -> Option<Vec3> {
    let ground = tree.handle(ground)?;
    let x = xform_to(tree, tree.handle(node)?, ground).ok()?;
    let [w, qx, qy, qz] = x.rot.parts();
    Quat::new(w, -qx, -qy, -qz)
        .or_else(|_| Quat::new(-w, qx, qy, qz))
        .ok()?
        .rotate(Vec3::new(p.x, 0, p.z).minus(x.pos).ok()?)
        .ok()
}

/// A level a walk to a point goes to, with the key it was chosen by ([`Levels::keyed`]): whether the walk may not reach
/// it, its height's gap from the walker's own level (µm), the node, and the point in its frame.
pub(super) type Keyed = (bool, i64, Id, Vec3);

/// The levels a body may stand on at a point of the open ground's plan, as one size's map has them: the one reading of
/// a walk's level rule ([`View::level_under`]), for a walker's own view and for the spot tables' ground
/// ([`Ground::walk_ends_on`], #8964).
pub(super) struct Levels<'a> {
    pub(super) tree: &'a Tree,
    pub(super) map: &'a Map,
    pub(super) surfaces: &'a BTreeMap<Id, Surface>,
    pub(super) ground: Id,
}

/// What [`Levels::keyed`] reads of the walker, the same whatever point is asked.
pub(super) struct Stood {
    /// Its own height, µm, the ground's frame.
    pub(super) own: i64,
    /// Where its walk leaves from: a level the map joins to it by no portal or link is not one it walks to.
    pub(super) start: Option<Spot>,
}

impl Levels<'_> {
    /// The walker's own part of [`Levels::keyed`], for one standing at `from`. `None` where its height is not known.
    pub(super) fn stood(&self, from: (Id, Vec3)) -> Option<Stood> {
        let ground = self.tree.handle(self.ground)?;
        let x = xform_to(self.tree, self.tree.handle(from.0)?, ground).ok()?;
        Some(Stood {
            own: x.point(from.1).ok()?.y,
            start: self.map.spot_near(from.0, from.1, AT_EDGE),
        })
    }

    /// Every floor on the map but the open ground, in the order [`Levels::keyed`] tries them.
    pub(super) fn floors(&self) -> impl Iterator<Item = Id> {
        let all = self.surfaces.keys().copied();
        all.filter(|&n| n != self.ground && self.map.is_floor(n))
    }

    /// Those of [`Levels::floors`] that may hold a point within `out` (µm) of `p` on the plan, in the same order: the
    /// others hold none, so a search over points that near tries these alone, to the same answer at each. Without it
    /// a search tried every floor of the world at every point.
    pub(super) fn floors_near(&self, p: Vec3, out: i64) -> Vec<Id> {
        let near = |&n: &Id| {
            // One whose move to the ground's frame leaves no point there is kept, to be judged at each point.
            plan_in(self.tree, self.ground, n, p).is_none_or(|at| self.map.floor_near(n, at, out))
        };
        self.floors().filter(near).collect()
    }

    /// [`View::level_under`] for a walker standing at `from` (a node and the point in its frame) whose map mask is
    /// `has`, with the key it chose by: whether the walk may not reach it, and its height's gap from the walker's own
    /// level (µm). `terrain` is the open ground's height at a point of its plan, as a body stands there.
    pub(super) fn keyed(
        &self,
        from: (Id, Vec3),
        has: Mask,
        p: Vec3,
        terrain: impl Fn(Vec3) -> i64,
    ) -> Option<Keyed> {
        self.keyed_on(&self.stood(from)?, self.floors(), has, p, terrain)
    }

    /// Whether a walk to point `p` of the open ground's plan goes to a floor by it, though the body may stand on the ground
    /// there (`gap` µm off its own height): at the edge of a floor of its own storey, in the building it is in, it stays up
    /// there ([`View::beside_thing`], #11757). By where the map has that floor's places, so a little past its edge counts
    /// too.
    fn over_edge(&self, from: (Id, Vec3), gap: i64, p: Vec3) -> bool {
        if gap < beside::APART / 2 {
            return false;
        }
        let Some(own) = self.stood(from).map(|s| s.own) else {
            return false;
        };
        let near = gap.min(beside::APART);
        self.floors_near(p, beside::BY_EDGE).into_iter().any(|n| {
            beside::one_building(self.tree, self.ground, from.0, n)
                && plan_in(self.tree, self.ground, n, p)
                    .and_then(|at| self.map.floor_spot(n, at, beside::BY_EDGE / 1_000))
                    .is_some_and(|s| (self.map.world(s.piece, s.at)[1] * 1_000 - own).abs() < near)
        })
    }

    /// [`Levels::keyed`] for a walker already read ([`Levels::stood`]), on the open ground and `floors` alone.
    pub(super) fn keyed_on(
        &self,
        &Stood { own, start }: &Stood,
        floors: impl Iterator<Item = Id>,
        has: Mask,
        p: Vec3,
        terrain: impl Fn(Vec3) -> i64,
    ) -> Option<Keyed> {
        let joined = |s: &Spot| start.is_none_or(|a| self.map.may_reach(a.piece, s.piece));
        // The nearest level its walk may reach, else (none joined to it: a pocket of ground walled in) the nearest of
        // all, which the walk then goes as near to as it can, as before.
        let mut best: Option<Keyed> = None;
        let mut keep = |node: Id, s: Spot, y: i64| {
            let gap = (y - own).abs();
            let at = Vec3::new(s.at[0] * 1000, s.at[1] * 1000, s.at[2] * 1000);
            let far = !joined(&s);
            if best.is_none_or(|(f, g, ..)| (far, gap) < (f, g)) {
                best = Some((far, gap, node, at));
            }
        };
        if let Some(s) = self.map.spot_for(self.ground, Vec3::new(p.x, 0, p.z), has) {
            // The open ground's pieces are a plan at 0; a body there stands on its terrain (#3227).
            let y = terrain(Vec3::new(s.at[0] * 1000, 0, s.at[2] * 1000));
            keep(self.ground, s, y);
        }
        for node in floors {
            let Some(local) = plan_in(self.tree, self.ground, node, p) else {
                continue;
            };
            if let Some(s) = self.map.spot(node, local) {
                keep(node, s, self.map.world(s.piece, s.at)[1] * 1000);
            }
        }
        best
    }
}

/// What [`View::why_none_free`] says where a walk could reach a place there, were one free.
pub const HELD_OR_NO_WAY: &str = "no place there is free to this body: each is held, or no way to it was found; next: \
                                  look, then walk to something else it lists";

/// The town as the spot tables read it (N9): N5's map for walkable ground and routes, N6's surfaces for a straight
/// walk, N4's links for doorways and stairs.
pub(super) struct Grounds<'a> {
    pub(super) tree: &'a Tree,
    pub(super) map: MapRef<'a>,
    pub(super) surfaces: &'a BTreeMap<Id, Surface>,
    pub(super) buildings: &'a [Building],
    pub(super) ground: Id,
    /// The open ground's boxes, by the child of it whose they are ([`Ground::walls`]).
    pub(super) index: &'a Index,
    /// The buildings' [`Passages`], kept with them.
    pub(super) passages: &'a Passages,
    /// A door whose own doorway is not a passage here ([`in_passage_but`]).
    pub(super) door: Option<Id>,
    /// Each body's abilities and the water's grounds (#3225): a standard body's ground only; other classes never leave
    /// dry ground.
    pub(super) water: Option<&'a Water>,
    /// Whether a place at a doorway's mouth may be told ([`Ground::mouth`]); off, a form's walk tries only places clear
    /// of every passage (the planner's first passes, [`View::stand_near_shape`]).
    pub(super) mouths: bool,
    pub(super) walks: Walks,
}

/// N5's map as the spot tables search it: the town's own (its searches keep their caches), or a view's shared map
/// searched with the view's own scratch (N17b, #3255; C15's [`View::stand_near`]).
pub(super) enum MapRef<'a> {
    Own(&'a mut Map),
    Shared(&'a Map, &'a mut Scratch),
}

impl MapRef<'_> {
    pub(super) fn get(&self) -> &Map {
        match self {
            MapRef::Own(m) => m,
            MapRef::Shared(m, _) => m,
        }
    }

    pub(super) fn route<'b>(
        &mut self,
        tree: &Tree,
        from: Spot,
        to: Spot,
        by: impl Into<By<'b>>,
    ) -> Result<Route, Refusal> {
        match self {
            MapRef::Own(m) => m.route(tree, from, to, by),
            MapRef::Shared(m, sc) => m.route_in(sc, tree, from, to, by),
        }
    }

    pub(super) fn walked(&mut self, r: &Route, from: Spot, to: Spot) -> u64 {
        match self {
            MapRef::Own(m) => m.walked(r, from, to),
            MapRef::Shared(m, sc) => m.walked_in(sc, r, from, to),
        }
    }

    /// How far a body walks to `to`, mm ([`Map::reached`]).
    pub(super) fn reached(&mut self, reach: &mut Reach, tree: &Tree, to: Spot) -> Option<u64> {
        let found = match self {
            MapRef::Own(m) => {
                let mut sc = Scratch::default();
                let w = m.reached(&mut sc, reach, tree, to);
                m.keep(&mut sc);
                w
            }
            MapRef::Shared(m, sc) => m.reached(sc, reach, tree, to),
        };
        found.map(|(walk, _)| walk)
    }
}

/// The walks a [`Grounds`] was asked for (#11751). Many places are weighed by the walk from one asker, so the second walk
/// from a place begins one search from there, and every later one goes on with it; a place asked from once has a route of its
/// own, straight to its goal.
#[derive(Default)]
pub(super) struct Walks {
    pub(super) once: Vec<Spot>,
    pub(super) reach: Option<Reach>,
}

impl Walks {
    /// The search from `from`, when a walk from there was asked for before.
    pub(super) fn again(&mut self, from: Spot) -> Option<&mut Reach> {
        if self.reach.as_ref().is_none_or(|r| r.from() != from) {
            if !self.once.contains(&from) {
                self.once.push(from);
                return None;
            }
            self.reach = Some(Reach::new(from, HANDS | CLIMB));
        }
        self.reach.as_mut()
    }
}

pub(super) struct ClassGrounds<'a>(pub(super) BTreeMap<Size, Grounds<'a>>);

impl ClassGround for ClassGrounds<'_> {
    fn stand(&self, size: Size, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.get(&size)?.stand(node, p)
    }
    fn local(&self, size: Size, node: Id, w: Vec3) -> Option<Vec3> {
        self.0.get(&size)?.local(node, w)
    }
    fn passage(&self, size: Size, node: Id, p: Vec3) -> bool {
        self.0.get(&size).is_none_or(|g| g.passage(node, p))
    }
    fn in_passage_itself(&self, size: Size, node: Id, p: Vec3) -> bool {
        self.0
            .get(&size)
            .is_none_or(|g| g.passage_within(node, p, size))
    }
    fn mouth(&self, size: Size, node: Id, p: Vec3) -> bool {
        self.0.get(&size).is_some_and(|g| g.mouth(node, p))
    }
    fn walk(&mut self, size: Size, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.0.get_mut(&size)?.walk(an, a, bn, b)
    }
    fn may_reach(&self, size: Size, an: Id, a: Vec3, bn: Id, b: Vec3) -> bool {
        self.0.get(&size).is_none_or(|g| g.may_reach(an, a, bn, b))
    }
    fn overflow_at(&self, size: Size, node: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        self.0
            .get(&size)
            .map(|g| g.overflow_at(node, p))
            .unwrap_or_default()
    }
    fn walk_ends_on(&self, size: Size, body: Id, from: (Id, Vec3), node: Id, p: Vec3) -> bool {
        self.0
            .get(&size)
            .is_none_or(|g| g.walk_ends_on(body, from, node, p))
    }
    fn walls(&self, size: Size, node: Id, at: Vec3, far: i64) -> Vec<[[i64; 2]; 4]> {
        self.0
            .get(&size)
            .map_or_else(Vec::new, |g| g.walls(node, at, far))
    }
    fn room(&self, size: Size, node: Id, p: Vec3) -> Option<Id> {
        self.0.get(&size)?.room(node, p)
    }
    fn in_room(&self, size: Size, room: Id, node: Id, p: Vec3) -> bool {
        (self.0.get(&size)).is_none_or(|g| g.in_room(room, node, p))
    }
    fn start(&self, size: Size, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.0.get(&size)?.start(node, p)
    }
}

impl Grounds<'_> {
    /// `body`'s abilities, as its own walk has them ([`View`]'s `wet`): a walker's where the town keeps none.
    pub(super) fn has(&self, body: Id) -> Mask {
        self.water
            .map_or(super::super::water::WALKER, |w| w.has(body))
    }

    /// The rings of the boxes `keep` keeps, in `node`'s frame: the open ground's that meet `bb` (x and z, µm: least, then
    /// most), or all those of the thing whose floor `node` is. `None` when they cannot be read.
    pub(super) fn boxes(
        &self,
        node: Id,
        bb: [i64; 4],
        keep: &dyn Fn(&crate::ground::scene::Solid) -> bool,
    ) -> Option<Vec<[[i64; 2]; 4]>> {
        use crate::ground::scene::{solids_under, xform_to};
        if node == self.ground {
            let near = self.index.solids_near(bb, node);
            return Some(near.filter(|s| keep(s)).map(|s| s.ring).collect());
        }
        let of = (self.buildings.iter()).find(|b| b.floors.contains_key(&node))?;
        let (top, floor) = (self.tree.handle(of.thing)?, self.tree.handle(node)?);
        let mut boxes = solids_under(self.tree, top, top).ok()?;
        // From the thing's frame into the floor's.
        let of = xform_to(self.tree, floor, top).ok()?;
        for b in &mut boxes {
            for c in &mut b.ring {
                let q = of.back(Vec3::new(c[0], 0, c[1])).ok()?;
                *c = [q.x, q.z];
            }
            (b.y0, b.y1) = (b.y0 - of.pos.y, b.y1 - of.pos.y);
        }
        Some((boxes.iter().filter(|s| keep(s)).map(|s| s.ring)).collect())
    }

    /// Whether a body of class `size` standing at `p` (µm, `node`'s frame) would be in a doorway or on a stair: within
    /// [`CLEAR`] of a link's end or of its width along its line, as a walker is kept (A3: no standing place narrows a
    /// doorway or a stair for others; #5254).
    fn passage_within(&self, node: Id, p: Vec3, _size: Size) -> bool {
        passage_named(
            self.buildings,
            self.passages,
            self.ground,
            node,
            p,
            self.door,
        )
        .is_some()
    }
}

impl Ground for Grounds<'_> {
    fn stand(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        let s = self.map.get().spot(node, p)?;
        let w = self.map.get().world(s.piece, s.at);
        let um = |v: [i64; 3]| Vec3::new(v[0] * 1000, v[1] * 1000, v[2] * 1000);
        Some((um(s.at), um(w)))
    }

    fn local(&self, node: Id, w: Vec3) -> Option<Vec3> {
        self.map.get().local(node, w)
    }

    /// The open ground's boxes, or those of the thing whose floor `node` is, on that floor's level.
    fn walls(&self, node: Id, at: Vec3, far: i64) -> Vec<[[i64; 2]; 4]> {
        use crate::ground::scene::Solid;
        let (lo, hi) = ([at.x - far, at.z - far], [at.x + far, at.z + far]);
        let divides = |s: &Solid| {
            let p = [at.x, at.z];
            // Strictly inside: a thing that hangs on a wall is on one side of it.
            let turn = |i: usize| {
                let (a, b) = (s.ring[i], s.ring[(i + 1) % 4]);
                i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
                    - i128::from(b[1] - a[1]) * i128::from(p[0] - a[0])
            };
            let holds = (0..4).all(|i| turn(i) > 0) || (0..4).all(|i| turn(i) < 0);
            let near = (0..2).all(|i| {
                s.ring.iter().any(|q| q[i] >= lo[i]) && s.ring.iter().any(|q| q[i] <= hi[i])
            });
            let high = s.y1 >= at.y + crate::spots::WALL && s.y0 < at.y + crate::spots::WALL;
            near && high && !s.loose && !holds
        };
        self.boxes(node, [lo[0], lo[1], hi[0], hi[1]], &divides)
            .unwrap_or_default()
    }

    /// Of the rooms on the floor `node`, the first by id whose outline holds the point.
    fn room(&self, node: Id, p: Vec3) -> Option<Id> {
        let kids = self.tree.children(self.tree.handle(node)?)?;
        (kids.iter().filter_map(|&h| self.tree.node(h)))
            .filter(|n| {
                replica::world_model::plain(n.kind().as_str()) == crate::ground::scene::ROOM
            })
            .map(|n| n.id())
            .filter(|&room| self.in_room(room, node, p))
            .min()
    }

    fn in_room(&self, room: Id, node: Id, p: Vec3) -> bool {
        replica::select::gap(self.tree, room, node, p).is_ok_and(|gap| gap == 0)
    }

    /// Where it stands, else the nearest point of the ground within [`AT_EDGE`] of it: the walk's own start
    /// (`plan_on`, `View::search`), so a spot ask leaves from where the walk will (0.137 trial: a body pressed on a
    /// stump's edge, its centre a hair off the ground, was refused every target though its walk left from there).
    fn start(&self, node: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.stand(node, p).or_else(|| {
            let m = self.map.get();
            let s = m.spot_near(node, p, AT_EDGE)?;
            let w = m.world(s.piece, s.at);
            let um = |v: [i64; 3]| Vec3::new(v[0] * 1000, v[1] * 1000, v[2] * 1000);
            Some((um(s.at), um(w)))
        })
    }

    /// A spot is at the point asked, in whole mm ([`Map::spot_for`]).
    fn stands_where_asked(&self) -> bool {
        true
    }

    fn passage(&self, node: Id, p: Vec3) -> bool {
        in_passage_indexed(
            self.buildings,
            self.passages,
            self.ground,
            node,
            p,
            self.door,
        )
    }

    fn in_passage_itself(&self, node: Id, p: Vec3) -> bool {
        self.passage_within(node, p, Size::Standard)
    }

    fn walk_ends_on(&self, body: Id, from: (Id, Vec3), node: Id, p: Vec3) -> bool {
        if node != self.ground {
            return true;
        }
        let frame = Frame {
            node: self.ground,
            slot: None,
        };
        let terrain = |at: Vec3| {
            self.surfaces
                .get(&self.ground)
                .and_then(|g| g.place(self.ground, frame, at, Quat::IDENTITY).ok())
                .map_or(0, |b| b.pose.position.y)
        };
        let levels = Levels {
            tree: self.tree,
            map: self.map.get(),
            surfaces: self.surfaces,
            ground: self.ground,
        };
        let Some((_, gap, level, _)) = levels.keyed(from, self.has(body), p, terrain) else {
            return true;
        };
        level == node && !levels.over_edge(from, gap, p)
    }

    fn mouth(&self, node: Id, p: Vec3) -> bool {
        self.mouths
            && in_mouth_indexed(
                self.buildings,
                self.passages,
                self.ground,
                node,
                p,
                self.door,
            )
    }

    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        // A straight walk on the surface (N6's walk, as the next corner is found), else N5's route.
        if an == bn
            && let Some(s) = self.surfaces.get(&an)
            && let Ok(mut body) = s.place(
                an,
                Frame {
                    node: an,
                    slot: None,
                },
                a,
                Quat::IDENTITY,
            )
            && s.step(&mut body, walk([b.x - a.x, b.z - a.z]), 1_000_000, 0)
                .is_ok()
            && [body.pose.position.x, body.pose.position.z] == [b.x, b.z]
        {
            return Some(flat(a, b));
        }
        let from = self.map.get().spot_near(an, a, AT_EDGE)?;
        let to = self.map.get().spot_near(bn, b, AT_EDGE)?;
        // Pieces no portal or link joins: no route, decided without a search (a failed search walks the whole part
        // it starts in, twice; #4072).
        if !self.map.get().may_reach(from.piece, to.piece) {
            return None;
        }
        // A place up a ladder is a place (racks T6: a frame's standing place): the walk there is the body's, which
        // still needs the climb.
        if let Some(reach) = self.walks.again(from) {
            return Some(self.map.reached(reach, self.tree, to)? as i64 * 1000);
        }
        let r = self.map.route(self.tree, from, to, HANDS | CLIMB).ok()?;
        // As a body could walk it, not by the coarse search's middles of the squares' edges (#5012's short walk).
        Some(self.map.walked(&r, from, to) as i64 * 1000)
    }

    fn may_reach(&self, an: Id, a: Vec3, bn: Id, b: Vec3) -> bool {
        let m = self.map.get();
        match (m.spot_near(an, a, AT_EDGE), m.spot_near(bn, b, AT_EDGE)) {
            (Some(from), Some(to)) => m.may_reach(from.piece, to.piece),
            _ => true,
        }
    }

    /// A crowded target overflows onto the open ground round its point, never into a room: on the open ground as it
    /// is, and from a floor (a bandstand's, a room's) its point taken into the ground's frame by its node's own pieces
    /// (A2-5). The routes carry no rule for who may enter a room, so a floor's own ground is not used.
    fn overflow_at(&self, node: Id, p: Vec3) -> Vec<(Id, Vec3)> {
        if node == self.ground {
            return vec![(node, p)];
        }
        let m = self.map.get();
        let Some(s) = m.spot_near(node, p, OVERFLOW_FIND) else {
            return Vec::new();
        };
        let w = m.world(s.piece, [p.x / 1000, p.y / 1000, p.z / 1000]);
        vec![(
            self.ground,
            Vec3::new(w[0] * 1000, w[1] * 1000, w[2] * 1000),
        )]
    }
}
