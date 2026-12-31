//! What a town's maps are made from: the ground's surfaces and squares, and which of them an edit makes anew.

use super::*;

/// What a rebuild off the clock thread reads besides the tree (#3276): the open ground as cut (each square's pieces,
/// its meets and its doors) and each building read, with its links. Cheap to clone: it is shared, not copied.
pub(super) type TerrainFlags = BTreeMap<(i32, i32), Vec<Vec<bool>>>;

#[derive(Clone)]
pub struct Basis {
    pub(super) size: Size,
    pub(super) classes: BTreeMap<Size, Basis>,
    pub(super) layout: Arc<SurfaceLayout>,
    pub(super) floors: Arc<BTreeMap<Id, Arc<Surface>>>,
    pub(super) flags: Arc<TerrainFlags>,
    pub(super) open: Arc<OpenCut>,
    /// The open ground's scene by child, to cut again only the squares a change touches (G3b, #3449).
    pub(super) index: Index,
    pub(super) known: Arc<BTreeMap<Id, BTreeSet<Id>>>,
    /// Where each building reaches on the open ground ([`reach`]).
    pub(super) reach: Arc<BTreeMap<Id, [i64; 4]>>,
    /// Where each building's links stand on the open ground ([`ground_ends`]): the tops there place their ends.
    pub(super) ends: Arc<BTreeMap<Id, [i64; 4]>>,
    /// Where each building's loose steps may land on another's floor ([`loose_steps`]); none for one without any.
    pub(super) steps: Arc<BTreeMap<Id, Vec<[i64; 4]>>>,
    /// Where each building's crossings run that the room check held against what stands about them
    /// ([`crate::links::about::Room::near`], #8498): a change there reads it again. Empty with the check off.
    pub(super) crossed: Arc<BTreeMap<Id, Vec<[i64; 4]>>>,
    /// What each building asked of the open ground's pieces as it was read ([`Asked`]): one whose every
    /// answer stands after a change of them is not read again for it (#10130).
    pub(super) asked: Arc<BTreeMap<Id, Arc<[Asked]>>>,
    /// The buildings that share a step with another's floor (#3227): never read again alone.
    pub(super) joined: Arc<BTreeSet<Id>>,
    /// Whether the buildings were read with the room check (#8412, [`Building::read_checked`]): a building read
    /// again is read the same way.
    pub(super) room: bool,
    /// What a part moved that was written without its ground ([`Town::left_behind`]), each with what held it here: the
    /// next change cuts the ground about it too, where it was and where it is (#9242).
    pub(super) behind: Arc<BTreeMap<Id, Option<Id>>>,
}

#[derive(Clone, Default)]
pub(super) struct SurfaceLayout {
    pub(super) count: u32,
    pub(super) squares: BTreeMap<(i32, i32), Vec<u32>>,
}

#[derive(Clone)]
pub(super) struct OpenCut {
    /// Whether it is cut only near its parts ([`OpenGround::apart`]).
    pub(super) apart: bool,
    pub(super) headroom: Arc<crate::ground::Headroom>,
    pub(super) squares: BTreeMap<(i32, i32), Arc<Vec<Piece>>>,
    pub(super) meets: Vec<SquareMeet>,
    pub(super) doors: BTreeMap<Id, Id>,
    /// The terrain, as the cut and the index read it: no tops.
    pub(super) terrain: Option<Arc<Terrain>>,
    /// The same terrain with the tops of the ground cover over it (#5906): the height a body on the open ground stands
    /// at reads them ([`Terrain::with_tops`]), and so does a link's end there, where a crossing stands it (#6817).
    pub(super) tops: Option<Arc<Terrain>>,
}

impl Basis {
    /// Whether `other` is this very basis (the same shared handles, #3743), not merely an equal one: a rebuild on
    /// either gives the same ground with the same piece numbers.
    pub fn same(&self, other: &Basis) -> bool {
        self.size == other.size
            && self.room == other.room
            && self.behind == other.behind
            && Arc::ptr_eq(&self.layout, &other.layout)
            && Arc::ptr_eq(&self.floors, &other.floors)
            && Arc::ptr_eq(&self.flags, &other.flags)
            && Arc::ptr_eq(&self.open, &other.open)
            && self.index.same(&other.index)
            && Arc::ptr_eq(&self.known, &other.known)
            && Arc::ptr_eq(&self.reach, &other.reach)
            && Arc::ptr_eq(&self.ends, &other.ends)
            && Arc::ptr_eq(&self.steps, &other.steps)
            && Arc::ptr_eq(&self.crossed, &other.crossed)
            && Arc::ptr_eq(&self.asked, &other.asked)
            && Arc::ptr_eq(&self.joined, &other.joined)
            && self.classes.len() == other.classes.len()
            && self
                .classes
                .iter()
                .zip(&other.classes)
                .all(|((a, x), (b, y))| a == b && x.same(y))
    }

