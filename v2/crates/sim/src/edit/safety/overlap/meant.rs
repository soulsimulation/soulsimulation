//! What an edit puts through other things on purpose (#11654): half a ship in a house, a rock through a wall. The edit says
//! it of an operation ([`replica::edit::Through`]), and it goes for the whole thing that this puts, with all it holds.
//!
//! - **It lets the thing stand, and nothing else.** Whatever else an edit is refused for is asked as without it.
//! - **Never through a build.** A pair in which one is an assembly, or a part of one, is refused as before: a joint is
//!   judged by where its parts are ([`Overlap::on_purpose`], on the commit tick, by the world's structure rule).
//! - **What stands on a building's floor is that building's.** A building's floors are cut by its own things alone, so
//!   whoever is in there would walk through anything else, and it would bury nobody. So what goes through a building and
//!   stands on a floor of it, in a body's height, has to be in that building ([`Apart`]); as a thing of it, it cuts its
//!   floors and the open ground outside. Through one building's floors it is refused with where it is in that building's
//!   frame, for the same edit to put it there; on the floors of two at once it is refused.
//! - **What is past its building is not in a room of it.** What a floor node or a room holds is no part of the open ground:
//!   its half outside would be walked through. So it has to be in the building itself, and is refused the same way.
//! - **Only what stands by itself is put there.** A mast stays its ship's: it is refused without a place in the building.

use super::spot::cuts;
use super::*;
use crate::ground::scene::{FLOOR, ROOM, Surface, Terrain, floors_apart, within};
use crate::ground::{BODY_HIGH, STEP};
use crate::structure::Structure;

/// A thing that would stand on a floor of a building that it is not in, or past the floors of the one whose floor or room
/// it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Apart {
    pub thing: Id,
    pub building: Id,
    /// Whether it is the second.
    pub past: bool,
    pub to: To,
}

/// What can be done about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// Put in that building, where it is now: its origin and its turn in the building's frame.
    Here(Vec3, Quat),
    /// It is this other building's already, or would stand on a floor of that too.
    Two(Id),
    /// The change doesn't put it anywhere itself.
    Stays,
}

impl Overlap {
    /// Whether the edit puts one of the two through the other on purpose, and may, in a world whose structure rule is
    /// `structure`.
    pub fn on_purpose(&self, structure: &Structure) -> bool {
        self.meant && self.apart.is_none() && !self.built_in(structure)
    }

    /// Whether one of the two is an assembly, or a part of one, by `structure` or by what it was judged in before.
    pub fn built_in(&self, structure: &Structure) -> bool {
        let mut kinds = self.kinds.iter();
        self.built || kinds.any(|k| structure.is_assembly(k) || structure.is_part(k))
    }

    /// Keeps what `structure` has the two for, where they are judged by another rule too.
    pub fn judged_in(&mut self, structure: &Structure) {
        self.built = self.built_in(structure);
    }
}

impl Apart {
    /// The refusal's text, each thing named by `name`.
    pub fn text_as(&self, name: impl Fn(Id) -> String) -> String {
        let (thing, building) = (name(self.thing), name(self.building));
        let why = match self.past {
            true => format!(
                "in a room or on a floor of {building} and past its outer wall, where people would walk through it"
            ),
            false => format!("on a floor of {building}, whose floors only its own things stand on"),
        };
        match self.to {
            To::Here(at, _) => {
                let [x, y, z] = [at.x, at.y, at.z].map(|v| format!("{:.2}", v as f64 / 1e6));
                let itself = if self.past { " itself" } else { "" };
                format!(
                    "{thing} would stand {why}; next: put it in {building}{itself}, at ({x}, {y}, {z}) m there"
                )
            }
            To::Two(other) => format!(
                "{thing} would stand on a floor of {building} and in {}, and can be in one building only; next: put it \
                 through one of the two",
                name(other)
            ),
            To::Stays => {
                format!("{thing} would stand {why}; next: put the whole of it in {building} first")
            }
        }
    }
}

/// `id` and what holds it, the nearest first, up to the open ground and without it.
fn up(tree: &Tree, ground: Id, id: Id) -> impl Iterator<Item = Id> + '_ {
    std::iter::successors(Some(id), |p| parent(tree, *p)).take_while(move |p| *p != ground)
}

/// Whether `id` is one of `meant`, or in one at any depth.
pub(super) fn is(tree: &Tree, ground: Id, id: Id, meant: &BTreeSet<Id>) -> bool {
    !meant.is_empty() && up(tree, ground, id).any(|p| meant.contains(&p))
}

