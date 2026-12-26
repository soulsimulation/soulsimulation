//! The open ground's fixed geometry, kept between readings (#9440). Read whole it takes seconds of a large world's
//! ticks for one carried load; between two readings nearly nothing of it changes. So each of the ground's children keeps
//! what it gave, beside everything it was read from: every node under it, with its fields, its place and its slot. A
//! reading goes over the nodes, reads again the children where one is not as it was, and gives what a reading afresh
//! gives ([`Fixed::afresh`], held to it in every debug build). Nothing has to say what changed, so nothing can forget to.
//!
//! One part looks past its own child: a floor's treads keep clear of what stands about them. A floor that has some keeps
//! the box it asked its neighbours about, and is read again when anything that may reach into that box has changed, as
//! it was or as it is ([`may_fill`]).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use replica::encode::Value;
use replica::ids::Id;
use replica::pose::Vec3;
use replica::tree::{Entry, Handle, Place, Tree};
use replica::world_model::plain;

use super::{Fixed, Quad, bounds, floor_band};
use crate::ground::scene::{
    Among, Doorway, F_SLOTS, F_SOLIDS, F_WHILE_JOINED, FLOOR, GROUND, ROOM, Scene, Solid, Terrain,
    carried, looks_about, may_fill, meets, solids_on, xform_to,
};

type Fields = Arc<BTreeMap<u64, Value>>;
type Boxes = Vec<(Quad, [i64; 2])>;

/// A node as it was read, and how many it holds: in the order they are gone through these say the subtree's shape.
struct Read {
    node: Handle,
    fields: Fields,
    slot: Option<u64>,
    holds: usize,
    /// Where it was; `None` where no box or floor is in it and nothing set in a place (a body, a crew and what it
    /// carries), so that one who walks about changes nothing here.
    place: Option<Option<Place>>,
    /// A floor's links or a room's: a doorway that does not read makes its floor no ground.
    links: Option<Vec<Entry>>,
}

/// What is at a node and below it, of what is on the ground: any box or floor, and any thing set in a place.
#[derive(Clone, Copy, Default)]
struct On {
    shaped: bool,
    set: bool,
}

/// Reads what is at `h` and below it into `out`, and says what of it is on the ground. A thing being carried is nowhere
/// on it, nor what it holds.
fn read_below(tree: &Tree, h: Handle, held: bool, out: &mut Vec<Read>) -> Option<On> {
    let (n, kids) = (tree.node(h)?, tree.children(h)?);
    let held = held || carried(tree, h);
    let k = plain(n.kind().as_str());
    let floor = k == FLOOR || k == ROOM;
    let at = out.len();
    out.push(Read {
        node: h,
        fields: Arc::clone(n.shared_fields()),
        slot: n.slot(),
        holds: kids.len(),
        place: None,
        links: floor.then(|| tree.links_of(h).unwrap_or(&[]).to_vec()),
    });
    let mut on = On {
        shaped: !held && (floor || n.fields().contains_key(&F_SOLIDS)),
        set: !held && n.slot().is_some(),
    };
    for &c in kids {
        let below = read_below(tree, c, held, out)?;
        on.shaped |= below.shaped;
        on.set |= below.set;
    }
    out[at].place = (on.shaped || on.set).then(|| n.place());
    Some(on)
}

/// Whether what is at `h` and below it is what `read` says, in its order. Fields are the same when they are the same
/// copy: a tree writes to a copy of its own while another holds one, and `read` holds one.
fn as_read<'a>(tree: &Tree, h: Handle, read: &mut impl Iterator<Item = &'a Read>) -> bool {
    let Some(((r, n), kids)) = read.next().zip(tree.node(h)).zip(tree.children(h)) else {
        return false;
    };
    r.node == h
        && Arc::ptr_eq(&r.fields, n.shared_fields())
        && r.slot == n.slot()
        && r.holds == kids.len()
        && r.place.is_none_or(|p| p == n.place())
        && (r.links.as_ref()).is_none_or(|l| tree.links_of(h).is_some_and(|now| now == l))
        && kids.iter().all(|&c| as_read(tree, c, read))
}

/// The lowest floor of one building: the node that holds it, the floor, its boxes, and whether they may depend on what
/// stands about it.
struct Lowest {
    of: Handle,
    floor: Handle,
    /// None until read, and again once what it depends on has changed.
    boxes: Option<Boxes>,
    about: bool,
    /// The box its neighbours were asked about when it was read: what does not reach into it changes nothing here.
    /// None where it asked about none.
    asked: Option<[i64; 4]>,
}

