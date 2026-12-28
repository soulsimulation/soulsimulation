//! What a thing on the open ground stands on (#11484): the ground, or a deck laid over it.
//!
//! A deck, a bridge's, a pier's, a stage's or a roof terrace's, is a floor of its own, while a thing put on it may be the
//! ground's in the world's tree: whoever put it there named the ground. A body that comes to the thing stands where the
//! thing stands, so whoever looks for that place asks here ([`deck_under`]) once the way up the tree ends at the ground.
//! And it is as solid there as what is the deck's own: the walk map of each floor of the deck's thing is cut round its
//! boxes ([`boxes_on`], #11503), and cut again when it comes, goes or changes ([`floors_under`]).
//!
//! - **By its foot.** The deck is the one whose top the thing's foot is on ([`ON_TOP`]), or sunk into by less than a
//!   [`STEP`]: nobody is under a deck so near. One whose foot is on the ground stands on the ground, under a bridge or
//!   beside a deck too, and is looked at no further.
//! - **As a whole.** What a thing holds stands where the thing does: a cup on a table, an apple on a stall.
//! - **Not what moves.** A deck that goes somewhere, or can, takes along what is its own. What is the ground's stays
//!   behind, so it is not on that deck.
//! - **Any raised floor.** A pier's, a stage's, a storey's of a house a creator made: no kind is asked.
//! - Nothing in the world is written for it.

use super::STEP;
use super::scene::{
    F_LINE, F_OUTLINE, F_PLACE_OF, FLOOR, Scene, Solid, Surface, Terrain, Xform, carried, cover_of,
    kind_of, surfaces_of, things_below, tops_of, within, xform_to,
};
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::schedule::{F_COURSE, F_STEER, calls::F_CALLS, course::Course};
use replica::tree::{Handle, Tree};

/// How far a foot may be over the top it stands on, µm.
pub const ON_TOP: i64 = 50_000;

/// How far a foot may be off the ground and be on it all the same, µm: less than the lowest plank lies over it.
const ON_GROUND: i64 = 10_000;

/// A deck something of the open ground stands on.
#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub floor: Id,
    /// From the floor's frame to the ground's.
    to_ground: Xform,
}

impl Deck {
    /// Point `at` of the ground's frame, and the turn `turn` there, in the floor's.
    pub fn carry(&self, at: Vec3, turn: Quat) -> Option<(Vec3, Quat)> {
        let [w, x, y, z] = self.to_ground.rot.parts();
        // Of the two that say one turn, the one that is written.
        let back = Quat::new(w, -x, -y, -z).or_else(|_| Quat::new(-w, x, y, z));
        Some((self.to_ground.back(at).ok()?, back.ok()?.then(turn).ok()?))
    }
}

/// The deck that `thing`, which the open ground `ground` holds itself, stands on. None where that is the ground.
pub fn deck_under(tree: &Tree, ground: Id, thing: Id) -> Option<Deck> {
    let (g, h) = (tree.handle(ground)?, tree.handle(thing)?);
    let foot = foot_of(tree, g, h)?;
    deck_at(tree, g, foot, floors_of(tree, g).filter(|(c, _)| *c != h))
}

/// The floors of what the open ground holds, read once: for whoever asks [`deck_under`] of many things of one tree.
pub struct Floors<'a> {
    tree: &'a Tree,
    ground: Handle,
    /// Each with its thing, and its extent in the ground's frame, µm: the least corner and the greatest.
    all: Vec<(Vec3, Vec3, Handle, Handle)>,
}