    /// Reconstructs only the requested immutable surface off-clock, preserving its actual live piece numbers.
    pub fn surface(&self, size: Size, node: Id, ground: Id) -> Result<Surface, Refusal> {
        crate::commit::off_clock();
        let basis = if size == Size::Standard {
            self
        } else {
            self.classes
                .get(&size)
                .ok_or_else(|| refusal("body-class-unprepared", "missing prepared class"))?
        };
        if node != ground {
            return basis
                .floors
                .get(&node)
                .map(|s| s.as_ref().clone())
                .ok_or_else(|| refusal("no-surface", "missing prepared floor"));
        }
        let empty = Piece {
            outline: Vec::new(),
            vertices: Vec::new(),
            triangles: Vec::new(),
            ground: crate::gaits::Ground::Dry,
        };
        let mut pieces = vec![empty; basis.layout.count as usize];
        let mut flags = vec![Vec::new(); pieces.len()];
        for (sq, indices) in &basis.layout.squares {
            let source = basis
                .open
                .squares
                .get(sq)
                .ok_or_else(|| refusal("body-class-unprepared", "missing square"))?;
            if source.len() != indices.len() {
                return Err(refusal("body-class-unprepared", "square layout mismatch"));
            }
            for (k, &index) in indices.iter().enumerate() {
                pieces[index as usize] = source[k].clone();
                flags[index as usize] = basis
                    .flags
                    .get(sq)
                    .and_then(|v| v.get(k))
                    .cloned()
                    .unwrap_or_default();
            }
        }
        let mut surface = Surface::new(ground, pieces);
        if let Some(t) = &basis.open.tops {
            surface = surface.on_terrain_shared(Arc::clone(t), flags);
        }
        surface.set_headroom(&basis.open.headroom);
        Ok(surface)
    }
    /// The height a body on the open ground stands at, its covers' tops included: none on flat ground.
    pub(crate) fn tops(&self) -> Option<Arc<Terrain>> {
        self.open.tops.clone()
    }

    /// The open ground's square `sq` as it is cut for the class `size`, with its meets: no pieces where nothing is cut.
    pub fn open_patch(&self, size: Size, sq: (i32, i32)) -> Result<crate::ground::Patch, Refusal> {
        let open = if size == self.size {
            &self.open
        } else {
            let kept = self.classes.get(&size);
            &kept
                .ok_or_else(|| refusal("body-class-unprepared", "missing prepared class"))?
                .open
        };
        let of = open.meets.iter().filter(|(s, _)| *s == sq);
        Ok(crate::ground::Patch {
            radius: size.radius_mm(),
            pieces: open
                .squares
                .get(&sq)
                .map(|p| p.as_ref().clone())
                .unwrap_or_default(),
            meets: of.map(|(_, m)| m.clone()).collect(),
        })
    }

    /// The open ground's square `sq` as last cut: its dry pieces.
    pub fn square(&self, sq: (i32, i32)) -> Option<&[Piece]> {
        self.open.squares.get(&sq).map(|p| p.as_slice())
    }
}

/// How far past its floors and steps a building's reach is taken, µm: more than a step carried across an edge onto
/// another thing's floor (#3227, `crate::links::floor_joins`).
pub(super) const JOIN_REACH: i64 = 1_000_000;

/// The box (x and z on the open ground, µm: least x, least z, most x, most z) holding building `b`'s floors and its
/// loose steps, grown by [`JOIN_REACH`]: two buildings whose boxes are apart share no step from one's floor onto the
/// other's (#3227), so only those whose boxes meet are read again to look for one.
pub(super) fn reach(b: &Building) -> Option<[i64; 4]> {
    let floors = b.floors.values().flat_map(|(_, p)| &p.pieces);
    let corners = floors.flat_map(|pc| &pc.vertices).map(|v| {
        let m = |c: i32| i64::from(c) * 1000;
        Vec3::new(m(v[0]), m(v[1]), m(v[2]))
    });
    let steps = b.loose.iter().flat_map(|s| {
        [s.end.a, s.end.b]
            .into_iter()
            .chain(s.stair.as_ref().map(|t| t.top))
    });
    let mut out: Option<[i64; 4]> = None;
    for p in corners.chain(steps) {
        let w = b.place.point(p).ok()?;
        let r = out.get_or_insert([w.x, w.z, w.x, w.z]);
        *r = [r[0].min(w.x), r[1].min(w.z), r[2].max(w.x), r[3].max(w.z)];
    }
    out.map(|r| {
        [
            r[0] - JOIN_REACH,
            r[1] - JOIN_REACH,
            r[2] + JOIN_REACH,
            r[3] + JOIN_REACH,
        ]
    })
}

/// Where building `b`'s loose steps ([`Building::loose`]) may land on another building's floor: a box each (x and z on
/// the open ground, µm), of the step's end on its floor or its flight's top, grown by [`JOIN_REACH`] as [`reach`] is. A
/// step lands on no building whose [`reach`] is apart from its box, both grown for a wide body, so an edit reads only
/// the buildings that a step of theirs, or one onto them, may join (#8366).
///
/// What is kept holds for a building the edit does not read. It is loose by its own floors and solids, which the edit
/// did not change, and by the open ground:
/// - an outline step by its own meets there and the pieces under them, and whoever holds a link whose meets or their
///   pieces changed is read again (`Town::recut`);
/// - a flight by where its foot finds the ground, which moves its line past its own solids. That building is read again
///   only for a link with an end there, so for one whose link ends nowhere and is not loose the whole reach is kept:
///   it is read whenever it is near, as it always was.
pub(super) fn loose_steps(b: &Building) -> Vec<[i64; 4]> {
    let mut out: Vec<[i64; 4]> = b
        .loose
        .iter()
        .map(|s| {
            let at = match &s.stair {
                Some(t) => [t.top; 2],
                None => [s.end.a, s.end.b],
            };
            let [Ok(p), Ok(q)] = at.map(|p| b.place.point(p)) else {
                // Not placed: it may land anywhere.
                return [i64::MIN / 4, i64::MIN / 4, i64::MAX / 4, i64::MAX / 4];
            };
            [
                p.x.min(q.x) - JOIN_REACH,
                p.z.min(q.z) - JOIN_REACH,
                p.x.max(q.x) + JOIN_REACH,
                p.z.max(q.z) + JOIN_REACH,
            ]
        })
        .collect();
    let dropped = |l: &crate::links::Link| {
        l.ends.iter().all(Option::is_none) && !b.loose.iter().any(|s| s.link == l.id)
    };
    if b.links.iter().any(dropped) {
        out.extend(reach(b));
    }
    out
}