/// One child of the ground: what was read, how far it may reach, its boxes that stand on the ground, its buildings'
/// lowest floors, whether it has any box or floor at all, and whether anything in it is set in a place.
///
/// `lies` says that it is a sheet lying on the ground that is a floor only while nothing lies over it
/// ([`crate::ground::scene::braced`]): what comes over it changes it, though nothing in it changed.
struct Child {
    read: Vec<Read>,
    fill: [i64; 4],
    solids: Vec<Solid>,
    lowest: Vec<Lowest>,
    shaped: bool,
    set: bool,
    lies: bool,
}

impl Child {
    fn of(tree: &Tree, ground: Handle, c: Handle) -> Result<Child, String> {
        let mut read = Vec::new();
        // Any box or floor, a thing's on a place too: a neighbour's treads keep clear of it (`near_of`).
        let On { shaped, set } =
            read_below(tree, c, false, &mut read).ok_or("a node that is gone")?;
        let mut solids = Vec::new();
        solids_on(tree, c, ground, &mut solids)?;
        let mut out = Child {
            read,
            fill: may_fill(tree, ground, c),
            lowest: Vec::new(),
            shaped,
            set,
            lies: lies_a_floor(tree, c),
            solids,
        };
        let mut lowest: BTreeMap<Handle, (i64, Handle)> = BTreeMap::new();
        let mut stack = vec![c];
        while let Some(h) = stack.pop() {
            if carried(tree, h) {
                continue;
            }
            for &k in tree.children(h).ok_or("a node that is gone")? {
                if carried(tree, k) || !is_floor(tree, k) {
                    stack.push(k);
                    continue;
                }
                let y = xform_to(tree, k, ground)?.pos.y;
                let e = lowest.entry(h).or_insert((y, k));
                if y < e.0 {
                    *e = (y, k);
                }
            }
        }
        for (of, (_, floor)) in lowest {
            out.lowest.push(Lowest {
                of,
                floor,
                boxes: None,
                about: looks_about(tree, floor, ground),
                asked: None,
            });
        }
        Ok(out)
    }

    fn unchanged(&self, tree: &Tree, c: Handle) -> bool {
        let mut read = self.read.iter();
        as_read(tree, c, &mut read) && read.next().is_none()
    }
}

/// All that is kept of one ground.
struct Kept {
    fields: Fields,
    terrain: Option<Terrain>,
    doorways: Vec<Doorway>,
    children: BTreeMap<Handle, Child>,
    fixed: Fixed,
}

thread_local! {
    /// By ground. A thread that reads frozen copies keeps its own: nothing waits for another's reading.
    static KEPT: RefCell<BTreeMap<Id, Kept>> = const { RefCell::new(BTreeMap::new()) };
}

/// The open ground `ground`'s fixed geometry as `tree` holds it now; `None` for any other node, and where something of
/// it cannot be read, which [`Fixed::afresh`] then says.
pub(super) fn of(tree: &Tree, ground: Id) -> Option<Result<Fixed, String>> {
    let Some(gh) = tree.handle(ground) else {
        KEPT.with(|k| k.borrow_mut().remove(&ground));
        return None;
    };
    if plain(tree.node(gh)?.kind().as_str()) != GROUND || crate::ground::scene::without_under() {
        return None;
    }
    let was = KEPT.with(|k| k.borrow_mut().remove(&ground));
    let kept = again(tree, gh, was).ok()?;
    let fixed = kept.fixed.clone();
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        // A ground that is gone keeps nothing.
        k.retain(|&g, _| tree.handle(g).is_some());
        k.insert(ground, kept);
    });
    as_afresh(tree, ground, &fixed);
    Some(Ok(fixed))
}

/// A tree that is only read for a while ([`at_one_time`]), and what was read of its grounds in that time.
struct OneTime {
    /// Only compared: the tree is borrowed as long as this stands, so no other can lie at its address.
    tree: *const Tree,
    read: BTreeMap<Id, Fixed>,
}

thread_local! {
    static ONE_TIME: RefCell<Option<OneTime>> = const { RefCell::new(None) };
}

