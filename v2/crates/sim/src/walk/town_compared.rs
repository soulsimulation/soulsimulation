//! A town's ground and buildings, kept part by part as edits change them, held against those built whole from the same
//! tree (#10130): by the tests after every edit, and by a running world now and then (`worldd::town_compare`).
use super::*;

/// One body size's ground and buildings in a town, as they are compared.
pub(super) struct Parts<'a> {
    pub(super) ground: Id,
    pub(super) basis: &'a Basis,
    pub(super) surfaces: &'a BTreeMap<Id, Surface>,
    pub(super) buildings: &'a [Building],
}

fn building_key(b: &Building) -> String {
    let floors: Vec<String> = b
        .floors
        .iter()
        .map(|(f, (level, patch))| format!("{f:?} {level} {:?}", patch.pieces))
        .collect();
    format!(
        "{:?} {:?} {floors:?} {:?} {:?} {:?}",
        b.thing, b.links, b.place, b.loose, b.feet
    )
}

/// The square and its corner of the lowest x and z.
fn square_at((x, z): (i32, i32)) -> String {
    let at = |n: i32| i64::from(n) * crate::ground::SQUARE / 1000;
    format!("square {:?} at x {} m, z {} m", (x, z), at(x), at(z))
}

/// Each difference between `t`, kept part by part, and `w`, built whole from the same tree.
pub(super) fn differ(t: &Parts<'_>, w: &Parts<'_>) -> Vec<String> {
    let mut out = Vec::new();
    let (a, b) = (t.basis, w.basis);
    let sq: BTreeSet<_> = a.open.squares.keys().chain(b.open.squares.keys()).collect();
    for s in sq {
        crate::pieces::next();
        if format!("{:?}", a.square(*s)) != format!("{:?}", b.square(*s)) {
            out.push(square_at(*s));
        }
    }
    if format!("{:?}", a.open.meets) != format!("{:?}", b.open.meets) {
        out.push("the open ground's meets".into());
    }
    // #8713: the limits a higher head is checked against on each square, which the squares' cut reads too.
    if format!("{:?}", a.open.headroom) != format!("{:?}", b.open.headroom) {
        out.push("the open ground's headroom".into());
    }
    if a.known != b.known {
        out.push("known".into());
    }
    if a.reach != b.reach {
        out.push("reach".into());
    }
    if a.joined != b.joined {
        out.push("joined".into());
    }
    if a.asked != b.asked {
        out.push("what the buildings asked of the pieces".into());
    }
    // #8213: what the next edit reads besides, so a stale one shows at this edit, not the next.
    if a.ends != b.ends {
        out.push("ends".into());
    }
    if a.steps != b.steps {
        out.push("loose steps".into());
    }
    if a.open.doors != b.open.doors {
        out.push("the open ground's doors".into());
    }
    if a.index.gates() != b.index.gates() {
        out.push("the index's gates".into());
    }
    let (x, y) = (a.index.parts(), b.index.parts());
    if let Some(k) = (x.keys().chain(y.keys())).find(|k| x.get(*k) != y.get(*k)) {
        let of = |m: &BTreeMap<Id, String>| m.get(k).cloned().unwrap_or_default();
        let (p, q) = (of(&x), of(&y));
        let same = p.bytes().zip(q.bytes()).take_while(|(a, b)| a == b).count();
        let from = |s: &str| {
            s.chars()
                .skip(same.saturating_sub(60))
                .take(200)
                .collect::<String>()
        };
        out.push(format!(
            "the index's parts: {k:?} {} or {}",
            from(&p),
            from(&q)
        ));
    }
    // #9584: a floor whose plan is not kept, or too narrow, misses the next change beside it.
    let unwatched = a.index.unwatched(&b.index);
    if !unwatched.is_empty() {
        out.push(format!("not watched from beside: {unwatched:?}"));
    }
    if a.flags != b.flags {
        out.push("flags".into());
    }
    let floors = |x: &Parts<'_>| -> BTreeMap<Id, String> {
        x.surfaces
            .iter()
            .filter(|(n, _)| **n != x.ground)
            .map(|(n, s)| (*n, format!("{:?}", s.pieces())))
            .collect()
    };
    let (ft, fw) = (floors(t), floors(w));
    for floor in ft.keys().chain(fw.keys()).collect::<BTreeSet<_>>() {
        if ft.get(floor) != fw.get(floor) {
            out.push(format!("the surface of floor {floor:?}"));
        }
    }
    let buildings = |x: &Parts<'_>| -> BTreeMap<Id, String> {
        x.buildings
            .iter()
            .map(|b| {
                crate::pieces::next();
                (b.thing, building_key(b))
            })
            .collect()
    };
    let (bt, bw) = (buildings(t), buildings(w));
    for thing in bt.keys().chain(bw.keys()).collect::<BTreeSet<_>>() {
        if bt.get(thing) != bw.get(thing) {
            let place = (w.buildings.iter().chain(t.buildings))
                .find(|b| b.thing == *thing)
                .map_or(Vec3::ZERO, |b| b.place.pos);
            let (x, z) = (place.x / 1_000_000, place.z / 1_000_000);
            out.push(format!("building {thing:?} at x {x} m, z {z} m"));
        }
    }
    // The open ground as it is walked: a square cut again leaves an empty piece at its number, which is no ground.
    let walked = |x: &Parts<'_>| -> BTreeSet<String> {
        (x.surfaces.get(&x.ground).into_iter())
            .flat_map(|s| s.pieces())
            .filter(|p| !p.triangles.is_empty())
            .map(|p| format!("{p:?}"))
            .collect()
    };
    if walked(t) != walked(w) {
        out.push("the open ground's surface".into());
    }
    out
}