/// The building whose floor's outline step is `link` (its id is derived from the floor and the edge,
/// `crate::ground::scene::step_id`), under the child of the open ground whose part of the scene holds it as a doorway
/// (#8213). A step whose far side met no open ground (another thing stood there) is no link its building is known
/// with; when its meets change, that building is read again.
pub(super) fn step_holder(after: &Tree, index: &Index, link: Id) -> Option<Id> {
    let mut stack = vec![after.handle(index.holder(link)?)?];
    while let Some(h) = stack.pop() {
        let n = after.node(h)?;
        if plain(n.kind().as_str()) == FLOOR
            && crate::ground::scene::step_id(n.id(), link.counter()) == link
        {
            return n.parent();
        }
        stack.extend(after.children(h).unwrap_or(&[]).iter().copied());
    }
    None
}

/// Building `b`'s entry of [`Basis::crossed`]; none for one without a crossing held against what stands about it.
pub(super) fn crossings(b: &Building) -> Option<(Id, Vec<[i64; 4]>)> {
    let near = &b.room.as_ref()?.near;
    (!near.is_empty()).then(|| (b.thing, near.clone()))
}

/// The buildings with a crossing where a change `filled` something or leaves it empty, that the room check must ask
/// about again (#8498); none with the check off.
pub(super) fn crossed_at(after: &Tree, basis: &Basis, filled: &[[i64; 4]]) -> Vec<Id> {
    let by = |bs: &[[i64; 4]]| bs.iter().any(|b| filled.iter().any(|f| overlap(*b, *f)));
    let there = basis.crossed.iter().filter(|(_, bs)| by(bs));
    let still = there.filter(|(t, _)| is_building(after, **t));
    still.map(|(t, _)| *t).collect()
}

/// Whether `thing` is a building in `tree`, as a whole build lists them (`Map::build_cut`): there, with a floor among
/// its children. A thing whose last floor was removed (#5216: a deck whose one floor went) is one no longer, nor is one
/// that is carried, or in a thing that is (`crate::ground::scene::carried`): its floor is none until it is put down.
pub(super) fn is_building(tree: &Tree, thing: Id) -> bool {
    let up = |h: &replica::tree::Handle| tree.node(*h)?.parent().and_then(|p| tree.handle(p));
    if std::iter::successors(tree.handle(thing), up).any(|h| crate::ground::scene::carried(tree, h))
    {
        return false;
    }
    let floor = |&c| {
        tree.node(c)
            .is_some_and(|n| plain(n.kind().as_str()) == FLOOR)
    };
    tree.handle(thing)
        .and_then(|h| tree.children(h))
        .is_some_and(|kids| kids.iter().any(floor))
}

/// The open ground's scene after a change, read from the tree at most once for every class ([`Town::recut`], #6290);
/// none when it cannot be read. The classes are built on a thread each (#7076): the first to need it reads it.
pub(super) type EdgeScene = std::sync::OnceLock<Option<crate::ground::Scene>>;

/// Whether building `b` holds nothing a body of its class stands on or steps from: no piece of any floor and no loose
/// step (a body too wide for every floor of it). It has no [`reach`], and shares a step with no other building
/// (`crate::links::floor_joins` joins a loose step to a floor's piece).
pub(super) fn bare(b: &Building) -> bool {
    b.loose.is_empty()
        && b.floors
            .values()
            .all(|(_, p)| p.pieces.iter().all(|pc| pc.vertices.is_empty()))
}

/// Buildings read again together ([`Town::read_again`]), each with its floors' surfaces, and the class's `joined` as
/// they leave it.
pub(super) type Group = (Vec<(Building, BTreeMap<Id, Surface>)>, BTreeSet<Id>);

/// Why a class's whole ground is built when its buildings are not read again by themselves ([`Rebuilt::why`]): one of
/// them cannot be.
pub(super) const ALONE: &str = "a building that cannot be read alone";

/// The buildings on the open ground `gh` of `tree` in the order a whole build reads them (`Map::build_cut`): depth
/// first, a thing carried and what it holds left out, each thing with a floor among its children.
pub(super) fn tree_order(tree: &Tree, gh: replica::tree::Handle) -> BTreeMap<Id, usize> {
    let mut out = BTreeMap::new();
    let mut stack = vec![gh];
    while let Some(h) = stack.pop() {
        if crate::ground::scene::carried(tree, h) {
            continue;
        }
        let Some(kids) = tree.children(h) else {
            continue;
        };
        if kids.iter().any(|&c| {
            tree.node(c)
                .is_some_and(|n| plain(n.kind().as_str()) == FLOOR)
        }) && let Some(n) = tree.node(h)
        {
            let k = out.len();
            out.insert(n.id(), k);
        }
        stack.extend(kids.iter().rev().copied());
    }
    out
}