/// What of the pairs `found` stands on a floor of a building that it is not in, on the world `tree` after the change that
/// puts `meant` through others.
pub(super) fn apart(
    tree: &Tree,
    ground: Id,
    meant: &BTreeSet<Id>,
    found: &mut BTreeMap<(Id, Id), Overlap>,
) {
    let mut looked = Looked {
        tree,
        ground,
        meant,
        floors: BTreeMap::new(),
        boxes: BTreeMap::new(),
        on: BTreeMap::new(),
        past: BTreeMap::new(),
    };
    let mut of: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
    for o in found.values_mut().filter(|o| o.meant) {
        let sides = [(o.thing, o.other), (o.other, o.thing)];
        o.apart = sides.into_iter().find_map(|(a, b)| looked.apart(a, b));
        if let Some(a) = o.apart {
            of.entry(a.thing).or_default().insert(a.building);
        }
    }
    for a in found.values_mut().filter_map(|o| o.apart.as_mut()) {
        let other = of.get(&a.thing).into_iter().flatten();
        if let Some(other) = other.copied().find(|b| *b != a.building)
            && matches!(a.to, To::Here(..))
        {
            a.to = To::Two(other);
        }
    }
}

/// What was read of the things in the pairs so far.
struct Looked<'a> {
    tree: &'a Tree,
    ground: Id,
    meant: &'a BTreeSet<Id>,
    floors: BTreeMap<Id, Vec<Surface>>,
    boxes: BTreeMap<Id, Vec<Solid>>,
    /// Whether a thing stands on a floor of a building, and whether it is past that ([`Looked::past`]).
    on: BTreeMap<(Id, Id), bool>,
    past: BTreeMap<(Id, Id), bool>,
}