impl<'a> Floors<'a> {
    pub fn of(tree: &'a Tree, ground: Id) -> Option<Floors<'a>> {
        let g = tree.handle(ground)?;
        let all = floors_of(tree, g).filter_map(|(c, f)| {
            let tops = surfaces_of(tree, f, &xform_to(tree, f, g).ok()?).ok()?;
            let ends = tops
                .iter()
                .flat_map(|s| s.ring.iter().map(|[x, z]| Vec3::new(*x, s.y, *z)));
            let (low, high) = ends.fold(None, |of: Option<(Vec3, Vec3)>, p| {
                let (a, b) = of.unwrap_or((p, p));
                Some((
                    Vec3::new(a.x.min(p.x), a.y.min(p.y), a.z.min(p.z)),
                    Vec3::new(b.x.max(p.x), b.y.max(p.y), b.z.max(p.z)),
                ))
            })?;
            Some((low, high, c, f))
        });
        Some(Floors {
            tree,
            ground: g,
            all: all.collect(),
        })
    }

    /// As [`deck_under`].
    pub fn under(&self, thing: Id) -> Option<Deck> {
        let h = self.tree.handle(thing)?;
        let foot = foot_of(self.tree, self.ground, h)?;
        let near = self.all.iter().filter(|(low, high, c, _)| {
            *c != h
                && (low.x..=high.x).contains(&foot.x)
                && (low.z..=high.z).contains(&foot.z)
                && (low.y - STEP * 1000..=high.y + ON_TOP).contains(&foot.y)
        });
        deck_at(self.tree, self.ground, foot, near.map(|&(.., c, f)| (c, f)))
    }
}

/// Whether `thing`, which the open ground `ground` holds itself, has its foot on the land, `land` giving its height at a
/// point. Nearly everything has: a town, which has the land read already, asks this before any deck.
pub fn on_land(tree: &Tree, ground: Id, thing: Id, land: impl Fn(i64, i64) -> Option<i64>) -> bool {
    let foot = || foot_of(tree, tree.handle(ground)?, tree.handle(thing)?);
    foot().is_some_and(|foot| rests(foot, land(foot.x, foot.z)))
}

/// Whether a foot at `foot` rests on the land, which is `land` high there: 0 where there is none.
fn rests(foot: Vec3, land: Option<i64>) -> bool {
    (foot.y - land.unwrap_or(0)).abs() <= ON_GROUND
}

/// As [`deck_under`], of the floors `floors` alone: a town asks of those it has as ground.
pub fn deck_among(
    tree: &Tree,
    ground: Id,
    thing: Id,
    floors: impl Iterator<Item = Id>,
) -> Option<Deck> {
    let (g, h) = (tree.handle(ground)?, tree.handle(thing)?);
    let foot = foot_of(tree, g, h)?;
    let up = |h: Handle| tree.handle(tree.node(h)?.parent()?);
    let floors = floors.filter_map(|f| {
        let f = tree.handle(f)?;
        let of = up(f)?;
        (of != h && of != g && up(of)? == g).then_some((of, f))
    });
    deck_at(tree, g, foot, floors)
}

/// Where `h` stands in the frame of the open ground `g`, which holds it. None for what is held or carried by something
/// else, for what is laid along a line or over an area: that is the ground's, and its node is not where it lies; and for
/// what goes on a course, whose node is where it began. One whose course has ended stands where it was left.
fn foot_of(tree: &Tree, g: Handle, h: Handle) -> Option<Vec3> {
    let n = tree.node(h)?;
    let laid = |f| n.fields().contains_key(&f);
    let apart = n.parent() != Some(tree.node(g)?.id())
        || [F_LINE, F_OUTLINE, F_PLACE_OF].into_iter().any(laid)
        || n.fields()
            .get(&F_COURSE)
            .is_some_and(|c| Course::read(c).is_some())
        || carried(tree, h);
    (!apart).then(|| xform_to(tree, h, g).ok())?.map(|x| x.pos)
}

/// The floors of what the open ground `g` holds, each with its thing.
fn floors_of(tree: &Tree, g: Handle) -> impl Iterator<Item = (Handle, Handle)> + '_ {
    let things = tree.children(g).unwrap_or(&[]).iter();
    things.flat_map(|&c| {
        let kids = tree.children(c).unwrap_or(&[]).iter();
        let floors = kids.filter(|f| kind_of(tree, **f) == FLOOR);
        floors.map(move |&f| (c, f))
    })
}