/// The buildings of `bs` that hold an end of the step `l` that `bs[i]` owns (`crate::links::floor_joins`): `bs[i]`
/// and the one whose floor it steps onto, as a whole build lists them `joined`.
pub(super) fn step_owners(bs: &[&Building], i: usize, l: &crate::links::Link) -> Vec<Id> {
    let mut out = vec![bs[i].thing];
    for e in l.ends.iter().flatten() {
        if let Some(b) = bs.iter().find(|b| b.floors.contains_key(&e.floor)) {
            out.push(b.thing);
        }
    }
    out
}

/// The links building `b` holds as read, before a step from its floor onto another's is joined to it (#3227): what a
/// whole build lists it `known` with.
pub(super) fn own_links(b: &Building) -> BTreeSet<Id> {
    let stepped = |l: &crate::links::Link| {
        l.kind == Kind::Step && b.loose.iter().any(|s| s.link == l.id && s.stair.is_none())
    };
    b.links
        .iter()
        .filter(|l| !stepped(l))
        .map(|l| l.id)
        .collect()
}

/// How far past a link's points on the open ground what places its end there may look, µm (#6815): a stair's foot is
/// carried along its flight to the first ground it meets and 100 mm past it ([`crate::links::APRON_MAX`]), an end is
/// stood on the nearest dry ground ([`END_ON_EDGE`]), and the map rounds by 60 mm. A body's radius is added per class.
const ENDS_REACH: i64 = (crate::links::APRON_MAX + 100 + END_ON_EDGE + 60) * 1000;

/// The box, in the open ground's frame (µm), of the links of `b` with an end on the open ground `ground`, their ends
/// and lines, grown by [`ENDS_REACH`] and `radius` (mm): where a change of the tops can move one of those ends. None
/// when no link of it has an end there.
///
/// A flight from the open ground that lands on nothing has no end recorded, yet its foot stands there (#9451): it counts
/// with its foot, kept loose or, with no room on it, in [`Building::feet`]. The ground says no more of it than where
/// that is; where its top may land is [`loose_steps`]'s.
pub(super) fn ground_ends(b: &Building, ground: Id, radius: i64) -> Option<[i64; 4]> {
    let mut out: Option<[i64; 4]> = None;
    let mut add = |p: Vec3| {
        let r = out.get_or_insert([p.x, p.z, p.x, p.z]);
        *r = [r[0].min(p.x), r[1].min(p.z), r[2].max(p.x), r[3].max(p.z)];
    };
    for l in &b.links {
        let on: Vec<&End> = l
            .ends
            .iter()
            .flatten()
            .filter(|e| e.floor == ground)
            .collect();
        if on.is_empty() {
            continue;
        }
        // An end on the open ground is in its frame; the line is in the building's.
        for e in on {
            add(e.a);
            add(e.b);
        }
        for p in &l.line {
            if let Ok(w) = b.place.point(*p) {
                add(w);
            }
        }
    }
    let loose = b.loose.iter().map(|s| &s.end);
    for e in loose.chain(&b.feet).filter(|e| e.floor == ground) {
        add(e.a);
        add(e.b);
    }
    let grow = ENDS_REACH + radius * 1000;
    out.map(|r| [r[0] - grow, r[1] - grow, r[2] + grow, r[3] + grow])
}