/// A town's ground and buildings as they stand, to be compared on another thread: shared handles and the lists of its
/// buildings, taken in milliseconds.
pub struct Kept {
    tree: Tree,
    ground: Id,
    sizes: Vec<(Basis, BTreeMap<Id, Surface>, Vec<Building>)>,
}

impl Town {
    /// The town's parts as they stand now, in every body size it prepares.
    pub fn kept(&self) -> Kept {
        let own = (&self.basis, &self.surfaces, &self.buildings);
        let others = (self.classes.values()).map(|g| (&g.basis, &g.surfaces, &g.buildings));
        Kept {
            tree: self.tree.frozen(),
            ground: self.ground,
            sizes: (std::iter::once(own).chain(others))
                .map(|(b, s, h)| (b.clone(), s.clone(), h.clone()))
                .collect(),
        }
    }
}

impl Kept {
    /// The same ground, to be compared with what `tree` gives: the world's, where the town's own lacks a part that was
    /// written without its ground ([`Town::left_behind`]).
    pub fn of_world(self, tree: Tree) -> Kept {
        Kept { tree, ..self }
    }

    /// What differs from the ground and the buildings built whole from the same tree, by body size. One size is built
    /// and let go of before the next, so one whole ground more is held at a time. Seconds on a large world: never on
    /// the clock's thread, nor on one an edit waits for.
    pub fn differences(&self) -> Result<Vec<String>, String> {
        crate::commit::off_clock();
        let mut out = Vec::new();
        for (basis, surfaces, buildings) in &self.sizes {
            let (size, room) = (basis.size, basis.room);
            let versions = Versions::default();
            let whole = Town::assemble_for(&self.tree, self.ground, &versions, size, 1, room)?;
            let (_, whole_surfaces, whole_buildings, whole_basis, _) = whole;
            let ground = self.ground;
            let t = Parts {
                ground,
                basis,
                surfaces,
                buildings,
            };
            let w = Parts {
                ground,
                basis: &whole_basis,
                surfaces: &whole_surfaces,
                buildings: &whole_buildings,
            };
            out.extend(differ(&t, &w).into_iter().map(|d| format!("{size:?}: {d}")));
        }
        Ok(out)
    }
}