/// [`Fixed::at_one_time`].
pub(super) fn at_one_time<T>(tree: &Tree, look: impl FnOnce() -> T) -> T {
    /// The time about this one goes on when it ends, by a panic too.
    struct About(Option<OneTime>);
    impl Drop for About {
        fn drop(&mut self) {
            let about = self.0.take();
            ONE_TIME.with(|o| *o.borrow_mut() = about);
        }
    }
    let read = BTreeMap::new();
    let _about = About(ONE_TIME.replace(Some(OneTime { tree, read })));
    look()
}

/// What was read of `ground` in this time, where there is one for `tree`.
pub(super) fn read_already(tree: &Tree, ground: Id) -> Option<Fixed> {
    let fixed = ONE_TIME.with(|o| {
        let o = o.borrow();
        let now = o.as_ref().filter(|o| std::ptr::eq(o.tree, tree))?;
        now.read.get(&ground).cloned()
    })?;
    as_afresh(tree, ground, &fixed);
    Some(fixed)
}

pub(super) fn keep_for_now(tree: &Tree, ground: Id, fixed: &Fixed) {
    ONE_TIME.with(|o| {
        if let Some(now) = o.borrow_mut().as_mut()
            && std::ptr::eq(now.tree, tree)
        {
            now.read.insert(ground, fixed.clone());
        }
    });
}

/// A debug build holds what was read to a reading afresh.
fn as_afresh(tree: &Tree, ground: Id, fixed: &Fixed) {
    debug_assert!(
        Fixed::afresh(&tree.frozen(), ground).is_ok_and(|f| f == *fixed),
        "the kept geometry of the ground is not the ground's"
    );
}

/// An open ground's fixed geometry with everything it was read from, for one thread to hand to another (#9812): the other
/// need not read the ground again, it asks whether a part of it is still so ([`Reading::still`]).
pub struct Reading(Kept);

impl Reading {
    /// `ground` read whole; none where it is no open ground, or something of it cannot be read.
    pub fn of(tree: &Tree, ground: Id) -> Option<Reading> {
        let gh = tree.handle(ground)?;
        let open = plain(tree.node(gh)?.kind().as_str()) == GROUND;
        if !open || crate::ground::scene::without_under() {
            return None;
        }
        let kept = again(tree, gh, None).ok()?;
        as_afresh(tree, ground, &kept.fixed);
        Some(Reading(kept))
    }

    pub fn fixed(&self) -> &Fixed {
        &self.0.fixed
    }

    /// Whether `tree` still has in `area` (x and z on the ground, µm: least, then most) what was read there: the same
    /// boxes and nothing else, and everything set in a place there as it was, each reaching at most `far` from where it
    /// is set. `but` is a child of the ground that was left out as it was read, and is still. It looks at every node
    /// once, and reads only the children that changed. What changed elsewhere changes nothing here.
    pub fn still(&self, tree: &Tree, ground: Id, but: Id, area: [i64; 4], far: i64) -> bool {
        let Some(mut about) = self.changed(tree, ground, but, far) else {
            return false;
        };
        if about.is_empty() {
            return true;
        }
        let kids = || self.0.children.values();
        // As `again` has it: a sheet is changed by what has come over it, or gone, and a floor by what stands about it.
        about.extend(over(&about, kids()));
        let near = kids().filter(|k| meets(k.fill, area));
        let asked = near.flat_map(|k| k.lowest.iter().filter_map(|l| l.asked));
        let within: Vec<_> = std::iter::once(area).chain(asked).collect();
        !about.iter().any(|a| within.iter().any(|b| meets(*a, *b)))
    }

    /// How far each thing that is not as it was read may have reached, and may reach now; none where the ground itself or
    /// a doorway onto it changed, or something of it cannot be read.
    fn changed(&self, tree: &Tree, ground: Id, but: Id, far: i64) -> Option<Vec<[i64; 4]>> {
        let was = &self.0;
        let gh = tree.handle(ground)?;
        if !Arc::ptr_eq(&was.fields, tree.node(gh)?.shared_fields())
            || Scene::ground_doorways(tree, gh).ok()? != was.doorways
        {
            return None;
        }
        let (but, kids) = (tree.handle(but), tree.children(gh)?);
        let mut about = Vec::new();
        let mut reached = |k: &Child| {
            if k.shaped || k.set {
                let [x0, z0, x1, z1] = k.fill;
                let more = if k.set { far } else { 0 };
                about.push([
                    x0.saturating_sub(more),
                    z0.saturating_sub(more),
                    x1.saturating_add(more),
                    z1.saturating_add(more),
                ]);
            }
        };
        let mut found = 0;
        for &c in kids.iter().filter(|c| Some(**c) != but) {
            let old = was.children.get(&c);
            found += usize::from(old.is_some());
            if old.is_some_and(|k| k.unchanged(tree, c)) {
                continue;
            }
            if is_floor(tree, c) {
                return None;
            }
            old.into_iter().for_each(&mut reached);
            reached(&Child::of(tree, gh, c).ok()?);
        }
        if found < was.children.len() {
            let kids: BTreeSet<Handle> = kids.iter().copied().collect();
            let gone = was.children.iter().filter(|(c, _)| !kids.contains(c));
            gone.for_each(|(_, k)| reached(k));
        }
        Some(about)
    }
}