/// The deck whose top a foot at `foot` of the open ground `g`'s frame is on, of `floors`, each with its thing: the
/// nearest, the first of two as near. The planks are asked first, and the terrain only where there are some: this is
/// asked for every thing.
fn deck_at(
    tree: &Tree,
    g: Handle,
    foot: Vec3,
    floors: impl Iterator<Item = (Handle, Handle)>,
) -> Option<Deck> {
    let mut on: Vec<(i64, Handle, Handle)> = floors
        .filter_map(|(c, f)| Some((off_top(tree, g, f, foot)?, c, f)))
        .collect();
    if on.is_empty() {
        return None;
    }
    let terrain = Terrain::under(tree, tree.node(g)?.id(), &[[foot.x, foot.z]]).ok()?;
    if rests(foot, terrain.and_then(|t| t.height_at(foot.x, foot.z))) {
        return None;
    }
    let stays = |h: Handle| {
        let moves = |f| tree.node(h).is_some_and(|n| n.fields().contains_key(&f));
        !carried(tree, h) && ![F_COURSE, F_STEER, F_CALLS].into_iter().any(moves)
    };
    on.sort_by_key(|(off, ..)| *off);
    let on = on
        .into_iter()
        .find(|(_, c, f)| stays(*c) && own_floor(tree, g, *f) == Some(true));
    let (_, _, f) = on?;
    Some(Deck {
        floor: tree.node(f)?.id(),
        to_ground: xform_to(tree, f, g).ok()?,
    })
}

/// The height, µm of the ground's frame, of the lowest floor that lies over the foot of `thing` and more than a [`STEP`]
/// higher, where the ground `ground` holds the thing. None where none does.
pub fn top_over(tree: &Tree, ground: Id, thing: Id) -> Option<i64> {
    let (g, h) = (tree.handle(ground)?, tree.handle(thing)?);
    let foot = foot_of(tree, g, h)?;
    let floors = floors_of(tree, g).filter(|(c, _)| *c != h);
    let tops = floors.filter_map(|(_, f)| surfaces_of(tree, f, &xform_to(tree, f, g).ok()?).ok());
    let over = |s: &Surface| s.y - foot.y > STEP * 1000 && within(&s.ring, [foot.x, foot.z], 0);
    tops.flatten().filter(over).map(|s| s.y).min()
}

/// The boxes of what the open ground `g` holds and stands on a floor of `thing`, in the frame of `thing`: every floor of it
/// is cut round them, as round what `thing` holds itself.
pub(super) fn boxes_on(tree: &Tree, g: Handle, thing: Handle) -> Result<Vec<Solid>, String> {
    let on = things_on(tree, g, thing).unwrap_or_default();
    if on.is_empty() {
        return Ok(Vec::new());
    }
    let mut s = Scene::default();
    for c in on {
        things_below(tree, c, g, false, &mut s, None)?;
    }
    let to_ground = xform_to(tree, thing, g)?;
    for b in &mut s.solids {
        let at = |p: &[i64; 2], y| to_ground.back(Vec3::new(p[0], y, p[1]));
        let [low, high] = [b.y0, b.y1];
        (b.y0, b.y1) = (at(&b.ring[0], low)?.y, at(&b.ring[0], high)?.y);
        for p in &mut b.ring {
            let q = at(p, low)?;
            *p = [q.x, q.z];
        }
    }
    Ok(s.solids)
}