/// Whether boxes `a` and `b` meet.
pub(super) fn overlap(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// The ground as a part will leave it, built off the clock thread ([`Town::rebuild`]) and installed on the tick the
/// part commits ([`Town::install`]).
pub struct Rebuilt {
    /// The nodes whose ground the part changes.
    pub touched: BTreeSet<Id>,
    pub versions: Versions,
    pub fresh: Fresh,
    /// Each prepared class's ground as the standard class's is built (S13b): what it built, and why it was built
    /// whole when it was; its basis is in `after`'s classes.
    pub(super) classes: BTreeMap<Size, (Fresh, Option<&'static str>)>,
    pub(super) after: Basis,
    pub(super) before_layout: Arc<SurfaceLayout>,
    /// Checked canonical pre-state needed by a part whose activity is new to the map tree: the nodes it names that the
    /// map may lack, with their ancestors, as the world holds them (copied, not judged again: #7607).
    pub(super) prerequisites: Arc<Vec<replica::effects::Effect>>,
    /// The part's sets that set a thing's words, `(node, field)`, as [`Town::prerequisites`] judged them in the world's
    /// tree (#7581, #7607): one on a node the map neither holds nor is given is left out of its commit.
    pub(super) words: Arc<BTreeSet<(Id, u64)>>,
    /// Why the whole ground was built, when it was (G3b, #8498).
    pub why: Option<&'static str>,
}

impl Rebuilt {
    /// Two independently mutable installations of one checked rebuild. Immutable basis handles stay shared;
    /// all mutable geometry and route storage is copied here, before either installation reaches the clock.
    pub fn into_pair(self) -> (Self, Self) {
        let other = self.copy();
        (self, other)
    }

    /// One more independently mutable installation of this rebuild (#3743: the edit checker's town takes the third),
    /// copied as [`Rebuilt::into_pair`] copies: immutable basis handles shared, mutable geometry copied.
    pub fn copy(&self) -> Self {
        crate::commit::off_clock();
        Self {
            touched: self.touched.clone(),
            versions: self.versions.clone(),
            fresh: self.fresh.clone(),
            classes: self.classes.clone(),
            after: self.after.clone(),
            before_layout: Arc::clone(&self.before_layout),
            prerequisites: Arc::clone(&self.prerequisites),
            words: Arc::clone(&self.words),
            why: self.why,
        }
    }

    pub fn affects(&self, basis: &crate::controller::BuildBasis, ground: Id) -> bool {
        if !matches!(basis.moved.pose.support, Support::Surface { .. }) {
            return false;
        }
        if basis.build.size != Size::Standard {
            return true;
        }
        let node = basis.moved.pose.frame.node;
        match &self.fresh {
            Fresh::Whole(_) => true,
            Fresh::Buildings(bs) => bs.iter().any(|(b, _)| b.floors.contains_key(&node)),
            Fresh::Squares(squares, _, bs) => {
                bs.iter().any(|(b, _)| b.floors.contains_key(&node))
                    || node == ground
                        && squares.iter().any(|s| {
                            self.before_layout
                                .squares
                                .get(&s.at)
                                .is_some_and(|v| v.contains(&basis.moved.piece))
                        })
            }
        }
    }
    pub fn prepare_rebinds(
        &self,
        bases: &[crate::controller::BuildBasis],
        ground: Id,
    ) -> Result<Vec<crate::controller::PreparedRebind>, Refusal> {
        let (surfaces, rebinds) = self
            .prepare_rebind_surfaces(bases, ground)
            .map_err(NotPlaced::refusal)?;
        drop(surfaces);
        Ok(rebinds)
    }

    /// Builds, once, each (class, node) surface the affected bodies stand on, and places them on it (B12b). The
    /// surfaces are kept so a body that walked on can be placed again without building anything.
    pub fn prepare_rebind_surfaces(
        &self,
        bases: &[crate::controller::BuildBasis],
        ground: Id,
    ) -> Result<(RebindSurfaces, Vec<crate::controller::PreparedRebind>), NotPlaced> {
        crate::commit::off_clock();
        let mut surfaces = BTreeMap::new();
        let affected: Vec<_> = bases
            .iter()
            .filter(|b| self.affects(b, ground))
            .cloned()
            .collect();
        let mut keys: Vec<_> = affected
            .iter()
            .map(|b| (b.build.size, b.moved.pose.frame.node))
            .collect();
        // The squares cut again are few: kept with nobody on them too, for who comes there before the write (#10418).
        if matches!(self.fresh, Fresh::Squares(..)) {
            keys.push((Size::Standard, ground));
        }
        for key in keys {
            if let std::collections::btree_map::Entry::Vacant(entry) = surfaces.entry(key) {
                let prepared = if key == (Size::Standard, ground) {
                    if let Fresh::Squares(sq, basis, ..) = &self.fresh {
                        let mut surface = Surface::new(ground, Vec::new());
                        if let Some(t) = &basis.open.tops {
                            surface = surface.on_terrain_shared(Arc::clone(t), Vec::new());
                        }
                        surface.set_headroom(&basis.open.headroom);
                        let pieces = sq.iter().flat_map(|s| s.surface.iter().cloned());
                        surface.replace(&[], pieces.collect());
                        (surface, self.before_layout.count)
                    } else {
                        (self.after.surface(key.0, key.1, ground)?, 0)
                    }
                } else {
                    (self.after.surface(key.0, key.1, ground)?, 0)
                };
                entry.insert(prepared);
            }
        }
        let surfaces = RebindSurfaces(surfaces);
        let rebinds = surfaces.place(&affected)?;
        Ok((surfaces, rebinds))
    }

    /// Whether the whole ground was built again (the open ground was touched, or a building could not be read
    /// again alone), not only the touched buildings.
    pub fn whole(&self) -> bool {
        matches!(self.fresh, Fresh::Whole(..))
    }

    /// The prepared classes whose ground was built whole again (S13b), each with why: none when each was cut or read
    /// again as the standard class's was.
    pub fn whole_classes(&self) -> Vec<(Size, Option<&'static str>)> {
        self.classes
            .iter()
            .filter(|(_, (f, _))| matches!(f, Fresh::Whole(..)))
            .map(|(&size, (_, why))| (size, *why))
            .collect()
    }

    /// [`Basis::tops`] after the change.
    pub(crate) fn tops(&self) -> Option<Arc<Terrain>> {
        self.after.tops()
    }

    /// What this rebuild built for the prepared class `size` (S13b), none for a class it did not prepare (#6285).
    pub(crate) fn class(&self, size: Size) -> Option<&Fresh> {
        self.classes.get(&size).map(|(f, _)| f)
    }

    /// The open ground's squares cut again alone (G3b), none when the whole was built.
    pub fn cut_squares(&self) -> Vec<(i32, i32)> {
        self.fresh.cut().map(Iterator::collect).unwrap_or_default()
    }

    /// How many of the open ground's squares were cut again alone (G3b): 0 when none, or when the whole was built.
    pub fn squares(&self) -> usize {
        self.fresh.cut().map_or(0, Iterator::count)
    }

    /// How many buildings were read again alone: 0 when the whole was built.
    pub fn buildings(&self) -> usize {
        match &self.fresh {
            Fresh::Squares(_, _, bs) | Fresh::Buildings(bs) => bs.len(),
            Fresh::Whole(_) => 0,
        }
    }
}

/// Why a body near a change was not placed on the changed ground. `body` is whose place it is when it has none there, or
/// one at another height (#9747): for the world's own log, and for who may see every body. Anybody else who asked is told
/// the refusal alone, which names nobody.
#[derive(Clone, Debug)]
pub struct NotPlaced {
    pub name: &'static str,
    pub detail: String,
    pub body: Option<Id>,
}

impl From<Refusal> for NotPlaced {
    fn from(r: Refusal) -> Self {
        NotPlaced {
            name: r.name,
            detail: r.detail,
            body: None,
        }
    }
}

impl NotPlaced {
    /// What who asked is told.
    pub fn refusal(self) -> Refusal {
        refusal(self.name, self.detail)
    }
}

/// The (class, node) surfaces an edit's affected bodies were placed on off the clock (B12b): kept, unchanged, so
/// the same bodies can be placed again where they now stand with no rebuild, map or search beyond the placing.
#[derive(Default)]
pub struct RebindSurfaces(pub(crate) BTreeMap<(Size, Id), (Surface, u32)>);

impl RebindSurfaces {
    /// Whether each of these bodies stands on a kept surface.
    pub fn hold(&self, bases: &[crate::controller::BuildBasis]) -> bool {
        bases.iter().all(|b| {
            let key = (b.build.size, b.moved.pose.frame.node);
            self.0.contains_key(&key)
        })
    }

    /// Places exactly these bodies on the kept surfaces: their current point, unchanged; refused when a body's
    /// class or node has no kept surface, or the placing would change its support, or its height by more than a step
    /// (#11410). A few lookups for each, no rule check and no search: the clock places those again who walked on since
    /// (#10418).
    pub fn place(
        &self,
        bases: &[crate::controller::BuildBasis],
    ) -> Result<Vec<crate::controller::PreparedRebind>, NotPlaced> {
        let mut out = Vec::with_capacity(bases.len());
        for before in bases {
            let key = (before.build.size, before.moved.pose.frame.node);
            let Some((surface, offset)) = self.0.get(&key) else {
                return Err(refusal("edit.body-stale", crate::controller::BODY_MOVED).into());
            };
            // #8572, #8584: a body the world moves to land on this node (a step off a seat, a step down from a place it
            // stood in, a climb out) is placed where it lands, never at its point under way, which starts inside the
            // clearance round the thing it leaves: there the edit was refused `off-surface` until it landed. It is
            // placed there afresh when it lands. #9747: one on its way onto a seat, where it began: a crew's lift
            // anywhere in its square was refused for it; so one on its way over a link.
            let pose = match before.lands_dry() {
                Some((node, to)) if node == key.1 => replica::pose::Pose {
                    position: to,
                    ..before.moved.pose
                },
                _ => before.moved.pose,
            };
            let mut moved = surface
                .place_built(
                    before.moved.id,
                    pose.frame,
                    pose.position,
                    pose.orientation,
                    before.build,
                )
                .map_err(|r| NotPlaced {
                    name: r.name,
                    detail: r.detail,
                    body: Some(before.moved.id),
                })?;
            moved.linear = before.moved.linear;
            let triangle = surface.rebind_triangle(moved.piece, moved.tri, *offset)?;
            // A floor may come out a step higher or lower under one who stands or walks freely (#11410): it is as if they
            // had walked onto it, and the mover brings them there.
            let off = moved.pose.position.y - pose.position.y;
            let with_it = before.free_on_its_feet() && crate::mover::within_a_step(off);
            moved.pose.position.y = pose.position.y;
            if moved.pose != pose || (off != 0 && !with_it) {
                return Err(NotPlaced {
                    name: "edit.body-support-changed",
                    detail: "a floor somebody stands on comes out at another height; next: ask again once nobody is on it"
                        .into(),
                    body: Some(before.moved.id),
                });
            }
            out.push(crate::controller::PreparedRebind {
                before: before.clone(),
                triangle,
            });
        }
        Ok(out)
    }
}

/// The ground a town's installs cut again (#8794): where what a body may stand on can differ from before, at the place a
/// thing left and the one it came to alike.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recut {
    /// The floors read again.
    pub floors: BTreeSet<Id>,
    /// The open ground's squares ([`crate::ground::SQUARE`]) cut again.
    pub squares: BTreeSet<(i32, i32)>,
    /// Whether the open ground was built whole instead.
    pub whole: bool,
}

impl Recut {
    pub fn is_empty(&self) -> bool {
        self.floors.is_empty() && self.squares.is_empty() && !self.whole
    }
}

/// A square of the open ground cut again: where it is, its dry pieces, per piece and triangle whether it lies on the
/// terrain, and its wet pieces (#5602).
#[derive(Clone)]
pub struct Square {
    pub(crate) at: (i32, i32),
    /// Per dry piece and triangle, whether it lies on the terrain.
    pub(super) on: Vec<Vec<bool>>,
    /// Its dry pieces as the ground's surface holds them.
    pub(super) surface: Vec<Arc<PieceCut>>,
    /// Its pieces as the route map holds them, the wet ones too.
    pub(crate) map: Ready,
}

/// The ground a rebuild built: the whole, or what it cut again (read by G2's guard, G2b #3488).
#[derive(Clone)]
pub enum Fresh {
    Whole(Box<Assembled>),
    /// The open ground's squares cut again (G3b, #3449): each with its dry pieces and, per piece and triangle,
    /// whether it lies on the terrain; and the basis as they leave it. One that comes out as it was is put in its place
    /// too: who stands on it is placed again, and what waits for them to stand still goes on waiting (#10130).
    Squares(
        Vec<Square>,
        Box<Basis>,
        Vec<(Building, BTreeMap<Id, Surface>)>,
    ),
    /// Each touched building read again, with its floors' surfaces.
    Buildings(Vec<(Building, BTreeMap<Id, Surface>)>),
}

impl Fresh {
    /// The open ground's squares cut again alone; none when it cut none again.
    pub(super) fn cut(&self) -> Option<impl Iterator<Item = (i32, i32)>> {
        match self {
            Fresh::Squares(sq, ..) => Some(sq.iter().map(|s| s.at)),
            _ => None,
        }
    }
}

/// The route map, each node's surface, the buildings, the basis for a rebuild, and each square's pieces of the open
/// ground's surface.
pub type Assembled = (
    Map,
    BTreeMap<Id, Surface>,
    Vec<Building>,
    Basis,
    BTreeMap<(i32, i32), Vec<u32>>,
);

/// One class's geometry, without a second tree, controller, reservations or turn state; with each square's pieces of
/// its open ground's surface, so an edit cuts its squares again as it does the standard class's (S13b).
#[derive(Clone)]
pub(super) struct Geometry {
    pub(super) map: Map,
    pub(super) surfaces: BTreeMap<Id, Surface>,
    pub(super) buildings: Vec<Building>,
    pub(super) basis: Basis,
    pub(super) link_at: BTreeMap<Id, (usize, usize)>,
    pub(super) passages: Passages,
    pub(super) square_pieces: BTreeMap<(i32, i32), Vec<u32>>,
}

pub(super) type GeometryRead<'a> = (
    &'a Map,
    &'a BTreeMap<Id, Surface>,
    &'a [Building],
    &'a BTreeMap<Id, (usize, usize)>,
);