/// How far each of the sheets among `kids` reaches ([`Child::lies`]) that any of `about` may have come over, or gone.
fn over<'a>(about: &[[i64; 4]], kids: impl Iterator<Item = &'a Child>) -> Vec<[i64; 4]> {
    let sheets = kids.filter(|k| k.lies).map(|k| k.fill);
    sheets
        .filter(|f| about.iter().any(|a| meets(*a, *f)))
        .collect()
}

fn again(tree: &Tree, gh: Handle, was: Option<Kept>) -> Result<Kept, String> {
    let ground = tree.node(gh).ok_or("the ground")?;
    let fields = Arc::clone(ground.shared_fields());
    let slots = |f: &Fields| f.get(&F_SLOTS).cloned();
    // Another terrain leaves the children's boxes as they are; other slots may say otherwise who is carried.
    let was = was.filter(|k| slots(&k.fields) == slots(&fields));
    let mut changed = was
        .as_ref()
        .is_none_or(|k| !Arc::ptr_eq(&k.fields, &fields));
    let mut kept = match was {
        Some(k) if !changed => k,
        was => Kept {
            fields,
            terrain: Terrain::of(tree, ground.id())?,
            doorways: Vec::new(),
            children: was.map_or_else(BTreeMap::new, |k| k.children),
            fixed: Fixed::new(Vec::new()),
        },
    };
    let kids = tree.children(gh).ok_or("the ground")?;
    let mut old = std::mem::take(&mut kept.children);
    // How far what has changed may have reached, and may reach now.
    let mut about: Vec<[i64; 4]> = Vec::new();
    for &c in kids {
        let child = match old.remove(&c) {
            Some(k) if k.unchanged(tree, c) => k,
            was => {
                if is_floor(tree, c) {
                    return Err("a floor of the ground's own".into());
                }
                let new = Child::of(tree, gh, c)?;
                about.extend(
                    was.iter()
                        .chain([&new])
                        .filter(|k| k.shaped)
                        .map(|k| k.fill),
                );
                new
            }
        };
        kept.children.insert(c, child);
    }
    about.extend(old.values().filter(|k| k.shaped).map(|k| k.fill));
    let doorways = Scene::ground_doorways(tree, gh)?;
    let everywhere = changed || doorways != kept.doorways;
    changed = everywhere || !about.is_empty();
    if changed {
        // A sheet that is a floor while nothing lies over it is changed by what has come over it, or gone.
        about.extend(over(&about, kept.children.values()));
        for k in kept.children.values_mut() {
            // Such a sheet asked about nothing if it was no floor when it was read.
            let sheet = k.lies.then_some(k.fill);
            for l in k.lowest.iter_mut().filter(|l| l.about) {
                let mut within = [sheet, l.asked].into_iter().flatten();
                if everywhere || within.any(|b| about.iter().any(|a| meets(*a, b))) {
                    l.boxes = None;
                }
            }
        }
        let fills: Vec<(Handle, [i64; 4])> =
            kids.iter().map(|c| (*c, kept.children[c].fill)).collect();
        for l in kept.children.values_mut().flat_map(|k| &mut k.lowest) {
            if l.boxes.is_none() {
                let asked = Cell::new(None);
                let among = |b: [i64; 4]| -> Vec<Handle> {
                    let all = asked.get().map_or(b, |a: [i64; 4]| {
                        let [x0, z0, x1, z1] = a;
                        [x0.min(b[0]), z0.min(b[1]), x1.max(b[2]), z1.max(b[3])]
                    });
                    asked.set(Some(all));
                    let near = fills.iter().filter(|(_, f)| meets(*f, b));
                    near.map(|(c, _)| *c).collect()
                };
                l.boxes = Some(on_lowest(tree, gh, l.floor, Some(&among))?);
                l.asked = asked.get();
            }
        }
        // As a reading afresh has them: each child's own, in their order, then the lowest floors' by who holds them.
        let mut lowest: Vec<&Lowest> = kept.children.values().flat_map(|k| &k.lowest).collect();
        lowest.sort_by_key(|l| l.of);
        let t = kept.terrain.as_ref();
        let own = kids.iter().flat_map(|c| &kept.children[c].solids);
        let own = own.filter_map(|s| over_ground(t, s));
        let on_floors = lowest
            .into_iter()
            .flat_map(|l| l.boxes.iter().flatten())
            .copied();
        let (quads, heights) = own.chain(on_floors).unzip();
        kept.fixed = Fixed::with_heights(quads, heights);
        kept.doorways = doorways;
    }
    Ok(kept)
}