/// What the open ground `g` holds and stands on a floor of `thing`, which it holds too.
fn things_on(tree: &Tree, g: Handle, thing: Handle) -> Option<Vec<Handle>> {
    let (ground, deck) = (tree.node(g)?.id(), tree.node(thing)?);
    if deck.parent() != Some(ground) {
        return None;
    }
    let x = xform_to(tree, thing, g).ok()?;
    let floors = tree.children(thing)?.iter();
    let floors = floors.filter(|f| kind_of(tree, **f) == FLOOR);
    let tops: Vec<Surface> = floors
        .filter_map(|f| surfaces_of(tree, *f, &x).ok())
        .flatten()
        .collect();
    // Nearly nothing is: seen from where a thing's node is alone, before anything else is read of it.
    let near = |p: Vec3| {
        let over = |s: &Surface| on_top(p.y - s.y) && within(&s.ring, [p.x, p.z], 0);
        tops.iter().any(over)
    };
    let stands = |c: &Handle| {
        let n = tree.node(*c)?;
        if *c == thing || n.slot().is_none() && !near(n.place()?.position) {
            return None;
        }
        let floor = deck_under(tree, ground, n.id())?.floor;
        (tree.node(tree.handle(floor)?)?.parent() == Some(deck.id())).then_some(*c)
    };
    Some(tree.children(g)?.iter().filter_map(stands).collect())
}

/// The floors whose walk maps are cut round one of `things`, which the open ground `ground` holds itself: all those of the
/// thing whose floor it stands on.
pub(super) fn floors_under(tree: &Tree, ground: Id, things: &[Id]) -> Option<Vec<Id>> {
    let g = tree.handle(ground)?;
    let feet: Vec<(Id, Vec3)> = things
        .iter()
        .filter_map(|&id| Some((id, foot_of(tree, g, tree.handle(id)?)?)))
        .collect();
    // The land is read once for all of them, and nearly all stand on it.
    let at: Vec<[i64; 2]> = feet.iter().map(|(_, p)| [p.x, p.z]).collect();
    let land = Terrain::under(tree, ground, &at).ok()?;
    let height = |p: &Vec3| land.as_ref().and_then(|t| t.height_at(p.x, p.z));
    let mut out = Vec::new();
    for (id, _) in feet.iter().filter(|(_, p)| !rests(*p, height(p))) {
        let Some(deck) = deck_under(tree, ground, *id) else {
            continue;
        };
        let of = tree.node(tree.handle(deck.floor)?)?.parent()?;
        let kids = tree.children(tree.handle(of)?)?.iter();
        let floors = kids.filter(|f| kind_of(tree, **f) == FLOOR);
        out.extend(floors.filter_map(|f| Some(tree.node(*f)?.id())));
    }
    Some(out)
}

/// Whether a foot that far over a top is on it.
fn on_top(over: i64) -> bool {
    (-STEP * 1000..=ON_TOP).contains(&over)
}

/// How far `foot` is off the top of floor `f` it is on. None where it is on none.
fn off_top(tree: &Tree, g: Handle, f: Handle, foot: Vec3) -> Option<i64> {
    let on = |y: i64| on_top(foot.y - y);
    let x = xform_to(tree, f, g).ok()?;
    // Most are of another height, or elsewhere: seen before their outlines are read.
    if !tops_of(tree, f).any(|y| on(y + x.pos.y)) {
        return None;
    }
    let tops = surfaces_of(tree, f, &x).ok()?;
    let near = tops
        .iter()
        .filter(|s| on(s.y) && within(&s.ring, [foot.x, foot.z], 0));
    near.map(|s| (s.y - foot.y).abs()).min()
}

/// Whether floor `f` is walked as a floor of its own, not as the ground `g` it covers.
fn own_floor(tree: &Tree, g: Handle, f: Handle) -> Option<bool> {
    let tops = surfaces_of(tree, f, &xform_to(tree, f, g).ok()?).ok()?;
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for [px, pz] in tops.iter().flat_map(|s| &s.ring) {
        bb = [
            bb[0].min(*px),
            bb[1].min(*pz),
            bb[2].max(*px),
            bb[3].max(*pz),
        ];
    }
    let terrain = Terrain::within(tree, tree.node(g)?.id(), bb).ok()?;
    Some(cover_of(tree, f, g, terrain.as_ref()).ok()?.is_none())
}