impl Geometry {
    pub(super) fn from(
        (map, surfaces, buildings, basis, square_pieces): Assembled,
        ground: Id,
    ) -> Self {
        let link_at = link_index(&buildings);
        let passages = passages_of(&buildings, ground);
        Self {
            map,
            surfaces,
            buildings,
            basis,
            link_at,
            passages,
            square_pieces,
        }
    }
}

/// What an install has no more use for ([`Town::install_then`]): the bases the ground was read from until now. The last
/// to hold them takes milliseconds to let go of a whole world's, so a clock hands them to another thread (#10130).
#[derive(Default)]
pub struct Left(Vec<Basis>);

impl std::fmt::Debug for Left {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Left({})", self.0.len())
    }
}

/// One class's geometry as an install writes it: a prepared class's own, or the standard class's (the town's fields).
pub(super) struct Installing<'a> {
    pub(super) map: &'a mut Map,
    pub(super) surfaces: &'a mut BTreeMap<Id, Surface>,
    pub(super) buildings: &'a mut Vec<Building>,
    pub(super) basis: &'a mut Basis,
    pub(super) link_at: &'a mut BTreeMap<Id, (usize, usize)>,
    pub(super) passages: &'a mut Passages,
    pub(super) square_pieces: &'a mut BTreeMap<(i32, i32), Vec<u32>>,
}