/// Whether the ground's child `c` holds a floor that is one only while nothing lies over it.
fn lies_a_floor(tree: &Tree, c: Handle) -> bool {
    let mut kids = tree.children(c).unwrap_or(&[]).iter();
    kids.any(|&k| {
        let node = tree.node(k).filter(|_| is_floor(tree, k));
        node.is_some_and(|n| n.fields().contains_key(&F_WHILE_JOINED))
    })
}

fn is_floor(tree: &Tree, h: Handle) -> bool {
    tree.node(h)
        .is_some_and(|n| plain(n.kind().as_str()) == FLOOR)
}

/// A box standing on the open ground, read against the ground's height under its middle (on the terrain `t`, raised or
/// sloped); none where it does not rise above it.
pub(super) fn over_ground(t: Option<&Terrain>, s: &Solid) -> Option<(Quad, [i64; 2])> {
    let c = s
        .ring
        .iter()
        .fold([0, 0], |a, p| [a[0] + p[0] / 4, a[1] + p[1] / 4]);
    let g = Terrain::ground(t, c[0], c[1], s.y0);
    // A load can hang below a walking step or extend above the workers.
    (s.y1 > g).then_some((s.ring, [s.y0 - g, s.y1 - g]))
}

/// The boxes of `thing` and of what it holds, as they are among those of `ground`: over the open ground's height under
/// each, or on a floor over `level`, its surface. None where it does not stand on that ground.
pub(super) fn own(tree: &Tree, ground: Id, level: Option<i64>, thing: Id) -> Result<Boxes, String> {
    let gh = tree.handle(ground).ok_or("no such ground")?;
    let up = |h: &Handle| tree.handle(tree.node(*h)?.parent()?);
    let Some(h) = tree.handle(thing) else {
        return Ok(Vec::new());
    };
    if !std::iter::successors(Some(h), up).any(|h| h == gh) {
        return Ok(Vec::new());
    }
    let mut all = Vec::new();
    solids_on(tree, h, gh, &mut all)?;
    let Some(about) = all.iter().map(|s| bounds(&s.ring)).reduce(|a, b| {
        let [x0, z0, x1, z1] = a;
        [x0.min(b[0]), z0.min(b[1]), x1.max(b[2]), z1.max(b[3])]
    }) else {
        return Ok(Vec::new());
    };
    if let Some(level) = level {
        let over = |s: &Solid| (s.ring, [s.y0 - level, s.y1 - level]);
        return Ok(all.iter().map(over).collect());
    }
    let t = Terrain::within(tree, ground, about)?;
    let over = |s: &Solid| over_ground(t.as_ref(), s);
    Ok(all.iter().filter_map(over).collect())
}

/// The boxes on the lowest floor `h` of a building, on the plan of the ground `gh` it stands on.
pub(super) fn on_lowest(tree: &Tree, gh: Handle, h: Handle, among: Among) -> Result<Boxes, String> {
    let id = tree.node(h).ok_or("a node that is gone")?.id();
    let x = xform_to(tree, h, gh)?;
    let mut out = Vec::new();
    // Ground cover (a footpath, a lawn) is walked as the open ground and has no scene of its own.
    let Ok(s) = Scene::of_among(tree, id, among) else {
        return Ok(out);
    };
    for b in &s.solids {
        let Some(band) = floor_band(b.y0, b.y1, s.surfaces.iter().map(|f| f.y)) else {
            continue;
        };
        let mut q = [[0; 2]; 4];
        for (k, v) in b.ring.iter().enumerate() {
            let p = x.point(Vec3::new(v[0], 0, v[1]))?;
            q[k] = [p.x, p.z];
        }
        out.push((q, band));
    }
    Ok(out)
}