impl Looked<'_> {
    /// The nearest that has floors of its own ([`floors_apart`]), of `ids`.
    fn building(&mut self, mut ids: impl Iterator<Item = Id>) -> Option<Id> {
        let (tree, ground) = (self.tree, self.ground);
        let floors = &mut self.floors;
        ids.find(|id| {
            let its = floors.entry(*id);
            !its.or_insert_with(|| floors_apart(tree, *id, ground))
                .is_empty()
        })
    }

    /// `a`, or what it is part of, standing on a floor of the building that `b` is or is in, and not in that; or in a room
    /// or on a floor of that and past it.
    fn apart(&mut self, a: Id, b: Id) -> Option<Apart> {
        let (tree, ground) = (self.tree, self.ground);
        let building = self.building(up(tree, ground, b))?;
        if up(tree, ground, a).skip(1).any(|p| p == building) {
            return self.outside(a, building);
        }
        if a == building || holds(tree, a, building) {
            return None;
        }
        // The whole of it: what the edit puts there on purpose, else as much of what it is in as is not the other's too.
        let its = up(tree, ground, a).filter(|p| *p == a || !holds(tree, *p, b));
        let its: Vec<Id> = its.collect();
        let put = its.iter().rfind(|p| self.meant.contains(*p)).copied();
        let thing = put.or(its.last().copied())?;
        if !self.on_a_floor(thing, building) {
            return None;
        }
        let above = parent(tree, thing)?;
        let other = self.building(up(tree, ground, above));
        let to = match other {
            // A stage in a house: what is in the stage is in both, unless it is past the house too.
            Some(house) if holds(tree, building, house) && !self.past(thing, house) => {
                self.there(put, building)
            }
            Some(other) => To::Two(other),
            None => self.there(put, building),
        };
        Some(Apart {
            thing,
            building,
            past: false,
            to,
        })
    }

    /// What the edit puts there of `a`, which is in `building`: on a floor node of it or in a room, and past it.
    fn outside(&mut self, a: Id, building: Id) -> Option<Apart> {
        let (tree, ground) = (self.tree, self.ground);
        let its = up(tree, ground, a).take_while(|p| *p != building);
        let its: Vec<Id> = its.collect();
        let thing = *its.iter().rfind(|p| self.meant.contains(*p))?;
        let above = || {
            up(tree, ground, thing)
                .skip(1)
                .take_while(|p| *p != building)
        };
        if !above().any(|p| kind_is(tree, p, FLOOR)) || !self.past(thing, building) {
            return None;
        }
        // On a floor of something else in there, a stage, it would have to be in that too.
        let other = self
            .building(above())
            .filter(|o| self.on_a_floor(thing, *o));
        Some(Apart {
            thing,
            building,
            past: true,
            to: other.map_or_else(|| self.there(Some(thing), building), To::Two),
        })
    }

    /// `put`, what the edit puts there, in `building` where it is now: only what stands by itself, on the open ground or on
    /// a floor. What is part of something else stays that.
    fn there(&self, put: Option<Id>, building: Id) -> To {
        let (tree, ground) = (self.tree, self.ground);
        let above = put.and_then(|thing| parent(tree, thing));
        let by_itself = above.is_some_and(|p| {
            let place = p == ground || kind_is(tree, p, FLOOR) || kind_is(tree, p, ROOM);
            place || self.floors.get(&p).is_some_and(|f| !f.is_empty())
        });
        let at = put.filter(|_| by_itself);
        let at = at.and_then(|thing| here(tree, ground, thing, building));
        at.map_or(To::Stays, |(at, turn)| To::Here(at, turn))
    }

    /// The boxes of `thing` and of what it holds, on the open ground.
    fn boxes(&mut self, thing: Id) -> &[Solid] {
        let (tree, ground) = (self.tree, self.ground);
        self.boxes.entry(thing).or_insert_with(|| {
            let at = tree.handle(thing).zip(tree.handle(ground));
            at.map_or(Vec::new(), |(h, ga)| whole(tree, h, ga).own)
        })
    }

    /// Whether a corner of a box of `thing`, or of what it holds, is over the open ground in a body's height, past the
    /// floors and the walls of `building`.
    fn past(&mut self, thing: Id, building: Id) -> bool {
        if let Some(past) = self.past.get(&(thing, building)) {
            return *past;
        }
        let (tree, ground) = (self.tree, self.ground);
        let boxes = self.boxes(thing).to_vec();
        let land = Terrain::within(tree, ground, bounds(boxes.iter()));
        let land = land.ok().flatten();
        let high = |[x, z]: [i64; 2]| land.as_ref().and_then(|t| t.height_at(x, z)).unwrap_or(0);
        let its = tree.handle(building).zip(tree.handle(ground));
        let walls = its.map_or(Vec::new(), |(h, ga)| shape(tree, h, ga).0);
        let floors: Vec<&Surface> = self.floors.get(&building).into_iter().flatten().collect();
        let past = boxes.iter().any(|s| {
            s.ring.iter().any(|p| {
                let y = high(*p);
                let (low, top) = (y + STEP * 1000, y + BODY_HIGH * 1000);
                let met = |s: &Solid| s.y1 > low && s.y0 < top;
                // A floor or a roof over everyone's head there leaves the ground under it open.
                let floor = |f: &&Surface| f.y < top && within(&f.ring, *p, 0);
                let wall = |w: &Solid| met(w) && within(&w.ring, *p, 0);
                met(s) && !floors.iter().any(floor) && !walls.iter().any(wall)
            })
        });
        self.past.insert((thing, building), past);
        past
    }

    /// Whether a box of `thing`, or of what it holds, is over a floor of `building` in a body's height.
    fn on_a_floor(&mut self, thing: Id, building: Id) -> bool {
        if let Some(on) = self.on.get(&(thing, building)) {
            return *on;
        }
        let boxes = self.boxes(thing).to_vec();
        let mut floors = self.floors.get(&building).into_iter().flatten();
        let on = floors.any(|f| {
            let (low, high) = (f.y + STEP * 1000, f.y + BODY_HIGH * 1000);
            let mut boxes = boxes.iter().filter(|s| s.y1 > low && s.y0 < high);
            boxes.any(|s| over(s, &f.ring))
        });
        self.on.insert((thing, building), on);
        on
    }
}

fn kind_is(tree: &Tree, id: Id, kind: &str) -> bool {
    let node = tree.handle(id).and_then(|h| tree.node(h));
    node.is_some_and(|n| plain(n.kind().as_str()) == kind)
}

/// Whether box `s` is over the outline `ring`, in part or whole.
fn over(s: &Solid, ring: &[[i64; 2]]) -> bool {
    let sum = |k: usize| s.ring.iter().map(|p| p[k]).sum::<i64>() / 4;
    let mut edges = (0..ring.len()).map(|k| [ring[k], ring[(k + 1) % ring.len()]]);
    within(ring, [sum(0), sum(1)], 0) || edges.any(|e| cuts(e, &s.ring))
}

/// Where `thing` is in the frame of `building`, and how it is turned there.
fn here(tree: &Tree, ground: Id, thing: Id, building: Id) -> Option<(Vec3, Quat)> {
    let ga = tree.handle(ground)?;
    let at = |id: Id| xform_to(tree, tree.handle(id)?, ga).ok();
    let (thing, building) = (at(thing)?, at(building)?);
    let [w, x, y, z] = building.rot.parts();
    // A half turn turned back is itself.
    let back = match w {
        0 => building.rot,
        _ => Quat::new(w, -x, -y, -z).ok()?,
    };
    Some((building.back(thing.pos).ok()?, back.then(thing.rot).ok()?))
}