impl Installing<'_> {
    pub(super) fn of(g: &mut Geometry) -> Installing<'_> {
        Installing {
            map: &mut g.map,
            surfaces: &mut g.surfaces,
            buildings: &mut g.buildings,
            basis: &mut g.basis,
            link_at: &mut g.link_at,
            passages: &mut g.passages,
            square_pieces: &mut g.square_pieces,
        }
    }

    /// The lookup-only preflight of [`Installing::put`] on one class's map: the squares it replaces are on it, with
    /// their links.
    pub(super) fn check(
        map: &Map,
        link_at: &BTreeMap<Id, (usize, usize)>,
        buildings: &[Building],
        ground: Id,
        fresh: &Fresh,
    ) -> Result<(), Refusal> {
        if let Fresh::Squares(sq, ..) = fresh {
            let keys: Vec<(i32, i32)> = sq.iter().map(|s| s.at).collect();
            let link_of = |id: Id| find_link(link_at, buildings, id).cloned();
            map.check_squares(ground, &keys, &link_of)
                .map_err(|e| refusal("ground-changed", e))?;
        }
        Ok(())
    }

    /// The ground `fresh` built put in place: the whole swapped in, or its squares cut again replaced on the route map
    /// and the open ground's surface and each building read again replaced; `after` its basis.
    pub(super) fn put(
        self,
        ground: Id,
        (fresh, after): (Fresh, Basis),
        versions: &Versions,
        left: &mut Left,
    ) {
        match fresh {
            Fresh::Whole(g) => {
                let (map, surfaces, buildings, _, square_pieces) = *g;
                *self.map = map;
                *self.surfaces = surfaces;
                *self.buildings = buildings;
                *self.square_pieces = square_pieces;
            }
            Fresh::Squares(squares, basis, bs) => {
                left.0.push(*basis);
                let (mut gone, mut add, mut numbers) = (Vec::new(), Vec::new(), Vec::new());
                let mut cut = Vec::with_capacity(squares.len());
                for s in squares {
                    gone.extend(self.square_pieces.get(&s.at).into_iter().flatten().copied());
                    numbers.push((s.at, s.surface.len() as u32));
                    add.extend(s.surface);
                    cut.push((s.at, s.map));
                }
                let (link_at, buildings) = (&*self.link_at, &*self.buildings);
                let link_of = |id: Id| find_link(link_at, buildings, id).cloned();
                self.map
                    .replace_squares(ground, versions.of(ground), cut, &link_of)
                    .expect("the same map and links passed check_install before the paired write");
                if let Some(s) = self.surfaces.get_mut(&ground) {
                    // The tops it stands on, new where the terrain or the covers changed (#8366).
                    if let Some(t) = &after.open.tops {
                        s.retop(Arc::clone(t));
                    }
                    s.set_headroom(&after.open.headroom);
                    let mut next = s.replace(&gone, add);
                    for (sq, n) in numbers {
                        if !after.open.squares.contains_key(&sq) {
                            self.square_pieces.remove(&sq);
                            continue;
                        }
                        self.square_pieces.insert(sq, (next..next + n).collect());
                        next += n;
                    }
                }
                put_buildings(
                    self.map,
                    self.surfaces,
                    self.buildings,
                    (&after.known, ground),
                    bs,
                    versions,
                );
            }
            Fresh::Buildings(bs) => put_buildings(
                self.map,
                self.surfaces,
                self.buildings,
                (&after.known, ground),
                bs,
                versions,
            ),
        }
        left.0.push(std::mem::replace(self.basis, after));
        *self.link_at = link_index(self.buildings);
        *self.passages = passages_of(self.buildings, ground);
    }
}

/// Each building read again replaced on the route map, its floors' surfaces with it; `known` as the rebuild left it,
/// which has each of them that is one still: this town's own tree may lack what was written without its ground
/// ([`Town::left_behind`]); and the open ground (whose gates are a building of its own, never one that left).
fn put_buildings(
    map: &mut Map,
    surfaces: &mut BTreeMap<Id, Surface>,
    buildings: &mut Vec<Building>,
    (known, ground): (&BTreeMap<Id, BTreeSet<Id>>, Id),
    bs: Vec<(Building, BTreeMap<Id, Surface>)>,
    versions: &Versions,
) {
    // The basis's `known` and `reach` for them are the rebuild's (`Rebuilt::after`), installed with it. They are put
    // on the map together: a step from one's floor may end on another's (#7076).
    map.replace_all(bs.iter().map(|(b, _)| b), &|n| versions.of(n));
    // Where each is in the list, looked for once, not through the whole list for each (#10130).
    let mut list: BTreeMap<Id, usize> = BTreeMap::new();
    for (i, b) in buildings.iter().enumerate() {
        list.entry(b.thing).or_insert(i);
    }
    for (b, floors) in bs {
        surfaces.extend(floors);
        let at = list.get(&b.thing).copied();
        // A building removed (S13), or left with no floor (#5216): it leaves the list, with its floors' surfaces.
        if b.thing != ground && !known.contains_key(&b.thing) {
            if let Some(i) = at {
                for f in buildings.remove(i).floors.keys() {
                    surfaces.remove(f);
                }
                list.remove(&b.thing);
                list.values_mut().filter(|k| **k > i).for_each(|k| *k -= 1);
            }
            continue;
        }
        match at {
            Some(i) => {
                let old = std::mem::replace(&mut buildings[i], b);
                for f in old.floors.keys() {
                    if !buildings[i].floors.contains_key(f) {
                        surfaces.remove(f);
                    }
                }
            }
            None => {
                list.insert(b.thing, buildings.len());
                buildings.push(b);
            }
        }
    }
}

/// Scratch caches never cross class/map identity.
#[derive(Default)]
pub struct ClassScratch {
    pub(super) standard: Scratch,
    pub(super) other: BTreeMap<Size, Scratch>,
}

/// Where each link is in `buildings`: the first building, and its first link, with that id.
pub(super) fn link_index(buildings: &[Building]) -> BTreeMap<Id, (usize, usize)> {
    let mut at = BTreeMap::new();
    for (i, b) in buildings.iter().enumerate() {
        for (j, l) in b.links.iter().enumerate() {
            at.entry(l.id).or_insert((i, j));
        }
    }
    at
}

/// Link `id` in `buildings`, by the index [`link_index`] made of them.
pub(super) fn find_link<'b>(
    link_at: &BTreeMap<Id, (usize, usize)>,
    buildings: &'b [Building],
    id: Id,
) -> Option<&'b crate::links::Link> {
    let &(i, j) = link_at.get(&id)?;
    buildings.get(i)?.links.get(j).filter(|l| l.id == id)
}
